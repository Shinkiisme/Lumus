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
#[path = "command/e5.rs"]
mod e5;
#[path = "command/plan.rs"]
mod plan;
#[path = "command/matching.rs"]
mod matching;
#[path = "command/model.rs"]
mod model;
#[path = "command/rank.rs"]
mod rank;
#[path = "command/read.rs"]
mod read;
#[path = "command/refuse.rs"]
mod refuse;
#[path = "command/several.rs"]
mod several;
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
    fn new(act: Act) -> Self {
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
        r"^(?:\w+ ){0,3}(?:kiem tra (?:chinh ta|loi)|soat loi|tom (?:tat|gon|luoc)|dang k[yi] (?:hoc|mon|lop|tin)|phuc khao|rut (?:hoc phan|mon|lop)|(?:huy|doi) (?:hoc phan|dang k[yi])|mua ve|dat (?:mua|do an|com)|dat (?:\w+ ){0,4}(?:ve|xe|ban|phong (?:hoc|hop|tu hoc))|dong (?:tien|hoc phi)|giai (?:bai|giup|ho|gium)|dich (?:bai|giup|ho)|viet (?:giup|ho|gium|bai|bao cao|luan))\b|^(?:(?:u|o|nho|ban|lumus|em) ){0,2}(?:nop|lam) (?:\w+ ){1,6}(?:ho|gium|giup|dum)\b"
    );
    elsewhere.is_match(f)
        && !re!(
            r"\b(?:hoc|thi|day) (?:qua|tren|bang) (?:zalo|mess|messenger|facebook|fb|discord)\b"
        )
        .is_match(f)
        || told
        || chore.is_match(f) && !re!(r"\blam on\b").is_match(f)
}

fn taken_back(words: &[String], f: &[String], stops: &[usize], world: &World) -> Vec<bool> {
    let mut gone = vec![false; words.len()];
    if let Some(i) = read::again(words, stops) {
        for k in i.saturating_sub(1)..(i + 2).min(words.len()) {
            gone[k] = refuse::is(
                &words[k],
                "à ờ ơ í ý mà không phải nhầm lộn quên thôi khoan ủa xin lỗi",
            )
        }
    }
    for i in 0..words.len().saturating_sub(2) {
        if !refuse::is(&words[i], "không ko k hông hong hổng hok") || f[i + 1] != "phai" {
            continue;
        }
        let end = (stops.iter().copied())
            .find(|&s| s > i)
            .unwrap_or(words.len())
            .min(i + 6);
        let part = f[i + 2..end].join(" ");
        if read::detail(&part, world.now.date()) || part.starts_with(|c: char| c.is_ascii_digit()) {
            let from = if i > 0 && matches!(f[i - 1].as_str(), "chu" | "ma") {
                i - 1
            } else {
                i
            };
            gone[from..end].fill(true)
        }
    }
    if gone.iter().all(|x| *x) {
        vec![false; words.len()]
    } else {
        gone
    }
}

fn one(
    words: &[String],
    f: &[String],
    stops: &[usize],
    world: &World,
    tags: &model::Tags,
    first: Option<Act>,
) -> Vec<Card> {
    // What is taken back is not what is asked for: "à nhầm", "chứ không phải 28".
    let gone = taken_back(words, f, stops, world);
    let left = |i: &usize| !gone[*i];
    let (g, l): (Vec<_>, Vec<_>) = (0..f.len())
        .filter(left)
        .map(|i| (f[i].clone(), tags.labels[i]))
        .unzip();
    let mut scores = model::classify(&g, &l);
    let is_screen = |l| matches!(Act::from_label(l), Some(Act::Open(_) | Act::Theme(_)));
    // "Vào tin tức, à khoan, vào môn học": the last screen said is the one.
    if let Some(i) = read::again(words, stops).filter(|i| f.len() - i > 2)
        && let (label, p) = model::top(&scores)
        && p > 0.3
        && is_screen(label)
    {
        let last = model::classify(&f[i + 1..], &tags.labels[i + 1..]);
        if is_screen(model::top(&last).0) && model::top(&last).1 > 0.5 {
            scores = last
        }
    }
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
    let mut boost = |label: &str, factor: f64| {
        if let Some((_, p)) = scores.iter_mut().find(|x| x.0 == label) {
            *p *= factor;
            model::rescale(&mut scores);
        }
    };
    // "Lab 3 chưa nộp đâu" is news about work that is ticked off, and nothing to do about other work.
    if re!(r"\bchua (?:duoc )?(?:nop|xong|lam)\b").is_match(&text) {
        let said = matching::items(f, world).0;
        let score = |x: &&Thing| said.get(x.id.as_str()).copied().unwrap_or_default();
        let best = (world.things.iter()).max_by(|a, b| score(a).total_cmp(&score(b)));
        if best.is_some_and(|x| x.done && score(&x) > 0.25) {
            boost("mark_undone", 50.);
        }
    }
    let polite = re!(
        r"\b(giup|gium|ho|voi|nha|nhe|di|dum)\b(?: \?)?$|\b(giup|gium|dum|cho) (?:minh|toi|tui|t|em|m)\b|\b(?:giup|cho|nhac|bao)\b.*\bduoc (?:khong|ko|k|hong|hok)(?: \?)?$"
    );
    let either = re!(
        r"^may gio\b|\b(?:hoc|co|con|thi|duoc|nop) may (?:mon|tiet|buoi|bai|cai|lop|ngay|ca)\b|^(?:neu|gia su|lo) .*\b(?:may|nao|sao|gi|k|khong|ko|hong)\b|\bla .+ hay (?:la )?\w+|\bco (?:huy|undo|hoan|doi|nghi|dang|phai|bi|duoc|can|hoc|thi|tu|bao|nhac|mat|bat|tat|len)\b.*\b(?:khong|k|ko|hong|hok|hem|hk)(?: (?:v|vay|ta|nhi|a|ha|z|the|ban|m|b|lumus))?$"
    );
    // "Bạn đánh dấu cho mình chưa?"
    let asks = re!(r"\bchua(?: \?)?$").is_match(&text);
    if (asks || !polite.is_match(&text)) && (question(&text) || either.is_match(&text)) {
        boost("question", if either.is_match(&text) { 60. } else { 12. });
    }
    // The "thi" of "đồ thị" is no exam.
    let exam = re!(r"\b(?:thi|kiem tra|giua ky|giua ki|cuoi ky|cuoi ki|gk|ck|van dap)\b");
    if exam.is_match(&text) {
        let mut rest = f.to_vec();
        for c in matching::courses(f, world).iter().filter(|c| c.score > 0.8) {
            rest[c.span.clone()].fill(String::new());
        }
        if !exam.is_match(&rest.join(" ")) {
            boost("change_exam", 0.03);
        }
    }
    if re!(r"\b(?:o|vao|vo|bam|nhan|cho|tab|muc|trang|phan|nut) (?:dau|nao)(?: (?:vay|day|v|ta|the|nhi|a|ha|z|ban|lumus))?(?: \?)?$|\bcho (?:\w+ )?hoi\b|\bhoi (?:xiu|chut|ti)\b").is_match(&text) {
        boost("question", 60.);
    }
    if re!(r"\bbo (?:rieng |luon |het )?(?:mot |1 |het )?(?:buoi|tiet|ca|lop) ").is_match(&text) {
        boost("cancel_lesson", 10.);
    }
    // "Lớp Hoá thứ ba học phòng C14": a room and no word of dropping it.
    if !read::rooms(&text).is_empty()
        && !re!(r"\b(?:huy|nghi|xoa|bo|cup|off|khoi|dep|hoan|khong hoc|ko hoc|k hoc)\b")
            .is_match(&text)
    {
        boost("cancel_lesson", 0.03);
    }
    if outside(words, &text) {
        if read::clocks(&text).is_empty() {
            return vec![];
        }
        boost("none", 300.);
    }
    if re!(r"\bnhac (?:\w+ )?truoc\b").is_match(&text) {
        boost("remind_before", 10.);
    }
    // "À 3 giờ cơ" alone asks for no reminder.
    if !re!(r"\b(?:nhac|bao|truoc|keu|goi|reo|rung|hen|alarm|remind|chuong)\b").is_match(&text) {
        boost("remind_before", 0.02);
    }
    // "Đổi phòng thi Lý" begins with what to do, so it is no question unless it looks like one.
    let (label, p) = model::top(&scores);
    if model::silent(label)
        && p < 0.65
        && refuse::is(
            &words[0],
            "đổi dời chuyển huỷ hủy xoá xóa tắt bật mở thêm ghi nhắc tick đánh kiếm",
        )
        && !question(&text)
        && !re!(r"\b(?:nao|dau|sao|may|bao nhieu|gi|khong)\b").is_match(&text)
    {
        for (_, p) in scores.iter_mut().filter(|x| model::silent(x.0)) {
            *p *= 0.35
        }
        model::rescale(&mut scores);
    }
    let asked = model::silent(model::top(&scores).0) && (question(&text) || either.is_match(&text));
    let look = [
        "open_submit",
        "get_files",
        "find_news",
        "quiet_hours",
        "add_task",
    ];
    let (label, p) = model::top(&scores);
    if !asked
        && !(look.contains(&label) && p > 0.6)
        && let Some(card) = several::several(words, stops, world, tags)
    {
        return vec![card];
    }
    if model::silent(model::top(&scores).0) {
        return vec![];
    }
    own(words, &mut scores);
    let mut cards = rank::rank(words, stops, world, tags, scores);
    // "Thêm việc đi chợ tối mai 8h nhắc trước 1 tiếng": of that task.
    if let Some(m) = re!(r"\bnhac (?:\w+ ){0,2}truoc\b").find(&text) {
        let before = read::duration(&text[m.start()..], false).and_then(|m| u32::try_from(m).ok());
        for card in cards.iter_mut().filter(|c| c.act == Act::AddTask) {
            card.minutes = card.minutes.or(before)
        }
    }
    // "Tối nay giặt đồ": a day and something to do, but nothing on the calendar is meant.
    if cards.first().is_some_and(guess) && !(0..words.len()).any(|i| refuse::verb(&words[i])) {
        let plain = |i: &usize| {
            let t = tags.labels[*i];
            !(t.ends_with("date") || t.ends_with("time"))
                && !refuse::is(&words[*i], refuse::PARTICLES)
        };
        let title: Vec<_> = (0..words.len())
            .filter(plain)
            .map(|i| words[i].as_str())
            .collect();
        let task = rank::rank(words, stops, world, tags, vec![("add_task", 1.)]);
        if let Some(card) = task
            .first()
            .filter(|c| (c.date.is_some() || c.time.is_some()) && !title.is_empty())
        {
            return vec![Card {
                text: Some(title.join(" ")),
                p: 0.7,
                ..card.clone()
            }];
        }
    }
    cards
}

// The model learned "dời" and "huỷ" of lessons and exams. They are said of the student's own tasks
// just as well: what the words name decides which, so both get their chance in the ranking.
fn own(words: &[String], scores: &mut model::Scores) {
    let p = |labels: &[&str]| -> f64 {
        let these = scores.iter().filter(|x| labels.contains(&x.0));
        these.map(|x| x.1).sum()
    };
    let changed = p(&["move_lesson", "change_exam", "set_due"]);
    let off = p(&["cancel_lesson"]);
    let gone = p(&["cancel_lesson", "mark_done", "mark_undone", "undo"]);
    let drops = |w: &String| refuse::is(w, "xoá xóa huỷ hủy bỏ dẹp gỡ");
    let drop = words.iter().any(drops);
    // "Xoá việc đi chợ" adds nothing, though "đi chợ" sounds like something to do.
    let adds = |w: &String| refuse::is(w, "thêm tạo ghi note nhớ lên");
    let plain = |w: &String| refuse::is(w, "xoá xóa huỷ hủy gỡ");
    let mut added = 0.;
    if words.iter().take(3).any(plain) && !words.iter().any(adds) {
        for (label, p) in scores.iter_mut() {
            match Act::from_label(label) {
                Some(Act::AddTask) => {
                    added = *p;
                    *p *= 0.1
                }
                Some(Act::Open(_) | Act::Theme(_)) => *p *= 0.02,
                _ => {}
            }
        }
    }
    let delete = if drop {
        0.9 * (gone + added)
    } else {
        0.3 * off
    };
    scores.push(("delete", delete));
    let done = |w: &String| refuse::is(w, "xong rồi tick tích check gạch nộp dấu hoàn");
    let moves = |w: &String| refuse::is(w, "dời đổi chuyển hoãn kéo") || w == "đẩy" || w == "lùi";
    let other = (drop || words.iter().any(moves)) && !words.iter().any(done);
    for (label, p) in scores {
        match *label {
            "set_due" => *p = p.max(0.6 * changed),
            "mark_done" | "mark_undone" if other => *p *= 0.15,
            _ => {}
        }
    }
}

// The first course said before `end`.
fn course(labels: &[&str], end: usize) -> Option<std::ops::Range<usize>> {
    let i = labels[..end].iter().position(|t| *t == "B-course")?;
    let n = labels[i + 1..end]
        .iter()
        .take_while(|t| **t == "I-course")
        .count();
    Some(i..i + 1 + n)
}

// Words that only say "please note it" after a sentence, and are no request of their own.
const TAIL: &str = "rồi thì xong và cập nhật gỡ bỏ xoá xóa huỷ hủy sửa đổi dời lịch lại vào vô trong app giùm dùm giúp hộ mình tui tôi t em đánh dấu tick lưu ghi nhận thêm cho với";

// Whether two requests can meet at `k`: not inside a name, something is asked on the left, and
// more than "cập nhật với" is said on the right.
fn apart(words: &[String], f: &[String], labels: &[&str], stops: &[usize], k: usize) -> bool {
    let said: Vec<_> = (0..k)
        .filter(|&i| labels[i] == "O")
        .map(|i| words[i].clone())
        .collect();
    // "Môn Lý ấy, nhắc mình..." only names the course first.
    let detail = |t: &&str| t.len() > 2 && !re!("course|item").is_match(t);
    let sure = || {
        let (act, p) = model::top(&model::classify(&f[..k], &labels[..k]));
        let open = matches!(Act::from_label(act), Some(Act::Open(_)));
        !model::silent(act) && p > 0.7 && (open || labels[..k].iter().any(detail))
    };
    (labels[k] == "O" || stops.contains(&k) && labels[k].starts_with('B'))
        && f[k - 1] != "de"
        && (refuse::asks(&said) || sure())
        && !(words[k..].iter()).all(|w| refuse::is(w, TAIL) || refuse::is(w, refuse::PARTICLES))
}

// A second request behind a comma, "còn", "rồi" or "và", when the learned rule sees none.
fn then(
    words: &[String],
    f: &[String],
    world: &World,
    labels: &[&str],
    stops: &[usize],
) -> Option<usize> {
    // "Thi Mạng dời 26/1, thi Hoá đổi phòng": each part names its own thing.
    let names = |r: std::ops::Range<usize>| {
        labels[r.clone()].iter().any(|t| t.ends_with("course"))
            || matching::items(&f[r], world).0.values().any(|&v| v > 0.3)
    };
    let begins = |i: usize| {
        words
            .get(i)
            .is_some_and(|w| refuse::verb(w) || w == "bỏ" || w == "nền")
    };
    (2..words.len().saturating_sub(1)).find(|&i| {
        let w = words[i].as_str();
        let far = matches!(w, "còn" | "rồi" | "roi" | "r") || w == "với" && words[i + 1] == "lại";
        let near = matches!(w, "và" | "với" | "xong" | "va" | "voi") && begins(i + 1)
            || stops.contains(&i)
                && (begins(i) || refuse::asks(&words[i..]) && names(0..i) && names(i..words.len()));
        (near || far && words[i + 1..].iter().take(4).any(|w| refuse::verb(w)))
            && apart(words, f, labels, stops, i)
    })
}

// "Đổi phòng Toán với Lý qua E201", "nghỉ Toán thứ hai và thứ tư": one verb for two things. Gives
// both requests in full.
fn shared(
    words: &[String],
    f: &[String],
    world: &World,
    labels: &[&str],
    stops: &[usize],
) -> Option<(Option<Act>, [Vec<String>; 2])> {
    use Act::*;
    let mut scores = model::classify(f, labels);
    scores.retain(|x| !model::silent(x.0));
    let (label, p) = model::top(&scores);
    let act = Act::from_label(label).filter(|_| p > 0.2)?;
    // What there are two of, and what may be said once for both.
    let (keys, once): (&[&str], &[&str]) = match act {
        GetFiles => (&["doc", "course"], &["doc", "course"]),
        CancelLesson => (&["date", "course"], &["date", "course"]),
        MoveLesson => (&["course"], &["ndate", "ntime", "nroom", "shift"]),
        ChangeExam => (
            &["course", "kind"],
            &["ndate", "ntime", "nroom", "shift", "course"],
        ),
        RemindBefore => (&["course", "item"], &["before", "shift", "date"]),
        SetDue => (&["item"], &["ndate", "ntime", "shift"]),
        MarkDone | MarkUndone | OpenSubmit => (&["item"], &[]),
        AddTask => (&["title"], &["date", "ndate"]),
        _ => return None,
    };
    let hits = matching::items(f, world).1;
    let field = |i: usize| match labels[i].get(2..) {
        None if hits[i] => "item",
        t => t.unwrap_or_default(),
    };
    let known = matching::courses(f, world);
    let first = |r: std::ops::Range<usize>, name: &str| r.into_iter().find(|&i| field(i) == name);
    let n = words.len();
    let timed =
        |r: std::ops::Range<usize>| first(r.clone(), "time").or(first(r, "ntime")).is_some();
    let (k, j, key) = (1..n.saturating_sub(1)).find_map(|k| {
        // "Toán với Lý" may be tagged as one course; "Tổ hợp và đồ thị" is one.
        let two = || {
            labels[k] == "I-course" && !known.iter().any(|c| c.score > 0.8 && c.span.contains(&k))
        };
        let join = matches!(f[k].as_str(), "va" | "voi" | "con") && (labels[k] == "O" || two());
        let j = k + usize::from(join);
        let verb =
            |i: usize| labels[i] == "O" && refuse::verb(&words[i]) && !refuse::is(&words[i], "làm");
        // "..., thêm vào lịch" at the end is said for both.
        let tail = |s: &&usize| **s > j && words[**s..].iter().all(|w| refuse::is(w, TAIL));
        let end = stops.last().filter(tail).copied().unwrap_or(n);
        if !join && (!stops.contains(&k) || labels[k].starts_with('I'))
            || (j..end).any(verb)
            || act == AddTask && !(timed(0..k) && timed(j..n))
        {
            return None;
        }
        let key = keys
            .iter()
            .find(|key| first(0..k, key).is_some() && first(j..n, key).is_some())?;
        Some((k, j, *key))
    })?;
    let says = |r: std::ops::Range<usize>, names: &[&str]| {
        names.iter().any(|name| first(r.clone(), name).is_some())
    };
    let after = |name| {
        let from = first(j..n, name)?;
        (from..n).find(|&i| field(i) != name || i > from && labels[i].starts_with('B'))
    };
    let missing = |name: &&&str| **name != key && (act != ChangeExam || **name != "course");
    let said_once: Vec<_> = once.iter().filter(missing).copied().collect();
    let rest = if says(0..k, &said_once) {
        (j..n).rev().find(|&i| !field(i).is_empty()).map(|i| i + 1)
    } else {
        after(key)
    };
    let left = (0..k).chain(rest.unwrap_or(n)..n);
    let verb = first(0..k, key)?;
    let lent = |i: usize| {
        let name = field(i);
        if name.is_empty() {
            return i < verb;
        }
        let day = ["date", "ndate"].contains(&name) && says(j..n, &["date", "ndate"]);
        name != key && once.contains(&name) && !day && first(j..n, name).is_none()
    };
    let right = (0..k).filter(|&i| lent(i)).chain(j..n);
    let pick = |at: &mut dyn Iterator<Item = usize>| at.map(|i| words[i].clone()).collect();
    Some((
        (p > 0.5).then_some(act),
        [pick(&mut { left }), pick(&mut { right })],
    ))
}

// Nothing in the words says what this is about.
fn guess(card: &Card) -> bool {
    card.blank == Some(Blank::Target) && !card.targets.is_empty() && card.p < 0.3
}

pub(crate) fn understand(text: &str, world: &World) -> Reply {
    let (words, stops) = read::tokens(text);
    if words.is_empty() {
        return Reply::Nothing;
    }
    let (words, stops) = match refuse::listen(words, stops, world) {
        refuse::Said::Refused => return Reply::Nothing,
        refuse::Said::Hush => {
            let (words, stops) = read::tokens(text);
            let f: Vec<_> = words.iter().map(|w| flat(w)).collect();
            let tags = model::tag(&words, &f, world);
            let only = vec![("quiet_hours", 1.)];
            return Reply::Cards(vec![rank::rank(&words, &stops, world, &tags, only)]);
        }
        refuse::Said::Words(words, stops) => (words, stops),
    };
    let f: Vec<_> = words.iter().map(|w| flat(w)).collect();
    let tags = model::tag(&words, &f, world);
    let single = read::again(&words, &stops).is_none();
    if single && let Some((act, both)) = shared(&words, &f, world, &tags.labels, &stops) {
        let both = both.map(|w| {
            let f: Vec<_> = w.iter().map(|w| flat(w)).collect();
            one(&w, &f, &[], world, &model::tag(&w, &f, world), act)
        });
        if let [Some(a), Some(b)] = both.each_ref().map(|v| v.first())
            && a.act == b.act
            && !guess(a)
            && !guess(b)
            && (&a.targets, &a.text, &a.course) != (&b.targets, &b.text, &b.course)
        {
            return Reply::Cards(both.into());
        }
    }
    let split = single.then(|| meet(&words, &f, &stops, world, &tags));
    if let Some(cards) = split
        .flatten()
        .and_then(|k| chain(&words, &f, &stops, world, &tags, k, 0))
    {
        return Reply::Cards(cards);
    }
    let cards = one(&words, &f, &stops, world, &tags, None);
    if cards.is_empty() {
        Reply::Nothing
    } else {
        Reply::Cards(vec![cards])
    }
}

// Where a second request begins.
fn meet(
    words: &[String],
    f: &[String],
    stops: &[usize],
    world: &World,
    tags: &model::Tags,
) -> Option<usize> {
    (model::split(f, &tags.labels, stops).filter(|&k| apart(words, f, &tags.labels, stops, k)))
        .or_else(|| then(words, f, world, &tags.labels, stops))
}

// Requests one after another, met at `k`. Each side may hold more of them. None when it turns out
// to be one request said in two parts.
fn chain(
    words: &[String],
    f: &[String],
    stops: &[usize],
    world: &World,
    tags: &model::Tags,
    k: usize,
    depth: usize,
) -> Option<Vec<Vec<Card>>> {
    let inside = |r: std::ops::Range<usize>| -> Option<Vec<Vec<Card>>> {
        let (words, f) = (&words[r.clone()], &f[r.clone()]);
        let stops: Vec<_> = (stops.iter())
            .filter(|s| r.contains(s) && **s > r.start)
            .map(|s| s - r.start)
            .collect();
        if depth > 2 || words.len() < 5 {
            return None;
        }
        let tags = model::tag(words, f, world);
        let k = meet(words, f, &stops, world, &tags)?;
        chain(words, f, &stops, world, &tags, k, depth + 1)
    };
    {
        let part = |r: std::ops::Range<usize>, stops: &[usize], first| {
            // "Thi giữa kỳ Lý qua 8h, còn cuối kỳ đổi phòng": the course is said once.
            let which = re!(r"\b(?:giua|cuoi) (?:ky|ki)\b|\b[gc]k\b");
            let course = (r.start > 0 && which.is_match(&f[r.clone()].join(" ")))
                .then(|| course(&tags.labels, k))
                .flatten()
                .filter(|_| course(&tags.labels[r.clone()], r.len()).is_none());
            if let Some(c) = course {
                let join = |w: &[String]| [&w[c.clone()], &w[r.clone()]].concat();
                let (w, f) = (join(words), join(f));
                let tags = model::tag(&w, &f, world);
                return (one(&w, &f, &[], world, &tags, first), true);
            }
            let tags = model::tag(&words[r.clone()], &f[r.clone()], world);
            // "Bài đó" points back; anything else says which one.
            let points =
                re!(r"^(?:bai|cai|mon|buoi|do|nay|kia|ay|no|han|dl|deadline|viec|tiet|lop)$");
            let named = (r.clone().zip(&tags.labels)).any(|(i, t)| {
                (t.ends_with("course") || t.ends_with("item")) && !points.is_match(&f[i])
                    || t.ends_with("title")
            }) || matching::items(&f[r.clone()], world)
                .0
                .values()
                .any(|&v| v > 0.45);
            // Its own verb says what it is, unless that is "đổi" once more.
            let first = first.filter(|_| {
                let i = r.start;
                !refuse::verb(&words[i]) && words[i] != "bỏ"
                    || refuse::is(&words[i], "dời đổi chuyển sửa chỉnh")
            });
            (
                one(&words[r.clone()], &f[r], stops, world, &tags, first),
                named,
            )
        };
        let mut before = inside(0..k).unwrap_or_else(|| vec![part(0..k, stops, None).0]);
        let left = before.pop()?;
        if let Some(first) = left.first() {
            let mut j = k;
            while words.len() - j > 2 && model::join(&f[j]) {
                j += 1
            }
            // "Bỏ buổi thứ bảy, thay vào đó ghi 8h tự học": on that same day.
            let instead = (f[j..].len() > 4 && f[j] == "thay")
                .then(|| (1..3).find(|&i| matches!(f[j + i].as_str(), "do" | "bang")))
                .flatten();
            j += instead.map_or(0, |i| i + 1);
            let (mut right, named) = part(j..words.len(), &[], Some(first.act));
            let mut after = inside(j..words.len()).unwrap_or_default();
            if !after.is_empty() {
                right = after.remove(0)
            }
            let all = |both: Vec<Vec<Card>>| Some([before.clone(), both, after.clone()].concat());
            // A weak guess at another screen is only the rest of the first request.
            let again = |c: &Card| !named && c.act.about(first, world);
            right.retain(|c| {
                (again(c) || !guess(c))
                    && !matches!(c.act, Act::Open(_) | Act::Undo | Act::Theme(_))
                    || c.p > 0.7
            });
            if let Some(second) = right.first_mut() {
                let day = |id: &String| world.things.iter().find(|x| x.id == *id).map(|x| x.date);
                // "Huỷ Toán chiều nay rồi thêm việc đi làm lúc 2h": on that same day.
                if second.act == Act::AddTask
                    && second.date.is_none()
                    && (second.time.is_some() || instead.is_some())
                {
                    second.date = match first.act {
                        Act::AddTask => first.date,
                        Act::CancelLesson => first.targets.first().and_then(day),
                        _ => None,
                    }
                }
                // "Lớp mai nghỉ, thêm đi khám giờ đó luôn": when that thing was.
                if second.act == Act::AddTask
                    && let Some(x) = (first.targets.first())
                        .and_then(|id| world.things.iter().find(|x| x.id == *id))
                {
                    let rest = f[j..].join(" ");
                    let hour = re!(r"\b(?:gio|luc|khung gio) (?:do|ay)\b|\bcung gio\b");
                    let same_day = re!(r"\b(?:hom|ngay|bua) (?:do|ay)\b");
                    let hour = hour.is_match(&rest);
                    if hour && second.time.is_none() {
                        second.time = first.time.or(x.start)
                    }
                    // What only points back is no part of the title.
                    if let Some(t) = &mut second.text {
                        let (words, n) = (read::tokens(t).0, read::tokens(&flat(t)).0);
                        let back = re!(r"^(?:cung|hom|ngay|bua|gio|luc) (?:gio|ngay|do|ay)$");
                        if n.len() > 3
                            && words.len() == n.len()
                            && back.is_match(&n[n.len() - 2..].join(" "))
                        {
                            *t = words[..n.len() - 2].join(" ")
                        }
                    }
                    if (hour || same_day.is_match(&rest)) && second.date.is_none() {
                        second.date = Some(first.date.unwrap_or(x.date))
                    }
                }
                // "Làm xong lab 3 rồi, mở chỗ nộp": it is done once it is handed in.
                if first.act == Act::MarkDone
                    && second.act == Act::OpenSubmit
                    && (!named || second.targets == first.targets)
                    && re!(r"\b(?:lam|viet|soan|code|ve|chay|hoan thanh) \w*")
                        .is_match(&f[..k].join(" "))
                {
                    second.targets = first.targets.clone();
                    second.blank = None;
                    second.p = first.p;
                    return all(vec![right]);
                }
                // "Thêm họp nhóm 8h tối, nhắc trước 1 tiếng": of the task that is not there yet.
                if first.act == Act::AddTask
                    && second.act == Act::RemindBefore
                    && second.minutes.is_some()
                    && !named
                {
                    let mut left = left.clone();
                    for card in &mut left {
                        card.minutes = second.minutes
                    }
                    return all(vec![left]);
                }
                // "Dời buổi ôn với Khoa sang chủ nhật và nhắc mình trước đó nửa tiếng".
                if second.act == Act::RemindBefore
                    && second.targets.is_empty()
                    && second.minutes.is_some()
                    && !first.targets.is_empty()
                    && course(&tags.labels[j..], words.len() - j).is_none()
                    && !re!(r"^(?:\w+ ){0,3}(?:bai|buoi|lop|mon|ca|thi|viec|cai) ")
                        .is_match(&f[j..].join(" "))
                {
                    second.targets = first.targets.clone();
                    second.blank = second.change_missing();
                    second.p = first.p;
                    right.truncate(1);
                    return all(vec![left, right]);
                }
                let same = |a, b| a == b || matches!((a, b), (Act::MarkDone, Act::MarkUndone));
                if named || !same(first.act, second.act) {
                    // "Dời Toán qua thứ sáu rồi nhắc trước 1 tiếng": still about that lesson.
                    if !named && second.act.about(first, world) {
                        second.targets = first.targets.clone();
                        second.blank = second.change_missing();
                        second.p = first.p;
                        right.truncate(1);
                    }
                    return all(vec![left, right]);
                }
                // The same thing said again, so it is one request with a correction.
            }
        }
    }
    None
}

pub(crate) fn refine(text: &str, card: &Card, world: &World) -> Reply {
    follow::refine(text, card, world)
}
