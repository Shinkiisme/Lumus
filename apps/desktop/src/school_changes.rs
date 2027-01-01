// What a general notice of the school or a faculty changes in the student's own timetable: days
// off, rooms, days and hours, make-up days, online lessons, exams. Nothing here is applied by
// itself. A notice that is about the student but gives no detail only asks them to read it.
use super::*;
use regex_lite::Regex;
use unicode_normalization::UnicodeNormalization;

// Ids of these changes start with this and the link, so one notice makes one card.
const MARK: &str = "tin|";
const ONLINE_ROOM: &str = "Trực tuyến";
// How long a notice without details is worth a reminder.
pub(super) const FRESH: i64 = 14;

pub(super) struct Student<'a> {
    pub classes: &'a [Class],
    pub exams: &'a [portal::Exam],
    pub studies: &'a crate::Studies,
    pub year: Option<i32>,
    pub today: NaiveDate,
}

macro_rules! rx {
    ($name:ident, $pattern:expr) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| regex($pattern));
    };
}

rx!(
    OFF,
    r"\bxnghi (?:hoc|le|tet|bu|day|giang|ngay|cac ngay|buoi|giua|he|den|het|tu|bsang|bchieu|btoi|thu|chu nhat)\b|\b(?:duoc|tam|cho|se|thoi gian|lich) xnghi\b|\bkhong (?:to chuc|bo tri) (?:day|hoc|giang day|lop)|\btam (?:ngung|dung|hoan) (?:viec )?(?:to chuc )?(?:day|hoc|giang day|cac lop|thuc hanh|thuc tap)"
);
// A day off that is asked for, counted or only possible is not one.
rx!(
    NOT_OFF,
    r"\bbneu\b|\bkhong (?:duoc )?xnghi|du kien|\bco the\b|\bxin (?:tam )?xnghi|\bdon (?:xin )?(?:tam )?xnghi|xnghi hoc tam thoi|tam xnghi hoc (?:tam thoi|co thoi han|de|do|vi|theo)|khong phep|thoi hoc|\bso (?:buoi|ngay|tiet) xnghi|(?:ngoai tru|\btru|khong (?:ke|tinh)) (?:cac )?(?:ngay )?(?:xnghi|le)|muon xnghi|dinh chinh|thu hoi|hoc binh thuong|ngay xnghi (?:le|tet|hang tuan)[^.]{0,20}(?:theo quy dinh|khong lam viec)|bao luu"
);
rx!(
    MAKEUP,
    r"\b(?:hoc|day|giang|lam|xep) bu\b|\bbu (?:cho|vao)\b"
);
rx!(
    BACK,
    r"\b(?:hoc|tro|quay|di hoc|day hoc) (?:lai|tro lai)\b|tiep tuc (?:hoc|lich)|bat dau (?:hoc|lai)"
);
rx!(
    ONLINE,
    r"(?:giang day|day|hoc tap|hoc|lop|buoi)\b[^.]{0,80}\b(?:truc tuyen|online)\b"
);
rx!(
    TO_ONLINE,
    r"\b(?:chuyen|trien khai|to chuc|thuc hien|ap dung|bat dau|se|duoc|viec (?:day|hoc|giang day)|hoc (?:tap )?(?:truc tuyen|online) (?:tu|trong|den))\b"
);
rx!(
    ROOM_CHANGE,
    r"(?:doi|chuyen|dieu chinh|cap nhat|bo tri|hoc tai|hoc o)\b[^.]{0,60}\bphong\b|\bphong (?:hoc |thi |thuc hanh )?moi\b|(?:doi|chuyen)[^.]{0,20}dia diem hoc"
);
rx!(
    EXAM,
    r"\b(?:phong|lich|ca|ngay|gio|thoi gian|buoi|ky|dot) thi\b|\bthi (?:cuoi|giua|ket thuc|lai|hoc ky|hk|thuc hanh|ly thuyet|van dap)\b|\bxnghi thi\b"
);
rx!(
    EXAM_MOVES,
    r"\b(?:thay doi|doi|dieu chinh|chuyen|hoan|huy|tam dung|tam ngung)\b.{0,25}\b(?:(?:lich|phong|ca|buoi|ngay|gio|thoi gian|ke hoach|hoat dong)(?: to chuc)? thi|thi (?:cuoi|giua|hoc ky|ket thuc))\b|\b(?:lich|phong|ca|buoi|ngay|thoi gian) thi\b.{0,25}\b(?:thay doi|duoc doi|se doi|doi sang|dieu chinh|hoan lai|tam hoan)\b"
);
rx!(
    SHIFT,
    r"\b(?:doi|dieu chinh|chuyen|thay doi|hoan)\b[^.]{0,200}?\b(?:sang|qua|thanh)\b"
);
// Titles that say the timetable changes, for notices whose details cannot be read.
rx!(
    ABOUT_CHANGE,
    r"\b(?:doi|dieu chinh|chuyen|hoan|huy|bo sung)\b.{0,30}\b(?:thoi khoa bieu|tkb|(?:gio|thoi gian) (?:cua |cac )*tiet|(?:lich|phong|buoi|ca|gio) (?:hoc|thi|thuc hanh|ly thuyet|giang day|day))\b|\b(?:phong|lich) (?:hoc|thi) moi\b|\bxnghi hoc\b|\b(?:hoc|day) bu\b|\b(?:chuyen|trien khai|to chuc|thuc hien)\b.{0,50}\b(?:truc tuyen|online)\b"
);
// Exams and courses that are not part of the student's timetable.
rx!(
    ELSEWHERE,
    r"danh gia nang luc|tuyen sinh|tien si|cao hoc|olympic|ngoai ngu|toeic|ielts|hoc bong|co van|lich truc"
);
rx!(
    PARTIAL,
    r"\bmot so (?:nhom |ca |buoi )?(?:lop|mon|hoc phan|nhom|buoi|ca|phong|sinh vien|khoa|tiet|chuyen de)\b|\bdanh sach\b|\bcac (?:hoc phan|mon) (?:tam|hoan|doi|xnghi|dieu chinh)\b|\b(?:cac|nhung) (?:lop|hoc phan|mon|mon hoc|lop hoc phan)(?: hoc phan| hoc)? (?:sau|duoi day|ben duoi|trong|co ten|theo|duoc liet ke)\b|\btheo (?:file|tep|link|danh sach|bang)\b|\b(?:xthay|xco|giang vien|gv|gvlt|ths|ts|pgs)\b[^.]{0,60}\bxnghi\b"
);
rx!(CODE, r"\b[A-Z]{3}\d{5}\b");
rx!(
    GROUP,
    r"\b\d{2}(?:_\d+|[A-Z]{2,}[A-Za-z0-9]*)(?:-[A-Z]{2,}[A-Za-z0-9]*)?"
);
rx!(GROUP_MORE, r"^\s*(?:[+,&]|và)\s*(\d{1,2})\b");
rx!(
    WEEKDAY,
    r"\b(?:(?:thu|t\.?) ?(hai|ba|tu|nam|sau|bay|[2-7])|(chu nhat|cn))\b"
);
rx!(
    SPAN,
    r"\b(\d{1,2})(?:[hg](\d{2})?|:(\d{2})) ?(?:-|den|toi) ?(\d{1,2})(?:[hg](\d{2})?|:(\d{2}))"
);
rx!(
    PART,
    r"\bb(sang|chieu|toi)\b(?: (?:thu|ngay|chu nhat|tiet|\d|\()|,)|\bbuoi b(sang|chieu|toi)\b"
);
rx!(
    NEW_ROOM,
    r"\b(?:sang|den|qua|moi|thanh|tai|ve|vao|o|la)\b[ :]*(?:la )?(?:phong )?(?:hoc |may |thuc hanh |thi )?(?:so )?[ :]*([a-z]{1,4}[a-z0-9]*[-_.:]?\d[a-z0-9._-]*)"
);
rx!(
    MARKER,
    r"^\s*(?:([IVX]+)|(\d{1,2})|([A-Za-z]))\s*[.)](?:\s+\S|[^\d\s])"
);
rx!(
    AUDIENCE,
    r"^(?:x?doi voi|danh cho|ap dung (?:cho|x?doi voi)|(?:cac )?chuong trinh|sinh vien (?:khoa|chuong trinh|thuoc|nam|dai hoc|he)|(?:tu |rieng )?khoa (?:tuyen )?(?:20)?\d\d\b)"
);

// Lowercase without accents, with the few words that would then read as another one kept apart,
// lunar days and the numbers of official papers left out, and every day written as dd/mm/yyyy.
fn plain(raw: &str) -> String {
    let mut s = format!(" {} ", raw.nfc().collect::<String>().to_lowercase());
    for (word, safe) in [
        ("nghỉ", "xnghi"),
        ("sáng", "bsang"),
        ("chiều", "bchieu"),
        ("tối", "btoi"),
        ("nếu", "bneu"),
        ("thì", "bthi"),
        ("thị", "bthi"),
        ("thí", "bthi"),
        ("dõi", "xdoi"),
        ("đối", "xdoi"),
        ("đội", "xdoi"),
        ("đời", "xdoi"),
        ("đòi", "xdoi"),
        ("đôi", "xdoi"),
        ("chuyên", "xchuyen"),
        ("hoàn", "xhoan"),
        ("thầy", "xthay"),
        (" cô ", " xco "),
        ("–", "-"),
        ("—", "-"),
        ("→", " sang "),
        ("=>", " sang "),
        ("->", " sang "),
    ] {
        s = s.replace(word, safe);
    }
    let mut s = fold(&s).1.split_whitespace().collect::<Vec<_>>().join(" ");
    if !s.contains(|c: char| c.is_ascii_digit()) {
        return s;
    }
    rx!(ASIDE, r"\((?:nham|tuc|am lich|al)\b[^)]*\)");
    rx!(
        WORDS,
        r"\b(\d{1,2}) thang (\d{1,2})(?:(?: nam |/)(\d{4}))?\b"
    );
    rx!(
        LUNAR,
        r"\b\d{1,2}/\d{1,2}(?:/\d{4})?,? ?\(?(?:am lich|al\b)|\bhung vuong,? ?\(?(?:ngay |mung )?\d{1,2}/\d{1,2}(?:/\d{4})?"
    );
    rx!(
        PAPER,
        r"\bso:? ?[\w./-]*\d[\w./-]*,? ?\(?(?:ky |ban hanh |de )?ngay \d{1,2}/\d{1,2}/\d{4}"
    );
    for (find, with) in [
        (&*ASIDE, " "),
        (&*WORDS, "$1/$2/$3"),
        (&*LUNAR, " "),
        (&*PAPER, " "),
    ] {
        s = find.replace_all(&s, with).into_owned();
    }
    // A day written without its year leaves a slash behind.
    s = s.replace("/ ", " ").trim_end_matches('/').to_owned();
    // "01, 02 và 03/01/2027" names three days.
    rx!(
        BARE,
        r"\b(\d{1,2})( ?(?:,|&|-|va|den het|den|toi) ?(?:ngay )?)(\d{1,2})/(\d{1,2})(/\d{4})?\b"
    );
    for _ in 0..12 {
        let Some(c) = BARE.captures_iter(&s).find(|c| {
            let at = c.get(0).unwrap().start();
            let (left, right): (u32, u32) = (c[1].parse().unwrap(), c[3].parse().unwrap());
            (1..right).contains(&left)
                && !s[..at].ends_with(['/', '.', ':', '-'])
                && !["tiet ", "khoa ", "lop ", "ca ", "nhom "]
                    .iter()
                    .any(|w| s[..at].ends_with(w))
        }) else {
            break;
        };
        let whole = c.get(0).unwrap();
        let month = format!("/{}{}", &c[4], c.get(5).map_or("", |y| y.as_str()));
        let put = format!("{}{month}{}{}{month}", &c[1], &c[2], &c[3]);
        s.replace_range(whole.range(), &put);
    }
    s
}

#[derive(Clone, Debug, PartialEq)]
enum Days {
    Unsaid,
    On(Vec<NaiveDate>),
    // From that day on, with no end given.
    From(NaiveDate),
    // Already so, and up to that day.
    Until(NaiveDate),
}
fn days(text: &str, posted: NaiveDate) -> Days {
    const FILL: &str = r"(?:[\s,()]|thu \w+|chu nhat|bsang|bchieu|btoi|het|ngay|tuan|nam \d{4}|\d{1,2}(?:[hg]\d{0,2}|:\d\d)|luc|khi|cuoi|dau)*";
    static RANGE: LazyLock<Regex> =
        LazyLock::new(|| regex(&format!(r"^{FILL}(?:-|\bden\b|\btoi\b){FILL}$")));
    static SINCE: LazyLock<Regex> =
        LazyLock::new(|| regex(&format!(r"\b(?:tu|bat dau|ap dung){FILL}$")));
    static UNTIL: LazyLock<Regex> =
        LazyLock::new(|| regex(&format!(r"\b(?:den|toi) (?:het|cuoi)\b{FILL}$")));
    rx!(WEEK, r"\btuan(?: le)?(?: tu)?(?: ngay)? ?$");
    rx!(LENGTH, r"\b(\d{1,2}) tuan\b");
    let found = dated(text, posted);
    let (mut list, mut since, mut until) = (vec![], None, None);
    let mut i = 0;
    while let Some(&(start, end, day)) = found.get(i) {
        i += 1;
        let monday = day - chrono::Days::new(day.weekday().num_days_from_monday().into());
        let week = WEEK.is_match(&text[..start]);
        let first = if week { monday } else { day };
        if let Some(&(next, _, last)) = found.get(i)
            && RANGE.is_match(&text[end..next])
            && (1..=60).contains(&(last - first).num_days())
        {
            i += 1;
            list.extend(first.iter_days().take_while(|d| *d <= last));
        } else if SINCE.is_match(&text[..start]) {
            since = since.or(Some(first));
        } else if UNTIL.is_match(&text[..start]) {
            until = until.or(Some(day));
        } else if week {
            list.extend(monday.iter_days().take(7));
        } else {
            list.push(day);
        }
    }
    // "bắt đầu từ 21/02, trong 04 tuần"
    let weeks = LENGTH
        .captures(text)
        .and_then(|c| c[1].parse::<usize>().ok());
    match (list.is_empty(), since, until) {
        (false, ..) => Days::On(list),
        (_, Some(day), _) => match weeks.filter(|w| (1..=16).contains(w)) {
            Some(w) => Days::On(day.iter_days().take(7 * w).collect()),
            None => Days::From(day),
        },
        (_, _, Some(day)) => Days::Until(day),
        _ => Days::Unsaid,
    }
}

// Which lessons of a day or a week a sentence means.
#[derive(Clone, Debug, Default, PartialEq)]
struct Slot {
    weekdays: Vec<u32>,
    part: Option<usize>,
    periods: Option<(u32, u32)>,
    clock: Option<(NaiveTime, NaiveTime)>,
    // "TH" for practice, "LT" for the rest.
    kind: Option<&'static str>,
}
fn part_of(start: NaiveTime) -> usize {
    match start.hour() {
        ..12 => 0,
        12..17 => 1,
        _ => 2,
    }
}
impl Slot {
    fn read(text: &str) -> Self {
        rx!(ITS_DATE, r"^[ ,(]*(?:ngay )?\d{1,2}/\d");
        let weekdays = WEEKDAY
            .captures_iter(text)
            // "thứ 2 (16/03)" is one day, not every Monday.
            .filter(|c| !ITS_DATE.is_match(&text[c.get(0).unwrap().end()..]))
            .filter(|c| {
                // "lần thứ hai", "năm thứ ba" and "tuần thứ 5" are not days.
                !["lan ", "nam ", "tuan ", "ky ", "dot "]
                    .iter()
                    .any(|w| text[..c.get(0).unwrap().start()].ends_with(w))
            })
            .map(|c| match c.get(1).map(|d| d.as_str()) {
                Some("hai" | "2") => 0,
                Some("ba" | "3") => 1,
                Some("tu" | "4") => 2,
                Some("nam" | "5") => 3,
                Some("sau" | "6") => 4,
                Some("bay" | "7") => 5,
                _ => 6,
            })
            .collect();
        let mut parts: Vec<usize> = PART
            .captures_iter(text)
            .map(|c| match c.get(1).or(c.get(2)).unwrap().as_str() {
                "sang" => 0,
                "chieu" => 1,
                _ => 2,
            })
            .collect();
        parts.dedup();
        let number = |m: regex_lite::Match| m.as_str().parse::<u32>().ok();
        let clock = SPAN.captures(text).and_then(|c| {
            let at = |h: usize| {
                let minute = c.get(h + 1).or(c.get(h + 2)).and_then(number).unwrap_or(0);
                NaiveTime::from_hms_opt(number(c.get(h)?)?, minute, 0)
            };
            Some((at(1)?, at(4)?)).filter(|(a, b)| a < b)
        });
        rx!(ONE_PERIOD, r"\btiet (\d{1,2})\b");
        Self {
            weekdays,
            part: match parts[..] {
                [one] => Some(one),
                _ => None,
            },
            periods: PERIODS
                .captures(text)
                .and_then(|c| Some((c[1].parse().ok()?, c[2].parse().ok()?)))
                .or_else(|| {
                    let one = ONE_PERIOD.captures(text)?[1].parse().ok()?;
                    Some((one, one))
                }),
            clock,
            kind: lesson_kind(text),
        }
    }
    fn hours(&self, room: &str) -> Option<(NaiveTime, NaiveTime)> {
        self.periods
            .and_then(|(a, b)| portal::hours(room, a, b))
            .or(self.clock)
    }
    fn holds(&self, c: &Class) -> bool {
        self.kind.is_none_or(|k| (k == "TH") == (c.kind == "TH"))
            && (self.weekdays.is_empty() || self.weekdays.contains(&c.day))
            && match self.hours(&c.room) {
                Some((start, end)) => c.start < end && start < c.end,
                None => self.part.is_none_or(|p| p == part_of(c.start)),
            }
    }
}
fn lesson_kind(text: &str) -> Option<&'static str> {
    let has = |words: &[&str]| words.iter().any(|w| text.contains(w));
    match (
        has(&["thuc hanh", "thuc tap", "bthi nghiem"]),
        has(&["ly thuyet", "bai tap", "seminar"]),
    ) {
        (true, false) => Some("TH"),
        (false, true) => Some("LT"),
        _ => None,
    }
}

// Words, and each other sign as a word of its own; a dash inside a name says nothing.
fn split(s: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    for c in s.chars() {
        if c.is_alphanumeric() {
            out.last_mut().unwrap().push(c);
        } else {
            if !c.is_whitespace() && c != '-' {
                out.push(c.into());
            }
            out.push(String::new());
        }
    }
    out.retain(|w| !w.is_empty());
    out
}
// Whether a sentence names the course itself, not a longer name around it: "Cơ sở dữ liệu" is not
// in "Hệ quản trị cơ sở dữ liệu", nor "Vật lý đại cương 1" in "Vật lý đại cương 2".
fn names(text: &[String], name: &[String]) -> bool {
    const BEFORE: [&str; 26] = [
        "phan", "mon", "hoc", "lop", "cac", "va", "voi", "cho", "cua", "ca", "th", "lt", "hanh",
        "thuyet", "tap", "buoi", "day", "thi", "phong", "lich", "doi", "chuyen", "bu", "xnghi",
        "tkb", "gio",
    ];
    const AFTER: [&str; 45] = [
        "lop", "tu", "sang", "chuyen", "doi", "duoc", "se", "ngay", "hk", "hk1", "hk2", "hk3",
        "hoc", "va", "nhom", "phong", "buoi", "co", "tai", "vao", "xnghi", "bi", "ma", "gvlt",
        "gv", "cua", "cho", "theo", "tiet", "thu", "toi", "voi", "trong", "ca", "do", "tam",
        "hoan", "thay", "dieu", "bsang", "bchieu", "o", "den", "thi", "cs2",
    ];
    if name.is_empty() {
        return false;
    }
    let free = |w: Option<&String>, known: &[&str]| {
        w.is_none_or(|w| {
            !w.chars().all(char::is_alphanumeric)
                || known.contains(&w.as_str())
                // A course code before the name, a class after it.
                || (w.len() > 3
                    && w.bytes().any(|b| b.is_ascii_digit())
                    && w.bytes().any(|b| b.is_ascii_lowercase()))
        })
    };
    (0..text.len().saturating_sub(name.len() - 1)).any(|i| {
        text[i..i + name.len()] == name[..]
            && free(i.checked_sub(1).map(|i| &text[i]), &BEFORE)
            && free(text.get(i + name.len()), &AFTER)
    })
}

fn class_key(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_uppercase)
        .collect()
}
// The classes a sentence names, "25CTT1TN1,2" as two.
fn groups(raw: &str) -> Vec<String> {
    let mut list = vec![];
    for m in GROUP.find_iter(raw) {
        if raw[..m.start()].ends_with(['/', '.', ':', '-']) {
            continue;
        }
        let key = class_key(m.as_str());
        let base = key
            .trim_end_matches(|c: char| c.is_ascii_digit())
            .to_owned();
        list.push(key);
        let mut rest = &raw[m.end()..];
        while let Some(c) = GROUP_MORE.captures(rest) {
            let end = c.get(0).unwrap().end();
            if rest[end..].starts_with(['/', ':', 'h', 'g', '.']) {
                break;
            }
            list.push(format!("{base}{}", &c[1]));
            rest = &rest[end..];
        }
    }
    list
}
// "24CTT" also means "24CTT3", but "24CTT1" is not "24CTT10".
fn in_group(own: &str, named: &str) -> bool {
    let own = class_key(own);
    own.strip_prefix(named).is_some_and(|rest| {
        rest.is_empty()
            || !(rest.starts_with(|c: char| c.is_ascii_digit())
                && named.ends_with(|c: char| c.is_ascii_digit()))
    })
}

#[derive(Clone, Debug, PartialEq)]
enum About<'a> {
    Everyone,
    Mine(Vec<&'a Class>),
    // Lessons the student does not have, or a list this text does not spell out.
    Others,
}
// A class with the words of its course's name.
type Known<'a> = (&'a Class, Vec<String>);
fn about<'a>(raw: &str, text: &str, known: &[Known<'a>]) -> Option<About<'a>> {
    let said = split(text);
    let named: Vec<&Class> = known
        .iter()
        .filter(|(c, name)| (!c.code.is_empty() && raw.contains(&c.code)) || names(&said, name))
        .map(|k| k.0)
        .collect();
    let groups = groups(raw);
    if !named.is_empty() {
        let mine: Vec<&Class> = named
            .into_iter()
            .filter(|c| groups.is_empty() || groups.iter().any(|g| in_group(&c.group, g)))
            .collect();
        return Some(if mine.is_empty() {
            About::Others
        } else {
            About::Mine(mine)
        });
    }
    // "môn Triết học": a name, so capitalised, but none of the student's.
    let (original, folded) = fold(raw);
    let other = CODE.is_match(raw)
        || ["hoc phan ", "mon hoc ", "mon "].iter().any(|w| {
            folded.match_indices(w).any(|(at, _)| {
                let from = folded[..at + w.len()].chars().count();
                let mut rest = original[from..].iter().skip_while(|c| !c.is_alphanumeric());
                rest.next().is_some_and(|c| c.is_uppercase())
            })
        });
    if other {
        return Some(About::Others);
    }
    if !groups.is_empty() {
        let mine: Vec<&Class> = known
            .iter()
            .map(|k| k.0)
            .filter(|c| groups.iter().any(|g| in_group(&c.group, g)))
            .collect();
        return Some(if mine.is_empty() {
            About::Others
        } else {
            About::Mine(mine)
        });
    }
    partial(text).then_some(About::Others)
}

// Only some courses, which this text does not spell out; "trừ một số lớp" still means the rest.
fn partial(text: &str) -> bool {
    PARTIAL
        .find_iter(text)
        .any(|m| !text[..m.start()].trim_end().ends_with("tru"))
}

fn new_room(raw: &str) -> Option<String> {
    let raw: String = raw.nfc().collect::<String>().replace(['→'], " sang ");
    let (original, folded) = fold(&raw);
    let at = |from: usize, to: usize| -> String {
        let start = folded[..from].chars().count();
        let len = folded[from..to].chars().count();
        original[start..start + len].iter().collect()
    };
    let mut found: Vec<String> = NEW_ROOM
        .captures_iter(&folded)
        .filter_map(|c| {
            let m = c.get(1)?;
            let token = at(m.start(), m.end());
            let token = token.trim_end_matches(['.', '-', '_']);
            let lower = token.to_lowercase();
            (token.len() <= 16
                && token.starts_with(char::is_uppercase)
                && !["hk", "cs", "khoa", "tuan"]
                    .iter()
                    .any(|w| lower.starts_with(w))
                && !CODE.is_match(token))
            .then(|| token.to_owned())
        })
        .collect();
    // Two different new rooms cannot be told apart here.
    found.dedup();
    match found.len() {
        0 => room(&original, &folded)
            .filter(|_| !folded.contains("phong cu") && !folded.contains("tu phong")),
        1 => found.pop(),
        _ => None,
    }
}

fn sentences(title: &str, body: &str) -> Vec<(bool, String)> {
    let mut out: Vec<(bool, String)> = vec![];
    rx!(REASON, r"^(?:Vì|Do) [^.;]*? nên ");
    for line in body.split('\n') {
        let mut first = true;
        let mut open = false;
        // What follows such a word is said of someone else, or of another day.
        let mut line = REASON.replace(line.trim(), "").into_owned();
        for word in [", như vậy ", ", do đó ", ", vì vậy ", ", riêng "] {
            line = line.replace(word, &format!("; {} ", word.trim_matches([',', ' '])));
        }
        for part in line.split(';').flat_map(|l| l.split(". ")) {
            let part = part.trim();
            if part.is_empty() {
                continue;
            }
            // "I. Đối với …" and "ThS. Trần …" go on after their full stop.
            match out.last_mut().filter(|_| open) {
                Some(last) => last.1.push_str(&format!(". {part}")),
                None => out.push((first, part.to_owned())),
            }
            first = false;
            let word = part.rsplit([' ', '(']).next().unwrap_or_default();
            open = word.chars().count() <= 3
                && (part == word || word.starts_with(|c: char| c.is_ascii_uppercase()))
                && word.chars().all(|c| c.is_ascii_alphabetic());
        }
    }
    out.push((true, title.to_owned()));
    out
}

// One heading level: whether it is for the student, and the lessons it is about.
type Section = (bool, Option<&'static str>);

// The part of a sentence that says lessons go online, with the days it gives for that.
fn goes_online(text: &str) -> Option<&str> {
    rx!(ONLINE_WORD, r"\b(?:truc tuyen|online)\b");
    rx!(
        ON_CAMPUS,
        r"\b(?:truc tiep|tap trung|tai truong|tro lai|giang duong)\b"
    );
    rx!(
        NOT,
        r"\b(?:co the|hop|tap huan|hoi thao|tam ngung|tam dung|tam hoan|dang ky|nhap hoc|khi hoc|thi|nop)\b"
    );
    if !ONLINE.is_match(text) || !TO_ONLINE.is_match(text) || NOT.is_match(text) {
        return None;
    }
    // "từ trực tiếp sang trực tuyến" goes online, "từ trực tuyến sang tập trung" comes back.
    let after = ["sang", "thanh", "qua"]
        .iter()
        .filter_map(|w| text.rfind(&format!(" {w} ")))
        .max();
    if let Some(at) = after {
        let to = &text[at..];
        return (ONLINE_WORD.is_match(to) && !ON_CAMPUS.is_match(to)).then_some(text);
    }
    let online = ONLINE_WORD.find(text)?;
    match ON_CAMPUS.find(text) {
        None => Some(text),
        // "học trực tuyến từ …, học trực tiếp từ …" and the other way round.
        Some(m) if m.start() > online.start() => Some(&text[..m.start()]),
        Some(m) => Some(&text[m.end()..]),
    }
    .filter(|part| part.contains(|c: char| c.is_ascii_digit()) || part.len() == text.len())
}

// A new room and the lessons it is for, until the day is known: a later sentence may give it.
struct Room<'a> {
    name: String,
    classes: Vec<&'a Class>,
    slot: Slot,
    when: Days,
    raw: String,
}

struct Reader<'a> {
    me: &'a Student<'a>,
    link: &'a str,
    posted: NaiveDate,
    found: Vec<Adjust>,
    rooms: Vec<Room<'a>>,
    // The day this part of the notice gives for the rooms in it, and the one its opening gives.
    block: Days,
    intro: Days,
    // It said when something happens, whether or not the student has a lesson then.
    understood: bool,
    // Something about the student's lessons was said that could not be read in full.
    unclear: bool,
    // The same said of some courses, without telling which.
    partial: bool,
    // The same about their exams.
    exams: bool,
}
impl<'a> Reader<'a> {
    fn add(&mut self, kind: Kind, c: &Class, date: NaiveDate, raw: &str) -> &mut Adjust {
        let id = format!(
            "{MARK}{}|{}|{}|{}|{kind:?}|{date}|{}",
            self.link, c.code, c.group, c.kind, c.start
        );
        let mut a = Adjust::own(kind, id, c, date);
        a.state = State::Pending;
        a.quote = clip_quote(raw);
        a.link = self.link.to_owned();
        self.found.push(a);
        self.found.last_mut().unwrap()
    }
    fn flush(&mut self) {
        let block = std::mem::replace(&mut self.block, Days::Unsaid);
        for Room {
            name,
            classes,
            slot,
            when,
            raw,
        } in std::mem::take(&mut self.rooms)
        {
            let when = [when, block.clone(), self.intro.clone()]
                .into_iter()
                .find(|d| *d != Days::Unsaid)
                .unwrap_or(Days::Unsaid);
            // Only a course that was named can change without a day.
            if when != Days::Unsaid || classes.len() < self.me.classes.len() {
                self.place(&name, &classes, &slot, &when, &raw);
            }
        }
    }
    // Every lesson online, or only those of one kind when the notice narrows it down.
    fn online(&mut self, mut said: Vec<Room>) {
        let when = said
            .iter()
            .map(|o| o.when.clone())
            .find(|d| *d != Days::Unsaid);
        if said.iter().any(|o| o.slot.kind.is_some()) {
            said.retain(|o| o.slot.kind.is_some());
        }
        for o in said {
            let day = [Some(o.when.clone()), when.clone()]
                .into_iter()
                .flatten()
                .find(|d| *d != Days::Unsaid);
            if let Some(day) = day {
                self.place(&o.name, &o.classes, &o.slot, &day, &o.raw);
            }
        }
    }
    // The student's lessons on those days.
    fn each<'c>(
        days: &[NaiveDate],
        classes: &[&'c Class],
        slot: &Slot,
    ) -> Vec<(&'c Class, NaiveDate)> {
        // A date already says the weekday.
        let slot = Slot {
            weekdays: vec![],
            ..slot.clone()
        };
        days.iter()
            .flat_map(|&d| {
                classes
                    .iter()
                    .filter(|c| c.on(d) && slot.holds(c))
                    .map(|c| (*c, d))
                    .collect::<Vec<_>>()
            })
            .collect()
    }
    fn place(&mut self, room: &str, classes: &[&Class], slot: &Slot, when: &Days, raw: &str) {
        self.understood = true;
        let same =
            |c: &Class| portal::room_name(&c.room).eq_ignore_ascii_case(portal::room_name(room));
        let listed = match when {
            Days::On(days) => Some(days.clone()),
            Days::Until(last) => Some(
                self.posted
                    .iter_days()
                    .take_while(|d| d <= last)
                    .take(120)
                    .collect(),
            ),
            _ => None,
        };
        if let Some(days) = listed {
            for (c, day) in Self::each(&days, classes, slot) {
                if !same(c) {
                    self.add(Kind::Room, c, day, raw).room = room.into();
                }
            }
            return;
        }
        let from = match when {
            Days::From(day) => *day,
            _ => self.posted,
        };
        for c in classes.iter().filter(|c| slot.holds(c) && !same(c)) {
            if let Some(day) = first_lesson(c, from.max(self.me.today)) {
                let a = self.add(Kind::Room, c, day, raw);
                a.room = room.into();
                a.lasting = true;
            }
        }
    }
    // "từ chiều thứ Hai (tiết 6–8) sang sáng thứ Sáu (tiết 1–3)", "buổi 14/9 dời sang 16/9".
    fn shift(&mut self, raw: &str, text: &str, classes: &[&Class]) -> bool {
        // A list of new hours has no old ones.
        let split = SHIFT.find(text).map_or(0, |m| m.end());
        let (left, right) = text.split_at(split);
        let (from, to) = (Slot::read(left), Slot::read(right));
        let day = |s: &str| match days(s, self.posted) {
            Days::On(d) if d.len() == 1 => Some(d[0]),
            _ => None,
        };
        let (old, new) = (day(left), day(right));
        if new.is_none() && to.weekdays.len() != 1 && to.hours("").is_none() {
            return false;
        }
        let kind = from.kind.or(to.kind);
        let from = Slot { kind, ..from };
        let own: Vec<&Class> = classes.iter().copied().filter(|c| from.holds(c)).collect();
        // Without the old day, only a course with one lesson a week is certain.
        if own.is_empty()
            || (from.weekdays.is_empty() && old.is_none() && own.len() > 1)
            || own.len() > 2
        {
            self.unclear |= !own.is_empty();
            self.understood = true;
            return true;
        }
        let since = match (&self.block, days(right, self.posted)) {
            (_, Days::From(d)) => d,
            (Days::From(d), _) => *d,
            _ => self.posted,
        };
        let room = new_room(raw).unwrap_or_default();
        for c in own {
            let hours = to.hours(if room.is_empty() { &c.room } else { &room });
            let hours = match hours {
                Some(h) => h,
                None if to.periods.is_none() && to.part.is_none_or(|p| p == part_of(c.start)) => {
                    (c.start, c.end)
                }
                None => {
                    self.unclear = true;
                    continue;
                }
            };
            let (first, target, lasting) = match (old, new) {
                (Some(old), Some(new)) => (c.on(old).then_some(old), new, false),
                (Some(old), None) if to.weekdays.is_empty() => {
                    (c.on(old).then_some(old), old, false)
                }
                (None, Some(_)) | (Some(_), None) => {
                    self.unclear = true;
                    continue;
                }
                (None, None) => {
                    let Some(first) = first_lesson(c, since.max(self.me.today)) else {
                        continue;
                    };
                    let weekday = to.weekdays.first().copied().unwrap_or(c.day);
                    let target = first + chrono::Duration::days(weekday as i64 - c.day as i64);
                    (Some(first), target, true)
                }
            };
            let Some(first) = first else { continue };
            if (first, c.start, c.end) == (target, hours.0, hours.1) {
                continue;
            }
            let a = self.add(Kind::Move, c, first, raw);
            a.to = (target != first).then_some(target);
            (a.start, a.end) = (Some(hours.0), Some(hours.1));
            a.lasting = lasting;
            a.room = room.clone();
        }
        true
    }
    fn exam(&mut self, raw: &str, text: &str, classes: &[&Class]) {
        let mid = match (text.contains("giua ky"), text.contains("cuoi ky")) {
            (true, false) => Some(true),
            (false, true) => Some(false),
            _ => None,
        };
        let own: Vec<&portal::Exam> = self
            .me
            .exams
            .iter()
            .filter(|e| classes.iter().any(|c| c.code == e.code))
            .filter(|e| e.at.date() >= self.me.today && mid.is_none_or(|m| m == e.mid))
            .collect();
        let after = SHIFT.find(text).map_or(text, |m| &text[m.end()..]);
        if own.is_empty()
            && let (Days::On(d), Some(start)) = (
                days(after, self.posted),
                Slot::read(after)
                    .clock
                    .map(|c| c.0)
                    .or_else(|| clock(after)),
            )
            && let ([day], Some(c)) = (&d[..], classes.first())
        {
            // Not in the official list yet: the notice itself says when it is.
            let (link, code, day) = (self.link, c.code.clone(), *day);
            let a = self.add(Kind::Exam, c, day, raw);
            a.id = format!("{MARK}{link}|{code}|Exam|{day}|{start}");
            a.scope = None;
            a.start = Some(start);
            a.room = new_room(raw).unwrap_or_default();
            a.mid = mid == Some(true);
            a.label = if a.mid { "Thi giữa kỳ" } else { "Thi" }.into();
            self.understood = true;
            return;
        }
        let [e] = own[..] else {
            self.exams = true;
            return;
        };
        let day = match days(after, self.posted) {
            Days::On(d) if d.len() == 1 => d[0],
            _ => e.at.date(),
        };
        let start = Slot::read(after)
            .hours(&e.room)
            .map(|h| h.0)
            .or_else(|| clock(after))
            .unwrap_or(e.at.time());
        let room = new_room(raw).unwrap_or_else(|| e.room.clone());
        if day.and_time(start) == e.at
            && portal::room_name(&room).eq_ignore_ascii_case(portal::room_name(&e.room))
        {
            self.exams = true;
            return;
        }
        self.understood = true;
        let class = classes.iter().find(|c| c.code == e.code).unwrap();
        let (term, at, mid, code) = (&e.term, e.at, e.mid, class.code.clone());
        let before = format!("{term}|{at}");
        let link = self.link;
        let a = self.add(Kind::Exam, class, day, raw);
        a.id = format!("{MARK}{link}|{code}|Exam|{mid}|{day}|{start}");
        a.scope = None;
        a.start = Some(start);
        a.room = room;
        a.mid = mid;
        a.label = if mid {
            "Thi giữa kỳ"
        } else {
            "Thi cuối kỳ"
        }
        .into();
        // The sitting it replaces.
        a.before = before;
    }
}

// "sinh viên năm 3 và 4", said to students of another year.
fn other_year(text: &str, intake: Option<i32>, posted: NaiveDate) -> bool {
    rx!(
        YEARS,
        r"\b(?:sinh vien|sv|hoc phan|lop)\b[^.\d]{0,30}\bnam (?:thu )?([1-6])((?: ?(?:,|-|&|va|hoac|den) ?(?:nam )?(?:thu )?[1-6]\b)*)(?: (tro len|tro di|tro xuong))?(?:[^\w/.]|$)"
    );
    let first = posted.year() - i32::from(posted.month() < 8);
    YEARS.captures_iter(text).any(|c| {
        let Some(intake) = intake else { return true };
        let mine = first - intake + 1;
        let said: Vec<i32> = c[1]
            .chars()
            .chain(c[2].chars())
            .filter_map(|c| c.to_digit(10))
            .map(|d| d as i32)
            .collect();
        match c.get(3).map(|m| m.as_str()) {
            Some("tro xuong") => mine > said[0],
            Some(_) => mine < said[0],
            None if c[2].contains("den") || c[2].contains('-') => {
                !(said[0]..=said[said.len() - 1]).contains(&mine)
            }
            None => !said.contains(&mine),
        }
    })
}
fn first_lesson(c: &Class, from: NaiveDate) -> Option<NaiveDate> {
    from.max(c.from).iter_days().take(7).find(|d| c.on(*d))
}

pub(super) fn read(post: &news::Post, me: &Student) -> Vec<Adjust> {
    let (title, body, link, posted) = post.lines();
    let body = body.as_str();
    rx!(
        WORTH,
        r"xnghi|phong|lich|\bthi\b|thoi khoa bieu|truc tuyen|online|\bbu\b|tiet hoc|tam (?:ngung|dung|hoan)|khong to chuc"
    );
    let title_text = plain(title);
    // The staff's meeting calendar carries days off copied by hand, some of them wrong; new
    // students have no timetable yet.
    rx!(
        OFFICE,
        r"phong hop|lich cong tac|lich tuan|tuyen dung|moi (?:bao|chao) gia|trung tuyen|xet tuyen|admission"
    );
    if me.classes.is_empty()
        || (me.today - posted).num_days() > 200
        || OFFICE.is_match(&title_text)
        || !(WORTH.is_match(&title_text) || WORTH.is_match(&plain(body)))
        || other_year(&title_text, me.year, posted)
        || !post.surely_for(None, me.studies, me.year)
    {
        return vec![];
    }
    let all: Vec<&Class> = me.classes.iter().collect();
    let known: Vec<Known> = all.iter().map(|&c| (c, split(&plain(&c.name)))).collect();
    let mut r = Reader {
        me,
        link,
        posted,
        found: vec![],
        rooms: vec![],
        block: Days::Unsaid,
        intro: Days::Unsaid,
        understood: false,
        unclear: false,
        partial: false,
        exams: false,
    };
    // Other levels than the regular degree have their own timetables.
    rx!(
        OTHER_LEVEL,
        r"\b(?:lien thong(?: dai hoc)?|sau dai hoc|van bang (?:2|hai|thu hai)(?: dai hoc)?|vua lam vua hoc|dao tao tu xa|cao dang|hoc vien|nghien cuu sinh)\b"
    );
    let fits = |words: &str| {
        let text = plain(words);
        let only_others = AUDIENCE
            .is_match(text.trim_start_matches(|c: char| !c.is_alphanumeric()))
            && OTHER_LEVEL.is_match(&text)
            && !OTHER_LEVEL.replace_all(&text, "").contains("dai hoc");
        !only_others
            && !other_year(&text, me.year, posted)
            && post.surely_for(Some(words), me.studies, me.year)
    };
    let whole = about(title, &title_text, &known).unwrap_or(About::Everyone);
    let mut subject = whole.clone();
    let mut named = false;
    let mut sections: [Section; 4] = [(true, None); 4];
    let mut roman = false;
    // "Sinh viên được nghỉ các ngày sau:" makes the lines of days below it days off.
    let mut listing = false;
    // The same for "Điều chỉnh lịch học:" and the courses below it.
    let mut shifting = false;
    let mut online: Vec<Room> = vec![];
    // The notice names courses, but none of the student's.
    let mut foreign = false;

    let all_sentences = sentences(title, body);
    let last = all_sentences.len() - 1;
    let mut over = false;
    let mut joined = 0;
    for (i, (first, raw)) in all_sentences.iter().enumerate() {
        // The title repeats the text in short, so it only counts when the text says nothing.
        if i == last {
            r.flush();
            if online.iter().any(|o| o.when != Days::Unsaid) {
                r.online(std::mem::take(&mut online));
            }
            if r.understood || (foreign && !named) {
                break;
            }
            subject = whole.clone();
            sections = [(true, None); 4];
        } else if over {
            continue;
        }
        if joined > 0 {
            joined -= 1;
            continue;
        }
        let (first, mut raw) = (*first, raw.clone());
        // "Phòng thi môn … thay đổi như sau:", then a line each for the day, the hour and the room.
        if i < last && raw.trim_end().ends_with(':') && EXAM.is_match(&plain(&raw)) {
            for (_, next) in all_sentences[i + 1..last].iter().take(4) {
                rx!(
                    FACT,
                    r"^\W*(?:ngay|gio|ca|phong|thoi gian|dia diem)(?: thi)? ?:"
                );
                if !FACT.is_match(&plain(next)) {
                    break;
                }
                raw = format!("{raw} {next}");
                joined += 1;
            }
        }
        let raw = raw.as_str();
        let text = &*plain(raw);
        if text.starts_with("noi nhan") {
            over = true;
            continue;
        }
        let marker = first.then(|| MARKER.captures(raw)).flatten();
        let bullet = first && raw.starts_with(['-', '–', '•', '*']);
        let plain_head = text.trim_start_matches(|c: char| !c.is_alphanumeric());
        let level = match &marker {
            Some(c) if c.get(1).is_some() => Some(0),
            Some(c) if c.get(2).is_some() => Some(1),
            Some(_) => Some(2),
            None if bullet => Some(3),
            None if first && AUDIENCE.is_match(plain_head) => Some(if roman { 3 } else { 0 }),
            None => None,
        };
        if let Some(level) = level.filter(|_| i < last) {
            roman |= marker.is_some_and(|c| c.get(1).is_some());
            let head = raw.split_once(':').map_or(raw, |(h, _)| h);
            let heads = !bullet || AUDIENCE.is_match(plain_head);
            sections[level] = (
                !heads || fits(head),
                lesson_kind(&plain(head)).filter(|_| heads),
            );
            sections[level + 1..].fill((true, None));
            if heads {
                r.flush();
                subject = whole.clone();
            }
            listing &= level > 0;
        }
        if let Some(next) = about(raw, text, &known).filter(|_| i < last) {
            if next != subject {
                r.flush();
            }
            named |= matches!(next, About::Mine(_));
            foreign |= next == About::Others && !partial(text);
            subject = next;
        }
        let off = OFF.find(text).filter(|_| !NOT_OFF.is_match(text));
        let is_exam = EXAM.is_match(text);
        let when = days(text, posted);
        if !sections.iter().all(|s| s.0) {
            r.understood |= when != Days::Unsaid;
            continue;
        }
        let mut slot = Slot::read(text);
        slot.kind = slot
            .kind
            .or_else(|| sections.iter().rev().find_map(|s| s.1));

        // A line of days under the heading that announced them.
        rx!(
            OTHER_WORK,
            r"\b(?:thi|nop|dang ky|hoc|day|lam viec|truc|bat dau|hop)\b"
        );
        let listed = listing && off.is_none() && when != Days::Unsaid && !OTHER_WORK.is_match(text);
        if off.is_some() {
            listing = text.trim_end().ends_with(':') || text.contains("nhu sau");
        } else if !listed && (when != Days::Unsaid || text.len() > 60) {
            listing = false;
        }
        if text.trim_end().ends_with(':') {
            shifting = ABOUT_CHANGE.is_match(text) && !is_exam;
        }
        if text.contains('?') || dismissed(text) {
            continue;
        }
        if subject == About::Others
            && partial(text)
            && (off.is_some() || ABOUT_CHANGE.is_match(text))
        {
            r.partial |= fits(raw);
            continue;
        }
        if off.is_some() || listed {
            // Days off for the national exam are days off; "nghỉ thi" is a missed exam.
            rx!(MISSED, r"\bxnghi thi\b(?: (?:thpt|tot nghiep|tuyen sinh))?");
            if MISSED
                .find(text)
                .is_some_and(|m| m.as_str().ends_with(" thi"))
            {
                continue;
            }
            let at = off.map_or(0, |m| m.start());
            let others: Vec<usize> = [&*MAKEUP, &*BACK]
                .iter()
                .filter_map(|v| v.find(text))
                .map(|m| m.start())
                .collect();
            let from = others.iter().filter(|o| **o < at).max().map_or(0, |_| at);
            let to = others.iter().copied().filter(|o| *o > at).min();
            let said = &text[from..to.unwrap_or(text.len())];
            let classes = match &subject {
                About::Everyone if partial(text) => {
                    r.partial = true;
                    continue;
                }
                About::Everyone => all.clone(),
                About::Mine(c) => c.clone(),
                About::Others => continue,
            };
            if !fits(raw) {
                continue;
            }
            match days(said, posted) {
                Days::On(days) => {
                    r.understood = true;
                    let mut part = Slot::read(said);
                    part.kind = slot.kind;
                    for (c, day) in Reader::each(&days, &classes, &part) {
                        r.add(Kind::Off, c, day, raw);
                    }
                    // "nghỉ thứ Sáu 02/01, học bù thứ Bảy 10/01": that day's lessons move over.
                    if let ([old], Some(to), true) =
                        (&days[..], to, matches!(subject, About::Everyone))
                        && let Days::On(new) = self::days(&text[to..], posted)
                        && let [new] = new[..]
                    {
                        r.swap(*old, new, &classes, &part, raw);
                    }
                }
                Days::Until(last) if (last - posted).num_days() <= 40 => {
                    r.understood = true;
                    let days: Vec<_> = posted.iter_days().take_while(|d| *d <= last).collect();
                    for (c, day) in Reader::each(&days, &classes, &slot) {
                        r.add(Kind::Off, c, day, raw);
                    }
                }
                Days::From(_) | Days::Until(_) => r.unclear = true,
                Days::Unsaid => {}
            }
        } else if is_exam {
            match &subject {
                About::Mine(c) if fits(raw) => {
                    let c = c.clone();
                    // A sitting the official list does not have yet.
                    rx!(
                        PAPERWORK,
                        r"\b(?:dang ky|nop|han|phuc khao|ket qua|diem|huy)\b"
                    );
                    let new = matches!(&when, Days::On(d) if d.len() == 1)
                        && clock(text).is_some()
                        && !PAPERWORK.is_match(text)
                        && !me.exams.iter().any(|e| c.iter().any(|c| c.code == e.code));
                    if new
                        || ROOM_CHANGE.is_match(text)
                        || SHIFT.is_match(text)
                        || EXAM_MOVES.is_match(text)
                    {
                        r.exam(raw, text, &c);
                    }
                }
                About::Everyone if EXAM_MOVES.is_match(text) && !ELSEWHERE.is_match(text) => {
                    r.exams |= fits(raw);
                }
                _ => {}
            }
        } else if let About::Mine(classes) = subject.clone() {
            let shifts = SHIFT.is_match(text);
            if (shifts || MAKEUP.is_match(text) || ROOM_CHANGE.is_match(text)) && !fits(raw) {
                continue;
            }
            let given = Slot::read(text);
            let listed = shifting && given.weekdays.len() == 1 && given.periods.is_some();
            if (shifts || listed) && r.shift(raw, text, &classes) {
                continue;
            }
            if let (true, Days::On(days)) = (MAKEUP.is_match(text), &when) {
                let c = classes
                    .iter()
                    .copied()
                    .find(|c| slot.kind.is_none_or(|k| (k == "TH") == (c.kind == "TH")))
                    .unwrap_or(classes[0]);
                for &day in days.iter().take(3) {
                    let hours = slot.hours(&c.room);
                    let a = r.add(Kind::Makeup, c, day, raw);
                    a.scope = None;
                    a.start = hours.map(|h| h.0);
                    a.end = hours.map(|h| h.1);
                    a.room = new_room(raw).unwrap_or_default();
                }
                continue;
            }
            if let Some(part) = goes_online(text) {
                r.rooms.push(Room {
                    name: ONLINE_ROOM.into(),
                    classes,
                    slot,
                    when: days(part, posted),
                    raw: raw.into(),
                });
            } else if ROOM_CHANGE.is_match(text)
                && let Some(room) = new_room(raw)
            {
                r.rooms.push(Room {
                    name: room,
                    classes,
                    slot,
                    when,
                    raw: raw.into(),
                });
            } else if when != Days::Unsaid {
                r.block = when;
            } else if ROOM_CHANGE.is_match(text) || ABOUT_CHANGE.is_match(text) {
                r.unclear = true;
            }
        } else if subject == About::Everyone {
            if let Some(part) = goes_online(text).filter(|_| fits(raw)) {
                // Kept to the end: "các học phần lý thuyết" may come after a sentence for all.
                // "Thứ 2 (16/03) bắt đầu học trực tuyến" goes on after that day.
                let when = match days(part, posted) {
                    Days::On(d) if d.len() == 1 && part.contains("bat dau") => Days::From(d[0]),
                    said => said,
                };
                let when = [when, r.block.clone(), r.intro.clone()]
                    .into_iter()
                    .find(|d| *d != Days::Unsaid)
                    .unwrap_or(Days::Unsaid);
                online.push(Room {
                    name: ONLINE_ROOM.into(),
                    classes: all.clone(),
                    slot,
                    when,
                    raw: raw.into(),
                });
            } else if text.contains("nhu sau") && when != Days::Unsaid {
                r.intro = when;
            }
        }
    }
    r.flush();
    r.online(online);

    // The same lesson said twice, in the title and again in the text.
    let mut seen = BTreeSet::new();
    // A list that names its courses, none of them the student's, leaves nothing to look up.
    let unclear = r.unclear || (r.partial && !foreign);
    let (mut found, understood, r_exams) = (r.found, r.understood, r.exams);
    found.retain(|a| seen.insert(a.id.clone()));
    let today = me.today;
    let moved: Vec<_> = found
        .iter()
        .filter(|a| a.kind == Kind::Move)
        .map(|a| (a.code.clone(), a.date, a.scope.clone()))
        .collect();
    found.retain(|a| {
        a.last(me.classes) >= today
            && !(a.kind == Kind::Off && moved.contains(&(a.code.clone(), a.date, a.scope.clone())))
    });
    // Lessons that were read need no reminder; exams that moved without a new time do.
    let exam_title = EXAM.is_match(&title_text);
    let lessons_left = found.is_empty()
        && (unclear || !understood)
        && (ABOUT_CHANGE.is_match(&title_text) || (unclear && OFF.is_match(&title_text)))
        && (whole != About::Others || partial(&title_text))
        && (unclear || named || !foreign);
    if (lessons_left || r_exams)
        && !ELSEWHERE.is_match(&title_text)
        && (0..=FRESH).contains(&(today - posted).num_days())
    {
        found.push(Adjust {
            id: format!("{MARK}{link}|xem"),
            code: String::new(),
            name: title.trim().to_owned(),
            kind: Kind::Look,
            date: posted,
            lasting: false,
            scope: None,
            offer_undo: false,
            start: None,
            end: None,
            room: String::new(),
            quote: String::new(),
            link: link.to_owned(),
            state: State::Pending,
            auto: false,
            task: 0,
            before: String::new(),
            label: if r_exams || exam_title { "thi" } else { "" }.into(),
            mid: false,
            to: None,
        });
    }
    found
}
// Words that take back or doubt what the sentence says.
fn dismissed(text: &str) -> bool {
    rx!(
        DOUBT,
        r"\bbneu\b|\bdu kien\b|dinh chinh|thu hoi|can nhac|cho duyet|khong (?:thay )?doi\b"
    );
    DOUBT.is_match(text)
}
impl Reader<'_> {
    fn swap(&mut self, old: NaiveDate, new: NaiveDate, classes: &[&Class], slot: &Slot, raw: &str) {
        for (c, day) in Self::each(&[old], classes, slot) {
            let a = self.add(Kind::Move, c, day, raw);
            a.to = Some(new);
            (a.start, a.end) = (Some(c.start), Some(c.end));
        }
    }
}

// What the changes of one notice share, empty for every other change.
pub(crate) fn notice(a: &Adjust) -> &str {
    if a.id.starts_with(MARK) && a.kind != Kind::Look {
        &a.link
    } else {
        ""
    }
}

// The first change of each card: the changes of one notice share one, any other has its own.
pub(crate) fn leads<'a>(shown: &[(usize, &'a Adjust)]) -> Vec<(usize, &'a Adjust)> {
    let mut seen = BTreeSet::new();
    shown
        .iter()
        .filter(|(_, a)| {
            notice(a).is_empty() || seen.insert((notice(a), a.state == State::Pending))
        })
        .copied()
        .collect()
}
// What the card of a notice says: how much changes, then every day or lesson.
pub(crate) fn card(of: &[&Adjust]) -> (String, Vec<String>) {
    let Some(first) = of.first() else {
        return Default::default();
    };
    if first.kind == Kind::Look {
        let about = if first.label.is_empty() {
            "học"
        } else {
            "thi"
        };
        return (
            format!("Có thông báo về lịch {about}"),
            vec![first.name.clone()],
        );
    }
    let all = |test: &dyn Fn(&Adjust) -> bool| of.iter().all(|a| test(a));
    let online = |a: &Adjust| a.kind == Kind::Room && a.room == ONLINE_ROOM;
    let n = of.len();
    // A lasting change is one lesson of the week, not one day.
    let unit = if all(&|a| a.lasting) {
        "buổi mỗi tuần"
    } else {
        "buổi"
    };
    let title = if all(&|a| a.kind == Kind::Off) {
        format!("Nghỉ {n} buổi")
    } else if all(&online) {
        format!("Học trực tuyến {n} {unit}")
    } else if all(&|a| a.kind == Kind::Room) {
        format!("Đổi phòng {n} {unit}")
    } else if all(&|a| a.kind == Kind::Move) {
        format!("Đổi lịch {n} {unit}")
    } else {
        format!("{n} thay đổi trong lịch")
    };
    let mut lines: Vec<(NaiveDate, String)> = vec![];
    for a in of {
        if a.kind == Kind::Off {
            let day = format!(
                "{}, {} tháng {}: ",
                weekday(a.date),
                a.date.day(),
                a.date.month()
            );
            match lines
                .iter_mut()
                .find(|(d, l)| *d == a.date && l.starts_with(&day))
            {
                Some((_, line)) if line[day.len()..].split(", ").any(|n| n == a.name) => {}
                Some((_, line)) => line.push_str(&format!(", {}", a.name)),
                None => lines.push((a.date, format!("{day}{}", a.name))),
            }
        } else {
            let what = a.summary();
            let mut rest = what.chars();
            let head = rest.next().map(|c| c.to_lowercase().to_string());
            let line = format!("{}: {}{}", a.name, head.unwrap_or_default(), rest.as_str());
            lines.push((a.date, line));
        }
    }
    lines.sort_by_key(|l| l.0);
    (title, lines.into_iter().map(|l| l.1).collect())
}
// One answer for every change of a notice that is in the state `from`; `to` is where they go,
// nowhere when the student only says they saw it.
pub(crate) fn answer(
    changes: &mut Vec<Adjust>,
    classes: &[Class],
    link: &str,
    from: State,
    to: Option<State>,
) -> Result<()> {
    let ids: Vec<String> = changes
        .iter()
        .filter(|a| notice(a) == link && a.state == from)
        .map(|a| a.id.clone())
        .collect();
    let accept = to == Some(State::Applied);
    let mut done = false;
    for id in ids {
        let Some(at) = changes.iter().position(|a| a.id == id) else {
            continue;
        };
        if accept {
            if changes[at].missing_time() || !changes[at].still_matches(classes) {
                continue;
            }
            edits::give_way(changes, at);
        }
        let a = changes.iter_mut().find(|a| a.id == id).unwrap();
        a.auto = false;
        a.offer_undo = accept;
        a.state = to.unwrap_or(a.state);
        done = true;
    }
    if accept && !done {
        return Err("Buổi học đã thay đổi. Hãy kiểm tra lại lịch.");
    }
    Ok(())
}

#[cfg(all(test, not(lumus_mobile)))]
#[path = "school_changes_tests.rs"]
mod tests;
