// New and replaced course documents and links. Two files per account, one writer each:
// the background pass owns "materials", the app owns "materials-seen". A followed Classroom
// class has both too, with each of its sources tracked like a course.
use super::*;
use crate::{
    agenda::CLASSROOM,
    classroom::{ClassView, OPEN_POST, Unit},
    reminders::{self, Article, MATERIALS_NEW, Notice, Pending},
};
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
    // The post an attachment belongs to.
    parent: Option<String>,
}

fn class_items(unit: &Unit) -> Vec<Item> {
    unit.rows
        .iter()
        .map(|r| {
            let post = !r.kind.is_empty();
            Item {
                key: r.key.clone(),
                version: r.version.clone(),
                // Two posts stay two, whatever their address.
                same: if post {
                    r.key.clone()
                } else {
                    merge::normalize_link_url(&r.url)
                },
                name: if post && r.name == OPEN_POST {
                    r.section.clone()
                } else {
                    r.name.clone()
                },
                section: if post {
                    r.kind.into()
                } else {
                    r.section.clone()
                },
                url: r.url.clone(),
                parent: r.parent.clone(),
            }
        })
        .collect()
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
        parent: None,
    });
    let links = links.iter().map(|l| Item {
        key: l.item.clone(),
        version: l.url.clone(),
        same: merge::normalize_link_url(&l.url),
        name: line(&l.name),
        section: line(&l.section),
        url: l.url.clone(),
        parent: None,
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
    // A post edited only to add a file is told once: by the file.
    let parents: BTreeSet<&str> = news
        .iter()
        .filter_map(|(i, _)| i.parent.as_deref())
        .collect();
    for key in &parents {
        if let Some(entry) = course.get_mut(*key) {
            entry.found = 0;
        }
    }
    news.retain(|(i, _)| !parents.contains(i.key.as_str()));
    // Taken down before the student looked: nothing left to count. The entry stays.
    for (key, entry) in course {
        if !items.iter().any(|i| i.key == *key) {
            entry.found = 0;
        }
    }
    news
}

fn notice(link: String, course: &str, news: &[(&Item, bool)], now: i64) -> Notice {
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
        link,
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
                    crate::shared::errlog::write(e);
                    continue;
                }
            };
            let news = record(&mut found, *id, &now_there, seen.get(id), now);
            if notify && !news.is_empty() {
                let link = format!("{}/course/view.php?id={id}", site.url);
                pending.queue(notice(link, name, &news, now), quiet);
            }
        }
    }
    let bytes = serde_json::to_vec(&found).map_err(|_| DISK)?;
    Ok(Some((path, bytes)))
}

/// The background pass over the followed Classroom classes, on what the last sync cached, so news
/// a foreground sync fetched is told here all the same. Returns the state to save once the popup
/// is out, or nothing when it did not change.
pub(crate) fn classes(
    dir: &Path,
    classes: &[ClassView],
    now: i64,
    notify: bool,
    quiet: bool,
    pending: &mut Pending,
) -> Result<Option<(PathBuf, Vec<u8>)>> {
    let Some(account) = classes.first().map(|c| c.account) else {
        return Ok(None);
    };
    let path = found_path(dir, CLASSROOM, account);
    let mut found: Found = load(path.clone());
    let seen: History = load(seen_path(dir, CLASSROOM, account));
    let followed = || classes.iter().filter(|c| c.follow);
    // A class switched off, or a list that is no longer allowed, starts over in silence.
    let tracked: BTreeSet<u64> = followed().flat_map(|c| &c.feed).map(|u| u.id).collect();
    found.courses.retain(|id, _| tracked.contains(id));
    for class in followed() {
        let units: Vec<_> = class.feed.iter().map(|u| (u.id, class_items(u))).collect();
        let mut news = vec![];
        for (id, items) in &units {
            let seen = found
                .courses
                .contains_key(id)
                .then(|| seen.get(id))
                .flatten();
            news.extend(record(&mut found, *id, items, seen, now));
        }
        if notify && !news.is_empty() {
            // The class page says which class "Mở môn học" opens.
            let link = if class.link.is_empty() {
                "https://classroom.google.com/".into()
            } else {
                class.link.clone()
            };
            pending.queue(notice(link, &class.name, &news, now), quiet);
        }
    }
    let bytes = serde_json::to_vec(&found).map_err(|_| DISK)?;
    Ok((fs::read(&path).ok().as_ref() != Some(&bytes)).then_some((path, bytes)))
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
    mark(
        dir,
        s.site,
        s.owner.id,
        s.course.id,
        &items(docs, links),
        now,
    )
}

/// The same for the Classroom classes of a course screen. The caller holds the Classroom lock.
pub(crate) fn open_classes(dir: &Path, classes: &[ClassView], now: i64) -> BTreeMap<String, bool> {
    classes
        .iter()
        .flat_map(|c| c.feed.iter().map(move |u| (c.account, u)))
        .flat_map(|(account, u)| mark(dir, CLASSROOM, account, u.id, &class_items(u), now))
        .collect()
}

fn mark(
    dir: &Path,
    site: Site,
    account: u64,
    id: u64,
    items: &[Item],
    now: i64,
) -> BTreeMap<String, bool> {
    let found: Found = load(found_path(dir, site, account));
    let path = seen_path(dir, site, account);
    let mut history: History = load(path.clone());
    let found = found.courses.get(&id);
    let seen = history.get(&id);
    let known = found.is_some() || seen.is_some();
    let mut marks = BTreeMap::new();
    for item in items {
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
    for item in items {
        if let Some(parent) = &item.parent
            && marks.contains_key(&item.key)
        {
            marks.remove(parent);
        }
    }
    let course = history.entry(id).or_default();
    course.opened = now;
    course
        .items
        .extend(items.iter().map(|i| (i.key.clone(), i.version.clone())));
    let saved = fs::create_dir_all(dir)
        .map_err(|_| DISK)
        .and_then(|_| reminders::save(&path, &serde_json::to_vec(&history).map_err(|_| DISK)?));
    if let Err(e) = saved {
        crate::shared::errlog::write(e);
    }
    marks
}

/// What the background pass found and the student has not opened yet, per course.
#[derive(Default)]
pub(super) struct Unseen(BTreeMap<(&'static str, u64), BTreeSet<String>>);
impl Unseen {
    pub(super) fn load(dir: &Path, subjects: &[Subject], classes: &[ClassView]) -> Self {
        let mut accounts: Vec<(Site, u64)> = classes
            .first()
            .map(|c| (CLASSROOM, c.account))
            .into_iter()
            .collect();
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
    pub(super) fn count(&self, members: &[Subject], classes: &[ClassView]) -> usize {
        let courses = members.iter().map(|s| (s.site.key, s.course.id));
        let units = classes
            .iter()
            .flat_map(|c| &c.feed)
            .map(|u| (CLASSROOM.key, u.id));
        courses
            .chain(units)
            .filter_map(|key| self.0.get(&key))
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
