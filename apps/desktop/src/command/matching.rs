use super::{Kind, World, flat, read::tokens};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    ops::Range,
};

const SYN: &[(&str, &str)] = &[
    ("lap trinh huong doi tuong", "oop|lthdt|huong doi tuong|hdt"),
    ("tieng anh", "anh van|av|english|eng|anh|avan"),
    ("giao duc the chat", "the duc|td|gdtc|the chat"),
    ("vat ly", "ly|vl|vat li|li|physics"),
    ("hoa hoc", "hoa"),
    ("he dieu hanh", "os|hdh"),
    ("tri tue nhan tao", "ai|ttnt"),
    ("co so du lieu", "database|db|csdl"),
    ("cau truc du lieu", "dsa|ctdl"),
    ("mang may tinh", "mmt|mang"),
    ("giai tich", "gt|calculus"),
    ("dai so tuyen tinh", "dstt|dai so"),
    ("xac suat thong ke", "xs|xac suat|xstk|thong ke"),
    ("kinh te chinh tri", "ktct|chinh tri"),
    ("triet hoc", "triet"),
    ("phap luat dai cuong", "pldc|phap luat"),
    ("giao duc quoc phong", "gdqp|quoc phong"),
    ("sinh hoc", "sinh"),
    ("toan roi rac", "trr|roi rac"),
];

fn fold(s: &str) -> String {
    let mut out = String::new();
    for word in s.split_whitespace() {
        if !out.is_empty() {
            out.push(' ')
        }
        let mut w = word;
        for (from, to) in [
            ("gi", "z"),
            ("d", "z"),
            ("r", "z"),
            ("x", "s"),
            ("tr", "ch"),
            ("n", "l"),
        ] {
            if let Some(rest) = w.strip_prefix(from)
                && (matches!(from, "tr" | "x") || rest.starts_with(['a', 'e', 'i', 'o', 'u', 'y']))
            {
                out.push_str(to);
                w = rest;
                break;
            }
        }
        if let Some(a) = w.strip_suffix('y') {
            out.push_str(a);
            out.push('i')
        } else if let Some(a) = w.strip_suffix("ng").or_else(|| w.strip_suffix("nh")) {
            out.push_str(a);
            out.push('n')
        } else if let Some(a) = w.strip_suffix('c').or_else(|| w.strip_suffix("ch")) {
            out.push_str(a);
            out.push('t')
        } else {
            out.push_str(w)
        }
    }
    out
}

// SequenceMatcher selects the earliest longest block, then repeats on each side.
fn common(a: &[u8], b: &[u8]) -> usize {
    let mut best = (0, 0, 0);
    for i in 0..a.len() {
        for j in 0..b.len() {
            if a[i] != b[j] {
                continue;
            }
            let n = a[i..]
                .iter()
                .zip(&b[j..])
                .take_while(|(x, y)| x == y)
                .count();
            if n > best.0 {
                best = (n, i, j)
            }
        }
    }
    let (n, i, j) = best;
    if n == 0 {
        0
    } else {
        n + common(&a[..i], &b[..j]) + common(&a[i + n..], &b[j + n..])
    }
}

fn aliases(name: &str) -> HashMap<String, f64> {
    let s = flat(name);
    let mut words: Vec<_> = s.split_whitespace().collect();
    let suffix = if words
        .last()
        .is_some_and(|w| w.bytes().all(|c| c.is_ascii_digit()))
    {
        words.pop()
    } else {
        None
    };
    let mut aliases = HashMap::new();
    let mut add = |s: String, score: f64| {
        let mut put = |k, v| {
            let entry = aliases.entry(k).or_insert(0.0_f64);
            *entry = entry.max(v);
        };
        if let Some(n) = suffix {
            put(format!("{s} {n}"), score + 0.1);
            put(format!("{s}{n}"), score + 0.1)
        }
        put(s, score)
    };
    let name = words.join(" ");
    add(name.clone(), 1.);
    for i in 0..words.len() {
        for j in i + 2..=words.len() {
            let part = &words[i..j];
            if part.iter().all(|w| {
                "dai cuong co so nang cao nhap mon thuc hanh ly thuyet va ung dung can ban"
                    .split_whitespace()
                    .any(|v| v == *w)
            }) {
                continue;
            }
            add(part.join(" "), 0.9);
            add(
                part.iter().filter_map(|w| w.chars().next()).collect(),
                if i == 0 || j - i > 2 { 0.9 } else { 0.3 },
            );
        }
    }
    for &(key, list) in SYN {
        if name.contains(key) {
            for s in list.split('|') {
                add(
                    s.to_owned(),
                    if matches!(s, "ly" | "li" | "anh" | "hoa") {
                        0.6
                    } else {
                        0.9
                    },
                )
            }
        }
    }
    aliases
}

fn digits(w: &str) -> String {
    match w {
        "mot" => "1",
        "hai" => "2",
        "ba" => "3",
        "bon" => "4",
        _ if w.bytes().all(|x| x.is_ascii_digit()) => {
            let n = w.trim_start_matches('0');
            if n.is_empty() { "0" } else { n }
        }
        _ => w,
    }
    .to_owned()
}

pub(super) struct Course<'a> {
    pub span: Range<usize>,
    pub name: &'a str,
    pub score: f64,
}

pub(super) fn courses<'a>(words: &[String], world: &World<'a>) -> Vec<Course<'a>> {
    let names: BTreeSet<_> = world
        .courses
        .iter()
        .chain(world.things.iter().map(|x| &x.course))
        .filter(|s| !s.is_empty())
        .collect();
    let mut spans = vec![];
    for i in 0..words.len() {
        for j in i + 1..=words.len().min(i + 6) {
            let s = words[i..j].join(" ");
            let mut alt = words[i..j].to_vec();
            if j > i + 1 {
                alt[j - i - 1] = digits(&words[j - 1])
            }
            spans.push((i..j, fold(&s), s, alt.join(" ")));
        }
    }
    let mut hits = vec![];
    for name in names {
        let map = aliases(name);
        let full: Vec<_> = map
            .keys()
            .filter(|k| k.contains(' ') && k.len() > 7)
            .map(|k| fold(k))
            .collect();
        for (r, f, s, alt) in &spans {
            let mut score = map
                .get(s)
                .copied()
                .unwrap_or_default()
                .max(map.get(alt).copied().unwrap_or_default());
            if score == 0. && r.len() > 1 && f.len() > 6 {
                for a in &full {
                    if a.len().abs_diff(f.len()) < 3 {
                        let q = 2. * common(f.as_bytes(), a.as_bytes()) as f64
                            / (f.len() + a.len()) as f64;
                        if q >= 0.84 {
                            score = score.max(0.8 * q)
                        }
                    }
                }
            }
            if score > 0. {
                hits.push(Course {
                    span: r.clone(),
                    name,
                    score: score + 0.01 * r.len() as f64,
                })
            }
        }
    }
    for (nickname, name) in world.nicknames {
        let parts = tokens(&flat(nickname)).0;
        if parts.is_empty() {
            continue;
        }
        for (i, chunk) in words.windows(parts.len()).enumerate() {
            if chunk == parts {
                hits.push(Course {
                    span: i..i + parts.len(),
                    name,
                    score: 1.5,
                })
            }
        }
    }
    hits
}

pub(super) fn items<'a>(words: &[String], world: &World<'a>) -> (HashMap<&'a str, f64>, Vec<bool>) {
    let titles: Vec<_> = world
        .things
        .iter()
        .filter(|x| matches!(x.kind, Kind::Deadline | Kind::Task))
        .map(|x| {
            let w: Vec<_> = tokens(&x.name).0.iter().map(|s| digits(&flat(s))).collect();
            (x.id.as_str(), w)
        })
        .collect();
    let mut freq = HashMap::new();
    for (_, t) in &titles {
        for w in t.iter().collect::<HashSet<_>>() {
            *freq.entry(w).or_insert(0) += 1
        }
    }
    let idf = |w: &String| {
        let common = matches!(w.as_str(), "bai" | "tap" | "bao" | "cao" | "nhom" | "lam")
            || w.bytes().all(|x| x.is_ascii_digit());
        (((titles.len() + 1) as f64 / freq[w] as f64).ln() + 0.2) * if common { 0.35 } else { 1. }
    };
    let ws: Vec<_> = words.iter().map(|w| digits(w)).collect();
    let folded: Vec<_> = ws.iter().map(|w| fold(w)).collect();
    let mut hit = vec![false; ws.len()];
    let mut scores = HashMap::new();
    for (id, t) in &titles {
        if t.is_empty() {
            continue;
        }
        let mut score = 0.;
        for (a, w) in t.iter().enumerate() {
            let mut matches: Vec<_> = (0..ws.len()).filter(|&i| ws[i] == *w).collect();
            if matches.is_empty() && w.len() > 3 {
                let f = fold(w);
                matches.extend((0..ws.len()).filter(|&i| folded[i] == f));
            }
            if matches.is_empty() {
                continue;
            }
            let near = matches.iter().any(|&i| {
                i > 0 && a > 0 && ws[i - 1] == t[a - 1]
                    || i + 1 < ws.len() && a + 1 < t.len() && ws[i + 1] == t[a + 1]
            });
            score += idf(w) * if near || w.len() > 4 { 1. } else { 0.45 };
            if near || idf(w) > 1.2 {
                for i in matches {
                    hit[i] = true
                }
            }
        }
        score /= t.iter().map(idf).sum::<f64>();
        if t.len() > 2 {
            let init: String = t.iter().filter_map(|w| w.chars().next()).collect();
            for (i, w) in ws.iter().enumerate() {
                if w.len() > 1 && !matches!(w.as_str(), "la" | "di" | "de") && init.contains(w) {
                    score = score.max(0.5);
                    hit[i] = true;
                }
            }
        }
        scores.insert(*id, score);
    }
    (scores, hit)
}
