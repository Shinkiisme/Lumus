// Shared subject deduplication, manual merge/split storage, and detail merging.
// Compiled into both desktop and the Android Rust core.
use super::*;
use crate::classroom::{ClassView, WorkView};
use std::collections::{BTreeMap, BTreeSet};

const MERGES_FILE: &str = "subject-merges.json";

const NON_COURSE_PREFIXES: &[&str] = &[
    "NHOM", "LOP", "LAB", "WEEK", "TUAN", "ROOM", "TEST", "QUIZ", "EXAM", "TERM", "HK", "NH", "CQ",
    "CA", "CNTN", "TTNT", "APCS", "TCTA", "CNTT", "KHMT", "KTPM", "HTTT",
];

const COHORT_PREFIXES: &[&str] = &[
    "cntn", "ttnt", "clc", "tcta", "apcs", "vp", "cq", "k", "ctt", "cntt", "khmt", "ktpm", "httt",
];

const UNIT_WORDS: &[&str] = &["bit", "bits", "mb", "gb", "khz", "mhz", "ghz"];

pub(crate) fn moodle_key(site: Site, course_id: u64) -> String {
    format!("moodle:{}:{course_id}", site.key)
}

pub(crate) fn classroom_key(class_id: &str) -> String {
    format!("classroom:{class_id}")
}

pub(crate) fn term_key(term: Option<Term>) -> String {
    term.map(|t| portal::names(t).0).unwrap_or_default()
}

fn canonical_pair(a: &str, b: &str) -> (String, String) {
    if a <= b {
        (a.to_owned(), b.to_owned())
    } else {
        (b.to_owned(), a.to_owned())
    }
}

fn is_valid_course_code(upper: &str) -> bool {
    if !exams::valid(upper) {
        return false;
    }
    let digits = if upper.len() == 8 { 5 } else { 3 };
    let prefix = &upper[..upper.len() - digits];
    !NON_COURSE_PREFIXES.contains(&prefix)
}

pub(crate) fn extract_code(text: &str) -> Option<String> {
    if let Some((_, code, _)) = exams::course(text) {
        let upper = code.to_ascii_uppercase();
        if is_valid_course_code(&upper) {
            return Some(upper);
        }
    }
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_uppercase)
        .find(|tok| is_valid_course_code(tok))
}

fn moodle_code(c: &Course) -> Option<String> {
    extract_code(&c.short).or_else(|| extract_code(&c.name))
}

fn classroom_code(c: &ClassView) -> Option<String> {
    extract_code(&c.name).or_else(|| extract_code(&c.section))
}

fn is_short_year_pair(tok: &str) -> bool {
    if tok.len() == 4 && tok.bytes().all(|b| b.is_ascii_digit()) {
        let a = tok[..2].parse::<u8>().unwrap_or(0);
        let b = tok[2..4].parse::<u8>().unwrap_or(0);
        return (20..=39).contains(&a) && b == a + 1;
    }
    if tok.len() == 5 && tok.bytes().all(|b| b.is_ascii_digit()) {
        let a = tok[..2].parse::<u8>().unwrap_or(0);
        let b = tok[2..4].parse::<u8>().unwrap_or(0);
        let hk = tok.as_bytes()[4];
        return (20..=39).contains(&a) && b == a + 1 && (b'1'..=b'3').contains(&hk);
    }
    false
}

fn is_calendar_year(tok: &str) -> bool {
    tok.len() == 4
        && tok.bytes().all(|b| b.is_ascii_digit())
        && tok.parse::<u16>().is_ok_and(|y| (2020..=2099).contains(&y))
}

fn is_consecutive_years(a: &str, b: &str) -> bool {
    if a.len() == 2
        && b.len() == 2
        && a.bytes().all(|c| c.is_ascii_digit())
        && b.bytes().all(|c| c.is_ascii_digit())
    {
        let ya = a.parse::<u8>().unwrap_or(0);
        let yb = b.parse::<u8>().unwrap_or(0);
        return (20..=39).contains(&ya) && yb == ya + 1;
    }
    if is_calendar_year(a) && is_calendar_year(b) {
        let ya = a.parse::<u16>().unwrap_or(0);
        let yb = b.parse::<u16>().unwrap_or(0);
        return yb == ya + 1;
    }
    false
}

fn is_year_token(tok: &str) -> bool {
    is_short_year_pair(tok)
        || is_calendar_year(tok)
        || (tok.len() == 2
            && tok.bytes().all(|b| b.is_ascii_digit())
            && tok.parse::<u8>().is_ok_and(|y| (20..=39).contains(&y)))
}

fn is_cohort_token(tok: &str) -> bool {
    let bytes = tok.as_bytes();
    if bytes.len() >= 4 && bytes[0].is_ascii_digit() && bytes[1].is_ascii_digit() {
        let y = tok[..2].parse::<u8>().unwrap_or(0);
        if (18..=35).contains(&y) {
            let mut i = 2;
            while i < bytes.len() && bytes[i].is_ascii_lowercase() {
                i += 1;
            }
            let letters = &tok[2..i];
            let digits = &tok[i..];
            if (2..=5).contains(&letters.len())
                && !UNIT_WORDS.contains(&letters)
                && digits.len() <= 2
                && digits.bytes().all(|b| b.is_ascii_digit())
            {
                return true;
            }
        }
    }
    for prefix in COHORT_PREFIXES {
        if let Some(rest) = tok.strip_prefix(prefix) {
            if let Some(tail) = rest
                .get(..4)
                .filter(|s| s.bytes().all(|b| b.is_ascii_digit()))
                && tail
                    .parse::<u16>()
                    .is_ok_and(|y| (2018..=2035).contains(&y))
            {
                let after = &rest[4..];
                if after.len() <= 2 && after.bytes().all(|b| b.is_ascii_digit()) {
                    return true;
                }
            } else if let Some(tail) = rest
                .get(..2)
                .filter(|s| s.bytes().all(|b| b.is_ascii_digit()))
                && tail.parse::<u8>().is_ok_and(|y| (18..=35).contains(&y))
            {
                let after = &rest[2..];
                if after.len() <= 2 && after.bytes().all(|b| b.is_ascii_digit()) {
                    return true;
                }
            }
        }
    }
    false
}

fn is_term_token(tok: &str) -> bool {
    if matches!(
        tok,
        "hk1" | "hk2" | "hk3" | "hkhe" | "hki" | "hkii" | "hkiii" | "cq"
    ) {
        return true;
    }
    if is_short_year_pair(tok) || is_calendar_year(tok) {
        return true;
    }
    if let Some(rest) = tok.strip_prefix("nh")
        && (is_short_year_pair(rest) || is_calendar_year(rest))
    {
        return true;
    }
    if let Some(rest) = tok.strip_prefix("cq")
        && (rest.is_empty()
            || is_short_year_pair(rest)
            || is_calendar_year(rest)
            || crate::parse_course_term(&tok.to_ascii_uppercase()).is_some())
    {
        return true;
    }
    crate::parse_course_term(&tok.to_ascii_uppercase()).is_some()
}

fn is_component_token(tok: &str) -> bool {
    if matches!(tok, "lt" | "th" | "tn" | "bt") {
        return true;
    }
    for prefix in ["lt", "th", "tn", "bt"] {
        if let Some(rest) = tok.strip_prefix(prefix)
            && !rest.is_empty()
            && rest.len() <= 2
            && rest.bytes().all(|b| b.is_ascii_digit())
        {
            return true;
        }
    }
    false
}

fn is_class_label_token(tok: &str) -> bool {
    for prefix in ["nhom", "ca", "lop", "group", "class"] {
        if let Some(rest) = tok.strip_prefix(prefix)
            && !rest.is_empty()
            && rest.len() <= 3
            && rest.bytes().all(|b| b.is_ascii_digit())
        {
            return true;
        }
    }
    false
}

fn is_class_id_follower(tok: &str) -> bool {
    (tok.len() <= 8
        && tok.bytes().any(|b| b.is_ascii_digit())
        && tok.bytes().all(|b| b.is_ascii_alphanumeric()))
        || (tok.len() == 1 && tok.as_bytes()[0].is_ascii_lowercase())
}

pub(crate) fn normalize_subject_name(raw: &str) -> String {
    let base = normalize(raw);
    let mut tokens: Vec<&str> = base
        .split(|c: char| !(c.is_alphanumeric() || c == '+' || c == '#'))
        .filter(|s| !s.is_empty())
        .collect();

    for _ in 0..4 {
        let before = tokens.len();
        while let Some(first) = tokens.first() {
            if is_valid_course_code(&first.to_ascii_uppercase()) || is_term_token(first) {
                tokens.remove(0);
            } else {
                break;
            }
        }
        while let Some(last) = tokens.last() {
            if is_valid_course_code(&last.to_ascii_uppercase()) || is_term_token(last) {
                tokens.pop();
            } else {
                break;
            }
        }

        let mut next = Vec::with_capacity(tokens.len());
        let mut i = 0;
        while i < tokens.len() {
            let tok = tokens[i];
            if i + 2 < tokens.len()
                && tok == "hoc"
                && matches!(tokens[i + 1], "ky" | "ki")
                && matches!(tokens[i + 2], "1" | "2" | "3" | "he")
            {
                i += 3;
                continue;
            }
            if i + 1 < tokens.len()
                && tok == "hk"
                && matches!(tokens[i + 1], "1" | "2" | "3" | "he")
            {
                i += 2;
                continue;
            }
            if i + 2 < tokens.len()
                && tok == "nam"
                && tokens[i + 1] == "hoc"
                && is_year_token(tokens[i + 2])
            {
                i += if i + 3 < tokens.len() && is_consecutive_years(tokens[i + 2], tokens[i + 3]) {
                    4
                } else {
                    3
                };
                continue;
            }
            if i + 1 < tokens.len() && tok == "nh" && is_year_token(tokens[i + 1]) {
                i += if i + 2 < tokens.len() && is_consecutive_years(tokens[i + 1], tokens[i + 2]) {
                    3
                } else {
                    2
                };
                continue;
            }
            if i + 1 < tokens.len() && is_consecutive_years(tok, tokens[i + 1]) {
                i += 2;
                continue;
            }
            if i + 1 < tokens.len()
                && matches!(
                    (tok, tokens[i + 1]),
                    ("ly", "thuyet") | ("thuc", "hanh") | ("thi", "nghiem")
                )
            {
                i += 2;
                continue;
            }
            if i + 1 < tokens.len()
                && matches!(tok, "nhom" | "ca" | "lop" | "group" | "class" | "section")
                && is_class_id_follower(tokens[i + 1])
            {
                i += 2;
                continue;
            }
            if is_component_token(tok)
                || is_class_label_token(tok)
                || is_term_token(tok)
                || is_cohort_token(tok)
            {
                i += 1;
                continue;
            }
            next.push(tok);
            i += 1;
        }
        tokens = next;
        if tokens.len() == before {
            break;
        }
    }

    tokens.join(" ")
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct MergeRule {
    pub term: String,
    pub a: String,
    pub b: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct MergeStore {
    #[serde(default)]
    pub merges: Vec<MergeRule>,
    #[serde(default)]
    pub splits: Vec<(String, String)>,
}

impl MergeStore {
    pub(crate) fn load() -> Self {
        Self::load_from(&platform::data_dir())
    }

    pub(crate) fn load_from(dir: &Path) -> Self {
        let Ok(raw) = fs::read(dir.join(MERGES_FILE)) else {
            return Self::default();
        };
        serde_json::from_slice(&raw).unwrap_or_default()
    }

    pub(crate) fn save(&self) -> Result<()> {
        self.save_to(&platform::data_dir())
    }

    pub(crate) fn save_to(&self, dir: &Path) -> Result<()> {
        let path = dir.join(MERGES_FILE);
        if self.merges.is_empty() && self.splits.is_empty() {
            return match fs::remove_file(path) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(_) => Err(DISK),
            };
        }
        fs::create_dir_all(dir).map_err(|_| DISK)?;
        reminders::save(&path, &serde_json::to_vec(self).map_err(|_| DISK)?)
    }

    pub(crate) fn is_split(&self, a: &str, b: &str) -> bool {
        let pair = canonical_pair(a, b);
        self.splits.iter().any(|p| p == &pair)
    }

    pub(crate) fn merge_groups(
        &mut self,
        term: Option<Term>,
        group_a: &[String],
        group_b: &[String],
    ) {
        let t = term_key(term);
        for a in group_a {
            for b in group_b {
                if a == b {
                    continue;
                }
                let pair = canonical_pair(a, b);
                self.splits.retain(|p| p != &pair);
                let rule = MergeRule {
                    term: t.clone(),
                    a: pair.0,
                    b: pair.1,
                };
                if !self.merges.contains(&rule) {
                    self.merges.push(rule);
                }
            }
        }
    }

    pub(crate) fn split_member(&mut self, member: &str, others: &[String]) {
        for other in others {
            if other == member {
                continue;
            }
            let pair = canonical_pair(member, other);
            self.merges.retain(|r| {
                !((r.a == pair.0 && r.b == pair.1) || (r.a == pair.1 && r.b == pair.0))
            });
            if !self.splits.contains(&pair) {
                self.splits.push(pair);
            }
        }
    }

    fn prune_prefix_in(dir: &Path, prefix: &str) -> Result<()> {
        let mut store = Self::load_from(dir);
        let before = (store.merges.len(), store.splits.len());
        store
            .merges
            .retain(|r| !r.a.starts_with(prefix) && !r.b.starts_with(prefix));
        store
            .splits
            .retain(|(a, b)| !a.starts_with(prefix) && !b.starts_with(prefix));
        if (store.merges.len(), store.splits.len()) != before {
            store.save_to(dir)?;
        }
        Ok(())
    }

    pub(crate) fn prune_classroom_in(dir: &Path) -> Result<()> {
        Self::prune_prefix_in(dir, "classroom:")
    }

    pub(crate) fn prune_site_in(dir: &Path, site_key: &str) -> Result<()> {
        Self::prune_prefix_in(dir, &format!("moodle:{site_key}:"))
    }

    #[cfg(test)]
    pub(crate) fn prune_all_courses_in(dir: &Path) -> Result<()> {
        Self::prune_prefix_in(dir, "moodle:")
    }
}

pub(crate) fn prune_classroom() -> Result<()> {
    MergeStore::prune_classroom_in(&platform::data_dir())
}

pub(crate) fn prune_site(site_key: &str) -> Result<()> {
    MergeStore::prune_site_in(&platform::data_dir(), site_key)
}

#[derive(Debug, Clone)]
pub(super) struct SourceEntry {
    pub key: String,
    pub label: String,
    pub tag: String,
    pub detail: String,
    pub url: String,
    pub classroom: bool,
}

#[derive(Debug, Clone)]
pub(super) struct SubjectGroup {
    pub id: String,
    pub term: Option<Term>,
    pub name: String,
    pub list_code: String,
    pub source_label: String,
    pub moodle: Vec<Subject>,
    pub classroom: Vec<ClassView>,
    pub sources: Vec<SourceEntry>,
    pub search_text: String,
}

impl SubjectGroup {
    pub(super) fn source_keys(&self) -> Vec<String> {
        self.sources.iter().map(|s| s.key.clone()).collect()
    }
}

struct Entry<'a> {
    key: String,
    code: Option<String>,
    norm: String,
    foreign_term: bool,
    moodle: Option<&'a Subject>,
    classroom: Option<&'a ClassView>,
}

struct Dsu(Vec<usize>);
impl Dsu {
    fn new(n: usize) -> Self {
        Self((0..n).collect())
    }
    fn find(&mut self, mut x: usize) -> usize {
        while self.0[x] != x {
            let p = self.0[x];
            self.0[x] = self.0[p];
            x = p;
        }
        x
    }
    fn members(&mut self, x: usize) -> Vec<usize> {
        let root = self.find(x);
        (0..self.0.len())
            .filter(|&i| self.find(i) == root)
            .collect()
    }
    fn union(&mut self, a: usize, b: usize) {
        let ra = self.find(a);
        let rb = self.find(b);
        if ra == rb {
            return;
        }
        if ra < rb {
            self.0[rb] = ra;
        } else {
            self.0[ra] = rb;
        }
    }
}

fn site_rank(site: Site) -> usize {
    SITES.iter().position(|s| *s == site).unwrap_or(SITES.len())
}

fn clean_display_name(name: &str) -> String {
    let mut s = name.trim().to_owned();
    const SUFFIXES: &[&str] = &[
        " - lý thuyết",
        " - thực hành",
        " - thí nghiệm",
        " - lt",
        " - th",
        " - tn",
        " (lý thuyết)",
        " (thực hành)",
        " (thí nghiệm)",
        " (lt)",
        " (th)",
        " (tn)",
        " – lý thuyết",
        " – thực hành",
        " – lt",
        " – th",
    ];
    loop {
        let lower = s.to_lowercase();
        if let Some(suffix) = SUFFIXES.iter().find(|suf| lower.ends_with(*suf)) {
            let keep = s.len() - suffix.len();
            if keep > 0 && s.is_char_boundary(keep) {
                s.truncate(keep);
                s = s.trim_end().to_owned();
                continue;
            }
        }
        break;
    }
    s
}

fn component_tag(text: &str) -> Option<&'static str> {
    let norm = normalize(text);
    let tokens: Vec<&str> = norm
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect();
    if tokens.contains(&"lt") || tokens.windows(2).any(|w| w == ["ly", "thuyet"]) {
        Some("LT")
    } else if tokens.contains(&"th") || tokens.windows(2).any(|w| w == ["thuc", "hanh"]) {
        Some("TH")
    } else if tokens.contains(&"tn") || tokens.windows(2).any(|w| w == ["thi", "nghiem"]) {
        Some("TN")
    } else {
        None
    }
}

fn moodle_source_tag(s: &Subject, same_site_count: usize) -> String {
    if same_site_count <= 1 {
        return s.site.name.into();
    }
    if let Some(kind) = component_tag(&s.course.short).or_else(|| component_tag(&s.course.name)) {
        format!("{} {kind}", s.site.name)
    } else {
        format!("{} #{}", s.site.name, s.course.id)
    }
}

fn format_source_label(moodle: &[Subject], classroom: &[ClassView]) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut counts: BTreeMap<usize, usize> = BTreeMap::new();
    for s in moodle {
        *counts.entry(site_rank(s.site)).or_insert(0) += 1;
    }
    for (idx, count) in counts {
        let name = SITES[idx].name;
        if count > 1 {
            parts.push(format!("{name} ({count} lớp)"));
        } else {
            parts.push(name.into());
        }
    }
    if classroom.len() > 1 {
        parts.push(format!("Classroom ({} lớp)", classroom.len()));
    } else if !classroom.is_empty() {
        parts.push("Classroom".into());
    }
    parts.join(" · ")
}

fn build_group(term: Option<Term>, entries: Vec<Entry<'_>>) -> SubjectGroup {
    let mut moodle = Vec::new();
    let mut classroom = Vec::new();
    let mut code = None;
    let mut search_parts = Vec::new();

    for e in &entries {
        if code.is_none() {
            code = e.code.clone();
        }
        if let Some(s) = e.moodle {
            moodle.push((*s).clone());
            search_parts.push(s.course.name.clone());
            search_parts.push(s.course.short.clone());
        }
        if let Some(c) = e.classroom {
            classroom.push((*c).clone());
            search_parts.push(c.name.clone());
            if !c.section.is_empty() {
                search_parts.push(c.section.clone());
            }
            for w in &c.work {
                search_parts.push(w.title.clone());
            }
        }
    }

    let id = if let Some(first) = moodle.first() {
        moodle_key(first.site, first.course.id)
    } else {
        classroom_key(&classroom[0].id)
    };

    let name = if moodle.len() >= 2 {
        moodle
            .iter()
            .map(|s| clean_display_name(&s.course.name))
            .min_by_key(|n| (n.chars().count(), normalize(n)))
            .unwrap_or_else(|| moodle[0].course.name.clone())
    } else if let Some(first) = moodle.first() {
        first.course.name.clone()
    } else {
        classroom[0].name.clone()
    };

    let list_code = code
        .clone()
        .or_else(|| moodle.first().map(|s| s.course.list_code().to_owned()))
        .unwrap_or_default();

    let source_label = format_source_label(&moodle, &classroom);

    let mut site_counts: BTreeMap<&'static str, usize> = BTreeMap::new();
    for s in &moodle {
        *site_counts.entry(s.site.key).or_insert(0) += 1;
    }

    let mut sources = Vec::new();
    for s in &moodle {
        let count = site_counts.get(s.site.key).copied().unwrap_or(1);
        let tag = moodle_source_tag(s, count);
        let label = if moodle.len() > 1 {
            format!("Mở {tag}")
        } else {
            "Mở trên Courses".into()
        };
        sources.push(SourceEntry {
            key: moodle_key(s.site, s.course.id),
            label,
            tag,
            detail: s.course.short.clone(),
            url: format!("{}/course/view.php?id={}", s.site.url, s.course.id),
            classroom: false,
        });
    }
    for c in &classroom {
        let tag = if classroom.len() > 1 {
            format!("Classroom · {}", c.name)
        } else {
            "Classroom".into()
        };
        let label = if classroom.len() > 1 {
            format!("Mở {}", c.name)
        } else {
            "Mở trên Classroom".into()
        };
        sources.push(SourceEntry {
            key: classroom_key(&c.id),
            label,
            tag,
            detail: if c.section.is_empty() {
                c.name.clone()
            } else {
                format!("{} · {}", c.name, c.section)
            },
            url: if c.link.starts_with("https://classroom.google.com/")
                && c.link != "https://classroom.google.com/"
            {
                c.link.clone()
            } else {
                String::new()
            },
            classroom: true,
        });
    }

    SubjectGroup {
        id,
        term,
        name,
        list_code,
        source_label,
        moodle,
        classroom,
        sources,
        search_text: search_parts.join(" "),
    }
}

pub(super) fn group_subjects(
    moodle: &[Subject],
    classroom: &[ClassView],
    current_term: Term,
    store: &MergeStore,
) -> Vec<SubjectGroup> {
    let mut by_term: BTreeMap<Option<Term>, Vec<Entry<'_>>> = BTreeMap::new();
    for s in moodle {
        by_term.entry(s.course.term).or_default().push(Entry {
            key: moodle_key(s.site, s.course.id),
            code: moodle_code(&s.course),
            norm: normalize_subject_name(&s.course.name),
            foreign_term: false,
            moodle: Some(s),
            classroom: None,
        });
    }
    for c in classroom.iter().filter(|c| c.follow) {
        let key = classroom_key(&c.id);
        let code = classroom_code(c);
        let norm = normalize_subject_name(&c.name);
        by_term.entry(Some(current_term)).or_default().push(Entry {
            key,
            code,
            norm,
            foreign_term: c.foreign_term,
            moodle: None,
            classroom: Some(c),
        });
    }

    let mut groups = Vec::new();
    for (term, mut entries) in by_term {
        entries.sort_by(|a, b| match (a.moodle, b.moodle) {
            (Some(sa), Some(sb)) => (site_rank(sa.site), normalize(&sa.course.name), sa.course.id)
                .cmp(&(site_rank(sb.site), normalize(&sb.course.name), sb.course.id)),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => {
                let ca = a.classroom.unwrap();
                let cb = b.classroom.unwrap();
                (normalize(&ca.name), &ca.id).cmp(&(normalize(&cb.name), &cb.id))
            }
        });

        let mut codes_by_norm: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for e in &entries {
            if !e.foreign_term
                && !e.norm.is_empty()
                && let Some(code) = e.code.as_deref()
            {
                codes_by_norm
                    .entry(e.norm.as_str())
                    .or_default()
                    .insert(code);
            }
        }
        let ambiguous_name: BTreeSet<&str> = codes_by_norm
            .into_iter()
            .filter(|(_, codes)| codes.len() >= 2)
            .map(|(name, _)| name)
            .collect();

        let n = entries.len();
        let mut dsu = Dsu::new(n);
        let term_str = term_key(term);

        let has_split = |dsu: &mut Dsu, i: usize, j: usize| -> bool {
            let ma = dsu.members(i);
            let mb = dsu.members(j);
            ma.iter().any(|&a| {
                mb.iter()
                    .any(|&b| store.is_split(&entries[a].key, &entries[b].key))
            })
        };

        let codes_conflict = |dsu: &mut Dsu, i: usize, j: usize| -> bool {
            let ma = dsu.members(i);
            let mb = dsu.members(j);
            ma.iter().any(|&a| {
                mb.iter().any(|&b| {
                    entries[a]
                        .code
                        .as_deref()
                        .zip(entries[b].code.as_deref())
                        .is_some_and(|(ca, cb)| ca != cb)
                })
            })
        };

        // Pass 1: manual merges override auto matching (unless explicitly split).
        for i in 0..n {
            for j in (i + 1)..n {
                let pair = canonical_pair(&entries[i].key, &entries[j].key);
                let manual = store
                    .merges
                    .iter()
                    .any(|r| r.term == term_str && r.a == pair.0 && r.b == pair.1);
                if manual && !has_split(&mut dsu, i, j) {
                    dsu.union(i, j);
                }
            }
        }

        // Pass 2: strict automatic matching.
        for i in 0..n {
            for j in (i + 1)..n {
                if dsu.find(i) == dsu.find(j) {
                    continue;
                }
                if entries[i].foreign_term || entries[j].foreign_term {
                    continue;
                }
                let matched = match (entries[i].code.as_deref(), entries[j].code.as_deref()) {
                    (Some(ca), Some(cb)) => ca == cb,
                    _ => {
                        !entries[i].norm.is_empty()
                            && entries[i].norm == entries[j].norm
                            && !ambiguous_name.contains(entries[i].norm.as_str())
                    }
                };
                if matched && !has_split(&mut dsu, i, j) && !codes_conflict(&mut dsu, i, j) {
                    dsu.union(i, j);
                }
            }
        }

        let mut clusters: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for i in 0..n {
            clusters.entry(dsu.find(i)).or_default().push(i);
        }
        let mut slot: Vec<Option<Entry<'_>>> = entries.into_iter().map(Some).collect();
        for indices in clusters.into_values() {
            let members = indices.into_iter().filter_map(|i| slot[i].take()).collect();
            groups.push(build_group(term, members));
        }
    }

    groups.sort_by(|a, b| {
        (a.term, normalize(&a.name), &a.id).cmp(&(b.term, normalize(&b.name), &b.id))
    });
    groups
}

pub(super) fn group_end_keys(moodle: &[Subject]) -> Vec<(String, String)> {
    let mut keys: Vec<(String, String)> = Vec::new();
    for s in moodle {
        let (term, code) = s.end_key();
        let pair = (term, code.to_owned());
        if !keys.contains(&pair) {
            keys.push(pair);
        }
    }
    keys
}

pub(super) fn normalize_section(s: &str) -> String {
    normalize(s)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

pub(super) fn normalize_doc_name(name: &str) -> String {
    normalize(name)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub(super) fn normalize_link_url(raw: &str) -> String {
    let Ok(mut url) = Url::parse(raw.trim()) else {
        return raw.trim().to_owned();
    };
    url.set_fragment(None);
    let mut pairs: Vec<(String, String)> = url
        .query_pairs()
        .filter(|(k, _)| {
            let lower = k.to_ascii_lowercase();
            lower != "usp" && lower != "fbclid" && !lower.starts_with("utm_")
        })
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    pairs.sort();
    if pairs.is_empty() {
        url.set_query(None);
    } else {
        let mut q = url.query_pairs_mut();
        q.clear();
        for (k, v) in pairs {
            q.append_pair(&k, &v);
        }
    }
    let path = url.path().to_owned();
    if path.len() > 1 && path.ends_with('/') {
        url.set_path(path.trim_end_matches('/'));
    }
    url.into()
}

pub(super) fn merge_teachers(raw: &[(Subject, Detail)]) -> Vec<(String, Option<String>)> {
    let mut result: Vec<(String, Option<String>)> = Vec::new();
    for (_, detail) in raw {
        for (name, email) in &detail.teachers {
            let norm_name = normalize(name);
            let norm_mail = email.as_deref().map(str::to_ascii_lowercase);
            let found = result.iter().position(|(existing_name, existing_mail)| {
                (norm_mail.is_some()
                    && existing_mail.as_deref().map(str::to_ascii_lowercase) == norm_mail)
                    || (!norm_name.is_empty() && normalize(existing_name) == norm_name)
            });
            if let Some(idx) = found {
                if result[idx].1.is_none() && email.is_some() {
                    result[idx].1 = email.clone();
                }
            } else {
                result.push((name.clone(), email.clone()));
            }
        }
    }
    result
}

#[derive(Debug, Clone)]
pub(super) struct GroupDoc {
    pub subject: Subject,
    pub doc: Doc,
    pub section: String,
    pub source_tag: String,
    pub is_local: bool,
    // New since the course was last opened; true for a replaced file.
    pub mark: Option<bool>,
}

#[derive(Debug, Clone)]
pub(super) struct GroupLink {
    pub section: String,
    pub name: String,
    pub url: String,
    pub source_tag: String,
    pub mark: Option<bool>,
}

#[derive(Debug, Clone)]
pub(super) struct ClassroomWorkItem {
    pub work: WorkView,
    pub source: String,
}

#[derive(Debug, Clone, Default)]
pub(super) struct MergedDetail {
    pub teachers: Vec<(String, Option<String>)>,
    pub docs: Vec<GroupDoc>,
    pub links: Vec<GroupLink>,
    pub classroom_work: Vec<ClassroomWorkItem>,
    pub errors: Vec<String>,
}

pub(super) fn merge_detail(
    group: &SubjectGroup,
    raw_contents: &[(Subject, Detail)],
    raw_contacts: &[(Subject, Detail)],
    local: &[Saved],
    // What is new in the Classroom rows, by row key.
    class_marks: &BTreeMap<String, bool>,
) -> MergedDetail {
    let multi_moodle = group.moodle.len() >= 2;
    let tag_for = |s: &Subject| -> String {
        let key = moodle_key(s.site, s.course.id);
        group
            .sources
            .iter()
            .find(|e| e.key == key)
            .map(|e| e.tag.clone())
            .unwrap_or_else(|| s.site.name.into())
    };

    let mut errors = Vec::new();
    for (s, d) in raw_contents.iter().chain(raw_contacts.iter()) {
        for e in &d.errors {
            if multi_moodle {
                errors.push(format!("[{}] {e}", tag_for(s)));
            } else {
                errors.push(e.clone());
            }
        }
    }

    let mut section_labels: BTreeMap<String, String> = BTreeMap::new();
    let mut section_order: Vec<String> = Vec::new();
    let mut canonical_section = |raw: &str| -> String {
        let label = if raw.trim().is_empty() {
            "Tài liệu chung"
        } else {
            raw.trim()
        };
        let norm = normalize_section(label);
        if let Some(existing) = section_labels.get(&norm) {
            return existing.clone();
        }
        section_labels.insert(norm.clone(), label.to_owned());
        section_order.push(norm);
        label.to_owned()
    };

    let mut docs: Vec<GroupDoc> = Vec::new();
    let mut insert_doc = |candidate: GroupDoc| {
        let cand_key = (normalize_doc_name(&candidate.doc.name), candidate.doc.bytes);
        if let Some(idx) = docs.iter().position(|existing| {
            let ex_key = (normalize_doc_name(&existing.doc.name), existing.doc.bytes);
            if existing.subject.same(&candidate.subject) {
                if existing.doc.key == candidate.doc.key {
                    return true;
                }
                // Preserve same-subject offline vs online version pairs.
                if existing.doc.url.is_empty() != candidate.doc.url.is_empty() {
                    return false;
                }
                false
            } else {
                ex_key == cand_key
            }
        }) {
            let prefer_new = (!docs[idx].is_local && candidate.is_local)
                || (docs[idx].is_local == candidate.is_local
                    && docs[idx].doc.url.is_empty()
                    && !candidate.doc.url.is_empty());
            if prefer_new {
                docs[idx] = candidate;
            }
        } else {
            docs.push(candidate);
        }
    };

    for s in &group.moodle {
        let tag = if multi_moodle {
            tag_for(s)
        } else {
            String::new()
        };
        if let Some((_, d)) = raw_contents.iter().find(|(owner, _)| owner.same(s)) {
            for doc in &d.docs {
                let is_local = local
                    .iter()
                    .any(|r| r.subject.same(s) && r.doc.key == doc.key);
                let section = canonical_section(&doc.section);
                insert_doc(GroupDoc {
                    subject: s.clone(),
                    doc: doc.clone(),
                    section,
                    source_tag: tag.clone(),
                    is_local,
                    mark: d.marks.get(&doc.item).copied(),
                });
            }
        }
        for saved in local {
            if saved.subject.same(s) {
                let section = canonical_section(&saved.doc.section);
                insert_doc(GroupDoc {
                    subject: s.clone(),
                    doc: saved.doc.clone(),
                    section,
                    source_tag: tag.clone(),
                    is_local: true,
                    mark: None,
                });
            }
        }
    }

    let mut links: Vec<GroupLink> = Vec::new();
    // Where each address already is: it is listed once, and marked when any of its copies is new.
    let mut seen_links: BTreeMap<String, usize> = BTreeMap::new();
    let mut add_link = |links: &mut Vec<GroupLink>, link: GroupLink, unique: bool| {
        if unique {
            match seen_links.entry(normalize_link_url(&link.url)) {
                std::collections::btree_map::Entry::Occupied(at) => {
                    let kept = &mut links[*at.get()];
                    kept.mark = kept.mark.or(link.mark);
                    return;
                }
                std::collections::btree_map::Entry::Vacant(at) => {
                    at.insert(links.len());
                }
            }
        }
        links.push(link);
    };
    for s in &group.moodle {
        let tag = if multi_moodle {
            tag_for(s)
        } else {
            String::new()
        };
        if let Some((_, d)) = raw_contents.iter().find(|(owner, _)| owner.same(s)) {
            for l in &d.links {
                let link = GroupLink {
                    section: canonical_section(&l.section),
                    name: l.name.clone(),
                    url: l.url.clone(),
                    source_tag: tag.clone(),
                    mark: d.marks.get(&l.item).copied(),
                };
                add_link(&mut links, link, true);
            }
        }
    }
    for c in &group.classroom {
        let tag = if group.classroom.len() > 1 {
            c.name.as_str()
        } else if !group.moodle.is_empty() {
            "Classroom"
        } else {
            ""
        };
        for row in c.feed.iter().flat_map(|u| &u.rows) {
            let link = GroupLink {
                section: canonical_section(&row.section),
                name: row.name.clone(),
                url: row.url.clone(),
                // A section that already says where it is from needs no tag.
                source_tag: if tag == "Classroom" && row.section.ends_with(tag) {
                    String::new()
                } else {
                    tag.into()
                },
                mark: class_marks.get(&row.key).copied(),
            };
            // A post is its own row, even where its address is missing.
            add_link(&mut links, link, row.kind.is_empty());
        }
    }
    drop(canonical_section);

    // Group docs and links contiguously by canonical section order so `chunk_by` / `groupBy` never splits a section.
    let order_index = |sec: &str| -> usize {
        let norm = normalize_section(sec);
        section_order
            .iter()
            .position(|k| k == &norm)
            .unwrap_or(section_order.len())
    };
    // Within a section what is new comes first.
    docs.sort_by_key(|d| (order_index(&d.section), d.mark.is_none()));
    links.sort_by_key(|l| (order_index(&l.section), l.mark.is_none()));

    let multi_classroom = group.classroom.len() >= 2;
    let mut classroom_work = Vec::new();
    for c in &group.classroom {
        let source = if multi_classroom {
            c.name.clone()
        } else {
            String::new()
        };
        for w in &c.work {
            classroom_work.push(ClassroomWorkItem {
                work: w.clone(),
                source: source.clone(),
            });
        }
    }

    MergedDetail {
        teachers: merge_teachers(raw_contacts),
        docs,
        links,
        classroom_work,
        errors,
    }
}

pub(super) fn doc_version_label(target: &GroupDoc, docs: &[GroupDoc]) -> String {
    let base = size(target.doc.bytes);
    if docs.iter().any(|d| {
        d.subject.same(&target.subject)
            && d.doc.key != target.doc.key
            && d.doc.name == target.doc.name
            && d.section == target.section
            && d.doc.url.is_empty() != target.doc.url.is_empty()
    }) {
        format!(
            "{base}, {}",
            if target.doc.url.is_empty() {
                "Bản lưu trước"
            } else {
                "Bản trên Courses"
            }
        )
    } else {
        base
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_subject(site: Site, id: u64, short: &str, name: &str, term: Option<Term>) -> Subject {
        Subject {
            site,
            owner: Owner {
                id: 1,
                session: [0; 32],
            },
            course: Course {
                id,
                name: name.into(),
                short: short.into(),
                term,
            },
        }
    }

    fn make_class(
        id: &str,
        name: &str,
        section: &str,
        follow: bool,
        foreign_term: bool,
    ) -> ClassView {
        ClassView {
            id: id.into(),
            name: name.into(),
            section: section.into(),
            link: format!("https://classroom.google.com/c/{id}"),
            foreign_term,
            group: "Đang học".into(),
            reason: String::new(),
            mode: "auto".into(),
            follow,
            work: vec![WorkView {
                id: 10,
                title: "Lab 1".into(),
                status: "Chưa nộp".into(),
                link: format!("https://classroom.google.com/c/{id}/a/10"),
                due: None,
            }],
            ..Default::default()
        }
    }

    fn make_doc(section: &str, name: &str, bytes: u64, key: u8, url: &str) -> Doc {
        Doc {
            section: section.into(),
            name: name.into(),
            bytes,
            key: [key; 32],
            url: url.into(),
            item: String::new(),
            version: String::new(),
        }
    }

    #[test]
    fn normalizer_strips_noise_but_preserves_numbers_and_symbols() {
        assert_eq!(
            normalize_subject_name("Giải tích 1 - LT (24CTT1)"),
            "giai tich 1"
        );
        assert_eq!(normalize_subject_name("Giải tích 2"), "giai tich 2");
        assert_ne!(
            normalize_subject_name("Giải tích 1"),
            normalize_subject_name("Giải tích 2")
        );
        assert_eq!(
            normalize_subject_name("CQ2627HK1_CSC10007_24CTT1 - Cấu trúc dữ liệu (TH - Nhóm 1)"),
            "cau truc du lieu"
        );
        assert_eq!(
            normalize_subject_name("Cấu trúc dữ liệu - CNTN2024 HK1 25-26"),
            "cau truc du lieu"
        );
        assert_eq!(
            normalize_subject_name("Lập trình C++ (Lý thuyết)"),
            "lap trinh c++"
        );
        assert_eq!(
            normalize_subject_name("Lập trình C# (Thực hành)"),
            "lap trinh c#"
        );
        assert_eq!(
            extract_code("CQ2627HK1_CSC10007_24CTT1"),
            Some("CSC10007".into())
        );
        assert_eq!(extract_code("CS412_HK1_2627"), Some("CS412".into()));
        assert_eq!(extract_code("Nhom123"), None);
    }

    #[test]
    fn auto_merges_lt_th_cross_site_and_classroom_without_crossing_terms_or_codes() {
        let t1 = (2026, 1);
        let t2 = (2025, 2);
        let moodle = vec![
            make_subject(
                SITES[0],
                1,
                "CQ2627HK1_CSC10007_LT",
                "Cấu trúc dữ liệu - LT",
                Some(t1),
            ),
            make_subject(
                SITES[0],
                2,
                "CQ2627HK1_CSC10007_TH",
                "Cấu trúc dữ liệu - TH",
                Some(t1),
            ),
            make_subject(
                SITES[1],
                3,
                "CSC10007_NH26271",
                "Cấu trúc dữ liệu",
                Some(t1),
            ),
            make_subject(
                SITES[0],
                4,
                "CQ2526HK2_CSC10007",
                "Cấu trúc dữ liệu",
                Some(t2),
            ),
            make_subject(SITES[0], 5, "CQ2627HK1_MTH00001", "Giải tích 1", Some(t1)),
            make_subject(SITES[0], 6, "CQ2627HK1_MTH00002", "Giải tích 2", Some(t1)),
            make_subject(SITES[0], 7, "CQ2627HK1_CSC10001", "Nhập môn", Some(t1)),
            make_subject(SITES[1], 8, "MTH00041_NH26271", "Nhập môn", Some(t1)),
        ];
        let classroom = vec![
            make_class("c1", "Cấu trúc dữ liệu (24CTT1)", "", true, false),
            make_class("c2", "CSC10007 HK2 25-26", "25-26", true, true),
            make_class("c3", "Nhập môn", "Ca 2", true, false),
            make_class("c4", "Cấu trúc dữ liệu", "", false, false),
        ];

        let groups = group_subjects(&moodle, &classroom, t1, &MergeStore::default());
        // Expected groups:
        // - t2: CSC10007 (moodle 4)
        // - t1: CSC10007 (moodle 1,2,3 + classroom c1)
        // - t1: classroom c2 (foreign term kept separate)
        // - t1: MTH00001 (moodle 5)
        // - t1: MTH00002 (moodle 6)
        // - t1: CSC10001 (moodle 7)
        // - t1: MTH00041 (moodle 8)
        // - t1: classroom c3 (ambiguous name bridge blocked!)
        assert_eq!(groups.len(), 8);

        let ctdl = groups
            .iter()
            .find(|g| g.term == Some(t1) && g.list_code == "CSC10007")
            .unwrap();
        assert_eq!(ctdl.moodle.len(), 3);
        assert_eq!(ctdl.classroom.len(), 1);
        assert_eq!(ctdl.classroom[0].id, "c1");
        assert_eq!(ctdl.source_label, "FIT (2 lớp) · HCMUS · Classroom");
        assert_eq!(ctdl.name, "Cấu trúc dữ liệu");

        assert!(
            groups
                .iter()
                .any(|g| g.term == Some(t2) && g.moodle.len() == 1 && g.moodle[0].course.id == 4)
        );
        assert!(
            groups.iter().any(|g| g.classroom.len() == 1
                && g.classroom[0].id == "c2"
                && g.moodle.is_empty())
        );
        assert!(
            groups.iter().any(|g| g.classroom.len() == 1
                && g.classroom[0].id == "c3"
                && g.moodle.is_empty())
        );
        assert!(
            groups
                .iter()
                .any(|g| g.list_code == "CSC10001" && g.moodle.len() == 1)
        );
        assert!(
            groups
                .iter()
                .any(|g| g.list_code == "MTH00041" && g.moodle.len() == 1)
        );
    }

    #[test]
    fn manual_merge_three_source_split_and_store_pruning() {
        let dir = std::env::temp_dir().join(format!(
            "lumus-merge-store-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_micros()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        // Corrupt JSON degrades gracefully.
        fs::write(dir.join(MERGES_FILE), b"{not-json").unwrap();
        assert_eq!(MergeStore::load_from(&dir), MergeStore::default());

        let t1 = (2026, 1);
        let lt = make_subject(SITES[0], 1, "CQ2627HK1_CSC10007_LT", "CTDL LT", Some(t1));
        let th = make_subject(SITES[0], 2, "CQ2627HK1_CSC10007_TH", "CTDL TH", Some(t1));
        let cls = make_class("c9", "CTDL", "", true, false);
        let lt_k = moodle_key(SITES[0], 1);
        let th_k = moodle_key(SITES[0], 2);
        let cls_k = classroom_key("c9");

        // Manual merge abbreviated Classroom into FIT LT+TH group.
        let mut store = MergeStore::default();
        store.merge_groups(
            Some(t1),
            &[lt_k.clone(), th_k.clone()],
            std::slice::from_ref(&cls_k),
        );
        store.save_to(&dir).unwrap();
        let loaded = MergeStore::load_from(&dir);
        let merged = group_subjects(
            &[lt.clone(), th.clone()],
            std::slice::from_ref(&cls),
            t1,
            &loaded,
        );
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].sources.len(), 3);

        // Split Classroom out of the 3-source group: LT+TH remain merged, Classroom stays separate.
        let mut split_store = loaded;
        split_store.split_member(&cls_k, &[lt_k.clone(), th_k.clone()]);
        split_store.save_to(&dir).unwrap();
        let reloaded = MergeStore::load_from(&dir);
        let after = group_subjects(
            &[lt.clone(), th.clone()],
            std::slice::from_ref(&cls),
            t1,
            &reloaded,
        );
        assert_eq!(after.len(), 2);
        assert!(
            after
                .iter()
                .any(|g| g.moodle.len() == 2 && g.classroom.is_empty())
        );
        assert!(
            after
                .iter()
                .any(|g| g.moodle.is_empty() && g.classroom.len() == 1)
        );

        // Add unrelated FIT rule + HCMUS rule, then prune Classroom and FIT separately.
        let mut multi = reloaded;
        multi.merges.push(MergeRule {
            term: term_key(Some(t1)),
            a: moodle_key(SITES[1], 10),
            b: moodle_key(SITES[1], 11),
        });
        multi.save_to(&dir).unwrap();
        MergeStore::prune_classroom_in(&dir).unwrap();
        let p1 = MergeStore::load_from(&dir);
        assert!(p1.splits.is_empty());
        assert_eq!(p1.merges.len(), 1);
        assert!(p1.merges[0].a.starts_with("moodle:hcmus:"));

        MergeStore::prune_site_in(&dir, "fit").unwrap();
        assert_eq!(MergeStore::load_from(&dir).merges.len(), 1);
        MergeStore::prune_all_courses_in(&dir).unwrap();
        assert!(!dir.join(MERGES_FILE).exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn merge_detail_dedups_teachers_docs_links_and_keeps_partial_errors() {
        let t1 = (2026, 1);
        let lt = make_subject(
            SITES[0],
            1,
            "CQ2627HK1_CSC10007_LT",
            "Cấu trúc dữ liệu - LT",
            Some(t1),
        );
        let th = make_subject(
            SITES[0],
            2,
            "CQ2627HK1_CSC10007_TH",
            "Cấu trúc dữ liệu - TH",
            Some(t1),
        );
        let cls = make_class("c1", "Cấu trúc dữ liệu", "", true, false);
        let groups = group_subjects(
            &[lt.clone(), th.clone()],
            &[cls],
            t1,
            &MergeStore::default(),
        );
        assert_eq!(groups.len(), 1);
        let group = &groups[0];

        let doc_lt = make_doc(
            "Tuần 1",
            "Slides.pdf",
            100,
            1,
            "https://courses.fit.hcmus.edu.vn/1",
        );
        let doc_th = make_doc(
            "tuan-1",
            "slides.pdf",
            100,
            2,
            "https://courses.fit.hcmus.edu.vn/2",
        );
        let link_lt = Link {
            section: "Tuần 1".into(),
            name: "Drive".into(),
            url: "https://drive.google.com/file/d/abc/view?usp=sharing".into(),
            item: String::new(),
        };
        let link_th = Link {
            section: "Tuần 1".into(),
            name: "Drive duplicate".into(),
            url: "https://drive.google.com/file/d/abc/view/?utm_source=x#top".into(),
            item: String::new(),
        };

        let raw_contents = vec![
            (
                lt.clone(),
                Detail {
                    docs: vec![doc_lt.clone()],
                    links: vec![link_lt],
                    ..Detail::default()
                },
            ),
            (
                th.clone(),
                Detail {
                    docs: vec![doc_th.clone()],
                    links: vec![link_th],
                    errors: vec!["Mạng lỗi".into()],
                    ..Detail::default()
                },
            ),
        ];
        let raw_contacts = vec![
            (
                lt.clone(),
                Detail {
                    teachers: vec![("Nguyễn An".into(), None)],
                    ..Detail::default()
                },
            ),
            (
                th.clone(),
                Detail {
                    teachers: vec![("Nguyễn An".into(), Some("an@hcmus.edu.vn".into()))],
                    ..Detail::default()
                },
            ),
        ];
        let local = vec![Saved {
            subject: th.clone(),
            doc: doc_th.clone(),
        }];

        let merged = merge_detail(
            group,
            &raw_contents,
            &raw_contacts,
            &local,
            &Default::default(),
        );
        assert_eq!(
            merged.teachers,
            vec![("Nguyễn An".into(), Some("an@hcmus.edu.vn".into()))]
        );
        assert_eq!(merged.docs.len(), 1);
        assert!(merged.docs[0].is_local);
        assert!(merged.docs[0].subject.same(&th));
        assert_eq!(merged.links.len(), 1);
        assert_eq!(merged.classroom_work.len(), 1);
        assert_eq!(merged.errors, vec!["[FIT TH] Mạng lỗi"]);

        // Deleting local copy on TH surfaces the sibling online copy cleanly.
        let after_delete = merge_detail(
            group,
            &raw_contents,
            &raw_contacts,
            &[],
            &Default::default(),
        );
        assert_eq!(after_delete.docs.len(), 1);
        assert!(!after_delete.docs[0].is_local);
        assert!(after_delete.docs[0].subject.same(&lt));
        assert!(!after_delete.docs[0].doc.url.is_empty());
    }

    #[test]
    fn a_link_on_courses_and_classroom_is_one_row_marked_when_either_is_new() {
        let subject = make_subject(SITES[0], 1, "CSC1", "Lập trình", Some((2026, 1)));
        let mut class = make_class("c", "Lập trình", "", true, false);
        let row = |key: &str, url: &str, kind| crate::classroom::Row {
            key: key.into(),
            name: key.into(),
            section: "Bài đăng".into(),
            url: url.into(),
            kind,
            ..Default::default()
        };
        class.feed = vec![crate::classroom::Unit {
            id: 5,
            rows: vec![
                row("slide", "https://drive.google.com/a?usp=drive_web", ""),
                // Two posts whose address is missing stay two rows.
                row("p:1", "https://classroom.google.com/", "Bài đăng"),
                row("p:2", "https://classroom.google.com/", "Bài đăng"),
            ],
        }];
        let group = SubjectGroup {
            id: "g".into(),
            term: None,
            name: "Lập trình".into(),
            list_code: String::new(),
            source_label: String::new(),
            moodle: vec![subject.clone()],
            classroom: vec![class],
            sources: vec![],
            search_text: String::new(),
        };
        let detail = Detail {
            links: vec![Link {
                section: "Tuần 1".into(),
                name: "Slide".into(),
                url: "https://drive.google.com/a?usp=sharing".into(),
                item: "1".into(),
            }],
            ..Detail::default()
        };
        let merged = merge_detail(
            &group,
            &[(subject, detail)],
            &[],
            &[],
            &[("slide".to_owned(), false)].into(),
        );
        assert_eq!(merged.links.len(), 3);
        assert_eq!(merged.links[0].name, "Slide");
        assert_eq!(merged.links[0].mark, Some(false));
        assert_eq!(merged.links[1].source_tag, "Classroom");
        assert!(merged.links.iter().all(|l| l.name != "slide"));
    }
}
