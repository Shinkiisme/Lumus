pub use crate::login::{logout, saved};
use crate::{Result, Site};

use gio::{glib, prelude::*};
use oo7::{Keyring, file};
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
    fs,
    future::Future,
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

type Res<T, E> = std::result::Result<T, E>;
const APP: &str = "io.lumus.Login";
// The attributes secret-tool used, so logins saved before still match.
fn key(site: Site, legacy: bool) -> [(&'static str, &'static str); 2] {
    [
        (
            "application",
            if legacy { "io.courseflow.Login" } else { APP },
        ),
        ("site", site.url),
    ]
}
const WALLET_ERROR: &str = "Lumus chưa dùng được kho mật khẩu của máy. Bấm “Thử lại”; nếu vẫn không được, đăng xuất rồi đăng nhập lại máy.";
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

// Where the sockets and locks live. A Flatpak instance only shares this one folder with the others.
pub(crate) fn runtime() -> std::path::PathBuf {
    let dir = glib::user_runtime_dir();
    if crate::flatpak() {
        dir.join("app").join(crate::FLATPAK_ID)
    } else {
        dir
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

// Why the system keyring could not be used.
enum Wallet {
    // No Secret Service on this machine, so logins go to a private file instead.
    Off,
    Locked,
    Failed,
}

impl Wallet {
    fn text(&self) -> &'static str {
        match self {
            Wallet::Locked => WALLET_LOCKED,
            _ => WALLET_ERROR,
        }
    }
}

fn wallet_kind(e: &oo7::Error) -> Wallet {
    use oo7::{
        Error,
        dbus::{Error as Bus, ServiceError},
        zbus::Error as Z,
    };
    let wire = |z: &Z| match z {
        Z::Address(_) | Z::Connection(..) | Z::InputOutput(_) => Wallet::Off,
        Z::FDO(f)
            if matches!(
                **f,
                oo7::zbus::fdo::Error::ServiceUnknown(_) | oo7::zbus::fdo::Error::NameHasNoOwner(_)
            ) =>
        {
            Wallet::Off
        }
        Z::MethodError(name, ..)
            if name.as_str().ends_with("ServiceUnknown")
                || name.as_str().ends_with("NameHasNoOwner")
                || name.as_str().contains(".Spawn.") =>
        {
            Wallet::Off
        }
        _ => Wallet::Failed,
    };
    match e {
        Error::File(f) if matches!(**f, file::Error::Locked) => Wallet::Locked,
        Error::DBus(Bus::Dismissed | Bus::Service(ServiceError::IsLocked(_))) => Wallet::Locked,
        // A keyring that was never created is the same as no keyring.
        Error::DBus(Bus::NotFound(_)) => Wallet::Off,
        Error::DBus(Bus::ZBus(z) | Bus::Service(ServiceError::ZBus(z))) => wire(z),
        _ => Wallet::Failed,
    }
}

// Secret Service calls are async, so each runs on its own thread with a throwaway runtime.
fn block<T: Send>(job: impl Future<Output = Res<T, oo7::Error>> + Send) -> Res<T, Wallet> {
    std::thread::scope(|scope| {
        scope
            .spawn(|| {
                tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .map_err(|_| Wallet::Failed)?
                    // A keyring that never answers must not hold up sync for good.
                    .block_on(async { tokio::time::timeout(Duration::from_secs(30), job).await })
                    .map_err(|_| Wallet::Failed)?
                    .map_err(|e| wallet_kind(&e))
            })
            .join()
            .unwrap_or(Err(Wallet::Failed))
    })
}

async fn open_keyring() -> Res<Keyring, oo7::Error> {
    let keyring = if crate::flatpak() {
        match sandbox_key().await {
            Ok(secret) => {
                // Where oo7 and libsecret keep a sandboxed app's keyring.
                let path = glib::user_data_dir().join("keyrings/default.keyring");
                Keyring::sandboxed_with_path(path, secret).await?
            }
            // Without the secret portal, ask the host keyring like oo7 itself would.
            Err(oo7::ashpd::Error::PortalNotFound(_)) => Keyring::host().await?,
            Err(e) => return Err(oo7::file::Error::Portal(e).into()),
        }
    } else {
        Keyring::new().await?
    };
    keyring.unlock().await?;
    Ok(keyring)
}

// The portal answers only one key request at a time and the others then hang, while the key never
// changes for the app, so it is fetched once per process and shared.
static SANDBOX_KEY: tokio::sync::Mutex<Option<oo7::Secret>> = tokio::sync::Mutex::const_new(None);

async fn sandbox_key() -> Res<oo7::Secret, oo7::ashpd::Error> {
    let mut cached = SANDBOX_KEY.lock().await;
    if let Some(key) = cached.as_ref() {
        return Ok(key.clone());
    }
    let key = sandbox_secret().await?;
    *cached = Some(key.clone());
    Ok(key)
}

// The secret portal writes the app's key into a socket, but gnome-keyring keeps its end open, so
// ashpd's read-to-EOF in oo7 waits forever. Read what arrives instead, with a deadline.
async fn sandbox_secret() -> Res<oo7::Secret, oo7::ashpd::Error> {
    use oo7::ashpd::desktop::secret::Secret;
    use std::{io::Read, os::unix::net::UnixStream, time::Instant};
    let (mut ours, theirs) = UnixStream::pair()?;
    let request = Secret::new()
        .await?
        .retrieve(&theirs, Default::default())
        .await?;
    drop(theirs);
    request.response()?;
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut key = Vec::with_capacity(64);
    let mut chunk = [0u8; 256];
    ours.set_read_timeout(Some(Duration::from_millis(200)))?;
    while Instant::now() < deadline {
        match ours.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => key.extend_from_slice(&chunk[..n]),
            // A quiet socket after some bytes means the whole key has arrived.
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                if !key.is_empty() {
                    break;
                }
            }
            Err(e) => return Err(e.into()),
        }
    }
    if key.is_empty() {
        return Err(std::io::Error::from(std::io::ErrorKind::TimedOut).into());
    }
    Ok(oo7::Secret::blob(key))
}

const WEB: &str = "io.lumus.CoursesWeb";
fn web_key(site: Site) -> [(&'static str, &'static str); 2] {
    [("application", WEB), ("site", site.url)]
}

// Never use the file fallback for web cookies.
pub fn read_web(site: Site) -> Result<Option<String>> {
    read_secret(&web_key(site)).map_err(|e| e.text())
}
pub fn save_web(site: Site, secret: &str) -> Result<()> {
    block(async {
        open_keyring()
            .await?
            .create_item(
                &format!("Lumus Web ({})", site.name),
                &web_key(site),
                secret,
                true,
            )
            .await
    })
    .map_err(|e| e.text())
}
pub fn clear_web(site: Site) -> Result<()> {
    match keyring_clear(&web_key(site)) {
        Ok(()) | Err(Wallet::Off) => Ok(()),
        Err(e) => Err(e.text()),
    }
}

fn keyring_read(site: Site, legacy: bool) -> Res<Option<String>, Wallet> {
    read_secret(&key(site, legacy))
}
fn read_secret(attrs: &(impl oo7::AsAttributes + Sync)) -> Res<Option<String>, Wallet> {
    block(async {
        let keyring = open_keyring().await?;
        let found = keyring.search_items(attrs).await?;
        match found.first() {
            Some(item) => Ok(Some(
                String::from_utf8_lossy(item.secret().await?.as_bytes())
                    .trim()
                    .to_owned(),
            )),
            None => Ok(None),
        }
    })
}

fn keyring_save(site: Site, token: &str) -> Res<(), Wallet> {
    block(async {
        let label = format!("Lumus ({})", site.name);
        open_keyring()
            .await?
            .create_item(&label, &key(site, false), token, true)
            .await
    })
}

fn keyring_clear(attrs: &(impl oo7::AsAttributes + Sync)) -> Res<(), Wallet> {
    block(async { open_keyring().await?.delete(attrs).await })
}

// Where logins go when the machine has no Secret Service: one private file, written atomically.
fn store_path() -> std::path::PathBuf {
    config_dir().join("logins.json")
}

fn store_key(site: Site, legacy: bool) -> String {
    format!("{} {}", key(site, legacy)[0].1, site.url)
}

fn store_load(path: &std::path::Path) -> Res<BTreeMap<String, String>, &'static str> {
    match fs::read(path) {
        // A damaged file holds nothing usable; the next login replaces it.
        Ok(bytes) => Ok(serde_json::from_slice(&bytes).unwrap_or_default()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
        Err(_) => Err(WALLET_ERROR),
    }
}

fn store_get(path: &std::path::Path, id: &str) -> Res<Option<String>, &'static str> {
    Ok(store_load(path)?.remove(id))
}

// `None` removes the entry, and the file itself once it is empty.
fn store_put(path: &std::path::Path, id: &str, token: Option<&str>) -> Res<(), &'static str> {
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let dir = path.parent().ok_or(WALLET_ERROR)?;
    ensure_dir(dir)?;
    // Held only in here, so a caller that already holds `login.lock` cannot deadlock.
    let lock = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(path.with_extension("lock"))
        .map_err(|_| WALLET_ERROR)?;
    lock.lock().map_err(|_| WALLET_ERROR)?;
    let mut all = store_load(path)?;
    match token {
        Some(token) => all.insert(id.to_owned(), token.to_owned()),
        None => all.remove(id),
    };
    if all.is_empty() {
        return store_wipe(path);
    }
    let temp = path.with_extension(format!("tmp{}", std::process::id()));
    let write = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&temp)
        .and_then(|mut file| {
            file.set_permissions(fs::Permissions::from_mode(0o600))?;
            file.write_all(&serde_json::to_vec(&all).map_err(std::io::Error::other)?)?;
            file.sync_all()
        })
        .and_then(|_| fs::rename(&temp, path));
    if write.is_err() {
        let _ = fs::remove_file(&temp);
        return Err(WALLET_ERROR);
    }
    Ok(())
}

fn store_wipe(path: &std::path::Path) -> Res<(), &'static str> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(WALLET_ERROR),
        _ => Ok(()),
    }
}

pub fn read_login(site: Site, legacy: bool) -> Result<Option<String>> {
    let kept = || store_get(&store_path(), &store_key(site, legacy));
    match keyring_read(site, legacy) {
        Ok(Some(token)) => Ok(Some(token)),
        Ok(None) | Err(Wallet::Off) => kept(),
        Err(why) => kept()?.map(Some).ok_or(why.text()),
    }
}

pub fn clear_login(site: Site, legacy: bool) -> Result<()> {
    let keyring = keyring_clear(&key(site, legacy));
    let file = store_put(&store_path(), &store_key(site, legacy), None);
    match keyring {
        Ok(()) | Err(Wallet::Off) => file,
        Err(why) => Err(why.text()),
    }
}

pub fn save(site: Site, token: &str) -> Result<()> {
    let path = store_path();
    match keyring_save(site, token) {
        // The keyring has it now, so drop any older copy in the file.
        Ok(()) => store_put(&path, &store_key(site, false), None),
        Err(Wallet::Off) => store_put(&path, &store_key(site, false), Some(token)),
        Err(why) => Err(why.text()),
    }
}

// Claims the scheme only when no other app owns it.
fn register_handler(scheme: &str) -> Result<()> {
    let filename = format!("{APP}.desktop");
    let dir = glib::user_data_dir().join("applications");
    let path = dir.join(&filename);
    let current = gio::AppInfo::default_for_uri_scheme(scheme).and_then(|info| info.id());
    match current.as_deref() {
        None | Some("io.courseflow.Login.desktop") => (),
        Some(id) if id == filename => (),
        // A Flatpak Lumus owns it, and its `lumus <link>` forwards the link here.
        Some(id) if id.strip_suffix(".desktop") == Some(crate::FLATPAK_ID) => return Ok(()),
        Some(_) => return Err(TAKEN),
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

// The page that starts the sign-in, and the answer the token has to come back with.
fn login_page(site: Site) -> Result<(String, String)> {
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
    Ok((url, expected.to_string()))
}

// `lumus lumus://token=…`, started by the browser in a Flatpak: pass the link to whichever Lumus
// waits under the shared name, so a Flatpak and a tar.gz install on one machine both receive it.
pub fn hand_over(link: &str) -> Result<()> {
    let app = gio::Application::new(Some(APP), gio::ApplicationFlags::HANDLES_OPEN);
    app.register(None::<&gio::Cancellable>)
        .map_err(|_| REG_ERROR)?;
    if !app.is_remote() {
        return Err(
            "Không có lần đăng nhập nào đang chờ. Hãy bấm đăng nhập trong Lumus rồi thử lại.",
        );
    }
    app.open(&[gio::File::for_uri(link)], "");
    // The open call is queued on the bus; send it before this process exits.
    app.dbus_connection()
        .ok_or(LOGIN_BUSY)?
        .flush_sync(None::<&gio::Cancellable>)
        .map_err(|_| LOGIN_BUSY)
}

pub fn browser(site: Site) -> Result<String> {
    let app = gio::Application::new(Some(APP), gio::ApplicationFlags::HANDLES_OPEN);
    app.register(None::<&gio::Cancellable>)
        .map_err(|_| REG_ERROR)?;
    if app.is_remote() || app.dbus_connection().is_none() {
        return Err(LOGIN_BUSY);
    }
    // In a Flatpak the exported desktop file owns the scheme and its `lumus <link>` forwards here.
    if !crate::flatpak() {
        register_handler(site.scheme)?;
    }
    let (url, expected) = login_page(site)?;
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
    focus_app();
    Ok(token)
}

pub fn notice_id(notice: &crate::reminders::Notice) -> String {
    notice.3.clone()
}

// Whether `systemctl --user` can start units here; false on other init systems and in minimal containers.
fn systemd_user() -> bool {
    static FOUND: OnceLock<bool> = OnceLock::new();
    *FOUND.get_or_init(|| {
        Command::new("systemctl")
            .args(["--user", "show-environment"])
            .stdin(Stdio::null())
            .output()
            .is_ok_and(|out| out.status.success())
    })
}

// systemd 254 added a switch to stop it expanding $VAR and %x in arguments; older ones always do.
fn expand_switch() -> bool {
    static FOUND: OnceLock<bool> = OnceLock::new();
    *FOUND.get_or_init(|| {
        Command::new(tool_path("systemd-run"))
            .arg("--help")
            .output()
            .is_ok_and(|out| String::from_utf8_lossy(&out.stdout).contains("--expand-environment"))
    })
}

fn exec_arg(arg: &str) -> String {
    if expand_switch() {
        arg.to_owned()
    } else {
        arg.replace('$', "$$").replace('%', "%%")
    }
}

fn systemd_run(options: &[&str], args: &[&str]) -> Command {
    let mut cmd = Command::new(tool_path("systemd-run"));
    cmd.arg("--user").args(options);
    if expand_switch() {
        cmd.arg("--expand-environment=no");
    }
    cmd.arg("--");
    cmd.args(args.iter().map(|a| exec_arg(a)));
    cmd
}

// Starts a program of ours in its own session, outside any unit.
fn detached(cmd: &mut Command) {
    unsafe {
        cmd.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
}

// The popup waits for a click in its own unit, so it outlives the oneshot reminder service.
pub fn notify(title: &str, body: &str, link: &str) -> Result<()> {
    const ERROR: &str =
        "Chưa gửi được thông báo lên màn hình. Kiểm tra thông báo của máy đã bật chưa.";
    let exe = std::env::current_exe().map_err(|_| ERROR)?;
    let exe = exe.to_str().ok_or(ERROR)?;
    let args = [exe, "--popup", title, body, link];
    let mut cmd = if systemd_user() {
        systemd_run(
            &[
                "--collect",
                "--quiet",
                "--pipe",
                "--slice=lumus-popup.slice",
            ],
            &args,
        )
    } else {
        let mut cmd = Command::new(exe);
        cmd.args(&args[1..]).stderr(Stdio::null());
        detached(&mut cmd);
        cmd
    };
    let mut child = cmd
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

// Sends the popup over D-Bus and returns its id once the server has shown it, then
// waits to see whether it was clicked or closed.
async fn show(title: &str, body: &str, announce: impl FnOnce(u32)) -> Result<bool> {
    use futures_util::StreamExt;
    use oo7::zbus::{self, Variant};
    const ERROR: &str =
        "Chưa gửi được thông báo lên màn hình. Kiểm tra thông báo của máy đã bật chưa.";
    let bus = zbus::Connection::session().await.map_err(|_| ERROR)?;
    let proxy = zbus::Proxy::new(
        &bus,
        "org.freedesktop.Notifications",
        "/org/freedesktop/Notifications",
        "org.freedesktop.Notifications",
    )
    .await
    .map_err(|_| ERROR)?;
    // Listen before sending, so a fast click is not missed.
    let clicks = proxy
        .receive_signal("ActionInvoked")
        .await
        .map_err(|_| ERROR)?;
    let closes = proxy
        .receive_signal("NotificationClosed")
        .await
        .map_err(|_| ERROR)?;
    let hints: HashMap<&str, Variant<'_>> = HashMap::new();
    let reply = proxy
        .call_method(
            "Notify",
            &(
                "Lumus",
                0u32,
                crate::app_id(),
                title,
                glib::markup_escape_text(body).as_str(),
                // A slice, because a fixed-size array would be sent as a struct.
                &["default", "Mở"][..],
                hints,
                -1i32,
            ),
        )
        .await
        .map_err(|_| ERROR)?;
    let id: u32 = reply.body().deserialize().map_err(|_| ERROR)?;
    announce(id);
    let mut events = futures_util::stream::select(
        clicks.map(|msg| (true, msg)),
        closes.map(|msg| (false, msg)),
    );
    while let Some((click, msg)) = events.next().await {
        let body = msg.body();
        if click {
            if body
                .deserialize::<(u32, String)>()
                .is_ok_and(|(got, action)| got == id && action == "default")
            {
                return Ok(true);
            }
        } else if body
            .deserialize::<(u32, u32)>()
            .is_ok_and(|(got, _)| got == id)
        {
            break;
        }
    }
    Ok(false)
}

// Shows one popup, reports that it was sent, then opens the app if it gets clicked.
pub fn popup(title: &str, body: &str, link: &str) -> Result<()> {
    const ERROR: &str =
        "Chưa gửi được thông báo lên màn hình. Kiểm tra thông báo của máy đã bật chưa.";
    let clicked = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| ERROR)?
        .block_on(show(title, body, |id| {
            println!("{id}");
            let _ = std::io::stdout().flush();
        }))?;
    if clicked {
        ensure_working_dir();
        let exe = std::env::current_exe().map_err(|_| ERROR)?;
        let home = glib::home_dir();
        let dir = if home.is_dir() {
            home
        } else {
            std::path::PathBuf::from("/")
        };
        let workdir = format!("--working-directory={}", dir.display());
        let opened = systemd_user()
            && exe.to_str().is_some_and(|exe| {
                systemd_run(
                    &["--collect", "--quiet", "--no-block", &workdir],
                    &[exe, "--open", link],
                )
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|s| s.success())
            });
        if opened {
            return Ok(());
        }
        let mut cmd = Command::new(&exe);
        cmd.args(["--open", link])
            .current_dir(&dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        detached(&mut cmd);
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
    let runtime = runtime();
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
    for _ in 0..100 {
        if let Ok(mut running) = UnixStream::connect(&path) {
            let _ = running.set_write_timeout(Some(Duration::from_secs(2)));
            if running.write_all(message.as_bytes()).is_ok() {
                focus_app();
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

// Wayland does not let a window raise itself, so ask the compositor.
// shortcut: compositors without a focus command may refuse activation. Use a Wayland
// activation token once the layer backend exposes the input serial and surface.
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

fn lumus_window(windows: &[serde_json::Value], app_id: &str) -> Option<u64> {
    windows
        .iter()
        .find(|w| w["app_id"] == app_id)
        .and_then(|w| w["id"].as_u64())
}

pub fn focus_app() {
    if let Some(windows) = niri_windows()
        && let Some(id) = lumus_window(&windows, crate::app_id())
    {
        focus_window(id);
    } else if std::env::var_os("SWAYSOCK").is_some() {
        let _ = Command::new("swaymsg")
            .args([
                &format!(r#"[app_id="^{}$"]"#, crate::app_id().replace('.', r"\.")),
                "focus",
            ])
            .output();
    } else if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
        let _ = Command::new("hyprctl")
            .args([
                "dispatch",
                "focuswindow",
                &format!("class:^{}$", crate::app_id().replace('.', r"\.")),
            ])
            .output();
    }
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
    const KNOWN: [&str; 12] = [
        TAKEN,
        WALLET_ERROR,
        WALLET_LOCKED,
        REG_ERROR,
        LOGIN_BUSY,
        LOGIN_TIMEOUT,
        OPEN_ERROR,
        crate::shared::OFFLINE,
        crate::shared::DOWN,
        crate::shared::DENIED,
        crate::shared::FAILED,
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
        Ok(out) if out.status.success() => {
            crate::submission::invalidate_web_cache(site);
            crate::login::clear_courses_profile(site);
            Ok(())
        }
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
        config.join("autostart/io.lumus.Reminders.desktop"),
        home.join(".local/bin/lumus"),
        home.join(".local/bin/lumus-portal"),
        home.join(".local/lib/lumus/libonnxruntime.so"),
        data.join("licenses/lumus/ONNX-NOTICES.txt"),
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
    // Without systemd there are no units to stop.
    if !systemd_user() {
        return Ok(());
    }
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

// For machines without systemd: install.sh starts this at login instead of the timer.
pub fn remind_loop() -> Result<()> {
    use std::os::fd::AsRawFd;
    let dir = runtime();
    let lock = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("lumus-remind.lock"))
        .map_err(|_| "Chưa bật được lịch nhắc hạn chạy nền.")?;
    // One loop per user is enough, so a second one just leaves.
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Ok(());
    }
    loop {
        let _ = crate::reminders::run();
        // An update or uninstall replaced this file, and the loop that replaces it starts afresh.
        if std::env::current_exe().is_ok_and(|p| p.to_string_lossy().ends_with(" (deleted)")) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_secs(300));
    }
}

// Inside a Flatpak there is no systemd timer or install script. The Background portal registers
// `lumus --remind-loop` to start at login, and once allowed the loop also starts now.
async fn request_background() -> Option<bool> {
    use futures_util::StreamExt;
    use oo7::zbus::{self, OwnedVariant, Variant};
    const TOKEN: &str = "lumus_reminders";
    let bus = zbus::Connection::session().await.ok()?;
    let sender = bus.unique_name()?.trim_start_matches(':').replace('.', "_");
    let request = zbus::Proxy::new(
        &bus,
        "org.freedesktop.portal.Desktop",
        format!("/org/freedesktop/portal/desktop/request/{sender}/{TOKEN}"),
        "org.freedesktop.portal.Request",
    )
    .await
    .ok()?;
    // Listen before asking, as the answer can come at once.
    let mut answers = request.receive_signal("Response").await.ok()?;
    let portal = zbus::Proxy::new(
        &bus,
        "org.freedesktop.portal.Desktop",
        "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.Background",
    )
    .await
    .ok()?;
    let options: HashMap<&str, Variant<'_>> = HashMap::from([
        ("handle_token", Variant::from(TOKEN)),
        (
            "reason",
            Variant::from("Nhắc hạn nộp bài khi cửa sổ Lumus đã đóng"),
        ),
        ("autostart", Variant::from(true)),
        ("dbus-activatable", Variant::from(false)),
        ("commandline", Variant::from(vec!["lumus", "--remind-loop"])),
    ]);
    portal
        .call_method("RequestBackground", &("", options))
        .await
        .ok()?;
    let answer = answers.next().await?;
    let (code, results): (u32, HashMap<String, OwnedVariant>) = answer.body().deserialize().ok()?;
    Some(
        code == 0
            && results
                .get("background")
                .and_then(|v| bool::try_from(v).ok())
                .unwrap_or(false),
    )
}

pub fn background() {
    if !crate::flatpak() {
        return;
    }
    std::thread::spawn(|| {
        let Ok(rt) = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        else {
            return;
        };
        if rt.block_on(request_background()) == Some(true)
            && let Ok(exe) = std::env::current_exe()
        {
            let mut cmd = Command::new(exe);
            cmd.arg("--remind-loop")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            detached(&mut cmd);
            // A second loop exits at once on the lock, so starting one every launch is fine.
            if let Ok(mut child) = cmd.spawn() {
                let _ = child.wait();
            }
        }
    });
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
        &runtime(),
        &mut errors,
    );
    if systemd_user() && !systemctl(&["daemon-reload"]).is_ok_and(|r| r.status.success()) {
        errors.push("Chưa cập nhật được lịch nhắc hạn chạy nền của máy sau khi gỡ.".into());
    }
    for service in [APP, "io.courseflow.Login", WEB] {
        if matches!(
            keyring_clear(&[("application", service)]),
            Err(Wallet::Locked | Wallet::Failed)
        ) {
            errors.push("Chưa xoá được đăng nhập Courses khỏi kho mật khẩu của máy.".into());
        }
    }
    if store_wipe(&store_path()).is_err() {
        errors.push("Chưa xoá được đăng nhập Courses lưu trong thư mục Lumus.".into());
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
    fn lumus_window_matches_app_id() {
        use serde_json::json;
        let windows = vec![
            json!({"id": 1, "app_id": "brave-browser"}),
            json!({"id": 42, "app_id": "io.lumus.Desktop"}),
        ];
        assert_eq!(lumus_window(&windows, "io.lumus.Desktop"), Some(42));
        assert_eq!(lumus_window(&windows, "io.github.Shinkiisme.Lumus"), None);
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
            home.join(".local/lib/lumus/libonnxruntime.so"),
            data.join("licenses/lumus/ONNX-NOTICES.txt"),
            home.join(".local/bin/courseflow-portal"),
            config.join("systemd/user/timers.target.wants/courseflow-reminders.timer"),
            config.join("systemd/user/timers.target.wants/lumus-reminders.timer"),
            config.join("systemd/user/courseflow-reminders.timer"),
            config.join("systemd/user/courseflow-reminders.service"),
            config.join("systemd/user/lumus-reminders.timer"),
            config.join("systemd/user/lumus-reminders.service"),
            config.join("autostart/io.lumus.Reminders.desktop"),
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
            home.join(".local/bin/libonnxruntime.so"),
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
        assert_eq!(key(crate::SITES[0], true)[0].1, "io.courseflow.Login");
        assert_eq!(
            key(crate::SITES[0], false),
            [
                ("application", "io.lumus.Login"),
                ("site", "https://courses.fit.hcmus.edu.vn")
            ]
        );
        assert_eq!(
            key(crate::SITES[1], false)[1].1,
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
    fn wallet_errors_pick_file_or_message() {
        use oo7::{Error, dbus::Error as Bus, zbus};
        let off = |z: zbus::Error| matches!(wallet_kind(&Error::DBus(Bus::ZBus(z))), Wallet::Off);
        assert!(off(zbus::Error::Address("none".into())));
        assert!(off(zbus::fdo::Error::ServiceUnknown("x".into()).into()));
        assert!(off(zbus::fdo::Error::NameHasNoOwner("x".into()).into()));
        assert!(!off(zbus::fdo::Error::Failed("x".into()).into()));
        assert!(matches!(
            wallet_kind(&Error::DBus(Bus::NotFound("default".into()))),
            Wallet::Off
        ));
        assert!(matches!(
            wallet_kind(&Error::DBus(Bus::Dismissed)),
            Wallet::Locked
        ));
        assert_eq!(Wallet::Locked.text(), WALLET_LOCKED);
        assert_eq!(Wallet::Failed.text(), WALLET_ERROR);
        for known in [WALLET_ERROR, WALLET_LOCKED] {
            assert_eq!(login_error(known.as_bytes()), known);
        }
    }

    #[test]
    fn login_file_is_private_and_replaced_whole() {
        use std::os::unix::fs::PermissionsExt;
        let root = std::env::temp_dir().join(format!("lumus-logins-{}", std::process::id()));
        let path = root.join("lumus/logins.json");
        let (a, b) = (
            store_key(crate::SITES[0], false),
            store_key(crate::SITES[1], true),
        );
        assert_eq!(store_get(&path, &a), Ok(None));
        store_put(&path, &a, Some("one")).unwrap();
        store_put(&path, &b, Some("two")).unwrap();
        store_put(&path, &a, Some("three")).unwrap();
        let mode = |p: &std::path::Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&path), 0o600);
        assert_eq!(mode(path.parent().unwrap()), 0o700);
        assert_eq!(store_get(&path, &a), Ok(Some("three".into())));
        // The login file and its lock, no leftover temporary.
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 2);
        store_put(&path, &a, None).unwrap();
        assert_eq!(store_get(&path, &b), Ok(Some("two".into())));
        store_put(&path, &b, None).unwrap();
        assert!(!path.exists());
        store_put(&path, &a, Some("x")).unwrap();
        store_wipe(&path).unwrap();
        store_wipe(&path).unwrap();
        assert_eq!(store_get(&path, &a), Ok(None));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn login_file_keeps_every_concurrent_write() {
        let root = std::env::temp_dir().join(format!("lumus-writers-{}", std::process::id()));
        let path = root.join("logins.json");
        std::thread::scope(|scope| {
            for writer in 0..8 {
                let path = &path;
                scope.spawn(move || {
                    for n in 0..10 {
                        store_put(path, &format!("{writer} {n}"), Some("t")).unwrap();
                    }
                });
            }
        });
        assert_eq!(store_load(&path).unwrap().len(), 80);
        fs::remove_dir_all(root).unwrap();
    }

    // Needs a running Secret Service: `cargo test -- --ignored real_keyring`. Uses a made-up site.
    #[test]
    #[ignore]
    fn real_keyring_round_trip_and_old_secret_tool_items() {
        let site = Site {
            key: "test",
            url: "https://lumus-test.invalid",
            name: "Test",
            scheme: "lumus",
        };
        let _ = clear_login(site, true);
        let _ = clear_login(site, false);
        assert_eq!(read_login(site, false), Ok(None));
        save(site, "abc123").unwrap();
        assert_eq!(read_login(site, false), Ok(Some("abc123".into())));
        save(site, "def456").unwrap();
        assert_eq!(read_login(site, false), Ok(Some("def456".into())));
        // An item saved by the secret-tool of earlier versions is still found and cleared.
        if let Ok(mut child) = Command::new("secret-tool")
            .args([
                "store",
                "--label=old",
                "application",
                "io.courseflow.Login",
                "site",
            ])
            .arg(site.url)
            .stdin(Stdio::piped())
            .spawn()
        {
            child.stdin.take().unwrap().write_all(b"legacy").unwrap();
            assert!(child.wait().unwrap().success());
            assert_eq!(read_login(site, true), Ok(Some("legacy".into())));
        }
        clear_login(site, true).unwrap();
        clear_login(site, false).unwrap();
        assert_eq!(read_login(site, true), Ok(None));
        assert_eq!(read_login(site, false), Ok(None));
    }

    #[test]
    fn damaged_login_file_reads_as_empty() {
        let dir = std::env::temp_dir().join(format!("lumus-damaged-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("logins.json");
        fs::write(&path, "{broken").unwrap();
        assert_eq!(store_get(&path, "x"), Ok(None));
        store_put(&path, "x", Some("t")).unwrap();
        assert_eq!(store_get(&path, "x"), Ok(Some("t".into())));
        fs::remove_dir_all(dir).unwrap();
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
