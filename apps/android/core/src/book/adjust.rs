use super::*;
use crate::api::LumusError;
use std::sync::{Mutex, MutexGuard};

#[derive(uniffi::Record)]
pub struct ChangeInfo {
    pub id: String,
    pub summary: String,
    pub quote: String,
    pub link: String,
    pub applied: bool,
    pub missing_time: bool,
}

#[derive(Clone, Copy, uniffi::Enum)]
pub enum ChangeAction {
    Accept,
    Dismiss,
    Undo,
    Acknowledge,
}

const ERROR: &str = "Không lưu được thay đổi lịch.";
const STALE: &str = "Lịch đã thay đổi. Hãy kiểm tra lại.";
static WRITER: Mutex<()> = Mutex::new(());

// A deadline edit spans personal.json and lesson-changes.json. Replay before any later edit.
#[derive(Serialize, Deserialize)]
struct Update {
    changes: Vec<Adjust>,
    moves: Vec<(u64, String, String)>,
}

fn journal() -> std::path::PathBuf {
    platform::data_dir().join("pending-adjust.json")
}

fn write(path: &std::path::Path, value: &impl Serialize) -> Result<()> {
    reminders::save(path, &serde_json::to_vec(value).map_err(|_| ERROR)?)
}

impl Update {
    fn finish(&self, entries: &mut [personal::Entry]) -> Result<()> {
        for (id, from, to) in &self.moves {
            personal::mobile::move_due(entries, *id, from, to)?;
        }
        if !self.moves.is_empty() {
            personal::mobile::store(entries)?;
        }
        write(&path(), &self.changes)?;
        if !self.moves.is_empty() {
            reminders::save(&journal(), b"null")?;
        }
        Ok(())
    }
}

pub(crate) fn lock() -> Result<MutexGuard<'static, ()>> {
    let guard = WRITER.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(update) = read_optional::<Option<Update>>(journal())?.flatten() {
        strict_load()?;
        update.finish(&mut personal::load()?)?;
        exams::mobile::forget();
    }
    Ok(guard)
}

fn update(
    action: Option<(String, ChangeAction)>,
    notices: &[reminders::Notice],
) -> Result<Vec<ChangeInfo>> {
    let _guard = lock()?;
    let prefs = crate::alerts::Preferences::load()?;
    let classes = portal::strict_load()?.classes;
    let mut entries = personal::load()?;
    let now = Local::now().naive_local();
    let old = strict_load()?;
    let mut next = Update {
        changes: old.clone(),
        moves: vec![],
    };
    next.changes.retain(|a| a.last(&classes) >= now.date());
    if let Some((id, action)) = action {
        let a = next.changes.iter_mut().find(|a| a.id == id).ok_or(STALE)?;
        match (action, a.state) {
            (ChangeAction::Accept, State::Pending) => {
                if a.missing_time() {
                    return Err("Thông báo chưa ghi rõ giờ. Mở bài gốc để kiểm tra.");
                }
                if !a.still_matches(&classes) {
                    return Err(STALE);
                }
                a.offer_undo = a.scope.is_some() || a.id.starts_with("scan|");
                a.state = State::Applied;
            }
            (ChangeAction::Dismiss, State::Pending) => a.state = State::Dismissed,
            (ChangeAction::Undo, State::Applied) => a.state = State::Dismissed,
            (ChangeAction::Acknowledge, State::Applied) => {
                a.auto = false;
                a.offer_undo = false;
            }
            _ => return Err(STALE),
        }
        if a.kind == Kind::Due && !matches!(action, ChangeAction::Dismiss) {
            let (from, to) = if a.state == State::Applied {
                (a.before.clone(), a.due())
            } else {
                (a.due(), a.before.clone())
            };
            let current = entries
                .iter()
                .filter_map(personal::mobile::linked)
                .find(|t| t.0 == a.task)
                .ok_or(STALE)?;
            if !can_move(current.2, &from) {
                return Err("Hạn đã thay đổi. Đã giữ lại hạn bạn sửa.");
            }
            next.moves.push((a.task, from, to));
        }
    } else {
        let (mut fresh, edited) = discover(
            &prefs,
            notices,
            &news::mobile::change_posts(),
            &classes,
            entries.iter().filter_map(personal::mobile::linked),
            now,
            &mut Default::default(),
        );
        reconcile(&mut next.changes, &fresh, &edited);
        retain_new(&next.changes, &mut fresh);
        for a in &fresh {
            if a.kind == Kind::Due && a.state == State::Applied {
                next.moves.push((a.task, a.before.clone(), a.due()));
            }
        }
        next.changes.extend(fresh);
    }
    if next.changes != old {
        fs::create_dir_all(platform::data_dir()).map_err(|_| ERROR)?;
        if !next.moves.is_empty() {
            write(&journal(), &next)?;
        }
        next.finish(&mut entries)?;
        exams::mobile::forget();
    }
    Ok(next
        .changes
        .iter()
        .filter(|a| {
            a.state == State::Pending || (a.state == State::Applied && (a.auto || a.offer_undo))
        })
        .filter(|a| {
            a.kind != Kind::Due
                || entries
                    .iter()
                    .filter_map(personal::mobile::linked)
                    .any(|t| {
                        t.0 == a.task
                            && if a.state == State::Applied {
                                t.2 == a.due()
                            } else {
                                t.2 == a.before
                            }
                    })
        })
        .map(|a| ChangeInfo {
            id: a.id.clone(),
            summary: format!("{}\n{}", a.name, a.summary()),
            quote: a.quote.clone(),
            link: a.link.clone(),
            applied: a.state == State::Applied,
            missing_time: a.missing_time(),
        })
        .collect())
}

pub(crate) fn background(extra: impl Iterator<Item = reminders::Notice>) -> Result<()> {
    let mut notices: Vec<_> = extra.collect();
    notices.extend(reminders::recent());
    update(None, &notices).map(drop)
}

#[uniffi::export]
pub fn scan_changes() -> std::result::Result<Vec<ChangeInfo>, LumusError> {
    Ok(update(None, &reminders::recent())?)
}

#[uniffi::export]
pub fn change_action(
    id: String,
    action: ChangeAction,
) -> std::result::Result<Vec<ChangeInfo>, LumusError> {
    Ok(update(Some((id, action)), &[])?)
}

#[cfg(test)]
pub(crate) fn verify_recovery() {
    let tasks = platform::data_dir().join("personal.json");
    let old = br#"[{"id":1,"title":"A","course":"","due":"old","note":"","done":false,"source":"https://example.org"}]"#;
    fs::write(&tasks, old).unwrap();
    let update = Update {
        changes: vec![],
        moves: vec![(1, "old".into(), "new".into())],
    };
    write(&journal(), &update).unwrap();
    fs::write(path(), b"broken").unwrap();
    assert!(lock().is_err());
    assert_eq!(fs::read(path()).unwrap(), b"broken");
    assert_eq!(fs::read(&tasks).unwrap(), old);
    fs::write(path(), b"[]").unwrap();
    drop(lock().unwrap());
    assert_eq!(
        personal::mobile::linked(&personal::load().unwrap()[0])
            .unwrap()
            .2,
        "new"
    );
    // Simulate interruption after the task was written but before the change was saved.
    write(&journal(), &update).unwrap();
    drop(lock().unwrap());
    assert_eq!(fs::read(journal()).unwrap(), b"null");
    assert_eq!(
        personal::mobile::linked(&personal::load().unwrap()[0])
            .unwrap()
            .2,
        "new"
    );
}

#[uniffi::export]
pub fn propose_scan(course: String, quote: String, posted: String) -> bool {
    let Ok(_guard) = lock() else { return false };
    let (Ok(portal), Ok(mut list)) = (portal::strict_load(), strict_load()) else {
        return false;
    };
    let Some(a) = scan_change(
        &portal.classes,
        &course,
        &quote,
        posted.parse().ok(),
        Local::now().date_naive(),
    ) else {
        return false;
    };
    if list.iter().any(|v| v.id == a.id) {
        return false;
    }
    list.push(a);
    write(&path(), &list).is_ok()
}
