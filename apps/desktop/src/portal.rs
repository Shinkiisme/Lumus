// The student's own timetable and exams, read once a term from the HCMUS Portal by `lumus-portal`.
use super::*;
use chrono::{NaiveTime, Weekday};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

// Marks exam slots that exist only because the Portal listed them.
pub(super) const ADDRESS: &str = "https://new-portal4.hcmus.edu.vn/";
const WEBKIT: &str =
    "Máy chưa có thành phần để mở cửa sổ Portal. Cài gói webkit2gtk-4.1 rồi thử lại.";
#[cfg(not(lumus_mobile))]
const WEBVIEW2: &str = "Máy chưa có thành phần Microsoft Edge cần để mở cửa sổ Portal. Hãy cài lại Lumus hoặc cài \"Microsoft Edge WebView2 Runtime\" từ Microsoft, rồi bấm Thử lại.";
#[cfg(not(lumus_mobile))]
const MISSING: &str = "Lumus thiếu phần mở cửa sổ Portal. Hãy cài lại Lumus rồi thử lại.";
#[cfg(not(lumus_mobile))]
const TIMEOUT: &str = "Chờ quá 15 phút nên Lumus đã đóng cửa sổ Portal. Hãy thử lại.";
#[cfg(not(lumus_mobile))]
const CLOSED: &str =
    "Cửa sổ Portal đã đóng trước khi lấy xong. Hãy thử lại và giữ cửa sổ mở đến khi xong.";
#[cfg(not(lumus_mobile))]
pub(super) const CANCELLED: &str = "Đã huỷ lấy dữ liệu từ Portal.";
const TERM: &str = "Portal chưa mở học kỳ này nên chưa có lịch. Hãy thử lại sau.";
const READ: &str = "Chưa lấy được dữ liệu từ Portal. Hãy thử lại.";
const NETWORK: &str = "Portal không phản hồi. Thử lại sau ít phút.";
// Periods start at these times and last 50 minutes. Nguyễn Văn Cừ (cs1) and Linh Trung (cs2) differ.
const NVC: [(u32, u32); 15] = [
    (7, 0),
    (7, 50),
    (8, 40),
    (9, 40),
    (10, 30),
    (11, 20),
    (12, 50),
    (13, 40),
    (14, 30),
    (15, 30),
    (16, 20),
    (17, 10),
    (18, 0),
    (18, 50),
    (19, 40),
];
const LINH_TRUNG: [(u32, u32); 10] = [
    (7, 30),
    (8, 20),
    (9, 10),
    (10, 10),
    (11, 0),
    (12, 40),
    (13, 30),
    (14, 20),
    (15, 20),
    (16, 10),
];
// The longest a term's lessons run when Courses gives no end.
const WEEKS: u64 = 16;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) struct Data {
    // As the Portal writes it, such as "26-27/1".
    // As the Portal writes them, such as "26-27/1": the current term, and the next once it is listed.
    pub terms: Vec<String>,
    pub fetched: i64,
    pub classes: Vec<Class>,
    pub exams: Vec<Exam>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Class {
    #[serde(default)]
    pub term: String,
    pub code: String,
    pub name: String,
    pub group: String,
    pub kind: String,
    pub room: String,
    // Days from Monday.
    pub day: u32,
    pub start: NaiveTime,
    pub end: NaiveTime,
    pub from: NaiveDate,
    pub until: NaiveDate,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Exam {
    pub term: String,
    pub code: String,
    pub name: String,
    pub class: String,
    pub mid: bool,
    pub at: NaiveDateTime,
    pub room: String,
    pub place: String,
}
impl Data {
    // A few lessons around the sample week, for the preview window.
    // One full week counted from `now`, so the sample shows lessons on whatever day it is opened.
    pub(super) fn preview(now: NaiveDateTime) -> Self {
        let today = now.weekday().num_days_from_monday();
        let lesson = |code: &str, name: &str, room: &str, after: u32, first, last| {
            let (start, end) = hours(room, first, last).unwrap();
            Class {
                term: names(terms(now.date())[0]).0,
                code: code.into(),
                name: name.into(),
                group: "24TN".into(),
                kind: String::new(),
                room: room.into(),
                day: (today + after) % 7,
                start,
                end,
                from: now.date() - chrono::Days::new(90),
                until: now.date() + chrono::Days::new(30),
            }
        };
        Self {
            terms: vec!["26-27/1".into()],
            fetched: 0,
            classes: vec![
                lesson("CSC10121", "Kỹ năng mềm", "cs2:E105", 0, 6, 8),
                lesson("MTH00041", "Toán rời rạc", "cs2:B11", 0, 1, 3),
                lesson("CSC10006", "Cơ sở dữ liệu", "cs2:C23", 0, 9, 10),
                lesson("CSC10008", "Mạng máy tính", "cs2:B11", 1, 1, 3),
                lesson("CSC10007", "Hệ điều hành", "cs2:C31", 2, 3, 5),
                lesson("CSC10002", "Lập trình nâng cao", "cs2:D104", 2, 6, 8),
                lesson("CSC14003", "Trí tuệ nhân tạo", "cs2:E301", 5, 1, 3),
            ],
            exams: vec![],
        }
    }
}
impl Class {
    pub(super) fn on(&self, day: NaiveDate) -> bool {
        day.weekday().num_days_from_monday() == self.day && (self.from..=self.until).contains(&day)
    }
}
impl Exam {
    pub(super) fn location(&self) -> String {
        [self.room.as_str(), self.place.as_str()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", ")
    }
    // "2627-1", the term part of an exam slot's key.
    pub(super) fn term_key(term: &str) -> String {
        term.replace('-', "").replace('/', "-")
    }
}

#[derive(Deserialize)]
struct Raw {
    #[serde(default)]
    terms: Vec<Found>,
    error: Option<String>,
}
#[derive(Deserialize)]
struct Found {
    term: String,
    tables: Vec<Table>,
}
#[derive(Deserialize)]
struct Table {
    id: String,
    head: Vec<String>,
    rows: Vec<Vec<String>>,
}

#[path = "ctda.rs"]
mod ctda;
pub(super) fn active_load(studies: &crate::Studies) -> Data {
    super::read_optional(platform::data_dir().join(studies.portal_file()))
        .ok()
        .flatten()
        .unwrap_or_default()
}
pub(super) fn strict_load() -> Result<Data> {
    Ok(
        super::read_optional(platform::data_dir().join(crate::Studies::saved().portal_file()))?
            .unwrap_or_default(),
    )
}
pub(super) fn save(data: &Data) -> Result<()> {
    fs::create_dir_all(platform::data_dir()).map_err(|_| READ)?;
    reminders::save(
        &platform::data_dir().join(crate::Studies::saved().portal_file()),
        &serde_json::to_vec(data).map_err(|_| READ)?,
    )
}

// Current and following terms on the standard academic calendar.
pub(super) fn terms(day: NaiveDate) -> [(i32, u8); 2] {
    term_pair(crate::current_term(day))
}
fn term_pair(now: (i32, u8)) -> [(i32, u8); 2] {
    let next = if now.1 == 3 {
        (now.0 + 1, 1)
    } else {
        (now.0, now.1 + 1)
    };
    [now, next]
}
// "26-27/1" for the Portal; 2627 and 1 for Courses.
pub(super) fn names(term: (i32, u8)) -> (String, (u16, u8)) {
    let (a, b) = (term.0 % 100, (term.0 + 1) % 100);
    (
        format!("{a:02}-{b:02}/{}", term.1),
        ((a * 100 + b) as u16, term.1),
    )
}

// Opens the Portal window and waits until the student has signed in and the term was read.
#[cfg(not(lumus_mobile))]
pub(super) fn fetch(
    sites: Vec<Site>,
    now: NaiveDateTime,
    cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> Result<Data> {
    use std::{io::Read, sync::atomic::Ordering};
    let studies = crate::Studies::saved();
    let asked: Vec<String> = term_pair(studies.term(now.date()))
        .into_iter()
        .map(|t| names(t).0)
        .collect();
    let exe = std::env::current_exe()
        .map_err(|_| MISSING)?
        .with_file_name(if cfg!(windows) {
            "lumus-portal.exe"
        } else {
            "lumus-portal"
        });
    if !exe.is_file() {
        return Err(MISSING);
    }
    const LIMIT: u64 = 2 << 20;
    let mut cmd = std::process::Command::new(exe);
    let ctda = studies.is_fit_ctda();
    cmd.arg(platform::data_dir().join("portal-webview"))
        .args(if ctda {
            vec!["ctda".into(), ctda::current(&studies, now.date())]
        } else {
            asked.clone()
        })
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::process::CommandExt;
        let parent = unsafe { libc::getpid() };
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
    }
    let mut child = cmd.spawn().map_err(|_| MISSING)?;
    let mut out_pipe = child.stdout.take();
    let mut err_pipe = child.stderr.take();
    let read_out = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(p) = out_pipe.take() {
            let _ = p.take(LIMIT + 1).read_to_end(&mut buf);
        }
        buf
    });
    let read_err = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(p) = err_pipe.take() {
            let _ = p.take(LIMIT + 1).read_to_end(&mut buf);
        }
        buf
    });
    let dates = std::thread::spawn(move || {
        if ctda {
            vec![]
        } else {
            course_dates(sites, now)
        }
    });
    let status = loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = read_out.join();
            let _ = read_err.join();
            let _ = dates.join();
            return Err(CANCELLED);
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(MISSING);
            }
        }
    };
    let stdout = read_out.join().unwrap_or_default();
    let stderr = read_err.join().unwrap_or_default();
    if !status.success() {
        let error = String::from_utf8_lossy(&stderr).to_lowercase();
        return Err(if error.contains("timed out") {
            TIMEOUT
        } else if cfg!(windows) && error.contains("webview2-missing") {
            WEBVIEW2
        } else if cfg!(target_os = "linux") && error.contains("webkit") {
            WEBKIT
        } else {
            CLOSED
        });
    }
    if studies != crate::Studies::saved() {
        return Err(READ);
    }
    if ctda {
        return ctda::import(&stdout, &studies, now);
    }
    let raw: Raw = serde_json::from_slice(&stdout).map_err(|_| READ)?;
    if raw.error.is_some() {
        return parse(raw, &asked, &[], now);
    }
    parse(raw, &asked, &dates.join().unwrap_or_default(), now)
}

fn course_dates(sites: Vec<Site>, now: NaiveDateTime) -> Vec<BTreeMap<String, (i64, i64)>> {
    let courses = term_pair(crate::Studies::saved().term(now.date())).map(|term| names(term).1);
    exams::course_dates(sites, &courses)
}

// Android signs in to the Portal in its own WebView and hands the page script's answer here.
#[cfg(lumus_mobile)]
#[path = "../../android/core/src/book/portal.rs"]
pub(crate) mod mobile;

fn parse(
    raw: Raw,
    asked: &[String],
    dates: &[BTreeMap<String, (i64, i64)>],
    now: NaiveDateTime,
) -> Result<Data> {
    match raw.error.as_deref() {
        Some("term") => return Err(TERM),
        Some("network") => return Err(NETWORK),
        Some(_) => return Err(READ),
        None if raw.terms.is_empty() => return Err(READ),
        None => {}
    }
    let mut data = Data {
        terms: vec![],
        fetched: now.and_utc().timestamp(),
        classes: vec![],
        exams: vec![],
    };
    for found in raw.terms {
        let i = asked.iter().position(|t| *t == found.term).ok_or(READ)?;
        let none = BTreeMap::new();
        let (classes, exams) = parse_term(&found, dates.get(i).unwrap_or(&none), i == 0, now)?;
        // A later term with nothing registered or scheduled yet is left out.
        if i > 0 && classes.is_empty() && exams.is_empty() {
            continue;
        }
        data.terms.push(found.term);
        data.classes.extend(classes);
        data.exams.extend(exams);
    }
    data.classes.sort_by_key(|c| (c.day, c.start));
    data.exams.sort_by_key(|e| e.at);
    Ok(data)
}

// One term's lessons and exams. A later term's lessons wait until Courses or the Portal dates them.
fn parse_term(
    found: &Found,
    dates: &BTreeMap<String, (i64, i64)>,
    current: bool,
    now: NaiveDateTime,
) -> Result<(Vec<Class>, Vec<Exam>)> {
    let table = |id: &str| found.tables.iter().find(|t| t.id == id);
    let lessons: Vec<&Table> = ["tbSVKQ", "tbPDTKQ"]
        .into_iter()
        .filter_map(table)
        .collect();
    // The timetable page always has its table, even empty; without it the page has changed.
    if lessons.is_empty() && current {
        return Err(READ);
    }
    // The exam page shows no table at all until the term's schedule is published.
    let mut exams = vec![];
    for (id, is_mid) in [("tbLichThiGK", true), ("tbLichThiCK", false)] {
        if let Some(table) = table(id) {
            exams.extend(exam_rows(table, is_mid, &found.term));
        }
    }
    // A course's lessons start with the term on Courses, or with most courses when it is missing.
    let mut starts: Vec<i64> = dates.values().map(|d| d.0).filter(|&s| s > 0).collect();
    starts.sort_unstable();
    let usual = starts.get(starts.len() / 2).copied();
    let day = |t: i64| {
        chrono::DateTime::from_timestamp(t, 0).map(|t| t.with_timezone(&Local).date_naive())
    };
    let mut classes: Vec<Class> = vec![];
    for table in lessons {
        for mut class in class_rows(table, &found.term) {
            let (start, end) = dates.get(&class.code).copied().unwrap_or_default();
            if class.from == NaiveDate::MIN {
                let known = (if start > 0 { Some(start) } else { usual }).and_then(day);
                match known {
                    Some(d) => class.from = d,
                    None if current => class.from = now.date(),
                    None => continue,
                }
            }
            if class.until == NaiveDate::MAX {
                let longest = class.from + chrono::Days::new(WEEKS * 7);
                let last_exam = exams
                    .iter()
                    .filter(|e| e.code == class.code && !e.mid && e.at.date() > class.from)
                    .map(|e| e.at.date() - chrono::Days::new(1))
                    .min();
                class.until = day(end)
                    .filter(|d| end > start && *d > class.from)
                    .unwrap_or(longest)
                    .min(longest)
                    .min(last_exam.unwrap_or(longest));
            }
            // The registration table repeats the approved one; keep the first copy.
            if !classes.iter().any(|c| {
                (&c.code, &c.group, c.day, c.start, &c.room)
                    == (
                        &class.code,
                        &class.group,
                        class.day,
                        class.start,
                        &class.room,
                    )
            }) {
                classes.push(class);
            }
        }
    }
    Ok((classes, exams))
}

// Index of the first header the test accepts, compared without accents.
fn column(head: &[String], test: impl Fn(&str) -> bool) -> Option<usize> {
    head.iter().position(|h| test(&normalize(h)))
}
fn date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s.trim(), "%d/%m/%Y").ok()
}
fn class_rows(table: &Table, term: &str) -> Vec<Class> {
    let head = &table.head;
    let (Some(code), Some(schedule)) = (
        column(head, |h| h.starts_with("ma m")),
        column(head, |h| h.contains("lich hoc")),
    ) else {
        return vec![];
    };
    let name = column(head, |h| h.contains("ten mon") || h == "mon hoc");
    let group = column(head, |h| h.starts_with("lop"));
    let kind = column(head, |h| h == "loai");
    let from = column(head, |h| {
        h.contains("ngay bat dau") || h == "ngay bd" || h.contains("tuan bat dau")
    });
    let until = column(head, |h| h.contains("ngay ket thuc") || h == "ngay kt");
    let cell = |row: &Vec<String>, i: Option<usize>| -> String {
        i.and_then(|i| row.get(i)).cloned().unwrap_or_default()
    };
    let mut list = vec![];
    for row in table.rows.iter().filter(|r| r.len() == head.len()) {
        let code = row[code].trim().to_owned();
        if !exams::valid(&code) {
            continue;
        }
        for (day, first, last, room) in sessions(&row[schedule]) {
            let Some((start, end)) = hours(&room, first, last) else {
                continue;
            };
            list.push(Class {
                term: term.into(),
                code: code.clone(),
                name: cell(row, name),
                group: cell(row, group),
                kind: cell(row, kind),
                room,
                day,
                start,
                end,
                from: date(&cell(row, from)).unwrap_or(NaiveDate::MIN),
                until: date(&cell(row, until)).unwrap_or(NaiveDate::MAX),
            });
        }
    }
    list
}
// "T6(6-9)-P.cs2:F203": day from Monday, first and last period, room. A cell may hold several.
fn sessions(text: &str) -> Vec<(u32, u32, u32, String)> {
    static PATTERN: LazyLock<regex_lite::Regex> = LazyLock::new(|| {
        regex_lite::Regex::new(
            r"(?i)(?:T\s*([2-7])|(CN))\s*\(\s*(\d{1,2})\s*-\s*(\d{1,2})\s*\)(?:\s*-\s*P\.\s*([^\s,;]+))?",
        )
        .unwrap()
    });
    PATTERN
        .captures_iter(text)
        .filter_map(|c| {
            let day = match c.get(1) {
                Some(d) => d.as_str().parse::<u32>().ok()? - 2,
                None => Weekday::Sun.num_days_from_monday(),
            };
            let first = c[3].parse().ok()?;
            let last = c[4].parse().ok()?;
            let room = c.get(5).map_or("", |r| r.as_str()).to_owned();
            Some((day, first, last, room))
        })
        .collect()
}
// "cs1:I92" as the student reads it: "I92 (NVC)". A room without a campus stays as it is.
pub(super) fn place(room: &str) -> String {
    let Some((campus, name)) = room.split_once(':') else {
        return room.to_owned();
    };
    let campus = match campus.to_ascii_lowercase().as_str() {
        "cs1" => "NVC",
        "cs2" => "LT",
        _ => return room.to_owned(),
    };
    format!("{name} ({campus})")
}
// The campus a timetable room is on, in full.
pub(super) fn campus(room: &str) -> Option<&'static str> {
    match room.split_once(':')?.0.to_ascii_lowercase().as_str() {
        "cs1" => Some("Nguyễn Văn Cừ"),
        "cs2" => Some("Linh Trung"),
        _ => None,
    }
}
// The room without its campus prefix.
pub(super) fn room_name(room: &str) -> &str {
    match room.split_once(':') {
        Some((_, name)) if campus(room).is_some() => name,
        _ => room,
    }
}
// A room as a sentence names it: "phòng E203".
pub(super) fn room_words(room: &str) -> String {
    let name = place(room);
    let lower = name.to_lowercase();
    if name.is_empty()
        || ["phòng", "trực tuyến", "online", "hội trường"]
            .iter()
            .any(|w| lower.starts_with(w))
    {
        name
    } else {
        format!("phòng {name}")
    }
}
pub(super) fn hours(room: &str, first: u32, last: u32) -> Option<(NaiveTime, NaiveTime)> {
    let table: &[(u32, u32)] = if room.to_ascii_lowercase().starts_with("cs1") {
        &NVC
    } else {
        &LINH_TRUNG
    };
    if first == 0 || first > last {
        return None;
    }
    let (h, m) = *table.get(first as usize - 1)?;
    let (eh, em) = *table.get(last as usize - 1)?;
    let start = NaiveTime::from_hms_opt(h, m, 0)?;
    let end = NaiveTime::from_hms_opt(eh, em, 0)? + chrono::Duration::minutes(50);
    Some((start, end))
}
fn exam_rows(table: &Table, mid: bool, term: &str) -> Vec<Exam> {
    let head = &table.head;
    let (Some(code), Some(day), Some(time)) = (
        column(head, |h| h.starts_with("ma m")),
        column(head, |h| h.contains("ngay thi")),
        column(head, |h| h.contains("gio thi")),
    ) else {
        return vec![];
    };
    let name = column(head, |h| h == "mon hoc" || h.contains("ten mon"));
    let class = column(head, |h| h.starts_with("lop"));
    let room = column(head, |h| h.contains("phong"));
    let place = column(head, |h| h.contains("dia diem"));
    let cell = |row: &Vec<String>, i: Option<usize>| -> String {
        i.and_then(|i| row.get(i)).cloned().unwrap_or_default()
    };
    table
        .rows
        .iter()
        .filter(|r| r.len() == head.len())
        .filter_map(|row| {
            let code = row[code].trim().to_owned();
            // "14g45", "7g" or "14:45".
            let clock = row[time].trim().to_lowercase().replace('g', ":");
            let clock = if clock.ends_with(':') {
                format!("{clock}00")
            } else {
                clock
            };
            let at = date(&row[day])?.and_time(NaiveTime::parse_from_str(&clock, "%H:%M").ok()?);
            exams::valid(&code).then(|| Exam {
                term: term.into(),
                code,
                name: cell(row, name),
                class: cell(row, class),
                mid,
                at,
                room: cell(row, room),
                place: cell(row, place),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn table(id: &str, head: &[&str], rows: &[&[&str]]) -> Table {
        let own = |v: &[&str]| v.iter().map(|s| s.to_string()).collect();
        Table {
            id: id.into(),
            head: own(head),
            rows: rows.iter().map(|r| own(r)).collect(),
        }
    }
    fn raw() -> Raw {
        Raw {
            terms: vec![found("26-27/1")],
            error: None,
        }
    }
    fn asked() -> Vec<String> {
        vec!["26-27/1".into(), "26-27/2".into()]
    }
    fn found(term: &str) -> Found {
        let exam_head = [
            "STT",
            "Mã Môn Học",
            "Môn Học",
            "Lớp",
            "Ngày Thi",
            "Giờ Thi",
            "Phòng Thi",
            "Địa Điểm",
            "Ghi Chú",
        ];
        Found {
            term: term.into(),
            tables: vec![
                table(
                    "tbPDTKQ",
                    &["Mã MH", "Tên Môn Học", "Lớp/Nhóm", "Loại", "Lịch Học"],
                    &[
                        &[
                            "CSC10006",
                            "Cơ sở dữ liệu",
                            "24TNT1TN/1",
                            "",
                            "T4(1-4)-P.cs2:E207",
                        ],
                        &[
                            "CSC10121",
                            "Kỹ năng mềm",
                            "25CTT1TN",
                            "",
                            "T7(4-6)-P.cs1:I.41",
                        ],
                        &["BAD", "Không phải môn", "x", "", "T2(1-2)-P.cs2:A"],
                        &["Không có dữ liệu"],
                    ],
                ),
                table(
                    "tbLichThiGK",
                    &exam_head,
                    &[&[
                        "1",
                        "CSC10006",
                        "Cơ sở dữ liệu",
                        "24TN",
                        "17/11/2026",
                        "14g45",
                        "GD2_A",
                        "NVC",
                        "",
                    ]],
                ),
                table(
                    "tbLichThiCK",
                    &exam_head,
                    &[&[
                        "1",
                        "CSC10006",
                        "Cơ sở dữ liệu",
                        "24TN",
                        "12/01/2027",
                        "7g30",
                        "E207",
                        "LT",
                        "",
                    ]],
                ),
            ],
        }
    }
    #[test]
    fn reads_lessons_and_exams_of_the_term() {
        let now = NaiveDate::from_ymd_opt(2026, 12, 15)
            .unwrap()
            .and_hms_opt(9, 0, 0)
            .unwrap();
        let start = |d: u32| {
            NaiveDate::from_ymd_opt(2026, 9, d)
                .unwrap()
                .and_hms_opt(0, 0, 0)
                .unwrap()
                .and_local_timezone(Local)
                .unwrap()
                .timestamp()
        };
        let dates = BTreeMap::from([("CSC10006".to_owned(), (start(14), start(14) + 365 * 86400))]);
        let data = parse(raw(), &asked(), &[dates], now).unwrap();
        assert_eq!(data.terms, ["26-27/1"]);
        assert_eq!(data.classes.len(), 2);
        let db = &data.classes.iter().find(|c| c.code == "CSC10006").unwrap();
        assert_eq!(
            (db.day, db.start.to_string(), db.end.to_string()),
            (2, "07:30:00".into(), "11:00:00".into())
        );
        assert_eq!(db.from, NaiveDate::from_ymd_opt(2026, 9, 14).unwrap());
        // Lessons stop before the final exam, not a year later.
        assert_eq!(db.until, NaiveDate::from_ymd_opt(2027, 1, 4).unwrap());
        assert!(db.on(NaiveDate::from_ymd_opt(2026, 12, 16).unwrap()));
        assert!(!db.on(NaiveDate::from_ymd_opt(2026, 12, 17).unwrap()));
        // Nguyễn Văn Cừ counts periods from 7:00; the course without Courses dates starts with the others.
        let soft = data.classes.iter().find(|c| c.code == "CSC10121").unwrap();
        assert_eq!(
            (soft.day, soft.start.to_string(), soft.room.as_str()),
            (5, "09:40:00".into(), "cs1:I.41")
        );
        assert_eq!(soft.from, db.from);
        assert_eq!(data.exams.len(), 2);
        assert!(data.exams[0].mid && data.exams[0].location() == "GD2_A, NVC");
        assert_eq!(data.exams[1].at.to_string(), "2027-01-12 07:30:00");
    }
    #[test]
    fn wrong_term_missing_tables_and_page_errors_are_refused() {
        let now = NaiveDate::from_ymd_opt(2026, 12, 15)
            .unwrap()
            .and_hms_opt(9, 0, 0)
            .unwrap();
        let none = [];
        assert!(parse(raw(), &["25-26/2".into()], &none, now).is_err());
        let mut partial = raw();
        partial.terms[0]
            .tables
            .retain(|t| !matches!(t.id.as_str(), "tbSVKQ" | "tbPDTKQ"));
        assert!(parse(partial, &asked(), &none, now).is_err());
        let failed = Raw {
            error: Some("term".into()),
            ..raw()
        };
        assert_eq!(parse(failed, &asked(), &none, now), Err(TERM));
    }
    #[test]
    fn the_next_term_keeps_its_exams_and_waits_to_date_its_lessons() {
        let now = NaiveDate::from_ymd_opt(2026, 12, 15)
            .unwrap()
            .and_hms_opt(9, 0, 0)
            .unwrap();
        let both = Raw {
            terms: vec![found("26-27/1"), found("26-27/2")],
            error: None,
        };
        let data = parse(both, &asked(), &[], now).unwrap();
        assert_eq!(data.terms, ["26-27/1", "26-27/2"]);
        // Only the current term's lessons, from today since Courses gave no dates.
        assert_eq!(data.classes.len(), 2);
        assert!(data.classes.iter().all(|c| c.from == now.date()));
        assert_eq!(data.exams.len(), 4);
        assert_eq!(data.exams.iter().filter(|e| e.term == "26-27/2").count(), 2);
    }
    // As the Portal answered on 15/12/2026: no final exams yet, and an empty next term whose exam
    // page has no table at all.
    #[test]
    fn unpublished_exams_and_an_empty_next_term_are_not_errors() {
        let now = NaiveDate::from_ymd_opt(2026, 12, 15)
            .unwrap()
            .and_hms_opt(9, 0, 0)
            .unwrap();
        let row = |cells: &[&str]| cells.iter().map(|c| c.to_string()).collect::<Vec<_>>();
        let head = |cells: &[&str]| row(cells);
        let lessons = Table {
            id: "tbSVKQ".into(),
            head: head(&[
                "Mã MH",
                "Tên Môn Học",
                "Lớp/Nhóm",
                "Loại ĐK",
                "Loại",
                "Lịch Học",
                "Tuần bắt đầu",
            ]),
            rows: vec![row(&[
                "CSC10007",
                "Hệ điều hành",
                "24TN",
                "",
                "LT",
                "T4(1-3)-P.cs1:I92",
                "14/09/2026",
            ])],
        };
        let exam_head = head(&[
            "STT",
            "Mã Môn Học",
            "Môn Học",
            "Lớp",
            "Ngày Thi",
            "Giờ Thi",
            "Phòng Thi",
            "Địa Điểm",
            "Ghi Chú",
        ]);
        let mid = Table {
            id: "tbLichThiGK".into(),
            head: exam_head.clone(),
            rows: vec![row(&[
                "1",
                "CSC10007",
                "Hệ điều hành",
                "24TN",
                "19/11/2026",
                "16g00",
                "GD2",
                "NVC",
                "",
            ])],
        };
        let end = Table {
            id: "tbLichThiCK".into(),
            head: exam_head,
            rows: vec![],
        };
        let next = Table {
            id: "tbSVKQ".into(),
            head: lessons.head.clone(),
            rows: vec![],
        };
        let raw = Raw {
            terms: vec![
                Found {
                    term: "26-27/1".into(),
                    tables: vec![lessons, mid, end],
                },
                Found {
                    term: "26-27/2".into(),
                    tables: vec![next],
                },
            ],
            error: None,
        };
        let data = parse(raw, &asked(), &[], now).unwrap();
        assert_eq!(data.terms, ["26-27/1"]);
        assert_eq!(data.exams.len(), 1);
        let class = &data.classes[0];
        // The Portal's start week wins over guessing; NVC periods start at 7:00.
        assert_eq!(class.from, NaiveDate::from_ymd_opt(2026, 9, 14).unwrap());
        assert_eq!(class.start, NaiveTime::from_hms_opt(7, 0, 0).unwrap());
        assert_eq!(class.day, 2);
    }
    #[test]
    fn terms_and_sessions() {
        let day = |m, d| NaiveDate::from_ymd_opt(2026, m, d).unwrap();
        let named = |d| terms(d).map(|t| names(t).0);
        assert_eq!(named(day(12, 15)), ["26-27/1", "26-27/2"]);
        assert_eq!(named(day(1, 10)), ["25-26/1", "25-26/2"]);
        assert_eq!(named(day(3, 2)), ["25-26/2", "25-26/3"]);
        assert_eq!(named(day(7, 20)), ["25-26/3", "26-27/1"]);
        assert_eq!(names((2026, 1)).1, (2627, 1));
        assert_eq!(
            sessions("T2(3-5)-P.cs2:E203, CN(1-3)"),
            vec![(0, 3, 5, "cs2:E203".into()), (6, 1, 3, String::new())]
        );
        assert!(hours("cs2:E1", 9, 11).is_none());
        assert_eq!(place("cs1:I92"), "I92 (NVC)");
        assert_eq!(place("cs2:E203"), "E203 (LT)");
        assert_eq!(place("E202"), "E202");
        assert_eq!(place(""), "");
        assert_eq!(room_words("cs2:E203"), "phòng E203 (LT)");
        assert_eq!(room_words("Phòng máy 1"), "Phòng máy 1");
        assert_eq!(room_words(""), "");
        assert_eq!(Exam::term_key("26-27/1"), "2627-1");
    }
}
