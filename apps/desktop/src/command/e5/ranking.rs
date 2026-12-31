#[test]
fn thresholds() {
    use serde_json::json;
    assert_eq!(
        key(&[json!({"show":["b","a","b"]})]),
        key(&[json!({"show":["a","b"]})])
    );
    assert_eq!(visible(&[0.8, 0.2]), 1);
    assert_eq!(visible(&[0.79, 0.16, 0.05]), 3);
    assert_eq!(visible(&[0.79, 0.17, 0.04]), 2);
    assert_eq!(visible(&[]), 0);
}

use super::super::{Kind, flat, plan};
use super::*;
use serde_json::Value;
use std::collections::HashSet;

type Set = HashSet<String>;
fn tokens(s: &str) -> Vec<String> {
    flat(s)
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect()
}
fn digits(s: &str) -> impl Iterator<Item = &str> {
    s.split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
}

struct Names<'a> {
    names: HashMap<&'a str, Vec<(&'a str, Vec<String>)>>,
    by_id: HashMap<&'a str, Set>,
    query: Set,
    mentioned: Set,
}
impl<'a> Names<'a> {
    fn new(text: &str, world: &'a World) -> Self {
        let mut names: HashMap<&str, Vec<(&str, Vec<String>)>> = HashMap::new();
        let query: Set = tokens(text).into_iter().collect();
        let mut mentioned = Set::new();
        let mut by_id = HashMap::new();
        let mut seen = HashSet::new();
        for x in world.things {
            let mut words = Set::new();
            let title = if matches!(x.kind, Kind::Task | Kind::Deadline) {
                x.name.as_str()
            } else {
                ""
            };
            for (slot, name) in [
                ("course", x.course.as_str()),
                ("item", title),
                ("label", x.label.as_str()),
            ] {
                if name.is_empty() || name.contains(['|', ';', '\n', '\r']) {
                    continue;
                }
                let parts = tokens(name);
                if slot != "label" {
                    if parts.iter().all(|t| query.contains(t)) {
                        mentioned.extend(parts.iter().cloned())
                    }
                    words.extend(parts.iter().cloned());
                }
                if seen.insert((slot, name)) {
                    names.entry(slot).or_default().push((name, parts))
                }
            }
            by_id.insert(x.id.as_str(), words);
        }
        Self {
            names,
            query,
            mentioned,
            by_id,
        }
    }
    fn resolve(&self, k: &str, value: &str) -> Option<&str> {
        let q = tokens(value);
        if !q
            .iter()
            .any(|s| s.chars().count() > 1 && s.chars().all(char::is_alphabetic))
        {
            return None;
        }
        let mut hit = None;
        for (name, parts) in self.names.get(k)? {
            if parts == &q {
                return None;
            }
            let acronym = k != "item"
                && parts.len() > 1
                && q.len() == 1
                && q[0]
                    == parts
                        .iter()
                        .filter_map(|p| p.chars().next())
                        .collect::<String>();
            if acronym || parts.windows(q.len()).any(|s| s == q) {
                if hit.is_some() {
                    return None;
                }
                hit = Some(*name)
            }
        }
        hit
    }
    fn link(&self, step: &str) -> String {
        let mut it = step.split(" | ");
        let head = it.next().unwrap_or_default();
        if it.clone().any(|s| s.starts_with('x'))
            || head
                .split_whitespace()
                .any(|s| matches!(s, "all" | "onward" | "it" | "none" | "cannot" | "delete"))
        {
            return step.into();
        }
        let mut result = head.to_owned();
        for field in it {
            result.push_str(" | ");
            if let Some((k, v)) = field.split_once(": ")
                && let Some(full) = self.resolve(k, v)
            {
                result.push_str(&format!("{k}: {full}"))
            } else {
                result.push_str(field)
            }
        }
        result
    }
}

pub(super) fn key(effects: &[Value]) -> Vec<String> {
    let mut v: Vec<_> = effects
        .iter()
        .cloned()
        .map(|mut e| {
            if let Some(Value::Array(ids)) = e.get_mut("show") {
                ids.sort_by(|a, b| a.as_str().cmp(&b.as_str()));
                ids.dedup();
            }
            e.to_string()
        })
        .collect();
    v.sort();
    v
}
fn writes(e: &[Value]) -> bool {
    !e.iter().any(|v| v.get("ask").is_some())
        && e.iter()
            .any(|v| ["id", "new", "sessions"].iter().any(|k| v.get(k).is_some()))
}

#[derive(Debug)]
pub(super) struct Reading {
    pub steps: Vec<plan::Step>,
    pub effects: Vec<Value>,
    pub p: f64,
}
struct Candidate<'a> {
    plan: &'a str,
    key: Vec<String>,
    reading: Reading,
}
fn distance(p: &str) -> usize {
    p.split(" ; ")
        .map(|s| {
            1 + usize::from(
                s.split(" | ")
                    .next()
                    .unwrap_or_default()
                    .split_whitespace()
                    .any(|w| w == "onward"),
            )
        })
        .sum::<usize>()
        - 1
}
fn features(
    text: &str,
    names: &Names,
    c: &Candidate,
    base: &Candidate,
    weights: &HashMap<String, f64>,
) -> f64 {
    let e = &c.reading.effects;
    let mut score = 0.;
    let mut f = |name: &str, v: f64| score += weights.get(name).copied().unwrap_or_default() * v;
    let write = writes(e);
    let mut touched = HashSet::new();
    let mut outputs = HashSet::new();
    for v in e {
        if let Some(id) = v["id"].as_str() {
            touched.insert(id);
        }
        if let Some(ids) = v["show"].as_array() {
            touched.extend(ids.iter().filter_map(Value::as_str))
        }
        if let Some(obj) = v.as_object() {
            outputs.extend(obj.keys().map(String::as_str).filter(|k| *k != "id"))
        }
    }
    let referred: Set = touched
        .iter()
        .filter_map(|id| names.by_id.get(id))
        .flatten()
        .cloned()
        .collect();
    f("size", (touched.len() as f64).ln_1p());
    f("outputs", outputs.len() as f64);
    f("hit", names.query.intersection(&referred).count() as f64);
    f("miss", names.mentioned.difference(&referred).count() as f64);
    for (k, yes) in [
        ("none", e.is_empty()),
        ("ask", e.iter().any(|v| v.get("ask").is_some())),
        ("write", write),
        (
            "empty",
            e.iter()
                .any(|v| v["show"].as_array().is_some_and(Vec::is_empty)),
        ),
        ("many", touched.len() > 1),
        ("same", c.key == base.key),
        ("promote", write && !writes(&base.reading.effects)),
        ("reject", !write && writes(&base.reading.effects)),
    ] {
        if yes {
            f(k, 1.)
        }
    }
    let mut numbers: Vec<_> = digits(text).collect();
    let mut entities = Set::new();
    let mut unused = 0;
    let mut add = false;
    for step in c.plan.split(" ; ") {
        f("steps", 1.);
        let mut fields = step.split(" | ");
        let mut head = fields.next().unwrap_or_default().split_whitespace();
        let op = head.next().unwrap_or_default();
        add |= op == "add";
        f(&format!("op.{op}"), 1.);
        for flag in head {
            f(&format!("mod.{flag}"), 1.)
        }
        if fields.clone().next().is_none() {
            f("bare", 1.)
        }
        let mut seen = HashSet::new();
        for field in fields {
            let Some((k, v)) = field.split_once(": ") else {
                continue;
            };
            f(&format!("slot.{k}"), 1.);
            f("nslots", 1.);
            if !seen.insert(k) {
                f("repeated", 1.)
            }
            let words = tokens(v);
            f("covered", words.len() as f64);
            for n in digits(v) {
                if let Some(i) = numbers.iter().position(|m| *m == n) {
                    numbers.swap_remove(i);
                }
            }
            if matches!(k.trim_start_matches('x'), "course" | "item") {
                let terms: Set = words.into_iter().collect();
                let mut best = 0.0f64;
                for group in ["course", "item"] {
                    for (_, parts) in names.names.get(group).into_iter().flatten() {
                        let n: Set = parts.iter().cloned().collect();
                        best = best.max(
                            terms.intersection(&n).count() as f64
                                / terms.union(&n).count().max(1) as f64,
                        )
                    }
                }
                f("match", best);
                entities.extend(terms);
            }
            if matches!(k, "room" | "time" | "day" | "before") {
                if digits(v).next().is_some() {
                    f(&format!("numeric.{k}"), 1.)
                }
                if outputs.contains(k)
                    || (k == "day" && outputs.contains("date"))
                    || (k == "before" && outputs.contains("remind"))
                {
                    f(&format!("copied.{k}"), 1.)
                } else {
                    unused += 1
                }
            }
        }
    }
    if write && !add {
        f("unused", unused as f64)
    }
    f("missing_digits", numbers.len() as f64);
    f(
        "assigned",
        entities.intersection(&names.mentioned).count() as f64,
    );
    f(
        "unassigned",
        names.mentioned.difference(&entities).count() as f64,
    );
    f("distance", distance(c.plan) as f64);
    score
}
pub(super) fn read(text: &str, world: &World) -> ReadResult<Vec<Reading>> {
    let (mut beams, weights) = with_reader(|r| Ok((r.beams(text, world)?, r.rank.clone())))?;
    let names = Names::new(text, world);
    for beam in &mut beams {
        for i in 0..beam.len() {
            let (s, p) = &beam[i];
            let linked = p
                .split(" ; ")
                .map(|step| names.link(step))
                .collect::<Vec<_>>()
                .join(" ; ");
            if !beam.iter().any(|(_, q)| q == &linked) {
                beam.push((*s - 1., linked))
            }
        }
    }
    let mut candidates = Vec::new();
    let mut ids = HashMap::new();
    for (_, p) in beams.iter().flatten() {
        if ids.contains_key(p) {
            continue;
        }
        let steps = plan::parse(p);
        let effects = plan::run(&steps, world);
        ids.insert(p, candidates.len());
        candidates.push(Candidate {
            plan: p,
            key: if effects.is_empty() {
                vec![p.clone()]
            } else {
                key(&effects)
            },
            reading: Reading {
                steps,
                effects,
                p: 0.,
            },
        });
    }
    if candidates.is_empty() {
        return Err(ReadError::Invalid);
    }
    let mut base = 0;
    for i in 1..beams[0].len() {
        let adjusted = |i: usize| beams[0][i].0 - distance(&beams[0][i].1) as f64;
        if adjusted(i) > adjusted(base) {
            base = i
        }
    }
    if writes(&candidates[base].reading.effects) && !writes(&candidates[0].reading.effects) {
        base = 0
    }
    let mut scores = Vec::new();
    for c in &candidates {
        let mut s = features(text, &names, c, &candidates[base], &weights);
        let count = candidates.iter().filter(|d| c.key == d.key).count();
        s += weights["support"] * count as f64 / candidates.len() as f64;
        for (j, beam) in beams.iter().enumerate() {
            let (mut gap, mut best, mut mass, mut total) = (None, None, 0., 0.);
            for (score, p) in beam {
                let g = score - beam[0].0;
                if p == c.plan {
                    gap = Some(g)
                }
                if candidates[ids[p]].key == c.key {
                    best.get_or_insert(g);
                    mass += g.exp()
                }
                total += g.exp();
            }
            for (k, v) in [
                ("gap", gap.unwrap_or(-10.).max(-10.)),
                ("best", best.unwrap_or(-10.).max(-10.)),
                ("top", f64::from(gap == Some(0.))),
                ("agrees", f64::from(best == Some(0.))),
                ("seen", f64::from(gap.is_some())),
                ("prob", mass / total),
            ] {
                s += weights[&format!("b{j}.{k}")] * v;
            }
        }
        if !s.is_finite() {
            return Err(ReadError::Invalid);
        }
        scores.push(s);
    }
    let mut sorted: Vec<_> = candidates.into_iter().zip(scores).collect();
    sorted.sort_by(|a, b| b.1.total_cmp(&a.1));
    let high = sorted[0].1;
    let mut seen = HashSet::new();
    let mut result = vec![];
    let mut total = 0.;
    for (mut c, s) in sorted {
        if seen.insert(c.key) {
            c.reading.p = (s - high).exp();
            total += c.reading.p;
            result.push(c.reading)
        }
    }
    for r in &mut result {
        r.p /= total
    }
    Ok(result)
}
pub(super) fn visible(p: &[f64]) -> usize {
    match p.first() {
        None => 0,
        Some(v) if *v >= 0.8 => 1,
        _ => 1 + p.iter().skip(1).take(2).take_while(|v| **v >= 0.05).count(),
    }
}
