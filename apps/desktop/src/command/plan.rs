// A request as small blocks: which things, and what to do with them. Nobody lists the
// combinations; every step works on whatever its filters leave over.
use super::{
    Kind, Thing, World, available, flat, matching,
    read::{self, Mention},
};
use chrono::{Datelike, Duration, NaiveDate, NaiveTime};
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
    fn is(&self, flag: &str) -> bool {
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
pub(crate) fn parse(text: &str) -> Vec<Step> {
    text.split(" ; ")
        .filter(|s| !s.trim().is_empty())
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
                match step
                    .said
                    .iter_mut()
                    .find(|(old, _)| old == k && matches!(k, "when" | "shift"))
                {
                    Some((_, old)) => *old = format!("{old} {v}"),
                    None => step.said.push((k.to_owned(), v.to_owned())),
                }
            }
            step
        })
        .collect()
}

struct Said {
    words: Vec<String>,
    f: String,
    clock: String,
}

fn said(text: &str) -> Said {
    // "Lab4", "thứ 2 4 6", "ngày 22 với 23": say what is left out.
    let text = re!(r"\b([A-Za-z]{2,})(\d+)\b").replace_all(text, "$1 $2");
    let (words, _) = read::tokens(&list(&text));
    let (f, clock) = read::settle(&words);
    Said {
        f: f.join(" "),
        clock: clock.join(" "),
        words: f,
    }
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

fn span(text: &str, exam: Option<NaiveDate>, world: &World) -> Option<Span> {
    let s = said(text);
    let f = s.f.as_str();
    let today = world.now.date();
    let day = |n| today + Duration::days(n);
    let monday = day(-i64::from(today.weekday().num_days_from_monday()));
    let far = day(150);
    let named = re!(r"\b(?:thi|giua k[yi]|cuoi k[yi]|kiem tra)\b").is_match(f);
    if named && let Some(exam) = exam {
        return Some(if re!(r"\b(?:sau|xong|qua)\b").is_match(f) {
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
        && read::days(f, today).is_empty()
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
        return Some(Span::between(day(-1), day(-1)));
    }
    if f.contains("hom kia") || f.contains("bua kia") {
        return Some(Span::between(day(-2), day(-2)));
    }
    let days = read::days(f, today);
    // "Mỗi thứ hai", "các buổi thứ hai", "thứ ba hằng tuần".
    if weekday(f) && re!(r"\b(?:moi|cac|may|nhung|hang tuan|moi tuan|luc nao|tat ca)\b").is_match(f)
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
        let between = &f[first.0.end..last.0.start];
        if re!(r"^ ?(?:-|den|toi|qua|cho den|cho toi|het|den het|toi het)(?: (?:ngay|het))? ?$")
            .is_match(between)
        {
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
        only: first.1.clone(),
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
    if let [(_, a), .., (_, b)] = clocks.as_slice() {
        (from, to) = (*a, *b);
    } else if let [(r, t)] = clocks.as_slice() {
        let before = s.clock[..r.start].trim_end();
        let after = s.clock[r.end..].trim();
        if before.ends_with("sau") || before.ends_with("ra") || after.starts_with("tro di") {
            from = *t
        } else if before.ends_with("truoc") || after.starts_with("tro ve") {
            to = *t - Duration::minutes(1)
        } else {
            exact = Some(*t)
        }
    } else {
        (from, to) = match period(&s.f) {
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
            None => t >= from && t <= to,
        })
    }
}

fn period(f: &str) -> Option<&'static str> {
    [
        ("sang", "sáng"),
        ("qua", "sáng"),
        ("trua", "trưa"),
        ("chieu", "chiều"),
        ("toi", "tối"),
        ("dem", "tối"),
        ("khuya", "tối"),
    ]
    .into_iter()
    .find(|(w, _)| f.split(' ').any(|x| x == *w))
    .map(|x| x.1)
}

// Courses that a phrase names; several when it lists several.
fn courses<'a>(text: &str, world: &World<'a>) -> Vec<&'a str> {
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
    found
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
    let words = said(text).words;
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
            let title = said(&x.name).words;
            let of_course = courses.contains(&x.course.as_str());
            let hit = |w: &str| {
                if title.iter().any(|t| t == w) {
                    1.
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
            let rank = share + 0.1 * scores.get(x.id.as_str()).copied().unwrap_or_default();
            (share >= 0.5).then_some((x.id.as_str(), rank))
        })
        .collect();
    found.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
    let best = found.first().map_or(0., |x| x.1);
    found.retain(|x| x.1 >= best - if all { 0.3 } else { 0.05 });
    found
}

fn labelled(text: &str, x: &Thing) -> bool {
    let (f, label) = (said(text).f, flat(&x.label));
    ["giua", "cuoi", "van dap", "thuc hanh"]
        .iter()
        .any(|k| f.contains(k) && label.contains(k))
}

// What the previous step was about, for "nó", "mấy cái đó".
#[derive(Clone, Debug)]
enum Last {
    Things(Vec<usize>),
    New(Vec<usize>),
}

// "Tiếng rưỡi" is an hour and a half.
fn length(f: &str) -> Option<i64> {
    let one = re!(r"^(?:tieng|gio)\b").is_match(f);
    read::duration(&if one { format!("1 {f}") } else { f.into() }, false)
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
    let k = count(&f).unwrap_or(1).min(found.len());
    if re!(r"\b(?:cuoi|xa nhat|tre nhat)\b").is_match(&f) {
        return found.split_off(found.len() - k);
    }
    found.truncate(k);
    found
}

fn select(step: &Step, last: &Last, world: &World) -> Result<Vec<usize>, &'static str> {
    let now = world.now;
    let looks = matches!(step.op.as_str(), "show" | "count");
    let many = step.is("all") || looks;
    let mut kinds = match (step.kind, step.op.as_str()) {
        (Some(k), _) => vec![k],
        (None, "off" | "on") => vec![Kind::Lesson],
        (None, "done" | "undone") => vec![Kind::Deadline, Kind::Task],
        (None, "delete") => vec![Kind::Task],
        _ if step.get("label").is_some() => vec![Kind::Exam],
        _ if step.get("item").is_some() || step.is("late") => vec![Kind::Deadline, Kind::Task],
        _ => vec![Kind::Lesson, Kind::Exam, Kind::Deadline, Kind::Task],
    };
    if step.kind == Some(Kind::Deadline) || step.kind == Some(Kind::Task) {
        // Students call their own tasks deadlines, and the other way round.
        if step.get("item").is_some() || step.is("late") {
            kinds = vec![Kind::Deadline, Kind::Task]
        }
    }
    let names = named(step, world);
    let anchor = |names: &Option<Vec<&str>>| {
        exam(names.as_deref().unwrap_or_default(), world).map(|x| x.date)
    };
    let when = step
        .get("when")
        .and_then(|s| span(s, anchor(&names), world));
    let items = step.get("item").map(|_| {
        let each = step.each("item").flat_map(|s| titled(s, many, world));
        each.collect::<Vec<_>>()
    });
    let within = step.get("part").map(part);
    let long = step.get("longer").and_then(|s| {
        let f = said(s).f;
        Some((
            read::duration(&f, false)?,
            re!(r"\b(?:duoi|it hon|ngan)\b").is_match(&f),
        ))
    });
    // A failed filter must never expand a proposed change to the whole calendar.
    if step.get("when").is_some() && when.is_none()
        || step.each("xwhen").any(|v| span(v, None, world).is_none())
    {
        return Err("day");
    }
    if step.get("longer").is_some() && long.is_none()
        || step.each("part").chain(step.each("xpart")).any(|v| {
            let s = said(v);
            period(&s.f).is_none() && read::clocks(&s.clock).is_empty()
        })
    {
        return Err("time");
    }
    if step.each("course").any(|v| courses(v, world).is_empty())
        || step.each("item").any(|v| titled(v, many, world).is_empty())
        || step
            .each("xcourse")
            .chain(step.each("xitem"))
            .any(|v| courses(v, world).is_empty() && titled(v, true, world).is_empty())
        || step.each("xlabel").any(|v| {
            !world
                .things
                .iter()
                .any(|x| x.kind == Kind::Exam && labelled(v, x))
        })
    {
        return Err("target");
    }
    let lasts = |x: &Thing| {
        long.is_none_or(|(limit, less)| {
            let (Some(a), Some(b)) = (x.start, x.end) else {
                return false;
            };
            let m = (b - a).num_minutes();
            if less { m < limit } else { m > limit }
        })
    };
    let late = |x: &Thing| {
        let t = x
            .start
            .unwrap_or(NaiveTime::from_hms_opt(23, 59, 0).unwrap_or_default());
        x.date.and_time(t) < now
    };
    let busy = |x: &Thing| {
        let (Some(a), true) = (x.start, x.kind != Kind::Deadline) else {
            return false;
        };
        let b = x.end.unwrap_or(a);
        world.things.iter().any(|y| {
            y.id != x.id
                && y.date == x.date
                && y.kind != Kind::Deadline
                && y.start.is_some_and(|c| {
                    let d = y.end.unwrap_or(c);
                    a.max(c) < b.min(d) || a == c
                })
        })
    };
    let except = |x: &Thing| {
        step.said.iter().any(|(k, v)| match k.as_str() {
            "xcourse" | "xitem" => {
                let (names, items) = (courses(v, world), titled(v, true, world));
                let course = names.contains(&x.course.as_str());
                let item = items.iter().any(|(id, _)| *id == x.id);
                // "Trừ lab 4" is a work, "trừ triết" a course; the other one if there is none.
                if k == "xcourse" && !names.is_empty() || items.is_empty() {
                    course
                } else {
                    item
                }
            }
            "xlabel" => x.kind == Kind::Exam && labelled(v, x),
            "xwhen" => span(v, None, world).is_some_and(|s| s.has(x.date)),
            "xpart" => part(v)(x.start),
            _ => false,
        })
    };
    let mut found: Vec<usize> = (0..world.things.len())
        .filter(|&i| {
            let x = &world.things[i];
            let named = items
                .as_ref()
                .is_some_and(|v| v.iter().any(|(id, _)| *id == x.id));
            let work = matches!(x.kind, Kind::Deadline | Kind::Task);
            let past = when
                .as_ref()
                .is_some_and(|s| s.last().is_some_and(|d| d < now.date()));
            kinds.contains(&x.kind)
                && items.as_ref().is_none_or(|_| named)
                && names
                    .as_ref()
                    .is_none_or(|n| n.contains(&x.course.as_str()))
                && step.get("label").is_none_or(|l| labelled(l, x))
                && when.as_ref().is_none_or(|s| s.has(x.date))
                && within.as_ref().is_none_or(|p| p(x.start))
                && lasts(x)
                && (!step.is("clash") || busy(x))
                && (!step.is("nohour") || x.start.is_none())
                && (!step.is("late") || work && late(x))
                && match (step.op.as_str(), work) {
                    ("undone", true) => x.done,
                    (_, true) if step.is("finished") => x.done,
                    ("delete", true) if named => true,
                    (_, true) => !x.done,
                    _ => true,
                }
                && (step.is("late")
                    || past
                    || named
                    || work && step.is("finished")
                    || matches!(step.op.as_str(), "undone" | "delete")
                    || if work {
                        !late(x)
                    } else {
                        available(x, world) && x.date >= now.date()
                    })
                && !except(x)
        })
        .collect();
    found.sort_by_key(|&i| (world.things[i].date, world.things[i].start));
    let filtered = step.kind.is_some()
        || step
            .said
            .iter()
            .any(|(k, _)| matches!(k.as_str(), "course" | "item" | "label" | "when" | "part"))
        || step.is("late")
        || step.is("clash")
        || step.is("nohour");
    if step.is("it") {
        let before = match last {
            Last::Things(v) if !v.is_empty() => v.clone(),
            _ => (world.open.iter())
                .filter_map(|id| world.things.iter().position(|x| x.id == *id))
                .collect(),
        };
        let both: Vec<_> = (before.iter().copied())
            .filter(|i| !filtered || found.contains(i))
            .collect();
        if both.is_empty() {
            return Err("target");
        }
        return Ok(match step.get("n") {
            Some(n) => first(both, n),
            None => both,
        });
    }
    let f = step.get("n").map(|n| said(n).f).unwrap_or_default();
    let ordered =
        re!(r"\b(?:dau|toi|gan|ke|lien|som|cuoi|xa|tiep|sap|truoc|sau|nhat)\b").is_match(&f);
    if let Some(n) = step.get("n")
        && (ordered || looks)
    {
        found = first(found, n);
    }
    if looks {
        return Ok(found);
    }
    if found.is_empty() {
        return Err("target");
    }
    let listed = step.each("item").count().max(step.each("course").count()) > 1;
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
        return Ok(vec![found[0]]);
    }
    Err("target")
}

// "Dời qua 22" is the 22nd.
fn numbered(f: String) -> String {
    match f.parse::<u32>() {
        Ok(1..=31) => format!("ngay {f}"),
        _ => f,
    }
}

// "Tối mai ... 9h" is nine in the evening.
fn clock(text: &str, around: Option<&str>) -> Option<NaiveTime> {
    let said_time = said(text);
    let t = read::clocks(&said_time.clock).last()?.1;
    let marked = |s: &str| period(&said(s).f).filter(|p| *p != "sáng" || s.contains("sáng"));
    if period(&said_time.f).is_some() {
        return Some(t);
    }
    Some(match around.and_then(marked) {
        Some("chiều" | "tối") if t < NaiveTime::from_hms_opt(12, 0, 0)? => {
            t + Duration::hours(12)
        }
        Some("sáng") if t >= NaiveTime::from_hms_opt(13, 0, 0)? => t - Duration::hours(12),
        _ => t,
    })
}

fn moved(
    step: &Step,
    x: &Thing,
    world: &World,
) -> Result<serde_json::Map<String, Value>, &'static str> {
    let mut change = serde_json::Map::new();
    let today = world.now.date();
    let mut date = None;
    let mut time = None;
    if let Some(text) = step.get("day") {
        let f = numbered(said(text).f);
        let days = read::days(&f, today);
        let week = |d: NaiveDate| d - Duration::days(i64::from(d.weekday().num_days_from_monday()));
        date = if let Some((_, d)) = days.last() {
            let a = d[0];
            let whole = d.len() >= 5 || re!(r"^(?:qua |vao )?tuan").is_match(&f);
            Some(if whole {
                week(a) + Duration::days(i64::from(x.date.weekday().num_days_from_monday()))
            } else if weekday(&f)
                && !re!(r"\d/|ngay|tuan").is_match(&f)
                && week(x.date) > week(today)
                && step.get("when").is_some()
            {
                week(x.date) + Duration::days(i64::from(a.weekday().num_days_from_monday()))
            } else {
                a
            })
        } else if re!(r"\b(?:hom|ngay) sau\b").is_match(&f) {
            Some(x.date + Duration::days(1))
        } else {
            span(text, None, world).and_then(|s| s.first())
        };
        if date.is_none() {
            return Err("day");
        }
    }
    if let Some(text) = step.get("time") {
        time = clock(text, step.get("day"));
        if time.is_none() {
            return Err("time");
        }
    }
    if let Some(text) = step.get("shift") {
        let f = said(text).f;
        let minutes = read::duration(&f, true)
            .or_else(|| {
                let m = re!(format!(r"\b{COUNT} tiet\b")).captures(&f)?;
                Some(count(&m[1])? as i64 * 50)
            })
            .or_else(|| f.contains("hom").then_some(count(&f)? as i64 * 1440));
        let Some(mut minutes) = minutes else {
            return Err("day");
        };
        if minutes > 0 && re!(r"\b(?:som|truoc|len)\b").is_match(&f) && !f.contains("lui") {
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
    if let Some(t) = time.filter(|t| Some(*t) != x.start) {
        change.insert("time".into(), json!(t.format("%H:%M").to_string()));
    }
    if let Some(text) = step.get("room") {
        let f = said(text).f;
        let room = (read::rooms(&f).last()).map_or_else(|| text.to_owned(), |r| read::room(&r.1));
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

// What the plan does to this calendar: one effect for each thing. An "ask" ends it.
pub(crate) fn run(steps: &[Step], world: &World) -> Vec<Value> {
    let mut effects: Vec<Value> = vec![];
    let mut last = Last::Things(vec![]);
    let today = world.now.date();
    // Days, part of the day and course that the step before was about.
    let mut before: (Option<String>, Option<String>, Option<String>) = Default::default();
    for step in steps {
        let mut step = step.clone();
        let named_one = ["course", "item"].iter().any(|k| step.get(k).is_some());
        if step.kind == Some(Kind::Exam)
            && !named_one
            && !step.is("all")
            && !step.is("it")
            && let Some(c) = &before.2
        {
            step.said.push(("course".into(), c.clone()))
        }
        // What is no course may be a work, and the other way round.
        for (k, v) in &mut step.said {
            let works = || !titled(v, true, world).is_empty();
            if k == "course" && courses(v, world).is_empty() && works() {
                *k = "item".into()
            } else if k == "item" && !works() && !courses(v, world).is_empty() {
                *k = "course".into()
            }
        }
        // "Từ giờ tới cuối tháng", "ngày 22 với 23": everything in it.
        let several = step.get("when").is_some_and(|s| {
            let several =
                |v: Span| v.only.len() > 1 && !re!(r"\btuan|thang\b").is_match(&said(s).f);
            re!(r"\b(?:toi|den)\b.* ").is_match(&said(s).f)
                || span(s, None, world).is_some_and(several)
        });
        if several && step.get("n").is_none() && step.get("item").is_none() && !step.is("all") {
            step.flags.push("all".into())
        }
        let step = &step;
        let ask = |what: &str| vec![json!({ "ask": what })];
        let minutes = step.get("before").and_then(|s| {
            let f = said(s).f;
            let f = f.strip_prefix("truoc ").unwrap_or(&f);
            read::minutes(f).or_else(|| read::duration(f, false).and_then(|v| v.try_into().ok()))
        });
        let names = named(step, world);
        let window = || {
            let anchor = exam(names.as_deref().unwrap_or_default(), world);
            let due = (step.get("when"))
                .is_some_and(|s| re!(r"\b(?:han|deadline)\b").is_match(&said(s).f));
            if due
                && let Some(text) = step.get("item").or(step.get("title"))
                && let Some((id, _)) = titled(text, false, world).first()
                && let Some(x) = world.things.iter().find(|x| x.id == *id)
            {
                return (today, x.date);
            }
            let s = step
                .get("when")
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
        let length = step.get("length").and_then(|s| length(&said(s).f));
        let time_of_day = step.get("part").or(step.get("when")).and_then(|s| {
            let marks = s.to_lowercase();
            let f = said(s).f;
            // Without marks "tới" is no evening.
            period(&f)
                .filter(|p| *p != "tối" || marks.contains("tối") || !marks.contains("tới"))
                .filter(|p| *p != "sáng" || marks.contains("sáng") || f.contains("sang"))
        });
        match step.op.as_str() {
            "set" | "off" | "on" | "done" | "undone" | "delete" | "remind" => {
                if step.is("it")
                    && let Last::New(news) = &last
                {
                    for &i in news {
                        match (step.op.as_str(), minutes) {
                            ("remind", Some(m)) => effects[i]["new"]["remind"] = json!(m),
                            ("remind", None) => return ask("time"),
                            _ => return ask("target"),
                        }
                    }
                    continue;
                }
                let found = match select(step, &last, world) {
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
                                && (step.op == "off"
                                    || step.get("room").is_some()
                                    || y.date.weekday() == x.date.weekday())
                        })
                        .collect();
                }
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
                        _ => match minutes {
                            Some(m) => [("remind".to_owned(), json!(m))].into_iter().collect(),
                            None => return ask("time"),
                        },
                    };
                    change.insert("id".into(), json!(x.id));
                    let old = effects.iter_mut().find(|e| e["id"] == json!(x.id));
                    if let Some(Value::Object(old)) = old {
                        old.extend(change)
                    } else {
                        effects.push(Value::Object(change))
                    }
                }
                last = Last::Things(all);
            }
            "add" => {
                let Some(title) = step.get("title").filter(|t| !t.is_empty()) else {
                    return ask("what");
                };
                let around = step.get("part").or(step.get("day"));
                let time =
                    (step.get("time")).and_then(|s| clock(s, around.or(before.1.as_deref())));
                if step.get("time").is_some() && time.is_none()
                    || step.get("before").is_some() && minutes.is_none()
                {
                    return ask("time");
                }
                let mut dates = vec![];
                if let Some(day) = step.get("day") {
                    let days: Vec<Mention<Vec<NaiveDate>>> =
                        read::days(&numbered(said(day).f), today);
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
                        && let Some(n) = read::duration(&said(day).f, false)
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
                if dates.is_empty()
                    && let Some(d) = &before.0
                {
                    dates.extend(read::days(&said(d).f, today).first().map(|x| x.1[0]))
                }
                if dates.is_empty()
                    && let Some(t) = time
                {
                    dates.push(if t > world.now.time() {
                        today
                    } else {
                        today + Duration::days(1)
                    })
                }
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
                let title = step.get("title").or(step.get("course")).unwrap_or("Tự học");
                let n = step
                    .get("times")
                    .and_then(|s| count(&said(s).f))
                    .unwrap_or(1);
                let (from, to) = window();
                effects.push(json!({"sessions": {"title": title, "count": n, "minutes": length, "from": from.to_string(), "to": to.to_string(), "part": time_of_day}}));
            }
            "free" => {
                let (from, to) = window();
                effects.push(json!({"free": {"from": from.to_string(), "to": to.to_string(), "part": time_of_day, "minutes": length}}));
            }
            "show" | "count" => {
                let found = match select(step, &last, world) {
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
        run(&parse(text), &world)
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
}
