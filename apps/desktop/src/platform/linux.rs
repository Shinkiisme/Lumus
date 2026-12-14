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
    gio::AppInfo::launch_default_for_uri(&url, Some(&crate::launch_context()))
        .map_err(|_| "Không mở được trình duyệt.")?;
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
            focus_window();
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
fn focus_window() {
    let Ok(out) = Command::new("niri")
        .args(["msg", "--json", "windows"])
        .output()
    else {
        return;
    };
    let windows: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap_or_default();
    let id = windows
        .as_array()
        .into_iter()
        .flatten()
        .find(|w| w["app_id"] == "io.courseflow.Desktop")
        .and_then(|w| w["id"].as_u64());
    if let Some(id) = id {
        let _ = Command::new("niri")
            .args(["msg", "action", "focus-window", "--id", &id.to_string()])
            .status();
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
    gio::AppInfo::launch_default_for_uri(link, Some(&crate::launch_context()))
        .map_err(|_| "Không mở được trình duyệt.")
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
#[cfg(test)]
mod tests {
    use super::*;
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
