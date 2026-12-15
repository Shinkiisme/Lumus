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

const APP: &str = "io.courseflow.Login";
fn key(site: Site) -> [&'static str; 4] {
    ["application", APP, "site", site.url]
}
const WALLET_ERROR: &str = "Không truy cập được Secret Service. Kiểm tra kho khóa và secret-tool.";
const REG_ERROR: &str = "Không đăng ký được liên kết đăng nhập cho tài khoản Linux này.";
const TAKEN: &str = "Liên kết đăng nhập đã thuộc ứng dụng khác. Đã dừng đăng nhập.";

pub fn saved(site: Site) -> Result<Option<String>> {
    let output = Command::new("/usr/bin/secret-tool")
        .arg("lookup")
        .args(key(site))
        .output()
        .map_err(|_| WALLET_ERROR)?;
    if output.status.code() == Some(1) && output.stderr.is_empty() && output.stdout.is_empty() {
        return Ok(None);
    }
    if !output.status.success() {
        return Err(WALLET_ERROR);
    }
    let value = String::from_utf8(output.stdout).map_err(|_| WALLET_ERROR)?;
    Ok(Some(value.trim().to_owned()))
}

pub fn logout(site: Site) -> Result<()> {
    let out = Command::new("/usr/bin/secret-tool")
        .arg("clear")
        .args(key(site))
        .output()
        .map_err(|_| WALLET_ERROR)?;
    if out.status.success()
        || (out.status.code() == Some(1) && out.stderr.is_empty() && saved(site)?.is_none())
    {
        Ok(())
    } else {
        Err(WALLET_ERROR)
    }
}

pub fn save(site: Site, token: &str) -> Result<()> {
    let mut child = Command::new("/usr/bin/secret-tool")
        .arg("store")
        .arg(format!("--label=CourseFlow ({})", site.name))
        .args(key(site))
        .stdin(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| WALLET_ERROR)?;
    let written = child
        .stdin
        .take()
        .ok_or(WALLET_ERROR)?
        .write_all(token.as_bytes());
    if !child.wait().is_ok_and(|status| status.success()) || written.is_err() {
        return Err(WALLET_ERROR);
    }
    Ok(())
}

// Claims the scheme only when no other app owns it.
fn register_handler(scheme: &str) -> Result<()> {
    let filename = format!("{APP}.desktop");
    let dir = glib::user_data_dir().join("applications");
    let path = dir.join(&filename);
    let current = gio::AppInfo::default_for_uri_scheme(scheme);
    if current.is_some_and(|info| info.id().as_deref() != Some(filename.as_str())) {
        return Err(TAKEN);
    }
    // Earlier versions registered only courseflow://.
    let old = format!(
        "[Desktop Entry]\nType=Application\nName=CourseFlow\nNoDisplay=true\nDBusActivatable=true\nExec=/usr/bin/gapplication launch {APP} %u\nMimeType=x-scheme-handler/courseflow;\n"
    );
    let entry = format!("{}x-scheme-handler/moodlemobile;\n", old.trim_end());
    match fs::read_to_string(&path) {
        Ok(found) if found == entry => (),
        Ok(found) if found == old => fs::write(&path, &entry).map_err(|_| REG_ERROR)?,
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
        return Err("Đã có phiên đăng nhập khác hoặc thiếu D-Bus.");
    }
    register_handler(site.scheme)?;
    let passport = fs::read_to_string("/proc/sys/kernel/random/uuid")
        .map_err(|_| "Không tạo được mã phiên.")?;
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
        "Đăng nhập trên Courses {} và cho phép mở CourseFlow. Chờ tối đa 3 phút…",
        site.name
    );
    open_url(&url)?;
    let timeout = main_loop.clone();
    let timer = glib::timeout_add_local_once(Duration::from_secs(180), move || timeout.quit());
    main_loop.run();
    let token = result
        .take()
        .ok_or("Hết thời gian chờ. Moodle chưa trả về phiên hợp lệ cho CourseFlow.")?;
    timer.remove();
    Ok(token)
}

pub fn notice_id(notice: &crate::reminders::Notice) -> String {
    notice.3.clone()
}

// The popup waits for a click in its own unit, so it outlives the oneshot reminder service.
pub fn notify(title: &str, body: &str, link: &str) -> Result<()> {
    const ERROR: &str = "Không gửi được thông báo hệ thống.";
    let mut child = Command::new("/usr/bin/systemd-run")
        .args(["--user", "--collect", "--quiet", "--pipe"])
        .args(["--expand-environment=no", "--"])
        .arg(std::env::current_exe().map_err(|_| ERROR)?)
        .args(["--popup", title, body, link])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|_| ERROR)?;
    let mut id = String::new();
    let read = BufReader::new(child.stdout.take().ok_or(ERROR)?).read_line(&mut id);
    match read {
        Ok(n) if n > 0 => Ok(()),
        _ => Err(ERROR),
    }
}

// Shows one popup, reports that it was sent, then opens the app if it gets clicked.
pub fn popup(title: &str, body: &str, link: &str) -> Result<()> {
    const ERROR: &str = "Không gửi được thông báo hệ thống.";
    let mut child = Command::new("/usr/bin/notify-send")
        .args(["-p", "-A", "default=Mở", "-a", "CourseFlow"])
        .args(["-i", "io.courseflow.Desktop"])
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
        // exec keeps the app inside this unit; a child would be killed when the unit ends.
        let _ = Command::new(std::env::current_exe().map_err(|_| ERROR)?)
            .args(["--open", link])
            .exec();
        return Err("Không mở được CourseFlow.");
    }
    Ok(())
}

pub fn config_dir() -> std::path::PathBuf {
    glib::user_config_dir().join("courseflow")
}
pub fn data_dir() -> std::path::PathBuf {
    gio::glib::user_data_dir().join("courseflow")
}

// The running window listens here, so a second launch hands over to it.
static LISTENER: OnceLock<UnixListener> = OnceLock::new();

// Some(link) shows that notification, or the list when the link is empty.
pub fn single_instance(open: Option<&str>) -> Result<bool> {
    let path = gio::glib::user_runtime_dir().join("courseflow.sock");
    if let Ok(mut running) = UnixStream::connect(&path) {
        let message = open.map(|link| format!("open {link}")).unwrap_or_default();
        if running.write_all(message.as_bytes()).is_ok() {
            if let Some(windows) = niri_windows()
                && let Some(id) = windows
                    .iter()
                    .find(|w| w["app_id"] == "io.courseflow.Desktop")
                    .and_then(|w| w["id"].as_u64())
            {
                focus_window(id);
            }
            return Ok(false);
        }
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
        let mut text = String::new();
        if stream.read_to_string(&mut text).is_ok() {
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

pub fn open_url(link: &str) -> Result<()> {
    let before = niri_windows();
    gio::AppInfo::launch_default_for_uri(link, Some(&crate::launch_context()))
        .map_err(|_| "Không mở được trình duyệt.")?;
    if let Some(before) = before
        && let Some((scheme, _)) = link.split_once(':')
        && let Some(app) = gio::AppInfo::default_for_uri_scheme(scheme)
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

pub fn connect(site: Site) -> Result<()> {
    // Each login gets its own GIO application and D-Bus registration.
    let exe = std::env::current_exe().map_err(|_| "Không tìm thấy CourseFlow.")?;
    if Command::new(exe)
        .args(["--login", site.key])
        .status()
        .is_ok_and(|s| s.success())
    {
        Ok(())
    } else {
        Err("Không đăng nhập được. Vui lòng thử lại.")
    }
}

fn remove_associations(path: &std::path::Path) -> std::io::Result<()> {
    let path = path.canonicalize()?;
    let contents = fs::read_to_string(&path)?;
    let mut updated = String::new();
    for line in contents.split_inclusive('\n') {
        if let Some((key, value)) = line.split_once('=')
            && matches!(
                key.trim(),
                "x-scheme-handler/courseflow" | "x-scheme-handler/moodlemobile"
            )
            && value
                .split(';')
                .any(|id| id.trim() == "io.courseflow.Login.desktop")
        {
            let others = value
                .split(';')
                .map(str::trim)
                .filter(|id| !id.is_empty() && *id != "io.courseflow.Login.desktop")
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
        config.join("systemd/user/courseflow-reminders.timer"),
        config.join("systemd/user/courseflow-reminders.service"),
        home.join(".local/bin/courseflow-poc"),
        home.join(".local/bin/courseflow-portal"),
        data.join("applications/io.courseflow.Desktop.desktop"),
        data.join("applications/io.courseflow.Login.desktop"),
        data.join("icons/hicolor/scalable/apps/io.courseflow.Desktop.svg"),
        runtime.join("courseflow.sock"),
    ] {
        if !path.is_absolute()
            || fs::remove_file(&path).is_err_and(|e| e.kind() != std::io::ErrorKind::NotFound)
        {
            errors.push(format!("Không xoá được {}.", path.display()));
        }
    }
    crate::remove_user_dirs(&config.join("courseflow"), &data.join("courseflow"), errors);
}

pub fn uninstall() -> Vec<String> {
    let mut errors = vec![];
    let config = glib::user_config_dir();
    let systemctl = |args: &[&str]| Command::new("systemctl").arg("--user").args(args).output();
    for (unit, result) in [
        (
            "courseflow-reminders.timer",
            systemctl(&["disable", "--now", "courseflow-reminders.timer"]),
        ),
        (
            "courseflow-reminders.service",
            systemctl(&["stop", "courseflow-reminders.service"]),
        ),
    ] {
        if !result.is_ok_and(|r| r.status.success())
            && !matches!(
                config.join("systemd/user").join(unit).try_exists(),
                Ok(false)
            )
        {
            errors.push(format!("Không dừng được {unit}."));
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
        errors.push("Không tải lại được cấu hình systemd.".into());
    }
    if !Command::new("/usr/bin/secret-tool")
        .args(["clear", "application", APP])
        .output()
        .is_ok_and(|r| r.status.success() || (r.status.code() == Some(1) && r.stderr.is_empty()))
    {
        errors.push("Không xoá được đăng nhập Courses.".into());
    }
    errors
}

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
        let root =
            std::env::temp_dir().join(format!("courseflow-uninstall-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let [home, config, data, runtime] =
            ["home", "config", "data", "runtime"].map(|name| root.join(name));
        let files = [
            home.join(".local/bin/courseflow-poc"),
            home.join(".local/bin/courseflow-portal"),
            config.join("systemd/user/courseflow-reminders.timer"),
            config.join("systemd/user/courseflow-reminders.service"),
            data.join("applications/io.courseflow.Login.desktop"),
            data.join("applications/io.courseflow.Desktop.desktop"),
            data.join("icons/hicolor/scalable/apps/io.courseflow.Desktop.svg"),
            runtime.join("courseflow.sock"),
            config.join("courseflow/theme"),
            data.join("courseflow/subdir/cache"),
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
            data.join("courseflow-backup"),
            config.join("other"),
        ];
        for path in &neighbours {
            fs::write(path, "keep").unwrap();
        }
        std::os::unix::fs::symlink(&home, data.join("courseflow/link")).unwrap();
        let mime = config.join("mimeapps.list");
        fs::write(&mime, "[Default Applications]\nx-scheme-handler/courseflow=io.courseflow.Login.desktop;\nx-scheme-handler/moodlemobile=other.desktop;\n[Added Associations]\nx-scheme-handler/moodlemobile=other.desktop;io.courseflow.Login.desktop;\n").unwrap();
        for _ in 0..2 {
            let mut errors = vec![];
            remove_files(&home, &config, &data, &runtime, &mut errors);
            assert!(errors.is_empty(), "{errors:?}");
            assert!(files.iter().all(|p| !p.exists()));
            assert!(!config.join("courseflow").exists());
            assert!(!data.join("courseflow").exists());
            for path in &neighbours {
                assert_eq!(fs::read_to_string(path).unwrap(), "keep");
            }
            assert_eq!(
                fs::read_to_string(&mime).unwrap(),
                "[Default Applications]\nx-scheme-handler/moodlemobile=other.desktop;\n[Added Associations]\nx-scheme-handler/moodlemobile=other.desktop;\n"
            );
        }
        fs::create_dir(home.join(".local/bin/courseflow-poc")).unwrap();
        fs::write(runtime.join("courseflow.sock"), "").unwrap();
        let mut errors = vec![];
        remove_files(&home, &config, &data, &runtime, &mut errors);
        assert_eq!(errors.len(), 1);
        assert!(!runtime.join("courseflow.sock").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn fit_key_is_unchanged() {
        assert_eq!(
            key(crate::SITES[0]),
            [
                "application",
                "io.courseflow.Login",
                "site",
                "https://courses.fit.hcmus.edu.vn"
            ]
        );
        assert_eq!(key(crate::SITES[1])[3], "https://courses.hcmus.edu.vn");
    }
}
