// What the desktop `ui` module hands its children through `use super::*`, without Iced.
// The children are the desktop files themselves; their Iced parts are behind cfg(not(lumus_mobile)).
#![allow(dead_code, unused_imports)]

use crate::{
    FACULTIES, Faculty, INVALID_TOKEN, Major, PROGRAMS, Program, Result, SAVE_FAILED, SITES, Site,
    Studies,
    agenda::{self, Cursor, Item, Status, night_note, normalize, weekday},
    platform, read_optional,
    reminders::{self, Notice},
    sites_for,
};
use chrono::{Datelike, Local, Months, NaiveDate, NaiveDateTime, Timelike};
use std::sync::LazyLock;
use std::{
    fs,
    time::{Duration, Instant},
};

#[path = "../../../desktop/src/adjust.rs"]
pub(crate) mod adjust;
#[path = "../../../desktop/src/edits.rs"]
pub(crate) mod edits;
#[path = "../../../desktop/src/exams.rs"]
pub(crate) mod exams;
#[path = "../../../desktop/src/news.rs"]
pub(crate) mod news;
#[path = "../../../desktop/src/personal.rs"]
pub(crate) mod personal;
#[path = "../../../desktop/src/portal.rs"]
pub(crate) mod portal;
#[path = "../../../desktop/src/school.rs"]
pub(crate) mod school;
#[path = "../../../desktop/src/subjects.rs"]
pub(crate) mod subjects;

#[path = "../../../desktop/src/gcal.rs"]
pub(crate) mod gcal;

#[uniffi::export]
pub fn capture_ocr(bytes: Vec<u8>) -> Option<String> {
    if bytes.len() > 10 * 1024 * 1024
        || !(bytes.starts_with(b"\x89PNG\r\n\x1a\n") || bytes.starts_with(b"\xff\xd8\xff"))
    {
        return None;
    }
    news::pdf::exam_text(bytes).map(|s| crate::intelligence::join_lines(&s))
}

pub(crate) fn extend_chat_catalog(catalog: &mut crate::intelligence::chat::Catalog) {
    let studies = Studies::saved();
    let data = portal::active_load(&studies);
    for c in data.classes {
        catalog.add(&c.name, &c.code);
    }
    for e in data.exams {
        catalog.add(&e.name, &e.code);
    }
    catalog.link(&school::chat_codes(&studies, news::saved_intake()));
}
