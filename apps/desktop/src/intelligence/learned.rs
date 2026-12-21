// Frozen rewrite and ranking models shared by both platforms.
use super::*;
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Deserialize)]
pub(super) struct Rewrite {
    weights: HashMap<String, i16>,
    threshold: i32,
}

pub(super) type AliasTable = std::collections::BTreeMap<String, String>;
struct Pack {
    rewrite: Rewrite,
    network: Network,
    networks: HashMap<String, Network>,
    aliases: AliasTable,
}

static PACK: LazyLock<Option<Pack>> = LazyLock::new(|| {
    let pack = Pack {
        rewrite: serde_json::from_slice(include_bytes!("models/rewrite.json")).ok()?,
        network: serde_json::from_slice(include_bytes!("models/network.json")).ok()?,
        networks: serde_json::from_slice(include_bytes!("models/networks.json")).ok()?,
        aliases: serde_json::from_slice(include_bytes!("models/aliases.json")).ok()?,
    };
    (!pack.rewrite.weights.is_empty()
        && !pack.aliases.is_empty()
        && pack
            .aliases
            .iter()
            .all(|(key, value)| !key.trim().is_empty() && !value.trim().is_empty())
        && [
            "draft",
            "exams",
            "group",
            "lessons",
            "news",
            "open",
            "requirements",
            "submitted",
        ]
        .iter()
        .all(|k| pack.networks.contains_key(*k))
        && pack
            .networks
            .values()
            .chain([&pack.network])
            .all(|network| network.scale.is_finite() && network.scale > 0.))
    .then_some(pack)
});

pub(in crate::intelligence) fn valid() -> bool {
    PACK.is_some()
}

impl Rewrite {
    pub(super) fn filler(&self, words: &[&str], i: usize, evidence: usize) -> bool {
        let word = words[i].to_lowercase();
        if word.len() < 2
            || words[i].starts_with(char::is_uppercase)
            || word.chars().any(char::is_numeric)
        {
            return false;
        }
        let left = i
            .checked_sub(1)
            .map_or_else(|| "^".into(), |j| words[j].to_lowercase());
        let right = words
            .get(i + 1)
            .map_or_else(|| "$".into(), |w| w.to_lowercase());
        let key = format!("w:{word}");
        // Never generalize a conversational prefix to an unseen subject.
        let Some(&base) = self.weights.get(&key) else {
            return false;
        };
        let context: i32 = [
            format!("l:{left}"),
            format!("r:{right}"),
            format!("p:{left} {word}"),
            format!("n:{word} {right}"),
        ]
        .iter()
        .filter_map(|k| self.weights.get(k))
        .map(|&x| i32::from(x))
        .sum();
        // One log-odds unit per independent constraint, capped at two.
        let margin = match evidence {
            0 => 32,
            1 => 0,
            2 => -32,
            _ => -64,
        };
        i32::from(base) + context >= self.threshold + margin
    }
}

#[derive(Deserialize)]
pub(super) struct Network {
    hidden: [[i8; 4]; 8],
    bias: [i32; 8],
    output: [i8; 8],
    offset: i64,
    scale: f32,
}

impl Network {
    // Input: normalized BM25, term coverage, IDF coverage, literal coverage.
    // The first component in rank::Features is the legacy constant.
    fn raw(&self, x: rank::Features) -> i64 {
        let inputs: [i32; 4] =
            std::array::from_fn(|i| (x[i + 1] * 64.).round().clamp(0., 127.) as i32);
        let mut total = self.offset;
        for j in 0..8 {
            let mut value = self.bias[j];
            for (w, input) in self.hidden[j].iter().zip(inputs) {
                value += i32::from(*w) * input;
            }
            total += i64::from(value.max(0)) * i64::from(self.output[j]);
        }
        total
    }

    pub(super) fn score(&self, x: rank::Features) -> Option<f32> {
        let logit = self.raw(x) as f32 * self.scale;
        (x[2] >= 0.45 && x[3] >= 0.25 && logit >= 0.).then_some(logit.min(9.))
    }
}

#[cfg(test)]
fn load<T: serde::de::DeserializeOwned>(name: &str, disable: &str) -> Option<T> {
    if std::env::var_os(disable).is_some() {
        return None;
    }
    let root = std::path::PathBuf::from(std::env::var_os("LUMUS_V10")?);
    Some(serde_json::from_slice(&std::fs::read(root.join(name)).unwrap()).unwrap())
}

pub(super) fn rewrite() -> Option<&'static Rewrite> {
    if runtime::active() {
        return Some(&PACK.as_ref()?.rewrite);
    }
    #[cfg(test)]
    {
        static MODEL: LazyLock<Option<Rewrite>> =
            LazyLock::new(|| load("rewrite.json", "LUMUS_NO_REWRITE"));
        MODEL.as_ref()
    }
    #[cfg(not(test))]
    {
        None
    }
}

pub(super) fn network() -> Option<&'static Network> {
    if runtime::active() {
        return Some(&PACK.as_ref()?.network);
    }
    #[cfg(test)]
    {
        static MODEL: LazyLock<Option<Network>> =
            LazyLock::new(|| load("network.json", "LUMUS_NO_MLP"));
        MODEL.as_ref()
    }
    #[cfg(not(test))]
    {
        None
    }
}

#[cfg(test)]
#[test]
#[ignore = "Offline training features from fixed train partitions"]
fn export_pairs() {
    use std::io::Write;
    let Some(root) = std::env::var_os("LUMUS_V10").map(std::path::PathBuf::from) else {
        return;
    };
    let mut out =
        std::io::BufWriter::new(std::fs::File::create_new(root.join("pairs.jsonl")).unwrap());
    for file in ["e2e_v6_train.jsonl", "e2e_v10_train.jsonl"] {
        for line in std::fs::read_to_string(fixture(file)).unwrap().lines() {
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
            let kind = [
                "lessons",
                "exams",
                "open",
                "requirements",
                "news",
                "submitted",
                "draft",
                "group",
            ]
            .into_iter()
            .find(|&k| row["gold_kind"] == k)
            .unwrap();
            let rows = candidates(
                text,
                normalize(text),
                row["today"].as_str().unwrap().parse().unwrap(),
                &facts,
                QueryPlan { kind, filler: None },
            );
            let pairs: Vec<_> = rows
                .into_iter()
                .map(|(i, x)| (x, row["gold_ids"].as_array().unwrap().contains(&raw[i][0])))
                .collect();
            writeln!(
                out,
                "{}",
                serde_json::json!({"id":row["id"],"pairs":pairs,"facts":facts.len()})
            )
            .unwrap();
        }
    }
    out.flush().unwrap();
}

#[cfg(test)]
#[test]
#[ignore = "Verify Python and Rust INT8 computations"]
fn parity() {
    let Some(root) = std::env::var_os("LUMUS_V10").map(std::path::PathBuf::from) else {
        return;
    };
    let samples: Vec<(rank::Features, i64)> =
        serde_json::from_slice(&std::fs::read(root.join("parity.json")).unwrap()).unwrap();
    assert!(!samples.is_empty());
    for (x, expected) in samples {
        assert_eq!(network().unwrap().raw(x), expected);
    }
}

#[cfg(test)]
#[test]
fn rewrite_requires_known_lowercase_word_and_context() {
    let model = Rewrite {
        weights: HashMap::from([
            ("w:giùm".into(), 60),
            ("l:tra".into(), 100),
            ("w:a21".into(), 200),
        ]),
        threshold: 144,
    };
    assert!(model.filler(&["tra", "giùm"], 1, 1));
    assert!(!model.filler(&["tra", "giùm"], 1, 0));
    assert!(!model.filler(&["tra", "a21"], 1, 3));
    assert!(!model.filler(&["giùm"], 0, 1));
    assert!(!model.filler(&["tra", "Giùm"], 1, 1));
    assert!(!model.filler(&["tra", "a21"], 1, 1));
    assert!(!model.filler(&["tra", "rust"], 1, 1));
}

#[cfg(test)]
#[test]
fn network_cannot_override_coverage_floor() {
    let model = Network {
        hidden: [[0; 4]; 8],
        bias: [0; 8],
        output: [0; 8],
        offset: 100,
        scale: 1.,
    };
    assert_eq!(model.score([1., 1., 0.3, 0.9, 1.]), None);
    assert_eq!(model.score([1., 1., 0.9, 0.2, 1.]), None);
    assert_eq!(model.score([1., 1., 0.9, 0.9, 1.]), Some(9.));
}

// V11 experiments use the same fixed-point network format as v10.
#[cfg(test)]
fn pilot<T: serde::de::DeserializeOwned>(name: &str, disable: &str) -> Option<T> {
    if std::env::var_os(disable).is_some() {
        return None;
    }
    let root = std::path::PathBuf::from(std::env::var_os("LUMUS_V11")?);
    Some(serde_json::from_slice(&std::fs::read(root.join(name)).unwrap()).unwrap())
}

pub(super) fn intent_network(kind: &str) -> Option<&'static Network> {
    if runtime::active() {
        let pack = PACK.as_ref()?;
        return Some(pack.networks.get(kind).unwrap_or(&pack.network));
    }
    #[cfg(test)]
    {
        static MODELS: LazyLock<Option<HashMap<String, Network>>> =
            LazyLock::new(|| pilot("networks.json", "LUMUS_NO_INTENT_RANK"));
        if let Some(model) = MODELS.as_ref().and_then(|m| m.get(kind)) {
            return Some(model);
        }
    }

    network()
}

pub(super) fn aliases() -> Option<&'static AliasTable> {
    if runtime::active() {
        return Some(&PACK.as_ref()?.aliases);
    }
    #[cfg(test)]
    {
        static TABLE: LazyLock<Option<AliasTable>> =
            LazyLock::new(|| pilot("aliases.json", "LUMUS_NO_EXPANSION"));
        TABLE.as_ref()
    }
    #[cfg(not(test))]
    None
}

#[cfg(test)]
#[test]
#[ignore = "Offline per-intent INT8 parity"]
fn intent_parity() {
    let Some(root) = std::env::var_os("LUMUS_V11").map(std::path::PathBuf::from) else {
        return;
    };
    let rows: HashMap<String, Vec<(rank::Features, i64)>> =
        serde_json::from_slice(&std::fs::read(root.join("parity.json")).unwrap()).unwrap();
    assert_eq!(rows.len(), 8);
    assert_eq!(
        rank::canonical("IT221 he co so du lieu phan tan"),
        rank::canonical("IT221 co so du lieu phan tan")
    );
    assert_eq!(
        rank::canonical("lap trinh theo huong doi tuong nang cao"),
        "oop advanced"
    );
    assert_eq!(rank::canonical("lab 20 cs2210"), "lab 20 cs2210");
    for (kind, pairs) in rows {
        assert!(!pairs.is_empty());
        let model = intent_network(&kind).unwrap();
        for (x, expected) in pairs {
            assert_eq!(model.raw(x), expected);
        }
    }
}
