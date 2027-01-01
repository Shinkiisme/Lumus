// The edit form and the card for a request: what they show, and what saving them does.
use super::*;

const LAST_MINUTE: (u32, u32) = (23, 59);

// Where the school has something: day, start, end and room.
pub(crate) type School = (NaiveDate, NaiveTime, Option<NaiveTime>, String);

// One lesson, exam, deadline or task, as its form shows it. No id is a new task.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Form {
    pub id: String,
    pub kind: Kind,
    pub name: String,
    // The course of a deadline or task, or which exam it is.
    pub about: String,
    pub day: Option<NaiveDate>,
    pub start: Option<NaiveTime>,
    // Only lessons end.
    pub end: Option<NaiveTime>,
    pub room: String,
    // From this lesson on. Only lessons of the timetable repeat.
    pub lasting: bool,
    pub repeats: bool,
    pub off: bool,
    // The school's time and room, when the student changed them.
    pub school: Option<School>,
    // The school changed it after the student did.
    pub moved: bool,
    // Minutes before, when the student asked to be reminded of this one thing.
    pub before: Option<u32>,
}

// One line of a card. `from` is empty for something new.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Change {
    pub label: String,
    pub from: String,
    pub to: String,
}

// Below `SURE`, among the readings in hand, the first reading of a request is not shown alone, and one below `POSSIBLE` is not
// offered. On 1,500 everyday requests asking below 0.9 instead found the right one in 1 of 100
// more, but asked half again as often.
const SURE: f32 = 0.8;
const POSSIBLE: f32 = 0.05;
const WHICH: &str = "Ý bạn là cái nào?";

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Choice {
    pub name: String,
    // What it would do, when the choices differ in that; else empty.
    pub detail: String,
    pub card: Card,
}

// A request, ready to be looked at.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Preview {
    pub title: &'static str,
    // What it is about: the course, exam, deadline or task.
    pub about: String,
    pub changes: Vec<Change>,
    // Worth knowing before agreeing, else empty.
    pub warning: String,
    // What the student still has to say, else empty.
    pub question: &'static str,
    // Ready answers to the question, or other ways to understand the request.
    pub choices: Vec<Choice>,
    // The same thing as a form, for changing the card by hand.
    pub form: Option<Form>,
    // Nothing while something is missing.
    pub edits: Vec<Edit>,
    // What to say once it is done.
    pub done: String,
}

impl Choice {
    fn of(name: String, card: Card) -> Self {
        Self {
            name,
            detail: String::new(),
            card,
        }
    }
}
impl Preview {
    // Several ways to understand the request, and none is taken yet.
    pub(crate) fn unsure(&self) -> bool {
        self.question == WHICH
    }
}

pub(crate) fn hm(t: NaiveTime) -> String {
    t.format("%H:%M").to_string()
}
pub(super) fn day_words(day: NaiveDate, now: NaiveDateTime) -> String {
    let name = match (day - now.date()).num_days() {
        0 => "Hôm nay",
        1 => "Ngày mai",
        _ => weekday(day),
    };
    format!("{name}, {}", day.format("%d/%m"))
}
pub(super) fn hours(start: NaiveTime, end: Option<NaiveTime>) -> String {
    end.map_or_else(|| hm(start), |end| format!("{} đến {}", hm(start), hm(end)))
}
// "30 phút", "2 giờ", "1 ngày".
pub(crate) fn length(minutes: u32) -> String {
    match minutes {
        m if m % 1440 == 0 => format!("{} ngày", m / 1440),
        m if m % 60 == 0 => format!("{} giờ", m / 60),
        m if m > 60 => format!("{} giờ {} phút", m / 60, m % 60),
        m => format!("{m} phút"),
    }
}
// A lesson moved to another hour stays as long as it was, inside its day.
fn ends(start: NaiveTime, was: (NaiveTime, NaiveTime)) -> NaiveTime {
    let end = start.overflowing_add_signed(was.1 - was.0);
    if end.1 == 0 {
        end.0
    } else {
        NaiveTime::from_hms_opt(LAST_MINUTE.0, LAST_MINUTE.1, 0).unwrap_or(start)
    }
}

impl Form {
    // A new task, with nothing filled in.
    pub(crate) fn task() -> Self {
        Self {
            id: String::new(),
            kind: Kind::Task,
            name: String::new(),
            about: String::new(),
            day: None,
            start: None,
            end: None,
            room: String::new(),
            lasting: false,
            repeats: false,
            off: false,
            school: None,
            moved: false,
            before: None,
        }
    }
}

impl Book {
    pub(crate) fn form(&self, id: &str) -> Option<Form> {
        let form = Form {
            id: id.into(),
            before: self.marks.get(id).and_then(|m| m.before),
            ..Form::task()
        };
        if let Some(lesson) = id.strip_prefix("l:") {
            let first = self.now.date() - chrono::Days::new(7);
            let (day, l) = first.iter_days().take(7 + 7 * 26).find_map(|day| {
                let l = self.lessons(day).into_iter().find(|l| l.id == lesson)?;
                Some((day, l))
            })?;
            let school = lesson_edits::original(&self.changes, &self.classes, lesson)?;
            return Some(Form {
                kind: Kind::Lesson,
                name: l.name.into(),
                day: Some(day),
                start: Some(l.start),
                end: Some(l.end),
                room: portal::room_name(l.room).into(),
                repeats: lesson_edits::repeats(&self.classes, lesson),
                off: l.off,
                school: l.mine.then(|| {
                    let room = portal::room_name(&school.room).to_owned();
                    (school.day, school.start, Some(school.end), room)
                }),
                ..form
            });
        }
        if let Some(key) = id.strip_prefix("x:") {
            let e = self
                .exams
                .listed(self.now)
                .into_iter()
                .find(|e| e.key == key)?;
            return Some(Form {
                kind: Kind::Exam,
                name: e.name,
                about: e.kind,
                day: Some(e.at.date()),
                start: Some(e.at.time()),
                room: e.place,
                school: e
                    .school
                    .map(|(at, room)| (at.date(), at.time(), None, room)),
                moved: e.moved,
                ..form
            });
        }
        if let Some(id) = personal_id(id) {
            let item = self.tasks.iter().find(|e| e.id() == id)?.item()?;
            return Some(Form {
                name: item.title,
                about: item.course,
                day: Some(item.due.date()),
                start: Some(item.due.time()),
                ..form
            });
        }
        let i = self.items.iter().find(|i| i.completion_key() == id)?;
        let was = self.marks.get(id).and_then(|m| m.was);
        Some(Form {
            kind: Kind::Deadline,
            name: i.title.clone(),
            about: i.course.clone(),
            day: Some(i.due.date()),
            start: Some(i.due.time()),
            school: i.real.map(|r| (r.date(), r.time(), None, String::new())),
            moved: i.real.is_some() && i.real != was,
            ..form
        })
    }

    // What saving a form does. An empty list means nothing was changed.
    pub(crate) fn save_form(&self, f: &Form) -> Result<Vec<Edit>> {
        let day = f.day.ok_or("Chọn ngày.")?;
        let start = f.start.ok_or("Nhập giờ.")?;
        let at = day.and_time(start);
        if f.id.is_empty() {
            return Ok(vec![Edit::Add {
                title: f.name.trim().into(),
                course: f.about.trim().into(),
                due: at,
                before: f.before,
            }]);
        }
        let old = self.form(&f.id).ok_or(GONE)?;
        let mut edits = vec![];
        let same = (old.day, old.start, old.end, &old.room) == (f.day, f.start, f.end, &f.room);
        match f.kind {
            Kind::Lesson => {
                let id = f.id.trim_start_matches("l:").to_owned();
                if old.off != f.off {
                    edits.push(Edit::LessonOff {
                        id: id.clone(),
                        off: f.off,
                    });
                }
                if !same || (f.lasting && !f.off) {
                    edits.push(Edit::Lesson(LessonEdit {
                        id,
                        day,
                        start,
                        end: f.end.ok_or("Nhập giờ tan.")?,
                        room: f.room.clone(),
                        lasting: f.lasting,
                    }));
                }
            }
            // Saving after the school moved it means keeping one's own time.
            Kind::Exam if !same || f.moved => edits.push(Edit::Exam {
                key: f.id.trim_start_matches("x:").into(),
                at,
                room: f.room.clone(),
            }),
            Kind::Deadline | Kind::Task if !same || f.moved => edits.push(Edit::Due {
                key: f.id.clone(),
                due: Some(at),
            }),
            _ => {}
        }
        if old.before != f.before {
            edits.push(Edit::Remind {
                key: Some(f.id.clone()),
                minutes: f.before,
            });
        }
        Ok(edits)
    }
    // The form with the school's time and room back in it.
    pub(crate) fn school_form(&self, f: &Form) -> Form {
        let mut f = f.clone();
        if let Some((day, start, end, room)) = f.school.clone() {
            (f.day, f.start, f.end) = (Some(day), Some(start), end);
            f.room = room;
            f.moved = false;
        }
        f
    }

    // The other lesson or exam at that time, and other things worth knowing before saving.
    pub(crate) fn warning(&self, f: &Form) -> String {
        let (Some(day), Some(start)) = (f.day, f.start) else {
            return String::new();
        };
        let at = day.and_time(start);
        if f.kind == Kind::Deadline {
            let real = f.school.as_ref().map(|s| s.0.and_time(s.1)).or_else(|| {
                self.form(&f.id)
                    .and_then(|o| Some(o.day?.and_time(o.start?)))
            });
            return match real {
                Some(real) if at > real => format!(
                    "Trễ hơn hạn thật: {}, {}",
                    hm(real.time()),
                    day_words(real.date(), self.now)
                ),
                _ => String::new(),
            };
        }
        if f.off || !matches!(f.kind, Kind::Lesson | Kind::Exam) {
            return String::new();
        }
        let end = f.end.unwrap_or_else(|| {
            let hour = NaiveTime::from_hms_opt(1, 0, 0).unwrap_or_default();
            ends(start, (NaiveTime::default(), hour))
        });
        let own = f.id.trim_start_matches("l:");
        let lessons = self.lessons(day);
        if let Some(name) = lesson_edits::clash(&lessons, own, start, end) {
            return format!("Trùng giờ với {name}");
        }
        self.exams
            .listed(self.now)
            .into_iter()
            .find(|e| {
                f.id != format!("x:{}", e.key)
                    && e.at.date() == day
                    && e.at.time() < end
                    && start
                        < e.at
                            .time()
                            .overflowing_add_signed(chrono::Duration::hours(1))
                            .0
            })
            .map_or_else(String::new, |e| format!("Trùng giờ thi {}", e.name))
    }

    fn changes(&self, old: &Form, new: &Form) -> Vec<Change> {
        let mut list = vec![];
        let day = |f: &Form| f.day.map_or_else(String::new, |d| day_words(d, self.now));
        let time = |f: &Form| f.start.map_or_else(String::new, |s| hours(s, f.end));
        let mut add = |label, from: String, to: String| {
            if from != to {
                list.push(Change {
                    label: String::from(label),
                    from,
                    to,
                });
            }
        };
        add("Ngày", day(old), day(new));
        add("Giờ", time(old), time(new));
        let room = |f: &Form| {
            if f.room.is_empty() {
                "Chưa có".into()
            } else {
                f.room.clone()
            }
        };
        add("Phòng", room(old), room(new));
        list
    }

    // A form with what the card says filled in.
    fn filled(&self, card: &Card, id: &str) -> Option<Form> {
        let mut f = self.form(id)?;
        // Each of several things from where it is now.
        if let (Some(shift), Some(day), Some(start)) = (card.shift, f.day, f.start) {
            let at = day.and_time(start) + chrono::Duration::try_minutes(shift)?;
            f.end = f.end.map(|end| ends(at.time(), (start, end)));
            (f.day, f.start) = (Some(at.date()), Some(at.time()));
        }
        if let Some(day) = card.date {
            f.day = Some(day);
        }
        if let Some(time) = card.time {
            if let (Some(start), Some(end)) = (f.start, f.end) {
                f.end = Some(ends(time, (start, end)));
            }
            f.start = Some(time);
        }
        if let Some(room) = &card.room {
            f.room = room.clone();
        }
        if card.lasting && !f.repeats {
            return None;
        }
        f.lasting = card.lasting;
        Some(f)
    }

    // Everything the card for a request shows. `others` are the other ways to understand it.
    // None when the request changes nothing on the calendar, such as opening a screen.
    pub(crate) fn preview(&self, card: &Card, others: &[Card]) -> Option<Preview> {
        let mut view = Preview {
            title: title(card),
            about: String::new(),
            changes: vec![],
            warning: String::new(),
            question: "",
            choices: vec![],
            form: None,
            edits: vec![],
            done: String::new(),
        };
        let first = card.targets.first().map(String::as_str);
        let about = |id: &str| {
            self.form(id).map(|f| {
                if f.kind == Kind::Exam {
                    format!("{}, {}", f.name, f.about.to_lowercase())
                } else {
                    f.name
                }
            })
        };
        match card.act {
            Act::Undo | Act::Open(_) | Act::Theme(_) => return None,
            Act::OpenSubmit | Act::GetFiles | Act::FindNews
                if card.blank != Some(Blank::Target) =>
            {
                return None;
            }
            _ => {}
        }
        let (later, rivals): (Vec<_>, Vec<_>) = others.iter().partition(|c| self.later(card, c));
        let sum = |cards: &[&Card]| cards.iter().map(|c| c.p).sum::<f32>();
        let mine = card.p + sum(&later);
        if card.blank.is_none() && card.p < SURE && mine < SURE * (mine + sum(&rivals)) {
            let ways = self.ways(card, others);
            if ways.len() > 1 {
                return Some(Preview {
                    title: "Mình chưa chắc",
                    question: WHICH,
                    choices: ways,
                    ..view
                });
            }
        }
        if card.blank == Some(Blank::Target) {
            view.question = match card.act {
                Act::MoveLesson | Act::CancelLesson => "Buổi học nào?",
                Act::ChangeExam => "Môn thi nào?",
                Act::GetFiles => "Tài liệu môn nào?",
                _ => "Việc nào?",
            };
            view.choices = self.answers(card, others);
            return Some(view);
        }
        match card.act {
            Act::MoveLesson | Act::ChangeExam | Act::SetDue if card.targets.len() > 1 => {
                for id in &card.targets {
                    let (old, new) = (self.form(id)?, self.filled(card, id)?);
                    let list = self.changes(&old, &new);
                    let join = |side: fn(&Change) -> &str| {
                        list.iter().map(side).collect::<Vec<_>>().join(", ")
                    };
                    view.changes.push(Change {
                        label: old.name,
                        from: join(|c| &c.from),
                        to: join(|c| &c.to),
                    });
                    view.edits.extend(self.save_form(&new).ok()?);
                    if view.warning.is_empty() {
                        view.warning = self.warning(&new);
                    }
                }
                if view.edits.is_empty() {
                    view.question = "Đổi sang lúc nào?";
                }
                view.about = many(card);
                view.done = format!("Đã đổi {}", view.about);
            }
            Act::MoveLesson | Act::ChangeExam | Act::SetDue => {
                let id = first?;
                view.about = about(id)?;
                let (old, new) = (self.form(id)?, self.filled(card, id)?);
                view.done = format!("Đã đổi {}", view.about);
                view.changes = self.changes(&old, &new);
                view.warning = self.warning(&new);
                if old.day == new.day {
                    view.about += &lesson_day(&old);
                }
                if view.changes.is_empty() {
                    view.question = "Đổi sang lúc nào?";
                } else {
                    view.edits = self.save_form(&new).unwrap_or_default();
                }
                if new.lasting {
                    view.changes.push(Change {
                        label: "Áp dụng".into(),
                        from: String::new(),
                        to: "Từ buổi này trở đi".into(),
                    });
                }
                view.form = Some(new);
            }
            Act::CancelLesson => {
                for id in &card.targets {
                    let f = self.form(id)?;
                    view.changes.push(Change {
                        label: if card.targets.len() > 1 {
                            f.name
                        } else {
                            "Nghỉ".into()
                        },
                        from: String::new(),
                        to: format!(
                            "{}, {}",
                            day_words(f.day?, self.now),
                            hours(f.start?, f.end)
                        ),
                    });
                    view.edits.push(Edit::LessonOff {
                        id: id.trim_start_matches("l:").into(),
                        off: true,
                    });
                }
                view.about = if card.targets.len() == 1 {
                    about(first?)?
                } else {
                    many(card)
                };
                view.done = format!("Đã báo nghỉ {}", view.about);
            }
            Act::Delete => {
                for id in &card.targets {
                    let f = self.form(id)?;
                    view.changes.push(Change {
                        label: if card.targets.len() > 1 {
                            f.name
                        } else {
                            "Hạn".into()
                        },
                        from: String::new(),
                        to: format!("{}, {}", hm(f.start?), day_words(f.day?, self.now)),
                    });
                    view.edits.push(Edit::Delete { key: id.clone() });
                }
                view.about = if card.targets.len() == 1 {
                    about(first?)?
                } else {
                    many(card)
                };
                view.done = format!("Đã xoá {}", view.about);
            }
            Act::MarkDone | Act::MarkUndone => {
                let done = card.act == Act::MarkDone;
                view.about = about(first?)?;
                if card.targets.len() > 1 {
                    for id in &card.targets {
                        let f = self.form(id)?;
                        view.changes.push(Change {
                            label: f.name,
                            from: String::new(),
                            to: day_words(f.day?, self.now),
                        });
                    }
                    view.about = many(card);
                }
                view.edits = card
                    .targets
                    .iter()
                    .map(|id| Edit::Done {
                        key: id.clone(),
                        done,
                    })
                    .collect();
                view.done = if done {
                    format!("Đã xong {}", view.about)
                } else {
                    format!("Đã bỏ dấu xong của {}", view.about)
                };
            }
            Act::AddTask => {
                let form = Form {
                    name: capital(card.text.as_deref().unwrap_or_default()),
                    about: card.course.clone().unwrap_or_default(),
                    day: card.date,
                    start: card.time.or(card
                        .date
                        .and_then(|_| NaiveTime::from_hms_opt(LAST_MINUTE.0, LAST_MINUTE.1, 0))),
                    before: card.minutes,
                    ..Form::task()
                };
                view.about = form.name.clone();
                if let (Some(day), Some(start)) = (form.day, form.start) {
                    view.changes.push(Change {
                        label: "Hạn".into(),
                        from: String::new(),
                        to: format!("{}, {}", hm(start), day_words(day, self.now)),
                    });
                }
                if let Some(minutes) = form.before {
                    view.changes.push(Change {
                        label: "Nhắc".into(),
                        from: String::new(),
                        to: format!("Trước {}", length(minutes)),
                    });
                }
                if form.name.trim().is_empty() {
                    view.question = "Việc gì?";
                } else if form.day.is_none() {
                    view.question = "Hạn lúc nào?";
                    view.choices = [("Hôm nay", 0), ("Ngày mai", 1), ("Tuần sau", 7)]
                        .into_iter()
                        .map(|(name, days)| {
                            let date = self.now.date() + chrono::Days::new(days);
                            let mut card = card.clone();
                            card.date = Some(date);
                            card.blank = None;
                            Choice::of(name.into(), card)
                        })
                        .collect();
                } else {
                    view.edits = self.save_form(&form).unwrap_or_default();
                }
                view.done = format!("Đã thêm {}", form.name);
                view.form = Some(form);
            }
            Act::RemindBefore => {
                view.about = match first {
                    Some(_) if card.targets.len() > 1 => many(card),
                    Some(id) => about(id)? + &lesson_day(&self.form(id)?),
                    None => "Mọi hạn nộp và lịch thi".into(),
                };
                match card.minutes {
                    Some(minutes) => {
                        view.changes.push(Change {
                            label: "Nhắc".into(),
                            from: String::new(),
                            to: format!("Trước {}", length(minutes)),
                        });
                        if card.targets.is_empty() {
                            view.edits.push(Edit::Remind {
                                key: None,
                                minutes: Some(minutes),
                            });
                        }
                        for id in &card.targets {
                            if card.targets.len() > 1 {
                                let f = self.form(id)?;
                                view.changes.push(Change {
                                    label: f.name,
                                    from: String::new(),
                                    to: format!(
                                        "{}, {}",
                                        hm(f.start?),
                                        day_words(f.day?, self.now)
                                    ),
                                });
                            }
                            view.edits.push(Edit::Remind {
                                key: Some(id.clone()),
                                minutes: Some(minutes),
                            });
                        }
                        view.done = format!("Lumus sẽ nhắc trước {}", length(minutes));
                    }
                    None => {
                        view.question = "Nhắc trước bao lâu?";
                        view.choices = [30, 60, 180, 1440]
                            .into_iter()
                            .filter(|m| first.is_some() || m % 60 == 0)
                            .map(|minutes| {
                                let mut card = card.clone();
                                card.minutes = Some(minutes);
                                card.blank = None;
                                Choice::of(length(minutes), card)
                            })
                            .collect();
                    }
                }
            }
            Act::EndCourse | Act::ReopenCourse => {
                let ended = card.act == Act::EndCourse;
                let one = card.targets.len() == 1;
                for id in &card.targets {
                    let (name, keys) = course_of(id)?;
                    let lessons = self.lessons_of(&keys);
                    // Without a code of the timetable only the course's own state changes.
                    let bare = keys.iter().all(|k| k.1.is_empty());
                    let (label, to) = match lessons {
                        _ if bare => ("Lịch", "Giữ nguyên lịch".to_owned()),
                        0 => ("Buổi học", "Không còn buổi".into()),
                        n if one && ended => ("Gỡ khỏi lịch", format!("{n} buổi từ hôm nay")),
                        n if one => ("Hiện lại", format!("{n} buổi")),
                        n if ended => ("", format!("Gỡ {n} buổi")),
                        n => ("", format!("Hiện lại {n} buổi")),
                    };
                    view.changes.push(Change {
                        label: if one { label.into() } else { name.clone() },
                        from: String::new(),
                        to,
                    });
                    view.about = name;
                    view.edits.push(Edit::Course { keys, ended });
                }
                if !one {
                    view.about = many(card);
                }
                if ended {
                    view.changes.push(Change {
                        label: "Vẫn giữ".into(),
                        from: String::new(),
                        to: "Lịch thi, hạn nộp, tài liệu".into(),
                    });
                }
                view.done = if ended {
                    format!("Đã kết thúc {}", view.about)
                } else {
                    format!("Đã mở lại {}", view.about)
                };
            }
            Act::QuietHours => {
                let start = card.time.map_or(self.prefs.start, |t| t.hour());
                // A quiet time that ends at 6:30 is quiet until 7.
                let end = card.until.map_or(self.prefs.end, |t| {
                    (t.hour() + u32::from(t.minute() > 0)) % 24
                });
                view.about = "Thông báo của Lumus".into();
                view.changes.push(Change {
                    label: "Yên lặng".into(),
                    from: String::new(),
                    to: format!("{start:02}:00 đến {end:02}:00"),
                });
                view.edits.push(Edit::Quiet(Some((start, end))));
                view.done = format!("Lumus sẽ yên lặng từ {start:02}:00 đến {end:02}:00");
            }
            _ => return None,
        }
        // A whole term of one course is one line after the first four. Different things are all
        // listed, so a wrong one is seen before agreeing.
        if view.changes.len() > 6
            && view.changes[1..]
                .iter()
                .all(|c| c.label == view.changes[1].label)
        {
            let rest = view.changes.split_off(4);
            let last = rest.last().map(|c| c.to.clone()).unwrap_or_default();
            view.changes.push(Change {
                label: format!("và {} mục nữa", rest.len()),
                from: String::new(),
                to: format!("đến {last}"),
            });
        }
        if card.p < SURE && view.choices.is_empty() {
            view.choices = (later.into_iter().filter(|c| c.p >= POSSIBLE).take(2))
                .filter_map(|c| {
                    let day = day_words(self.form(c.targets.first()?)?.day?, self.now);
                    Some(Choice::of(
                        format!("Buổi {}", day.to_lowercase()),
                        c.clone(),
                    ))
                })
                .collect();
        }
        Some(view)
    }
    // How many lessons still to come belong to these courses, ended or not.
    fn lessons_of(&self, keys: &[(String, String)]) -> usize {
        let mut shown = self.ended.clone();
        let mut gone = self.ended.clone();
        let today = self.now.date();
        if shown.set_all(keys, false, today, true).is_err()
            || gone.set_all(keys, true, today, true).is_err()
        {
            return 0;
        }
        let count = |day: NaiveDate, ended: &subjects::Ended| {
            (adjust::lessons(&self.classes, &self.changes, day, ended).iter())
                .filter(|l| !l.off && day.and_time(l.end) > self.now)
                .count()
        };
        (today.iter_days().take(7 * 26))
            .map(|day| count(day, &shown) - count(day, &gone))
            .sum()
    }
    // The same request about a later lesson of that course. Without a day the next one is meant,
    // so this is no real doubt.
    fn later(&self, card: &Card, other: &Card) -> bool {
        let same = Card {
            p: card.p,
            targets: card.targets.clone(),
            ..other.clone()
        } == *card;
        let ([a], [b]) = (&card.targets[..], &other.targets[..]) else {
            return false;
        };
        let (Some(a), Some(b)) = (self.form(a), self.form(b)) else {
            return false;
        };
        same && (a.kind, &a.name) == (Kind::Lesson, &b.name) && b.day > a.day
    }
    pub(super) fn describe(&self, way: &crate::command::Way) -> Option<Choice> {
        let mut all = vec![];
        for card in &way.cards {
            let choice = self.ways(card, &[]).pop()?;
            all.push(choice)
        }
        let mut first = all.remove(0);
        for c in all {
            first
                .detail
                .push_str(&format!(" → {} {}", c.name, c.detail));
        }
        Some(first)
    }
    pub(super) fn alternatives(&self, ways: &[crate::command::Way]) -> Option<Preview> {
        let mut view = self.preview(ways.first()?.cards.first()?, &[])?;
        view.title = "Mình chưa chắc";
        view.about.clear();
        view.changes.clear();
        view.warning.clear();
        view.question = WHICH;
        view.choices = ways
            .iter()
            .map(|way| self.describe(way))
            .collect::<Option<_>>()?;
        view.form = None;
        view.edits.clear();
        view.done.clear();
        Some(view)
    }
    // Up to three ways to understand a request, the likeliest first.
    fn ways(&self, card: &Card, others: &[Card]) -> Vec<Choice> {
        let mut ways: Vec<Choice> = vec![];
        let likely = others.iter().filter(|c| c.p >= POSSIBLE);
        for card in std::iter::once(card).chain(likely) {
            let card = Card {
                p: 1.,
                ..card.clone()
            };
            let Some(view) = self.preview(&card, &[]) else {
                continue;
            };
            let changes: Vec<_> = (view.changes.iter())
                .map(|c| match c.from.as_str() {
                    "" if card.targets.len() > 1 => format!("{} {}", c.label, c.to),
                    from if card.targets.len() > 1 => format!("{} {from} sang {}", c.label, c.to),
                    "" => c.to.clone(),
                    from => format!("{from} sang {}", c.to),
                })
                .collect();
            let detail = match changes.join(", ") {
                list if list.is_empty() => view.title.to_owned(),
                list => format!("{}: {list}", view.title),
            };
            // Different readings can come to the same change.
            let known = |w: &Choice| (&w.name, &w.detail) == (&view.about, &detail);
            if view.edits.is_empty() || ways.len() == 3 || ways.iter().any(known) {
                continue;
            }
            ways.push(Choice {
                name: view.about,
                detail,
                card,
            });
        }
        ways
    }
    // Up to four things the student may mean, the ones already guessed first, then the nearest.
    fn answers(&self, card: &Card, others: &[Card]) -> Vec<Choice> {
        let fits = |t: &Thing| match card.act {
            Act::MoveLesson | Act::CancelLesson => t.kind == Kind::Lesson && !t.done,
            Act::ChangeExam => t.kind == Kind::Exam,
            Act::OpenSubmit => t.kind == Kind::Deadline && !t.done,
            Act::MarkUndone => matches!(t.kind, Kind::Deadline | Kind::Task) && t.done,
            Act::RemindBefore => !t.done,
            Act::Delete => t.kind == Kind::Task,
            _ => matches!(t.kind, Kind::Deadline | Kind::Task) && !t.done,
        };
        let mut things: Vec<Thing> = self.things().into_iter().filter(|t| fits(t)).collect();
        things.sort_by_key(|t| {
            let guessed = std::iter::once(card)
                .chain(others)
                .position(|c| c.targets.contains(&t.id));
            (guessed.unwrap_or(usize::MAX), t.date, t.start)
        });
        things
            .into_iter()
            .take(4)
            .map(|t| {
                let mut words = format!("{}, {}", t.name, day_words(t.date, self.now));
                if let Some(start) = t.start.filter(|_| t.kind == Kind::Lesson) {
                    words.push_str(&format!(", {}", hm(start)));
                }
                let mut card = card.clone();
                card.targets = vec![t.id];
                card.blank = None;
                Choice::of(words, card)
            })
            .collect()
    }
}

// A course as the target of a card, and back.
pub(super) fn course_target(t: &subjects::Taken) -> Option<String> {
    let json = serde_json::to_string(&(&t.name, &t.keys)).ok()?;
    Some(format!("{COURSE}{json}"))
}
fn course_of(id: &str) -> Option<(String, Vec<(String, String)>)> {
    serde_json::from_str(id.strip_prefix(COURSE)?).ok()
}
// Which lesson of a course is meant, when no row of the card says it.
fn lesson_day(f: &Form) -> String {
    match f.day {
        Some(day) if f.kind == Kind::Lesson => {
            format!(", {} {}", weekday(day), day.format("%d/%m"))
        }
        _ => String::new(),
    }
}
pub(super) fn capital(name: &str) -> String {
    let mut rest = name.chars();
    let first = rest.next().into_iter().flat_map(char::to_uppercase);
    first.chain(rest.as_str().chars()).collect()
}

fn many(card: &Card) -> String {
    let what = match card.act {
        Act::MoveLesson | Act::CancelLesson => "buổi học",
        Act::ChangeExam => "ca thi",
        Act::EndCourse | Act::ReopenCourse => "môn",
        Act::RemindBefore => "mục",
        _ => "việc",
    };
    format!("{} {what}", card.targets.len())
}
fn title(card: &Card) -> &'static str {
    match card.act {
        Act::MoveLesson if card.date.is_none() && card.time.is_none() && card.room.is_some() => {
            "Đổi phòng học"
        }
        Act::MoveLesson if card.date.is_some() => "Dời buổi học",
        Act::MoveLesson => "Đổi giờ học",
        Act::CancelLesson => "Báo nghỉ",
        Act::ChangeExam => "Sửa lịch thi",
        Act::SetDue
            if card
                .targets
                .first()
                .is_some_and(|t| personal_id(t).is_some()) =>
        {
            "Đổi hạn"
        }
        Act::SetDue => "Đặt mốc của bạn",
        Act::Delete => "Xoá việc",
        Act::MarkDone => "Đánh dấu đã xong",
        Act::MarkUndone => "Bỏ dấu đã xong",
        Act::AddTask => "Thêm việc",
        Act::RemindBefore => "Nhắc trước",
        Act::QuietHours => "Giờ yên lặng",
        Act::EndCourse => "Kết thúc môn",
        Act::ReopenCourse => "Mở lại môn",
        Act::OpenSubmit => "Mở chỗ nộp bài",
        Act::GetFiles => "Mở tài liệu",
        Act::FindNews => "Tìm tin trường",
        Act::Undo => "Hoàn tác",
        Act::Open(_) => "Mở màn hình",
        Act::Theme(_) => "Đổi giao diện",
    }
}
