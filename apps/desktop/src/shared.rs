// Shared by the desktop app and the Android core: sites, studies and Moodle requests.
use crate::platform;
use reqwest::{blocking::Client, redirect::Policy};
use serde_json::Value;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Site {
    pub(crate) key: &'static str,
    pub(crate) url: &'static str,
    pub(crate) name: &'static str,
    // Link scheme the site sends the token back with; some sites ignore `urlscheme`.
    pub(crate) scheme: &'static str,
}
pub(crate) const SITES: [Site; 3] = [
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
pub(crate) struct Program {
    pub(crate) key: &'static str,
    pub(crate) name: &'static str,
}
pub(crate) const fn program(key: &'static str, name: &'static str) -> Program {
    Program { key, name }
}
pub(crate) const STANDARD: Program = program("chuan", "Chính quy đại trà");
pub(crate) const ENGLISH: Program = program("tcta", "Tăng cường tiếng Anh");
pub(crate) const ADVANCED: Program = program("tientien", "Tiên tiến");
pub(crate) const TALENT: Program = program("tainang", "Cử nhân tài năng");
pub(crate) const CLC: Program = program("clc", "Chất lượng cao");
pub(crate) const VIET_PHAP: Program = program("vietphap", "Việt – Pháp");
pub(crate) const PROGRAMS: [Program; 6] = [STANDARD, ENGLISH, ADVANCED, TALENT, CLC, VIET_PHAP];

pub(crate) type Major = (&'static str, &'static [Program]);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Faculty {
    pub(crate) key: &'static str,
    pub(crate) name: &'static str,
    pub(crate) majors: &'static [Major],
}
pub(crate) const fn faculty(
    key: &'static str,
    name: &'static str,
    majors: &'static [Major],
) -> Faculty {
    Faculty { key, name, majors }
}
// 2026 admissions (tuyensinh.hcmus.edu.vn), plus CLC and Việt – Pháp for older cohorts.
pub(crate) const FACULTIES: [Faculty; 10] = [
    faculty(
        "cntt",
        "Công nghệ Thông tin",
        &[
            (
                "Công nghệ thông tin",
                &[STANDARD, ENGLISH, TALENT, CLC, VIET_PHAP],
            ),
            ("Kỹ thuật phần mềm", &[STANDARD, ENGLISH, CLC]),
            ("Hệ thống thông tin", &[STANDARD, ENGLISH, CLC]),
            ("Khoa học máy tính", &[STANDARD, ENGLISH, ADVANCED, CLC]),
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
    pub(crate) fn offers(self, major: Option<Major>, program: Program) -> bool {
        match major {
            Some((_, programs)) => programs.contains(&program),
            None => self
                .majors
                .iter()
                .any(|(_, programs)| programs.contains(&program)),
        }
    }
    pub(crate) fn available_programs(self, major: Option<Major>) -> Vec<Program> {
        PROGRAMS
            .into_iter()
            .filter(|p| self.offers(major, *p))
            .collect()
    }
}

pub(crate) fn is_fit_ctda(faculty: Option<Faculty>, program: Option<Program>) -> bool {
    matches!(faculty, Some(f) if f.key == FACULTIES[0].key)
        && matches!(program, Some(ENGLISH | ADVANCED | CLC | VIET_PHAP))
}

pub(crate) fn sites_for(faculty: Option<Faculty>, program: Option<Program>) -> &'static [Site] {
    match faculty {
        Some(f) if f.key != FACULTIES[0].key => &SITES[1..2],
        Some(_) if matches!(program, Some(ENGLISH | ADVANCED | CLC | VIET_PHAP)) => &SITES[1..],
        _ => &SITES[..2],
    }
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Studies {
    pub(crate) faculty: Option<Faculty>,
    pub(crate) major: Option<Major>,
    pub(crate) program: Option<Program>,
}
impl Studies {
    pub(crate) fn saved() -> Self {
        let dir = platform::config_dir();
        let read = |name: &str| std::fs::read_to_string(dir.join(name)).unwrap_or_default();
        let key = read("faculty");
        let Some(faculty) = FACULTIES.into_iter().find(|f| f.key == key.trim()) else {
            return Self::default();
        };
        let name = read("major");
        let major = faculty
            .majors
            .iter()
            .copied()
            .find(|m| m.0 == name.trim())
            .or_else(|| (faculty.majors.len() == 1).then_some(faculty.majors[0]));
        let key = read("program");
        let mut program = PROGRAMS
            .into_iter()
            .find(|p| p.key == key.trim() && faculty.offers(major, *p));
        if program.is_none() {
            let available = faculty.available_programs(major);
            if available.len() == 1 {
                program = Some(available[0]);
            }
        }
        Self {
            faculty: Some(faculty),
            major,
            program,
        }
    }
    pub(crate) fn is_fit_ctda(&self) -> bool {
        is_fit_ctda(self.faculty, self.program)
    }
    pub(crate) fn portal_supported(&self) -> bool {
        !self.is_fit_ctda()
    }
}

// Sites the user switched off, one key per line.
pub(crate) fn off_path() -> std::path::PathBuf {
    platform::config_dir().join("off")
}

pub(crate) fn saved_off() -> Vec<Site> {
    let text = std::fs::read_to_string(off_path()).unwrap_or_default();
    SITES
        .into_iter()
        .filter(|s| text.lines().any(|line| line == s.key))
        .collect()
}

pub(crate) fn synced_sites(studies: &Studies, off: &[Site]) -> Vec<Site> {
    let mut sites = sites_for(studies.faculty, studies.program).to_vec();
    sites.retain(|s| !off.contains(s));
    sites
}

pub(crate) const INFO: &str = "core_webservice_get_site_info";
// The login helper prints these and the app matches them back, so they live in one place.
pub(crate) const OFFLINE: &str = "Không kết nối được Courses. Kiểm tra mạng rồi thử lại.";
pub(crate) const DOWN: &str = "Courses đang trục trặc. Thử lại sau ít phút.";
pub(crate) const DENIED: &str = "Courses không cho Lumus xem mục này. Hãy đăng nhập lại.";
pub(crate) const FAILED: &str = "Courses báo lỗi. Thử lại sau ít phút.";
pub(crate) const INVALID_TOKEN: &str = "Phiên đăng nhập đã hết hạn. Hãy đăng nhập lại.";
pub(crate) const UNREADABLE: &str =
    "Courses gửi về dữ liệu mà Lumus không đọc được. Thử lại sau ít phút.";
pub(crate) const COURSES: &str = "core_enrol_get_users_courses";
pub(crate) const LIST: &str = "mod_assign_get_assignments";
pub(crate) const QUIZZES: &str = "mod_quiz_get_quizzes_by_courses";
pub(crate) const ATTEMPTS: &str = "mod_quiz_get_user_attempts";
pub(crate) const STATUS: &str = "mod_assign_get_submission_status";
pub(crate) const FORUMS: &str = "mod_forum_get_forums_by_courses";
pub(crate) const DISCUSSIONS: &str = "mod_forum_get_forum_discussions";
pub(crate) type Result<T> = std::result::Result<T, &'static str>;

// The configured list contains at most three independent Moodle hosts. Keep caller order.
pub(crate) fn across_sites<T: Send>(sites: &[Site], f: impl Fn(Site) -> T + Sync) -> Vec<T> {
    if sites.len() < 2 {
        return sites.iter().copied().map(f).collect();
    }
    std::thread::scope(|scope| {
        let jobs: Vec<_> = sites.iter().map(|site| scope.spawn(|| f(*site))).collect();
        jobs.into_iter().map(|job| job.join().unwrap()).collect()
    })
}

struct Metadata {
    session: [u8; 32],
    at: std::time::Instant,
    info: Value,
    courses: Option<Value>,
}

static METADATA: [std::sync::Mutex<Option<Metadata>>; SITES.len()] =
    [const { std::sync::Mutex::new(None) }; SITES.len()];

#[cfg(lumus_mobile)]
pub(crate) fn forget_metadata() {
    for slot in &METADATA {
        *slot.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

fn metadata(site: Site) -> &'static std::sync::Mutex<Option<Metadata>> {
    &METADATA[SITES.iter().position(|s| *s == site).unwrap()]
}

// Only for display and matching. Login, submission and authorization always check live.
pub(crate) fn site_data(site: Site, http: &Client, token: &str, courses: bool) -> Result<Value> {
    use sha2::{Digest, Sha256};
    let session = Sha256::digest(token.as_bytes()).into();
    let mut slot = metadata(site).lock().unwrap_or_else(|e| e.into_inner());
    if slot
        .as_ref()
        .is_none_or(|m| m.session != session || m.at.elapsed() >= Duration::from_secs(60))
    {
        let info = request(site, http, token, INFO, None)?;
        check(&info)?;
        account(&info)?;
        *slot = Some(Metadata {
            session,
            at: std::time::Instant::now(),
            info,
            courses: None,
        });
    }
    let m = slot.as_mut().unwrap();
    if !courses {
        return Ok(m.info.clone());
    }
    if let Some(data) = &m.courses {
        return Ok(data.clone());
    }
    let data = request(site, http, token, COURSES, Some(account(&m.info)?))?;
    if data.is_array() {
        m.courses = Some(data.clone());
    }
    Ok(data)
}

pub(crate) fn request(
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

pub(crate) fn request_fields(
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
        .map_err(|_| OFFLINE)?;
    if !response.status().is_success() {
        eprintln!("{method} HTTP {}", response.status());
        return Err(DOWN);
    }
    response.json().map_err(|_| UNREADABLE)
}

pub(crate) fn check(data: &Value) -> Result<()> {
    if !data.is_object() {
        return Err(UNREADABLE);
    }
    if data.get("exception").is_some() || data.get("errorcode").is_some() {
        return Err(match data["errorcode"].as_str() {
            Some("invalidtoken") => INVALID_TOKEN,
            Some("accessexception") => DENIED,
            _ => FAILED,
        });
    }
    if let Some(warnings) = data.get("warnings") {
        let warnings = warnings.as_array().ok_or(UNREADABLE)?;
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

pub(crate) fn client() -> Result<Client> {
    client_with_timeout(Duration::from_secs(25))
}
pub(crate) fn client_with_timeout(timeout: Duration) -> Result<Client> {
    static CLIENTS: std::sync::LazyLock<
        std::sync::Mutex<std::collections::BTreeMap<Duration, Client>>,
    > = std::sync::LazyLock::new(Default::default);
    let mut clients = CLIENTS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(client) = clients.get(&timeout) {
        return Ok(client.clone());
    }
    let client = Client::builder()
        // hcmus.edu.vn skips its page cache for requests without one, ~3 s instead of 0.1 s.
        .user_agent(concat!("Lumus/", env!("CARGO_PKG_VERSION")))
        .redirect(Policy::none())
        .timeout(timeout)
        .build()
        .map_err(|_| "Không thiết lập được kết nối an toàn. Hãy mở lại Lumus.")?;
    clients.insert(timeout, client.clone());
    Ok(client)
}
pub(crate) fn account(info: &Value) -> Result<u64> {
    info["userid"]
        .as_u64()
        .filter(|id| *id > 0)
        .ok_or("Không nhận ra tài khoản Courses. Hãy đăng nhập lại.")
}

pub(crate) fn read_optional<T: serde::de::DeserializeOwned>(
    path: std::path::PathBuf,
) -> Result<Option<T>> {
    const ERR: &str = "Không đọc được dữ liệu đã lưu trên máy. Lumus tạm dừng đồng bộ lịch.";
    match std::fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map(Some).map_err(|_| ERR),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err(ERR),
    }
}
pub(crate) static SAVE_FAILED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

#[cfg(test)]
mod performance_tests {
    use super::*;
    #[test]
    fn parallel_results_keep_site_order() {
        let sites = [SITES[1], SITES[0]];
        let barrier = std::sync::Barrier::new(2);
        let loaded = across_sites(&sites, |s| {
            barrier.wait();
            s.key
        });
        assert_eq!(loaded, ["hcmus", "fit"]);
        assert!(across_sites(&[], |s| s.key).is_empty());
    }
    #[test]
    fn ctda_detection_and_major_programs_match_study_tracks() {
        let fit = FACULTIES[0];
        for major_name in [
            "Kỹ thuật phần mềm",
            "Hệ thống thông tin",
            "Khoa học máy tính",
        ] {
            let major = fit
                .majors
                .iter()
                .copied()
                .find(|m| m.0 == major_name)
                .unwrap();
            assert!(fit.offers(Some(major), ENGLISH), "{major_name}");
        }
        assert!(is_fit_ctda(Some(fit), Some(ENGLISH)));
        assert!(is_fit_ctda(Some(fit), Some(ADVANCED)));
        assert!(is_fit_ctda(Some(fit), Some(CLC)));
        assert!(is_fit_ctda(Some(fit), Some(VIET_PHAP)));
        assert!(!is_fit_ctda(Some(fit), Some(STANDARD)));
        assert!(!is_fit_ctda(Some(fit), Some(TALENT)));
        assert!(!is_fit_ctda(Some(FACULTIES[5]), Some(ENGLISH)));

        let hoa = FACULTIES[5];
        let cnkthh = hoa
            .majors
            .iter()
            .copied()
            .find(|m| m.0 == "Công nghệ kỹ thuật hóa học")
            .unwrap();
        assert_eq!(hoa.available_programs(Some(cnkthh)), vec![ENGLISH]);
        assert_eq!(FACULTIES[9].available_programs(None), vec![STANDARD]);
    }
}
