// The student's own changes to lessons. They live in the same list as the changes read from
// notices, under ids that start with "me|", and win over those.
use super::*;

const MOVED: &str = "Trường vừa đổi lịch môn này nên giờ bạn sửa không còn dùng được.";
const GONE: &str = "Buổi học đã thay đổi. Hãy kiểm tra lại lịch.";

// Where a lesson should be.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LessonEdit {
    pub id: String,
    pub day: NaiveDate,
    pub start: NaiveTime,
    pub end: NaiveTime,
    pub room: String,
    // Every lesson from this one on, rather than this one only.
    pub lasting: bool,
}

pub(super) fn lesson_id(c: &Class, day: NaiveDate) -> String {
    format!(
        "{}|{}|{}|{}|{}|{day}",
        c.code, c.term, c.group, c.kind, c.start
    )
}
fn find<'a>(classes: &'a [Class], id: &str) -> Option<(&'a Class, NaiveDate)> {
    let day = id.rsplit_once('|')?.1.parse().ok()?;
    let class = classes
        .iter()
        .find(|c| c.on(day) && lesson_id(c, day) == id)?;
    Some((class, day))
}

// Whether it is a lesson of the timetable, so it has later ones.
pub(crate) fn repeats(classes: &[Class], id: &str) -> bool {
    find(classes, id).is_some()
}

impl Adjust {
    pub(in crate::ui) fn mine(&self) -> bool {
        self.id.starts_with("me|")
    }
    // How far the student moved a lesson.
    pub(super) fn shift(&self) -> chrono::Duration {
        self.to
            .map_or_else(chrono::Duration::zero, |to| to - self.date)
    }
    pub(super) fn moves(&self, c: &Class) -> bool {
        self.kind == Kind::Move
            && self.state == State::Applied
            && self.code == c.code
            && self.scope.as_ref().is_some_and(|s| s.matches(c))
    }
    pub(super) fn own(kind: Kind, id: String, c: &Class, date: NaiveDate) -> Self {
        Self {
            id,
            code: c.code.clone(),
            name: c.name.clone(),
            kind,
            date,
            lasting: false,
            scope: Some(Scope::from(c)),
            offer_undo: false,
            start: None,
            end: None,
            room: String::new(),
            quote: String::new(),
            link: String::new(),
            state: State::Applied,
            auto: false,
            task: 0,
            before: String::new(),
            label: String::new(),
            mid: false,
            to: None,
        }
    }
}

// A move the student just agreed to takes the place of the earlier ones of the same lessons.
pub(super) fn give_way(changes: &mut Vec<Adjust>, at: usize) {
    let new = changes[at].clone();
    if new.kind != Kind::Move {
        return;
    }
    changes.retain_mut(|a| {
        let same = a.id != new.id
            && a.kind == Kind::Move
            && a.state == State::Applied
            && a.code == new.code
            && a.scope == new.scope
            && if new.lasting {
                a.date >= new.date
            } else {
                !a.lasting && a.date == new.date
            };
        if same && !a.mine() {
            a.state = State::Dismissed;
        }
        !(same && a.mine())
    });
}
// The student's word on one lesson, else on every lesson from some day on.
pub(super) fn edit_of<'a>(changes: &'a [Adjust], c: &Class, day: NaiveDate) -> Option<&'a Adjust> {
    let edits = || changes.iter().filter(|a| a.moves(c));
    edits().find(|a| !a.lasting && a.date == day).or_else(|| {
        edits()
            .filter(|a| a.lasting && a.date <= day)
            .max_by_key(|a| a.date)
    })
}
// The room the school or a notice gives a lesson.
pub(super) fn school_room<'a>(
    changes: &'a [Adjust],
    c: &'a Class,
    day: NaiveDate,
) -> Option<&'a str> {
    changes
        .iter()
        .filter(|a| a.kind == Kind::Room && a.state == State::Applied && a.code == c.code)
        .filter(|a| a.scope.as_ref().is_none_or(|s| s.matches(c)))
        .filter(|a| a.date == day || (a.lasting && a.date <= day))
        .max_by_key(|a| a.date)
        .map(|a| a.room.as_str())
}

// The lesson as the school has it, so the student can go back to that.
pub(crate) fn original(changes: &[Adjust], classes: &[Class], id: &str) -> Option<LessonEdit> {
    if let Some((c, day)) = find(classes, id) {
        return Some(LessonEdit {
            id: id.into(),
            day,
            start: c.start,
            end: c.end,
            room: school_room(changes, c, day).unwrap_or(&c.room).into(),
            lasting: false,
        });
    }
    let now = changes.iter().find(|a| a.id == id)?;
    let first = changes.iter().find(|a| a.id == now.before).unwrap_or(now);
    Some(LessonEdit {
        id: id.into(),
        day: first.date,
        start: first.start?,
        end: first.end?,
        room: first.room.clone(),
        lasting: false,
    })
}

pub(crate) fn edit(changes: &mut Vec<Adjust>, classes: &[Class], e: &LessonEdit) -> Result<()> {
    if e.end <= e.start {
        return Err("Giờ tan phải sau giờ bắt đầu.");
    }
    let room: String = e.room.trim().chars().take(60).collect();
    let school = original(changes, classes, &e.id).ok_or(GONE)?;
    // Forms show a room without its campus.
    let room = if portal::room_name(&school.room) == room {
        school.room.clone()
    } else {
        room
    };
    let untouched =
        (school.day, school.start, school.end, &school.room) == (e.day, e.start, e.end, &room);
    let Some((c, day)) = find(classes, &e.id) else {
        return edit_makeup(changes, e, room, untouched);
    };
    let shift = e.day - day;
    if e.lasting && shift.num_days().abs() > 6 {
        return Err("Khi đổi các buổi sau nữa, chọn một ngày cách không quá một tuần.");
    }
    changes.retain_mut(|a| {
        let stays = !a.moves(c)
            || if e.lasting {
                a.date < day
            } else {
                a.lasting || a.date != day
            };
        // A notice that was dropped here would come back as a new one.
        if !stays && !a.mine() {
            a.state = State::Dismissed;
        }
        stays || !a.mine()
    });
    let stands = match edit_of(changes, c, day) {
        Some(a) => {
            a.shift() == shift
                && (a.start, a.end) == (Some(e.start), Some(e.end))
                && (if a.room.is_empty() {
                    &school.room
                } else {
                    &a.room
                }) == &room
        }
        None => untouched,
    };
    if stands {
        return Ok(());
    }
    let id = format!("me|{}|{}", if e.lasting { "on" } else { "once" }, e.id);
    let mut a = Adjust::own(Kind::Move, id, c, day);
    a.lasting = e.lasting;
    a.to = (e.day != day).then_some(e.day);
    a.start = Some(e.start);
    a.end = Some(e.end);
    if room != school.room {
        a.room = room;
    }
    changes.push(a);
    Ok(())
}
fn edit_makeup(
    changes: &mut Vec<Adjust>,
    e: &LessonEdit,
    room: String,
    untouched: bool,
) -> Result<()> {
    let at = changes
        .iter()
        .position(|a| a.id == e.id && a.kind == Kind::Makeup && a.state == State::Applied)
        .ok_or(GONE)?;
    if untouched {
        // Back to what the notice said.
        if !changes[at].before.is_empty() {
            let before = changes.remove(at).before;
            if let Some(first) = changes.iter_mut().find(|a| a.id == before) {
                first.state = State::Applied;
            }
        }
        return Ok(());
    }
    let mut a = changes[at].clone();
    if a.mine() {
        changes.remove(at);
    } else {
        changes[at].state = State::Dismissed;
        a.before = std::mem::replace(&mut a.id, format!("me|makeup|{}", e.id));
        a.auto = false;
        a.offer_undo = false;
    }
    a.date = e.day;
    a.start = Some(e.start);
    a.end = Some(e.end);
    a.room = room;
    changes.push(a);
    Ok(())
}

pub(crate) fn set_off(
    changes: &mut Vec<Adjust>,
    classes: &[Class],
    id: &str,
    off: bool,
) -> Result<()> {
    let Some((c, day)) = find(classes, id) else {
        let at = changes
            .iter()
            .position(|a| a.id == id && a.kind == Kind::Makeup && a.state == State::Applied)
            .filter(|_| off)
            .ok_or(GONE)?;
        if changes[at].mine() {
            changes.remove(at);
        } else {
            changes[at].state = State::Dismissed;
        }
        return Ok(());
    };
    let is_off = |a: &Adjust| {
        a.kind == Kind::Off
            && a.state == State::Applied
            && a.code == c.code
            && a.date == day
            && a.scope.as_ref().is_none_or(|s| s.matches(c))
    };
    if !off {
        changes.retain(|a| !(a.mine() && is_off(a)));
        for a in changes.iter_mut().filter(|a| is_off(a)) {
            a.state = State::Dismissed;
        }
    } else if !changes.iter().any(is_off) {
        changes.push(Adjust::own(Kind::Off, format!("me|off|{id}"), c, day));
    }
    Ok(())
}

// Edits of lessons the school no longer has are of no use: say so once. False when none is new.
pub(super) fn flag_lost(changes: &mut [Adjust], classes: &[Class]) -> bool {
    let mut found = false;
    for a in changes
        .iter_mut()
        .filter(|a| a.mine() && a.state == State::Applied && a.quote.is_empty())
    {
        let Some(scope) = &a.scope else { continue };
        let mut same = classes
            .iter()
            .filter(|c| c.code == a.code && c.term == scope.term)
            .peekable();
        if same.peek().is_some() && !same.any(|c| scope.matches(c)) {
            a.quote = MOVED.into();
            a.auto = true;
            found = true;
        }
    }
    found
}
// A notice about a lesson the student already moved or cancelled waits for them.
pub(super) fn defer_to_mine(existing: &[Adjust], fresh: &mut [Adjust]) {
    for a in fresh.iter_mut().filter(|a| a.auto) {
        if existing.iter().any(|m| {
            m.mine()
                && m.state == State::Applied
                && m.code == a.code
                && (a.date == m.date || Some(a.date) == m.to || (m.lasting && m.date <= a.date))
        }) {
            a.state = State::Pending;
            a.auto = false;
        }
    }
}

// Another lesson of that day at the same time.
pub(crate) fn clash<'a>(
    day: &[Lesson<'a>],
    id: &str,
    start: NaiveTime,
    end: NaiveTime,
) -> Option<&'a str> {
    day.iter()
        .find(|l| !l.off && l.id != id && l.start < end && start < l.end)
        .map(|l| l.name)
}

// What an edit replaced: ids, and how each one was before. Later changes by notices survive an undo.
pub(crate) type Before = Vec<(String, Option<Adjust>)>;
pub(crate) fn compare(old: &[Adjust], new: &[Adjust]) -> Before {
    let mut before: Before = old
        .iter()
        .filter(|a| !new.contains(a))
        .map(|a| (a.id.clone(), Some(a.clone())))
        .collect();
    for a in new {
        if !old.iter().any(|b| b.id == a.id) {
            before.push((a.id.clone(), None));
        }
    }
    before
}
pub(crate) fn restore(changes: &mut Vec<Adjust>, before: &Before) {
    changes.retain(|a| !before.iter().any(|(id, _)| *id == a.id));
    changes.extend(before.iter().filter_map(|(_, a)| a.clone()));
}

#[cfg(test)]
#[path = "lesson_edits_tests.rs"]
mod tests;
