// The release has a single immutable, offline model pack. Never mix parts
// from different releases or fall back to loading from a writable directory.
use sha2::{Digest, Sha256};
use std::sync::LazyLock;
#[cfg(not(any(test, feature = "testing")))]
use std::sync::atomic::{AtomicBool, Ordering};

#[cfg(not(any(test, feature = "testing")))]
static ENABLED: AtomicBool = AtomicBool::new(true);

// None preserves legacy rule fixtures and explicit pilot tests. Each test
// opting into the release runtime has an isolated switch.
#[cfg(any(test, feature = "testing"))]
thread_local! {
    static ENABLED: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

pub fn set_edge_ai_enabled(value: bool) {
    #[cfg(not(any(test, feature = "testing")))]
    ENABLED.store(value, Ordering::Relaxed);
    #[cfg(any(test, feature = "testing"))]
    ENABLED.set(Some(value));
}

pub(super) fn digest(name: &str) -> Option<[u8; 32]> {
    let hex = include_str!("models/manifest.sha256")
        .lines()
        .find_map(|line| {
            let (hash, file) = line.split_once("  ")?;
            (file == name).then_some(hash)
        })?;
    if hex.len() != 64 || !hex.is_ascii() {
        return None;
    }
    let mut bytes = [0; 32];
    for (i, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(bytes)
}

pub(super) fn verified(name: &str, data: &[u8]) -> bool {
    digest(name).is_some_and(|expected| Sha256::digest(data)[..] == expected)
}

pub fn edge_ai_ready() -> bool {
    static READY: LazyLock<bool> = LazyLock::new(|| {
        macro_rules! verify {
            ($($file:literal),+) => { $(verified($file, include_bytes!($file)))&&+ };
        }
        verify!(
            "semantic.tsv",
            "entity_weights.tsv",
            "rank_weights.in",
            "rank_aliases.tsv",
            "models/language.json",
            "models/faculty.json",
            "models/rewrite.json",
            "models/network.json",
            "models/networks.json",
            "models/aliases.json"
        ) && super::hybrid::valid()
            && super::query::learned::valid()
    });
    *READY
}

pub(super) fn active() -> bool {
    #[cfg(any(test, feature = "testing"))]
    let enabled = ENABLED.get() == Some(true);
    #[cfg(not(any(test, feature = "testing")))]
    let enabled = ENABLED.load(Ordering::Relaxed);
    enabled && edge_ai_ready()
}

pub(super) fn rules_only() -> bool {
    #[cfg(any(test, feature = "testing"))]
    if ENABLED.get().is_none() {
        return false;
    }
    !active()
}

#[test]
fn pack_integrity_and_switch_are_independent() {
    assert!(!verified("missing", b""));
    assert!(!verified("models/aliases.json", b"{}"));
    assert!(edge_ai_ready());
    for enabled in [true, false, true] {
        set_edge_ai_enabled(enabled);
        assert_eq!(super::hybrid::query_available(), enabled);
        assert_eq!(super::hybrid::notice_available(), enabled);
        assert_eq!(rules_only(), !enabled);
    }
}
