// A request in words, from the first sentence until it is agreed to or dropped. Both apps ask it
// what to show next; only `Book::apply` changes anything.
use super::*;
use crate::command::{Place, Reply, World};

#[derive(Default)]
pub(crate) struct Talk {
    // The requests still to look at, the one on screen first, each with its readings.
    open: Vec<Vec<Card>>,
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
        let nicknames = crate::decisions::nicknames();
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

impl Talk {
    // Reads a sentence. `open` is the thing on screen.
    pub(crate) fn say(&mut self, text: &str, book: &Book, open: Option<&str>) -> Answer {
        // "2" or "cái thứ hai" while several ways are on screen, never two o'clock.
        if let Some(n) = nth(text)
            && let Some(readings) = self.open.first()
            && let Some(view) = book.preview(&readings[0], &readings[1..])
            && view.unsure()
            && n < view.choices.len()
        {
            return self.pick(n, book);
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
    pub(super) fn hear(&mut self, reply: Reply, book: &Book) -> Answer {
        match reply {
            Reply::Nothing => return Answer::Question,
            Reply::Cards(requests) => {
                self.open = requests;
                self.open.retain(|readings| !readings.is_empty());
                if self.open.is_empty() {
                    return Answer::Question;
                }
            }
            Reply::Accept => return Answer::Agreed,
            Reply::Dismiss => self.close(),
            Reply::Change(card) => {
                if let Some(readings) = self.open.first_mut() {
                    *readings = vec![card];
                }
            }
        }
        self.show(book)
    }
    pub(crate) fn show(&mut self, book: &Book) -> Answer {
        while let Some(readings) = self.open.first() {
            let card = &readings[0];
            if let Some(view) = book.preview(card, &readings[1..]) {
                return Answer::Look(Box::new(view));
            }
            let go = go(card);
            self.close();
            if let Some(go) = go {
                return Answer::Go(go);
            }
        }
        Answer::Closed
    }
    // One of the preview's choices was tapped.
    pub(crate) fn pick(&mut self, choice: usize, book: &Book) -> Answer {
        if let Some(readings) = self.open.first_mut()
            && let Some(view) = book.preview(&readings[0], &readings[1..])
            && let Some(way) = view.choices.into_iter().nth(choice)
        {
            // Picking is being sure.
            *readings = vec![Card { p: 1., ..way.card }];
        }
        self.show(book)
    }
    // Done with the card on screen without saving it.
    pub(crate) fn close(&mut self) {
        if !self.open.is_empty() {
            self.open.remove(0);
        }
    }
    // Nothing is on screen any more.
    #[allow(dead_code)] // Used by the Android core.
    pub(crate) fn idle(&mut self) {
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
