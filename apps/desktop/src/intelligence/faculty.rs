// The pack is immutable. Build a bilingual index once, scoring the learned
// pairs before accepting them. Unknown words and identifiers stay literal.
use super::*;
use std::collections::HashMap;

#[derive(serde::Deserialize)]
struct Weights {
    groups: Vec<[String; 2]>,
    vectors: Vec<[Vec<i8>; 2]>,
}

#[derive(serde::Deserialize)]
struct Language {
    groups: Vec<[String; 2]>,
    centers: std::collections::BTreeMap<String, Vec<f32>>,
}

fn language() -> Option<&'static Language> {
    static INDEX: LazyLock<Option<Language>> = LazyLock::new(|| {
        let model: Language =
            serde_json::from_slice(include_bytes!("models/language.json")).ok()?;
        let dim = model.centers.get("open")?.len();
        (matches!(dim, 256 | 384) && model.centers.values().all(|c| c.len() == dim))
            .then_some(model)
    });
    runtime::active().then(|| INDEX.as_ref()).flatten()
}

// Same signed word and bigram projection as train_v33.py. Only classify
// unbound conversational words, never rewrite an identifier with this model.
pub(super) fn intent(core: &str) -> Option<&'static str> {
    let model = language()?;
    let dim = model.centers["open"].len();
    let mut x = vec![0f32; dim];
    let mut previous = None;
    let mut add = |word: &str| {
        let hash = word.bytes().fold(2166136261u32, |h, b| {
            (h ^ u32::from(b)).wrapping_mul(16777619)
        });
        x[hash as usize % dim] += if hash < 1 << 31 { 1. } else { -1. };
    };
    for word in core.split_whitespace().take(24) {
        add(word);
        if let Some(prev) = previous {
            add(&format!("{prev}_{word}"));
        }
        previous = Some(word);
    }
    let norm = x.iter().map(|v| v * v).sum::<f32>().sqrt().max(1.);
    let mut top = ("", 0f32);
    let mut second = 0f32;
    for (name, center) in &model.centers {
        let score = x.iter().zip(center).map(|(a, b)| a * b).sum::<f32>() / norm;
        if score > top.1 {
            second = top.1;
            top = (name.as_str(), score);
        } else {
            second = second.max(score);
        }
    }
    (top.1 >= 0.30 && top.1 - second >= 0.08).then_some(top.0)
}

fn phrases() -> Option<&'static HashMap<String, String>> {
    static INDEX: LazyLock<Option<HashMap<String, String>>> = LazyLock::new(|| {
        let bytes = include_bytes!("models/faculty.json");
        if !runtime::verified("models/faculty.json", bytes) {
            return None;
        }
        let pack: Weights = serde_json::from_slice(bytes).ok()?;
        if pack.groups.len() != pack.vectors.len() {
            return None;
        }
        let mut map = HashMap::new();
        for ([a, b], [x, y]) in pack.groups.into_iter().zip(pack.vectors) {
            if x.len() != 256 || y.len() != 256 {
                return None;
            }
            let dot: i32 = x
                .iter()
                .zip(y)
                .map(|(&v, w)| i32::from(v) * i32::from(w))
                .sum();
            if dot as f32 / (127. * 127.) >= 0.88 {
                map.insert(a.clone(), b.clone());
                map.insert(b, a);
            }
        }
        for [a, b] in &language()?.groups {
            map.insert(a.clone(), b.clone());
            map.insert(b.clone(), a.clone());
        }
        Some(map)
    });
    runtime::active().then(|| INDEX.as_ref()).flatten()
}

pub(super) fn equivalent(s: &str) -> Option<&'static str> {
    phrases()?.get(s).map(String::as_str)
}

// Resolve a single named topic only if its whole phrase occurs on a record.
// The remaining text still goes through the regular intent, date, status,
// course and Lab checks. An absent topic never relaxes a constraint.
pub(super) fn topic(t: &str) -> Option<(&str, &'static str)> {
    if !any(
        t,
        &[
            "deadline",
            "lab",
            "bai",
            "nop",
            "nhap",
            "tin",
            "yeu cau",
            "thong bao",
        ],
    ) {
        return None;
    }
    let words: Vec<_> = t.split_whitespace().take(80).collect();
    let map = phrases()?;
    for n in (1..=words.len().min(12)).rev() {
        for window in words.windows(n) {
            let key = window.join(" ");
            let Some(other) = map.get(&key) else {
                continue;
            };
            let Some((offset, phrase)) = t.match_indices(&key).find(|(i, s)| {
                !t[..*i].ends_with(char::is_alphanumeric)
                    && !t[*i + s.len()..].starts_with(char::is_alphanumeric)
            }) else {
                continue;
            };
            if !t[..offset].ends_with("mon ") {
                return Some((phrase, other));
            }
        }
    }
    None
}
