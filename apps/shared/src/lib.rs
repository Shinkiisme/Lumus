// What both apps share and neither owns: no interface, no platform call.
pub mod ai_feedback;
#[allow(dead_code)]
pub mod command;
pub mod decisions;
pub mod dom;
pub mod errlog;
pub mod intelligence;
pub mod store;
pub mod voice;

use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

pub type Result<T> = std::result::Result<T, &'static str>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Site {
    pub key: &'static str,
    pub url: &'static str,
    pub name: &'static str,
    // Link scheme the site sends the token back with; some sites ignore `urlscheme`.
    pub scheme: &'static str,
}
pub const SITES: [Site; 3] = [
    Site {
        key: "fit",
        url: "https://courses.fit.hcmus.edu.vn",
        name: "FIT",
        scheme: "lumus",
    },
    Site {
        key: "hcmus",
        url: "https://courses.hcmus.edu.vn",
        name: "HCMUS",
        scheme: "moodlemobile",
    },
    Site {
        key: "ctda",
        url: "https://courses.ctda.hcmus.edu.vn",
        name: "CTĐA",
        scheme: "moodlemobile",
    },
];

pub fn normalize(value: &str) -> String {
    value
        .trim()
        .to_lowercase()
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .collect::<String>()
        .replace('đ', "d")
}
