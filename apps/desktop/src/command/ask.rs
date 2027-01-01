// Whether a sentence only wants to know something. "Buổi này ai dạy" and "cách đổi nền tối" name
// things that can be changed, but ask for no change. Taught by scripts/command/train_ask.py.
use super::{World, flat};
use std::collections::BTreeSet;

const WIDTH: usize = 32768;
static MODEL: &[u8; WIDTH + 8] = include_bytes!("models/ask.bin");

fn bins(f: &str) -> BTreeSet<usize> {
    let mut words = vec!["^"];
    words.extend(f.split_whitespace().map(|w| {
        if w.starts_with(|c: char| c.is_ascii_digit()) {
            "#"
        } else {
            w
        }
    }));
    words.push("$");
    (1..=3)
        .flat_map(|n| words.windows(n))
        .map(|w| {
            let hash = (w.join(" ").bytes())
                .fold(2166136261u32, |h, b| (h ^ b as u32).wrapping_mul(16777619));
            hash as usize % WIDTH
        })
        .collect()
}

// 0 to 1, higher for a question.
fn chance(f: &str) -> f32 {
    let number = |i: usize| f32::from_le_bytes(MODEL[i..i + 4].try_into().unwrap());
    let sum: i32 = (bins(f).iter()).map(|i| MODEL[8 + i] as i8 as i32).sum();
    1. / (1. + (-(sum as f32 * number(0) + number(4))).exp())
}

// What a course or task is called says nothing about asking: "Lịch sử Đảng", "Tìm hiểu mạng".
fn hide(text: &str, world: &World) -> String {
    let plain = |s: &str| {
        let f = flat(s);
        let words = f.split(|c: char| !c.is_alphanumeric());
        words
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    };
    let mut names: Vec<_> = (world.courses.iter())
        .chain(world.things.iter().flat_map(|t| [&t.name, &t.course]))
        .map(|n| plain(n))
        .filter(|n| n.len() > 3)
        .collect();
    names.sort_by_key(|n| std::cmp::Reverse(n.len()));
    names.dedup();
    let mut f = format!(" {} ", plain(text));
    for name in names {
        f = f.replace(&format!(" {name} "), " x ");
    }
    f
}

pub(super) fn asks(text: &str, world: &World) -> bool {
    chance(&hide(text, world)) > 0.6
}
