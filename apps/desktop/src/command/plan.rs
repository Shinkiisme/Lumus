// A request as small blocks: which things, and what to do with them. Nobody lists the
// combinations; every step works on whatever its filters leave over.
use super::{
    Kind, Thing, World, available, flat, matching,
    read::{self, Mention},
};
use chrono::{Datelike, Duration, NaiveDate, NaiveTime, Timelike};
use serde_json::{Value, json};

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Step {
    // set off on done undone delete remind add plan show count free, or something else that
    // changes nothing here.
    pub op: String,
    pub kind: Option<Kind>,
    // all it late left finished clash nohour onward
    pub flags: Vec<String>,
    // The student's own words for each detail.
    pub said: Vec<(String, String)>,
}

impl Step {
    pub(super) fn is(&self, flag: &str) -> bool {
        self.flags.iter().any(|f| f == flag)
    }
    fn get(&self, key: &str) -> Option<&str> {
        self.each(key).next()
    }
    // "Lab 5 với lab 6": one key can be said more than once.
    fn each(&self, key: &str) -> impl Iterator<Item = &str> {
        (self.said.iter())
            .filter(move |(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
}

// "set deadline all | when: tuần này | day: tuần sau ; remind it | before: 1 ngày"
// "Thứ sáu mua mực, thứ bảy rửa phim": each title is a thing of its own, with its day and hour.
fn additions(step: &str) -> Vec<String> {
    let (head, fields) = step.split_once(" | ").unwrap_or((step, ""));
    let key = |f: &str| f.split(':').next().unwrap_or_default().trim().to_owned();
    let mut left = fields.split(" | ").filter(|f| key(f) == "title").count();
    if !head.starts_with("add") || left < 2 {
        return vec![step.to_owned()];
    }
    let mut out: Vec<Vec<&str>> = vec![vec![]];
    for f in fields.split(" | ") {
        let now = &out[out.len() - 1];
        let titled = now.iter().any(|g| key(g) == "title");
        if titled && left > 0 && now.iter().any(|g| key(g) == key(f)) {
            out.push(vec![])
        }
        left -= usize::from(key(f) == "title");
        if let Some(now) = out.last_mut() {
            now.push(f)
        }
    }
    out.iter()
        .map(|f| format!("{head} | {}", f.join(" | ")))
        .collect()
}

pub(crate) fn parse(text: &str) -> Vec<Step> {
    text.split(" ; ")
        .filter(|s| !s.trim().is_empty())
        .flat_map(additions)
        .map(|s| {
            let mut parts = s.split(" | ");
            let mut head = parts.next().unwrap_or_default().split_whitespace();
            let mut step = Step {
                op: head.next().unwrap_or_default().into(),
                ..Default::default()
            };
            for w in head {
                match w {
                    "lesson" => step.kind = Some(Kind::Lesson),
                    "exam" => step.kind = Some(Kind::Exam),
                    "deadline" => step.kind = Some(Kind::Deadline),
                    "task" => step.kind = Some(Kind::Task),
                    _ => step.flags.push(w.into()),
                }
            }
            for (k, v) in parts.filter_map(|p| p.split_once(':')) {
                let (k, v) = (k.trim(), v.trim());
                // "Tuần sau ... thứ hai": two words for one span of days.
                match step.said.iter_mut().find(|(old, _)| {
                    old == k
                        && matches!(
                            k,
                            "when" | "shift" | "day" | "time" | "room" | "before" | "length" | "n"
                        )
                }) {
                    Some((_, old)) => *old = format!("{old} {v}"),
                    None => step.said.push((k.to_owned(), v.to_owned())),
                }
            }
            step
        })
        .collect()
}

struct Said {
    // With and without marks, word by word.
    raw: Vec<String>,
    words: Vec<String>,
    f: String,
    clock: String,
}

fn said(text: &str) -> Said {
    // "Lab4", "thứ 2 4 6", "ngày 22 với 23": say what is left out.
    let text = re!(r"\b([A-Za-z]{2,})(\d+)\b").replace_all(text, "$1 $2");
    // "45p/buổi" is two things, "20/3" one.
    let text = re!(r"([^\d\s/])/([^\d\s/])").replace_all(&text, "$1 $2");
    let words = numerals(read::tokens(&list(&text)).0);
    let (f, clock) = read::settle(&words);
    Said {
        raw: words,
        f: f.join(" "),
        clock: clock.join(" "),
        words: f,
    }
}

// Numbers over nine said in words: "mười bốn" is 14, "chín mươi" 90, "bốn chục" 40.
fn numerals(words: Vec<String>) -> Vec<String> {
    let marked = words.iter().any(|w| *w != flat(w));
    let digit = |w: Option<&String>| -> Option<u32> {
        let w = w?.as_str();
        let n = match w {
            "một" | "mốt" => 1,
            "hai" => 2,
            "ba" => 3,
            "bốn" | "tư" => 4,
            "lăm" | "nhăm" | "năm" => 5,
            "sáu" => 6,
            "bảy" | "bẩy" => 7,
            "tám" => 8,
            "chín" => 9,
            _ if marked => return w.parse().ok().filter(|n| *n < 10),
            "mot" => 1,
            "bon" | "tu" => 4,
            "lam" | "nam" => 5,
            "sau" => 6,
            "bay" => 7,
            "tam" => 8,
            "chin" => 9,
            _ => return w.parse().ok().filter(|n| *n < 10),
        };
        Some(n)
    };
    let ten = |w: Option<&String>| w.is_some_and(|w| w == "mười" || !marked && w == "muoi");
    let tens = |w: Option<&String>| {
        w.is_some_and(|w| matches!(w.as_str(), "mươi" | "chục" | "chuc") || !marked && w == "muoi")
    };
    let mut out = vec![];
    let mut i = 0;
    while i < words.len() {
        let (mut n, mut j) = (0, i);
        if digit(words.get(j)).is_some()
            && words
                .get(j + 1)
                .is_some_and(|w| matches!(w.as_str(), "trăm" | "tram"))
        {
            n = digit(words.get(j)).unwrap_or_default() * 100;
            j += 2;
        }
        // "Thu ba muoi hai" starts with a weekday, not with thirty.
        let weekday = i > 0 && matches!(words[i - 1].as_str(), "thu" | "thứ");
        let tail = |j: usize| {
            let year = words.get(j).is_some_and(|w| w == "năm");
            let unit = |w: &String| matches!(flat(w).as_str(), "ngay" | "tuan" | "thang" | "lan");
            // "Hai mươi ba ngày" is one number all the same, "mười sau" none.
            (digit(words.get(j)))
                .filter(|_| !year && !words[j].starts_with(|c: char| c.is_ascii_digit()))
                .filter(|_| words[j] != "sau" || words.get(j + 1).is_some_and(unit))
        };
        if let Some(d) = digit(words.get(j)).filter(|d| *d > 0 && !weekday)
            && tens(words.get(j + 1))
        {
            n += d * 10;
            j += 2;
            if let Some(d) = tail(j) {
                n += d;
                j += 1
            }
        } else if let Some(d) = digit(words.get(j)).filter(|d| *d > 1 && !weekday)
            && words.get(j + 1).is_some_and(|w| {
                matches!(w.as_str(), "lăm" | "nhăm" | "mốt")
                    || !marked && w == "lam" && words.get(j + 2).is_some_and(|w| w == "phut")
            })
        {
            n += d * 10 + if words[j + 1] == "mốt" { 1 } else { 5 };
            j += 2
        } else if ten(words.get(j)) {
            n += 10;
            j += 1;
            if let Some(d) = tail(j) {
                n += d;
                j += 1
            }
        } else if words.get(j).is_some_and(|w| w == "chục") {
            n += 10;
            j += 1
        }
        if n > 0 {
            out.push(n.to_string());
            i = j
        } else {
            out.push(words[i].clone());
            i += 1
        }
    }
    out
}

// A length of time, all of it: "1 ngày 2 tiếng", "tiếng rưỡi", "1h30", "48h", "nửa buổi" is none.
pub(super) fn amount(text: &str) -> Option<i64> {
    let s = said(text);
    if let Ok(n) = s.f.parse() {
        return Some(n);
    }
    let f = re!(r"(\d)([a-z])").replace_all(&s.f, "$1 $2");
    let f = re!(r"([a-z])(\d)").replace_all(&f, "$1 $2");
    let words: Vec<_> = f.split(' ').collect();
    let marked = s.raw.iter().any(|w| *w != flat(w));
    let unit = |w: &str| {
        Some(match w {
            "phut" | "p" => 1,
            "tieng" | "gio" | "h" => 60,
            "tiet" => 50,
            "ngay" | "hom" | "bua" => 1440,
            "tuan" => 10080,
            _ => return None,
        })
    };
    let number = |i: usize| -> Option<i64> {
        let w = *words.get(i)?;
        if w == "vai" {
            return Some(2);
        }
        if matches!(w, "sau" | "nam") && marked && !s.raw.iter().any(|r| r == "sáu" || r == "năm")
        {
            return None;
        }
        count(w).map(|n| n as i64).or_else(|| w.parse().ok())
    };
    let mut total: Option<i64> = None;
    for (i, w) in words.iter().enumerate() {
        if *w == "luc" {
            break;
        }
        let Some(u) = unit(w) else { continue };
        let half = words.get(i + 1) == Some(&"ruoi");
        let n = match i.checked_sub(1).map(|k| (words[k], number(k))) {
            Some(("nua", _)) => {
                total = Some(total.unwrap_or(0) + u / 2);
                continue;
            }
            Some((_, Some(n))) => n,
            _ if half => 1,
            _ => continue,
        };
        let mut v = n.checked_mul(u)? + if half { u / 2 } else { 0 };
        // "1 tiếng 30"
        if u == 60
            && words.get(i + 2).is_none_or(|w| unit(w).is_none())
            && let Some(m) = words.get(i + 1).and_then(|w| w.parse::<i64>().ok())
        {
            v += m
        }
        total = Some(total.unwrap_or(0).checked_add(v)?)
    }
    total
}

// The part of the day in the words. "Sang" and "tới" can also be directions.
fn period(text: &str) -> Option<&'static str> {
    let s = said(text);
    if s.raw.iter().all(|w| *w == flat(w))
        && re!(r"\btoi (?:truoc|han|het|ngay|khi)\b").is_match(&s.f)
    {
        return None;
    }
    if matches!(
        s.raw.join(" ").as_str(),
        "buoi toi" | "may buoi toi" | "toi"
    ) {
        return Some("tối");
    }
    let marked = s.raw.iter().any(|w| *w != flat(w));
    s.raw.iter().enumerate().find_map(|(i, w)| {
        let before = i.checked_sub(1).map_or("", |i| s.raw[i].as_str());
        Some(match w.as_str() {
            "sáng" => "sáng",
            "trưa" => "trưa",
            "chiều" => "chiều",
            "tối" | "đêm" | "khuya" => "tối",
            _ if marked => return None,
            "sang" => "sáng",
            "trua" => "trưa",
            "chieu" => "chiều",
            "dem" => "tối",
            // "Tuan toi", "tu gio toi thu sau".
            "toi" if !re!(r"^(?:tuan|thang|hai|ba|tu|nam|sau|bay|\d|t\d|cn|nhat|gio|nay|ngay|sap|lan|buoi)$").is_match(before)
                || before == "buoi" && i > 1 && s.raw[i - 2] != "may"
                || before == "sau" && i > 1 && s.raw[i - 2] == "tuan" => "tối",
            _ => return None,
        })
    })
}

// "Thứ 2 4 6" is three days, "ngày 22 với 23" two.
fn list(text: &str) -> String {
    let words: Vec<_> = text.split_whitespace().collect();
    let mut result: Vec<String> = vec![];
    let mut unit = None;
    for (i, w) in words.iter().enumerate() {
        let bare = w.trim_end_matches(',');
        let small = bare.len() < 3 && bare.parse::<u32>().is_ok();
        let head = flat(w);
        if small {
            let counted = words.get(i + 1).is_some_and(|n| {
                re!(r"^(?:h|g|gio|tieng|phut|p|thang|buoi|cai|tuan|ngay|tiet)$").is_match(&flat(n))
            });
            if let Some(u) = unit
                && !counted
                && !result.last().is_some_and(|l| flat(l) == flat(u))
            {
                result.push(u.into())
            }
        } else if matches!(head.as_str(), "thu" | "ngay" | "mung") {
            unit = Some(*w)
        } else if !matches!(head.as_str(), "voi" | "va" | "," | "&") {
            unit = None
        }
        result.push((*w).into());
    }
    result.join(" ")
}

const COUNT: &str = r"(\d{1,2}|mot|hai|ba|bon|nam|sau|bay|tam|chin|muoi)";

fn count(f: &str) -> Option<usize> {
    let m = re!(format!(r"\b{COUNT}\b")).captures(f)?;
    let names = [
        "mot", "hai", "ba", "bon", "nam", "sau", "bay", "tam", "chin", "muoi",
    ];
    (m[1].parse().ok()).or_else(|| names.iter().position(|n| *n == &m[1]).map(|i| i + 1))
}

// The days a phrase covers: from, to, and only these days if it names some.
#[derive(Clone, Debug, Default, PartialEq)]
struct Span {
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
    only: Vec<NaiveDate>,
}

impl Span {
    fn has(&self, d: NaiveDate) -> bool {
        self.from.is_none_or(|a| d >= a)
            && self.to.is_none_or(|b| d <= b)
            && (self.only.is_empty() || self.only.contains(&d))
    }
    fn between(from: NaiveDate, to: NaiveDate) -> Self {
        Self {
            from: Some(from),
            to: Some(to),
            only: vec![],
        }
    }
    fn first(&self) -> Option<NaiveDate> {
        self.only.iter().min().copied().or(self.from)
    }
    fn last(&self) -> Option<NaiveDate> {
        self.only.iter().max().copied().or(self.to)
    }
}

fn weekday(f: &str) -> bool {
    re!(r"\b(?:thu (?:hai|ba|tu|nam|sau|bay|[2-7])|t[2-7]|chu nhat|cn)\b").is_match(f)
}

fn month_end(d: NaiveDate) -> NaiveDate {
    let next = d.with_day(1).unwrap_or(d) + Duration::days(32);
    next.with_day(1).unwrap_or(next) - Duration::days(1)
}

fn mentions_exam(f: &str) -> bool {
    re!(r"\b(?:thi|giua k[yi]|cuoi k[yi]|kiem tra)\b").is_match(f)
}

// The same day or week said in another way.
fn dated(f: &str) -> String {
    let months = [
        "gieng", "hai", "ba", "tu", "nam", "sau", "bay", "tam", "chin", "10", "11", "chap",
    ];
    let mut f = re!(r"\b(tuan|thang) (?:ke tiep|tiep theo|toi day|ke|tiep)\b")
        .replace_all(f, "$1 sau")
        .into_owned();
    f = re!(r"\b(?:ngay )?(\d{1,2}) thang nay\b")
        .replace_all(&f, "ngay $1")
        .into_owned();
    f = re!(r"^(?:hom|bua) (\d+/)").replace(&f, "$1").into_owned();
    if f == "trong thang" {
        f += " nay"
    }
    // "Sáng 20", "sáng hai tám": the 20th, the 28th.
    f = re!(r"^((?:hom |buoi )?(?:sang|trua|chieu|toi)) (\d{1,2})$")
        .replace(&f, "$1 ngay $2")
        .into_owned();
    if let Some(m) = re!(
        r"^(.*\b(?:ngay|hom|sang|trua|chieu|toi)) hai (mot|hai|ba|tu|bon|lam|sau|bay|tam|chin)$"
    )
    .captures(&f)
        && let Some(n) = ["mot", "hai", "ba", "tu", "lam", "sau", "bay", "tam", "chin"]
            .iter()
            .position(|n| *n == &m[2])
    {
        f = format!("{} ngay {}", &m[1], 21 + n).replace("ngay ngay", "ngay")
    }
    f = re!(r"\b(thu \w+|t[2-7]|cn|chu nhat) sau nua\b")
        .replace_all(&f, "$1 tuan sau nua")
        .into_owned();
    // "Chủ nhật 21" is the 21st.
    f = re!(
        r"^((?:sang|trua|chieu|toi) )?(?:thu \w+|t[2-7]|cn|chu nhat) (?:ngay |hom |bua )?(\d{1,2})$"
    )
    .replace(&f, "${1}ngay $2")
    .into_owned();
    // "Ngày 27 với 28": two days.
    f = re!(r"\b(ngay \d{1,2}(?:/\d{1,2})?) (voi|va) (\d{1,2})\b")
        .replace_all(&f, "$1 $2 ngay $3")
        .into_owned();
    for (i, m) in months.iter().enumerate() {
        // "Tháng sau" is the next one, "tháng tư" the fourth.
        if *m != "sau" && f.contains("thang ") {
            f = format!("{f} ").replace(&format!("thang {m} "), &format!("thang {} ", i + 1));
        }
    }
    let f = f.trim();
    // "Dời qua 22" is the 22nd.
    match f.trim_start_matches("hom ").parse::<u32>() {
        Ok(1..=31) => format!("ngay {}", f.trim_start_matches("hom ")),
        _ => f.to_owned(),
    }
}

// "Từ 15 tới hết 17 tháng ba", "từ giờ đến hết tuần", "từ nay": two ends, each read alone.
fn range(text: &str, exam: Option<NaiveDate>, world: &World) -> Option<Span> {
    let s = said(&re!(r"(\d)\s*[-–]\s*(\d)").replace_all(text, "$1 đến $2"));
    let today = world.now.date();
    let monday = today - Duration::days(i64::from(today.weekday().num_days_from_monday()));
    let sunday = monday + Duration::days(6);
    let from = re!(r"^(?:tinh |ke |bat dau )?tu ");
    let now = |f: &str| {
        re!(r"^(?:bay gio|gio|nay|gio nay|hom nay|luc nay|bay gio)(?: tro(?: di)?| ve sau| toi| den)?$").is_match(f)
    };
    let marked = s.raw.iter().any(|w| *w != flat(w));
    let joins = |i: usize| {
        let (raw, f) = (s.raw[i].as_str(), s.words[i].as_str());
        f == "den" || raw == "tới" || f == "toi" && !marked
    };
    for i in (0..s.raw.len()).filter(|&i| joins(i)) {
        let left = s.words[..i].join(" ");
        let right = s.raw[i + 1..].join(" ");
        let starts = from.is_match(&format!("{left} "));
        let left = left.strip_prefix("cho").unwrap_or(&left).trim();
        let left = from.replace(left, "").into_owned();
        let r = dated(&flat(&right));
        let r = r
            .trim_start_matches("het ")
            .trim_start_matches("cuoi ngay ");
        if r.is_empty() || matches!(left.as_str(), "tuan" | "thang") || weekday(&left) && weekday(r)
        {
            continue;
        }
        let to = match r {
            "tuan" | "tuan nay" | "cuoi tuan" | "cuoi tuan nay" => Some(sunday),
            "thang" | "thang nay" | "cuoi thang" | "cuoi thang nay" => Some(month_end(today)),
            "sang" | "trua" | "chieu" | "toi" | "khuya" | "dem" => Some(today),
            _ => span(right.trim_start_matches("hết "), exam, world).and_then(|s| s.last()),
        };
        let Some(to) = to else { continue };
        let left = re!(r"^(?:trong )?tuan (\d)")
            .replace(&left, "$1")
            .into_owned();
        let number = left.trim_start_matches("ngay ").parse::<u32>().ok();
        let begin = if left.is_empty() || now(&left) {
            Some(today)
        } else if let Some(n) = number {
            // "15 đến 21/3" is one month, "28 tới 3/4" two.
            to.with_day(n)
                .filter(|d| *d <= to)
                .or_else(|| (to.with_day(1)? - Duration::days(1)).with_day(n))
        } else if starts || i > 0 {
            span(&s.raw[..i].join(" "), exam, world).and_then(|s| s.first())
        } else {
            None
        };
        if let Some(a) = begin.filter(|a| *a <= to) {
            return Some(Span::between(a, to));
        }
    }
    let f = dated(&s.f);
    if from.is_match(&f) && now(&from.replace(&f, ""))
        || re!(r"^(?:sap (?:toi|den)|con lai|toi day)$").is_match(&f)
    {
        return Some(Span {
            from: Some(today),
            ..Default::default()
        });
    }
    if re!(r"^tu dau tuan(?: nay)?(?: den gio| toi gio)?$").is_match(&f) {
        return Some(Span::between(monday, sunday));
    }
    if re!(r"^(?:(?:trong|het|ca|nguyen|con lai|noi) )*tuan$").is_match(&f) {
        return Some(Span::between(today, sunday));
    }
    if re!(r"^(?:tu )?(?:may |vai |\d+ )?(?:hom|bua|ngay) (?:truoc|no|qua)$|^truoc (?:hom nay|gio|nay)$")
        .is_match(&f)
        && f != "hom qua"
    {
        return Some(Span::between(
            today - Duration::days(14),
            today - Duration::days(1),
        ));
    }
    None
}

fn span(text: &str, exam: Option<NaiveDate>, world: &World) -> Option<Span> {
    let s = said(text);
    // "Hạn trong tuần này mà trước thứ sáu": both hold.
    if let Some(m) =
        re!(r"^((?:trong )?(?:tuan|thang) (?:nay|sau|\d+))( ma| nhung)? (?:truoc|sau|tu) \S")
            .captures(&s.words.join(" "))
        && let skip = m[1].split(' ').count() + usize::from(m.get(2).is_some())
        && let (Some(a), Some(b)) = (
            span(&s.raw[..skip].join(" "), exam, world),
            span(&s.raw[skip..].join(" "), exam, world),
        )
        && let Some(from) = a.first()
        && let only = (0..31)
            .map(|n| from + Duration::days(n))
            .filter(|d| a.has(*d) && b.has(*d))
            .collect::<Vec<_>>()
        && !only.is_empty()
    {
        return Some(Span {
            only,
            ..Default::default()
        });
    }
    // "Thứ bảy từ nay đến hết ngày 20", "thứ hai trong tháng này": those weekdays in it.
    if let Some(m) =
        re!(r"^((?:(?:moi|cac|may|nhung) )?(?:thu \w+|t[2-7]|cn|chu nhat)) (?:tu|trong|thang) ")
            .captures(&s.words.join(" "))
        && let skip = m[1].split(' ').count()
        && let Some((_, d)) = read::days(&m[1], world.now.date()).first()
        && let Some(whole) = span(&s.raw[skip..].join(" "), exam, world)
        && whole
            .first()
            .zip(whole.last())
            .is_none_or(|(a, b)| (b - a).num_days() > 6)
    {
        let from = whole.first().unwrap_or(world.now.date());
        let day = d[0].weekday();
        return Some(Span {
            only: (0..150)
                .map(|n| from + Duration::days(n))
                .filter(|x| x.weekday() == day && whole.has(*x))
                .collect(),
            ..Default::default()
        });
    }
    if let Some(found) = range(text, exam, world) {
        return Some(found);
    }
    let f = dated(&said(text).f);
    let f = f.as_str();
    let today = world.now.date();
    // Without a year, "6/3" in the middle of March has just been.
    let near = |d: NaiveDate| {
        let back = d.with_year(d.year() - 1);
        back.filter(|b| (d - today).num_days() > 300 && !re!(r"\d{4}").is_match(f) && *b < today)
            .unwrap_or(d)
    };
    let day = |n| today + Duration::days(n);
    let monday = day(-i64::from(today.weekday().num_days_from_monday()));
    let far = day(150);
    if mentions_exam(f)
        && let Some(exam) = exam
    {
        return Some(if re!(r"^(?:vao |dung |cai )?(?:(?:sang|trua|chieu|toi) )?(?:bua|hom|ngay)(?: di| co)? (?:thi|kiem tra)\b").is_match(f)
            && !re!(r"\b(?:truoc|toi|den|sau|xong|qua)\b").is_match(f)
        {
            Span::between(exam, exam)
        } else if re!(r"\b(?:sau|xong|qua)\b").is_match(f) {
            Span::between(exam + Duration::days(1), exam + Duration::days(14))
        } else {
            Span::between(today, exam - Duration::days(1))
        });
    }
    if let Some(m) =
        re!(r"\b(\d{1,2}) ?(?:-|den|toi|qua) ?(\d{1,2})(?:/| thang )(\d{1,2})\b").captures(f)
        && let (Ok(a), Ok(b), Ok(month)) = (m[1].parse(), m[2].parse(), m[3].parse::<u32>())
        && let year = today.year() + i32::from(month < today.month())
        && let (Some(a), Some(b)) = (
            NaiveDate::from_ymd_opt(year, month, a),
            NaiveDate::from_ymd_opt(year, month, b),
        )
        && a <= b
    {
        return Some(Span::between(a, b));
    }
    if let Some(m) = re!(format!(
        r"\b(?:{COUNT}|vai|may) (ngay|hom|bua|tuan|thang)(?: (?:toi|nua|sau|ke tiep|tiep theo|ke|gan day))?\b"
    ))
    .captures(f)
        && !f.contains(" truoc")
        && !m[0].starts_with("may ngay nay")
        && (read::days(f, today).is_empty() || re!(format!(r"^(?:trong |vong )*{COUNT} tuan toi$")).is_match(f) && count(&m[0]).is_some_and(|n| n > 1))
    {
        let n = count(&m[0]).unwrap_or(3) as i64;
        return Some(match &m[2] {
            "tuan" => Span::between(today, day(7 * n)),
            "thang" => Span::between(today, day(30 * n)),
            _ => Span::between(today, day(n)),
        });
    }
    if let Some(m) =
        re!(r"\b(het|cuoi|dau|trong)? ?thang (nay|sau|toi|\d{1,2})\b|\b(het|cuoi) thang\b")
            .captures(f)
        && !re!(r"\d (?:thang|/)|ngay \d").is_match(f)
    {
        let start = match m.get(2).map(|x| x.as_str()) {
            Some("sau" | "toi") => month_end(today) + Duration::days(1),
            Some(n) if n != "nay" => {
                let month: u32 = n.parse().ok()?;
                let year = today.year() + i32::from(month < today.month());
                NaiveDate::from_ymd_opt(year, month, 1)?
            }
            _ => today.with_day(1)?,
        };
        let end = month_end(start);
        let until = re!(r"\b(?:toi|den|qua) (?:het |cuoi )?$")
            .is_match(&f[..m.get(1).or(m.get(3)).map_or(0, |x| x.start())]);
        return Some(match m.get(1).or(m.get(3)).map(|x| x.as_str()) {
            Some("cuoi") if until => Span::between(start.max(today), end),
            Some("cuoi") => Span::between((end - Duration::days(9)).max(today), end),
            Some("dau") => Span::between(start, start + Duration::days(9)),
            _ => Span::between(start.max(today), end),
        });
    }
    if re!(r"\btuan (?:truoc|roi|vua roi|vua qua)\b").is_match(f) {
        return Some(Span::between(
            monday - Duration::days(7),
            monday - Duration::days(1),
        ));
    }
    if re!(r"\bhom qua\b").is_match(f) || text.to_lowercase().contains("hôm qua") {
        let to = if re!(r"\b(?:hom|bua) nay\b").is_match(f) {
            0
        } else {
            -1
        };
        return Some(Span::between(day(-1), day(to)));
    }
    if f.contains("hom kia") || f.contains("bua kia") {
        return Some(Span::between(day(-2), day(-2)));
    }
    if re!(r"^(?:lat|xiu|chut|ti)(?: nua)?$|^gio$").is_match(f) {
        return Some(Span::between(today, today));
    }
    let days = read::days(f, today);
    // "Mỗi thứ hai", "các buổi thứ hai", "thứ ba hằng tuần".
    if weekday(f)
        && re!(r"\b(?:moi|cac|may|nhung|hang tuan|moi tuan|luc nao|tat ca|nao)\b").is_match(f)
    {
        let wanted: Vec<_> = days
            .iter()
            .flat_map(|(_, d)| d)
            .map(|d| d.weekday())
            .collect();
        return Some(Span {
            from: Some(today),
            to: Some(far),
            only: (0..150)
                .map(day)
                .filter(|d| wanted.contains(&d.weekday()))
                .collect(),
        });
    }
    let (first, last) = (days.first()?, days.last()?);
    let begins = |r: &std::ops::Range<usize>, pattern: &str| {
        let before = f[..r.start].trim_end();
        pattern
            .split('|')
            .any(|p| before == p || before.ends_with(&format!(" {p}")))
    };
    let (a, b) = (*first.1.first()?, *last.1.last()?);
    if days.len() > 1 {
        // The weekday parser can consume the range connector "tới" as "next".
        let mut between = &f[first.0.end..last.0.start];
        if between.trim().is_empty()
            && f[first.0.clone()].ends_with(" toi")
            && !f[first.0.clone()].ends_with("tuan toi")
        {
            between = "toi";
        }
        if re!(r"^ ?(?:-|den|toi|qua|cho den|cho toi|het|den het|toi het)(?: (?:ngay|het))? ?$")
            .is_match(between)
        {
            // A trailing week qualifier applies to both weekdays in the range.
            let start = &f[first.0.clone()];
            let end = &f[last.0.clone()];
            let a = if weekday(start)
                && !start.contains("tuan")
                && weekday(end)
                && end.contains("tuan")
            {
                let back = (7 + b.weekday().num_days_from_monday()
                    - a.weekday().num_days_from_monday())
                    % 7;
                b - Duration::days(i64::from(back))
            } else {
                a
            };
            let to = if b < a { b + Duration::days(7) } else { b };
            return Some(Span::between(a, to));
        }
        let mut only: Vec<_> = days.iter().flat_map(|(_, d)| d.iter().copied()).collect();
        // "Thứ ba tuần sau": the weekday within that week.
        let week = days.iter().find(|(_, d)| d.len() > 1);
        let named: Vec<_> = days
            .iter()
            .filter(|(_, d)| d.len() == 1)
            .map(|(_, d)| d[0].weekday())
            .collect();
        if let Some((_, week)) = week
            && !named.is_empty()
        {
            only = week
                .iter()
                .copied()
                .filter(|d| named.contains(&d.weekday()))
                .collect();
        }
        return Some(Span {
            only,
            ..Default::default()
        });
    }
    let rest = f[last.0.end..].trim();
    if begins(&first.0, "tu|tu ngay|ke tu|ke tu ngay|bat dau tu") || rest.starts_with("tro di") {
        return Some(Span {
            from: Some(a),
            to: None,
            only: vec![],
        });
    }
    if begins(&first.0, "sau|sau ngay|qua khoi") {
        return Some(Span {
            from: Some(b + Duration::days(1)),
            to: None,
            only: vec![],
        });
    }
    if begins(&first.0, "truoc|truoc ngay") || rest.starts_with("tro ve truoc") {
        return Some(Span::between(today, a - Duration::days(1)));
    }
    if begins(
        &first.0,
        "toi|den|het|cho den|cho toi|toi het|den het|toi ngay|den ngay",
    ) {
        return Some(Span::between(today, b));
    }
    Some(Span {
        only: first.1.iter().copied().map(near).collect(),
        ..Default::default()
    })
}

// Whether a start time belongs to the part of the day, or fits "sau 5 giờ".
fn part(text: &str) -> impl Fn(Option<NaiveTime>) -> bool + use<> {
    let s = said(text);
    let hour = |h, m| NaiveTime::from_hms_opt(h, m, 0).unwrap_or_default();
    let clocks = read::clocks(&s.clock);
    let (mut from, mut to) = (NaiveTime::MIN, hour(23, 59));
    let mut exact = None;
    let (mut exclude_start, mut exclude_end) = (false, false);
    if let [(_, a), .., (_, b)] = clocks.as_slice() {
        (from, to) = (*a, *b);
    } else if let [(r, t)] = clocks.as_slice() {
        let before = s.clock[..r.start].trim_end();
        let after = s.clock[r.end..].trim();
        if before.ends_with("sau")
            || before.ends_with("ra")
            || re!(r"\b(?:tre|muon|qua)(?: hon)?$").is_match(before)
            || after.starts_with("tro di")
        {
            from = *t;
            exclude_start = !before.ends_with("ra") && !after.starts_with("tro di");
        } else if before.ends_with("truoc") || after.starts_with("tro ve") {
            to = *t;
            exclude_end = before.ends_with("truoc");
        } else {
            exact = Some(*t)
        }
    } else {
        (from, to) = match period(text) {
            Some("sáng") => (from, hour(11, 59)),
            Some("trưa") => (hour(11, 0), hour(13, 30)),
            Some("chiều") => (hour(12, 0), hour(17, 59)),
            Some(_) => (hour(17, 30), to),
            None => (from, to),
        };
    }
    move |start| {
        start.is_some_and(|t| match exact {
            Some(e) => t == e,
            None => {
                (t > from || !exclude_start && t == from) && (t < to || !exclude_end && t == to)
            }
        })
    }
}

// Courses that a phrase names; several when it lists several.
fn courses<'a>(text: &str, world: &World<'a>) -> Vec<&'a str> {
    // "TT HCM" is one course, not "Tiếng Trung" and another.
    let short = said(text).words;
    if short.len() > 1 && short.iter().all(|w| w.len() < 4) {
        let whole = |c: &&str| {
            said(c)
                .words
                .iter()
                .filter_map(|w| w.chars().next())
                .eq(short.concat().chars())
        };
        if let Some(c) = (world.things.iter())
            .map(|x| x.course.as_str())
            .filter(|c| !c.is_empty())
            .find(whole)
        {
            return vec![c];
        }
    }
    let mut hits = matching::courses(&said(text).words, world);
    hits.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then(b.span.len().cmp(&a.span.len()))
    });
    let mut taken: Vec<(std::ops::Range<usize>, f64)> = vec![];
    let mut found = vec![];
    for c in hits {
        let clash = taken
            .iter()
            .find(|(r, _)| r.start < c.span.end && c.span.start < r.end);
        // Two courses that fit the same words equally well both stay.
        if clash.is_some_and(|(r, s)| *r != c.span || s - c.score > 0.02) || found.contains(&c.name)
        {
            continue;
        }
        taken.push((c.span.clone(), c.score));
        found.push(c.name);
    }
    if found.is_empty() {
        found = partly(text, world);
    } else if found.len() > 1
        && let [one] = partly(text, world)[..]
        && found.contains(&one)
    {
        // "Công tác XH" is one course, not "Công tác ..." and "Xã hội ...".
        found = vec![one]
    }
    found
}

// Some of the words of a course name, in order, or their initials: "sử", "cơ", "PPNC".
fn partly<'a>(text: &str, world: &World<'a>) -> Vec<&'a str> {
    let plain = "mon lop buoi ca tiet gio hoc thi bai kiem tra kt giua cuoi ky lich may cac nhung";
    let query: Vec<_> = (said(text).words.into_iter())
        .filter(|w| !plain.split(' ').any(|p| p == w))
        .collect();
    if query.iter().all(|w| w.len() < 2 || number(w)) {
        return vec![];
    }
    let mut names: Vec<_> = (world.things.iter().map(|x| x.course.as_str()))
        .chain(world.courses.iter().map(String::as_str))
        .filter(|c| {
            let name = said(c).words;
            let initials: String = (name.iter().filter(|w| *w != "va"))
                .filter_map(|w| w.chars().next())
                .collect();
            let mut rest = name.iter();
            initials == query.concat()
                || name.windows(query.len()).any(|w| w == query)
                || query.len() > 1 && query.iter().all(|w| rest.any(|n| n == w))
                || query.len() == 1 && query[0].len() > 1 && initials.contains(&query[0])
                || query.len() == 1 && name.iter().any(|w| shortened(&query[0], w))
        })
        .collect();
    names.sort_unstable();
    names.dedup();
    names
}

// "Mar" and "mkt" are "marketing".
fn shortened(short: &str, word: &str) -> bool {
    let mut rest = word.chars();
    short.len() > 2
        && word.len() > short.len() + 1
        && (word.starts_with(short)
            || short.as_bytes()[0] == word.as_bytes()[0]
                && !short.contains(['a', 'e', 'i', 'o', 'u', 'y'])
                && short.chars().all(|c| rest.any(|r| r == c)))
}

fn number(w: &str) -> bool {
    w.bytes().all(|b| b.is_ascii_digit())
}

fn named<'a>(step: &Step, world: &World<'a>) -> Option<Vec<&'a str>> {
    let all: Vec<_> = step
        .each("course")
        .flat_map(|s| courses(s, world))
        .collect();
    step.get("course").map(|_| all)
}

fn close(a: &str, b: &str) -> bool {
    let long = a.len() > 2 && b.len() > 2 && a.len().abs_diff(b.len()) < 2;
    // One letter wrong or missing.
    a == b
        || long && a.parse::<u32>().is_err() && {
            let same = a.bytes().zip(b.bytes()).take_while(|(x, y)| x == y).count();
            let tail = (a.bytes().rev().zip(b.bytes().rev()))
                .take_while(|(x, y)| x == y)
                .count();
            same > 0 && same + tail + 1 >= a.len().max(b.len())
        }
}

// Works and tasks whose title has the words the student used for them.
fn titled<'a>(text: &str, all: bool, world: &World<'a>) -> Vec<(&'a str, f64)> {
    let plain =
        "bai cac may nhung cai viec deadline han do nay kia mon di mua lam nop cua cho phan";
    let short = |s: &str| {
        let f = said(s).f.replace("cau lac bo", "clb");
        re!(r"\bso (\d)").replace_all(&f, "$1").into_owned()
    };
    let words: Vec<_> = short(text).split(' ').map(str::to_owned).collect();
    let mut keys: Vec<_> = (words.iter())
        .filter(|w| !plain.split(' ').any(|p| p == *w))
        .collect();
    if keys.is_empty() {
        keys = words.iter().collect();
    }
    let courses = courses(text, world);
    let scores = matching::items(&words, world).0;
    let mut found: Vec<_> = world
        .things
        .iter()
        .filter(|x| matches!(x.kind, Kind::Deadline | Kind::Task))
        .filter_map(|x| {
            let title: Vec<_> = short(&x.name).split(' ').map(str::to_owned).collect();
            let of_course = courses.contains(&x.course.as_str());
            let hit = |w: &str| {
                let initials: String = title.iter().filter_map(|t| t.chars().next()).collect();
                if title.iter().any(|t| t == w) {
                    1.
                } else if w.len() > 1 && initials.contains(w) {
                    0.9
                } else if title.iter().any(|t| close(w, t)) {
                    0.8
                } else if of_course {
                    0.5
                } else {
                    0.
                }
            };
            // "Lab 5" is never lab 4.
            if (keys.iter()).any(|w| w.parse::<u32>().is_ok() && !title.contains(w)) {
                return None;
            }
            let share = keys.iter().map(|w| hit(w)).sum::<f64>() / keys.len() as f64;
            // "Đi cảng" is "Đi cảng Cát Lái" before "Họp nhóm cảng".
            let whole = words.len() > 1 && title.windows(words.len()).any(|w| w == words);
            let rank = share
                + 0.1 * scores.get(x.id.as_str()).copied().unwrap_or_default()
                + if whole { 0.1 } else { 0. }
                + if title == words { 0.1 } else { 0. }
                // Of two that fit, "bài" is the one for a course.
                + if words[0] == "bai" && x.kind == Kind::Deadline { 0.06 } else { 0. };
            (share >= 0.5).then_some((x.id.as_str(), rank))
        })
        .collect();
    found.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
    let best = found.first().map_or(0., |x| x.1);
    found.retain(|x| x.1 >= best - if all { 0.3 } else { 0.05 });
    // "Họp nhóm db" is "Họp nhóm đồ án CSDL": the course among the words tells which.
    if found.len() > 1
        && let Some(end) = words.last().filter(|w| words.len() > 1 && !number(w))
        && let [course] = self::courses(end, world)[..]
    {
        let about = |id: &str| {
            (world.things.iter()).any(|x| {
                x.id == id
                    && (x.course == course || self::courses(&x.name, world).contains(&course))
            })
        };
        if found.iter().any(|(id, _)| about(id)) {
            found.retain(|(id, _)| about(id))
        }
    }
    found
}

fn labelled(text: &str, x: &Thing) -> bool {
    let full = |s: &str| {
        let s = re!(r"\bkt\b").replace_all(s, "kiem tra");
        let s = re!(r"\bgk\b").replace_all(&s, "giua ky");
        let s = re!(r"\bck\b").replace_all(&s, "cuoi ky");
        s.replace("giua ki", "giua ky")
            .replace("cuoi ki", "cuoi ky")
    };
    let (f, label) = (full(&said(text).f), full(&said(&x.label).f));
    // Match a spoken fragment of the actual exam name, including subject-specific tests.
    if !f.is_empty() && format!(" {label} ").contains(&format!(" {f} ")) {
        return true;
    }
    if ["giua", "cuoi", "van dap", "thuc hanh"]
        .iter()
        .any(|k| f.contains(k) && label.contains(k))
    {
        return true;
    }
    let plain = "thi bai ca mon buoi lich ky kiem tra phan dot lan cua hoc";
    let mut own = (f.split(' '))
        .filter(|w| !plain.split(' ').any(|p| p == *w))
        .peekable();
    let whole = format!("{label} {}", flat(&x.course));
    let mut hit = false;
    own.peek().is_some()
        && own.all(|w| {
            hit |= label.split(' ').any(|l| l == w);
            whole.split(' ').any(|l| l == w)
        })
        && hit
}

// What the previous step was about, for "nó", "mấy cái đó".
#[derive(Clone, Debug)]
enum Last {
    Things(Vec<usize>),
    New(Vec<usize>),
    // A time window is not itself a task. Only its explicit exam anchor can be targeted.
    Window(Option<usize>),
}

pub(crate) fn exam<'a>(names: &[&str], world: &'a World) -> Option<&'a Thing> {
    (world.things.iter())
        .filter(|x| x.kind == Kind::Exam && x.date >= world.now.date())
        .filter(|x| names.is_empty() || names.contains(&x.course.as_str()))
        .min_by_key(|x| (x.date, x.start))
}

// "Hai cái đầu", "buổi cuối cùng".
fn first(mut found: Vec<usize>, n: &str) -> Vec<usize> {
    let f = said(n).f;
    // "Lớp thứ hai" is the second one.
    if let Some(m) = re!(r"\bthu (hai|ba|2|3)\b").captures(&f) {
        let k = if matches!(&m[1], "hai" | "2") { 1 } else { 2 };
        return found.get(k).map(|&i| vec![i]).unwrap_or_default();
    }
    if count(&f).is_none() && !ordinal(&f) {
        return found;
    }
    let k = count(&f).unwrap_or(1).min(found.len());
    if re!(r"\b(?:cuoi|xa nhat|tre nhat)\b").is_match(&f) {
        return found.split_off(found.len() - k);
    }
    found.truncate(k);
    found
}

fn ordinal(f: &str) -> bool {
    !f.contains("bat dau")
        && re!(r"\bthu (?:hai|ba|2|3)\b|\b(?:dau|toi|gan|ke|lien|som|cuoi|xa|tiep|sap|truoc|sau|nhat)\b").is_match(f)
}

// "Trừ lớp học", "bài thi thì để yên": a whole kind of things.
fn sort(text: &str) -> Option<Kind> {
    let f = said(text).f;
    let rest = re!(r"^(?:(?:cac|may|nhung|buoi|lich|gio|ca|cai|mon) )+").replace(&f, "");
    Some(match &*rest {
        "lop" | "hoc" | "lop hoc" | "di hoc" | "tiet hoc" | "tiet" => Kind::Lesson,
        "thi" | "di thi" | "bai thi" | "thi cu" | "kiem tra" => Kind::Exam,
        "viec" | "viec rieng" | "viec ca nhan" => Kind::Task,
        "deadline" | "han nop" | "bai nop" | "bai tap" => Kind::Deadline,
        _ => return None,
    })
}

// "Lab mạng", "buổi lý thuyết": whether it is a class in a practice room, and the words left.
fn practice(text: &str) -> Option<(bool, String)> {
    let raw = said(text).raw.join(" ");
    let m = re!(r"(?i)^(?:(?:các|mấy|những|buổi|tiết|lớp|cac|may|nhung|buoi|tiet|lop) )*(lab|thực hành|thuc hanh|lý thuyết|ly thuyet)(?: môn| mon| bên)?(?: |$)")
        .captures(&raw)?;
    Some((
        !flat(&m[1]).starts_with("ly"),
        raw[m[0].len()..].trim().to_owned(),
    ))
}

fn practised(x: &Thing) -> bool {
    re!(r"^(?:lab|pm|ptn|pth|th|xuong|phong may|phong lab|studio)(?:\b|\d)")
        .is_match(&flat(&x.room))
}

fn select(
    step: &Step,
    last: &Last,
    world: &World,
    effects: &[Value],
) -> Result<Vec<usize>, &'static str> {
    let now = world.now;
    let looks = matches!(step.op.as_str(), "show" | "count");
    let many = step.is("all") || looks;
    let mut kinds = match (step.kind, step.op.as_str()) {
        (Some(k), _) => vec![k],
        (None, "off" | "on") => vec![Kind::Lesson],
        (None, "done" | "undone") => vec![Kind::Deadline, Kind::Task],
        (None, "delete") => vec![Kind::Task],
        _ if step.get("label").is_some() => vec![Kind::Exam],
        _ if step.get("item").is_some() || step.is("late") || step.is("finished") => {
            vec![Kind::Deadline, Kind::Task]
        }
        _ => vec![Kind::Lesson, Kind::Exam, Kind::Deadline, Kind::Task],
    };
    if step.kind == Some(Kind::Deadline) || step.kind == Some(Kind::Task) {
        // Students call their own tasks deadlines, and the other way round.
        if step.get("item").is_some() {
            kinds = vec![Kind::Deadline, Kind::Task]
        }
    }
    // "Dời hết, trừ lớp học": all but that kind.
    let out = |k: &str| k.starts_with('x');
    let spared: Vec<_> = (step.said.iter())
        .filter(|(k, _)| out(k))
        .filter_map(|(_, v)| sort(v))
        .collect();
    if step.op != "off" && step.kind.is_some_and(|k| spared.contains(&k)) {
        kinds = vec![Kind::Lesson, Kind::Exam, Kind::Deadline, Kind::Task]
    }
    kinds.retain(|k| !spared.contains(k));
    let names = named(step, world);
    let anchor = |names: &Option<Vec<&str>>| {
        exam(names.as_deref().unwrap_or_default(), world).map(|x| x.date)
    };
    let when = step.get("when").and_then(|s| {
        // "Sau hôm thi Mạch": the exam is named among the words for the days.
        let plain = "truoc sau khi luc hom ngay bua thi xong giua cuoi ky ki mon buoi lich toi den tu kiem tra gio nay";
        let left: Vec<_> = (said(s).raw.into_iter())
            .filter(|w| !plain.split(' ').any(|p| p == flat(w)))
            .collect();
        let own = Some(courses(&left.join(" "), world))
            .filter(|c| mentions_exam(&said(s).f) && !left.is_empty() && !c.is_empty());
        span(s, anchor(&own.or(names.clone())), world)
    });
    // "Tin mấy bữa thứ ba": with one course and "all", every Tuesday.
    let when = match when {
        Some(s)
            if step.is("all")
                && (names.as_ref().is_some_and(|n| n.len() == 1)
                    || step.op == "set" && step.get("item").is_some()
                    || step.get("xwhen").is_some())
                && re!(r"^(?:thu \w+|t[2-7]|cn|chu nhat)$")
                    .is_match(&step.get("when").map(|s| said(s).f).unwrap_or_default()) =>
        {
            let day = s.first().map(|d| d.weekday());
            Some(Span {
                from: Some(now.date()),
                only: (world.things.iter().map(|x| x.date))
                    .filter(|d| Some(d.weekday()) == day)
                    .collect(),
                to: None,
            })
        }
        w => w,
    };
    let from_now = (step.get("when")).is_some_and(|s| {
        re!(r"^(?:ke |tinh )?(?:tu )?(?:bay |luc )?(?:gio|nay)\b").is_match(&said(s).f)
    });
    let items = step.get("item").map(|_| {
        let each = step.each("item").flat_map(|s| titled(s, many, world));
        each.collect::<Vec<_>>()
    });
    // A date can itself name a part of the day. In "từ giờ tới tối nay" it only ends the range.
    let implicit = step
        .get("when")
        .filter(|s| {
            let s = said(s);
            s.raw.iter().any(|w| w == "tối")
                && !s.raw.iter().any(|w| matches!(w.as_str(), "tới" | "đến"))
                || !re!(r"^(?:(?:tu|den|toi) .*|(?:bay )?gio )\b(?:den|toi)\b ").is_match(&s.f)
        })
        .filter(|s| period(s).is_some());
    let has_period = implicit.is_some();
    // "Tuần này làm xong được mấy việc": from its Monday.
    let when = when.map(|mut w| {
        let monday = now.date() - Duration::days(i64::from(now.weekday().num_days_from_monday()));
        if (step.is("finished") || step.op == "undone")
            && w.first().is_some_and(|d| d >= now.date())
            && step
                .get("when")
                .is_some_and(|v| re!(r"\btuan nay\b").is_match(&said(v).f))
        {
            w = Span::between(monday, monday + Duration::days(6))
        }
        w
    });
    // "Lớp nào tan sau 3 giờ".
    let ends =
        (step.each("part")).any(|v| re!(r"\b(?:tan|ket thuc|het gio)\b").is_match(&said(v).f));
    // "Trước 9h sáng hay sau 5h chiều": either.
    let within: Vec<_> = match step.get("part") {
        Some(_) => {
            let hours = |v: &&str| !read::clocks(&said(v).clock).is_empty();
            let several = step.each("part").all(|v| hours(&v));
            step.each("part")
                .take(if several { usize::MAX } else { 1 })
                .map(part)
                .collect()
        }
        // "Chiều mai với tối mai": both.
        None => match implicit.map(|s| said(s).raw) {
            Some(raw) => {
                let mut each: Vec<_> = raw
                    .into_iter()
                    .filter(|w| matches!(w.as_str(), "sáng" | "trưa" | "chiều" | "tối"))
                    .collect();
                each.dedup();
                if each.len() > 1 {
                    each.iter().map(|w| part(w)).collect()
                } else {
                    implicit.map(part).into_iter().collect()
                }
            }
            None => vec![],
        },
    };
    let long = step.get("longer").and_then(|s| {
        let f = said(s).f;
        let less = re!(r"\b(?:duoi|it hon|ngan|chua toi|khong qua)\b").is_match(&f);
        let equal = re!(r"\b(?:tro len|tro xuong|it nhat|toi thieu|khong qua)\b").is_match(&f);
        Some((amount(s)?, less, equal))
    });
    // "Trừ buổi ở xưởng", "lớp bên PM3": a room where a course was expected.
    let there = |v: &str, x: &Thing| {
        let words = re!(r"^(?:(?:di|o|ben|phong|hoc|lop|buoi|day|toa|khu)\s+)+")
            .replace(&flat(v), "")
            .into_owned();
        words == "xuong" && re!(r"^x ?\d").is_match(&flat(&x.room))
            || words.len() > 1
                && format!(" {} ", flat(&x.room).replace(['-', '.'], " "))
                    .contains(&format!(" {words} "))
    };
    // A failed filter must never expand a proposed change to the whole calendar.
    if step.get("when").is_some() && when.is_none()
        || step.each("xwhen").any(|v| span(v, None, world).is_none())
    {
        return Err("day");
    }
    if step.get("longer").is_some() && long.is_none()
        || step.each("part").chain(step.each("xpart")).any(|v| {
            let s = said(v);
            period(v).is_none() && read::clocks(&s.clock).is_empty()
        })
    {
        return Err("time");
    }
    if step
        .each("course")
        .any(|v| courses(v, world).is_empty() && !world.things.iter().any(|x| there(v, x)))
        || step.each("item").any(|v| titled(v, many, world).is_empty())
        || step.each("xcourse").chain(step.each("xitem")).any(|v| {
            courses(v, world).is_empty()
                && titled(v, true, world).is_empty()
                && !world.things.iter().any(|x| there(v, x))
                && sort(v).is_none()
        })
        || step.each("xlabel").any(|v| {
            sort(v).is_none()
                && sort(
                    re!(r"^(?:co|bi|trung|dung) ")
                        .replace(&said(v).f, "")
                        .as_ref(),
                )
                .is_none()
                && !world
                    .things
                    .iter()
                    .any(|x| x.kind == Kind::Exam && labelled(v, x))
        })
    {
        return Err("target");
    }
    let lasts = |x: &Thing| {
        long.is_none_or(|(limit, less, equal)| {
            let (Some(a), Some(b)) = (x.start, x.end) else {
                return false;
            };
            let m = (b - a).num_minutes();
            equal && m == limit || if less { m < limit } else { m > limit }
        })
    };
    let late = |x: &Thing| {
        let t = x
            .start
            .unwrap_or(NaiveTime::from_hms_opt(23, 59, 0).unwrap_or_default());
        x.date.and_time(t) < now
    };
    // "Việc nào trùng giờ học Mạch", "tiết nào đụng giờ thi": the other side of the clash.
    let against = |y: &Thing| match step.kind {
        Some(Kind::Task) => names.as_ref().map(|n| n.contains(&y.course.as_str())),
        Some(Kind::Lesson) if step.get("label").is_some() => Some(
            y.kind == Kind::Exam
                && step.each("label").any(|l| {
                    re!(r"^(?:gio |lich |buoi |ca |bai |ky )*(?:thi|kiem tra|kt)$")
                        .is_match(&said(l).f)
                        || labelled(l, y)
                        || courses(l, world).contains(&y.course.as_str())
                }),
        ),
        Some(Kind::Lesson) if items.is_some() => {
            items.as_ref().map(|v| v.iter().any(|(id, _)| *id == y.id))
        }
        // Two lessons at once, or a lesson and an exam. A task may well be done in class.
        Some(Kind::Lesson) => Some(matches!(y.kind, Kind::Lesson | Kind::Exam)),
        _ => None,
    };
    let other = step.is("clash")
        && match step.kind {
            Some(Kind::Task) => names.is_some(),
            Some(Kind::Lesson) => step.get("label").is_some() || items.is_some(),
            _ => false,
        };

    let meeting = |x: &Thing, any: bool| {
        let (Some(a), true) = (
            x.start,
            x.kind != Kind::Deadline || step.kind == Some(Kind::Deadline),
        ) else {
            return false;
        };
        let b = x.end.unwrap_or(a);
        world.things.iter().any(|y| {
            y.id != x.id
                && (any || against(y).unwrap_or(true))
                && y.date == x.date
                && y.kind != Kind::Deadline
                && y.start.is_some_and(|c| {
                    let d = y.end.unwrap_or(c);
                    a.max(c) < b.min(d)
                        || a == c
                        || a == b && c < a && a < d
                        || c == d && a < c && c < b
                })
        })
    };
    // "Trùng giờ với việc khác": own things count when no class or exam is in the way.
    let wide = step.is("clash")
        && step.kind == Some(Kind::Lesson)
        && step.get("label").is_none()
        && items.is_none()
        && !(world.things.iter()).any(|x| {
            x.kind == Kind::Lesson
                && meeting(x, false)
                && step
                    .get("room")
                    .is_none_or(|r| flat(&x.room) == flat(&place(r, world)))
                && names
                    .as_ref()
                    .is_none_or(|n| n.contains(&x.course.as_str()))
                && when.as_ref().is_none_or(|w| w.has(x.date))
        });
    let busy = |x: &Thing| meeting(x, wide);
    let meets = |x: &Thing| {
        (world.things.iter()).any(|y| {
            y.kind == Kind::Exam
                && y.date == x.date
                && y.start < x.end
                && x.start < y.end
                && y.start.is_some()
        })
    };
    // Bare weekday exclusions recur within the selected interval. Qualified
    // dates still refer only to the specified occurrence.
    let excluded_days: Vec<_> = step
        .each("xwhen")
        .filter_map(|v| {
            let dates = span(v, None, world)?;
            let weekly =
                when.is_some() && re!(r"^(?:thu \w+|t[2-7]|cn|chu nhat)$").is_match(&said(v).f);
            Some((dates, weekly))
        })
        .collect();
    let both = step.get("xpart").is_some() && step.get("xwhen").is_some();
    let one_evening = |x: &Thing| !both || excluded_days.iter().any(|(d, _)| d.has(x.date));
    let except = |x: &Thing| {
        if !both
            && excluded_days.iter().any(|(dates, weekly)| {
                dates.has(x.date)
                    || *weekly
                        && dates
                            .first()
                            .is_some_and(|d| d.weekday() == x.date.weekday())
            })
        {
            return true;
        }
        step.said.iter().any(|(k, v)| match k.as_str() {
            "xid" => x.id == *v,
            "xsort" => practised(x) == (v == "lab"),
            "xcourse" | "xitem" if sort(v).is_some() => false,
            "xcourse" | "xitem" => {
                let (names, items) = (courses(v, world), titled(v, true, world));
                let course = names.contains(&x.course.as_str());
                let item = items.iter().any(|(id, _)| *id == x.id);
                // "Trừ lab 4" is a work, "trừ triết" a course; the other one if there is none.
                if names.is_empty() && items.is_empty() {
                    there(v, x)
                } else if k == "xcourse" && !names.is_empty() || items.is_empty() {
                    course
                } else {
                    item
                }
            }
            // "Trừ mấy buổi có thi": the classes of a course on its day.
            "xlabel"
                if x.kind == Kind::Lesson
                    && re!(r"^(?:co |bi |trung |dung )+(?:lich |gio )?(?:thi|kiem tra)$")
                        .is_match(&said(v).f) =>
            {
                (world.things.iter())
                    .any(|y| y.kind == Kind::Exam && y.date == x.date && y.course == x.course)
                    || meets(x)
            }
            "xlabel" => x.kind == Kind::Exam && labelled(v, x),
            // "Chừa buổi tối thứ sáu" is one evening.
            "xpart" => part(v)(x.start) && one_evening(x),
            _ => false,
        })
    };
    let deleted = |i: usize| {
        effects.iter().any(|e| {
            let gone = e["delete"] == true
                || e["off"] == true
                    && matches!(step.op.as_str(), "set" | "remind")
                    && !step.is("it");
            gone && e["id"] == world.things[i].id
        })
    };
    let look = |when: Option<&Span>| -> Vec<usize> {
        (0..world.things.len())
            .filter(|&i| !deleted(i))
            .filter(|&i| {
                let x = &world.things[i];
                let named = items
                    .as_ref()
                    .is_some_and(|v| v.iter().any(|(id, _)| *id == x.id));
                let work = matches!(x.kind, Kind::Deadline | Kind::Task);
                let past = when.is_some_and(|s| s.last().is_some_and(|d| d < now.date()));
                kinds.contains(&x.kind)
                    && (other || items.as_ref().is_none_or(|_| named))
                    && (other
                        || names.as_ref().is_none_or(|n| {
                            n.contains(&x.course.as_str())
                                || n.is_empty() && step.each("course").any(|v| there(v, x))
                        }))
                    && (other
                        || step.get("label").is_none()
                        || step.each("label").any(|l| labelled(l, x)))
                    && when.is_none_or(|s| s.has(x.date))
                    && (within.is_empty()
                        || within.iter().any(|p| p(if ends { x.end } else { x.start })))
                    && lasts(x)
                    && step
                        .get("sort")
                        .is_none_or(|v| practised(x) == (v == "lab"))
                    && (step.op == "set"
                        || step
                            .get("room")
                            .is_none_or(|r| flat(&x.room) == flat(&place(r, world))))
                    && (!step.is("clash") || busy(x))
                    && (!step.is("nohour") || x.start.is_none())
                    && (!step.is("late") || work && late(x))
                    && match (step.op.as_str(), work) {
                        ("undone", true) => x.done,
                        (_, true) if step.is("finished") => x.done,
                        ("delete", true) if named && !step.is("all") => true,
                        (_, true) => !x.done,
                        _ => true,
                    }
                    && (step.is("late")
                    || step.is("it")
                    || past
                    || named && !step.is("all")
                    || work && step.is("finished")
                    // "Tick hết việc hôm nay" has those of this morning too.
                    || step.op == "done" && !from_now && (when.is_some() || step.get("n").is_none())
                    || step.op == "undone"
                    || step.op == "delete" && !(step.is("all") && items.is_some())
                    || if work {
                        !late(x)
                    } else {
                        available(x, world) && x.date >= now.date()
                    })
                    && !except(x)
            })
            .collect()
    };
    let mut found = look(when.as_ref());
    if step.is("all")
        && let Some(k) = step.kind
        && found.iter().any(|&i| world.things[i].kind == k)
    {
        found.retain(|&i| world.things[i].kind == k)
    }
    // "Dạy kèm chiều mai" that is at six: the day is enough for a thing said by name.
    if found.is_empty()
        && step.get("part").is_none()
        && has_period
        && (items.is_some() || names.is_some())
        && let Some(day) = step.get("when")
        && let bare = re!(r"(?i)\b(?:sáng|trưa|chiều|tối|đêm|khuya|sang|trua|chieu|toi|dem)\b")
            .replace_all(day, " ")
            .trim()
            .to_owned()
        // Only ever with fewer words, or this would never end.
        && bare.len() < day.len()
        && span(&bare, None, world).is_some()
    {
        let mut there = step.clone();
        for (k, v) in &mut there.said {
            if k == "when" {
                *v = bare.clone()
            }
        }
        return select(&there, last, world, effects);
    }
    // Nothing next Monday or on the coming 8th: the one that has just been.
    if found.is_empty()
        && let Some(s) = &when
        && let [d] = s.only[..]
        && let f = step
            .get("when")
            .map(|s| dated(&said(s).f))
            .unwrap_or_default()
        && re!(r"^(?:hom |ngay |sang |trua |chieu |toi )*(?:thu \w+|t\d|cn|chu nhat|\d+)$")
            .is_match(&f)
        && let Some(back) = if weekday(&f) {
            Some(d - Duration::days(7))
        } else {
            now.date().with_day(d.day())
        }
        && back <= now.date()
    {
        found = look(Some(&Span {
            only: vec![back],
            ..Default::default()
        }));
    }
    // "Đổi PM3 sang PM5", "tiết 8h thành 9h": the old value tells which ones.
    for old in step.each("old") {
        let (room, at) = (flat(&place(old, world)), clock(old, None));
        let day = span(old, None, world);
        let was = |i: &usize| {
            let x = &world.things[*i];
            !x.room.is_empty()
                && (flat(&x.room) == room
                    || room.len() > 2
                        && format!(" {} ", flat(&x.room)).contains(&format!(" {room} ")))
                || at.is_some() && x.start == at
                || day.as_ref().is_some_and(|d| d.has(x.date))
        };
        if found.iter().any(was) {
            found.retain(was)
        }
    }
    found.sort_by_key(|&i| (world.things[i].date, world.things[i].start));
    let filtered = step.kind.is_some()
        || step
            .said
            .iter()
            .any(|(k, _)| matches!(k.as_str(), "course" | "item" | "label" | "when" | "part"))
        || step.is("late")
        || step.is("clash")
        || step.is("nohour")
        || long.is_some()
        || step.get("old").is_some()
        || step.said.iter().any(|(k, _)| k.starts_with('x'));
    if step.is("it") {
        let before = match last {
            Last::Things(v) if !v.is_empty() => v.clone(),
            Last::Window(Some(i)) if step.kind.is_none_or(|k| world.things[*i].kind == k) => {
                vec![*i]
            }
            Last::Window(_) | Last::New(_) => return Err("target"),
            _ => (world.open.iter())
                .filter_map(|id| world.things.iter().position(|x| x.id == *id))
                .collect(),
        };
        if before.iter().copied().any(deleted) {
            return Err("target");
        }
        let both: Vec<_> = (before.iter().copied())
            .filter(|i| !filtered || found.contains(i))
            .collect();
        if both.is_empty() {
            return Err("target");
        }
        return Ok(match step.get("n") {
            // "Cả hai buổi ..., riêng buổi sau": the later one of them.
            Some(n) if re!(r"^(?:\w+ )?sau$").is_match(&said(n).f) => {
                both.last().copied().into_iter().collect()
            }
            Some(n) => first(both, n),
            None => both,
        });
    }
    let f = step.get("n").map(|n| said(n).f).unwrap_or_default();
    let ordered = ordinal(&f);
    // "Một trong hai buổi" does not say which.
    if re!(r"\btrong\b").is_match(&f) && count(&f).is_some_and(|n| n < found.len()) {
        return Err("target");
    }
    if let Some(n) = step.get("n")
        && (ordered || looks || re!(r"^(?:moi|tung) mon\b").is_match(&f))
    {
        // "Buổi cuối của mỗi môn": one for each course.
        let names: std::collections::BTreeSet<_> = (found.iter())
            .map(|&i| world.things[i].course.as_str())
            .collect();
        // "Buổi cuối của typo với nhiếp ảnh" too.
        let each = names.len() > 1 && step.each("course").count() > 1 && count(&f).is_none();
        // "Buổi học tiếp theo" is not the one going on.
        if looks && re!(r"\b(?:ke|tiep|toi|sau|sap)\b").is_match(&f) {
            let going = |x: &Thing| {
                x.kind == Kind::Lesson
                    && x.date == now.date()
                    && x.start.is_some_and(|t| t <= now.time())
            };
            found.retain(|&i| !going(&world.things[i]))
        }
        found = if each || re!(r"\b(?:moi|tung) mon\b").is_match(&f) {
            let of = |c: &str| {
                (found.iter().copied())
                    .filter(|&i| world.things[i].course == c)
                    .collect()
            };
            let one = |v: Vec<usize>| {
                if ordered {
                    first(v, n)
                } else {
                    v.into_iter().take(1).collect()
                }
            };
            names.iter().flat_map(|c| one(of(c))).collect()
        } else {
            first(found, n)
        };
    }
    if looks {
        return Ok(found);
    }
    if found.is_empty() {
        return Err("target");
    }
    // N occurrences from a given start date means the first N, not just one.
    if let Some(n) = count(&f)
        && !ordered
        && (step.is("all") && n < found.len()
            || when
                .as_ref()
                .is_some_and(|s| s.from.is_some() && s.to.is_none()))
    {
        if n == 0 || n > found.len() {
            return Err("target");
        }
        found.truncate(n);
        return Ok(found);
    }
    let listed = step.each("item").count().max(step.each("course").count()) > 1;
    // "Hai buổi dạy kèm sắp tới": the next two of the same thing.
    if let Some(n) = count(&f).filter(|n| step.get("n").is_some() && *n > 1 && *n < found.len())
        && items.is_some()
        && found
            .iter()
            .all(|&i| world.things[i].name == world.things[found[0]].name)
    {
        found.truncate(n);
        return Ok(found);
    }
    if step.is("all") || ordered || listed || count(&f) == Some(found.len()) {
        return Ok(found);
    }
    let kind = |i: usize| world.things[i].kind;
    // "Môn X" alone means its next lesson, not its deadlines.
    if step.kind.is_none() && items.is_none() {
        for k in [Kind::Lesson, Kind::Exam] {
            if step.get("course").is_some() && found.iter().any(|&i| kind(i) == k) {
                found.retain(|&i| kind(i) == k);
                break;
            }
        }
    }
    let first = &world.things[found[0]];
    let same = found.iter().all(|&i| {
        let x = &world.things[i];
        x.kind == first.kind && x.course == first.course
    });
    let next = matches!(first.kind, Kind::Lesson | Kind::Exam);
    if found.len() == 1 || next && same && step.get("course").is_some() {
        // "Hai buổi vi sinh": the next two.
        found.truncate(
            count(&f)
                .filter(|_| step.get("n").is_some())
                .unwrap_or(1)
                .max(1),
        );
        return Ok(found);
    }
    Err("target")
}

// "Tối mai ... 9h" is nine in the evening.
pub(super) fn clock(text: &str, around: Option<&str>) -> Option<NaiveTime> {
    let said_time = said(text);
    let t = read::clocks(&said_time.clock).last()?.1;
    if period(text).is_some() {
        return Some(t);
    }
    Some(match around.and_then(period) {
        Some("chiều" | "tối") if t < NaiveTime::from_hms_opt(12, 0, 0)? => {
            t + Duration::hours(12)
        }
        Some("sáng") if t >= NaiveTime::from_hms_opt(13, 0, 0)? => t - Duration::hours(12),
        _ => t,
    })
}

// A room of this student's own calendar, a code, or the words as they are.
pub(super) fn place(text: &str, world: &World) -> String {
    let mut spoken = re!(r"\bso (\d)")
        .replace_all(&flat(&said(text).raw.join(" ")), "$1")
        .into_owned();
    for (i, n) in ["mot", "hai", "ba", "bon", "nam"].iter().enumerate() {
        spoken = spoken.replace(&format!(" so {n}"), &format!(" {}", i + 1))
    }
    // "B4 bốn một không", with rooms like B4-302.
    let digits = [
        "khong", "mot", "hai", "ba", "bon", "nam", "sau", "bay", "tam", "chin",
    ];
    let read: Vec<_> = (spoken.split(' '))
        .map(|w| {
            digits
                .iter()
                .position(|d| *d == w)
                .map_or(w.to_owned(), |i| i.to_string())
        })
        .collect();
    if let Some(m) = re!(r"^(?:(?:qua|sang|phong|lab) )*([a-z]\d{0,2}) (\d) (\d) (\d)$")
        .captures(&read.join(" "))
    {
        let mark = (world.things.iter()).find_map(|x| {
            flat(&x.room)
                .strip_prefix(&m[1])?
                .chars()
                .next()
                .filter(|c| !c.is_alphanumeric())
        });
        return format!(
            "{}{}{}{}{}",
            m[1].to_uppercase(),
            mark.map(String::from).unwrap_or_default(),
            &m[2],
            &m[3],
            &m[4]
        );
    }
    let own = (world.things.iter().map(|x| x.room.as_str()))
        .filter(|r| {
            !r.is_empty()
                && re!(r"\W+")
                    .replace_all(&format!(" {spoken} "), " ")
                    .contains(&*re!(r"\W+").replace_all(&format!(" {} ", flat(r)), " "))
        })
        .max_by_key(|r| r.len());
    if let Some(own) = own {
        return own.to_owned();
    }
    let text =
        &*re!(r"(?i)(?:\s+(?:học|hoc|nha|nhé|nhe|đi|giùm|giúp|luôn))+$").replace(text.trim(), "");
    let plain = flat(text);
    if let Some(m) = re!(r"^(?:qua |sang )?(?:xuong|phong) ([a-z]\d{1,4})$").captures(&plain) {
        return m[1].to_uppercase();
    }
    // "Lab V2" is said in full where the other rooms are "Lab M1", "Lab 3".
    let short = re!(r"^(?:(?:qua|sang|o|tai|ve|thanh|phong)\s+)+").replace(&plain, "");
    let head = short.split(' ').next().unwrap_or_default();
    if short.split(' ').count() == 2
        && head.len() > 2
        && (world.things.iter()).any(|x| flat(&x.room).starts_with(&format!("{head} ")))
    {
        let words: Vec<_> = text.split_whitespace().collect();
        return words[words.len() - 2..].join(" ");
    }
    if let Some(m) = re!(r"\b[a-z]{1,3}\d*(?:[.-]\d+)+\b").find(&plain) {
        return m.as_str().to_uppercase();
    }
    let f = said(text).f;
    if let Some(r) = read::rooms(&f).last() {
        return read::room(&r.1);
    }
    re!(r"\b[a-z]{1,2} ?\d{1,4}[a-z]?\b").find(&f).map_or_else(
        || text.to_owned(),
        |m| m.as_str().replace(' ', "").to_uppercase(),
    )
}

const NEXT_DAY: &str = r"\b(?:hom|ngay) (?:sau|ke tiep|ke|tiep theo)\b";
const SAME_DAY: &str = r"\b(?:(?:hom|ngay|bua|buoi|sang|trua|chieu|toi|dem|vo|luc) (?:do|ay)|cung (?:ngay|hom|bua)(?: do)?)\b";

// "Thứ tư ngay sau đó", "thứ bảy trước đó", "chủ nhật đó", counted from a day.
fn nearby(f: &str, from: NaiveDate) -> Option<NaiveDate> {
    let m = re!(r"^(?:(?:sang|trua|chieu|toi|qua|vao) )*(thu \w+|t[2-7]|cn|chu nhat) (?:(ngay |lien )?(sau|truoc) )?(?:do|ay)$").captures(f)?;
    let day = read::days(&m[1], from).first()?.1[0].weekday();
    let back = m.get(3).is_some_and(|x| x.as_str() == "truoc");
    let least = i64::from(m.get(3).is_some());
    (least..8)
        .map(|n| from + Duration::days(if back { -n } else { n }))
        .find(|d| d.weekday() == day)
}

fn moved(
    step: &Step,
    x: &Thing,
    world: &World,
) -> Result<serde_json::Map<String, Value>, &'static str> {
    let mut change = serde_json::Map::new();
    let has_shift = step.get("shift").is_some();
    let today = world.now.date();
    let mut date = None;
    let mut time = None;
    if let Some(text) = step
        .get("day")
        .filter(|s| !re!(SAME_DAY).is_match(&said(s).f))
    {
        let f = dated(&said(text).f);
        let days = read::days(&f, today);
        let week = |d: NaiveDate| d - Duration::days(i64::from(d.weekday().num_days_from_monday()));
        date = if let Some(d) = nearby(&f, x.date) {
            Some(d)
        } else if let Some((_, d)) = days.last() {
            let a = d[0];
            let whole = d.len() >= 5 || re!(r"^(?:qua |vao )?tuan").is_match(&f);
            Some(if whole {
                // From next week "to the next week" is one more.
                let to = if week(a) == week(x.date) {
                    a + Duration::days(7)
                } else {
                    a
                };
                week(to) + Duration::days(i64::from(x.date.weekday().num_days_from_monday()))
            } else if weekday(&f)
                && !re!(r"\d/|ngay|tuan").is_match(&f)
                && week(x.date) > week(today)
            {
                week(x.date) + Duration::days(i64::from(a.weekday().num_days_from_monday()))
            } else {
                a
            })
        } else if re!(NEXT_DAY).is_match(&f) {
            Some(x.date + Duration::days(1))
        } else {
            span(text, None, world).and_then(|s| s.first())
        };
        if date.is_none() {
            return Err("day");
        }
    }
    if let Some(text) = step.get("time") {
        let evening = (step.get("part").or(step.get("when"))).filter(|p| period(p) == Some("tối"));
        time = clock(text, step.get("day").or(evening));
        let own = x.start.is_some_and(|t| t.hour() >= 17) && x.kind == Kind::Task;
        if own
            && step.get("day").and_then(period).is_none()
            && period(text).is_none()
            && let Some(t) = time.filter(|t| (6..=10).contains(&t.hour()))
        {
            time = Some(t + Duration::hours(12))
        }
        if time.is_none() {
            return Err("time");
        }
    }
    if let Some(text) = step.get("shift")
        && amount(text).is_none()
        && re!(NEXT_DAY).is_match(&said(text).f)
    {
        date = Some(x.date + Duration::days(1))
    } else if let Some(text) = step.get("shift") {
        let f = said(text).f;
        // A relative move needs an amount. A date alone cannot fill a missing interval.
        let Some(mut minutes) = amount(text) else {
            return Err("time");
        };
        if re!(r"\b(?:som|truoc|len)\b").is_match(&f)
            && !re!(r"\b(?:lui|tre|muon|xuong)\b").is_match(&f)
        {
            minutes = -minutes
        }
        if minutes % 1440 == 0 {
            date = Some(
                x.date
                    .checked_add_signed(Duration::try_minutes(minutes).ok_or("day")?)
                    .ok_or("day")?,
            )
        } else {
            let at = x
                .date
                .and_time(x.start.ok_or("time")?)
                .checked_add_signed(Duration::try_minutes(minutes).ok_or("time")?)
                .ok_or("day")?;
            time = Some(at.time());
            if at.date() != x.date {
                date = Some(at.date())
            }
        }
    }
    if let Some(d) = date.filter(|d| *d != x.date) {
        change.insert("date".into(), json!(d.to_string()));
    }
    // An hour for something overdue is an hour of today.
    if time.is_some()
        && date.is_none()
        && x.date < today
        && !has_shift
        && matches!(x.kind, Kind::Task | Kind::Deadline)
    {
        change.insert("date".into(), json!(today.to_string()));
    }
    if let Some(t) = time.filter(|t| Some(*t) != x.start) {
        change.insert("time".into(), json!(t.format("%H:%M").to_string()));
    }
    if let Some(text) = step.get("room") {
        let room = place(text, world);
        if !room.eq_ignore_ascii_case(&x.room) {
            change.insert("room".into(), json!(room));
        }
    }
    let asked = ["day", "time", "shift", "room"]
        .iter()
        .any(|k| step.get(k).is_some());
    if !asked {
        return Err("day");
    }
    Ok(change)
}

// Use sentence case for display without changing abbreviations inside a title.
fn display_title(title: &str, world: &World) -> String {
    // "Ôn xstk": the initials of a course.
    let initials: Vec<String> = (world.things.iter().map(|x| &x.course).chain(world.courses))
        .map(|c| {
            said(c)
                .words
                .iter()
                .filter_map(|w| w.chars().next())
                .collect()
        })
        .collect();
    let own = |w: &str| {
        let short = w.len() > 2 && initials.iter().any(|i| i == w);
        let caps = w.to_uppercase();
        short
            || w.len() > 1
                && caps != w
                && (world.things.iter()).any(|x| x.name.split(' ').any(|n| n == caps))
    };
    let title: Vec<_> = title
        .split_whitespace()
        .map(|w| {
            if own(w) {
                w.to_uppercase()
            } else {
                w.to_owned()
            }
        })
        .collect();
    let title = title.join(" ");
    let mut title = title.trim();
    while let Some((rest, last)) = title.rsplit_once(' ')
        && matches!(flat(last).as_str(), "luc" | "vao" | "dung" | "cung")
    {
        title = rest.trim_end()
    }
    let mut chars = title.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    first.to_uppercase().chain(chars).collect()
}

// Preserve indices used by references. Each prefix is projected from the original
// snapshot so that relative moves compose once and the caller's calendar stays intact.
fn projected(things: &[Thing], effects: &[Value]) -> Vec<Thing> {
    let mut staged = things.to_vec();
    for effect in effects {
        let Some(id) = effect["id"].as_str() else {
            continue;
        };
        let Some(x) = staged.iter_mut().find(|x| x.id == id) else {
            continue;
        };
        if let Some(date) = effect["date"].as_str().and_then(|v| v.parse().ok()) {
            x.date = date;
        }
        if let Some(time) = effect["time"]
            .as_str()
            .and_then(|v| v.parse::<NaiveTime>().ok())
        {
            if let (Some(start), Some(end)) = (x.start, x.end) {
                x.end = Some(time + (end - start));
            }
            x.start = Some(time);
        }
        if let Some(done) = effect["done"].as_bool() {
            x.done = done;
        }
        if let Some(room) = effect["room"].as_str() {
            x.room = room.to_owned();
        }
    }
    staged
}

// The days and hours of what the previous step was about, as they are after it.
fn anchors(
    last: &Last,
    world: &World,
    effects: &[Value],
) -> Vec<(NaiveDate, Option<NaiveTime>, Option<NaiveTime>)> {
    let mut found: Vec<_> = match last {
        Last::Things(v) => (v.iter())
            .map(|&i| &world.things[i])
            .map(|x| (x.date, x.start, x.end))
            .collect(),
        Last::New(v) => (v.iter())
            .filter_map(|&i| {
                let new = &effects[i]["new"];
                let start = new["time"].as_str().and_then(|t| t.parse().ok());
                Some((new["date"].as_str()?.parse().ok()?, start, None))
            })
            .collect(),
        Last::Window(_) => vec![],
    };
    found.sort_unstable();
    found.dedup();
    found
}

// "Cùng giờ", "trước buổi đó nửa tiếng", "sau khi thi xong 15 phút", "trước giờ học kho một tiếng":
// an hour told by another thing. None if the words are an hour of their own.
fn beside(
    text: &str,
    day: Option<NaiveDate>,
    last: &Last,
    world: &World,
    effects: &[Value],
) -> Option<Option<(NaiveDate, NaiveTime)>> {
    let f = said(text).f;
    let same = re!(r"\b(?:cung gio|(?:gio|luc) (?:do|ay|cu)|gio cu|gio moi|khung gio|dung gio|(?:cho|khung|slot) (?:do|ay))\b").is_match(&f);
    let done = re!(r"\b(?:xong|tan)\b").is_match(&f);
    let far = amount(text).or(done.then_some(0));
    let before = re!(r"\btruoc\b").is_match(&f);
    let after = re!(r"\b(?:sau|cong|them|tre|xong)\b").is_match(&f);
    let clock = re!(r"\d ?(?:h|gio)\b|\d:\d|^(?:luc |vao |tam )?sau gio\b").is_match(&f);
    if clock || !same && !(far.is_some() && (before || after)) {
        return None;
    }
    let name: Vec<_> = (f.split(' '))
        .filter(|w| {
            !number(w)
                && count(w).is_none()
                && !re!(r"^(?:truoc|sau|khi|gio|luc|cung|khung|cu|voi|vu|cai|viec|cho|slot|ay|hoc|thi|xong|vao|vo|do|nua|ruoi|tieng|phut|dung|buoi|lop|bat|dau|tan|tan lop)$").is_match(w)
        })
        .collect();
    let named = if name.is_empty() {
        vec![]
    } else {
        courses(&name.join(" "), world)
    };
    let near = anchors(last, world, effects);
    let date = day.or(near.first().map(|x| x.0));
    let works = if name.is_empty() || !named.is_empty() {
        vec![]
    } else {
        titled(&name.join(" "), false, world)
    };
    let one = if let [(id, _)] = works[..] {
        let Some(x) = world.things.iter().find(|x| x.id == id) else {
            return Some(None);
        };
        (x.date, x.start, x.end)
    } else if named.is_empty() {
        let [one] = near[..] else {
            return Some(None);
        };
        one
    } else {
        let exam = mentions_exam(&f);
        let mut things = world.things.iter().filter(|x| {
            matches!(x.kind, Kind::Lesson | Kind::Exam)
                && (x.kind == Kind::Exam) == exam
                && named.contains(&x.course.as_str())
                && date.map_or(x.date >= world.now.date(), |d| d == x.date)
        });
        let Some(x) = things.next() else {
            return Some(None);
        };
        (x.date, x.start, x.end)
    };
    let (Some(start), minutes) = (one.1, far.unwrap_or(0)) else {
        return Some(None);
    };
    let ends = re!(r"\b(?:sau|xong)\b").is_match(&f);
    let at = if same && far.is_none() {
        start
    } else if before {
        start - Duration::minutes(minutes)
    } else {
        one.2.filter(|_| ends).unwrap_or(start) + Duration::minutes(minutes)
    };
    Some(Some((day.unwrap_or(one.0), at)))
}

// What the plan does to this calendar: one effect for each thing. An "ask" ends it.
pub(crate) fn run(steps: &[Step], world: &World) -> Vec<Value> {
    let mut effects: Vec<Value> = vec![];
    let mut last = Last::Things(vec![]);
    let today = world.now.date();
    // Days, part of the day and course that the step before was about.
    let mut before: (Option<String>, Option<String>, Option<String>) = Default::default();
    let mut previous: Option<Step> = None;
    for (at, step) in steps.iter().enumerate() {
        let staged;
        let world = if effects.iter().any(|e| e.get("id").is_some()) {
            staged = projected(world.things, &effects);
            &World {
                things: &staged,
                ..*world
            }
        } else {
            world
        };
        let mut step = step.clone();
        let near = anchors(&last, world, &effects);
        let has = |step: &Step, keys: &[&str]| keys.iter().any(|k| step.get(k).is_some());
        let detail = ["day", "time", "shift", "room"];
        // "Bài A dời hai ngày, bài B cũng vậy": the same change again.
        if step.op == "set"
            && !has(&step, &detail)
            && let Some(p) = previous.as_ref().filter(|p| p.op == "set")
            && has(&step, &["course", "item", "label"])
        {
            let same = p.said.iter().filter(|(k, _)| detail.contains(&k.as_str()));
            step.said.extend(same.cloned())
        }
        // "Mấy buổi nhiếp ảnh với bài thi cho vô S4 hết": the change is said once, at the end.
        if step.op == "set"
            && !has(&step, &detail)
            && let Some(p) = steps
                .get(at + 1)
                .filter(|p| p.op == "set" && has(p, &detail) && !p.is("it"))
        {
            step.said.extend(
                p.said
                    .iter()
                    .filter(|(k, _)| detail.contains(&k.as_str()))
                    .cloned(),
            )
        }
        // "Đổi hết qua A.210, tính cả thi": the same for another kind of that course.
        if step.op == "set"
            && step.is("it")
            && !has(&step, &detail)
            && let Some(p) = previous
                .as_ref()
                .filter(|p| p.op == "set" && p.kind != step.kind)
        {
            step.flags.retain(|f| f != "it");
            step.said
                .extend(p.said.iter().filter(|(k, _)| k != "n").cloned())
        }
        // "Huỷ đi, tạo lại y vậy vô thứ bảy": a new one like it.
        if step.op == "add"
            && step.get("title").is_none()
            && let Last::Things(v) = &last
            && let [i] = v[..]
            && has(&step, &["day", "time"])
        {
            let x = &world.things[i];
            step.said.push(("title".into(), x.name.clone()));
            if step.get("time").is_none()
                && let Some(t) = x.start
            {
                step.said
                    .push(("time".into(), t.format("%H:%M").to_string()))
            }
        }
        // "Nghỉ thứ sáu này, buổi còn lại dời lúc 12h30": the others of the same.
        if matches!(step.op.as_str(), "set" | "off" | "delete" | "remind")
            && step.get("n").is_some_and(|n| {
                re!(r"\bcon lai\b").is_match(&said(n).f) && count(&said(n).f).is_none()
            })
            && !has(&step, &["course", "item"])
            && let Some(p) = previous.as_ref().filter(|p| has(p, &["course", "item"]))
        {
            step.said.retain(|(k, _)| k != "n");
            step.said.extend(
                p.said
                    .iter()
                    .filter(|(k, _)| matches!(k.as_str(), "course" | "item" | "sort"))
                    .cloned(),
            );
            step.flags = vec!["all".into()];
            if let Last::Things(v) = &last {
                step.said.extend(
                    v.iter()
                        .map(|&i| ("xid".to_owned(), world.things[i].id.to_string())),
                )
            }
        }
        // "Dời sang tối thứ bảy, buổi sau 8 giờ": still the evening.
        if step.op == "set"
            && step.is("it")
            && let Some(around) = previous
                .as_ref()
                .and_then(|p| p.get("day"))
                .and_then(period)
        {
            for (k, v) in &mut step.said {
                if k == "time" && period(v).is_none() {
                    *v = format!("{v} {around}")
                }
            }
        }
        // "Họp chiều nay đẩy trễ 45 phút": the day tells which one, the amount how far.
        if step.op == "set" && has(&step, &["shift"]) && !has(&step, &["when"]) {
            for (k, _) in &mut step.said {
                if k == "day" {
                    *k = "when".into()
                }
            }
        }
        // "Tìm tối nào trống rồi xếp ba buổi": the sessions go in the time just asked for.
        if step.op == "plan"
            && let Some(p) = previous.as_ref().filter(|p| p.op == "free")
        {
            for key in ["when", "part", "length"] {
                if step.get(key).is_none()
                    && let Some(v) = p.get(key)
                {
                    step.said.push((key.into(), v.to_owned()))
                }
            }
            effects.pop();
        }
        // Resolve relative dates against the previous preview. A selection
        // spanning several dates cannot supply a single day.
        let mut unclear = false;
        let op = step.op.clone();
        for (key, text) in &mut step.said {
            if !matches!(key.as_str(), "day" | "when") {
                continue;
            }
            let f = said(text).f;
            // "Chủ nhật đó", "thứ tư ngay sau đó", "thứ bảy trước đó": counted from the thing before.
            if let Some((d, _, _)) = near.first()
                && let Some(day) = nearby(&f, *d)
            {
                *text = format!(
                    "{} {}",
                    day.format("%d/%m/%Y"),
                    period(text).unwrap_or_default()
                )
                .trim()
                .to_owned();
                continue;
            }
            if key == "when"
                && re!(r"^(?:cung |trong |ca )*tuan (?:do|ay)$").is_match(&f)
                && let Some((d, _, _)) = near.first()
            {
                let monday = *d - Duration::days(i64::from(d.weekday().num_days_from_monday()));
                *text = format!(
                    "{} đến {}",
                    monday.format("%d/%m/%Y"),
                    (monday + Duration::days(6)).format("%d/%m/%Y")
                );
                continue;
            }
            // "Ngày 27 với 28, trong hai ngày đó" has its days.
            if !read::days(&dated(&f), today).is_empty()
                && !re!(r"\bsau do\b|\btuan (?:do|ay)\b").is_match(&f)
            {
                continue;
            }
            // "Thứ bảy tuần đó".
            if re!(r"\btuan (?:do|ay)\b").is_match(&f)
                && let Some((d, _, _)) = near.first()
                && let Some((_, w)) =
                    read::days(re!(r" ?\btuan (?:do|ay)\b").replace(&f, "").trim(), today).first()
            {
                let monday = *d - Duration::days(i64::from(d.weekday().num_days_from_monday()));
                let day = monday + Duration::days(i64::from(w[0].weekday().num_days_from_monday()));
                *text = format!(
                    "{} {}",
                    day.format("%d/%m/%Y"),
                    period(text).unwrap_or_default()
                )
                .trim()
                .to_owned();
                continue;
            }
            // "Tìm hai buổi trước bữa đó": until the day before.
            if key == "when"
                && op == "plan"
                && re!(r"^(?:tu (?:gio|nay|mai) )?(?:toi |den )?truoc (?:do|(?:bua|hom|ngay|buoi|luc) (?:do|ay|thi))$").is_match(&f)
                && let Some((d, _, _)) = near.first()
            {
                *text = d.format("trước %d/%m/%Y").to_string();
                continue;
            }
            let later = if (key == "day" || matches!(op.as_str(), "plan" | "free"))
                && re!(r"^(?:buoi )?(?:(?:sang|trua|chieu|toi|dem) )?(?:hom|ngay|bua) truoc(?: (?:do|ay|ngay do|ngay moi))?$").is_match(&f)
            {
                Some(-1440)
            } else if key == "day" && re!(r"^truoc (?:do|bua do|hom do|ngay do) |\btruoc (?:do|bua do|hom do|ngay do)$").is_match(&f)
                && amount(text).is_some()
            {
                amount(text).map(|m| -m)
            } else if re!(r"^(?:ngay |hom |bua )?(?:hom |bua )sau$|\bngay sau do\b").is_match(&f) {
                Some(1440)
            } else if re!(r"^sau (?:bua|hom|ngay|buoi) (?:do|ay)\b").is_match(&f) {
                amount(text).or(Some(1440))
            } else if re!(r"\b(?:sau do|sau nua|ke do)\b").is_match(&f) {
                amount(text)
            } else if re!(SAME_DAY).is_match(&f) || f == "do" || f == "ay" {
                Some(0)
            } else {
                None
            };
            let Some(later) = later else { continue };
            let days: std::collections::BTreeSet<_> = near.iter().map(|x| x.0).collect();
            match days.first() {
                Some(d) if days.len() == 1 => {
                    let d = *d + Duration::minutes(later);
                    let part = period(text).unwrap_or_default();
                    *text = format!("{} {part}", d.format("%d/%m/%Y")).trim().to_owned()
                }
                // A change on "the same day" keeps the date of the thing itself.
                _ if step.op == "set" && key == "day" => {}
                _ => unclear = true,
            }
        }
        if unclear {
            return vec![json!({"ask":"day"})];
        }
        // Without words of its own for a thing, a change is about the one before.
        let selects = [
            "course", "item", "label", "when", "part", "n", "longer", "xcourse", "xitem", "xlabel",
            "xwhen", "xpart",
        ];
        if matches!(step.op.as_str(), "set" | "remind")
            && step.flags.is_empty()
            && !has(&step, &selects)
            && match &last {
                Last::Things(v) => {
                    !v.is_empty()
                        && step
                            .kind
                            .is_none_or(|k| v.iter().all(|&i| world.things[i].kind == k))
                }
                Last::New(_) => step.op == "remind" && step.kind.is_none_or(|k| k == Kind::Task),
                Last::Window(_) => false,
            }
        {
            step.flags.push("it".into())
        }
        // "Hôm đó có gì? Lớp cuối cùng cho nghỉ": the last of those.
        if let (Last::Things(v), Some(n)) = (&last, step.get("n"))
            && v.len() > 1
            && step.flags.is_empty()
            && ordinal(&said(n).f)
            && !has(&step, &["course", "item", "label", "when", "part"])
            && step
                .kind
                .is_none_or(|k| v.iter().all(|&i| world.things[i].kind == k))
        {
            step.flags.push("it".into())
        }
        let named_one = ["course", "item"].iter().any(|k| step.get(k).is_some());
        if step.kind == Some(Kind::Exam)
            && !named_one
            && !step.is("all")
            && !step.is("it")
            && step.get("label").is_none()
            && !(step.get("when").is_some() && matches!(step.op.as_str(), "show" | "count"))
            && let Some(c) = &before.2
        {
            step.said.push(("course".into(), c.clone()))
        }
        for (k, v) in &mut step.said {
            // "Sáng thứ 3 | bữa 16": a day is no part of one.
            if k == "part"
                && period(v).is_none()
                && read::clocks(&said(v).clock).is_empty()
                && span(v, None, world).is_some()
            {
                *k = "when".into()
            }
        }
        // "Lab mạng", "trừ mấy buổi thực hành": the room tells which classes those are.
        if step.kind == Some(Kind::Lesson) {
            let mut said = vec![];
            for (k, v) in &step.said {
                let place = matches!(
                    k.as_str(),
                    "course" | "item" | "label" | "xcourse" | "xitem" | "xlabel"
                );
                let x = if k.starts_with('x') { "x" } else { "" };
                let lab = practice(v).filter(|(lab, rest)| {
                    place
                        && (rest.is_empty() || !courses(rest, world).is_empty())
                        && !courses(v, world).iter().any(|c| practice(c).is_some())
                        && world.things.iter().any(|t| {
                            t.kind == Kind::Lesson
                                && practised(t) == *lab
                                && (rest.is_empty()
                                    || courses(rest, world).contains(&t.course.as_str()))
                        })
                });
                if let Some((lab, rest)) = lab {
                    said.push((
                        format!("{x}sort"),
                        if lab { "lab" } else { "class" }.to_owned(),
                    ));
                    if !rest.is_empty() {
                        said.push((format!("{x}course"), rest))
                    }
                } else {
                    said.push((k.clone(), v.clone()))
                }
            }
            step.said = said
        }
        // What is no course may be a work, and the other way round.
        let clash = step.is("clash");
        for (k, v) in &mut step.said {
            let works = || !titled(v, true, world).is_empty();
            // "Dời hạn kiểm tra sử", "đẩy buổi bảo vệ": an exam called something else.
            let sits = |v: &str| {
                world
                    .things
                    .iter()
                    .any(|x| x.kind == Kind::Exam && labelled(v, x))
            };
            let tests = || {
                (world.things.iter()).any(|x| {
                    matches!(x.kind, Kind::Deadline | Kind::Task) && mentions_exam(&said(&x.name).f)
                })
            };
            if k == "item"
                && !tests()
                && re!(r"^(?:bai )?(?:kt|kiem tra|thi)\b").is_match(&said(v).f)
                && sits(v)
            {
                *k = "label".into();
                step.kind = Some(Kind::Exam);
                continue;
            }
            if k == "item"
                && step.kind != Some(Kind::Exam)
                && !tests()
                && mentions_exam(&said(v).f)
                && !courses(v, world).is_empty()
            {
                *k = "course".into();
                step.kind = Some(Kind::Exam);
                continue;
            }
            if k == "course"
                && step.kind == Some(Kind::Lesson)
                && courses(v, world).is_empty()
                && sits(v)
            {
                *k = "label".into();
                step.kind = Some(Kind::Exam);
                continue;
            }
            if k == "course" && courses(v, world).is_empty() && works() {
                *k = "item".into()
            } else if k == "item" && !works() && !courses(v, world).is_empty() {
                *k = "course".into()
            }
            // "Kiểm tra cấu tạo": the exam of that course.
            if k == "label" && !clash && !sits(v) && !courses(v, world).is_empty() {
                *k = "course".into();
                step.kind = Some(Kind::Exam);
                continue;
            }
            // "Kiểm tra viết tin": the name of an exam.
            let exam = || (world.things.iter()).any(|x| x.kind == Kind::Exam && labelled(v, x));
            let own = step.kind == Some(Kind::Exam);
            if (k == "item" && own || k == "course" && courses(v, world).is_empty())
                && (own || !works())
                && exam()
                || k == "item" && !own && !works() && courses(v, world).is_empty() && exam()
            {
                *k = "label".into();
                if step.kind == Some(Kind::Lesson) {
                    step.kind = Some(Kind::Exam)
                }
            } else if k == "item"
                && re!(r"\bmon\b").is_match(&said(v).f)
                && !courses(v, world).is_empty()
            {
                *k = "course".into()
            }
        }
        // "Dời hết qua chủ nhật, riêng sinh thái đổi cả phòng": one of those just changed.
        if let Last::Things(v) = &last
            && v.len() > 1
            && step.flags.is_empty()
            && step.op == "set"
            && !has(&step, &["when", "part", "n", "item", "label"])
            && let Some(names) = named(&step, world)
            && v.iter()
                .any(|&i| names.contains(&world.things[i].course.as_str()))
            && step
                .kind
                .is_none_or(|k| v.iter().all(|&i| world.things[i].kind == k))
        {
            step.flags.push("it".into())
        }
        // "Chiều thì khỏi trực": a part of the day that was just spoken of.
        for (k, v) in &mut step.said {
            if k == "when" && re!(r"^(?:buoi )?(?:sang|trua|chieu|toi|khuya)$").is_match(&said(v).f)
            {
                *k = "part".into()
            }
        }
        // "Bằng giờ mới của nó" is the hour of the thing before, "giờ cũ" its own.
        if step.op == "set"
            && let Some(text) = step.get("time").map(str::to_owned)
        {
            if re!(r"^(?:giu |van |y )*(?:gio|luc) (?:nhu )?cu$").is_match(&said(&text).f)
                && has(&step, &["day", "room"])
            {
                step.said.retain(|(k, _)| k != "time")
            } else if let Some(Some((_, t))) = beside(&text, None, &last, world, &effects) {
                for (k, v) in &mut step.said {
                    if k == "time" {
                        *v = t.format("%H:%M").to_string()
                    }
                }
            }
        }
        // "Quiz mạng tối thứ sáu" may be in the exams.
        if step.kind == Some(Kind::Deadline)
            && step.get("item").is_some()
            && matches!(step.op.as_str(), "set" | "remind")
            && has(&step, &["course", "when"])
            && select(&step, &last, world, &effects).is_err()
        {
            let mut there = step.clone();
            there.kind = Some(Kind::Exam);
            for (k, _) in &mut there.said {
                if k == "item" {
                    *k = "label".into()
                }
            }
            if select(&there, &last, world, &effects).is_ok() {
                step = there
            }
        }
        // "Nghỉ gym", "buổi gym dời qua mai": own things are spoken of like classes.
        if step.kind == Some(Kind::Lesson)
            && !step.is("clash")
            && !has(&step, &["course", "label"])
            && step.each("item").count() > 0
            && step
                .each("item")
                .all(|v| !titled(v, true, world).is_empty())
        {
            step.kind = Some(Kind::Task);
            if step.op == "off" {
                step.op = "delete".into()
            }
        }
        // "Cuối tuần này cho nghỉ lớp với xóa ca làm": the same days for both.
        if let Some(p) = previous.as_ref().filter(|p| p.is("all") && p.op != "show")
            && step.flags == ["all"]
            && !has(&step, &["when", "day", "n", "part", "xwhen"])
            && let Some(day) = p.get("when")
        {
            let mut there = step.clone();
            there.said.push(("when".into(), day.to_owned()));
            let mut those = step.clone();
            those.flags.push("it".into());
            // "Dời hết qua chủ nhật, riêng lớp thì cho nghỉ": the classes among those.
            if p.kind.is_none()
                && step.kind.is_some()
                && select(&those, &last, world, &effects).is_ok()
            {
                step = those
            } else if select(&there, &last, world, &effects).is_ok_and(|v| !v.is_empty()) {
                step = there
            }
        }
        // "Lịch thi sau hôm thi | Mạch": the course belongs to the days, not to what is asked.
        if matches!(step.op.as_str(), "show" | "count")
            && step.each("course").count() == 1
            && step
                .get("when")
                .is_some_and(|s| re!(r"^(?:sau|truoc)\b.*\bthi\b").is_match(&said(s).f))
            && (step.kind == Some(Kind::Exam)
                || select(&step, &last, world, &effects).is_ok_and(|v| v.is_empty()))
        {
            let course = step.get("course").unwrap_or_default().to_owned();
            step.said.retain(|(k, _)| k != "course");
            for (k, v) in &mut step.said {
                if k == "when" {
                    *v = format!("{v} {course}")
                }
            }
        }
        // "Thứ sáu nghỉ xác suất, còn cơ thì qua B12": the same day, if there is one then.
        if step.get("course").is_some()
            && step.flags.is_empty()
            && !has(&step, &["when", "part", "n", "day"])
            && let Some(p) = &previous
            && step.kind == Some(Kind::Lesson)
            && p.kind == step.kind
            && let Some(day) = p.get("when")
        {
            let mut there = step.clone();
            there.said.push(("when".into(), day.to_owned()));
            if select(&there, &last, world, &effects).is_ok() {
                step = there
            }
        }
        // "Buổi lạnh nay nghỉ, tuần sau học lúc 10h": still the same course.
        let again = match step.kind {
            Some(Kind::Lesson | Kind::Exam) => before.2.clone().map(|c| ("course", c)),
            Some(_) => (previous.as_ref())
                .and_then(|p| p.get("item"))
                .map(|v| ("item", v.to_owned())),
            None => None,
        };
        if !matches!(step.op.as_str(), "add" | "plan" | "free" | "show" | "count")
            && !step.is("all")
            && !step.is("it")
            && !has(&step, &["course", "item"])
            && let Some((key, c)) = again
        {
            let mut there = step.clone();
            there.said.push((key.into(), c));
            let past = near.last().map(|x| x.0 + Duration::days(1));
            // "Buổi kế tiếp" after one of a course is the next of that course.
            let follows = step.kind == Some(Kind::Lesson)
                && step.get("n").is_some_and(|n| ordinal(&said(n).f))
                && !has(&step, &["when", "part", "day"]);
            if let (true, Some(d)) = (follows, past) {
                there
                    .said
                    .push(("when".into(), d.format("từ %d/%m/%Y").to_string()))
            }
            if (follows || select(&step, &last, world, &effects).is_err())
                && select(&there, &last, world, &effects).is_ok()
            {
                step = there
            }
        }
        // "Sáng thứ bảy học ở B202, còn chiều khỏi trực": the same day.
        let days: std::collections::BTreeSet<_> = near.iter().map(|x| x.0).collect();
        if let (Some(d), 1) = (days.first(), days.len())
            && step.get("part").is_some()
            && !step.is("it")
            && !has(&step, &["when", "day", "n"])
            && !matches!(step.op.as_str(), "add" | "plan" | "free")
        {
            let mut there = step.clone();
            there
                .said
                .push(("when".into(), d.format("%d/%m/%Y").to_string()));
            if select(&step, &last, world, &effects).is_err()
                && select(&there, &last, world, &effects).is_ok()
            {
                step = there
            }
        }
        // "Mai lớp nghỉ, dời ca làm lên 1h", "tuần sau nghỉ hết, bài thi thì nhắc": what is
        // unclear by itself may be clear among the days or the course just spoken of.
        if let Some(p) = &previous
            && !matches!(step.op.as_str(), "add" | "plan" | "free" | "show" | "count")
            && !step.is("it")
            && !step.is("all")
            && select(&step, &last, world, &effects) == Err("target")
        {
            let day = (days.first().filter(|_| days.len() == 1))
                .map(|d| ("when", d.format("%d/%m/%Y").to_string()));
            let when = p.get("when").map(|v| ("when", v.to_owned()));
            let same = match &last {
                Last::Things(v) => v
                    .first()
                    .map(|&i| world.things[i].course.clone())
                    .filter(|c| !c.is_empty() && v.iter().all(|&i| world.things[i].course == *c)),
                _ => None,
            };
            let course = before.2.clone().or(same).map(|c| ("course", c));
            let bare = step.get("when").is_some_and(|v| weekday(&said(v).f));
            // "Họp nhóm thứ năm dời lên 5h, họp phóng sự thứ bảy cũng 5h": the Saturday after.
            if let (Some(v), Some(d)) = (step.get("when"), days.first())
                && let Some(d) = nearby(&format!("{} do", said(v).f), *d)
            {
                let mut there = step.clone();
                for (k, v) in &mut there.said {
                    if k == "when" {
                        *v = d.format("%d/%m/%Y").to_string()
                    }
                }
                if select(&there, &last, world, &effects).is_ok() {
                    step = there
                }
            }
            for (key, value) in [when, day, course].into_iter().flatten() {
                if step.get(key).is_some() && !(bare && value.contains("uần")) {
                    continue;
                }
                let mut there = step.clone();
                there.said.push((key.into(), value));
                if select(&there, &last, world, &effects).is_ok() {
                    step = there;
                    break;
                }
            }
        }
        // "Tuần sau ca thứ năm dời, ca thứ bảy xoá": Saturday of that week.
        if let Some(week) = previous.as_ref().and_then(|p| p.get("when"))
            && let Some(week) =
                re!(r"(?i)\b(?:tuần|tuan) (?:sau nữa|sau nua|sau|tới|toi|này|nay)\b").find(week)
            && step
                .get("when")
                .is_some_and(|v| re!(r"^(?:thu \w+|t[2-7]|cn|chu nhat)$").is_match(&said(v).f))
            && !matches!(step.op.as_str(), "add" | "plan" | "free")
        {
            let mut there = step.clone();
            for (k, v) in &mut there.said {
                if k == "when" {
                    *v = format!("{v} {}", week.as_str())
                }
            }
            if select(&there, &last, world, &effects).is_ok_and(|v| !v.is_empty()) {
                step = there
            }
        }
        // "Từ giờ tới cuối tháng", "ngày 22 với 23": everything in it.
        let several = step.get("when").is_some_and(|s| {
            let several =
                |v: Span| v.only.len() > 1 && !re!(r"\btuan|thang\b").is_match(&said(s).f);
            let open = |v: Span| v.from.is_some() && v.to.is_none();
            matches!(step.op.as_str(), "set" | "off" | "remind")
                && !step.is("onward")
                && re!(r"^(?:ke |tinh |bat dau )?tu ").is_match(&said(s).f)
                && span(s, None, world).is_some_and(open)
                || re!(r"\b(?:toi|den)\b.* ").is_match(&said(s).f)
                || span(s, None, world).is_some_and(several)
        });
        if several && step.get("n").is_none() && step.get("item").is_none() && !step.is("all") {
            step.flags.push("all".into())
        }
        let step = &step;
        let ask = |what: &str| vec![json!({ "ask": what })];
        let minutes = (step.get("before").and_then(amount)).and_then(|v| u32::try_from(v).ok());
        // "Nhắc từ hôm trước", "tối hôm trước lúc 7h": a moment of the day before.
        let eve = (step.get("before").map(str::to_owned)).filter(|v| {
            re!(r"^(?:tu |vao )?(?:(?:sang|trua|chieu|toi|dem) )?(?:hom|ngay|bua) truoc\b")
                .is_match(&said(v).f)
        });
        let ahead = |x: &Thing| {
            let Some(v) = &eve else { return minutes };
            let at = clock(v, period(v).map(|_| v.as_str()));
            match (at, x.start) {
                (Some(at), Some(start)) => {
                    let gap = x.date.and_time(start) - (x.date - Duration::days(1)).and_time(at);
                    u32::try_from(gap.num_minutes()).ok()
                }
                _ => Some(1440),
            }
        };
        let names = named(step, world);
        let window = || {
            // "Từ mai tới trước hạn", "từ tuần sau tới hạn".
            let starts = || {
                let text = step.get("when").unwrap_or_default();
                let f = said(text).f;
                let from = re!(r"^tu (.+?) (?:toi|den|cho toi|cho den) ").captures(&f);
                from.and_then(|m| span(&m[1], None, world)?.first())
                    .map_or(today, |d| d.max(today))
            };
            // "Trước hôm thi giữa kỳ cấu trúc", not the quiz before it.
            let words = step.get("when").map(|v| said(v).f).unwrap_or_default();
            let which = re!(r"\b(?:giua|cuoi) (?:ky|ki)\b")
                .find(&words)
                .map(|m| m.as_str().to_owned());
            let which = step.get("label").map(str::to_owned).or(which);
            let anchor = which
                .and_then(|l| {
                    let names = names.as_ref()?;
                    (world.things.iter()).find(|x| {
                        x.kind == Kind::Exam
                            && x.date >= today
                            && names.contains(&x.course.as_str())
                            && labelled(&l, x)
                    })
                })
                // "Giữa kỳ bê tông nhắc trước một ngày, rồi rải năm buổi tới trước hôm thi".
                .or(match &last {
                    Last::Things(v) if names.is_none() && v.len() == 1 => {
                        Some(&world.things[v[0]]).filter(|x| x.kind == Kind::Exam)
                    }
                    _ => None,
                })
                .or(exam(names.as_deref().unwrap_or_default(), world));
            let due = (step.get("when"))
                .is_some_and(|s| re!(r"\b(?:han|deadline)\b").is_match(&said(s).f));
            if due
                && let Some(text) = step.get("item").or(step.get("title"))
                && let Some((id, _)) = titled(text, false, world).first()
                && let Some(x) = world.things.iter().find(|x| x.id == *id)
            {
                return (starts(), x.date);
            }
            // "Bài này nhắc trước 2 ngày, rồi lên ba buổi làm tới trước hạn".
            if due && let [(d, _, _)] = near[..] {
                return (starts(), d);
            }
            let s = (step.get("when").or(step.get("day")))
                .and_then(|s| span(s, anchor.map(|x| x.date), world));
            match (s, anchor) {
                (Some(s), _) => (
                    s.first().unwrap_or(today).max(today),
                    s.last().unwrap_or(today + Duration::days(14)),
                ),
                (None, Some(x)) if names.is_some() => (today, x.date - Duration::days(1)),
                _ => (
                    today,
                    today + Duration::days(6 - i64::from(today.weekday().num_days_from_monday())),
                ),
            }
        };
        // "Trống cả tiếng": one hour.
        let length = (step.get("length")).and_then(|v| {
            amount(v).or(re!(r"^(?:ca |mot |hon )*(?:tieng|gio)(?: dong ho)?$")
                .is_match(&said(v).f)
                .then_some(60))
        });
        let time_of_day = ["part", "when", "day"]
            .iter()
            .find_map(|k| step.each(k).find_map(period));
        match step.op.as_str() {
            "set" | "off" | "on" | "done" | "undone" | "delete" | "remind" => {
                if step.is("it")
                    && let Last::New(news) = &last
                {
                    // Do not silently drop a type, target or exclusion on a reference.
                    if step.kind.is_some_and(|kind| kind != Kind::Task)
                        || step.said.iter().any(|(key, _)| key != "before")
                        || step
                            .flags
                            .iter()
                            .any(|f| !matches!(f.as_str(), "it" | "all"))
                    {
                        return ask("target");
                    }
                    // "Cái nào cũng nhắc": all that were just added.
                    let every: Vec<_> = (0..effects.len())
                        .filter(|&i| effects[i].get("new").is_some())
                        .collect();
                    for &i in if step.is("all") { &every } else { news } {
                        match (step.op.as_str(), minutes) {
                            ("remind", Some(m)) => effects[i]["new"]["remind"] = json!(m),
                            ("remind", None) => return ask("time"),
                            _ => return ask("target"),
                        }
                    }
                    continue;
                }
                if step.op == "set"
                    && !["room", "day", "time", "shift"]
                        .iter()
                        .any(|k| step.get(k).is_some())
                {
                    // Which one comes before what to do with it.
                    if select(step, &last, world, &effects).is_err_and(|e| e == "target")
                        && has(step, &["item", "course"])
                    {
                        return ask("target");
                    }
                    return ask(
                        if step.get("item").is_some() || step.kind == Some(Kind::Deadline) {
                            "day"
                        } else {
                            "what"
                        },
                    );
                }
                let found = match select(step, &last, world, &effects) {
                    Ok(v) => v,
                    Err(what) => return ask(what),
                };
                let mut all = found.clone();
                if step.is("onward")
                    && let [one] = found.as_slice()
                {
                    let x = &world.things[*one];
                    if x.kind != Kind::Lesson
                        || x.course.is_empty()
                        || step.said.iter().any(|(k, _)| k.starts_with('x'))
                    {
                        return ask("target");
                    }
                    all = (0..world.things.len())
                        .filter(|&i| {
                            let y = &world.things[i];
                            y.kind == x.kind
                                && y.course == x.course
                                && y.date >= x.date
                                && (y.date.weekday() == x.date.weekday()
                                    || !step.get("when").is_some_and(|s| weekday(&said(s).f))
                                        && (step.op == "off" || step.get("room").is_some()))
                        })
                        .collect();
                }
                // Moving many by an hour leaves those without an hour alone.
                if step.is("all")
                    && step.op == "set"
                    && step
                        .get("shift")
                        .and_then(amount)
                        .is_some_and(|m| m % 1440 != 0)
                    && all.iter().any(|&i| world.things[i].start.is_some())
                {
                    all.retain(|&i| world.things[i].start.is_some())
                }
                let mut touched = false;
                for &i in &all {
                    let x = &world.things[i];
                    // Validate the resolved object, including references to a previous step.
                    let valid = match step.op.as_str() {
                        "delete" => x.kind == Kind::Task,
                        "off" | "on" => x.kind == Kind::Lesson,
                        "done" | "undone" => matches!(x.kind, Kind::Deadline | Kind::Task),
                        _ => true,
                    };
                    if !valid {
                        return ask("target");
                    }
                    let mut change = match step.op.as_str() {
                        "set" => match moved(step, x, world) {
                            Ok(v) if v.is_empty() => continue,
                            Ok(mut v) => {
                                // A weekly change moves every lesson by as much.
                                if i != found[0]
                                    && step.is("onward")
                                    && let Some(d) =
                                        moved(step, &world.things[found[0]], world).ok().and_then(
                                            |m| m.get("date")?.as_str()?.parse::<NaiveDate>().ok(),
                                        )
                                {
                                    v.insert(
                                        "date".into(),
                                        json!(
                                            (x.date + (d - world.things[found[0]].date))
                                                .to_string()
                                        ),
                                    );
                                }
                                v
                            }
                            Err(what) => return ask(what),
                        },
                        "off" => [("off".to_owned(), json!(true))].into_iter().collect(),
                        "on" => [("off".to_owned(), json!(false))].into_iter().collect(),
                        "done" => [("done".to_owned(), json!(true))].into_iter().collect(),
                        "undone" => [("done".to_owned(), json!(false))].into_iter().collect(),
                        "delete" => [("delete".to_owned(), json!(true))].into_iter().collect(),
                        _ => match ahead(x) {
                            Some(m) => [("remind".to_owned(), json!(m))].into_iter().collect(),
                            None => return ask("time"),
                        },
                    };
                    // "Học lại lúc 1h", "nhắc nó sớm hơn, dời qua mai": the change said along with it.
                    let along = match step.op.as_str() {
                        "on" | "undone" => has(step, &detail),
                        "remind" => {
                            has(step, &["shift"]) || step.is("it") && has(step, &["day", "time"])
                        }
                        _ => false,
                    };
                    if along {
                        match moved(step, x, world) {
                            Ok(v) => change.extend(v),
                            Err(what) => return ask(what),
                        }
                    }
                    if matches!(step.op.as_str(), "set" | "on" | "undone")
                        && step.get("before").is_some()
                    {
                        let Some(m) = minutes else {
                            return ask("time");
                        };
                        change.insert("remind".into(), json!(m));
                    }
                    change.insert("id".into(), json!(x.id));
                    touched = true;
                    let old = effects.iter_mut().find(|e| e["id"] == json!(x.id));
                    if let Some(Value::Object(old)) = old {
                        // A class that is off is not moved as well.
                        if change.get("off") == Some(&json!(true)) {
                            old.retain(|k, _| k == "id")
                        }
                        old.extend(change)
                    } else {
                        effects.push(Value::Object(change))
                    }
                }
                // "Dời thi qua thứ sáu" when it is on Friday: the other half is what is missing.
                if step.op == "set" && !touched && !step.is("it") && !has(step, &["room", "before"])
                {
                    return ask(if step.get("time").is_some() {
                        "day"
                    } else {
                        "time"
                    });
                }
                last = Last::Things(all);
            }
            "add" => {
                let Some(title) = step.get("title").filter(|t| !t.is_empty()) else {
                    return ask("what");
                };
                let title = display_title(title, world);
                let around = step.get("part").or(step.get("day"));
                let day = step.get("day").and_then(|d| {
                    read::days(&dated(&said(d).f), today)
                        .first()
                        .map(|x| x.1[0])
                });
                let other = (step.get("time").or(step.get("shift")))
                    .and_then(|s| beside(s, day, &last, world, &effects));
                let time = match other {
                    Some(at) => at.map(|x| x.1),
                    None => {
                        (step.get("time")).and_then(|s| clock(s, around.or(before.1.as_deref())))
                    }
                };
                if (step.get("time").is_some() || other.is_some()) && time.is_none()
                    || step.get("before").is_some() && minutes.is_none()
                {
                    return ask("time");
                }
                let mut dates = vec![];
                if let Some(day) = step.get("day") {
                    let days: Vec<Mention<Vec<NaiveDate>>> =
                        read::days(&dated(&said(day).f), today);
                    dates = days.iter().map(|(_, d)| d[0]).collect();
                    if dates.is_empty() {
                        dates.extend(
                            span(
                                day,
                                exam(&names.clone().unwrap_or_default(), world).map(|x| x.date),
                                world,
                            )
                            .and_then(|s| s.last()),
                        )
                    }
                    if dates.is_empty()
                        && let Some(n) = amount(day)
                    {
                        let Some(at) =
                            Duration::try_minutes(n).and_then(|d| world.now.checked_add_signed(d))
                        else {
                            return ask("day");
                        };
                        dates.push(at.date())
                    }
                    if dates.is_empty() {
                        return ask("day");
                    }
                }
                if dates.is_empty() {
                    dates.extend(other.flatten().map(|x| x.0))
                }
                if dates.is_empty()
                    && let Some(d) = &before.0
                {
                    dates.extend(read::days(&said(d).f, today).first().map(|x| x.1[0]))
                }
                // An hour alone does not say which day.
                if dates.is_empty() {
                    return ask("day");
                }
                let from = effects.len();
                for d in dates {
                    effects.push(json!({"new": {"title": title, "date": d.to_string(), "time": time.map(|t| t.format("%H:%M").to_string()), "remind": minutes}}))
                }
                last = Last::New((from..effects.len()).collect());
            }
            "plan" => {
                let title = if let Some(t) = step.get("title") {
                    display_title(t, world)
                } else if let Some(names) = names.as_deref() {
                    if names.len() != 1 {
                        return ask("target");
                    }
                    display_title(
                        &format!("Ôn {}", step.get("course").unwrap_or_default().trim()),
                        world,
                    )
                } else {
                    // The work just spoken of, or the course.
                    let work = match &last {
                        Last::Things(v) if v.len() == 1 => Some(&world.things[v[0]]),
                        _ => None,
                    };
                    match work {
                        Some(x) if x.kind == Kind::Deadline => {
                            let mut name = x.name.chars();
                            let first = name.next().into_iter().flat_map(char::to_lowercase);
                            format!("Làm {}{}", first.collect::<String>(), name.as_str())
                        }
                        Some(x) if !x.course.is_empty() && step.get("when").is_some() => {
                            format!("Ôn {}", before.2.as_deref().unwrap_or(&x.course))
                        }
                        _ => "Tự học".to_owned(),
                    }
                };
                let n = step
                    .get("times")
                    .and_then(|s| count(&said(s).f))
                    .unwrap_or(1);
                let (from, mut to) = window();
                // "Thi ngày nào, tìm hai buổi ôn trước bữa đó".
                if let Some(d) = near.first().map(|x| x.0)
                    && step.get("when").is_some_and(|s| {
                        re!(r"^truoc ").is_match(&said(s).f) && to == d && d > from
                    })
                {
                    to = d - Duration::days(1)
                }
                let about = names.clone().unwrap_or_else(|| courses(&title, world));
                last = Last::Window(if let [course] = about[..] {
                    let mut exams = world.things.iter().enumerate().filter(|(_, x)| {
                        x.kind == Kind::Exam
                            && x.course == *course
                            && x.date >= today
                            && step.get("label").is_none_or(|l| labelled(l, x))
                    });
                    let first = exams.next().map(|x| x.0);
                    first.filter(|_| exams.next().is_none())
                } else {
                    None
                });
                // "... tới trước hạn, rồi nhắc hạn trước 2 ngày".
                if step
                    .get("when")
                    .is_some_and(|s| re!(r"\b(?:han|deadline)\b").is_match(&said(s).f))
                    && let [(id, _)] = titled(&title, false, world)[..]
                {
                    last = Last::Window(world.things.iter().position(|x| x.id == id))
                }
                if let [course] = about[..] {
                    before.2 = Some(course.to_owned())
                }
                effects.push(json!({"sessions": {"title": title, "count": n, "minutes": length, "from": from.to_string(), "to": to.to_string(), "part": time_of_day}}));
            }
            "free" => {
                let (mut from, mut to) = window();
                // "Chiều thứ sáu nghỉ, chiều đó rảnh mấy tiếng".
                let days: std::collections::BTreeSet<_> = near.iter().map(|x| x.0).collect();
                if let (Some(d), 1, false) = (days.first(), days.len(), has(step, &["when", "day"]))
                {
                    (from, to) = (*d, *d)
                }
                last = Last::Window(None);
                effects.push(json!({"free": {"from": from.to_string(), "to": to.to_string(), "part": time_of_day, "minutes": length}}));
            }
            "show" | "count" => {
                let found = match select(step, &last, world, &effects) {
                    Ok(found) => found,
                    Err(what) => return ask(what),
                };
                let ids: Vec<_> = found.iter().map(|&i| &world.things[i].id).collect();
                effects.push(json!({ "show": ids }));
                last = Last::Things(found);
            }
            // A refusal or unsupported step cannot leave a partial proposal behind.
            _ => return vec![],
        }
        let keep = |k: &str| step.get(k).map(str::to_owned);
        before = (
            keep("when").or(keep("day")).or(before.0),
            keep("part").or(before.1),
            keep("course").or(before.2),
        );
        previous = Some(step.clone());
    }
    effects
}

// What each word is in this student's calendar: 0 nothing, 1 a course, 2 perhaps a course,
// 3 a work or task, 4 both. The reader sees it next to the word.
pub(crate) fn marks(words: &[String], world: &World) -> Vec<u8> {
    let words: Vec<_> = words.iter().map(|w| flat(w)).collect();
    let mut marks = vec![0; words.len()];
    for c in matching::courses(&words, world) {
        for m in &mut marks[c.span] {
            let sure = c.score > 0.65;
            *m = if sure || *m == 1 { 1 } else { 2 }
        }
    }
    for (m, hit) in marks.iter_mut().zip(matching::items(&words, world).1) {
        if hit {
            *m = if *m == 1 { 4 } else { 3 }
        }
    }
    marks
}

#[cfg(test)]
mod tests {
    use super::*;

    fn try_plan(text: &str) -> Vec<Value> {
        let things = [Kind::Task, Kind::Deadline, Kind::Lesson].map(|kind| Thing {
            id: format!("{kind:?}"),
            kind,
            name: match kind {
                Kind::Task => "Nhổ răng",
                Kind::Lesson => "Hình học",
                _ => "Lab 42",
            }
            .into(),
            course: if kind == Kind::Task {
                String::new()
            } else {
                "Hình học".into()
            },
            label: String::new(),
            date: "2027-03-11".parse().unwrap(),
            start: "10:00".parse().ok(),
            end: "11:00".parse().ok(),
            room: String::new(),
            done: false,
        });
        let world = World {
            now: "2027-03-10T14:20:00".parse().unwrap(),
            things: &things,
            courses: &[],
            nicknames: &[],
            open: None,
        };
        assert_eq!(marks(&["răng".into()], &world), [3]);
        let snapshot = things.clone();
        let result = run(&parse(text), &world);
        assert_eq!(things, snapshot);
        result
    }

    #[test]
    fn a_later_step_observes_the_preview_but_the_calendar_stays_unchanged() {
        assert_eq!(
            try_plan("set task | item: Nhổ răng | time: 15h ; set it | shift: thêm 30 phút"),
            vec![json!({"id":"Task","time":"15:30"})]
        );
        assert_eq!(
            try_plan("done task | item: Nhổ răng ; show task"),
            vec![json!({"id":"Task","done":true}), json!({"show":[]})]
        );
        assert_eq!(
            try_plan("delete task | item: Nhổ răng ; show task"),
            vec![json!({"id":"Task","delete":true}), json!({"show":[]})]
        );
        assert_eq!(
            try_plan("delete task | item: Nhổ răng ; remind it | before: 30 phút"),
            vec![json!({"ask":"target"})]
        );
    }

    #[test]
    fn changes_remain_scoped_to_the_previous_selection() {
        assert_eq!(
            try_plan("done all | xitem: lab 42 ; remind it | before: 2 giờ"),
            vec![json!({"id":"Task", "done":true,"remind":120})]
        );
        assert_eq!(
            try_plan("add | title: Đi chợ | day: mai ; remind it | before: 1 giờ"),
            vec![json!({"new":{"title":"Đi chợ","date":"2027-03-11","time":null,"remind":60}})]
        );
    }

    #[test]
    fn an_intervening_window_cannot_reuse_a_stale_target() {
        for text in [
            "show task ; free | when: mai ; delete it",
            "show task ; plan | title: Ôn tập ; remind it | before: 30 phút",
            "add | title: Đi chợ | day: mai ; remind exam it | before: 1 giờ",
            "add | title: Đi chợ | day: mai ; remind it | xitem: Đi chợ | before: 1 giờ",
        ] {
            assert_eq!(try_plan(text), vec![json!({"ask":"target"})], "{text}");
        }
    }

    #[test]
    fn exam_reference_after_study_requires_a_unique_anchor() {
        let exam = Thing {
            id: "e".into(),
            kind: Kind::Exam,
            course: "Địa lý".into(),
            name: "Địa lý".into(),
            date: "2027-03-18".parse().unwrap(),
            label: "Giữa kỳ".into(),
            start: "12:30".parse().ok(),
            end: None,
            room: String::new(),
            done: false,
        };
        assert!(labelled("giữa kỳ", &exam));
        assert!(!labelled(
            "giữa kỳ 2",
            &Thing {
                label: "Cuối kỳ".into(),
                ..exam.clone()
            }
        ));
        assert!(labelled(
            "nghe",
            &Thing {
                label: "Kiểm tra nghe".into(),
                ..exam.clone()
            }
        ));
        let check = |things: &[Thing]| {
            run(
                &parse("plan | course: Địa lý | times: 2 buổi ; remind exam it | before: 30 phút"),
                &World {
                    now: "2027-03-10T14:20:00".parse().unwrap(),
                    things,
                    courses: &["Địa lý".to_owned()],
                    nicknames: &[],
                    open: None,
                },
            )
        };
        let result = check(std::slice::from_ref(&exam));
        assert_eq!(result.len(), 2);
        assert_eq!(result[1], json!({"id":"e","remind":30}));
        let second = Thing {
            id: "f".into(),
            ..exam.clone()
        };
        assert_eq!(check(&[exam, second]), vec![json!({"ask":"target"})]);
    }

    #[test]
    fn previews_preserve_names_and_respect_exclusions_on_references() {
        assert_eq!(
            display_title(
                "  gửi CV cho CLB  ",
                &World {
                    now: "2027-03-10T14:20:00".parse().unwrap(),
                    things: &[],
                    courses: &[],
                    nicknames: &[],
                    open: None
                }
            ),
            "Gửi CV cho CLB"
        );
        assert_eq!(
            try_plan("set task | shift: trễ chút"),
            vec![json!({"ask":"time"})]
        );
        assert_eq!(
            try_plan("set lesson | course: Hình học"),
            vec![json!({"ask":"what"})]
        );
        let changes = try_plan("show task ; remind it | before: 1 giờ | xitem: nhổ răng");
        assert_eq!(changes, vec![json!({"ask":"target"})]);
    }

    #[test]
    fn day_parts_and_relative_dates_limit_previews() {
        assert_eq!(
            try_plan("show lesson | when: chiều mai"),
            vec![json!({"show":[]})]
        );
        assert_eq!(
            try_plan("show lesson | when: sáng mai"),
            vec![json!({"show":["Lesson"]})]
        );
        assert_eq!(
            try_plan("show lesson | part: sau 10h"),
            vec![json!({"show":[]})]
        );
        assert_eq!(
            try_plan("show lesson | part: trước 0h"),
            vec![json!({"show":[]})]
        );
        assert_eq!(
            try_plan("set task | day: mốt ; set deadline | day: ngày đó"),
            vec![
                json!({"id":"Task","date":"2027-03-12"}),
                json!({"id":"Deadline","date":"2027-03-12"})
            ]
        );
        assert_eq!(
            try_plan("set task | time: 11h | before: 15 phút"),
            vec![json!({"id":"Task","time":"11:00","remind":15})]
        );
    }

    #[test]
    fn ranges_include_intermediate_days_and_apply_weekday_exclusions_in_context() {
        let world = World {
            now: "2027-03-10T14:20:00".parse().unwrap(),
            things: &[],
            courses: &[],
            nicknames: &[],
            open: None,
        };
        for text in ["từ t4 tới t6 tuần sau", "thứ tư đến thứ sáu tuần sau"] {
            let range = span(text, None, &world).unwrap();
            assert_eq!(range.first(), "2027-03-17".parse().ok());
            assert!(range.has("2027-03-18".parse().unwrap()));
            assert_eq!(range.last(), "2027-03-19".parse().ok());
        }
        assert_eq!(
            try_plan("show lesson | when: tuần này | xwhen: thứ năm"),
            vec![json!({"show":[]})]
        );
        assert_eq!(
            try_plan("show lesson | when: tuần này | xwhen: thứ năm tuần sau"),
            vec![json!({"show":["Lesson"]})]
        );
    }

    #[test]
    fn missing_filters_and_incompatible_references_stop_the_whole_plan() {
        for text in [
            "done all | xitem: xyzabc",
            "done all | xwhen: xyzabc",
            "done all | part: xyzabc",
            "off lesson all | longer: xyzabc",
            "done all | when: xyzabc",
            "show deadline ; delete it",
            "delete task | item: lab 42",
            "off task all",
            "done task ; remind deadline it | before: 1 giờ",
            "add | title: Bơi | day: mai ; delete it",
            "add | title: Bơi | day: xyzabc | time: 10h",
            "set task | day: mai | time: xyzabc",
            "set task | shift: 999999999999 phút",
        ] {
            let result = try_plan(text);
            assert!(
                matches!(&result[..], [one] if one.get("ask").is_some()),
                "{text}: {result:?}"
            );
        }
        assert!(try_plan("done task ; cannot").is_empty());
    }
    // Two courses over two weeks, an exam and a few tasks.
    fn on_calendar(text: &str) -> Vec<Value> {
        let thing =
            |id: &str, kind, course: &str, name: &str, date: &str, at: &str, room: &str| Thing {
                id: id.into(),
                kind,
                name: name.into(),
                course: course.into(),
                label: if kind == Kind::Exam {
                    name.into()
                } else {
                    String::new()
                },
                date: date.parse().unwrap(),
                start: at.parse().ok(),
                end: at.parse::<NaiveTime>().ok().map(|t| t + Duration::hours(2)),
                room: room.into(),
                done: false,
            };
        let (l, e, t) = (Kind::Lesson, Kind::Exam, Kind::Task);
        let mut things = [
            thing(
                "m1",
                l,
                "Mạch điện",
                "Mạch điện",
                "2027-03-11",
                "07:00",
                "PM3",
            ),
            thing("s1", l, "Lịch sử", "Lịch sử", "2027-03-11", "13:00", "B201"),
            thing(
                "m2",
                l,
                "Mạch điện",
                "Mạch điện",
                "2027-03-18",
                "07:00",
                "PM3",
            ),
            thing("s2", l, "Lịch sử", "Lịch sử", "2027-03-18", "13:00", "PM3"),
            thing("e", e, "Mạch điện", "Giữa kỳ", "2027-03-18", "14:00", "A1"),
            thing("k", t, "", "Dạy kèm", "2027-03-13", "18:00", ""),
            thing("c", t, "", "Họp CLB", "2027-03-17", "19:00", ""),
        ];
        for x in things.iter_mut().filter(|x| x.kind == t) {
            x.end = None
        }
        let courses = ["Mạch điện".to_owned(), "Lịch sử".to_owned()];
        let world = World {
            now: "2027-03-10T14:20:00".parse().unwrap(),
            things: &things,
            courses: &courses,
            nicknames: &[],
            open: None,
        };
        run(&parse(text), &world)
    }

    fn ids(effects: &[Value]) -> Vec<&str> {
        effects.iter().filter_map(|e| e["id"].as_str()).collect()
    }

    #[test]
    fn spoken_numbers_and_lengths_are_whole() {
        let spoken = |s: &str| numerals(s.split(' ').map(str::to_owned).collect()).join(" ");
        assert_eq!(spoken("ngày mười bốn"), "ngày 14");
        assert_eq!(spoken("bốn mươi lăm phút"), "45 phút");
        assert_eq!(spoken("thu ba muoi hai gio"), "thu ba 12 gio");
        for (text, minutes) in [
            ("1h30", 90),
            ("1 ngày 2 tiếng", 1560),
            ("tiếng rưỡi", 90),
            ("48h", 2880),
        ] {
            assert_eq!(amount(text), Some(minutes), "{text}");
        }
        assert_eq!(amount("xíu"), None);
    }

    #[test]
    fn an_old_value_narrows_what_changes() {
        let moved = on_calendar("set lesson all | old: PM3 | room: PM5");
        assert_eq!(ids(&moved), ["m1", "m2", "s2"]);
        let one = on_calendar("set lesson all | old: PM3 | room: PM5 | xcourse: lịch sử");
        assert_eq!(ids(&one), ["m1", "m2"]);
    }

    #[test]
    fn a_clash_knows_its_other_side() {
        assert_eq!(
            ids(&on_calendar("off lesson all clash | label: thi")),
            ["s2"]
        );
        assert!(on_calendar("off lesson all clash | item: dạy kèm") == [json!({"ask":"target"})]);
    }

    #[test]
    fn later_steps_follow_the_day_and_hour_before() {
        assert_eq!(
            on_calendar("set exam | time: 15h ; add | title: Cắt tóc | time: ngay khi thi xong")[1],
            json!({"new":{"title":"Cắt tóc","date":"2027-03-18","time":"17:00","remind":null}})
        );
        assert_eq!(
            on_calendar(
                "off lesson | course: mạch | when: mai ; set lesson | n: kế tiếp | room: C5"
            ),
            [
                json!({"id":"m1","off":true}),
                json!({"id":"m2","room":"C5"})
            ]
        );
        assert_eq!(
            on_calendar("set exam | day: 20/3 ; add | title: In đề | day: hôm trước")[1]["new"]["date"],
            "2027-03-19"
        );
    }

    #[test]
    fn a_missing_half_is_asked_for_by_name() {
        for (text, what) in [
            ("add | title: Đi chợ | time: 9h", "day"),
            ("set exam | time: 14h", "day"),
            ("set exam | day: 18/3", "time"),
            ("set exam | time: giờ", "time"),
            ("set exam | day: ngày khác", "day"),
            (
                "off lesson all | when: tuần sau | n: một trong hai",
                "target",
            ),
        ] {
            assert_eq!(on_calendar(text), [json!({ "ask": what })], "{text}");
        }
    }

    #[test]
    fn recurring_and_open_spans_reach_every_occurrence() {
        assert_eq!(
            ids(&on_calendar(
                "remind lesson | course: sử | when: từ nay | before: 20 phút"
            )),
            ["s1", "s2"]
        );
        assert_eq!(
            ids(&on_calendar(
                "off lesson all | when: thứ năm từ nay đến hết ngày 20"
            )),
            ["m1", "s1", "m2", "s2"]
        );
        assert_eq!(
            ids(&on_calendar("off lesson all | n: cuối cùng của mỗi môn")),
            ["s2", "m2"]
        );
        assert_eq!(
            ids(&on_calendar("delete task all | when: ngày 13 với 17")),
            ["k", "c"]
        );
    }

    #[test]
    fn several_titles_make_several_tasks() {
        let new = |title: &str, date: &str, time: Option<&str>| json!({"new":{"title":title,"date":date,"time":time,"remind":null}});
        assert_eq!(
            on_calendar(
                "add | day: thứ sáu | title: Mua mực | day: thứ bảy | title: Rửa phim | time: 9h"
            ),
            [
                new("Mua mực", "2027-03-12", None),
                new("Rửa phim", "2027-03-13", Some("09:00"))
            ]
        );
    }

    #[test]
    fn a_practice_class_is_known_by_its_room() {
        assert_eq!(
            ids(&on_calendar("off lesson all | course: thực hành")),
            ["m1", "m2", "s2"]
        );
        assert_eq!(
            ids(&on_calendar("off lesson all | xcourse: thực hành")),
            ["s1"]
        );
    }

    #[test]
    fn a_weekday_is_counted_from_the_day_just_spoken_of() {
        let day = |f: &str| nearby(f, "2027-03-18".parse().unwrap()).map(|d| d.to_string());
        assert_eq!(day("thu tu ngay sau do").as_deref(), Some("2027-03-24"));
        assert_eq!(day("thu bay truoc do").as_deref(), Some("2027-03-13"));
        assert_eq!(day("chu nhat do").as_deref(), Some("2027-03-21"));
        assert_eq!(day("thu tu tuan sau"), None);
        // A weekday for a class of next week stays in its own week.
        assert_eq!(
            on_calendar("set lesson | course: sử | when: 18/3 | day: thứ sáu"),
            [json!({"id":"s2","date":"2027-03-19"})]
        );
    }

    #[test]
    fn a_night_without_the_named_thing_still_ends() {
        for night in ["đêm 18/3", "dem 18/3", "khuya 18/3"] {
            assert_eq!(
                on_calendar(&format!("show task | item: họp clb | when: {night}")),
                [json!({"show": []})],
                "{night}"
            );
        }
    }

    #[test]
    fn a_next_step_keeps_the_day_before() {
        assert_eq!(
            ids(&on_calendar(
                "off lesson | course: sử | when: 18/3 ; off lesson | course: mạch"
            )),
            ["s2", "m2"]
        );
    }
}
