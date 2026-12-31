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
            let refused = |r: &Range<usize>| !r.is_empty() && rejected[r.start];
            let (a, b) = if refused(r) {
                (0.97, 0.03)
            } else if values.get(i + 1).is_some_and(|x| refused(&x.0)) {
                // "I62 chứ không phải I61"
                (0.1, 0.9)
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
    let after = |r: &Range<usize>| !r.is_empty() && r.start >= fix;
    // "Bỏ buổi thứ bảy này, à lộn, thứ bảy tuần sau" says the old day again.
    let old = |r: &Range<usize>| tags.prob(r, &["date", "time", "room"]) > 0.75;
    let again = values.iter().any(|(r, _)| after(r) && old(r))
        && values.iter().filter(|(r, _)| after(r)).count() * 2 >= values.len();
    if values.iter().any(|(r, _)| after(r)) {
        values.retain(|(r, _)| {
            !r.is_empty()
                && (r.start >= fix
                    || !again
                        && tags.prob(r, &["date", "time", "room"]) > 0.75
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
        spoken,
        rejected,
        days,
        times,
        rooms,
    } = mentions(words, stops, today, tags);
    let dr = roles(&days, tags, &rejected, "date", "ndate");
    let tr = roles(&times, tags, &rejected, "time", "ntime");
    let rr = roles(&rooms, tags, &rejected, "room", "nroom");
    let late = |r: &Range<usize>| fix.is_some_and(|i| !r.is_empty() && r.start >= i);
    let redone = days.iter().any(|x| late(&x.0));
    let all = Role {
        old: days
            .iter()
            .filter(|x| !redone || late(&x.0))
            .map(|x| &x.1)
            .collect(),
        new: None,
        score: 0.,
    };
    let shift = if re!(r"\b(?:qua|sang|den|xuong|toi) (?:hom|ngay) sau\b").is_match(&text) {
        Some(1440)
    } else {
        tags.spans("shift").last().and_then(|r| {
            let near = f[r.start.saturating_sub(2)..(r.end + 3).min(f.len())].join(" ");
            read::duration(&near, true).or_else(|| read::duration(&f[r].join(" "), true))
        })
    };
    let mut courses = matching::courses(&f, world);
    // A course inside the title of the work that is named says nothing more.
    let named = matching::items(&f, world).0;
    let of = |x: &&Thing| named.get(x.id.as_str()).copied().unwrap_or_default();
    if let Some(x) = (world.things.iter())
        .max_by(|a, b| of(a).total_cmp(&of(b)))
        .filter(|x| of(x) > 0.4)
    {
        let title = read::tokens(&flat(&x.name)).0;
        let sure = of(&x) >= 0.8;
        courses.retain(|c| {
            !(sure || c.score < 0.85) || !f[c.span.clone()].iter().all(|w| title.contains(w))
        });
    }
    // "Huỷ Lý, à nhầm, huỷ Hoá".
    if let Some(i) = fix.filter(|&i| courses.iter().any(|c| c.span.start >= i && c.score > 0.5)) {
        courses.retain(|c| c.span.start >= i)
    }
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
    // "Đổi lịch thi otomat": a word from the homework says the course too.
    if !unknown
        && cm.values().all(|&v| v < 0.12)
        && let Some(x) = (world.things.iter())
            .filter(|x| !x.course.is_empty() && of(x) >= 0.6)
            .max_by(|a, b| of(a).total_cmp(&of(b)))
    {
        cm.insert(x.course.as_str(), 0.6);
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
    // A task of the student's own is named, and no course: no lesson or exam is meant.
    let errand = (world.things.iter())
        .filter(|x| x.kind == Kind::Task)
        .map(&item)
        .fold(0., f64::max);
    // Already handed in or already off: another one is meant, unless this one is named.
    let past = |x: &Thing| match item(x) {
        v if v > 0.2 && v == max_item => 0.5,
        _ => 1.5,
    };
    let said = re!(r"\b(?:khong|k|ko|hong|hok) phai (?:la |thi )?(?:gk|ck|giua|cuoi|van dap)\b")
        .replace_all(&text, "");
    let kind = if re!(r"\bgiua (?:ky|ki)|\bgk\b|giua hoc (?:ky|ki)").is_match(&said) {
        Some('g')
    } else if re!(r"\bcuoi (?:ky|ki)|\bck\b").is_match(&said) {
        Some('c')
    } else if re!(r"\bvan dap\b").is_match(&said) {
        Some('v')
    } else {
        None
    };
    let kind_match = |x: &Thing| kind.is_some_and(|k| flat(&x.label).starts_with(k));
    let onward = re!(
        r"\btu gio|\btu nay|\btu (?:buoi|tuan|hom) |co dinh|(?:may|cac|nhung) (?:tuan|buoi) (?:toi|sau)|ve sau|tro di|luon luon|moi tuan|hang tuan|cac tuan|(?:doi|chuyen|nghi) han|ca (?:hoc )?(?:ky|ki)\b"
    );
    let lasting = tags.spans("onward").next().is_some()
        || onward.is_match(&text.replace("ky thi", "").replace("ki thi", ""));
    let once = re!(r"\bchi (?:mot |rieng |dung )?(?:buoi|tuan|lan|hom|bua)\b");
    let lasting = lasting && !fix.is_some_and(|i| once.is_match(&f[i..].join(" ")));
    let whole = re!(r"\b(het|ca ngay|tat ca|toan bo|ca hai|ca lop|sach)\b").is_match(&text);
    let period = re!(
        r"\b(sang|trua|chieu|toi) (?:nay|mai|thu|t\d|cn|chu nhat|mot)\b|(?:nay|mai|bua|buoi|tiet) (sang|chieu|toi)\b"
    );
    let pt = period
        .captures(&text)
        .and_then(|m| m.get(1).or(m.get(2)))
        .map(|m| m.as_str());
    let title = |label: &str| {
        let again = |r: &Range<usize>| fix.is_some_and(|i| r.start >= i);
        let late = tags.spans(label).any(|r| again(&r));
        let mut at: Vec<_> = tags
            .spans(label)
            .filter(|r| !late || again(r))
            .flatten()
            .collect();
        // "Cần file bảng phân phối, tìm trong Thống kê": a new clause with its own verb.
        if let Some(n) =
            (1..at.len()).find(|&n| stops.contains(&at[n]) && super::refuse::verb(&words[at[n]]))
        {
            at.truncate(n)
        }
        // "Trả sách 4h thứ bảy": the time is not part of the name.
        let spare = |i: usize| {
            let time =
                times.iter().any(|x| x.0.contains(&i)) || days.iter().any(|x| x.0.contains(&i));
            time || re!(r"^(?:luc|vao|file|bat|dau)$").is_match(&f[i])
                || re!(r"^(?:sang|trua|chieu|toi|dem|hom|bua)$").is_match(&f[i])
                    && days.iter().any(|x| x.0.start == i + 1)
        };
        // "Them viec di cho": what follows "việc" is the name, also when no word of it is known.
        if label == "title" && at.is_empty() {
            let named = |i: &usize| {
                matches!(f[i - 2].as_str(), "them" | "tao" | "ghi" | "note") && f[i - 1] == "viec"
            };
            at.extend((2..f.len()).find(named).filter(|&i| !spare(i)))
        }
        // "Mua thức ăn cho Mực": the rest of the name, up to a comma, a time or another request.
        while label == "title"
            && let Some(&last) = at.last()
            && let Some(next) = words.get(last + 1)
        {
            let i = last + 1;
            let whom = |w: &String| super::refuse::is(w, "mình tôi tui em t nhé nha bạn");
            let end = stops.contains(&i)
                || !matches!(tags.labels[i], "O" | "I-title" | "B-course" | "I-course")
                || spare(i)
                || super::refuse::verb(next) && next != "làm"
                || super::refuse::is(next, super::refuse::PARTICLES)
                || super::refuse::is(
                    next,
                    "rồi và còn với xong hạn trước sau giùm giúp dùm hộ sáng trưa chiều tối đêm hôm ngày thứ",
                )
                || next == "cho" && words.get(i + 1).is_none_or(|w| whom(w) && !spare(i + 1));
            if end {
                break;
            }
            at.push(i)
        }
        while at.len() > 1 && spare(at[at.len() - 1]) {
            at.pop();
        }
        while at.len() > 1 && spare(at[0]) {
            at.remove(0);
        }
        let s = (at.iter().map(|&i| words[i].as_str()))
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
                card.time = times.last().map(|(r, t)| {
                    // "Sáng mai chạy bộ lúc 6h15": the morning is said with the day.
                    let said = f[r.clone()].join(" ");
                    let guessed = t.hour() > 12 && !said.contains(&t.hour().to_string());
                    let named = re!(r"\b(sang|trua|chieu|toi|dem)\b").is_match(&said);
                    match pt {
                        Some("sang") if guessed && !named => *t - Duration::hours(12),
                        Some("toi") if !named && (7..12).contains(&t.hour()) => {
                            *t + Duration::hours(12)
                        }
                        _ => *t,
                    }
                });
                card.text = title("title");
            }
            QuietHours => {
                let lo: Vec<_> = (times.iter())
                    .filter(|(r, _)| tags.prob(r, &["time"]) > tags.prob(r, &["ntime"]))
                    .map(|x| x.1)
                    .collect();
                let said = |(r, t): &(Range<usize>, NaiveTime)| (*t, f[r.clone()].join(" "));
                let hi = times.iter().find(|x| !lo.contains(&x.1)).or(times.first());
                let end = times.iter().rfind(|x| {
                    hi.is_some_and(|h| h.1 != x.1) && (lo.contains(&x.1) || times.len() == 2)
                });
                if let Some((t, words)) = hi.map(said) {
                    let end = end.map(said);
                    let (from, until) =
                        read::night((t, &words), end.as_ref().map(|(t, w)| (*t, w.as_str())));
                    card.time = Some(from);
                    card.until = until;
                }
                card.blank = card.change_missing();
            }
            GetFiles | FindNews => {
                card.text = title(if act == GetFiles { "doc" } else { "topic" });
                if act == GetFiles {
                    card.course = cm
                        .iter()
                        .find(|&(_, v)| *v == best && best >= 0.12)
                        .map(|(&c, _)| c.to_owned());
                    let of = |x: &&Thing| open(x) || max_item >= 0.3 && item(x) == max_item;
                    if card.course.is_none() {
                        card.course = (world.things.iter())
                            .filter(|x| !x.course.is_empty())
                            .find(of)
                            .map(|x| x.course.clone())
                    }
                    if card.course.is_none() {
                        card.blank = Some(Blank::Target)
                    }
                }
            }
            RemindBefore => {
                let mut before: Vec<_> = tags.spans("before").collect();
                if let Some(fix) = fix.filter(|&i| before.last().is_some_and(|r| r.start >= i)) {
                    before.retain(|r| r.start >= fix)
                }
                // "Trước 20p, í 2 tiếng"
                let again = fix.and_then(|i| read::duration(&f[i..].join(" "), false));
                card.minutes = again
                    .or_else(|| {
                        before.into_iter().find_map(|mut r| {
                            // The tagger may start inside "bốn mươi lăm phút".
                            while r.start > 0 && read::number(&f[r.start - 1]) {
                                r.start -= 1
                            }
                            read::duration(&f[r].join(" "), false)
                        })
                    })
                    .or_else(|| read::duration(&spoken, false))
                    .and_then(|v| v.try_into().ok());
                card.blank = card.change_missing();
                // "Mọi deadline" is not only the one on screen.
                let every = re!(r"\b(moi|tat ca|toan bo|cac|may|nhung|het)\b").is_match(&text);
                if best >= 0.12
                    || max_item >= 0.35
                    || world.open.is_some() && !every
                    || kind.is_some()
                {
                    let mut targets: Vec<_> = world.things.iter().collect();
                    targets.sort_by_key(|x| x.date);
                    let mut scored = vec![];
                    // "Thì" is not "thi".
                    let exam = re!(r"\b(kiem tra|van dap)\b").is_match(&text)
                        || words.iter().any(|w| w == "thi");
                    // Of the same course, the next one is likeliest.
                    let mut seen = HashMap::new();
                    for x in targets {
                        if !available(x, world) {
                            continue;
                        }
                        let count = seen.entry((&x.course, x.kind)).or_insert(0);
                        let i = *count;
                        *count += 1;
                        let bonus = match x.kind {
                            Kind::Exam if exam => 3.,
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
                            - if x.done { past(x) } else { 0. }
                            - 0.15 * f64::from(i)
                            - 0.004 * (x.date - today).num_days() as f64;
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
                        OpenSubmit => x.kind == Kind::Deadline,
                        Delete => x.kind == Kind::Task,
                        SetDue | MarkDone | MarkUndone => {
                            matches!(x.kind, Kind::Deadline | Kind::Task)
                        }
                        ChangeExam => x.kind == Kind::Exam,
                        _ => x.kind == Kind::Lesson,
                    };
                    if !fits {
                        continue;
                    }
                    let o = open(x);
                    let mut s = base + if o { 2.5 } else { 0. };
                    if x.done != (act == MarkUndone) && !o && act != Delete {
                        s -= past(x)
                    }
                    // The student's own tasks have a day and an hour to be told apart by, as lessons do.
                    let own = x.kind == Kind::Task && matches!(act, SetDue | Delete);
                    if matches!(act, OpenSubmit | SetDue | MarkDone | MarkUndone) && !own {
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
                            if c.date == Some(x.date) && c.time.is_some() {
                                c.date = None
                            }
                            if c.date.is_none() && c.time.is_none() {
                                s -= 2.5
                            }
                            if x.kind == Kind::Deadline && c.date.is_some_and(|d| d > x.date) {
                                s -= 1.5
                            }
                        } else if act != OpenSubmit && x.date < today {
                            s -= 1.
                        }
                        add(c, s, Some(x));
                        continue;
                    }
                    if own {
                        s += 4.5 * (item(x) * 1.35).min(1.) + 0.6 * cfit(x);
                        if item(x) < 0.2 && !o {
                            s -= 2.
                        }
                    } else {
                        s += cfit(x);
                        if best < 0.12 && errand >= 0.45 && !o {
                            s -= 5. * errand
                        }
                    }
                    if !own && !o && best < 0.12 && days.is_empty() {
                        s -= if world.open.is_some() { 4. } else { 2. }
                    }
                    // Of things with the same name, the next one is likeliest.
                    let count = seen
                        .entry(if own { &x.name } else { &x.course })
                        .or_insert(0.);
                    let mut rank = *count;
                    *count += 1.;
                    if act == ChangeExam {
                        rank = 0.;
                        if kind.is_some() {
                            s += if kind_match(x) { 3. } else { -3. }
                        }
                    }
                    let gone = matches!(act, CancelLesson | Delete);
                    let dates = if gone {
                        std::slice::from_ref(&all)
                    } else {
                        &dr
                    };
                    for d in dates {
                        let mut b = s + d.score + fit_date(x, &d.old, pt);
                        if d.old.is_empty() && !o {
                            b -= 0.45
                                * if best >= 0.12 || own {
                                    rank
                                } else {
                                    (x.date - today).num_days() as f64 * 0.4
                                }
                        }
                        if gone {
                            // A time that is not this lesson's own speaks for a new time.
                            for t in times.iter().filter(|t| Some(t.1) != x.start) {
                                let within = x.end.is_some_and(|e| x.start <= Some(t.1) && t.1 < e);
                                b -= if within { 0.3 } else { 1.8 }
                            }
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
        let same = best >= 0.12 && course(x) >= best - 0.12;
        let from = all.old.first().and_then(|d| d.first());
        // "Từ tuần sau nghỉ hẳn": every lesson of that course from then on.
        let on = lasting && same && from.is_none_or(|d| x.date >= *d);
        let day = whole && all.old.iter().any(|v| v.contains(&x.date)) && (best < 0.12 || same);
        if act == CancelLesson && (on || day && !lasting) {
            cancelled.push((c.score, x.id.clone()))
        }
        if c.card.blank.is_none() {
            let sole = world
                .things
                .iter()
                .filter(|x| available(x, world) && kind_match(x))
                .count()
                == 1;
            c.card.blank = if vague
                && !(kind.is_some() && (act == ChangeExam || act == RemindBefore && sole))
            {
                Some(Blank::Target)
            } else if let Some(blank) = c.card.change_missing() {
                Some(blank)
            } else if matches!(act, MarkDone | MarkUndone | SetDue | Delete | OpenSubmit)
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
    c.lasting = lasting;
    let mut q = t.score + r.score;
    // A task has no room, so one that is said means a lesson or an exam.
    if act != Act::SetDue {
        c.room = r.new.map(|r| read::room(r))
    } else if r.new.is_some() || !r.old.is_empty() {
        q -= 4.
    }
    for &&v in &t.old {
        q += if Some(v) == x.start { 1.2 } else { -1.5 }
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
    // The same for reading times.
    spoken: String,
    rejected: Vec<bool>,
    days: Vec<Mention<Vec<NaiveDate>>>,
    times: Vec<Mention<NaiveTime>>,
    rooms: Vec<Mention<String>>,
}

fn mentions(words: &[String], stops: &[usize], today: NaiveDate, tags: &Tags) -> Mentions {
    let fix = read::again(words, stops);
    let (f, clock) = read::settle(words);
    let (mut text, mut spoken) = (String::new(), String::new());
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
        spoken.push_str(if stops.contains(&i) {
            " , "
        } else if i > 0 {
            " "
        } else {
            ""
        });
        spoken.push_str(&clock[i]);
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
    for (r, v) in read::clocks(&spoken) {
        let unit = re!(r"gio|\dh|\d ?h\b|\dg|:|ruoi").is_match(&text[r.clone()]);
        let ix = tokens(r);
        if !unit && days.iter().any(|(d, _)| overlaps(&ix, d)) {
            continue;
        }
        let p = tags.prob(&ix, &["time", "ntime"]);
        let long = tags.prob(&ix, &["before", "shift"]) > 0.3;
        if (unit && (p > 0.05 || !long)) || p > 0.4 {
            times.push((ix, v))
        }
    }
    let mut rooms: Vec<_> = read::rooms(&text)
        .into_iter()
        .map(|(r, v)| (tokens(r), v))
        .collect();
    for r in tags.spans("room").chain(tags.spans("nroom")) {
        if !rooms.iter().any(|(ix, _)| overlaps(ix, &r)) {
            rooms.push((r.clone(), f[r].join(" ")))
        }
    }
    if let Some(i) = fix {
        correct(&mut days, tags, i);
        // "Từ 10 giờ tới 6 giờ, à 6 rưỡi" changes the nearer one.
        let far = |a: NaiveTime, b: NaiveTime| {
            (a - b)
                .num_minutes()
                .abs()
                .min(1440 - (a - b).num_minutes().abs())
        };
        match &times[..] {
            [a, b, c]
                if b.0.end <= i
                    && c.0.start >= i
                    && b.0.start == a.0.end + 1
                    && matches!(f[a.0.end].as_str(), "toi" | "den" | "qua") =>
            {
                let gone = usize::from(far(b.1, c.1) <= far(a.1, c.1));
                times.remove(gone);
            }
            _ => correct(&mut times, tags, i),
        }
        correct(&mut rooms, tags, i);
    }

    Mentions {
        fix,
        words: f,
        text,
        spoken,
        rejected,
        days,
        times,
        rooms,
    }
}
