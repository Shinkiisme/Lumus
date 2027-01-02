// What a student can ask Lumus to do in words. This module only reads a sentence and prepares
// cards. It changes nothing, reads no files and knows no screens, so both apps share it.
use crate::agenda::normalize as flat;
use chrono::{NaiveDate, NaiveDateTime, NaiveTime};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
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
    // Only the student's own tasks can go.
    Delete,
    AddTask,
    RemindBefore,
    QuietHours,
    // Whole courses; their lessons leave the calendar, or come back.
    EndCourse,
    ReopenCourse,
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
    // Minutes later than each of several things is now; earlier below zero.
    pub shift: Option<i64>,
    pub room: Option<String>,
    // From that lesson on, rather than that lesson only.
    pub lasting: bool,
    // The title of a new task, the document or the news topic.
    pub text: Option<String>,
    pub course: Option<String>,
    // How long before to remind; of a new task too.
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
    Ways(Vec<Way>),
    Problem(&'static str),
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
pub(crate) use re;

#[path = "command/ask.rs"]
mod ask;
#[path = "command/e5.rs"]
mod e5;
#[cfg(lumus_mobile)]
pub(crate) use e5::release_reader;
#[path = "command/ending.rs"]
mod ending;
pub(crate) use ending::{Which, about_ending, ending};
#[path = "command/follow.rs"]
mod follow;
#[path = "command/matching.rs"]
mod matching;
#[path = "command/plan.rs"]
mod plan;
#[path = "command/read.rs"]
mod read;
#[path = "command/refuse.rs"]
mod refuse;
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
            "delete" => Delete,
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

impl Act {
    // Whether this can be done to what the other card is about.
    fn about(self, card: &Card, world: &World) -> bool {
        let kind = |id: &String| world.things.iter().find(|x| x.id == *id).map(|x| x.kind);
        let kinds: &[_] = match self {
            Act::RemindBefore => &[Kind::Lesson, Kind::Exam, Kind::Deadline, Kind::Task],
            Act::MoveLesson | Act::CancelLesson => &[Kind::Lesson],
            Act::ChangeExam => &[Kind::Exam],
            Act::OpenSubmit => &[Kind::Deadline],
            Act::Delete => &[Kind::Task],
            Act::SetDue | Act::MarkDone | Act::MarkUndone => &[Kind::Deadline, Kind::Task],
            _ => &[],
        };
        (card.targets.first().and_then(kind)).is_some_and(|k| kinds.contains(&k))
    }
}

impl Card {
    pub(crate) fn new(act: Act) -> Self {
        Self {
            act,
            targets: vec![],
            date: None,
            time: None,
            until: None,
            shift: None,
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
                if self.date.is_none()
                    && self.time.is_none()
                    && self.room.is_none()
                    && self.shift.is_none() =>
            {
                Some(Blank::Change)
            }
            Act::SetDue if self.date.is_none() && self.time.is_none() && self.shift.is_none() => {
                Some(Blank::Date)
            }
            Act::QuietHours if self.time.is_none() => Some(Blank::Time),
            Act::RemindBefore if self.minutes.is_none() => Some(Blank::Time),
            _ => None,
        }
    }
}

fn available(x: &Thing, world: &World) -> bool {
    x.kind != Kind::Lesson
        || world.open == Some(&x.id)
        || x.date > world.now.date()
        || (x.date == world.now.date() && x.end.is_none_or(|t| t > world.now.time()))
}

fn question(f: &str) -> bool {
    let end = re!(
        r"\b(may gio|khi nao|luc nao|bao gio|the nao|tai sao|sao|la gi|hay la|hay van|(?:phai|dung) (?:khong|ko|k|hong|hok)|chua|chua ta|vay ta|khong ta)(?: (?:v|vay|day|ta|nhi|a|ha|z|the|ban|lumus))?$"
    );
    f.contains('?') || end.is_match(f)
}

// Things done elsewhere or with other people: "chuyển slide sang pdf", "nhắn thầy xin vô trễ".
fn outside(words: &[String], f: &str) -> bool {
    let elsewhere = re!(
        r"\b(?:qua|sang|thanh|len|vao|ra|bang|cho|link|file|phong) (?:\w+ )?(?:pdf|word|excel|zip|drive|google calendar|gg calendar|zalo|messenger|mess|facebook|fb|gmail|email|notion|discord)\b|\b(?:link|phong) (?:meet|zoom)\b"
    );
    if re!(r"\bmat khau\b|\bdoan de\b|\bdich (?:cau|doan|bai|sang tieng|giup|ho)\b").is_match(f) {
        return true;
    }
    // "Nhắc mình up slide lên drive" is a task all the same.
    if re!(r"^(?:\w+ ){0,4}(?:them|ghi|tao viec|nhac|note|nho)\b|\b(?:xong|roi)\b|^(?:\w+ ){0,2}(?:tim|kiem|xem|coi|loc)\b").is_match(f) {
        return false;
    }
    let asked = re!(r"\b(?:giup|gium|dum|ho|cho (?:minh|toi|tui|t|em|m))\b");
    let start = &words[..words.len().min(4)];
    let talk = start
        .iter()
        .position(|w| refuse::is(w, "nhắn gọi nói xin gửi mail email hỏi"));
    let person = |w: &String| refuse::is(w, "thầy cô gv trưởng trường khoa mẹ admin nhóm lớp vụ");
    let told = talk.is_some_and(|i| {
        !start[..i].iter().any(|w| refuse::verb(w))
            && (refuse::is(&words[i], "nhắn gửi mail email")
                || asked.is_match(f)
                || re!(r"\b(?:xin|la|rang|hoi)\b").is_match(f))
            && (words.get(i + 1).is_some_and(person)
                || words[i + 1..]
                    .windows(2)
                    .any(|w| refuse::is(&w[0], "cho với phòng lớp") && person(&w[1])))
    });
    let chore = re!(
        r"^(?:\w+ ){0,3}(?:kiem tra (?:chinh ta|loi)|soat loi|tom (?:tat|gon|luoc)|dang k[yi] (?:hoc|mon|lop|tin)|phuc khao|rut (?:hoc phan|mon|lop)|(?:huy|doi) (?:hoc phan|dang k[yi])|mua ve|dat (?:mua|do an|com)|dat (?:\w+ ){0,4}(?:ve|xe|ban|phong (?:hoc|hop|tu hoc))|dong (?:tien|hoc phi)|giai (?:bai|giup|ho|gium)|dich (?:bai|giup|ho)|viet (?:giup|ho|gium|bai|bao cao|luan))\b|\b(?:danh dau|cho|dat) (?:\w+ ){0,8}(?:mon|hoc phan) (?:\w+ ){0,6}ket thuc\b|^(?:\w+ ){0,2}ket thuc (?:\w+ ){0,3}(?:mon|hoc phan)\b|^(?:(?:u|o|nho|ban|lumus|em) ){0,2}(?:nop|lam) (?:\w+ ){1,6}(?:ho|gium|giup|dum)\b"
    );
    elsewhere.is_match(f)
        && !re!(
            r"\b(?:hoc|thi|day) (?:qua|tren|bang) (?:zalo|mess|messenger|facebook|fb|discord)\b"
        )
        .is_match(f)
        || told
        || chore.is_match(f) && !re!(r"\blam on\b").is_match(f)
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Way {
    pub cards: Vec<Card>,
    pub p: f64,
}

// "Dời giúp mình được không?" asks for it to be done.
fn polite(original: &[String]) -> bool {
    let said = flat(&original.join(" "));
    re!(
        r"\b(?:duoc|dc|dk) (?:khong|ko|k|kh|hong|hok|hem|hk|chu)(?: (?:v|vay|z|nhi|a|ta|ban|lumus|nha|nhe|oi|\?))*$"
    )
    .is_match(&said)
        && (refuse::acts(original)
            || re!(r"\b(?:giup|gium|dum|ho|nho|phien)\b|^(?:(?:ban|oi|lumus) )*(?:bo|de|xep|kiem|dua|cho)\b|\bxin xem\b")
                .is_match(&said))
}

pub(crate) fn understand(text: &str, world: &World) -> Reply {
    let (words, stops) = read::tokens(text);
    if words.is_empty() {
        return Reply::Nothing;
    }
    let original = words.clone();
    let clean;
    let mut hush = false;
    let request = match refuse::listen(words, stops, world) {
        refuse::Said::Refused => return Reply::Nothing,
        refuse::Said::Hush => {
            hush = true;
            text
        }
        refuse::Said::Words(words, stops) if words != original => {
            clean = (words.iter().enumerate())
                .map(|(i, w)| {
                    format!(
                        "{w}{}",
                        if i > 0 && stops.contains(&(i + 1)) {
                            ","
                        } else {
                            ""
                        }
                    )
                })
                .collect::<Vec<_>>()
                .join(" ");
            &clean
        }
        _ => text,
    };
    let f = flat(request);
    let asked = question(&f) && !polite(&original);
    if outside(&original, &f) || asked {
        return Reply::Nothing;
    }
    if world.open.is_none() && re!(r"^(?:a|y|nham) [0-9]").is_match(&f) && !refuse::acts(&original)
    {
        return Reply::Nothing;
    }
    e5::understand(request, world, hush)
}

// Whether the sentence has a word for something Lumus can do.
pub(crate) fn names_an_action(text: &str) -> bool {
    refuse::acts(&read::tokens(text).0)
}

// The courses a sentence names, and the ids of the work it names, the surest first.
pub(crate) fn named(text: &str, world: &World) -> (Vec<String>, Vec<String>) {
    let words: Vec<_> = (read::tokens(text).0.iter()).map(|w| flat(w)).collect();
    let mut hits = matching::courses(&words, world);
    hits.sort_by(|a, b| b.score.total_cmp(&a.score));
    let best = hits.first().map_or(0., |h| h.score);
    let mut courses = vec![];
    // One word that means more than the course: "anh bạn", "lý do".
    let vague = |h: &matching::Course| {
        h.score <= 0.65 && (h.score < 0.6 || ["anh", "ly", "li"].contains(&&*words[h.span.start]))
    };
    for hit in hits.iter().filter(|h| !vague(h) && h.score > best - 0.2) {
        if !courses.iter().any(|c| c == hit.name) {
            courses.push(hit.name.to_owned());
        }
    }
    let mut items: Vec<_> = (matching::items(&words, world).0.into_iter())
        .filter(|(_, score)| *score > 0.49)
        .collect();
    items.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
    let top = items.first().map_or(0., |i| i.1);
    items.retain(|i| i.1 > top - 0.05);
    (courses, items.into_iter().map(|i| i.0.to_owned()).collect())
}

// "Thôi bỏ hết", with several requests waiting.
pub(crate) fn drops_all(text: &str) -> bool {
    re!(
        r"^(?:(?:a|ma|khoan) )*(?:thoi|bo|huy|khoi|dep)(?: \w+){0,3} (?:het|tat ca|ca (?:hai|ba|2|3))(?: (?:di|nha|nhe|luon|a|may cai (?:do|nay)))*$"
    )
    .is_match(&flat(&read::tokens(text).0.join(" ")))
}

pub(crate) fn refine(text: &str, card: &Card, world: &World) -> Reply {
    follow::refine(text, card, world)
}
