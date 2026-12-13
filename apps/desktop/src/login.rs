use crate::Result;
use base64::{Engine, engine::general_purpose::STANDARD};
use gio::{glib, prelude::*};
use std::{
    cell::RefCell,
    fs,
    io::Write,
    process::{Command, Stdio},
    rc::Rc,
    time::Duration,
};

const SITE: &str = "https://courses.fit.hcmus.edu.vn";
const APP: &str = "io.courseflow.Login";
const KEY: [&str; 4] = ["application", APP, "site", SITE];
const WALLET_ERROR: &str = "Không truy cập được Secret Service. Kiểm tra kho khóa và secret-tool.";
const REG_ERROR: &str = "Không đăng ký được courseflow:// cho tài khoản Linux này.";

pub fn saved() -> Result<Option<String>> {
    let output = Command::new("/usr/bin/secret-tool")
        .arg("lookup")
        .args(KEY)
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

pub fn save(token: &str) -> Result<()> {
    let mut child = Command::new("/usr/bin/secret-tool")
        .args(["store", "--label=CourseFlow (Courses HCMUS)"])
        .args(KEY)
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

fn register_handler() -> Result<()> {
    let filename = format!("{APP}.desktop");
    let dir = glib::user_data_dir().join("applications");
    let path = dir.join(&filename);
    let entry = format!(
        "[Desktop Entry]\nType=Application\nName=CourseFlow\nNoDisplay=true\nDBusActivatable=true\nExec=/usr/bin/gapplication launch {APP} %u\nMimeType=x-scheme-handler/courseflow;\n"
    );
    let current = gio::AppInfo::default_for_uri_scheme("courseflow");
    if let Some(info) = current {
        if info.id().as_deref() != Some(filename.as_str())
            || fs::read_to_string(&path).ok().as_ref() != Some(&entry)
        {
            return Err("courseflow:// đã thuộc ứng dụng khác. Đã dừng đăng nhập.");
        }
        return Ok(());
    }
    fs::create_dir_all(dir).map_err(|_| REG_ERROR)?;
    match fs::File::create_new(&path) {
        Ok(mut file) => file.write_all(entry.as_bytes()).map_err(|_| REG_ERROR)?,
        Err(_) if fs::read_to_string(&path).ok().as_ref() == Some(&entry) => (),
        Err(_) => return Err(REG_ERROR),
    }
    gio::DesktopAppInfo::from_filename(path)
        .ok_or(REG_ERROR)?
        .set_as_default_for_type("x-scheme-handler/courseflow")
        .map_err(|_| REG_ERROR)
}

fn callback(uri: &str, expected: &str) -> Option<String> {
    if uri.len() > 2048 {
        return None;
    }
    let encoded = uri.strip_prefix("courseflow://token=")?;
    // GIO normalizes a URI with an empty path by appending a slash.
    let encoded = encoded.strip_suffix('/').unwrap_or(encoded);
    let bytes = STANDARD
        .decode(percent_encoding::percent_decode_str(encoded).collect::<Vec<_>>())
        .ok()?;
    let mut fields = std::str::from_utf8(&bytes).ok()?.split(":::");
    if fields.next()? != expected {
        return None;
    }
    let token = fields.next()?;
    if token.len() != 32 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    // The optional private token is not needed for read-only REST calls.
    Some(token.to_owned())
}

pub fn browser() -> Result<String> {
    let app = gio::Application::new(Some(APP), gio::ApplicationFlags::HANDLES_OPEN);
    app.register(None::<&gio::Cancellable>)
        .map_err(|_| REG_ERROR)?;
    if app.is_remote() || app.dbus_connection().is_none() {
        return Err("Đã có phiên đăng nhập khác hoặc thiếu D-Bus.");
    }
    register_handler()?;
    let passport = fs::read_to_string("/proc/sys/kernel/random/uuid")
        .map_err(|_| "Không tạo được mã phiên.")?;
    let passport = passport.trim();
    // Moodle launch.php defines the response identifier as MD5(wwwroot + passport).
    let mut hash = glib::Checksum::new(glib::ChecksumType::Md5).ok_or(REG_ERROR)?;
    hash.update(format!("{SITE}{passport}").as_bytes());
    let expected = hash.string().ok_or(REG_ERROR)?;
    let url = format!(
        "{SITE}/admin/tool/mobile/launch.php?service=moodle_mobile_app&passport={passport}&urlscheme=courseflow"
    );
    let result = Rc::new(RefCell::new(None));
    let received = result.clone();
    let main_loop = glib::MainLoop::new(None, false);
    let done = main_loop.clone();
    app.connect_open(move |_, files, _| {
        if let [file] = files
            && let Some(token) = callback(&file.uri(), &expected)
        {
            received.replace(Some(token));
            done.quit();
        }
    });
    println!("Đăng nhập trên Courses HCMUS và cho phép mở CourseFlow. Chờ tối đa 3 phút…");
    gio::AppInfo::launch_default_for_uri(&url, None::<&gio::AppLaunchContext>)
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn callback_is_bound_to_this_login() {
        let token = "a".repeat(32);
        let encoded = STANDARD.encode(format!("expected:::{token}:::ignored"));
        let uri = format!("courseflow://token={encoded}");
        let escaped = format!("courseflow://token={}", encoded.replace('=', "%3D"));
        for value in [uri.clone(), format!("{uri}/"), escaped] {
            assert_eq!(callback(&value, "expected").as_ref(), Some(&token));
        }
        assert_eq!(callback(&uri, "different"), None);
        assert_eq!(
            callback(&uri.replace("courseflow:", "other:"), "expected"),
            None
        );
        assert_eq!(callback("courseflow://token=invalid", "expected"), None);
        assert_eq!(
            callback(
                &format!("courseflow://token={}", STANDARD.encode("expected:::bad")),
                "expected"
            ),
            None
        );
    }
}
