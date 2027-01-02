pub use crate::login::{logout, saved};
use crate::{Result, SITES, Site};

use block2::{DynBlock, RcBlock};
use core_foundation::{
    base::TCFType,
    string::{CFString, CFStringRef},
    url::{CFURL, CFURLRef},
};
use objc2::{
    AllocAnyThread, define_class, msg_send,
    rc::{Retained, autoreleasepool},
    runtime::{AnyObject, Bool, NSObject, NSObjectProtocol, ProtocolObject},
};
use objc2_app_kit::NSWorkspace;
use objc2_foundation::{
    NSArray, NSBundle, NSData, NSDictionary, NSError, NSHomeDirectory, NSSize, NSString, ns_string,
};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNAuthorizationStatus, UNMutableNotificationContent, UNNotification,
    UNNotificationPresentationOptions, UNNotificationRequest, UNNotificationResponse,
    UNNotificationSettings, UNNotificationSound, UNUserNotificationCenter,
    UNUserNotificationCenterDelegate,
};
use std::{
    fs,
    io::{Read, Write},
    os::unix::net::{UnixListener, UnixStream},
    path::{Path, PathBuf},
    process::Command,
    sync::{Mutex, OnceLock, mpsc},
    time::{Duration, Instant},
};

const SERVICE: &str = "io.lumus.Login";
const HELPER: &str = "io.lumus.Login";
const APP: &str = "io.lumus.Desktop";
const AGENT: &str = "io.lumus.reminders";
const WALLET_ERROR: &str =
    "Lumus chưa dùng được Keychain của máy. Mở lại Lumus và bấm cho phép khi macOS hỏi.";
const REG_ERROR: &str =
    "Lumus chưa thiết lập được cách nhận kết quả đăng nhập từ trình duyệt. Hãy thử đăng nhập lại.";
const TAKEN: &str = "Một ứng dụng khác đang giữ liên kết đăng nhập nên Lumus chưa đăng nhập được. Tắt hoặc gỡ ứng dụng đó rồi thử lại.";
const NOT_FOUND: i32 = -25300; // errSecItemNotFound

const WEB: &str = "io.lumus.CoursesWeb";
pub fn read_web(site: Site) -> Result<Option<String>> {
    read_secret(site, WEB)
}
pub fn clear_web(site: Site) -> Result<()> {
    clear_secret(site, WEB)
}
pub fn save_web(site: Site, secret: &str) -> Result<()> {
    security_framework::passwords::set_generic_password(WEB, site.url, secret.as_bytes())
        .map_err(|_| WALLET_ERROR)
}

pub fn read_login(site: Site, legacy: bool) -> Result<Option<String>> {
    read_secret(
        site,
        if legacy {
            "io.courseflow.Login"
        } else {
            SERVICE
        },
    )
}
fn read_secret(site: Site, service: &str) -> Result<Option<String>> {
    match security_framework::passwords::get_generic_password(service, site.url) {
        Ok(bytes) => String::from_utf8(bytes).map(Some).map_err(|_| WALLET_ERROR),
        Err(e) if e.code() == NOT_FOUND => Ok(None),
        Err(_) => Err(WALLET_ERROR),
    }
}

pub fn clear_login(site: Site, legacy: bool) -> Result<()> {
    clear_secret(
        site,
        if legacy {
            "io.courseflow.Login"
        } else {
            SERVICE
        },
    )
}
fn clear_secret(site: Site, service: &str) -> Result<()> {
    match security_framework::passwords::delete_generic_password(service, site.url) {
        Err(e) if e.code() != NOT_FOUND => Err(WALLET_ERROR),
        _ => Ok(()),
    }
}

pub fn save(site: Site, token: &str) -> Result<()> {
    security_framework::passwords::set_generic_password(SERVICE, site.url, token.as_bytes())
        .map_err(|_| WALLET_ERROR)
}

pub fn forget() -> Vec<String> {
    let mut errors = vec![];
    for site in SITES {
        if logout(site).is_err() {
            errors.push(format!("Không xoá được đăng nhập {}.", site.name));
        }
    }
    if clear_web(crate::agenda::CLASSROOM).is_err() {
        errors.push("Không xoá được đăng nhập Google Classroom.".into());
    }
    if logout(crate::ui::gcal::ACCOUNT).is_err() {
        errors.push("Không xoá được đăng nhập Google Calendar.".into());
    }
    crate::remove_user_dirs(&config_dir(), &data_dir(), &mut errors);
    crate::verify_logout(&mut errors);
    errors
}

fn home() -> PathBuf {
    PathBuf::from(NSHomeDirectory().to_string())
}
// macOS keeps settings and data of an app in one folder.
pub fn config_dir() -> PathBuf {
    home().join("Library/Application Support/Lumus")
}
pub fn data_dir() -> PathBuf {
    config_dir()
}

// Lumus.app when this program runs from inside one.
pub(crate) fn bundle() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let app = exe.parent()?.parent()?.parent()?;
    (exe.parent()?.ends_with("Contents/MacOS")
        && app.extension().is_some_and(|e| e == "app")
        // A quarantined copy runs from a random read-only folder that disappears.
        && !exe.to_string_lossy().contains("/AppTranslocation/"))
    .then(|| app.to_owned())
}

#[link(name = "CoreServices", kind = "framework")]
unsafe extern "C" {
    fn LSRegisterURL(url: CFURLRef, update: u8) -> i32;
    fn LSCopyDefaultHandlerForURLScheme(scheme: CFStringRef) -> CFStringRef;
    fn LSSetDefaultHandlerForURLScheme(scheme: CFStringRef, bundle: CFStringRef) -> i32;
}

// Claims the scheme for the login helper only when no other app owns it.
fn register_handler(helper: &Path, scheme: &str) -> Result<()> {
    let url = CFURL::from_path(helper, true).ok_or(REG_ERROR)?;
    if unsafe { LSRegisterURL(url.as_concrete_TypeRef(), 1) } != 0 {
        return Err(REG_ERROR);
    }
    let scheme = CFString::new(scheme);
    let current = unsafe { LSCopyDefaultHandlerForURLScheme(scheme.as_concrete_TypeRef()) };
    if !current.is_null() {
        let current = unsafe { CFString::wrap_under_create_rule(current) }.to_string();
        if current.eq_ignore_ascii_case(HELPER) {
            return Ok(());
        }
        if !current.eq_ignore_ascii_case("io.courseflow.Login") {
            return Err(TAKEN);
        }
    }
    let id = CFString::new(HELPER);
    match unsafe {
        LSSetDefaultHandlerForURLScheme(scheme.as_concrete_TypeRef(), id.as_concrete_TypeRef())
    } {
        0 => Ok(()),
        _ => Err(REG_ERROR),
    }
}

fn socket_dir() -> PathBuf {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    let mut buf = [0u8; 1024];
    let len = unsafe {
        libc::confstr(
            libc::_CS_DARWIN_USER_TEMP_DIR,
            buf.as_mut_ptr().cast(),
            buf.len(),
        )
    };
    let dir = if len > 1
        && len <= buf.len()
        && let Ok(base) = std::str::from_utf8(&buf[..len - 1])
        && !base.is_empty()
    {
        PathBuf::from(base).join("io.lumus")
    } else {
        data_dir()
    };
    if !dir.exists() {
        let _ = fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&dir);
    } else if let Ok(meta) = fs::symlink_metadata(&dir)
        && meta.is_dir()
        && (meta.permissions().mode() & 0o077) != 0
    {
        let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
    }
    dir
}

fn same_uid(stream: &UnixStream) -> bool {
    use std::os::fd::AsRawFd;
    let (mut uid, mut gid) = (libc::uid_t::MAX, libc::gid_t::MAX);
    unsafe {
        libc::getpeereid(stream.as_raw_fd(), &mut uid, &mut gid) == 0 && uid == libc::geteuid()
    }
}

// The helper app receives the link from the browser and passes it on through this socket.
fn login_socket() -> PathBuf {
    socket_dir().join("login.sock")
}

pub fn browser(site: Site) -> Result<String> {
    let helper = bundle()
        .ok_or("Mở Lumus từ thư mục Applications để đăng nhập.")?
        .join("Contents/Helpers/Lumus Login.app");
    if !helper.is_dir() {
        return Err("Thiếu Lumus Login.app. Cài lại Lumus.");
    }
    register_handler(&helper, site.scheme)?;
    let path = login_socket();
    if UnixStream::connect(&path).is_ok() {
        return Err(
            "Chưa bắt đầu được đăng nhập, có thể vì một lần đăng nhập khác đang chờ. Đóng nó hoặc đợi tối đa 3 phút rồi thử lại.",
        );
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|_| REG_ERROR)?;
    }
    let _ = fs::remove_file(&path);
    let listener = UnixListener::bind(&path).map_err(|_| REG_ERROR)?;
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).map_err(|_| "Chưa bắt đầu được đăng nhập. Hãy thử lại.")?;
    let passport = format!("{:032x}", u128::from_le_bytes(bytes));
    // Moodle launch.php defines the response identifier as MD5(wwwroot + passport).
    let expected = format!("{:x}", md5::compute(format!("{}{passport}", site.url)));
    let url = format!(
        "{}/admin/tool/mobile/launch.php?service=moodle_mobile_app&passport={passport}&urlscheme={}",
        site.url, site.scheme
    );
    println!(
        "Đăng nhập trên Courses {} và cho phép mở Lumus. Chờ tối đa 3 phút…",
        site.name
    );
    let (send, links) = mpsc::channel();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            if !same_uid(&stream) {
                continue;
            }
            let mut text = String::new();
            let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
            if (&mut stream).take(8192).read_to_string(&mut text).is_ok()
                && send.send(text).is_err()
            {
                break;
            }
        }
    });
    let result = open_url(&url).and_then(|()| {
        let deadline = Instant::now() + Duration::from_secs(180);
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let link = links
                .recv_timeout(left)
                .map_err(|_| "Chờ 3 phút mà chưa đăng nhập xong. Hãy đăng nhập lại và bấm cho phép mở Lumus khi trình duyệt hỏi.")?;
            if let Some(token) = crate::login::callback(link.trim(), site.scheme, &expected) {
                return Ok(token);
            }
        }
    });
    // Wakes the accepting thread, so it sees the closed channel and ends.
    let _ = UnixStream::connect(&path);
    let _ = fs::remove_file(&path);
    result
}

pub fn connect(site: Site) -> Result<()> {
    crate::authenticated(site, "--login")
}

pub fn notice_id(notice: &crate::reminders::Notice) -> String {
    notice.3.clone()
}

fn wait<T>(receive: &mpsc::Receiver<T>) -> Option<T> {
    receive.recv_timeout(Duration::from_secs(15)).ok()
}

fn authorization_status(center: &UNUserNotificationCenter) -> Option<UNAuthorizationStatus> {
    let (send, receive) = mpsc::channel();
    let done = RcBlock::new(move |settings: std::ptr::NonNull<UNNotificationSettings>| {
        let status = unsafe { settings.as_ref() }.authorizationStatus();
        let _ = send.send(status);
    });
    center.getNotificationSettingsWithCompletionHandler(&done);
    wait(&receive)
}

fn allowed(center: &UNUserNotificationCenter) -> bool {
    let (send, receive) = mpsc::channel();
    let done = RcBlock::new(move |granted: Bool, _: *mut NSError| {
        let _ = send.send(granted.as_bool());
    });
    center.requestAuthorizationWithOptions_completionHandler(
        UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound,
        &done,
    );
    wait(&receive).unwrap_or(false)
}

pub fn notify(title: &str, body: &str, link: &str) -> Result<()> {
    const ERROR: &str =
        "Chưa gửi được thông báo lên màn hình. Kiểm tra thông báo của máy đã bật chưa.";
    // A program outside an app bundle cannot use the notification center.
    if NSBundle::mainBundle().bundleIdentifier().is_none() {
        let script = "on run argv\ndisplay notification (item 2 of argv) with title (item 1 of argv)\nend run";
        let ok = Command::new("/usr/bin/osascript")
            .args(["-e", script, title, body])
            .output()
            .is_ok_and(|o| o.status.success());
        return if ok { Ok(()) } else { Err(ERROR) };
    }
    autoreleasepool(|_| {
        let center = UNUserNotificationCenter::currentNotificationCenter();
        if authorization_status(&center).is_some_and(|s| s.0 == UNAuthorizationStatus::Denied.0) {
            crate::shared::errlog::write(
                "Lumus chưa được phép gửi thông báo. Bật trong Cài đặt hệ thống, mục Thông báo.",
            );
            return Ok(());
        }
        if !allowed(&center) {
            if authorization_status(&center).is_some_and(|s| s.0 == UNAuthorizationStatus::Denied.0)
            {
                eprintln!(
                    "Lumus chưa được phép gửi thông báo. Bật trong Cài đặt hệ thống, mục Thông báo."
                );
                return Ok(());
            }
            return Err(
                "Lumus chưa được phép gửi thông báo. Bật trong Cài đặt hệ thống, mục Thông báo.",
            );
        }
        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str(title));
        content.setBody(&NSString::from_str(body));
        content.setSound(Some(&UNNotificationSound::defaultSound()));
        let info = NSDictionary::from_slices(&[ns_string!("link")], &[&*NSString::from_str(link)]);
        // SAFETY: the dictionary holds only strings, which notifications can store.
        unsafe { content.setUserInfo(Retained::cast_unchecked::<NSDictionary>(info).as_ref()) };
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let id = NSString::from_str(&format!("lumus-{nanos}"));
        let request =
            UNNotificationRequest::requestWithIdentifier_content_trigger(&id, &content, None);
        let (send, receive) = mpsc::channel();
        let done = RcBlock::new(move |error: *mut NSError| {
            let _ = send.send(error.is_null());
        });
        center.addNotificationRequest_withCompletionHandler(&request, Some(&done));
        match wait(&receive) {
            Some(true) => Ok(()),
            _ => Err(ERROR),
        }
    })
}

// Links from the notification list and from a second launch reach the window here.
type Event = Option<String>;
type Events = (mpsc::Sender<Event>, Mutex<Option<mpsc::Receiver<Event>>>);
static EVENTS: OnceLock<Events> = OnceLock::new();
fn events() -> &'static Events {
    EVENTS.get_or_init(|| {
        let (send, receive) = mpsc::channel();
        (send, Mutex::new(Some(receive)))
    })
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements and this class does not implement Drop.
    #[unsafe(super(NSObject))]
    #[name = "LumusNotices"]
    struct Notices;

    unsafe impl NSObjectProtocol for Notices {}

    unsafe impl UNUserNotificationCenterDelegate for Notices {
        // Banners also show while the window is in front.
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn will_present(
            &self,
            _center: &UNUserNotificationCenter,
            _notification: &UNNotification,
            done: &DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
        ) {
            done.call((UNNotificationPresentationOptions::Banner
                | UNNotificationPresentationOptions::List
                | UNNotificationPresentationOptions::Sound,));
        }

        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn did_receive(
            &self,
            _center: &UNUserNotificationCenter,
            response: &UNNotificationResponse,
            done: &DynBlock<dyn Fn()>,
        ) {
            let info = response.notification().request().content().userInfo();
            let link: Option<Retained<AnyObject>> =
                unsafe { msg_send![&info, objectForKey: ns_string!("link")] };
            let link = link
                .and_then(|l| l.downcast::<NSString>().ok())
                .map(|l| l.to_string())
                .unwrap_or_default();
            let _ = events().0.send(Some(link));
            done.call(());
        }
    }
);

// Runs once when the window opens, before the notification that launched it is delivered.
pub fn prepare() {
    if NSBundle::mainBundle().bundleIdentifier().is_none() {
        return;
    }
    let notices: Retained<Notices> = unsafe { msg_send![Notices::alloc(), init] };
    let center = UNUserNotificationCenter::currentNotificationCenter();
    center.setDelegate(Some(ProtocolObject::from_ref(&*notices)));
    // The center keeps only a weak reference.
    std::mem::forget(notices);
}

pub fn ask_notifications() {
    if NSBundle::mainBundle().bundleIdentifier().is_none() {
        return;
    }
    std::thread::spawn(move || {
        allowed(&UNUserNotificationCenter::currentNotificationCenter());
    });
}

static LISTENER: OnceLock<UnixListener> = OnceLock::new();
static INSTANCE_LOCK: OnceLock<fs::File> = OnceLock::new();
fn app_socket() -> PathBuf {
    socket_dir().join("lumus.sock")
}

// Some(link) shows that notification, or the list when the link is empty.
pub fn single_instance(open: Option<&str>) -> Result<bool> {
    let dir = socket_dir();
    let path = app_socket();
    let lock_path = dir.join("lumus.lock");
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
    for _ in 0..100 {
        if let Ok(mut running) = UnixStream::connect(&path) {
            let _ = running.set_write_timeout(Some(Duration::from_secs(2)));
            if running.write_all(message.as_bytes()).is_ok() {
                return Ok(false);
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    // Allow a slow first launch to bind, but recover if its socket stays unreachable.
    let _ = fs::remove_file(&path);
    if let Ok(listener) = UnixListener::bind(&path) {
        let _ = LISTENER.set(listener);
    }
    Ok(true)
}

pub fn listen(mut send: impl FnMut(Option<String>)) {
    let Some(receive) = events().1.lock().ok().and_then(|mut r| r.take()) else {
        return;
    };
    if let Some(listener) = LISTENER.get() {
        let forward = events().0.clone();
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                if !same_uid(&stream) {
                    continue;
                }
                let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                let mut text = String::new();
                if (&mut stream).take(4096).read_to_string(&mut text).is_ok() {
                    let _ = forward.send(text.strip_prefix("open ").map(str::to_string));
                }
            }
        });
    }
    for link in receive {
        send(link);
    }
}

pub fn motion_allowed() -> bool {
    !NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

// macOS lets the browser opened from the focused window come forward on its own.
pub fn watch_input(_: &dyn iced::window::Window) {}
pub fn stop_watch_input() {}

pub fn open_url(link: &str) -> Result<()> {
    // `open` also starts programs and files, so only web links go through.
    if !(link.starts_with("https://") || link.starts_with("http://")) {
        return Err("Không mở được liên kết này.");
    }
    match Command::new("/usr/bin/open").args(["--", link]).status() {
        Ok(s) if s.success() => Ok(()),
        _ => Err("Chưa mở được trình duyệt. Kiểm tra máy đã có trình duyệt mặc định chưa."),
    }
}

fn agent_file() -> PathBuf {
    home().join(format!("Library/LaunchAgents/{AGENT}.plist"))
}
fn launchctl(args: &[&str]) -> bool {
    Command::new("/bin/launchctl")
        .args(args)
        .output()
        .is_ok_and(|o| o.status.success())
}
fn domain() -> String {
    format!("gui/{}", unsafe { libc::getuid() })
}

fn agent_plist(exe: &str) -> String {
    let exe = exe
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>Label</key>
	<string>{AGENT}</string>
	<key>ProgramArguments</key>
	<array>
		<string>{exe}</string>
		<string>--remind</string>
	</array>
	<key>StartInterval</key>
	<integer>300</integer>
	<key>RunAtLoad</key>
	<true/>
	<key>ProcessType</key>
	<string>Background</string>
	<key>LowPriorityIO</key>
	<true/>
</dict>
</plist>
"#
    )
}

fn stop_agent(label: &str) -> bool {
    if launchctl(&["print", label]) {
        launchctl(&["bootout", label]);
        for _ in 0..20 {
            if !launchctl(&["print", label]) {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    !launchctl(&["print", label]) && launchctl(&["print", &domain()])
}

// Checks deadlines every five minutes while the user is logged in, like the Linux timer.
pub fn maintain() -> Result<()> {
    const ERROR: &str = "Chưa bật được lịch nhắc hạn chạy nền của Lumus.";
    if bundle().is_none() {
        return Ok(());
    }
    let exe = std::env::current_exe().map_err(|_| ERROR)?;
    let old = home().join("Library/LaunchAgents/io.courseflow.reminders.plist");
    let label = format!("{}/io.courseflow.reminders", domain());
    if !stop_agent(&label) {
        return Err(ERROR);
    }
    if old.is_file() {
        fs::remove_file(old).map_err(|_| ERROR)?;
    }
    let plist = agent_plist(&exe.to_string_lossy());
    let path = agent_file();
    if fs::read_to_string(&path).is_ok_and(|found| found == plist)
        && launchctl(&["print", &format!("{}/{AGENT}", domain())])
    {
        return Ok(());
    }
    fs::create_dir_all(path.parent().ok_or(ERROR)?).map_err(|_| ERROR)?;
    crate::reminders::save(&path, plist.as_bytes()).map_err(|_| ERROR)?;
    let domain = domain();
    let label = format!("{domain}/{AGENT}");
    if stop_agent(&label)
        && launchctl(&["bootstrap", &domain, &path.to_string_lossy()])
        && launchctl(&["print", &label])
    {
        Ok(())
    } else {
        Err(ERROR)
    }
}

pub fn uninstall() -> Vec<String> {
    let mut errors = vec![];
    crate::mcp::bridge::remove_sockets(&mut errors);
    let library = home().join("Library");
    for name in [AGENT, "io.courseflow.reminders"] {
        let job = format!("{}/{name}", domain());
        if !stop_agent(&job) {
            errors.push("Chưa tắt được lịch nhắc hạn chạy nền.".into());
        }
        let path = library.join(format!("LaunchAgents/{name}.plist"));
        if fs::remove_file(&path).is_err_and(|e| e.kind() != std::io::ErrorKind::NotFound) {
            errors.push(format!("Không xoá được {}.", path.display()));
        }
    }
    errors.extend(forget());
    let sock_dir = socket_dir();
    for name in ["lumus.sock", "lumus.lock", "login.sock"] {
        let path = sock_dir.join(name);
        if fs::remove_file(&path).is_err_and(|e| e.kind() != std::io::ErrorKind::NotFound) {
            errors.push(format!("Không xoá được {}.", path.display()));
        }
    }
    let _ = fs::remove_dir(&sock_dir);
    for id in [APP, HELPER, "io.courseflow.Desktop", "io.courseflow.Login"] {
        let prefs = library.join(format!("Preferences/{id}.plist"));
        if fs::remove_file(&prefs).is_err_and(|e| e.kind() != std::io::ErrorKind::NotFound) {
            errors.push(format!("Không xoá được {}.", prefs.display()));
        }
        for folder in [
            "Caches",
            "HTTPStorages",
            "WebKit",
            "Saved Application State",
        ] {
            let path = if folder == "Saved Application State" {
                library.join(folder).join(format!("{id}.savedState"))
            } else {
                library.join(folder).join(id)
            };
            if fs::remove_dir_all(&path).is_err_and(|e| e.kind() != std::io::ErrorKind::NotFound) {
                errors.push(format!("Không xoá được {}.", path.display()));
            }
        }
    }
    if let Some(app) = bundle()
        && app.ends_with("Lumus.app")
        && NSBundle::mainBundle()
            .bundleIdentifier()
            .is_some_and(|id| id.to_string() == APP)
    {
        if errors.is_empty() {
            let staged = app.with_file_name(format!(".Lumus.removing-{}.app", std::process::id()));
            let removed = if fs::rename(&app, &staged).is_ok() {
                if fs::remove_dir_all(&staged).is_err() {
                    let _ = fs::rename(&staged, &app);
                    false
                } else {
                    true
                }
            } else {
                fs::remove_dir_all(&app).is_ok()
            };
            if !removed {
                errors.push(format!("Không xoá được {}.", app.display()));
            }
        }
    } else {
        errors.push("Hãy đóng và gỡ bản ứng dụng này trong Finder.".into());
    }
    errors
}

// PDFs are read in a child process, so a broken file cannot take the window down.
const MAX_PDF: u64 = 12 * 1024 * 1024;
const NO_PDF: &str = "Không đọc được PDF.";

fn stdin_data() -> Result<Retained<NSData>> {
    let mut bytes = Vec::new();
    std::io::stdin()
        .take(MAX_PDF + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| NO_PDF)?;
    if bytes.len() as u64 > MAX_PDF {
        return Err(NO_PDF);
    }
    Ok(NSData::with_bytes(&bytes))
}
fn stdin_pdf() -> Result<Retained<objc2_pdf_kit::PDFDocument>> {
    let data = stdin_data()?;
    unsafe { objc2_pdf_kit::PDFDocument::initWithData(objc2_pdf_kit::PDFDocument::alloc(), &data) }
        .ok_or(NO_PDF)
}

fn print(text: &str) -> Result<()> {
    std::io::stdout()
        .write_all(text.as_bytes())
        .map_err(|_| NO_PDF)
}

// Text pieces placed on the page: (top, bottom, left, text), y grows upwards.
type Piece = (f64, f64, f64, String);

// Puts pieces that share a line side by side, like pdftotext -layout, so a table row stays whole.
fn lines(mut pieces: Vec<Piece>) -> String {
    pieces.sort_by(|a, b| (b.0 + b.1).total_cmp(&(a.0 + a.1)));
    // Top and bottom of the first piece, then each piece with its left edge.
    type Row = (f64, f64, Vec<(f64, String)>);
    let mut rows: Vec<Row> = Vec::new();
    for (top, bottom, left, text) in pieces {
        let middle = (top + bottom) / 2.;
        match rows.last_mut() {
            Some((row_top, row_bottom, row)) if middle <= *row_top && middle >= *row_bottom => {
                row.push((left, text));
            }
            _ => rows.push((top, bottom, vec![(left, text)])),
        }
    }
    let mut out = String::new();
    for (_, _, mut row) in rows {
        row.sort_by(|a, b| a.0.total_cmp(&b.0));
        let row: Vec<_> = row.into_iter().map(|(_, text)| text).collect();
        out.push_str(&row.join("   "));
        out.push('\n');
    }
    out
}

// Same output as `pdftotext -l <last> - -`: each page ends with a form feed.
pub fn pdftotext() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let last = args
        .iter()
        .position(|a| a == "-l")
        .and_then(|i| args.get(i + 1)?.parse::<usize>().ok())
        .unwrap_or(usize::MAX);
    autoreleasepool(|_| {
        let doc = stdin_pdf()?;
        let count = unsafe { doc.pageCount() }.min(last);
        let mut out = String::new();
        for i in 0..count {
            let Some(page) = (unsafe { doc.pageAtIndex(i) }) else {
                continue;
            };
            let bounds = unsafe { page.boundsForBox(objc2_pdf_kit::PDFDisplayBox::MediaBox) };
            let mut pieces = Vec::new();
            if let Some(all) = unsafe { page.selectionForRect(bounds) } {
                for line in unsafe { all.selectionsByLine() } {
                    let Some(text) = (unsafe { line.string() }) else {
                        continue;
                    };
                    let r = unsafe { line.boundsForPage(&page) };
                    let top = r.origin.y + r.size.height;
                    pieces.push((top, r.origin.y, r.origin.x, text.to_string()));
                }
            }
            out.push_str(&lines(pieces));
            out.push('\x0c');
        }
        print(&out)
    })
}

const VIETNAMESE: &str = "vi-VT";

// Vision reads Vietnamese only on recent macOS versions.
pub fn ocr_ready() -> bool {
    autoreleasepool(|_| {
        let request = objc2_vision::VNRecognizeTextRequest::new();
        request.setRecognitionLevel(objc2_vision::VNRequestTextRecognitionLevel::Accurate);
        unsafe { request.supportedRecognitionLanguagesAndReturnError() }
            .is_ok_and(|list| list.iter().any(|l| l.to_string() == VIETNAMESE))
    })
}

// Reads one page of a scanned PDF with Vision, the page number is 1-based.
pub fn ocr() -> Result<()> {
    use objc2_vision::{
        VNImageRequestHandler, VNRecognizeTextRequest, VNRequest, VNRequestTextRecognitionLevel,
    };
    let page = std::env::args()
        .nth(2)
        .and_then(|p| p.parse::<usize>().ok())
        .ok_or(NO_PDF)?;
    autoreleasepool(|_| {
        let image = if page == 0 {
            use objc2_app_kit::NSImage;
            let data = stdin_data()?;
            NSImage::initWithData(NSImage::alloc(), &data).ok_or(NO_PDF)?
        } else {
            let doc = stdin_pdf()?;
            let page = unsafe { doc.pageAtIndex(page - 1) }.ok_or(NO_PDF)?;
            let bounds = unsafe { page.boundsForBox(objc2_pdf_kit::PDFDisplayBox::MediaBox) };
            // About A4 at 300 dpi, the size the Tesseract path renders at.
            let scale = 3508. / bounds.size.width.max(bounds.size.height).max(1.);
            let size = NSSize::new(bounds.size.width * scale, bounds.size.height * scale);
            unsafe { page.thumbnailOfSize_forBox(size, objc2_pdf_kit::PDFDisplayBox::MediaBox) }
        };
        let picture =
            unsafe { image.CGImageForProposedRect_context_hints(std::ptr::null_mut(), None, None) }
                .ok_or(NO_PDF)?;
        let request = VNRecognizeTextRequest::new();
        request.setRecognitionLevel(VNRequestTextRecognitionLevel::Accurate);
        request.setRecognitionLanguages(&NSArray::from_retained_slice(&[NSString::from_str(
            VIETNAMESE,
        )]));
        request.setUsesLanguageCorrection(true);
        let handler = unsafe {
            VNImageRequestHandler::initWithCGImage_options(
                VNImageRequestHandler::alloc(),
                &picture,
                &NSDictionary::new(),
            )
        };
        let base: &VNRequest = &request;
        let requests = NSArray::from_slice(&[base]);
        handler
            .performRequests_error(&requests)
            .map_err(|_| NO_PDF)?;
        let mut pieces = Vec::new();
        for found in request.results().unwrap_or_default() {
            let Some(best) = found.topCandidates(1).firstObject() else {
                continue;
            };
            let r = unsafe { found.boundingBox() };
            let top = r.origin.y + r.size.height;
            pieces.push((top, r.origin.y, r.origin.x, best.string().to_string()));
        }
        print(&lines(pieces))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_rows_stay_on_one_line() {
        let piece = |top: f64, left: f64, text: &str| (top, top - 10., left, text.to_owned());
        let text = lines(vec![
            piece(100., 300., "20/12/2026"),
            piece(80., 0., "Hết hạn"),
            piece(101., 0., "Đăng ký học phần"),
            piece(99., 150., "15/12/2026"),
        ]);
        assert_eq!(
            text,
            "Đăng ký học phần   15/12/2026   20/12/2026\nHết hạn\n"
        );
    }

    #[test]
    fn agent_runs_the_reminder_every_five_minutes() {
        let plist = agent_plist("/Applications/A&B.app/Contents/MacOS/Lumus");
        assert!(plist.contains("<string>/Applications/A&amp;B.app/Contents/MacOS/Lumus</string>"));
        assert!(plist.contains("<integer>300</integer>"));
        assert!(plist.contains("<string>--remind</string>"));
    }
}
