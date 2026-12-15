// Looks for a newer GitHub release at most once a day and only tells the user.
// Nothing is downloaded or installed, and the request carries no personal data.
use super::*;
use crate::{client_with_timeout, platform};
use iced::widget::column;
use serde_json::Value;
use std::time::{SystemTime, UNIX_EPOCH};

const API: &str = "https://api.github.com/repos/Shinkiisme/courseflow/releases/latest";
const PAGE: &str = "https://github.com/Shinkiisme/courseflow/releases/latest";
const CURRENT: &str = env!("CARGO_PKG_VERSION");
const DAY: u64 = 86_400;

#[derive(Clone, Debug)]
pub(super) enum Action {
    Found(Result<Option<String>>),
    Hide,
    Toggle,
}
pub(super) struct State {
    on: bool,
    hidden: bool,
    // The version without its leading "v", when it is newer than this one.
    latest: Option<String>,
}
impl State {
    pub(super) fn new(preview: bool) -> Self {
        let on = !preview && !off_path().exists();
        Self {
            on,
            hidden: false,
            latest: if on { saved_latest() } else { None },
        }
    }
}

fn path() -> std::path::PathBuf {
    platform::config_dir().join("update")
}
fn off_path() -> std::path::PathBuf {
    platform::config_dir().join("update-off")
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}
// The time of the last check and the newest version it saw.
fn saved() -> (u64, Option<String>) {
    let text = fs::read_to_string(path()).unwrap_or_default();
    let mut lines = text.lines();
    let at = lines.next().and_then(|l| l.parse().ok()).unwrap_or(0);
    (
        at,
        lines.next().map(|v| v.trim_start_matches('v').to_owned()),
    )
}
fn parse(version: &str) -> Option<Vec<u64>> {
    version
        .trim_start_matches('v')
        .split('.')
        .map(|part| part.parse().ok())
        .collect()
}
fn newer(version: &str) -> bool {
    matches!((parse(version), parse(CURRENT)), (Some(a), Some(b)) if a > b)
}
fn check() -> Result<Option<String>> {
    const FAILED: &str = "Không kiểm tra được bản mới.";
    let release: Value = client_with_timeout(Duration::from_secs(10))?
        .get(API)
        .header(
            "User-Agent",
            concat!("CourseFlow/", env!("CARGO_PKG_VERSION")),
        )
        .header("Accept", "application/vnd.github+json")
        .send()
        .and_then(|r| r.error_for_status())
        .and_then(|r| r.json())
        .map_err(|_| FAILED)?;
    let tag = release["tag_name"].as_str().ok_or(FAILED)?;
    let version = tag.trim_start_matches('v');
    let _ = fs::write(path(), format!("{}\n{version}", now()));
    Ok(newer(version).then(|| version.to_owned()))
}

impl App {
    pub(super) fn start_update_check(&self) -> Task<Msg> {
        if !self.update.on || now().saturating_sub(saved().0) < DAY {
            return Task::none();
        }
        worker(check, |found| Msg::Update(Action::Found(found)))
    }
    pub(super) fn update_action(&mut self, action: Action) -> Task<Msg> {
        match action {
            // A failed check stays silent: the next launch tries again.
            Action::Found(found) => {
                if self.update.on
                    && let Ok(version) = found
                {
                    self.update.latest = version
                }
            }
            Action::Hide => self.update.hidden = true,
            Action::Toggle if self.preview => {}
            Action::Toggle => {
                let on = !self.update.on;
                let saved = if on {
                    fs::remove_file(off_path()).is_ok() || !off_path().exists()
                } else {
                    fs::write(off_path(), "").is_ok()
                };
                if saved {
                    self.update.on = on;
                    self.update.hidden = false;
                    self.update.latest = if on { saved_latest() } else { None };
                    return self.start_update_check();
                }
            }
        }
        Task::none()
    }
    pub(super) fn update_notice(&self, p: Colors) -> Option<El<'static>> {
        let version = self
            .update
            .latest
            .as_ref()
            .filter(|_| !self.update.hidden && self.page == Page::Agenda)?;
        let message = format!("CourseFlow {version} đã có, bạn đang dùng {CURRENT}.");
        Some(
            container(
                row![
                    icon("refresh", 16, p.blue),
                    label(message, 14, p.ink).width(Fill),
                    p.text_action(label("Mở trang tải", 14, p.blue), Msg::Open(PAGE.into())),
                    p.text_action(label("Để sau", 14, p.muted), Msg::Update(Action::Hide))
                ]
                .spacing(10)
                .align_y(Center),
            )
            .padding([6, 12])
            .style(move |_| panel(p.tint, 10))
            .into(),
        )
    }
    pub(super) fn update_setting(&self, p: Colors) -> El<'static> {
        let row = row![
            icon("refresh", 16, p.muted),
            label("Kiểm tra bản mới", 14, p.ink),
            gap(),
            toggle(p, if self.update.on { 1. } else { 0. })
        ]
        .spacing(8)
        .align_y(Center);
        let note = format!(
            "Mỗi ngày một lần, app hỏi GitHub xem có bản mới không. Không gửi thông tin cá nhân. Đang dùng {CURRENT}."
        );
        column![
            p.settings_group(vec![
                p.settings_btn(row, Msg::Update(Action::Toggle))
                    .width(Fill)
                    .into()
            ]),
            container(label(note, 12, p.muted)).padding([0, 14])
        ]
        .spacing(6)
        .into()
    }
}
fn saved_latest() -> Option<String> {
    saved().1.filter(|v| newer(v))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions_by_number() {
        assert_eq!(parse("v0.10.2"), Some(vec![0, 10, 2]));
        assert!(parse("0.2.0-rc1").is_none());
        let major: u64 = CURRENT.split('.').next().unwrap().parse().unwrap();
        assert!(newer(&format!("{}.0.0", major + 1)));
        assert!(newer(&format!("v{}.0.0", major + 1)));
        assert!(!newer(CURRENT));
        assert!(!newer("0.0.1"));
        assert!(!newer("latest"));
    }
}
