use super::*;
use crate::Result;
use sha2::{Digest, Sha256};
use std::path::Path;

const FILE: &str = "notice-groups.json";

pub(super) fn hash(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(super) enum Delivery {
    New,
    Changed(String),
    Due(u64, i64, i64),
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Member {
    pub evidence: Evidence,
    pub title: String,
    pub aliases: BTreeSet<String>,
    pub proposal: Proposal,
}
impl Member {
    pub fn key(&self) -> String {
        hash(&format!(
            "{}\n{}",
            self.evidence.owner, self.evidence.object
        ))
    }
}

#[derive(Default, Debug, Serialize, Deserialize)]
pub(crate) struct Group {
    pub(super) members: BTreeMap<String, Member>,
    pub(super) sent: BTreeSet<Delivery>,
    pub version: String,
    pub candidate: String,
    pub source: String,
    pub before: String,
    pub task: Option<u64>,
    pub dismissed: bool,
    pub conflict: bool,
    pub confirmed: bool,
    // A later version arrived after the deadline was saved: undo no longer matches the card.
    #[serde(default)]
    pub revised: bool,
}
impl Group {
    pub(super) fn selected(&self) -> Option<&Member> {
        self.members.get(&self.source)
    }
    pub(super) fn official(&self) -> bool {
        self.members.values().any(|m| !m.evidence.target.is_empty())
    }
    pub(super) fn reset_source(&mut self, key: String) {
        self.source = key;
        let version = &self.members[&self.source].evidence.text_hash;
        self.revised |= self.task.is_some() && self.version != *version;
        self.version.clone_from(version);
        self.dismissed = false;
        self.confirmed = false;
    }
}

#[derive(Serialize, Deserialize, Debug)]
pub(crate) struct Index {
    schema: u8,
    pub groups: BTreeMap<String, Group>,
    pub(super) splits: BTreeSet<(String, String)>,
}
pub(super) fn pair(a: &str, b: &str) -> (String, String) {
    (a.min(b).into(), a.max(b).into())
}
impl Default for Index {
    fn default() -> Self {
        Self {
            schema: 1,
            groups: BTreeMap::new(),
            splits: BTreeSet::new(),
        }
    }
}
impl Index {
    pub fn load(dir: &Path) -> Result<Self> {
        match crate::read_optional::<Index>(dir.join(FILE))? {
            Some(i) if i.schema == 1 && i.groups.values().all(|g| g.selected().is_some()) => Ok(i),
            Some(_) => Err("Không đọc được nhóm thông báo."),
            None => Ok(Self::default()),
        }
    }
    pub fn save(&self, dir: &Path) -> Result<()> {
        let bytes = serde_json::to_vec(self).map_err(|_| super::super::STATE_ERROR)?;
        super::super::save(&dir.join(FILE), &bytes)
    }

    pub(crate) fn compact(&mut self, keep: &BTreeSet<String>, tasks: &BTreeSet<u64>) {
        self.groups.retain(|_, g| {
            for m in g.members.values_mut() {
                m.aliases.retain(|a| keep.contains(a));
            }
            g.task.is_some_and(|t| tasks.contains(&t))
                || g.members.values().any(|m| !m.aliases.is_empty())
        });
        let keys: BTreeSet<_> = self
            .groups
            .values()
            .flat_map(|g| g.members.keys())
            .collect();
        self.splits
            .retain(|(a, b)| keys.contains(a) && keys.contains(b));
    }

    // Same source ID wins over matching text. Never transitively join incompatible groups.
    pub(super) fn classify(&mut self, mut row: Member) -> String {
        let key = row.key();
        let e = &row.evidence;
        if let Some((id, g)) = self
            .groups
            .iter_mut()
            .find(|(_, g)| g.members.contains_key(&key))
        {
            let prev = &g.members[&key];
            let old = &prev.evidence;
            let relation = relation(old, e);
            let stale = e
                .revision
                .zip(old.revision)
                .is_some_and(|(new, old)| new < old)
                || (old.complete && !e.complete)
                || (e.target.is_empty()
                    && e.text_hash != g.version
                    && g.sent.contains(&Delivery::Changed(e.text_hash.clone()))
                    && e.revision <= old.revision);
            if stale || (e.text_hash == old.text_hash && e.due == old.due) {
                let kept = g.members.get_mut(&key).unwrap();
                // The same text, now known to be whole, is not a new version of anything.
                if !stale && e.complete {
                    kept.evidence = row.evidence;
                }
                kept.aliases.extend(row.aliases);
                return id.clone();
            }
            row.aliases.extend(prev.aliases.iter().cloned());
            let enrichment = !old.complete && e.complete && old.due.is_empty();
            let changed = !enrichment && e.due != old.due;
            let conflict = !enrichment
                && (e.cancelled
                    || (e.target.is_empty() && relation != Relation::Update)
                    || (changed && g.source != key));
            if changed && !e.target.is_empty() {
                g.sent.retain(|event| matches!(event, Delivery::New));
            }
            if changed && !old.due.is_empty() {
                g.before.clone_from(&old.due);
            }
            g.conflict = conflict;
            g.members.insert(key.clone(), row);
            g.reset_source(key);
            return id.clone();
        }
        let mut copies = vec![];
        let mut candidates = vec![];
        for (id, g) in &self.groups {
            if g.members
                .keys()
                .any(|k| self.splits.contains(&pair(k, &key)))
            {
                continue;
            }
            let members: Vec<_> = g.members.values().map(|m| m.evidence.clone()).collect();
            if accepts(&members, e) {
                copies.push(id.clone());
            } else if members
                .iter()
                .any(|m| matches!(relation(m, e), Relation::Review | Relation::Cancel))
                && members.iter().all(|m| relation(m, e) != Relation::Separate)
            {
                candidates.push(id.clone());
            }
        }
        if let [id] = &copies[..] {
            let g = self.groups.get_mut(id).unwrap();
            let better = !e.target.is_empty()
                || (g.task.is_none()
                    && !g.dismissed
                    && !g.conflict
                    && g.selected().is_some_and(|m| {
                        m.proposal.quote.is_empty() && !row.proposal.quote.is_empty()
                    }));
            g.members.insert(key.clone(), row);
            if better {
                g.reset_source(key);
            }
            return id.clone();
        }
        let mut g = Group {
            conflict: e.cancelled || e.correction || !copies.is_empty() || !candidates.is_empty(),
            ..Default::default()
        };
        for candidate in &candidates {
            let other = self.groups.get_mut(candidate).unwrap();
            other.conflict = true;
        }
        if let [candidate] = &candidates[..] {
            g.candidate = candidate.clone();
            if let Some(other) = self.groups[candidate].selected() {
                g.before.clone_from(&other.evidence.due);
            }
        }
        g.members.insert(key.clone(), row);
        g.reset_source(key.clone());
        let mut id = key;
        while self.groups.contains_key(&id) {
            id = hash(&id);
        }
        self.groups.insert(id.clone(), g);
        id
    }
    pub fn prune(&mut self, owner: &str) -> Vec<String> {
        let mut removed = vec![];
        self.groups.retain(|id, g| {
            g.members.retain(|_, m| m.evidence.owner != owner);
            if g.members.is_empty() {
                removed.push(id.clone());
                return false;
            }
            if g.selected().is_none() {
                g.reset_source(g.members.keys().next().unwrap().clone());
                g.conflict = true;
                g.before.clear();
            }
            true
        });
        for g in self.groups.values_mut() {
            if removed.contains(&g.candidate) {
                g.candidate.clear();
                g.before.clear();
            }
        }
        removed
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn learning_that_a_saved_notice_is_whole_reopens_nothing() {
        let row = |complete| Member {
            evidence: Evidence {
                owner: "news".into(),
                object: "https://hcmus.edu.vn/tin/".into(),
                text_hash: "a".into(),
                due: "17:00 05/01/2099".into(),
                complete,
                ..Default::default()
            },
            title: "Đăng ký".into(),
            aliases: Default::default(),
            proposal: Default::default(),
        };
        let mut index = Index::default();
        let id = index.classify(row(false));
        index.groups.get_mut(&id).unwrap().dismissed = true;
        assert_eq!(index.classify(row(true)), id);
        let group = &index.groups[&id];
        assert!(group.dismissed && !group.conflict);
        assert!(group.selected().unwrap().evidence.complete);
    }
    #[test]
    fn delivery_key_keeps_windows() {
        let mut seen = BTreeSet::new();
        assert!(seen.insert(Delivery::Due(7, 2000, 24)));
        assert!(!seen.insert(Delivery::Due(7, 2000, 24)));
        assert!(seen.insert(Delivery::Due(7, 2000, 1)));
        assert!(seen.insert(Delivery::Due(7, 2200, 1)));
    }
    #[test]
    fn corrupt_index_is_preserved() {
        let dir = std::env::temp_dir().join(format!(
            "lumus-group-{}",
            chrono::Utc::now().timestamp_nanos_opt().unwrap()
        ));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join(FILE);
        std::fs::write(&path, b"{").unwrap();
        assert!(Index::load(&dir).is_err());
        assert_eq!(std::fs::read(path).unwrap(), b"{");
    }
}
#[test]
fn index_roundtrip_and_pruning() {
    let member = |owner: &str, link: &str| Member {
        evidence: Evidence {
            object: link.into(),
            owner: owner.into(),
            reference: "https://fit.hcmus.edu.vn/p/1".into(),
            ..Default::default()
        },
        ..Default::default()
    };
    let mut index = Index::default();
    let a = member("fit", "a");
    let b = member("news", "b");
    let c = member("fit", "c");
    index.splits.insert(pair(&a.key(), &c.key()));
    let id = index.classify(a);
    assert_eq!(id, index.classify(b));
    let separate = index.classify(c);
    assert_ne!(id, separate);
    let mut restored: Index = serde_json::from_slice(&serde_json::to_vec(&index).unwrap()).unwrap();
    assert_eq!(restored.prune("fit"), vec![separate]);
    assert_eq!(restored.groups[&id].members.len(), 1);
}

#[test]
fn retaining_recent_pins_and_tasks_drops_expired_aliases() {
    let mut idx = Index::default();
    for name in ["recent", "pin", "task", "expired"] {
        let id = idx.classify(Member {
            evidence: Evidence {
                object: name.into(),
                ..Default::default()
            },
            aliases: BTreeSet::from([name.into(), "old".into()]),
            ..Default::default()
        });
        if name == "task" {
            idx.groups.get_mut(&id).unwrap().task = Some(43);
        }
    }
    idx.compact(
        &BTreeSet::from(["recent".into(), "pin".into()]),
        &BTreeSet::from([43]),
    );
    assert_eq!(idx.groups.len(), 3);
    assert!(
        idx.groups
            .values()
            .all(|g| !g.selected().unwrap().aliases.contains("old"))
    );
}
