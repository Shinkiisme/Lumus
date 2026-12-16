#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod agenda;
mod alerts;
mod icons;
mod login;
mod mcp;
#[cfg_attr(windows, path = "platform/windows.rs")]
#[cfg_attr(target_os = "linux", path = "platform/linux.rs")]
#[cfg_attr(target_os = "macos", path = "platform/macos.rs")]
mod platform;
mod preview;
mod reminders;
mod reveal;
mod search;
mod submission;
mod ui;

use reqwest::{blocking::Client, redirect::Policy};
use serde_json::{Value, json};
use std::{env, process::ExitCode, time::Duration};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Site {
    key: &'static str,
    url: &'static str,
    name: &'static str,
    // Link scheme the site sends the token back with; some sites ignore `urlscheme`.
    scheme: &'static str,
}
const SITES: [Site; 3] = [
    Site {
        key: "fit",
        url: "https://courses.fit.hcmus.edu.vn",
        name: "FIT",
        scheme: "lumus",
    },
    Site {
        key: "hcmus",
        url: "https://courses.hcmus.edu.vn",
        name: "HCMUS",
        scheme: "moodlemobile",
    },
    Site {
        key: "ctda",
        url: "https://courses.ctda.hcmus.edu.vn",
        name: "CTĐA",
        scheme: "moodlemobile",
    },
];
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Program {
    key: &'static str,
    name: &'static str,
}
const fn program(key: &'static str, name: &'static str) -> Program {
    Program { key, name }
}
const STANDARD: Program = program("chuan", "Chính quy đại trà");
const ENGLISH: Program = program("tcta", "Tăng cường tiếng Anh");
const ADVANCED: Program = program("tientien", "Tiên tiến");
const TALENT: Program = program("tainang", "Cử nhân tài năng");
const CLC: Program = program("clc", "Chất lượng cao");
const VIET_PHAP: Program = program("vietphap", "Việt – Pháp");
const PROGRAMS: [Program; 6] = [STANDARD, ENGLISH, ADVANCED, TALENT, CLC, VIET_PHAP];

type Major = (&'static str, &'static [Program]);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Faculty {
    key: &'static str,
    name: &'static str,
    majors: &'static [Major],
}
const fn faculty(key: &'static str, name: &'static str, majors: &'static [Major]) -> Faculty {
    Faculty { key, name, majors }
}
// 2026 admissions (tuyensinh.hcmus.edu.vn), plus CLC and Việt – Pháp for older cohorts.
const FACULTIES: [Faculty; 10] = [
    faculty(
        "cntt",
        "Công nghệ Thông tin",
        &[
            (
                "Công nghệ thông tin",
                &[STANDARD, ENGLISH, TALENT, CLC, VIET_PHAP],
            ),
            ("Kỹ thuật phần mềm", &[STANDARD, CLC]),
            ("Hệ thống thông tin", &[STANDARD, CLC]),
            ("Khoa học máy tính", &[STANDARD, ADVANCED, CLC]),
            ("Trí tuệ nhân tạo", &[STANDARD]),
        ],
    ),
    faculty(
        "toan",
        "Toán – Tin học",
        &[
            ("Toán học", &[STANDARD, TALENT]),
            ("Toán ứng dụng", &[STANDARD, ENGLISH]),
            ("Toán tin", &[STANDARD, ENGLISH]),
            ("Khoa học dữ liệu", &[STANDARD, ENGLISH]),
            ("Thống kê", &[STANDARD]),
        ],
    ),
    faculty(
        "vatly",
        "Vật lý – Vật lý Kỹ thuật",
        &[
            ("Vật lý học", &[STANDARD, ENGLISH, TALENT]),
            ("Công nghệ vật lý điện tử và tin học", &[STANDARD, ENGLISH]),
            ("Công nghệ bán dẫn", &[STANDARD, TALENT]),
            ("Kỹ thuật hạt nhân", &[STANDARD]),
            ("Vật lý y khoa", &[STANDARD, ENGLISH]),
            ("Hải dương học", &[STANDARD, ENGLISH]),
        ],
    ),
    faculty(
        "dtvt",
        "Điện tử – Viễn thông",
        &[
            ("Kỹ thuật điện tử – viễn thông", &[STANDARD, ENGLISH]),
            ("Thiết kế vi mạch", &[STANDARD]),
        ],
    ),
    faculty(
        "vatlieu",
        "Khoa học và Công nghệ Vật liệu",
        &[
            ("Khoa học vật liệu", &[STANDARD, ENGLISH]),
            ("Công nghệ vật liệu", &[STANDARD, ENGLISH]),
        ],
    ),
    faculty(
        "hoa",
        "Hóa học",
        &[
            ("Hóa học", &[STANDARD, ENGLISH, TALENT]),
            ("Công nghệ kỹ thuật hóa học", &[ENGLISH]),
        ],
    ),
    faculty(
        "sinh",
        "Sinh học – Công nghệ Sinh học",
        &[
            ("Sinh học", &[STANDARD, ENGLISH]),
            ("Công nghệ sinh học", &[STANDARD, ENGLISH]),
        ],
    ),
    faculty(
        "diachat",
        "Địa chất",
        &[
            ("Địa chất học", &[STANDARD]),
            ("Kinh tế đất đai", &[STANDARD]),
            ("Kỹ thuật địa chất", &[STANDARD]),
        ],
    ),
    faculty(
        "moitruong",
        "Môi trường",
        &[
            ("Khoa học môi trường", &[STANDARD, ENGLISH]),
            ("Quản lý tài nguyên và môi trường", &[STANDARD]),
            ("Công nghệ kỹ thuật môi trường", &[STANDARD]),
        ],
    ),
    faculty(
        "liennganh",
        "Khoa học Liên ngành",
        &[("Công nghệ giáo dục", &[STANDARD])],
    ),
];

impl Faculty {
    fn offers(self, major: Option<Major>, program: Program) -> bool {
        match major {
            Some((_, programs)) => programs.contains(&program),
            None => self
                .majors
                .iter()
                .any(|(_, programs)| programs.contains(&program)),
        }
    }
}

fn sites_for(faculty: Option<Faculty>, program: Option<Program>) -> &'static [Site] {
    match faculty {
        Some(f) if f.key != FACULTIES[0].key => &SITES[1..2],
        Some(_) if matches!(program, Some(ENGLISH | ADVANCED | CLC | VIET_PHAP)) => &SITES[1..],
        _ => &SITES[..2],
    }
}

#[derive(Default)]
struct Studies {
    faculty: Option<Faculty>,
    major: Option<Major>,
    program: Option<Program>,
}
impl Studies {
    fn saved() -> Self {
        let dir = platform::config_dir();
        let read = |name: &str| std::fs::read_to_string(dir.join(name)).unwrap_or_default();
        let key = read("faculty");
        let Some(faculty) = FACULTIES.into_iter().find(|f| f.key == key.trim()) else {
            return Self::default();
        };
        let name = read("major");
        let major = faculty.majors.iter().copied().find(|m| m.0 == name.trim());
        let key = read("program");
        let program = PROGRAMS
            .into_iter()
            .find(|p| p.key == key.trim() && faculty.offers(major, *p));
        Self {
            faculty: Some(faculty),
            major,
            program,
        }
    }
}

// Sites the user switched off, one key per line.
fn off_path() -> std::path::PathBuf {
    platform::config_dir().join("off")
}

fn saved_off() -> Vec<Site> {
    let text = std::fs::read_to_string(off_path()).unwrap_or_default();
    SITES
        .into_iter()
        .filter(|s| text.lines().any(|line| line == s.key))
        .collect()
}

fn synced_sites(studies: &Studies, off: &[Site]) -> Vec<Site> {
    let mut sites = sites_for(studies.faculty, studies.program).to_vec();
    sites.retain(|s| !off.contains(s));
    sites
}

const INFO: &str = "core_webservice_get_site_info";
const INVALID_TOKEN: &str = "Token không hợp lệ hoặc đã hết hạn.";
const COURSES: &str = "core_enrol_get_users_courses";
const LIST: &str = "mod_assign_get_assignments";
const QUIZZES: &str = "mod_quiz_get_quizzes_by_courses";
const ATTEMPTS: &str = "mod_quiz_get_user_attempts";
const STATUS: &str = "mod_assign_get_submission_status";
const FORUMS: &str = "mod_forum_get_forums_by_courses";
const DISCUSSIONS: &str = "mod_forum_get_forum_discussions";
type Result<T> = std::result::Result<T, &'static str>;

fn request(
    site: Site,
    client: &Client,
    token: &str,
    method: &str,
    id: Option<u64>,
) -> Result<Value> {
    let mut form = Vec::new();
    let assignid;
    if let Some(id) = id {
        assignid = id.to_string();
        let key = match method {
            DISCUSSIONS => "forumid",
            ATTEMPTS => "quizid",
            COURSES => "userid",
            _ => "assignid",
        };
        form.push((key, assignid.as_str()));
    }
    request_fields(site, client, token, method, &form)
}

fn request_fields(
    site: Site,
    client: &Client,
    token: &str,
    method: &str,
    fields: &[(&str, &str)],
) -> Result<Value> {
    let mut form = vec![
        ("wstoken", token),
        ("wsfunction", method),
        ("moodlewsrestformat", "json"),
    ];
    if method == STATUS {
        form.push(("moodlewssettingraw", "1"));
    }
    form.extend_from_slice(fields);
    let response = client
        .post(format!("{}/webservice/rest/server.php", site.url))
        .form(&form)
        .send()
        .map_err(|_| "Không kết nối được Courses.")?;
    if !response.status().is_success() {
        eprintln!("{method} HTTP {}", response.status());
        return Err("Courses không trả về kết quả thành công.");
    }
    response
        .json()
        .map_err(|_| "Phản hồi không phải JSON Moodle.")
}

fn check(data: &Value) -> Result<()> {
    if !data.is_object() {
        return Err("Sai định dạng Moodle.");
    }
    if data.get("exception").is_some() || data.get("errorcode").is_some() {
        return Err(match data["errorcode"].as_str() {
            Some("invalidtoken") => INVALID_TOKEN,
            Some("accessexception") => "Moodle từ chối quyền truy cập.",
            _ => "Moodle trả về lỗi.",
        });
    }
    if let Some(warnings) = data.get("warnings") {
        let warnings = warnings.as_array().ok_or("Sai định dạng cảnh báo.")?;
        if !warnings.is_empty() {
            let mut courses = 0;
            let mut modules = 0;
            for warning in warnings {
                match (warning["item"].as_str(), warning["warningcode"].as_str()) {
                    (Some("course"), Some("1" | "2")) => courses += 1,
                    (Some("module"), Some("1")) => modules += 1,
                    _ => (),
                }
            }
            eprintln!(
                "Có {} cảnh báo Moodle, dữ liệu có thể thiếu. Cảnh báo quyền truy cập ở cấp môn học: {courses}, cấp hoạt động: {modules}.",
                warnings.len()
            );
        }
    }
    Ok(())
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
            .map_err(|_| "Không dọn được tệp trùng trong hồ sơ CourseFlow.")?;
    }
    Ok(())
}

fn run() -> Result<()> {
    if matches!(
        env::args().nth(1).as_deref(),
        None | Some("--live" | "--login" | "--activate" | "--open" | "--remind" | "--mcp")
    ) {
        for path in [platform::config_dir(), platform::data_dir()] {
            migrate_dir(&path).map_err(
                |_| "Không chuyển được dữ liệu sang Lumus. Đóng phiên bản cũ và thử lại.",
            )?;
        }
    }
    match env::args().nth(1).as_deref() {
        #[cfg(any(windows, target_os = "linux"))]
        Some("--migrate") => {
            for path in [platform::config_dir(), platform::data_dir()] {
                migrate_dir(&path).map_err(|_| "Không chuyển được hồ sơ CourseFlow.")?;
            }
            #[cfg(target_os = "linux")]
            platform::maintain()?;
            prune_profiles()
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
        None => ui::run(false, None),
        Some("--open") => ui::run(false, Some(env::args().nth(2).unwrap_or_default())),
        #[cfg(windows)]
        Some("--activate") => platform::activate(),
        #[cfg(windows)]
        Some("--check-reminders") => platform::check_reminders("install"),
        #[cfg(windows)]
        Some("--register") => platform::protocols(false),
        #[cfg(windows)]
        Some("--unregister") => platform::protocols(true),
        #[cfg(target_os = "macos")]
        Some("--pdftotext") => platform::pdftotext(),
        #[cfg(target_os = "macos")]
        Some("--ocr") => platform::ocr(),
        #[cfg(any(windows, target_os = "macos"))]
        Some("--forget") => {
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
        Some("--help") => {
            println!(
                "Không tham số   Mở Lumus\n--remind Kiểm tra và gửi nhắc hạn một lần, không mở trình duyệt\n--mcp       Kết nối trợ lý AI qua stdio (cần mở ứng dụng)\n--preview   Xem giao diện mẫu ngoại tuyến\n--demo  Dữ liệu giả lập, không kết nối mạng\nChọn trang [fit|hcmus|ctda], mặc định fit.\n--login [fit|hcmus|ctda] Đăng nhập Courses bằng trình duyệt và lưu quyền\n--live [fit|hcmus|ctda] Dùng lại quyền đã lưu hoặc mở đăng nhập\n--token [fit|hcmus|ctda] Nhập token thủ công cho một lần chạy"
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
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn client() -> Result<Client> {
    client_with_timeout(Duration::from_secs(25))
}
fn client_with_timeout(timeout: Duration) -> Result<Client> {
    Client::builder()
        .redirect(Policy::none())
        .timeout(timeout)
        .build()
        .map_err(|_| "Không tạo được HTTPS client.")
}
fn account(info: &Value) -> Result<u64> {
    info["userid"]
        .as_u64()
        .filter(|id| *id > 0)
        .ok_or("Không xác định được tài khoản Moodle.")
}

fn verify(fetch: impl Fn(&str) -> Result<Value>) -> Result<()> {
    let info = fetch(INFO)?;
    check(&info)?;
    account(&info)?;
    let list = fetch(LIST)?;
    check(&list)?;
    let courses = list["courses"]
        .as_array()
        .ok_or("Thiếu danh sách môn học.")?;
    if courses.iter().any(|c| !c["assignments"].is_array()) {
        return Err("Thiếu danh sách bài tập.");
    }
    println!("Đọc được danh sách bài tập của {} môn.", courses.len());
    Ok(())
}

fn authenticated(site: Site, mode: &str) -> Result<()> {
    let client = client()?;
    let verify_token = |token: &str| verify(|method| request(site, &client, token, method, None));
    if mode == "--live"
        && let Some(token) = login::saved(site)?
    {
        match verify_token(&token) {
            Err(INVALID_TOKEN) => println!("Phiên đã hết hạn. Đang kết nối lại…"),
            result => return result,
        }
    }
    if mode != "--token" {
        let token = login::browser(site)?;
        verify_token(&token)?;
        login::save(site, &token)?;
        println!("Đã kiểm tra quyền và lưu vào kho khóa hệ thống.");
        return Ok(());
    }
    let token = rpassword::prompt_password("Token Web Services được cấp cho Lumus (nhập ẩn): ")
        .map_err(|_| "Cần terminal tương tác.")?;
    if token.trim().is_empty() {
        return Err("Chưa nhập token.");
    }
    verify_token(token.trim())
}

fn legacy_dir(dir: &std::path::Path) -> std::path::PathBuf {
    dir.with_file_name(if dir.ends_with("lumus") {
        "courseflow"
    } else {
        "CourseFlow"
    })
}

fn verify_logout(errors: &mut Vec<String>) {
    for site in SITES.into_iter().chain([ui::gcal::ACCOUNT]) {
        if [true, false]
            .into_iter()
            .any(|old| !matches!(platform::read_login(site, old), Ok(None)))
        {
            errors.push(format!(
                "Không xác nhận được đã xoá đăng nhập {}.",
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
            fs::write(old.join("faculty"), "cntt").unwrap();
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
