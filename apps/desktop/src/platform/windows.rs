pub use crate::login::{logout, saved};
#[path = "pipe.rs"]
pub(crate) mod pipe;

use crate::{Result, SITES, Site, login, reminders::Notice, ui};
use std::{
    env,
    fs::File,
    os::windows::{
        io::{FromRawHandle, OwnedHandle},
        process::CommandExt,
    },
    path::PathBuf,
    process::Command,
    ptr::{null, null_mut},
    sync::OnceLock,
    time::{Duration, Instant},
};
use windows::{
    Data::Xml::Dom::XmlDocument,
    UI::Notifications::{ToastNotification, ToastNotificationManager},
    core::{HRESULT, HSTRING},
};
use windows_registry::{CLASSES_ROOT, CURRENT_USER};
use windows_sys::Win32::{
    Foundation::{ERROR_FILE_NOT_FOUND, ERROR_NOT_FOUND, GetLastError},
    Security::Credentials::*,
    System::Com::{COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx},
    System::Console::{ATTACH_PARENT_PROCESS, AttachConsole},
    System::Threading::{
        CREATE_BREAKAWAY_FROM_JOB, CREATE_NO_WINDOW, CreateMutexW, DETACHED_PROCESS,
        GetCurrentThreadId,
    },
    UI::{Shell::*, WindowsAndMessaging::*},
};

const APP: &str = "io.lumus.Desktop";
const WALLET: &str = "Lumus chưa dùng được kho mật khẩu của Windows (Credential Manager). Hãy thử lại; nếu vẫn không được, đăng xuất rồi đăng nhập lại Windows.";
const REG_ERROR: &str =
    "Lumus chưa thiết lập được cách nhận kết quả đăng nhập từ trình duyệt. Hãy thử đăng nhập lại.";
const TAKEN: &str = "Một ứng dụng khác đang giữ liên kết đăng nhập nên Lumus chưa đăng nhập được. Tắt hoặc gỡ ứng dụng đó rồi thử lại.";
const NOTICE: &str = "lumus-notice";

pub fn init() {
    unsafe {
        if matches!(
            env::args().nth(1).as_deref(),
            Some("--live" | "--login" | "--token" | "--help" | "--demo")
        ) {
            AttachConsole(ATTACH_PARENT_PROCESS);
        }
        SetCurrentProcessExplicitAppUserModelID(HSTRING::from(APP).as_ptr());
    }
}

pub fn config_dir() -> PathBuf {
    PathBuf::from(env::var_os("APPDATA").expect("APPDATA")).join("Lumus")
}

pub fn data_dir() -> PathBuf {
    PathBuf::from(env::var_os("LOCALAPPDATA").expect("LOCALAPPDATA")).join("Lumus")
}

pub fn motion_allowed() -> bool {
    let mut enabled = 1i32;
    unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut enabled as *mut i32).cast(),
            0,
        );
    }
    enabled != 0
}

// Windows lets the browser opened from the focused window come forward on its own.
pub fn watch_input(_: &dyn iced::window::Window) {}
pub fn stop_watch_input() {}

pub fn round_week(window: &dyn iced::window::Window) {
    use iced_runtime::window::raw_window_handle::RawWindowHandle;
    use windows_sys::Win32::Graphics::Dwm::{
        DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
    };
    let Ok(handle) = window.window_handle() else {
        return;
    };
    if let RawWindowHandle::Win32(win) = handle.as_raw() {
        let preference = DWMWCP_ROUND;
        // SAFETY: the window and preference are live throughout this synchronous call.
        // Windows 10 does not support this attribute and simply returns an error.
        unsafe {
            DwmSetWindowAttribute(
                win.hwnd.get() as _,
                DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                std::ptr::from_ref(&preference).cast(),
                size_of_val(&preference) as u32,
            );
        }
    }
}

pub fn open_url(link: &str) -> Result<()> {
    const ERROR: &str = "Chưa mở được trình duyệt. Kiểm tra máy đã có trình duyệt mặc định chưa.";
    let url = reqwest::Url::parse(link).map_err(|_| ERROR)?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return Err(ERROR);
    }
    open_target(url.as_str())
}

pub fn open_target(target: &str) -> Result<()> {
    const ERROR: &str =
        "Chưa mở được tệp hoặc liên kết này. Kiểm tra máy đã có ứng dụng mở được nó chưa.";
    let ok = unsafe {
        let _ = CoInitializeEx(
            null(),
            (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
        );
        // Associate the browser launch with the active Lumus window on this thread.
        let window = GetForegroundWindow();
        let mut pid = 0;
        let tid = GetWindowThreadProcessId(window, &mut pid);
        let owner = if pid == std::process::id() && tid == GetCurrentThreadId() {
            window
        } else {
            null_mut()
        };
        let verb = HSTRING::from("open");
        let file = HSTRING::from(target);
        let mut info = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
            hwnd: owner,
            lpVerb: verb.as_ptr(),
            lpFile: file.as_ptr(),
            nShow: SW_SHOWNORMAL,
            ..Default::default()
        };
        ShellExecuteExW(&mut info) != 0
    };
    if ok { Ok(()) } else { Err(ERROR) }
}

fn target(site: Site, legacy: bool) -> HSTRING {
    let name = if legacy { "CourseFlow" } else { "Lumus" };
    HSTRING::from(format!("{name}/{}", site.url))
}

fn web_target(site: Site) -> HSTRING {
    HSTRING::from(format!("Lumus/CoursesWeb/{}", site.url))
}
pub fn read_web(site: Site) -> Result<Option<String>> {
    read_secret(web_target(site))
}
pub fn save_web(site: Site, secret: &str) -> Result<()> {
    save_secret(web_target(site), secret)
}
pub fn clear_web(site: Site) -> Result<()> {
    clear_secret(web_target(site))
}

pub fn read_login(site: Site, legacy: bool) -> Result<Option<String>> {
    read_secret(target(site, legacy))
}
fn read_secret(name: HSTRING) -> Result<Option<String>> {
    unsafe {
        let mut credential = null_mut();
        if CredReadW(name.as_ptr(), CRED_TYPE_GENERIC, 0, &mut credential) == 0 {
            return if GetLastError() == ERROR_NOT_FOUND {
                Ok(None)
            } else {
                Err(WALLET)
            };
        }
        let c = &*credential;
        let result = if c.CredentialBlob.is_null()
            || c.CredentialBlobSize == 0
            || c.CredentialBlobSize > CRED_MAX_CREDENTIAL_BLOB_SIZE
        {
            Err(WALLET)
        } else {
            let mut bytes =
                std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize);
            if bytes.ends_with(&[0]) {
                bytes = &bytes[..bytes.len() - 1];
            }
            if bytes.contains(&0) {
                Err(WALLET)
            } else {
                String::from_utf8(bytes.to_vec())
                    .map(Some)
                    .map_err(|_| WALLET)
            }
        };
        CredFree(credential.cast());
        result
    }
}

pub fn save(site: Site, token: &str) -> Result<()> {
    save_secret(target(site, false), token)
}
fn save_secret(name: HSTRING, token: &str) -> Result<()> {
    if token.as_bytes().contains(&0) || token.len() > CRED_MAX_CREDENTIAL_BLOB_SIZE as usize {
        return Err(WALLET);
    }
    let credential = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: name.as_ptr().cast_mut(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        CredentialBlobSize: token.len() as u32,
        CredentialBlob: token.as_ptr().cast_mut(),
        ..Default::default()
    };
    if unsafe { CredWriteW(&credential, 0) } == 0 {
        Err(WALLET)
    } else {
        Ok(())
    }
}

fn owns_handler(value: &str, command: &str) -> bool {
    value.eq_ignore_ascii_case(command)
        || env::var_os("LOCALAPPDATA").is_some_and(|local| {
            let old = PathBuf::from(local).join(r"Programs\CourseFlow\CourseFlow.exe");
            let old_cmd = format!(r#""{}" --activate "%1""#, old.display());
            value.eq_ignore_ascii_case(&old_cmd)
        })
}

fn handler(scheme: &str, remove: bool) -> Result<()> {
    let exe = env::current_exe().map_err(|_| REG_ERROR)?;
    let command = format!(r#""{}" --activate "%1""#, exe.display());
    let path = format!(r"Software\Classes\{scheme}");
    let subkey = r"shell\open\command";
    let missing = HRESULT::from_win32(ERROR_FILE_NOT_FOUND);
    if remove {
        return match CURRENT_USER
            .open(&path)
            .and_then(|key| key.open(subkey)?.get_string(""))
        {
            Ok(value) if owns_handler(&value, &command) => {
                CURRENT_USER.remove_tree(path).map_err(|_| REG_ERROR)
            }
            Ok(_) => Ok(()),
            Err(e) if e.code() == missing => Ok(()),
            Err(_) => Err(REG_ERROR),
        };
    }
    // HKCR merges machine and user registrations. A UserChoice can override both.
    let choice = format!(
        r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\{scheme}\UserChoice"
    );
    match CURRENT_USER.open(choice) {
        Ok(key)
            if key
                .get_string("ProgId")
                .is_ok_and(|id| id.eq_ignore_ascii_case(scheme)) => {}
        Ok(_) => return Err(TAKEN),
        Err(e) if e.code() == missing => (),
        Err(_) => return Err(REG_ERROR),
    }
    let write = || {
        CURRENT_USER
            .create(&path)
            .and_then(|key| {
                key.set_string("", "URL:Lumus")?;
                key.set_string("URL Protocol", "")?;
                key.create(subkey)?.set_string("", &command)
            })
            .map_err(|_| REG_ERROR)
    };
    match CLASSES_ROOT.open(scheme) {
        Ok(key) => {
            if let Ok(existing) = key.open(subkey).and_then(|k| k.get_string("")) {
                if existing != command {
                    if owns_handler(&existing, &command) {
                        write()?;
                    } else {
                        return Err(TAKEN);
                    }
                }
            } else {
                return Err(TAKEN);
            }
        }
        Err(e) if e.code() == missing => write()?,
        Err(_) => return Err(REG_ERROR),
    }
    Ok(())
}

pub fn protocols(remove: bool) -> Result<()> {
    let mut status = Ok(());
    let schemes: &[&str] = if remove {
        &[NOTICE, SITES[0].scheme, SITES[1].scheme, "courseflow"]
    } else {
        &[NOTICE, SITES[0].scheme, SITES[1].scheme]
    };
    for &scheme in schemes {
        match handler(scheme, remove) {
            Err(TAKEN) if scheme != NOTICE => continue,
            Err(e) if remove => status = Err(e),
            result => result?,
        }
    }
    status
}

pub fn clear_login(site: Site, legacy: bool) -> Result<()> {
    clear_secret(target(site, legacy))
}
fn clear_secret(name: HSTRING) -> Result<()> {
    unsafe {
        if CredDeleteW(name.as_ptr(), CRED_TYPE_GENERIC, 0) == 0
            && GetLastError() != ERROR_NOT_FOUND
        {
            return Err("Chưa xoá được đăng nhập khỏi kho mật khẩu của Windows.");
        }
    }
    Ok(())
}

pub fn check_reminders(mode: &str) -> Result<()> {
    const ERROR: &str = "Chưa bật hoặc tắt được lịch nhắc hạn chạy nền của Windows.";
    let shell = PathBuf::from(env::var_os("SystemRoot").ok_or(ERROR)?)
        .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let result = Command::new(shell)
        .creation_flags(CREATE_NO_WINDOW)
        .env("LUMUS_EXE", env::current_exe().map_err(|_| ERROR)?)
        .env("LUMUS_MODE", mode)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            include_str!("../../windows/reminders.ps1"),
        ])
        .output();
    if result.is_ok_and(|r| r.status.success()) {
        Ok(())
    } else {
        Err(ERROR)
    }
}

pub fn maintain() -> Result<()> {
    check_reminders("startup")
}

// Sign-ins, settings and saved data; the uninstaller asks for this too.
pub fn forget() -> Vec<String> {
    let mut errors = vec![];
    if let Err(error) = check_reminders("remove") {
        errors.push(error.into());
    }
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

pub fn uninstall() -> Vec<String> {
    let mut errors = forget();
    let uninstaller = env::current_exe().map(|exe| exe.with_file_name("unins000.exe"));
    if let Ok(path) = uninstaller
        && path.is_file()
    {
        // Inno needs this process to exit as soon as it starts.
        if errors.is_empty() {
            match Command::new(&path)
                .args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"])
                .current_dir(env::temp_dir())
                .creation_flags(DETACHED_PROCESS | CREATE_BREAKAWAY_FROM_JOB)
                .spawn()
                .or_else(|_| {
                    Command::new(&path)
                        .args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"])
                        .current_dir(env::temp_dir())
                        .creation_flags(DETACHED_PROCESS)
                        .spawn()
                }) {
                Ok(_) => return errors,
                Err(_) => errors.push("Không mở được trình gỡ Lumus.".into()),
            }
        } else {
            errors.push("Ứng dụng vẫn còn trên máy. Hãy thử gỡ lại sau khi xử lý lỗi.".into());
        }
    } else {
        errors.push("Hãy đóng Lumus rồi tự xoá tệp .exe.".into());
    }
    if protocols(true).is_err() {
        errors.push("Chưa gỡ được liên kết mở Lumus từ trình duyệt.".into());
    }
    errors
}

pub fn connect(site: Site) -> Result<()> {
    crate::authenticated(site, "--login")
}

pub fn browser(site: Site) -> Result<String> {
    handler(site.scheme, false)?;
    let pipe = pipe::bind("login")
        .map_err(|_| "Chưa bắt đầu được đăng nhập, có thể vì một lần đăng nhập khác đang chờ. Đóng nó hoặc đợi tối đa 3 phút rồi thử lại.")?;
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).map_err(|_| "Chưa bắt đầu được đăng nhập. Hãy thử lại.")?;
    let passport = format!("{:032x}", u128::from_le_bytes(bytes));
    let expected = format!("{:x}", md5::compute(format!("{}{passport}", site.url)));
    println!(
        "Đăng nhập trên Courses {} và cho phép mở Lumus. Chờ tối đa 3 phút…",
        site.name
    );
    open_url(&format!(
        "{}/admin/tool/mobile/launch.php?service=moodle_mobile_app&passport={passport}&urlscheme={}",
        site.url, site.scheme
    ))?;
    let mut token = None;
    pipe::receive(
        &pipe,
        Some(Instant::now() + Duration::from_secs(180)),
        |url| {
            token = login::callback(url, site.scheme, &expected);
            token.is_some()
        },
    );
    token.ok_or("Chờ 3 phút mà chưa đăng nhập xong. Hãy đăng nhập lại và bấm cho phép mở Lumus khi trình duyệt hỏi.")
}

static WINDOW: OnceLock<File> = OnceLock::new();
static APP_MUTEX: OnceLock<OwnedHandle> = OnceLock::new();

fn acquire_instance_mutex() {
    let mutex = unsafe { CreateMutexW(null(), 0, HSTRING::from(format!("Local\\{APP}")).as_ptr()) };
    if !mutex.is_null() {
        // CreateMutexW returns a handle we own even when the object already exists.
        let _ = APP_MUTEX.set(unsafe { OwnedHandle::from_raw_handle(mutex) });
    }
}

pub fn single_instance(open: Option<&str>) -> Result<bool> {
    if let Ok(pipe) = pipe::bind("window") {
        acquire_instance_mutex();
        let _ = WINDOW.set(pipe);
        return Ok(true);
    }
    pipe::send(
        "window",
        &open
            .map(|id| format!("open {id}"))
            .unwrap_or_else(|| "focus".into()),
    )?;
    Ok(false)
}

pub fn listen(mut send: impl FnMut(Option<String>)) {
    if let Some(pipe) = WINDOW.get() {
        pipe::receive(pipe, None, |message| {
            send(message.strip_prefix("open ").map(str::to_owned));
            false
        });
    }
}

pub fn notice_id(notice: &Notice) -> String {
    format!("{:x}", md5::compute(serde_json::to_vec(notice).unwrap()))
}

fn notice_selector(url: &str) -> Option<&str> {
    let id = url.strip_prefix("lumus-notice://open/")?;
    (id.is_empty() || id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())).then_some(id)
}

pub fn activate() -> Result<()> {
    const INVALID: &str = "Liên kết Lumus không hợp lệ.";
    let mut args = env::args_os().skip(2);
    let arg = args.next().ok_or(INVALID)?;
    let url = arg.to_str().ok_or(INVALID)?;
    if args.next().is_some() || url.len() > 2048 {
        return Err(INVALID);
    }
    if let Some(id) = notice_selector(url) {
        return ui::run(false, Some(id.into()));
    }
    if url.starts_with("lumus://token=") || url.starts_with("moodlemobile://token=") {
        return pipe::send("login", url);
    }
    Err(INVALID)
}

pub fn notify(title: &str, body: &str, id: &str) -> Result<()> {
    const ERROR: &str =
        "Chưa gửi được thông báo lên màn hình. Kiểm tra thông báo của máy đã bật chưa.";
    let escape = |text: &str| {
        text.chars()
            .filter(|c| !c.is_control() || *c == '\n')
            .take(512)
            .collect::<String>()
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    let xml = format!(
        r#"<toast activationType="protocol" launch="{NOTICE}://open/{id}"><visual><binding template="ToastGeneric"><text>{}</text><text>{}</text></binding></visual></toast>"#,
        escape(title),
        escape(body)
    );
    let document = XmlDocument::new().map_err(|_| ERROR)?;
    document.LoadXml(&HSTRING::from(xml)).map_err(|_| ERROR)?;
    let toast = ToastNotification::CreateToastNotification(&document).map_err(|_| ERROR)?;
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP))
        .and_then(|notifier| notifier.Show(&toast))
        .map_err(|_| ERROR)
}

#[test]
fn notice_activation_only_selects_local_history() {
    let id = notice_id(&crate::preview::notices()[0]);
    assert_eq!(
        notice_selector(&format!("lumus-notice://open/{id}")),
        Some(id.as_str())
    );
    assert_eq!(notice_selector("lumus-notice://open/"), Some(""));
    for url in [
        "lumus-notice://open/https://example.org",
        "lumus-notice://open/--login",
        "file:///test",
    ] {
        assert_eq!(notice_selector(url), None);
    }
}
