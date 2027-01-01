// What a student can change on their calendar, by hand or in words, the same in both apps.
// Everything goes through a `Book`: read it, apply edits, write the parts that changed.
use super::adjust::{self, Adjust, Lesson, edits as lesson_edits};
use super::personal::Entry;
use super::*;
use crate::agenda::{Completed, Mark, Marks};
use crate::alerts::{Flag, Preferences};
use crate::command::{Act, Blank, Card, Kind, Thing};
use chrono::NaiveTime;
use std::collections::BTreeMap;

pub(super) use lesson_edits::LessonEdit;

// Lessons further ahead than this are not offered.
const DAYS: usize = 35;
const WHOLE_HOURS: &str = "Nhắc chung cần số giờ tròn từ 1 giờ đến 7 ngày.";
fn global_hours(minutes: u32) -> Result<i64> {
    if minutes.is_multiple_of(60) && (60..=10080).contains(&minutes) {
        Ok(i64::from(minutes / 60))
    } else {
        Err(WHOLE_HOURS)
    }
}

// Before the name and keys of a course, as the target of a card.
const COURSE: &str = "c:";
const GONE: &str = "Mục này vừa thay đổi. Hãy mở lại rồi thử lần nữa.";

// What was actually displayed. Revalidate after taking the write lock.
#[derive(Clone)]
pub(crate) struct Baseline {
    rows: Vec<(String, Option<Form>, bool)>,
    prefs: Option<Preferences>,
    // A recurring edit can replace later exceptions even beyond the displayed 35 days.
    schedule: Option<(Vec<portal::Class>, Vec<Adjust>, subjects::Ended)>,
}

impl Baseline {
    fn done(book: &Book, id: &str) -> bool {
        if let Some(key) = personal_id(id) {
            return book
                .tasks
                .iter()
                .find(|t| t.id() == key)
                .and_then(Entry::item)
                .is_some_and(|t| t.status == Status::Submitted);
        }
        book.completed.contains(id)
            || book
                .items
                .iter()
                .any(|item| item.completion_key() == id && item.status == Status::Submitted)
    }

    fn capture(book: &Book, ids: &[String]) -> Self {
        Self {
            rows: ids
                .iter()
                .filter(|id| !id.starts_with(COURSE))
                .map(|id| (id.clone(), book.form(id), Self::done(book, id)))
                .collect(),
            prefs: ids.is_empty().then(|| book.prefs.clone()),
            // A one-off lesson can become recurring in the form after this snapshot.
            schedule: (ids
                .iter()
                .any(|id| id.starts_with("l:") || id.starts_with(COURSE)))
            .then(|| {
                (
                    book.classes.clone(),
                    book.changes.clone(),
                    book.ended.clone(),
                )
            }),
        }
    }
    pub(crate) fn matches(&self, book: &Book) -> bool {
        self.prefs.as_ref().is_none_or(|p| p == &book.prefs)
            && self
                .schedule
                .as_ref()
                .is_none_or(|(classes, changes, ended)| {
                    classes == &book.classes && changes == &book.changes && ended == &book.ended
                })
            && self.rows.iter().all(|(id, old, done)| {
                old.is_some() && book.form(id) == *old && Self::done(book, id) == *done
            })
    }
}

pub(crate) struct Book {
    now: NaiveDateTime,
    classes: Vec<portal::Class>,
    ended: subjects::Ended,
    changes: Vec<Adjust>,
    exams: exams::State,
    marks: Marks,
    completed: Completed,
    tasks: Vec<Entry>,
    // Work from the courses, with `marks` applied.
    items: Vec<Item>,
    prefs: Preferences,
    // Filled in only for a sentence about ending a course: this term's courses, and the one on
    // screen.
    taken: Result<Vec<subjects::Taken>>,
    here: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Edit {
    Lesson(LessonEdit),
    LessonOff {
        id: String,
        off: bool,
    },
    Exam {
        key: String,
        at: NaiveDateTime,
        room: String,
    },
    // Back to the school's time.
    ExamReset(String),
    // The deadline of an own task, or the student's mark on course work. None is the real deadline.
    Due {
        key: String,
        due: Option<NaiveDateTime>,
    },
    Done {
        key: String,
        done: bool,
    },
    Add {
        title: String,
        course: String,
        due: NaiveDateTime,
        // Minutes before, to be reminded of it.
        before: Option<u32>,
    },
    // An own task.
    Delete {
        key: String,
    },
    // One thing, or every deadline and exam.
    Remind {
        key: Option<String>,
        minutes: Option<u32>,
    },
    // Whole hours; None turns quiet hours off.
    Quiet(Option<(u32, u32)>),
    // A whole course, by its (term, code) keys.
    Course {
        keys: Vec<(String, String)>,
        ended: bool,
    },
}

// How the parts an edit touched were before.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Undo {
    changes: lesson_edits::Before,
    choices: BTreeMap<String, Option<String>>,
    marks: BTreeMap<String, Option<Mark>>,
    completed: BTreeMap<String, bool>,
    tasks: BTreeMap<u64, Option<Entry>>,
    prefs: Option<Preferences>,
    ended: Option<subjects::Ended>,
}

fn differ<K: Ord + Clone, V: PartialEq + Clone>(
    old: &BTreeMap<K, V>,
    new: &BTreeMap<K, V>,
) -> BTreeMap<K, Option<V>> {
    old.keys()
        .chain(new.keys())
        .filter(|k| old.get(k) != new.get(k))
        .map(|k| (k.clone(), old.get(k).cloned()))
        .collect()
}
fn put<K: Ord + Clone, V: Clone>(map: &mut BTreeMap<K, V>, before: &BTreeMap<K, Option<V>>) {
    for (k, v) in before {
        match v {
            Some(v) => map.insert(k.clone(), v.clone()),
            None => map.remove(k),
        };
    }
}

impl Clone for Book {
    fn clone(&self) -> Self {
        Self {
            now: self.now,
            classes: self.classes.clone(),
            ended: self.ended.clone(),
            changes: self.changes.clone(),
            exams: self.exams.copy(),
            marks: self.marks.clone(),
            completed: self.completed.clone(),
            tasks: self.tasks.clone(),
            items: self.items.clone(),
            prefs: self.prefs.clone(),
            taken: self.taken.clone(),
            here: self.here.clone(),
        }
    }
}

impl Book {
    // From the saved files. The caller holds the locks when it means to write.
    pub(crate) fn read(now: NaiveDateTime) -> Result<Self> {
        let studies = Studies::saved();
        let portal = portal::strict_load()?;
        let changes = adjust::strict_load()?;
        let sites = crate::synced_sites(&studies, &crate::saved_off());
        let marks = crate::agenda::marks()?;
        let mut items = saved_items();
        items.retain(|i| i.site == crate::agenda::CLASSROOM || sites.contains(&i.site));
        crate::agenda::aim(&mut items, &marks, now);
        Ok(Self {
            now,
            exams: exams::saved(&studies, &sites, &portal, &changes)?,
            classes: portal.classes,
            ended: subjects::Ended::load()?,
            changes,
            marks,
            completed: crate::agenda::completed()?,
            tasks: personal::load()?,
            items,
            prefs: Preferences::load()?,
            taken: Err(subjects::NO_LIST),
            here: None,
        })
    }

    pub(crate) fn apply_checked(&mut self, before: &Baseline, edits: &[Edit]) -> Result<Undo> {
        if !before.matches(self) {
            return Err(GONE);
        }
        self.apply(edits)
    }
    // Applies edits together: all of them, or none.
    pub(crate) fn apply(&mut self, edits: &[Edit]) -> Result<Undo> {
        let old = self.clone();
        for edit in edits {
            if let Err(e) = self.one(edit) {
                *self = old;
                return Err(e);
            }
        }
        self.settle();
        Ok(self.since(&old))
    }
    fn settle(&mut self) {
        crate::agenda::aim(&mut self.items, &self.marks, self.now);
        self.items.sort_by_key(Item::cursor);
    }
    fn since(&self, old: &Self) -> Undo {
        let tasks = |list: &[Entry]| -> BTreeMap<u64, Entry> {
            list.iter().map(|e| (e.id(), e.clone())).collect()
        };
        Undo {
            changes: lesson_edits::compare(&old.changes, &self.changes),
            choices: differ(old.exams.choices(), self.exams.choices()),
            marks: differ(&old.marks, &self.marks),
            completed: old
                .completed
                .symmetric_difference(&self.completed)
                .map(|k| (k.clone(), old.completed.contains(k)))
                .collect(),
            tasks: differ(&tasks(&old.tasks), &tasks(&self.tasks)),
            prefs: (old.prefs != self.prefs).then(|| old.prefs.clone()),
            ended: (old.ended != self.ended).then(|| old.ended.clone()),
        }
    }
    pub(crate) fn undo(&mut self, undo: &Undo) {
        lesson_edits::restore(&mut self.changes, &undo.changes);
        put(self.exams.choices_mut(), &undo.choices);
        put(&mut self.marks, &undo.marks);
        for (key, done) in &undo.completed {
            if *done {
                self.completed.insert(key.clone());
            } else {
                self.completed.remove(key);
            }
        }
        for (id, before) in &undo.tasks {
            self.tasks.retain(|e| e.id() != *id);
            self.tasks.extend(before.clone());
        }
        if let Some(prefs) = &undo.prefs {
            self.prefs = prefs.clone();
        }
        if let Some(ended) = &undo.ended {
            self.ended = ended.clone();
        }
        self.settle();
    }
    // Saves what differs from `old`, each part in its own file.
    pub(crate) fn write(&self, old: &Self) -> Result<()> {
        let undo = self.since(old);
        if !undo.changes.is_empty() {
            adjust::try_save(&self.changes)?;
        }
        for key in undo.choices.keys() {
            exams::save_choice(key, self.exams.choice(key).map(String::as_str))?;
        }
        if !undo.marks.is_empty() {
            crate::agenda::save_marks(&self.marks)?;
        }
        for (key, was) in undo.completed {
            crate::agenda::set_completed(key, !was)?;
        }
        if !undo.tasks.is_empty() {
            // A synced calendar must not bring a deleted task back, unless it was undone.
            for id in undo.tasks.keys() {
                personal::set_removed(*id, self.tasks.iter().all(|e| e.id() != *id))?;
            }
            personal::save(&self.tasks)?;
        }
        if undo.prefs.is_some() {
            self.prefs.save()?;
        }
        if undo.ended.is_some() {
            self.ended.save_since(&old.ended)?;
        }
        Ok(())
    }

    // What a sentence about ending courses needs: this term's courses when they are already
    // loaded, and the one whose page is open.
    #[cfg(not(lumus_mobile))]
    pub(super) fn about_courses(
        &mut self,
        known: Option<Vec<subjects::Taken>>,
        here: Option<String>,
    ) {
        self.taken = known.ok_or(subjects::NO_LIST);
        self.here = here;
    }
    pub(crate) fn load_courses(&mut self) {
        if self.taken.is_err() {
            self.taken = subjects::load_taken(self.now, &self.classes);
        }
    }
    fn one(&mut self, edit: &Edit) -> Result<()> {
        match edit {
            Edit::Lesson(e) => lesson_edits::edit(&mut self.changes, &self.classes, e),
            Edit::LessonOff { id, off } => {
                lesson_edits::set_off(&mut self.changes, &self.classes, id, *off)
            }
            Edit::Exam { key, at, room } => {
                if *at <= self.now {
                    return Err("Giờ thi phải ở trong tương lai.");
                }
                let choice = self.exams.own_choice(key, *at, room)?;
                self.exams.choose(key, choice);
                Ok(())
            }
            Edit::ExamReset(key) => {
                let choice = self.exams.school_choice(key);
                self.exams.choose(key, choice);
                Ok(())
            }
            Edit::Due { key, due } => match personal_id(key) {
                Some(id) => {
                    let due = due.ok_or(GONE)?;
                    self.task(id)?.set_due(due);
                    Ok(())
                }
                None => {
                    let real = self
                        .items
                        .iter()
                        .find(|i| i.completion_key() == *key)
                        .map(Item::real_due)
                        .ok_or(GONE)?;
                    if due.is_some_and(|due| due <= self.now) {
                        return Err("Mốc của bạn phải ở trong tương lai.");
                    }
                    let due = due.filter(|due| *due != real);
                    self.mark(key, |m| {
                        m.due = due;
                        m.was = due.map(|_| real);
                    });
                    Ok(())
                }
            },
            Edit::Done { key, done } => {
                if let Some(id) = personal_id(key) {
                    self.task(id)?.set_done(*done);
                } else if *done {
                    self.completed.insert(key.clone());
                } else {
                    self.completed.remove(key);
                }
                Ok(())
            }
            Edit::Add {
                title,
                course,
                due,
                before,
            } => {
                if title.trim().is_empty() {
                    return Err("Nhập tên việc.");
                }
                if *due <= self.now {
                    return Err("Hạn của việc phải ở trong tương lai.");
                }
                let entry = Entry::new(title, course, *due);
                let key = format!("d:personal:{}", entry.id());
                self.tasks.push(entry);
                match before {
                    Some(_) => self.one(&Edit::Remind {
                        key: Some(key),
                        minutes: *before,
                    }),
                    None => Ok(()),
                }
            }
            Edit::Delete { key } => {
                let id = personal_id(key).ok_or(GONE)?;
                self.task(id)?;
                self.tasks.retain(|e| e.id() != id);
                self.marks.remove(key);
                Ok(())
            }
            Edit::Remind {
                key: Some(key),
                minutes,
            } => {
                if minutes.is_some_and(|m| !(5..=7 * 24 * 60).contains(&m)) {
                    return Err("Lumus nhắc được từ 5 phút đến 7 ngày trước.");
                }
                self.mark(key, |m| m.before = *minutes);
                Ok(())
            }
            Edit::Remind { key: None, minutes } => {
                let hours = global_hours(minutes.ok_or(WHOLE_HOURS)?)?;
                self.prefs.task_hours.insert(hours);
                self.prefs.exam_hours.insert(hours);
                self.prefs.flags.extend([
                    Flag::Enabled,
                    Flag::Deadline,
                    Flag::DueTask,
                    Flag::Exams,
                    Flag::DueExam,
                ]);
                Ok(())
            }
            Edit::Quiet(Some((start, end))) => {
                if *start > 23 || *end > 23 || start == end {
                    return Err("Chọn giờ bắt đầu và giờ kết thúc khác nhau.");
                }
                (self.prefs.start, self.prefs.end) = (*start, *end);
                self.prefs.flags.insert(Flag::Quiet);
                Ok(())
            }
            Edit::Quiet(None) => {
                self.prefs.flags.remove(&Flag::Quiet);
                Ok(())
            }
            // Only in memory; `write` saves it.
            Edit::Course { keys, ended } => self.ended.set_all(keys, *ended, self.now.date(), true),
        }
    }
    fn task(&mut self, id: u64) -> Result<&mut Entry> {
        self.tasks.iter_mut().find(|e| e.id() == id).ok_or(GONE)
    }
    fn mark(&mut self, key: &str, set: impl FnOnce(&mut Mark)) {
        let mark = self.marks.entry(key.to_owned()).or_default();
        set(mark);
        if *mark == Mark::default() {
            self.marks.remove(key);
        }
    }

    fn lessons(&self, day: NaiveDate) -> Vec<Lesson<'_>> {
        adjust::lessons(&self.classes, &self.changes, day, &self.ended)
    }
    // Everything a sentence can be about.
    pub(crate) fn things(&self) -> Vec<Thing> {
        let mut list = vec![];
        for day in self.now.date().iter_days().take(DAYS) {
            for l in self.lessons(day) {
                if day.and_time(l.end) <= self.now {
                    continue;
                }
                list.push(Thing {
                    id: format!("l:{}", l.id),
                    kind: Kind::Lesson,
                    name: l.name.into(),
                    course: l.name.into(),
                    label: String::new(),
                    date: day,
                    start: Some(l.start),
                    end: Some(l.end),
                    room: portal::room_name(l.room).into(),
                    done: l.off,
                });
            }
        }
        for e in self.exams.listed(self.now) {
            list.push(Thing {
                id: format!("x:{}", e.key),
                kind: Kind::Exam,
                name: e.name.clone(),
                course: e.name,
                label: e.kind,
                date: e.at.date(),
                start: Some(e.at.time()),
                end: None,
                room: e.place,
                done: false,
            });
        }
        let own: Vec<Item> = self.tasks.iter().filter_map(Entry::item).collect();
        let since = self.now - chrono::Days::new(14);
        for i in self.items.iter().chain(&own).filter(|i| i.due >= since) {
            let key = i.completion_key();
            list.push(Thing {
                kind: if i.site == crate::agenda::PERSONAL {
                    Kind::Task
                } else {
                    Kind::Deadline
                },
                name: i.title.clone(),
                course: i.course.clone(),
                label: String::new(),
                date: i.due.date(),
                start: Some(i.due.time()),
                end: None,
                room: String::new(),
                done: i.status == Status::Submitted || self.completed.contains(&key),
                id: key,
            });
        }
        list
    }
}

fn personal_id(key: &str) -> Option<u64> {
    key.strip_prefix("d:personal:")?.parse().ok()
}
fn saved_items() -> Vec<Item> {
    let mut items = fs::read(platform::data_dir().join(reminders::SAVED_ITEMS))
        .ok()
        .and_then(|bytes| crate::agenda::unpack(&bytes))
        .map(|(_, items)| items)
        .unwrap_or_default();
    items.extend(crate::classroom::rows());
    items
}

#[path = "edit_form.rs"]
mod form;
pub(crate) use form::{Choice, Form, Preview};
#[path = "edit_alerts.rs"]
mod alerts;
pub(crate) use alerts::alerts;
#[cfg(lumus_mobile)]
pub(crate) use alerts::next;
#[path = "how.rs"]
mod how;
#[path = "tell.rs"]
mod tell;
#[cfg(lumus_mobile)]
pub(crate) use how::how;
#[path = "talk.rs"]
mod talk;
pub(crate) use talk::{Answer, Go, Talk};
#[cfg(not(lumus_mobile))]
#[path = "edit_app.rs"]
mod app;
// Android shows its own forms and cards through plain calls.
#[cfg(lumus_mobile)]
#[path = "../../android/core/src/book/edits.rs"]
pub(crate) mod mobile;

#[cfg(test)]
#[path = "edits_tests.rs"]
mod tests;
