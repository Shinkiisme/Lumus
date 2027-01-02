// Sequence tagger. Keep feature names and Viterbi tie breaks aligned with train_sequence.py.
use super::*;
use std::collections::HashMap;

static WEIGHTS: LazyLock<HashMap<&'static str, [i32; 4]>> = LazyLock::new(|| {
    include_str!("entity_weights.tsv")
        .lines()
        .map(|line| {
            let mut parts = line.split('\t');
            let key = parts.next().unwrap();
            let weights = std::array::from_fn(|_| parts.next().unwrap().parse().unwrap());
            (key, weights)
        })
        .collect()
});

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tag {
    Other,
    Course,
    Topic,
    Time,
}

const TAGS: [Tag; 4] = [Tag::Other, Tag::Course, Tag::Topic, Tag::Time];

// Viterbi over four states. Only backpointers grow with the query length.
fn decode(emissions: impl Iterator<Item = [i32; 4]>, edges: [[i32; 4]; 4]) -> Vec<Tag> {
    let best = |scores: &[i32; 4]| (1..4).fold(0, |a, b| if scores[b] > scores[a] { b } else { a });
    let mut parents = Vec::new();
    let mut previous = [0; 4];
    for mut scores in emissions {
        let mut back = [0; 4];
        if !parents.is_empty() {
            for j in 0..4 {
                let choices = std::array::from_fn(|i| previous[i] + edges[i][j]);
                back[j] = best(&choices);
                scores[j] += choices[back[j]];
            }
        }
        parents.push(back);
        previous = scores;
    }
    let mut state = best(&previous);
    let mut path = vec![Tag::Other; parents.len()];
    for i in (0..parents.len()).rev() {
        path[i] = TAGS[state];
        state = parents[i][state];
    }
    path
}

fn classify(words: &[&str]) -> Vec<Tag> {
    let lower: Vec<_> = words.iter().map(|w| w.to_lowercase()).collect();
    let emissions = words.iter().enumerate().map(|(i, w)| {
        let word = &lower[i];
        let left = if i == 0 { "^" } else { &lower[i - 1] };
        let right = lower.get(i + 1).map_or("$", String::as_str);
        let shape = if w.chars().any(char::is_numeric) {
            if w.chars().any(char::is_alphabetic) {
                "code"
            } else {
                "num"
            }
        } else if w.chars().all(char::is_uppercase) {
            "upper"
        } else if i > 0 && w.starts_with(char::is_uppercase) {
            "title"
        } else {
            "lower"
        };
        let calendar = matches!(
            word.as_str(),
            "tuần"
                | "ngày"
                | "hôm"
                | "thứ"
                | "sáng"
                | "chiều"
                | "tối"
                | "mai"
                | "mốt"
                | "kia"
                | "nay"
                | "qua"
                | "trưa"
                | "đêm"
                | "cuối"
        );
        let mut scores = WEIGHTS.get("bias").copied().unwrap_or_default();
        for key in [
            format!("w:{word}"),
            format!("s:{shape}"),
            format!("l:{left}"),
            format!("r:{right}"),
            format!("p:{left} {word}"),
            format!("n:{word} {right}"),
            format!("plain:{}", normalize(word)),
            format!("cal:{}", u8::from(calendar)),
        ] {
            if let Some(delta) = WEIGHTS.get(key.as_str()) {
                for j in 0..4 {
                    scores[j] += delta[j];
                }
            }
        }
        scores
    });
    #[cfg(test)]
    if std::env::var_os("LUMUS_LOCAL_TAGS").is_some() {
        return decode(emissions, [[0; 4]; 4]);
    }
    let edges = ["from:0", "from:1", "from:2", "from:3"]
        .map(|key| WEIGHTS.get(key).copied().unwrap_or_default());
    decode(emissions, edges)
}

fn tokens(text: &str) -> Vec<&str> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect()
}

// Only expand "A và B" if both adjacent spans are classified as courses.
// Keep the remainder of the request (including time and Lab) on both sides.
pub(super) fn course_pair(text: &str) -> Option<[String; 2]> {
    if runtime::rules_only() {
        return None;
    }
    #[cfg(test)]
    if std::env::var_os("LUMUS_NO_ENTITIES").is_some() {
        return None;
    }
    if text.matches(" và ").count() != 1 || has(&normalize(text), "cau truc du lieu va giai thuat")
    {
        return None;
    }
    let words = tokens(text);
    if words.len() > 96 {
        return None;
    }
    let tags = classify(&words);
    let i = words.iter().position(|w| *w == "và")?;
    if i == 0 || tags[i - 1] != Tag::Course || tags.get(i + 1) != Some(&Tag::Course) {
        return None;
    }
    let start = tags[..i]
        .iter()
        .rposition(|&t| t != Tag::Course)
        .map_or(0, |k| k + 1);
    let end = tags[i + 1..]
        .iter()
        .take_while(|&&t| t == Tag::Course)
        .count()
        + i
        + 1;
    // Reject uncertain boundaries around a time, a Lab or a split identifier.
    let span = normalize(&words[start..end].join(" "));
    if any(
        &span,
        &["lab", "tuan", "sang", "chieu", "toi", "hom", "ngay", "mai"],
    ) || time::date_mentioned(&span)
        || words[i + 1].chars().all(char::is_numeric)
    {
        return None;
    }
    let offset = |k: usize| words[k].as_ptr() as usize - text.as_ptr() as usize;
    let suffix = &text[offset(end - 1) + words[end - 1].len()..];
    Some([
        format!("{}{}", text[..offset(i)].trim_end(), suffix),
        format!("{}{}", &text[..offset(start)], &text[offset(i + 1)..]),
    ])
}

// Unknown vocabulary remains a constraint, even if the classifier predicts
// background. The same surface form may refer to a subject elsewhere.
pub(super) fn refine(text: &str, filters: &mut Vec<String>, dated: bool) {
    #[cfg(test)]
    if std::env::var_os("LUMUS_NO_ENTITIES").is_some() {
        return;
    }
    if filters.is_empty() || runtime::rules_only() {
        return;
    }
    let words = tokens(limited(text));
    if words.len() > 96 {
        return;
    }
    let tags = classify(&words);
    let mut discard = Vec::new();
    let mut keep = Vec::new();
    // Only relax conversational tokens when the sequence has a subject
    // or a calendar anchor. Unknown names and explicit codes stay mandatory.
    let anchored = dated || tags.iter().any(|t| matches!(t, Tag::Course | Tag::Topic));
    const CHAT: &str = "t m z á ạ alo lẫn bữa toàn cả ấy nhờ giùm dùm lục xin hộ sắp tới vẫn còn đó tra soát check hết cái chốt lúc trước sau thầy cô bên từ nếu sợ nhớ lộn sát nhau lắm đúng luôn";
    #[cfg(test)]
    let adaptive = runtime::active()
        || std::env::var_os("LUMUS_V11").is_some()
            && std::env::var_os("LUMUS_NO_ADAPTIVE").is_none();
    #[cfg(not(test))]
    let adaptive = runtime::active();
    let evidence = if adaptive {
        let code = filters.iter().any(|q| {
            q.bytes().any(|b| b.is_ascii_digit()) && q.bytes().any(|b| b.is_ascii_alphabetic())
        });
        let subject = tags
            .windows(2)
            .any(|w| w[0] == w[1] && matches!(w[0], Tag::Course | Tag::Topic));
        usize::from(code) + usize::from(dated) + usize::from(subject)
    } else {
        1
    };
    let rewrite = learned::rewrite().filter(|_| anchored);
    for (i, (word, tag)) in words.iter().zip(tags).enumerate() {
        let plain = normalize(word);
        if anchored
            && tag == Tag::Other
            && CHAT
                .split_whitespace()
                .any(|w| w == *word || (word.len() > 1 && word.eq_ignore_ascii_case(w)))
        {
            discard.push(plain);
            continue;
        }
        if plain.len() <= 1
            || matches!(plain.as_str(), "ban" | "ve" | "nha" | "quan")
                && word.starts_with(char::is_uppercase)
            || word.chars().any(char::is_numeric)
            || word.chars().all(char::is_uppercase)
        {
            keep.push(plain);
            continue;
        }
        match tag {
            Tag::Course | Tag::Topic => keep.push(plain),
            Tag::Time
                if dated
                    && any(
                        &plain,
                        &[
                            "hom", "qua", "trong", "ngay", "tuan", "nay", "mai", "truoc", "sau",
                            "toi", "kia",
                        ],
                    ) =>
            {
                discard.push(plain)
            }
            Tag::Other
                if filters.contains(&plain)
                    && rewrite.is_some_and(|m| m.filler(&words, i, evidence)) =>
            {
                discard.push(plain)
            }
            Tag::Other if WEIGHTS.contains_key(format!("bg:{}", word.to_lowercase()).as_str()) => {
                discard.push(plain)
            }
            _ => {}
        }
    }
    filters.retain(|q| keep.contains(q) || !discard.contains(q));
}

#[cfg(test)]
#[test]
#[ignore = "Check Rust sequence predictions against Python"]
fn entity_parity() {
    let Some(root) = std::env::var_os("LUMUS_ENTITY_RUN").map(std::path::PathBuf::from) else {
        return;
    };
    let read = |p: std::path::PathBuf| {
        std::fs::read_to_string(p)
            .unwrap()
            .lines()
            .map(|s| serde_json::from_str::<serde_json::Value>(s).unwrap())
            .collect::<Vec<_>>()
    };
    let gold = read(root.join("v7-tags.jsonl"));
    let data = read(super::fixture(
        if std::env::var_os("LUMUS_ENTITY_BLIND").is_some() {
            "e2e_v7_blind.jsonl"
        } else {
            "e2e_v7_dev.jsonl"
        },
    ));
    assert_eq!(data.len(), gold.len());
    for (row, expected) in data.iter().zip(gold) {
        assert_eq!(row["id"], expected["id"]);
        let tags: Vec<_> = classify(&tokens(row["text"].as_str().unwrap()))
            .into_iter()
            .map(|t| t as u8)
            .collect();
        assert_eq!(serde_json::json!(tags), expected["tags"], "{}", row["id"]);
    }
}

#[cfg(test)]
#[test]
fn two_courses_share_day_and_preserve_other_constraints() {
    let day = NaiveDate::from_ymd_opt(2026, 12, 21).unwrap();
    let facts = [
        ("CS201", "2026-12-22"),
        ("CS202", "2026-12-22"),
        ("CS201", "2026-12-23"),
        ("CS2020", "2026-12-22"),
    ]
    .map(|(name, date)| Fact {
        kind: "lesson".into(),
        text: name.into(),
        date: date.into(),
        time: "09:00".into(),
    });
    assert_eq!(ask("Lịch học CS201 và CS202 ngày mai", day, &facts), [0, 1]);
    assert_eq!(ask("lich hoc CS201 tuan nay", day, &facts), [0, 2]);
    assert!(course_pair("Cấu trúc dữ liệu và giải thuật").is_none());
    assert!(course_pair("Yêu cầu CS201 và Lab 3").is_none());
}

#[cfg(test)]
#[test]
fn unsupported_details_do_not_retrieve_matching_titles() {
    let day = NaiveDate::from_ymd_opt(2026, 12, 21).unwrap();
    let facts = [Fact {
        kind: "submitted".into(),
        text: "Lab 5 CS201".into(),
        date: day.to_string(),
        time: "14:30".into(),
    }];
    for q in [
        "Cô nhận xét gì về Lab 5 CS201 đã nộp?",
        "Ai là trưởng nhóm bài CS201?",
        "Bài đã nộp CS201 nặng bao nhiêu MB?",
    ] {
        assert_eq!(query_kind(q), "unsupported");
        assert!(ask(q, day, &facts).is_empty());
    }
}

#[cfg(test)]
#[test]
fn sequence_backtracks_and_breaks_ties_consistently() {
    let mut edges = [[0; 4]; 4];
    edges[2][2] = 4;
    let path = decode([[3, 0, 2, 0], [0, 0, 5, 0]].into_iter(), edges);
    assert!(path == [Tag::Topic, Tag::Topic]);
    assert!(decode([[0; 4]].into_iter(), edges) == [Tag::Other]);
    assert!(decode(std::iter::empty(), edges).is_empty());
}

#[cfg(test)]
#[test]
fn anchored_queries_preserve_course_identity() {
    let day = NaiveDate::from_ymd_opt(2026, 12, 21).unwrap();
    let facts = ["Kinh tế vi mô", "Kinh tế vĩ mô", "CS215"].map(|name| Fact {
        kind: "lesson".into(),
        text: name.into(),
        date: day.to_string(),
        time: "09:00".into(),
    });
    assert_eq!(ask("Lịch học Kinh tế vi mô hôm nay", day, &facts), [0]);
    assert_eq!(ask("Lịch học Kinh tế vĩ mô hôm nay", day, &facts), [1]);
    assert_eq!(ask("Lịch học CS215 ngày 21 tháng 12", day, &facts), [2]);
    assert!(ask("Lịch học CS2151 hôm nay", day, &facts).is_empty());
    assert!(ask("Lịch học CS215 nâng cao hôm nay", day, &facts).is_empty());
}
