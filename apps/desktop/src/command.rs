// What a student can ask Lumus to do in words. This module only reads a sentence and prepares
// cards. It changes nothing, reads no files and knows no screens, so both apps share it.
use chrono::{NaiveDate, NaiveDateTime, NaiveTime};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum Kind {
    Lesson,
    Exam,
    // Work handed in on a course site. Its deadline belongs to the course.
    Deadline,
    // The student's own task.
    Task,
}

// One thing on the student's calendar that a sentence can be about.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Thing {
    // Opaque here; the app that made it finds the thing again with it.
    pub id: String,
    pub kind: Kind,
    // The title of a deadline or task; the course of a lesson or exam.
    pub name: String,
    // Empty for a task without a course.
    pub course: String,
    // "Giữa kỳ", "Cuối kỳ", "Vấn đáp"... for an exam, else empty.
    pub label: String,
    pub date: NaiveDate,
    pub start: Option<NaiveTime>,
    pub end: Option<NaiveTime>,
    pub room: String,
    // Already handed in or ticked off.
    pub done: bool,
}

pub(crate) struct World<'a> {
    pub now: NaiveDateTime,
    pub things: &'a [Thing],
    // Every course the student takes, also those without a lesson in sight.
    pub courses: &'a [String],
    // The student's own names for courses: (what they say, the course).
    pub nicknames: &'a [(String, String)],
    // The thing the student is looking at, if any.
    pub open: Option<&'a str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum Place {
    Today,
    Calendar,
    Deadlines,
    Exams,
    News,
    Courses,
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum Act {
    MoveLesson,
    CancelLesson,
    ChangeExam,
    // A new deadline: the task's own, or the student's mark on a course deadline.
    SetDue,
    MarkDone,
    MarkUndone,
    AddTask,
    RemindBefore,
    QuietHours,
    OpenSubmit,
    GetFiles,
    FindNews,
    Undo,
    Open(Place),
    // true is dark.
    Theme(bool),
}

// What the student did not say, so the card leaves it blank and asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum Blank {
    // Which lesson, exam, deadline or task.
    Target,
    // A new day, time or room.
    Change,
    Date,
    Time,
}

// One way to understand a request.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Card {
    pub act: Act,
    // Ids of `Thing`s. Several only when the student clearly named several ("nghỉ hết thứ năm").
    pub targets: Vec<String>,
    // The new day and time, or None when it stays. QuietHours: `time` begins and `until` ends.
    pub date: Option<NaiveDate>,
    pub time: Option<NaiveTime>,
    pub until: Option<NaiveTime>,
    pub room: Option<String>,
    // From that lesson on, rather than that lesson only.
    pub lasting: bool,
    // The title of a new task, the document or the news topic.
    pub text: Option<String>,
    pub course: Option<String>,
    // How long before to remind.
    pub minutes: Option<u32>,
    pub blank: Option<Blank>,
    // 0 to 1, over all readings of the request.
    pub p: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Reply {
    // Not a request Lumus can carry out: a question for Hỏi Lumus, small talk, or "đừng đổi".
    Nothing,
    // One or two requests, each with its readings, the likeliest first (at most four).
    Cards(Vec<Vec<Card>>),
    // With a card open: "ừ", "đồng ý", "thôi", or a detail said again ("à 3 giờ cơ", "phòng khác").
    Accept,
    Dismiss,
    Change(Card),
}
// Stand-ins until the sentence reader lands.
pub(crate) fn understand(_: &str, _: &World) -> Reply {
    Reply::Nothing
}
pub(crate) fn refine(_: &str, _: &Card, _: &World) -> Reply {
    Reply::Nothing
}
