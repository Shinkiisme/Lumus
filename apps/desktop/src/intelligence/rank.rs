// Local query ranking. No student text or derived index is persisted.
use super::*;
use std::collections::HashMap;

pub(super) type Features = [f32; 5];
const WEIGHTS: Features = include!("rank_weights.in");

// Longest phrase first, before generic query words like "co" disappear.
type Aliases = HashMap<&'static str, Vec<(Vec<&'static str>, std::borrow::Cow<'static, str>)>>;
fn build_aliases(extra: Option<&'static learned::AliasTable>) -> Aliases {
    let mut index = Aliases::new();
    let base = include_str!("rank_aliases.tsv");
    if !runtime::verified("rank_aliases.tsv", base.as_bytes()) {
        return index;
    }
    for line in base.lines() {
        let mut parts = line.split('\t');
        let key = parts.next().unwrap();
        for phrase in parts {
            let tokens: Vec<_> = phrase.split_whitespace().collect();
            index
                .entry(tokens[0])
                .or_default()
                .push((tokens, key.into()));
        }
    }
    if let Some(aliases) = extra {
        // Canonicalize targets with the original vocabulary only. This
        // handles embedded names (e.g. CSDL) without recursive expansion.
        for entries in index.values_mut() {
            entries.sort_by_key(|(phrase, _)| std::cmp::Reverse(phrase.len()));
        }
        let additions: Vec<_> = aliases
            .iter()
            .map(|(source, target)| (source, canonical_with(target, &index)))
            .collect();
        for (source, key) in additions {
            let parts: Vec<_> = source.split_whitespace().collect();
            index.entry(parts[0]).or_default().push((parts, key.into()));
        }
    }
    for entries in index.values_mut() {
        entries.sort_by_key(|(phrase, _)| std::cmp::Reverse(phrase.len()));
    }
    index
}

pub(super) fn canonical(text: &str) -> String {
    static BASE: LazyLock<Aliases> = LazyLock::new(|| build_aliases(None));
    static EXPANDED: std::sync::OnceLock<Aliases> = std::sync::OnceLock::new();
    let table = if let Some(extra) = learned::aliases() {
        EXPANDED.get_or_init(|| build_aliases(Some(extra)))
    } else {
        &BASE
    };
    canonical_with(text, table)
}

fn canonical_with(text: &str, aliases: &Aliases) -> String {
    // Preserve a hyphenated code as a single constraint (CS-210 vs CS210).
    static CODE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\b([a-z]{2,8})-([0-9]{2,6}[a-z]?)\b").unwrap());
    let text = if text.contains('-') {
        CODE.replace_all(text, "$1$2")
    } else {
        std::borrow::Cow::Borrowed(text)
    };
    let tokens: Vec<_> = text.split_whitespace().collect();
    let mut out = String::with_capacity(text.len());
    let mut rest = tokens.as_slice();
    while let Some(first) = rest.first() {
        if !out.is_empty() {
            out.push(' ');
        }
        let trim = |c: char| !c.is_alphanumeric();
        if let Some((phrase, key)) = aliases.get(first.trim_matches(trim)).and_then(|entries| {
            entries.iter().find(|(p, _)| {
                p.len() <= rest.len() && rest.iter().zip(p).all(|(w, t)| w.trim_matches(trim) == *t)
            })
        }) {
            out.push_str(key);
            rest = &rest[phrase.len()..];
        } else {
            out.push_str(first);
            rest = &rest[1..];
        }
    }
    out
}

// Store only query term frequencies, not a second copy of each record.
pub(super) struct Document {
    index: usize,
    freq: Vec<u16>,
    literal: usize,
    length: usize,
}

impl Document {
    pub(super) fn matching_index(&self, required: &[usize]) -> Option<usize> {
        required
            .iter()
            .all(|&j| self.freq[j] > 0)
            .then_some(self.index)
    }

    pub fn new(index: usize, text: &str, filters: &[String]) -> Option<Self> {
        let semantic = canonical(text);
        let tokens: Vec<_> = semantic
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect();
        // A named base course and its advanced variant are distinct offerings.
        if tokens.contains(&"advanced")
            && !filters.iter().any(|q| q == "advanced")
            && filters.iter().any(|q| {
                matches!(
                    q.as_str(),
                    "csdl" | "oop" | "hdh" | "ctdl" | "mmt" | "calculus"
                ) && tokens.contains(&q.as_str())
            })
        {
            return None;
        }
        let mut freq = Vec::with_capacity(filters.len());
        let mut literal = 0;
        let mut initials = None;
        let heading = text.lines().next().unwrap_or_default();
        for term in filters {
            let numeric = term.bytes().all(|b| b.is_ascii_digit());
            let mut count = tokens
                .iter()
                .filter(|w| {
                    **w == term.as_str()
                        || numeric && w.trim_start_matches('0') == term.trim_start_matches('0')
                })
                .count();
            if count == 0
                && term.len() >= 3
                && term.bytes().all(|b| b.is_ascii_alphabetic())
                && initials
                    .get_or_insert_with(|| {
                        // Match within a single title/course field only.
                        // A room, grade or description must never extend the initials.
                        heading
                            .split(" · ")
                            .map(|field| {
                                field
                                    .split(|c: char| !c.is_alphanumeric())
                                    .filter(|word| !word.chars().any(char::is_numeric))
                                    .filter_map(|word| word.chars().next())
                                    .collect::<String>()
                            })
                            .collect::<Vec<_>>()
                    })
                    .iter()
                    .any(|s| s == term)
            {
                count = 1;
            }
            // Never smooth a missing code, ordinal, or course suffix.
            if count == 0
                && (term.bytes().any(|b| b.is_ascii_digit())
                    || term.len() == 1
                    || matches!(
                        term.as_str(),
                        "studentcard"
                            | "advanced"
                            | "introductory"
                            | "scholarship"
                            | "tuition"
                            | "registration"
                    ))
            {
                return None;
            }
            literal += usize::from(has(text, term));
            freq.push(count as u16);
        }
        Some(Self {
            index,
            freq,
            literal,
            length: tokens.len(),
        })
    }
}

// Retry only inside the already constrained set. All remaining terms must
// match. An empty projection is safe only with a structured date or lab.
pub(super) fn retry(
    docs: &[Document],
    filters: &[String],
    text: &str,
    structured: bool,
) -> Vec<(usize, Features)> {
    static CHAT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"\b(?:neu tien|neu duoc|luc nao tien|khi nao tien|lam on|",
            r"cho (?:minh|em|to) hoi (?:chut|ti)|hoi (?:chut|ti|xiu)|",
            r"(?:minh|em|to|tui) (?:quen mat|khong nho|khong chac|dang kiem)|",
            r"(?:tim|xem|tra|kiem tra|nhac|check) (?:ho|giup|dum|gium) (?:minh|em|to|tui)|",
            r"tim lai dum|lien quan (?:den|toi)|troi bai|mat roi|(?:t|em|minh) dang duoi sanh|(?:tat may|nghi tay) duoc chua|",
            r"(?:de|cho) (?:minh|em|to|tui) (?:sap xep|len ke hoach|chuan bi)|",
            r"cam on(?: ban)?|voi nhe|voi nha|nha ban|nhe ban|giup voi|",
            r"(?:minh|em|tui) can gap|gap qua|gap lam|hoi gap|khong nho ro)\b"
        ))
        .unwrap()
    });
    let remaining = CHAT.replace_all(text, " ");
    if matches!(remaining, std::borrow::Cow::Borrowed(_)) {
        return Vec::new();
    }
    let keep: Vec<_> = filters
        .iter()
        .enumerate()
        .filter_map(|(i, q)| {
            // Never drop a canonical alias, numeral, suffix or an occurrence
            // outside the matched phrase, even if another occurrence is filler.
            (q.len() == 1
                || q.bytes().any(|b| b.is_ascii_digit())
                || !has(text, q)
                || has(&remaining, q))
            .then_some(i)
        })
        .collect();
    if keep.len() == filters.len() || (keep.is_empty() && !structured) {
        return Vec::new();
    }
    docs.iter()
        .filter(|doc| keep.iter().all(|&i| doc.freq[i] > 0))
        .map(|doc| (doc.index, [1.; 5]))
        .collect()
}

pub(super) fn features(docs: &[Document], filters: &[String]) -> Vec<(usize, Features)> {
    if docs.is_empty() {
        return vec![];
    }
    let n = docs.len() as f32;
    let avg = (docs.iter().map(|d| d.length).sum::<usize>() as f32 / n).max(1.);
    let idf: Vec<_> = (0..filters.len())
        .map(|j| {
            let df = docs.iter().filter(|d| d.freq[j] > 0).count() as f32;
            ((n + 1.) / (df + 0.5)).ln()
        })
        .collect();
    let total = idf.iter().sum::<f32>();
    let size = filters.len() as f32;
    docs.iter()
        .map(|d| {
            let norm = 1.2 * (0.25 + 0.75 * d.length as f32 / avg);
            let mut bm25 = 0.;
            let mut covered = 0.;
            let mut hits = 0.;
            for (&tf, &weight) in d.freq.iter().zip(&idf) {
                if tf > 0 {
                    hits += 1.;
                    covered += weight;
                    bm25 += weight * 2.2 * tf as f32 / (tf as f32 + norm);
                }
            }
            (
                d.index,
                [
                    1.,
                    bm25 / total,
                    hits / size,
                    covered / total,
                    d.literal as f32 / size,
                ],
            )
        })
        .collect()
}

fn dot(x: Features, w: Features) -> f32 {
    x.iter().zip(w).map(|(v, a)| v * a).sum()
}

#[cfg(test)]
fn score(x: Features) -> Option<f32> {
    intent_score("", x)
}

pub(super) fn intent_score(kind: &str, x: Features) -> Option<f32> {
    // Equivalent complete hits share chronological order within each tier.
    if x[2] == 1. {
        return Some(10. + x[4]);
    }
    if runtime::rules_only() {
        return None;
    }
    #[cfg(test)]
    if std::env::var_os("LUMUS_RANK_EXACT_ONLY").is_some() {
        return None;
    }
    if let Some(model) = learned::intent_network(kind) {
        return model.score(x);
    }
    let score = dot(x, WEIGHTS);
    #[cfg(test)]
    if std::env::var_os("LUMUS_NO_GATE").is_some() {
        return (x[2] > 0. && score >= 0.).then_some(score.min(9.));
    }
    // Reject weak partial matches even when a frequent term inflates BM25.
    (x[2] >= 0.6 && x[3] >= 0.45 && score >= 0.4).then_some(score.min(9.))
}

#[cfg(test)]
#[test]
fn semantic_matches_respect_lab_course_and_date() {
    let day = NaiveDate::from_ymd_opt(2026, 12, 21).unwrap();
    let facts = [
        ("Lab 01 IT101 Lập trình hướng đối tượng", "2026-12-22"),
        ("Lab 10 IT101 OOP", "2026-12-22"),
        ("Lab 01 IT1010 OOP", "2026-12-22"),
        ("Lab 01 IT101 OOP", "2026-12-23"),
    ]
    .map(|(text, date)| Fact {
        kind: "open".into(),
        text: text.into(),
        date: date.into(),
        time: "16:00".into(),
    });
    assert_eq!(ask("Lab 1 OOP IT101 mai cần nộp gì?", day, &facts), [0]);
    assert!(ask("Lab 1 OOP IT102 mai cần nộp gì?", day, &facts).is_empty());
    assert!(ask("Nay Lab 1 IT101 cần nộp gì?", day, &facts).is_empty());
}

#[cfg(test)]
#[test]
fn aliases_preserve_code_and_topic_boundaries() {
    assert_eq!(canonical("it-101 co so du lieu"), "it101 csdl");
    assert_eq!(canonical("cau truc du lieu va giai thuat"), "ctdlgt");
    assert_eq!(canonical("minh co ban nhap"), "minh co ban nhap");
    let terms = ["cs210".into(), "advanced".into()];
    assert!(Document::new(0, "cs2100 nang cao", &terms).is_none());
    assert!(Document::new(0, "cs210 can ban", &terms).is_none());
    assert!(Document::new(0, "cs-210 nang cao", &terms).is_some());
}

#[cfg(test)]
#[test]
fn relative_dates_and_missing_times_fail_closed() {
    let day = NaiveDate::from_ymd_opt(2026, 12, 21).unwrap();
    let facts = ["2026-12-22", "2026-12-23", "2026-12-30"].map(|date| Fact {
        kind: "lesson".into(),
        text: "IT101".into(),
        date: date.into(),
        time: String::new(),
    });
    assert_eq!(ask("Lịch học ngày mốt", day, &facts), [1]);
    assert_eq!(ask("Sang tuần lịch học thế nào?", day, &facts), [2]);
    assert!(ask("Lịch học sáng mai", day, &facts).is_empty());
}

#[cfg(test)]
#[test]
fn bm25_rewards_rare_terms_and_normalizes_length() {
    let terms = ["sql".into(), "quan".into()];
    let docs = ["sql", "quan", "quan ly du an"]
        .iter()
        .enumerate()
        .map(|(i, t)| Document::new(i, t, &terms).unwrap())
        .collect::<Vec<_>>();
    let rows = features(&docs, &terms);
    assert!(rows[0].1[1] > rows[1].1[1] && rows[1].1[1] > rows[2].1[1]);
}

#[cfg(test)]
#[test]
#[ignore = "Explicit CPU training on the v6 training split only"]
fn train_ranker() {
    use std::{fs, io::Write, path::PathBuf};
    let Some(root) = std::env::var_os("LUMUS_RANK_RUN").map(PathBuf::from) else {
        return;
    };
    let train = super::fixture("e2e_v6_train.jsonl");
    let mut samples = Vec::new();
    let mut queries = 0;
    let mut pairs = 0;
    let mut positives = 0;
    for line in fs::read_to_string(train).unwrap().lines() {
        let row: serde_json::Value = serde_json::from_str(line).unwrap();
        let text = row["text"].as_str().unwrap();
        let raw = row["facts"].as_array().unwrap();
        let facts: Vec<_> = raw
            .iter()
            .map(|f| Fact {
                kind: f[1].as_str().unwrap().into(),
                text: f[2].as_str().unwrap().into(),
                date: f[3].as_str().unwrap().into(),
                time: f[4].as_str().unwrap().into(),
            })
            .collect();
        let kind = match row["gold_kind"].as_str().unwrap() {
            "lessons" => "lessons",
            "exams" => "exams",
            "open" => "open",
            "requirements" => "requirements",
            "news" => "news",
            "submitted" => "submitted",
            "draft" => "draft",
            "group" => "group",
            _ => panic!("Unexpected training intent"),
        };
        let plan = QueryPlan { kind, filler: None };
        let rows = candidates(
            text,
            normalize(text),
            row["today"].as_str().unwrap().parse().unwrap(),
            &facts,
            plan,
        );
        let relevant = |i: usize| row["gold_ids"].as_array().unwrap().contains(&raw[i][0]);
        queries += 1;
        for &(i, x) in &rows {
            let positive = relevant(i);
            samples.push((x, if positive { 1. } else { 0. }));
            if positive {
                positives += 1;
                // RankNet pairs from the same query, after hard filtering.
                for &(j, y) in &rows {
                    if !relevant(j) {
                        samples.push((std::array::from_fn(|k| x[k] - y[k]), 1.));
                        pairs += 1;
                    }
                }
            }
        }
    }
    assert!(pairs > 0 && positives > 0);
    let mut w = [0.; 5];
    const EPOCHS: usize = 500;
    const LR: f32 = 0.5;
    const L2: f32 = 0.002;
    for _ in 0..EPOCHS {
        let mut grad = [0.; 5];
        for &(x, target) in &samples {
            let err = target - 1. / (1. + (-dot(x, w)).exp());
            for k in 0..5 {
                grad[k] += err * x[k];
            }
        }
        for k in 0..5 {
            let penalty = if k == 0 { 0. } else { L2 * w[k] };
            w[k] += LR * (grad[k] / samples.len() as f32 - penalty);
        }
    }
    assert!(w.iter().all(|v| v.is_finite()));
    let write = |name: &str, s: String| {
        writeln!(fs::File::create_new(root.join(name)).unwrap(), "{s}").unwrap()
    };
    write("rank_weights.in", format!("{w:?}"));
    let metrics = serde_json::json!({
        "queries":queries,"positives":positives,"negatives":samples.len()-pairs-positives,"pairs":pairs,
        "seed":0,"optimizer":"deterministic full batch logistic + pairwise logistic, zero init","epochs":EPOCHS,
        "learning_rate":LR,"l2":L2,"weights":w,"checkpoint":root.join("rank_weights.in"),"output":root,
        "pair_wins":samples.iter().filter(|(x,_)|x[0]==0. && dot(*x,w)>0.).count(),
        "command":"LUMUS_RANK_RUN=<new-output-dir> cargo test --locked --manifest-path apps/android/core/Cargo.toml --lib intelligence::query::rank::train_ranker -- --ignored --exact"
    });
    write("metrics.json", metrics.to_string());
    eprintln!("{metrics}");
}

#[cfg(test)]
#[test]
fn confidence_requires_coverage_of_rare_terms() {
    assert!(score([1., 1.4, 0.75, 0.2, 0.75]).is_none());
    assert!(score([1., 1., 1., 1., 1.]).is_some());
}
