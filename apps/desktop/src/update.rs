// Automatic checks only request release metadata. Downloads require a user action.
use super::*;
use crate::platform;
use iced::widget::column;
use serde_json::Value;
use sha2::{Digest, Sha256};
#[cfg(any(target_os = "linux", target_os = "windows"))]
use std::process::{Command, Stdio};
use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

const API: &str = "https://api.github.com/repos/Shinkiisme/Lumus/releases?per_page=20";
const CURRENT: &str = env!("CARGO_PKG_VERSION");
const DAY: u64 = 86_400;
const DESKTOP_ASSETS: [&str; 3] = [
    "Lumus-Setup.exe",
    "Lumus-macOS.dmg",
    "Lumus-Linux-x86_64.tar.gz",
];

fn web_download_page_for(os: &str, flatpak: bool) -> &'static str {
    match os {
        "macos" => "https://lumus-app.vercel.app/#os-macos",
        "linux" if flatpak => "https://lumus-app.vercel.app/#os-linux",
        "linux" => "https://lumus-app.vercel.app/#os-linux-cmd",
        "windows" => "https://lumus-app.vercel.app/#os-windows",
        _ => "https://lumus-app.vercel.app/",
    }
}

fn web_download_page() -> &'static str {
    web_download_page_for(std::env::consts::OS, crate::flatpak())
}

#[cfg(target_os = "linux")]
#[path = "flatpak_update.rs"]
mod flatpak_update;

#[cfg(target_os = "linux")]
fn linux_tarball_target() -> Option<PathBuf> {
    let target = PathBuf::from(std::env::var_os("HOME")?).join(".local/bin/lumus");
    let exe = std::env::current_exe().ok()?;
    (target.is_absolute()
        && (exe == target || exe.canonicalize().ok()? == target.canonicalize().ok()?))
    .then_some(target)
}

#[cfg(target_os = "macos")]
#[path = "macos_update.rs"]
mod macos;

fn can_self_update() -> bool {
    #[cfg(target_os = "macos")]
    {
        macos::target().is_some()
    }
    #[cfg(target_os = "windows")]
    {
        cfg!(target_arch = "x86_64")
    }
    #[cfg(target_os = "linux")]
    {
        crate::flatpak() || (cfg!(target_arch = "x86_64") && linux_tarball_target().is_some())
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    {
        false
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct ReleaseInfo {
    version: String,
    asset_name: Option<String>,
    asset_url: Option<String>,
    sha256sums_url: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
enum InstallState {
    #[cfg(target_os = "linux")]
    Reopen(String),
    Idle,
    Downloading {
        version: String,
        percent: Option<u8>,
    },
    Installing {
        version: String,
    },
    Error {
        version: String,
        message: String,
    },
}

#[derive(Clone, Debug)]
pub(super) enum InstallEvent {
    #[cfg(target_os = "linux")]
    Reopen(String),
    ReleaseChanged(Option<ReleaseInfo>),
    Progress(Option<u8>),
    Installing(String),
    Error(String),
    Restart,
}

#[derive(Clone, Debug)]
pub(super) enum Action {
    Found(Result<Option<ReleaseInfo>>),
    StartUpdate,
    CancelUpdate,
    Install(Arc<AtomicBool>, InstallEvent),
    Toggle,
    Check,
    Checked(Result<Option<ReleaseInfo>>),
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
    manual: Manual,
    // The version without its leading "v", when it is newer than this one.
    latest: Option<String>,
    latest_release: Option<ReleaseInfo>,
    install: InstallState,
    cancel: Option<Arc<AtomicBool>>,
    // Set while a submission is being sent: the installer, which restarts Lumus, waits.
    hold: Arc<AtomicBool>,
}
impl State {
    pub(super) fn updating(&self) -> bool {
        self.cancel.is_some()
    }

    // Compete with begin_install on the same flag. Once handoff has started,
    // keep the process alive until the installer can finish or report failure.
    pub(super) fn can_exit(&self) -> bool {
        self.cancel
            .as_ref()
            .is_none_or(|cancel| !cancel.swap(true, Ordering::AcqRel))
    }

    pub(super) fn hold_install(&self, hold: bool) {
        self.hold.store(hold, Ordering::SeqCst);
    }

    pub(super) fn installing(&self) -> bool {
        self.cancel
            .as_ref()
            .is_some_and(|cancel| cancel.load(Ordering::SeqCst))
    }

    #[cfg(test)]
    pub(super) fn fake_download(&mut self) {
        self.cancel = Some(Arc::default());
    }

    pub(super) fn new(preview: bool) -> Self {
        if !preview {
            let dir = update_dir();
            // Clear abandoned downloads only, never follow links here.
            if fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir()) {
                let _ = fs::remove_dir_all(dir);
            }
        }
        let on = !preview && !off_path().exists();
        Self {
            on,
            manual: Manual::Idle,
            latest_release: None,
            install: InstallState::Idle,
            cancel: None,
            hold: Arc::default(),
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
fn write_config(file: &std::path::Path, text: &str) -> std::io::Result<()> {
    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent)?;
    }
    reminders::save(file, text.as_bytes()).map_err(std::io::Error::other)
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
        .strip_prefix('v')
        .unwrap_or(version)
        .split('.')
        .map(|part| {
            if !part.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            part.parse().ok()
        })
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

fn is_allowed_download_url(url: &str, initial_github_asset: bool) -> bool {
    let Ok(parsed) = reqwest::Url::parse(url) else {
        return false;
    };
    if parsed.scheme() != "https"
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.port().is_some()
        || url.split_once("://").is_none_or(|(_, rest)| {
            rest.split(['/', '?', '#'])
                .next()
                .unwrap_or_default()
                .contains('@')
        })
    {
        return false;
    }
    if initial_github_asset {
        parsed.host_str() == Some("github.com")
            && parsed
                .path()
                .starts_with("/Shinkiisme/Lumus/releases/download/")
    } else {
        matches!(
            parsed.host_str(),
            Some(
                "github.com"
                    | "objects.githubusercontent.com"
                    | "release-assets.githubusercontent.com"
            )
        )
    }
}

fn parse_sha256sums(text: &str, filename: &str) -> Option<String> {
    let mut found = None;
    for line in text.lines() {
        let Some((hash, rest)) = line.split_once(' ') else {
            continue;
        };
        if rest.strip_prefix([' ', '*']) == Some(filename) {
            if found.is_some() || hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
                return None;
            }
            found = Some(hash.to_ascii_lowercase());
        }
    }
    found
}

fn pick_desktop_release(releases: &Value) -> Option<ReleaseInfo> {
    pick_release_for(releases, std::env::consts::OS)
}

fn pick_release_for(releases: &Value, os: &str) -> Option<ReleaseInfo> {
    releases.as_array()?.iter().find_map(|release| {
        if release["draft"] == true || release["prerelease"] == true {
            return None;
        }
        let tag = release["tag_name"].as_str()?;
        parse(tag)?;
        let version = tag.strip_prefix('v').unwrap_or(tag);
        let assets = release["assets"].as_array()?;
        if !assets.iter().any(|a| {
            a["name"]
                .as_str()
                .is_some_and(|name| DESKTOP_ASSETS.contains(&name))
        }) {
            return None;
        }
        let url = |name: &str| {
            assets.iter().find(|a| a["name"] == name)?["browser_download_url"]
                .as_str()
                .filter(|url| is_allowed_download_url(url, true))
                .map(str::to_owned)
        };
        let name = match os {
            "macos" => Some("Lumus-macOS.dmg"),
            "windows" => Some("Lumus-Setup.exe"),
            "linux" => Some("Lumus-Linux-x86_64.tar.gz"),
            _ => None,
        }
        .filter(|name| assets.iter().any(|a| a["name"] == *name));
        Some(ReleaseInfo {
            version: version.to_owned(),
            asset_name: name.map(str::to_owned),
            asset_url: name.and_then(url),
            sha256sums_url: url("SHA256SUMS"),
        })
    })
}
fn check() -> Result<Option<ReleaseInfo>> {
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

    let release = pick_desktop_release(&releases).ok_or(FAILED)?;
    let _ = write_config(&path(), &format!("{}\n{}", now(), release.version));
    Ok(newer(&release.version).then_some(release))
}

fn update_dir() -> PathBuf {
    platform::data_dir().join("updates")
}

const NETWORK_ERROR: &str = "Chưa tải được bản cập nhật. Kiểm tra mạng rồi thử lại.";
const VERIFY_ERROR: &str = "Không xác minh được mã SHA-256. Lumus chưa cài bản cập nhật.";
const STORAGE_ERROR: &str = "Không lưu được bản cập nhật. Kiểm tra quyền ghi và dung lượng trống.";
const CANCELLED: &str = "Đã huỷ tải bản cập nhật.";
const ASSET_LIMIT: u64 = 200 * 1024 * 1024;

fn download(client: &reqwest::blocking::Client, url: &str) -> Result<reqwest::blocking::Response> {
    if !is_allowed_download_url(url, true) {
        return Err(VERIFY_ERROR);
    }
    let response = client.get(url).send().map_err(|_| NETWORK_ERROR)?;
    if !response.status().is_success() {
        return Err(NETWORK_ERROR);
    }
    Ok(response)
}

struct Download {
    cancel: Arc<AtomicBool>,
    hold: Arc<AtomicBool>,
    send: iced::futures::channel::mpsc::UnboundedSender<InstallEvent>,
}

impl Download {
    fn active(&self) -> Result<()> {
        if self.cancel.load(Ordering::Acquire) || self.send.is_closed() {
            return Err(CANCELLED);
        }
        Ok(())
    }

    // Cancellation and installer handoff compete for the same flag. Once one wins
    // the other can no longer change the outcome, even with queued UI messages.
    fn begin_install(&self, version: &str) -> Result<()> {
        loop {
            while self.hold.load(Ordering::SeqCst) {
                self.active()?;
                std::thread::sleep(Duration::from_millis(100));
            }
            if self.cancel.swap(true, Ordering::SeqCst) {
                return Err(CANCELLED);
            }
            // A submission may have started since the check above: step back and wait for it.
            if !self.hold.load(Ordering::SeqCst) {
                break;
            }
            self.cancel.store(false, Ordering::SeqCst);
        }
        self.send
            .unbounded_send(InstallEvent::Installing(version.to_owned()))
            .map_err(|_| CANCELLED)
    }

    fn stream(
        &self,
        mut input: impl Read,
        length: Option<u64>,
        mut output: impl Write,
        expected: &str,
    ) -> Result<()> {
        const TOO_BIG: &str = "Tệp cập nhật vượt quá 200 MB.";
        if length.is_some_and(|len| len > ASSET_LIMIT) {
            return Err(TOO_BIG);
        }
        let mut hash = Sha256::new();
        let mut buf = [0u8; 64 * 1024];
        let mut total = 0_u64;
        let mut last = None;
        loop {
            self.active()?;
            let percent = length
                .and_then(|len| (total * 100).checked_div(len))
                .map(|p| p.min(100) as u8);
            if last != Some(percent) {
                self.send
                    .unbounded_send(InstallEvent::Progress(percent))
                    .map_err(|_| CANCELLED)?;
                last = Some(percent);
            }
            let n = input.read(&mut buf).map_err(|_| NETWORK_ERROR)?;
            if n == 0 {
                break;
            }
            total += n as u64;
            if total > ASSET_LIMIT {
                return Err(TOO_BIG);
            }
            output.write_all(&buf[..n]).map_err(|_| STORAGE_ERROR)?;
            hash.update(&buf[..n]);
        }
        if total == 0
            || length.is_some_and(|len| len != total)
            || format!("{:x}", hash.finalize()) != expected
        {
            return Err(VERIFY_ERROR);
        }
        output.flush().map_err(|_| STORAGE_ERROR)
    }

    fn run(&self, version: &str, cached: Option<ReleaseInfo>) -> Result<InstallEvent> {
        #[cfg(target_os = "linux")]
        if crate::flatpak() {
            return flatpak_update::update(self, version);
        }
        const MISSING: &str = "Không tìm thấy tệp cập nhật phù hợp cho phiên bản này.";
        let release = match cached
            .filter(|r| r.version == version && r.asset_url.is_some() && r.sha256sums_url.is_some())
        {
            Some(release) => release,
            // Show a replacement release before downloading a different version.
            None => match check()? {
                Some(current) if current.version == version => current,
                other => return Ok(InstallEvent::ReleaseChanged(other)),
            },
        };
        let name = release.asset_name.ok_or(MISSING)?;
        let asset = release.asset_url.ok_or(MISSING)?;
        let sums = release.sha256sums_url.ok_or(VERIFY_ERROR)?;
        self.active()?;
        let client = reqwest::blocking::Client::builder()
            .https_only(true)
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(600))
            .redirect(reqwest::redirect::Policy::custom(|attempt| {
                if attempt.previous().len() <= 5
                    && is_allowed_download_url(attempt.url().as_str(), false)
                {
                    attempt.follow()
                } else {
                    attempt.error("unexpected redirect")
                }
            }))
            .build()
            .map_err(|_| NETWORK_ERROR)?;
        const SUMS_LIMIT: u64 = 64 * 1024;
        let mut text = String::new();
        download(&client, &sums)?
            .take(SUMS_LIMIT + 1)
            .read_to_string(&mut text)
            .map_err(|_| VERIFY_ERROR)?;
        if text.len() > SUMS_LIMIT as usize {
            return Err(VERIFY_ERROR);
        }
        let expected = parse_sha256sums(&text, &name).ok_or(VERIFY_ERROR)?;
        self.active()?;
        let response = download(&client, &asset)?;
        let length = response.content_length();
        self.active()?;
        let dir = update_dir();
        #[cfg(target_os = "linux")]
        platform::ensure_dir(&dir)?;
        #[cfg(not(target_os = "linux"))]
        fs::create_dir_all(&dir).map_err(|_| STORAGE_ERROR)?;
        if !fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir()) {
            return Err(STORAGE_ERROR);
        }
        // A retry can start while the cancelled request is finishing a blocking read.
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let file = dir.join(format!(
            "{}.{}.part",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        #[cfg(target_os = "macos")]
        let file = file.with_extension("dmg");
        let output = fs::File::create_new(&file).map_err(|_| STORAGE_ERROR)?;
        let result = self
            .stream(response, length, output, &expected)
            .and_then(|()| self.active())
            .and_then(|()| self.install(&file, version));
        let _ = fs::remove_file(file);
        result.map(|()| InstallEvent::Restart)
    }

    #[cfg(target_os = "macos")]
    fn install(&self, file: &Path, version: &str) -> Result<()> {
        let target = macos::target().ok_or(macos::FAILED)?;
        self.begin_install(version)?;
        macos::install(file, version, &target)
    }

    #[cfg(target_os = "windows")]
    fn install(&self, file: &Path, version: &str) -> Result<()> {
        use std::os::windows::process::CommandExt;
        use windows_sys::Win32::System::Threading::{CREATE_BREAKAWAY_FROM_JOB, DETACHED_PROCESS};
        self.begin_install(version)?;
        let installer = update_dir().join(format!("Lumus-Setup-{version}.exe"));
        let _ = fs::remove_file(&installer);
        fs::rename(file, &installer).map_err(|_| STORAGE_ERROR)?;
        // Keep AppMutex until exit. Setup waits for the UI to finish shutting down.
        let spawn = |flags| {
            Command::new(&installer)
                .args(["/SILENT", "/CLOSEAPPLICATIONS", "/NORESTART", "/RELAUNCH=1"])
                .creation_flags(flags)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
        };
        // A job without breakaway rights refuses the flag; the uninstaller retries the same way.
        if spawn(DETACHED_PROCESS | CREATE_BREAKAWAY_FROM_JOB)
            .or_else(|_| spawn(DETACHED_PROCESS))
            .is_err()
        {
            let _ = fs::remove_file(installer);
            return Err("Không mở được trình cài đặt Lumus.");
        }
        Ok(())
    }

    #[cfg(target_os = "linux")]
    fn install(&self, file: &Path, version: &str) -> Result<()> {
        use std::os::unix::process::CommandExt;
        const INVALID: &str = "Gói cập nhật Linux không hợp lệ hoặc không giải nén được.";
        const FAILED: &str =
            "Cài đặt Lumus không thành công. Kiểm tra quyền ghi và dung lượng trống.";
        let bin = linux_tarball_target().ok_or(FAILED)?;
        let dir = file.with_extension("unpack");
        fs::create_dir(&dir).map_err(|_| STORAGE_ERROR)?;
        let result = (|| {
            extract_tar_gz(
                fs::File::open(file).map_err(|_| INVALID)?,
                &dir,
                &self.cancel,
            )
            .map_err(|_| INVALID)?;
            let root = dir.join("Lumus-Linux-x86_64");
            let script = root.join("install.sh");
            if !script.is_file() || !root.join("lumus").is_file() {
                return Err(INVALID);
            }
            self.begin_install(version)?;
            if !Command::new("sh")
                .arg(script)
                .stdin(Stdio::null())
                .env_remove("DISPLAY")
                .env_remove("WAYLAND_DISPLAY")
                .status()
                .is_ok_and(|s| s.success())
            {
                return Err(FAILED);
            }
            Ok(())
        })();
        let _ = fs::remove_dir_all(dir);
        result?;
        let _ = fs::remove_file(file);
        let mut cmd = Command::new("/bin/sh");
        // Only the relaunch helper inherits the desktop session.
        unsafe {
            cmd.pre_exec(|| {
                if libc::setsid() == -1 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        cmd.args(["-c", r#"pid="$1"; bin="$2"; i=0; while kill -0 "$pid" 2>/dev/null && [ "$i" -lt 100 ]; do sleep 0.1; i=$((i+1)); done; exec "$bin" </dev/null >/dev/null 2>&1"#, "sh"])
            .arg(std::process::id().to_string()).arg(bin)
            .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
            .spawn().map_err(|_| "Đã cài bản mới. Hãy đóng rồi mở lại Lumus.")?;
        Ok(())
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    fn install(&self, _: &Path, version: &str) -> Result<()> {
        self.begin_install(version)?;
        Err("Vui lòng tải bản mới từ trang tải Lumus.")
    }
}

fn start_download(
    version: String,
    cached: Option<ReleaseInfo>,
    cancel: Arc<AtomicBool>,
    hold: Arc<AtomicBool>,
) -> Task<Msg> {
    let (send, recv) = iced::futures::channel::mpsc::unbounded();
    let job = Download {
        cancel: cancel.clone(),
        hold,
        send,
    };
    std::thread::spawn(move || {
        let event = job
            .run(&version, cached)
            .unwrap_or_else(|message| InstallEvent::Error(message.to_owned()));
        let _ = job.send.unbounded_send(event);
    });
    Task::run(recv, move |event| {
        Msg::Update(Action::Install(cancel.clone(), event))
    })
}

#[cfg(target_os = "linux")]
fn extract_tar_gz(reader: impl Read, root: &Path, cancel: &AtomicBool) -> std::io::Result<()> {
    use std::{
        io::{self, ErrorKind::InvalidData},
        os::unix::fs::PermissionsExt,
        path::Component,
    };

    fn field(bytes: &[u8]) -> io::Result<&str> {
        let end = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
        if bytes[end..].iter().any(|b| *b != 0) {
            return Err(InvalidData.into());
        }
        std::str::from_utf8(&bytes[..end]).map_err(|_| InvalidData.into())
    }

    fn octal(bytes: &[u8]) -> io::Result<u64> {
        u64::from_str_radix(field(bytes)?.trim(), 8).map_err(|_| InvalidData.into())
    }

    fn relative(name: &str) -> io::Result<&Path> {
        let path = Path::new(name);
        if name.is_empty()
            || path
                .components()
                .any(|c| !matches!(c, Component::Normal(_) | Component::CurDir))
        {
            return Err(InvalidData.into());
        }
        Ok(path)
    }

    fn copy_exact(input: &mut impl Read, size: u64, mut output: impl Write) -> io::Result<()> {
        if io::copy(&mut input.take(size), &mut output)? != size {
            return Err(InvalidData.into());
        }
        Ok(())
    }

    // The caller creates a new, private directory. Only directories and new
    // regular files can be created in it, so no path can traverse a link.
    if !fs::symlink_metadata(root)?.is_dir() || fs::read_dir(root)?.next().is_some() {
        return Err(InvalidData.into());
    }
    let mut tar = flate2::read::GzDecoder::new(reader);
    let mut remaining = 250 * 1024 * 1024_u64;
    let mut long_name = None;
    let mut header = [0_u8; 512];
    // Bound header and directory overhead separately from file data.
    for _ in 0..16384 {
        if cancel.load(Ordering::Acquire) {
            return Err(io::ErrorKind::Interrupted.into());
        }
        tar.read_exact(&mut header)?;
        if header == [0; 512] {
            // Consume the zero padding and check the gzip trailer.
            let mut padding = Vec::new();
            tar.take(1024 * 1024 + 1).read_to_end(&mut padding)?;
            if long_name.is_some() || padding.len() > 1024 * 1024 || padding.iter().any(|b| *b != 0)
            {
                return Err(InvalidData.into());
            }
            return Ok(());
        }
        let checksum = octal(header[148..156].trim_ascii_end())?;
        header[148..156].fill(b' ');
        if header.iter().map(|&b| u64::from(b)).sum::<u64>() != checksum {
            return Err(InvalidData.into());
        }
        let size = octal(&header[124..136])?;
        remaining = remaining.checked_sub(size).ok_or(InvalidData)?;
        let mut name = relative(field(&header[..100])?)?.to_owned();
        if &header[257..263] == b"ustar\0" {
            let prefix = field(&header[345..500])?;
            if !prefix.is_empty() {
                name = relative(prefix)?.join(name);
            }
        }
        match header[156] {
            b'x' | b'g' => copy_exact(&mut tar, size, io::sink())?,
            b'L' if size <= 4096 && long_name.is_none() => {
                let mut bytes = vec![0; size as usize];
                tar.read_exact(&mut bytes)?;
                long_name = Some(relative(field(&bytes)?)?.to_owned());
            }
            kind @ (0 | b'0' | b'5') => {
                let path = root.join(long_name.take().unwrap_or(name));
                if kind == b'5' {
                    if size != 0 {
                        return Err(InvalidData.into());
                    }
                    fs::create_dir_all(path)?;
                } else {
                    fs::create_dir_all(path.parent().ok_or(InvalidData)?)?;
                    let file = fs::File::create_new(path)?;
                    copy_exact(&mut tar, size, &file)?;
                    let mode = if octal(&header[100..108])? & 0o111 != 0 {
                        0o755
                    } else {
                        0o644
                    };
                    file.set_permissions(fs::Permissions::from_mode(mode))?;
                }
            }
            _ => return Err(InvalidData.into()),
        }
        copy_exact(&mut tar, (512 - size % 512) % 512, io::sink())?;
    }
    Err(InvalidData.into())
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
                    && let Ok(release) = found
                {
                    let version = release.as_ref().map(|r| r.version.clone());
                    self.update.latest_release = release;
                    self.update.latest = version;
                }
            }
            Action::Check if self.preview || self.update.manual == Manual::Checking => {}
            Action::Check => {
                self.update.manual = Manual::Checking;
                return worker(check, |found| Msg::Update(Action::Checked(found)));
            }
            Action::Checked(found) => match found {
                Ok(Some(release)) => {
                    let version = release.version.clone();
                    self.update.latest_release = Some(release);
                    // Automatic checks may be off, but the user asked, so say so here.
                    if self.update.on {
                        self.update.latest = Some(version.clone());
                    }
                    self.update.manual = Manual::Found(version)
                }
                Ok(None) => {
                    self.update.latest = None;
                    self.update.latest_release = None;
                    self.update.manual = Manual::Latest;
                }
                Err(_) => self.update.manual = Manual::Failed,
            },
            Action::StartUpdate => {
                if self.preview || !can_self_update() || self.update.cancel.is_some() {
                    return Task::none();
                }
                let Some(version) = self
                    .update
                    .version()
                    .filter(|v| newer(v))
                    .map(str::to_owned)
                else {
                    return Task::none();
                };
                let cancel = Arc::new(AtomicBool::new(false));
                self.update.cancel = Some(cancel.clone());
                self.update.install = InstallState::Downloading {
                    version: version.clone(),
                    percent: None,
                };
                return start_download(
                    version,
                    self.update.latest_release.clone(),
                    cancel,
                    self.update.hold.clone(),
                );
            }
            Action::CancelUpdate => {
                if matches!(self.update.install, InstallState::Downloading { .. })
                    && let Some(cancel) = &self.update.cancel
                    && !cancel.swap(true, Ordering::AcqRel)
                {
                    self.update.cancel = None;
                    self.update.install = InstallState::Idle;
                }
            }
            Action::Install(id, event) => {
                if !self
                    .update
                    .cancel
                    .as_ref()
                    .is_some_and(|flag| Arc::ptr_eq(flag, &id))
                {
                    return Task::none();
                }
                match event {
                    InstallEvent::ReleaseChanged(release) => {
                        self.update.cancel = None;
                        self.update.install = InstallState::Idle;
                        return self.update_action(Action::Checked(Ok(release)));
                    }
                    InstallEvent::Progress(value) => {
                        if let InstallState::Downloading { percent, .. } = &mut self.update.install
                        {
                            *percent = value;
                        }
                    }
                    InstallEvent::Installing(version) => {
                        self.update.install = InstallState::Installing { version }
                    }
                    InstallEvent::Error(message) => {
                        let version = self.update.version().unwrap_or_default().to_owned();
                        self.update.cancel = None;
                        self.update.latest_release = None;
                        self.update.install = InstallState::Error { version, message };
                    }
                    #[cfg(target_os = "linux")]
                    InstallEvent::Reopen(version) => {
                        self.update.cancel = None;
                        self.update.install = InstallState::Reopen(version);
                    }
                    InstallEvent::Restart => return quit(),
                }
            }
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
                    self.update.latest = if on { saved_latest() } else { None };
                    self.animate(Change::UpdateAuto);
                    return self.start_update_check();
                }
            }
        }
        Task::none()
    }

    fn update_button(&self, p: Colors, title: &'static str, msg: Msg, color: Color) -> El<'static> {
        let btn = p
            .text_action(
                label(title, 14, if self.preview { p.muted } else { color }),
                msg.clone(),
            )
            .on_press_maybe((!self.preview).then_some(msg));
        if self.preview {
            p.tip(btn, UNAVAILABLE)
        } else {
            btn.into()
        }
    }

    fn update_row(&self, p: Colors, version: &str) -> El<'static> {
        let button = |title, action| self.update_button(p, title, Msg::Update(action), p.blue);
        let web = || {
            self.update_button(
                p,
                "Mở trang tải",
                Msg::Open(web_download_page().into()),
                p.blue,
            )
        };
        let line = |message, color| {
            row![
                icon("refresh", 16, p.blue),
                label(message, 14, color).width(Fill),
            ]
            .spacing(8)
            .align_y(Center)
        };
        match &self.update.install {
            #[cfg(target_os = "linux")]
            InstallState::Reopen(_) => line(
                "Đã cập nhật Flatpak. Đóng rồi mở lại Lumus để dùng bản mới.".into(),
                p.ink,
            )
            .push(self.update_button(p, "Đóng Lumus", Msg::Exit, p.blue))
            .into(),
            InstallState::Idle => {
                let action: El<'static> = if can_self_update() {
                    submission_ui::primary(p, "Cập nhật", Msg::Update(Action::StartUpdate))
                        .padding([3, 10])
                        .into()
                } else {
                    web()
                };
                line(format!("Có bản mới {version}"), p.blue)
                    .push(action)
                    .into()
            }
            InstallState::Downloading { percent, .. } => {
                let suffix = percent.map(|n| format!(" {n}%")).unwrap_or_default();
                let progress = percent.map(|n| {
                    use iced::Length::FillPortion;
                    let value = u16::from(n.min(100));
                    row![
                        (value > 0).then(|| container(space())
                            .height(3)
                            .width(FillPortion(value))
                            .style(move |_| panel(p.blue, 2))),
                        (value < 100).then(|| container(space())
                            .height(3)
                            .width(FillPortion(100 - value))
                            .style(move |_| panel(p.line, 2)))
                    ]
                });
                column![
                    line(format!("Đang tải Lumus {version}…{suffix}"), p.ink)
                        .push(button("Huỷ", Action::CancelUpdate)),
                    progress
                ]
                .into()
            }
            InstallState::Installing { .. } => {
                line(format!("Đang cài đặt Lumus {version}…"), p.ink).into()
            }
            InstallState::Error { message, .. } => line(message.clone(), p.danger)
                .push(button("Thử lại", Action::StartUpdate))
                .push(web())
                .into(),
        }
    }

    pub(super) fn update_setting(&self, p: Colors) -> El<'static> {
        let short = self.short_settings();
        let row_pad = [self.settings_pad(), 14];
        let k = self.switch_progress(Change::UpdateAuto, self.update.on);
        let auto = row![
            icon("clock", 16, p.muted),
            label("Tự kiểm tra bản mới", 14, p.ink),
            gap(),
            toggle(p, k)
        ]
        .spacing(8)
        .align_y(Center);

        let auto_btn = p
            .settings_btn(auto, Msg::Update(Action::Toggle))
            .on_press_maybe((!self.preview).then_some(Msg::Update(Action::Toggle)))
            .padding(row_pad)
            .width(Fill);
        let auto_el = if self.preview {
            p.tip(auto_btn, UNAVAILABLE)
        } else {
            auto_btn.into()
        };
        let check_el = if let Some(version) = self.update.version() {
            container(self.update_row(p, version))
                .padding(row_pad)
                .width(Fill)
                .into()
        } else {
            let (state, color) = match &self.update.manual {
                Manual::Checking => ("Đang kiểm tra…".into(), p.muted),
                Manual::Latest => (format!("Bạn đang dùng bản mới nhất ({CURRENT})"), p.muted),
                Manual::Failed => ("Chưa kiểm tra được.".into(), p.danger),
                _ => (String::new(), p.muted),
            };
            let enabled = !self.preview && self.update.manual != Manual::Checking;
            let failed = self.update.manual == Manual::Failed;
            let check = p
                .settings_btn(
                    row![
                        icon("refresh", 16, p.muted),
                        label(
                            if failed {
                                "Thử lại"
                            } else {
                                "Kiểm tra ngay"
                            },
                            14,
                            if enabled { p.ink } else { p.muted }
                        ),
                        gap(),
                        label(state, 14, color)
                    ]
                    .spacing(8)
                    .align_y(Center),
                    Msg::Update(Action::Check),
                )
                .on_press_maybe(enabled.then_some(Msg::Update(Action::Check)))
                .padding(row_pad)
                .width(Fill);
            if self.preview {
                p.tip(check, UNAVAILABLE)
            } else if failed {
                row![
                    check,
                    self.update_button(
                        p,
                        "Mở trang tải",
                        Msg::Open(web_download_page().into()),
                        p.blue
                    )
                ]
                .align_y(Center)
                .into()
            } else {
                check.into()
            }
        };
        column![
            container(label("Cập nhật", 16, p.ink).font(BOLD)).padding([0, 14]),
            p.settings_group(vec![auto_el, check_el])
        ]
        .spacing(if short { 6 } else { 10 })
        .into()
    }
}

const UNAVAILABLE: &str = "Không khả dụng ở chế độ xem trước";

impl State {
    pub(super) fn version(&self) -> Option<&str> {
        match &self.install {
            InstallState::Downloading { version, .. }
            | InstallState::Installing { version }
            | InstallState::Error { version, .. } => Some(version),
            #[cfg(target_os = "linux")]
            InstallState::Reopen(version) => Some(version),
            InstallState::Idle => match &self.manual {
                Manual::Found(version) => Some(version),
                _ => self.latest.as_deref(),
            },
        }
    }
}

fn saved_latest() -> Option<String> {
    saved().1.filter(|v| newer(v))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(version: &str) -> ReleaseInfo {
        ReleaseInfo {
            version: version.to_owned(),
            ..ReleaseInfo::default()
        }
    }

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
            {"tag_name":"v11.0.0", "assets":[]},
            {"tag_name":"v10.0.0"},
            {"tag_name":"bad", "assets":[{"name":"Lumus-Setup.exe"}]},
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
        assert_eq!(
            pick_desktop_release(&releases),
            Some(ReleaseInfo {
                asset_name: cfg!(target_os = "linux")
                    .then(|| "Lumus-Linux-x86_64.tar.gz".to_owned()),
                ..release("0.8.0")
            })
        );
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
        let _ = app.update_action(Action::Checked(Ok(Some(release("9.9.9")))));
        assert_eq!(app.update.manual, Manual::Found("9.9.9".into()));
        assert!(app.update.latest.is_none());
        app.update.on = true;
        let _ = app.update_action(Action::Checked(Ok(Some(release("9.9.9")))));
        assert_eq!(app.update.latest.as_deref(), Some("9.9.9"));
    }

    #[test]
    fn settings_badge_tracks_manual_checks_even_with_auto_off() {
        let (mut app, _) = App::new(true);
        assert!(!app.update.on);
        let _ = app.update_action(Action::Checked(Ok(Some(release("99.0.0")))));
        assert_eq!(app.update.version(), Some("99.0.0"));
        let _ = app.update_action(Action::Checked(Ok(None)));
        assert_eq!(app.update.version(), None);
    }

    #[test]
    fn web_download_pages_match_platform() {
        for (os, flatpak, anchor) in [
            ("macos", false, "macos"),
            ("linux", true, "linux"),
            ("linux", false, "linux-cmd"),
            ("windows", false, "windows"),
        ] {
            assert_eq!(
                web_download_page_for(os, flatpak),
                format!("https://lumus-app.vercel.app/#os-{anchor}")
            );
        }
    }

    #[test]
    fn checksum_must_match_the_exact_filename_once() {
        let digest = "AB12".repeat(16);
        let name = "Lumus-Setup.exe";
        for marker in ["  ", " *"] {
            assert_eq!(
                parse_sha256sums(&format!("other\n{digest}{marker}{name}\r\n"), name),
                Some(digest.to_lowercase())
            );
        }
        for bad in [
            format!("{digest}  {name}.old"),
            format!("{digest} {name}"),
            format!("{digest}  {name}\n{digest} *{name}"),
            format!("{}  {name}", "x".repeat(64)),
            format!("{}  {name}", &digest[1..]),
            format!("{digest}0  {name}"),
        ] {
            assert_eq!(parse_sha256sums(&bad, name), None);
        }
    }

    #[test]
    fn restricts_release_and_redirect_urls() {
        let path = "Shinkiisme/Lumus/releases/download/v1/Lumus-Setup.exe";
        assert!(is_allowed_download_url(
            &format!("https://github.com/{path}"),
            true
        ));
        for host in [
            "objects.githubusercontent.com",
            "release-assets.githubusercontent.com",
        ] {
            let url = format!("https://{host}/asset");
            assert!(is_allowed_download_url(&url, false));
            assert!(!is_allowed_download_url(&url, true));
        }
        for origin in [
            "http://github.com",
            "https://evil.example",
            "https://github.com.evil.example",
            "https://user@github.com",
            "https://@github.com",
            "https://github.com@evil.example",
            "https://github.com:444",
        ] {
            let url = format!("{origin}/{path}");
            assert!(!is_allowed_download_url(&url, false));
            assert!(!is_allowed_download_url(&url, true));
        }
        assert!(!is_allowed_download_url(
            "https://github.com/other/Lumus/releases/download/v1/file",
            true
        ));
    }

    #[test]
    fn caches_only_validated_release_urls() {
        let base = "https://github.com/Shinkiisme/Lumus/releases/download/v1";
        let sums = format!("{base}/SHA256SUMS");
        let mut assets = serde_json::json!([{"name": "SHA256SUMS", "browser_download_url": sums}]);
        for name in DESKTOP_ASSETS {
            assets.as_array_mut().unwrap().push(
                serde_json::json!({"name":name,"browser_download_url":format!("{base}/{name}")}),
            );
        }
        let mut releases = serde_json::json!([{"tag_name":"v1","assets":assets}]);
        let found = pick_desktop_release(&releases).unwrap();
        assert_eq!(found.sha256sums_url, Some(sums));
        assert_eq!(
            found.asset_url,
            found.asset_name.map(|name| format!("{base}/{name}"))
        );
        for asset in releases[0]["assets"].as_array_mut().unwrap() {
            asset["browser_download_url"] = "https://evil.example/download".into();
        }
        let found = pick_desktop_release(&releases).unwrap();
        assert!(found.sha256sums_url.is_none() && found.asset_url.is_none());
    }

    #[test]
    fn macos_selects_only_the_disk_image_and_matching_checksum() {
        let base = "https://github.com/Shinkiisme/Lumus/releases/download/v2";
        let assets = ["Lumus-Setup.exe", "SHA256SUMS", "Lumus-macOS.dmg"].map(|name|
            serde_json::json!({"name": name, "browser_download_url":format!("{base}/{name}")}));
        let mut releases = serde_json::json!([{"tag_name":"v2","assets":assets}]);
        let release = pick_release_for(&releases, "macos").unwrap();
        assert_eq!(release.asset_name.as_deref(), Some("Lumus-macOS.dmg"));
        assert_eq!(release.asset_url, Some(format!("{base}/Lumus-macOS.dmg")));
        assert_eq!(release.sha256sums_url, Some(format!("{base}/SHA256SUMS")));
        releases[0]["assets"].as_array_mut().unwrap().pop();
        assert!(
            pick_release_for(&releases, "macos")
                .unwrap()
                .asset_url
                .is_none()
        );
    }

    #[test]
    fn an_update_waits_for_a_submission_before_installing() {
        let state = State::new(true);
        state.hold_install(true);
        let (send, _recv) = iced::futures::channel::mpsc::unbounded();
        let job = Download {
            cancel: Arc::default(),
            hold: state.hold.clone(),
            send,
        };
        let install = std::thread::spawn(move || job.begin_install("2"));
        std::thread::sleep(Duration::from_millis(250));
        assert!(!install.is_finished());
        state.hold_install(false);
        assert_eq!(install.join().unwrap(), Ok(()));
    }

    #[test]
    fn closing_the_window_cancels_a_download_but_waits_for_installation() {
        for installing in [false, true] {
            let mut state = State::new(true);
            let cancel = Arc::new(AtomicBool::new(false));
            state.cancel = Some(cancel.clone());
            let (send, _recv) = iced::futures::channel::mpsc::unbounded();
            let job = Download {
                cancel,
                hold: Arc::default(),
                send,
            };
            assert!(state.updating());
            if installing {
                job.begin_install("2").unwrap();
                assert!(!state.can_exit());
            } else {
                assert!(state.can_exit());
                assert_eq!(job.begin_install("2"), Err(CANCELLED));
            }
        }
    }

    #[test]
    fn download_verifies_bytes_and_reports_progress() {
        let (send, mut recv) = iced::futures::channel::mpsc::unbounded();
        let job = Download {
            cancel: Arc::new(AtomicBool::new(false)),
            hold: Arc::default(),
            send,
        };
        let bytes = b"Lumus";
        let digest = format!("{:x}", Sha256::digest(bytes));
        let mut saved = Vec::new();
        job.stream(&bytes[..], Some(5), &mut saved, &digest)
            .unwrap();
        assert_eq!(saved, bytes);
        assert!(matches!(
            recv.try_recv(),
            Ok(InstallEvent::Progress(Some(0)))
        ));
        assert!(matches!(
            recv.try_recv(),
            Ok(InstallEvent::Progress(Some(100)))
        ));
        assert_eq!(
            job.stream(&bytes[..], None, Vec::new(), "bad"),
            Err(VERIFY_ERROR)
        );
        assert!(matches!(recv.try_recv(), Ok(InstallEvent::Progress(None))));
        assert!(
            job.stream(&bytes[..], Some(ASSET_LIMIT + 1), Vec::new(), &digest)
                .is_err()
        );
        job.cancel.store(true, Ordering::Release);
        assert_eq!(
            job.stream(&bytes[..], None, Vec::new(), &digest),
            Err(CANCELLED)
        );
        assert_eq!(job.begin_install("1"), Err(CANCELLED));
    }

    #[test]
    fn preview_never_downloads_and_cancel_ignores_late_events() {
        let (mut app, _) = App::new(true);
        app.update.latest = Some("99.0".into());
        let _ = app.update_action(Action::StartUpdate);
        assert_eq!(app.update.install, InstallState::Idle);
        assert!(app.update.cancel.is_none());
        let old = Arc::new(AtomicBool::new(false));
        app.update.cancel = Some(old.clone());
        app.update.install = InstallState::Downloading {
            version: "99.0".into(),
            percent: None,
        };
        let _ = app.update_action(Action::CancelUpdate);
        assert!(old.load(Ordering::Acquire));
        assert_eq!(app.update.install, InstallState::Idle);
        assert!(app.update.cancel.is_none());
        let retry = Arc::new(AtomicBool::new(false));
        app.update.cancel = Some(retry.clone());
        app.update.install = InstallState::Downloading {
            version: "99.0".into(),
            percent: None,
        };
        let _ = app.update_action(Action::Install(old, InstallEvent::Error(CANCELLED.into())));
        assert!(matches!(
            app.update.install,
            InstallState::Downloading { .. }
        ));
        let _ = app.update_action(Action::Install(
            retry,
            InstallEvent::Error(VERIFY_ERROR.into()),
        ));
        assert_eq!(
            app.update.install,
            InstallState::Error {
                version: "99.0".into(),
                message: VERIFY_ERROR.into()
            }
        );
        assert!(app.update.cancel.is_none());
        assert_eq!(app.update.version(), Some("99.0"));
        assert!(web_download_page().starts_with("https://lumus-app.vercel.app/#os-"));
        let _ = app.update_setting(LIGHT);
    }

    #[test]
    fn changed_release_needs_another_click_before_installation() {
        let (mut app, _) = App::new(true);
        let id = Arc::new(AtomicBool::new(false));
        app.update.cancel = Some(id.clone());
        app.update.install = InstallState::Downloading {
            version: "99.0".into(),
            percent: None,
        };
        let _ = app.update_action(Action::Install(
            id,
            InstallEvent::ReleaseChanged(Some(release("99.1"))),
        ));
        assert_eq!(app.update.install, InstallState::Idle);
        assert_eq!(app.update.version(), Some("99.1"));
        assert!(app.update.cancel.is_none());
    }

    #[cfg(target_os = "linux")]
    mod tar {
        use super::*;
        use flate2::{Compression, write::GzEncoder};
        use std::os::unix::fs::PermissionsExt;

        fn archive(entries: &[(&str, &str, u8, &[u8])]) -> Vec<u8> {
            let mut gz = GzEncoder::new(Vec::new(), Compression::fast());
            for &(prefix, name, kind, body) in entries {
                let mut h = [0; 512];
                h[..name.len()].copy_from_slice(name.as_bytes());
                h[100..107].copy_from_slice(b"0000755");
                h[124..135].copy_from_slice(format!("{:011o}", body.len()).as_bytes());
                h[148..156].fill(b' ');
                h[156] = kind;
                h[257..262].copy_from_slice(b"ustar");
                h[345..345 + prefix.len()].copy_from_slice(prefix.as_bytes());
                let sum: u64 = h.iter().map(|&b| u64::from(b)).sum();
                h[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
                gz.write_all(&h).unwrap();
                gz.write_all(body).unwrap();
                gz.write_all(&vec![0; (512 - body.len() % 512) % 512])
                    .unwrap();
            }
            gz.write_all(&[0; 1024]).unwrap();
            gz.finish().unwrap()
        }

        fn temp() -> PathBuf {
            let dir = PathBuf::from("target").join(format!(
                "tar-{}-{:?}",
                std::process::id(),
                std::thread::current().id()
            ));
            fs::create_dir(&dir).unwrap();
            dir
        }

        #[test]
        fn extracts_nested_executables_and_skips_metadata() {
            let root = temp();
            let archive = archive(&[
                ("", "pkg/", b'5', b""),
                ("", "metadata", b'x', b"extra"),
                ("pkg", "bin/lumus", b'0', b"contents"),
                ("", "././@LongLink", b'L', b"pkg/bin/tools/command\0"),
                ("", "short", 0, b"ok"),
            ]);
            extract_tar_gz(&archive[..], &root, &AtomicBool::new(false)).unwrap();
            let file = root.join("pkg/bin/lumus");
            assert_eq!(fs::read(&file).unwrap(), b"contents");
            assert_eq!(
                fs::metadata(&file).unwrap().permissions().mode() & 0o777,
                0o755
            );
            assert_eq!(fs::read(root.join("pkg/bin/tools/command")).unwrap(), b"ok");
            assert!(!root.join("metadata").exists());
            fs::remove_dir_all(root).unwrap();
        }

        #[test]
        fn rejects_escaping_paths_and_links() {
            let root = temp();
            for entry in [
                ("", "../outside", b'0', &b""[..]),
                ("", "/absolute", b'0', b""),
                ("", "a\0b", b'0', b""),
                ("..", "outside", b'0', b""),
                ("", "link", b'2', b""),
                ("", "link", b'1', b""),
                ("", "././@LongLink", b'L', b"../escape\0"),
            ] {
                let archive = archive(&[entry]);
                assert!(extract_tar_gz(&archive[..], &root, &AtomicBool::new(false)).is_err());
                assert!(fs::read_dir(&root).unwrap().next().is_none());
            }
            fs::remove_dir(root).unwrap();
        }
    }
}
