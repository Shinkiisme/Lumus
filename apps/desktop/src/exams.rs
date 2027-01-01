use super::*;
use crate::{check, client, login};
use calamine::{Data, DataType, Range, Reader};
use chrono::NaiveTime;
#[cfg(not(lumus_mobile))]
use iced::widget::column;
use reqwest::{Url, blocking::Client, redirect::Policy};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
};

const SOURCE: &str = "https://ktdbcl.hcmus.edu.vn/index.php/cong-tac-kh-o-thi/l-ch-thi-h-c-ky";
const NETWORK: &str = "Không tải được lịch thi. Kiểm tra mạng rồi thử lại.";
const NONE: &str = "Trường chưa đăng lịch thi cho chương trình này.";
const UNREADABLE: &str = "Không đọc được lịch thi từ trang của trường. Thử tải lại sau.";
const LOGIN: &str = "Chưa có môn học nào từ Courses. Hãy đăng nhập Courses để xem lịch thi.";
const TTL: i64 = 12 * 60 * 60;
// Every "Kế hoạch giảng dạy, học tập" post of the school, newest first.
const PLANS: &str = "https://hcmus.edu.vn/tag/ke-hoach-giang-day/";
// How times are stored and cached.
const FORMAT: &str = "%d/%m/%Y %H:%M";
// How the user types a private exam time: the hour first, then the date.
const TYPED: &str = "%H:%M %d/%m/%Y";
type Term = (u16, u8);

fn term(year: &str, hk: &str) -> Option<Term> {
    if year.len() != 4 {
        return None;
    }
    let year = year.parse::<u16>().ok()?;
    let hk = hk.parse().ok()?;
    (year % 100 == (year / 100 + 1) % 100 && (1..=3).contains(&hk)).then_some((year, hk))
}
fn parse_term_after_hk(rest: &str) -> Option<Term> {
    let mut chars = rest.trim_start().chars();
    let hk_ch = chars.next()?;
    if !('1'..='3').contains(&hk_ch) {
        return None;
    }
    let hk = hk_ch.to_string();
    let after = chars.as_str().trim_start();
    let after = after
        .strip_prefix('/')
        .or_else(|| after.strip_prefix('_'))
        .or_else(|| after.strip_prefix('-'))
        .unwrap_or(after)
        .trim_start();
    let after = after.strip_prefix("nam hoc").unwrap_or(after).trim_start();
    let after = after.strip_prefix('/').unwrap_or(after).trim_start();
    let token: String = after
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '-')
        .collect();
    let token = token.trim_matches('-');
    if let Some((a, b)) = token.split_once('-') {
        let short = if a.len() == 4 && b.len() == 4 {
            format!("{}{}", &a[2..4], &b[2..4])
        } else {
            format!("{a}{b}")
        };
        term(&short, &hk)
    } else if token.len() == 4 {
        term(token, &hk)
    } else {
        None
    }
}
fn title(s: &str) -> Option<Term> {
    if s.contains("tu xa")
        || s.contains("dttx")
        || !(s.contains("giua ky") || s.contains("cuoi ky"))
    {
        return None;
    }
    for (idx, _) in s.match_indices("hk") {
        if let Some(t) = parse_term_after_hk(&s[idx + 2..]) {
            return Some(t);
        }
    }
    for (idx, _) in s.match_indices("hoc ky") {
        if let Some(t) = parse_term_after_hk(&s[idx + 6..]) {
            return Some(t);
        }
    }
    None
}
fn applies(s: &str, faculty: &str, program: &str) -> bool {
    if !matches!(program, "tcta" | "tientien") {
        return !s.contains("de an");
    }
    s.contains("de an cac khoa")
        || (matches!(faculty, "cntt" | "hoa" | "sinh")
            && s.contains(&format!("de an khoa {faculty}")))
}
// The newest plan post for the programme (programmes under "đề án" have their own), else None.
fn pick_plan(html: &str, program: &str) -> Option<String> {
    let base = Url::parse(PLANS).ok()?;
    html.split("<a ").skip(1).find_map(|tag| {
        let (attrs, body) = tag.split_once('>')?;
        let name = normalize(body.split_once('<')?.0);
        let url = base.join(agenda::href(attrs)?).ok()?;
        (name.starts_with("ke hoach")
            && name.contains("nam hoc")
            && name.contains("de an") == matches!(program, "tcta" | "tientien")
            && url.scheme() == "https"
            && url.host_str() == base.host_str()
            && url.port().is_none()
            && url.username().is_empty()
            && url.password().is_none()
            && url.path().len() > 1
            && !url.path().starts_with("/tag/"))
        .then(|| url.into())
    })
}
fn ctda_media_pdfs(http: &Client, post_id: u64) -> Option<Vec<(String, String)>> {
    let url = format!(
        "https://www.ctda.hcmus.edu.vn/wp-json/wp/v2/media?parent={post_id}&per_page=15&_fields=source_url,title,mime_type"
    );
    let parsed = Url::parse(&url).ok()?;
    let bytes = download(http, parsed).ok()?;
    let items: Vec<serde_json::Value> = serde_json::from_slice(&bytes).ok()?;
    Some(
        items
            .into_iter()
            .filter_map(|m| {
                let raw = m["source_url"].as_str()?;
                let link = news::pdf::target(raw)?;
                if !link.to_ascii_lowercase().contains(".pdf")
                    && m["mime_type"].as_str() != Some("application/pdf")
                {
                    return None;
                }
                let title =
                    reminders::html_text(m["title"]["rendered"].as_str().unwrap_or_default());
                Some((link, normalize(&format!("{raw} {title}"))))
            })
            .collect(),
    )
}
pub(super) fn ctda_timetable_link(program: &str) -> Option<String> {
    let http = client().ok()?;
    let parsed = Url::parse(&crate::academic::source("fit_timetable", "https://www.ctda.hcmus.edu.vn/wp-json/wp/v2/posts?search=thoi+khoa+bieu&per_page=12&_fields=id,title"))
    .ok()?;
    let bytes = download(&http, parsed).ok()?;
    let posts: Vec<serde_json::Value> = serde_json::from_slice(&bytes).ok()?;
    let post_id = posts.into_iter().find_map(|p| {
        let id = p["id"].as_u64()?;
        let t = normalize(&reminders::html_text(p["title"]["rendered"].as_str()?));
        (t.contains("thoi khoa bieu") && (t.contains("hk") || t.contains("hoc ky"))).then_some(id)
    })?;
    let pdfs = ctda_media_pdfs(&http, post_id)?;
    let matches_any = |label: &str, keys: &[&str]| keys.iter().any(|k| label.contains(k));
    let picked = match program {
        "tientien" => pdfs
            .iter()
            .find(|(_, l)| matches_any(l, &["schedule", "cttt", "apcs", "tien tien"])),
        _ => pdfs.iter().find(|(_, l)| matches_any(l, &["clc", "tcta"])),
    };
    picked.or_else(|| pdfs.first()).map(|(u, _)| u.clone())
}
fn ctda_plan_link() -> Option<String> {
    let http = client().ok()?;
    let parsed = Url::parse(&crate::academic::source("fit_plans", "https://www.ctda.hcmus.edu.vn/wp-json/wp/v2/posts?categories=1239&per_page=10&_fields=id,title"))
    .ok()?;
    let bytes = download(&http, parsed).ok()?;
    let posts: Vec<serde_json::Value> = serde_json::from_slice(&bytes).ok()?;
    let post_id = posts.into_iter().find_map(|p| {
        let id = p["id"].as_u64()?;
        let t = normalize(&reminders::html_text(p["title"]["rendered"].as_str()?));
        (t.contains("ke hoach nam")).then_some(id)
    })?;
    let pdfs = ctda_media_pdfs(&http, post_id)?;
    pdfs.iter()
        .find(|(_, l)| l.contains("ctda"))
        .or_else(|| pdfs.first())
        .map(|(u, _)| u.clone())
}
pub(super) fn plan_link(faculty: &str, program: &str) -> Option<String> {
    if faculty == "cntt"
        && matches!(program, "tcta" | "tientien")
        && let Some(link) = ctda_plan_link()
    {
        return Some(link);
    }
    let post = pick_plan(
        &school_page(&crate::academic::source("plans", PLANS)).ok()?,
        program,
    )?;
    let html = school_page(&post).ok()?;
    news::pdf::links(&html)
        .first()
        .and_then(|(link, _)| news::pdf::target(link))
}
fn school_page(url: &str) -> Result<String> {
    const LIMIT: usize = 2_000_000;
    let response = crate::client()?.get(url).send().map_err(|_| NETWORK)?;
    if !response.status().is_success() {
        return Err(NETWORK);
    }
    let mut buf = Vec::new();
    response
        .take(LIMIT as u64 + 1)
        .read_to_end(&mut buf)
        .map_err(|_| NETWORK)?;
    if buf.len() > LIMIT {
        return Err(NETWORK);
    }
    String::from_utf8(buf).map_err(|_| NETWORK)
}
// Every "Chương trình đào tạo" post of the school: one per intake year, newest first.
const CURRICULA: &str = "https://hcmus.edu.vn/tag/chuong-trinh-dao-tao/";
fn school_url(base: &Url, raw: &str) -> Option<Url> {
    let url = base.join(raw).ok()?;
    (url.scheme() == "https"
        && url.host_str() == base.host_str()
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none())
    .then_some(url)
}
// Only the student’s own intake, matching program-specific posts when published separately.
fn pick_curriculum_post(html: &str, year: i32, program: &str) -> Option<String> {
    let base = Url::parse(CURRICULA).ok()?;
    let want = format!("khoa {year}");
    let words = program_labels(program);
    let is_project = matches!(program, "tcta" | "tientien");
    let mut specific: Option<String> = None;
    let mut generic: Option<String> = None;
    for tag in html.split("<a ").skip(1) {
        let Some((attrs, body)) = tag.split_once('>') else {
            continue;
        };
        let Some(text) = body.split_once('<').map(|x| x.0) else {
            continue;
        };
        let name = normalize(text);
        let Some(href) = agenda::href(attrs) else {
            continue;
        };
        let Some(url) = school_url(&base, href) else {
            continue;
        };
        if !(name.starts_with("chuong trinh dao tao")
            && name.contains(&want)
            && !url.path().starts_with("/tag/"))
        {
            continue;
        }
        let names_program =
            NON_STANDARD_LABELS.iter().any(|w| name.contains(w)) || name.contains("de an");
        if !names_program {
            if generic.is_none() {
                generic = Some(url.into());
            }
            continue;
        }
        let fits = words.iter().any(|w| name.contains(w)) || (is_project && name.contains("de an"));
        if fits && specific.is_none() {
            specific = Some(url.into());
        }
    }
    specific.or(generic)
}
#[cfg(test)]
fn plain(html: &str) -> String {
    let mut depth: i32 = 0;
    html.chars()
        .filter(|c| match c {
            '<' => {
                depth += 1;
                false
            }
            '>' => {
                depth = (depth - 1).max(0);
                false
            }
            _ => depth == 0,
        })
        .collect()
}
// Words the posts use for non-standard programmes; the standard programme excludes all of them.
const NON_STANDARD_LABELS: [&str; 5] = [
    "tai nang",
    "tien tien",
    "chat luong cao",
    "viet phap",
    "tang cuong tieng anh",
];
fn program_labels(program: &str) -> &'static [&'static str] {
    match program {
        "tainang" => &["tai nang"],
        "tientien" => &["tien tien"],
        "tcta" => &["tang cuong tieng anh", "chat luong cao"],
        _ => &[],
    }
}
// The same major appears with abbreviations, HTML entities and different punctuation across cohorts.
fn curriculum_words(label: &str) -> String {
    let mut text = String::new();
    for word in normalize(label)
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
    {
        let word = match word {
            "cn" => "cong nghe",
            "kh" => "khoa hoc",
            "kt" => "ky thuat",
            "ql" => "quan ly",
            "vt" => "vien thong",
            "tkvm" => "thiet ke vi mach",
            "httt" => "he thong thong tin",
            "khmt" => "khoa hoc may tinh",
            "ktpm" => "ky thuat phan mem",
            "ttnt" => "tri tue nhan tao",
            "cntt" => "cong nghe thong tin",
            "apcs" | "cttt" => "tien tien",
            "dkd" | "tcta" => "tang cuong tieng anh",
            "clc" | "clcao" => "chat luong cao",
            "tn" => "tai nang",
            "va" => continue,
            _ => word,
        };
        text.push_str(word);
        text.push(' ');
    }
    text.trim().to_string()
}
fn major_label(text: &str, major: &str) -> bool {
    let padded = format!(" {text} ");
    padded.contains(&format!(" {major} "))
        || match major {
            "hai duong hoc" => padded.contains(" hai duong "),
            "vat ly hoc" => {
                padded.contains(" vat ly ")
                    && !padded.contains(" vat ly y khoa ")
                    && !padded.contains(" cong nghe vat ly ")
                    || padded.contains(" ly tai nang ")
            }
            "toan hoc" => padded.contains(" toan tai nang "),
            "hoa hoc" => padded.contains(" hoa tai nang "),
            "cong nghe ky thuat moi truong" => padded.contains(" cong nghe moi truong "),
            _ => false,
        }
}
fn pick_curriculum_pdf(html: &str, major: &str, program: &str) -> Option<String> {
    let base = Url::parse(CURRICULA).ok()?;
    let major = curriculum_words(major);
    if major.is_empty() {
        return None;
    }
    let longer: Vec<_> = FACULTIES
        .iter()
        .flat_map(|f| f.majors)
        .map(|m| curriculum_words(m.0))
        .filter(|name| name != &major && name.contains(&major))
        .collect();
    let words = program_labels(program);
    html.split("<p")
        .skip(1)
        .flat_map(|paragraph| {
            // WordPress may split a label across anchors or put multiple files on one line.
            // Combine only fragments pointing to the same PDF.
            let mut labels = BTreeMap::<Url, String>::new();
            for tag in paragraph
                .split("</p>")
                .next()
                .unwrap_or_default()
                .split("<a ")
                .skip(1)
            {
                let Some((attrs, body)) = tag.split_once('>') else {
                    continue;
                };
                let Some(url) = agenda::href(attrs).and_then(|raw| school_url(&base, raw)) else {
                    continue;
                };
                if !url.path().to_ascii_lowercase().ends_with(".pdf") {
                    continue;
                }
                let label = labels.entry(url).or_default();
                label.push(' ');
                label.push_str(&reminders::html_text(
                    body.split("</a>").next().unwrap_or_default(),
                ));
            }
            labels
        })
        .filter_map(|(url, label)| {
            let text = curriculum_words(&label);
            if !major_label(&text, &major) || longer.iter().any(|n| text.contains(n)) {
                return None;
            }
            let right = if words.is_empty() {
                NON_STANDARD_LABELS.iter().all(|w| !text.contains(w)) && !text.contains("de an")
            } else {
                words.iter().any(|w| text.contains(w))
            };
            if !right {
                return None;
            }
            Some((text.len(), url.into()))
        })
        .min_by_key(|(len, _)| *len)
        .map(|(_, url)| url)
}

// FIT posts a PDF per specialisation as well as a programme-wide version.
fn fit_curriculum(
    media: &[serde_json::Value],
    major: &str,
    program: &str,
    year: i32,
) -> Option<String> {
    let code = match major {
        "Công nghệ thông tin" => "cnttin",
        "Kỹ thuật phần mềm" => "ktpm",
        "Hệ thống thông tin" => "httt",
        "Khoa học máy tính" => "khmt",
        _ => return None,
    };
    let year = year.to_string();
    media
        .iter()
        .filter_map(|m| {
            let raw = m["source_url"].as_str()?;
            let url = Url::parse(raw).ok()?;
            if !ctda_trusted(&url) {
                return None;
            }
            let filename = url.path().rsplit('/').next()?.to_ascii_lowercase();
            let parts: Vec<_> = filename.strip_suffix(".pdf")?.split(['-', '_']).collect();
            let has = |v: &str| parts.contains(&v);
            let ok = match program {
                "tcta" => has("clc") || has("tcta"),
                "tientien" => code == "khmt" && (has("cttt") || has("apcs")),
                _ => false,
            };
            if !ok || !has("ctdt") || !has(&year) {
                return None;
            }
            let general = parts.iter().all(|w| {
                w.is_empty()
                    || matches!(
                        *w,
                        "ctdt" | "tcta" | "clc" | "cttt" | "apcs" | "khoa" | "update"
                    )
                    || w.parse::<u32>().is_ok()
            });
            if !has(code) && !(general && (program == "tientien" || code == "cnttin")) {
                return None;
            }
            Some((general, news::pdf::target(raw)?))
        })
        .min_by_key(|(general, _)| *general)
        .map(|(_, url)| url)
}
// Supplement the university index with faculty publications. Never infer a
// different track or adjacent intake from an unlabelled file.
const FACULTY_CURRICULA: &str = include_str!("faculty_curricula.tsv");
pub(super) fn faculty_curriculum(major: &str, program: &str, year: i32) -> Option<String> {
    let track = if program.is_empty() { "chuan" } else { program };
    if let Some(link) = crate::academic::curriculum(major, track, year) {
        return news::pdf::target(&link);
    }
    FACULTY_CURRICULA.lines().find_map(|line| {
        let mut fields = line.split('\t');
        if fields.next()? != major
            || fields.next()? != track
            || fields.next()?.parse::<i32>().ok()? != year
        {
            return None;
        }
        news::pdf::target(fields.next()?)
    })
}

pub(super) fn curriculum_link(major: &str, program: &str, year: i32) -> Option<String> {
    let school = || {
        let post = pick_curriculum_post(
            &school_page(&crate::academic::source("curricula", CURRICULA)).ok()?,
            year,
            program,
        )?;
        let link = pick_curriculum_pdf(&school_page(&post).ok()?, major, program)?;
        news::pdf::target(&link)
    };
    school()
        .or_else(|| faculty_curriculum(major, program, year))
        .or_else(|| {
            if !matches!(program, "tcta" | "tientien")
                || !FACULTIES[0].majors.iter().any(|m| m.0 == major)
            {
                return None;
            }
            let url = Url::parse(&crate::academic::source("fit_curricula", FIT_CURRICULA)).ok()?;
            let media: Vec<serde_json::Value> =
                serde_json::from_slice(&download(&client().ok()?, url).ok()?).ok()?;
            fit_curriculum(&media, major, program, year)
        })
}
const FIT_CURRICULA: &str =
    "https://www.ctda.hcmus.edu.vn/wp-json/wp/v2/media?search=ctdt&per_page=100&_fields=source_url";
fn links(html: &str) -> impl Iterator<Item = (Url, &str)> {
    html.split("<a ").skip(1).filter_map(|tag| {
        let (attrs, body) = tag.split_once('>')?;
        let url = Url::parse(SOURCE).ok()?.join(agenda::href(attrs)?).ok()?;
        Some((url, body.split_once('<')?.0.trim()))
    })
}
fn ctda_trusted(url: &Url) -> bool {
    url.scheme() == "https"
        && matches!(
            url.host_str(),
            Some("www.ctda.hcmus.edu.vn" | "ctda.hcmus.edu.vn")
        )
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
}
fn trusted(url: &Url) -> bool {
    url.scheme() == "https"
        && (url.host_str() == Some("ktdbcl.hcmus.edu.vn") || ctda_trusted(url))
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
}
fn download(http: &Client, url: Url) -> Result<Vec<u8>> {
    const MAX: u64 = 5_000_000;
    if !trusted(&url) {
        return Err(NETWORK);
    }
    let response = http.get(url).send().map_err(|_| NETWORK)?;
    if !response.status().is_success() || response.content_length().is_some_and(|n| n > MAX) {
        return Err(NETWORK);
    }
    let mut bytes = vec![];
    response
        .take(MAX + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| NETWORK)?;
    if bytes.len() as u64 > MAX {
        return Err(NETWORK);
    }
    Ok(bytes)
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Exam {
    at: NaiveDateTime,
    class: String,
    place: String,
    teacher: String,
}
impl Exam {
    fn identity(&self) -> String {
        format!("{}|{}|{}", self.class, self.at, self.place)
    }
}
pub(super) fn valid(code: &str) -> bool {
    let bytes = code.as_bytes();
    (bytes.len() == 8
        && bytes[..3].iter().all(u8::is_ascii_uppercase)
        && bytes[3..].iter().all(u8::is_ascii_digit))
        || ((5..=7).contains(&bytes.len())
            && bytes[..bytes.len() - 3].iter().all(u8::is_ascii_uppercase)
            && bytes[bytes.len() - 3..].iter().all(u8::is_ascii_digit))
}
fn cell_text(row: &[Data], i: usize) -> String {
    match row.get(i) {
        Some(Data::String(s)) => s.trim().to_owned(),
        Some(Data::Int(n)) => n.to_string(),
        Some(Data::Float(n)) if n.is_finite() => {
            if n.fract() == 0.0 {
                format!("{}", *n as i64)
            } else {
                n.to_string()
            }
        }
        _ => String::new(),
    }
}
fn extract(sheet: &Range<Data>, project: bool) -> Vec<(String, Exam)> {
    let mut rows = sheet.rows();
    let Some((code, class, date, time, teacher, room, place)) = rows.find_map(|row| {
        let names: Vec<_> = row
            .iter()
            .map(|c| {
                normalize(&c.to_string())
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect();
        let col = |s: &str| names.iter().position(|n| n == s);
        Some((
            col("ma mh")
                .or_else(|| col("mamh"))
                .or_else(|| col("ma hp"))
                .or_else(|| col("ma hoc phan"))?,
            col("ma lop")
                .or_else(|| col("lop"))
                .or_else(|| col("ma lop hp"))
                .or_else(|| col("lop hp"))?,
            col("ngay thi").or_else(|| col("ngay"))?,
            col("gio thi").or_else(|| col("giothi"))?,
            col("ho ten cbgd"),
            col("phong thi").or_else(|| col("phongthi")),
            col("dd")
                .or_else(|| col("dia diem"))
                .or_else(|| col("diadiem")),
        ))
    }) else {
        return vec![];
    };
    let mut seen: std::collections::HashMap<
        (String, String, NaiveDateTime, String, String),
        usize,
    > = std::collections::HashMap::new();
    let mut grouped: Vec<((String, Exam), BTreeSet<String>)> = vec![];
    for row in rows {
        let field = |i: usize| cell_text(row, i);
        let code_val = field(code);
        let class_val = field(class);
        if !valid(&code_val) || class_val.is_empty() {
            continue;
        }
        let Some(day) = row
            .get(date)
            .and_then(|d| d.as_date())
            .or_else(|| NaiveDate::parse_from_str(&field(date), "%d/%m/%Y").ok())
        else {
            continue;
        };
        let Some(hour) = row.get(time).and_then(DataType::as_time).or_else(|| {
            NaiveTime::parse_from_str(&field(time).replace(['g', 'h'], ":"), "%H:%M").ok()
        }) else {
            continue;
        };
        let at = day.and_time(hour);
        let teacher_val = teacher.map(field).unwrap_or_default();
        let mut base_place = place.map(field).unwrap_or_default();
        if project && base_place.trim().is_empty() {
            base_place = "NVC".into();
        }
        let room_val = room.map(field).unwrap_or_default();
        let key = (
            code_val.clone(),
            class_val.clone(),
            at,
            teacher_val.clone(),
            base_place.clone(),
        );
        let idx = if let Some(&idx) = seen.get(&key) {
            idx
        } else {
            let idx = grouped.len();
            seen.insert(key, idx);
            grouped.push((
                (
                    code_val,
                    Exam {
                        at,
                        class: class_val,
                        teacher: teacher_val,
                        place: base_place,
                    },
                ),
                BTreeSet::new(),
            ));
            idx
        };
        // A missing room in a student-level sheet also makes a class-wide assignment uncertain.
        if project || !room_val.is_empty() {
            grouped[idx].1.insert(room_val);
        }
    }
    grouped
        .into_iter()
        .map(|((code, mut exam), rooms)| {
            let rooms_joined = if project && rooms.len() != 1 {
                String::new()
            } else {
                rooms.into_iter().collect::<Vec<_>>().join(" / ")
            };
            exam.place = match (rooms_joined.is_empty(), exam.place.is_empty()) {
                (false, false) => format!("{rooms_joined}, {}", exam.place),
                (false, true) => rooms_joined,
                (true, _) => exam.place,
            };
            (code, exam)
        })
        .collect()
}
fn parse(bytes: &[u8], project: bool) -> Result<Vec<(String, Exam)>> {
    std::panic::catch_unwind(|| {
        let mut book = calamine::open_workbook_auto_from_rs(std::io::Cursor::new(bytes)).ok()?;
        let mut rows = vec![];
        for i in 0..book.sheet_names().len() {
            if let Some(Ok(sheet)) = book.worksheet_range_at(i) {
                rows.extend(extract(&sheet, project));
            }
        }
        Some(rows)
    })
    .ok()
    .flatten()
    .ok_or(UNREADABLE)
}
type Schedule = BTreeMap<(Term, String, bool), Vec<Exam>>;
// The announcement page that listed each course's exam, by term, course code and midterm flag.
type Pages = BTreeMap<(Term, String, bool), String>;
type PickedArticles = (Term, Option<Term>, Vec<(Url, u32, String, Term)>);

fn pick_articles(
    articles: &[(Term, String, Url, u32)],
    faculty: &str,
    program: &str,
) -> Option<PickedArticles> {
    let matching: Vec<_> = articles
        .iter()
        .filter(|(_, name, _, _)| applies(name, faculty, program))
        .collect();
    let latest = matching.iter().map(|a| a.0).max()?;
    let prev = matching.iter().map(|a| a.0).filter(|&s| s < latest).max();
    let selected = matching
        .into_iter()
        .filter(|a| a.0 == latest || Some(a.0) == prev)
        .map(|(term, name, url, id)| (url.clone(), *id, name.clone(), *term))
        .collect();
    Some((latest, prev, selected))
}

#[path = "exam_updates.rs"]
mod updates;

struct Article {
    term: Term,
    mid: bool,
    link: String,
    body: String,
    rows: Vec<(String, Exam)>,
}

// Process each announcement as one revision. Keep all sessions in that revision,
// and leave classes untouched when only part of a timetable was republished.
fn merge_article(schedule: &mut Schedule, pages: &mut Pages, article: Article) {
    let Article {
        term,
        mid,
        link,
        rows,
        body,
    } = article;
    let mut replaced = BTreeSet::new();
    for (code, exam) in rows {
        let key = (term, code, mid);
        let entries = schedule.entry(key.clone()).or_default();
        if replaced.insert((key.clone(), exam.class.clone())) {
            entries.retain(|e| !e.class.eq_ignore_ascii_case(&exam.class));
            pages.insert(key, link.clone());
        }
        entries.push(exam);
    }
    updates::apply(schedule, pages, term, mid, &link, &body);
}

fn revision(file: &Url) -> (String, u32) {
    let path = normalize(&percent_encoding::percent_decode_str(file.path()).decode_utf8_lossy());
    let stem = path
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .rsplit_once('.')
        .map_or("", |pair| pair.0);
    // A WordPress collision suffix can indicate a revision, while "part 1" and
    // "part 2" are separate workbooks.
    let revision = stem.rsplit_once('-').and_then(|(base, n)| {
        (n.len() <= 2
            && !["part", "phan", "dot", "ca", "hk"]
                .iter()
                .any(|s| base.ends_with(s)))
        .then_some((base, n.parse::<u32>().ok()?))
    });
    let stem = stem.replace(['_', '-'], " ");
    for marker in [
        " cap nhat",
        " update",
        " revised",
        " dieu chinh",
        " ban moi",
    ] {
        if let Some((base, version)) = stem.split_once(marker) {
            let digits: String = version.chars().filter(char::is_ascii_digit).collect();
            return (
                base.trim().into(),
                digits.parse::<u32>().unwrap_or(0).saturating_add(100),
            );
        }
    }
    if let Some((base, rev)) = revision {
        return (base.replace(['_', '-'], " "), rev);
    }
    (stem, 0)
}

fn attachment_rows(http: &Client, files: Vec<Url>, project: bool) -> Result<Vec<(String, Exam)>> {
    let mut revisions = BTreeMap::new();
    let mut other = BTreeSet::new();
    for file in files {
        let path = file.path().to_ascii_lowercase();
        if path.ends_with(".xls") || path.ends_with(".xlsx") {
            let (base, version) = revision(&file);
            let entry = revisions
                .entry(base)
                .or_insert_with(|| (version, file.clone()));
            if version > entry.0 {
                *entry = (version, file)
            }
        } else if [".pdf", ".jpg", ".jpeg", ".png"]
            .iter()
            .any(|ext| path.ends_with(ext))
        {
            other.insert(file);
        }
    }
    let mut rows = vec![];
    for (_, url) in revisions.into_values() {
        rows.extend(parse(&download(http, url)?, project)?);
    }
    if rows.is_empty() {
        for url in other.into_iter().take(4) {
            if let Ok(bytes) = download(http, url)
                && let Some(text) = news::pdf::exam_text(bytes)
            {
                rows.extend(updates::rows(&text, project));
            }
        }
    }
    Ok(rows)
}

fn fetch_article(
    http: &Client,
    url: &Url,
    id: u32,
    name: &str,
    project: bool,
    term: Term,
) -> Result<Vec<Article>> {
    let html = String::from_utf8(download(http, url.clone())?).map_err(|_| NETWORK)?;
    let both = name.contains("giua ky") && name.contains("cuoi ky");
    let mut groups = BTreeMap::<bool, Vec<Url>>::new();
    if !both {
        groups.entry(name.contains("giua ky")).or_default();
    }
    for (file, _) in links(&html) {
        if !trusted(&file)
            || !file
                .path()
                .starts_with(&format!("/attachments/article/{id}/"))
        {
            continue;
        }
        let filename = revision(&file).0;
        let mid = if both {
            filename.contains("giua ky") || filename.contains("gk")
        } else {
            name.contains("giua ky")
        };
        groups.entry(mid).or_default().push(file);
    }
    groups
        .into_iter()
        .map(|(mid, files)| {
            Ok(Article {
                term,
                mid,
                link: url.to_string(),
                body: if both {
                    String::new()
                } else {
                    reminders::html_text(&html)
                },
                rows: attachment_rows(http, files, project)?,
            })
        })
        .collect()
}

fn ctda_exam_articles(http: &Client) -> (Vec<Article>, bool) {
    let Ok(list_url) = Url::parse(&crate::academic::source(
        "fit_exams",
        "https://www.ctda.hcmus.edu.vn/wp-json/wp/v2/posts?search=lich+thi&per_page=15&_fields=id,title,link,content",
    )) else {
        return (vec![], true);
    };
    let Ok(bytes) = download(http, list_url) else {
        return (vec![], true);
    };
    let Ok(posts) = serde_json::from_slice::<Vec<serde_json::Value>>(&bytes) else {
        return (vec![], true);
    };
    let candidates: Vec<_> = posts
        .into_iter()
        .filter_map(|p| {
            let id = p["id"].as_u64()?;
            let link = p["link"].as_str()?.to_owned();
            let post_url = Url::parse(&link).ok()?;
            if !ctda_trusted(&post_url) {
                return None;
            }
            let norm = normalize(&reminders::html_text(p["title"]["rendered"].as_str()?));
            let t = title(&norm)?;
            let body = reminders::html_text(p["content"]["rendered"].as_str().unwrap_or_default());
            Some((t, norm.contains("giua ky"), id, link, body))
        })
        .collect();
    let Some(latest) = candidates.iter().map(|c| c.0).max() else {
        return (vec![], false);
    };
    let prev = candidates.iter().map(|c| c.0).filter(|&t| t < latest).max();
    let mut out = vec![];
    let mut failed = false;
    for (term, mid, id, link, body) in candidates
        .into_iter()
        .rev()
        .filter(|(t, ..)| *t == latest || Some(*t) == prev)
    {
        let media_url = format!(
            "https://www.ctda.hcmus.edu.vn/wp-json/wp/v2/media?parent={id}&per_page=100&orderby=id&order=desc&_fields=source_url"
        );
        let media: Option<Vec<serde_json::Value>> = Url::parse(&media_url)
            .ok()
            .and_then(|url| download(http, url).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok());
        failed |= term == latest && media.is_none();
        let media = media.unwrap_or_default();
        let files = media
            .iter()
            .filter_map(|v| Url::parse(v["source_url"].as_str()?).ok())
            .filter(ctda_trusted)
            .collect();
        let rows = attachment_rows(http, files, true);
        failed |= term == latest && rows.is_err();
        let rows = rows.unwrap_or_default();
        out.push(Article {
            term,
            mid,
            link,
            body,
            rows,
        });
    }
    (out, failed)
}

// Latest and previous term, the exams, their pages, and whether the latest term is incomplete.
type Public = (Term, Option<Term>, Schedule, Pages, bool);
fn public_with_prev(faculty: &str, program: &str) -> Result<Public> {
    let http = Client::builder()
        .timeout(Duration::from_secs(25))
        .redirect(Policy::custom(|a| {
            if trusted(a.url()) && a.previous().len() < 5 {
                a.follow()
            } else {
                a.stop()
            }
        }))
        .build()
        .map_err(|_| NETWORK)?;
    let project = matches!(program, "tcta" | "tientien");
    let ctda = if faculty == "cntt" && project {
        ctda_exam_articles(&http)
    } else {
        (vec![], false)
    };
    let html = |url| String::from_utf8(download(&http, url)?).map_err(|_| NETWORK);
    let index = Url::parse(&crate::academic::source("exams", SOURCE))
        .map_err(|_| NETWORK)
        .and_then(|source| Ok((source.clone(), html(source)?)));
    assemble(faculty, program, index, ctda, |url, id, name, term| {
        fetch_article(&http, url, id, name, project, term)
    })
}

fn assemble(
    faculty: &str,
    program: &str,
    index: Result<(Url, String)>,
    (ctda_rows, ctda_failed): (Vec<Article>, bool),
    fetch: impl Fn(&Url, u32, &str, Term) -> Result<Vec<Article>>,
) -> Result<Public> {
    let mut schedule = Schedule::new();
    let mut pages = Pages::new();
    let mut kt_terms: Option<(Term, Option<Term>)> = None;
    let mut kt_err: Option<&'static str> = None;
    match index {
        Ok((source, index)) => {
            let prefix = format!("{}/", source.path());
            let articles: Vec<_> = links(&index)
                .filter_map(|(url, name)| {
                    if !trusted(&url) {
                        return None;
                    }
                    let id = url
                        .path()
                        .strip_prefix(&prefix)?
                        .split_once('-')?
                        .0
                        .parse::<u32>()
                        .ok()?;
                    let name = normalize(name);
                    Some((title(&name)?, name, url, id))
                })
                .collect();
            // Every exam page links to some schedule; none at all means the page changed.
            if articles.is_empty() {
                kt_err = Some(UNREADABLE);
            }
            if let Some((latest, prev, mut selected)) = pick_articles(&articles, faculty, program) {
                kt_terms = Some((latest, prev));
                selected.sort_by_key(|a| a.1);
                let mut visited = BTreeSet::new();
                for (url, id, name, term) in selected {
                    if !visited.insert(id) {
                        continue;
                    }
                    match fetch(&url, id, &name, term) {
                        Ok(articles) => {
                            for article in articles {
                                merge_article(&mut schedule, &mut pages, article)
                            }
                        }
                        Err(e) if term == latest => kt_err = Some(e),
                        Err(_) => {}
                    }
                }
            }
        }
        Err(e) => kt_err = Some(e),
    }
    for article in ctda_rows {
        merge_article(&mut schedule, &mut pages, article);
    }
    let mut all_terms: BTreeSet<Term> = schedule.keys().map(|(t, _, _)| *t).collect();
    if let Some((l, p)) = kt_terms {
        all_terms.insert(l);
        if let Some(p) = p {
            all_terms.insert(p);
        }
    }
    let newest = all_terms.iter().copied().max();
    let partial = kt_err.is_some()
        || ctda_failed
        || newest.is_some_and(|newest| {
            !schedule
                .iter()
                .any(|((term, _, _), rows)| *term == newest && !rows.is_empty())
        });
    if schedule.is_empty() {
        return Err(kt_err.unwrap_or(if partial { UNREADABLE } else { NONE }));
    }
    let latest = newest.ok_or(NONE)?;
    let prev = all_terms.iter().copied().filter(|&t| t < latest).max();
    for rows in schedule.values_mut() {
        rows.sort();
        rows.dedup()
    }
    Ok((latest, prev, schedule, pages, partial))
}

#[allow(dead_code)]
fn public(faculty: &str, program: &str) -> Result<(Term, Schedule, Pages)> {
    let (latest, _, schedule, pages, _) = public_with_prev(faculty, program)?;
    Ok((latest, schedule, pages))
}

pub(super) fn course(short: &str) -> Option<(Term, &str, String)> {
    let mut parts = short.split('_').map(str::trim);
    let first = parts.next()?;
    let (semester, code) = if let Some(fit) = first.strip_prefix("CQ") {
        let (year, hk) = fit.split_once("HK")?;
        (term(year, hk)?, parts.next()?)
    } else {
        let year = parts.next()?.trim_start_matches("NH");
        let (year, hk) = if year.len() == 5 {
            year.split_at_checked(4)?
        } else {
            (year, parts.next()?.trim_start_matches("HK"))
        };
        (term(year, hk)?, first)
    };
    if !valid(code) {
        return None;
    }
    let class = parts.collect::<Vec<_>>().join("_").to_ascii_uppercase();
    let guess = if let Some(y) = class.strip_prefix("CNTN20") {
        format!("{y}TN")
    } else if let Some(y) = class.strip_prefix("TTNT20") {
        format!("{y}TNT")
    } else if let Some((y, n)) = class.strip_prefix("CQ20").and_then(|s| s.split_once('/')) {
        format!("{y}_{n}")
    } else {
        class
    };
    Some((semester, code, guess))
}
pub(super) fn typed(input: &str) -> Option<NaiveDateTime> {
    let at = NaiveDateTime::parse_from_str(input, TYPED).ok()?;
    (at.format(TYPED).to_string() == input).then_some(at)
}
// How many digits a date field holds, and the separator that follows each full group.
pub(super) type Layout = (usize, &'static [(usize, char)]);
pub(super) const TIME: Layout = (4, &[(2, ':')]);
pub(super) const DATE: Layout = (8, &[(2, '/'), (4, '/')]);
pub(super) const TIME_DATE: Layout = (12, &[(2, ':'), (4, ' '), (6, '/'), (8, '/')]);
#[cfg(not(lumus_mobile))]
pub(super) const DATE_TIME: Layout = (12, &[(2, '/'), (4, '/'), (8, ' '), (10, ':')]);
// Stands where a digit was deleted, so the ones after it keep their places.
pub(super) const BLANK: char = '_';

// Keeps the digits and blanks and adds each separator as soon as its group is full.
pub(super) fn lay_out(input: &str, (limit, separators): Layout) -> String {
    let slots: String = input
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == BLANK)
        .take(limit)
        .collect();
    let mut out = String::new();
    for (i, slot) in slots.trim_end_matches(BLANK).chars().enumerate() {
        out.push(slot);
        if let Some((_, sep)) = separators.iter().find(|(pos, _)| *pos == i + 1) {
            out.push(*sep);
        }
    }
    out
}
fn manual(input: &str) -> Option<NaiveDateTime> {
    let at = NaiveDateTime::parse_from_str(input, FORMAT).ok()?;
    (at.format(FORMAT).to_string() == input).then_some(at)
}

// A time the student set over the school's: "=", their time and room (empty when it is the
// school's), the school's time and room at that moment, and the choice they had made before.
struct Own<'a> {
    at: NaiveDateTime,
    room: &'a str,
    was: Option<(NaiveDateTime, &'a str)>,
    prior: Option<&'a str>,
}
fn own(choice: &str) -> Option<Own<'_>> {
    let mut parts = choice.strip_prefix('=')?.splitn(5, '|');
    let at = manual(parts.next()?)?;
    let room = parts.next()?;
    let was = manual(parts.next()?);
    let place = parts.next()?;
    Some(Own {
        at,
        room,
        was: was.map(|at| (at, place)),
        prior: parts.next().filter(|p| !p.is_empty()),
    })
}
// A choice that holds a time of the student's own.
fn typed_choice(choice: &str) -> Option<NaiveDateTime> {
    match own(choice) {
        Some(own) => Some(own.at),
        None => manual(choice.strip_prefix('@')?),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MatchKind {
    Explicit,
    // No term in the name; the start date falls in the term.
    Guessed,
    // No term in the name, and the start date does not say; only the Portal can confirm it.
    Unlabeled,
}

fn term_to_year_hk(t: Term) -> (i32, u8) {
    (2000 + i32::from(t.0 / 100), t.1)
}

fn year_hk_to_term((y, hk): (i32, u8)) -> Term {
    let a = (y % 100) as u16;
    let b = ((y + 1) % 100) as u16;
    (a * 100 + b, hk)
}

fn enrollment_course(
    project: bool,
    c: &serde_json::Value,
    now: i64,
    semester: Term,
) -> Option<(String, String, MatchKind)> {
    enrollment_any(project, c, now, semester).filter(|(.., kind)| *kind != MatchKind::Unlabeled)
}

fn enrollment_any(
    project: bool,
    c: &serde_json::Value,
    now: i64,
    semester: Term,
) -> Option<(String, String, MatchKind)> {
    if crate::course_inactive(c, now) {
        return None;
    }
    let short = c["shortname"].as_str().unwrap_or_default();
    if let Some((term, code, class)) = course(short) {
        return (term == semester).then(|| (code.into(), class, MatchKind::Explicit));
    }
    if let Some(parsed) = crate::parse_course_term(short) {
        if year_hk_to_term(parsed) != semester {
            return None;
        }
        let code = short
            .split(|ch: char| !ch.is_ascii_alphanumeric())
            .find(|s| valid(s))?;
        return Some((code.into(), String::new(), MatchKind::Explicit));
    }
    let sem_year = term_to_year_hk(semester).0;
    if let Some(year) = crate::parse_course_academic_year(short)
        && year != sem_year
    {
        return None;
    }
    let fullname = c["fullname"].as_str().unwrap_or_default();
    if let Some(parsed) = crate::parse_course_term(fullname)
        && year_hk_to_term(parsed) != semester
    {
        return None;
    }
    if let Some(year) = crate::parse_course_academic_year(fullname)
        && year != sem_year
    {
        return None;
    }
    let code = short
        .split(|ch: char| !ch.is_ascii_alphanumeric())
        .find(|s| valid(s))?;
    let start = c["startdate"].as_i64().unwrap_or_default();
    let guessed = if project {
        chrono::DateTime::from_timestamp(start, 0)
            .map(|d| crate::project_term(d.with_timezone(&Local).date_naive()))
    } else {
        crate::term_from_startdate(start)
    };
    let started_this_term =
        start > 0 && start <= now && guessed.is_some_and(|t| year_hk_to_term(t) == semester);
    let kind = if started_this_term {
        MatchKind::Guessed
    } else {
        MatchKind::Unlabeled
    };
    Some((code.into(), String::new(), kind))
}

#[derive(Clone, Debug)]
pub(super) struct Slot {
    key: String,
    name: String,
    mid: bool,
    guesses: Vec<String>,
    rows: Vec<Exam>,
    // The school's announcement for this exam, or empty when it is not known.
    page: String,
    // The student's own exam from the Portal, which wins over the public schedule.
    portal: Option<Exam>,
    // What a lecturer called an exam set in the course forum ("Vấn đáp"), else empty.
    label: String,
}
// The page of a slot that holds an exam set in a course forum.
const FORUM: &str = "forum";
impl Slot {
    // Only a page on the school's own site is ever opened.
    fn page(&self) -> Option<&str> {
        let url = Url::parse(&self.page).ok()?;
        ((trusted(&url) && self.page.starts_with(&format!("{SOURCE}/"))) || ctda_trusted(&url))
            .then_some(&self.page)
    }
    fn kind(&self) -> &str {
        if !self.label.is_empty() {
            &self.label
        } else if self.mid {
            "Giữa kỳ"
        } else {
            "Cuối kỳ"
        }
    }
    fn matches(&self, query: &str, selected: Option<&Exam>, now: NaiveDateTime) -> bool {
        if query.is_empty() {
            return true;
        }
        let name = normalize(&self.name);
        let matches = |r: &Exam| {
            let fields = normalize(&format!("{} {} {}", name, r.class, r.place));
            query.split_whitespace().all(|word| fields.contains(word))
        };
        name.contains(query)
            || match selected {
                Some(r) => matches(r),
                None => self.rows.iter().any(|r| r.at >= now && matches(r)),
            }
    }

    fn choice(&self, row: &Exam) -> String {
        if self.rows.iter().any(|r| {
            r.class.eq_ignore_ascii_case(&row.class) && (r.at, &r.place) != (row.at, &row.place)
        }) {
            row.identity()
        } else {
            row.class.clone()
        }
    }
    // The school's exam behind an edited one, and whether it changed since the edit.
    fn edited(&self, choice: Option<&str>) -> Option<(Option<Exam>, bool)> {
        let own = own(choice?)?;
        let school = self.selected(own.prior);
        let moved = school
            .as_ref()
            .zip(own.was)
            .is_some_and(|(s, (at, place))| s.at != at || s.place.replace('|', " ") != place);
        Some((school, moved))
    }
    // An edited time that has passed gives way to a later one of the school.
    fn at(&self, choice: Option<&str>, now: NaiveDateTime) -> Option<Exam> {
        let exam = self.selected(choice);
        if exam.as_ref().is_some_and(|e| e.at < now)
            && let Some((Some(school), _)) = self.edited(choice)
            && school.at >= now
        {
            return Some(school);
        }
        exam
    }
    fn selected(&self, choice: Option<&str>) -> Option<Exam> {
        if let Some(own) = choice.and_then(own) {
            let school = self.selected(own.prior);
            let (class, teacher, place) = school.map_or_else(
                || ("Thi riêng".to_owned(), String::new(), String::new()),
                |e| (e.class, e.teacher, e.place),
            );
            return Some(Exam {
                at: own.at,
                class,
                teacher,
                place: if own.room.is_empty() {
                    place
                } else {
                    own.room.into()
                },
            });
        }
        if let Some(exam) = &self.portal {
            return Some(exam.clone());
        }
        if let Some(input) = choice.and_then(|s| s.strip_prefix('@')) {
            return Some(Exam {
                at: manual(input)?,
                class: "Thi riêng".into(),
                teacher: String::new(),
                place: String::new(),
            });
        }
        let mut matches = self.rows.iter().filter(|r| match choice {
            Some(class) => r.class.eq_ignore_ascii_case(class) || r.identity() == class,
            None => self
                .guesses
                .iter()
                .any(|c| c.eq_ignore_ascii_case(&r.class)),
        });
        let row = matches.next()?;
        matches
            .all(|r| r.at == row.at && r.place == row.place)
            .then(|| row.clone())
    }
}

type Choices = BTreeMap<String, String>;
type SavedExam = (String, String, String, String);
type SavedSlot = (String, String, bool, Vec<String>, Vec<SavedExam>, String);
type Cache = (String, i64, Vec<SavedSlot>);
fn cache_path() -> std::path::PathBuf {
    platform::data_dir().join("exams.json")
}
fn choices_path() -> std::path::PathBuf {
    platform::config_dir().join("exam-choices.json")
}
// A pending background save must not recreate a directory after uninstall.
pub(super) static STOPPED: std::sync::Mutex<bool> = std::sync::Mutex::new(false);
pub(super) fn stop_saves() {
    *STOPPED.lock().unwrap_or_else(|e| e.into_inner()) = true;
}
pub(super) fn resume_saves() {
    *STOPPED.lock().unwrap_or_else(|e| e.into_inner()) = false;
}

// Serialize saves so a quick second edit cannot be overwritten by the first.
fn queue_save(write: impl FnOnce() + Send + 'static) {
    type Write = Box<dyn FnOnce() + Send>;
    static SAVES: LazyLock<std::sync::mpsc::Sender<Write>> = LazyLock::new(|| {
        let (tx, rx) = std::sync::mpsc::channel::<Write>();
        std::thread::spawn(move || {
            for write in rx {
                let stopped = STOPPED.lock().unwrap_or_else(|e| e.into_inner());
                if *stopped {
                    continue;
                }
                write();
            }
        });
        tx
    });
    if SAVES.send(Box::new(write)).is_err() {
        eprintln!("Không lưu được dữ liệu lịch thi.")
    }
}
// User choices are term-specific. Only an explicit edit may change them.
// Commit before acknowledging the edit, even if the app exits immediately.
pub(super) fn save_choice(key: &str, value: Option<&str>) -> Result<Choices> {
    const ERROR: &str = "Không lưu được lựa chọn lịch thi.";
    let stopped = STOPPED.lock().unwrap_or_else(|e| e.into_inner());
    if *stopped {
        return Err(ERROR);
    }
    let mut choices: Choices = super::read_optional(choices_path())?.unwrap_or_default();
    if let Some(value) = value {
        choices.insert(key.into(), value.into());
    } else {
        choices.remove(key);
    }
    fs::create_dir_all(platform::config_dir()).map_err(|_| ERROR)?;
    reminders::save(
        &choices_path(),
        &serde_json::to_vec(&choices).map_err(|_| ERROR)?,
    )?;
    Ok(choices)
}
fn read_cache(profile: Option<String>) -> (Choices, Vec<Slot>, i64) {
    // The downloaded schedule is disposable. Its format may change between releases.
    checked_cache(profile).unwrap_or_else(|_| {
        let choices = super::read_optional(choices_path())
            .ok()
            .flatten()
            .unwrap_or_default();
        (choices, vec![], 0)
    })
}
fn checked_cache(profile: Option<String>) -> Result<(Choices, Vec<Slot>, i64)> {
    let choices = super::read_optional(choices_path())?.unwrap_or_default();
    let Some(profile) = profile else {
        return Ok((choices, vec![], 0));
    };
    let cache: Option<Cache> = super::read_optional(cache_path())?;
    let Some((_, stamp, list)) = cache.filter(|(key, ..)| *key == profile) else {
        return Ok((choices, vec![], 0));
    };
    let slots = list
        .into_iter()
        .map(|(key, name, mid, guesses, rows, page)| Slot {
            key,
            name,
            mid,
            guesses,
            page,
            portal: None,
            label: String::new(),
            rows: rows
                .into_iter()
                .filter_map(|(date, class, place, teacher)| {
                    Some(Exam {
                        at: manual(&date)?,
                        class,
                        place,
                        teacher,
                    })
                })
                .collect(),
        })
        .collect();
    Ok((choices, slots, stamp))
}
fn save_cache(profile: String, stamp: i64, slots: &[Slot]) {
    let rows: Vec<_> = slots
        .iter()
        .filter(|s| s.page != portal::ADDRESS && s.page != FORUM)
        .map(|s| {
            let exams: Vec<_> = s
                .rows
                .iter()
                .map(|r| {
                    (
                        r.at.format(FORMAT).to_string(),
                        &r.class,
                        &r.place,
                        &r.teacher,
                    )
                })
                .collect();
            (&s.key, &s.name, s.mid, &s.guesses, exams, &s.page)
        })
        .collect();
    if let Ok(bytes) = serde_json::to_vec(&(profile, stamp, rows))
        && (fs::create_dir_all(platform::data_dir()).is_err()
            || reminders::save(&cache_path(), &bytes).is_err())
    {
        eprintln!("Không lưu được lịch thi.");
    }
}
// Every course on the signed-in Courses sites, whether any site was signed in, and whether one failed.
fn courses(http: &Client, sites: Vec<Site>) -> (Vec<serde_json::Value>, bool, bool) {
    let mut courses = vec![];
    let mut signed = false;
    let mut failed = false;
    for result in crate::across_sites(&sites, |site| {
        let Some(token) = login::saved(site)? else {
            return Ok(None);
        };
        let data = crate::site_data(site, http, &token, true)?;
        match data {
            serde_json::Value::Array(list) => Ok(Some(list)),
            _ => {
                check(&data)?;
                Err(NETWORK)
            }
        }
    }) {
        match result {
            Ok(Some(list)) => {
                signed = true;
                courses.extend(list)
            }
            Ok(None) | Err(INVALID_TOKEN) => (),
            Err(_) => failed = true,
        }
    }
    (courses, signed, failed)
}
// For each term, its course codes' first and last day on Courses, as Unix times.
pub(super) fn course_dates(sites: Vec<Site>, terms: &[Term]) -> Vec<BTreeMap<String, (i64, i64)>> {
    let project = crate::Studies::saved().is_project();
    let mut dates = vec![BTreeMap::new(); terms.len()];
    let Ok(http) = client() else {
        return dates;
    };
    let now = Local::now().timestamp();
    for c in courses(&http, sites).0 {
        let start = c["startdate"].as_i64().unwrap_or_default();
        let end = c["enddate"].as_i64().unwrap_or_default();
        for (i, &term) in terms.iter().enumerate() {
            if let Some((code, _, kind)) = enrollment_course(project, &c, now, term) {
                // A name without its term is only guessed to be the current one.
                if i > 0 && kind != MatchKind::Explicit {
                    continue;
                }
                dates[i].insert(code, (start, end));
            }
        }
    }
    dates
}
fn collect_enrolled(
    courses: &[serde_json::Value],
    now: chrono::DateTime<Local>,
    semester: Term,
    (prev, project): (Option<Term>, bool),
    schedule: &Schedule,
    ended: &super::subjects::Ended,
    portal: &portal::Data,
) -> BTreeMap<(Term, String), (String, Vec<String>)> {
    let sem_label = portal::names(term_to_year_hk(semester)).0;
    let portal_codes: BTreeSet<String> = portal
        .classes
        .iter()
        .filter(|c| c.term == sem_label)
        .map(|c| c.code.to_ascii_uppercase())
        .chain(
            portal
                .exams
                .iter()
                .filter(|e| e.term == sem_label)
                .map(|e| e.code.to_ascii_uppercase()),
        )
        .collect();
    // Lessons end before the exam does: an ended course stays while its exam is still to come.
    let over = |term: Term, label: &str, code: &str| {
        ended.hidden(label, code, now.date_naive())
            && ![true, false].iter().any(|mid| {
                let rows = schedule.get(&(term, code.to_owned(), *mid));
                rows.is_some_and(|rows| rows.iter().any(|r| r.at >= now.naive_local()))
            })
    };
    let mut enrolled = BTreeMap::new();
    for c in courses {
        let (term, code, class) = if let Some((code, class, _)) =
            enrollment_any(project, c, now.timestamp(), semester).filter(|(code, _, kind)| {
                match kind {
                    MatchKind::Explicit => true,
                    // The Portal knows this term's classes; a start date is only a guess without it.
                    _ if !portal_codes.is_empty() => {
                        portal_codes.contains(&code.to_ascii_uppercase())
                    }
                    MatchKind::Guessed => true,
                    MatchKind::Unlabeled => false,
                }
            }) {
            (semester, code, class)
        } else if let Some(prev) = prev
            && let Some((code, class, MatchKind::Explicit)) =
                enrollment_course(project, c, now.timestamp(), prev)
            && schedule.iter().any(|((t, c_code, _), rows)| {
                *t == prev && c_code == &code && rows.iter().any(|r| r.at >= now.naive_local())
            })
        {
            (prev, code, class)
        } else {
            continue;
        };
        let term_label = portal::names(term_to_year_hk(term)).0;
        if over(term, &term_label, &code) {
            continue;
        }
        let name = reminders::html_text(c["fullname"].as_str().unwrap_or(&code));
        let (_, guesses) = enrolled.entry((term, code)).or_insert((name, vec![]));
        if !class.is_empty() {
            guesses.push(class)
        }
    }
    // An imported timetable can supply a missing Courses section or a Portal-only class.
    for c in &portal.classes {
        let code = c.code.to_ascii_uppercase();
        if c.term != sem_label
            || over(semester, &c.term, &code)
            || ![true, false]
                .iter()
                .any(|mid| schedule.contains_key(&(semester, code.clone(), *mid)))
        {
            continue;
        }
        let (_, groups) = enrolled
            .entry((semester, code))
            .or_insert_with(|| (c.name.clone(), vec![]));
        if !c.group.is_empty() && !groups.contains(&c.group) {
            groups.push(c.group.clone());
        }
    }
    enrolled
}
fn load(sites: Vec<Site>, faculty: &str, program: &str) -> Result<(Vec<Slot>, bool)> {
    let http = client()?;
    let ((courses, signed, failed), schedule) = std::thread::scope(|scope| {
        let public = scope.spawn(|| public_with_prev(faculty, program));
        (courses(&http, sites), public.join().unwrap_or(Err(NETWORK)))
    });
    let portal_data = portal::active_load(&crate::Studies::saved());
    if !signed && portal_data.classes.is_empty() {
        return Err(if failed { NETWORK } else { LOGIN });
    }
    let (semester, prev, mut schedule, mut pages, partial) = schedule?;
    let now = Local::now();
    let ended = super::subjects::Ended::load().unwrap_or_default();
    let enrolled = collect_enrolled(
        &courses,
        now,
        semester,
        (prev, matches!(program, "tcta" | "tientien")),
        &schedule,
        &ended,
        &portal_data,
    );
    let midterms = schedule
        .iter()
        .any(|((_, _, mid), rows)| *mid && rows.iter().any(|r| r.at >= now.naive_local()));
    let mut slots = vec![];
    for ((term, code), (name, guesses)) in enrolled {
        let key = format!("{}-{}-{code}", term.0, term.1);
        for mid in [true, false] {
            let rows = schedule
                .remove(&(term, code.clone(), mid))
                .unwrap_or_default();
            let page = pages.remove(&(term, code.clone(), mid)).unwrap_or_default();
            if mid && !midterms {
                continue;
            }
            slots.push(Slot {
                key: format!("{key}-{mid}"),
                name: name.clone(),
                mid,
                guesses: guesses.clone(),
                rows,
                page,
                portal: None,
                label: String::new(),
            });
        }
    }
    Ok((slots, failed || partial))
}

// Android drives this tab through plain calls instead of the Iced state machine.
#[cfg(lumus_mobile)]
#[path = "../../android/core/src/book/exams.rs"]
pub(crate) mod mobile;

#[derive(Clone, Debug)]
pub(super) enum Action {
    Cached(u64, Result<(Choices, Vec<Slot>, i64)>),
    Loaded(u64, Result<(Vec<Slot>, bool)>),
    Retry,
    Edit(String),
    Choose(String, String),
    ToggleHidden,
    Restore(String),
    // Forget the student's pick, back to the class matched on its own.
    Reset(String),
    Input(String),
    Save,
}
#[derive(Default)]
pub(super) struct State {
    generation: u64,
    slots: Vec<Slot>,
    choices: Choices,
    editing: String,
    input: String,
    invalid: Option<&'static str>,
    status: Option<&'static str>,
    loading: bool,
    refreshed: i64,
    cached_at: Option<i64>,
    pub(super) portal: Vec<portal::Exam>,
    // Exams set in course forums, with what they are called.
    pub(super) forum: Vec<(String, portal::Exam)>,
}

impl State {
    // Whether the schedule was ever read, so an empty list may be called empty.
    pub(super) fn fetched(&self) -> bool {
        self.refreshed > 0
    }
}
impl State {
    pub(super) fn preview() -> Self {
        let row = Exam {
            at: manual("16/12/2026 09:55").unwrap(),
            class: "24TN".into(),
            teacher: "Nguyễn An".into(),
            place: "LT".into(),
        };
        Self {
            slots: vec![
                Slot {
                    key: "CSC10004".into(),
                    name: "Cấu trúc dữ liệu".into(),
                    mid: false,
                    guesses: vec![row.class.clone()],
                    rows: vec![row.clone()],
                    page: String::new(),
                    portal: None,
                    label: String::new(),
                },
                Slot {
                    key: "MTH00044".into(),
                    name: "Giải tích".into(),
                    mid: true,
                    guesses: vec![],
                    rows: vec![Exam {
                        class: "24_6".into(),
                        ..row
                    }],
                    page: String::new(),
                    portal: None,
                    label: String::new(),
                },
            ],
            ..Self::default()
        }
    }
    // One exam of the student's own, for captures.
    #[cfg(debug_assertions)]
    pub(super) fn sample(name: &str, at: NaiveDateTime, room: &str) -> Self {
        let mut state = Self::preview();
        state.slots.truncate(1);
        state.slots[0].name = name.into();
        state.slots[0].rows[0].at = at;
        state.slots[0].rows[0].place = room.into();
        state
    }
    pub(super) fn with_portal(data: &portal::Data) -> Self {
        Self {
            portal: data.exams.clone(),
            ..Self::default()
        }
    }
    // Puts the Portal's exams on their courses, and adds those Courses or the school did not list.
    pub(super) fn merge_portal(&mut self) {
        self.slots
            .retain(|s| s.page != portal::ADDRESS && s.page != FORUM);
        for slot in &mut self.slots {
            slot.portal = None;
        }
        for e in &self.portal {
            let key = format!("{}-{}-{}", portal::Exam::term_key(&e.term), e.code, e.mid);
            let exam = Exam {
                at: e.at,
                class: e.class.clone(),
                place: e.location(),
                teacher: String::new(),
            };
            match self.slots.iter_mut().find(|s| s.key == key) {
                Some(slot) => slot.portal = Some(exam),
                None => self.slots.push(Slot {
                    key,
                    name: e.name.clone(),
                    mid: e.mid,
                    guesses: vec![],
                    rows: vec![],
                    page: portal::ADDRESS.into(),
                    portal: Some(exam),
                    label: String::new(),
                }),
            }
        }
        for (label, e) in &self.forum {
            // A notice moved this sitting; once the official list says otherwise, that wins.
            if let Some((term, at)) = e.term.split_once('|') {
                let key = format!("{}-{}-{}", portal::Exam::term_key(term), e.code, e.mid);
                if let Some(exam) = self
                    .slots
                    .iter_mut()
                    .find(|s| s.key == key)
                    .and_then(|s| s.portal.as_mut())
                    .filter(|p| p.at.to_string() == at)
                {
                    exam.at = e.at;
                    exam.place = e.room.clone();
                }
                continue;
            }
            let day = e.at.date();
            // The school's or the Portal's listing of the same exam is already here.
            let known = self.slots.iter().any(|s| {
                s.key.contains(&format!("-{}-", e.code))
                    && (s.portal.iter().chain(&s.rows)).any(|r| {
                        r.at == e.at
                            || (r.at.date() == day
                                && !matches!(
                                    label.as_str(),
                                    "Vấn đáp"
                                        | "Thi thực hành"
                                        | "Seminar"
                                        | "Bảo vệ đồ án"
                                        | "Thuyết trình"
                                ))
                    })
            });
            if !known {
                self.slots.push(Slot {
                    key: format!("forum-{}-{}", e.code, e.at.format("%Y%m%d%H%M")),
                    name: e.name.clone(),
                    mid: e.mid,
                    guesses: vec![],
                    rows: vec![],
                    page: FORUM.into(),
                    portal: Some(Exam {
                        at: e.at,
                        class: e.class.clone(),
                        place: e.room.clone(),
                        teacher: String::new(),
                    }),
                    label: label.clone(),
                });
            }
        }
    }
    // The page for the first shown exam that has one, then for any exam, else the archive.
    fn page_for<'a>(&'a self, shown: &[(&'a Slot, Option<Exam>)]) -> &'a str {
        shown
            .iter()
            .map(|(slot, _)| *slot)
            .chain(&self.slots)
            .find_map(Slot::page)
            .unwrap_or(SOURCE)
    }
    fn filtered(
        &self,
        now: NaiveDateTime,
        query: &str,
        hidden: bool,
    ) -> Vec<(&Slot, Option<Exam>)> {
        let mut list = vec![];
        for slot in &self.slots {
            let choice = self.choices.get(&slot.key).map(String::as_str);
            let prior = choice.and_then(|s| s.strip_prefix('!'));
            if prior.is_some() != hidden {
                continue;
            }
            let exam = slot.at(prior.or(choice).filter(|s| !s.is_empty()), now);
            if exam.as_ref().is_none_or(|r| r.at >= now) && slot.matches(query, exam.as_ref(), now)
            {
                list.push((slot, exam))
            }
        }
        list.sort_by_key(|(_, e)| e.as_ref().map_or(NaiveDateTime::MAX, |r| r.at));
        list
    }
    fn prune(&mut self, now: NaiveDateTime) -> bool {
        let mut changed = false;
        self.slots.retain_mut(|slot| {
            let choice = self
                .choices
                .get(&slot.key)
                .map(|s| s.strip_prefix('!').unwrap_or(s));
            let expired = slot.rows.iter().any(|r| r.at < now);
            if !expired && !choice.is_some_and(|s| s.starts_with(['@', '='])) {
                return true;
            }
            // Resolve before removing rows so a finished exam cannot reappear as unassigned.
            let selected = slot.at(choice.filter(|s| !s.is_empty()), now);
            if selected.as_ref().is_some_and(|r| r.at < now) {
                changed = true;
                return false;
            }
            if expired {
                changed = true;
                slot.rows.retain(|r| r.at >= now);
                if selected.is_none() {
                    // Dropping one of two possible times must not silently pick the other.
                    slot.guesses.clear();
                    return !slot.rows.is_empty() || choice == Some("@");
                }
            }
            true
        });
        changed
    }
    // The choice to save for a time and room of the student's own; None goes back to the school's.
    pub(super) fn own_choice(
        &self,
        key: &str,
        at: NaiveDateTime,
        room: &str,
    ) -> Result<Option<String>> {
        let slot = self
            .slots
            .iter()
            .find(|s| s.key == key)
            .ok_or("Không tìm thấy ca thi này. Hãy tải lại lịch thi.")?;
        let choice = self.choices.get(key).map(|s| s.trim_start_matches('!'));
        let prior = match choice.and_then(own) {
            Some(own) => own.prior,
            None => choice.filter(|c| !c.is_empty() && !c.starts_with('@')),
        };
        let school = slot.selected(prior);
        let room: String = room.trim().replace('|', " ").chars().take(60).collect();
        if school
            .as_ref()
            .is_some_and(|s| s.at == at && s.place == room)
        {
            return Ok(prior.map(str::to_owned));
        }
        let (was, place) = school.map_or_else(Default::default, |s| {
            (s.at.format(FORMAT).to_string(), s.place.replace('|', " "))
        });
        Ok(Some(format!(
            "={}|{}|{was}|{place}|{}",
            at.format(FORMAT),
            if room == place { "" } else { &room },
            prior.unwrap_or_default()
        )))
    }
    // The choice that goes back to the school's time.
    pub(super) fn school_choice(&self, key: &str) -> Option<String> {
        own(self.choices.get(key)?)?.prior.map(str::to_owned)
    }
    pub(super) fn choice(&self, key: &str) -> Option<&String> {
        self.choices.get(key)
    }
    pub(super) fn choices(&self) -> &Choices {
        &self.choices
    }
    pub(super) fn choices_mut(&mut self) -> &mut Choices {
        &mut self.choices
    }
    pub(super) fn choose(&mut self, key: &str, choice: Option<String>) {
        match choice {
            Some(choice) => self.choices.insert(key.into(), choice),
            None => self.choices.remove(key),
        };
    }
    // The exams and choices alone, without what is on screen.
    pub(super) fn copy(&self) -> Self {
        Self {
            slots: self.slots.clone(),
            choices: self.choices.clone(),
            portal: self.portal.clone(),
            forum: self.forum.clone(),
            ..Self::default()
        }
    }
    // The exams the student sits, soonest first.
    pub(super) fn listed(&self, now: NaiveDateTime) -> Vec<Listed> {
        self.filtered(now, "", false)
            .into_iter()
            .filter_map(|(slot, exam)| {
                let exam = exam?;
                let edited = slot.edited(self.choices.get(&slot.key).map(String::as_str));
                let (school, moved) = edited.unwrap_or_default();
                Some(Listed {
                    key: slot.key.clone(),
                    name: slot.name.clone(),
                    kind: slot.kind().into(),
                    at: exam.at,
                    place: exam.place,
                    school: school.map(|s| (s.at, s.place)),
                    moved,
                })
            })
            .collect()
    }
    #[cfg(not(lumus_mobile))]
    pub(super) fn expire(&mut self) {
        self.refreshed = 0;
    }
    pub(super) fn due(&self) -> bool {
        !self.loading
            && !(0..TTL).contains(&Local::now().timestamp().saturating_sub(self.refreshed))
    }
}
#[cfg(not(lumus_mobile))]
impl State {
    fn edit_choice(&mut self, key: String, value: Option<String>, preview: bool) {
        if preview {
            if let Some(value) = value {
                self.choices.insert(key, value);
            } else {
                self.choices.remove(&key);
            }
        } else {
            match save_choice(&key, value.as_deref()) {
                Ok(saved) => self.choices = saved,
                Err(error) => self.status = Some(error),
            }
        }
    }
    pub(super) fn cancel_edit(&mut self) -> bool {
        if self.editing.is_empty() {
            return false;
        }
        self.editing.clear();
        self.invalid = None;
        true
    }
}
#[cfg(not(lumus_mobile))]
impl App {
    fn exam_profile(&self) -> String {
        profile(
            &self.studies,
            &crate::synced_sites(&self.studies, &self.off),
        )
    }
    fn save_exam_cache(&self) {
        // Expiry must never restart the 12-hour refresh interval or persist a partial load.
        if !self.preview
            && let Some(stamp) = self.exams.cached_at
        {
            let slots = self.exams.slots.clone();
            let profile = self.exam_profile();
            queue_save(move || save_cache(profile, stamp, &slots));
        }
    }
    pub(super) fn expire_exams(&mut self) {
        if self.exams.prune(self.now) {
            self.save_exam_cache();
        }
    }
    pub(super) fn start_exams(&mut self, cache: bool) -> Task<Msg> {
        if self.preview {
            return Task::none();
        }
        self.exams.generation += 1;
        let generation = self.exams.generation;
        self.exams.slots.clear();
        self.exams.cached_at = None;
        self.exams.editing.clear();
        if !self.ready() {
            return Task::none();
        }
        self.exams.loading = true;
        let profile = cache.then(|| self.exam_profile());
        worker(
            move || Ok(read_cache(profile)),
            move |r| Msg::Exam(Action::Cached(generation, r)),
        )
    }
    pub(super) fn check_exam_login(&mut self) {
        if !self.preview
            && self.portal.classes.is_empty()
            && self.ready()
            && self
                .sites()
                .iter()
                .filter(|s| self.uses(**s))
                .all(|s| self.disconnected.contains(s) || self.expired.contains(s))
        {
            self.exams.generation += 1;
            self.exams.slots.clear();
            self.exams.loading = false;
            self.exams.status = Some(LOGIN);
            self.exams.refreshed = Local::now().timestamp();
        }
    }
    pub(super) fn exam_action(&mut self, action: Action) -> Task<Msg> {
        let ready = self.ready();
        if self.page == Page::Agenda && self.section == EXAMS {
            match &action {
                Action::Edit(key)
                | Action::Choose(key, _)
                | Action::Restore(key)
                | Action::Reset(key)
                    if !key.is_empty() =>
                {
                    self.animate(Change::Exam(key.clone()));
                }
                Action::Cached(id, Ok((_, slots, _))) | Action::Loaded(id, Ok((slots, _)))
                    if *id == self.exams.generation
                        && self.exams.slots.is_empty()
                        && !slots.is_empty() =>
                {
                    self.animate(Change::Rows(0));
                }
                _ => {}
            }
        }
        let state = &mut self.exams;
        match action {
            Action::Cached(id, result) if id == state.generation => {
                let (choices, slots, stamp) = result.unwrap_or_default();
                state.choices = choices
                    .into_iter()
                    .chain(std::mem::take(&mut state.choices))
                    .collect();
                state.slots = slots;
                state.merge_portal();
                state.loading = false;
                state.status = None;
                state.refreshed = stamp;
                state.cached_at = (stamp > 0).then_some(stamp);
                self.expire_exams();
                if self.exams.due() {
                    return self.exam_action(Action::Retry);
                }
            }
            Action::Retry if !self.preview && ready && !state.loading => {
                self.exams.loading = true;
                self.exams.generation += 1;
                let id = self.exams.generation;
                let sites = crate::synced_sites(&self.studies, &self.off);
                let faculty = self.studies.faculty.map_or("", |f| f.key);
                let program = self.studies.program.map_or("", |p| p.key);
                return worker(
                    move || load(sites, faculty, program),
                    move |r| Msg::Exam(Action::Loaded(id, r)),
                );
            }
            Action::Loaded(id, result) if id == state.generation => {
                state.loading = false;
                state.refreshed = Local::now().timestamp();
                match result {
                    Ok((slots, true)) => {
                        state.status = Some(
                            "Chưa tải được đầy đủ nên lịch thi có thể thiếu. Thử tải lại sau.",
                        );
                        if state.slots.is_empty() {
                            state.slots = slots;
                            state.merge_portal();
                            state.cached_at = None;
                            state.prune(self.now);
                        }
                    }
                    Ok((slots, false)) => {
                        state.slots = slots;
                        state.merge_portal();
                        state.status = None;
                        state.cached_at = Some(state.refreshed);
                        state.prune(self.now);
                        self.save_exam_cache();
                    }
                    Err(e) => {
                        state.status = Some(e);
                        if matches!(e, LOGIN | NONE) {
                            state.slots.clear();
                            state.merge_portal();
                        }
                    }
                }
            }
            Action::Edit(key) => {
                state.input = state
                    .choices
                    .get(&key)
                    .and_then(|c| typed_choice(c))
                    .map(|at| at.format(TYPED).to_string())
                    .unwrap_or_default();
                state.invalid = None;
                let separate = state.choices.get(&key).is_some_and(|s| s.starts_with('@'));
                state.editing = key;
                if separate {
                    return widget::operation::focus("exam-date");
                }
            }
            Action::Input(input) => {
                state.input = lay_out(&input, TIME_DATE);
                state.invalid = None;
            }
            Action::Save => {
                if let Some(at) = typed(&state.input) {
                    if at < self.now {
                        state.invalid = Some("Giờ thi phải ở trong tương lai.");
                        return Task::none();
                    }
                    let choose =
                        Action::Choose(state.editing.clone(), format!("@{}", at.format(FORMAT)));
                    return self.exam_action(choose);
                }
                state.invalid = Some("Nhập giờ và ngày hợp lệ, ví dụ 09:55 20/12/2026.");
            }
            Action::Choose(key, value) => {
                let focus_input = value == "@";
                state.editing = if focus_input {
                    self.day = None;
                    self.query.clear();
                    state.input = state
                        .choices
                        .get(&key)
                        .and_then(|c| typed_choice(c))
                        .map(|at| at.format(TYPED).to_string())
                        .unwrap_or_default();
                    state.invalid = None;
                    key.clone()
                } else {
                    String::new()
                };
                // A bare "!" is a legacy hidden exam. Preserve explicit choices after it.
                let value = if value == "!" {
                    let prior = state.choices.get(&key).map_or("", String::as_str);
                    if prior.starts_with('!') {
                        return Task::none();
                    }
                    format!("!{prior}")
                } else {
                    value
                };
                state.edit_choice(key, Some(value), self.preview);
                if focus_input {
                    return widget::operation::focus("exam-date");
                }
            }
            Action::ToggleHidden => {
                self.frame = Instant::now();
                let open = !self.hidden_exams.value();
                flip(&mut self.hidden_exams, open, self.frame);
            }
            Action::Reset(key) => {
                state.editing.clear();
                let value = state.school_choice(&key);
                state.edit_choice(key, value, self.preview);
            }
            Action::Restore(key) => {
                let Some(prior) = state.choices.get(&key).and_then(|s| s.strip_prefix('!')) else {
                    return Task::none();
                };
                let value = (!prior.is_empty()).then(|| prior.to_owned());
                state.edit_choice(key, value, self.preview);
            }
            _ => (),
        }
        Task::none()
    }
}
#[cfg(not(lumus_mobile))]
impl App {
    fn matching_exams(&self, hidden: bool) -> Vec<(&Slot, Option<Exam>)> {
        let query = if self.section == EXAMS {
            normalize(&self.query)
        } else {
            String::new()
        };
        self.exams.filtered(self.now, &query, hidden)
    }
    // Scheduled exams on one day for the Today page: time, subject and details.
    pub(super) fn exams_on(&self, day: NaiveDate) -> Vec<(NaiveDateTime, &str, String)> {
        self.scheduled_exams(Some(day))
            .into_iter()
            .map(|(at, name, details, _)| (at, name, details))
            .collect()
    }
    pub(super) fn scheduled_exams(
        &self,
        day: Option<NaiveDate>,
    ) -> Vec<(NaiveDateTime, &str, String, &str)> {
        self.exams
            .filtered(self.now, "", false)
            .into_iter()
            .filter_map(|(slot, exam)| {
                let r = exam.filter(|r| day.is_none_or(|d| r.at.date() == d))?;
                let mut details = format!("{}, {}", slot.kind(), r.class);
                if !r.place.is_empty() {
                    details.push_str(", ");
                    details.push_str(&r.place);
                }
                Some((r.at, slot.name.as_str(), details, slot.key.as_str()))
            })
            .collect()
    }
    // The room of one of a day's exams, for its block.
    pub(super) fn exam_room(&self, day: NaiveDate, name: &str, start: chrono::NaiveTime) -> String {
        self.exams
            .filtered(self.now, "", false)
            .into_iter()
            .find_map(|(slot, exam)| {
                exam.filter(|r| r.at.date() == day && r.at.time() == start && slot.name == name)
                    .map(|r| {
                        // "F102, cơ sở Linh Trung": only the room is wanted.
                        r.place
                            .split(", ")
                            .find(|part| part.contains(|c: char| c.is_ascii_digit()))
                            .unwrap_or_default()
                            .to_owned()
                    })
            })
            .unwrap_or_default()
    }
    pub(super) fn upcoming(&self) -> Vec<NaiveDateTime> {
        self.matching_exams(false)
            .into_iter()
            .filter_map(|(_, r)| r.map(|e| e.at))
            .collect()
    }
    pub(super) fn exam_sync(&self, p: Colors) -> El<'static> {
        let state = &self.exams;
        let status = if state.loading {
            "Đang tải lịch thi…".into()
        } else if self.sample_note() {
            "Dữ liệu mẫu".into()
        } else if self.preview {
            self.updated(self.now)
        } else if state.status.is_some() {
            "Chưa cập nhật được".into()
        } else {
            chrono::DateTime::from_timestamp(state.refreshed, 0)
                .filter(|_| state.refreshed > 0)
                .map_or_else(
                    || "Chưa cập nhật".into(),
                    |t| self.updated(t.with_timezone(&Local).naive_local()),
                )
        };
        let retry = state.status.is_some_and(|e| e != NONE && e != LOGIN);
        self.sync_bar(
            p,
            status,
            (!state.loading && !self.preview).then_some(Msg::Exam(Action::Retry)),
            retry,
        )
    }
    pub(super) fn exam_list(&self, colors: Colors, t: f32) -> El<'_> {
        let state = &self.exams;
        let p = colors.entrance(stage(t, 0));
        let row_alpha = |i, key: &str| {
            let mut alpha = self.row_alpha(t, i);
            if matches!(&self.change, Some(Change::Exam(changed)) if changed == key) {
                alpha = alpha.min(self.changed_alpha());
            }
            alpha
        };
        let on_day = |exam: &Option<Exam>| {
            self.day
                .is_none_or(|day| exam.as_ref().is_some_and(|r| r.at.date() == day))
        };
        let mut visible = self.matching_exams(false);
        visible.retain(|(_, exam)| on_day(exam));
        let mut hidden = self.matching_exams(true);
        hidden.retain(|(_, exam)| on_day(exam));
        // Open the announcement of the exam the list leads with, not the school's whole archive.
        let link = state.page_for(&visible);
        let link_color = if self.preview { p.muted } else { p.blue };
        let source_btn = p
            .text_action(
                row![
                    label("Xem lịch thi gốc", 14, link_color),
                    icon("open", 14, link_color)
                ]
                .align_y(Center)
                .spacing(6),
                Msg::Open(link.into()),
            )
            .on_press_maybe((!self.preview).then(|| Msg::Open(link.into())));
        let plan_btn = p
            .text_action(
                row![
                    label("Kế hoạch năm học", 14, link_color),
                    icon("file", 14, link_color)
                ]
                .align_y(Center)
                .spacing(6),
                school::Kind::Plan.open(),
            )
            .on_press_maybe((!self.preview).then_some(school::Kind::Plan.open()));
        let source: El<'_> = if self.preview {
            p.tip(source_btn, "Không khả dụng ở chế độ xem trước")
        } else {
            source_btn.into()
        };
        let mut plan_col = Column::new().spacing(2);
        let plan_el: El<'_> = if self.preview {
            p.tip(plan_btn, "Không khả dụng ở chế độ xem trước")
        } else {
            plan_btn.into()
        };
        plan_col = plan_col.push(plan_el);
        if !self.preview {
            let status = self.school_status(school::Kind::Plan);
            if status != "Mở PDF" {
                let err = self.school_error(school::Kind::Plan);
                plan_col = plan_col.push(
                    container(label(status, 13, if err { p.danger } else { p.muted }))
                        .padding(padding::left(10)),
                );
            }
        }
        let mut list = Column::new().width(Fill);
        if let Some(message) = state.status.filter(|&s| s != LOGIN) {
            list = list.push(self.notice(p, message)).push(space().height(12));
        }
        if visible.is_empty() && hidden.is_empty() {
            if state.loading {
                list = list.push(self.skeleton(p));
            } else if state.status == Some(LOGIN) {
                let connect = Row::with_children(self.connect_buttons(p));
                list = list.push(self.state_block(
                    p,
                    "user",
                    "Đăng nhập Courses để xem lịch thi",
                    Some("Lumus mở trình duyệt để bạn đăng nhập trang môn học.".into()),
                    Some(connect),
                ));
            } else if state.status.is_none() {
                let (title, action) = if !self.query.trim().is_empty() {
                    (
                        "Không tìm thấy kỳ thi phù hợp".into(),
                        Some(("Xoá tìm kiếm", Msg::Search(String::new()))),
                    )
                } else if let Some(day) = self.day {
                    (
                        format!("Ngày {} không có ca thi", day.format("%d/%m")),
                        Some(("Xem tất cả", Msg::Reset)),
                    )
                } else {
                    ("Không có lịch thi sắp tới".into(), None)
                };
                list = list.push(self.state_block(
                    p,
                    "exam",
                    title,
                    None,
                    action.map(|(name, msg)| row![p.btn(label(name, 14, p.blue), msg, p.next)]),
                ));
            }
        } else if visible.is_empty() {
            list = list
                .push(label(
                    "Không có lịch thi đang hiển thị. Các môn đã ẩn nằm ở mục bên dưới.",
                    14,
                    p.muted,
                ))
                .push(space().height(8));
        }
        let scheduled = visible.partition_point(|(_, exam)| exam.is_some());
        let visible_count = visible.len();
        let narrow_cards = self.width < 820.;
        for (i, (slot, exam)) in visible.into_iter().enumerate() {
            let alpha = row_alpha(i, &slot.key);
            let p = colors.fade(alpha);
            let key = &slot.key;
            let editing = state.editing == *key;
            let fixed = slot.portal.is_some();
            let separate = !fixed && state.choices.get(key).is_some_and(|s| s.starts_with('@'));
            let current = exam.clone();
            let kind = slot.kind();
            let toggle = Msg::Exam(Action::Edit(if editing {
                String::new()
            } else {
                key.clone()
            }));
            if let Some(r) = exam {
                let mut subtitle = format!("{kind}, {}", r.class);
                if !r.place.is_empty() {
                    subtitle.push_str(", ");
                    subtitle.push_str(&r.place);
                }
                if slot
                    .edited(state.choices.get(key).map(String::as_str))
                    .is_some()
                {
                    subtitle.push_str(", bạn đã sửa");
                }
                list = list.push(self.timeline_row(
                    p,
                    TimelineRow {
                        mark: None,
                        tick: None,
                        alpha,
                        at: r.at,
                        title: &slot.name,
                        subtitle,
                        remain: countdown(r.at.date(), self.now.date()),
                        action: Some(toggle.clone()),
                        active: i == 0,
                        show_date: true,
                        overdue: false,
                        expanded: editing,
                        prev: i > 0,
                        next: i + 1 < scheduled,
                    },
                ));
            } else {
                if i == scheduled {
                    if i > 0 {
                        list = list.push(space().height(24));
                    }
                    list = list
                        .push(label("Chưa xếp ca", 16, p.ink).font(BOLD))
                        .push(space().height(4))
                        .push(label(
                            "Chọn ca thi, nhập giờ thi riêng, hoặc chọn Không thi nếu môn không có thi (xem lại ở mục Đã ẩn).",
                            14,
                            p.muted,
                        ))
                        .push(space().height(10));
                } else {
                    list = list.push(line(p.line)).push(space().height(10));
                }
                let details = if separate {
                    format!("{kind}, thi riêng")
                } else {
                    kind.into()
                };
                // The three ways out are shown at once, since each one is easy to miss behind
                // a single button.
                let choices = slot.rows.iter().any(|r| r.at >= self.now);
                let action = |name: &'static str, color: Color, bg: Color, msg: Msg| {
                    p.btn(label(name, 14, color), msg, bg).padding([4, 10])
                };
                let mut actions = Row::new().spacing(6).align_y(Center);
                if editing {
                    actions = actions.push(action("Đóng", p.blue, CLEAR, toggle.clone()));
                } else {
                    if choices {
                        actions =
                            actions.push(action("Chọn ca thi", p.blue, p.next, toggle.clone()));
                    }
                    actions = actions
                        .push(if separate {
                            action("Nhập giờ thi riêng", p.blue, CLEAR, toggle.clone())
                        } else {
                            action(
                                "Thi riêng",
                                p.blue,
                                CLEAR,
                                Msg::Exam(Action::Choose(key.clone(), "@".into())),
                            )
                        })
                        .push(action(
                            "Không thi",
                            p.muted,
                            CLEAR,
                            Msg::Exam(Action::Choose(key.clone(), "!".into())),
                        ));
                }
                list = list.push(
                    column![
                        row![
                            label(&slot.name, 16, p.ink).width(Fill),
                            label(details, 14, p.muted)
                        ]
                        .align_y(Center)
                        .spacing(12)
                        .padding(padding::right(8)),
                        container(actions.wrap().vertical_spacing(4))
                            .width(Fill)
                            .align_x(iced::alignment::Horizontal::Right)
                    ]
                    .spacing(6),
                );
                if !editing {
                    list = list.push(space().height(12));
                }
            }
            if editing {
                let mut card = Column::new().spacing(8);
                let choose = |s: String| Msg::Exam(Action::Choose(key.clone(), s));
                if fixed {
                    let from_note = if slot.page == FORUM {
                        "Ca thi từ diễn đàn môn học."
                    } else {
                        "Ca thi được đồng bộ từ Portal HCMUS."
                    };
                    card = card.push(label(from_note, 14, p.muted)).push(
                        row![
                            current.as_ref().map(|_| self.edit_button(
                                p,
                                "Sửa",
                                format!("x:{key}")
                            )),
                            p.btn(
                                label(format!("Ẩn {}", slot.kind().to_lowercase()), 14, p.muted),
                                choose("!".into()),
                                p.paper.scale_alpha(p.ink.a),
                            ),
                            gap(),
                            p.text_action(label("Đóng", 14, p.blue), toggle.clone()),
                        ]
                        .align_y(Center),
                    );
                } else {
                    // The class picked now is already shown above; the one matched first is marked.
                    let auto = slot.selected(None);
                    for r in slot
                        .rows
                        .iter()
                        .filter(|r| r.at >= self.now && current.as_ref() != Some(*r))
                    {
                        let first = auto.as_ref() == Some(r);
                        let time = r.at.format("%H:%M, %d/%m/%Y").to_string();
                        let details = [r.class.as_str(), &r.place, &r.teacher]
                            .into_iter()
                            .filter(|s| !s.is_empty())
                            .collect::<Vec<_>>()
                            .join(", ");
                        let head = row![
                            label(time, 14, p.ink).font(BOLD),
                            first.then(|| {
                                container(label("Tự khớp ban đầu", 12, p.paper).font(BOLD))
                                    .padding([2, 8])
                                    .style(move |_| panel(p.blue, 6))
                            }),
                        ]
                        .align_y(Center)
                        .spacing(8);
                        let info: El<'_> = if narrow_cards {
                            column![head, label(details, 13, p.muted)]
                                .spacing(4)
                                .width(Fill)
                                .into()
                        } else {
                            row![
                                head,
                                label(details, 14, if first { p.ink } else { p.muted })
                                    .width(Fill)
                                    .align_x(iced::Right)
                            ]
                            .align_y(Center)
                            .spacing(12)
                            .into()
                        };
                        let bg = if first {
                            mix(p.next, p.blue, 0.08)
                        } else {
                            p.next
                        };
                        let btn = control(info)
                            .on_press(choose(slot.choice(r)))
                            .padding([8, 12])
                            .width(Fill)
                            .style(move |_, s| {
                                let hovered =
                                    matches!(s, button::Status::Hovered | button::Status::Pressed);
                                button::Style {
                                    background: Some(if hovered { p.hover } else { bg }.into()),
                                    text_color: p.ink,
                                    border: if first {
                                        border::rounded(8).width(1.5).color(p.blue)
                                    } else {
                                        border::rounded(8)
                                    },
                                    ..Default::default()
                                }
                            });
                        card = card.push(btn);
                    }
                    let editor_actions = row![
                        current
                            .as_ref()
                            .map(|_| self.edit_button(p, "Sửa", format!("x:{key}"))),
                        (!separate).then(|| p.btn(
                            label("Thi riêng", 14, p.blue),
                            choose("@".into()),
                            p.next
                        )),
                        p.btn(
                            label(
                                if slot.mid {
                                    "Không thi giữa kỳ"
                                } else {
                                    "Không thi cuối kỳ"
                                },
                                14,
                                p.muted
                            ),
                            choose("!".into()),
                            CLEAR
                        ),
                        state.choices.contains_key(key).then(|| p.btn(
                            row![
                                icon("refresh", 14, p.blue),
                                label(
                                    if auto.is_some() {
                                        "Về ca tự khớp"
                                    } else {
                                        "Bỏ lựa chọn"
                                    },
                                    14,
                                    p.blue
                                )
                            ]
                            .spacing(6)
                            .align_y(Center),
                            Msg::Exam(Action::Reset(key.clone())),
                            CLEAR
                        ))
                    ]
                    .spacing(8)
                    .align_y(Center)
                    .wrap()
                    .vertical_spacing(6);
                    card = card.push(editor_actions);
                    if separate {
                        let (pick, grid) =
                            self.date_picker(p, DateField::Exam, &state.input, TIME_DATE, |day| {
                                Msg::Exam(Action::Input(date_input::with_day(
                                    &state.input,
                                    TIME_DATE,
                                    day,
                                )))
                            });
                        card = card
                            .push(
                                row![
                                    date_input(
                                        text_input("hh:mm dd/mm/yyyy", &state.input)
                                            .id("exam-date")
                                            .size(14)
                                            .padding([9, 12])
                                            .style(p.nested_input_style(state.invalid.is_some()))
                                            .on_submit(Msg::Exam(Action::Save)),
                                        &state.input,
                                        TIME_DATE,
                                        |s| Msg::Exam(Action::Input(s)),
                                    ),
                                    pick,
                                    submission_ui::primary(p, "Lưu", Msg::Exam(Action::Save))
                                ]
                                .spacing(8)
                                .align_y(Center),
                            )
                            .extend(grid);
                        if let Some(err) = state.invalid {
                            card = card.push(label(err, 14, p.danger));
                        }
                    }
                }
                let lift = if matches!(&self.change, Some(Change::Exam(changed)) if changed == key)
                {
                    self.arriving.interpolate(8_f32, 0., self.frame).round()
                } else {
                    0.
                };
                list = list.push(space().height(8)).push(
                    container(card)
                        .padding(iced::Padding::new(12.).top(12. + lift).bottom(12. - lift))
                        .width(Fill)
                        .style(move |_| p.surface(12)),
                );
                list = list.push(space().height(14));
            }
        }
        if !hidden.is_empty() {
            let open = self.hidden_exams.interpolate(0., 1., self.frame);
            let ink = colors.fade(self.row_alpha(t, visible_count));
            let toggle = ink
                .text_action(
                    row![
                        crate::icons::rotated_icon("right", 16, ink.muted, (open * 90.).round()),
                        label(format!("Đã ẩn ({})", hidden.len()), 16, ink.ink).font(BOLD),
                        line(ink.line)
                    ]
                    .align_y(Center)
                    .spacing(8),
                    Msg::Exam(Action::ToggleHidden),
                )
                .padding([6, 0])
                .width(Fill);
            list = list.push(space().height(20)).push(toggle);
            if open > 0. {
                for (i, (slot, _)) in hidden.into_iter().enumerate() {
                    let p = colors.fade(open * row_alpha(visible_count + i + 1, &slot.key));
                    let restore = Msg::Exam(Action::Restore(slot.key.clone()));
                    let entry = row![
                        label(&slot.name, 14, p.ink).width(Fill),
                        label(slot.kind(), 14, p.muted),
                        p.btn(label("Hiện lại", 14, p.blue), restore.clone(), CLEAR)
                            .on_press_maybe((open == 1.).then_some(restore))
                    ]
                    .align_y(Center)
                    .spacing(12);
                    let mut body = container(entry).padding([6, 0]).width(Fill);
                    if open < 1. {
                        body = body.height(40. * open).clip(true);
                    }
                    list = list.push(body);
                }
            }
        }
        list.push(space().height(24))
            .push(
                row![source, plan_col]
                    .spacing(20)
                    .align_y(iced::Alignment::Start)
                    .wrap()
                    .vertical_spacing(8),
            )
            .into()
    }
}
pub(super) fn countdown(at: NaiveDate, today: NaiveDate) -> String {
    match (at - today).num_days() {
        0 => "Hôm nay".into(),
        days => format!("Còn {days} ngày"),
    }
}
fn profile(studies: &Studies, sites: &[Site]) -> String {
    format!(
        "v2-{}-{}-{}",
        studies.faculty.map_or("", |f| f.key),
        studies.program.map_or("", |p| p.key),
        sites.iter().map(|s| s.key).collect::<Vec<_>>().join("-")
    )
}
type ExamTimes = BTreeMap<String, (i64, String, i64)>;

#[derive(Default, PartialEq, serde::Serialize, serde::Deserialize)]
struct ExamHistory {
    exams: ExamTimes,
    // Keep hidden and unresolved choices too, so restoring or resetting is silent.
    choices: Choices,
    // Exams the student has been asked to choose a class for.
    #[serde(default)]
    asked: BTreeSet<String>,
}

fn read_history(bytes: &[u8]) -> Option<(String, ExamHistory)> {
    serde_json::from_slice(bytes).ok().or_else(|| {
        // Before choices were tracked the second field was just the exam map.
        let (profile, exams): (String, ExamTimes) = serde_json::from_slice(bytes).ok()?;
        Some((
            profile,
            ExamHistory {
                exams,
                choices: Choices::new(),
                asked: BTreeSet::new(),
            },
        ))
    })
}
fn exam_events(
    state: &State,
    previous: Option<&ExamHistory>,
    p: &crate::alerts::Preferences,
    now: NaiveDateTime,
    quiet: bool,
    pending: &mut reminders::Pending,
) -> ExamHistory {
    use crate::alerts::{Flag::*, NONE, window};
    let mut history = ExamHistory {
        exams: ExamTimes::new(),
        // Missing slots have not yet been evaluated against the user's edit.
        choices: state
            .slots
            .iter()
            .filter_map(|slot| state.choices.get_key_value(&slot.key))
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect(),
        asked: previous.map(|h| h.asked.clone()).unwrap_or_default(),
    };
    for (slot, exam) in state.filtered(now, "", false) {
        if let Some((Some(school), true)) =
            slot.edited(state.choices.get(&slot.key).map(String::as_str))
            && p.has(ChangedExam)
            && history
                .asked
                .insert(format!("moved|{}|{}|{}", slot.key, school.at, school.place))
        {
            pending.queue(
                (
                    Local::now().timestamp(),
                    "Lịch thi thay đổi".into(),
                    format!(
                        "{} · Trường đổi thành {}{}",
                        slot.name,
                        school.at.format("%H:%M, %d/%m/%Y"),
                        if school.place.is_empty() {
                            String::new()
                        } else {
                            format!(", {}", school.place)
                        }
                    ),
                    format!("{}#{}", slot.page().unwrap_or(SOURCE), slot.key),
                    "Bạn đã tự sửa ca thi này nên Lumus vẫn giữ giờ của bạn. Mở Lịch thi để giữ hoặc dùng giờ của trường.".into(),
                ),
                quiet,
            );
        }
        let prior = previous.and_then(|h| h.exams.get(&slot.key));
        let edited =
            previous.and_then(|h| h.choices.get(&slot.key)) != state.choices.get(&slot.key);
        let Some(exam) = exam else {
            if edited {
                continue;
            }
            // A missing or unreadable workbook is not proof of cancellation.
            // Report a previously selected sitting only when the source still lists
            // this course but the old time is no longer available.
            if let Some((old, _, _)) = prior
                && *old > now.and_utc().timestamp()
                && let Some(link) = slot.page()
                && p.has(ChangedExam)
                && !slot.rows.iter().any(|r| r.at.and_utc().timestamp() == *old)
                && let Some(at) = chrono::DateTime::from_timestamp(*old, 0)
            {
                let when = at.format("%H:%M, %d/%m/%Y");
                pending.queue(
                    (
                        Local::now().timestamp(),
                        "Lịch thi thay đổi".into(),
                        format!("{} · Ca {when} không còn trong lịch", slot.name),
                        format!("{link}#{}", slot.key),
                        "Mở thông báo gốc để kiểm tra ca thi mới hoặc lịch riêng của giảng viên."
                            .into(),
                    ),
                    quiet,
                );
            }
            // Several sittings and no class picked: ask once, or no reminder would ever come.
            let longest = p.exam_hours.iter().filter(|h| (1..=168).contains(*h)).max();
            if prior.is_none()
                && !state.choices.contains_key(&slot.key)
                && !history.asked.contains(&slot.key)
                && p.allows(Exams, DueExam)
                && let Some(&hours) = longest
                && let Some(first) = slot.rows.iter().map(|r| r.at).filter(|&at| at > now).min()
                && (first - now).num_seconds() <= hours * 3600
                && !p.holds(quiet, now, first, 7200)
            {
                pending.queue(
                    (
                        Local::now().timestamp(),
                        "Chọn lớp thi".into(),
                        format!("{} · {}\nChọn lớp của bạn để được nhắc thi", slot.name, slot.kind()),
                        format!("{}#{}", slot.page().unwrap_or(SOURCE), slot.key),
                        "Môn này có ca thi mà Lumus chưa biết lớp của bạn. Mở Lịch thi để chọn lớp."
                            .into(),
                    ),
                    quiet && !(p.has(Urgent) && (first - now).num_seconds() <= 7200),
                );
                history.asked.insert(slot.key.clone());
            }
            continue;
        };
        let left = (exam.at - now).num_seconds();
        if left <= 0 {
            continue;
        }
        let date = exam.at.and_utc().timestamp();
        let changed = prior.is_some_and(|(d, place, _)| *d != date || *place != exam.place);
        let mut sent = prior.filter(|(d, _, _)| *d == date).map_or(NONE, |v| v.2);
        let mark = window(left, &p.exam_hours);
        // An edit establishes a new baseline, including the current reminder
        // window. Later reminder windows and changes by the school still apply.
        if edited && (changed || prior.is_none()) {
            // Someone who was asked to choose is still owed the reminder for this window.
            if prior.is_some() || !history.asked.contains(&slot.key) {
                sent = sent.min(mark);
            }
            history
                .exams
                .insert(slot.key.clone(), (date, exam.place, sent));
            continue;
        }
        // Exams the app read from a course forum were already shown as a schedule change.
        let forum = slot.page == FORUM;
        let held = p.holds(quiet, now, exam.at, 7200);
        let kind = if changed && !forum && p.has(ChangedExam) {
            Some("Lịch thi thay đổi")
        } else if previous.is_some() && prior.is_none() && !forum && p.has(NewExam) {
            Some("Lịch thi mới")
        } else if mark < sent && p.has(DueExam) && !held {
            Some("Sắp đến giờ thi")
        } else {
            None
        };
        if let Some(kind) = kind {
            let place = if exam.place.is_empty() {
                "Chưa có phòng"
            } else {
                &exam.place
            };
            let when = exam.at.format("%H:%M, %d/%m/%Y");
            let mut content = format!("{}, {}\n{when}\n{place}", slot.kind(), exam.class);
            if changed
                && let Some((old, room, _)) = prior
                && let Some(old) = chrono::DateTime::from_timestamp(*old, 0)
            {
                content.push_str(&format!(
                    "\n\nTrước đây: {}, {room}",
                    old.format("%H:%M, %d/%m/%Y")
                ));
            }
            pending.queue(
                (
                    Local::now().timestamp(),
                    kind.into(),
                    format!("{} · {}\n{when} · {place}", slot.name, slot.kind()),
                    format!("{}#{}", slot.page().unwrap_or(SOURCE), slot.key),
                    content.into(),
                ),
                quiet && !(p.has(Urgent) && left <= 7200),
            );
            // A silent new or changed entry does not use up the due reminder.
            if !held {
                sent = sent.min(mark);
            }
        }
        history
            .exams
            .insert(slot.key.clone(), (date, exam.place, sent));
    }
    history
}
pub(crate) fn alerts(
    studies: &Studies,
    sites: &[Site],
    p: &crate::alerts::Preferences,
    quiet: bool,
    pending: &mut reminders::Pending,
) -> Result<()> {
    use crate::alerts::Flag::*;
    let path = platform::data_dir().join("exam-alerts.json");
    let portal = portal::active_load(studies);
    if !p.has(Enabled)
        || !p.has(Exams)
        || (sites.is_empty() && portal.classes.is_empty() && portal.exams.is_empty())
    {
        if path.exists() {
            pending.store(path, &())?;
        }
        return Ok(());
    }
    let key = profile(studies, sites);
    let prior = fs::read(&path).ok().and_then(|b| read_history(&b));
    let prev = prior.filter(|(profile, _)| *profile == key).map(|v| v.1);
    // A read failure must not be mistaken for the user clearing a choice.
    let (choices, mut slots, stamp) =
        checked_cache(Some(key.clone())).or_else(|_| checked_cache(None))?;
    let none = stamp == 0 && portal.exams.is_empty();
    let now = Local::now();
    let retry = platform::data_dir().join("exam-check.json");
    let checked: Option<(String, i64)> = fs::read(&retry)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok());
    if !(0..TTL).contains(&(now.timestamp() - stamp))
        && !checked.is_some_and(|(k, t)| k == key && (0..1800).contains(&(now.timestamp() - t)))
    {
        pending.store(retry, &(&key, now.timestamp()))?;
        if let Ok((fresh, false)) = load(
            sites.to_vec(),
            studies.faculty.map_or("", |f| f.key),
            studies.program.map_or("", |p| p.key),
        ) {
            slots = fresh;
            save_cache(key.clone(), now.timestamp(), &slots);
        } else if none {
            return Ok(());
        }
    } else if none {
        return Ok(());
    }
    let mut state = State {
        slots,
        choices,
        forum: super::adjust::forum_exams(&super::adjust::load(), &portal.classes),
        portal: portal.exams,
        ..State::default()
    };
    state.merge_portal();
    let history = exam_events(&state, prev.as_ref(), p, now.naive_local(), quiet, pending);
    if prev.as_ref() != Some(&history) {
        pending.store(path, &(key, history))?;
    }
    Ok(())
}

// One exam as the student has it.
pub(super) struct Listed {
    pub key: String,
    pub name: String,
    pub kind: String,
    pub at: NaiveDateTime,
    pub place: String,
    // The school's time and room when the student set their own, and whether those changed since.
    pub school: Option<(NaiveDateTime, String)>,
    pub moved: bool,
}
pub(super) fn saved(
    studies: &Studies,
    sites: &[Site],
    portal: &portal::Data,
    changes: &[super::adjust::Adjust],
) -> Result<State> {
    let (choices, slots, _) = checked_cache(Some(profile(studies, sites)))?;
    let mut state = State {
        slots,
        choices,
        forum: super::adjust::forum_exams(changes, &portal.classes),
        portal: portal.exams.clone(),
        ..State::default()
    };
    state.merge_portal();
    Ok(state)
}

// The exams the student sits, as the Exam list shows them, from the saved files only:
// key, time, subject, then kind and class, then the room.
type Scheduled = (String, NaiveDateTime, String, String, String);
pub(super) fn scheduled(
    studies: &Studies,
    sites: &[Site],
    now: NaiveDateTime,
    portal: &portal::Data,
    changes: &[super::adjust::Adjust],
) -> Result<Vec<Scheduled>> {
    Ok(saved(studies, sites, portal, changes)?
        .filtered(now, "", false)
        .into_iter()
        .filter_map(|(slot, exam)| {
            let r = exam?;
            let detail = format!("{}, {}", slot.kind(), r.class);
            Some((slot.key.clone(), r.at, slot.name.clone(), detail, r.place))
        })
        .collect())
}

#[cfg(all(test, not(lumus_mobile)))]
mod tests {
    use super::*;
    #[test]
    fn exam_reminders_deduplicate_respect_hidden_and_bypass_quiet_only_when_urgent() {
        let mut state = State::preview();
        // The preview's second exam has no class matched and would ask for one.
        state.slots.truncate(1);
        let prefs = crate::alerts::Preferences::default();
        let date = state.slots[0].rows[0].at;
        let mut pending = reminders::Pending::default();
        let mut step = |state: &State, hours, prev: Option<&ExamHistory>| {
            let history = exam_events(
                state,
                prev,
                &prefs,
                date - chrono::Duration::hours(hours),
                true,
                &mut pending,
            );
            (history, pending.counts())
        };
        let (old, counts) = step(&state, 48, None);
        assert_eq!(counts, (0, 0));
        // The exam is after quiet hours, so the reminder waits for them to end.
        let (old, counts) = step(&state, 24, Some(&old));
        assert_eq!(counts, (0, 0));
        assert_eq!(old.exams[&state.slots[0].key].2, crate::alerts::NONE);
        state.slots[0].rows[0].place = "A201".into();
        let (old, counts) = step(&state, 12, Some(&old));
        assert_eq!(counts, (0, 1));
        assert_eq!(old.exams[&state.slots[0].key].2, crate::alerts::NONE);
        let (old, counts) = step(&state, 2, Some(&old));
        assert_eq!(counts, (1, 1));
        state.choices.insert(state.slots[0].key.clone(), "!".into());
        assert!(step(&state, 1, Some(&old)).0.exams.is_empty());
    }
    #[test]
    fn an_exam_reminder_held_by_quiet_hours_pops_up_after_them() {
        let mut state = State::preview();
        state.slots.truncate(1);
        let prefs = crate::alerts::Preferences::default();
        let at = state.slots[0].rows[0].at;
        let mut pending = reminders::Pending::default();
        let night = at - chrono::Duration::hours(24);
        let held = exam_events(&state, None, &prefs, night, true, &mut pending);
        assert_eq!(pending.counts(), (0, 0));
        let morning = night + chrono::Duration::hours(8);
        exam_events(&state, Some(&held), &prefs, morning, false, &mut pending);
        assert_eq!(pending.counts(), (1, 0));
    }
    #[test]
    fn an_unmatched_exam_asks_for_the_class_once() {
        let mut state = State::preview();
        state.slots.truncate(1);
        let slot = &mut state.slots[0];
        slot.guesses.clear();
        let key = slot.key.clone();
        let first = slot.rows[0].at;
        slot.rows.push(Exam {
            at: first + chrono::Duration::hours(3),
            class: "24_6".into(),
            ..slot.rows[0].clone()
        });
        let prefs = crate::alerts::Preferences::default();
        let mut previous = read_history(br#"["profile",{"exams":{},"choices":{}}]"#)
            .unwrap()
            .1;
        let mut step = |state: &State, hours| {
            let mut pending = reminders::Pending::default();
            let now = first - chrono::Duration::hours(hours);
            let history = exam_events(state, Some(&previous), &prefs, now, false, &mut pending);
            let saved = serde_json::to_vec(&("profile", history)).unwrap();
            previous = read_history(&saved).unwrap().1;
            (pending.counts(), pending)
        };
        assert_eq!(step(&state, 30).0, (0, 0));
        assert_eq!(step(&state, 23).0, (1, 0));
        assert_eq!(step(&state, 22).0, (0, 0));
        // Choosing inside the window still gets this window's reminder.
        state.choices.insert(key.clone(), "24TN".into());
        assert_eq!(step(&state, 21).0, (0, 0));
        assert_eq!(step(&state, 20).0, (1, 0));
        assert_eq!(step(&state, 19).0, (0, 0));
    }
    #[test]
    fn manual_exam_changes_are_silent_but_source_changes_and_later_reminders_are_not() {
        let mut state = State::preview();
        state.slots.truncate(1);
        let key = state.slots[0].key.clone();
        let date = state.slots[0].rows[0].at;
        state.slots[0].guesses.clear();
        let prefs = crate::alerts::Preferences::default();
        let mut previous = read_history(br#"["profile",{}]"#).unwrap().1;
        let mut check = |state: &State, hours, count| {
            let mut pending = reminders::Pending::default();
            let history = exam_events(
                state,
                Some(&previous),
                &prefs,
                date - chrono::Duration::hours(hours),
                false,
                &mut pending,
            );
            assert_eq!(pending.counts(), (count, 0));
            let saved = serde_json::to_vec(&("profile", history)).unwrap();
            previous = read_history(&saved).unwrap().1;
        };
        state.choices.insert(key.clone(), "24TN".into());
        check(&state, 48, 0);
        state.slots[0].rows[0].place = "A201".into();
        check(&state, 46, 1);
        state
            .choices
            .insert(key.clone(), "@16/12/2026 11:00".into());
        check(&state, 40, 0);
        state
            .choices
            .insert(key.clone(), "@16/12/2026 12:00".into());
        check(&state, 39, 0);
        let slots = std::mem::take(&mut state.slots);
        check(&state, 38, 0);
        state.slots = slots;
        check(&state, 38, 0);
        state.choices.insert(key.clone(), "!".into());
        check(&state, 37, 0);
        state.choices.insert(key.clone(), "24TN".into());
        check(&state, 20, 0);
        check(&state, 19, 0);
        check(&state, 2, 1);
        state.choices.remove(&key);
        check(&state, 1, 0);
        state.slots[0].guesses.push("24TN".into());
        check(&state, 1, 1);
    }

    #[test]
    fn counts_calendar_days() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
        assert_eq!(countdown(today, today), "Hôm nay");
        assert_eq!(countdown(today + chrono::Days::new(1), today), "Còn 1 ngày");
        assert_eq!(
            countdown(today + chrono::Days::new(29), today),
            "Còn 29 ngày"
        );
    }
    #[test]
    fn a_partly_read_latest_term_is_not_a_complete_schedule() {
        let page = |id: u32, hk: u8| {
            format!(r#"<a href="{SOURCE}/{id}-x">Lịch thi cuối kỳ sớm HK{hk}/26-27 chính quy</a>"#)
        };
        let index = |html: String| Ok((Url::parse(SOURCE).unwrap(), html));
        let article = |term, rows: usize| Article {
            term,
            mid: false,
            link: SOURCE.into(),
            body: String::new(),
            rows: vec![("CSC10004".into(), State::preview().slots[0].rows[0].clone()); rows],
        };
        let both = || index(page(1, 1) + &page(2, 2));
        let run = |latest: Result<usize>| {
            assemble("cntt", "chuan", both(), (vec![], false), |_, _, _, term| {
                let rows = if term.1 == 2 { latest? } else { 1 };
                Ok(vec![article(term, rows)])
            })
            .map(|public| public.4)
        };
        assert_eq!(run(Ok(1)), Ok(false));
        // The last term's exams alone must not replace the saved ones.
        assert_eq!(run(Err(NETWORK)), Ok(true));
        assert_eq!(run(Ok(0)), Ok(true));
        let nothing = |html, ctda_failed| {
            assemble(
                "cntt",
                "chuan",
                index(html),
                (vec![], ctda_failed),
                |_, _, _, _| Ok(vec![]),
            )
            .map(|public| public.4)
        };
        // A changed page is a read error; a page with other programmes only is not.
        assert_eq!(
            nothing("<a href=\"/x\">Trang mới</a>".into(), false),
            Err(UNREADABLE)
        );
        let other = page(3, 1).replace("chính quy", "CT đề án khoa Hóa");
        assert_eq!(nothing(other.clone(), false), Err(NONE));
        assert_eq!(nothing(other, true), Err(UNREADABLE));
    }

    #[test]
    fn announcements() {
        let regular = normalize("Lịch thi cuối kỳ sớm HK1/26-27 chính quy tại LT và NVC");
        let all = normalize("Lịch thi giữa kỳ HK1/26-27 CT đề án các Khoa");
        let it = normalize("Lịch thi cuối kỳ HK1/26-27 CT đề án khoa CNTT");
        let chemistry = normalize("Lịch thi cuối kỳ HK1/26-27 CT đề án khoa Hóa (Cập nhật 02/12)");
        assert_eq!(title(&regular), Some((2627, 1)));
        assert!(title(&all) > title("lich thi giua ky hk3/25-26"));
        assert!(title("lich thi giua ky hk2/26-27") > title(&all));
        for distance in ["ĐTTX", "từ xa"] {
            assert_eq!(title(&normalize(&format!("{regular} {distance}"))), None)
        }
        for p in ["chuan", "tainang", ""] {
            assert!(applies(&regular, "cntt", p));
            assert!(!applies(&all, "cntt", p));
            assert!(!applies(&it, "cntt", p));
        }
        for p in ["tcta", "tientien"] {
            assert!(!applies(&regular, "cntt", p));
            assert!(applies(&all, "toan", p));
            assert!(applies(&it, "cntt", p));
            assert!(!applies(&it, "hoa", p));
            assert!(applies(&chemistry, "hoa", p));
            assert!(applies("de an khoa sinh", "sinh", p));
        }
    }
    #[test]
    fn sites_and_classes() {
        for (name, term, guess) in [
            ("CQ2627HK1_CSC14003_CNTN2024", (2627, 1), "24TN"),
            ("CQ2526HK1_MTH00050_TTNT2024", (2526, 1), "24TNT"),
            ("CQ2425HK2_CSC10004_CQ2024/5", (2425, 2), "24_5"),
            ("BAA00104_25263_24_HE2", (2526, 3), "24_HE2"),
            ("BAA00003_25262_24_6", (2526, 2), "24_6"),
            ("BAA00102_NH2526_HK1_24TTH2", (2526, 1), "24TTH2"),
            ("MTH00044_2526_1_24TNT1", (2526, 1), "24TNT1"),
            ("PHY00002_2425_HK2_24SHH1", (2425, 2), "24SHH1"),
            ("PHY00001_2425_HK2_24CTT5", (2425, 2), "24CTT5"),
            ("MTH00036 _NH2425_HK1_24TNT5", (2425, 1), "24TNT5"),
            ("MTH00036_NH2425_HK1_24VLH1_TN", (2425, 1), "24VLH1_TN"),
        ] {
            let (t, code, class) = course(name).unwrap();
            assert_eq!(t, term);
            assert!(name.contains(code));
            assert_eq!(class, guess);
        }
        let local_ts = |y, m, d| {
            chrono::NaiveDate::from_ymd_opt(y, m, d)
                .unwrap()
                .and_hms_opt(12, 0, 0)
                .unwrap()
                .and_local_timezone(Local)
                .earliest()
                .unwrap()
                .timestamp()
        };
        let now_dt = chrono::NaiveDate::from_ymd_opt(2026, 12, 19)
            .unwrap()
            .and_hms_opt(12, 0, 0)
            .unwrap()
            .and_local_timezone(Local)
            .earliest()
            .unwrap();
        let now = now_dt.timestamp();
        let course_json = |short: &str, start: i64| serde_json::json!({"shortname": short, "fullname": short, "startdate": start, "enddate": 0});
        assert!(
            enrollment_course(
                false,
                &course_json("PHY00001_2425_HK2_24CTT5", now),
                now,
                (2627, 1)
            )
            .is_none()
        );
        assert!(enrollment_course(false, &course_json("unknown", now), now, (2627, 1)).is_none());
        assert!(
            enrollment_course(
                false,
                &course_json("CHE00001_Hóa đại cương 1_24HE1", local_ts(2026, 7, 7)),
                now,
                (2627, 1),
            )
            .is_none()
        );
        assert!(
            enrollment_course(
                false,
                &course_json("CHE00001_Hóa đại cương 1_24HE1", local_ts(2024, 9, 10)),
                now,
                (2627, 1),
            )
            .is_none()
        );
        assert_eq!(
            enrollment_course(
                false,
                &course_json("CHE00001_Hóa đại cương 1_24HE1", local_ts(2026, 9, 10)),
                now,
                (2627, 1),
            ),
            Some(("CHE00001".into(), String::new(), MatchKind::Guessed))
        );
        assert!(
            enrollment_course(
                false,
                &course_json("2425_CS412_APCS23", local_ts(2026, 9, 10)),
                now,
                (2627, 1),
            )
            .is_none()
        );
        assert!(
            enrollment_course(
                false,
                &serde_json::json!({
                    "shortname": "CHE00001_Hóa đại cương 1_24HE1",
                    "fullname": "Hóa đại cương 1",
                    "startdate": local_ts(2026, 9, 10),
                    "enddate": now - 20 * 86_400,
                }),
                now,
                (2627, 1),
            )
            .is_none()
        );
        assert!(
            enrollment_course(
                false,
                &serde_json::json!({
                    "shortname": "CHE00001_Hóa đại cương 1_24HE1",
                    "fullname": "Hóa đại cương 1",
                    "startdate": local_ts(2026, 9, 10),
                    "completed": true,
                }),
                now,
                (2627, 1),
            )
            .is_none()
        );
        assert!(
            enrollment_course(
                false,
                &serde_json::json!({
                    "shortname": "CHE00001_Hóa đại cương 1_24HE1",
                    "fullname": "Hóa đại cương 1",
                    "startdate": local_ts(2026, 9, 10),
                    "hidden": true,
                }),
                now,
                (2627, 1),
            )
            .is_none()
        );

        let mut schedule = Schedule::new();
        schedule.insert(
            ((2526, 3), "CHE00001".into(), false),
            vec![Exam {
                at: now_dt.naive_local() + chrono::Duration::days(5),
                class: "24HE1".into(),
                teacher: String::new(),
                place: String::new(),
            }],
        );
        let che_current = course_json("CHE00001_Hóa đại cương 1_24HE1", local_ts(2026, 9, 10));
        let explicit_csc = course_json("CQ2627HK1_CSC10006_24TN", local_ts(2026, 9, 10));
        let unlabeled_prev = course_json("CHE00001_Hóa đại cương 1_24HE1", local_ts(2026, 7, 10));
        let empty_ended = super::subjects::Ended::default();
        let empty_portal = portal::Data::default();
        let kept_no_portal = collect_enrolled(
            &[
                che_current.clone(),
                explicit_csc.clone(),
                unlabeled_prev.clone(),
            ],
            now_dt,
            (2627, 1),
            (Some((2526, 3)), false),
            &schedule,
            &empty_ended,
            &empty_portal,
        );
        assert!(kept_no_portal.contains_key(&((2627, 1), "CHE00001".into())));
        assert!(kept_no_portal.contains_key(&((2627, 1), "CSC10006".into())));
        assert!(!kept_no_portal.contains_key(&((2526, 3), "CHE00001".into())));

        let portal_with_other = portal::Data {
            terms: vec!["26-27/1".into()],
            classes: vec![portal::Class {
                term: "26-27/1".into(),
                code: "CSC10009".into(),
                name: "Hệ thống máy tính".into(),
                group: "24TN".into(),
                kind: String::new(),
                room: "cs2:F206".into(),
                day: 0,
                start: chrono::NaiveTime::from_hms_opt(7, 30, 0).unwrap(),
                end: chrono::NaiveTime::from_hms_opt(11, 0, 0).unwrap(),
                from: now_dt.date_naive(),
                until: now_dt.date_naive(),
            }],
            ..portal::Data::default()
        };
        let filtered_by_portal = collect_enrolled(
            &[che_current.clone(), explicit_csc.clone()],
            now_dt,
            (2627, 1),
            (Some((2526, 3)), false),
            &schedule,
            &empty_ended,
            &portal_with_other,
        );
        assert!(!filtered_by_portal.contains_key(&((2627, 1), "CHE00001".into())));
        assert!(filtered_by_portal.contains_key(&((2627, 1), "CSC10006".into())));

        let mut portal_with_che = portal_with_other;
        portal_with_che.classes[0].code = "CHE00001".into();
        let kept_by_portal = collect_enrolled(
            &[che_current.clone(), explicit_csc.clone()],
            now_dt,
            (2627, 1),
            (Some((2526, 3)), false),
            &schedule,
            &empty_ended,
            &portal_with_che,
        );
        assert!(kept_by_portal.contains_key(&((2627, 1), "CHE00001".into())));
        // A course set up before the term starts is still this term's when the Portal lists it.
        let early_with_portal = collect_enrolled(
            std::slice::from_ref(&unlabeled_prev),
            now_dt,
            (2627, 1),
            (Some((2526, 3)), false),
            &schedule,
            &empty_ended,
            &portal_with_che,
        );
        assert!(early_with_portal.contains_key(&((2627, 1), "CHE00001".into())));

        let ended_che: super::subjects::Ended = serde_json::from_value(serde_json::json!([[
            "26-27/1",
            "CHE00001",
            now_dt.date_naive().to_string()
        ]]))
        .unwrap();
        let with_ended = |schedule: &Schedule| {
            collect_enrolled(
                &[che_current.clone(), explicit_csc.clone()],
                now_dt,
                (2627, 1),
                (Some((2526, 3)), false),
                schedule,
                &ended_che,
                &portal_with_che,
            )
        };
        // Ending a course keeps an exam that is still to come, and drops the course after it.
        let coming = Exam {
            at: now_dt.naive_local() + chrono::Duration::days(5),
            class: "24HE1".into(),
            teacher: String::new(),
            place: String::new(),
        };
        schedule.insert(((2627, 1), "CHE00001".into(), false), vec![coming]);
        assert!(with_ended(&schedule).contains_key(&((2627, 1), "CHE00001".into())));
        for rows in schedule.values_mut() {
            for r in rows {
                r.at = now_dt.naive_local() - chrono::Duration::days(1);
            }
        }
        let filtered_by_ended = with_ended(&schedule);
        assert!(!filtered_by_ended.contains_key(&((2627, 1), "CHE00001".into())));
        assert!(filtered_by_ended.contains_key(&((2627, 1), "CSC10006".into())));
    }
    #[test]
    fn spreadsheet() {
        use calamine::{ExcelDateTime, ExcelDateTimeType};
        let mut cells = Range::new((0, 0), (4, 5));
        for (i, values) in [
            [
                "Giờ thi",
                "ĐĐ",
                "Mã lớp",
                "Ngày thi",
                "Mã MH",
                "Họ tên CBGD",
            ],
            ["09g55", "LT", "24_6", "16/12/2026", "CSC10004", "An"],
            ["08g00", "NVC", "24TN", "", "CSC10004", "Bình"],
            ["25g00", "", "24TN", "13/12/2026", "CSC10004", ""],
        ]
        .iter()
        .enumerate()
        {
            for (j, s) in values.iter().enumerate() {
                cells.set_value((i as u32 + 1, j as u32), Data::String(s.to_string()))
            }
        }
        cells.set_value(
            (3, 3),
            Data::DateTime(ExcelDateTime::new(
                45658.,
                ExcelDateTimeType::DateTime,
                false,
            )),
        );
        let rows = extract(&cells, false);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].1.at, manual("16/12/2026 09:55").unwrap());
        assert_eq!(rows[0].1.place, "LT");
        assert_eq!(rows[1].1.at, manual("01/01/2025 08:00").unwrap());
        assert!(parse(b"broken", false).is_err());
    }
    #[test]
    fn preview_choices() {
        let (mut app, _) = App::new(true);
        app.width = 640.;
        let _ = app.update(Msg::Section(EXAMS));
        let _ = app.screen();
        let mut state = State::preview();
        state.slots[0].guesses = vec!["24tn".into()];
        assert_eq!(
            state.filtered(app.now, "", false)[0]
                .1
                .as_ref()
                .unwrap()
                .class,
            "24TN"
        );
        assert!(state.filtered(app.now, "", false)[1].1.is_none());
        let key = state.slots[1].key.clone();
        let _ = app.exam_action(Action::Choose(key.clone(), "24_6".into()));
        assert_eq!(app.upcoming().len(), 2);
        let _ = app.exam_action(Action::Reset(key.clone()));
        assert_eq!(app.upcoming().len(), 1);
        let _ = app.exam_action(Action::Choose(key.clone(), "24_6".into()));
        let _ = app.exam_action(Action::Choose(key, "@".into()));
        for bad in ["09:00 31/02/2027", "25:00 17/12/2026", "9:05 1/1/2027"] {
            let _ = app.exam_action(Action::Input(bad.into()));
            let _ = app.exam_action(Action::Save);
            assert!(app.exams.invalid.is_some());
        }
        let _ = app.exam_action(Action::Input("07:30 14/12/2026".into()));
        let _ = app.exam_action(Action::Save);
        assert_eq!(app.upcoming()[0], manual("14/12/2026 07:30").unwrap());
        app.now = manual("15/12/2026 07:30").unwrap();
        assert_eq!(app.upcoming().len(), 1);
    }
    #[test]
    fn the_year_plan_is_the_newest_post_for_the_programme() {
        let page = r#"<a href="/tag/ke-hoach-giang-day/">Kế hoạch giảng dạy</a>
            <a href="https://hcmus.edu.vn/kh-2026-dai-tra/">Kế hoạch giảng dạy, học tập năm học 2026-2027 – Chương trình đại trà</a>
            <a href="https://hcmus.edu.vn/kh-2026-de-an/">Kế hoạch giảng dạy, học tập năm học 2026-2027 – Chương trình đề án</a>
            <a href="https://hcmus.edu.vn/kh-2025/">Kế hoạch học tập – giảng dạy năm học 2025-2026</a>"#;
        let pick = |program| pick_plan(page, program).unwrap();
        assert_eq!(pick(""), "https://hcmus.edu.vn/kh-2026-dai-tra/");
        assert_eq!(pick("fit"), "https://hcmus.edu.vn/kh-2026-dai-tra/");
        assert_eq!(pick("tcta"), "https://hcmus.edu.vn/kh-2026-de-an/");
        assert_eq!(pick("tientien"), "https://hcmus.edu.vn/kh-2026-de-an/");
        let elsewhere = page.replace("https://hcmus.edu.vn", "https://example.org");
        assert_eq!(pick_plan(&elsewhere, ""), None);
        assert_eq!(pick_plan("<a href=\"/x/\">Tin khác</a>", ""), None);
    }
    #[test]
    fn the_curriculum_is_the_majors_own_file_in_the_intake_years_post() {
        let tag = r#"<a href="/tag/chuong-trinh-dao-tao/">Chương trình đào tạo</a>
            <h2><a href="https://hcmus.edu.vn/ct-2026/">Chương trình đào tạo Khóa 2026 (Tiên tiến)</a></h2>
            <h2><a href="https://hcmus.edu.vn/ct-2025/">Chương trình đào tạo trình độ đại học khóa 2025</a></h2>
            <h2><a href="https://hcmus.edu.vn/ct-2024/">Chương trình đào tạo trình độ đại học Khóa 2024</a></h2>"#;
        assert_eq!(
            pick_curriculum_post(tag, 2025, "chuan").unwrap(),
            "https://hcmus.edu.vn/ct-2025/"
        );
        assert_eq!(
            pick_curriculum_post(tag, 2026, "tientien").unwrap(),
            "https://hcmus.edu.vn/ct-2026/"
        );
        assert_eq!(pick_curriculum_post(tag, 2026, "chuan"), None);
        assert_eq!(pick_curriculum_post(tag, 2019, "chuan"), None);
        let post = r#"<p><a href="https://hcmus.edu.vn/u/HTTT.pdf">CTDT ngành Hệ thống thông tin 2025</a></p>
            <p><a href="https://hcmus.edu.vn/u/KHMT.pdf">CTDT </a><a href="https://hcmus.edu.vn/u/HTTT.pdf">ngành</a><a href="https://hcmus.edu.vn/u/KHMT.pdf"> Khoa học máy tính 2025</a></p>
            <p><a href="https://hcmus.edu.vn/u/APCS.pdf">CTDT ngành Khoa học máy tính – chương trình tiên tiến 2025</a></p>
            <p><a href="https://hcmus.edu.vn/u/CNTT.pdf">CTDT ngành Công nghệ thông tin 2025</a></p>
            <p><a href="https://hcmus.edu.vn/u/TN-CNTT.pdf">CTDT ngành Công nghệ thông tin – Tài năng 2025</a></p>
            <p><a href="https://hcmus.edu.vn/u/CNKTHH.pdf">CTDT ngành Công nghệ kỹ thuật hóa học 2025</a></p>
            <p><a href="https://hcmus.edu.vn/u/HOA.pdf">CTDT ngành Hóa học 2025</a></p>
            <p><a href="https://example.org/u/EVIL.pdf">CTDT ngành Thống kê 2025</a></p>"#;
        let pdf = |major, program| pick_curriculum_pdf(post, major, program);
        let site = |name: &str| Some(format!("https://hcmus.edu.vn/u/{name}.pdf"));
        assert_eq!(pdf("Khoa học máy tính", "chuan"), site("KHMT"));
        assert_eq!(pdf("Khoa học máy tính", "tientien"), site("APCS"));
        assert_eq!(pdf("Công nghệ thông tin", "chuan"), site("CNTT"));
        assert_eq!(pdf("Công nghệ thông tin", "tainang"), site("TN-CNTT"));
        assert_eq!(pdf("Hóa học", "chuan"), site("HOA"));
        assert_eq!(pdf("Hệ thống thông tin", ""), site("HTTT"));
        assert_eq!(pdf("Hệ thống thông tin", "tcta"), None);
        assert_eq!(pdf("Thống kê", "chuan"), None);
        assert_eq!(pdf("Toán học", "chuan"), None);
        assert_eq!(pdf("", "chuan"), None);
        // The 2024 post abbreviates the major in the file name of the talented programme.
        let abbreviated = r#"<p><a href="/u/CNTT.pdf">CTDT_K2024_Cong nghe thong tin</a></p>
            <p><a href="/u/TN.pdf">CTDT_CNTT_Tai nang 2024</a></p>
            <p><a href="/u/HTTT.pdf">CTDT_K2024_He thong thong tin</a></p>"#;
        let tn = pick_curriculum_pdf(abbreviated, "Công nghệ thông tin", "tainang");
        assert_eq!(tn, Some("https://hcmus.edu.vn/u/TN.pdf".into()));
        let standard = pick_curriculum_pdf(abbreviated, "Công nghệ thông tin", "chuan");
        assert_eq!(standard, Some("https://hcmus.edu.vn/u/CNTT.pdf".into()));
        let advanced = r#"<p><a href="/u/KHMT.pdf">CTDT_2026_APCS_KH MAY TINH</a></p>"#;
        assert_eq!(
            pick_curriculum_pdf(advanced, "Khoa học máy tính", "tientien"),
            site("KHMT")
        );
        assert_eq!(
            pick_curriculum_pdf(advanced, "Khoa học máy tính", "chuan"),
            None
        );
        let similar = r#"<p><a href="/u/CN.pdf">Công nghệ sinh học</a></p>"#;
        assert_eq!(pick_curriculum_pdf(similar, "Sinh học", "chuan"), None);
        let named = r#"<p><a href="/u/CT.pdf">CTDT_2026_DKD_CN THONG TIN</a></p>"#;
        assert_eq!(
            pick_curriculum_pdf(named, "Công nghệ thông tin", "chuan"),
            None
        );
        assert_eq!(
            pick_curriculum_pdf(named, "Công nghệ thông tin", "tcta"),
            site("CT")
        );
    }
    #[test]
    #[ignore = "reads the school site"]
    fn live_curriculum() {
        for (major, program, year) in [
            ("Kỹ thuật phần mềm", "tcta", 2025),
            ("Khoa học máy tính", "tientien", 2024),
        ] {
            assert!(
                curriculum_link(major, program, year).is_some(),
                "{major} {year}"
            );
        }
        let link = curriculum_link("Khoa học máy tính", "chuan", 2025).unwrap();
        assert!(link.ends_with(".pdf"));
        let talented = curriculum_link("Công nghệ thông tin", "tainang", 2024).unwrap();
        assert!(talented.contains("TN-2024"), "{talented}");
    }
    #[test]
    #[ignore = "reads the school site"]
    fn live_year_plan() {
        for program in ["", "tcta"] {
            assert!(plan_link("cntt", program).is_some());
        }
    }
    #[test]
    fn revised_sheets_preserve_other_classes_and_sessions() {
        let mut schedule = Schedule::new();
        let mut pages = Pages::new();
        for text in [
            "CSC12005 26C01 25/12/2026 07:30\nCSC12005 26C02 25/12/2026 07:30",
            "CSC12005 26C01 26/12/2026 09:30\nCSC12005 26C01 26/12/2026 10:30",
        ] {
            merge_article(
                &mut schedule,
                &mut pages,
                Article {
                    term: (2627, 1),
                    mid: false,
                    link: "link".into(),
                    body: String::new(),
                    rows: updates::rows(text, true),
                },
            );
        }
        assert_eq!(schedule.values().next().unwrap().len(), 3);
        assert_eq!(
            revision(&Url::parse("https://ktdbcl.hcmus.edu.vn/test-cap-nhat-2.xlsx").unwrap()),
            ("test".into(), 102)
        );
    }
    #[test]
    fn faculty_documents_match_only_their_intake_and_program() {
        let mut seen = BTreeSet::new();
        for line in FACULTY_CURRICULA.lines() {
            let parts: Vec<_> = line.split('\t').collect();
            let [major, program, year, url] = parts[..] else {
                panic!("Invalid curriculum record")
            };
            let year = year.parse().unwrap();
            assert!(seen.insert((major, program, year)));
            assert!(
                FACULTIES
                    .iter()
                    .flat_map(|f| f.majors)
                    .any(|m| m.0 == major && m.1.iter().any(|p| p.key == program)),
                "{line}"
            );
            assert!(news::pdf::target(url).is_some());
            assert!(faculty_curriculum(major, program, year).is_some());
        }
        let english = faculty_curriculum("Toán tin", "tcta", 2026).unwrap();
        assert_ne!(Some(english), faculty_curriculum("Toán tin", "chuan", 2026));
        assert!(faculty_curriculum("Toán tin", "tcta", 2019).is_none());
        assert!(faculty_curriculum("Toán tin", "chuan", 2026).is_some());
        assert!(faculty_curriculum("Toán tin", "", 2026).is_some());
        assert!(faculty_curriculum("Công nghệ vật liệu", "tainang", 2025).is_none());
        assert!(faculty_curriculum("Công nghệ vật liệu", "tainang", 2026).is_some());
    }
    #[test]
    fn curriculum_aliases_and_specialisations() {
        let split = r#"<p><a href="/u/first.pdf">Toán tin</a><a href="/u/vl.pdf">CTDT_K.2024</a><a href="/u/vl.pdf">Cong nghe vat lieu_cap nhat</a></p>"#;
        assert_eq!(
            pick_curriculum_pdf(split, "Công nghệ vật liệu", "chuan").as_deref(),
            Some("https://hcmus.edu.vn/u/vl.pdf")
        );
        assert_eq!(
            pick_curriculum_pdf(split, "Toán tin", "chuan").as_deref(),
            Some("https://hcmus.edu.vn/u/first.pdf")
        );
        let design = r#"<p><a href="/u/d.pdf">CTDT Thiet ke vi mach Tai nang</a></p>"#;
        assert!(pick_curriculum_pdf(design, "Thiết kế vi mạch", "tainang").is_some());
        assert!(pick_curriculum_pdf(design, "Thiết kế vi mạch", "chuan").is_none());
        assert!(FACULTIES.iter().any(|f| {
            f.majors
                .iter()
                .any(|m| m.0 == "Thiết kế vi mạch" && m.1.contains(&crate::TALENT))
        }));
        assert_eq!(
            curriculum_words("Ky thuat dien tu - VT"),
            "ky thuat dien tu vien thong"
        );

        assert_eq!(
            curriculum_words("CN KT Hóa học (ĐKĐ)"),
            "cong nghe ky thuat hoa hoc tang cuong tieng anh"
        );
        let media = serde_json::json!([{"source_url":"https://www.ctda.hcmus.edu.vn/wp-content/uploads/2025/10/TCTA_CTDT_2025_KTPM.pdf"}]);
        let media = media.as_array().unwrap();
        assert!(fit_curriculum(media, "Kỹ thuật phần mềm", "tcta", 2025).is_some());
        assert!(fit_curriculum(media, "Hệ thống thông tin", "tcta", 2025).is_none());
        assert!(fit_curriculum(media, "Kỹ thuật phần mềm", "tcta", 2024).is_none());
    }
    #[test]
    fn ctda_titles_apcs_codes_and_multiroom_exam_sheets() {
        assert_eq!(
            title(&normalize("[CTĐA] Lịch thi chi tiết cuối kỳ HK1/2627")),
            Some((2627, 1))
        );
        assert_eq!(
            title(&normalize("Lịch thi cuối kỳ HK2_2025-2026")),
            Some((2526, 2))
        );
        assert!(valid("CS412"));
        assert!(valid("MTH251"));
        assert!(valid("STAT451"));
        assert!(!valid("E203"));
        assert!(!valid("CNTN2024"));
        assert_eq!(
            enrollment_course(
                false,
                &serde_json::json!({
                    "shortname": "2627_CS412_APCS23",
                    "startdate": 1_790_000_000,
                    "enddate": 0,
                }),
                1_790_000_100,
                (2627, 1),
            ),
            Some(("CS412".into(), String::new(), MatchKind::Guessed))
        );

        let mut cells = Range::new((0, 0), (3, 5));
        for (i, values) in [
            ["mamh", "lop", "ngay", "giothi", "phongthi", "diadiem"],
            ["CS412", "23TT", "24/12/2026", "13g30", "I41", "NVC"],
            ["CS412", "23TT", "24/12/2026", "13g30", "I42", "NVC"],
            ["CS412", "23TT", "24/12/2026", "13g30", "I41", "NVC"],
        ]
        .iter()
        .enumerate()
        {
            for (j, s) in values.iter().enumerate() {
                cells.set_value((i as u32, j as u32), Data::String(s.to_string()));
            }
        }
        let rows = extract(&cells, false);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].0, "CS412");
        assert_eq!(rows[0].1.place, "I41 / I42, NVC");
        assert_eq!(extract(&cells, true)[0].1.place, "NVC");
    }

    #[test]
    fn project_exams_default_to_nvc_only_when_campus_is_missing() {
        let mut cells = Range::new((0, 0), (1, 5));
        for (i, row) in [
            ["mamh", "lop", "ngay", "giothi", "phongthi", "diadiem"],
            ["CS412", "23TT", "24/12/2026", "13g30", "", ""],
        ]
        .iter()
        .enumerate()
        {
            for (j, value) in row.iter().enumerate() {
                cells.set_value((i as u32, j as u32), Data::String(value.to_string()));
            }
        }
        assert_eq!(extract(&cells, false)[0].1.place, "");
        assert_eq!(extract(&cells, true)[0].1.place, "NVC");
        cells.set_value((1, 4), Data::String("I41".into()));
        assert_eq!(extract(&cells, true)[0].1.place, "I41, NVC");
        cells.set_value((1, 5), Data::String("LT".into()));
        assert_eq!(extract(&cells, true)[0].1.place, "I41, LT");
    }
    #[test]
    fn a_private_time_is_laid_out_with_its_separators() {
        let typed = |s: &str| lay_out(s, TIME_DATE);
        assert_eq!(typed("0"), "0");
        assert_eq!(typed("03"), "03:");
        assert_eq!(typed("030512032027"), "03:05 12/03/2027");
        assert_eq!(typed("03:05 12/03/20271"), "03:05 12/03/2027");
        assert_eq!(typed("03:05 _2/03/2027"), "03:05 _2/03/2027");
        assert_eq!(typed("03:05 1_/__/____"), "03:05 1");
        assert_eq!(typed("ab 7!"), "7");
        assert!(super::typed("07:30 14/12/2026").is_some());
        assert!(super::typed("07:30 1_/12/2026").is_none());
        assert!(super::typed("14/12/2026 07:30").is_none());
    }
    #[test]
    fn hide_and_restore_one_exam_including_legacy_choices() {
        let mut app = App::new(true).0;
        let mid = "2627-1-CSC10004-true".to_string();
        let end = "2627-1-CSC10004-false".to_string();
        app.exams.slots[0].key = end.clone();
        app.exams.slots[1].key = mid.clone();
        let _ = app.exam_action(Action::Choose(mid.clone(), "@14/12/2026 07:30".into()));
        let _ = app.exam_action(Action::Choose(mid.clone(), "!".into()));
        assert_eq!(app.upcoming(), [manual("16/12/2026 09:55").unwrap()]);
        assert!(!app.exams.choices.contains_key(&end));
        assert_eq!(app.matching_exams(true).len(), 1);
        assert_eq!(
            app.matching_exams(true)[0].1.as_ref().unwrap().at,
            manual("14/12/2026 07:30").unwrap()
        );
        let _ = app.exam_action(Action::Restore(mid));
        assert_eq!(app.upcoming()[0], manual("14/12/2026 07:30").unwrap());
        app.exams.choices.insert(end.clone(), "!".into());
        assert_eq!(app.upcoming().len(), 1);
        assert_eq!(app.matching_exams(true)[0].0.key, end);
        let _ = app.exam_action(Action::Restore(end));
        assert_eq!(app.upcoming().len(), 2);
    }

    #[test]
    fn portal_exams_win_keep_hidden_choices_and_are_not_cached() {
        let mut state = State::preview();
        state.slots[0].key = "2627-1-CSC10004-false".into();
        state.slots[1].key = "2627-1-MTH00044-true".into();
        state.choices.insert(state.slots[1].key.clone(), "!".into());
        let exam = |code: &str, mid| portal::Exam {
            term: "26-27/1".into(),
            code: code.into(),
            name: "Môn".into(),
            class: "24TN".into(),
            mid,
            at: manual("18/12/2026 14:45").unwrap(),
            room: "GD2_A".into(),
            place: "NVC".into(),
        };
        state.portal = vec![
            exam("CSC10004", false),
            exam("MTH00044", true),
            exam("CSC10007", true),
        ];
        state.merge_portal();
        state.merge_portal();
        let now = manual("15/12/2026 09:00").unwrap();
        let shown = state.filtered(now, "", false);
        assert_eq!(shown.len(), 2);
        assert!(
            shown
                .iter()
                .all(|(_, e)| e.as_ref().unwrap().place == "GD2_A, NVC")
        );
        assert!(shown.iter().any(|(s, _)| s.key == "2627-1-CSC10007-true"));
        // "Không thi" still hides the course the Portal also lists.
        assert_eq!(state.filtered(now, "", true).len(), 1);
        // Merging twice adds the Portal-only course once; it is marked so the cache skips it.
        assert_eq!(state.slots.len(), 3);
        assert_eq!(state.slots[2].page, portal::ADDRESS);
    }
    #[test]
    fn hidden_exams_start_closed_and_keep_their_state_until_restart() {
        let mut app = App::new(true).0;
        assert!(!app.hidden_exams.value());
        let _ = app.update(Msg::Section(EXAMS));
        let _ = app.update(Msg::Exam(Action::ToggleHidden));
        let _ = app.update(Msg::Section(NEWS));
        let _ = app.update(Msg::Section(EXAMS));
        assert!(app.hidden_exams.value());
        let _ = app.update(Msg::Exam(Action::ToggleHidden));
        let _ = app.update(Msg::Frame(app.frame + Duration::from_secs(1)));
        assert_eq!(app.hidden_exams.interpolate(0., 1., app.frame), 0.);
    }

    #[test]
    fn exam_search_uses_course_class_and_room_only_on_exam_tab() {
        let mut app = App::new(true).0;
        let _ = app.update(Msg::Section(EXAMS));
        let _ = app.update(Msg::Search("LT".into()));
        assert_eq!(app.matching_exams(false).len(), 2);
        for q in ["cau truc", "24tn", "24tn lt", "24_6", "giai tich"] {
            let _ = app.update(Msg::Search(q.into()));
            assert_eq!(app.matching_exams(false).len(), 1, "{q}");
            assert_eq!(app.suggestion_count(), 0);
        }
        let _ = app.update(Msg::Search("lab".into()));
        assert!(app.matching_exams(false).is_empty());
        let _ = app.update(Msg::Section(ASSIGNMENTS));
        assert!(app.query.is_empty());
        let _ = app.update(Msg::Search("lab".into()));
        assert_eq!(app.upcoming().len(), 1);
    }

    #[test]
    fn ambiguous_class_requires_an_explicit_choice() {
        let mut state = State::preview();
        let slot = &mut state.slots[0];
        slot.rows.push(Exam {
            at: manual("21/12/2026 10:00").unwrap(),
            ..slot.rows[0].clone()
        });
        assert!(slot.selected(None).is_none());
        let second = &slot.rows[1];
        assert_eq!(
            slot.selected(Some(&slot.choice(second))).as_ref(),
            Some(second)
        );
        let later = second.at;
        assert!(state.prune(later));
        assert!(state.slots[0].selected(None).is_none());
    }
    #[test]
    fn cleanup_keeps_future_manual_hidden_and_unscheduled_exams() {
        let mut state = State::preview();
        let now = manual("16/12/2026 09:55").unwrap();
        assert!(!state.prune(now));
        let mut unscheduled = state.slots[0].clone();
        unscheduled.rows.clear();
        unscheduled.key = "unscheduled".into();
        state.slots.push(unscheduled);
        let key = state.slots[1].key.clone();
        state.choices.insert(key, "!@17/12/2026 09:00".into());
        let later = now + chrono::Duration::minutes(1);
        assert!(state.prune(later));
        assert_eq!(state.slots.len(), 2);
        assert!(state.slots.iter().all(|s| s.rows.is_empty()));
        assert_eq!(state.filtered(later, "", true).len(), 1);
        assert_eq!(state.filtered(later, "", false)[0].0.key, "unscheduled");
        assert!(!state.prune(later));
    }

    #[test]
    fn a_finished_class_does_not_turn_into_another_class_or_an_unassigned_exam() {
        let mut state = State::preview();
        let later = manual("17/12/2026 10:00").unwrap();
        for slot in &mut state.slots {
            slot.rows.push(Exam {
                at: later,
                class: "other".into(),
                ..slot.rows[0].clone()
            });
        }
        assert!(state.prune(later));
        assert_eq!(state.slots.len(), 1);
        assert_eq!(state.slots[0].key, "MTH00044");
        assert_eq!(state.slots[0].rows.len(), 1);
    }

    // Two fresh processes exercise the actual profile paths without changing
    // environment variables in the parallel test runner.
    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn preferences_survive_restart_with_an_incompatible_schedule() {
        const CHILD: &str = "LUMUS_TEST_RESTART_DIR";
        if let Some(root) = std::env::var_os(CHILD) {
            let root = std::path::PathBuf::from(root);
            assert!(platform::config_dir().starts_with(root.join("config")));
            assert!(platform::data_dir().starts_with(root.join("data")));
            let key = "2627-1-CSC10004-true";
            let hidden = "2627-1-CSC10004-false";
            if !cache_path().exists() {
                agenda::set_completed("d:fit:7".into(), true).unwrap();
                agenda::set_completed("l:42".into(), true).unwrap();
                let prefs = crate::alerts::Preferences {
                    keywords: "seminar".into(),
                    ..Default::default()
                };
                prefs.save().unwrap();
                fs::write(cache_path(), b"old format").unwrap();
                save_choice(key, Some("@20/12/2026 09:00")).unwrap();
                save_choice(hidden, Some("!")).unwrap();
            } else {
                let (choices, slots, _) = read_cache(Some("test".into()));
                assert!(slots.is_empty());
                assert_eq!(choices[key], "@20/12/2026 09:00");
                assert_eq!(choices[hidden], "!");
                assert_eq!(
                    agenda::completed().unwrap(),
                    BTreeSet::from(["d:fit:7".into(), "l:42".into()])
                );
                assert_eq!(
                    crate::alerts::Preferences::load().unwrap().keywords,
                    "seminar"
                );
                fs::write(root.join("verified"), b"ok").unwrap();
            }
            return;
        }
        let root = std::env::temp_dir().join(format!("lumus-restart-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        for _ in 0..2 {
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "ui::exams::tests::preferences_survive_restart_with_an_incompatible_schedule",
                ])
                .env(CHILD, &root)
                .env("XDG_CONFIG_HOME", root.join("config"))
                .env("XDG_DATA_HOME", root.join("data"))
                .env("APPDATA", root.join("config"))
                .env("LOCALAPPDATA", root.join("data"))
                .status()
                .unwrap();
            assert!(status.success());
        }
        assert!(root.join("verified").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn refreshing_a_new_term_preserves_user_choices() {
        let mut app = App::new(true).0;
        let old = "2526-3-CSC10004-true";
        let hidden = "2627-1-CSC10004-true";
        let private = "2526-3-MTH00044-true";
        app.exams.choices = Choices::from([
            (old.into(), "24TN".into()),
            (hidden.into(), "!".into()),
            (private.into(), "!@20/12/2026 09:00".into()),
        ]);
        let mut slot = app.exams.slots[0].clone();
        slot.key = "2627-1-CSC10004-false".into();
        let _ = app.exam_action(Action::Loaded(0, Ok((vec![slot.clone()], true))));
        assert_eq!(app.exams.choices.len(), 3);
        let _ = app.exam_action(Action::Loaded(0, Ok((vec![slot], false))));
        assert_eq!(app.exams.choices[old], "24TN");
        assert_eq!(app.exams.choices[hidden], "!");
        assert_eq!(app.exams.choices[private], "!@20/12/2026 09:00");
    }

    #[test]
    fn stale_updates_are_ignored() {
        let (mut app, _) = App::new(true);
        app.exams.generation = 3;
        let _ = app.exam_action(Action::Loaded(2, Err(LOGIN)));
        assert_eq!(app.upcoming().len(), 1);
        app.exams.refreshed = Local::now().timestamp() - TTL;
        assert!(app.exams.due());
        app.exams.refreshed = Local::now().timestamp();
        assert!(!app.exams.due());
    }
    #[test]
    fn public_urls() {
        for bad in [
            "http://ktdbcl.hcmus.edu.vn",
            "https://ktdbcl.hcmus.edu.vn.example.com",
            "https://name@ktdbcl.hcmus.edu.vn",
        ] {
            assert!(!trusted(&Url::parse(bad).unwrap()))
        }
        let (url, _) = links(r#"<a href="/attachments/article/970/THI HÓA.xls">xls</a>"#)
            .next()
            .unwrap();
        assert!(trusted(&url));
        assert!(url.path().ends_with("THI%20H%C3%93A.xls"));
    }
    #[test]
    fn forum_exams_are_listed_unless_the_portal_has_that_day() {
        let at = |d| manual(&format!("{d:02}/12/2026 08:00")).unwrap();
        let exam = |code: &str, d| portal::Exam {
            term: "2026-2027/1".into(),
            code: code.into(),
            name: code.into(),
            class: "24TN".into(),
            mid: true,
            at: at(d),
            room: "E201".into(),
            place: String::new(),
        };
        let mut state = State {
            portal: vec![exam("CSC10006", 18)],
            forum: vec![
                ("Thi giữa kỳ".into(), exam("CSC10006", 18)),
                ("Vấn đáp".into(), exam("CSC10006", 22)),
            ],
            ..State::default()
        };
        state.merge_portal();
        state.merge_portal();
        assert_eq!(state.slots.len(), 2);
        let forum = &state.slots[1];
        assert_eq!((forum.kind(), forum.page.as_str()), ("Vấn đáp", FORUM));
        assert_eq!(forum.selected(None).unwrap().at, at(22));
        // A forum exam is not announced again as new; a Portal one is.
        let prefs = crate::alerts::Preferences::default();
        let mut pending = reminders::Pending::default();
        let early = at(1);
        let before = exam_events(&state, None, &prefs, early, false, &mut pending);
        state.forum.push(("Seminar".into(), exam("CSC10007", 23)));
        state.merge_portal();
        let after = exam_events(&state, Some(&before), &prefs, early, false, &mut pending);
        assert_eq!(pending.counts(), (0, 0));
        state.portal.push(exam("CSC10008", 24));
        state.merge_portal();
        exam_events(&state, Some(&after), &prefs, early, false, &mut pending);
        assert_eq!(pending.counts(), (1, 0));
    }
    #[test]
    fn the_source_link_opens_the_announcement_of_the_first_exam() {
        let page = |id: &str| format!("{SOURCE}/{id}-lich-thi-cuoi-ky-hk1-2026-2027");
        let slot = |key: &str, page: String| Slot {
            key: key.into(),
            name: key.into(),
            mid: false,
            guesses: vec![],
            rows: vec![],
            page,
            portal: None,
            label: String::new(),
        };
        let mut state = State {
            slots: vec![
                slot("a", String::new()),
                slot("b", page("970")),
                slot("c", page("971")),
            ],
            ..State::default()
        };
        let shown = |names: &[usize]| -> Vec<(&Slot, Option<Exam>)> {
            names.iter().map(|&i| (&state.slots[i], None)).collect()
        };
        assert_eq!(state.page_for(&shown(&[2, 1])), page("971"));
        // A shown exam without a page falls back to another that has one.
        assert_eq!(state.page_for(&shown(&[0])), page("970"));
        assert_eq!(state.page_for(&[]), page("970"));
        // Nothing known, or a page outside the school's site, opens the archive.
        state.slots = vec![
            slot("a", String::new()),
            slot("b", "https://example.com/970".into()),
            slot("c", "http://ktdbcl.hcmus.edu.vn/x".into()),
            slot(
                "d",
                format!("https://ktdbcl.hcmus.edu.vn.evil.com/{SOURCE}/1"),
            ),
        ];
        assert_eq!(state.page_for(&[]), SOURCE);
    }
    #[test]
    fn plain_ignores_stray_angle_brackets_and_picks_program_semesters() {
        assert_eq!(plain("<p>A -> B <a href=\"x\">CNTT</a></p>"), "A - B CNTT");
        let url = |id| Url::parse(&format!("{SOURCE}/{id}-test")).unwrap();
        let articles = vec![
            (
                (2627, 2),
                normalize("Lịch thi giữa kỳ HK2/26-27 CT đề án khoa Hóa"),
                url(1),
                1,
            ),
            (
                (2627, 2),
                normalize("Lịch thi giữa kỳ sớm HK2/26-27 chính quy"),
                url(2),
                2,
            ),
            (
                (2627, 1),
                normalize("Lịch thi cuối kỳ sớm HK1/26-27 chính quy"),
                url(3),
                3,
            ),
            (
                (2526, 3),
                normalize("Lịch thi HK3/25-26 chính quy"),
                url(4),
                4,
            ),
        ];
        // TCTA only sees its matching semester even when another faculty/program has HK2.
        assert!(pick_articles(&articles, "cntt", "tcta").is_none());
        // Standard programme picks HK2 + preceding HK1, excluding Hoa de an and HK3.
        let (latest, prev, picked) = pick_articles(&articles, "cntt", "chuan").unwrap();
        assert_eq!((latest, prev), ((2627, 2), Some((2627, 1))));
        // Each picked article carries its own term so rows are never merged across terms.
        let terms: Vec<_> = picked.iter().map(|p| p.3).collect();
        assert_eq!(terms, [(2627, 2), (2627, 1)]);
        let ids: Vec<u32> = picked.into_iter().map(|(_, id, _, _)| id).collect();
        assert_eq!(ids, [2, 3]);
    }
    #[test]
    #[ignore]
    fn live_public() {
        for (faculty, program) in [("cntt", "chuan"), ("cntt", "tcta"), ("hoa", "tcta")] {
            let (semester, rows, pages) = public(faculty, program).unwrap();
            println!(
                "{faculty} {program} {semester:?}: {} exams",
                rows.values().map(Vec::len).sum::<usize>()
            );
            assert!(!rows.is_empty());
            assert!(!pages.is_empty());
            assert!(pages.values().all(|p| p.starts_with(SOURCE)
                || (faculty == "cntt"
                    && program == "tcta"
                    && Url::parse(p).is_ok_and(|u| ctda_trusted(&u)))));
        }
    }
}
