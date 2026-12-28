// The student's own tasks on Android, saved in the same file and checked like the desktop's.
use super::*;
use crate::api::LumusError;

#[derive(uniffi::Record)]
pub struct PersonalTask {
    pub id: u64,
    pub title: String,
    pub course: String,
    // hh:mm dd/mm/yyyy
    pub due: String,
    pub note: String,
    pub done: bool,
    // The school news post the task came from, and that post's title.
    pub source: String,
    pub topic: String,
}

#[derive(uniffi::Record)]
pub struct DeadlineHint {
    pub date: String,
    pub time: String,
    pub quote: String,
    pub expired: bool,
    // The attachment and page the date was read from, with a link to it.
    pub source: Option<String>,
    pub source_link: Option<String>,
}

#[derive(uniffi::Record)]
pub struct AttachmentScan {
    pub hints: Vec<DeadlineHint>,
    pub notice: Option<String>,
}

fn hint(h: Hint) -> DeadlineHint {
    let (source, source_link) = h.source.unzip();
    DeadlineHint {
        date: h.date,
        time: h.time,
        quote: h.quote,
        expired: h.expired,
        source,
        source_link,
    }
}

#[derive(uniffi::Record)]
pub struct NewsReminder {
    pub title: String,
    pub link: String,
    pub hints: Vec<DeadlineHint>,
}

fn task(e: Entry) -> PersonalTask {
    PersonalTask {
        id: e.id,
        title: e.title,
        course: e.course,
        due: e.due,
        note: e.note,
        done: e.done,
        source: e.source,
        topic: e.topic,
    }
}

pub(in crate::ui) fn linked(e: &Entry) -> Option<(u64, &str, &str, &str, &str)> {
    (!e.done && e.inferred.is_none() && !e.source.is_empty())
        .then_some((e.id, &e.title, &e.due, &e.source, &e.topic))
}

pub(in crate::ui) fn move_due(entries: &mut [Entry], id: u64, from: &str, to: &str) -> Result<()> {
    let task = entries
        .iter_mut()
        .find(|e| e.id == id && linked(e).is_some())
        .ok_or(ERROR)?;
    if task.due == to {
        return Ok(());
    }
    if !crate::ui::adjust::can_move(&task.due, from) {
        return Err("Hạn đã thay đổi. Đã giữ lại hạn bạn sửa.");
    }
    task.due = to.to_owned();
    Ok(())
}

pub(in crate::ui) fn store(entries: &[Entry]) -> Result<()> {
    let bytes = serde_json::to_vec(entries).map_err(|_| ERROR)?;
    fs::create_dir_all(platform::data_dir()).map_err(|_| ERROR)?;
    reminders::save(&path(), &bytes).map_err(|_| ERROR)?;
    Ok(())
}

#[uniffi::export]
pub fn personal_tasks() -> std::result::Result<Vec<PersonalTask>, LumusError> {
    Ok(load()?.into_iter().map(task).collect())
}

/// Adds a task (id 0) or replaces one. Returns its id.
#[uniffi::export]
pub fn personal_save(task: PersonalTask) -> std::result::Result<u64, LumusError> {
    let _lock = crate::ui::adjust::mobile::lock()?;
    let _personal = lock()?;
    let mut entries = load()?;
    let title = task.title.trim().to_owned();
    let due = task.due.trim().to_owned();
    let now = Local::now().naive_local();
    // A finished task or an existing open task keeps its deadline; a brand-new open task needs a future one.
    if title.is_empty() || exams::typed(&due).is_none_or(|d| d <= now && !task.done && task.id == 0)
    {
        return Err("Nhập tên việc và hạn trong tương lai theo hh:mm dd/mm/yyyy.".into());
    }
    let id = if task.id == 0 {
        Local::now().timestamp_micros() as u64
    } else {
        task.id
    };
    let mut note = task.note.trim().to_owned();
    // Tasks from a post keep its link in the note too, as the desktop does.
    if !task.source.is_empty() && !note.contains(&task.source) {
        note = if note.is_empty() {
            task.source.clone()
        } else {
            format!("{note} {}", task.source)
        };
    }
    let inferred = entries.iter_mut().find(|e| e.id == id).and_then(|e| {
        e.edited();
        e.inferred.take()
    });
    entries.retain(|e| e.id != id);
    entries.push(Entry {
        inferred,
        id,
        title,
        course: task.course.trim().to_owned(),
        due,
        note,
        done: task.done,
        source: task.source,
        topic: task.topic,
    });
    store(&entries)?;
    Ok(id)
}

#[uniffi::export]
pub fn personal_done(id: u64, done: bool) -> std::result::Result<(), LumusError> {
    let _lock = crate::ui::adjust::mobile::lock()?;
    let _personal = lock()?;
    let mut entries = load()?;
    let Some(e) = entries.iter_mut().find(|e| e.id == id) else {
        return Err("Không tìm thấy việc này.".into());
    };
    e.done = done;
    Ok(store(&entries)?)
}

#[uniffi::export]
pub fn personal_delete(id: u64) -> std::result::Result<(), LumusError> {
    let _lock = crate::ui::adjust::mobile::lock()?;
    let _personal = lock()?;
    let mut entries = load()?;
    mark_removed(id)?;
    entries.retain(|e| e.id != id);
    Ok(store(&entries)?)
}

/// The deadlines a school news post names, for turning it into a task.
#[uniffi::export]
pub fn news_reminder(link: String) -> std::result::Result<NewsReminder, LumusError> {
    let (title, source) =
        news::mobile::post_source(&link).ok_or("Không tìm thấy tin này. Hãy tải lại.")?;
    let mut hints = deadlines(&title, &source, Local::now().naive_local());
    hints.sort_by_key(|h| h.expired);
    Ok(NewsReminder {
        title,
        link,
        hints: hints.into_iter().map(hint).collect(),
    })
}

/// Reads the post's PDF attachments, with OCR for scans, when its text names no deadline.
/// Slow: the app shows `news_scan_progress` meanwhile.
#[uniffi::export]
pub fn news_scan(link: String) -> AttachmentScan {
    let audience = news::pdf::Audience {
        program: Studies::saved().program,
        year: news::mobile::year(),
    };
    *news::mobile::SCAN.lock().unwrap_or_else(|e| e.into_inner()) =
        "Đang kiểm tra tệp đính kèm…".into();
    let (found, notice) = news::pdf::scan(&link, Local::now().naive_local(), audience);
    let mut hints = vec![];
    for h in found {
        news_deadlines::merge(&mut hints, h);
    }
    hints.sort_by_key(|h| h.expired);
    AttachmentScan {
        hints: hints.into_iter().map(hint).collect(),
        notice: notice.map(str::to_owned),
    }
}

#[uniffi::export]
pub fn news_scan_progress() -> String {
    news::mobile::SCAN
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

/// Lays typed digits out as dd/mm/yyyy (`date`) or hh:mm.
#[uniffi::export]
pub fn mask_date(old: String, new: String, date: bool) -> String {
    if date {
        exams::mask_digits(&old, &new, 8, &[(2, '/'), (4, '/')])
    } else {
        exams::mask_digits(&old, &new, 4, &[(2, ':')])
    }
}

#[test]
fn replay_only_moves_the_linked_unedited_task() {
    let mut entries = [Entry {
        id: 7,
        source: "https://example.org".into(),
        due: "old".into(),
        ..Default::default()
    }];
    move_due(&mut entries, 7, "old", "new").unwrap();
    move_due(&mut entries, 7, "old", "new").unwrap();
    entries[0].due = "manual".into();
    assert!(move_due(&mut entries, 7, "new", "old").is_err());
    assert_eq!(entries[0].due, "manual");
    entries[0].source.clear();
    assert!(move_due(&mut entries, 7, "manual", "new").is_err());
}

/// The nearest future reminder mark (unix seconds) for deadlines, own tasks and exams, so Android
/// can wake exactly then instead of waiting for a Doze maintenance window. None when nothing is due.
#[uniffi::export]
pub fn next_reminder_at(now: i64) -> Option<i64> {
    let p = crate::alerts::Preferences::load().ok()?;
    if !p.has(crate::alerts::Flag::Enabled) {
        return None;
    }
    let tasks = if p.allows(Deadline, DueTask) {
        let completed = crate::agenda::completed().unwrap_or_default();
        let mut tasks: Vec<i64> = crate::api::cached_deadlines()
            .map(|d| {
                d.items
                    .into_iter()
                    .filter(|i| !matches!(i.status, crate::api::DeadlineStatus::Submitted))
                    .filter(|i| !completed.contains(&format!("d:{}:{}", i.site, i.id)))
                    .map(|i| i.due)
                    .collect()
            })
            .unwrap_or_default();
        tasks.extend(
            items()
                .unwrap_or_default()
                .iter()
                .filter(|i| i.status != Status::Submitted)
                .filter_map(|i| {
                    chrono::TimeZone::from_local_datetime(&Local, &i.due)
                        .earliest()
                        .map(|d| d.timestamp())
                }),
        );
        tasks
    } else {
        vec![]
    };
    let exams: Vec<i64> = if p.allows(Exams, DueExam) {
        super::super::exams::mobile::cached_exams()
            .map(|b| b.rows.into_iter().filter_map(|r| r.at).collect())
            .unwrap_or_default()
    } else {
        vec![]
    };
    let quiet_until = |t: i64| {
        let at = chrono::DateTime::from_timestamp(t, 0)?
            .with_timezone(&Local)
            .naive_local();
        if !p.quiet(chrono::Timelike::hour(&at)) {
            return None;
        }
        chrono::TimeZone::from_local_datetime(&Local, &p.quiet_end(at))
            .earliest()
            .map(|d| d.timestamp())
    };
    [
        next_mark(now, &tasks, &p.task_hours, &exams, &p.exam_hours),
        held_wake(now, &tasks, &p.task_hours, quiet_until),
        held_wake(now, &exams, &p.exam_hours, quiet_until),
    ]
    .into_iter()
    .flatten()
    .min()
}

// The end of quiet hours, when they hold back a mark of something due after them.
fn held_wake(
    now: i64,
    dues: &[i64],
    hours: &std::collections::BTreeSet<i64>,
    quiet_until: impl Fn(i64) -> Option<i64>,
) -> Option<i64> {
    dues.iter()
        .flat_map(|&due| {
            let quiet_until = &quiet_until;
            hours
                .iter()
                .filter(|h| (1..=168).contains(*h))
                .filter_map(move |h| {
                    quiet_until((due - h * 3600).max(now)).filter(|&end| end < due)
                })
        })
        .min()
}

fn next_mark(
    now: i64,
    tasks: &[i64],
    task_hours: &std::collections::BTreeSet<i64>,
    exams: &[i64],
    exam_hours: &std::collections::BTreeSet<i64>,
) -> Option<i64> {
    // Same 1..=168 hour range as alerts::window, so every mark here is one the pass can send.
    let marks = |dues: &[i64], hours: &std::collections::BTreeSet<i64>| {
        dues.iter()
            .flat_map(|d| {
                hours
                    .iter()
                    .filter(|h| (1..=168).contains(*h))
                    .map(move |h| d - h * 3600)
            })
            .collect::<Vec<_>>()
    };
    marks(tasks, task_hours)
        .into_iter()
        .chain(marks(exams, exam_hours))
        .filter(|t| *t > now)
        .min()
}

#[test]
fn next_mark_is_the_nearest_future_threshold() {
    use std::collections::BTreeSet;
    let h = 3600;
    let task_hours = BTreeSet::from([1, 24]);
    let exam_hours = BTreeSet::from([2, 500]);
    // Task due in 30 h: 24 h mark at +6 h. Exam in 3 h: 2 h mark at +1 h (500 h is out of range).
    assert_eq!(
        next_mark(0, &[30 * h], &task_hours, &[3 * h], &exam_hours),
        Some(h)
    );
    // Marks already passed are skipped.
    assert_eq!(
        next_mark(2 * h, &[30 * h], &task_hours, &[3 * h], &exam_hours),
        Some(6 * h)
    );
    assert_eq!(next_mark(0, &[], &task_hours, &[], &exam_hours), None);
}

#[test]
fn a_mark_held_by_quiet_hours_wakes_when_they_end() {
    let h = 3600;
    let hours = std::collections::BTreeSet::from([24]);
    // Quiet from 23 h to 31 h of this made-up clock.
    let quiet = |t: i64| (23 * h..31 * h).contains(&t).then_some(31 * h);
    // The mark falls inside quiet hours, before and after it has passed.
    assert_eq!(held_wake(0, &[48 * h], &hours, quiet), Some(31 * h));
    assert_eq!(held_wake(25 * h, &[48 * h], &hours, quiet), Some(31 * h));
    // Passed before quiet hours began but found during them.
    assert_eq!(held_wake(23 * h, &[40 * h], &hours, quiet), Some(31 * h));
    // Due before they end, or a mark outside them.
    assert_eq!(held_wake(23 * h, &[30 * h], &hours, quiet), None);
    assert_eq!(held_wake(0, &[34 * h], &hours, quiet), None);
}
