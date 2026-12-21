// Explicit local preferences and aggregate votes only.
// Never store raw source URLs, images or entire conversations.
use crate::{platform, read_optional, reminders};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::sync::Mutex;

static WRITER: Mutex<()> = Mutex::new(());
const FILE: &str = "intelligence-decisions.json";

#[derive(Default, Deserialize, Serialize)]
pub(crate) struct Decisions {
    hidden: Vec<String>,
    #[serde(default)]
    nicknames: Vec<(String, String)>,
    #[serde(default)]
    votes: [u64; 2],
    requirements: Vec<(String, u64, String)>,
}

fn digest(key: &str) -> String {
    format!("{:x}", Sha256::digest(key.as_bytes()))
}
pub(crate) fn load() -> crate::Result<Decisions> {
    Ok(read_optional(platform::data_dir().join(FILE))?.unwrap_or_default())
}
fn update(f: impl FnOnce(&mut Decisions)) -> bool {
    let Ok(_guard) = WRITER.lock() else {
        return false;
    };
    let Ok(mut data) = load() else { return false };
    f(&mut data);
    data.hidden.drain(..data.hidden.len().saturating_sub(500));
    data.requirements
        .drain(..data.requirements.len().saturating_sub(500));
    let Ok(bytes) = serde_json::to_vec(&data) else {
        return false;
    };
    reminders::save(&platform::data_dir().join(FILE), &bytes).is_ok()
}
impl Decisions {
    pub(crate) fn course(&self, nickname: &str) -> Option<&str> {
        self.nicknames
            .iter()
            .find(|(name, _)| name == nickname)
            .map(|(_, course)| course.as_str())
    }
    fn rename(&mut self, name: &str, course: Option<&str>) {
        self.nicknames.retain(|(n, _)| n != name);
        if let Some(c) = course {
            self.nicknames.push((name.into(), c.into()));
        }
    }
    pub(crate) fn dismissed(&self, key: &str) -> bool {
        self.hidden.contains(&digest(key))
    }
    pub(crate) fn attached(&self, site: &str, id: u64) -> Vec<String> {
        self.requirements
            .iter()
            .filter(|(s, i, _)| s == site && *i == id)
            .map(|(_, _, q)| q.clone())
            .collect()
    }
}
#[cfg(lumus_mobile)]
pub(crate) fn dismissed(key: &str) -> bool {
    load().is_ok_and(|d| d.dismissed(key))
}
pub(crate) fn nickname(name: &str, course: Option<&str>) -> bool {
    update(|data| data.rename(name, course))
}
pub(crate) fn vote(correct: bool) -> bool {
    update(|data| {
        let count = &mut data.votes[usize::from(correct)];
        *count = count.saturating_add(1);
    })
}
pub(crate) fn dismiss(key: &str) -> bool {
    let id = digest(key);
    update(|d| {
        if !d.hidden.contains(&id) {
            d.hidden.push(id)
        }
    })
}
#[cfg(lumus_mobile)]
pub(crate) fn attached(site: &str, id: u64) -> Vec<String> {
    load().unwrap_or_default().attached(site, id)
}
pub(crate) fn attach(site: &str, id: u64, quote: &str) -> bool {
    if !crate::SITES.iter().any(|s| s.key == site)
        || quote.trim().is_empty()
        || quote.chars().count() > 240
    {
        return false;
    }
    let row = (site.to_owned(), id, quote.to_owned());
    update(|d| {
        if !d.requirements.contains(&row) {
            d.requirements.push(row)
        }
    })
}
pub(crate) fn forget(site: &str) -> crate::Result<()> {
    if !platform::data_dir().join(FILE).exists() {
        return Ok(());
    }
    update(|d| {
        d.requirements.retain(|(s, _, _)| s != site);
        d.nicknames.clear();
        d.votes = [0; 2];
        d.hidden.clear()
    })
    .then_some(())
    .ok_or("Không cập nhật được gợi ý của tài khoản cũ.")
}

#[test]
fn same_id_different_site() {
    let data = Decisions {
        hidden: vec![digest("fit:1:old")],
        requirements: vec![("fit".into(), 1, "PDF".into())],
        ..Default::default()
    };
    assert!(data.dismissed("fit:1:old"));
    assert!(!data.dismissed("fit:1:new"));
    assert_eq!(data.attached("fit", 1), ["PDF"]);
    assert!(data.attached("hcmus", 1).is_empty());
}

#[test]
fn old_preferences_and_explicit_course_names() {
    let mut d: Decisions = serde_json::from_str(r#"{"hidden":[],"requirements":[]}"#).unwrap();
    assert_eq!(d.votes, [0; 2]);
    d.rename("code", Some("Kỹ thuật lập trình"));
    assert_eq!(d.course("code"), Some("Kỹ thuật lập trình"));
    d.rename("code", None);
    assert!(d.course("code").is_none());
}
