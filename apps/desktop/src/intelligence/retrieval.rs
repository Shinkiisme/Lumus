// Supervised Vietnamese retrieval models. Only precomputed weights are
// packaged. All scoring uses the current request, with no persisted index.
use super::*;
use std::collections::HashMap;

const DIM: usize = 247;
const CLASSES: usize = 9;

#[derive(serde::Deserialize)]
struct Pack {
    kinds: [String; CLASSES],
    intent: HashMap<String, [i8; CLASSES]>,
    domain: HashMap<String, i8>,
    role: HashMap<String, [u8; 4]>,
    embedding: HashMap<String, Vec<(usize, u8)>>,
    phrases: Vec<Vec<String>>,
    reranker: [f32; 5],
    #[serde(skip)]
    boundaries: HashMap<String, Vec<(Vec<String>, usize)>>,
}

fn pack() -> Option<&'static Pack> {
    static PACK: LazyLock<Option<Pack>> = LazyLock::new(|| {
        let bytes = include_bytes!("models/retrieval.json");
        if !runtime::verified("models/retrieval.json", bytes) {
            return None;
        }
        let mut p: Pack = serde_json::from_slice(bytes).ok()?;
        for (i, phrases) in p.phrases.iter().enumerate() {
            for phrase in phrases {
                let parts: Vec<_> = tokens(phrase).map(String::from).collect();
                p.boundaries
                    .entry(parts.first()?.clone())
                    .or_default()
                    .push((parts, i));
            }
        }
        for variants in p.boundaries.values_mut() {
            variants.sort_by_key(|(parts, _)| std::cmp::Reverse(parts.len()));
        }
        (p.phrases.len() == DIM && p.embedding.values().flatten().all(|&(i, _)| i < DIM))
            .then_some(p)
    });
    if !runtime::active() {
        return None;
    }
    PACK.as_ref()
}

fn tokens(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
}

fn grams(words: &[&str], mut visit: impl FnMut(&str, usize, usize)) {
    let mut key = String::new();
    for i in 0..words.len() {
        key.clear();
        for (j, w) in words[i..].iter().take(3).enumerate() {
            if j > 0 {
                key.push(' ');
            }
            key.push_str(w);
            visit(&key, i, j + 1);
        }
    }
}

#[derive(Default)]
pub(super) struct Prediction {
    pub outside: bool,
    pub intent: Option<&'static str>,
}

pub(super) fn predict(t: &str) -> Prediction {
    let Some(m) = pack() else {
        return Prediction::default();
    };
    let words: Vec<_> = tokens(t).take(96).collect();
    let mut scores = [0i32; CLASSES];
    let mut outside = 0i32;
    let mut negative_phrase = false;
    grams(&words, |g, _, n| {
        if let Some(&w) = m.domain.get(g) {
            outside += i32::from(w);
            negative_phrase |= n > 1 && w >= 20;
        }
        if let Some(weights) = m.intent.get(g) {
            for (s, &w) in scores.iter_mut().zip(weights) {
                *s += i32::from(w);
            }
        }
    });
    let mut order: [usize; CLASSES] = std::array::from_fn(|i| i);
    order.sort_unstable_by_key(|&i| -scores[i]);
    let best = scores[order[0]];
    Prediction {
        outside: negative_phrase && outside >= 90,
        intent: (best >= 88 && best - scores[order[1]] >= 45 && outside < 55)
            .then_some(m.kinds[order[0]].as_str()),
    }
}

// High-confidence background tags are used only on retry. Short unknowns,
// identifiers, capitalized words and explicit constraints remain mandatory.
pub(super) fn retry(
    text: &str,
    filters: &[String],
    docs: &[rank::Document],
    anchored: bool,
) -> Vec<(usize, rank::Features)> {
    let Some(m) = pack() else { return vec![] };
    let original: Vec<_> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .take(96)
        .collect();
    let words: Vec<_> = original.iter().map(|w| normalize(w)).collect();
    let mut keep = vec![];
    for (i, term) in filters.iter().enumerate() {
        let mut seen = false;
        let removable = term.len() > 1
            && term.bytes().all(|c| c.is_ascii_alphabetic())
            && m.role.get(term).is_some_and(|r| r[0] >= 98)
            && words
                .iter()
                .enumerate()
                .filter(|(_, w)| *w == term)
                .all(|(j, _)| {
                    seen = true;
                    if original[j].chars().all(char::is_uppercase)
                        || (j > 0 && original[j].starts_with(char::is_uppercase))
                    {
                        return false;
                    }
                    let context = if j == 0 {
                        None
                    } else {
                        m.role.get(&format!("{} {term}", words[j - 1]))
                    };
                    context.is_some_and(|r| r[0] >= 98)
                        || matches!(
                            term.as_str(),
                            "giup"
                                | "dum"
                                | "nho"
                                | "gium"
                                | "check"
                                | "xem"
                                | "cho"
                                | "hoi"
                                | "cai"
                                | "vay"
                                | "nhe"
                                | "nha"
                                | "alo"
                                | "lumus"
                                | "quen"
                                | "voi"
                        )
                });
        if !removable || !seen {
            keep.push(i);
        }
    }
    if keep.len() == filters.len() || keep.is_empty() && !anchored {
        return vec![];
    }
    docs.iter()
        .filter_map(|doc| Some((doc.matching_index(&keep)?, [1.; 5])))
        .collect()
}

// Logistic relevance model trained on title/body pairs and hard negatives.
// Keep exact evidence in the top tier, preserve chronological ties, and
// never promote an incomplete match without semantic support.
pub(super) fn rerank(x: &mut rank::Features, similarity: f32, terms: &[String], source: &str) {
    if x[2] == 1. || similarity == 0. && x[2] == 0. {
        return;
    }
    let Some(m) = pack() else { return };
    let raw = normalize(limited(source));
    let title = raw.lines().next().unwrap_or_default();
    let coverage = terms.iter().filter(|w| has(title, w)).count() as f32 / terms.len() as f32;
    let phrase = f32::from(has(&raw, &terms.join(" ")));
    let inputs = [1., x[2], coverage, phrase, similarity];
    let logit: f32 = inputs.into_iter().zip(m.reranker).map(|(v, w)| v * w).sum();
    if similarity > 0. && logit > 0. {
        let relevance = 1. / (1. + (-logit).exp());
        let lexical = x[1].clamp(0., 1.);
        *x = [1., lexical, 1., 1., 0.6 * relevance + 0.2 * lexical - 0.9];
    } else if logit < 0. && x[2] < 1. && terms.len() > 1 && coverage == 0. {
        // A loose fragment found only in a description is insufficient.
        x[2] = 0.;
    }
}

// Pool learned word/phrase vectors across the whole sentence. A query can
// carry several topics. Anything with no specific topic remains a literal.
pub(super) struct Sentence {
    vector: [f32; DIM],
    required: Vec<usize>,
}

fn project(m: &Pack, words: &[&str], mut covered: impl FnMut(usize, usize)) -> Option<[f32; DIM]> {
    let mut v = [0f32; DIM];
    // A longer expression can contain a different subject ("priority
    // queue" vs "queue"). Accumulate PMI only for the full matching span.
    let mut start = 0;
    while start < words.len() {
        let Some((phrase, i)) = m.boundaries.get(words[start]).and_then(|entries| {
            entries.iter().find(|(parts, _)| {
                parts.len() <= words.len() - start
                    && parts.iter().zip(&words[start..]).all(|(a, b)| a == b)
            })
        }) else {
            start += 1;
            continue;
        };
        let end = start + phrase.len();
        grams(&words[start..end], |g, _, n| {
            if let Some((_, weight)) = m
                .embedding
                .get(g)
                .and_then(|weights| weights.iter().find(|(topic, _)| topic == i))
            {
                v[*i] += f32::from(*weight) * n as f32;
            }
        });
        if v[*i] > 0. {
            covered(start, end - start);
        }
        start = end;
    }
    let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm == 0. {
        return None;
    }
    Some(v.map(|x| x / norm))
}

impl Sentence {
    pub(super) fn new(filters: &[String]) -> Option<Self> {
        if filters.is_empty() {
            return None;
        }
        let m = pack()?;
        let words: Vec<_> = filters.iter().map(String::as_str).collect();
        let mut known = vec![false; filters.len()];
        let vector = project(m, &words, |i, n| known[i..i + n].fill(true))?;
        let required = (0..filters.len()).filter(|&i| !known[i]).collect();
        Some(Self { vector, required })
    }

    pub(super) fn score(&self, doc: &rank::Document, words: &str) -> Option<f32> {
        doc.matching_index(&self.required)?;
        let m = pack()?;
        // Long articles can mention many unrelated topics. Keep the full
        // query vector, compare against overlapping local passages and keep
        // the original strict checks on literal constraints and topic coverage.
        let tokens: Vec<_> = tokens(limited(words)).collect();
        let score = |span: &[&str]| {
            let document = project(m, span, |_, _| {})?;
            let mut cosine = 0.;
            for (&q, d) in self.vector.iter().zip(document) {
                if q > 0. && d == 0. {
                    return None;
                }
                cosine += q * d;
            }
            (cosine >= 0.82).then_some(cosine)
        };
        if tokens.len() <= 128 {
            return score(&tokens);
        }
        let mut best = score(&tokens[..tokens.len().min(512)]);
        for start in (0..tokens.len()).step_by(96) {
            if best.is_some_and(|s| s >= 1.) {
                break;
            }
            let end = (start + 128).min(tokens.len());
            if let Some(s) = score(&tokens[start..end]) {
                best = Some(best.map_or(s, |b| b.max(s)));
            }
            if end == tokens.len() {
                break;
            }
        }
        best
    }
}

#[cfg(test)]
#[test]
fn trained_heads_and_contextual_retry_are_guarded() {
    set_edge_ai_enabled(true);
    assert_eq!(predict("mai co lich hoc khong").intent, Some("lessons"));
    assert!(predict("thay cham bai chua").outside);
    let filters = ["cs102".to_owned(), "alo".to_owned()];
    let docs = [rank::Document::new(2, "cs102", &filters).unwrap()];
    assert_eq!(retry("alo CS102", &filters, &docs, true).len(), 1);
    assert!(retry("ALO CS102", &filters, &docs, true).is_empty());
    set_edge_ai_enabled(false);
    assert!(pack().is_none());
    assert!(predict("mai co lich hoc khong").intent.is_none());
    assert!(retry("alo CS102", &filters, &docs, true).is_empty());
}

#[cfg(test)]
#[test]
fn semantic_match_beyond_first_512_tokens_keeps_literal_requirements() {
    set_edge_ai_enabled(true);
    let text = format!("{}first in first out", "xyz ".repeat(610));
    let filters = vec!["fifo".to_owned()];
    let doc = rank::Document::new(0, &text, &filters).unwrap();
    assert!(
        Sentence::new(&filters)
            .unwrap()
            .score(&doc, &text)
            .is_some()
    );
    let filters = vec!["fifo".to_owned(), "zz843".to_owned()];
    assert!(rank::Document::new(0, &text, &filters).is_none());
    let filters = vec!["fifo".to_owned(), "zztopic".to_owned()];
    let doc = rank::Document::new(0, &text, &filters).unwrap();
    assert!(
        Sentence::new(&filters)
            .unwrap()
            .score(&doc, &text)
            .is_none()
    );
}
