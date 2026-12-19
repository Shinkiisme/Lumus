// One public snapshot for every profile. Never send account, faculty or intake.
use super::{BASE_FACULTIES, Faculty, PROGRAMS};
use chrono::{Datelike, NaiveDate};
use reqwest::Url;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Read,
    sync::{LazyLock, Mutex, RwLock},
    time::{Duration, SystemTime},
};

const REMOTE: &str =
    "https://raw.githubusercontent.com/Shinkiisme/Lumus/main/apps/desktop/src/academic.json";
const BUILTIN: &[u8] = include_bytes!("academic.json");
const LIMIT: usize = 512 * 1024;
const FILE: &str = "academic.json";
type Starts = [NaiveDate; 3];

#[derive(serde::Deserialize)]
struct Catalog {
    version: u8,
    majors: Vec<(String, String, String)>,
    curricula: Vec<(String, String, i32, String)>,
    terms: Vec<(String, i32, Starts, String)>,
    sources: BTreeMap<String, String>,
}

fn parse(bytes: &[u8]) -> Option<Catalog> {
    if bytes.len() > LIMIT {
        return None;
    }
    let c: Catalog = serde_json::from_slice(bytes).ok()?;
    if c.version != 1
        || c.majors.is_empty()
        || c.majors.len() > 512
        || c.curricula.is_empty()
        || c.terms.is_empty()
    {
        return None;
    }
    let valid_name = |n: &str| {
        (3..=120).contains(&n.chars().count())
            && n.trim() == n
            && n.chars().all(|x| x.is_alphabetic() || " –-".contains(x))
    };
    let valid_program = |k: &str| PROGRAMS.iter().any(|p| p.key == k);
    let valid_year = |y: &i32| (2020..=2100).contains(y);
    let mut seen = BTreeSet::new();
    for (faculty, name, track) in &c.majors {
        if !BASE_FACULTIES.iter().any(|f| f.key == faculty)
            || !valid_name(name)
            || !valid_program(track)
            || !seen.insert((faculty, name, track))
        {
            return None;
        }
    }
    let mut seen = BTreeSet::new();
    for (name, track, year, url) in &c.curricula {
        if !valid_name(name)
            || !valid_program(track)
            || !valid_year(year)
            || !seen.insert((name, track, year))
            || !crate::ui::news::academic_pdf(url)
        {
            return None;
        }
    }
    let mut seen = BTreeSet::new();
    for (group, year, dates, url) in &c.terms {
        if !matches!(group.as_str(), "standard" | "project")
            || !valid_year(year)
            || !seen.insert((group, year))
            || !crate::ui::news::academic_pdf(url)
            || dates
                .iter()
                .zip([8..=10, 1..=3, 5..=8])
                .enumerate()
                .any(|(i, (d, months))| {
                    d.year() != year + i32::from(i > 0)
                        || !months.contains(&d.month())
                        || d.weekday() != chrono::Weekday::Mon
                })
        {
            return None;
        }
    }
    Some(c)
}

fn cached() -> Option<Catalog> {
    let mut buf = Vec::new();
    fs::File::open(crate::platform::data_dir().join(FILE))
        .ok()?
        .take(LIMIT as u64 + 1)
        .read_to_end(&mut buf)
        .ok()?;
    parse(&buf)
}

static DATA: LazyLock<RwLock<Catalog>> = LazyLock::new(|| {
    let disk = if cfg!(test) { None } else { cached() };
    RwLock::new(disk.unwrap_or_else(|| parse(BUILTIN).expect("checked academic catalog")))
});

fn data() -> std::sync::RwLockReadGuard<'static, Catalog> {
    DATA.read().unwrap_or_else(|e| e.into_inner())
}

// Foreground and reminder processes share the file. Reload even when a different
// process did today's fetch. Retry failures in an hour, without blocking the UI.
pub(crate) fn refresh() {
    static LAST: Mutex<Option<SystemTime>> = Mutex::new(None);
    let Ok(mut last) = LAST.try_lock() else {
        return;
    };
    let dir = crate::platform::data_dir();
    let path = dir.join(FILE);
    if let Ok(time) = path.metadata().and_then(|m| m.modified())
        && time
            .elapsed()
            .is_ok_and(|age| age < Duration::from_secs(86400))
    {
        if *last == Some(time) {
            return;
        }
        if let Some(c) = cached() {
            *DATA.write().unwrap_or_else(|e| e.into_inner()) = c;
            *last = Some(time);
            return;
        }
    }
    let attempt = dir.join("academic-attempt");
    if attempt
        .metadata()
        .and_then(|m| m.modified())
        .ok()
        .and_then(|m| m.elapsed().ok())
        .is_some_and(|age| age < Duration::from_secs(3600))
    {
        return;
    }
    if fs::create_dir_all(&dir).is_err() || fs::File::create(attempt).is_err() {
        return;
    }
    let Ok(client) = super::client_with_timeout(Duration::from_secs(10)) else {
        return;
    };
    let Ok(response) = client.get(REMOTE).send() else {
        return;
    };
    if response.status() != reqwest::StatusCode::OK {
        return;
    }
    let mut buf = Vec::new();
    if response
        .take(LIMIT as u64 + 1)
        .read_to_end(&mut buf)
        .is_err()
    {
        return;
    }
    if let Some(c) = parse(&buf)
        && crate::reminders::save(&path, &buf).is_ok()
    {
        *DATA.write().unwrap_or_else(|e| e.into_inner()) = c;
        *last = path.metadata().and_then(|m| m.modified()).ok();
    }
}

pub(crate) fn starts(project: bool, year: i32) -> Option<Starts> {
    let group = if project { "project" } else { "standard" };
    data()
        .terms
        .iter()
        .find(|(g, y, ..)| g == group && *y == year)
        .map(|row| row.2)
}

pub(crate) fn plan(project: bool, year: i32) -> Option<String> {
    let group = if project { "project" } else { "standard" };
    data()
        .terms
        .iter()
        .find(|(g, y, ..)| g == group && *y == year)
        .map(|row| row.3.clone())
}

pub(crate) fn curriculum(name: &str, track: &str, year: i32) -> Option<String> {
    data()
        .curricula
        .iter()
        .find(|(n, t, y, _)| n == name && t == track && *y == year)
        .map(|row| row.3.clone())
}

// A moved index may change paths but cannot change the original HTTPS origin.
pub(crate) fn source(key: &str, default: &str) -> String {
    data()
        .sources
        .get(key)
        .filter(|raw| same_origin(raw, default))
        .cloned()
        .unwrap_or_else(|| default.to_owned())
}
fn same_origin(raw: &str, default: &str) -> bool {
    let (Ok(url), Ok(base)) = (Url::parse(raw), Url::parse(default)) else {
        return false;
    };
    url.origin() == base.origin()
        && url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
}

// Profile choices are static references throughout both UIs. Intern the bounded
// additions once per process, never on each refresh. Keep historical programs.
pub(super) fn faculties() -> [Faculty; 10] {
    with_majors(&data())
}

fn with_majors(catalog: &Catalog) -> [Faculty; 10] {
    let mut list = BASE_FACULTIES;
    for f in &mut list {
        let mut majors = f.majors.to_vec();
        for (key, name, track) in &catalog.majors {
            if key != f.key {
                continue;
            }
            let Some(program) = PROGRAMS.into_iter().find(|p| p.key == track) else {
                continue;
            };
            if let Some((_, programs)) = majors.iter_mut().find(|m| m.0 == name) {
                if !programs.contains(&program) {
                    let mut extended = programs.to_vec();
                    extended.push(program);
                    *programs = extended.leak();
                }
            } else {
                majors.push((
                    Box::leak(name.clone().into_boxed_str()),
                    vec![program].leak(),
                ));
            }
        }
        if majors != f.majors {
            f.majors = majors.leak();
        }
    }
    list
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    #[test]
    fn checked_snapshot_is_usable_by_both_apps() {
        let c = parse(BUILTIN).unwrap();
        assert!(c.curricula.iter().all(|(name, track, ..)| {
            super::super::FACULTIES
                .iter()
                .flat_map(|f| f.majors)
                .any(|(n, ps)| n == name && ps.iter().any(|p| p.key == track))
        }));
        assert!(starts(false, 2026).is_some());
        assert!(starts(true, 2026).is_some());
        let day = NaiveDate::from_ymd_opt(2027, 1, 4).unwrap();
        assert_eq!(crate::current_term(day), (2026, 1));
        assert_eq!(crate::project_term(day), (2026, 2));
        assert_eq!(
            crate::current_term(NaiveDate::from_ymd_opt(2027, 2, 22).unwrap()),
            (2026, 2)
        );
    }

    #[test]
    fn reject_incompatible_ambiguous_and_unsafe_updates() {
        let original: Value = serde_json::from_slice(BUILTIN).unwrap();
        for (pointer, replacement) in [
            ("/version", json!(2)),
            ("/terms/0/2/0", json!("2026-12-30")),
            ("/majors/0/0", json!("unknown")),
            (
                "/curricula/0/3",
                json!("https://hcmus.edu.vn.example.org/x.pdf"),
            ),
            ("/curricula/1", original["curricula"][0].clone()),
        ] {
            let mut c = original.clone();
            *c.pointer_mut(pointer).unwrap() = replacement;
            assert!(
                parse(&serde_json::to_vec(&c).unwrap()).is_none(),
                "{pointer}"
            );
        }
        assert!(parse(&vec![b' '; LIMIT + 1]).is_none());
        assert!(parse(b"{").is_none());
    }

    #[test]
    fn admissions_extend_existing_choices_without_removing_older_tracks() {
        let mut catalog = parse(BUILTIN).unwrap();
        catalog
            .majors
            .push(("hoa".into(), "Hóa dược".into(), "tcta".into()));
        catalog
            .majors
            .push(("hoa".into(), "Hóa dược".into(), "chuan".into()));
        let list = with_majors(&catalog);
        let faculty = list.iter().find(|f| f.key == "hoa").unwrap();
        assert!(faculty.majors.starts_with(BASE_FACULTIES[5].majors));
        let added = faculty.majors.iter().find(|m| m.0 == "Hóa dược").unwrap();
        assert!(added.1.contains(&crate::ENGLISH));
        assert!(added.1.contains(&crate::STANDARD));
    }

    #[test]
    fn index_corrections_cannot_change_host_or_transport() {
        let base = "https://ktdbcl.hcmus.edu.vn/old";
        assert!(same_origin("https://ktdbcl.hcmus.edu.vn/new", base));
        assert!(!same_origin(
            "https://ktdbcl.hcmus.edu.vn.evil.org/new",
            base
        ));
        assert!(!same_origin("https://x@ktdbcl.hcmus.edu.vn/new", base));
        assert!(!same_origin("http://ktdbcl.hcmus.edu.vn/new", base));
    }
}
