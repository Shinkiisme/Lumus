#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod agenda;
mod alerts;
mod classroom;
mod icons;
mod login;
mod mcp;
mod mic;
#[cfg_attr(windows, path = "platform/windows.rs")]
#[cfg_attr(target_os = "linux", path = "platform/linux.rs")]
#[cfg_attr(target_os = "macos", path = "platform/macos.rs")]
mod platform;
mod preview;
mod reminders;
mod reveal;
mod search;
mod shared;
mod submission;
mod ui;

use lumus_shared::{ai_feedback, command, decisions, dom, intelligence, voice};
use serde_json::{Value, json};
use shared::*;
use std::{env, process::ExitCode};

// The id of the app, as its desktop file knows it. Flathub ids must be backed by the GitHub repo
// and must not end in ".Desktop", so the Flatpak alone has its own id.
#[cfg(target_os = "linux")]
const FLATPAK_ID: &str = "io.github.Shinkiisme.Lumus";
#[cfg(target_os = "linux")]
fn app_id() -> &'static str {
    if flatpak() {
        FLATPAK_ID
    } else {
        "io.lumus.Desktop"
    }
}

// Whether this copy runs inside a Flatpak sandbox, where it is installed and updated by Flatpak.
fn flatpak() -> bool {
    cfg!(target_os = "linux") && std::path::Path::new("/.flatpak-info").exists()
}

fn probe(fetch: impl Fn(&str, Option<u64>) -> Result<Value>) -> Result<()> {
    println!("Đọc danh sách Assignment…");
    let list = fetch(LIST, None)?;
    check(&list)?;
    let courses = list["courses"]
        .as_array()
        .ok_or("Thiếu danh sách môn học.")?;
    let mut count = 0;
    let mut dated = 0;
    let mut sample = None;
    for course in courses {
        for a in course["assignments"]
            .as_array()
            .ok_or("Thiếu danh sách bài tập.")?
        {
            let id = a["id"]
                .as_u64()
                .filter(|id| *id > 0)
                .ok_or("Mã bài tập không hợp lệ.")?;
            let due = a["duedate"].as_u64().ok_or("Thiếu trường hạn nộp.")?;
            count += 1;
            if due > 0 {
                dated += 1;
            }
            // Moodle expects the assignment instance ID, not the course module ID.
            if a["teamsubmission"] == 0 && a["nosubmissions"] == 0 && sample.is_none() {
                sample = Some(id);
            }
        }
    }
    println!(
        "{} môn được trả về, {count} bài, {dated} bài có hạn nộp.",
        courses.len()
    );
    let id = sample.ok_or("Chưa có bài cá nhân phù hợp để kiểm tra trạng thái.")?;
    println!("Đọc trạng thái của một bài cá nhân…");
    let status = fetch(STATUS, Some(id))?;
    check(&status)?;
    match status["lastattempt"]["submission"]["status"].as_str() {
        Some("new" | "submitted" | "draft" | "reopened") => {
            println!("Đọc được trạng thái nộp bài.")
        }
        _ => return Err("Chưa xác minh được trạng thái nộp bài từ phản hồi."),
    }
    Ok(())
}

fn demo(method: &str, id: Option<u64>) -> Result<Value> {
    match (method, id) {
        (LIST, None) => Ok(json!({"courses":[{"assignments":[
            {"id":1,"cmid":12,"duedate":0,"teamsubmission":1,"nosubmissions":0},
            {"id":2,"cmid":13,"duedate":1800000000,"teamsubmission":0,"nosubmissions":0}
        ]}]})),
        (STATUS, Some(2)) => Ok(json!({"lastattempt":{"submission":{"status":"submitted"}}})),
        _ => Err("Yêu cầu thử sai."),
    }
}

fn migrate_dir(dest: &std::path::Path) -> std::io::Result<()> {
    use std::fs;
    let old = legacy_dir(dest);
    if dest.try_exists()? || !old.try_exists()? {
        return Ok(());
    }
    if !old.symlink_metadata()?.is_dir() {
        return Err(std::io::Error::other("Invalid legacy folder"));
    }
    match fs::rename(&old, dest) {
        Err(_) if dest.is_dir() && !old.try_exists()? => Ok(()),
        result => result,
    }
}

// Only prune matching paths. Never descend through links or Windows junctions.
fn prune_duplicate(old: &std::path::Path, new: &std::path::Path) -> std::io::Result<()> {
    use std::{fs, io::Read};
    if !old.try_exists()? || !new.try_exists()? {
        return Ok(());
    }
    let a = old.symlink_metadata()?;
    let b = new.symlink_metadata()?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if (a.file_attributes() | b.file_attributes()) & 0x400 != 0 {
            return Ok(());
        }
    }
    if a.is_dir() && b.is_dir() {
        for entry in fs::read_dir(old)? {
            let entry = entry?;
            prune_duplicate(&entry.path(), &new.join(entry.file_name()))?;
        }
        if fs::read_dir(old)?.next().is_none() {
            fs::remove_dir(old)?;
        }
    } else if a.is_file() && b.is_file() && a.len() == b.len() {
        let mut left = fs::File::open(old)?;
        let mut right = fs::File::open(new)?;
        let (mut x, mut y) = ([0; 8192], [0; 8192]);
        loop {
            let n = left.read(&mut x)?;
            right.read_exact(&mut y[..n])?;
            if x[..n] != y[..n] {
                return Ok(());
            }
            if n == 0 {
                if right.read(&mut y)? == 0 {
                    fs::remove_file(old)?;
                }
                break;
            }
        }
    }
    Ok(())
}

fn prune_profiles() -> Result<()> {
    let config = platform::config_dir();
    let data = platform::data_dir();
    for dir in std::iter::once(&config).chain((config != data).then_some(&data)) {
        prune_duplicate(&legacy_dir(dir), dir)
            .map_err(|_| "Chưa dọn xong dữ liệu của bản Lumus cũ. Đóng bản cũ rồi mở lại Lumus.")?;
    }
    Ok(())
}

fn run() -> Result<()> {
    if matches!(
        env::args().nth(1).as_deref(),
        None | Some(
            "--live"
                | "--login"
                | "--activate"
                | "--open"
                | "--week"
                | "--remind"
                | "--remind-loop"
                | "--mcp"
        )
    ) {
        for path in [platform::config_dir(), platform::data_dir()] {
            migrate_dir(&path).map_err(
                |_| "Không chuyển được dữ liệu sang Lumus. Đóng phiên bản cũ và thử lại.",
            )?;
        }
        #[cfg(target_os = "linux")]
        platform::ensure_private_dirs();
    }
    // Not before the old folder has moved, and never while data is being removed.
    if matches!(
        env::args().nth(1).as_deref(),
        None | Some("--open" | "--week" | "--widget" | "--remind" | "--remind-loop" | "--mcp")
    ) {
        shared::errlog::init(platform::data_dir(), env!("CARGO_PKG_VERSION"));
    }
    match env::args().nth(1).as_deref() {
        #[cfg(any(windows, target_os = "linux"))]
        Some("--migrate") => {
            for path in [platform::config_dir(), platform::data_dir()] {
                migrate_dir(&path).map_err(
                    |_| "Chưa chuyển được dữ liệu của bản Lumus cũ. Đóng bản cũ rồi thử lại.",
                )?;
            }
            #[cfg(target_os = "linux")]
            platform::maintain()?;
            let _ = ui::week::login::refresh();
            prune_profiles()
        }
        Some("--widget") => ui::week::run(env::args().nth(2).as_deref() == Some("--login")),
        Some("--week") => {
            let mut args = env::args_os().skip(2);
            let link = args
                .next()
                .and_then(|s| s.into_string().ok())
                .filter(|s| args.next().is_none() && ui::week::Target::parse(s).is_some());
            ui::run(false, link)
        }
        Some("--mcp") => mcp::bridge::run(),
        Some("--demo") => {
            println!("MÔ PHỎNG NGOẠI TUYẾN • Dữ liệu giả lập");
            probe(demo)
        }
        Some(mode @ ("--live" | "--login" | "--token")) => {
            let key = env::args().nth(2).unwrap_or_else(|| SITES[0].key.into());
            let site = SITES
                .into_iter()
                .find(|s| s.key == key)
                .ok_or("Chọn fit, hcmus hoặc ctda.")?;
            authenticated(site, mode)
        }
        Some("--remind") => reminders::run(),
        #[cfg(target_os = "linux")]
        Some("--remind-loop") => platform::remind_loop(),
        None => ui::run(false, None),
        Some("--open") => ui::run(false, Some(env::args().nth(2).unwrap_or_default())),
        #[cfg(windows)]
        Some("--activate") => platform::activate(),
        #[cfg(windows)]
        Some("--check-reminders") => platform::check_reminders("install"),
        #[cfg(windows)]
        Some("--stop-widget") => ui::week::login::stop(),
        #[cfg(windows)]
        Some("--register") => {
            let _ = ui::week::login::refresh();
            platform::protocols(false)
        }
        #[cfg(windows)]
        Some("--unregister") => ui::week::login::disable().and(platform::protocols(true)),
        #[cfg(target_os = "macos")]
        Some("--pdftotext") => platform::pdftotext(),
        #[cfg(target_os = "macos")]
        Some("--ocr") => platform::ocr(),
        #[cfg(any(windows, target_os = "macos"))]
        Some("--forget") => {
            ui::week::login::disable()?;
            let errors = platform::forget();
            for e in &errors {
                eprintln!("{e}");
            }
            if errors.is_empty() {
                Ok(())
            } else {
                Err("Chưa xoá hết dữ liệu Lumus.")
            }
        }
        #[cfg(target_os = "linux")]
        Some("--popup") => {
            let arg = |n| env::args().nth(n).unwrap_or_default();
            platform::popup(&arg(2), &arg(3), &arg(4))
        }
        Some("--preview") => ui::run(true, None),
        // The browser opens the exported desktop file with the sign-in link.
        #[cfg(target_os = "linux")]
        Some(link)
            if flatpak()
                && SITES.into_iter().any(|s| {
                    link.strip_prefix(s.scheme)
                        .is_some_and(|r| r.starts_with("://"))
                }) =>
        {
            platform::hand_over(link)
        }
        Some("--help") => {
            println!(
                "Không tham số   Mở Lumus\n--widget   Mở lịch tuần trên màn hình nền\n--remind Kiểm tra và gửi nhắc hạn một lần, không mở trình duyệt\n--mcp       Kết nối trợ lý AI qua stdio (cần mở ứng dụng)\n--preview   Xem giao diện mẫu ngoại tuyến\n--demo  Dữ liệu giả lập, không kết nối mạng\nChọn trang [fit|hcmus|ctda], mặc định fit.\n--login [fit|hcmus|ctda] Đăng nhập Courses bằng trình duyệt và lưu quyền\n--live [fit|hcmus|ctda] Dùng lại quyền đã lưu hoặc mở đăng nhập\n--token [fit|hcmus|ctda] Nhập token thủ công cho một lần chạy"
            );
            Ok(())
        }
        _ => Err("Xem các tùy chọn bằng --help."),
    }
}

// Just loading NVIDIA's driver wakes its card. Where another card draws the window that slows
// the start, and closing hangs while the card wakes once more.
// shortcut: assumes the other card has a Vulkan driver; without one the CPU draws.
#[cfg(target_os = "linux")]
const NO_NVIDIA: (&str, &str) = ("VK_LOADER_DRIVERS_DISABLE", "*nvidia*");

#[cfg(target_os = "linux")]
fn spare_nvidia(vendors: &[String]) -> bool {
    let nvidia = |v: &String| v.trim() == "0x10de";
    vendors.iter().any(nvidia) && !vendors.iter().all(nvidia)
}

#[cfg(target_os = "linux")]
fn graphics_vendors() -> Vec<String> {
    std::fs::read_dir("/sys/class/drm")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|card| std::fs::read_to_string(card.path().join("device/vendor")).ok())
        .collect()
}

// Programs opened from here, such as the browser, keep the use of every card.
#[cfg(target_os = "linux")]
fn launch_context() -> gio::AppLaunchContext {
    use gio::prelude::AppLaunchContextExt;
    let context = gio::AppLaunchContext::new();
    if env::var(NO_NVIDIA.0).is_ok_and(|value| value == NO_NVIDIA.1) {
        context.unsetenv(NO_NVIDIA.0);
    }
    context
}

fn main() -> ExitCode {
    lumus_shared::store::set_data_dir(platform::data_dir);
    // One graphics API on the built-in GPU: probing them all costs memory, and a list of
    // deadlines does not need the second GPU. Without it the window is drawn on the CPU.
    let api = if cfg!(windows) {
        "dx12"
    } else if cfg!(target_os = "macos") {
        "metal"
    } else {
        "vulkan"
    };
    #[cfg_attr(not(target_os = "linux"), allow(unused_mut))]
    let mut defaults = vec![("WGPU_POWER_PREF", "low"), ("WGPU_BACKEND", api)];
    if env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--widget")) {
        defaults.push(("ICED_BACKEND", "tiny-skia"));
    }
    #[cfg(target_os = "linux")]
    if spare_nvidia(&graphics_vendors()) {
        defaults.push(NO_NVIDIA);
    }
    for (name, value) in defaults {
        if env::var_os(name).is_none() {
            // SAFETY: nothing else is running yet to read the environment at the same time.
            unsafe { env::set_var(name, value) };
        }
    }
    #[cfg(windows)]
    platform::init();
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            shared::errlog::write(error);
            ExitCode::FAILURE
        }
    }
}

fn verify(fetch: impl Fn(&str) -> Result<Value>) -> Result<u64> {
    let info = fetch(INFO)?;
    check(&info)?;
    let user = account(&info)?;
    let list = fetch(LIST)?;
    check(&list)?;
    let courses = list["courses"]
        .as_array()
        .ok_or("Thiếu danh sách môn học.")?;
    if courses.iter().any(|c| !c["assignments"].is_array()) {
        return Err("Thiếu danh sách bài tập.");
    }
    println!("Đọc được danh sách bài tập của {} môn.", courses.len());
    Ok(user)
}

fn authenticated(site: Site, mode: &str) -> Result<()> {
    let client = client()?;
    let verify_token = |token: &str| verify(|method| request(site, &client, token, method, None));
    if mode == "--live"
        && let Some(token) = login::saved(site)?
    {
        match verify_token(&token) {
            Err(INVALID_TOKEN) => println!("Phiên đã hết hạn. Đang kết nối lại…"),
            result => return result.map(|_| ()),
        }
    }
    if mode != "--token" {
        let token = login::browser(site)?;
        let user = verify_token(&token)?;
        let _pass = reminders::lock()?;
        reminders::prepare_login(site, user)?;
        login::save(site, &token)?;
        println!("Đã kiểm tra đăng nhập và lưu vào kho mật khẩu của máy.");
        return Ok(());
    }
    let token = rpassword::prompt_password("Token Web Services được cấp cho Lumus (nhập ẩn): ")
        .map_err(|_| "Cần terminal tương tác.")?;
    let token = token.trim();
    if token.is_empty() {
        return Err("Chưa nhập token.");
    }
    if token.contains(':') || token.contains(char::is_whitespace) {
        return Err("Chỉ nhập token Web Services, không dán cặp token.");
    }
    verify_token(token).map(|_| ())
}

fn legacy_dir(dir: &std::path::Path) -> std::path::PathBuf {
    dir.with_file_name(if dir.ends_with("lumus") {
        "courseflow"
    } else {
        "CourseFlow"
    })
}

fn verify_logout(errors: &mut Vec<String>) {
    // The legacy key is still read and migrated at login on every desktop OS.
    let legacy_flags = [true, false];
    for site in SITES.into_iter().chain([ui::gcal::ACCOUNT]) {
        if legacy_flags
            .iter()
            .any(|&old| !matches!(platform::read_login(site, old), Ok(None)))
        {
            errors.push(format!(
                "Chưa chắc đăng nhập {} đã được xoá khỏi kho mật khẩu của máy.",
                site.name
            ));
        }
    }
}

fn remove_user_dirs(config: &std::path::Path, data: &std::path::Path, errors: &mut Vec<String>) {
    for dir in [config, data] {
        if !dir.is_absolute()
            || !matches!(
                dir.file_name().and_then(|n| n.to_str()),
                Some("lumus" | "Lumus")
            )
        {
            errors.push(format!("Không xoá được {}.", dir.display()));
            continue;
        }
        for path in [dir, &legacy_dir(dir)] {
            if std::fs::remove_dir_all(path)
                .is_err_and(|e| e.kind() != std::io::ErrorKind::NotFound)
                || !matches!(path.try_exists(), Ok(false))
            {
                errors.push(format!("Không xoá được {}.", path.display()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn migration_preserves_existing_data() {
        use std::fs;
        let root = std::env::temp_dir().join(format!("lumus-upgrade-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        for (old, new) in [("courseflow", "lumus"), ("CourseFlow", "Lumus")] {
            let old = root.join(old);
            let new = root.join(new);
            fs::create_dir(&old).unwrap();
            let settings = [
                ("faculty", "cntt"),
                ("program", "tcta"),
                ("major", "CNTT"),
                ("theme", "dark"),
                ("text-scale", "110"),
                ("calendar-view", "month"),
                ("off", "fit"),
                ("sync-minutes", "30"),
                ("alerts.json", r#"{"flags":["Forum"]}"#),
                ("completed.json", r#"["d:fit:7","l:42"]"#),
                ("exam-choices.json", r#"{"a":"!","b":"@"}"#),
                ("personal.json", "[1]"),
                ("read.json", "[2]"),
                ("pinned.json", "[3]"),
                ("news-saved.json", "[4]"),
                ("news-ignored.json", "[5]"),
                ("lesson-changes.json", "[6]"),
                ("portal.json", "[7]"),
            ];
            for (file, contents) in settings {
                fs::write(old.join(file), contents).unwrap();
            }
            migrate_dir(&new).unwrap();
            migrate_dir(&new).unwrap();
            assert!(!old.exists());
            fs::create_dir(&old).unwrap();
            fs::write(old.join("faculty"), "other").unwrap();
            migrate_dir(&new).unwrap();
            assert_eq!(fs::read_to_string(new.join("faculty")).unwrap(), "cntt");
            for dir in [&old, &new] {
                fs::create_dir(dir.join("docs")).unwrap();
                fs::write(dir.join("docs/copy"), [1; 9000]).unwrap();
            }
            fs::write(old.join("unique"), "keep").unwrap();
            fs::write(old.join("faculty"), "math").unwrap();
            #[cfg(unix)]
            std::os::unix::fs::symlink(&new, old.join("linked")).unwrap();
            prune_duplicate(&old, &new).unwrap();
            prune_duplicate(&old, &new).unwrap();
            for (file, contents) in settings {
                assert_eq!(
                    fs::read_to_string(new.join(file)).unwrap(),
                    contents,
                    "{file}"
                );
            }
            assert!(!old.join("docs").exists());
            assert!(new.join("docs/copy").exists());
            assert!(old.join("unique").exists());
            assert_eq!(fs::read_to_string(old.join("faculty")).unwrap(), "math");
            let mut errors = vec![];
            remove_user_dirs(&new, &new, &mut errors);
            assert!(errors.is_empty(), "{errors:?}");
            assert!(!old.exists() && !new.exists());
        }
        fs::remove_dir(root).unwrap();
    }
    #[cfg(target_os = "linux")]
    #[test]
    fn nvidia_is_skipped_only_beside_another_card() {
        let cards = |v: &[&str]| v.iter().map(|v| v.to_string()).collect::<Vec<_>>();
        assert!(spare_nvidia(&cards(&["0x8086\n", "0x10de\n"])));
        assert!(!spare_nvidia(&cards(&["0x10de\n", "0x10de\n"])));
        assert!(!spare_nvidia(&cards(&["0x1002\n"])));
        assert!(!spare_nvidia(&[]));
    }
    #[test]
    fn verification_accepts_empty_and_team_only_accounts() {
        for list in [
            json!({"courses":[]}),
            json!({"courses":[{"assignments":[{"teamsubmission":1}]}]}),
        ] {
            verify(|method| match method {
                INFO => Ok(json!({"userid":7})),
                LIST => Ok(list.clone()),
                _ => panic!(),
            })
            .unwrap();
        }
    }
    #[test]
    fn uses_individual_assignment_instance() {
        probe(demo).unwrap();
    }
    #[test]
    fn cannot_confirm_access_on_empty_or_denied_results() {
        for data in [
            json!({"courses":[]}),
            json!({"errorcode":"invalidtoken"}),
            json!({"courses":[{}]}),
        ] {
            assert!(
                probe(|method, _| {
                    assert_eq!(method, LIST);
                    Ok(data.clone())
                })
                .is_err()
            );
        }
    }
    #[test]
    fn list_access_does_not_prove_status_access() {
        for status in [
            json!({"errorcode":"accessexception"}),
            json!({"lastattempt":{}}),
        ] {
            assert!(
                probe(|m, id| if m == LIST {
                    demo(m, id)
                } else {
                    Ok(status.clone())
                })
                .is_err()
            );
        }
    }
}
