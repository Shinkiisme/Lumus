// Clear class changes can apply automatically. Deadline changes always need confirmation.
use super::*;
use chrono::NaiveTime;
use personal::Hint;
use portal::Class;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[path = "lesson_edits.rs"]
pub(super) mod edits;
#[path = "school_changes.rs"]
pub(super) mod school_news;
use edits::{defer_to_mine, edit_of, flag_lost, lesson_id, school_room};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Kind {
    Off,
    Makeup,
    Room,
    // A task made from school news gets the deadline `start` on `date`.
    Due,
    // An exam, oral exam or seminar a lecturer set in the course forum, at `start` on `date`.
    Exam,
    // A lesson moved by the student or by a school notice: on `date` before, now at `start` on `to`.
    Move,
    // A school notice about the student's lessons that gives no detail, only to be read.
    Look,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum State {
    Pending,
    Applied,
    Dismissed,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Adjust {
    pub id: String,
    pub code: String,
    pub name: String,
    pub kind: Kind,
    pub date: NaiveDate,
    // A room change from `date` on, rather than for that day only.
    pub lasting: bool,
    // The date and course alone cannot distinguish two sections on the same day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    scope: Option<Scope>,
    #[serde(default)]
    offer_undo: bool,
    pub start: Option<NaiveTime>,
    pub end: Option<NaiveTime>,
    pub room: String,
    pub quote: String,
    pub link: String,
    pub state: State,
    // Applied without asking, so the student is told and offered an undo.
    pub auto: bool,
    // For a deadline: the task, and the deadline it had before ("hh:mm dd/mm/yyyy").
    #[serde(default)]
    pub task: u64,
    #[serde(default)]
    pub before: String,
    // For an exam: what it is ("Vấn đáp", "Seminar"), and whether it is the midterm.
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub mid: bool,
    // For a lesson the student moved to another day: that day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<NaiveDate>,
}
// The text of one notice, and the course it was posted in when it came from a Courses forum.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Scope {
    term: String,
    group: String,
    kind: String,
    start: NaiveTime,
    end: NaiveTime,
}
impl From<&Class> for Scope {
    fn from(c: &Class) -> Self {
        Self {
            term: c.term.clone(),
            group: c.group.clone(),
            kind: c.kind.clone(),
            start: c.start,
            end: c.end,
        }
    }
}
impl Scope {
    fn matches(&self, c: &Class) -> bool {
        self.term == c.term
            && self.group == c.group
            && self.kind == c.kind
            && self.start == c.start
            && self.end == c.end
    }
}
pub(super) struct Source<'a> {
    pub title: &'a str,
    pub text: &'a str,
    pub course: Option<&'a str>,
    pub link: &'a str,
    pub day: NaiveDate,
}
#[derive(Clone, Copy, Debug)]
pub(super) enum Action {
    Accept(usize),
    Dismiss(usize),
    Acknowledge(usize),
}

fn clip_quote(s: &str) -> String {
    let trimmed = s.trim();
    let mut chars = trimmed.chars();
    let taken: String = chars.by_ref().take(240).collect();
    if chars.next().is_some() {
        format!("{taken}…")
    } else {
        taken
    }
}

fn path() -> std::path::PathBuf {
    platform::data_dir().join("lesson-changes.json")
}
pub(super) fn load() -> Vec<Adjust> {
    strict_load().unwrap_or_default()
}
pub(super) fn strict_load() -> Result<Vec<Adjust>> {
    Ok(super::read_optional(path())?.unwrap_or_default())
}
pub(super) fn try_save(list: &[Adjust]) -> Result<()> {
    const ERROR: &str = "Không lưu được thay đổi lịch.";
    // A file that cannot be read must never be overwritten.
    strict_load()?;
    fs::create_dir_all(platform::data_dir()).map_err(|_| ERROR)?;
    let bytes = serde_json::to_vec(list).map_err(|_| ERROR)?;
    reminders::save(&path(), &bytes).map_err(|_| ERROR)
}
pub(super) fn save(list: &[Adjust]) {
    if let Ok(bytes) = serde_json::to_vec(list)
        && (strict_load().is_err()
            || fs::create_dir_all(platform::data_dir()).is_err()
            || reminders::save(&path(), &bytes).is_err())
    {
        super::SAVE_FAILED.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

const OFF: [&str; 10] = [
    "nghi hoc",
    "tam nghi",
    "cho nghi",
    "lop nghi",
    "duoc nghi",
    "se nghi",
    "nghi buoi",
    "nghi 1 buoi",
    "nghi mot buoi",
    "huy buoi",
];
const MAKEUP: [&str; 4] = ["hoc bu", "day bu", "bu buoi", "bu tiet"];
const ROOM: [&str; 6] = [
    "doi phong",
    "chuyen phong",
    "chuyen sang phong",
    "chuyen qua phong",
    "doi sang phong",
    "phong hoc moi",
];
const ONLINE: [&str; 4] = [
    "hoc online",
    "hoc truc tuyen",
    "day online",
    "day truc tuyen",
];

// Lowercase without accents, one character for each character of the original.
fn fold(s: &str) -> (Vec<char>, String) {
    use unicode_normalization::UnicodeNormalization;
    let original: Vec<char> = s.chars().collect();
    let folded = original
        .iter()
        .map(|&c| match c {
            'đ' | 'Đ' => 'd',
            c => c
                .to_string()
                .nfd()
                .next()
                .unwrap_or(c)
                .to_lowercase()
                .next()
                .unwrap_or(c),
        })
        .collect();
    (original, folded)
}
fn regex(pattern: &str) -> regex_lite::Regex {
    regex_lite::Regex::new(pattern).unwrap()
}
static DATE: LazyLock<regex_lite::Regex> = LazyLock::new(|| {
    regex(r"(\d{1,2})\s*/\s*(\d{1,2})(?:\s*/\s*(\d{4}|\d{2}))?|(\d{1,2})[.-](\d{1,2})[.-](\d{4})")
});
static PERIODS: LazyLock<regex_lite::Regex> =
    LazyLock::new(|| regex(r"tiet\s*(\d{1,2})\s*(?:-|den|toi|->)\s*(\d{1,2})"));
static CLOCK: LazyLock<regex_lite::Regex> =
    LazyLock::new(|| regex(r"\b(\d{1,2})(?:[hg](\d{2})?|:(\d{2}))\b"));
static ROOM_AFTER: LazyLock<regex_lite::Regex> =
    LazyLock::new(|| regex(r"phong\s+(?:hoc\s+)?(?:so\s+)?(?:la\s+)?(?:moi\s+)?(?:la\s+)?"));

// Dates written in the sentence; a year left out is the one that puts the day nearest the post.
fn dates(folded: &str, posted: NaiveDate) -> Vec<NaiveDate> {
    dated(folded, posted).into_iter().map(|d| d.2).collect()
}
// The same, with where each is written.
pub(super) fn dated(folded: &str, posted: NaiveDate) -> Vec<(usize, usize, NaiveDate)> {
    let mut found: Vec<(usize, usize, NaiveDate)> = vec![];
    for c in DATE.captures_iter(folded) {
        let whole = c.get(0).unwrap();
        // "NĐH5.7" and "E2-07" are rooms, not days.
        if folded[..whole.start()]
            .chars()
            .next_back()
            .is_some_and(|p| p.is_alphanumeric() || p == '.')
        {
            continue;
        }
        let (d, m, y) = match c.get(1) {
            Some(d) => (d, c.get(2).unwrap(), c.get(3)),
            None => (c.get(4).unwrap(), c.get(5).unwrap(), c.get(6)),
        };
        let (Ok(d), Ok(m)) = (d.as_str().parse(), m.as_str().parse()) else {
            continue;
        };
        let day = match y.and_then(|y| y.as_str().parse::<i32>().ok()) {
            Some(y) => NaiveDate::from_ymd_opt(if y < 100 { 2000 + y } else { y }, m, d),
            None => [posted.year() - 1, posted.year(), posted.year() + 1]
                .into_iter()
                .filter_map(|y| NaiveDate::from_ymd_opt(y, m, d))
                .filter(|day| (-150..=210).contains(&(*day - posted).num_days()))
                .min_by_key(|day| (*day - posted).num_days().abs()),
        };
        if let Some(day) = day
            && !found.iter().any(|d| d.2 == day)
        {
            found.push((whole.start(), whole.end(), day));
        }
    }
    found
}
fn room(original: &[char], folded: &str) -> Option<String> {
    ROOM_AFTER.find_iter(folded).find_map(|m| {
        let from = folded[..m.end()].chars().count();
        let token: String = original[from..]
            .iter()
            .take_while(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | ':' | '-'))
            .collect();
        let token = token.trim_end_matches(['.', ':', '-']);
        (token.chars().any(|c| c.is_ascii_digit()) && token.len() <= 16).then(|| token.to_owned())
    })
}
fn time(folded: &str, class: &Class) -> Option<(NaiveTime, NaiveTime)> {
    if let Some(c) = PERIODS.captures(folded) {
        return portal::hours(&class.room, c[1].parse().ok()?, c[2].parse().ok()?);
    }
    let start = clock(folded)?;
    Some((start, start + (class.end - class.start)))
}

// What a notice says about the student's lessons. Nothing when it cannot be tied to one course.
fn detect(source: &Source, classes: &[Class]) -> Vec<Adjust> {
    detect_notice(source, classes, true)
}

fn detect_notice(source: &Source, classes: &[Class], trusted_date: bool) -> Vec<Adjust> {
    let codes: BTreeSet<&str> = classes.iter().map(|c| c.code.as_str()).collect();
    let text = format!("{}\n{}", source.title, source.text);
    // A forum post belongs to the Courses course it was posted in. General news of the school has
    // its own reader, in `school_news`.
    let course = normalize(source.course.unwrap_or_default());
    let in_post: Vec<&str> = codes
        .into_iter()
        .filter(|code| {
            course.contains(&code.to_lowercase())
                || classes
                    .iter()
                    .any(|c| c.code == *code && course.contains(&normalize(&c.name)))
        })
        .collect();
    if in_post.is_empty() {
        return vec![];
    }
    let mut found = vec![];
    for sentence in text.split(['\n', ';']).flat_map(|line| line.split(". ")) {
        let (original, folded) = fold(sentence);
        let has = |words: &[&str]| words.iter().any(|w| folded.contains(w));
        let first = |words: &[&str]| words.iter().filter_map(|w| folded.find(w)).min();
        static UNSURE: LazyLock<regex_lite::Regex> = LazyLock::new(|| {
            regex(
                r"\b(khong|chua|neu|du kien|co le|nghe noi|hinh nhu|cau hoi ve|muon nghi hoc|nghi buoi truoc|dinh chinh|thu hoi|can nhac|cho duyet|van hoc binh thuong|huy lich hoc bu)\b",
            )
        });
        if sentence.contains(['?', '？'])
            || UNSURE.is_match(&folded)
            || crate::intelligence::ood::background(&folded)
        {
            continue;
        }
        let makeup = first(&MAKEUP);
        let moved = first(&ROOM).or(if makeup.is_none() {
            first(&ONLINE)
        } else {
            None
        });
        let mut marks: Vec<(usize, Kind)> = [
            (makeup, Kind::Makeup),
            (moved, Kind::Room),
            (first(&OFF), Kind::Off),
        ]
        .into_iter()
        .filter_map(|(at, kind)| Some((at?, kind)))
        .collect();
        // Resolve relative dates against publication, never against the last sync.
        // Heuristic matches can only suggest a change for review.
        let inferred_kind = marks.is_empty();
        let hint =
            crate::intelligence::schedule_hint(&normalize(sentence), source.day, inferred_kind);
        if inferred_kind {
            match hint {
                Some(("off", Some(_))) => marks.push((0, Kind::Off)),
                Some(("makeup", Some(_))) => marks.push((0, Kind::Makeup)),
                Some(("online" | "room", Some(_))) => marks.push((0, Kind::Room)),
                _ => continue,
            }
        }
        marks.sort_by_key(|m| m.0);
        // A sentence naming a course narrows the post down to it.
        let named: Vec<&str> = in_post
            .iter()
            .copied()
            .filter(|code| sentence.contains(code))
            .collect();
        let targets = if named.is_empty() { &in_post } else { &named };
        let new_room = if has(&ONLINE) || matches!(hint, Some(("online", _))) {
            Some("Trực tuyến".to_owned())
        } else {
            room(&original, &folded)
        };
        let quote = clip_quote(sentence.trim());
        for (i, &(at, kind)) in marks.iter().enumerate() {
            // "Ngày 16/12 lớp nghỉ, học bù ngày 19/12": each kind takes the days written after it,
            // or else those just before it.
            let end = marks.get(i + 1).map_or(folded.len(), |m| m.0);
            let begin = if i == 0 { 0 } else { marks[i - 1].0 };
            let mut days = dates(&folded[at..end], source.day);
            if days.is_empty() {
                days = dates(&folded[begin..at], source.day);
            }
            let inferred = inferred_kind || days.is_empty();
            if days.is_empty() {
                if !trusted_date {
                    continue;
                }
                if let Some((_, Some(date))) = hint {
                    if marks.len() != 1 {
                        continue;
                    }
                    days.push(date);
                } else if !folded.contains("tu nay") && !folded.contains("tu tuan nay") {
                    // An unresolved day must not become a permanent room move.
                    continue;
                }
            }
            for &code in targets {
                let own: Vec<&Class> = classes.iter().filter(|c| c.code == code).collect();
                let class = own[0];
                let sure = targets.len() == 1 && !inferred;
                if inferred && targets.len() != 1 {
                    continue;
                }
                let mut add =
                    |date, lasting: bool, slot: Option<(NaiveTime, NaiveTime)>, room: &str, ok| {
                        let mut scope = None;
                        if !lasting && matches!(kind, Kind::Off | Kind::Room) {
                            let mut matching = own.iter().copied().filter(|c| c.on(date));
                            if let Some(c) = matching.next() {
                                if matching.next().is_some() {
                                    return;
                                }
                                scope = Some(Scope::from(c));
                            } else if inferred {
                                return;
                            }
                        }
                        let id = format!("{}|{code}|{kind:?}|{date}", source.link);
                        found.push(Adjust {
                            id,
                            code: code.into(),
                            name: class.name.clone(),
                            kind,
                            date,
                            lasting,
                            scope,
                            offer_undo: false,
                            start: slot.map(|s| s.0),
                            end: slot.map(|s| s.1),
                            room: room.into(),
                            quote: quote.clone(),
                            link: source.link.into(),
                            state: if sure && ok {
                                State::Applied
                            } else {
                                State::Pending
                            },
                            auto: sure && ok,
                            task: 0,
                            before: String::new(),
                            label: String::new(),
                            mid: false,
                            to: None,
                        });
                    };
                match kind {
                    Kind::Off => {
                        for &day in &days {
                            let ok = own.iter().any(|c| c.on(day));
                            add(day, false, None, "", ok);
                        }
                    }
                    Kind::Makeup => {
                        let Some(&day) = days.first() else { continue };
                        let slot = time(&folded, class);
                        let ok = days.len() == 1
                            && slot.is_some()
                            && new_room.is_some()
                            && day >= class.from
                            && day <= class.until + chrono::Days::new(21);
                        if !inferred_kind || ok {
                            add(day, false, slot, new_room.as_deref().unwrap_or(""), ok);
                        }
                    }
                    Kind::Room => {
                        let Some(new_room) = &new_room else { continue };
                        // "từ ngày 30/9" moves the room for good; "ngày 17/12" only that day.
                        let lasting = days.is_empty() || folded.contains("tu ngay");
                        let day = days.first().copied().unwrap_or(source.day);
                        let ok = days.len() <= 1
                            && if lasting {
                                own.len() == 1
                            } else {
                                own.iter().filter(|c| c.on(day)).count() == 1
                            };
                        add(day, lasting, None, new_room, ok);
                    }
                    Kind::Due | Kind::Exam | Kind::Move | Kind::Look => {}
                }
            }
        }
    }
    if let [code] = in_post.as_slice()
        && let Some(class) = classes.iter().find(|c| c.code == *code)
    {
        found.extend(exams(source, class));
    }
    found
}

// What a forum post sets as an exam, and the name it goes by; the first that matches wins.
const EXAM: [(&str, &str); 16] = [
    ("van dap", "Vấn đáp"),
    ("seminar", "Seminar"),
    ("thuyet trinh", "Thuyết trình"),
    ("bao ve do an", "Bảo vệ đồ án"),
    ("bao cao do an", "Báo cáo đồ án"),
    ("bao cao", "Báo cáo"),
    ("thi thuc hanh", "Thi thực hành"),
    ("kiem tra thuc hanh", "Thi thực hành"),
    ("thi giua ky", "Thi giữa kỳ"),
    ("kiem tra giua ky", "Thi giữa kỳ"),
    ("thi cuoi ky", "Thi cuối kỳ"),
    ("kiem tra cuoi ky", "Thi cuối kỳ"),
    ("thi rieng", "Thi riêng"),
    ("lich thi", "Thi riêng"),
    ("bai kiem tra", "Kiểm tra"),
    ("kiem tra tren lop", "Kiểm tra"),
];
// Lines about handing work in, not sitting an exam.
const HAND_IN: [&str; 4] = ["han nop", "nop bai", "deadline", "nop truoc"];
// Exams a lecturer announces in their course forum. Each line with a day and a time is one sitting;
// a post with only one applies on its own, one with several (one per group) waits for the student.
fn exams(source: &Source, class: &Class) -> Vec<Adjust> {
    let (_, title) = fold(source.title);
    let (_, text) = fold(source.text);
    let Some((word, name)) = EXAM
        .iter()
        .find(|(w, _)| title.contains(w))
        .or_else(|| EXAM.iter().find(|(w, _)| text.contains(w)))
    else {
        return vec![];
    };
    let cancelled = |s: &str| {
        [
            "huy lich thi",
            "huy ca thi",
            "khong thi",
            "hoan thi",
            "khong to chuc thi",
        ]
        .iter()
        .any(|v| s.contains(v))
    };
    if cancelled(&title)
        || (source.course.is_none()
            && !matches!(
                *name,
                "Vấn đáp" | "Thi thực hành" | "Bảo vệ đồ án" | "Seminar" | "Thuyết trình"
            ))
    {
        return vec![];
    }
    let mut found: Vec<Adjust> = vec![];
    for line in source.text.split(['\n', ';']).flat_map(|l| l.split(". ")) {
        let (original, folded) = fold(line);
        if cancelled(&folded)
            || (source.course.is_none()
                && !line.contains(&class.code)
                && !source.title.contains(&class.code))
        {
            continue;
        }
        let named = EXAM.iter().any(|(w, _)| folded.contains(w));
        let lesson = [&OFF[..], &MAKEUP, &ROOM, &ONLINE]
            .concat()
            .iter()
            .any(|w| folded.contains(w));
        // A make-up lesson in a post that also mentions the exams is still a lesson.
        if HAND_IN.iter().any(|w| folded.contains(w)) || (lesson && !named) {
            continue;
        }
        let days = dated(&folded, source.day);
        for (i, &(from, to, day)) in days.iter().enumerate() {
            // "ngày 18/12 lúc 8h" or "8h ngày 18/12": the time after the day, else the one before it.
            let next = days.get(i + 1).map_or(folded.len(), |d| d.0);
            let prev = if i == 0 { 0 } else { days[i - 1].1 };
            let Some(start) = clock(&folded[to..next]).or_else(|| clock(&folded[prev..from]))
            else {
                continue;
            };
            if day < source.day
                || found
                    .iter()
                    .any(|a| a.date == day && a.start == Some(start))
            {
                continue;
            }
            found.push(Adjust {
                id: format!("{}|{}|Exam|{day}|{start}", source.link, class.code),
                code: class.code.clone(),
                name: class.name.clone(),
                kind: Kind::Exam,
                date: day,
                lasting: false,
                scope: None,
                offer_undo: false,
                start: Some(start),
                end: None,
                room: room(&original, &folded).unwrap_or_default(),
                quote: clip_quote(line),
                link: source.link.into(),
                // Applies alone only when the title or the line itself says it is an exam.
                auto: source.course.is_some()
                    && (named || title.contains(word))
                    && !folded.contains("nhom ")
                    && !folded.contains(" sang "),
                state: State::Pending,
                task: 0,
                before: String::new(),
                label: (*name).into(),
                mid: word.contains("giua ky"),
                to: None,
            });
        }
    }
    match found.as_mut_slice() {
        [one] if one.auto => one.state = State::Applied,
        all => all.iter_mut().for_each(|a| a.auto = false),
    }
    found
}
pub(super) fn clock(folded: &str) -> Option<NaiveTime> {
    let c = CLOCK.captures(folded)?;
    let minute = c
        .get(2)
        .or(c.get(3))
        .map_or(Some(0), |m| m.as_str().parse().ok())?;
    NaiveTime::from_hms_opt(c[1].parse().ok()?, minute, 0)
}

const UPDATE: [&str; 12] = [
    "dieu chinh",
    "gia han",
    "lui han",
    "doi han",
    "thay doi",
    "cap nhat",
    "keo dai",
    "dinh chinh",
    "doi lich",
    "doi thoi gian",
    "lui thoi gian",
    "bo sung thoi gian",
];
// Words that say nothing about what a post is about.
const COMMON: [&str; 24] = [
    "thong", "bao", "ve", "viec", "cua", "cho", "cac", "va", "nam", "hoc", "ky", "sinh", "vien",
    "dieu", "chinh", "gia", "han", "thay", "doi", "cap", "nhat", "lan", "ke", "hoach",
];
// Title words, with "học kỳ I", "học kỳ 1" and "HK 1" all written "hk1".
fn tokens(title: &str) -> Vec<String> {
    // Dates, hours and "gia hạn lần 2" belong to the update itself, not to what it is about.
    static PASSING: LazyLock<regex_lite::Regex> = LazyLock::new(|| {
        regex(
            r"(?:\bngay )?\b\d{1,2}[/.-]\d{1,2}[/.-]20\d\d\b|\bngay \d{1,2}/\d{1,2}\b|\b\d{1,2}(?:h|g|:)(?:\d\d)?\b|\b(?:gia han|dieu chinh|thay doi|cap nhat) lan (?:thu )?\d+",
        )
    });
    let text = normalize(title);
    let text = PASSING.replace_all(&text, " ");
    let mut out: Vec<String> = vec![];
    for w in text.split(|c: char| !c.is_alphanumeric()) {
        let number = match w {
            "i" => "1",
            "ii" => "2",
            "iii" => "3",
            w => w,
        };
        let digits = !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit());
        let glued = match w.strip_prefix("hk") {
            Some("i" | "1") => Some("hk1"),
            Some("ii" | "2") => Some("hk2"),
            Some("iii" | "3") => Some("hk3"),
            _ => None,
        };
        if let Some(semester) = glued {
            out.push(semester.into());
        } else if digits && out.last().is_some_and(|l| l == "hk") {
            out.pop();
            out.push(format!("hk{number}"));
        } else if digits && out.ends_with(&["hoc".into(), "ky".into()]) {
            out.truncate(out.len() - 2);
            out.push(format!("hk{number}"));
        } else if digits && out.last().is_some_and(|l| l == "dot") {
            out.push(number.into());
        } else if !w.is_empty() {
            out.push(w.into());
        }
    }
    out
}
fn words(title: &str) -> BTreeSet<String> {
    tokens(title)
        .into_iter()
        .filter(|w| w.len() > 1 && !COMMON.contains(&w.as_str()))
        .collect()
}
// Semesters, cohorts, rounds and years named in a title.
fn numbers(title: &str) -> BTreeSet<String> {
    tokens(title)
        .into_iter()
        .filter(|w| w.bytes().any(|b| b.is_ascii_digit()))
        .map(|w| w.trim_start_matches('0').to_owned())
        .collect()
}
// A task made from school news, and the posts read since: (title, text, link, day posted).
pub(super) type Post<'a> = (&'a str, &'a str, &'a str, NaiveDate);
pub(super) fn due_change(
    (task, name, due, link, topic): (u64, &str, &str, &str, &str),
    posts: &[Post],
    now: NaiveDateTime,
) -> Option<Adjust> {
    let current = exams::typed(due)?;
    let origin = posts.iter().find(|p| p.2 == link);
    let topic = if !topic.is_empty() {
        topic
    } else {
        origin.map_or(name, |p| p.0)
    };
    let about = numbers(topic);
    let topic = words(topic);
    if topic.len() < 2 {
        return None;
    }
    let mut best: Option<(NaiveDate, Adjust)> = None;
    for &(title, text, post_link, day) in posts {
        if post_link == link || origin.is_some_and(|o| day < o.3) {
            continue;
        }
        let share = topic.intersection(&words(title)).count() as f32 / topic.len() as f32;
        let head = normalize(title);
        let lead: String = text.chars().take(3000).collect();
        let says = |s: &str| UPDATE.iter().any(|w| s.contains(w));
        if share < 0.5 || !(says(&head) || says(&normalize(&lead))) {
            continue;
        }
        let named = numbers(title);
        // Both name a semester and none is shared: the post is about another term.
        let semester = |n: &&String| n.starts_with("hk");
        if about.iter().any(|n| semester(&n))
            && named.iter().any(|n| semester(&n))
            && !about.iter().filter(semester).any(|n| named.contains(n))
        {
            continue;
        }
        let hints: Vec<Hint> = personal::deadlines(title, text, now)
            .into_iter()
            .filter(|h| !h.expired)
            .collect();
        // A post naming several days cannot be read alone.
        let days: BTreeSet<&str> = hints.iter().map(|h| h.date.as_str()).collect();
        if days.len() != 1 {
            continue;
        }
        let h = hints
            .iter()
            .find(|h| !h.time.is_empty())
            .unwrap_or(&hints[0]);
        let date = NaiveDate::parse_from_str(&h.date, "%d/%m/%Y").ok()?;
        let start = NaiveTime::parse_from_str(&h.time, "%H:%M").ok();
        if date == current.date() && start.is_none_or(|time| time == current.time()) {
            continue;
        }
        if best.as_ref().is_some_and(|(d, _)| *d >= day) {
            continue;
        }
        // The id keeps the hour older versions filled in, so a move answered before stays answered.
        let id_time = start.unwrap_or_else(|| current.time()).format("%H:%M");
        let new_due = format!("{id_time} {}", h.date);
        best = Some((
            day,
            Adjust {
                id: format!("due|{task}|{post_link}|{new_due}"),
                code: String::new(),
                name: name.to_owned(),
                kind: Kind::Due,
                date,
                lasting: false,
                scope: None,
                offer_undo: false,
                start,
                end: None,
                room: String::new(),
                quote: clip_quote(&h.quote),
                link: post_link.to_owned(),
                state: State::Pending,
                auto: false,
                task,
                before: due.to_owned(),
                label: String::new(),
                mid: false,
                to: None,
            },
        ));
    }
    best.map(|(_, a)| a)
}

// One lesson as it now stands, after the changes that apply.
pub(super) struct Lesson<'a> {
    // What an edit names it by, wherever it was moved to.
    pub id: String,
    pub code: &'a str,
    pub name: &'a str,
    pub group: &'a str,
    pub kind: &'a str,
    pub room: &'a str,
    pub start: NaiveTime,
    pub end: NaiveTime,
    pub off: bool,
    pub note: Option<&'static str>,
    // The student changed it themselves.
    pub mine: bool,
}
pub(super) fn lessons<'a>(
    classes: &'a [Class],
    changes: &'a [Adjust],
    day: NaiveDate,
    ended: &subjects::Ended,
) -> Vec<Lesson<'a>> {
    let applied = |kind: Kind| {
        changes
            .iter()
            .filter(move |a| a.state == State::Applied && a.kind == kind)
    };
    let mut list: Vec<Lesson> = vec![];
    for c in classes {
        // A lesson the student moved can land here from another day.
        let mut days = vec![day];
        days.extend(
            changes
                .iter()
                .filter(|a| a.moves(c))
                .map(|a| day - a.shift()),
        );
        days.sort_unstable();
        days.dedup();
        for from in days {
            if !c.on(from) || ended.hidden(&c.term, &c.code, day) {
                continue;
            }
            let edit = edit_of(changes, c, from);
            if edit.map_or(from, |a| from + a.shift()) != day {
                continue;
            }
            let off = applied(Kind::Off).any(|a| {
                a.code == c.code && a.date == from && a.scope.as_ref().is_none_or(|s| s.matches(c))
            });
            let moved = school_room(changes, c, from);
            let given = moved.unwrap_or(&c.room);
            let (start, end, room) = edit.map_or((c.start, c.end, given), |a| {
                (
                    a.start.unwrap_or(c.start),
                    a.end.unwrap_or(c.end),
                    if a.room.is_empty() { given } else { &a.room },
                )
            });
            let edited = (from, c.start, c.end, given) != (day, start, end, room);
            let mine = edited && edit.is_some_and(Adjust::mine);
            list.push(Lesson {
                id: lesson_id(c, from),
                code: &c.code,
                name: &c.name,
                group: &c.group,
                kind: &c.kind,
                room,
                start,
                end,
                off,
                note: if off {
                    Some("Nghỉ")
                } else if mine {
                    Some("Bạn đã sửa")
                } else if edited {
                    Some("Đổi lịch")
                } else {
                    moved.map(|_| "Đổi phòng")
                },
                mine,
            });
        }
    }
    for a in applied(Kind::Makeup).filter(|a| a.date == day) {
        let term = classes
            .iter()
            .find(|c| c.code == a.code && (c.from..=c.until).contains(&day))
            .map_or("", |c| c.term.as_str());
        if ended.hidden(term, &a.code, day) {
            continue;
        }
        let (Some(start), Some(end)) = (a.start, a.end) else {
            continue;
        };
        list.push(Lesson {
            id: a.id.clone(),
            code: &a.code,
            name: &a.name,
            group: "",
            kind: "",
            room: &a.room,
            start,
            end,
            off: false,
            note: Some("Học bù"),
            mine: a.mine(),
        });
    }
    list.sort_by_key(|l| l.start);
    list
}
impl Adjust {
    // Whether an applied change is what a lesson of that day already shows.
    pub(super) fn on_lesson(&self, day: NaiveDate, l: &Lesson<'_>) -> bool {
        self.state == State::Applied
            && self.code == l.code
            && match self.kind {
                Kind::Off => l.off && self.date == day,
                Kind::Room => self.date == day || (self.lasting && self.date <= day),
                Kind::Makeup => self.date == day && self.start == Some(l.start),
                Kind::Move => {
                    l.note == Some("Đổi lịch")
                        && self.scope.as_ref().is_some_and(|s| s.kind == l.kind)
                        && (self.lasting || self.to.unwrap_or(self.date) == day)
                }
                Kind::Due | Kind::Exam | Kind::Look => false,
            }
    }
    // Whether the student answers both at once.
    pub(super) fn same_card(&self, b: &Adjust) -> bool {
        self.id == b.id
            || (!school_news::notice(self).is_empty()
                && school_news::notice(self) == school_news::notice(b)
                && (self.state == State::Pending) == (b.state == State::Pending))
    }
    // Whether both say the same thing, wherever they were read.
    fn repeats(&self, b: &Adjust) -> bool {
        self.kind == b.kind
            && self.code == b.code
            && match self.kind {
                Kind::Look => normalize(&self.name) == normalize(&b.name),
                kind => {
                    self.date == b.date
                        && (self.scope.is_none() || b.scope.is_none() || self.scope == b.scope)
                        && (kind == Kind::Off
                            || (self.to == b.to
                                && self.start == b.start
                                && self.room.eq_ignore_ascii_case(&b.room)))
                }
            }
    }
    fn still_matches(&self, classes: &[Class]) -> bool {
        self.scope.as_ref().is_none_or(|s| {
            classes
                .iter()
                .filter(|c| c.code == self.code && c.on(self.date) && s.matches(c))
                .count()
                == 1
        })
    }
    pub(super) fn missing_time(&self) -> bool {
        match self.kind {
            Kind::Makeup => self.start.is_none() || self.end.is_none(),
            Kind::Exam | Kind::Due => self.start.is_none(),
            _ => false,
        }
    }
    // "Nghỉ 17/12", "Học bù 20/12, 07:30, phòng E207", "Đổi phòng từ 30/09, phòng E207".
    pub(super) fn summary(&self) -> String {
        let day = self.date.format("%d/%m");
        let place = portal::room_words(&self.room);
        match self.kind {
            Kind::Off => format!("Nghỉ {day}"),
            Kind::Look if self.label.is_empty() => {
                "Lịch học có thể thay đổi, bạn mở thông báo để xem".into()
            }
            Kind::Look => "Lịch thi có thể thay đổi, bạn mở thông báo để xem".into(),
            Kind::Makeup | Kind::Exam => {
                let mut s = match self.kind {
                    Kind::Exam => format!("{} {day}", self.label),
                    _ => format!("Học bù {day}"),
                };
                if let Some(start) = self.start {
                    if self.kind == Kind::Makeup
                        && let Some(end) = self.end
                    {
                        s.push_str(&format!(
                            ", {} đến {}",
                            start.format("%H:%M"),
                            end.format("%H:%M")
                        ));
                    } else {
                        s.push_str(&format!(", {}", start.format("%H:%M")));
                    }
                }
                if !place.is_empty() {
                    s.push_str(&format!(", {place}"));
                }
                s
            }
            Kind::Move => {
                let mut s = if self.lasting {
                    format!("Các buổi từ {day}")
                } else {
                    format!("Buổi {day}")
                };
                match self.to {
                    Some(to) if self.lasting => {
                        s.push_str(&format!(" chuyển sang {}", weekday(to).to_lowercase()))
                    }
                    Some(to) => s.push_str(&format!(" chuyển sang {}", to.format("%d/%m"))),
                    None => {}
                }
                if let (Some(start), Some(end)) = (self.start, self.end) {
                    s.push_str(&format!(
                        ", {} đến {}",
                        start.format("%H:%M"),
                        end.format("%H:%M")
                    ));
                }
                if !place.is_empty() {
                    s.push_str(&format!(", {place}"));
                }
                s
            }
            Kind::Room if self.room.eq_ignore_ascii_case("Trực tuyến") && self.lasting => {
                format!("Học trực tuyến từ {day}")
            }
            Kind::Room if self.room.eq_ignore_ascii_case("Trực tuyến") => {
                format!("Học trực tuyến ngày {day}")
            }
            Kind::Room if self.lasting => format!("Đổi phòng từ {day}, {place}"),
            Kind::Room => format!("Đổi phòng ngày {day}, {place}"),
            Kind::Due => {
                let new_due = self.due();
                let same_year = new_due.get(11..) == self.before.get(11..);
                let short = |due: &str| {
                    if same_year {
                        due.get(..11).unwrap_or(due).to_owned()
                    } else {
                        due.to_owned()
                    }
                };
                format!(
                    "Hạn mới {} (trước đó {})",
                    short(&new_due),
                    short(&self.before)
                )
            }
        }
    }
    // The new deadline, written as tasks keep it.
    pub(super) fn due(&self) -> String {
        let day = self.date.format("%d/%m/%Y");
        match self.start {
            Some(t) => format!("{} {day}", t.format("%H:%M")),
            None => day.to_string(),
        }
    }
    fn entered_time(&self, due: &str) -> Result<NaiveTime> {
        exams::typed(due.trim())
            .filter(|d| d.date() == self.date && *d > Local::now().naive_local())
            .map(|d| d.time())
            .ok_or("Nhập giờ theo mẫu hh:mm trước ngày đã chọn.")
    }
    // The last day this change still matters.
    fn last(&self, classes: &[Class]) -> NaiveDate {
        if self.kind == Kind::Look {
            self.date + chrono::Days::new(school_news::FRESH as u64)
        } else if self.lasting {
            classes
                .iter()
                .filter(|c| c.code == self.code)
                .map(|c| c.until)
                .max()
                .unwrap_or(self.date)
        } else {
            self.to.unwrap_or(self.date).max(self.date)
        }
    }
}

// The exams lecturers set in course forums that stand, for the exam list.
pub(super) fn forum_exams(changes: &[Adjust], classes: &[Class]) -> Vec<(String, portal::Exam)> {
    changes
        .iter()
        .filter(|a| a.kind == Kind::Exam && a.state == State::Applied)
        .filter_map(|a| {
            Some((
                a.label.clone(),
                portal::Exam {
                    // The official sitting this one replaces, if any.
                    term: a.before.clone(),
                    code: a.code.clone(),
                    name: a.name.clone(),
                    class: classes
                        .iter()
                        .find(|c| c.code == a.code && !c.group.is_empty())
                        .map_or("Diễn đàn".into(), |c| c.group.clone()),
                    mid: a.mid,
                    at: a.date.and_time(a.start?),
                    room: a.room.clone(),
                    place: String::new(),
                },
            ))
        })
        .collect()
}

// Sample changes for the preview: today's first lesson moved, and a make-up lesson to confirm.
pub(super) fn preview(data: &portal::Data, now: NaiveDateTime) -> Vec<Adjust> {
    let mut list = vec![];
    let today = now.date();
    let sample = |c: &Class, kind, date, room: &str, quote: &str, state| Adjust {
        id: format!("preview|{}|{kind:?}", c.code),
        code: c.code.clone(),
        name: c.name.clone(),
        kind,
        date,
        lasting: false,
        scope: None,
        offer_undo: false,
        start: (kind == Kind::Makeup).then_some(c.start),
        end: (kind == Kind::Makeup).then_some(c.end),
        room: room.into(),
        quote: quote.into(),
        link: String::new(),
        state,
        auto: state == State::Applied,
        task: 0,
        before: String::new(),
        label: String::new(),
        mid: false,
        to: None,
    };
    if let Some(c) = data.classes.iter().find(|c| c.on(today)) {
        list.push(sample(
            c,
            Kind::Room,
            today,
            "E202",
            "Buổi học hôm nay đổi phòng E202 do phòng cũ bảo trì máy chiếu.",
            State::Applied,
        ));
    }
    if let Some(c) = data.classes.iter().rfind(|c| c.on(today)) {
        let date = today + chrono::Days::new(2);
        list.push(sample(
            c,
            Kind::Makeup,
            date,
            "F104",
            &format!(
                "Lớp học bù ngày {} ở phòng F104, giờ như buổi chính.",
                date.format("%d/%m")
            ),
            State::Pending,
        ));
    }
    list
}

#[cfg(not(lumus_mobile))]
// Changes the AI assistant suggested through MCP, taken out of their queue to wait for the student.
fn take_proposals(classes: &[Class]) -> Vec<Adjust> {
    let path = platform::data_dir().join(crate::mcp::PROPOSALS);
    // Renaming first keeps a suggestion written meanwhile for the next round.
    let taking = path.with_extension("taking");
    if fs::rename(&path, &taking).is_err() {
        return vec![];
    }
    let list: Vec<(crate::mcp::LessonChange, String)> = fs::read(&taking)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    let _ = fs::remove_file(&taking);
    let time = |s: &str| NaiveTime::parse_from_str(s, "%H:%M").ok();
    list.into_iter()
        .filter_map(|(c, link)| {
            let class = classes.iter().find(|k| k.code == c.code)?;
            let kind = match c.kind.as_str() {
                "off" => Kind::Off,
                "makeup" => Kind::Makeup,
                "room" => Kind::Room,
                "exam" => Kind::Exam,
                _ => return None,
            };
            let date = NaiveDate::parse_from_str(&c.date, "%Y-%m-%d").ok()?;
            Some(Adjust {
                id: format!("ai|{link}|{}|{kind:?}|{date}", c.code),
                code: c.code,
                name: class.name.clone(),
                kind,
                date,
                scope: None,
                offer_undo: false,
                lasting: c.lasting && kind == Kind::Room,
                start: time(&c.start),
                end: time(&c.end),
                room: c.room.trim().to_owned(),
                quote: clip_quote(c.quote.trim()),
                link,
                state: State::Pending,
                auto: false,
                task: 0,
                before: String::new(),
                label: if kind == Kind::Exam {
                    c.label.trim().chars().take(30).collect()
                } else {
                    String::new()
                },
                mid: false,
                to: None,
            })
        })
        .collect()
}

#[cfg(lumus_mobile)]
#[path = "../../android/core/src/book/adjust.rs"]
pub(crate) mod mobile;

pub(super) fn can_move(current: &str, expected: &str) -> bool {
    current == expected
}
fn retain_new(existing: &[Adjust], fresh: &mut Vec<Adjust>) {
    let mut ids: BTreeSet<String> = existing.iter().map(|a| a.id.clone()).collect();
    fresh.retain(|a| ids.insert(a.id.clone()));
    // The faculty repeats what the school said, or the forum said it first.
    let mut kept: Vec<Adjust> = vec![];
    fresh.retain(|a| {
        let again = !school_news::notice(a).is_empty()
            && existing.iter().chain(&kept).any(|b| a.repeats(b));
        if !again {
            kept.push(a.clone());
        }
        !again
    });
    defer_to_mine(existing, fresh);
}

fn discover<'a>(
    prefs: &crate::alerts::Preferences,
    notices: &[reminders::Notice],
    news: &[news::Post],
    me: &school_news::Student,
    tasks: impl IntoIterator<Item = (u64, &'a str, &'a str, &'a str, &'a str)>,
    now: NaiveDateTime,
    scanned: &mut std::collections::HashSet<String>,
) -> (Vec<Adjust>, BTreeSet<String>) {
    use crate::alerts::Flag::*;
    let classes = me.classes;
    let mut edited = BTreeSet::new();

    // The group switch turns off both readers.
    let lessons = prefs.has(Lessons);
    let moves = lessons && prefs.has(Moves);
    let lessons_auto = prefs.has(LessonsAuto);
    let read: Vec<_> = news.iter().map(|p| p.change_source()).collect();
    let mut sources = vec![];
    // While reading is off, nothing is marked read, so turning it on reads what came meanwhile.
    if lessons {
        let mut latest = BTreeSet::new();
        for (at, kind, body, link, content) in notices {
            if !matches!(kind.as_str(), reminders::FORUM_NEW | reminders::FORUM_EDIT)
                || !latest.insert(link)
            {
                continue;
            }
            let key = format!("{link}|{at}");
            if !scanned.insert(key) {
                continue;
            }
            if kind == reminders::FORUM_EDIT {
                edited.insert(link.clone());
            }
            let (title, about) = body.split_once('\n').unwrap_or((body, ""));
            let course = about.rsplit_once(" · ").map_or(about, |(c, _)| c);
            let day = chrono::DateTime::from_timestamp(*at, 0)
                .map_or(now.date(), |t| t.with_timezone(&Local).date_naive());
            sources.push((title, content.as_str(), Some(course), link.as_str(), day));
        }
    }
    let mut fresh = vec![];
    let mut seen = vec![];
    for (title, text, course, link, day) in sources {
        seen.push(link.to_owned());
        let source = Source {
            title,
            text,
            course,
            link,
            day,
        };
        for mut a in detect_notice(&source, classes, !edited.contains(link)) {
            if a.last(classes) >= now.date() {
                if !lessons_auto {
                    a.state = State::Pending;
                    a.auto = false;
                }
                fresh.push(a);
            }
        }
    }
    scanned.extend(seen);
    if lessons {
        for (post, &(title, ref text, link, day)) in news.iter().zip(&read) {
            // The text may only arrive after the title.
            if !scanned.insert(format!("{link}|{}", text.len())) {
                continue;
            }
            fresh.extend(school_news::read(post, me));
            for c in classes {
                if text.contains(&c.code) || title.contains(&c.code) {
                    let source = Source {
                        title,
                        text,
                        course: None,
                        link,
                        day,
                    };
                    fresh.extend(exams(&source, c).into_iter().filter(|a| a.date >= me.today));
                }
            }
        }
    }
    if moves {
        let posts: Vec<Post> = read.iter().map(|p| (p.0, &*p.1, p.2, p.3)).collect();
        for t in tasks {
            if let Some(a) = due_change(t, &posts, now) {
                fresh.push(a);
            }
        }
    }
    (fresh, edited)
}

// Supersede the old automatic reading of a revised post. Keep manual decisions.
fn reconcile(changes: &mut Vec<Adjust>, fresh: &[Adjust], edited: &BTreeSet<String>) -> bool {
    let count = changes.len();
    // The text came after the title: what it says takes the place of "open it".
    changes.retain(|a| {
        a.kind != Kind::Look
            || a.state != State::Pending
            || !fresh
                .iter()
                .any(|b| b.link == a.link && b.kind != Kind::Look)
    });
    changes.retain(|a| {
        !edited.contains(&a.link)
            || a.kind == Kind::Due
            || (!a.auto && a.state != State::Pending)
            || fresh.iter().any(|b| {
                a.id == b.id
                    && a.start == b.start
                    && a.end == b.end
                    && a.room == b.room
                    && a.lasting == b.lasting
                    && a.scope == b.scope
                    && a.label == b.label
                    && a.quote == b.quote
            })
    });
    changes.len() != count
}

#[cfg(not(lumus_mobile))]
impl App {
    // Reads notices not read before, keeps what they say, and drops changes whose day has passed.
    pub(super) fn scan_changes(&mut self) {
        // Suggestions the student asked their assistant for are always listed.
        let mut fresh = if self.preview {
            vec![]
        } else {
            take_proposals(&self.portal.classes)
        };
        let mut scanned = std::mem::take(&mut self.scanned);
        let tasks = self.tasks_from_news();
        let (found, edited) = discover(
            &self.alerts.prefs,
            if self.preview {
                &self.notices
            } else {
                &self.raw_notices
            },
            &self.news.posts,
            &school_news::Student {
                classes: &self.portal.classes,
                exams: &self.portal.exams,
                studies: &self.studies,
                year: self.news.year.or_else(news::saved_intake),
                today: self.now.date(),
            },
            tasks,
            self.now,
            &mut scanned,
        );
        fresh.extend(found);
        self.scanned = scanned;
        let mut changed = reconcile(&mut self.changes, &fresh, &edited);
        changed |= flag_lost(&mut self.changes, &self.portal.classes);
        retain_new(&self.changes, &mut fresh);
        changed |= !fresh.is_empty();
        self.alert_changes(&fresh);
        self.changes.extend(fresh);
        let today = self.now.date();
        let classes = &self.portal.classes;
        let before = self.changes.len();
        self.changes.retain(|a| a.last(classes) >= today);
        changed |= before != self.changes.len();
        if changed && !self.preview {
            save(&self.changes);
        }
        self.show_forum_exams();
    }
    pub(super) fn show_forum_exams(&mut self) {
        self.exams.forum = forum_exams(&self.changes, &self.portal.classes);
        self.exams.merge_portal();
    }
    // One system notification for the changes just found, when the student wants them.
    fn alert_changes(&self, fresh: &[Adjust]) {
        use crate::alerts::Flag::*;
        let prefs = &self.alerts.prefs;
        // Exam times the app filled in by itself are not worth a ping.
        let fresh: Vec<&Adjust> = fresh
            .iter()
            .filter(|a| !(a.kind == Kind::Exam && a.state == State::Applied))
            .collect();
        let Some(first) = fresh.first() else { return };
        // One notice is one change here, however many lessons it is about.
        let shown: Vec<_> = fresh.iter().copied().enumerate().collect();
        let count = school_news::leads(&shown).len();
        if self.preview
            || !prefs.has(Enabled)
            || !prefs.has(ChangeAlert)
            || prefs.quiet(self.now.hour())
        {
            return;
        }
        let title = if fresh.iter().all(|a| a.state == State::Pending) {
            "Lịch có thể đã thay đổi"
        } else {
            "Lịch đã được cập nhật"
        };
        let whole: Vec<&Adjust> = fresh
            .iter()
            .copied()
            .filter(|a| first.same_card(a))
            .collect();
        let mut body = if whole.len() > 1 || first.kind == Kind::Look {
            let (title, lines) = school_news::card(&whole);
            format!("{title}. {}", lines[0])
        } else {
            format!("{}: {}", first.name, first.summary())
        };
        if count > 1 {
            body.push_str(&format!(" và {} thay đổi khác", count - 1));
        }
        std::thread::spawn(move || {
            if let Err(e) = platform::notify(title, &body, "") {
                crate::shared::errlog::write(e);
            }
        });
    }
    pub(super) fn adjust_action(&mut self, action: Action) -> Task<Msg> {
        let (Action::Accept(i) | Action::Dismiss(i) | Action::Acknowledge(i)) = action;
        let Some(a) = self.changes.get(i) else {
            return Task::none();
        };
        let notice = school_news::notice(a).to_owned();
        if !notice.is_empty() {
            if matches!(action, Action::Dismiss(_)) {
                self.reports.after = Some((self.page, self.section, ResultInfo::change(a)));
            }
            let (from, to) = match action {
                Action::Accept(_) => (State::Pending, Some(State::Applied)),
                Action::Dismiss(_) => (a.state, Some(State::Dismissed)),
                Action::Acknowledge(_) => (State::Applied, None),
            };
            if let Err(e) =
                school_news::answer(&mut self.changes, &self.portal.classes, &notice, from, to)
            {
                self.error = Some(e.into());
                return Task::none();
            }
            if !self.preview {
                save(&self.changes);
                self.save_error |= SAVE_FAILED.swap(false, std::sync::atomic::Ordering::Relaxed);
            }
            self.show_forum_exams();
            return Task::none();
        }
        if matches!(action, Action::Acknowledge(_)) {
            self.changes[i].auto = false;
            self.changes[i].offer_undo = false;
            if !self.preview {
                save(&self.changes);
                self.save_error |= SAVE_FAILED.swap(false, std::sync::atomic::Ordering::Relaxed);
            }
            return Task::none();
        }
        if matches!(action, Action::Accept(_)) && !a.still_matches(&self.portal.classes) {
            self.error = Some("Buổi học đã thay đổi. Hãy kiểm tra lại lịch.".into());
            return Task::none();
        }
        let mut a = a.clone();
        if matches!(action, Action::Accept(_)) && a.kind == Kind::Due && a.missing_time() {
            let typed = if self.change_time.0 == a.id {
                self.change_time.1.as_str()
            } else {
                ""
            };
            match a.entered_time(&format!("{typed} {}", a.due())) {
                Ok(t) => a.start = Some(t),
                Err(e) => {
                    self.error = Some(e.into());
                    return Task::none();
                }
            }
        }
        if matches!(action, Action::Accept(_)) && a.missing_time() {
            self.error = Some(
                "Thông báo của trường chưa ghi rõ giờ nên Lumus chưa đổi lịch. Mở bài gốc để xem."
                    .into(),
            );
            return Task::none();
        }
        if a.kind == Kind::Due {
            let (task, new, before) = (a.task, a.due(), a.before.clone());
            let now_due = self
                .tasks_from_news()
                .into_iter()
                .find(|t| t.0 == task)
                .map(|t| t.2.to_owned());
            let target = match action {
                Action::Accept(_) if now_due.as_deref().is_some_and(|d| can_move(d, &before)) => {
                    Some(new)
                }
                Action::Accept(_) => return Task::none(),
                // Undo puts the old deadline back, unless the student has changed it since.
                Action::Dismiss(_) if a.state == State::Applied && now_due == Some(new) => {
                    Some(before)
                }
                Action::Dismiss(_) => None,
                Action::Acknowledge(_) => None,
            };
            if let Some(due) = target
                && !self.move_due(task, &due)
            {
                self.save_error = true;
                return Task::none();
            }
        }
        self.changes[i].start = a.start;
        let a = &mut self.changes[i];
        if matches!(action, Action::Dismiss(_)) {
            self.reports.after = Some((self.page, self.section, ResultInfo::change(a)));
        }
        a.offer_undo = matches!(action, Action::Accept(_))
            && (a.kind == Kind::Due || a.scope.is_some() || a.id.starts_with("scan|"));
        a.state = match action {
            Action::Accept(_) => State::Applied,
            Action::Dismiss(_) => State::Dismissed,
            Action::Acknowledge(_) => State::Applied,
        };
        if !self.preview {
            save(&self.changes);
            self.save_error |= SAVE_FAILED.swap(false, std::sync::atomic::Ordering::Relaxed);
        }
        self.show_forum_exams();
        Task::none()
    }
    pub(super) fn lessons_on(&self, day: NaiveDate) -> Vec<Lesson<'_>> {
        lessons(&self.portal.classes, &self.changes, day, &self.ended)
    }
    // Changes to ask about, and those applied on their own, for the Today page.
    pub(super) fn changes_to_show(&self) -> Vec<(usize, &Adjust)> {
        let news_tasks = self.tasks_from_news();
        self.changes
            .iter()
            .enumerate()
            .filter(|(_, a)| {
                a.state == State::Pending || ((a.auto || a.offer_undo) && a.state == State::Applied)
            })
            .filter(|(_, a)| a.last(&self.portal.classes) >= self.now.date())
            .filter(|(_, a)| {
                if a.kind == Kind::Due && a.state == State::Pending {
                    news_tasks
                        .iter()
                        .find(|t| t.0 == a.task)
                        .is_some_and(|t| can_move(t.2, &a.before))
                } else {
                    true
                }
            })
            .collect()
    }
}

// A capture has no trusted publication date or associated course. Require a unique
// user-selected course, and never turn an imported suggestion into a lasting change.
fn scan_change(
    classes: &[Class],
    course: &str,
    quote: &str,
    posted: Option<NaiveDate>,
    today: NaiveDate,
) -> Option<Adjust> {
    let name = normalize(course);
    if name.is_empty() || quote.chars().count() > 240 {
        return None;
    }
    let codes: BTreeSet<_> = classes
        .iter()
        .filter(|c| normalize(&c.name) == name || normalize(&c.code) == name)
        .map(|c| c.code.as_str())
        .collect();
    if codes.len() != 1 {
        return None;
    }
    let code = codes.first()?;
    let item = crate::intelligence::analyze(quote, posted)
        .into_iter()
        .find(|r| matches!(r.kind.as_str(), "online" | "off" | "room" | "makeup"))?;
    let day = item.date.parse::<NaiveDate>().ok()?;
    if day < today {
        return None;
    }
    let src = Source {
        title: "",
        text: quote,
        course: Some(code),
        link: "",
        day: posted.unwrap_or(day),
    };
    let mut found = detect(&src, classes);
    if found.len() != 1 {
        return None;
    }
    let mut a = found.pop()?;
    if a.lasting
        || (matches!(a.kind, Kind::Room | Kind::Off) && a.scope.is_none())
        || a.date != day
        || a.missing_time()
        || !matches!(a.kind, Kind::Off | Kind::Room | Kind::Makeup)
    {
        return None;
    }
    a.auto = false;
    a.state = State::Pending;
    a.id = format!("scan|{}|{}", a.id, a.room);
    Some(a)
}
#[cfg(not(lumus_mobile))]
impl App {
    pub(super) fn propose_scan(
        &mut self,
        course: &str,
        quote: &str,
        posted: Option<NaiveDate>,
    ) -> bool {
        let Some(a) = scan_change(&self.portal.classes, course, quote, posted, self.now.date())
        else {
            return false;
        };
        if self.changes.iter().any(|v| v.id == a.id) {
            return false;
        }
        self.changes.push(a);
        if !self.preview {
            save(&self.changes);
        }
        true
    }
}

#[cfg(all(test, not(lumus_mobile)))]
mod tests {
    use super::*;
    #[test]
    fn edited_due_survives_undo() {
        assert!(!can_move("10:00 20/12/2026", "09:00 20/12/2026"));
        assert!(can_move("09:00 20/12/2026", "09:00 20/12/2026"));
    }
    fn day(m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, m, d).unwrap()
    }
    fn sample() -> Vec<Class> {
        let lesson = |code: &str, name: &str, group: &str, room: &str, weekday, first, last| {
            let (start, end) = portal::hours(room, first, last).unwrap();
            Class {
                term: "26-27/1".into(),
                code: code.into(),
                name: name.into(),
                group: group.into(),
                kind: String::new(),
                room: room.into(),
                day: weekday,
                start,
                end,
                from: day(9, 14),
                until: day(12, 31),
            }
        };
        vec![
            // Wednesdays and Saturdays.
            lesson(
                "CSC10006",
                "Cơ sở dữ liệu",
                "24TNT1TN/1",
                "cs2:E207",
                2,
                1,
                4,
            ),
            lesson(
                "CSC10006",
                "Cơ sở dữ liệu",
                "24TNT1TN/1",
                "cs2:F104",
                5,
                6,
                9,
            ),
            lesson(
                "MTH00051",
                "Toán ứng dụng và thống kê",
                "24TNT1TN",
                "cs2:E203",
                0,
                3,
                5,
            ),
        ]
    }
    fn forum<'a>(title: &'a str, text: &'a str, course: &'a str) -> Source<'a> {
        Source {
            title,
            text,
            course: Some(course),
            link: "https://courses/discuss.php?d=1",
            day: day(12, 14),
        }
    }
    #[test]
    fn a_clear_cancellation_applies_and_a_wrong_weekday_waits() {
        let classes = sample();
        let list = detect(
            &forum(
                "Thông báo nghỉ học",
                "Lớp nghỉ học ngày 16/12 do thầy đi công tác.",
                "Cơ sở dữ liệu - 24TN",
            ),
            &sample(),
        );
        assert_eq!(list.len(), 1);
        assert_eq!(
            (list[0].kind, list[0].date, list[0].state),
            (Kind::Off, day(12, 16), State::Applied)
        );
        let lessons = lessons(&classes, &list, day(12, 16), &Default::default());
        assert!(lessons[0].off && lessons[0].note == Some("Nghỉ"));
        // 17/12 is a Thursday, when this course has no lesson.
        let list = detect(
            &forum(
                "Nghỉ",
                "Tuần này lớp tạm nghỉ 17/12.",
                "Cơ sở dữ liệu - 24TN",
            ),
            &sample(),
        );
        assert_eq!(list[0].state, State::Pending);
    }
    #[test]
    fn make_up_lessons_and_room_changes() {
        let classes = sample();
        let list = detect(
            &forum(
                "Học bù",
                "Lớp học bù ngày 19/12, tiết 1-4, phòng E301.",
                "Cơ sở dữ liệu - 24TN",
            ),
            &sample(),
        );
        assert_eq!(
            list[0].summary(),
            "Học bù 19/12, 07:30 đến 11:00, phòng E301"
        );
        assert_eq!(list[0].state, State::Applied);
        let added = lessons(&classes, &list, day(12, 19), &Default::default());
        assert!(
            added
                .iter()
                .any(|l| l.note == Some("Học bù") && l.room == "E301")
        );
        let ended = serde_json::from_str(r#"[["26-27/1","CSC10006","2026-12-18"]]"#).unwrap();
        assert!(
            !lessons(&classes, &list, day(12, 19), &ended)
                .iter()
                .any(|l| l.note == Some("Học bù"))
        );
        // The course meets twice a week, so a lasting move must say which lesson it means.
        let moved = detect(
            &forum(
                "Đổi phòng",
                "Từ ngày 16/12 lớp chuyển sang phòng NĐH5.7.",
                "Cơ sở dữ liệu - 24TN",
            ),
            &sample(),
        );
        assert_eq!(
            (moved[0].room.as_str(), moved[0].lasting, moved[0].state),
            ("NĐH5.7", true, State::Pending)
        );
        let once = detect(
            &forum(
                "Đổi phòng",
                "Buổi học ngày 16/12 đổi phòng E202.",
                "Cơ sở dữ liệu - 24TN",
            ),
            &sample(),
        );
        assert_eq!((once[0].lasting, once[0].state), (false, State::Applied));
        let now = lessons(&classes, &once, day(12, 16), &Default::default());
        assert_eq!((now[0].room, now[0].note), ("E202", Some("Đổi phòng")));
        assert_eq!(
            lessons(&classes, &once, day(12, 23), &Default::default())[0].room,
            "cs2:E207"
        );
    }
    #[test]
    fn one_sentence_can_cancel_and_make_up() {
        let list = detect(
            &forum(
                "Thông báo",
                "Ngày 16/12 lớp nghỉ, học bù ngày 19/12 tiết 1-4 phòng E301.",
                "Cơ sở dữ liệu - 24TN",
            ),
            &sample(),
        );
        let got: Vec<_> = list.iter().map(|a| (a.kind, a.date, a.state)).collect();
        assert_eq!(
            got,
            [
                (Kind::Off, day(12, 16), State::Applied),
                (Kind::Makeup, day(12, 19), State::Applied)
            ]
        );
    }
    #[test]
    fn a_later_post_moves_a_deadline_made_from_news() {
        let now = exams::typed("10:00 14/12/2026").unwrap();
        let origin = (
            "Thông báo nộp hồ sơ xét học bổng khuyến khích học tập HK1",
            "Sinh viên nộp hồ sơ, hạn nộp đến 17h00 ngày 18/12/2026.",
            "https://hcmus.edu.vn/a",
            day(12, 1),
        );
        let task = (
            7,
            "Nộp hồ sơ học bổng",
            "17:00 18/12/2026",
            "https://hcmus.edu.vn/a",
            origin.0,
        );
        let extended = (
            "Thông báo gia hạn nộp hồ sơ xét học bổng khuyến khích học tập HK1",
            "Phòng Công tác sinh viên gia hạn, hạn nộp đến 17h00 ngày 23/12/2026.",
            "https://hcmus.edu.vn/b",
            day(12, 10),
        );
        let fees = (
            "Thông báo gia hạn đóng học phí",
            "Hạn đóng đến 17h00 ngày 25/12/2026.",
            "https://hcmus.edu.vn/c",
            day(12, 12),
        );
        let a = due_change(task, &[fees, extended, origin], now).unwrap();
        assert_eq!(
            (a.due().as_str(), a.state, a.task),
            ("17:00 23/12/2026", State::Pending, 7)
        );
        assert_eq!(a.summary(), "Hạn mới 17:00 23/12 (trước đó 17:00 18/12)");
        assert!(!a.auto);
        let undated = (
            extended.0,
            "Hạn nộp ngày 23/12/2026.",
            extended.2,
            extended.3,
        );
        let pending = due_change(task, &[undated], now).unwrap();
        assert!(pending.missing_time() && pending.entered_time(&pending.due()).is_err());
        assert_eq!(pending.due(), "23/12/2026");
        // A post that only partly repeats the title waits for the student.
        let partly = (
            "Nộp hồ sơ xét học bổng HK1 đợt bổ sung",
            "Nhà trường gia hạn, hạn nộp đến 17h00 ngày 23/12/2026.",
            "https://hcmus.edu.vn/d",
            day(12, 10),
        );
        assert_eq!(
            due_change(task, &[partly, origin], now).unwrap().state,
            State::Pending
        );
        // Unrelated posts, and posts that keep the old deadline, change nothing.
        assert!(due_change(task, &[fees, origin], now).is_none());
        let same = (
            extended.0,
            "Cập nhật danh sách, hạn nộp vẫn đến 17h00 ngày 18/12/2026.",
            extended.2,
            extended.3,
        );
        assert!(due_change(task, &[same, origin], now).is_none());
    }
    #[test]
    fn another_semester_or_cohort_does_not_move_a_deadline_by_itself() {
        let now = exams::typed("10:00 14/12/2026").unwrap();
        let state = |old: &str, new: &str| {
            let task = (
                7,
                "Hồ sơ",
                "17:00 18/12/2026",
                "https://hcmus.edu.vn/a",
                old,
            );
            let post = (
                new,
                "Hạn nộp đến 17h00 ngày 23/12/2026.",
                "https://hcmus.edu.vn/b",
                day(12, 10),
            );
            due_change(task, &[post], now).map(|a| a.state)
        };
        let old = "Nộp hồ sơ xét học bổng học kỳ 1";
        for new in [
            "Gia hạn nộp hồ sơ xét học bổng HK1",
            "Gia hạn nộp hồ sơ xét học bổng học kỳ I",
            "Gia hạn lần 2 nộp hồ sơ xét học bổng học kỳ 1 đến ngày 23/12/2026",
        ] {
            assert_eq!(state(old, new), Some(State::Pending), "{new}");
        }
        for new in [
            "Gia hạn nộp hồ sơ xét học bổng học kỳ 2",
            "Gia hạn nộp hồ sơ xét học bổng HK2",
            "Gia hạn nộp hồ sơ xét học bổng học kỳ II",
        ] {
            assert_eq!(state(old, new), None, "{new}");
        }
        for new in [
            "Gia hạn nộp hồ sơ xét học bổng học kỳ 1 khóa 2026",
            "Gia hạn nộp hồ sơ xét học bổng",
        ] {
            assert_eq!(state(old, new), Some(State::Pending), "{new}");
        }
    }
    #[test]
    fn notification_switches_decide_what_is_read_and_applied() {
        use crate::alerts::Flag::*;
        let mut app = App::new(true).0;
        app.changes.clear();
        // The preview's "Cơ sở dữ liệu" meets on Mondays.
        let mut monday = app.now.date() + chrono::Days::new(1);
        while monday.weekday() != chrono::Weekday::Mon {
            monday = monday + chrono::Days::new(1);
        }
        let at = app.now.and_utc().timestamp();
        let notice = |link: &str| {
            (
                at,
                "Bài mới trên diễn đàn".to_owned(),
                "Nghỉ học\nMạng máy tính - 24TN · Thầy A".to_owned(),
                link.to_owned(),
                format!("Lớp nghỉ học ngày {}.", monday.format("%d/%m/%Y")).into(),
            )
        };
        app.notices = vec![notice("https://courses/1")];
        app.alerts.prefs.flags.remove(&Lessons);
        app.scan_changes();
        assert!(app.changes.is_empty() && app.scanned.is_empty());
        app.alerts.prefs.flags.extend([Lessons]);
        app.alerts.prefs.flags.remove(&LessonsAuto);
        app.scan_changes();
        assert_eq!(app.changes.len(), 1);
        assert_eq!(
            (app.changes[0].state, app.changes[0].date),
            (State::Pending, monday)
        );
        app.alerts.prefs.flags.insert(LessonsAuto);
        app.notices.push(notice("https://courses/2"));
        app.scan_changes();
        assert_eq!(app.changes[1].state, State::Applied);
        assert!(app.lessons_on(monday).iter().any(|l| l.off));
        // A cancelled lesson leaves the pages until Lịch is asked to show it.
        let off = |app: &App| {
            let blocks = app.blocks(monday);
            blocks.iter().any(|b| b.kind == planner::Kind::Off)
        };
        assert!(!off(&app));
        let _ = app.update(Msg::ShowOff(true));
        assert!(off(&app));
        let _ = app.update(Msg::Section(TODAY));
        assert!(!off(&app));
    }
    #[test]
    fn rooms_and_periods_are_not_read_as_days() {
        let (_, folded) = fold("Phòng NĐH5.7, tiết 1-4, ngày 20/12");
        assert_eq!(dates(&folded, day(12, 14)), [day(12, 20)]);
        assert_eq!(
            dates("ngay 5/1", day(12, 14)),
            [NaiveDate::from_ymd_opt(2027, 1, 5).unwrap()]
        );
    }
    #[test]
    fn a_revised_post_replaces_automatic_sittings_only() {
        let classes = sample();
        let source = forum(
            "Thi thực hành",
            "Thi thực hành ngày 19/12 lúc 8h",
            "Cơ sở dữ liệu",
        );
        let mut old = detect(&source, &classes);
        assert_eq!(old.len(), 1);
        let fresh = detect(
            &Source {
                text: "Thi thực hành ngày 20/12 lúc 8h",
                ..source
            },
            &classes,
        );
        assert!(reconcile(
            &mut old,
            &fresh,
            &BTreeSet::from([source.link.to_string()])
        ));
        assert!(old.is_empty());
        assert!(
            detect(
                &Source {
                    text: "Hủy lịch thi ngày 19/12 lúc 8h",
                    ..source
                },
                &classes
            )
            .is_empty()
        );
    }
    #[test]
    fn exams_set_in_the_forum_become_exams() {
        let classes = sample();
        let at = |h, m| NaiveTime::from_hms_opt(h, m, 0);
        // One sitting applies on its own and goes to the exam list.
        let one = detect(
            &forum(
                "Lịch vấn đáp",
                "Lớp vấn đáp đồ án vào 8h30 ngày 18/12 tại phòng E201.\nHạn nộp báo cáo 17/12 lúc 23h59.",
                "Cơ sở dữ liệu - 24TN",
            ),
            &classes,
        );
        assert_eq!(one.len(), 1);
        let a = &one[0];
        assert_eq!(
            (
                a.kind,
                a.date,
                a.start,
                a.room.as_str(),
                a.label.as_str(),
                a.state
            ),
            (
                Kind::Exam,
                day(12, 18),
                at(8, 30),
                "E201",
                "Vấn đáp",
                State::Applied
            )
        );
        assert_eq!(a.summary(), "Vấn đáp 18/12, 08:30, phòng E201");
        let mut dismissed = one.clone();
        dismissed[0].state = State::Dismissed;
        let mut repeat = one.clone();
        retain_new(&dismissed, &mut repeat);
        assert!(repeat.is_empty());
        let list = forum_exams(&one, &classes);
        assert_eq!(list[0].1.at, day(12, 18).and_time(at(8, 30).unwrap()));
        assert_eq!(list[0].1.class, "24TNT1TN/1");
        // One sitting per group waits for the student to pick theirs.
        let groups = detect(
            &forum(
                "Lịch thi giữa kỳ",
                "Nhóm 1: ngày 19/12 lúc 7g30\nNhóm 2: 14h ngày 20/12",
                "Cơ sở dữ liệu",
            ),
            &classes,
        );
        let got: Vec<_> = groups
            .iter()
            .map(|a| (a.date, a.start, a.state, a.mid))
            .collect();
        assert_eq!(
            got,
            [
                (day(12, 19), at(7, 30), State::Pending, true),
                (day(12, 20), at(14, 0), State::Pending, true)
            ]
        );
        // A day without a time, or a past day, says nothing.
        let vague = forum(
            "Seminar",
            "Seminar ngày 21/12, giờ sẽ báo sau. Buổi 10/12 lúc 8h đã xong.",
            "Cơ sở dữ liệu",
        );
        assert!(detect(&vague, &classes).is_empty());
        // A make-up lesson in a post that points to the exam schedule stays a lesson.
        let makeup = forum(
            "Thông báo",
            "Các bạn xem lịch thi trên Portal. Lớp học bù ngày 19/12 lúc 7h30 tại phòng E301.",
            "Cơ sở dữ liệu",
        );
        let kinds: Vec<_> = detect(&makeup, &classes).iter().map(|a| a.kind).collect();
        assert_eq!(kinds, [Kind::Makeup]);

        let jan = NaiveDate::from_ymd_opt(2027, 1, 5).unwrap();
        assert_eq!(
            dates("28/12", jan),
            vec![NaiveDate::from_ymd_opt(2026, 12, 28).unwrap()]
        );
        assert_eq!(
            dates("10/01", jan),
            vec![NaiveDate::from_ymd_opt(2027, 1, 10).unwrap()]
        );
        let dec = NaiveDate::from_ymd_opt(2026, 12, 20).unwrap();
        assert_eq!(
            dates("15/11", dec),
            vec![NaiveDate::from_ymd_opt(2026, 11, 15).unwrap()]
        );
    }

    #[test]
    fn acknowledge_hides_applied_change_without_reverting() {
        let mut app = App::new(true).0;
        let idx = app
            .changes
            .iter()
            .position(|a| a.state == State::Applied && a.auto)
            .expect("preview includes an auto-applied change");
        assert!(app.changes_to_show().into_iter().any(|(i, _)| i == idx));
        let _ = app.adjust_action(Action::Acknowledge(idx));
        assert_eq!(app.changes[idx].state, State::Applied);
        assert!(!app.changes[idx].auto);
        assert!(!app.changes_to_show().into_iter().any(|(i, _)| i == idx));
    }
}

#[cfg(all(test, not(lumus_mobile)))]
pub(super) fn replay_changes(
    prefs: &crate::alerts::Preferences,
    post: &news::Post,
    classes: &[Class],
    scanned: &mut std::collections::HashSet<String>,
    changes: &mut Vec<Adjust>,
) -> Vec<Adjust> {
    let (mut fresh, edited) = discover(
        prefs,
        &[],
        std::slice::from_ref(post),
        &school_news::Student {
            classes,
            exams: &[],
            studies: &crate::Studies::saved(),
            year: news::saved_intake(),
            today: Local::now().date_naive(),
        },
        [],
        Local::now().naive_local(),
        scanned,
    );
    reconcile(changes, &fresh, &edited);
    retain_new(changes, &mut fresh);
    changes.extend_from_slice(&fresh);
    fresh
}

#[cfg(test)]
mod intelligence_schedule {
    use super::*;
    fn class() -> Class {
        Class {
            term: "26-27/1".into(),
            code: "CSC10006".into(),
            name: "Cơ sở dữ liệu".into(),
            group: "24TN".into(),
            kind: "TH".into(),
            room: "E207".into(),
            day: 3,
            start: NaiveTime::from_hms_opt(7, 30, 0).unwrap(),
            end: NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
            from: "2026-09-01".parse().unwrap(),
            until: "2026-12-31".parse().unwrap(),
        }
    }
    fn detect_text(text: &str, classes: &[Class]) -> Vec<Adjust> {
        detect(
            &Source {
                title: "Thông báo",
                text,
                course: Some("CSC10006"),
                link: "https://example.org/notice",
                day: "2026-12-21".parse().unwrap(),
            },
            classes,
        )
    }
    #[test]
    fn relative_online_is_not_permanent() {
        let mut list = detect_text("Thứ Năm tuần này lớp chuyển sang học online.", &[class()]);
        assert_eq!(list.len(), 1);
        assert!(!list[0].lasting && !list[0].auto);
        assert_eq!(list[0].state, State::Pending);
        let day = "2026-12-24".parse().unwrap();
        assert_eq!(list[0].date, day);
        list[0].state = State::Applied;
        let mut other = class();
        other.group = "25TN".into();
        let classes = [class(), other];
        let shown = lessons(&classes, &list, day, &Default::default());
        assert_eq!(shown[0].room, "Trực tuyến");
        assert_eq!(shown[1].room, "E207");
        assert!(detect_text("Thứ Năm tuần này lớp chuyển sang học online.", &classes).is_empty());
    }
    #[test]
    fn captures_require_a_matching_lesson() {
        let date = "2026-12-21".parse().unwrap();
        assert!(
            scan_change(
                &[class()],
                "CSC10006",
                "Nghỉ học ngày 25/12/2026",
                Some(date),
                date
            )
            .is_none()
        );
        assert!(
            scan_change(
                &[class()],
                "CSC10006",
                "Thứ Năm tuần này nghỉ học",
                None,
                date
            )
            .is_none()
        );
        let a = scan_change(
            &[class()],
            "CSDL",
            "Thứ Năm tuần này nghỉ học",
            Some(date),
            date,
        );
        assert!(a.is_none());
        let a = scan_change(
            &[class()],
            "CSC10006",
            "Thứ Năm tuần này nghỉ học",
            Some(date),
            date,
        )
        .unwrap();
        assert_eq!(a.state, State::Pending);
        assert!(!a.auto);
    }
    #[test]
    fn edited_notice_has_no_reliable_relative_day() {
        let source = Source {
            title: "",
            text: "Thứ Năm tuần này lớp chuyển sang học online.",
            course: Some("CSC10006"),
            link: "",
            day: "2026-12-21".parse().unwrap(),
        };
        assert!(detect_notice(&source, &[class()], false).is_empty());
    }
    #[test]
    fn corrections_do_not_cancel_class() {
        for text in [
            "Nghỉ học ngày 24/12?",
            "Có lẽ nghỉ học ngày 24/12.",
            "Không nghỉ học ngày 24/12.",
            "Chưa có quyết định nghỉ học ngày 24/12.",
            "Nếu nghỉ học ngày 24/12 sẽ báo sau.",
        ] {
            assert!(detect_text(text, &[class()]).is_empty());
        }
    }
}
