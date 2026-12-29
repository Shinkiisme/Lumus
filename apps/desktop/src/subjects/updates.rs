// New and replaced course documents and links. Two files per account, one writer each:
// the background pass owns "materials", the app owns "materials-seen".
use super::*;
use crate::reminders::{self, Article, MATERIALS_NEW, Notice, Pending};
use std::collections::{BTreeMap, BTreeSet};

const INTERVAL: i64 = 30 * 60;

#[derive(Default, Serialize, Deserialize)]
struct Found {
    checked: i64,
    courses: BTreeMap<u64, BTreeMap<String, Entry>>,
}
#[derive(Serialize, Deserialize)]
struct Entry {
    version: String,
    // 0 when there is nothing to tell the student.
    found: i64,
    updated: bool,
    // What makes two courses of a merged group hold the same item.
    same: String,
}
#[derive(Default, Serialize, Deserialize)]
struct Seen {
    opened: i64,
    items: BTreeMap<String, String>,
}
type History = BTreeMap<u64, Seen>;

struct Item {
    key: String,
    version: String,
    same: String,
    name: String,
    section: String,
    url: String,
}

fn items(docs: &[Doc], links: &[Link]) -> Vec<Item> {
    let line = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let docs = docs.iter().map(|d| Item {
        key: d.item.clone(),
        version: d.version.clone(),
        same: format!("{}|{}", merge::normalize_doc_name(&d.name), d.bytes),
        name: line(&d.name),
        section: line(&d.section),
        // The browser signs in by itself; the Web Service address wants a token.
        url: d
            .url
            .replace("/webservice/pluginfile.php/", "/pluginfile.php/"),
    });
    let links = links.iter().map(|l| Item {
        key: l.item.clone(),
        version: l.url.clone(),
        same: merge::normalize_link_url(&l.url),
        name: line(&l.name),
        section: line(&l.section),
        url: l.url.clone(),
    });
    docs.chain(links).collect()
}

fn found_path(dir: &Path, site: Site, account: u64) -> PathBuf {
    dir.join(reminders::filename(site, "materials", account))
}
fn seen_path(dir: &Path, site: Site, account: u64) -> PathBuf {
    dir.join(reminders::filename(site, "materials-seen", account))
}
// An unreadable file starts again in silence.
fn load<T: serde::de::DeserializeOwned + Default>(path: PathBuf) -> T {
    read_optional(path).ok().flatten().unwrap_or_default()
}

// Remembers what a course holds now and returns what is news, with whether it replaced something.
fn record<'a>(
    found: &mut Found,
    id: u64,
    items: &'a [Item],
    seen: Option<&Seen>,
    now: i64,
) -> Vec<(&'a Item, bool)> {
    // A course nobody has looked at yet is only written down.
    let known = seen.is_some() || found.courses.contains_key(&id);
    let course = found.courses.entry(id).or_default();
    let mut news = vec![];
    for item in items {
        if course
            .get(&item.key)
            .is_some_and(|e| e.version == item.version)
        {
            continue;
        }
        let old =
            course.contains_key(&item.key) || seen.is_some_and(|s| s.items.contains_key(&item.key));
        // Also covers a link that only moved to another module.
        let had = course.values().any(|e| e.version == item.version)
            || seen.is_some_and(|s| s.items.values().any(|v| *v == item.version));
        let fresh = known && !had;
        course.insert(
            item.key.clone(),
            Entry {
                version: item.version.clone(),
                found: if fresh { now } else { 0 },
                updated: fresh && old,
                same: item.same.clone(),
            },
        );
        if fresh {
            news.push((item, old));
        }
    }
    // Taken down before the student looked: nothing left to count. The entry stays.
    for (key, entry) in course {
        if !items.iter().any(|i| i.key == *key) {
            entry.found = 0;
        }
    }
    news
}

fn notice(site: Site, id: u64, course: &str, news: &[(&Item, bool)], now: i64) -> Notice {
    let title = match news {
        [(one, _)] => one.name.clone(),
        _ => {
            let names: Vec<_> = news.iter().take(2).map(|(i, _)| i.name.as_str()).collect();
            let more = if news.len() > 2 { "…" } else { "" };
            format!("{} mục mới: {}{more}", news.len(), names.join(", "))
        }
    };
    let mut text = String::new();
    let mut anchors = vec![];
    for (item, updated) in news {
        if !text.is_empty() {
            text.push_str("\n\n");
        }
        let start = text.len();
        text.push_str(&item.name);
        anchors.push((start, text.len(), item.url.clone()));
        text.push('\n');
        text.push_str(&item.section);
        if *updated {
            text.push_str(", Đã cập nhật");
        }
    }
    (
        now,
        MATERIALS_NEW.into(),
        format!("{title}\n{course}"),
        format!("{}/course/view.php?id={id}", site.url),
        Article::Courses { text, anchors },
    )
}

/// The background pass over the active courses. Returns the state to save once the popup is out,
/// or nothing when this account was checked less than half an hour ago.
#[allow(clippy::too_many_arguments)]
pub(crate) fn check(
    site: Site,
    dir: &Path,
    account: u64,
    courses: &[(u64, String)],
    fetch: impl Fn(u64) -> Result<Value> + Sync,
    now: i64,
    notify: bool,
    quiet: bool,
    pending: &mut Pending,
) -> Result<Option<(PathBuf, Vec<u8>)>> {
    let path = found_path(dir, site, account);
    let mut found: Found = load(path.clone());
    if (0..INTERVAL).contains(&(now - found.checked)) {
        return Ok(None);
    }
    found.checked = now;
    let seen: History = load(seen_path(dir, site, account));
    for chunk in courses.chunks(4) {
        let fetched: Vec<_> = std::thread::scope(|scope| {
            let jobs: Vec<_> = chunk
                .iter()
                .map(|course| {
                    let fetch = &fetch;
                    scope.spawn(move || (course, fetch(course.0)))
                })
                .collect();
            jobs.into_iter().map(|job| job.join().unwrap()).collect()
        });
        for ((id, name), data) in fetched {
            let now_there = data.and_then(|v| Ok(items(&documents(site, &v)?, &links(site, &v))));
            let now_there = match now_there {
                Ok(items) => items,
                Err(crate::INVALID_TOKEN) => return Err(crate::INVALID_TOKEN),
                // This course keeps what it had; the others go on.
                Err(e) => {
                    eprintln!("{e}");
                    continue;
                }
            };
            let news = record(&mut found, *id, &now_there, seen.get(id), now);
            if notify && !news.is_empty() {
                pending.queue(notice(site, *id, name, &news, now), quiet);
            }
        }
    }
    let bytes = serde_json::to_vec(&found).map_err(|_| DISK)?;
    Ok(Some((path, bytes)))
}

/// A course was opened and its contents arrived: which items to mark (true for a replaced one),
/// and from now on they are all seen.
pub(super) fn open(
    dir: &Path,
    s: &Subject,
    docs: &[Doc],
    links: &[Link],
    now: i64,
) -> BTreeMap<String, bool> {
    let id = s.course.id;
    let found: Found = load(found_path(dir, s.site, s.owner.id));
    let path = seen_path(dir, s.site, s.owner.id);
    let mut history: History = load(path.clone());
    let found = found.courses.get(&id);
    let seen = history.get(&id);
    let known = found.is_some() || seen.is_some();
    let mut marks = BTreeMap::new();
    let items = items(docs, links);
    for item in &items {
        let mark = match seen.and_then(|s| s.items.get(&item.key)) {
            Some(version) => (*version != item.version).then_some(true),
            None => match found.and_then(|f| f.get(&item.key)) {
                Some(e) if e.version != item.version => Some(true),
                Some(e) => (e.found > 0).then_some(e.updated),
                None => (known
                    && !seen.is_some_and(|s| s.items.values().any(|v| *v == item.version)))
                .then_some(false),
            },
        };
        if let Some(updated) = mark {
            marks.insert(item.key.clone(), updated);
        }
    }
    let course = history.entry(id).or_default();
    course.opened = now;
    course
        .items
        .extend(items.into_iter().map(|i| (i.key, i.version)));
    let saved = fs::create_dir_all(dir)
        .map_err(|_| DISK)
        .and_then(|_| reminders::save(&path, &serde_json::to_vec(&history).map_err(|_| DISK)?));
    if let Err(e) = saved {
        eprintln!("{e}");
    }
    marks
}

/// What the background pass found and the student has not opened yet, per course.
#[derive(Default)]
pub(super) struct Unseen(BTreeMap<(&'static str, u64), BTreeSet<String>>);
impl Unseen {
    pub(super) fn load(dir: &Path, subjects: &[Subject]) -> Self {
        let mut accounts: Vec<(Site, u64)> = vec![];
        for s in subjects {
            if !accounts.contains(&(s.site, s.owner.id)) {
                accounts.push((s.site, s.owner.id));
            }
        }
        let mut unseen = Self::default();
        for (site, account) in accounts {
            let found: Found = load(found_path(dir, site, account));
            let history: History = load(seen_path(dir, site, account));
            for (id, entries) in found.courses {
                let seen = history.get(&id);
                let new: BTreeSet<_> = entries
                    .into_iter()
                    .filter(|(key, e)| {
                        e.found > 0
                            && seen.is_none_or(|s| {
                                e.found > s.opened && s.items.get(key) != Some(&e.version)
                            })
                    })
                    .map(|(_, e)| e.same)
                    .collect();
                if !new.is_empty() {
                    unseen.0.insert((site.key, id), new);
                }
            }
        }
        unseen
    }
    #[cfg(any(test, not(lumus_mobile)))]
    pub(super) fn sample(&mut self, s: &Subject, items: usize) {
        self.0.insert(
            (s.site.key, s.course.id),
            (0..items).map(|i| i.to_string()).collect(),
        );
    }
    // A merged group counts an item held by two of its courses once.
    pub(super) fn count(&self, members: &[Subject]) -> usize {
        members
            .iter()
            .filter_map(|s| self.0.get(&(s.site.key, s.course.id)))
            .flatten()
            .collect::<BTreeSet<_>>()
            .len()
    }
}

pub(super) fn label(mark: Option<bool>) -> &'static str {
    match mark {
        Some(false) => "Mới",
        Some(true) => "Đã cập nhật",
        None => "",
    }
}

#[cfg(test)]
#[path = "updates_tests.rs"]
mod tests;
