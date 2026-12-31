//! Small CPU-only classifier shared by the desktop and Android cores.
use crate::agenda::normalize;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::LazyLock;

const BUCKETS: usize = 32768;
const DOMAIN: &[&str] = &["inside", "outside"];
const QUERY_LABELS: &[&str] = &[
    "requirements",
    "free",
    "news",
    "exams",
    "draft",
    "submitted",
    "group",
    "open",
    "lessons",
    "unsupported",
];
const NOTICE_LABELS: &[&str] = &[
    "task",
    "off",
    "makeup",
    "online",
    "room",
    "requirement",
    "other",
];

use super::runtime;
type Artifact<'a> = (&'a [u8], [u8; 32]);

macro_rules! embedded {
    ($name:literal, $magic:literal) => {
        LazyLock::new(|| {
            load(
                Some((include_bytes!($name), runtime::digest($name)?)),
                $magic,
            )
        })
    };
}
static QUERY_MODEL: LazyLock<Option<Model>> = embedded!("models/query-v1.bin", b"LUMQ");
static NOTICE_MODEL: LazyLock<Option<Model>> = embedded!("models/notice-v1.bin", b"LUMN");
static QUERY_GATE: LazyLock<Option<Model>> = embedded!("models/query-ood.bin", b"OODQ");
static NOTICE_GATE: LazyLock<Option<Model>> = embedded!("models/notice-ood.bin", b"OODN");

pub(super) fn valid() -> bool {
    QUERY_MODEL.is_some() && NOTICE_MODEL.is_some() && QUERY_GATE.is_some() && NOTICE_GATE.is_some()
}

struct Row<'a> {
    label: &'static str,
    scale: f64,
    bias: f64,
    min_score: f64,
    min_margin: f64,
    weights: &'a [u8],
}

struct Model<'a> {
    rows: Vec<Row<'a>>,
    limit: usize,
    feature_version: u16,
}

fn load<'a>(artifact: Option<Artifact<'a>>, magic: &[u8; 4]) -> Option<Model<'a>> {
    let (bytes, expected) = artifact?;
    if !bytes.starts_with(magic) || Sha256::digest(bytes)[..] != expected {
        return None;
    }
    Model::parse(bytes)
}

impl<'a> Model<'a> {
    fn parse(mut data: &'a [u8]) -> Option<Self> {
        fn take<const N: usize>(bytes: &mut &[u8]) -> Option<[u8; N]> {
            let (chunk, rest) = bytes.split_first_chunk()?;
            *bytes = rest;
            Some(*chunk)
        }
        let (labels, limit) = match &take::<4>(&mut data)? {
            b"OODQ" => (DOMAIN, 256),
            b"OODN" => (DOMAIN, 500),
            b"LUMQ" => (QUERY_LABELS, 256),
            b"LUMN" => (NOTICE_LABELS, 500),
            _ => return None,
        };
        let schema = u16::from_le_bytes(take(&mut data)?);
        let feature_version = u16::from_le_bytes(take(&mut data)?);
        let width = match feature_version {
            1 => BUCKETS,
            2 | 3 => 2 * BUCKETS,
            _ => return None,
        };
        if schema != 1
            || u32::from_le_bytes(take(&mut data)?) != width as u32
            || u16::from_le_bytes(take(&mut data)?) != labels.len() as u16
        {
            return None;
        }
        for label in labels {
            data = data
                .strip_prefix(&[label.len() as u8])?
                .strip_prefix(label.as_bytes())?;
        }
        if data.len() != labels.len() * (16 + width) {
            return None;
        }
        let (mut params, weights) = data.split_at(16 * labels.len());
        let mut read = || Some(f32::from_le_bytes(take(&mut params)?) as f64);
        let mut rows = Vec::with_capacity(labels.len());
        for (&label, weights) in labels.iter().zip(weights.chunks_exact(width)) {
            let row = Row {
                label,
                scale: read()?,
                bias: read()?,
                min_score: read()?,
                min_margin: read()?,
                weights,
            };
            if !row.scale.is_finite()
                || row.scale <= 0.
                || !row.bias.is_finite()
                || !(0.0..=1.0).contains(&row.min_score)
                || !(0.0..=1.0).contains(&row.min_margin)
            {
                return None;
            }
            rows.push(row);
        }
        Some(Self {
            rows,
            limit,
            feature_version,
        })
    }
}

// FNV-1a over UTF-8 bytes. Keep the original character bins isolated.
fn bucket(s: &str) -> usize {
    let hash = s
        .bytes()
        .fold(2166136261u32, |h, b| (h ^ b as u32).wrapping_mul(16777619));
    hash as usize % BUCKETS
}

type Lexicon = HashMap<&'static str, Vec<(&'static str, Vec<&'static str>)>>;

fn lexicon(data: &'static str) -> Lexicon {
    let mut index = Lexicon::new();
    for line in data.lines().filter(|s| !s.is_empty()) {
        let (category, phrase) = line.split_once('\t').expect("category and phrase");
        let mut tokens = phrase.split_whitespace();
        let first = tokens.next().expect("nonempty phrase");
        index
            .entry(first)
            .or_default()
            .push((category, tokens.collect()));
    }
    index
}

fn semantic_bins(index: &Lexicon, words: &[&str], bins: &mut Vec<usize>) {
    let mut categories = Vec::new();
    for (i, word) in words.iter().enumerate() {
        if let Some(candidates) = index.get(word) {
            for (category, rest) in candidates {
                if words[i + 1..].starts_with(rest) {
                    categories.push(*category);
                }
            }
        }
    }
    categories.sort_unstable();
    categories.dedup();
    for (i, category) in categories.iter().enumerate() {
        bins.push(BUCKETS + bucket(&format!("s:{category}")));
        for second in &categories[i + 1..] {
            bins.push(BUCKETS + bucket(&format!("p:{category} {second}")));
        }
    }
}

pub(crate) fn features(normalized: &str, version: u16) -> Vec<usize> {
    let mut bins = Vec::new();
    let words: Vec<_> = normalized
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    for word in &words {
        let padded = format!("<{word}>");
        let mut offsets: Vec<_> = padded.char_indices().map(|(i, _)| i).collect();
        offsets.push(padded.len());
        for n in 3..=5 {
            for bounds in offsets.windows(n + 1) {
                let gram = &padded[bounds[0]..bounds[n]];
                bins.push(bucket(gram));
            }
        }
    }
    if version >= 2 {
        let mut gram = String::from("w:");
        for start in 0..words.len() {
            gram.truncate(2);
            for (i, word) in words[start..].iter().take(3).enumerate() {
                if i > 0 {
                    gram.push(' ');
                }
                gram.push_str(word);
                bins.push(BUCKETS + bucket(&gram));
            }
        }
    }
    if version == 3 {
        static INDEX: LazyLock<Lexicon> = LazyLock::new(|| lexicon(include_str!("semantic.tsv")));
        semantic_bins(&INDEX, &words, &mut bins);
    }
    bins.sort_unstable();
    bins.dedup();
    bins
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Prediction {
    pub(super) label: &'static str,
    pub(super) score: f64,
    pub(super) margin: f64,
    pub(super) accepted: bool,
}

impl Prediction {
    // A confident disagreement must still satisfy the model's per-label cutoffs.
    pub(super) fn high(self) -> bool {
        self.accepted && self.score >= 0.85 && self.margin >= 0.50
    }

    // Lower floor only for independent evidence agreeing with the winning label.
    pub(super) fn corroborated(self) -> bool {
        self.score >= 0.45 && self.margin >= 0.15
    }

    #[cfg(test)]
    fn mock(label: &'static str) -> Self {
        Self {
            label,
            score: 0.99,
            margin: 0.98,
            accepted: true,
        }
    }
}

// OOD and standalone classification always use the original calibrated thresholds.
fn route(text: &str, model: Option<&Model<'_>>) -> Option<Prediction> {
    predict(text, model).filter(|p| p.accepted)
}

fn predict(text: &str, model: Option<&Model<'_>>) -> Option<Prediction> {
    let model = model?;
    if text.chars().nth(model.limit).is_some() {
        return None;
    }
    let bins = features(&normalize(text), model.feature_version);
    let mut evidence = false;
    let mut logits = Vec::with_capacity(model.rows.len());
    let mut best = 0;
    for (i, row) in model.rows.iter().enumerate() {
        let mut sum = 0i32;
        for &bin in &bins {
            let weight = row.weights[bin] as i8;
            evidence |= weight != 0;
            sum += i32::from(weight);
        }
        logits.push(row.bias + row.scale * f64::from(sum));
        if logits[i] > logits[best] {
            best = i;
        }
    }
    let row = &model.rows[best];
    if !evidence {
        return None;
    }
    let mut total = 1.;
    let mut second = 0f64;
    for (i, logit) in logits.iter().enumerate() {
        if i != best {
            let relative = (logit - logits[best]).exp();
            total += relative;
            second = second.max(relative);
        }
    }
    let score = 1. / total;
    let margin = (1. - second) / total;
    (margin > 0.).then_some(Prediction {
        label: row.label,
        score,
        margin,
        accepted: score >= row.min_score && margin >= row.min_margin,
    })
}

pub(super) fn outside(t: &str, kind: Domain) -> bool {
    let veto = |model: Option<&Model<'_>>| route(t, model).is_some_and(|p| p.label == "outside");
    #[cfg(test)]
    if MOCK.get().is_none()
        && let Some(result) = GATE.with_borrow(|bytes| {
            let data = bytes.as_deref()?;
            assert!(data.starts_with(match kind {
                Domain::Query => b"OODQ",
                Domain::Notice => b"OODN",
            }));
            Some(veto(Model::parse(data).as_ref()))
        })
    {
        return result;
    }
    runtime::active()
        && veto(match kind {
            Domain::Query => QUERY_GATE.as_ref(),
            Domain::Notice => NOTICE_GATE.as_ref(),
        })
}

pub(super) enum Domain {
    Query,
    Notice,
}

pub(super) fn query_available() -> bool {
    #[cfg(test)]
    {
        if let Some(mock) = MOCK.get() {
            return mock.0.is_some();
        }
        if PILOT.with_borrow(|data| data.as_ref().is_some_and(|b| b.starts_with(b"LUMQ"))) {
            return true;
        }
    }
    runtime::active() && QUERY_MODEL.is_some()
}

pub(super) fn query_prediction(text: &str) -> Option<Prediction> {
    #[cfg(test)]
    if let Some((query, _)) = MOCK.get() {
        return query;
    }
    #[cfg(test)]
    if let Some(label) = candidate(text, b"LUMQ") {
        return label;
    }
    if !runtime::active() {
        return None;
    }
    predict(text, QUERY_MODEL.as_ref())
}

pub(super) fn notice_available() -> bool {
    #[cfg(test)]
    {
        if let Some(mock) = MOCK.get() {
            return mock.1.is_some();
        }
        if PILOT.with_borrow(|data| data.as_ref().is_some_and(|b| b.starts_with(b"LUMN"))) {
            return true;
        }
    }
    runtime::active() && NOTICE_MODEL.is_some()
}

pub(super) fn notice_prediction(text: &str) -> Option<Prediction> {
    #[cfg(test)]
    if let Some((_, notice)) = MOCK.get() {
        return notice;
    }
    #[cfg(test)]
    if let Some(label) = candidate(text, b"LUMN") {
        return label;
    }
    if !runtime::active() {
        return None;
    }
    predict(text, NOTICE_MODEL.as_ref())
}

#[cfg(test)]
type Override = Option<(Option<Prediction>, Option<Prediction>)>;

#[cfg(test)]
thread_local! {
    static GATE: std::cell::RefCell<Option<Vec<u8>>> = const { std::cell::RefCell::new(None) };
    static PILOT: std::cell::RefCell<Option<Vec<u8>>> = const { std::cell::RefCell::new(None) };
    static MOCK: std::cell::Cell<Override> = const { std::cell::Cell::new(None) };
}

#[cfg(test)]
pub(super) fn with_prediction<T>(
    query: Option<&'static str>,
    notice: Option<&'static str>,
    f: impl FnOnce() -> T,
) -> T {
    with_scores(query.map(Prediction::mock), notice.map(Prediction::mock), f)
}

#[cfg(test)]
pub(super) fn with_scores<T>(
    query: Option<Prediction>,
    notice: Option<Prediction>,
    f: impl FnOnce() -> T,
) -> T {
    struct Restore(Override);
    impl Drop for Restore {
        fn drop(&mut self) {
            MOCK.set(self.0);
        }
    }
    let _restore = Restore(MOCK.replace(Some((query, notice))));
    f()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(magic: &[u8], labels: &[&str]) -> Vec<u8> {
        let mut data = magic.to_vec();
        data.extend([1, 0, 1, 0, 0, 128, 0, 0, labels.len() as u8, 0]);
        for label in labels {
            data.push(label.len() as u8);
            data.extend(label.as_bytes());
        }
        for _ in labels {
            for f in [0.5f32, 0.0, 0.0, 0.0] {
                data.extend(f.to_le_bytes());
            }
        }
        data.resize(data.len() + labels.len() * BUCKETS, 0);
        data
    }

    #[test]
    fn only_load_approved_bytes_for_the_correct_task() {
        let mut data = fixture(b"LUMQ", QUERY_LABELS);
        let digest = Sha256::digest(&data).into();
        assert!(load(None, b"LUMQ").is_none());
        assert!(load(Some((&data, digest)), b"LUMN").is_none());
        assert!(load(Some((&data, digest)), b"LUMQ").is_some());
        *data.last_mut().unwrap() ^= 1;
        assert!(load(Some((&data, digest)), b"LUMQ").is_none());
    }

    #[test]
    fn reject_invalid_artifacts() {
        let data = fixture(b"LUMQ", QUERY_LABELS);
        let params = data.len() - QUERY_LABELS.len() * (16 + BUCKETS);
        for end in [0, 4, 13, params, data.len() - 1] {
            assert!(Model::parse(&data[..end]).is_none());
        }
        for i in [0, 4, 6, 8, 12, 14, 15] {
            let mut invalid = data.clone();
            invalid[i] ^= 1;
            assert!(Model::parse(&invalid).is_none());
        }
        for (offset, value) in [
            (0, f32::NAN),
            (0, 0.),
            (4, f32::INFINITY),
            (8, 1.1),
            (12, -0.1),
        ] {
            let mut invalid = data.clone();
            invalid[params + offset..params + offset + 4].copy_from_slice(&value.to_le_bytes());
            assert!(Model::parse(&invalid).is_none());
        }
        let mut trailing = data;
        trailing.push(0);
        assert!(Model::parse(&trailing).is_none());
    }

    #[test]
    fn extended_features_preserve_v1_and_match_token_boundaries() {
        let text = normalize("Mai, HỌC 2! mai");
        let mut expected = features(&text, 1);
        expected.extend([34453, 34599, 39093, 43393, 44848, 47611, 49846, 64994]);
        assert_eq!(features(&text, 2), expected);
        let index = lexicon("date\tmai\nclass\thoc 2\nclass\thoc\nwrong\tmai 2\n");
        let mut bins = vec![];
        semantic_bins(&index, &["mai", "hoc", "2", "mai"], &mut bins);
        bins.sort_unstable();
        assert_eq!(bins, [33536, 50903, 58108]);
    }

    #[test]
    fn extended_headers_require_matching_row_width() {
        for version in [2, 3] {
            let mut data = fixture(b"OODQ", DOMAIN);
            data[6] = version;
            assert!(Model::parse(&data).is_none());
            data[8..12].copy_from_slice(&65536u32.to_le_bytes());
            assert!(Model::parse(&data).is_none());
            data.resize(data.len() + DOMAIN.len() * BUCKETS, 0);
            let pos = data.len() - 2 * BUCKETS + 34453;
            data[pos] = 8;
            let model = Model::parse(&data).unwrap();
            assert_eq!(route("mai hoc 2", Some(&model)).unwrap().label, "outside");
            data[6] = 4;
            assert!(Model::parse(&data).is_none());
        }
    }

    #[test]
    fn python_vector_matches_and_abstains() {
        let text = "Mai, HỌC 2! mai";
        assert_eq!(
            features(&normalize(text), 1),
            [
                3186, 3345, 10800, 13322, 16637, 19067, 19321, 21107, 22479, 25624, 26695, 31414,
                32451
            ]
        );
        let mut data = fixture(b"LUMQ", QUERY_LABELS);
        let row = data.len() - 2 * BUCKETS;
        data[row + 3186] = 8;
        data[row + 3345] = (-2i8) as u8;
        let mut model = Model::parse(&data).unwrap();
        let p = route(text, Some(&model)).unwrap();
        assert_eq!(p.label, "lessons");
        let e = 3f64.exp();
        assert!((p.score - e / (e + 9.)).abs() < 1e-5);
        assert!((p.margin - (e - 1.) / (e + 9.)).abs() < 1e-5);
        assert!(route(text, None).is_none());
        for t in ["", "?", "xyz", &"mai ".repeat(80)] {
            assert!(route(t, Some(&model)).is_none());
        }
        model.rows[8].min_score = 0.7;
        assert!(route(text, Some(&model)).is_none());
        model.rows[8].min_score = 0.;
        model.rows[8].min_margin = 0.66;
        assert!(route(text, Some(&model)).is_none());
        model.rows[8].min_margin = 0.;
        model.rows[0].bias = 3.;
        assert!(route(text, Some(&model)).is_none());
        model.rows[9].bias = 4.;
        assert_eq!(route(text, Some(&model)).unwrap().label, "unsupported");
    }

    #[test]
    fn confidence_requires_score_margin_and_calibration() {
        let p = Prediction {
            label: "draft",
            score: 0.85,
            margin: 0.50,
            accepted: true,
        };
        assert!(p.high());
        assert!(
            !Prediction {
                accepted: false,
                ..p
            }
            .high()
        );
        assert!(!Prediction { score: 0.84, ..p }.high());
        assert!(!Prediction { margin: 0.49, ..p }.high());
        let weak = Prediction {
            accepted: false,
            score: 0.45,
            margin: 0.15,
            ..p
        };
        assert!(weak.corroborated());
        assert!(
            !Prediction {
                margin: 0.14,
                ..weak
            }
            .corroborated()
        );
        assert!(
            !Prediction {
                score: 0.44,
                ..weak
            }
            .corroborated()
        );
    }

    #[test]
    fn negative_evidence_is_distinct_from_missing_model() {
        with_prediction(None, None, || {
            assert!(!query_available() && !notice_available());
            with_prediction(Some("unsupported"), Some("other"), || {
                assert!(query_available() && notice_available());
                assert_eq!(
                    query_prediction("hello").map(|p| p.label),
                    Some("unsupported")
                );
                assert_eq!(notice_prediction("hello").map(|p| p.label), Some("other"));
            });
            assert!(!query_available() && !notice_available());
        });
    }

    #[test]
    fn domain_filter_is_separate_and_can_only_veto() {
        let mut data = fixture(b"OODQ", DOMAIN);
        let offset = data.len() - BUCKETS;
        data[offset + 3186] = 10;
        assert!(load(Some((&data, Sha256::digest(&data).into())), b"OODN").is_none());
        GATE.replace(Some(data));
        assert!(outside("mai hoc 2", Domain::Query));
        assert!(!outside("???", Domain::Query));
        GATE.replace(None);
        assert!(!outside("mai hoc 2", Domain::Query));
    }

    #[test]
    fn notice_model_uses_its_own_labels() {
        let mut data = fixture(b"LUMN", NOTICE_LABELS);
        let row = data.len() - NOTICE_LABELS.len() * BUCKETS;
        data[row + 3186] = 8;
        let model = Model::parse(&data).unwrap();
        assert_eq!(route("mai hoc 2", Some(&model)).unwrap().label, "task");
    }
}

// Only the offline test harness can supply unapproved bytes. No runtime file loading.
#[cfg(test)]
fn candidate(text: &str, magic: &[u8; 4]) -> Option<Option<Prediction>> {
    PILOT.with_borrow(|bytes| {
        let bytes = bytes.as_deref()?;
        assert!(bytes.starts_with(magic));
        Some(predict(text, Some(&Model::parse(bytes).unwrap())))
    })
}

#[test]
#[ignore = "Offline comparison only. Requires LUMUS_PILOT directory."]
fn compare_dev() {
    use std::io::Write;
    let Some(root) = std::env::var_os("LUMUS_PILOT") else {
        return;
    };
    let root = std::path::PathBuf::from(root);
    let split = std::env::var("LUMUS_SPLIT").unwrap_or_else(|_| "dev".into());
    assert!(matches!(split.as_str(), "dev" | "test"));
    for kind in ["query", "notice"] {
        let raw = std::fs::read_to_string(root.join(format!("{kind}.jsonl"))).unwrap();
        let bytes = std::fs::read(root.join(format!("{kind}-run/{kind}-v1.bin"))).unwrap();
        let model = Model::parse(&bytes).unwrap();
        let gate = root.join(format!("{kind}-run/ood.bin"));
        if gate.exists() {
            let data = std::fs::read(gate).unwrap();
            assert!(Model::parse(&data).is_some());
            GATE.replace(Some(data));
        }
        let mut out =
            std::fs::File::create_new(root.join(format!("{kind}-comparison.jsonl"))).unwrap();
        for line in raw.lines() {
            let row: serde_json::Value = serde_json::from_str(line).unwrap();
            if row["split"] != split {
                continue;
            }
            let text = row["text"].as_str().unwrap();
            let fallback = if kind == "query" {
                "unsupported"
            } else {
                "other"
            };
            let predict = || {
                if kind == "query" {
                    return vec![super::query_kind(text)];
                }
                let date = row["date"].as_str().unwrap().parse().unwrap();
                let mut labels: Vec<_> = super::analyze(text, Some(date))
                    .into_iter()
                    .map(|r| r.kind)
                    .collect();
                if labels.is_empty() {
                    labels.push(fallback.to_owned())
                }
                labels
            };
            let rules = with_prediction(None, None, predict);
            let classifier = route(text, Some(&model)).map_or(fallback, |p| p.label);
            PILOT.replace(Some(bytes.clone()));
            let combined = predict();
            PILOT.replace(None);
            let mut hash = Sha256::new();
            for bin in features(&normalize(text), model.feature_version) {
                hash.update((bin as u32).to_le_bytes());
            }
            let feature_sha256 = format!("{:x}", hash.finalize());
            writeln!(out,"{}",serde_json::json!({"id":row["id"],"feature_sha256":feature_sha256,"rules":rules,"classifier":classifier,"combined":combined})).unwrap();
        }
        GATE.replace(None);
    }
}

#[test]
#[ignore = "Offline E2E evaluation only. Requires LUMUS_E2E_INPUT and LUMUS_E2E_OUTPUT."]
fn eval_e2e() {
    if let Ok(mode) = std::env::var("LUMUS_EMBEDDED") {
        assert!(matches!(mode.as_str(), "0" | "1"));
        super::set_edge_ai_enabled(mode == "1");
        if mode == "1" {
            assert!(super::edge_ai_ready());
        }
    }
    use std::io::Write;
    let (Some(input), Some(output)) = (
        std::env::var_os("LUMUS_E2E_INPUT"),
        std::env::var_os("LUMUS_E2E_OUTPUT"),
    ) else {
        return;
    };
    let pilot = std::env::var_os("LUMUS_PILOT")
        .filter(|s| !s.is_empty())
        .map(std::path::PathBuf::from);
    let load_pair = |kind: &str| -> Option<(Vec<u8>, Option<Vec<u8>>)> {
        let root = pilot.as_ref()?;
        let model = std::fs::read(root.join(format!("{kind}-run/{kind}-v1.bin"))).unwrap();
        assert!(Model::parse(&model).is_some());
        let gate_path = root.join(format!("{kind}-run/ood.bin"));
        let gate = gate_path.exists().then(|| {
            let bytes = std::fs::read(gate_path).unwrap();
            assert!(Model::parse(&bytes).is_some());
            bytes
        });
        Some((model, gate))
    };
    let query_models = load_pair("query");
    let notice_models = load_pair("notice");
    let raw = std::fs::read_to_string(input).unwrap();
    let mut out = std::fs::File::create_new(output).unwrap();
    for line in raw.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let row: serde_json::Value = serde_json::from_str(line).unwrap();
        let id = row["id"].as_str().unwrap();
        let ty = row["type"].as_str().unwrap();
        let payload = match ty {
            "query" => {
                if let Some((ref m, ref g)) = query_models {
                    PILOT.replace(Some(m.clone()));
                    GATE.replace(g.clone());
                }
                let text = row["text"].as_str().unwrap();
                let today: chrono::NaiveDate = row["today"].as_str().unwrap().parse().unwrap();
                let fact_rows = row["facts"].as_array().unwrap();
                let facts: Vec<super::Fact> = fact_rows
                    .iter()
                    .map(|r| super::Fact {
                        kind: r[1].as_str().unwrap().into(),
                        text: r[2].as_str().unwrap().into(),
                        date: r[3].as_str().unwrap().into(),
                        time: r[4].as_str().unwrap().into(),
                    })
                    .collect();
                let kind = super::query_kind(text);
                let trace = std::env::var_os("LUMUS_TRACE").is_some();
                if trace {
                    super::query::diagnostics::begin(facts.len());
                }
                let ids: Vec<_> = super::ask(text, today, &facts)
                    .into_iter()
                    .map(|i| fact_rows[i][0].clone())
                    .collect();
                let mut result =
                    serde_json::json!({"id": id, "type": "query", "kind": kind, "ids": ids});
                if trace {
                    result["stages"] = serde_json::json!(super::query::diagnostics::finish());
                }
                result
            }
            "notice" => {
                if let Some((ref m, ref g)) = notice_models {
                    PILOT.replace(Some(m.clone()));
                    GATE.replace(g.clone());
                }
                let text = row["text"].as_str().unwrap();
                let posted = row["posted"]
                    .as_str()
                    .map(|s| s.parse::<chrono::NaiveDate>().unwrap());
                let findings: Vec<_> = super::analyze(text, posted)
                    .into_iter()
                    .map(|f| vec![f.kind, f.date, f.time])
                    .collect();
                serde_json::json!({"id": id, "type": "notice", "findings": findings})
            }
            "checklist" => {
                if let Some((ref m, ref g)) = notice_models {
                    PILOT.replace(Some(m.clone()));
                    GATE.replace(g.clone());
                }
                let text = row["text"].as_str().unwrap();
                let files: Vec<String> = row["files"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_str().unwrap().to_owned())
                    .collect();
                let rows = super::checklist(text, &files);
                serde_json::json!({"id": id, "type": "checklist", "rows": rows})
            }
            other => panic!("Unknown e2e type: {other}"),
        };
        PILOT.replace(None);
        GATE.replace(None);
        writeln!(out, "{payload}").unwrap();
    }
}
