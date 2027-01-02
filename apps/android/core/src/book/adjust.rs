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
    pub due: String,
    /// The school notice this change shares with others, answered together; empty for one alone.
    #[uniffi(default = "")]
    pub notice: String,
    /// What the whole card says, and one line for each day or lesson of it.
    #[uniffi(default = "")]
    pub title: String,
    #[uniffi(default = [])]
    pub lines: Vec<String>,
    /// The notice gives no detail, so it can only be opened.
    #[uniffi(default = false)]
    pub only_read: bool,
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
        let _tasks = personal::lock()?;
        update.finish(&mut personal::load()?)?;
        exams::mobile::forget();
    }
    Ok(guard)
}

fn update(
    action: Option<(String, ChangeAction, String)>,
    notices: &[reminders::Notice],
) -> Result<Vec<ChangeInfo>> {
    let _guard = lock()?;
    let prefs = crate::alerts::Preferences::load()?;
    let portal::Data { classes, exams, .. } = portal::strict_load()?;
    let _tasks = personal::lock()?;
    let mut entries = personal::load()?;
    let now = Local::now().naive_local();
    let old = strict_load()?;
    let mut next = Update {
        changes: old.clone(),
        moves: vec![],
    };
    next.changes.retain(|a| a.last(&classes) >= now.date());
    if let Some((id, action, due)) = action {
        let at = next.changes.iter().position(|a| a.id == id).ok_or(STALE)?;
        let notice = school_news::notice(&next.changes[at]).to_owned();
        let a = &mut next.changes[at];
        if !notice.is_empty() {
            let (from, to) = match action {
                ChangeAction::Accept => (State::Pending, Some(State::Applied)),
                ChangeAction::Dismiss => (State::Pending, Some(State::Dismissed)),
                ChangeAction::Undo => (State::Applied, Some(State::Dismissed)),
                ChangeAction::Acknowledge => (State::Applied, None),
            };
            if a.state != from {
                return Err(STALE);
            }
            school_news::answer(&mut next.changes, &classes, &notice, from, to)?;
            return finish(next, &old, &mut entries);
        }
        match (action, a.state) {
            (ChangeAction::Accept, State::Pending) => {
                if a.kind == Kind::Due && a.missing_time() {
                    a.start = Some(a.entered_time(&due)?);
                }
                if a.missing_time() {
                    return Err("Thông báo chưa ghi rõ giờ. Mở bài gốc để kiểm tra.");
                }
                if !a.still_matches(&classes) {
                    return Err(STALE);
                }
                a.offer_undo =
                    a.kind == Kind::Due || a.scope.is_some() || a.id.starts_with("scan|");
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
        if a.kind == Kind::Due && matches!(action, ChangeAction::Accept | ChangeAction::Undo) {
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
            &school_news::Student {
                classes: &classes,
                exams: &exams,
                studies: &crate::Studies::saved(),
                year: news::mobile::year().or_else(news::saved_intake),
                today: now.date(),
            },
            entries.iter().filter_map(personal::mobile::linked),
            now,
            &mut Default::default(),
        );
        reconcile(&mut next.changes, &fresh, &edited);
        flag_lost(&mut next.changes, &classes);
        retain_new(&next.changes, &mut fresh);
        next.changes.extend(fresh);
    }
    finish(next, &old, &mut entries)
}

fn finish(
    next: Update,
    old: &[Adjust],
    entries: &mut [personal::Entry],
) -> Result<Vec<ChangeInfo>> {
    if next.changes != old {
        fs::create_dir_all(platform::data_dir()).map_err(|_| ERROR)?;
        if !next.moves.is_empty() {
            write(&journal(), &next)?;
        }
        next.finish(entries)?;
        exams::mobile::forget();
    }
    let shown: Vec<&Adjust> = next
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
        .collect();
    Ok(shown
        .iter()
        .map(|a| {
            let whole: Vec<&Adjust> = shown.iter().copied().filter(|b| a.same_card(b)).collect();
            let (title, lines) = school_news::card(&whole);
            ChangeInfo {
                id: a.id.clone(),
                summary: format!("{}\n{}", a.name, a.summary()),
                quote: a.quote.clone(),
                link: a.link.clone(),
                applied: a.state == State::Applied,
                missing_time: a.missing_time(),
                due: if a.kind == Kind::Due {
                    a.due()
                } else {
                    String::new()
                },
                notice: school_news::notice(a).to_owned(),
                title,
                lines,
                only_read: a.kind == Kind::Look,
            }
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
    due: String,
) -> std::result::Result<Vec<ChangeInfo>, LumusError> {
    Ok(update(Some((id, action, due)), &[])?)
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
    {
        let _pruning = personal::lock().unwrap();
        assert!(lock().is_err());
        assert_eq!(fs::read(&tasks).unwrap(), old);
    }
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

#[cfg(test)]
pub(crate) fn verify_moves_need_accept() {
    let tasks = platform::data_dir().join("personal.json");
    fs::write(&tasks, r#"[{"id":1,"title":"Nộp hồ sơ xét học bổng học kỳ 1","course":"","due":"17:00 18/12/2099","note":"","done":false,"source":"https://fit.hcmus.edu.vn/cu"}]"#).unwrap();
    let row = [
        "Gia hạn nộp hồ sơ xét học bổng học kỳ 1",
        "https://fit.hcmus.edu.vn/moi",
        "2099-12-01",
        "Tin chung",
        "",
        "",
        "0",
        "Hạn nộp đến ngày 23/12/2099.",
        "fit",
        "1",
    ];
    let front = platform::data_dir().join("news-front.json");
    write(&front, &[row]).unwrap();
    write(&path(), &Vec::<Adjust>::new()).unwrap();
    let due = || {
        let entries = personal::load().unwrap();
        personal::mobile::linked(&entries[0]).unwrap().2.to_owned()
    };
    let found = scan_changes().unwrap();
    assert_eq!(
        (found[0].applied, found[0].due.as_str()),
        (false, "23/12/2099")
    );
    assert_eq!(due(), "17:00 18/12/2099");
    let id = found[0].id.clone();
    let act = |action, time: &str| change_action(id.clone(), action, time.into());
    assert!(act(ChangeAction::Accept, "23/12/2099").is_err());
    assert_eq!(due(), "17:00 18/12/2099");
    act(ChangeAction::Accept, "19:00 23/12/2099").unwrap();
    assert_eq!(due(), "19:00 23/12/2099");
    act(ChangeAction::Undo, "").unwrap();
    assert_eq!(due(), "17:00 18/12/2099");
    fs::remove_file(front).unwrap();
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
