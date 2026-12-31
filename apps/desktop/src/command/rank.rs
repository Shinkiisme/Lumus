use super::{
    Act, Blank, Card, Kind, Thing, World, available, flat, matching,
    model::{Scores, Tags},
    read::{self, Mention},
};
use chrono::{Duration, NaiveDate, NaiveTime, Timelike};
use std::{
    collections::{BTreeMap, HashMap},
    ops::Range,
};

struct Role<'a, T> {
    score: f64,
    old: Vec<&'a T>,
    new: Option<&'a T>,
}

fn roles<'a, T>(
    values: &'a [Mention<T>],
    tags: &Tags,
    rejected: &[bool],
    old: &str,
    new: &str,
) -> Vec<Role<'a, T>> {
    let n = values.len().min(3);
    let mut roles = vec![];
    for mask in 0..(1 << n) {
        let mut role = Role {
            score: 0.,
            old: vec![],
            new: None,
        };
        for (i, (r, v)) in values.iter().take(n).enumerate() {
            let (a, b) = if !r.is_empty() && rejected[r.start] {
                (0.97, 0.03)
            } else {
                (tags.prob(r, &[old]), tags.prob(r, &[new]))
            };
            let p = if mask & (1 << (n - 1 - i)) != 0 {
                role.new = Some(v);
                b
            } else {
                role.old.push(v);
                a
            };
            role.score += (p / (a + b)).max(1e-4).ln();
        }
        roles.push(role);
    }
    roles.sort_by(|a, b| b.score.total_cmp(&a.score));
    roles.truncate(4);
    roles
}

fn correct<T>(values: &mut Vec<Mention<T>>, tags: &Tags, fix: usize) {
    if values.iter().any(|(r, _)| !r.is_empty() && r.start >= fix) {
        values.retain(|(r, _)| {
            !r.is_empty()
                && (r.start >= fix
                    || tags.prob(r, &["date", "time", "room"]) > 0.75
                        && tags.prob(r, &["ndate", "ntime", "nroom"]) < 0.2)
        })
    }
}
fn overlaps(a: &Range<usize>, b: &Range<usize>) -> bool {
    a.start < b.end && b.start < a.end
}
fn specific(days: &[NaiveDate]) -> Option<NaiveDate> {
    days.first().copied().filter(|_| days.len() < 3)
}

struct Candidate<'a> {
    card: Card,
    score: f64,
    base: f64,
    item: Option<&'a Thing>,
}
fn fit_date(x: &Thing, days: &[&Vec<NaiveDate>], part: Option<&str>) -> f64 {
    let mut score = days
        .iter()
        .map(|d| {
            if !d.contains(&x.date) {
                -3.
            } else if d.len() < 3 {
                2.2
            } else {
                2.2 * 0.8
            }
        })
        .sum::<f64>();
    if !days.is_empty()
        && let Some(part) = part
        && let Some(t) = x.start
    {
        let h = t.hour();
        let ok = match part {
            "sang" => h < 12,
            "trua" => (10..14).contains(&h),
            "chieu" => (12..18).contains(&h),
            _ => h >= 17,
        };
        score += if ok { 0.3 } else { -1.2 }
    }
    score
}

pub(super) fn rank<'a>(
    words: &[String],
    flat_words: &[String],
    stops: &[usize],
    world: &World<'a>,
    tags: &Tags,
    scores: Scores,
) -> Vec<Card> {
    use Act::*;
    let today = world.now.date();
    let Mentions {
        fix,
        words: f,
        text,
        rejected,
        days,
        times,
        rooms,
    } = mentions(words, flat_words, stops, today, tags);
    let dr = roles(&days, tags, &rejected, "date", "ndate");
    let tr = roles(&times, tags, &rejected, "time", "ntime");
    let rr = roles(&rooms, tags, &rejected, "room", "nroom");
    let all = Role {
        old: days.iter().map(|x| &x.1).collect(),
        new: None,
        score: 0.,
    };
    let shift = tags.spans("shift").last().and_then(|r| {
        read::duration(
            &f[r.start.saturating_sub(2)..(r.end + 3).min(f.len())].join(" "),
            true,
        )
        .or_else(|| read::duration(&f[r].join(" "), true))
    });
    let courses = matching::courses(&f, world);
    let unknown = tags
        .spans("course")
        .any(|r| !courses.iter().any(|c| overlaps(&r, &c.span)));
    let mut cm = BTreeMap::new();
    for c in courses {
        let q = if c.score >= 1.5 {
            c.score
        } else {
            c.score * (0.25 + 0.75 * tags.prob(&c.span, &["course"]))
        };
        let v = cm.entry(c.name).or_insert(0.0_f64);
        *v = v.max(q);
    }
    let best = cm.values().copied().fold(0., f64::max);
    let course = |x: &Thing| cm.get(x.course.as_str()).copied().unwrap_or(0.);
    let cfit = |x: &Thing| {
        if best < 0.12 {
            return if unknown { -1.5 } else { 0. };
        }
        let v = course(x);
        if v >= best - 0.12 {
            3. * (v / 0.7).min(1.)
        } else {
            -4. * (best / 0.7).min(1.)
        }
    };
    let mut im = matching::items(&f, world).0;
    if let Some(i) = fix {
        let refined = matching::items(&f[i..], world).0;
        if refined.values().any(|&v| v >= 0.3) {
            im = refined
        }
    }
    let item = |x: &Thing| im.get(x.id.as_str()).copied().unwrap_or_default();
    let max_item = im.values().copied().fold(0., f64::max);
    let kind = if re!(r"\bgiua (?:ky|ki)|\bgk\b|giua hoc (?:ky|ki)").is_match(&text) {
        Some('g')
    } else if re!(r"\bcuoi (?:ky|ki)|\bck\b").is_match(&text) {
        Some('c')
    } else {
        None
    };
    let kind_match = |x: &Thing| kind.is_some_and(|k| flat(&x.label).starts_with(k));
    let onward = re!(
        r"\btu gio|\btu nay|\btu (?:buoi|tuan|hom) |co dinh|(?:may|cac|nhung) (?:tuan|buoi) (?:toi|sau)|ve sau|tro di|luon luon|moi tuan|hang tuan|ca (?:hoc )?(?:ky|ki)\b"
    );
    let lasting = tags.spans("onward").next().is_some()
        || onward.is_match(&text.replace("ky thi", "").replace("ki thi", ""));
    let whole = re!(r"\b(het|ca ngay|tat ca|toan bo|ca hai|ca lop|sach)\b").is_match(&text);
    let period = re!(
        r"\b(sang|trua|chieu|toi) (?:nay|mai|thu|t\d|cn|chu nhat|mot)\b|(?:nay|mai|bua|buoi|tiet) (sang|chieu|toi)\b"
    );
    let pt = period
        .captures(&text)
        .and_then(|m| m.get(1).or(m.get(2)))
        .map(|m| m.as_str());
    let title = |label: &str| {
        let s = tags
            .spans(label)
            .map(|r| words[r].join(" "))
            .collect::<Vec<_>>()
            .join(" ");
        (!s.is_empty()).then_some(s)
    };
    let mut choices = vec![];
    let mut pool: Vec<_> = world
        .things
        .iter()
        .filter(|x| available(x, world))
        .collect();
    pool.sort_by_key(|x| (x.date, x.start));
    let open = |x: &Thing| world.open == Some(&x.id);
    for (label, p) in scores {
        let Some(act) = Act::from_label(label) else {
            continue;
        };
        if p < 0.004 {
            continue;
        }
        let base = 1.6 * p.ln();
        let mut add = |mut card: Card, score, item: Option<&'a Thing>| {
            if let Some(x) = item {
                card.targets.push(x.id.clone())
            }
            choices.push(Candidate {
                card,
                score,
                base,
                item,
            });
        };
        let mut card = Card::new(act);
        match act {
            Open(_) | Theme(_) | Undo => {}
            AddTask => {
                card.date = all.old.last().and_then(|d| specific(d));
                card.time = times.last().map(|x| x.1);
                card.text = title("title");
            }
            QuietHours => {
                let lo: Vec<_> = times
                    .iter()
                    .filter(|(r, _)| tags.prob(r, &["time"]) > tags.prob(r, &["ntime"]))
                    .map(|x| x.1)
                    .collect();
                let hi = times.iter().find(|x| !lo.contains(&x.1));
                card.time = hi.or(times.first()).map(|x| x.1);
                card.until = hi
                    .and_then(|_| lo.last().copied())
                    .or_else(|| times.get(1).map(|x| x.1));
                card.blank = card.change_missing();
            }
            GetFiles | FindNews => {
                card.text = title(if act == GetFiles { "doc" } else { "topic" });
                if act == GetFiles {
                    card.course = cm
                        .iter()
                        .find(|&(_, v)| *v == best && best >= 0.12)
                        .map(|(&c, _)| c.to_owned());
                    if card.course.is_none() {
                        card.blank = Some(Blank::Target)
                    }
                }
            }
            RemindBefore => {
                card.minutes = tags
                    .spans("before")
                    .find_map(|r| read::duration(&f[r].join(" "), false))
                    .or_else(|| read::duration(&text, false))
                    .and_then(|v| v.try_into().ok());
                card.blank = card.change_missing();
                if best >= 0.12 || max_item >= 0.35 || world.open.is_some() {
                    let mut targets: Vec<_> = world.things.iter().collect();
                    targets.sort_by_key(|x| x.date);
                    let mut scored = vec![];
                    for (i, x) in targets.into_iter().enumerate() {
                        if !available(x, world) {
                            continue;
                        }
                        let bonus = match x.kind {
                            Kind::Exam if re!(r"\b(thi|kiem tra|van dap)\b").is_match(&text) => 3.,
                            Kind::Lesson
                                if re!(r"\b(tiet|buoi|ca hoc|gio hoc|vao hoc|di hoc)\b")
                                    .is_match(&text) =>
                            {
                                1.8
                            }
                            Kind::Deadline
                                if re!(r"\b(han|nop|bai|deadline|dl)\b").is_match(&text) =>
                            {
                                1.2
                            }
                            _ => 0.,
                        };
                        let q = cfit(x)
                            + 4.5 * item(x)
                            + if open(x) { 2.5 } else { 0. }
                            + bonus
                            + if kind_match(x) { 3. } else { 0. }
                            + 0.5 * fit_date(x, &all.old, pt)
                            - 0.05 * i as f64;
                        scored.push((q, x))
                    }
                    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
                    for (q, x) in scored.into_iter().take(4) {
                        add(card.clone(), base + q - 3., Some(x))
                    }
                    continue;
                }
            }
            _ => {
                let mut seen = HashMap::new();
                for &x in &pool {
                    let fits = match act {
                        OpenSubmit | SetDue => x.kind == Kind::Deadline,
                        MarkDone | MarkUndone => matches!(x.kind, Kind::Deadline | Kind::Task),
                        ChangeExam => x.kind == Kind::Exam,
                        _ => x.kind == Kind::Lesson,
                    };
                    if !fits {
                        continue;
                    }
                    let o = open(x);
                    let mut s = base + if o { 2.5 } else { 0. };
                    if matches!(act, OpenSubmit | SetDue | MarkDone | MarkUndone) {
                        let mut c = card.clone();
                        s += 4.5 * (item(x) * 1.35).min(1.) + 0.6 * cfit(x);
                        if item(x) < 0.2 && !o && best < 0.12 {
                            s -= 2.
                        }
                        if world.open.is_some() && !o && max_item < 0.35 {
                            s -= 2.
                        }
                        if act == SetDue {
                            c.date = all.old.last().and_then(|d| specific(d));
                            c.time = times.last().map(|x| x.1);
                            if c.date.is_none()
                                && let Some(m) = shift.filter(|m| m.abs() >= 1440)
                            {
                                c.date = Duration::try_days(m.div_euclid(1440))
                                    .and_then(|d| x.date.checked_add_signed(d))
                            }
                            if c.date.is_none() && c.time.is_none() {
                                s -= 2.5
                            }
                            if c.date.is_some_and(|d| d > x.date) {
                                s -= 1.5
                            }
                        } else if act != OpenSubmit && x.date < today {
                            s -= 1.
                        }
                        add(c, s, Some(x));
                        continue;
                    }
                    s += cfit(x);
                    if !o && best < 0.12 && days.is_empty() {
                        s -= if world.open.is_some() { 4. } else { 2. }
                    }
                    let count = seen.entry(&x.course).or_insert(0.);
                    let mut rank = *count;
                    *count += 1.;
                    if act == ChangeExam {
                        rank = 0.;
                        if kind.is_some() {
                            s += if kind_match(x) { 3. } else { -3. }
                        }
                    }
                    let dates = if act == CancelLesson {
                        std::slice::from_ref(&all)
                    } else {
                        &dr
                    };
                    for d in dates {
                        let mut b = s + d.score + fit_date(x, &d.old, pt);
                        if d.old.is_empty() && !o {
                            b -= 0.45
                                * if best >= 0.12 {
                                    rank
                                } else {
                                    (x.date - today).num_days() as f64 * 0.4
                                }
                        }
                        if act == CancelLesson {
                            add(card.clone(), b, Some(x));
                            continue;
                        }
                        for t in &tr {
                            for r in rr.iter().take(2) {
                                let (c, adjustment) = changed(act, x, d, t, r, shift, lasting);
                                add(c, b + adjustment, Some(x));
                            }
                        }
                    }
                }
                continue;
            }
        }
        add(card, base, None);
    }
    let group = |act| if act == MarkUndone { MarkDone } else { act };
    let mut maxima = vec![];
    for c in &choices {
        let key = group(c.card.act);
        let score = c.score - c.base;
        if let Some((_, m)) = maxima.iter_mut().find(|(a, _)| *a == key) {
            *m = f64::max(*m, score)
        } else {
            maxima.push((key, score))
        }
    }
    let vague = best < 0.12 && days.is_empty() && world.open.is_none() && max_item < 0.3;
    let mut cancelled = vec![];
    for c in &mut choices {
        let Some(x) = c.item else { continue };
        let act = c.card.act;
        let m = maxima.iter().find(|(a, _)| *a == group(act)).unwrap().1;
        c.score = c.base + (c.score - c.base - m) + 0.7 * (m - 1.).min(0.);
        if whole
            && act == CancelLesson
            && all.old.iter().any(|v| v.contains(&x.date))
            && (best < 0.12 || course(x) >= best - 0.12)
        {
            cancelled.push((c.score, x.id.clone()))
        }
        if c.card.blank.is_none() {
            c.card.blank = if vague && !(act == ChangeExam && kind.is_some()) {
                Some(Blank::Target)
            } else if let Some(blank) = c.card.change_missing() {
                Some(blank)
            } else if matches!(act, MarkDone | MarkUndone | SetDue | OpenSubmit)
                && item(x) < 0.2
                && best < 0.12
                && !open(x)
            {
                Some(Blank::Target)
            } else {
                None
            };
        }
    }
    if cancelled.len() > 1 {
        let mut card = Card::new(CancelLesson);
        let score = cancelled
            .iter()
            .map(|x| x.0)
            .fold(f64::NEG_INFINITY, f64::max)
            + 1.;
        card.targets = cancelled.into_iter().map(|x| x.1).collect();
        card.targets.sort();
        card.targets.dedup();
        if card.targets.len() > 1 {
            choices.push(Candidate {
                card,
                score,
                base: 0.,
                item: None,
            })
        }
    }
    readings(choices)
}

fn readings(mut choices: Vec<Candidate>) -> Vec<Card> {
    choices.sort_by(|a, b| b.score.total_cmp(&a.score));
    let Some(top) = choices.first().map(|c| c.score) else {
        return vec![];
    };
    let mut distinct: Vec<Candidate> = vec![];
    for c in choices {
        if !distinct.iter().any(|x| x.card == c.card) {
            distinct.push(c);
            if distinct.len() == 40 {
                break;
            }
        }
    }
    let total = distinct.iter().map(|c| (c.score - top).exp()).sum::<f64>();
    distinct
        .into_iter()
        .take(4)
        .map(|mut c| {
            c.card.p = ((c.score - top).exp() / total) as f32;
            c.card
        })
        .collect()
}

fn changed(
    act: Act,
    x: &Thing,
    d: &Role<Vec<NaiveDate>>,
    t: &Role<NaiveTime>,
    r: &Role<String>,
    shift: Option<i64>,
    lasting: bool,
) -> (Card, f64) {
    let mut c = Card::new(act);
    c.time = t.new.copied();
    c.date = d.new.and_then(|v| specific(v));
    c.room = r.new.cloned();
    c.lasting = lasting;
    let mut q = t.score + r.score;
    for &&v in &t.old {
        q += if Some(v) == x.start { 1.2 } else { -0.72 }
    }
    for v in &r.old {
        q += if v.replace(' ', "").contains(&flat(&x.room).replace(' ', "")) {
            1.2
        } else {
            -0.72
        }
    }
    if c.time.is_none()
        && let Some(m) = shift
        && let Some(start) = x.start
        && let Some(delta) = Duration::try_minutes(m)
        && let Some(then) = x.date.and_time(start).checked_add_signed(delta)
    {
        if m.abs() >= 1440 {
            c.date = c.date.or(Some(then.date()))
        } else {
            c.time = Some(then.time())
        }
    }
    if c.date == Some(x.date) {
        c.date = None
    }
    if c.time.is_some() && c.time == x.start {
        c.time = None;
        q -= 1.2
    }
    if c.change_missing().is_some() {
        q -= 2.5
    }

    (c, q)
}

struct Mentions {
    fix: Option<usize>,
    words: Vec<String>,
    text: String,
    rejected: Vec<bool>,
    days: Vec<Mention<Vec<NaiveDate>>>,
    times: Vec<Mention<NaiveTime>>,
    rooms: Vec<Mention<String>>,
}

fn mentions(
    words: &[String],
    flat_words: &[String],
    stops: &[usize],
    today: NaiveDate,
    tags: &Tags,
) -> Mentions {
    let fix = (1..words.len()).find(|&i| {
        matches!(words[i].as_str(), "nhầm" | "lộn" | "nham" | "lon")
            || matches!(
                (words[i - 1].as_str(), words[i].as_str()),
                ("xin", "lỗi" | "loi") | ("à", "không") | ("a", "khong") | ("ý", "là")
            )
    });
    let marked = words != flat_words;
    let mut f = flat_words.to_vec();
    // Unaccented “sang” can be a destination marker even in an accented sentence.
    for (i, w) in words.iter().enumerate() {
        if w == "sang"
            && (marked
                || flat_words.get(i + 1).is_some_and(|s| {
                    s.starts_with(|c: char| c.is_ascii_digit())
                        || matches!(
                            s.as_str(),
                            "mot"
                                | "hai"
                                | "ba"
                                | "bon"
                                | "nam"
                                | "sau"
                                | "bay"
                                | "tam"
                                | "chin"
                                | "muoi"
                        )
                }))
        {
            f[i] = "qua".into()
        }
    }
    let mut text = String::new();
    let mut pos = vec![];
    let mut rejected = vec![];
    for (i, w) in f.iter().enumerate() {
        if stops.contains(&i) {
            text.push_str(" ,")
        }
        if i > 0 {
            text.push(' ')
        }
        pos.push(text.len());
        text.push_str(w);
        let excluded = re!(
            r"(?:khong phai|k phai|ko phai|hong phai|thay vi|thay cho|khong con|k con|chu khong|chu)(?: la| o| luc| phong| ngay| hoc| thi)?$"
        );
        rejected.push(excluded.is_match(&f[i.saturating_sub(4)..i].join(" ")));
    }
    let tokens = |r: Range<usize>| {
        pos.partition_point(|&p| p < r.start)..pos.partition_point(|&p| p < r.end)
    };
    let mut days: Vec<_> = read::days(&text, today)
        .into_iter()
        .map(|(r, v)| (tokens(r), v))
        .collect();
    let mut times = vec![];
    for (r, v) in read::clocks(&text) {
        let unit = re!(r"gio|\dh|\d ?h\b|\dg|:|ruoi").is_match(&text[r.clone()]);
        let ix = tokens(r);
        if !unit && days.iter().any(|(d, _)| overlaps(&ix, d)) {
            continue;
        }
        let p = tags.prob(&ix, &["time", "ntime"]);
        if (unit && p > 0.05) || p > 0.4 {
            times.push((ix, v))
        }
    }
    let mut rooms: Vec<_> = re!(read::ROOM)
        .find_iter(&text)
        .map(|m| (tokens(m.range()), m.as_str().to_string()))
        .collect();
    for r in tags.spans("room").chain(tags.spans("nroom")) {
        if !rooms.iter().any(|(ix, _)| overlaps(ix, &r)) {
            rooms.push((r.clone(), f[r].join(" ")))
        }
    }
    if let Some(i) = fix {
        correct(&mut days, tags, i);
        correct(&mut times, tags, i);
        correct(&mut rooms, tags, i);
    }

    Mentions {
        fix,
        words: f,
        text,
        rejected,
        days,
        times,
        rooms,
    }
}
