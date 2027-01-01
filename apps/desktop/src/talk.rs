// A request in words, from the first sentence until it is agreed to or dropped. Both apps ask it
// what to show next; only `Book::apply` changes anything.
use super::*;
use crate::command::{Place, Reply, Way, Which, World};

#[derive(Default, Clone)]
pub(crate) struct Talk {
    // The requests still to look at, the one on screen first, each with its readings.
    open: Vec<Vec<Card>>,
    alternatives: Vec<Way>,
    pub(crate) before: Option<Baseline>,
    // What was agreed to last, so "à 3 giờ cơ" right after it still changes that.
    pub(super) last: Option<Card>,
}

// Things that change nothing on the calendar, so they are done without a card.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Go {
    Open(Place),
    Dark(bool),
    // The page to hand in a deadline, by its completion key.
    Submit(String),
    // The documents of a course, and what to look for in them.
    Files { course: String, text: String },
    News(String),
    Undo,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Answer {
    // Not something Lumus can carry out: Hỏi Lumus answers it.
    Question,
    Problem(&'static str),
    Look(Box<Preview>),
    // After doing it, `Talk::show` says whether there is more.
    Go(Go),
    Agreed,
    Closed,
}

impl Book {
    // Reads a sentence with what is on this calendar. `open` is the thing on screen.
    pub(crate) fn world<T>(&self, open: Option<&str>, read: impl FnOnce(&World) -> T) -> T {
        let mut things = self.things();
        // The lesson on screen may be over already, or weeks ahead.
        if let Some(id) = open.filter(|id| things.iter().all(|t| t.id != **id))
            && let Some(f) = self.form(id).filter(|f| f.kind == Kind::Lesson)
            && let Some(date) = f.day
        {
            things.push(Thing {
                id: id.into(),
                kind: Kind::Lesson,
                course: f.name.clone(),
                name: f.name,
                label: String::new(),
                date,
                start: f.start,
                end: f.end,
                room: f.room,
                done: f.off,
            });
        }
        let mut courses: Vec<String> = (self.classes.iter().map(|c| c.name.clone()))
            .chain(things.iter().map(|t| t.course.clone()))
            .filter(|c| !c.is_empty())
            .collect();
        courses.sort();
        courses.dedup();
        // Synthetic calendars must not depend on a real profile or Android host startup.
        let nicknames = if cfg!(test) {
            Vec::new()
        } else {
            crate::decisions::nicknames()
        };
        read(&World {
            now: self.now,
            things: &things,
            courses: &courses,
            nicknames: &nicknames,
            open,
        })
    }
}

impl Book {
    // A saved request, as one that can be changed: a task that was added is now one to move.
    fn saved(&self, mut card: Card) -> Option<Card> {
        if card.act == Act::AddTask {
            let name = form::capital(card.text.as_deref()?);
            let mut tasks = self.things().into_iter();
            let task = tasks.find(|t| t.kind == Kind::Task && t.name == name)?;
            card = Card {
                act: Act::SetDue,
                targets: vec![task.id],
                text: None,
                ..card
            };
        }
        let there = |id: &String| self.form(id).is_some();
        card.targets.iter().all(there).then_some(card)
    }
}

fn nothing_for(act: Act) -> Option<&'static str> {
    Some(match act {
        Act::MoveLesson | Act::CancelLesson => "Mình không thấy buổi học nào sắp tới trong lịch.",
        Act::ChangeExam => "Mình không thấy ca thi nào sắp tới trong lịch.",
        Act::MarkUndone => "Chưa có bài hay việc nào được đánh dấu xong.",
        Act::Delete => "Bạn chưa có việc riêng nào để xoá.",
        Act::MarkDone | Act::SetDue | Act::OpenSubmit => {
            "Bạn không còn bài hay việc nào chưa xong."
        }
        _ => return None,
    })
}

impl Talk {
    // Reads a sentence. `open` is the thing on screen.
    pub(crate) fn say(&mut self, text: &str, book: &Book, open: Option<&str>) -> Answer {
        if text.chars().nth(300).is_some() {
            self.idle();
            return Answer::Problem("Câu hơi dài. Bạn tách thành vài câu ngắn hơn nhé.");
        }
        if self.stale(book) {
            self.idle();
            return Answer::Problem(GONE);
        }
        if self.alternatives.len() > 1 {
            if let Some(n) = nth(text) {
                return self.pick(n, book);
            }
            if matches!(
                crate::agenda::normalize(text).as_str(),
                "u" | "dong y" | "ok" | "yes" | "co"
            ) {
                return self.show(book);
            }
            self.idle();
        }
        // "2" or "cái thứ hai" while several ways are on screen, never two o'clock.
        if let Some(n) = nth(text)
            && let Some(readings) = self.open.first()
            && let Some(view) = book.preview(&readings[0], &readings[1..])
            && view.unsure()
            && n < view.choices.len()
        {
            return self.pick(n, book);
        }
        // "Thôi bỏ hết" is about all of them.
        if self.more() && crate::command::drops_all(text) {
            self.idle();
            return Answer::Closed;
        }
        if let Some(answer) = self.ending(text, book, open) {
            return answer;
        }
        let card = self.open.first().map(|readings| &readings[0]);
        let last = self.last.take().and_then(|card| book.saved(card));
        // "Nhắc trước 2 tiếng" right after saving is about what was saved.
        let about = last.as_ref().and_then(|c| c.targets.first()).cloned();
        let here = open.or(about.as_deref());
        let mut reply = book.world(here, |world| match (card, last) {
            // Also sees when it is a new request, not about the card on screen.
            (Some(card), _) => crate::command::refine(text, card, world),
            (None, Some(last)) if text.split_whitespace().count() < 9 => {
                match crate::command::refine(text, &last, world) {
                    Reply::Change(card) => Reply::Cards(vec![vec![card]]),
                    _ => crate::command::understand(text, world),
                }
            }
            _ => crate::command::understand(text, world),
        });
        // About what is on screen or was just saved: no need to ask which one.
        if let Reply::Cards(requests) = &mut reply {
            for first in requests.iter_mut().filter_map(|r| r.first_mut()) {
                if here.is_some_and(|id| first.targets == [id]) {
                    first.p = 1.;
                }
            }
        }
        self.hear(reply, book)
    }
    // Ending whole courses, or opening them again.
    fn ending(&mut self, text: &str, book: &Book, open: Option<&str>) -> Option<Answer> {
        if !crate::command::about_ending(text) {
            return None;
        }
        // Without the full list the names of the timetable still tell what is asked for.
        let list = match &book.taken {
            Ok(list) => list.clone(),
            Err(_) => vec![],
        };
        let names: Vec<String> = match &book.taken {
            Ok(list) => list.iter().map(|t| t.name.clone()).collect(),
            Err(_) => book.classes.iter().map(|c| c.name.clone()).collect(),
        };
        let asked = book.world(None, |world| {
            let world = World {
                things: &[],
                courses: &names,
                ..*world
            };
            crate::command::ending(text, &world)
        })?;
        let can = |t: &&subjects::Taken| book.ended.all(&t.keys) != asked.end;
        let named = |list: &[String], t: &subjects::Taken| list.contains(&t.name);
        let here = || {
            let form = open.and_then(|id| book.form(id)).map(|f| match f.kind {
                Kind::Lesson | Kind::Exam => f.name,
                Kind::Deadline | Kind::Task => f.about,
            });
            let name = form.or_else(|| book.here.clone())?;
            // Courses may add the class: "Quang học - CNTN2024".
            let bare = |n: &str| {
                let name = crate::agenda::normalize(n);
                name.split(" - ").next().unwrap_or_default().to_owned()
            };
            list.iter().find(|t| bare(&t.name) == bare(&name))
        };
        let (chosen, rivals): (Vec<_>, _) = match &asked.which {
            Which::AllBut(but) => (list.iter().filter(|t| !named(but, t)).collect(), false),
            Which::Named(names) => (list.iter().filter(|t| named(names, t)).collect(), false),
            Which::OneOf(names) => (list.iter().filter(|t| named(names, t)).collect(), true),
            Which::Here => (here().into_iter().collect(), false),
            Which::Unsaid => (vec![], false),
        };
        let left: Vec<_> = chosen.iter().copied().filter(can).collect();
        if asked.only_ended && left.is_empty() {
            return None;
        }
        self.idle();
        if let Err(why) = book.taken {
            return Some(Answer::Problem(why));
        }
        let problem = if list.is_empty() {
            "Mình chưa thấy môn nào của kỳ này. Bạn mở Môn học xem đã có danh sách chưa nhé."
        } else if chosen.is_empty() || rivals && left.len() > 3 {
            "Bạn nói rõ tên môn nhé, ví dụ “kết thúc môn Giải tích”, hoặc “kết thúc tất cả các môn”."
        } else if left.is_empty() && asked.end {
            "Môn này đã được đánh dấu kết thúc rồi."
        } else if left.is_empty() {
            "Môn này chưa được đánh dấu kết thúc."
        } else {
            ""
        };
        if !problem.is_empty() {
            return Some(Answer::Problem(problem));
        }
        let card = |list: &[&subjects::Taken], p: f32| Card {
            targets: list.iter().filter_map(|t| form::course_target(t)).collect(),
            p,
            ..Card::new(if asked.end {
                Act::EndCourse
            } else {
                Act::ReopenCourse
            })
        };
        let readings = if rivals {
            let p = 1. / left.len() as f32;
            left.iter().map(|t| card(&[t], p)).collect()
        } else {
            vec![card(&left, 1.)]
        };
        Some(self.hear(Reply::Cards(vec![readings]), book))
    }
    pub(super) fn hear(&mut self, reply: Reply, book: &Book) -> Answer {
        match reply {
            Reply::Problem(msg) => {
                self.idle();
                return Answer::Problem(msg);
            }
            Reply::Ways(ways) => {
                self.idle();
                for way in ways {
                    if way.cards.is_empty() {
                        continue;
                    }
                    if book.describe(&way).is_some() {
                        self.alternatives.push(way)
                    } else if self.alternatives.is_empty() {
                        return self.select(way, book);
                    }
                }
                if self.alternatives.len() == 1 {
                    let way = self.alternatives.remove(0);
                    return self.select(way, book);
                }
            }
            Reply::Nothing => return Answer::Question,
            Reply::Cards(requests) => {
                self.idle();
                self.open = requests;
                self.open.retain(|readings| !readings.is_empty());
                if self.open.is_empty() {
                    return Answer::Question;
                }
            }
            Reply::Accept => return Answer::Agreed,
            // Only the card on screen; the other requests of the sentence are still asked for.
            Reply::Dismiss => self.close(),
            Reply::Change(card) => {
                self.before = None;
                self.open.truncate(1);
                if let Some(readings) = self.open.first_mut() {
                    *readings = vec![card];
                }
            }
        }
        self.show(book)
    }
    fn stale(&self, book: &Book) -> bool {
        self.before.as_ref().is_some_and(|old| !old.matches(book))
    }
    pub(crate) fn show(&mut self, book: &Book) -> Answer {
        if self.stale(book) {
            self.idle();
            return Answer::Problem(GONE);
        }
        if self.before.is_none() && (!self.open.is_empty() || !self.alternatives.is_empty()) {
            let mut ids: Vec<_> = self
                .open
                .first()
                .into_iter()
                .flatten()
                .chain(self.alternatives.iter().flat_map(|w| w.cards.iter()))
                .flat_map(|c| c.targets.iter().cloned())
                .collect();
            ids.sort();
            ids.dedup();
            self.before = Some(Baseline::capture(book, &ids));
        }
        if !self.alternatives.is_empty() {
            return match book.alternatives(&self.alternatives) {
                Some(view) => Answer::Look(Box::new(view)),
                None => {
                    self.idle();
                    Answer::Problem(GONE)
                }
            };
        }
        if let Some(readings) = self.open.first() {
            let card = &readings[0];
            if card.act == Act::RemindBefore
                && card.targets.is_empty()
                && card.blank.is_none()
                && card.minutes.is_some_and(|m| global_hours(m).is_err())
            {
                self.idle();
                return Answer::Problem(WHOLE_HOURS);
            }
            if let Some(view) = book.preview(card, &readings[1..]) {
                // "Việc nào?" with nothing to choose from leads nowhere.
                if card.blank == Some(Blank::Target)
                    && view.choices.is_empty()
                    && self.open.len() == 1
                    && let Some(why) = nothing_for(card.act)
                {
                    self.idle();
                    return Answer::Problem(why);
                }
                return Answer::Look(Box::new(view));
            }
            let go = go(card);
            self.close();
            if let Some(go) = go {
                return Answer::Go(go);
            }
            self.idle();
            return Answer::Problem(GONE);
        }
        Answer::Closed
    }
    fn select(&mut self, way: Way, book: &Book) -> Answer {
        self.idle();
        self.open = way
            .cards
            .into_iter()
            .map(|mut c| {
                c.p = 1.;
                vec![c]
            })
            .collect();
        self.show(book)
    }
    pub(crate) fn single_change(&self) -> bool {
        matches!(self.open.as_slice(), [group] if matches!(group.as_slice(),
            [card] if card.targets.len() == 1 && !card.lasting))
    }
    #[cfg(test)]
    pub(super) fn pending_minutes(&self) -> Option<u32> {
        self.open.first()?.first()?.minutes
    }
    // One of the preview's choices was tapped.
    pub(crate) fn pick(&mut self, choice: usize, book: &Book) -> Answer {
        if self.stale(book) {
            self.idle();
            return Answer::Problem(GONE);
        }
        if !self.alternatives.is_empty() {
            if choice >= self.alternatives.len() {
                return self.show(book);
            }
            let way = self.alternatives.remove(choice);
            return self.select(way, book);
        }
        if let Some(readings) = self.open.first_mut()
            && let Some(view) = book.preview(&readings[0], &readings[1..])
            && let Some(way) = view.choices.into_iter().nth(choice)
        {
            // Picking is being sure.
            self.before = None;
            *readings = vec![Card { p: 1., ..way.card }];
        }
        self.show(book)
    }
    // Whether other requests wait behind the one on screen.
    pub(crate) fn more(&self) -> bool {
        self.open.len() > 1
    }
    // Done with the card on screen without saving it.
    pub(crate) fn close(&mut self) {
        self.before = None;
        self.alternatives.clear();
        if !self.open.is_empty() {
            self.open.remove(0);
        }
    }
    // Nothing is on screen any more.
    pub(crate) fn idle(&mut self) {
        self.before = None;
        self.alternatives.clear();
        self.open.clear();
    }
    // The card on screen was saved.
    pub(crate) fn agreed(&mut self) {
        self.last = self.open.first().map(|readings| readings[0].clone());
        self.close();
    }
}

// Which of the ways on screen a short answer names, from 0.
fn nth(text: &str) -> Option<usize> {
    let f = crate::agenda::normalize(text);
    let words: Vec<_> = (f.split(|c: char| !c.is_alphanumeric()))
        .filter(|w| !["", "cai", "cach", "so", "thu", "y", "nha", "nhe", "di", "a"].contains(w))
        .collect();
    Some(match words[..] {
        ["1" | "mot" | "nhat" | "dau"] | ["dau", "tien"] => 0,
        ["2" | "hai" | "nhi" | "giua"] => 1,
        ["3" | "ba"] => 2,
        _ => return None,
    })
}

fn go(card: &Card) -> Option<Go> {
    let text = card.text.clone().unwrap_or_default();
    Some(match card.act {
        Act::Open(place) => Go::Open(place),
        Act::Theme(dark) => Go::Dark(dark),
        Act::Undo => Go::Undo,
        Act::OpenSubmit => Go::Submit(card.targets.first()?.clone()),
        Act::GetFiles => Go::Files {
            course: card.course.clone().unwrap_or_default(),
            text,
        },
        Act::FindNews => Go::News(text),
        _ => return None,
    })
}
