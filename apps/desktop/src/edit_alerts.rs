// Reminders the student asked for themselves: their own marks on course work, and "nhắc tôi trước
// 30 phút" for one lesson, exam or deadline. The usual reminders of real deadlines stay as they are.
use super::*;
use crate::alerts::{NONE, window};

// What was already said about a thing: its time then, and the nearest reminder sent.
type Sent = BTreeMap<String, (i64, i64)>;

pub(crate) fn alerts(p: &Preferences, quiet: bool, pending: &mut reminders::Pending) -> Result<()> {
    let path = platform::data_dir().join("mark-alerts.json");
    if !p.has(Flag::Enabled) || crate::agenda::marks()?.is_empty() {
        if path.exists() {
            pending.store(path, &Sent::new())?;
        }
        return Ok(());
    }
    let old: Sent = super::read_optional(path.clone())?.unwrap_or_default();
    let mut sent = old.clone();
    remind(
        &Book::read(Local::now().naive_local())?,
        &mut sent,
        p,
        quiet,
        pending,
    );
    if sent != old {
        pending.store(path, &sent)?;
    }
    Ok(())
}

pub(super) fn remind(
    book: &Book,
    sent: &mut Sent,
    p: &Preferences,
    quiet: bool,
    pending: &mut reminders::Pending,
) {
    sent.retain(|key, _| book.marks.contains_key(&key[2..]));
    let now = book.now;
    for t in book.things() {
        let Some(mark) = book.marks.get(&t.id).filter(|_| !t.done) else {
            continue;
        };
        let Some(start) = t.start else { continue };
        let at = t.date.and_time(start);
        let left = (at - now).num_seconds();
        if left <= 0 {
            continue;
        }
        let stamp = at.and_utc().timestamp();
        let item = book.items.iter().find(|i| i.completion_key() == t.id);
        let real = item.and_then(|i| i.real);
        let hours = match real {
            Some(_) if p.allows(Flag::Deadline, Flag::DueTask) => window(left, &p.task_hours),
            _ => NONE,
        };
        let asked = match mark.before {
            Some(m) if left <= i64::from(m) * 60 => 0,
            _ => NONE,
        };
        let mut say = false;
        for (prefix, mark) in [("h:", hours), ("b:", asked)] {
            let key = format!("{prefix}{}", t.id);
            let last = sent
                .get(&key)
                .filter(|s| s.0 == stamp)
                .map_or(NONE, |s| s.1);
            if mark < last && !p.holds(quiet, now, at, 3600) {
                sent.insert(key, (stamp, mark));
                say = true;
            }
        }
        if !say {
            continue;
        }
        let when = at.format("%H:%M %d/%m");
        let (kind, body) = match t.kind {
            Kind::Lesson => (
                "Sắp đến giờ học",
                [format!("{} · {when}", t.name), portal::room_words(&t.room)]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
            Kind::Exam => (
                "Sắp đến giờ thi",
                format!("{} · {}\n{when} · {}", t.name, t.label, t.room),
            ),
            Kind::Deadline | Kind::Task => (
                if real.is_some() {
                    "Mốc của bạn"
                } else {
                    "Sắp đến hạn"
                },
                match real {
                    Some(real) => format!(
                        "{}\n{} · {when}, hạn thật {}",
                        t.name,
                        t.course,
                        real.format("%H:%M %d/%m")
                    ),
                    None if t.course.is_empty() => format!("{}\nCá nhân · {when}", t.name),
                    None => format!("{}\n{} · {when}", t.name, t.course),
                },
            ),
        };
        let link = match t.kind {
            Kind::Task => format!("personal-{}", t.id.trim_start_matches("d:personal:")),
            _ => item.map(|i| i.page.clone()).unwrap_or_default(),
        };
        pending.queue(
            (Local::now().timestamp(), kind.into(), body, link, "".into()),
            quiet && !(p.has(Flag::Urgent) && left <= 3600),
        );
    }
}

// The next moment one of these reminders is due, in local time.
#[cfg(lumus_mobile)]
pub(crate) fn next(p: &Preferences) -> Option<NaiveDateTime> {
    if !p.has(Flag::Enabled) || crate::agenda::marks().ok()?.is_empty() {
        return None;
    }
    let book = Book::read(Local::now().naive_local()).ok()?;
    let mut times = vec![];
    for t in book.things() {
        let Some(mark) = book.marks.get(&t.id).filter(|_| !t.done) else {
            continue;
        };
        let Some(start) = t.start else { continue };
        let at = t.date.and_time(start);
        if let Some(m) = mark.before {
            times.push(at - chrono::Duration::minutes(m.into()));
        }
        if mark.due.is_some() && p.allows(Flag::Deadline, Flag::DueTask) {
            times.extend(
                p.task_hours
                    .iter()
                    .map(|h| at - chrono::Duration::hours(*h)),
            );
        }
    }
    times.into_iter().filter(|t| *t > book.now).min()
}
