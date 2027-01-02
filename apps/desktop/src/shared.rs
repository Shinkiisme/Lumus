// Shared by the desktop app and the Android core: sites, studies and Moodle requests.
// Declared here so the Android core, which builds this file, has it too.
#[path = "errlog.rs"]
pub(crate) mod errlog;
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
pub(crate) const PROGRAMS: [Program; 4] = [STANDARD, ENGLISH, ADVANCED, TALENT];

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
// Available profiles across cohorts, including older published curricula; CLC was renamed to Tăng cường tiếng Anh (ENGLISH).
#[path = "academic.rs"]
pub(crate) mod academic;
pub(crate) static FACULTIES: std::sync::LazyLock<[Faculty; 10]> =
    std::sync::LazyLock::new(academic::faculties);
const BASE_FACULTIES: [Faculty; 10] = [
    faculty(
        "cntt",
        "Công nghệ Thông tin",
        &[
            ("Công nghệ thông tin", &[STANDARD, ENGLISH, TALENT]),
            ("Kỹ thuật phần mềm", &[STANDARD, ENGLISH]),
            ("Hệ thống thông tin", &[STANDARD, ENGLISH]),
            ("Khoa học máy tính", &[STANDARD, ENGLISH, ADVANCED]),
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
            ("Thiết kế vi mạch", &[STANDARD, TALENT]),
        ],
    ),
    faculty(
        "vatlieu",
        "Khoa học và Công nghệ Vật liệu",
        &[
            ("Khoa học vật liệu", &[STANDARD, ENGLISH]),
            ("Công nghệ vật liệu", &[STANDARD, ENGLISH, TALENT]),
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

pub(crate) fn preferred_program(major: Option<Major>) -> Option<Program> {
    match major {
        Some(("Thiết kế vi mạch", _)) => Some(TALENT),
        _ => None,
    }
}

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
        && matches!(program, Some(ENGLISH | ADVANCED))
}

pub(crate) fn sites_for(faculty: Option<Faculty>, program: Option<Program>) -> &'static [Site] {
    match faculty {
        Some(f) if f.key != FACULTIES[0].key => &SITES[1..2],
        Some(_) if matches!(program, Some(ENGLISH | ADVANCED)) => &SITES[1..],
        _ => &SITES[..2],
    }
}

pub(crate) fn normalize_program_key(key: &str) -> &str {
    match key.trim() {
        "clc" => ENGLISH.key,
        other => other,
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
        let normalized_key = normalize_program_key(&key);
        let mut program = PROGRAMS
            .into_iter()
            .find(|p| p.key == normalized_key && faculty.offers(major, *p))
            .or_else(|| preferred_program(major));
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
    pub(crate) fn is_project(&self) -> bool {
        matches!(self.program, Some(ENGLISH | ADVANCED))
    }
    pub(crate) fn term(&self, day: chrono::NaiveDate) -> (i32, u8) {
        if self.is_project() {
            project_term(day)
        } else {
            current_term(day)
        }
    }
    pub(crate) fn is_fit_ctda(&self) -> bool {
        is_fit_ctda(self.faculty, self.program)
    }
    pub(crate) fn portal_file(&self) -> &'static str {
        if !self.is_fit_ctda() {
            "portal.json"
        } else if self.program == Some(ADVANCED) {
            "portal-apcs.json"
        } else {
            "portal-tcta.json"
        }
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
pub(crate) const CONTENTS: &str = "core_course_get_contents";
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
pub(crate) fn site_data(site: Site, http: &Http, token: &str, courses: bool) -> Result<Value> {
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

pub(crate) fn active_courses(site: Site, client: &Http, token: &str) -> Result<Option<Vec<u64>>> {
    match site_data(site, client, token, true) {
        Ok(Value::Array(list)) if !list.is_empty() => Ok(Some(active_course_ids(
            &list,
            Studies::saved().is_project(),
            chrono::Local::now().naive_local(),
        ))),
        Err(INVALID_TOKEN) => Err(INVALID_TOKEN),
        _ => Ok(None),
    }
}

pub(crate) fn current_term(day: chrono::NaiveDate) -> (i32, u8) {
    use chrono::Datelike;
    let start = |y| {
        academic::starts(false, y).unwrap_or_else(|| {
            [(9, 1), (2, 1), (7, 1)]
                .map(|(m, d)| chrono::NaiveDate::from_ymd_opt(y + i32::from(m < 9), m, d).unwrap())
        })
    };
    let year = day.year() - i32::from(day < start(day.year())[0]);
    (year, start(year).partition_point(|&d| d <= day) as u8)
}

// Week 1 in the published CTĐA plans (shared by all faculties). Keep the
// preceding term through its exam period. Approximate only unpublished years.
fn project_starts(year: i32) -> [chrono::NaiveDate; 3] {
    if let Some(dates) = academic::starts(true, year) {
        return dates;
    }
    let dates = match year {
        2025 => [(10, 6), (1, 12), (5, 18)],
        2026 => [(9, 28), (1, 4), (5, 10)],
        _ => [(9, 28), (1, 8), (5, 15)],
    };
    dates.map(|(m, d)| chrono::NaiveDate::from_ymd_opt(year + i32::from(m < 9), m, d).unwrap())
}
pub(crate) fn project_term(day: chrono::NaiveDate) -> (i32, u8) {
    use chrono::Datelike;
    let year = day.year() - i32::from(day < project_starts(day.year())[0]);
    let starts = project_starts(year);
    (year, starts.partition_point(|&d| d <= day) as u8)
}

fn parse_academic_year_token(raw: &str) -> Option<i32> {
    let token = raw.trim().trim_start_matches("NH");
    if let Some((a, b)) = token.split_once('-') {
        if a.len() == 2
            && b.len() == 2
            && a.bytes().all(|c| c.is_ascii_digit())
            && b.bytes().all(|c| c.is_ascii_digit())
        {
            let y1: i32 = a.parse().ok()?;
            let y2: i32 = b.parse().ok()?;
            return ((20..=99).contains(&y1) && y2 == (y1 + 1) % 100).then_some(2000 + y1);
        }
        if a.len() == 4
            && b.len() == 4
            && a.bytes().all(|c| c.is_ascii_digit())
            && b.bytes().all(|c| c.is_ascii_digit())
        {
            let y1: i32 = a.parse().ok()?;
            let y2: i32 = b.parse().ok()?;
            return ((2020..=2099).contains(&y1) && y2 == y1 + 1).then_some(y1);
        }
        return None;
    }
    if token.len() == 4 && token.bytes().all(|c| c.is_ascii_digit()) {
        let y1: i32 = token[..2].parse().ok()?;
        let y2: i32 = token[2..].parse().ok()?;
        return ((20..=99).contains(&y1) && y2 == (y1 + 1) % 100).then_some(2000 + y1);
    }
    None
}

fn parse_term_pair(year: &str, hk: &str) -> Option<(i32, u8)> {
    let hk: u8 = hk.parse().ok()?;
    if !(1..=3).contains(&hk) {
        return None;
    }
    if let Some(y) = parse_academic_year_token(year) {
        return Some((y, hk));
    }
    if year.len() == 4 && year.bytes().all(|b| b.is_ascii_digit()) {
        let full: i32 = year.parse().ok()?;
        return (2000..=2099).contains(&full).then_some((full, hk));
    }
    None
}

pub(crate) fn parse_course_term(short: &str) -> Option<(i32, u8)> {
    let parts: Vec<&str> = short.split('_').map(str::trim).collect();
    if let Some(first) = parts.first()
        && let Some(fit) = first.strip_prefix("CQ")
        && let Some((year, hk)) = fit.split_once("HK")
        && let Some(term) = parse_term_pair(year, hk)
    {
        return Some(term);
    }
    if parts.len() >= 2 {
        let raw = parts[1].trim_start_matches("NH");
        if raw.len() == 5
            && let Some((year, hk)) = raw.split_at_checked(4)
            && let Some(term) = parse_term_pair(year, hk)
        {
            return Some(term);
        }
        if parts.len() >= 3
            && let Some(term) = parse_term_pair(raw, parts[2].trim_start_matches("HK"))
        {
            return Some(term);
        }
    }
    for (idx, part) in parts.iter().enumerate() {
        let raw = part.trim_start_matches("NH");
        if raw.len() == 5
            && let Some((year, hk)) = raw.split_at_checked(4)
            && let Some(term) = parse_term_pair(year, hk)
        {
            return Some(term);
        }
        if let Some(next) = parts.get(idx + 1) {
            if let Some(term) = parse_term_pair(raw, next.trim_start_matches("HK")) {
                return Some(term);
            }
            if let Some(hk) = raw.strip_prefix("HK")
                && let Some(y) = parse_academic_year_token(next)
                && let Ok(hk_num) = hk.parse::<u8>()
                && (1..=3).contains(&hk_num)
            {
                return Some((y, hk_num));
            }
        }
        if let Some((year, hk)) = raw.split_once("HK")
            && let Some(term) = parse_term_pair(year, hk)
        {
            return Some(term);
        }
    }
    None
}

pub(crate) fn parse_course_academic_year(text: &str) -> Option<i32> {
    text.split(|c: char| !c.is_ascii_alphanumeric() && c != '-')
        .find_map(parse_academic_year_token)
}

pub(crate) fn term_from_startdate(start: i64) -> Option<(i32, u8)> {
    use chrono::Datelike;
    if start <= 0 {
        return None;
    }
    let day = chrono::DateTime::from_timestamp(start, 0)?
        .with_timezone(&chrono::Local)
        .date_naive();
    let y = day.year();
    Some(match (day.month(), day.day()) {
        (8, 10..=31) | (9..=12, _) => (y, 1),
        (1, 1..=14) => (y - 1, 1),
        (1, 15..=31) | (2..=5, _) | (6, 1..=14) => (y - 1, 2),
        _ => (y - 1, 3),
    })
}

pub(crate) fn course_inactive(c: &Value, now_ts: i64) -> bool {
    if c["completed"].as_bool() == Some(true) || c["hidden"].as_bool() == Some(true) {
        return true;
    }
    let end = c["enddate"].as_i64().unwrap_or(0);
    end > 0 && end < now_ts - 14 * 86_400
}

pub(crate) fn active_course_ids(
    courses: &[Value],
    project: bool,
    now: chrono::NaiveDateTime,
) -> Vec<u64> {
    use chrono::Datelike;
    let now_ts = now
        .and_local_timezone(chrono::Local)
        .earliest()
        .map_or_else(|| now.and_utc().timestamp(), |dt| dt.timestamp());
    let cur = if project {
        project_term(now.date())
    } else {
        current_term(now.date())
    };
    let ord = |(y, hk): (i32, u8)| y * 3 + i32::from(hk);
    let handover = if let Some(starts) = academic::starts(project, cur.0) {
        (now.date() - starts[cur.1 as usize - 1]).num_days() < 30
    } else if project {
        (now.date() - project_starts(cur.0)[cur.1 as usize - 1]).num_days() < 30
    } else {
        matches!(now.date().month(), 9 | 2 | 7)
    };
    let mut ids = Vec::new();
    let mut all = Vec::new();
    for c in courses {
        let Some(id) = c["id"].as_u64().filter(|id| *id > 0) else {
            continue;
        };
        let start = c["startdate"].as_i64().unwrap_or(0);
        let short = c["shortname"].as_str();
        all.push((start, id));
        let keep = if course_inactive(c, now_ts) {
            false
        } else if let Some(term) = short.and_then(parse_course_term) {
            ord(term) >= ord(cur) || (handover && ord(term) == ord(cur) - 1)
        } else if let Some(year) = short.and_then(parse_course_academic_year) {
            year >= cur.0 || (handover && cur.1 == 1 && year == cur.0 - 1)
        } else {
            // A start date alone cannot tell this term's course from last term's, and syncing an
            // old course only costs requests, while skipping a current one loses its deadlines.
            !(start > 0 && start < now_ts - 210 * 86_400)
        };
        if keep {
            ids.push(id);
        }
    }
    if ids.is_empty() && !all.is_empty() {
        all.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
        ids.extend(all.into_iter().take(5).map(|(_, id)| id));
    }
    ids
}

pub(crate) fn request_courses(
    site: Site,
    client: &Http,
    token: &str,
    method: &str,
    course_ids: Option<&[u64]>,
) -> Result<Value> {
    let Some(ids) = course_ids.filter(|ids| !ids.is_empty()) else {
        return request(site, client, token, method, None);
    };
    let keys: Vec<String> = (0..ids.len()).map(|i| format!("courseids[{i}]")).collect();
    let vals: Vec<String> = ids.iter().map(u64::to_string).collect();
    let fields: Vec<(&str, &str)> = keys
        .iter()
        .zip(&vals)
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    request_fields(site, client, token, method, &fields)
}

pub(crate) fn request(
    site: Site,
    client: &Http,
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
            CONTENTS => "courseid",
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
    client: &Http,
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
        errlog::write(format_args!("{method} HTTP {}", response.status()));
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

/// The one shared client, so every caller reuses its connections, with one caller's time limit
/// on each request.
#[derive(Clone)]
pub(crate) struct Http {
    client: Client,
    limit: Option<Duration>,
}
impl Http {
    pub(crate) fn request(
        &self,
        method: reqwest::Method,
        url: impl reqwest::IntoUrl,
    ) -> reqwest::blocking::RequestBuilder {
        let request = self.client.request(method, url);
        match self.limit {
            Some(limit) => request.timeout(limit),
            None => request,
        }
    }
    pub(crate) fn get(&self, url: impl reqwest::IntoUrl) -> reqwest::blocking::RequestBuilder {
        self.request(reqwest::Method::GET, url)
    }
    pub(crate) fn head(&self, url: impl reqwest::IntoUrl) -> reqwest::blocking::RequestBuilder {
        self.request(reqwest::Method::HEAD, url)
    }
    pub(crate) fn post(&self, url: impl reqwest::IntoUrl) -> reqwest::blocking::RequestBuilder {
        self.request(reqwest::Method::POST, url)
    }
    pub(crate) fn put(&self, url: impl reqwest::IntoUrl) -> reqwest::blocking::RequestBuilder {
        self.request(reqwest::Method::PUT, url)
    }
}
impl From<Client> for Http {
    fn from(client: Client) -> Self {
        Self {
            client,
            limit: None,
        }
    }
}

pub(crate) fn client() -> Result<Http> {
    client_with_timeout(Duration::from_secs(25))
}
/// `timeout` bounds a whole request, its body included. Large files use `download_client`.
pub(crate) fn client_with_timeout(timeout: Duration) -> Result<Http> {
    Ok(Http {
        limit: Some(timeout),
        ..download_client()?
    })
}
/// No bound on the whole request: only a wait of 90 seconds with nothing arriving ends it.
pub(crate) fn download_client() -> Result<Http> {
    static CLIENT: std::sync::OnceLock<Client> = std::sync::OnceLock::new();
    if let Some(client) = CLIENT.get() {
        return Ok(client.clone().into());
    }
    let client = Client::builder()
        // hcmus.edu.vn skips its page cache for requests without one, ~3 s instead of 0.1 s.
        .user_agent(concat!("Lumus/", env!("CARGO_PKG_VERSION")))
        .redirect(Policy::none())
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(90))
        .build()
        .map_err(|_| "Không thiết lập được kết nối an toàn. Hãy mở lại Lumus.")?;
    Ok(CLIENT.get_or_init(|| client).clone().into())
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
    fn project_boundaries_are_shared_across_faculties() {
        for (m, d, expected) in [
            (1, 3, (2026, 1)),
            (1, 4, (2026, 2)),
            (5, 9, (2026, 2)),
            (5, 10, (2026, 3)),
        ] {
            let day = chrono::NaiveDate::from_ymd_opt(2027, m, d).unwrap();
            for faculty in [FACULTIES[0], FACULTIES[5]] {
                let mut studies = Studies {
                    faculty: Some(faculty),
                    program: Some(ENGLISH),
                    major: None,
                };
                assert_eq!(studies.term(day), expected);
                studies.program = Some(STANDARD);
                assert_eq!(studies.term(day), current_term(day));
            }
        }
    }
    #[test]
    fn course_term_and_active_course_filter() {
        use chrono::NaiveDate;
        use serde_json::json;

        let ts = |y, m, d| {
            NaiveDate::from_ymd_opt(y, m, d)
                .unwrap()
                .and_hms_opt(12, 0, 0)
                .unwrap()
                .and_local_timezone(chrono::Local)
                .earliest()
                .unwrap()
                .timestamp()
        };
        assert_eq!(parse_course_term("CQ2627HK1_CSC10007"), Some((2026, 1)));
        assert_eq!(parse_course_term("BAA00001_26271"), Some((2026, 1)));
        assert_eq!(parse_course_term("MTH00001_NH2026_HK1"), Some((2026, 1)));
        assert_eq!(parse_course_term("CSC10001_2526_HK2"), Some((2025, 2)));
        assert_eq!(parse_course_term("CHE00001_2024-2025_HK1"), Some((2024, 1)));
        assert_eq!(parse_course_term("HK2_25-26"), Some((2025, 2)));
        assert_eq!(parse_course_term("24-25_HK1"), Some((2024, 1)));
        assert_eq!(parse_course_term("GENERAL_NOTICE"), None);
        assert_eq!(parse_course_academic_year("2425_CS412_APCS23"), Some(2024));
        assert_eq!(
            parse_course_academic_year("CHE00001_Hóa đại cương 1_24HE1"),
            None
        );
        assert_eq!(parse_course_academic_year("MTH_24-25"), Some(2024));
        assert_eq!(parse_course_academic_year("MTH_2025-2026"), Some(2025));
        assert_eq!(term_from_startdate(0), None);
        assert_eq!(term_from_startdate(ts(2026, 8, 20)), Some((2026, 1)));
        assert_eq!(term_from_startdate(ts(2026, 7, 10)), Some((2025, 3)));
        assert_eq!(term_from_startdate(ts(2026, 1, 20)), Some((2025, 2)));
        assert_eq!(term_from_startdate(ts(2026, 1, 5)), Some((2025, 1)));

        let now = NaiveDate::from_ymd_opt(2026, 12, 19)
            .unwrap()
            .and_hms_opt(15, 0, 0)
            .unwrap();
        let now_ts = now
            .and_local_timezone(chrono::Local)
            .earliest()
            .unwrap()
            .timestamp();
        let courses = vec![
            json!({"id": 1, "shortname": "CQ2627HK1_CSC10007", "startdate": now_ts - 60 * 86_400, "enddate": 0}),
            json!({"id": 2, "shortname": "CQ2526HK2_CSC10002", "startdate": now_ts - 300 * 86_400, "enddate": 0}),
            json!({"id": 3, "shortname": "OLD_ENDED", "startdate": now_ts - 90 * 86_400, "enddate": now_ts - 20 * 86_400}),
            json!({"id": 4, "shortname": "RECENT_ENDED", "startdate": now_ts - 90 * 86_400, "enddate": now_ts - 5 * 86_400}),
            json!({"id": 5, "shortname": "UNKNOWN_RECENT", "startdate": now_ts - 30 * 86_400, "enddate": 0}),
            json!({"id": 6, "shortname": "UNKNOWN_OLD", "startdate": now_ts - 250 * 86_400, "enddate": 0}),
            json!({"id": 7, "shortname": "CQ2627HK2_FUTURE", "startdate": now_ts + 30 * 86_400, "enddate": 0}),
            json!({"id": 8, "shortname": "DONE_CURRENT", "startdate": now_ts - 30 * 86_400, "completed": true}),
            json!({"id": 9, "shortname": "HIDDEN_CURRENT", "startdate": now_ts - 30 * 86_400, "hidden": true}),
            json!({"id": 10, "shortname": "CHE00001_Hóa đại cương 1_24HE1", "startdate": ts(2026, 7, 7), "enddate": 0}),
            json!({"id": 11, "shortname": "NO_START", "startdate": 0}),
            json!({"id": 12, "shortname": "MTH00001_2425_LOP", "startdate": now_ts - 30 * 86_400}),
        ];
        // Unlabeled courses stay synced for 210 days; a past academic year in the name does not.
        assert_eq!(
            active_course_ids(&courses, false, now),
            vec![1, 4, 5, 7, 10, 11]
        );

        let all_old: Vec<Value> = (1..=7)
            .map(|id| json!({"id": id, "shortname": "CQ2425HK1_OLD", "startdate": now_ts - (400 - id) * 86_400, "enddate": 0}))
            .collect();
        assert_eq!(active_course_ids(&all_old, false, now), vec![7, 6, 5, 4, 3]);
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
        assert_eq!(PROGRAMS, [STANDARD, ENGLISH, ADVANCED, TALENT]);
        assert_eq!(normalize_program_key("clc"), ENGLISH.key);
        assert!(is_fit_ctda(Some(fit), Some(ENGLISH)));
        assert!(is_fit_ctda(Some(fit), Some(ADVANCED)));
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

#[cfg(test)]
#[test]
fn one_client_reuses_its_connection_and_unpacks_gzip() {
    use std::io::{BufRead, BufReader, Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    // One connection only: a second client would wait for another and time out.
    std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream);
        for _ in 0..2 {
            let mut asked = String::new();
            while !asked.ends_with("\r\n\r\n") {
                if reader.read_line(&mut asked).unwrap() == 0 {
                    return;
                }
            }
            assert!(asked.to_lowercase().contains("accept-encoding: gzip"));
            let mut body = vec![];
            flate2::read::GzEncoder::new(&b"unpacked"[..], flate2::Compression::fast())
                .read_to_end(&mut body)
                .unwrap();
            let mut answer = format!(
                "HTTP/1.1 200 OK\r\nContent-Encoding: gzip\r\nContent-Length: {}\r\n\r\n",
                body.len()
            )
            .into_bytes();
            answer.extend(body);
            reader.get_mut().write_all(&answer).unwrap();
        }
    });
    for client in [client(), client_with_timeout(Duration::from_secs(5))] {
        let response = client.unwrap().get(&url).send().unwrap();
        assert_eq!(response.text().unwrap(), "unpacked");
    }
}
