use super::super::{
    Act, Blank, Card, Kind, Reply, Way, World, ask, flat, matching,
    plan::{self, Step},
    read, refuse,
};
use super::{
    ReadError, ReadResult,
    ranking::{self, Reading},
    settle::{self, Said},
};
use serde_json::Value;

fn field<'a>(step: &'a Step, key: &str) -> Option<&'a str> {
    step.said
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}
fn basic(step: &Step, world: &World, text: &str) -> Option<Card> {
    let act = Act::from_label(&step.op.replace('-', "_"))?;
    let mut c = Card::new(act);
    match act {
        Act::QuietHours => {
            let (_, f) = read::settle(&read::tokens(text).0);
            let times = Said::new(text).last(&read::clocks(&f.join(" ")));
            let joined = f.join(" ");
            let detail = |(range, t): &(std::ops::Range<usize>, chrono::NaiveTime)| {
                (*t, &joined[range.clone()])
            };
            if let Some(start) = times.first() {
                (c.time, c.until) = {
                    let (a, b) = read::night(detail(start), times.get(1).map(detail));
                    (Some(a), b)
                };
            }
            c.blank = c.change_missing();
        }
        Act::GetFiles | Act::FindNews => {
            c.text =
                field(step, if act == Act::GetFiles { "doc" } else { "topic" }).map(str::to_owned);
            if act == Act::GetFiles {
                let words = read::tokens(&flat(field(step, "course").unwrap_or(text))).0;
                c.course = matching::courses(&words, world)
                    .into_iter()
                    .max_by(|a, b| a.score.total_cmp(&b.score))
                    .map(|m| m.name.into());
                if c.course.is_none() {
                    c.blank = Some(Blank::Target)
                }
            }
        }
        Act::OpenSubmit => {
            let mut query = step.clone();
            query.op = "show".into();
            query.kind = Some(Kind::Deadline);
            let out = super::super::plan::run(&[query], world);
            let ids = out.first().and_then(|v| v["show"].as_array());
            if let Some([id]) = ids.map(Vec::as_slice) {
                c.targets.push(id.as_str()?.into())
            } else {
                c.blank = Some(Blank::Target)
            }
        }
        Act::Open(_) | Act::Theme(_) | Act::Undo => {}
        _ => return None,
    }
    Some(c)
}
fn minutes(v: &Value) -> ReadResult<Option<u32>> {
    if v.is_null() {
        return Ok(None);
    }
    v.as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .filter(|n| (5..=10080).contains(n))
        .map(Some)
        .ok_or(ReadError::Unsupported)
}
fn change_act(kind: Kind) -> Act {
    match kind {
        Kind::Lesson => Act::MoveLesson,
        Kind::Exam => Act::ChangeExam,
        _ => Act::SetDue,
    }
}

pub(super) fn effect(v: &Value, world: &World) -> ReadResult<Vec<Card>> {
    if let Some(new) = v.get("new") {
        let mut c = Card::new(Act::AddTask);
        c.text = Some(new["title"].as_str().ok_or(ReadError::Invalid)?.into());

        c.date = serde_json::from_value(new["date"].clone()).map_err(|_| ReadError::Invalid)?;
        c.time = serde_json::from_value(new["time"].clone()).map_err(|_| ReadError::Invalid)?;
        c.minutes = minutes(&new["remind"])?;
        if c.date.is_none() {
            c.blank = Some(Blank::Date)
        }
        return Ok(vec![c]);
    }
    let id = v["id"].as_str().ok_or(ReadError::Unsupported)?;
    let x = world
        .things
        .iter()
        .find(|x| x.id == id)
        .ok_or(ReadError::Invalid)?;
    let mut cards = vec![];
    let target = |act| {
        let mut c = Card::new(act);
        c.targets.push(id.to_owned());
        c
    };
    if v["delete"] == true {
        if x.kind != Kind::Task || v.as_object().is_none_or(|o| o.len() != 2) {
            return Err(ReadError::Unsupported);
        }
        return Ok(vec![target(Act::Delete)]);
    }
    if let Some(off) = v["off"].as_bool() {
        if x.kind != Kind::Lesson || !off {
            return Err(ReadError::Unsupported);
        }
        cards.push(target(Act::CancelLesson))
    }
    if v.get("time").is_some() || v.get("date").is_some() || v.get("room").is_some() {
        let mut c = target(change_act(x.kind));
        c.date = serde_json::from_value(v["date"].clone()).map_err(|_| ReadError::Invalid)?;
        c.time = serde_json::from_value(v["time"].clone()).map_err(|_| ReadError::Invalid)?;
        c.room = v["room"].as_str().map(str::to_owned);
        if c.act == Act::SetDue && c.room.is_some() {
            return Err(ReadError::Unsupported);
        }
        cards.push(c)
    }
    if let Some(done) = v["done"].as_bool() {
        if !matches!(x.kind, Kind::Task | Kind::Deadline) {
            return Err(ReadError::Invalid);
        }
        cards.push(target(if done { Act::MarkDone } else { Act::MarkUndone }))
    }
    if let Some(n) = minutes(&v["remind"])? {
        let mut c = target(Act::RemindBefore);
        c.minutes = Some(n);
        cards.push(c)
    }
    if cards.is_empty() {
        return Err(ReadError::Unsupported);
    }
    Ok(cards)
}

fn clarify(step: &Step, what: &str, world: &World) -> ReadResult<Card> {
    let act = match step.op.as_str() {
        "off" => Act::CancelLesson,
        "set" => change_act(step.kind.unwrap_or(Kind::Lesson)),
        "remind" => Act::RemindBefore,
        "done" => Act::MarkDone,
        "undone" => Act::MarkUndone,
        "delete" => Act::Delete,
        "add" => Act::AddTask,
        _ => return Err(ReadError::Unsupported),
    };
    let mut c = Card::new(act);
    // The planner emits a single question. Carry the other slots through the
    // user's reply instead of constructing a blank edit with default values.
    if let Some(time) = field(step, "time") {
        c.time = plan::clock(time, field(step, "part").or(field(step, "day")));
    }
    if let Some(day) = field(step, "day") {
        c.date = read::days(&flat(day), world.now.date())
            .first()
            .and_then(|(_, days)| days.first().copied());
    }
    c.room = field(step, "room").map(|v| plan::place(v, world));
    c.minutes = field(step, "before")
        .and_then(plan::amount)
        .and_then(|n| u32::try_from(n).ok());
    if act == Act::AddTask {
        c.text = Some(field(step, "title").ok_or(ReadError::Unsupported)?.into());
    } else if what != "target" {
        let mut query = step.clone();
        query.op = "show".into();
        let shown = super::super::plan::run(&[query], world);
        if let Some([id]) = shown
            .first()
            .and_then(|v| v["show"].as_array())
            .map(Vec::as_slice)
        {
            c.targets
                .push(id.as_str().ok_or(ReadError::Invalid)?.into());
        }
    }
    c.blank = Some(if act != Act::AddTask && c.targets.is_empty() {
        Blank::Target
    } else if what == "day" {
        Blank::Date
    } else if what == "time" {
        Blank::Time
    } else {
        Blank::Change
    });
    Ok(c)
}

fn to_way(r: &Reading, world: &World, text: &str) -> ReadResult<Way> {
    let mut cards: Vec<Card> = vec![];
    if r.effects.is_empty() {
        for s in &r.steps {
            cards.push(basic(s, world, text).ok_or(ReadError::Unsupported)?)
        }
    }
    let group = r.steps.len() == 1 && r.steps[0].flags.iter().any(|f| f == "all" || f == "onward");
    for v in &r.effects {
        if let Some(what) = v["ask"].as_str() {
            if r.steps.len() != 1 {
                return Err(ReadError::Unsupported);
            }
            cards.push(clarify(&r.steps[0], what, world)?);
            continue;
        }
        for mut c in effect(v, world)? {
            if c.act == Act::AddTask
                && let Some(title) = &c.text
                && let Some(original) = r
                    .steps
                    .iter()
                    .filter_map(|s| field(s, "title"))
                    .find(|s| s.to_lowercase() == title.to_lowercase())
            {
                c.text = Some(original.into())
            }
            // An unqualified weekday in the existing editor is the next such day.
            if r.steps.len() == 1
                && c.act == Act::MoveLesson
                && let Some(day) = field(&r.steps[0], "day")
                && !flat(day).contains("tuan")
                && let Some((_, dates)) = read::days(&flat(day), world.now.date()).first()
                && let [d] = dates[..]
                && c.date == d.checked_add_days(chrono::Days::new(7))
            {
                c.date = Some(d)
            }
            if group
                && !c.targets.is_empty()
                && let Some(last) = cards.last_mut()
                && (Card {
                    targets: vec![],
                    ..last.clone()
                }) == (Card {
                    targets: vec![],
                    ..c.clone()
                })
            {
                last.targets.extend(c.targets)
            } else {
                cards.push(c)
            }
        }
    }
    if r.steps
        .iter()
        .any(|s| s.flags.iter().any(|f| f == "onward"))
    {
        // A finite expansion of the visible calendar would stop after 35 days.
        // The editor can persist one recurring lesson series, starting at its first occurrence.
        let [card] = cards.as_mut_slice() else {
            return Err(ReadError::Unsupported);
        };
        if r.steps.len() != 1 || card.act != Act::MoveLesson || card.blank.is_some() {
            return Err(ReadError::Unsupported);
        }
        let mut occurrences = world.things.iter().filter(|t| card.targets.contains(&t.id));
        let first = occurrences
            .clone()
            .min_by_key(|t| (t.date, t.start))
            .ok_or(ReadError::Invalid)?;
        let same_series = |t: &super::super::Thing| {
            t.course == first.course
                && t.start == first.start
                && t.id.rsplit_once('|').map(|(key, _)| key)
                    == first.id.rsplit_once('|').map(|(key, _)| key)
        };
        if !occurrences.all(same_series) {
            return Err(ReadError::Unsupported);
        }
        card.targets = vec![first.id.clone()];
        card.lasting = true;
    }
    if cards.is_empty() {
        return Err(ReadError::Unsupported);
    }
    for c in &mut cards {
        c.p = 1.
    }
    Ok(Way { cards, p: r.p })
}

// Hỏi Lumus answers in place: "lịch thi" and "tin học phí" need no other page when it knows the
// topic, and a question about a change gets no card. Documents can only be shown on their page.
fn only_wants_to_know(text: &str, world: &World, best: &Reading) -> bool {
    let kind = || crate::intelligence::query_kind(text);
    let going =
        re!(r"\b(?:mo|vao|vo|dua|nhay|ghe|quay|tab|trang|man hinh|chuyen (?:qua|sang|toi|den))\b");
    if let [step] = &best.steps[..]
        && let Some(topics) = match step.op.as_str() {
            "find-news" | "open-news" => Some("news inbox"),
            "open-exams" => Some("exams"),
            "open-deadlines" => Some("open submitted draft group"),
            "open-today" | "open-calendar" => Some("lessons schedule free"),
            "open-settings" | "open-courses" | "get-files" => Some(""),
            _ => None,
        }
    {
        return !going.is_match(&flat(text)) && topics.split(' ').any(|t| t == kind());
    }
    ask::asks(text, world)
}
const FAILED: &str = "Chưa đọc được câu lệnh. Lịch của bạn vẫn giữ nguyên.";
pub(in super::super) fn understand(text: &str, world: &World, hush: bool) -> Reply {
    let readings = match ranking::read(text, world) {
        Ok(v) => v,
        Err(ReadError::TooLong) => {
            return Reply::Problem("Câu hơi dài. Bạn tách thành vài câu ngắn hơn nhé.");
        }
        Err(ReadError::Unsupported) => {
            return Reply::Problem("Bạn tách thành vài câu ngắn hơn nhé.");
        }
        Err(_) => return Reply::Problem(FAILED),
    };
    if hush {
        let step = Step {
            op: "quiet-hours".into(),
            ..Step::default()
        };
        if let Some(mut c) = basic(&step, world, text)
            && c.time.is_some()
        {
            c.p = 1.;
            return Reply::Cards(vec![vec![c]]);
        }
        return Reply::Nothing;
    }
    let said = Said::new(text);
    let mut readings = settle::settle(&said, world, readings);
    // These have no details to compare, so what is said last is read on its own.
    let place = |r: &Reading| matches!(&r.steps[..], [s] if s.op.starts_with("open-") && s.op != "open-submit" || s.op.starts_with("theme"));
    if place(&readings[0])
        && let Some(Ok(again)) = said.rest().map(|rest| ranking::read(&rest, world))
        && again.first().is_some_and(place)
    {
        readings = again
    }
    let best = &readings[0];
    if only_wants_to_know(text, world, best) {
        return Reply::Nothing;
    }
    // Undo bypasses ordinary previews. It must be explicitly requested on its own.
    // "Hoàn tác được không?" may only ask whether there is such a thing.
    if best.steps.iter().any(|s| s.op == "undo")
        && re!(r"\b(?:duoc|dc|dk) (?:khong|ko|k|kh|hong|hok|hem|hk|chu)\b").is_match(&flat(text))
        && !re!(r"\b(?:giup|gium|dum|ho|cho (?:minh|em|tui|toi|t))\b").is_match(&flat(text))
    {
        return Reply::Nothing;
    }
    if best.steps.iter().any(|s| s.op == "undo")
        && (best.steps.len() != 1
            || !re!(r"\b(?:undo|hoan tac|tra (?:lai|ve) nhu cu|quay lai nhu cu|khoi phuc)\b")
                .is_match(&flat(text)))
    {
        return Reply::Problem("Bạn muốn hoàn tác thay đổi vừa rồi? Hãy nhập “hoàn tác”.");
    }
    let changes = |s: &Step| {
        matches!(
            s.op.as_str(),
            "set" | "off" | "on" | "done" | "undone" | "delete" | "remind" | "quiet-hours"
        )
    };
    if best.steps.iter().any(changes) && settle::only_asks(text) {
        return Reply::Nothing;
    }
    if let Some(reply) = explicit(text, world, best) {
        return reply;
    }
    let writes = best
        .steps
        .iter()
        .filter(|s| {
            matches!(
                s.op.as_str(),
                "set" | "off" | "on" | "add" | "done" | "undone" | "delete" | "remind"
            )
        })
        .count();
    if writes > 0 && writes != best.steps.len() {
        return Reply::Problem("Mình chưa hiểu đủ các bước. Bạn tách thành từng yêu cầu nhé.");
    }
    if best.steps.iter().any(|s| {
        matches!(
            s.op.as_str(),
            "none" | "cannot" | "show" | "count" | "free" | "plan"
        )
    }) {
        return Reply::Nothing;
    }
    let Ok(first) = to_way(best, world, text) else {
        return Reply::Problem("Mình chưa hiểu đủ các bước. Bạn nói rõ việc và thời gian nhé.");
    };
    // "Giờ thi Toán" says neither what to change nor to change it.
    if first
        .cards
        .iter()
        .any(|c| c.change_missing() == Some(Blank::Change))
        && !refuse::acts(&read::tokens(text).0)
    {
        return Reply::Nothing;
    }
    let n = ranking::visible(&readings.iter().map(|r| r.p).collect::<Vec<_>>());
    let mut ways = vec![first];
    if ways[0].cards.iter().all(|c| c.blank.is_none()) {
        for r in &readings[1..n] {
            if let Ok(way) = to_way(r, world, text)
                && way.cards.iter().all(|c| c.blank.is_none())
                && !ways.iter().any(|w| w.cards == way.cards)
            {
                ways.push(way)
            }
        }
    }
    if ways.len() > 1 {
        return Reply::Ways(ways);
    }
    Reply::Cards(ways.remove(0).cards.into_iter().map(|c| vec![c]).collect())
}

// Keep explicit object names intact. A number in a title is not part of the
// reminder interval. Require a unique exact match, including the accents folded.
fn explicit(text: &str, w: &World, best: &Reading) -> Option<Reply> {
    let f = flat(text);
    let words = read::tokens(&f).0;
    let request = flat(&words.join(" "));
    let one = |mut c: Card| {
        c.p = 1.;
        Some(Reply::Cards(vec![vec![c]]))
    };
    if let Some(rest) =
        re!(r"^(?:nhac|bao)(?: (?:minh|em|tui|toi))? truoc (.+)$").captures(&request)
    {
        let matches: Vec<_> = w
            .things
            .iter()
            .filter(|t| matches!(t.kind, Kind::Task | Kind::Deadline))
            .filter_map(|t| {
                let name = flat(&read::tokens(&flat(&t.name)).0.join(" "));
                let rest = rest[1].strip_prefix(&name)?.strip_prefix(' ')?;
                if !re!(r"^[0-9]+ (?:gio|tieng|phut|ngay)$").is_match(rest) {
                    return None;
                }
                Some((t, read::minutes(rest)?))
            })
            .collect();
        if let [(t, n)] = matches[..] {
            let mut c = Card::new(Act::RemindBefore);
            c.targets.push(t.id.clone());
            c.minutes = Some(n);
            return one(c);
        }
    }
    let [step] = best.steps.as_slice() else {
        return None;
    };
    // A short follow-up refers to the item on screen, even when its date is past.
    if let Some(t) = w.things.iter().find(|t| w.open == Some(t.id.as_str())) {
        let task = matches!(t.kind, Kind::Task | Kind::Deadline);
        let act = match request.as_str() {
            "xong roi" | "da xong" | "da nop" | "nop roi" if task => Some(Act::MarkDone),
            "chua xong" | "chua nop" if task => Some(Act::MarkUndone),
            _ => None,
        };
        if let Some(act) = act {
            let mut c = Card::new(act);
            c.targets.push(t.id.clone());
            return one(c);
        }
    }
    // An explicit undo of completion is meaningful even when the local completion
    // flag has not caught up. Only resolve a unique named item, never a whole group.
    let undone = !re!(r"\b(?:da xong|xong roi|nop roi)\b").is_match(&request)
        && re!(r"\b(?:chua (?:lam|nop|xong)|bo (?:tick|danh dau))\b").is_match(&request);
    let remind = step.op == "remind" && request.contains("truoc ");
    if (undone && matches!(step.op.as_str(), "undone" | "done" | "none" | "cannot") || remind)
        && !step.flags.iter().any(|f| f == "all")
        && !re!(r"\b(?:roi nhac|va|tru|tat ca|het|moi)\b").is_match(&request)
    {
        let name = request
            .split_once(" truoc ")
            .map_or(request.as_str(), |(s, _)| s);
        let (hits, _) = matching::items(&read::tokens(name).0, w);
        let mut named = hits.into_iter().filter(|(_, score)| *score >= 0.6);
        if let (Some((id, _)), None) = (named.next(), named.next()) {
            let mut c = Card::new(if remind {
                Act::RemindBefore
            } else {
                Act::MarkUndone
            });
            if remind {
                c.minutes = Some(read::minutes(request.rsplit_once("truoc ")?.1)?);
            }
            c.targets.push(id.into());
            return one(c);
        }
    }
    if step.op == "remind"
        && re!(r"\b(?:moi|tat ca) (?:deadline|han nop)\b").is_match(&request)
        && field(step, "course").is_none()
        && field(step, "when").is_none()
        && field(step, "item").is_none()
    {
        let mut c = Card::new(Act::RemindBefore);
        c.minutes = read::duration(&request, false).and_then(|n| u32::try_from(n).ok());
        c.blank = c.change_missing();
        return one(c);
    }
    if let Some(head) =
        re!(r"^(?:doi|doi lich|chuyen) (.+) (?:sang|qua) ((?:thu [a-z0-9]+|chu nhat|t[2-7]|cn))$")
            .captures(&request)
    {
        let date = *read::days(&head[2], w.now.date()).first()?.1.first()?;
        let found: Vec<_> = w
            .things
            .iter()
            .filter(|t| t.kind == Kind::Lesson && flat(&t.name) == head[1])
            .collect();
        if let [t] = found[..] {
            let mut c = Card::new(Act::MoveLesson);
            c.date = Some(date);
            c.targets.push(t.id.clone());
            return one(c);
        }
    }
    if step.op == "off"
        && !step.flags.iter().any(|f| f == "all")
        && field(step, "course").is_none()
        && let Some((_, days)) = read::days(&request, w.now.date()).first()
        && days.len() == 1
    {
        let ways: Vec<_> = w
            .things
            .iter()
            .filter(|t| t.kind == Kind::Lesson && days.contains(&t.date) && !t.done)
            .take(3)
            .map(|t| {
                let mut c = Card::new(Act::CancelLesson);
                c.p = 1.;
                c.targets.push(t.id.clone());
                Way {
                    cards: vec![c],
                    p: 1. / 3.,
                }
            })
            .collect();
        if ways.len() > 1 {
            return Some(Reply::Ways(ways));
        }
    }
    None
}
