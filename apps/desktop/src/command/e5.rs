#[cfg(test)]
#[test]
fn both_required() {
    for failed in 0..2 {
        assert_eq!(
            pair(|i| if i == failed {
                Err(ReadError::Unavailable)
            } else {
                Ok(i)
            }),
            Err(ReadError::Unavailable)
        );
    }
    assert_eq!(pair(Ok).unwrap(), [0, 1]);
}

use super::World;
use std::{collections::HashMap, sync::Mutex};
#[path = "e5/runtime.rs"]
mod runtime;
use runtime::{Reader, pair};

#[derive(Debug, PartialEq)]
pub(super) enum ReadError {
    Unavailable,
    Invalid,
    TooLong,
    Unsupported,
}
type ReadResult<T> = Result<T, ReadError>;
static READER: Mutex<Option<Reader>> = Mutex::new(None);
fn with_reader<T>(f: impl FnOnce(&mut Reader) -> ReadResult<T>) -> ReadResult<T> {
    let mut slot = READER.lock().unwrap_or_else(|broken| {
        // A panic halfway through a sentence must not end the reader until the app restarts.
        READER.clear_poison();
        let mut slot = broken.into_inner();
        *slot = None;
        slot
    });
    if slot.is_none() {
        *slot = Some(Reader::load()?);
    }
    f(slot.as_mut().ok_or(ReadError::Unavailable)?)
}

#[test]
fn room_spans() {
    let text = "đổi pho\u{300}ng mạng qua B1-305";
    let span = spans(text);
    assert_eq!(
        &text[span[span.len() - 3].start..span.last().unwrap().end],
        "B1-305"
    );
    assert_eq!(source_field(text, 0..text.len()).unwrap(), text);
}
type Beam = Vec<(f64, String)>;
#[path = "e5/decode.rs"]
mod decode;
#[path = "e5/input.rs"]
mod input;
#[cfg(test)]
use input::{source_field, spans};

#[path = "e5/cards.rs"]
mod cards;
#[path = "e5/ranking.rs"]
mod ranking;
#[path = "e5/settle.rs"]
mod settle;
pub(super) use cards::understand;
#[cfg(test)]
pub(super) use settle::only_asks;

#[cfg(test)]
pub(super) fn top_effects(text: &str, world: &World) -> Vec<Vec<serde_json::Value>> {
    match ranking::read(text, world) {
        Ok(rows) => rows.into_iter().take(3).map(|r| r.effects).collect(),
        Err(ReadError::TooLong | ReadError::Unsupported) => vec![],
        Err(e) => panic!("reader unavailable: {e:?}"),
    }
}
