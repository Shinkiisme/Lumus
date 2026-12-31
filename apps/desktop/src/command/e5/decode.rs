// Decode legal label sequences and clause boundaries. Scores stay in log space.
use super::*;
use std::ops::Range;
const K: usize = 16;
type Weights = HashMap<String, Vec<f32>>;
pub(super) struct Sentence<'a> {
    pub text: &'a str,
    pub offsets: &'a [Range<usize>],
    pub words: &'a [String],
    pub marks: &'a [u8],
}
fn best<T: Ord>(mut v: Vec<(f64, T)>, k: usize) -> Vec<(f64, T)> {
    v.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    v.truncate(k);
    v
}
fn combine(a: &Beam, b: &Beam, sep: &str) -> Beam {
    best(
        a.iter()
            .flat_map(|(s, x)| {
                b.iter().map(move |(t, y)| {
                    let join = if x.is_empty() || y.is_empty() {
                        ""
                    } else {
                        sep
                    };
                    (s + t, format!("{x}{join}{y}"))
                })
            })
            .collect(),
        K,
    )
}
fn project(w: &Weights, key: &str, x: &[f32]) -> Vec<f64> {
    let bias = w.get(&format!("{key}.bias"));
    w[&format!("{key}.weight")]
        .chunks_exact(x.len())
        .enumerate()
        .map(|(i, row)| {
            let dot: f32 = row.iter().zip(x).map(|(a, b)| a * b).sum();
            (dot + bias.map_or(0., |v| v[i])) as f64
        })
        .collect()
}
fn log_probs(mut v: Vec<f64>) -> Vec<f64> {
    let m = v.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let z = m + v.iter().map(|x| (x - m).exp()).sum::<f64>().ln();
    for a in &mut v {
        *a -= z
    }
    v
}
fn pooled(x: &[f32]) -> Vec<f32> {
    let mut p = vec![0.; 768];
    p[384..].fill(f32::NEG_INFINITY);
    for row in x.as_chunks::<384>().0.iter() {
        for (i, &v) in row.iter().enumerate() {
            p[i] += v;
            p[i + 384] = p[i + 384].max(v);
        }
    }
    for v in &mut p[..384] {
        *v /= (x.len() / 384) as f32
    }
    p
}
fn heads(w: &Weights, l: &runtime::Labels, x: &[f32], prev: Option<&[f32]>) -> Beam {
    let p = pooled(x);
    let mut logits: Vec<_> = ["op", "kind", "flag"]
        .into_iter()
        .flat_map(|k| project(w, k, &p))
        .collect();
    if let Some(old) = prev {
        for (a, b) in logits.iter_mut().zip(project(w, "prev", &pooled(old))) {
            *a += b
        }
    }
    let mut hs = vec![(0., String::new())];
    let mut pos = 0;
    for labels in [&l.ops, &l.kinds] {
        let scores = log_probs(logits[pos..pos + labels.len()].to_vec());
        let choices = scores
            .into_iter()
            .zip(
                labels
                    .iter()
                    .map(|s| if s == "-" { String::new() } else { s.clone() }),
            )
            .collect();
        hs = combine(&hs, &choices, " ");
        pos += labels.len()
    }
    for (flag, &z) in l.flags.iter().zip(&logits[pos..]) {
        hs = combine(
            &hs,
            &vec![
                (-z.exp().ln_1p(), String::new()),
                (-(-z).exp().ln_1p(), flag.clone()),
            ],
            " ",
        );
    }
    hs
}
// An I tag may only continue a matching B or I. All other tags share the
// same top K predecessors, so no dense tag × tag × K tensor is needed.
fn paths(w: &Weights, tags: &[String], x: &[f32]) -> Vec<(f64, Vec<usize>)> {
    let mut last = vec![vec![]; tags.len()];
    let mut top = vec![(0., vec![])];
    for row in x.as_chunks::<384>().0.iter() {
        let scores = log_probs(project(w, "tag", row));
        let mut next = Vec::with_capacity(tags.len());
        for (j, tag) in tags.iter().enumerate() {
            let candidates;
            let predecessors = if let Some(field) = tag.strip_prefix("I-") {
                candidates = best(
                    tags.iter()
                        .zip(&last)
                        .filter(|(s, _)| s.get(2..) == Some(field))
                        .flat_map(|(_, v)| v.iter().cloned())
                        .collect(),
                    K,
                );
                &candidates
            } else {
                &top
            };
            let group: Vec<_> = predecessors
                .iter()
                .map(|(s, path): &(f64, Vec<usize>)| {
                    let mut v = path.clone();
                    v.push(j);
                    (*s + scores[j], v)
                })
                .collect();
            next.push(group);
        }
        top = best(next.iter().flatten().cloned().collect(), K);
        last = next;
    }
    top
}
fn fields(s: &Sentence, tags: &[String], path: &[usize], start: usize) -> ReadResult<String> {
    let mut out = String::new();
    let mut i = 0;
    while i < path.len() {
        if path[i] == 0 {
            i += 1;
            continue;
        }
        let name = &tags[path[i]][2..];
        let mut j = i + 1;
        while j < path.len() && tags[path[j]].strip_prefix("I-") == Some(name) {
            j += 1
        }
        let v = input::source_field(
            s.text,
            s.offsets[start + i].start..s.offsets[start + j - 1].end,
        )?;
        out.push_str(&format!(" | {name}: {v}"));
        i = j;
    }
    Ok(out)
}
fn cuts(w: &Weights, x: &[f32]) -> Vec<(f64, Vec<usize>)> {
    let mut groups = vec![(0., vec![0])];
    for (i, row) in x.as_chunks::<384>().0.iter().enumerate().skip(1) {
        let p = log_probs(project(w, "cut", row));
        let mut next = vec![];
        for (s, mut starts) in groups {
            next.push((s + p[0], starts.clone()));
            starts.push(i);
            next.push((s + p[1], starts));
        }
        groups = best(next, 4);
    }
    groups
}

impl Reader {
    pub(super) fn decode(&mut self, h: usize, s: &Sentence) -> ReadResult<Beam> {
        let x = self.vectors(h, s.words, s.marks)?;
        let splits = cuts(&self.weights[h], &x);
        let limit = splits[0].0 - 4.;
        let local = h == 0
            && splits[0].1.len() <= 3
            && splits
                .iter()
                .any(|(p, v)| *p >= limit && (2..=3).contains(&v.len()));
        let global = if local {
            vec![]
        } else {
            paths(&self.weights[h], &self.labels.tags, &x)
        };
        let mut cache = HashMap::<(usize, usize, Option<usize>), Beam>::new();
        let mut plans = HashMap::<String, f64>::new();
        for (sc, mut starts) in splits {
            if local && (sc < limit || starts.len() > 3) {
                continue;
            }
            starts.push(s.words.len());
            let mut hs = vec![(sc, String::new())];
            let mut prev = None;
            for ab in starts.windows(2) {
                let (a, b) = (ab[0], ab[1]);
                let key = (a, b, prev);
                let v = &x[a * 384..b * 384];
                if let std::collections::hash_map::Entry::Vacant(entry) = cache.entry(key) {
                    let mut mixed = vec![];
                    if local && (a > 0 || b < s.words.len()) {
                        let sub = self.vectors(h, &s.words[a..b], &s.marks[a..b])?;
                        mixed.extend(v.iter().zip(sub).map(|(g, l)| 0.55 * g + 0.45 * l));
                    }
                    let v = if mixed.is_empty() { v } else { &mixed };
                    let w = &self.weights[h];
                    let mut choices = heads(w, &self.labels, v, prev.map(|j| &x[j * 384..a * 384]));
                    if local {
                        let slots = paths(w, &self.labels.tags, v)
                            .into_iter()
                            .map(|(p, t)| Ok((p, fields(s, &self.labels.tags, &t, a)?)))
                            .collect::<ReadResult<_>>()?;
                        choices = combine(&choices, &slots, "");
                    }
                    entry.insert(choices);
                }
                hs = combine(&hs, &cache[&key], " ; ");
                prev = Some(a);
            }
            let mut add = |p: String, score: f64| {
                plans
                    .entry(p)
                    .and_modify(|s| *s = s.max(score))
                    .or_insert(score);
            };
            if local {
                for (score, p) in hs {
                    add(p, score)
                }
            } else {
                for (sl, tags) in &global {
                    let slots = starts
                        .windows(2)
                        .map(|ab| fields(s, &self.labels.tags, &tags[ab[0]..ab[1]], ab[0]))
                        .collect::<ReadResult<Vec<_>>>()?;
                    for (score, p) in &hs {
                        let full = p
                            .split(" ; ")
                            .zip(&slots)
                            .map(|(a, b)| format!("{a}{b}"))
                            .collect::<Vec<_>>()
                            .join(" ; ");
                        add(full, sl + score);
                    }
                }
            }
        }
        Ok(best(plans.into_iter().map(|(p, s)| (s, p)).collect(), K))
    }
}
