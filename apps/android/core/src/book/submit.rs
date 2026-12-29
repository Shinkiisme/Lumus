// Direct submission for Android: the desktop's inspect, review, consent and send, behind plain calls.
use super::*;
use crate::api::{DeadlineStatus, LumusError};
use std::{path::PathBuf, sync::Arc};

type Fail = LumusError;

#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum FitNhomChoice {
    Solo,
    Group,
}
impl From<FitNhomKind> for FitNhomChoice {
    fn from(k: FitNhomKind) -> Self {
        match k {
            FitNhomKind::Solo => Self::Solo,
            FitNhomKind::Group => Self::Group,
        }
    }
}
impl From<FitNhomChoice> for FitNhomKind {
    fn from(c: FitNhomChoice) -> Self {
        match c {
            FitNhomChoice::Solo => Self::Solo,
            FitNhomChoice::Group => Self::Group,
        }
    }
}

#[derive(uniffi::Record, Clone)]
pub struct FitNhomOption {
    pub id: u64,
    pub label: String,
}

#[derive(uniffi::Record, Clone)]
pub struct FitNhomInfo {
    pub options: Vec<FitNhomOption>,
    pub selected_kind: Option<FitNhomChoice>,
    pub selected_members: Vec<u64>,
    pub preset_kind: Option<FitNhomChoice>,
    pub preset_members: Vec<u64>,
    pub missing_members: u64,
}

#[derive(uniffi::Record)]
pub struct SubmitInfo {
    /// Set when the assignment must be filled in on Courses; `fitnhom` is the FIT group-or-solo form.
    pub web_url: Option<String>,
    pub fitnhom: bool,
    pub needs_web_login: bool,
    pub account: u64,
    pub site_url: String,
    pub fitnhom_info: Option<FitNhomInfo>,
    pub status: DeadlineStatus,
    pub group: bool,
    pub draft_enabled: bool,
    pub statement: Option<String>,
    pub text: Option<String>,
    pub files: Vec<String>,
    pub max_files: u64,
    /// 0 means no limit beyond the 128 MiB total.
    pub max_bytes: u64,
    pub extensions: String,
    pub allow_text: bool,
    /// 0 means no limit.
    pub max_words: u64,
}

#[derive(uniffi::Record)]
pub struct SubmitConsent {
    pub confirmed: bool,
    pub group: bool,
    pub overwrite: bool,
    pub statement: bool,
}

#[derive(uniffi::Record)]
pub struct SubmitOutcome {
    pub waiting_team: bool,
    pub status: Option<DeadlineStatus>,
    pub message: String,
}

#[derive(uniffi::Object)]
pub struct SubmitForm(Snapshot, u64, String);

#[derive(uniffi::Object)]
pub struct SubmitReview(Review, Site, u64, String);

impl SubmitForm {
    fn info_of(s: &Snapshot) -> SubmitInfo {
        SubmitInfo {
            web_url: s.web_form.as_ref().map(|w| w.url.clone()),
            fitnhom: s.web_form.as_ref().is_some_and(|w| w.fitnhom),
            needs_web_login: s.web_form.as_ref().is_some_and(|w| w.needs_web_login),
            account: s.account,
            site_url: s.site.url.into(),
            fitnhom_info: s.fitnhom.as_ref().map(|f| FitNhomInfo {
                options: f
                    .options
                    .iter()
                    .map(|m| FitNhomOption {
                        id: m.id,
                        label: m.label.clone(),
                    })
                    .collect(),
                selected_kind: f.selected_kind.map(Into::into),
                selected_members: f.selected_members.clone(),
                preset_kind: f.preset.as_ref().map(|p| p.kind.into()),
                preset_members: f
                    .preset
                    .as_ref()
                    .map(|p| p.members.clone())
                    .unwrap_or_default(),
                missing_members: f.preset.as_ref().map_or(0, |p| p.missing as u64),
            }),
            status: s.status.into(),
            group: s.group.is_some(),
            draft_enabled: s.draft_enabled,
            statement: s.statement.clone(),
            text: s.text.clone(),
            files: s.files.clone(),
            max_files: s.max_files as u64,
            max_bytes: s.max_bytes,
            extensions: s.extensions.clone(),
            allow_text: s.allow_text,
            max_words: s.max_words as u64,
        }
    }
}

/// Local sample for the submission review screen. No account or network access.
#[uniffi::export]
pub fn sample_submit() -> Arc<SubmitForm> {
    Arc::new(SubmitForm(mock(crate::SITES[0], 9), 0, String::new()))
}

/// Reads the assignment's rules and current submission from Courses. Errors mean "open it on Courses".
#[uniffi::export]
pub fn submit_inspect(site_key: String, id: u64) -> std::result::Result<Arc<SubmitForm>, Fail> {
    let site = crate::SITES
        .into_iter()
        .find(|s| s.key == site_key)
        .ok_or("Không có trang Courses này.")?;
    let ep = crate::account::epoch();
    let token = crate::login::saved(site)?.ok_or(crate::INVALID_TOKEN)?;
    let snap = inspect(site, id, true)?;
    if crate::account::epoch() != ep
        || crate::login::saved(site)?.as_deref() != Some(token.as_str())
    {
        return Err("Phiên đăng nhập vừa thay đổi. Hãy mở lại bài tập.".into());
    }
    Ok(Arc::new(SubmitForm(snap, ep, token)))
}

#[uniffi::export]
impl SubmitForm {
    pub fn info(&self) -> SubmitInfo {
        Self::info_of(&self.0)
    }
    /// `add` holds absolute paths of copies whose file names are the original names.
    pub fn review(
        &self,
        text: String,
        add: Vec<String>,
        remove: Vec<String>,
        save_draft: bool,
        fitnhom_kind: Option<FitNhomChoice>,
        fitnhom_members: Vec<u64>,
    ) -> std::result::Result<Arc<SubmitReview>, Fail> {
        let draft = Draft {
            text,
            add: add.into_iter().map(PathBuf::from).collect(),
            remove,
            save_draft,
            fitnhom_kind: fitnhom_kind.map(Into::into),
            fitnhom_members,
        };
        Ok(Arc::new(SubmitReview(
            review(self.0.clone(), draft)?,
            self.0.site,
            self.1,
            self.2.clone(),
        )))
    }
}

#[uniffi::export]
impl SubmitReview {
    pub fn checklist(&self, text: String) -> Vec<String> {
        self.0.checklist(&text)
    }
    pub fn overwrites(&self) -> bool {
        self.0.overwrites
    }
    /// Sizes of the added files, in the order they were passed.
    pub fn sizes(&self) -> Vec<u64> {
        self.0.sizes.clone()
    }
    /// Blocks. Fails without sending unless every confirmation the review needs is given.
    pub fn send(&self, consent: SubmitConsent) -> std::result::Result<SubmitOutcome, Fail> {
        let approved = self.0.clone().approve(Consent {
            confirmed: consent.confirmed,
            group: consent.group,
            overwrite: consent.overwrite,
            statement: consent.statement,
        })?;
        let site = self.1;
        let ep = self.2;
        let token = self.3.clone();
        let still_valid = || {
            crate::account::epoch() == ep
                && crate::login::saved(site).is_ok_and(|t| t.as_deref() == Some(token.as_str()))
        };
        let out = send(approved, still_valid);
        if !self.0.snap.mock && !still_valid() {
            return Err("Phiên đăng nhập vừa thay đổi. Hãy mở lại bài tập để kiểm tra.".into());
        }
        if let Some(status) = out.status
            && !crate::api::commit_submitted_status_if(site, self.0.snap.id, status, still_valid)
        {
            return Err("Phiên đăng nhập vừa thay đổi. Hãy mở lại bài tập để kiểm tra.".into());
        }
        Ok(SubmitOutcome {
            waiting_team: out.waiting_team,
            status: out.status.map(Into::into),
            message: out.message.into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form() -> SubmitForm {
        SubmitForm(mock(crate::SITES[0], 9), 0, String::new())
    }
    fn all() -> SubmitConsent {
        SubmitConsent {
            confirmed: true,
            group: true,
            overwrite: true,
            statement: true,
        }
    }

    #[test]
    fn mock_draft_and_final_never_reach_courses() {
        for save_draft in [true, false] {
            let r = form()
                .review("Bài".into(), vec![], vec![], save_draft, None, vec![])
                .unwrap();
            let out = r.send(all()).unwrap();
            assert!(out.status.is_none());
            assert!(out.message.contains("Chưa có gì được gửi lên Courses"));
        }
    }

    #[test]
    fn consent_is_required() {
        let r = form()
            .review("Bài".into(), vec![], vec![], false, None, vec![])
            .unwrap();
        assert!(
            r.send(SubmitConsent {
                confirmed: false,
                ..all()
            })
            .is_err()
        );
    }

    #[test]
    fn review_rules_survive_the_glue() {
        let f = form();
        assert!(
            f.review(String::new(), vec![], vec![], false, None, vec![])
                .is_err()
        );
        assert!(
            f.review(
                "x".into(),
                vec!["relative.txt".into()],
                vec![],
                false,
                None,
                vec![]
            )
            .is_err()
        );
        assert!(
            f.review("x".into(), vec![], vec!["nope".into()], false, None, vec![])
                .is_err()
        );
        let mut s = mock(crate::SITES[0], 9);
        s.draft_enabled = false;
        assert!(
            SubmitForm(s, 0, String::new())
                .review("x".into(), vec![], vec![], true, None, vec![])
                .is_err()
        );
        assert_eq!(f.info().max_files, 5);
    }

    #[test]
    fn fitnhom_glue_maps_options_and_validates_selection() {
        let mut s = mock(crate::SITES[0], 9);
        s.draft_enabled = false;
        s.fitnhom = Some(FitNhom {
            preset: None,
            options: vec![
                FitNhomMember {
                    id: 19682,
                    label: "CQ-CNTT – A".into(),
                },
                FitNhomMember {
                    id: 19925,
                    label: "CQ-CNTT – B".into(),
                },
            ],
            selected_kind: Some(FitNhomKind::Group),
            selected_members: vec![19682],
        });
        let f = SubmitForm(s, 0, String::new());
        let info = f.info().fitnhom_info.unwrap();
        assert_eq!(info.options.len(), 2);
        assert_eq!(info.selected_kind, Some(FitNhomChoice::Group));
        assert_eq!(info.selected_members, vec![19682]);
        assert!(
            f.review("x".into(), vec![], vec![], false, None, vec![])
                .is_err()
        );
        assert!(
            f.review(
                "x".into(),
                vec![],
                vec![],
                false,
                Some(FitNhomChoice::Group),
                vec![]
            )
            .is_err()
        );
        assert!(
            f.review(
                "x".into(),
                vec![],
                vec![],
                false,
                Some(FitNhomChoice::Group),
                vec![19925]
            )
            .is_ok()
        );
    }

    #[test]
    fn added_files_are_sized() {
        let dir = std::env::temp_dir().join("lumus-submit-test");
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("bai.txt");
        std::fs::write(&p, b"abc").unwrap();
        let r = form()
            .review(
                String::new(),
                vec![p.to_string_lossy().into()],
                vec![],
                false,
                None,
                vec![],
            )
            .unwrap();
        assert_eq!(r.sizes(), vec![3]);
    }
}
