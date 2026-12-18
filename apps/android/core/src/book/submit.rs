// Direct submission for Android: the desktop's inspect, review, consent and send, behind plain calls.
use super::*;
use crate::api::{DeadlineStatus, LumusError};
use std::{path::PathBuf, sync::Arc};

type Fail = LumusError;

#[derive(uniffi::Record)]
pub struct SubmitInfo {
    /// Set when the assignment must be filled in on Courses; `fitnhom` is the FIT group-or-solo form.
    pub web_url: Option<String>,
    pub fitnhom: bool,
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
pub struct SubmitForm(Snapshot);

#[derive(uniffi::Object)]
pub struct SubmitReview(Review, Site);

impl SubmitForm {
    fn info_of(s: &Snapshot) -> SubmitInfo {
        SubmitInfo {
            web_url: s.web_form.as_ref().map(|w| w.url.clone()),
            fitnhom: s.web_form.as_ref().is_some_and(|w| w.fitnhom),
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

/// Reads the assignment's rules and current submission from Courses. Errors mean "open it on Courses".
#[uniffi::export]
pub fn submit_inspect(site_key: String, id: u64) -> std::result::Result<Arc<SubmitForm>, Fail> {
    let site = crate::SITES
        .into_iter()
        .find(|s| s.key == site_key)
        .ok_or("Không có trang Courses này.")?;
    Ok(Arc::new(SubmitForm(inspect(site, id)?)))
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
    ) -> std::result::Result<Arc<SubmitReview>, Fail> {
        let draft = Draft {
            text,
            add: add.into_iter().map(PathBuf::from).collect(),
            remove,
            save_draft,
        };
        Ok(Arc::new(SubmitReview(
            review(self.0.clone(), draft)?,
            self.0.site,
        )))
    }
}

#[uniffi::export]
impl SubmitReview {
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
        let out = send(approved, || {
            crate::login::saved(site).is_ok_and(|t| t.is_some())
        });
        if let Some(status) = out.status {
            crate::api::update_cached_statuses(site, &[(self.0.snap.id, status)]);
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
        SubmitForm(mock(crate::SITES[0], 9))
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
                .review("Bài".into(), vec![], vec![], save_draft)
                .unwrap();
            let out = r.send(all()).unwrap();
            assert!(out.status.is_none());
            assert!(out.message.contains("Chưa có gì được gửi lên Courses"));
        }
    }

    #[test]
    fn consent_is_required() {
        let r = form().review("Bài".into(), vec![], vec![], false).unwrap();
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
        assert!(f.review(String::new(), vec![], vec![], false).is_err());
        assert!(
            f.review("x".into(), vec!["relative.txt".into()], vec![], false)
                .is_err()
        );
        assert!(
            f.review("x".into(), vec![], vec!["nope".into()], false)
                .is_err()
        );
        let mut s = mock(crate::SITES[0], 9);
        s.draft_enabled = false;
        assert!(
            SubmitForm(s)
                .review("x".into(), vec![], vec![], true)
                .is_err()
        );
        assert_eq!(f.info().max_files, 5);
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
            )
            .unwrap();
        assert_eq!(r.sizes(), vec![3]);
    }
}
