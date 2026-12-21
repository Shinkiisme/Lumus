// Binary concept vectors for offline retrieval. Phrases use rank::canonical
// spellings. Keep distinct course levels and identifiers outside this space.
use super::*;

const CONCEPTS: &[&[&str]] = &[
    &["csdl", "he co so du lieu", "databases"],
    &[
        "mmt",
        "computer networks",
        "computer networking",
        "networking",
    ],
    &["hdh", "operating system", "os"],
    &["ctdl", "data structures", "data structure"],
    &["ctdlgt", "data structures and algorithms", "dsa"],
    &[
        "oop",
        "object oriented programming",
        "lap trinh huong doi tuong",
    ],
    &["ttnt", "tri thong minh nhan tao"],
    &["ml", "hoc tu du lieu", "may hoc"],
    &["cnpm", "software engineering", "ky thuat phan mem"],
    &["attt", "information security", "an ninh thong tin"],
    &["dstt", "linear algebra"],
    &["xstk", "probability and statistics", "xac suat va thong ke"],
    &["calculus", "toan giai tich"],
    &["trr", "discrete mathematics", "discrete math"],
    &["ltweb", "phat trien web", "web development"],
    &["kien truc may tinh", "computer architecture", "ktmt"],
    &["mang no ron", "mang than kinh nhan tao", "neural network"],
    &[
        "xu ly ngon ngu tu nhien",
        "natural language processing",
        "nlp",
    ],
    &["xu ly anh", "image processing"],
    &["khai pha du lieu", "khai thac du lieu", "data mining"],
    &["khoa hoc du lieu", "data science"],
    &["quan ly du an", "quan tri du an", "project management"],
    &["graph theory", "ly thuyet do thi"],
    &["sap xep nhanh", "quick sort", "quicksort"],
    &["sap xep tron", "merge sort", "mergesort"],
    &["bang bam", "hash table", "hashtable"],
    &["danh sach lien ket", "linked list"],
    &["cay tim kiem nhi phan", "binary search tree", "bst"],
    &["duong di ngan nhat", "shortest path"],
    &["lap trinh dong", "quy hoach dong", "dynamic programming"],
    &[
        "dieu phoi tien trinh",
        "lap lich tien trinh",
        "process scheduling",
    ],
    &["dong bo tien trinh", "process synchronization"],
    &["dieu kien tranh chap", "race condition"],
    &["be tac", "deadlock", "khoa chet"],
    &["truy van du lieu", "truy van csdl", "database query"],
    &["phan quyen", "access control", "kiem soat truy cap"],
    &["bieu do tuan tu", "sequencechart", "bieu do trinh tu"],
    &["bieu do lop", "classdiagram"],
    &["bao hiem y te", "bhyt"],
    &["ktx", "dormitory", "dorm"],
    &["hoc bong", "scholarship", "scholarships"],
    &["khao sat mon hoc", "danh gia hoc phan", "khao sat hoc phan"],
    &["nghi le", "lich nghi le", "public holidays"],
    &["xet tot nghiep", "xet cong nhan tot nghiep"],
    &["viec lam", "tuyen dung", "co hoi nghe nghiep"],
];
const _: () = assert!(CONCEPTS.len() <= u64::BITS as usize);

// Index the static vocabulary once. Only candidate phrases beginning with
// a word present in the title need a boundary check. No fact is cached.
type Index = std::collections::HashMap<&'static str, Vec<(u64, &'static str)>>;
static INDEX: LazyLock<Index> = LazyLock::new(|| {
    let mut index = Index::new();
    for (i, phrases) in CONCEPTS.iter().enumerate() {
        for &phrase in *phrases {
            let first = phrase.split_whitespace().next().unwrap();
            index.entry(first).or_default().push((1 << i, phrase));
        }
    }
    index
});

fn encode(text: &str) -> u64 {
    let mut bits = 0;
    for word in text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
    {
        if let Some(entries) = INDEX.get(word) {
            for &(bit, phrase) in entries {
                if bits & bit == 0 && has(text, phrase) {
                    bits |= bit;
                }
            }
        }
    }
    bits
}

pub(super) fn recover(
    topic: &str,
    filters: &[String],
    docs: &[rank::Document],
    facts: &[Fact],
) -> Vec<(usize, rank::Features)> {
    #[cfg(test)]
    if std::env::var_os("LUMUS_NO_SEMANTIC").is_some() {
        return vec![];
    }
    let query = encode(topic);
    if query == 0 {
        return vec![];
    }
    // Unknown words must still match literally or by the ranker's aliases.
    let required: Vec<_> = filters
        .iter()
        .enumerate()
        .filter_map(|(j, term)| {
            let mapped = CONCEPTS.iter().enumerate().any(|(i, phrases)| {
                query & (1 << i) != 0 && phrases.iter().any(|p| has(topic, p) && has(p, term))
            });
            (!mapped).then_some(j)
        })
        .collect();
    if required.len() == filters.len() {
        return vec![];
    }
    docs.iter()
        .filter_map(|doc| {
            let i = doc.matching_index(&required)?;
            let title = rank::canonical(&normalize(limited(&facts[i].text)));
            let vector = encode(&title);
            // Require full query coverage, then use binary cosine similarity
            // to prefer focused titles over those mentioning several subjects.
            if vector & query != query || (has(&title, "advanced") && !has(topic, "advanced")) {
                return None;
            }
            let cosine = (query.count_ones() as f32 / vector.count_ones() as f32).sqrt();
            Some((i, [1., 1., 1., 1., cosine]))
        })
        .collect()
}

#[cfg(test)]
#[test]
fn semantic_recovery_requires_every_constraint() {
    let day = NaiveDate::from_ymd_opt(2026, 12, 21).unwrap();
    let facts = [
        ("Lab 4 SE230 Bảng băm", "2026-12-22"),
        ("Lab 4 SE230 Danh sách liên kết", "2026-12-22"),
        ("Lab 40 SE230 Bảng băm", "2026-12-22"),
        ("Lab 4 SE2301 Bảng băm", "2026-12-22"),
        ("Lab 4 SE230 Bảng băm", "2026-12-23"),
    ]
    .map(|(title, date)| Fact {
        kind: "open".into(),
        text: title.into(),
        date: date.into(),
        time: "08:00".into(),
    });
    let q = "Deadline Lab 4 SE230 Hash Table ngày mai";
    assert_eq!(ask(q, day, &facts), [0]);
    assert!(ask(q, day, &facts[1..]).is_empty());
    assert!(
        ask(
            "Deadline Lab 4 SE230 Hash Table Redis ngày mai",
            day,
            &facts
        )
        .is_empty()
    );
}

#[cfg(test)]
#[test]
#[ignore = "Offline comparison of semantic fallback on 500 local records"]
fn fallback_latency() {
    let day = NaiveDate::from_ymd_opt(2026, 12, 21).unwrap();
    let facts = (0..500)
        .map(|i| Fact {
            kind: "open".into(),
            text: if i % 50 == 0 {
                "Bảng băm"
            } else {
                "Duyệt cây theo chiều sâu"
            }
            .into(),
            date: day.to_string(),
            time: "10:00".into(),
        })
        .collect::<Vec<_>>();
    let mut times = vec![];
    for i in 0..105 {
        let start = std::time::Instant::now();
        let ids = ask("Deadline Hash Table hôm nay", day, &facts);
        if i >= 5 {
            times.push(start.elapsed());
        }
        assert_eq!(
            ids.len(),
            if std::env::var_os("LUMUS_NO_SEMANTIC").is_some() {
                0
            } else {
                10
            }
        );
    }
    times.sort_unstable();
    if std::env::var_os("LUMUS_NO_SEMANTIC").is_none() {
        let slots = INDEX.values().map(Vec::capacity).sum::<usize>();
        eprintln!(
            "concepts={} words={} map_capacity={} phrase_slots={} phrase_bytes={}",
            CONCEPTS.len(),
            INDEX.len(),
            INDEX.capacity(),
            slots,
            slots * std::mem::size_of::<(u64, &str)>()
        );
    }
    eprintln!("fallback500 n=100 p50={:?} p95={:?}", times[49], times[94]);
}

#[cfg(test)]
#[test]
fn equivalent_concepts_and_compound_queries() {
    assert_eq!(encode("hash table"), encode("bang bam"));
    assert_ne!(encode("hash table"), 0);
    assert_eq!(encode("hash tablespace"), 0);
    assert_eq!(encode("ai da xem bai"), 0);
    let day = NaiveDate::from_ymd_opt(2026, 12, 21).unwrap();
    let facts = [
        "Bảng băm và Danh sách liên kết",
        "Bảng băm",
        "Danh sách liên kết",
    ]
    .map(|text| Fact {
        kind: "open".into(),
        text: text.into(),
        date: day.to_string(),
        time: "11:00".into(),
    });
    assert_eq!(ask("Deadline Hash Table Linked List", day, &facts), [0]);
    assert!(ask("Deadline Hash Table Linked List", day, &facts[1..]).is_empty());
}
