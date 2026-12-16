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
const WALLET_ERROR: &str = "Không truy cập được Secret Service. Kiểm tra kho khóa và secret-tool.";
const REG_ERROR: &str = "Không đăng ký được liên kết đăng nhập cho tài khoản Linux này.";
const TAKEN: &str = "Liên kết đăng nhập đã thuộc ứng dụng khác. Đã dừng đăng nhập.";

pub fn read_login(site: Site, legacy: bool) -> Result<Option<String>> {
    let output = Command::new("/usr/bin/secret-tool")
        .arg("lookup")
        .args(key(site, legacy))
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

pub fn clear_login(site: Site, legacy: bool) -> Result<()> {
    let out = Command::new("/usr/bin/secret-tool")
        .arg("clear")
        .args(key(site, legacy))
        .output()
        .map_err(|_| WALLET_ERROR)?;
    if out.status.success()
        || (out.status.code() == Some(1)
            && out.stderr.is_empty()
            && read_login(site, legacy)?.is_none())
    {
        Ok(())
    } else {
        Err(WALLET_ERROR)
    }
}

pub fn save(site: Site, token: &str) -> Result<()> {
    let mut child = Command::new("/usr/bin/secret-tool")
        .arg("store")
        .arg(format!("--label=Lumus ({})", site.name))
        .args(key(site, false))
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
    if current.is_some_and(|info| {
        info.id().as_deref() != Some(filename.as_str())
            && info.id().as_deref() != Some("io.courseflow.Login.desktop")
    }) {
        return Err(TAKEN);
    }
    let entry = format!(
        "[Desktop Entry]\nType=Application\nName=Lumus\nNoDisplay=true\nDBusActivatable=true\nExec=/usr/bin/gapplication launch {APP} %u\nMimeType=x-scheme-handler/lumus;x-scheme-handler/moodlemobile;\n"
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
        "Đăng nhập trên Courses {} và cho phép mở Lumus. Chờ tối đa 3 phút…",
        site.name
    );
    open_url(&url)?;
    let timeout = main_loop.clone();
    let timer = glib::timeout_add_local_once(Duration::from_secs(180), move || timeout.quit());
    main_loop.run();
    let token = result
        .take()
        .ok_or("Hết thời gian chờ. Moodle chưa trả về phiên hợp lệ cho Lumus.")?;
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
        // exec keeps the app inside this unit; a child would be killed when the unit ends.
        let _ = Command::new(std::env::current_exe().map_err(|_| ERROR)?)
            .args(["--open", link])
            .exec();
        return Err("Không mở được Lumus.");
    }
    Ok(())
}

pub fn config_dir() -> std::path::PathBuf {
    glib::user_config_dir().join("lumus")
}
pub fn data_dir() -> std::path::PathBuf {
    gio::glib::user_data_dir().join("lumus")
}

// The running window listens here, so a second launch hands over to it.
static LISTENER: OnceLock<UnixListener> = OnceLock::new();

// Some(link) shows that notification, or the list when the link is empty.
pub fn single_instance(open: Option<&str>) -> Result<bool> {
    let path = gio::glib::user_runtime_dir().join("lumus.sock");
    if let Ok(mut running) = UnixStream::connect(&path) {
        let message = open.map(|link| format!("open {link}")).unwrap_or_default();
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

// Opens the link or file, then brings the app that took it to the front.
fn open_with(uri: &str, app: Option<gio::AppInfo>) -> Result<()> {
    let before = niri_windows();
    let context = crate::launch_context();
    if let Some(token) = activation_token() {
        context.setenv("XDG_ACTIVATION_TOKEN", token);
    }
    gio::AppInfo::launch_default_for_uri(uri, Some(&context))
        .map_err(|_| "Không mở được tệp hoặc liên kết.")?;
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
    let app = link
        .split_once(':')
        .and_then(|(scheme, _)| gio::AppInfo::default_for_uri_scheme(scheme));
    open_with(link, app)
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

pub fn connect(site: Site) -> Result<()> {
    // Each login gets its own GIO application and D-Bus registration.
    let exe = std::env::current_exe().map_err(|_| "Không tìm thấy Lumus.")?;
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
        data.join("applications/io.lumus.Desktop.desktop"),
        data.join("applications/io.lumus.Login.desktop"),
        data.join("icons/hicolor/scalable/apps/io.lumus.Desktop.svg"),
        runtime.join("lumus.sock"),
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
        errors.push("Không gỡ được liên kết tương thích MCP.".into());
    }
    crate::remove_user_dirs(&config.join("lumus"), &data.join("lumus"), errors);
}

fn systemctl(args: &[&str]) -> std::io::Result<std::process::Output> {
    Command::new("systemctl").arg("--user").args(args).output()
}

fn retire_reminders(prefix: &str) -> Result<()> {
    const ERROR: &str = "Không dừng được lịch nhắc nền trong systemd.";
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
        errors.push("Không tải lại được cấu hình systemd.".into());
    }
    for service in [APP, "io.courseflow.Login"] {
        if !Command::new("/usr/bin/secret-tool")
            .args(["clear", "application", service])
            .output()
            .is_ok_and(|r| {
                r.status.success() || (r.status.code() == Some(1) && r.stderr.is_empty())
            })
        {
            errors.push("Không xoá được đăng nhập Courses.".into());
        }
    }
    crate::verify_logout(&mut errors);
    errors
}

// GNOME and KDE raise the browser only with a token from our window that names a recent
// click or key press in it, and winit keeps its own, so watch the same input on a second queue.
mod activation {
    use std::sync::{
        OnceLock,
        atomic::{AtomicU32, Ordering},
    };
    use wayland_backend::sys::client::{Backend, ObjectId};
    use wayland_client::{
        Connection, Dispatch, Proxy, QueueHandle, WEnum,
        protocol::{wl_keyboard, wl_pointer, wl_registry, wl_seat, wl_surface::WlSurface},
    };
    use wayland_protocols::xdg::activation::v1::client::{
        xdg_activation_token_v1::{self, XdgActivationTokenV1},
        xdg_activation_v1::{self, XdgActivationV1},
    };

    struct Window {
        conn: Connection,
        surface: WlSurface,
        seat: wl_seat::WlSeat,
        activation: XdgActivationV1,
    }
    static WINDOW: OnceLock<Window> = OnceLock::new();
    static SERIAL: AtomicU32 = AtomicU32::new(0);

    #[derive(Default)]
    struct Input {
        seat: Option<wl_seat::WlSeat>,
        activation: Option<XdgActivationV1>,
        pointer: Option<wl_pointer::WlPointer>,
        keyboard: Option<wl_keyboard::WlKeyboard>,
    }

    pub fn watch(window: &dyn iced::window::Window) {
        use iced::window::raw_window_handle::{RawDisplayHandle, RawWindowHandle};
        let (Ok(display), Ok(handle)) = (window.display_handle(), window.window_handle()) else {
            return;
        };
        let (RawDisplayHandle::Wayland(display), RawWindowHandle::Wayland(handle)) =
            (display.as_raw(), handle.as_raw())
        else {
            return;
        };
        // SAFETY: winit keeps the display and surface until the window closes, which ends the app.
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
        let mut input = Input::default();
        conn.display().get_registry(&queue.handle(), ());
        if queue.roundtrip(&mut input).is_err() {
            return;
        }
        let (Some(seat), Some(activation)) = (input.seat.clone(), input.activation.clone()) else {
            return;
        };
        if WINDOW
            .set(Window {
                conn,
                surface,
                seat,
                activation,
            })
            .is_ok()
        {
            std::thread::spawn(move || while queue.blocking_dispatch(&mut input).is_ok() {});
        }
    }

    pub fn token() -> Option<String> {
        let window = WINDOW.get()?;
        let mut queue = window.conn.new_event_queue();
        let request = window.activation.get_activation_token(&queue.handle(), ());
        match SERIAL.load(Ordering::Relaxed) {
            0 => {}
            serial => request.set_serial(serial, &window.seat),
        }
        request.set_surface(&window.surface);
        request.commit();
        let mut token = Token(None);
        let done = queue.roundtrip(&mut token);
        request.destroy();
        done.ok().and(token.0)
    }

    struct Token(Option<String>);

    impl Dispatch<XdgActivationTokenV1, ()> for Token {
        fn event(
            token: &mut Self,
            _: &XdgActivationTokenV1,
            event: xdg_activation_token_v1::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            if let xdg_activation_token_v1::Event::Done { token: value } = event {
                token.0 = Some(value);
            }
        }
    }

    impl Dispatch<wl_registry::WlRegistry, ()> for Input {
        fn event(
            input: &mut Self,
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
                "wl_seat" if input.seat.is_none() => {
                    input.seat = Some(registry.bind(name, version.min(5), queue, ()));
                }
                "xdg_activation_v1" => {
                    input.activation = Some(registry.bind(name, 1, queue, ()));
                }
                _ => {}
            }
        }
    }

    impl Dispatch<wl_seat::WlSeat, ()> for Input {
        fn event(
            input: &mut Self,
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
            if caps.contains(wl_seat::Capability::Pointer) && input.pointer.is_none() {
                input.pointer = Some(seat.get_pointer(queue, ()));
            }
            if caps.contains(wl_seat::Capability::Keyboard) && input.keyboard.is_none() {
                input.keyboard = Some(seat.get_keyboard(queue, ()));
            }
        }
    }

    impl Dispatch<wl_pointer::WlPointer, ()> for Input {
        fn event(
            _: &mut Self,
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
                SERIAL.store(serial, Ordering::Relaxed);
            }
        }
    }

    impl Dispatch<wl_keyboard::WlKeyboard, ()> for Input {
        fn event(
            _: &mut Self,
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
                SERIAL.store(serial, Ordering::Relaxed);
            }
        }
    }

    impl Dispatch<XdgActivationV1, ()> for Input {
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
pub use activation::watch as watch_input;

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
            config.join("systemd/user/timers.target.wants/courseflow-reminders.timer"),
            config.join("systemd/user/timers.target.wants/lumus-reminders.timer"),
            config.join("systemd/user/courseflow-reminders.timer"),
            config.join("systemd/user/courseflow-reminders.service"),
            config.join("systemd/user/lumus-reminders.timer"),
            config.join("systemd/user/lumus-reminders.service"),
            data.join("applications/io.lumus.Login.desktop"),
            data.join("applications/io.lumus.Desktop.desktop"),
            data.join("icons/hicolor/scalable/apps/io.lumus.Desktop.svg"),
            runtime.join("lumus.sock"),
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
}
