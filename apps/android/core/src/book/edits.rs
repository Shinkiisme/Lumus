// Editing the calendar on Android, by hand or in words: the forms and cards of the desktop.
use super::*;
use crate::api::{LumusError, unix};
use crate::command::Place;
use std::sync::{Mutex, MutexGuard};

type Outcome<T> = std::result::Result<T, LumusError>;

#[derive(Clone, Copy, uniffi::Enum)]
pub enum EditKind {
    Lesson,
    Exam,
    Deadline,
    Task,
}

/// Where the school has it, when the student changed it.
#[derive(Clone, uniffi::Record)]
pub struct SchoolTime {
    pub at: i64,
    pub room: String,
}

/// One lesson, exam, deadline or task to edit. An empty id is a new task.
#[derive(Clone, uniffi::Record)]
pub struct EditForm {
    pub id: String,
    pub kind: EditKind,
    pub name: String,
    /// The course of a deadline or task, or which exam it is.
    pub about: String,
    /// "2027-01-08", or empty.
    pub day: String,
    /// "13:00", or empty.
    pub start: String,
    /// Only lessons end.
    pub end: String,
    pub room: String,
    /// From this lesson on. Only when `repeats`.
    pub lasting: bool,
    pub repeats: bool,
    pub off: bool,
    pub school: Option<SchoolTime>,
    /// The school changed it after the student did.
    pub moved: bool,
    /// Minutes before, when the student asked to be reminded of this one thing.
    pub before: Option<u32>,
}

#[derive(uniffi::Record)]
pub struct CardChange {
    pub label: String,
    /// Empty for something new.
    pub from: String,
    pub to: String,
}

#[derive(uniffi::Record)]
pub struct CommandCard {
    pub title: String,
    pub about: String,
    pub changes: Vec<CardChange>,
    pub warning: String,
    /// What the student still has to say, else empty.
    pub question: String,
    /// Answers to the question, or other ways to understand the request, for `command_pick`.
    pub choices: Vec<String>,
    /// The same as a form, for changing it by hand and saving with `command_save`.
    pub form: Option<EditForm>,
    /// Whether it can be agreed to.
    pub ready: bool,
}

#[derive(Clone, Copy, uniffi::Enum)]
pub enum CommandPlace {
    Today,
    Calendar,
    Deadlines,
    Exams,
    News,
    Courses,
    Settings,
}

// One is made per sentence, so its size does not matter.
#[allow(clippy::large_enum_variant)]
#[derive(uniffi::Enum)]
pub enum CommandAnswer {
    /// Not something Lumus carries out: ask Hỏi Lumus.
    Question,
    Look {
        card: CommandCard,
    },
    /// Saved. `undo` takes it back with `edit_undo`.
    Saved {
        text: String,
    },
    /// Do these at once, then ask `command_next`.
    Open {
        place: CommandPlace,
    },
    Dark {
        dark: bool,
    },
    Submit {
        key: String,
    },
    Files {
        course: String,
        text: String,
    },
    News {
        text: String,
    },
    Closed,
}

static TURN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static TALK: Mutex<Option<Talk>> = Mutex::new(None);
// The last edit, for "Hoàn tác".
static LAST: Mutex<Option<Undo>> = Mutex::new(None);

fn hold<T>(m: &'static Mutex<T>) -> MutexGuard<'static, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
pub(crate) fn account_changed() {
    command_forget();
    *hold(&LAST) = None;
}

// Account changes and writes take the locks in the same order. Inference
// runs outside this guard and must revalidate its epoch before publishing.
fn session() -> MutexGuard<'static, ()> {
    hold(&crate::account::LOGIN_LOCK)
}

fn now() -> NaiveDateTime {
    Local::now().naive_local()
}

fn change(edit: impl FnOnce(&mut Book) -> Result<Undo>) -> Result<Undo> {
    let _changes = adjust::mobile::lock()?;
    let _tasks = personal::lock()?;
    let old = Book::read(now())?;
    let mut new = old.clone();
    let undo = edit(&mut new)?;
    new.write(&old)?;
    exams::mobile::forget();
    Ok(undo)
}
fn save(edits: &[Edit]) -> Result<()> {
    let undo = change(|book| book.apply(edits))?;
    *hold(&LAST) = Some(undo);
    Ok(())
}

fn time(text: &str) -> Option<NaiveTime> {
    NaiveTime::parse_from_str(text, "%H:%M").ok()
}
fn shown(f: Form) -> EditForm {
    let hour = |t: Option<NaiveTime>| t.map(form::hm).unwrap_or_default();
    EditForm {
        id: f.id,
        kind: match f.kind {
            Kind::Lesson => EditKind::Lesson,
            Kind::Exam => EditKind::Exam,
            Kind::Deadline => EditKind::Deadline,
            Kind::Task => EditKind::Task,
        },
        name: f.name,
        about: f.about,
        day: f.day.map(|d| d.to_string()).unwrap_or_default(),
        start: hour(f.start),
        end: hour(f.end),
        room: f.room,
        lasting: f.lasting,
        repeats: f.repeats,
        off: f.off,
        school: f.school.map(|(day, start, _, room)| SchoolTime {
            at: unix(day.and_time(start)),
            room,
        }),
        moved: f.moved,
        before: f.before,
    }
}
// What the screen sent back, on top of the thing as it is now.
fn typed(book: &Book, f: &EditForm) -> Result<Form> {
    let base = if f.id.is_empty() {
        Form::task()
    } else {
        book.form(&f.id).ok_or(GONE)?
    };
    Ok(Form {
        name: f.name.clone(),
        about: f.about.clone(),
        day: f.day.parse().ok(),
        start: time(&f.start),
        end: time(&f.end),
        room: f.room.clone(),
        lasting: f.lasting && base.repeats,
        off: f.off,
        before: f.before,
        ..base
    })
}

/// The form of a lesson ("l:…"), exam ("x:" and its key), deadline or task ("d:site:id").
#[uniffi::export]
pub fn edit_form(id: String) -> Option<EditForm> {
    Book::read(now()).ok()?.form(&id).map(shown)
}
/// Worth knowing before saving, such as another lesson at that time. Empty when there is nothing.
#[uniffi::export]
pub fn edit_warning(form: EditForm) -> String {
    Book::read(now())
        .and_then(|book| Ok(book.warning(&typed(&book, &form)?)))
        .unwrap_or_default()
}
/// The form with the school's time and room back in it.
#[uniffi::export]
pub fn edit_school(form: EditForm) -> EditForm {
    let old = form.clone();
    Book::read(now())
        .and_then(|book| Ok(shown(book.school_form(&typed(&book, &form)?))))
        .unwrap_or(old)
}
/// Saves a form. False when nothing was changed.
#[uniffi::export]
pub fn edit_save(form: EditForm) -> Outcome<bool> {
    let _session = session();
    let book = Book::read(now())?;
    let edits = book.save_form(&typed(&book, &form)?)?;
    if !edits.is_empty() {
        save(&edits)?;
    }
    Ok(!edits.is_empty())
}
/// Takes back the last edit. False when there is none.
#[uniffi::export]
pub fn edit_undo() -> Outcome<bool> {
    let _session = session();
    undo_last()
}
fn undo_last() -> Outcome<bool> {
    let Some(undo) = hold(&LAST).take() else {
        return Ok(false);
    };
    change(|book| {
        book.undo(&undo);
        Ok(Undo::default())
    })?;
    Ok(true)
}

fn answer(talk: &mut Talk, book: &Book, answer: Answer) -> Outcome<CommandAnswer> {
    Ok(match answer {
        Answer::Question => CommandAnswer::Question,
        Answer::Problem(msg) => return Err(msg.into()),
        Answer::Look(view) => CommandAnswer::Look { card: card(*view) },
        Answer::Agreed => return agree(talk, book),
        Answer::Closed => CommandAnswer::Closed,
        Answer::Go(go) => match go {
            Go::Open(place) => CommandAnswer::Open {
                place: match place {
                    Place::Today => CommandPlace::Today,
                    Place::Calendar => CommandPlace::Calendar,
                    Place::Deadlines => CommandPlace::Deadlines,
                    Place::Exams => CommandPlace::Exams,
                    Place::News => CommandPlace::News,
                    Place::Courses => CommandPlace::Courses,
                    Place::Settings => CommandPlace::Settings,
                },
            },
            Go::Dark(dark) => CommandAnswer::Dark { dark },
            Go::Submit(key) => CommandAnswer::Submit { key },
            Go::Files { course, text } => CommandAnswer::Files { course, text },
            Go::News(text) => CommandAnswer::News { text },
            Go::Undo => CommandAnswer::Saved {
                text: if undo_last()? {
                    "Đã hoàn tác"
                } else {
                    "Chưa có gì để hoàn tác"
                }
                .into(),
            },
        },
    })
}
fn card(view: Preview) -> CommandCard {
    CommandCard {
        title: view.title.into(),
        about: view.about,
        changes: (view.changes.into_iter())
            .map(|c| CardChange {
                label: c.label,
                from: c.from,
                to: c.to,
            })
            .collect(),
        warning: view.warning,
        question: view.question.into(),
        choices: (view.choices.into_iter())
            .map(|c| match c.detail.as_str() {
                "" => c.name,
                detail => format!("{}. {detail}", c.name),
            })
            .collect(),
        ready: !view.edits.is_empty(),
        form: view.form.map(shown),
    }
}
// A card that still lacks something stays open.
fn agree(talk: &mut Talk, book: &Book) -> Outcome<CommandAnswer> {
    match talk.show(book) {
        Answer::Look(view) if !view.edits.is_empty() => {
            let before = talk.before.as_ref().ok_or(GONE)?;
            let undo = change(|book| book.apply_checked(before, &view.edits))?;
            *hold(&LAST) = Some(undo);
            talk.agreed();
            Ok(CommandAnswer::Saved { text: view.done })
        }
        other => answer(talk, book, other),
    }
}

/// Reads a sentence. With a card open it may agree, dismiss it or change a detail.
/// `open` is the id of the thing on screen, or empty.
#[uniffi::export]
pub fn command_say(text: String, open: String) -> Outcome<CommandAnswer> {
    use std::sync::atomic::Ordering::SeqCst;
    let guard = session();
    let epoch = crate::account::epoch();
    let turn = TURN.fetch_add(1, SeqCst).wrapping_add(1);
    let mut book = Book::read(now())?;
    if crate::command::about_ending(&text) {
        book.load_courses();
    }
    let mut pending = hold(&TALK).clone().unwrap_or_default();
    drop(guard);
    let heard = pending.say(&text, &book, Some(open.as_str()).filter(|o| !o.is_empty()));
    let _session = session();
    let mut talk = hold(&TALK);
    if TURN.load(SeqCst) != turn || epoch != crate::account::epoch() {
        return Err(GONE.into());
    }
    let active = talk.insert(pending);
    answer(active, &book, heard)
}
/// What the calendar itself, or the guide, says to a question. None leaves it to the chat's search.
#[uniffi::export]
pub fn chat_tell(text: String, sample: bool) -> Option<String> {
    match Book::read(now()) {
        Ok(book) if !sample => book.tell(&text),
        _ => super::how(&text),
    }
}
#[uniffi::export]
pub fn command_pick(choice: u32) -> Outcome<CommandAnswer> {
    let _session = session();
    let book = Book::read(now())?;
    let mut talk = hold(&TALK);
    let talk = talk.get_or_insert_default();
    let picked = talk.pick(choice as usize, &book);
    answer(talk, &book, picked)
}
#[uniffi::export]
pub fn command_agree() -> Outcome<CommandAnswer> {
    let _session = session();
    let book = Book::read(now())?;
    agree(hold(&TALK).get_or_insert_default(), &book)
}
/// Saves the open card as the student changed it by hand.
#[uniffi::export]
pub fn command_save(form: EditForm) -> Outcome<CommandAnswer> {
    let _session = session();
    let name = form.name.clone();
    let mut guard = hold(&TALK);
    let talk = guard.get_or_insert_default();
    let before = talk.before.as_ref().ok_or(GONE)?;
    let undo = change(|book| {
        // A form from a superseded card cannot edit a different target.
        let Answer::Look(preview) = talk.clone().show(book) else {
            return Err(GONE);
        };
        if preview.form.as_ref().is_none_or(|f| f.id != form.id) {
            return Err(GONE);
        }
        let edits = book.save_form(&typed(book, &form)?)?;
        book.apply_checked(before, &edits)
    })?;
    *hold(&LAST) = Some(undo);
    talk.agreed();
    Ok(CommandAnswer::Saved {
        text: format!("Đã lưu {name}"),
    })
}
/// The next request of the same sentence, if any.
#[uniffi::export]
pub fn command_next() -> Outcome<CommandAnswer> {
    let _session = session();
    let book = Book::read(now())?;
    let mut talk = hold(&TALK);
    let talk = talk.get_or_insert_default();
    let next = talk.show(&book);
    answer(talk, &book, next)
}
/// Drops the card on screen. Gives the next request of the same sentence, if any.
#[uniffi::export]
pub fn command_dismiss() -> Outcome<CommandAnswer> {
    let _session = session();
    let book = Book::read(now())?;
    let mut talk = hold(&TALK);
    // An answer still being read is about the card that is gone.
    TURN.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let talk = talk.get_or_insert_default();
    talk.close();
    let next = talk.show(&book);
    answer(talk, &book, next)
}
/// Drops what still waits, when no card is on screen. What was agreed to last can still be changed.
#[uniffi::export]
pub fn command_idle() {
    let mut guard = hold(&TALK);
    TURN.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    guard.get_or_insert_default().idle();
}
#[uniffi::export]
pub fn release_command_reader() -> bool {
    crate::command::release_reader()
}
/// Forgets the whole request, when the student leaves Hỏi Lumus.
#[uniffi::export]
pub fn command_forget() {
    let mut guard = hold(&TALK);
    TURN.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    *guard = None;
}

#[cfg(test)]
pub(crate) fn verify_edits() {
    let day = now().date() + chrono::Days::new(2);
    let hour = |h| NaiveTime::from_hms_opt(h, 0, 0).unwrap();
    let class = portal::Class {
        term: "1".into(),
        code: "PHY".into(),
        name: "Quang học".into(),
        group: "24_1".into(),
        kind: "LT".into(),
        room: "F102".into(),
        day: day.weekday().num_days_from_monday() as _,
        start: hour(9),
        end: hour(11),
        from: day,
        until: day + chrono::Days::new(14),
    };
    let mut data = portal::strict_load().unwrap();
    data.classes = vec![class];
    portal::save(&data).unwrap();
    let week = || portal::mobile::lessons(day.to_string(), 8);
    let id = week()[0].lessons[0].id.clone();
    let mut form = edit_form(id.clone()).unwrap();
    assert!(form.repeats && form.school.is_none());
    assert!(!edit_save(form.clone()).unwrap());
    form.day = (day + chrono::Days::new(1)).to_string();
    form.room = "E204".into();
    form.before = Some(30);
    assert!(edit_save(form).unwrap());
    let days = week();
    assert!(days[0].lessons.is_empty());
    let moved = &days[1].lessons[0];
    assert!(moved.mine && moved.id == id && moved.room.contains("E204"));
    assert_eq!(days[7].lessons.len(), 1);
    assert_eq!(edit_form(id.clone()).unwrap().before, Some(30));
    // The school's time comes back, and undo takes both back.
    assert!(edit_undo().unwrap());
    assert!(!edit_undo().unwrap());
    assert!(!week()[0].lessons[0].mine);
    assert_eq!(edit_form(id).unwrap().before, None);
    let task = EditForm {
        name: "In bài".into(),
        day: day.to_string(),
        start: "20:00".into(),
        ..shown(Form::task())
    };
    let late = EditForm {
        day: "2020-01-01".into(),
        ..task.clone()
    };
    assert!(edit_save(late).is_err());
    assert!(edit_save(task).unwrap());
    let tasks = personal::load().unwrap();
    assert!(tasks.iter().any(|t| t.item().unwrap().title == "In bài"));
    // Deleting a task stores its content in undo. A new account must never restore it.
    let key = tasks
        .iter()
        .find_map(|t| t.item().filter(|i| i.title == "In bài"))
        .unwrap()
        .completion_key();
    save(&[Edit::Delete { key }]).unwrap();
    crate::account::bump_epoch();
    assert!(!edit_undo().unwrap());
    assert_eq!(personal::load().unwrap().len(), tasks.len() - 1);
}
