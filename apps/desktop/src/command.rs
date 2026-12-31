// What a student can ask Lumus to do in words. This module only reads a sentence and prepares
// cards. It changes nothing, reads no files and knows no screens, so both apps share it.
use crate::agenda::normalize as flat;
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

macro_rules! re {
    ($pattern:expr) => {{
        static RE: std::sync::LazyLock<regex_lite::Regex> =
            std::sync::LazyLock::new(|| regex_lite::Regex::new(&$pattern).unwrap());
        &*RE
    }};
}

#[path = "command/follow.rs"]
mod follow;
#[path = "command/matching.rs"]
mod matching;
#[path = "command/model.rs"]
mod model;
#[path = "command/rank.rs"]
mod rank;
#[path = "command/read.rs"]
mod read;
#[cfg(test)]
#[path = "command/tests.rs"]
mod tests;

impl Act {
    fn from_label(s: &str) -> Option<Self> {
        use Act::*;
        Some(match s {
            "move_lesson" => MoveLesson,
            "cancel_lesson" => CancelLesson,
            "change_exam" => ChangeExam,
            "set_due" => SetDue,
            "mark_done" => MarkDone,
            "mark_undone" => MarkUndone,
            "add_task" => AddTask,
            "remind_before" => RemindBefore,
            "quiet_hours" => QuietHours,
            "open_submit" => OpenSubmit,
            "get_files" => GetFiles,
            "find_news" => FindNews,
            "undo" => Undo,
            "open_today" => Open(Place::Today),
            "open_calendar" => Open(Place::Calendar),
            "open_deadlines" => Open(Place::Deadlines),
            "open_exams" => Open(Place::Exams),
            "open_news" => Open(Place::News),
            "open_courses" => Open(Place::Courses),
            "open_settings" => Open(Place::Settings),
            "theme_dark" => Theme(true),
            "theme_light" => Theme(false),
            _ => return None,
        })
    }
}

impl Card {
    fn new(act: Act) -> Self {
        Self {
            act,
            targets: vec![],
            date: None,
            time: None,
            until: None,
            room: None,
            lasting: false,
            text: None,
            course: None,
            minutes: None,
            blank: None,
            p: 0.,
        }
    }
    fn change_missing(&self) -> Option<Blank> {
        match self.act {
            Act::MoveLesson | Act::ChangeExam
                if self.date.is_none() && self.time.is_none() && self.room.is_none() =>
            {
                Some(Blank::Change)
            }
            Act::SetDue if self.date.is_none() && self.time.is_none() => Some(Blank::Date),
            Act::QuietHours if self.time.is_none() => Some(Blank::Time),
            Act::RemindBefore if self.minutes.is_none() => Some(Blank::Time),
            _ => None,
        }
    }
}

fn available(x: &Thing, world: &World) -> bool {
    x.kind != Kind::Lesson
        || x.date > world.now.date()
        || (x.date == world.now.date() && x.end.is_none_or(|t| t > world.now.time()))
}

fn question(f: &str) -> bool {
    let end = re!(
        r"\b(may gio|khi nao|luc nao|bao gio|the nao|tai sao|sao|la gi|hay la|hay van|phai khong|dung khong|chua|chua ta|vay ta|khong ta)(?: (?:v|vay|ta|nhi|a|ha|z|the|ban|lumus))?$"
    );
    f.contains('?') || end.is_match(f)
}

fn one(
    words: &[String],
    f: &[String],
    stops: &[usize],
    world: &World,
    tags: &model::Tags,
    first: Option<Act>,
) -> Vec<Card> {
    let mut scores = model::classify(f, &tags.labels);
    let (label, p) = model::top(&scores);
    if (model::silent(label) || p < 0.6)
        && let Some(a) = first
        && !matches!(a, Act::Open(_) | Act::Theme(_))
        && scores.iter().any(|x| Act::from_label(x.0) == Some(a))
    {
        for (name, p) in &mut scores {
            *p = 0.35 * *p
                + if Act::from_label(name) == Some(a) {
                    0.65
                } else {
                    0.
                }
        }
    }
    let text = f.join(" ");
    let top = model::top(&scores).0;
    let mut boost = |label: &str, factor: f64| {
        if let Some((_, p)) = scores.iter_mut().find(|x| x.0 == label) {
            *p *= factor;
            model::rescale(&mut scores);
        }
    };
    let negation = re!(
        r"\b(dung|khong co chuyen|chang co|thoi khoi|khoi can|khoi phai|khong can|k can|ko can|khoi (?:dat|doi|nhac|mo|tai|luu|bat|tat|them|chuyen|hen))\b"
    );
    let exception = re!(
        r"\bdung (?:de|quen|co quen)|\bma\b|\bchi\b|chu khong phai|moi dung|dung (?:roi|hen|r)\b"
    );
    if negation.is_match(&text)
        && !exception.is_match(&text)
        && !matches!(top, "mark_undone" | "cancel_lesson")
        && (top != "quiet_hours" || re!("dung (?:cai|dat|bat)").is_match(&text))
    {
        boost("none", 150.);
    }
    let polite = re!(
        r"\b(giup|gium|ho|voi|nha|nhe|di|dum)\b(?: \?)?$|\b(giup|gium|dum|cho) (?:minh|toi|tui|t|em|m)\b"
    );
    if question(&text) && !polite.is_match(&text) {
        boost("question", 12.);
    }
    if model::silent(model::top(&scores).0) {
        return vec![];
    }
    rank::rank(words, f, stops, world, tags, scores)
}

pub(crate) fn understand(text: &str, world: &World) -> Reply {
    let (words, stops) = read::tokens(text);
    if words.is_empty() {
        return Reply::Nothing;
    }
    let f: Vec<_> = words.iter().map(|w| flat(w)).collect();
    let tags = model::tag(&words, &f, world);
    if !re!(r"\b(nham|lon|xin loi|moi dung)\b").is_match(&f.join(" "))
        && let Some(k) = model::split(&f, &tags.labels, &stops)
    {
        let left = one(
            &words[..k],
            &f[..k],
            &stops,
            world,
            &model::tag(&words[..k], &f[..k], world),
            None,
        );
        if let Some(first) = left.first() {
            let mut j = k;
            while words.len() - j > 2 && model::join(&f[j]) {
                j += 1
            }
            let right = one(
                &words[j..],
                &f[j..],
                &[],
                world,
                &model::tag(&words[j..], &f[j..], world),
                Some(first.act),
            );
            if !right.is_empty() {
                return Reply::Cards(vec![left, right]);
            }
        }
    }
    let cards = one(&words, &f, &stops, world, &tags, None);
    if cards.is_empty() {
        Reply::Nothing
    } else {
        Reply::Cards(vec![cards])
    }
}

pub(crate) fn refine(text: &str, card: &Card, world: &World) -> Reply {
    follow::refine(text, card, world)
}
