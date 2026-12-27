// Read-only Classroom source shared by desktop and the Android Rust core.
// Only project deadlines into the agenda. No Google credentials go into the cache.
#[path = "classroom/api.rs"]
mod api;
#[path = "classroom/store.rs"]
mod store;
#[path = "classroom/term.rs"]
mod term;

use crate::{
    Result, Studies,
    agenda::{self, Item, Status},
    reminders::Article,
};
use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use store::Store;

#[derive(Default, Serialize, Deserialize)]
struct Class {
    id: String,
    name: String,
    section: String,
    #[serde(default)]
    link: String,
    created: Option<i64>,
    archived: bool,
    work: Vec<Work>,
}

#[derive(Default, Serialize, Deserialize)]
struct Work {
    id: String,
    title: String,
    created: Option<i64>,
    due: Option<i64>,
    state: String,
    link: String,
}

#[derive(Default, Copy, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Mode {
    #[default]
    Auto,
    Follow,
    Off,
}

#[derive(Default, Serialize, Deserialize)]
struct Snapshot {
    subject: String,
    email: String,
    at: i64,
    error: String,
    modes: BTreeMap<String, Mode>,
    #[serde(default)]
    reopened: BTreeMap<u64, i64>,
    classes: Vec<Class>,
}

#[derive(Clone, Default, Debug, Serialize)]
pub(crate) struct Data {
    pub email: String,
    pub at: i64,
    pub error: String,
    pub classes: Vec<ClassView>,
}
#[derive(Clone, Default, Debug, Serialize)]
pub(crate) struct ClassView {
    pub id: String,
    pub name: String,
    pub section: String,
    pub link: String,
    pub foreign_term: bool,
    pub group: String,
    pub reason: String,
    pub mode: String,
    pub follow: bool,
    pub work: Vec<WorkView>,
}
#[derive(Clone, Default, Debug, Serialize)]
pub(crate) struct WorkView {
    pub id: u64,
    pub title: String,
    pub status: String,
    pub link: String,
    pub due: Option<i64>,
}

// Use the same key even when classes arrive in a different order. Reserve bit 63 for quizzes.
fn local_id(subject: &str, course: &str, work: &str) -> u64 {
    let mut hash = Sha256::new();
    for part in ["classroom", subject, course, work] {
        hash.update((part.len() as u64).to_be_bytes());
        hash.update(part.as_bytes());
    }
    u64::from_be_bytes(hash.finalize()[..8].try_into().unwrap()) & i64::MAX as u64
}

fn state(raw: &str) -> (Status, &'static str) {
    match raw {
        "TURNED_IN" => (Status::Submitted, "Đã nộp"),
        "RETURNED" => (Status::Submitted, "Đã trả bài"),
        "RECLAIMED_BY_STUDENT" => (Status::Open, "Đã huỷ nộp"),
        "NEW" | "CREATED" => (Status::Open, "Chưa nộp"),
        _ => (Status::Unknown, "Chưa rõ trạng thái"),
    }
}

impl Snapshot {
    // A foreground sync may observe a withdrawal hours before the alarm runs.
    // Preserve its first observation across later refreshes of the same work.
    fn reopenings(&self, classes: &[Class], now: i64) -> BTreeMap<u64, i64> {
        let previous: BTreeMap<_, _> = self
            .classes
            .iter()
            .flat_map(|c| c.work.iter().map(move |w| ((&c.id, &w.id), w)))
            .collect();
        let mut reopened = BTreeMap::new();
        for c in classes {
            for w in &c.work {
                if w.due.is_none() || state(&w.state).0 == Status::Submitted {
                    continue;
                }
                let Some(old) = previous.get(&(&c.id, &w.id)) else {
                    continue;
                };
                if w.due != old.due {
                    continue;
                }
                let id = local_id(&self.subject, &c.id, &w.id);
                if state(&old.state).0 == Status::Submitted {
                    reopened.insert(id, now);
                } else if let Some(at) = self.reopened.get(&id) {
                    reopened.insert(id, *at);
                }
            }
        }
        reopened
    }

    fn mode(&self, c: &Class) -> Mode {
        self.modes.get(&c.id).copied().unwrap_or_default()
    }
    fn view(self, studies: &Studies, now: DateTime<Local>) -> Data {
        let current = studies.term(now.date_naive());
        let mut classes = Vec::new();
        for c in self.classes {
            let mode = self.modes.get(&c.id).copied().unwrap_or_default();
            let choice = term::classify(&c, studies, now, mode);
            let foreign = term::foreign_term(&c, current);
            let work = c
                .work
                .into_iter()
                .map(|w| WorkView {
                    id: local_id(&self.subject, &c.id, &w.id),
                    title: w.title,
                    status: state(&w.state).1.into(),
                    link: w.link,
                    due: w.due,
                })
                .collect();
            classes.push(ClassView {
                id: c.id,
                name: c.name,
                section: c.section,
                link: c.link,
                foreign_term: foreign,
                group: choice.group.into(),
                reason: choice.reason.into(),
                mode: match mode {
                    Mode::Auto => "auto",
                    Mode::Follow => "follow",
                    Mode::Off => "off",
                }
                .into(),
                follow: choice.follow,
                work,
            });
        }
        Data {
            email: self.email,
            at: self.at,
            error: self.error,
            classes,
        }
    }
    fn items(&self, studies: &Studies, now: DateTime<Local>) -> Vec<Item> {
        let mut rows = Vec::new();
        for c in &self.classes {
            if !term::classify(c, studies, now, self.mode(c)).follow {
                continue;
            }
            for w in &c.work {
                let Some(due) = w.due.and_then(|d| DateTime::from_timestamp(d, 0)) else {
                    continue;
                };
                rows.push(Item {
                    site: agenda::CLASSROOM,
                    team: false,
                    id: local_id(&self.subject, &c.id, &w.id),
                    title: w.title.clone(),
                    course: c.name.clone(),
                    due: due.with_timezone(&Local).naive_local(),
                    status: state(&w.state).0,
                    description: Article::Plain(String::new()),
                    page: if w.link.is_empty() {
                        "https://classroom.google.com/".into()
                    } else {
                        w.link.clone()
                    },
                    links: Vec::new(),
                });
            }
        }
        rows
    }
}

pub(crate) fn guard() -> Result<std::fs::File> {
    Store::local().guard()
}
pub(crate) fn data() -> Result<Data> {
    let snapshot = Store::local().load()?;
    if snapshot.subject.is_empty() {
        return Ok(Data::default());
    }
    Ok(snapshot.view(&Studies::saved(), Local::now()))
}
// A simultaneous background sync must not mix an old class list with new deadlines.
#[cfg(not(lumus_mobile))]
pub(crate) fn desktop_view() -> Result<(Data, Vec<Item>)> {
    let snapshot = Store::local().load()?;
    if snapshot.subject.is_empty() {
        return Ok((Data::default(), Vec::new()));
    }
    let studies = Studies::saved();
    let now = Local::now();
    let rows = snapshot.items(&studies, now);
    Ok((snapshot.view(&studies, now), rows))
}
#[derive(Default)]
pub(crate) struct ReminderItems {
    pub rows: Vec<Item>,
    pub offline: bool,
    pub reopened: BTreeMap<u64, i64>,
}
pub(crate) fn reminder_items() -> Result<ReminderItems> {
    let snapshot = Store::local().load()?;
    if snapshot.subject.is_empty() {
        return Ok(ReminderItems::default());
    }
    Ok(ReminderItems {
        rows: snapshot.items(&Studies::saved(), Local::now()),
        offline: !snapshot.error.is_empty(),
        reopened: snapshot.reopened,
    })
}
#[cfg(lumus_mobile)]
pub(crate) fn merge(items_list: &mut Vec<Item>) {
    items_list.retain(|i| i.site != agenda::CLASSROOM);
    if let Ok(batch) = reminder_items() {
        items_list.extend(batch.rows);
        items_list.sort_by_key(Item::cursor);
    }
}
pub(crate) fn set_mode(id: &str, mode: &str) -> Result<()> {
    let mode = match mode {
        "auto" => Mode::Auto,
        "follow" => Mode::Follow,
        "off" => Mode::Off,
        _ => return Err("Chế độ lớp không hợp lệ."),
    };
    Store::local().set_mode(id, mode)
}
pub(crate) fn disconnect() -> Result<()> {
    let cleared = Store::local().clear();
    let pruned = crate::ui::subjects::merge::prune_classroom();
    cleared.and(pruned)
}
#[cfg(lumus_mobile)]
pub(crate) fn fail(error: &str) {
    let _ = Store::local().fail(None, error);
}
#[cfg(lumus_mobile)]
pub(crate) fn sync(token: &str, connect: bool) -> Result<()> {
    run(|| Ok(token), connect, || Ok(()))
}
#[cfg(not(lumus_mobile))]
pub(crate) fn sync_with(token: &str, before_publish: impl FnOnce() -> Result<()>) -> Result<()> {
    run(|| Ok(token), true, before_publish)
}
#[cfg(not(lumus_mobile))]
pub(crate) fn renew_and_sync(get_token: impl FnOnce() -> Result<String>) -> Result<()> {
    run(get_token, false, || Ok(()))
}
fn run<T: AsRef<str>>(
    get_token: impl FnOnce() -> Result<T>,
    connect: bool,
    before_publish: impl FnOnce() -> Result<()>,
) -> Result<()> {
    let store = Store::local();
    let (ticket, previous) = store.begin(connect)?;
    let result = (|| {
        let token = get_token()?;
        let token = token.as_ref();
        let http = crate::client()?;
        let (subject, email) = api::identity(&http, token)?;
        if !connect && subject != previous {
            return Err("Tài khoản Classroom đã thay đổi. Hãy kết nối lại.");
        }
        let classes = api::fetch(&http, token)?;
        store.publish(ticket, subject, email, classes, before_publish)
    })();
    if let Err(e) = result
        && !connect
    {
        let _ = store.fail(Some(ticket), e);
    }
    result
}
#[cfg(all(test, not(lumus_mobile)))]
pub(crate) fn probe(token: &str) -> Result<usize> {
    Ok(api::fetch(&crate::client()?, token)?
        .iter()
        .map(|c| c.work.len())
        .sum())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Timelike;

    #[test]
    fn repeated_sync_retains_first_reopening_time() {
        let classes = |status: &str| {
            vec![Class {
                work: vec![Work {
                    due: Some(500),
                    state: status.into(),
                    ..Default::default()
                }],
                ..Default::default()
            }]
        };
        let mut old = Snapshot {
            classes: classes("TURNED_IN"),
            ..Default::default()
        };
        let open = classes("RECLAIMED_BY_STUDENT");
        old.reopened = old.reopenings(&open, 100);
        old.classes = open;
        assert_eq!(
            old.reopenings(&old.classes, 200)
                .values()
                .copied()
                .collect::<Vec<_>>(),
            [100]
        );
        assert!(old.reopenings(&classes("RETURNED"), 300).is_empty());
    }
    #[test]
    fn ids_include_account_and_course_and_status_does_not_change_id() {
        let id = local_id("a", "course", "1");
        assert!(id <= i64::MAX as u64);
        assert_ne!(id, local_id("a", "other", "1"));
        assert_ne!(id, local_id("b", "course", "1"));
        assert_eq!(state("RETURNED"), (Status::Submitted, "Đã trả bài"));
        assert_eq!(state("RECLAIMED_BY_STUDENT"), (Status::Open, "Đã huỷ nộp"));
        assert_eq!(state("UNSPECIFIED").0, Status::Unknown);
    }
    #[test]
    fn no_invented_due_dates_and_modes_decide_visibility() {
        let studies = Studies::default();
        let now = Local::now();
        let mut snap = Snapshot::default();
        let mut class = Class {
            id: "9".into(),
            ..Class::default()
        };
        class.work = (0..4)
            .map(|i| Work {
                id: i.to_string(),
                ..Work::default()
            })
            .collect();
        snap.classes.push(class);
        assert!(snap.items(&studies, now).is_empty());
        snap.classes[0].work[0].due = Some(now.timestamp() + 60);
        let items = snap.items(&studies, now);
        assert_eq!(items.len(), 1);
        assert!(!items[0].quiz() && !items[0].assignment());
        assert_eq!(
            items[0].due,
            (now + chrono::Duration::seconds(60))
                .naive_local()
                .with_nanosecond(0)
                .unwrap()
        );
        snap.modes.insert("9".into(), Mode::Off);
        assert!(snap.items(&studies, now).is_empty());
        assert_eq!(snap.view(&studies, now).classes[0].work.len(), 4);
    }
}
