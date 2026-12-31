#[cfg(test)]
#[test]
fn both_required() {
    assert!(
        pair(|i| if i == 1 {
            Err(ReadError::Unavailable)
        } else {
            Ok(i)
        })
        .is_err()
    );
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
    let mut slot = READER.lock().map_err(|_| ReadError::Unavailable)?;
    if slot.is_none() {
        *slot = Some(Reader::load()?);
    }
    f(slot.as_mut().ok_or(ReadError::Unavailable)?)
}
