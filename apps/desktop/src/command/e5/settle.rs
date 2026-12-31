// What the models read, made to agree with the sentence and the screen: "buổi này" is the thing
// the student has open, and after "à nhầm" only what is said last counts.
use super::super::{
    Kind, World, flat, matching,
    plan::{self, Step},
    read, refuse,
};
use super::{cards::effect, ranking, ranking::Reading};
use chrono::NaiveTime;
use serde_json::{Value, json};
use std::ops::Range;

const NAMES: [&str; 3] = ["course", "item", "label"];

pub(super) struct Said {
    words: Vec<String>,
    f: Vec<String>,
    marked: bool,
    // Where the student starts to say it again.
    fix: Option<usize>,
}

impl Said {
    pub(super) fn new(text: &str) -> Self {
        let (words, stops) = read::tokens(text);
        let f: Vec<_> = words.iter().map(|w| flat(w)).collect();
        let marked = !text.is_ascii();
        let at = |i: usize| f.get(i).map_or("", String::as_str);
        let again = (1..words.len()).find(|&i| {
            // "Mình nhớ sai rồi", "đính chính", "coi lại thì", "phải là".
            matches!(at(i), "sai" | "thieu")
                && matches!(at(i - 1), "nho" | "ghi" | "noi" | "viet" | "go" | "doc" | "nghe")
                || at(i) == "chinh" && at(i - 1) == "dinh"
                || at(i) == "lai" && matches!(at(i - 1), "coi" | "xem" | "nghe" | "tinh" | "nho")
                    && stops.iter().any(|&s| s < i && i - s < 5)
                || at(i) == "xac" && at(i - 1) == "chinh"
                || at(i) == "phai" && at(i + 1) == "la" && stops.contains(&i)
                // "In tờ rơi, a in poster" typed without marks; "ui 2 tiếng"; "thôi 6h đi".
                || stops.contains(&i)
                    && (at(i) == "a" && !marked || at(i) == "ui" || words[i] == "ấy" || at(i) == "ay" && !marked || at(i) == "sua" && matches!(at(i + 1), "xiu" | "chut" | "ti") || at(i) == "thoi" && i + 2 < f.len())
        });
        let fix = match (read::again(&words, &stops), again) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        // "Phòng C24, gk mới đúng" is said again from the comma on.
        let fix = fix.map(|i| match stops.iter().rev().find(|&&s| s < i && s > 0) {
            Some(&s) if at(i - 1) == "moi" && at(i) == "dung" || at(i) == "xac" => s,
            _ => i,
        });
        Self {
            words,
            f,
            marked,
            fix,
        }
    }
    // "À quên", "ủa" can also start another request.
    fn surely(&self) -> bool {
        self.fix.is_some_and(|i| {
            self.f[i - 1..self.f.len().min(i + 3)].iter().any(|w| {
                matches!(
                    w.as_str(),
                    "nham" | "lon" | "khong" | "loi" | "y" | "lai" | "sai" | "thieu" | "dinh"
                )
            })
        })
    }
    fn places(&self, value: &str) -> Vec<Range<usize>> {
        let v: Vec<_> = read::tokens(value).0.iter().map(|w| flat(w)).collect();
        if v.is_empty() {
            return vec![];
        }
        (0..(self.f.len() + 1).saturating_sub(v.len()))
            .filter(|&i| self.f[i..i + v.len()] == v)
            .map(|i| i..i + v.len())
            .collect()
    }
    fn before(&self, value: &str, fix: usize) -> bool {
        self.places(value).iter().any(|r| r.end <= fix)
    }
    fn after(&self, value: &str, fix: usize) -> bool {
        self.places(value).iter().any(|r| r.start >= fix)
    }
    // The hours of quiet time that still count, by their places in `f`.
    pub(super) fn last(
        &self,
        times: &[(Range<usize>, NaiveTime)],
    ) -> Vec<(Range<usize>, NaiveTime)> {
        let Some(fix) = self.fix else {
            return times.to_vec();
        };
        let at = self.f[..fix].join(" ").len();
        let (old, new): (Vec<_>, Vec<_>) = times.iter().cloned().partition(|t| t.0.start < at);
        match (&old[..], &new[..]) {
            (_, []) => old,
            // "Từ 10h tới 6h, sửa lại 6 rưỡi": the hour it is closest to.
            ([start, end], [one]) => {
                let far = |t: &(Range<usize>, NaiveTime)| {
                    let n = (t.1 - one.1).num_minutes().abs();
                    n.min(1440 - n)
                };
                if far(end) < far(start) {
                    vec![start.clone(), one.clone()]
                } else {
                    vec![one.clone(), end.clone()]
                }
            }
            _ => new,
        }
    }
    // What is said instead of a whole request: "mở tin tức, nhầm, mở lịch".
    pub(super) fn rest(&self) -> Option<String> {
        let rest = &self.words[self.fix? + 1..];
        (rest.len() > 1).then(|| rest.join(" "))
    }
    // What the student points at: "buổi này", "nó", "môn đang xem". Gives the kinds it can be.
    fn points(&self) -> Option<&'static [Kind]> {
        use Kind::*;
        for (i, w) in self.f.iter().enumerate() {
            let before = |n: usize| i.checked_sub(n).map_or("", |k| self.f[k].as_str());
            if matches!(w.as_str(), "xem" | "mo" | "coi" | "chon") && before(1) == "dang"
                || w == "no" && (!self.marked || self.words[i] == "nó")
            {
                return Some(&[Lesson, Exam, Deadline, Task]);
            }
            // "Bữa nay" is today; "buổi nay" typed without marks is this one.
            let this = self.words[i] == "này"
                || self.words[i] == "nay" && !self.marked && before(1) != "bua";
            if !this {
                continue;
            }
            let pair = format!("{} {}", before(2), before(1));
            let (kinds, long): (&'static [Kind], bool) = match (pair.as_str(), before(1)) {
                ("buoi thi" | "ca thi" | "mon thi" | "lich thi", _) => (&[Exam], true),
                ("buoi hoc" | "ca hoc" | "tiet hoc" | "lop hoc", _) => (&[Lesson], true),
                ("bai tap" | "bai nop" | "do an" | "bao cao" | "tieu luan" | "han nop", _) => {
                    (&[Deadline, Task], true)
                }
                (_, "buoi" | "tiet" | "ca" | "bua" | "lop" | "kip") => (&[Lesson, Exam], false),
                (_, "bai" | "deadline" | "dl" | "han" | "quiz" | "lab" | "viec" | "task") => {
                    (&[Deadline, Task], false)
                }
                (_, "cai" | "mon" | "muc" | "lich") => (&[Lesson, Exam, Deadline, Task], false),
                _ => continue,
            };
            // "Mấy bài này", "hai buổi này" are more than what is open.
            let many = matches!(
                before(if long { 3 } else { 2 }),
                "may" | "cac" | "nhung" | "het" | "ca" | "hai" | "ba" | "2" | "3" | "4"
            );
            if !many {
                return Some(kinds);
            }
        }
        None
    }
    // The kinds the other words leave, for a request that names nothing.
    fn fits(&self, kind: Kind) -> bool {
        let f = self.f.join(" ");
        let exam = self.words.iter().any(|w| w == "thi")
            && (self.marked || re!(r"\b(?:buoi|ca|lich|phong|gio|ngay|mon) thi\b").is_match(&f));
        let lesson = re!(r"\b(?:buoi|tiet|lop|ca hoc)\b").is_match(&f);
        let work = re!(r"\b(?:nop|deadline|dl|bai|quiz|lab|do an|bao cao|viec|task)\b");
        match kind {
            _ if !exam && !lesson && !work.is_match(&f) => true,
            Kind::Exam => exam || lesson,
            Kind::Lesson => lesson && !exam,
            _ => work.is_match(&f),
        }
    }
}

fn has(step: &Step, keys: &[&str]) -> bool {
    step.said.iter().any(|(k, _)| keys.contains(&k.as_str()))
}
fn asks(effects: &[Value]) -> bool {
    effects.iter().any(|v| v.get("ask").is_some())
}

// Within one step: "huỷ A, nhầm, B" was read as two names, or two times as one.
fn last_said(step: &mut Step, said: &Said, fix: usize) {
    for key in ["course", "item", "label", "when", "day", "time", "room"] {
        let all: Vec<_> = (0..step.said.len())
            .filter(|&i| step.said[i].0 == key)
            .collect();
        // A name written out in full is not in the sentence; the order still tells.
        if let [.., old, new] = all[..]
            && (said.after(&step.said[new].1, fix) || said.places(&step.said[new].1).is_empty())
            && (said.before(&step.said[old].1, fix) || said.places(&step.said[old].1).is_empty())
        {
            step.said.remove(old);
        }
    }
    for (key, value) in &mut step.said {
        if !matches!(key.as_str(), "when" | "day" | "time" | "before" | "room")
            || !said.places(value).is_empty()
        {
            continue;
        }
        let words: Vec<_> = value.split_whitespace().collect();
        let cut = (1..words.len()).find(|&i| {
            said.before(&words[..i].join(" "), fix) && said.after(&words[i..].join(" "), fix)
        });
        if let Some(i) = cut {
            let new = words[i..].join(" ");
            // "Hôm thứ năm, nhầm, ... hôm đó" is still that day.
            let that = re!(r"^(?:hom|bua|ngay|buoi)? ?(?:do|day|ay)$").is_match(&flat(&new));
            *value = if that { words[..i].join(" ") } else { new }
        }
    }
    // "Trước 30 phút, nói thiếu, phải là 3 tiếng" may be read with the new one as the old.
    let place = |step: &Step, key: &str| {
        let mut at = (0..step.said.len()).filter(|&i| step.said[i].0 == key);
        at.next().filter(|_| at.next().is_none())
    };
    let late = |v: &str| said.after(v, fix) && !said.before(v, fix);
    let early = |v: &str| said.before(v, fix) && !said.after(v, fix);
    let shift = if step.op == "remind" { "shift" } else { "old" };
    for (new, old) in [
        ("old", "before"),
        (shift, "before"),
        ("old", "room"),
        ("old", "time"),
        ("old", "day"),
        ("when", "day"),
    ] {
        if let (Some(a), Some(b)) = (place(step, new), place(step, old))
            && late(&step.said[a].1)
            && early(&step.said[b].1)
        {
            step.said[b].1 = step.said[a].1.clone();
            step.said.remove(a);
        }
    }
    // "Đổi phòng ngày 4/1, ghi sai ngày, ngày 11/1 mới đổi": another lesson, not a new day for it.
    if let (Some(a), Some(b)) = (place(step, "when"), place(step, "day"))
        && has(step, &["room", "time"])
        && !has(step, &["old"])
        && early(&step.said[a].1)
        && late(&step.said[b].1)
    {
        step.said[a].1 = step.said[b].1.clone();
        step.said.remove(b);
    }
    let gone = |(k, v): &(String, String)| k == "old" && said.before(v, fix);
    if step.said.iter().any(gone) {
        step.said.retain(|x| !gone(x));
        // "Nhắc trước 2h, à 6h": both are how long before.
        if step.op == "remind" && !has(step, &["before"]) {
            for (key, _) in step.said.iter_mut().filter(|(k, _)| k == "time") {
                *key = "before".into()
            }
        }
    }
}

// Two steps, the second one said instead of the first.
fn instead(a: &Step, b: &Step, sure: bool, world: &World) -> Option<Step> {
    let named = has(b, &["course", "item", "label", "title"]);
    let more = b.op == "set" && b.is("it") && a.op != "set";
    if a.op != b.op && !more {
        if !sure {
            return None;
        }
        if named || a.op == "add" {
            return Some(b.clone());
        }
    }
    let mut out = b.clone();
    if more {
        out.op = a.op.clone()
    }
    out.kind = b.kind.or(a.kind);
    out.flags.retain(|f| f != "it");
    let whole = has(b, &["course", "item"]);
    for (k, v) in &a.said {
        let replaced = has(b, &[k])
            || k == "old"
            || whole && NAMES.contains(&k.as_str())
            || a.op != b.op && !more && !NAMES.contains(&k.as_str()) && k != "when";
        if !replaced {
            out.said.push((k.clone(), v.clone()))
        }
    }
    // "Huỷ Lý thứ năm, nhầm, huỷ Hoá": Hoá may not be on that day.
    if asks(&plan::run(std::slice::from_ref(&out), world))
        && !asks(&plan::run(std::slice::from_ref(b), world))
    {
        return Some(b.clone());
    }
    Some(out)
}

fn corrected(steps: &mut Vec<Step>, said: &Said, world: &World) {
    let Some(fix) = said.fix else { return };
    for step in steps.iter_mut() {
        last_said(step, said, fix)
    }
    // "Từ nay về sau, à không, chỉ thứ tư này thôi".
    if said.f[fix..].iter().any(|w| w == "chi") {
        steps
            .iter_mut()
            .for_each(|s| s.flags.retain(|f| f != "onward"))
    }
    let side = |s: &Step, late: bool| {
        !s.said.is_empty()
            && s.said.iter().all(|(_, v)| {
                let places = said.places(v);
                places.is_empty() || places.iter().any(|r| (r.start >= fix) == late)
            })
    };
    // "..., à thêm Hoá nữa" adds to the request.
    let also = said.f[fix..]
        .iter()
        .any(|w| matches!(w.as_str(), "nua" | "them"));
    let sure = said.surely();
    if (also && !sure) || said.f.get(fix).is_some_and(|w| w == "quen") {
        return;
    }
    if let Some(i) = (1..steps.len()).find(|&i| side(&steps[i], true) && side(&steps[i - 1], false))
        && let Some(step) = instead(&steps[i - 1], &steps[i], sure, world)
    {
        steps[i - 1] = step;
        steps.remove(i);
    }
}

// "Từ 4h chiều 16/1 lên 4h chiều 15/1" with other hours than the calendar has: the name is enough.
fn named_only(steps: &mut [Step], world: &World) {
    if let [step] = steps
        && step.op == "set"
        && has(step, &["old"])
        && has(step, &["course", "item"])
        && has(step, &["day", "time", "room"])
        && asks(&plan::run(std::slice::from_ref(step), world))
    {
        let mut plain = step.clone();
        plain.said.retain(|(k, _)| k != "old" && k != "when");
        if !asks(&plan::run(std::slice::from_ref(&plain), world)) {
            *step = plain
        }
    }
    // "Xoá lịch đá banh ngày 9/1": lessons are called off, only own tasks are deleted.
    if let [step] = steps
        && step.op == "delete"
        && has(step, &["course"])
        && asks(&plan::run(std::slice::from_ref(step), world))
    {
        let mut off = step.clone();
        (off.op, off.kind) = ("off".into(), Some(Kind::Lesson));
        if !asks(&plan::run(std::slice::from_ref(&off), world)) {
            *step = off
        }
    }
}

// A request about what is on screen, when nothing else is named.
fn on_screen(steps: &mut [Step], said: &Said, world: &World) {
    let Some(t) = world.things.iter().find(|t| world.open == Some(&t.id)) else {
        return;
    };
    let Some(first) = steps.first() else { return };
    let kinds = said.points();
    if matches!(
        first.op.as_str(),
        "add" | "show" | "count" | "free" | "plan"
    ) || first
        .flags
        .iter()
        .any(|f| f != "it" && (kinds.is_none() || f != "onward" && f != "all"))
        || has(first, &["n"])
        || said.fix.is_some() && kinds.is_none()
    {
        return;
    }
    if !kinds.map_or_else(|| said.fits(t.kind), |k| k.contains(&t.kind)) {
        return;
    }
    let mut step = first.clone();
    // "Đồ án này" is no name; "Lab 5 này" is one, and then it has to be the one on screen.
    let bare = |v: &str| {
        let f = flat(v);
        let f = f.trim_end_matches(" nay");
        re!(r"^(?:(?:buoi|tiet|ca|bua|lop|mon|bai|viec|cai|muc|do|an|quiz|lab|bao|cao|tieu|luan|deadline|dl|han|nop|tap|hoc|thi|nay|no|dang|xem|mo|coi|chon|lich|link|file|submit|cho|cua|tu|tro|di|ve|sau|gio|luon)(?: |$))+$")
            .is_match(f)
    };
    step.said
        .retain(|(k, v)| !(matches!(k.as_str(), "course" | "item" | "when") && bare(v)));
    if step.op == "get-files" {
        let none = !has(&step, &["course"]) && matching::courses(&said.f, world).is_empty();
        if none && !t.course.is_empty() {
            step.said.push(("course".into(), t.course.clone()));
            steps[0] = step;
        }
        return;
    }
    if step.op == "open-submit" {
        if t.kind == Kind::Deadline && !has(&step, &["course", "item", "label", "when"]) {
            step.flags = vec!["it".into()];
            steps[0] = step;
        }
        return;
    }
    if kinds.is_none() {
        let named = has(&step, &["course", "item", "label", "when", "part"]);
        if named || !asks(&plan::run(std::slice::from_ref(first), world)) {
            return;
        }
    }
    // "Xoá buổi này" calls it off; "huỷ việc này" deletes it.
    match (step.op.as_str(), t.kind) {
        ("delete", Kind::Lesson) => step.op = "off".into(),
        ("off", Kind::Task) => step.op = "delete".into(),
        _ => {}
    }
    step.kind = Some(t.kind);
    step.flags.retain(|f| f != "all");
    if !step.is("it") {
        step.flags.push("it".into())
    }
    let works = |step: &Step| {
        let effects = plan::run(std::slice::from_ref(step), world);
        // Another detail may be missing, but not which thing.
        !effects.is_empty()
            // The later lessons of the same course come after the one on screen.
            && (step.is("onward") || effects.len() == 1)
            && (effects.iter().take(1)).all(|v| match v["ask"].as_str() {
                Some(what) => kinds.is_some() && what != "target",
                None => v["id"] == t.id && effect(v, world).is_ok(),
            })
    };
    if step.op == "set" && has(&step, &["when"]) && !has(&step, &["day"]) {
        // "Môn đang mở cho thi ngày 12/1": the day is where it goes.
        let mut moved = step.clone();
        for (key, _) in moved.said.iter_mut().filter(|(k, _)| k == "when") {
            *key = "day".into()
        }
        let done = |s: &Step| works(s) && !asks(&plan::run(std::slice::from_ref(s), world));
        if !done(&step) && done(&moved) {
            step = moved
        }
    }
    let work = matches!(t.kind, Kind::Deadline | Kind::Task);
    if works(&step) || step.op == "undone" && kinds.is_some() && work {
        steps[0] = step
    }
}

// Work can be handed in elsewhere, so the calendar may not know what "chưa xong" is about.
fn still_open(step: &Step, world: &World) -> Option<String> {
    if step.is("it") {
        return world.open.map(str::to_owned);
    }
    if !has(step, &["item"]) || step.is("all") {
        return None;
    }
    let query = Step {
        op: "show".into(),
        ..step.clone()
    };
    let shown = plan::run(&[query], world);
    let [id] = shown.first()?["show"].as_array()?.as_slice() else {
        return None;
    };
    let id = id.as_str()?;
    let t = world.things.iter().find(|t| t.id == id)?;
    matches!(t.kind, Kind::Deadline | Kind::Task).then(|| id.to_owned())
}

pub(super) fn settle(said: &Said, world: &World, readings: Vec<Reading>) -> Vec<Reading> {
    let mut out: Vec<(Vec<String>, Reading)> = vec![];
    for mut r in readings {
        let mut steps = r.steps.clone();
        for step in &mut steps {
            // "Chuyển phòng rồi" does not say which room.
            (step.said)
                .retain(|(k, v)| k != "room" || !matches!(flat(v).as_str(), "phong" | "phong hoc"))
        }
        // "Bỏ dấu hoàn thành" never deletes the work.
        if re!(r"\bdau (?:hoan|xong|tick|tich|da)\b").is_match(&said.f.join(" ")) {
            for step in steps.iter_mut().filter(|s| s.op == "delete") {
                step.op = "undone".into()
            }
        }
        corrected(&mut steps, said, world);
        named_only(&mut steps, world);
        on_screen(&mut steps, said, world);
        if steps != r.steps {
            r.effects = plan::run(&steps, world);
            r.steps = steps;
        }
        if let [step] = &r.steps[..]
            && step.op == "undone"
            && asks(&r.effects)
            && let Some(id) = still_open(step, world)
        {
            r.effects = vec![json!({"id": id, "done": false})]
        }
        let key = if r.effects.is_empty() {
            vec![format!("{:?}", r.steps)]
        } else {
            ranking::key(&r.effects)
        };
        match out.iter_mut().find(|(k, _)| *k == key) {
            Some((_, same)) => same.p += r.p,
            None => out.push((key, r)),
        }
    }
    out.sort_by(|a, b| b.1.p.total_cmp(&a.1.p));
    // "Bài này" was said, so a way that is about it goes before one that is about something else.
    if let Some(id) = world.open.filter(|_| said.points().is_some()) {
        let about = |r: &Reading| r.effects.first().is_some_and(|v| v["id"] == id);
        let elsewhere = |r: &Reading| !r.effects.is_empty() && !about(r) && !asks(&r.effects);
        if elsewhere(&out[0].1)
            && let Some(i) = out.iter().position(|(_, r)| r.p >= 0.05 && about(r))
            && !has(&out[0].1.steps[0], &["course", "title"])
        {
            let one = out.remove(i);
            out.insert(0, one);
            let rest: f64 = out[1..].iter().map(|(_, r)| r.p).sum();
            out[0].1.p = 1. - rest
        }
    }
    out.into_iter().map(|(_, r)| r).collect()
}

// Whether the sentence only asks, though it has the words of a request: "lớp mạng có dời không".
// "Dời giúp mình được không" is a request.
pub(in super::super) fn only_asks(text: &str) -> bool {
    let (words, stops) = read::tokens(text);
    let f = words.iter().map(|w| flat(w)).collect::<Vec<_>>().join(" ");
    const END: &str =
        r"(?: (?:v|vay|z|nhi|a|ta|the|ban|b|lumus|ha|day|do|troi|oi|trong|nua|ad|\?))*$";
    let count = |at: usize| f[..at].split_whitespace().count();
    // A request may come first: "dời Toán qua 3h, có trùng lịch không".
    let first = |at: usize| {
        let n = count(at);
        !refuse::acts(&words[..n]) && !stops.iter().any(|&s| s <= n && refuse::acts(&words[..s]))
    };
    if let Some(m) = re!(format!(
        r"\bco (?:\w+ )+(?:khong|ko|k|kh|hong|hok|hem){END}"
    ))
    .find(&f)
        && first(m.start())
        && !m.as_str().starts_with("co the ")
        && !re!(r"\b(?:duoc|dc|dk) (?:khong|ko|k|kh|hong|hok|hem)\b").is_match(m.as_str())
    {
        // "Cô" typed with its mark is the teacher.
        return words[count(m.start())] != "cô";
    }
    const ASKED: &str = r"(?:nao|may|sao|gi|bao nhieu|bao lau|khong|ko|hong|dau)";
    if re!(format!(
        r"^(?:\w+ ){{0,2}}(?:neu|lo|gia su) .*\b(?:thi|la|co)\b.*\b{ASKED}\b"
    ))
    .is_match(&f)
        && !re!(r"\b(?:nhac|bao) (?:minh|em|tui|toi|t|to)\b").is_match(&f)
    {
        return true;
    }
    let where_ = re!(format!(
        r"\b(?:nao|dau|may|bao nhieu|bao lau|la gi|lam sao|ra sao){END}"
    ));
    if where_
        .find(&f)
        .is_some_and(|m| !re!(r"\b(?:khong|ko|k|dung|chang|chua)\b").is_match(&f[..m.start()]))
    {
        return true;
    }
    // "Bấm hoàn tác thì lấy lại được không", "còn mở trang nộp được không", "qua chiều rồi hả".
    const YES: &str = r"(?:khong|ko|k|kh|hong|hok|hem)";
    if !re!(r"\b(?:giup|gium|dum|ho|nho|phien)\b").is_match(&f)
        && re!(format!(
            r"\bthi (?:\w+ )*(?:duoc|con|co) (?:\w+ )+{YES}{END}|\bcon (?:\w+ )+duoc {YES}{END}|\broi ha$"
        ))
        .is_match(&f)
    {
        return true;
    }
    re!(r"\bhay (?:la|chi|van|con)\b").is_match(&f)
        || re!(r"\bhay\b.*\b(?:v|vay|z|nhi|ta)$").is_match(&f)
        || re!(r"\b(?:tai|vi) sao\b|\bcho (?:\w+ )?hoi\b|\bhoi (?:chut|xiu|ti|la|nha)\b")
            .is_match(&f)
        || f.starts_with("lieu ")
        || (words.last()).is_some_and(|w| matches!(w.as_str(), "hả" | "hử" | "hở"))
}
