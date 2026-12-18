// Looks for a newer GitHub release at most once a day and only tells the user.
// Nothing is downloaded or installed, and the request carries no personal data.
use super::*;
use crate::platform;
use iced::widget::column;
use serde_json::Value;
use std::time::{SystemTime, UNIX_EPOCH};

const API: &str = "https://api.github.com/repos/Shinkiisme/Lumus/releases?per_page=20";
const PAGE: &str = "https://github.com/Shinkiisme/Lumus/releases/latest";
const RELEASE_TAG: &str = "https://github.com/Shinkiisme/Lumus/releases/tag/v";
const CURRENT: &str = env!("CARGO_PKG_VERSION");
const DAY: u64 = 86_400;
const DESKTOP_ASSETS: [&str; 3] = [
    "Lumus-Setup.exe",
    "Lumus-macOS.dmg",
    "Lumus-Linux-x86_64.tar.gz",
];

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
    dismissed: Option<String>,
    manual: Manual,
    // The version without its leading "v", when it is newer than this one.
    latest: Option<String>,
}
impl State {
    pub(super) fn new(preview: bool) -> Self {
        let on = !preview && !crate::flatpak() && !off_path().exists();
        Self {
            on,
            hidden: false,
            dismissed: if on { saved_dismissed() } else { None },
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
fn dismissed_path() -> std::path::PathBuf {
    platform::config_dir().join("update-dismissed")
}
fn write_config(file: &std::path::Path, text: &str) -> std::io::Result<()> {
    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent)?;
    }
    reminders::save(file, text.as_bytes()).map_err(std::io::Error::other)
}
fn saved_dismissed() -> Option<String> {
    fs::read_to_string(dismissed_path())
        .ok()
        .map(|s| s.trim().trim_start_matches('v').to_owned())
        .filter(|s| !s.is_empty())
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
fn trim_zeros(mut parts: Vec<u64>) -> Vec<u64> {
    while parts.last() == Some(&0) {
        parts.pop();
    }
    parts
}
fn newer(version: &str) -> bool {
    matches!(
        (
            parse(version).map(trim_zeros),
            parse(CURRENT).map(trim_zeros)
        ),
        (Some(a), Some(b)) if a > b
    )
}
fn release_page(version: &str) -> String {
    let clean = version.trim().trim_start_matches('v');
    if parse(clean).is_some() {
        format!("{RELEASE_TAG}{clean}")
    } else {
        PAGE.to_owned()
    }
}
fn pick_desktop_release(releases: &Value) -> Option<&str> {
    for release in releases.as_array()? {
        if release["draft"].as_bool() == Some(true) || release["prerelease"].as_bool() == Some(true)
        {
            continue;
        }
        let Some(tag) = release["tag_name"].as_str() else {
            continue;
        };
        if tag.starts_with("android-") {
            continue;
        }
        let version = tag.trim_start_matches('v');
        if parse(version).is_none() {
            continue;
        }
        if let Some(assets) = release["assets"].as_array()
            && !assets.is_empty()
            && !assets.iter().any(|asset| {
                asset["name"]
                    .as_str()
                    .is_some_and(|name| DESKTOP_ASSETS.contains(&name))
            })
        {
            continue;
        }
        return Some(version);
    }
    None
}
fn check() -> Result<Option<String>> {
    const FAILED: &str = "Chưa kiểm tra được bản mới. Kiểm tra mạng rồi thử lại.";
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(10))
        .https_only(true)
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 3 {
                return attempt.stop();
            }
            if attempt.url().scheme() == "https"
                && attempt.url().host_str() == Some("api.github.com")
            {
                attempt.follow()
            } else {
                attempt.error("unexpected redirect host")
            }
        }))
        .build()
        .map_err(|_| FAILED)?;
    let releases: Value = client
        .get(API)
        .header("User-Agent", concat!("Lumus/", env!("CARGO_PKG_VERSION")))
        .header("Accept", "application/vnd.github+json")
        .send()
        .and_then(|r| r.error_for_status())
        .and_then(|r| r.json())
        .map_err(|_| FAILED)?;
    let version = pick_desktop_release(&releases).ok_or(FAILED)?;
    let _ = write_config(&path(), &format!("{}\n{version}", now()));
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
                    if version.as_deref() != self.update.dismissed.as_deref() {
                        self.update.hidden = false;
                    }
                    self.update.latest = version;
                }
            }
            Action::Hide => {
                self.update.hidden = true;
                if let Some(version) = self.update.latest.clone() {
                    if !self.preview {
                        let _ = write_config(&dismissed_path(), &version);
                    }
                    self.update.dismissed = Some(version);
                }
            }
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
                        self.update.dismissed = None;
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
                    write_config(&off_path(), "").is_ok()
                };
                if saved {
                    self.update.on = on;
                    self.update.hidden = false;
                    self.update.dismissed = if on { saved_dismissed() } else { None };
                    self.update.latest = if on { saved_latest() } else { None };
                    self.animate(Change::UpdateAuto);
                    return self.start_update_check();
                }
            }
        }
        Task::none()
    }
    pub(super) fn update_notice(&self, p: Colors) -> Option<El<'static>> {
        let version = self.update.latest.as_ref().filter(|v| {
            !self.update.hidden
                && self.update.dismissed.as_deref() != Some(v.as_str())
                && self.page == Page::Agenda
        })?;
        let message = format!("Lumus {version} đã có, bạn đang dùng {CURRENT}.");
        let url = release_page(version);
        let open_btn = p
            .text_action(
                label(
                    "Mở trang tải",
                    14,
                    if self.preview { p.muted } else { p.blue },
                ),
                Msg::Open(url.clone()),
            )
            .on_press_maybe((!self.preview).then(|| Msg::Open(url)));
        let open: El<'static> = if self.preview {
            p.tip(open_btn, "Không khả dụng ở chế độ xem trước")
        } else {
            open_btn.into()
        };
        Some(
            container(
                row![
                    icon("refresh", 16, p.blue),
                    label(message, 14, p.ink).width(Fill),
                    open,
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
        if crate::flatpak() {
            return column![
                label("Cập nhật", 16, p.ink).font(BOLD),
                p.settings_group(vec![
                    row![
                        icon("refresh", 16, p.muted),
                        label(
                            "Flatpak tự cập nhật Lumus qua kho ứng dụng của bạn",
                            14,
                            p.muted
                        )
                    ]
                    .spacing(8)
                    .padding([13, 14])
                    .width(Fill)
                    .into()
                ])
            ]
            .spacing(10)
            .into();
        }
        let short = self.short_settings();
        let row_pad = [if short { 7 } else { 13 }, 14];
        let k = self.switch_progress(Change::UpdateAuto, self.update.on);
        let auto = row![
            icon("clock", 16, p.muted),
            label("Tự kiểm tra bản mới", 14, p.ink),
            gap(),
            toggle(p, k)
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
                "Chưa kiểm tra được. Thử lại.".into(),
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
        let found_url = match &self.update.manual {
            Manual::Found(version) => Some(release_page(version)),
            _ => None,
        };
        let found = found_url.is_some();
        let action_color = if self.preview || (!found && on_press.is_none()) {
            p.muted
        } else if found {
            p.blue
        } else {
            p.ink
        };
        let now = row![
            icon(
                if found { "open" } else { "refresh" },
                16,
                if found && !self.preview {
                    p.blue
                } else {
                    p.muted
                }
            ),
            label(name, 14, action_color),
            gap(),
            label(state, 14, color)
        ]
        .spacing(8)
        .align_y(Center);
        let press = if self.preview {
            None
        } else if let Some(url) = found_url {
            Some(Msg::Open(url))
        } else {
            on_press.map(Msg::Update)
        };
        let check = p
            .settings_btn(now, Msg::Update(Action::Check))
            .on_press_maybe(press)
            .padding(row_pad)
            .width(Fill);
        let auto_btn = p
            .settings_btn(auto, Msg::Update(Action::Toggle))
            .on_press_maybe((!self.preview).then_some(Msg::Update(Action::Toggle)))
            .padding(row_pad)
            .width(Fill);
        let check_el: El<'static> = if self.preview && found {
            p.tip(check, "Không khả dụng ở chế độ xem trước")
        } else {
            check.into()
        };
        column![
            label("Cập nhật", 16, p.ink).font(BOLD),
            p.settings_group(vec![auto_btn.into(), check_el])
        ]
        .spacing(if short { 6 } else { 10 })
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
        assert!(!newer(&format!("{CURRENT}.0")));
        assert!(newer(&format!("{CURRENT}.1")));
        assert!(!newer("0.0.1"));
        assert!(!newer("latest"));
    }

    #[test]
    fn ignores_draft_prerelease_and_android_releases() {
        let releases = serde_json::json!([
            {
                "tag_name": "v9.9.9",
                "draft": true,
                "prerelease": false,
                "assets": [{"name": "Lumus-Setup.exe"}]
            },
            {
                "tag_name": "v9.8.0",
                "draft": false,
                "prerelease": true,
                "assets": [{"name": "Lumus-Setup.exe"}]
            },
            {
                "tag_name": "android-v0.2.0",
                "draft": false,
                "prerelease": false,
                "assets": [{"name": "lumus-android-0.2.0-arm64-v8a.apk"}]
            },
            {
                "tag_name": "v0.9.0",
                "draft": false,
                "prerelease": false,
                "assets": [{"name": "lumus-android-0.9.0-arm64-v8a.apk"}]
            },
            {
                "tag_name": "v0.8.0",
                "draft": false,
                "prerelease": false,
                "assets": [{"name": "Lumus-Linux-x86_64.tar.gz"}]
            }
        ]);
        assert_eq!(pick_desktop_release(&releases), Some("0.8.0"));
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

    #[test]
    fn persisted_dismiss_hides_same_version_and_shows_newer() {
        let (mut app, _) = App::new(true);
        app.update.on = true;
        app.update.latest = Some("99.0.0".into());
        assert!(app.update_notice(LIGHT).is_some());
        let _ = app.update_action(Action::Hide);
        assert_eq!(app.update.dismissed.as_deref(), Some("99.0.0"));
        assert!(app.update_notice(LIGHT).is_none());
        let _ = app.update_action(Action::Found(Ok(Some("99.0.0".into()))));
        assert!(app.update_notice(LIGHT).is_none());
        let _ = app.update_action(Action::Found(Ok(Some("99.1.0".into()))));
        assert_eq!(app.update.latest.as_deref(), Some("99.1.0"));
        assert!(app.update_notice(LIGHT).is_some());
    }

    #[test]
    fn release_page_targets_matching_tag_or_falls_back_to_latest() {
        assert_eq!(
            release_page("0.10.2"),
            "https://github.com/Shinkiisme/Lumus/releases/tag/v0.10.2"
        );
        assert_eq!(
            release_page("v0.10.2"),
            "https://github.com/Shinkiisme/Lumus/releases/tag/v0.10.2"
        );
        assert_eq!(release_page("latest"), PAGE);
    }
}
