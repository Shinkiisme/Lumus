use super::{World, matching, read};
use crate::intelligence::hybrid::features;
use flate2::{Decompress, FlushDecompress, Status};
use serde::Deserialize;
use std::{
    collections::{HashMap, HashSet},
    ops::Range,
    sync::LazyLock,
};

#[derive(Deserialize)]
struct Intent {
    rows: Vec<(String, f64, f64)>,
    mask: HashMap<String, Option<String>>,
    #[serde(skip)]
    weights: Vec<u8>,
}
#[derive(Deserialize)]
struct Tagger {
    tags: Vec<String>,
    states: HashMap<String, Vec<(usize, f64)>>,
    trans: Vec<Vec<f64>>,
}
#[derive(Deserialize)]
struct Split {
    start: HashSet<String>,
    join: HashSet<String>,
    bias: f64,
    weights: HashMap<String, f64>,
}

fn load<T: serde::de::DeserializeOwned>(data: &[u8]) -> (T, Vec<u8>) {
    let mut bytes = Vec::with_capacity(8_000_000);
    let mut decoder = Decompress::new(true);
    let status = decoder
        .decompress_vec(data, &mut bytes, FlushDecompress::Finish)
        .expect("invalid compressed command weights");
    assert!(
        status == Status::StreamEnd && decoder.total_in() == data.len() as u64,
        "unexpected command file length"
    );
    let end = bytes
        .iter()
        .position(|&b| b == b'\n')
        .expect("missing command file header");
    let header = serde_json::from_slice(&bytes[..end]).expect("invalid command file header");
    (header, bytes.split_off(end + 1))
}
const WIDTH: usize = 65536;
static INTENT: LazyLock<Intent> = LazyLock::new(|| {
    let (mut head, weights) = load::<Intent>(include_bytes!("models/intent.bin"));
    assert!(
        !head.rows.is_empty() && weights.len() == WIDTH * head.rows.len(),
        "wrong intent matrix size"
    );
    assert!(
        head.rows.iter().all(|(name, scale, _)| *scale > 0.
            && (silent(name) || super::Act::from_label(name).is_some())),
        "unknown intent or invalid scale"
    );
    head.weights = weights;
    head
});
static TAGGER: LazyLock<Tagger> = LazyLock::new(|| {
    let (tagger, rest) = load::<Tagger>(include_bytes!("models/tagger.bin"));
    let n = tagger.tags.len();
    assert!(
        rest.is_empty()
            && n > 0
            && tagger.trans.len() == n
            && tagger.trans.iter().all(|r| r.len() == n)
            && tagger.states.values().flatten().all(|&(i, _)| i < n),
        "wrong tagger matrix size"
    );
    tagger
});
static SPLIT: LazyLock<Split> = LazyLock::new(|| {
    let (split, rest) = load::<Split>(include_bytes!("models/split.bin"));
    assert!(
        rest.is_empty() && !split.weights.is_empty(),
        "invalid split weights"
    );
    split
});

#[cfg(test)]
pub(super) fn preload() {
    LazyLock::force(&INTENT);
    LazyLock::force(&TAGGER);
    LazyLock::force(&SPLIT);
}

pub(super) struct Tags {
    pub labels: Vec<&'static str>,
    marginal: Vec<Vec<f64>>,
}

fn field(tag: &str) -> &str {
    tag.get(2..).unwrap_or_default()
}

impl Tags {
    pub fn spans<'a>(&'a self, name: &'a str) -> impl Iterator<Item = Range<usize>> + 'a {
        self.labels.iter().enumerate().filter_map(move |(i, &tag)| {
            if field(tag) != name
                || (tag.starts_with("I-") && i > 0 && field(self.labels[i - 1]) == name)
            {
                return None;
            }
            let n = self.labels[i + 1..]
                .iter()
                .take_while(|t| t.starts_with("I-") && field(t) == name)
                .count();
            Some(i..i + 1 + n)
        })
    }
    pub fn prob(&self, r: &Range<usize>, names: &[&str]) -> f64 {
        let total = r
            .clone()
            .map(|i| {
                names
                    .iter()
                    .map(|name| {
                        TAGGER
                            .tags
                            .iter()
                            .zip(&self.marginal[i])
                            .filter_map(|(tag, &p)| (field(tag) == *name).then_some(p))
                            .sum::<f64>()
                    })
                    .fold(0., f64::max)
            })
            .sum::<f64>();
        (total / r.len().max(1) as f64).max(0.001)
    }
}

fn shape(w: &str) -> char {
    if w.bytes().all(|b| b.is_ascii_digit()) {
        'n'
    } else if re!(r"^\d+[:hg]\d*$").is_match(w) {
        'h'
    } else if re!(r"^\d+/\d+").is_match(w) {
        'd'
    } else if re!(format!("^{}$", read::ROOM)).is_match(w) {
        'r'
    } else if w.bytes().any(|b| b.is_ascii_digit()) {
        'm'
    } else {
        'a'
    }
}

pub(super) fn tag(words: &[String], f: &[String], world: &World) -> Tags {
    let text = f.join(" ");
    let mut offset = 0;
    let positions: Vec<_> = f
        .iter()
        .map(|w| {
            let p = offset;
            offset += w.len() + 1;
            p
        })
        .collect();
    let mut marks = vec![String::new(); f.len()];
    let mut mark = |r: Range<usize>, c: char| {
        for (i, p) in positions.iter().enumerate() {
            if r.contains(p) {
                marks[i].push(c)
            }
        }
    };
    for (r, _) in read::days(&text, world.now.date()) {
        mark(r, 'D')
    }
    for m in re!(read::ROOM).find_iter(&text) {
        mark(m.range(), 'R')
    }
    for (r, _) in read::clocks(&text) {
        if re!(r"gio|\d ?h|\dg|:|ruoi|\b(?:sang|chieu|toi|trua)").is_match(&text[r.clone()]) {
            mark(r, 'T')
        }
    }
    let mut courses = vec![None; f.len()];
    for hit in matching::courses(f, world) {
        for c in &mut courses[hit.span] {
            if hit.score > 0.7 {
                *c = Some('s')
            } else if c.is_none() {
                *c = Some('w')
            }
        }
    }
    let items = matching::items(f, world).1;
    let shapes: Vec<_> = f.iter().map(|w| shape(w)).collect();
    let mut scores = vec![vec![0.; TAGGER.tags.len()]; f.len()];
    for (i, row) in scores.iter_mut().enumerate() {
        let mut add = |key: &str| {
            if let Some(weights) = TAGGER.states.get(key) {
                for &(j, v) in weights {
                    row[j] += v
                }
            }
        };
        add("b");
        add(&format!("w{}", words[i]));
        add(&format!("p{}", f[i].chars().take(2).collect::<String>()));
        for k in -3..=3 {
            let j = i.wrapping_add_signed(k);
            if j >= f.len() {
                add(&format!("{k}x"));
                continue;
            }
            add(&format!("{k}f{}", f[j]));
            add(&format!("{k}s{}", shapes[j]));
            for m in marks[j].chars() {
                add(&format!("{k}m{m}"))
            }
            if let Some(c) = courses[j] {
                add(&format!("{k}C{c}"))
            }
            if items[j] {
                add(&format!("{k}I"))
            }
            if (-2..=1).contains(&k) && j + 1 < f.len() {
                add(&format!("{k}g{} {}", f[j], f[j + 1]))
            }
        }
    }
    decode(scores)
}

fn normalize(p: &mut [f64]) {
    let sum = p.iter().sum::<f64>();
    for x in p {
        *x /= sum
    }
}

fn decode(mut emission: Vec<Vec<f64>>) -> Tags {
    let n = TAGGER.tags.len();
    let len = emission.len();
    let mut back = vec![vec![0; n]; len];
    let mut best = emission[0].clone();
    for i in 1..len {
        let mut next = vec![f64::NEG_INFINITY; n];
        for (a, &score) in best.iter().enumerate() {
            for (b, v) in next.iter_mut().enumerate() {
                let q = score + TAGGER.trans[a][b];
                if q > *v {
                    *v = q;
                    back[i][b] = a
                }
            }
        }
        for (x, e) in next.iter_mut().zip(&emission[i]) {
            *x += e
        }
        best = next;
    }
    let mut j = (0..n)
        .rev()
        .max_by(|&a, &b| best[a].total_cmp(&best[b]))
        .unwrap();
    let mut labels = vec![""; len];
    for i in (0..len).rev() {
        labels[i] = TAGGER.tags[j].as_str();
        j = back[i][j];
    }
    // Rescale each forward and backward row to keep long sentences in range.
    let trans: Vec<_> = TAGGER
        .trans
        .iter()
        .map(|r| r.iter().map(|x| x.exp()).collect::<Vec<_>>())
        .collect();
    for x in emission.iter_mut().flatten() {
        *x = x.exp()
    }
    let mut marginal = emission.clone();
    normalize(&mut marginal[0]);
    for i in 1..len {
        let (prev, cur) = marginal.split_at_mut(i);
        for (b, x) in cur[0].iter_mut().enumerate() {
            *x *= prev[i - 1]
                .iter()
                .zip(&trans)
                .map(|(p, r)| p * r[b])
                .sum::<f64>();
        }
        normalize(&mut cur[0]);
    }
    let mut beta = vec![1.; n];
    for i in (1..len).rev() {
        for (x, e) in beta.iter_mut().zip(&emission[i]) {
            *x *= e
        }
        beta = trans
            .iter()
            .map(|row| row.iter().zip(&beta).map(|(x, y)| x * y).sum())
            .collect();
        normalize(&mut beta);
        for (x, y) in marginal[i - 1].iter_mut().zip(&beta) {
            *x *= y
        }
        normalize(&mut marginal[i - 1]);
    }
    Tags { labels, marginal }
}

pub(super) type Scores = Vec<(&'static str, f64)>;
pub(super) fn top(scores: &Scores) -> (&'static str, f64) {
    *scores
        .iter()
        .rev()
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap()
}
pub(super) fn silent(k: &str) -> bool {
    matches!(k, "question" | "none")
}

pub(super) fn classify(f: &[String], tags: &[&str]) -> Scores {
    let mut masked = vec![];
    for (w, &t) in f.iter().zip(tags) {
        if let Some(Some(s)) = INTENT.mask.get(field(t)) {
            if t.starts_with('B') || masked.last() != Some(&s.as_str()) {
                masked.push(s.as_str())
            }
        } else {
            masked.push(w)
        }
    }
    let bins = features(&format!("{} {}", f.join(" "), masked.join(" ")), 2);
    let mut scores: Scores = INTENT
        .rows
        .iter()
        .zip(INTENT.weights.as_chunks::<WIDTH>().0)
        .map(|((k, scale, bias), row)| {
            let sum: i32 = bins.iter().map(|&b| i32::from(row[b] as i8)).sum();
            (k.as_str(), bias + scale * f64::from(sum))
        })
        .collect();
    let max = top(&scores).1;
    for (_, p) in &mut scores {
        *p = (*p - max).exp()
    }
    rescale(&mut scores);
    scores
}
pub(super) fn rescale(scores: &mut Scores) {
    let sum: f64 = scores.iter().map(|x| x.1).sum();
    for (_, p) in scores {
        *p /= sum
    }
}

pub(super) fn split(f: &[String], tags: &[&str], stops: &[usize]) -> Option<usize> {
    let mut best = (0., None);
    for k in 2..f.len() - 1 {
        let comma = stops.contains(&k);
        if !comma && !SPLIT.start.contains(&f[k]) {
            continue;
        }
        let weight = |name: &str| SPLIT.weights.get(name).copied().unwrap_or_default();
        let mut score = SPLIT.bias
            + weight("b")
            + weight(&format!("w{}", f[k]))
            + weight(&format!("n{}", f[k + 1]))
            + weight(&format!("p{}", f[k - 1]))
            + weight(&format!("wn{}{}", f[k], f[k + 1]));
        if comma {
            score += weight("comma")
        }
        if f.len() - k < 3 {
            score += weight("short")
        }
        let mut side = |prefix: &str, r: Range<usize>| {
            let fields: HashSet<_> = tags[r.clone()]
                .iter()
                .map(|t| field(t))
                .filter(|s| !s.is_empty())
                .collect();
            for t in &fields {
                score += weight(&format!("{prefix}{t}"))
            }
            let p = classify(&f[r.clone()], &tags[r]);
            let (g, q) = top(&p);
            let sure = if silent(g) { 0. } else { q };
            let cmd = 1. - p.iter().filter(|x| silent(x.0)).map(|x| x.1).sum::<f64>();
            score +=
                cmd * weight(&format!("{prefix}cmd")) + sure * weight(&format!("{prefix}sure"));
            (fields, g, sure)
        };
        let (l, a, x) = side("L", 0..k);
        let (r, b, y) = side("R", k..f.len());
        for t in l.intersection(&r) {
            score += weight(&format!("both{t}"))
        }
        score += x.min(y) * weight("bothsure");
        if a != b {
            score += x.min(y) * weight("differ")
        }
        if score >= 0. && (best.1.is_none() || score > best.0) {
            best = (score, Some(k))
        }
    }
    best.1
}
pub(super) fn join(s: &str) -> bool {
    SPLIT.join.contains(s) || matches!(s, "do" | "nha" | "nhe")
}

#[test]
#[should_panic(expected = "unexpected command file length")]
fn reject_truncated_weights() {
    let data = include_bytes!("models/intent.bin");
    load::<Intent>(&data[..data.len() - 1]);
}

#[test]
#[should_panic(expected = "invalid command file header")]
fn reject_wrong_weights() {
    load::<Split>(include_bytes!("models/tagger.bin"));
}
