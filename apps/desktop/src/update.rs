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
    Check,
    Checked(Result<Option<String>>),
}
// The answer to a check the user asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Manual {
    Idle,
    Checking,
    Latest,
    Found(String),
    Failed,
}
pub(super) struct State {
    on: bool,
    hidden: bool,
    manual: Manual,
    // The version without its leading "v", when it is newer than this one.
    latest: Option<String>,
}
impl State {
    pub(super) fn new(preview: bool) -> Self {
        let on = !preview && !off_path().exists();
        Self {
            on,
            hidden: false,
            manual: Manual::Idle,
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
            Action::Check if self.preview || self.update.manual == Manual::Checking => {}
            Action::Check => {
                self.update.manual = Manual::Checking;
                return worker(check, |found| Msg::Update(Action::Checked(found)));
            }
            Action::Checked(found) => match found {
                Ok(Some(version)) => {
                    // Automatic checks may be off, but the user asked, so say so here.
                    if self.update.on {
                        self.update.latest = Some(version.clone());
                        self.update.hidden = false;
                    }
                    self.update.manual = Manual::Found(version)
                }
                Ok(None) => self.update.manual = Manual::Latest,
                Err(_) => self.update.manual = Manual::Failed,
            },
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
        let auto = row![
            icon("clock", 16, p.muted),
            label("Tự kiểm tra bản mới", 14, p.ink),
            gap(),
            toggle(p, if self.update.on { 1. } else { 0. })
        ]
        .spacing(8)
        .align_y(Center);
        let (name, state, color, on_press) = match &self.update.manual {
            Manual::Idle => ("Kiểm tra ngay", String::new(), p.muted, Some(Action::Check)),
            Manual::Checking => ("Kiểm tra ngay", "Đang kiểm tra…".into(), p.muted, None),
            Manual::Latest => (
                "Kiểm tra ngay",
                format!("Bạn đang dùng bản mới nhất ({CURRENT})"),
                p.muted,
                Some(Action::Check),
            ),
            Manual::Failed => (
                "Kiểm tra ngay",
                "Không kiểm tra được, thử lại".into(),
                p.danger,
                Some(Action::Check),
            ),
            Manual::Found(version) => (
                "Mở trang tải",
                format!("Có bản mới {version}"),
                p.blue,
                None,
            ),
        };
        let found = matches!(self.update.manual, Manual::Found(_));
        let now = row![
            icon(
                if found { "open" } else { "refresh" },
                16,
                if found { p.blue } else { p.muted }
            ),
            label(name, 14, if found { p.blue } else { p.ink }),
            gap(),
            label(state, 14, color)
        ]
        .spacing(8)
        .align_y(Center);
        let press = if found {
            Some(Msg::Open(PAGE.into()))
        } else {
            on_press.map(Msg::Update)
        };
        let check = p
            .settings_btn(now, Msg::Update(Action::Check))
            .on_press_maybe(press)
            .width(Fill);
        let note = format!(
            "Tự kiểm tra mỗi ngày một lần bằng cách hỏi GitHub bản mới nhất. Không gửi thông tin cá nhân. Đang dùng {CURRENT}."
        );
        column![
            p.settings_group(vec![
                p.settings_btn(auto, Msg::Update(Action::Toggle))
                    .width(Fill)
                    .into(),
                check.into()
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

    #[test]
    fn a_check_the_user_asks_for_shows_its_answer() {
        let (mut app, _) = App::new(true);
        let _ = app.update_action(Action::Check);
        // The preview never reaches the network.
        assert_eq!(app.update.manual, Manual::Idle);
        let _ = app.update_action(Action::Checked(Ok(None)));
        assert_eq!(app.update.manual, Manual::Latest);
        let _ = app.update_action(Action::Checked(Err("lỗi")));
        assert_eq!(app.update.manual, Manual::Failed);
        // With automatic checks off, the answer shows in Settings but not as a banner.
        let _ = app.update_action(Action::Checked(Ok(Some("9.9.9".into()))));
        assert_eq!(app.update.manual, Manual::Found("9.9.9".into()));
        assert!(app.update.latest.is_none());
        app.update.on = true;
        let _ = app.update_action(Action::Checked(Ok(Some("9.9.9".into()))));
        assert_eq!(app.update.latest.as_deref(), Some("9.9.9"));
    }
}
