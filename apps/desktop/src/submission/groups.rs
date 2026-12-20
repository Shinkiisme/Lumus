use super::*;
use std::{fs, path::Path};

const ERROR: &str = "Không cập nhật được nhóm gần nhất của môn học.";

#[derive(serde::Serialize, serde::Deserialize)]
struct Group {
    site: String,
    account: u64,
    course: u64,
    kind: FitNhomKind,
    members: Vec<FitNhomMember>,
}

impl Group {
    fn matches(&self, site: Site, account: u64, course: u64) -> bool {
        self.site == site.key && self.account == account && self.course == course
    }

    fn filtered(&self, fit: &FitNhom) -> Option<Preset> {
        if fit.selected_kind.is_some() || !fit.selected_members.is_empty() {
            return None;
        }
        let ids: Vec<_> = self.members.iter().map(|m| m.id).collect();
        let mut members = normalized_members(Some(self.kind), &ids);
        let count = members.len();
        members.retain(|id| fit.options.iter().any(|m| m.id == *id));
        Some(Preset {
            kind: self.kind,
            missing: count - members.len(),
            members,
        })
    }
}

fn path() -> PathBuf {
    crate::platform::data_dir().join("fitnhom-groups.json")
}

fn read(path: &Path) -> Result<Vec<Group>> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| ERROR),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(_) => Err(ERROR),
    }
}

fn write(path: &Path, groups: &[Group]) -> Result<()> {
    fs::create_dir_all(path.parent().ok_or(ERROR)?).map_err(|_| ERROR)?;
    crate::reminders::save(path, &serde_json::to_vec(groups).map_err(|_| ERROR)?)
}

// Writers share the credential lock with sign-out, including the final token check.
pub(super) fn remember(r: &Review, valid: impl Fn() -> bool) -> Result<()> {
    let s = &r.snap;
    let (Some(course), Some(fit), Some(kind)) = (s.course, &s.fitnhom, r.draft.fitnhom_kind) else {
        return Ok(());
    };
    #[cfg(not(lumus_mobile))]
    let _lock = crate::login::lock_credentials()?;
    #[cfg(lumus_mobile)]
    let _lock = crate::account::LOGIN_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if !valid() {
        return Err(CHANGED);
    }
    let path = path();
    let mut groups = read(&path)?;
    groups.retain(|g| !g.matches(s.site, s.account, course));
    let members = r
        .draft
        .fitnhom_members
        .iter()
        .filter_map(|id| fit.options.iter().find(|m| m.id == *id).cloned())
        .collect();
    groups.push(Group {
        site: s.site.key.into(),
        account: s.account,
        course,
        kind,
        members,
    });
    write(&path, &groups)
}

pub(super) fn suggest(s: &mut Snapshot) {
    if let (Some(course), Some(fit)) = (s.course, &mut s.fitnhom)
        && fit.selected_kind.is_none()
        && let Ok(groups) = read(&path())
        && let Some(group) = groups.iter().find(|g| g.matches(s.site, s.account, course))
    {
        fit.preset = group.filtered(fit);
    }
}

pub(crate) fn clear_groups(site: Site) -> Result<()> {
    clear_site(&path(), site)
}

fn clear_site(path: &Path, site: Site) -> Result<()> {
    let mut groups = read(path)?;
    let before = groups.len();
    groups.retain(|g| g.site != site.key);
    if groups.len() != before {
        write(path, &groups)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saved_groups_are_scoped_filtered_and_cleared_per_site() {
        let path = std::env::temp_dir().join(format!("lumus-groups-{}.json", std::process::id()));
        let [site, other, _] = crate::SITES;
        let member = |id| FitNhomMember {
            id,
            label: format!("SV {id}"),
        };
        let groups = [site, other].map(|s| Group {
            site: s.key.into(),
            account: 7,
            course: 8,
            kind: FitNhomKind::Group,
            members: vec![member(5), member(6)],
        });
        write(&path, &groups).unwrap();
        let saved = read(&path).unwrap();
        let g = &saved[0];
        assert!(g.matches(site, 7, 8));
        assert!(!g.matches(site, 6, 8) && !g.matches(other, 7, 8) && !g.matches(site, 7, 9));
        let mut fit = FitNhom {
            preset: None,
            options: vec![member(5)],
            selected_kind: None,
            selected_members: vec![],
        };
        assert_eq!(
            g.filtered(&fit),
            Some(Preset {
                kind: FitNhomKind::Group,
                members: vec![5],
                missing: 1
            })
        );
        fit.selected_kind = Some(FitNhomKind::Solo);
        assert_eq!(g.filtered(&fit), None);
        clear_site(&path, site).unwrap();
        let left = read(&path).unwrap();
        assert_eq!(left.len(), 1);
        assert!(left[0].matches(other, 7, 8));
        clear_site(&path, other).unwrap();
        assert!(read(&path).unwrap().is_empty());
    }
}
