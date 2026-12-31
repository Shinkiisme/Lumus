// A request in words, from the first sentence until it is agreed to or dropped. Both apps ask it
// what to show next; only `Book::apply` changes anything.
use super::*;
use crate::command::{Place, Reply, World};

#[derive(Default)]
pub(crate) struct Talk {
    // The requests still to look at, the one on screen first, each with its readings.
    open: Vec<Vec<Card>>,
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
        let things = self.things();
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

impl Talk {
    // Reads a sentence. `open` is the thing on screen.
    pub(crate) fn say(&mut self, text: &str, book: &Book, open: Option<&str>) -> Answer {
        let card = self.open.first().map(|readings| &readings[0]);
        let reply = book.world(open, |world| {
            let more = card.map_or(Reply::Nothing, |c| crate::command::refine(text, c, world));
            // Not about the card on screen, so it is a request of its own.
            match more {
                Reply::Nothing => crate::command::understand(text, world),
                more => more,
            }
        });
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
            && let Some((_, card)) = view.choices.into_iter().nth(choice)
        {
            // Picking is being sure.
            *readings = vec![Card { p: 1., ..card }];
        }
        self.show(book)
    }
    // Done with the card on screen: agreed to, or dropped.
    pub(crate) fn close(&mut self) {
        if !self.open.is_empty() {
            self.open.remove(0);
        }
    }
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
