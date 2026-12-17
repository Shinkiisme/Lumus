pub use crate::login::{logout, saved};
use crate::{Result, Site};

use gio::{glib, prelude::*};
use std::{
    cell::RefCell,
    fs,
    io::{BufRead, BufReader, Read, Write},
    os::unix::{
        net::{UnixListener, UnixStream},
        process::CommandExt,
    },
    process::{Command, Stdio},
    rc::Rc,
    sync::OnceLock,
    time::Duration,
};

const APP: &str = "io.lumus.Login";
fn key(site: Site, legacy: bool) -> [&'static str; 4] {
    [
        "application",
        if legacy { "io.courseflow.Login" } else { APP },
        "site",
        site.url,
    ]
}
const WALLET_ERROR: &str = "Lumus chưa dùng được kho mật khẩu của máy. Bấm “Thử lại”; nếu vẫn không được, đăng xuất rồi đăng nhập lại máy.";
const WALLET_MISSING: &str = "Máy chưa có công cụ để lưu mật khẩu. Cài gói libsecret-tools (Ubuntu, Debian) hoặc libsecret (Arch, Fedora) rồi mở lại Lumus.";
const WALLET_OFF: &str = "Máy chưa chạy kho mật khẩu nên Lumus chưa lưu được đăng nhập. Cài và bật gnome-keyring (hoặc KWallet nếu bạn dùng KDE), đăng xuất rồi đăng nhập lại máy, sau đó bấm “Thử lại”.";
const WALLET_LOCKED: &str =
    "Kho mật khẩu của máy đang khoá. Hãy mở khoá khi hệ thống hỏi, rồi bấm “Thử lại”.";
const REG_ERROR: &str =
    "Lumus chưa thiết lập được cách nhận kết quả đăng nhập từ trình duyệt. Hãy thử đăng nhập lại.";
const TAKEN: &str = "Một ứng dụng khác đang giữ liên kết đăng nhập nên Lumus chưa đăng nhập được. Tắt hoặc gỡ ứng dụng đó rồi thử lại.";
const LOGIN_BUSY: &str = "Đang có một lần đăng nhập khác chạy, hoặc phiên làm việc của máy chưa sẵn sàng. Đóng lần đăng nhập đó, hoặc đăng xuất rồi đăng nhập lại máy, rồi thử lại.";
const LOGIN_TIMEOUT: &str = "Chờ 3 phút mà chưa đăng nhập xong. Hãy đăng nhập lại và bấm cho phép mở Lumus khi trình duyệt hỏi.";
const OPEN_ERROR: &str =
    "Chưa mở được tệp hoặc liên kết này. Kiểm tra máy đã có ứng dụng mở được nó chưa.";

#[cfg(target_os = "linux")]
pub(crate) fn ensure_dir(path: &std::path::Path) -> Result<()> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    if path.exists() {
        if let Ok(meta) = fs::symlink_metadata(path)
            && meta.is_dir()
            && (meta.permissions().mode() & 0o077) != 0
        {
            fs::set_permissions(path, fs::Permissions::from_mode(0o700))
                .map_err(|_| "Lumus chưa khoá được quyền truy cập thư mục dữ liệu. Kiểm tra quyền ghi rồi mở lại Lumus.")?;
        }
        return Ok(());
    }
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)
        .map_err(|_| "Lumus chưa tạo được thư mục lưu dữ liệu. Kiểm tra dung lượng trống và quyền ghi rồi mở lại Lumus.")
}

pub(crate) fn ensure_private_dirs() {
    for dir in [config_dir(), data_dir()] {
        let _ = ensure_dir(&dir);
    }
}

fn tool_path(name: &str) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let is_exec = |path: &std::path::Path| {
        path.metadata()
            .is_ok_and(|meta| meta.is_file() && (meta.permissions().mode() & 0o111) != 0)
    };
    let system = std::path::Path::new("/usr/bin").join(name);
    if is_exec(&system) {
        return system;
    }
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            let candidate = dir.join(name);
            if is_exec(&candidate) {
                return candidate;
            }
        }
    }
    std::path::PathBuf::from(name)
}

// Chromium-based browsers fail ProcessSingleton IPC if the launcher's working directory was deleted.
fn ensure_working_dir() {
    if std::env::current_dir().is_err() {
        let home = glib::home_dir();
        if std::env::set_current_dir(&home).is_err() {
            let _ = std::env::set_current_dir("/");
        }
    }
}

fn spawn_error(e: std::io::Error) -> &'static str {
    if e.kind() == std::io::ErrorKind::NotFound {
        WALLET_MISSING
    } else {
        WALLET_ERROR
    }
}

// Tells apart why secret-tool failed from what it printed.
fn wallet_error(stderr: &[u8]) -> &'static str {
    let text = String::from_utf8_lossy(stderr).to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| text.contains(w));
    if has(&["locked", "dismissed", "prompt", "unlock"]) {
        WALLET_LOCKED
    } else if has(&[
        "org.freedesktop.secrets",
        "not provided",
        "no such name",
        "d-bus",
        "dbus",
    ]) {
        WALLET_OFF
    } else {
        WALLET_ERROR
    }
}

pub fn read_login(site: Site, legacy: bool) -> Result<Option<String>> {
    let output = Command::new(tool_path("secret-tool"))
        .arg("lookup")
        .args(key(site, legacy))
        .output()
        .map_err(spawn_error)?;
    if output.status.code() == Some(1) && output.stderr.is_empty() && output.stdout.is_empty() {
        return Ok(None);
    }
    if !output.status.success() {
        return Err(wallet_error(&output.stderr));
    }
    let value = String::from_utf8(output.stdout).map_err(|_| WALLET_ERROR)?;
    Ok(Some(value.trim().to_owned()))
}

pub fn clear_login(site: Site, legacy: bool) -> Result<()> {
    let out = Command::new(tool_path("secret-tool"))
        .arg("clear")
        .args(key(site, legacy))
        .output()
        .map_err(spawn_error)?;
    if out.status.success()
        || (out.status.code() == Some(1)
            && out.stderr.is_empty()
            && read_login(site, legacy)?.is_none())
    {
        Ok(())
    } else {
        Err(wallet_error(&out.stderr))
    }
}

pub fn save(site: Site, token: &str) -> Result<()> {
    let mut child = Command::new(tool_path("secret-tool"))
        .arg("store")
        .arg(format!("--label=Lumus ({})", site.name))
        .args(key(site, false))
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(spawn_error)?;
    let written = child
        .stdin
        .take()
        .ok_or(WALLET_ERROR)?
        .write_all(token.as_bytes());
    let out = child.wait_with_output().map_err(|_| WALLET_ERROR)?;
    if !out.status.success() || written.is_err() {
        return Err(wallet_error(&out.stderr));
    }
    Ok(())
}

// Claims the scheme only when no other app owns it.
fn register_handler(scheme: &str) -> Result<()> {
    let filename = format!("{APP}.desktop");
    let dir = glib::user_data_dir().join("applications");
    let path = dir.join(&filename);
    let current = gio::AppInfo::default_for_uri_scheme(scheme);
    if current.is_some_and(|info| {
        info.id().as_deref() != Some(filename.as_str())
            && info.id().as_deref() != Some("io.courseflow.Login.desktop")
    }) {
        return Err(TAKEN);
    }
    let entry = format!(
        "[Desktop Entry]\nType=Application\nName=Lumus\nNoDisplay=true\nDBusActivatable=true\nExec={} launch {APP} %u\nMimeType=x-scheme-handler/lumus;x-scheme-handler/moodlemobile;\n",
        tool_path("gapplication").display()
    );
    match fs::read_to_string(&path) {
        Ok(found) if found == entry => (),
        Ok(_) => return Err(TAKEN),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            fs::create_dir_all(&dir).map_err(|_| REG_ERROR)?;
            fs::File::create_new(&path)
                .and_then(|mut file| file.write_all(entry.as_bytes()))
                .map_err(|_| REG_ERROR)?;
        }
        Err(_) => return Err(REG_ERROR),
    }
    gio::DesktopAppInfo::from_filename(path)
        .ok_or(REG_ERROR)?
        .set_as_default_for_type(&format!("x-scheme-handler/{scheme}"))
        .map_err(|_| REG_ERROR)
}

pub fn browser(site: Site) -> Result<String> {
    let app = gio::Application::new(Some(APP), gio::ApplicationFlags::HANDLES_OPEN);
    app.register(None::<&gio::Cancellable>)
        .map_err(|_| REG_ERROR)?;
    if app.is_remote() || app.dbus_connection().is_none() {
        return Err(LOGIN_BUSY);
    }
    register_handler(site.scheme)?;
    let passport = fs::read_to_string("/proc/sys/kernel/random/uuid")
        .map_err(|_| "Chưa bắt đầu được đăng nhập. Hãy thử lại.")?;
    let passport = passport.trim();
    // Moodle launch.php defines the response identifier as MD5(wwwroot + passport).
    let mut hash = glib::Checksum::new(glib::ChecksumType::Md5).ok_or(REG_ERROR)?;
    let base = site.url;
    hash.update(format!("{base}{passport}").as_bytes());
    let expected = hash.string().ok_or(REG_ERROR)?;
    let url = format!(
        "{base}/admin/tool/mobile/launch.php?service=moodle_mobile_app&passport={passport}&urlscheme={}",
        site.scheme
    );
    let result = Rc::new(RefCell::new(None));
    let received = result.clone();
    let main_loop = glib::MainLoop::new(None, false);
    let done = main_loop.clone();
    app.connect_open(move |_, files, _| {
        if let [file] = files
            && let Some(token) = crate::login::callback(&file.uri(), site.scheme, &expected)
        {
            received.replace(Some(token));
            done.quit();
        }
    });
    println!(
        "Đăng nhập trên Courses {} và cho phép mở Lumus. Chờ tối đa 3 phút…",
        site.name
    );
    open_url(&url)?;
    let timeout = main_loop.clone();
    let timer = glib::timeout_add_local_once(Duration::from_secs(180), move || timeout.quit());
    main_loop.run();
    let token = result.take().ok_or(LOGIN_TIMEOUT)?;
    timer.remove();
    Ok(token)
}

pub fn notice_id(notice: &crate::reminders::Notice) -> String {
    notice.3.clone()
}

// The popup waits for a click in its own unit, so it outlives the oneshot reminder service.
pub fn notify(title: &str, body: &str, link: &str) -> Result<()> {
    const ERROR: &str =
        "Chưa gửi được thông báo lên màn hình. Kiểm tra thông báo của máy đã bật chưa.";
    let mut child = Command::new(tool_path("systemd-run"))
        .args([
            "--user",
            "--collect",
            "--quiet",
            "--pipe",
            "--slice=lumus-popup.slice",
            "--expand-environment=no",
            "--",
        ])
        .arg(std::env::current_exe().map_err(|_| ERROR)?)
        .args(["--popup", title, body, link])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|_| ERROR)?;
    let mut id = String::new();
    let read = child
        .stdout
        .take()
        .map(|out| BufReader::new(out).read_line(&mut id));
    match read {
        Some(Ok(n)) if n > 0 => {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
            Ok(())
        }
        _ => {
            let _ = child.kill();
            let _ = child.wait();
            Err(ERROR)
        }
    }
}

// Shows one popup, reports that it was sent, then opens the app if it gets clicked.
pub fn popup(title: &str, body: &str, link: &str) -> Result<()> {
    const ERROR: &str =
        "Chưa gửi được thông báo lên màn hình. Kiểm tra thông báo của máy đã bật chưa.";
    let mut child = Command::new(tool_path("notify-send"))
        .args(["-p", "-A", "default=Mở", "-a", "Lumus"])
        .args(["-i", "io.lumus.Desktop"])
        .args(["--", title, &gio::glib::markup_escape_text(body)])
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|_| ERROR)?;
    let mut lines = BufReader::new(child.stdout.take().ok_or(ERROR)?).lines();
    let id = lines.next().and_then(|l| l.ok()).ok_or(ERROR)?;
    println!("{id}");
    let clicked = lines.map_while(|l| l.ok()).any(|l| l == "default");
    let _ = child.wait();
    if clicked {
        ensure_working_dir();
        let exe = std::env::current_exe().map_err(|_| ERROR)?;
        let home = glib::home_dir();
        let dir = if home.is_dir() {
            home
        } else {
            std::path::PathBuf::from("/")
        };
        let mut workdir = std::ffi::OsString::from("--working-directory=");
        workdir.push(&dir);
        let opened = Command::new(tool_path("systemd-run"))
            .args([
                "--user",
                "--collect",
                "--quiet",
                "--no-block",
                "--expand-environment=no",
            ])
            .arg(&workdir)
            .arg("--")
            .arg(&exe)
            .args(["--open", link])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        if opened {
            return Ok(());
        }
        let mut cmd = Command::new(&exe);
        cmd.args(["--open", link])
            .current_dir(&dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        unsafe {
            cmd.pre_exec(|| {
                libc::setsid();
                Ok(())
            });
        }
        if cmd.spawn().is_err() {
            return Err("Chưa mở được Lumus từ thông báo. Hãy mở Lumus bằng tay.");
        }
    }
    Ok(())
}

pub fn config_dir() -> std::path::PathBuf {
    let dir = glib::user_config_dir().join("lumus");
    tighten_existing(&dir);
    dir
}
pub fn data_dir() -> std::path::PathBuf {
    let dir = gio::glib::user_data_dir().join("lumus");
    tighten_existing(&dir);
    dir
}
fn tighten_existing(path: &std::path::Path) {
    use std::os::unix::fs::PermissionsExt;
    if let Ok(meta) = fs::symlink_metadata(path)
        && meta.is_dir()
        && (meta.permissions().mode() & 0o077) != 0
    {
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o700));
    }
}

// The running window listens here, so a second launch hands over to it.
static LISTENER: OnceLock<UnixListener> = OnceLock::new();
static INSTANCE_LOCK: OnceLock<fs::File> = OnceLock::new();

fn same_uid(stream: &UnixStream) -> bool {
    use std::os::fd::AsRawFd;
    let mut cred = libc::ucred {
        pid: 0,
        uid: u32::MAX,
        gid: u32::MAX,
    };
    let mut len = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
    let ok = unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&mut cred as *mut libc::ucred).cast(),
            &mut len,
        )
    };
    ok == 0
        && len as usize == std::mem::size_of::<libc::ucred>()
        && cred.uid == unsafe { libc::geteuid() }
}

// Some(link) shows that notification, or the list when the link is empty.
pub fn single_instance(open: Option<&str>) -> Result<bool> {
    let runtime = gio::glib::user_runtime_dir();
    let _ = ensure_dir(&runtime);
    let path = runtime.join("lumus.sock");
    let lock_path = runtime.join("lumus.lock");
    if let Ok(lock) = fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&lock_path)
        && lock.try_lock().is_ok()
    {
        let _ = INSTANCE_LOCK.set(lock);
        let _ = fs::remove_file(&path);
        if let Ok(listener) = UnixListener::bind(&path) {
            let _ = LISTENER.set(listener);
        }
        return Ok(true);
    }
    let message = open.map(|link| format!("open {link}")).unwrap_or_default();
    for _ in 0..10 {
        if let Ok(mut running) = UnixStream::connect(&path) {
            let _ = running.set_write_timeout(Some(Duration::from_secs(2)));
            if running.write_all(message.as_bytes()).is_ok() {
                if let Some(windows) = niri_windows()
                    && let Some(id) = windows
                        .iter()
                        .find(|w| w["app_id"] == "io.lumus.Desktop")
                        .and_then(|w| w["id"].as_u64())
                {
                    focus_window(id);
                }
                return Ok(false);
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = fs::remove_file(&path);
    if let Ok(listener) = UnixListener::bind(&path) {
        let _ = LISTENER.set(listener);
    }
    Ok(true)
}

// Wayland does not let a window raise itself, so ask the compositor.
// shortcut: niri only; elsewhere the open window updates without coming forward.
fn niri_windows() -> Option<Vec<serde_json::Value>> {
    std::env::var_os("NIRI_SOCKET")?;
    let out = Command::new("niri")
        .args(["msg", "--json", "windows"])
        .output()
        .ok()?;
    serde_json::from_slice(&out.stdout).ok()
}

fn focus_window(id: u64) {
    let _ = Command::new("niri")
        .args(["msg", "action", "focus-window", "--id", &id.to_string()])
        .status();
}

fn browser_window(
    windows: &[serde_json::Value],
    before: &[serde_json::Value],
    ids: &[String],
) -> Option<u64> {
    windows
        .iter()
        .filter(|w| {
            w["app_id"]
                .as_str()
                .is_some_and(|app| ids.iter().any(|id| id.eq_ignore_ascii_case(app)))
        })
        .max_by_key(|w| {
            // A new window or tab title is a stronger signal than the last focus.
            let changed = !before
                .iter()
                .any(|old| old["id"] == w["id"] && old["title"] == w["title"]);
            let at = &w["focus_timestamp"];
            (changed, at["secs"].as_u64(), at["nanos"].as_u64())
        })
        .and_then(|w| w["id"].as_u64())
}

fn focus_browser(before: Vec<serde_json::Value>, ids: Vec<String>) {
    let focused = |ws: &[serde_json::Value]| {
        ws.iter()
            .find(|w| w["is_focused"] == true)
            .and_then(|w| w["id"].as_u64())
    };
    let origin = focused(&before);
    for _ in 0..12 {
        std::thread::sleep(Duration::from_millis(150));
        let Some(windows) = niri_windows() else {
            return;
        };
        // A cold browser can take a moment. Never pull focus back after a user switches away.
        if focused(&windows) != origin {
            return;
        }
        if let Some(id) = browser_window(&windows, &before, &ids) {
            if Some(id) != origin {
                focus_window(id);
            }
            return;
        }
    }
}

pub fn listen(mut send: impl FnMut(Option<String>)) {
    let Some(listener) = LISTENER.get() else {
        return;
    };
    for mut stream in listener.incoming().flatten() {
        if !same_uid(&stream) {
            continue;
        }
        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
        let mut text = String::new();
        if (&mut stream).take(4096).read_to_string(&mut text).is_ok() {
            let link = text.strip_prefix("open ").map(str::to_string);
            send(link);
        }
    }
}
// Follow the desktop's "enable animations" setting where it exists.
pub fn motion_allowed() -> bool {
    const SCHEMA: &str = "org.gnome.desktop.interface";
    gio::SettingsSchemaSource::default()
        .and_then(|source| source.lookup(SCHEMA, true))
        .is_none_or(|_| {
            gio::prelude::SettingsExt::boolean(&gio::Settings::new(SCHEMA), "enable-animations")
        })
}

// Opens the link or file, then brings the app that took it to the front.
fn open_with(uri: &str, app: Option<gio::AppInfo>) -> Result<()> {
    ensure_working_dir();
    let before = niri_windows();
    let context = crate::launch_context();
    if let Some(token) = activation_token() {
        context.setenv("XDG_ACTIVATION_TOKEN", token);
    }
    gio::AppInfo::launch_default_for_uri(uri, Some(&context)).map_err(|_| OPEN_ERROR)?;
    if let Some(before) = before
        && let Some(app) = app
    {
        let mut ids = Vec::new();
        if let Some(id) = app.id() {
            ids.push(id.trim_end_matches(".desktop").to_owned());
        }
        if let Some(class) = app
            .downcast_ref::<gio::DesktopAppInfo>()
            .and_then(|a| a.startup_wm_class())
        {
            ids.push(class.to_string());
        }
        if !ids.is_empty() {
            std::thread::spawn(move || focus_browser(before, ids));
        }
    }
    Ok(())
}

pub fn open_url(link: &str) -> Result<()> {
    let url = reqwest::Url::parse(link).map_err(|_| OPEN_ERROR)?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return Err(OPEN_ERROR);
    }
    let app = gio::AppInfo::default_for_uri_scheme(url.scheme());
    open_with(url.as_str(), app)
}

// A downloaded PDF often opens in the browser, which then should come forward like a link does.
pub fn open_file(path: &str) -> Result<()> {
    let file = gio::File::for_path(path);
    let app = file
        .query_info(
            "standard::content-type",
            gio::FileQueryInfoFlags::NONE,
            gio::Cancellable::NONE,
        )
        .ok()
        .and_then(|info| info.content_type())
        .and_then(|kind| gio::AppInfo::default_for_type(&kind, false));
    open_with(&file.uri(), app)
}

fn login_error(stderr: &[u8]) -> &'static str {
    const KNOWN: [&str; 14] = [
        TAKEN,
        WALLET_ERROR,
        WALLET_MISSING,
        WALLET_OFF,
        WALLET_LOCKED,
        REG_ERROR,
        LOGIN_BUSY,
        LOGIN_TIMEOUT,
        OPEN_ERROR,
        "Không kết nối được Courses. Kiểm tra mạng rồi thử lại.",
        "Courses đang trục trặc. Thử lại sau ít phút.",
        "Courses không cho Lumus xem mục này. Hãy đăng nhập lại.",
        "Courses báo lỗi. Thử lại sau ít phút.",
        crate::shared::INVALID_TOKEN,
    ];
    let text = String::from_utf8_lossy(stderr);
    let Some(last) = text
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .map(str::trim)
    else {
        return "Không đăng nhập được. Vui lòng thử lại.";
    };
    KNOWN
        .into_iter()
        .find(|&known| known == last)
        .unwrap_or("Không đăng nhập được. Vui lòng thử lại.")
}

pub fn connect(site: Site) -> Result<()> {
    ensure_working_dir();
    // Each login gets its own GIO application and D-Bus registration.
    let exe = std::env::current_exe().map_err(
        |_| "Chưa bắt đầu được đăng nhập vì không tìm thấy tệp chạy Lumus. Hãy cài lại Lumus.",
    )?;
    let parent = unsafe { libc::getpid() };
    let mut cmd = Command::new(exe);
    cmd.args(["--login", site.key]).stdin(Stdio::null());
    // Stop waiting if the Lumus window exits so io.lumus.Login does not stay claimed.
    unsafe {
        cmd.pre_exec(move || {
            if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM) == -1 {
                return Err(std::io::Error::last_os_error());
            }
            if libc::getppid() != parent {
                libc::_exit(1);
            }
            Ok(())
        });
    }
    match cmd.output() {
        Ok(out) if out.status.success() => Ok(()),
        Ok(out) => Err(login_error(&out.stderr)),
        Err(_) => Err("Không đăng nhập được. Vui lòng thử lại."),
    }
}

fn remove_associations(path: &std::path::Path) -> std::io::Result<()> {
    let path = path.canonicalize()?;
    let contents = fs::read_to_string(&path)?;
    let handlers = ["io.lumus.Login.desktop", "io.courseflow.Login.desktop"];
    let mut updated = String::new();
    for line in contents.split_inclusive('\n') {
        if let Some((key, value)) = line.split_once('=')
            && matches!(
                key.trim(),
                "x-scheme-handler/lumus"
                    | "x-scheme-handler/courseflow"
                    | "x-scheme-handler/moodlemobile"
            )
            && value.split(';').any(|id| handlers.contains(&id.trim()))
        {
            let others = value
                .split(';')
                .map(str::trim)
                .filter(|id| !id.is_empty() && !handlers.contains(id))
                .collect::<Vec<_>>();
            if !others.is_empty() {
                updated.push_str(&format!("{key}={};\n", others.join(";")));
            }
        } else {
            updated.push_str(line);
        }
    }
    if updated != contents {
        glib::file_set_contents(path, updated.as_bytes()).map_err(std::io::Error::other)?;
    }
    Ok(())
}

fn remove_files(
    home: &std::path::Path,
    config: &std::path::Path,
    data: &std::path::Path,
    runtime: &std::path::Path,
    errors: &mut Vec<String>,
) {
    for path in [
        config.join("mimeapps.list"),
        data.join("applications/mimeapps.list"),
    ] {
        if !path.is_absolute()
            || remove_associations(&path).is_err_and(|e| e.kind() != std::io::ErrorKind::NotFound)
        {
            errors.push(format!("Không cập nhật được {}.", path.display()));
        }
    }
    for path in [
        config.join("systemd/user/timers.target.wants/courseflow-reminders.timer"),
        config.join("systemd/user/timers.target.wants/lumus-reminders.timer"),
        config.join("systemd/user/courseflow-reminders.timer"),
        config.join("systemd/user/courseflow-reminders.service"),
        config.join("systemd/user/lumus-reminders.timer"),
        config.join("systemd/user/lumus-reminders.service"),
        home.join(".local/bin/lumus"),
        home.join(".local/bin/lumus-portal"),
        home.join(".local/bin/courseflow-portal"),
        data.join("applications/io.lumus.Desktop.desktop"),
        data.join("applications/io.lumus.Login.desktop"),
        data.join("icons/hicolor/scalable/apps/io.lumus.Desktop.svg"),
        data.join("systemd/timers/stamp-lumus-reminders.timer"),
        data.join("systemd/timers/stamp-courseflow-reminders.timer"),
        runtime.join("lumus.sock"),
        runtime.join("lumus.lock"),
        runtime.join("courseflow.sock"),
        data.join("applications/io.courseflow.Login.desktop"),
        data.join("applications/io.courseflow.Desktop.desktop"),
        data.join("icons/hicolor/scalable/apps/io.courseflow.Desktop.svg"),
    ] {
        if !path.is_absolute()
            || fs::remove_file(&path).is_err_and(|e| e.kind() != std::io::ErrorKind::NotFound)
        {
            errors.push(format!("Không xoá được {}.", path.display()));
        }
    }
    let old = home.join(".local/bin/courseflow-poc");
    if fs::read_link(&old).is_ok_and(|to| to == std::path::Path::new("lumus"))
        && fs::remove_file(&old).is_err()
    {
        errors.push("Chưa xoá được lối tắt cũ courseflow-poc trong ~/.local/bin.".into());
    }
    crate::remove_user_dirs(&config.join("lumus"), &data.join("lumus"), errors);
}

fn systemctl(args: &[&str]) -> std::io::Result<std::process::Output> {
    Command::new("systemctl").arg("--user").args(args).output()
}

fn retire_reminders(prefix: &str) -> Result<()> {
    const ERROR: &str = "Chưa tắt được lịch nhắc hạn chạy nền.";
    let units = glib::user_config_dir().join("systemd/user");
    let timer = format!("{prefix}-reminders.timer");
    let service = format!("{prefix}-reminders.service");
    // A loaded unit can outlive its file. Stop the timer before the service.
    let mut stopped = true;
    for unit in [&timer, &service] {
        // A oneshot service can be "activating" for its entire run.
        let _ = systemctl(&["stop", unit]);
        stopped &= systemctl(&["show", "-p", "ActiveState", "--value", unit]).is_ok_and(|r| {
            r.status.success() && matches!(r.stdout.trim_ascii(), b"inactive" | b"failed")
        });
    }
    let link = units.join("timers.target.wants").join(&timer);
    if link.is_symlink() {
        fs::remove_file(link).map_err(|_| ERROR)?;
    }
    if stopped { Ok(()) } else { Err(ERROR) }
}

pub fn maintain() -> Result<()> {
    retire_reminders("courseflow")
}

pub fn uninstall() -> Vec<String> {
    let mut errors = vec![];
    crate::mcp::bridge::remove_sockets(&mut errors);
    let config = glib::user_config_dir();
    let _ = systemctl(&["stop", "lumus-popup.slice"]);
    for prefix in ["lumus", "courseflow"] {
        if let Err(e) = retire_reminders(prefix) {
            errors.push(format!("{prefix}: {e}"));
        }
    }
    remove_files(
        &glib::home_dir(),
        &config,
        &glib::user_data_dir(),
        &glib::user_runtime_dir(),
        &mut errors,
    );
    if !systemctl(&["daemon-reload"]).is_ok_and(|r| r.status.success()) {
        errors.push("Chưa cập nhật được lịch nhắc hạn chạy nền của máy sau khi gỡ.".into());
    }
    for service in [APP, "io.courseflow.Login"] {
        if !Command::new(tool_path("secret-tool"))
            .args(["clear", "application", service])
            .output()
            .is_ok_and(|r| {
                r.status.success() || (r.status.code() == Some(1) && r.stderr.is_empty())
            })
        {
            errors.push("Chưa xoá được đăng nhập Courses khỏi kho mật khẩu của máy.".into());
        }
    }
    crate::verify_logout(&mut errors);
    errors
}

// GNOME and KDE raise the browser only with a token from our window that names a recent
// click or key press in it, and winit keeps its own, so watch the same input on a second queue.
mod activation {
    use std::{
        collections::VecDeque,
        os::fd::{AsRawFd, FromRawFd, OwnedFd},
        sync::{Mutex, mpsc},
        thread::JoinHandle,
        time::{Duration, Instant},
    };
    use wayland_backend::{
        client::WaylandError,
        sys::client::{Backend, ObjectId},
    };
    use wayland_client::{
        Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum,
        protocol::{wl_keyboard, wl_pointer, wl_registry, wl_seat, wl_surface::WlSurface},
    };
    use wayland_protocols::xdg::activation::v1::client::{
        xdg_activation_token_v1::{self, XdgActivationTokenV1},
        xdg_activation_v1::{self, XdgActivationV1},
    };

    enum Command {
        Token(mpsc::Sender<Option<String>>),
        Stop,
    }

    struct Actor {
        tx: mpsc::Sender<Command>,
        wake_tx: OwnedFd,
        thread: JoinHandle<()>,
    }

    static ACTOR: Mutex<Option<Actor>> = Mutex::new(None);

    #[derive(Default)]
    struct State {
        seat: Option<wl_seat::WlSeat>,
        activation: Option<XdgActivationV1>,
        pointer: Option<wl_pointer::WlPointer>,
        keyboard: Option<wl_keyboard::WlKeyboard>,
        serial: u32,
        next_id: u64,
        pending: Option<(u64, Option<String>)>,
    }

    pub(super) fn wake_pipe() -> Option<(OwnedFd, OwnedFd)> {
        let mut fds = [-1; 2];
        if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC | libc::O_NONBLOCK) } != 0 {
            return None;
        }
        // SAFETY: pipe2 initialized both descriptors on success and neither is owned elsewhere.
        unsafe { Some((OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1]))) }
    }

    pub(super) fn signal_wake(fd: &OwnedFd) {
        let byte = [1u8; 1];
        loop {
            let n = unsafe { libc::write(fd.as_raw_fd(), byte.as_ptr().cast(), 1) };
            if n < 0 && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            break;
        }
    }

    pub(super) fn drain_wake(fd: &OwnedFd) {
        let mut buf = [0u8; 64];
        loop {
            let n = unsafe { libc::read(fd.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len()) };
            if n > 0 {
                continue;
            }
            if n < 0 && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            break;
        }
    }

    fn drain_commands(
        wake_rx: &OwnedFd,
        rx: &mpsc::Receiver<Command>,
        queued: &mut VecDeque<mpsc::Sender<Option<String>>>,
        stopped: &mut bool,
    ) {
        drain_wake(wake_rx);
        while let Ok(cmd) = rx.try_recv() {
            match cmd {
                Command::Token(reply) => queued.push_back(reply),
                Command::Stop => *stopped = true,
            }
        }
    }

    fn pump_once(
        conn: &Connection,
        queue: &mut EventQueue<State>,
        state: &mut State,
        wake_rx: &OwnedFd,
        timeout_ms: i32,
    ) -> std::result::Result<bool, ()> {
        queue.dispatch_pending(state).map_err(|_| ())?;
        match conn.flush() {
            Ok(()) => {}
            Err(WaylandError::Io(ref e)) if e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(_) => return Err(()),
        }
        let Some(guard) = conn.prepare_read() else {
            queue.dispatch_pending(state).map_err(|_| ())?;
            return Ok(false);
        };
        let wl_fd = guard.connection_fd().as_raw_fd();
        let mut fds = [
            libc::pollfd {
                fd: wl_fd,
                events: libc::POLLIN,
                revents: 0,
            },
            libc::pollfd {
                fd: wake_rx.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            },
        ];
        let ret = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, timeout_ms) };
        if ret < 0 {
            let err = std::io::Error::last_os_error();
            drop(guard);
            return if err.kind() == std::io::ErrorKind::Interrupted {
                Ok(false)
            } else {
                Err(())
            };
        }
        let wl_revents = fds[0].revents;
        let woke = (fds[1].revents & libc::POLLIN) != 0;
        if wl_revents & (libc::POLLIN | libc::POLLERR | libc::POLLHUP) != 0 {
            match guard.read() {
                Ok(_) => {}
                Err(WaylandError::Io(ref e)) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(_) => return Err(()),
            }
            queue.dispatch_pending(state).map_err(|_| ())?;
        } else {
            drop(guard);
        }
        if wl_revents & (libc::POLLERR | libc::POLLHUP) != 0 {
            return Err(());
        }
        Ok(woke)
    }

    #[allow(clippy::too_many_arguments)]
    fn request_token(
        conn: &Connection,
        queue: &mut EventQueue<State>,
        state: &mut State,
        surface: &WlSurface,
        seat: &wl_seat::WlSeat,
        activation: &XdgActivationV1,
        wake_rx: &OwnedFd,
        rx: &mpsc::Receiver<Command>,
        queued: &mut VecDeque<mpsc::Sender<Option<String>>>,
        stopped: &mut bool,
    ) -> std::result::Result<Option<String>, ()> {
        let _ = queue.dispatch_pending(state);
        state.next_id = state.next_id.wrapping_add(1);
        let req_id = state.next_id;
        state.pending = Some((req_id, None));
        let request = activation.get_activation_token(&queue.handle(), req_id);
        if state.serial != 0 {
            request.set_serial(state.serial, seat);
        }
        request.set_surface(surface);
        request.commit();

        let deadline = Instant::now() + Duration::from_millis(500);
        let mut failed = false;
        while !*stopped && matches!(state.pending, Some((id, None)) if id == req_id) {
            let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
                break;
            };
            let timeout_ms = remaining.as_millis().clamp(1, 500) as i32;
            match pump_once(conn, queue, state, wake_rx, timeout_ms) {
                Ok(true) => drain_commands(wake_rx, rx, queued, stopped),
                Ok(false) => {}
                Err(()) => {
                    failed = true;
                    break;
                }
            }
        }

        request.destroy();
        let _ = conn.flush();
        let token = state
            .pending
            .take()
            .and_then(|(id, val)| (id == req_id).then_some(val))
            .flatten();
        if failed { Err(()) } else { Ok(token) }
    }

    #[allow(clippy::too_many_arguments)]
    fn run_actor(
        conn: Connection,
        mut queue: EventQueue<State>,
        mut state: State,
        surface: WlSurface,
        seat: wl_seat::WlSeat,
        activation: XdgActivationV1,
        wake_rx: OwnedFd,
        rx: mpsc::Receiver<Command>,
    ) {
        let mut queued = VecDeque::new();
        let mut stopped = false;
        loop {
            drain_commands(&wake_rx, &rx, &mut queued, &mut stopped);
            if stopped {
                break;
            }
            if let Some(reply) = queued.pop_front() {
                let Ok(token) = request_token(
                    &conn,
                    &mut queue,
                    &mut state,
                    &surface,
                    &seat,
                    &activation,
                    &wake_rx,
                    &rx,
                    &mut queued,
                    &mut stopped,
                ) else {
                    let _ = reply.send(None);
                    break;
                };
                let _ = reply.send(token);
                continue;
            }
            if pump_once(&conn, &mut queue, &mut state, &wake_rx, -1).is_err() {
                break;
            }
        }
        state.pending = None;
        for reply in queued {
            let _ = reply.send(None);
        }
        let _ = conn.flush();
    }

    pub fn watch(window: &dyn iced::window::Window) {
        if ACTOR.lock().unwrap().is_some() {
            return;
        }
        use iced::window::raw_window_handle::{RawDisplayHandle, RawWindowHandle};
        let (Ok(display), Ok(handle)) = (window.display_handle(), window.window_handle()) else {
            return;
        };
        let (RawDisplayHandle::Wayland(display), RawWindowHandle::Wayland(handle)) =
            (display.as_raw(), handle.as_raw())
        else {
            return;
        };
        // SAFETY: stop() joins the actor before iced::exit() destroys winit's display and surface.
        let conn = Connection::from_backend(unsafe {
            Backend::from_foreign_display(display.display.as_ptr().cast())
        });
        let Ok(id) =
            (unsafe { ObjectId::from_ptr(WlSurface::interface(), handle.surface.as_ptr().cast()) })
        else {
            return;
        };
        let Ok(surface) = WlSurface::from_id(&conn, id) else {
            return;
        };
        let mut queue = conn.new_event_queue();
        let mut state = State::default();
        conn.display().get_registry(&queue.handle(), ());
        if queue.roundtrip(&mut state).is_err() {
            return;
        }
        let (Some(seat), Some(activation)) = (state.seat.clone(), state.activation.clone()) else {
            return;
        };
        let Some((wake_rx, wake_tx)) = wake_pipe() else {
            return;
        };
        let (tx, rx) = mpsc::channel();
        let thread = std::thread::spawn(move || {
            run_actor(conn, queue, state, surface, seat, activation, wake_rx, rx);
        });
        let actor = Actor {
            tx,
            wake_tx,
            thread,
        };
        let mut guard = ACTOR.lock().unwrap();
        if guard.is_some() {
            drop(guard);
            let _ = actor.tx.send(Command::Stop);
            signal_wake(&actor.wake_tx);
            let _ = actor.thread.join();
            return;
        }
        *guard = Some(actor);
    }

    pub fn token() -> Option<String> {
        let reply_rx = {
            let guard = ACTOR.lock().unwrap();
            let actor = guard.as_ref()?;
            let (reply_tx, reply_rx) = mpsc::channel();
            if actor.tx.send(Command::Token(reply_tx)).is_err() {
                return None;
            }
            signal_wake(&actor.wake_tx);
            reply_rx
        };
        reply_rx
            .recv_timeout(Duration::from_millis(600))
            .ok()
            .flatten()
    }

    pub fn stop() {
        let Some(actor) = ACTOR.lock().unwrap().take() else {
            return;
        };
        let _ = actor.tx.send(Command::Stop);
        signal_wake(&actor.wake_tx);
        let _ = actor.thread.join();
    }

    impl Dispatch<XdgActivationTokenV1, u64> for State {
        fn event(
            state: &mut Self,
            _: &XdgActivationTokenV1,
            event: xdg_activation_token_v1::Event,
            id: &u64,
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            if let xdg_activation_token_v1::Event::Done { token } = event
                && let Some((expected, slot)) = &mut state.pending
                && expected == id
            {
                *slot = Some(token);
            }
        }
    }

    impl Dispatch<wl_registry::WlRegistry, ()> for State {
        fn event(
            state: &mut Self,
            registry: &wl_registry::WlRegistry,
            event: wl_registry::Event,
            _: &(),
            _: &Connection,
            queue: &QueueHandle<Self>,
        ) {
            let wl_registry::Event::Global {
                name,
                interface,
                version,
            } = event
            else {
                return;
            };
            match interface.as_str() {
                "wl_seat" if state.seat.is_none() => {
                    state.seat = Some(registry.bind(name, version.min(5), queue, ()));
                }
                "xdg_activation_v1" => {
                    state.activation = Some(registry.bind(name, 1, queue, ()));
                }
                _ => {}
            }
        }
    }

    impl Dispatch<wl_seat::WlSeat, ()> for State {
        fn event(
            state: &mut Self,
            seat: &wl_seat::WlSeat,
            event: wl_seat::Event,
            _: &(),
            _: &Connection,
            queue: &QueueHandle<Self>,
        ) {
            let wl_seat::Event::Capabilities {
                capabilities: WEnum::Value(caps),
            } = event
            else {
                return;
            };
            if caps.contains(wl_seat::Capability::Pointer) && state.pointer.is_none() {
                state.pointer = Some(seat.get_pointer(queue, ()));
            }
            if caps.contains(wl_seat::Capability::Keyboard) && state.keyboard.is_none() {
                state.keyboard = Some(seat.get_keyboard(queue, ()));
            }
        }
    }

    impl Dispatch<wl_pointer::WlPointer, ()> for State {
        fn event(
            state: &mut Self,
            _: &wl_pointer::WlPointer,
            event: wl_pointer::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            if let wl_pointer::Event::Button {
                serial,
                state: WEnum::Value(wl_pointer::ButtonState::Pressed),
                ..
            } = event
            {
                state.serial = serial;
            }
        }
    }

    impl Dispatch<wl_keyboard::WlKeyboard, ()> for State {
        fn event(
            state: &mut Self,
            _: &wl_keyboard::WlKeyboard,
            event: wl_keyboard::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            if let wl_keyboard::Event::Key {
                serial,
                state: WEnum::Value(wl_keyboard::KeyState::Pressed),
                ..
            } = event
            {
                state.serial = serial;
            }
        }
    }

    impl Dispatch<XdgActivationV1, ()> for State {
        fn event(
            _: &mut Self,
            _: &XdgActivationV1,
            _: xdg_activation_v1::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }
}
use activation::token as activation_token;
pub use activation::{stop as stop_watch_input, watch as watch_input};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn focus_prefers_the_browser_receiving_the_link() {
        use serde_json::json;
        let ids = ["brave-browser".to_owned()];
        let mut windows = vec![
            json!({"id":1,"app_id":"other","is_focused":true}),
            json!({"id":2,"app_id":"Brave-Browser","title":"A","focus_timestamp":{"secs":2}}),
            json!({"id":3,"app_id":"brave-browser","title":"B","focus_timestamp":{"secs":1}}),
        ];
        assert_eq!(browser_window(&windows[..1], &[], &ids), None);
        assert_eq!(browser_window(&windows, &windows, &ids), Some(2));
        let before = windows.clone();
        windows[2]["title"] = json!("New tab");
        assert_eq!(browser_window(&windows, &before, &ids), Some(3));
    }

    #[test]
    fn uninstall_only_removes_our_files_and_handlers() {
        let root = std::env::temp_dir().join(format!("lumus-uninstall-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let [home, config, data, runtime] =
            ["home", "config", "data", "runtime"].map(|name| root.join(name));
        let files = [
            home.join(".local/bin/lumus"),
            home.join(".local/bin/lumus-portal"),
            home.join(".local/bin/courseflow-portal"),
            config.join("systemd/user/timers.target.wants/courseflow-reminders.timer"),
            config.join("systemd/user/timers.target.wants/lumus-reminders.timer"),
            config.join("systemd/user/courseflow-reminders.timer"),
            config.join("systemd/user/courseflow-reminders.service"),
            config.join("systemd/user/lumus-reminders.timer"),
            config.join("systemd/user/lumus-reminders.service"),
            data.join("applications/io.lumus.Login.desktop"),
            data.join("applications/io.lumus.Desktop.desktop"),
            data.join("icons/hicolor/scalable/apps/io.lumus.Desktop.svg"),
            data.join("systemd/timers/stamp-lumus-reminders.timer"),
            data.join("systemd/timers/stamp-courseflow-reminders.timer"),
            runtime.join("lumus.sock"),
            runtime.join("lumus.lock"),
            runtime.join("courseflow.sock"),
            data.join("applications/io.courseflow.Login.desktop"),
            data.join("applications/io.courseflow.Desktop.desktop"),
            data.join("icons/hicolor/scalable/apps/io.courseflow.Desktop.svg"),
            config.join("courseflow/theme"),
            data.join("courseflow/portal-webview/session"),
            config.join("lumus/theme"),
            data.join("lumus/subdir/cache"),
        ];
        for file in &files {
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, "").unwrap();
        }
        let neighbours = [
            home.join(".local/bin/other"),
            config.join("systemd/user/other.timer"),
            data.join("applications/other.desktop"),
            runtime.join("other.sock"),
            data.join("lumus-backup"),
            config.join("other"),
        ];
        for path in &neighbours {
            fs::write(path, "keep").unwrap();
        }
        std::os::unix::fs::symlink(&home, data.join("lumus/link")).unwrap();
        let mime = config.join("mimeapps.list");
        fs::write(&mime, "[Default Applications]\nx-scheme-handler/lumus=io.lumus.Login.desktop;\nx-scheme-handler/courseflow=io.courseflow.Login.desktop;\nx-scheme-handler/moodlemobile=other.desktop;\n[Added Associations]\nx-scheme-handler/moodlemobile=other.desktop;io.lumus.Login.desktop;\n").unwrap();
        for _ in 0..2 {
            let mut errors = vec![];
            remove_files(&home, &config, &data, &runtime, &mut errors);
            assert!(errors.is_empty(), "{errors:?}");
            assert!(files.iter().all(|p| !p.exists()));
            assert!(!config.join("lumus").exists());
            assert!(!data.join("lumus").exists());
            for path in &neighbours {
                assert_eq!(fs::read_to_string(path).unwrap(), "keep");
            }
            assert_eq!(
                fs::read_to_string(&mime).unwrap(),
                "[Default Applications]\nx-scheme-handler/moodlemobile=other.desktop;\n[Added Associations]\nx-scheme-handler/moodlemobile=other.desktop;\n"
            );
        }
        fs::create_dir(home.join(".local/bin/lumus")).unwrap();
        fs::write(runtime.join("lumus.sock"), "").unwrap();
        let mut errors = vec![];
        remove_files(&home, &config, &data, &runtime, &mut errors);
        assert_eq!(errors.len(), 1);
        assert!(!runtime.join("lumus.sock").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn fit_key_migration() {
        assert_eq!(key(crate::SITES[0], true)[1], "io.courseflow.Login");
        assert_eq!(
            key(crate::SITES[0], false),
            [
                "application",
                "io.lumus.Login",
                "site",
                "https://courses.fit.hcmus.edu.vn"
            ]
        );
        assert_eq!(
            key(crate::SITES[1], false)[3],
            "https://courses.hcmus.edu.vn"
        );
    }

    #[test]
    fn login_error_maps_known_stderr_lines() {
        assert_eq!(login_error(TAKEN.as_bytes()), TAKEN);
        let multi = format!("Đang đăng nhập…\n  {LOGIN_TIMEOUT}  \n\n");
        assert_eq!(login_error(multi.as_bytes()), LOGIN_TIMEOUT);
        assert_eq!(
            login_error("Phiên đăng nhập đã hết hạn. Hãy đăng nhập lại.\n".as_bytes()),
            crate::shared::INVALID_TOKEN
        );
        assert_eq!(
            login_error(b"unexpected detail"),
            "Không đăng nhập được. Vui lòng thử lại."
        );
        assert_eq!(
            login_error(b"   \n"),
            "Không đăng nhập được. Vui lòng thử lại."
        );
    }

    #[test]
    fn wallet_error_follows_stderr() {
        let cases = [
            (
                "Cannot create an item in a locked collection",
                WALLET_LOCKED,
            ),
            ("secret-tool: Prompt dismissed.", WALLET_LOCKED),
            (
                "The name org.freedesktop.secrets was not provided by any .service files",
                WALLET_OFF,
            ),
            ("Cannot autolaunch D-Bus without X11", WALLET_OFF),
            ("something else", WALLET_ERROR),
            ("", WALLET_ERROR),
        ];
        for (stderr, want) in cases {
            assert_eq!(wallet_error(stderr.as_bytes()), want, "{stderr}");
        }
        let missing = std::io::Error::from(std::io::ErrorKind::NotFound);
        assert_eq!(spawn_error(missing), WALLET_MISSING);
        let denied = std::io::Error::from(std::io::ErrorKind::PermissionDenied);
        assert_eq!(spawn_error(denied), WALLET_ERROR);
        for known in [WALLET_MISSING, WALLET_OFF, WALLET_LOCKED] {
            assert_eq!(login_error(known.as_bytes()), known);
        }
    }

    #[test]
    fn wake_pipe_signals_and_drains_nonblocking() {
        let (rx, tx) = activation::wake_pipe().unwrap();
        activation::drain_wake(&rx);
        activation::signal_wake(&tx);
        activation::signal_wake(&tx);
        activation::drain_wake(&rx);
        activation::drain_wake(&rx);
    }
}
