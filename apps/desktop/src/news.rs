use super::*;
#[path = "news_pdf.rs"]
pub(super) mod pdf;
use crate::{ADVANCED, CLC, ENGLISH, STANDARD, TALENT, VIET_PHAP};
#[cfg(not(lumus_mobile))]
use iced::widget::column;
use reqwest::Url;
use std::io::Read;

const FEED: &str =
    "https://hcmus.edu.vn/category/dao-tao/dai-hoc/thong-tin-danh-cho-sinh-vien/feed/";
const INITIAL_PAGES: u32 = 3;
const CACHE_LIMIT: usize = 30;
const LIST_WIDTH: f32 = 880.;
const DATE_WIDTH: u32 = 56;
const ENTRY_GAP: u32 = 16;
const ENTRY_PAD: u32 = 12;
const ARROW: u32 = 16;
const NETWORK: &str = "Không tải được tin trường. Kiểm tra mạng rồi thử lại.";
const INVALID: &str = "Không đọc được tin trường lúc này. Thử lại sau.";
const TOPICS: [&str; 5] = [
    "Học vụ",
    "Học phí & học bổng",
    "Tốt nghiệp",
    "Rèn luyện & hành chính",
    "Sự kiện",
];

#[derive(Clone, Debug)]
pub(super) struct Post {
    title: String,
    link: String,
    date: NaiveDate,
    topic: &'static str,
    words: String,
    tags: String,
    // Search words from the article text and the names of its attached files.
    body: String,
    // Preserve punctuation and accents for deadline suggestions and quotes.
    source: String,
    // Words of the attached files' names, which often say which cohort a list is for.
    files: String,
    fetched: i64,
}

const BODY_LIMIT: usize = 6000;
// The topic may also come from the start of the article when the title says too little.
const LEAD: usize = 300;
const FILES: [&str; 10] = [
    "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "zip", "rar", "csv",
];

fn strip_tag_block(html: &str, tag: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut out = String::with_capacity(html.len());
    let mut pos = 0;
    while let Some(rel) = lower[pos..].find(&open) {
        let start = pos + rel;
        let after_name = start + open.len();
        if !lower
            .as_bytes()
            .get(after_name)
            .is_none_or(|b| b.is_ascii_whitespace() || matches!(b, b'>' | b'/'))
        {
            out.push_str(&html[pos..after_name]);
            pos = after_name;
            continue;
        }
        out.push_str(&html[pos..start]);
        let Some(end_rel) = lower[after_name..].find(&close) else {
            return out;
        };
        pos = after_name + end_rel + close.len();
    }
    out.push_str(&html[pos..]);
    out
}

fn plain(html: &str) -> String {
    let cleaned = strip_tag_block(&strip_tag_block(html, "script"), "style");
    let mut inside = false;
    cleaned
        .chars()
        .filter_map(|c| match c {
            '<' => {
                inside = true;
                Some(' ')
            }
            '>' if inside => {
                inside = false;
                None
            }
            _ => (!inside).then_some(c),
        })
        .collect()
}

fn content(html: &str) -> &str {
    let lower = html.to_ascii_lowercase();
    let base = lower.find("</head>").map_or(0, |i| i + "</head>".len());
    let start = lower[base..]
        .match_indices("entry-content")
        .find_map(|(rel, _)| {
            let i = base + rel;
            let tag_rel = lower[base..i].rfind('<')?;
            let tag_start = base + tag_rel;
            if lower[tag_start..i].contains('>') {
                return None;
            }
            let tag_end = lower[tag_start..].find('>')?;
            lower[tag_start..tag_start + tag_end]
                .contains("class=")
                .then_some(tag_start + tag_end + 1)
        })
        .unwrap_or(base);
    // The view counter and the tags under the article would match every post.
    html[start..]
        .split("</article>")
        .next()
        .and_then(|a| a.split("<footer").next())
        .and_then(|a| a.split("class=\"post-views").next())
        .unwrap_or_default()
}
fn article_words(html: &str) -> (String, String) {
    let article = content(html);
    let files: Vec<_> = article
        .split("href=\"")
        .skip(1)
        .filter_map(|rest| {
            let name = rest.split('"').next()?.split(['?', '#']).next()?;
            let name = name.rsplit('/').next()?;
            let ext = name.rsplit_once('.')?.1.to_ascii_lowercase();
            FILES.contains(&ext.as_str()).then(|| {
                percent_encoding::percent_decode_str(name)
                    .decode_utf8_lossy()
                    .into_owned()
            })
        })
        .collect();
    let files = words(&files.join(" "));
    let body = words(&format!("{files} {}", plain(article)))
        .chars()
        .take(BODY_LIMIT)
        .collect();
    (files, body)
}

// "K2024", "K.2024" and "Khoa-2024" in a file name read like "khoa 2024" in a title.
fn cohorts(files: &str) -> String {
    let mut out = Vec::new();
    let mut tokens = files.split_whitespace().peekable();
    while let Some(token) = tokens.next() {
        let year =
            |t: &str| t.len() == 4 && t.starts_with("20") && t.bytes().all(|b| b.is_ascii_digit());
        match token.strip_prefix("khoa").or(token.strip_prefix('k')) {
            Some(rest) if year(rest) => out.extend(["khoa", rest]),
            Some("") if tokens.peek().is_some_and(|t| year(t)) => out.push("khoa"),
            _ => out.push(token),
        }
    }
    out.join(" ")
}

fn pdf_link(html: &str) -> Option<String> {
    content(html)
        .split("href=\"")
        .skip(1)
        .filter_map(|s| school_link(s.split('"').next()?))
        .find(|s| {
            s.starts_with("https://hcmus.edu.vn/wp-content/uploads/")
                && s.to_ascii_lowercase().ends_with(".pdf")
        })
}

// Keep the optional parser out of the desktop process and never pass it a URL.
fn pdf_text(input: Vec<u8>, mut program: std::process::Command) -> Option<String> {
    let bytes = pdf::run(
        program.args(["-l", "8", "-enc", "UTF-8", "-", "-"]),
        &input,
        128 * 1024,
    )?;
    Some(words(&String::from_utf8_lossy(&bytes)))
}
fn pdf_words(html: &str) -> Option<String> {
    let url = pdf_link(html)?;
    let program = pdf::tool("pdftotext")?;
    let bytes = pdf::download(&url, 3 * 1024 * 1024, 5)?;
    pdf_text(bytes, program)
}
fn article(link: &str) -> Option<String> {
    let response = crate::client_with_timeout(Duration::from_secs(8))
        .ok()?
        .get(link)
        .send()
        .ok()?;
    if !response.status().is_success() {
        return None;
    }
    const LIMIT: usize = 1_500_000;
    let mut buf = Vec::new();
    response.take(LIMIT as u64 + 1).read_to_end(&mut buf).ok()?;
    if buf.len() > LIMIT {
        return None;
    }
    Some(String::from_utf8_lossy(&buf).into_owned())
}

fn words(text: &str) -> String {
    normalize(text)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn topic(text: &str) -> &'static str {
    let has = |keys: &[&str]| keys.iter().any(|k| text.contains(k));
    if has(&["hoc bong", "hbkk", "hoc phi", "tin dung", "scholarship"]) {
        TOPICS[1]
    } else if has(&[
        "tot nghiep",
        "hoan tat chuong trinh",
        "trao bang",
        "nhan bang",
    ]) {
        TOPICS[2]
    } else if has(&[
        "ren luyen",
        "quoc phong",
        "bao hiem",
        "bhy",
        "cu tru",
        "can cuoc",
        "sinh hoat cong dan",
        "can su lop",
        "phat thuoc",
        "nhap hoc",
        "cap nhat thong tin",
    ]) {
        TOPICS[3]
    } else if has(&[
        "hoc phan",
        "thoi khoa bieu",
        "giang day",
        "hoc tap",
        "thuc tap",
        "nghi hoc",
        "quy che",
        "dao tao",
        "mon hoc",
        "ngoai ngu",
        "anh van",
        "lich thi",
        "phong thi",
    ]) {
        TOPICS[0]
    } else if has(&[
        "giai thuong",
        "cuoc thi",
        "hoi nghi",
        "hoi thao",
        "su kien",
        "workshop",
        "summer",
        "thu moi",
        "chuong trinh",
        "khai mac",
        "de xuat",
    ]) {
        TOPICS[4]
    } else {
        "Tin chung"
    }
}

fn school_link(raw: &str) -> Option<String> {
    let url = Url::parse(raw).ok()?;
    (url.scheme() == "https"
        && url.host_str() == Some("hcmus.edu.vn")
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none())
    .then(|| url.to_string())
}

fn pack(posts: &[Post]) -> Vec<u8> {
    let rows: Vec<_> = posts
        .iter()
        .take(CACHE_LIMIT)
        .map(|p| {
            [
                p.title.as_str(),
                p.link.as_str(),
                &p.date.to_string(),
                p.topic,
                p.body.as_str(),
                p.files.as_str(),
                &p.fetched.to_string(),
                p.source.as_str(),
            ]
            .map(str::to_owned)
        })
        .collect();
    serde_json::to_vec(&rows).unwrap_or_default()
}

fn unpack(bytes: &[u8]) -> Vec<Post> {
    // Older caches have four columns and no body.
    serde_json::from_slice::<Vec<Vec<String>>>(bytes)
        .unwrap_or_default()
        .into_iter()
        .take(CACHE_LIMIT)
        .filter_map(|row| {
            let [title, link, date, topic] = row.get(..4)? else {
                return None;
            };
            if title.trim().is_empty() {
                return None;
            }
            Some(Post {
                words: words(title),
                tags: String::new(),
                body: row.get(4).cloned().unwrap_or_default(),
                files: row.get(5).cloned().unwrap_or_default(),
                source: row.get(7).cloned().unwrap_or_default(),
                fetched: row.get(6).and_then(|s| s.parse().ok()).unwrap_or(0),
                title: title.clone(),
                link: school_link(link)?,
                date: date.parse().ok()?,
                topic: TOPICS
                    .into_iter()
                    .find(|t| t == topic)
                    .unwrap_or("Tin chung"),
            })
        })
        .collect()
}

fn ignored() -> std::collections::BTreeSet<String> {
    fs::read(platform::data_dir().join("news-ignored.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}
// The posts kept from the last visit, for reading lesson and deadline changes at startup.
pub(super) fn cached() -> Vec<Post> {
    fs::read(cache_path()).map_or_else(|_| vec![], |b| unpack(&b))
}
fn cache_path() -> std::path::PathBuf {
    platform::data_dir().join("news.json")
}

fn parse(xml: &str) -> Result<Vec<Post>> {
    let doc = roxmltree::Document::parse(xml).map_err(|_| INVALID)?;
    let channel = doc
        .root_element()
        .children()
        .find(|n| n.has_tag_name("channel"))
        .ok_or(INVALID)?;
    let mut posts = vec![];
    for item in channel.children().filter(|n| n.has_tag_name("item")) {
        let field = |tag: &str| {
            item.children()
                .find(|n| n.has_tag_name(tag))?
                .text()
                .map(str::trim)
        };
        let Some(title) = field("title").filter(|s| !s.is_empty()) else {
            continue;
        };
        let Some(link) = field("link").and_then(school_link) else {
            continue;
        };
        let Some(published) =
            field("pubDate").and_then(|s| chrono::DateTime::parse_from_rfc2822(s).ok())
        else {
            continue;
        };
        let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
        let excerpt = field("description").map_or_else(String::new, |d| words(&plain(d)));
        let words = words(&title);
        let mut tags = words.clone();
        for tag in item
            .children()
            .filter(|n| n.has_tag_name("category"))
            .filter_map(|n| n.text())
        {
            tags.push(' ');
            tags.push_str(&normalize(tag));
        }
        posts.push(Post {
            title,
            words,
            body: excerpt,
            source: String::new(),
            files: String::new(),
            fetched: 0,
            link,
            date: published.with_timezone(&Local).date_naive(),
            topic: topic(&tags),
            tags,
        });
    }
    if posts.is_empty() && channel.children().any(|n| n.has_tag_name("item")) {
        return Err(INVALID);
    }
    Ok(posts)
}

fn fetch(page: u32) -> Result<Vec<Post>> {
    let url = if page == 1 {
        FEED.to_owned()
    } else {
        format!("{FEED}?paged={page}")
    };
    let response = crate::client()?.get(url).send().map_err(|_| NETWORK)?;
    if page > 1 && response.status().as_u16() == 404 {
        return Ok(vec![]);
    }
    if !response.status().is_success() {
        return Err(NETWORK);
    }
    const XML_LIMIT: usize = 1_000_000;
    let mut buf = Vec::new();
    response
        .take(XML_LIMIT as u64 + 1)
        .read_to_end(&mut buf)
        .map_err(|_| NETWORK)?;
    if buf.len() > XML_LIMIT {
        return Err(INVALID);
    }
    let xml = String::from_utf8_lossy(&buf).into_owned();
    let mut posts = parse(&xml)?;
    let known: Vec<_> = [cache_path(), platform::data_dir().join("news-front.json")]
        .into_iter()
        .filter_map(|p| fs::read(p).ok())
        .flat_map(|b| unpack(&b))
        .collect();
    posts.truncate(CACHE_LIMIT);
    // Articles are read side by side (capped at 4 workers); one that fails keeps its title and excerpt.
    let slots: Vec<std::sync::Mutex<Option<Post>>> = posts
        .drain(..)
        .map(Some)
        .map(std::sync::Mutex::new)
        .collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..slots.len().min(4) {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(slot) = slots.get(i) else {
                        break;
                    };
                    let mut post = slot
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .take()
                        .unwrap();
                    let old = known
                        .iter()
                        .filter(|k| k.link == post.link && !k.body.is_empty())
                        .max_by_key(|k| k.fetched);
                    let now = Local::now().timestamp();
                    let recent = old.is_some_and(|k| {
                        !k.source.is_empty()
                            && k.title == post.title
                            && (0..21600).contains(&(now.saturating_sub(k.fetched)))
                    });
                    if !recent
                        && let Some((files, body, source)) = article(&post.link)
                            .map(|html| {
                                let (files, mut body) = article_words(&html);
                                if let Some(extra) = pdf_words(&html) {
                                    body.push(' ');
                                    body.extend(extra.chars().take(BODY_LIMIT));
                                }
                                let source = plain(content(&html))
                                    .replace("&nbsp;", " ")
                                    .chars()
                                    .take(BODY_LIMIT)
                                    .collect();
                                (files, body, source)
                            })
                            .filter(|(_, b, _)| !b.is_empty())
                    {
                        post.files = files;
                        post.source = source;
                        post.body = body;
                        post.fetched = now;
                    } else if let Some(k) = old {
                        post.source.clone_from(&k.source);
                        post.body.clone_from(&k.body);
                        post.files.clone_from(&k.files);
                        post.fetched = k.fetched;
                    }
                    post.classify();
                    *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(post);
                }
            });
        }
    });
    let posts = slots
        .into_iter()
        .filter_map(|s| s.into_inner().unwrap_or_else(|e| e.into_inner()))
        .collect();
    Ok(posts)
}

// Moodle's internal userid is unrelated to the student number.
fn intake(info: &serde_json::Value) -> Option<i32> {
    for key in [
        "username",
        "idnumber",
        "useremail",
        "email",
        "userfullname",
        "fullname",
    ] {
        let Some(value) = info[key].as_str() else {
            continue;
        };
        let email = value.strip_suffix("@student.hcmus.edu.vn");
        for id in email.unwrap_or(value).split_whitespace() {
            let id = id.trim_matches(['(', ')', '[', ']']);
            if (id.len() == 8 || (email.is_some() && id.len() == 10))
                && id.bytes().all(|b| b.is_ascii_digit())
            {
                let year = 2000 + id[..2].parse::<i32>().ok()?;
                if (2010..=Local::now().year()).contains(&year) {
                    return Some(year);
                }
            }
        }
    }
    None
}

fn intake_path() -> std::path::PathBuf {
    platform::data_dir().join("intake.json")
}
// The intake year last read from the student number, so it is known before the accounts answer.
pub(super) fn saved_intake() -> Option<i32> {
    fs::read(intake_path())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
}
// The intake year from the student number ("24123456" is 2024) the Courses accounts sign in with.
pub(super) fn detect(sites: Vec<Site>) -> Result<Option<i32>> {
    Ok(detect_with_status(sites)?.0)
}

pub(super) fn detect_with_status(sites: Vec<Site>) -> Result<(Option<i32>, bool)> {
    let client = crate::client()?;
    let mut year = None;
    let mut answered = false;
    for site in sites {
        let Ok(Some(token)) = crate::login::saved(site) else {
            continue;
        };
        let Ok(info) = crate::site_data(site, &client, &token, false) else {
            continue;
        };
        answered = true;
        if crate::check(&info).is_ok()
            && let Some(found) = intake(&info)
        {
            if year.is_some_and(|y| y != found) {
                return Ok((None, true));
            }
            year = Some(found);
        }
    }
    if let Some(year) = year
        && saved_intake() != Some(year)
        && (fs::create_dir_all(platform::data_dir()).is_err()
            || reminders::save(&intake_path(), year.to_string().as_bytes()).is_err())
    {
        eprintln!("Không lưu được khoá học.");
    }
    Ok((year, answered))
}

impl Post {
    // What the lesson-change reader needs: title, original text, link and the day it was posted.
    pub(super) fn change_source(&self) -> (&str, &str, &str, NaiveDate) {
        (&self.title, &self.source, &self.link, self.date)
    }
    fn classify(&mut self) {
        if self.topic == "Tin chung" {
            self.tags.push(' ');
            self.tags.extend(self.body.chars().take(LEAD));
            self.topic = topic(&self.tags);
        }
    }
    fn matches(&self, q: &str) -> bool {
        q.split_whitespace()
            .all(|w| self.words.contains(w) || self.body.contains(w) || self.files.contains(w))
    }
    fn relevance(&self, q: &str) -> (bool, usize, usize) {
        (
            self.words.contains(q),
            q.split_whitespace()
                .filter(|w| self.words.contains(w))
                .count(),
            q.split_whitespace()
                .filter(|w| self.files.contains(w))
                .count(),
        )
    }
    fn reason(&self, studies: &Studies, year: Option<i32>) -> Option<String> {
        if let Some(y) = year {
            if cohorts(&self.files).contains(&format!("khoa {y}")) {
                return Some(format!("Tệp có khóa {y}"));
            }
            if self.words.contains(&format!("khoa {y}")) {
                return Some(format!("Đúng khóa {y}"));
            }
        }
        studies
            .faculty
            .filter(|f| self.words.contains(&words(f.name)))
            .map(|f| f.name.to_string())
    }

    fn topic_icon(&self) -> &'static str {
        match self.topic {
            "Học vụ" => "book",
            "Học phí & học bổng" => "wallet",
            "Tốt nghiệp" => "cap",
            "Rèn luyện & hành chính" => "file",
            "Sự kiện" => "ticket",
            _ => "bell",
        }
    }

    fn hidden(&self, studies: &Studies, year: Option<i32>) -> Option<&'static str> {
        let text = &self.words;
        let has = |key: &str| text.contains(key);
        if (has("sau dai hoc") || has("cao hoc")) && !has("sinh vien") && !has("bac dai hoc") {
            return Some("Sau đại học");
        }
        if let Some(program) = studies.program {
            // A title for "các chương trình" or no program at all: the attachments
            // often name the programs instead (mức thu học phí CTVP, CTTT, CLCAO…).
            let named = (!has("cac chuong trinh"))
                .then(|| for_program(text, program))
                .flatten()
                .or_else(|| for_program(&self.files, program));
            if named == Some(false) {
                return Some("Chương trình khác");
            }
        }
        if let Some(faculty) = studies.faculty {
            let faculties = [
                ("cntt", "cong nghe thong tin"),
                ("cntt", "cntt"),
                ("toan", "toan tin hoc"),
                ("vatly", "vat ly"),
                ("dtvt", "dien tu vien thong"),
                ("vatlieu", "khoa hoc va cong nghe vat lieu"),
                ("vatlieu", "khoa hoc cnvl"),
                ("hoa", "hoa hoc"),
                ("sinh", "sinh hoc"),
                ("diachat", "dia chat"),
                ("moitruong", "moi truong"),
                ("liennganh", "khoa hoc lien nganh"),
            ];
            if text
                .split("khoa ")
                .skip(1)
                .any(|rest| faculties.iter().any(|(_, name)| rest.starts_with(name)))
                && !faculties
                    .iter()
                    .any(|&(key, name)| key == faculty.key && has(name))
                && !has("cac khoa")
                && !has("toan truong")
            {
                return Some("Khoa khác");
            }
        }
        if let Some(year) = year {
            let mut specified = false;
            let with_files = format!("{text} {}", cohorts(&self.files));
            for rest in with_files.split("khoa ").skip(1) {
                let rest = rest
                    .strip_prefix("tuyen ")
                    .or_else(|| rest.strip_prefix("nam "))
                    .unwrap_or(rest);
                let Some(n) = rest
                    .split_whitespace()
                    .next()
                    .and_then(|s| s.parse::<i32>().ok())
                    .filter(|n| (2000..2100).contains(n))
                else {
                    continue;
                };
                specified = true;
                // Avoid excluding intermediate cohorts in ranges like "khóa 2023–2025".
                if rest
                    .split_whitespace()
                    .nth(1)
                    .is_some_and(|s| s == "den" || s.starts_with("20"))
                {
                    return None;
                }
                if n == year
                    || (rest.contains("ve truoc") && year < n)
                    || (rest.contains("tro di") && year > n)
                {
                    return None;
                }
            }
            if specified {
                if self.words.contains(&year.to_string()) || has("den khoa") || has("cac khoa") {
                    return None;
                }
                return Some("Khóa khác");
            }
            // Freshman news is for the first year only, which ends the August after the intake.
            if has("tan sinh vien")
                && NaiveDate::from_ymd_opt(year + 1, 8, 1).is_some_and(|d| self.date >= d)
            {
                return Some("Tân sinh viên");
            }
            if self.topic == TOPICS[2] && too_early(Some(year), self.date) {
                return Some("Chưa tới năm cuối");
            }
        }
        None
    }
}

// Year 4 starts each September; that covers graduating early at 3.5 years.
fn too_early(year: Option<i32>, day: NaiveDate) -> bool {
    year.and_then(|y| NaiveDate::from_ymd_opt(y + 3, 9, 1))
        .is_some_and(|d| day < d)
}

// Some(true) when the text names the student's program, Some(false) when it
// names only others, None when it names none.
fn for_program(text: &str, program: crate::Program) -> Option<bool> {
    let has = |key: &str| text.contains(key);
    let standard = has("dai tra") || has("chuong trinh chuan") || has("ct chuan");
    let project = has("chuong trinh de an") || has("ct de an") || has("ctda");
    let named = [
        (
            TALENT,
            has("chuong trinh tai nang") || has("cu nhan tai nang") || has("ct tai nang"),
        ),
        (CLC, has("chat luong cao") || has("clc")),
        (ADVANCED, has("tien tien") || has("apcs") || has("cttt")),
        (ENGLISH, has("tang cuong tieng anh") || has("tcta")),
        (VIET_PHAP, has("viet phap") || has("ctvp")),
    ];
    if !standard && !project && !named.iter().any(|&(_, found)| found) {
        return None;
    }
    Some(
        (standard && matches!(program, STANDARD | TALENT))
            || (project && !matches!(program, STANDARD | TALENT))
            || named.iter().any(|&(p, found)| found && p == program),
    )
}

// Android drives this tab through plain calls instead of the Iced state machine.
#[cfg(lumus_mobile)]
#[path = "../../android/core/src/book/news.rs"]
pub(crate) mod mobile;

#[cfg(not(lumus_mobile))]
#[derive(Clone, Debug)]
enum Undo {
    Bookmark(usize, Post),
    Ignore(String),
}

#[derive(Clone, Debug)]
pub(super) enum Action {
    Remind(String),
    Sample(String),
    More {
        shown: usize,
        fetch: bool,
    },
    Fetch(u32),
    Loaded(u32, Result<Vec<Post>>),
    Intake(u64, Result<Option<i32>>),
    Audience(bool),
    Saved,
    Bookmark(String),
    Ignore(String),
    #[cfg(not(lumus_mobile))]
    Undo,
    #[cfg(not(lumus_mobile))]
    DismissError,
    Topic(Option<&'static str>),
    Reset,
}

struct NewsPage<'a> {
    posts: Vec<(&'a Post, Option<&'static str>)>,
    total: usize,
    featured: Option<usize>,
    room_for_more: bool,
}

#[derive(Default)]
pub(super) struct State {
    pub(super) posts: Vec<Post>,
    pub(super) revealed: usize,
    // Only the prefix has been confirmed in this refresh. Keep the rest while offline.
    fresh: usize,
    page: u32,
    loading: bool,
    end: bool,
    error: Option<&'static str>,
    retry: u32,
    preference_error: Option<&'static str>,
    #[cfg(not(lumus_mobile))]
    undo: Option<Undo>,
    pub(super) failed_link: Option<String>,
    all: bool,
    saved_only: bool,
    saved: Vec<Post>,
    ignored: std::collections::BTreeSet<String>,
    topic: Option<&'static str>,
    pub(super) year: Option<i32>,
    generation: u64,
    detecting: bool,
    checked: bool,
}

impl State {
    pub(super) fn new(preview: bool) -> Self {
        if preview {
            return Self::default();
        }
        let saved = fs::read(platform::data_dir().join("news-saved.json"))
            .map_or_else(|_| vec![], |b| unpack(&b));
        Self {
            saved,
            ignored: ignored(),
            ..Self::default()
        }
    }
    pub(super) fn samples(today: NaiveDate) -> Self {
        let posts = [
            "Đăng ký học phần học kỳ 2",
            "Thông báo xét học bổng khuyến khích học tập",
            "Kế hoạch xét tốt nghiệp",
            "Cập nhật bảo hiểm y tế sinh viên",
            "Workshop kỹ năng thuyết trình",
        ]
        .into_iter()
        .enumerate()
        .map(|(i, title)| {
            let words = words(title);
            Post {
                title: title.into(),
                link: format!("preview-{i}"),
                date: today - chrono::Days::new(i as u64),
                topic: topic(&words),
                words,
                tags: String::new(),
                body: String::new(),
                source: match i {
                    0 => "Hạn đăng ký đến 17h00 ngày 22/12/2026.".into(),
                    1 => "Hạn nộp hồ sơ ngày 25/12/2026.".into(),
                    2 => "Hạn nộp đơn 20/12/2026. Hạn bổ sung hồ sơ 28/12/2026.".into(),
                    _ => String::new(),
                },
                files: String::new(),
                fetched: 0,
            }
        })
        .collect();
        Self {
            posts,
            end: true,
            ..Self::default()
        }
    }

    pub(super) fn invalidate_profile(&mut self) {
        self.generation += 1;
        self.year = None;
        self.detecting = false;
        self.checked = false;
    }
}

#[cfg(not(lumus_mobile))]
impl App {
    pub(super) fn start_news(&mut self) -> Task<Msg> {
        if self.section != NEWS || self.page != Page::Agenda || !self.ready() || self.preview {
            return Task::none();
        }
        if self.news.page == 0 && self.news.error.is_none() && !self.news.loading {
            if let Ok(bytes) = fs::read(cache_path()) {
                self.news.posts = unpack(&bytes);
            }
            return self.news_action(Action::Fetch(1));
        }
        let intake = if self.news.checked {
            Task::none()
        } else {
            self.detect_intake()
        };
        // A sparse topic may need older pages. Typing a search should never scan the archive.
        let state = &self.news;
        if !state.saved_only
            && state.page >= INITIAL_PAGES
            && !state.loading
            && !state.end
            && state.error.is_none()
            && self.query.trim().is_empty()
            && self.news_rows().room_for_more
        {
            return Task::batch([intake, self.news_action(Action::Fetch(state.page + 1))]);
        }
        intake
    }

    pub(super) fn detect_intake(&mut self) -> Task<Msg> {
        let sites = crate::synced_sites(&self.studies, &self.off);
        let state = &mut self.news;
        state.checked = true;
        if sites.is_empty() || state.detecting || self.preview {
            return Task::none();
        }
        state.detecting = true;
        let generation = state.generation;
        worker(
            move || detect(sites),
            move |result| Msg::News(Action::Intake(generation, result)),
        )
    }

    pub(super) fn news_action(&mut self, action: Action) -> Task<Msg> {
        let visible = self.section == NEWS && self.page == Page::Agenda;
        let before = (visible && matches!(action, Action::Loaded(_, Ok(_))))
            .then(|| self.news_rows().posts.len());
        let state = &mut self.news;
        match action {
            Action::Remind(link) => {
                if let Some(post) = state
                    .posts
                    .iter()
                    .chain(&state.saved)
                    .find(|p| p.link == link)
                {
                    let title = post.title.clone();
                    let hints = personal::deadlines(&title, &post.source, self.now);
                    let url = if self.preview { String::new() } else { link };
                    return self.remind_news(title, url, hints);
                }
                return Task::none();
            }
            Action::Sample(title) => {
                let copy = "Đây là tin minh hoạ. Khi bạn dùng tài khoản thật, chọn một tin để mở bài gốc trên trang trường.";
                return self.capture(Overlay::Reader((
                    0,
                    "Tin trường (dữ liệu mẫu)".into(),
                    title,
                    String::new(),
                    copy.into(),
                )));
            }
            Action::More { shown, fetch } => {
                state.revealed = shown;
                if fetch {
                    let next = state.page + 1;
                    return self.news_action(Action::Fetch(next));
                }
                self.animate(Change::Rows(shown));
                return self.start_news();
            }
            Action::Fetch(page) => {
                if state.loading || self.preview {
                    return Task::none();
                }
                if page == 1 {
                    state.revealed = 0;
                }
                state.loading = true;
                state.failed_link = None;
                state.error = None;
                state.preference_error = None;
                state.undo = None;
                let load = worker(
                    move || fetch(page),
                    move |result| Msg::News(Action::Loaded(page, result)),
                );
                return if page == 1 {
                    Task::batch([load, self.detect_intake(), top()])
                } else {
                    load
                };
            }
            Action::Loaded(page, result) => {
                state.loading = false;
                match result {
                    Err(e) => {
                        state.error = Some(e);
                        state.retry = page;
                    }
                    Ok(posts) => {
                        state.error = None;
                        if page == 1 {
                            state.fresh = 0;
                        }
                        let start = state.fresh;
                        for post in posts {
                            if let Some(i) = state.posts.iter().position(|p| p.link == post.link) {
                                if i < state.fresh {
                                    continue;
                                }
                                state.posts.remove(i);
                            }
                            state.posts.insert(state.fresh, post);
                            state.fresh += 1;
                        }
                        state.end = state.fresh == start;
                        state.page = page;
                        if state.end || page == INITIAL_PAGES {
                            state.posts.truncate(state.fresh);
                        }
                    }
                }
                if let Some(first) = before
                    && self.news_rows().posts.len() > first
                {
                    self.animate(Change::Rows(first));
                }
                let state = &self.news;
                if state.error.is_none() && page < INITIAL_PAGES && !state.end && !self.preview {
                    return self.news_action(Action::Fetch(page + 1));
                }
                // Replace the snapshot only after the initial batch. Keep a good copy on failure.
                if !self.preview
                    && page <= INITIAL_PAGES
                    && (state.error.is_none() || (state.fresh > 0 && !cache_path().exists()))
                    && (fs::create_dir_all(platform::data_dir()).is_err()
                        || reminders::save(&cache_path(), &pack(&state.posts)).is_err())
                {
                    eprintln!("Không lưu được tin trường.");
                }
                return self.start_news();
            }
            Action::Intake(generation, result) => {
                if generation == state.generation {
                    state.detecting = false;
                    // A failed check keeps the year already known.
                    let before = state.year;
                    state.year = result.ok().flatten().or(before);
                    if state.year != before {
                        return Task::batch([
                            self.start_news(),
                            self.fetch_school(school::Kind::Curriculum),
                        ]);
                    }
                    return self.start_news();
                }
                return Task::none();
            }
            Action::Saved if state.saved_only => return Task::none(),
            Action::Saved => {
                state.saved_only = true;
                state.preference_error = None;
                state.undo = None;
            }
            Action::Bookmark(link) => {
                let mut saved = state.saved.clone();
                let removed = if let Some(idx) = saved.iter().position(|p| p.link == link) {
                    Some((idx, saved.remove(idx)))
                } else if let Some(post) = state.posts.iter().find(|p| p.link == link) {
                    if saved.len() >= CACHE_LIMIT {
                        state.preference_error =
                            Some("Đã lưu 30 tin. Bỏ lưu một tin trước khi thêm.");
                        return Task::none();
                    }
                    saved.insert(0, post.clone());
                    None
                } else {
                    None
                };
                if !self.preview
                    && reminders::save(&platform::data_dir().join("news-saved.json"), &pack(&saved))
                        .is_err()
                {
                    state.preference_error = Some("Chưa lưu được tin này. Thử lại.");
                    return Task::none();
                }
                state.preference_error = None;
                state.undo = removed.map(|(idx, post)| Undo::Bookmark(idx, post));
                state.saved = saved;
                return Task::none();
            }
            Action::Ignore(link) => {
                let mut hidden = state.ignored.clone();
                let hid = !hidden.remove(&link);
                if hid {
                    hidden.insert(link.clone());
                }
                if !self.preview
                    && reminders::save(
                        &platform::data_dir().join("news-ignored.json"),
                        &serde_json::to_vec(&hidden).unwrap(),
                    )
                    .is_err()
                {
                    state.preference_error = Some("Chưa lưu được lựa chọn của bạn. Thử lại.");
                    return Task::none();
                }
                state.preference_error = None;
                state.undo = hid.then_some(Undo::Ignore(link));
                state.ignored = hidden;
                return Task::none();
            }
            Action::Undo => {
                let Some(undo) = state.undo.take() else {
                    return Task::none();
                };
                match undo {
                    Undo::Bookmark(idx, post) => {
                        let mut saved = state.saved.clone();
                        if !saved.iter().any(|p| p.link == post.link) {
                            if saved.len() >= CACHE_LIMIT {
                                state.preference_error =
                                    Some("Đã lưu 30 tin. Bỏ lưu một tin trước khi thêm.");
                                return Task::none();
                            }
                            saved.insert(idx.min(saved.len()), post);
                        }
                        if !self.preview
                            && reminders::save(
                                &platform::data_dir().join("news-saved.json"),
                                &pack(&saved),
                            )
                            .is_err()
                        {
                            state.preference_error = Some("Chưa lưu được tin này. Thử lại.");
                            return Task::none();
                        }
                        state.preference_error = None;
                        state.saved = saved;
                    }
                    Undo::Ignore(link) => {
                        let mut hidden = state.ignored.clone();
                        hidden.remove(&link);
                        if !self.preview
                            && reminders::save(
                                &platform::data_dir().join("news-ignored.json"),
                                &serde_json::to_vec(&hidden).unwrap(),
                            )
                            .is_err()
                        {
                            state.preference_error =
                                Some("Chưa lưu được lựa chọn của bạn. Thử lại.");
                            return Task::none();
                        }
                        state.preference_error = None;
                        state.ignored = hidden;
                    }
                }
                return Task::none();
            }
            Action::DismissError => {
                state.preference_error = None;
                return Task::none();
            }
            Action::Audience(all) if state.all == all && !state.saved_only => return Task::none(),
            Action::Topic(topic) if state.topic == topic => return Task::none(),
            Action::Audience(all) => {
                state.all = all;
                state.saved_only = false;
                state.preference_error = None;
                state.undo = None;
                if !all && state.topic == Some(TOPICS[2]) && too_early(state.year, self.now.date())
                {
                    state.topic = None;
                }
            }
            Action::Topic(topic) => {
                state.topic = topic;
                state.preference_error = None;
                state.undo = None;
            }
            Action::Reset => {
                state.topic = None;
                state.preference_error = None;
                state.undo = None;
                self.query.clear();
            }
        }
        state.revealed = 0;
        self.animate(Change::Rows(0));
        Task::batch([top(), self.start_news()])
    }

    fn news_rows(&self) -> NewsPage<'_> {
        use iced::advanced::text::{self, Paragraph};
        let state = &self.news;
        let query = words(&self.query);
        let mut posts: Vec<_> = (if state.saved_only {
            &state.saved
        } else {
            &state.posts
        })
        .iter()
        .filter(|post| state.topic.is_none_or(|t| post.topic == t) && post.matches(&query))
        .filter_map(|post| {
            let why = if state.ignored.contains(&post.link) {
                Some("Không quan tâm")
            } else {
                post.hidden(&self.studies, state.year)
            };
            (state.saved_only || state.all || why.is_none()).then_some((post, why))
        })
        .collect();
        if !query.is_empty() {
            posts.sort_by_key(|(p, _)| std::cmp::Reverse(p.relevance(&query)));
        }
        let total = posts.len();
        let featured = posts.iter().position(|(_, reason)| reason.is_none());
        let start = state.revealed.min(total);
        // Leave room for the heading, both filter rows, divider and the More button.
        let line = |size: f32| text::LineHeight::default().to_absolute(size.into()).0;
        let button = line(14.) + 16.;
        let mut room = self.height - HEADER - self.book_top() - button - 8.;
        if start == 0 {
            let heading = if self.width < 850. { button } else { line(28.) }.max(48.);
            room -= heading + 2. * button + 1. + 4. * 8.;
            if state.error.is_some() && (!posts.is_empty() || state.loading) {
                room -= 24. + line(14.) + 8.;
            }
            if state.preference_error.is_some() {
                room -= 24. + line(14.) + 8.;
            }
            if state.undo.is_some() {
                room -= button + 8.;
            }
        }
        let width = (self.width - 2. * (f32::from(self.pad()) - 4.)).min(LIST_WIDTH);
        let title_width = width - (2 * ENTRY_PAD + DATE_WIDTH + 2 * ENTRY_GAP + ARROW + 114) as f32;
        let row_padding = 2. * 8. + 2. * 8. + 1.;
        let date_height = line(22.) + line(12.);
        let mut shown = start;
        for (post, _) in &posts[start..] {
            // Match the title's font, wrapping, padding, arrow and gap below.
            let title = <iced::Renderer as text::Renderer>::Paragraph::with_text(text::Text {
                content: &post.title,
                bounds: Size::new(title_width.max(1.), f32::INFINITY),
                size: 16.into(),
                font: if featured == Some(shown) { BOLD } else { FONT },
                line_height: Default::default(),
                align_x: Default::default(),
                align_y: iced::alignment::Vertical::Top,
                shaping: Default::default(),
                wrapping: text::Wrapping::WordOrGlyph,
            });
            let mut content_height = title.min_height() + 20.;
            if state.failed_link.as_ref() == Some(&post.link) {
                content_height += 4. + line(14.);
            }
            room -= row_padding + date_height.max(content_height);
            if room < 0. && shown > start {
                break;
            }
            shown += 1;
        }
        posts.truncate(shown);
        NewsPage {
            posts,
            total,
            featured,
            room_for_more: shown == total && (shown == start || room >= row_padding + date_height),
        }
    }

    pub(super) fn news_list(&self, colors: Colors, t: f32) -> Column<'_, Msg> {
        let p = colors.entrance(stage(t, 0));
        let state = &self.news;
        let NewsPage {
            posts,
            total,
            featured,
            ..
        } = self.news_rows();
        let shown = posts.len();
        let small = self.width < 850.;
        let filter = |name: &'static str, on: bool, action| {
            let room = label(name, 14, CLEAR).font(BOLD);
            let words = label(name, 14, if on { p.blue } else { p.muted }).font(if on {
                BOLD
            } else {
                FONT
            });
            let mut c = p;
            if !on {
                c.hover = c.hover.scale_alpha(0.55);
            }
            c.btn(
                stack![room, words],
                Msg::News(action),
                if on { p.tint } else { CLEAR },
            )
            .padding([8, if small { 6 } else { 10 }])
        };
        let refresh: Option<El> = if state.saved_only {
            None
        } else if self.preview {
            Some(label("Dữ liệu mẫu", 14, p.muted).into())
        } else if state.loading {
            Some(label("Đang tải…", 14, p.muted).into())
        } else {
            let action = if state.error.is_some() {
                "Thử lại"
            } else {
                "Làm mới"
            };
            Some(
                p.btn(
                    row![icon("refresh", 14, p.blue), label(action, 14, p.blue)]
                        .align_y(Center)
                        .spacing(6),
                    Msg::News(Action::Fetch(if state.error.is_some() {
                        state.retry.max(1)
                    } else {
                        1
                    })),
                    CLEAR,
                )
                .into(),
            )
        };
        let mut title = row![
            label("Tin trường", if small { 22 } else { 28 }, p.ink).font(BOLD),
            label(
                if shown < total {
                    format!("{shown}/{total} tin")
                } else {
                    format!("{total} tin")
                },
                14,
                p.muted
            ),
            gap(),
        ]
        .spacing(10)
        .align_y(Center);
        if let Some(refresh) = refresh {
            title = title.push(refresh);
        }
        let year = if state.detecting {
            "Đang xác định khoá…".into()
        } else {
            state
                .year
                .map_or_else(|| "Chưa lọc theo khoá".into(), |y| format!("Khoá {y}"))
        };
        let audience_pills = row![
            filter(
                "Dành cho bạn",
                !state.all && !state.saved_only,
                Action::Audience(false)
            ),
            filter(
                "Tất cả",
                state.all && !state.saved_only,
                Action::Audience(true)
            ),
            filter("Đã lưu", state.saved_only, Action::Saved),
        ]
        .align_y(Center)
        .spacing(4)
        .wrap()
        .vertical_spacing(4);
        let audience = row![
            container(audience_pills).width(Fill),
            (!state.all && !state.saved_only).then(|| label(year, 12, p.muted))
        ]
        .align_y(Center)
        .spacing(8);
        let mut topics = row![filter(
            "Mọi chủ đề",
            state.topic.is_none(),
            Action::Topic(None)
        )]
        .spacing(4);
        // Graduation news means nothing before the final year, so its topic is not offered.
        let early = !state.all && !state.saved_only && too_early(state.year, self.now.date());
        for topic in TOPICS {
            if early && topic == TOPICS[2] {
                continue;
            }
            topics = topics.push(filter(
                topic,
                state.topic == Some(topic),
                Action::Topic(Some(topic)),
            ));
        }
        let mut list = column![
            container(title).center_y(48),
            audience,
            topics.wrap().vertical_spacing(4),
            line(p.line)
        ]
        .width(Fill)
        .max_width(LIST_WIDTH)
        .spacing(8);
        if let Some(error) = state.preference_error {
            let amber = self.amber().scale_alpha(p.ink.a);
            let wash = self.amber_wash().scale_alpha(p.ink.a);
            let edge = amber.scale_alpha(0.32);
            list = list.push(
                container(
                    row![
                        icon("alert", 16, amber),
                        label(error, 14, p.ink).width(Fill),
                        p.text_action(label("Đóng", 13, p.muted), Msg::News(Action::DismissError))
                    ]
                    .align_y(Center)
                    .spacing(8),
                )
                .padding([8, 12])
                .width(Fill)
                .style(move |_| panel(wash, 12).border(border::rounded(12).width(1).color(edge))),
            );
        }
        if let Some(undo) = &state.undo {
            let text = match undo {
                Undo::Bookmark(..) => "Đã bỏ lưu tin",
                Undo::Ignore(_) => "Đã ẩn tin khỏi Dành cho bạn",
            };
            list = list.push(
                container(
                    row![
                        label(text, 14, p.ink).width(Fill),
                        p.btn(
                            label("Hoàn tác", 14, p.blue).font(BOLD),
                            Msg::News(Action::Undo),
                            p.tint,
                        )
                    ]
                    .align_y(Center)
                    .spacing(8),
                )
                .padding([8, 12])
                .width(Fill)
                .style(move |_| p.surface(12)),
            );
        }
        if let Some(error) = state.error
            && (!posts.is_empty() || state.loading)
        {
            let message = if !state.posts.is_empty() && state.retry <= INITIAL_PAGES {
                "Không cập nhật được tin mới. Đang hiện các tin đã tải trước đó."
            } else {
                error
            };
            list = list.push(self.notice(p, message));
        }
        if posts.is_empty() && state.loading {
            list = list.push(self.skeleton(p));
        } else if posts.is_empty()
            && let Some(error) = state.error
        {
            let p = colors.entrance(self.row_alpha(t, 0));
            list = list.push(self.state_block(
                p,
                "news",
                error,
                Some("Kiểm tra kết nối rồi thử tải lại.".into()),
                Some(row![p.btn(
                    label("Thử lại", 14, p.blue).font(BOLD),
                    Msg::News(Action::Fetch(state.retry.max(1))),
                    p.next,
                )]),
            ));
        } else if posts.is_empty() {
            let p = colors.entrance(self.row_alpha(t, 0));
            let (message, desc, action) = if state.topic.is_some() || !self.query.trim().is_empty()
            {
                (
                    "Không có tin phù hợp",
                    None,
                    Some(("Xoá bộ lọc", Action::Reset)),
                )
            } else if state.saved_only {
                (
                    "Chưa có tin đã lưu",
                    Some("Bấm biểu tượng đánh dấu ở một tin để lưu lại đây.".into()),
                    Some(("Xem tin trường", Action::Audience(false))),
                )
            } else if !state.all && !state.posts.is_empty() {
                (
                    "Các tin đã tải dành cho nhóm khác",
                    None,
                    Some(("Xem tất cả", Action::Audience(true))),
                )
            } else {
                ("Chưa có tin trường", None, None)
            };
            list = list.push(self.state_block(
                p,
                "news",
                message,
                desc,
                action.map(|(name, a)| row![p.btn(label(name, 14, p.blue), Msg::News(a), p.next)]),
            ));
        }
        for (i, (post, reason)) in posts.into_iter().enumerate() {
            let alpha = self.row_alpha(t, i);
            let p = colors.fade(alpha);
            let latest = featured == Some(i);
            let accent = if latest { p.blue } else { p.muted };
            let month = if post.date.year() == self.now.year() {
                format!("Thg {}", post.date.month())
            } else {
                post.date.format("%m/%Y").to_string()
            };
            let weight = if latest { BOLD } else { FONT };
            let title_color = if reason.is_some() { p.muted } else { p.ink };
            let date = column![
                label(post.date.format("%d").to_string(), 22, accent).font(weight),
                label(month, 12, accent)
            ]
            .align_x(Center)
            .width(DATE_WIDTH);
            let mut content = column![label(&post.title, 16, title_color).font(weight).width(Fill)]
                .width(Fill)
                .spacing(4);
            if state.failed_link.as_ref() == Some(&post.link) {
                content = content.push(label(
                    "Không mở được trình duyệt. Bấm vào bài để thử lại.",
                    14,
                    p.danger,
                ));
            }
            let mut meta = row![
                icon(post.topic_icon(), 14, accent),
                label(post.topic, 12, accent)
            ]
            .spacing(6)
            .align_y(Center);
            if let Some(why) = reason {
                meta = meta.push(label(format!("({why})"), 12, p.muted));
            } else if let Some(why) = post.reason(&self.studies, state.year) {
                meta = meta.push(label(format!("({why})"), 12, p.muted));
            }
            let row = row![
                date,
                content.push(meta.wrap().vertical_spacing(2)),
                icon("open", ARROW, accent)
            ]
            .spacing(ENTRY_GAP)
            .align_y(Center);
            // Move only newly revealed stories without shifting the rows below.
            let entry = p
                .rounded_btn(
                    row,
                    if self.preview {
                        Msg::News(Action::Sample(post.title.clone()))
                    } else {
                        Msg::Open(post.link.clone())
                    },
                    if latest { p.next } else { CLEAR },
                    12,
                )
                .width(Fill)
                .padding(row_padding(8., ENTRY_PAD as f32, alpha));
            let divider = container(line(p.line))
                .padding(padding::left(ENTRY_PAD + DATE_WIDTH + ENTRY_GAP).right(ENTRY_PAD));
            let saved = state.saved.iter().any(|s| s.link == post.link);
            let hidden = state.ignored.contains(&post.link);
            let action = |name, hint, on: bool, msg| {
                p.tip(
                    p.btn(
                        container(icon(name, 16, if on { p.blue } else { p.muted })).center(34),
                        msg,
                        if on { p.tint } else { CLEAR },
                    )
                    .padding(0),
                    hint,
                )
            };
            let mut actions = row![
                action(
                    "bookmark",
                    if saved { "Bỏ lưu" } else { "Lưu tin" },
                    saved,
                    Msg::News(Action::Bookmark(post.link.clone()))
                ),
                action(
                    "bell",
                    "Nhắc tôi",
                    false,
                    Msg::News(Action::Remind(post.link.clone()))
                ),
            ]
            .spacing(3);
            if !state.saved_only {
                actions = actions.push(action(
                    if hidden { "eye" } else { "minus" },
                    if hidden {
                        "Hiện lại"
                    } else {
                        "Không quan tâm"
                    },
                    false,
                    Msg::News(Action::Ignore(post.link.clone())),
                ));
            }
            list = list.push(row![entry, actions].align_y(Center).spacing(6));
            if i + 1 < shown {
                list = list.push(divider);
            }
        }
        let fetch = shown == total;
        if !fetch || (!state.saved_only && state.page > 0 && !state.end) {
            let busy = fetch && state.loading;
            let next = Msg::News(Action::More { shown, fetch });
            let more = p
                .btn(
                    label(
                        if busy {
                            "Đang tải…"
                        } else if fetch {
                            "Xem tin cũ hơn"
                        } else {
                            "Xem thêm"
                        },
                        14,
                        if busy { p.muted } else { p.blue },
                    ),
                    next.clone(),
                    p.next,
                )
                .on_press_maybe((!busy).then_some(next));
            list = list.push(container(more).center_x(Fill));
        }
        list
    }
}

fn wanted(
    post: &Post,
    p: &crate::alerts::Preferences,
    studies: &Studies,
    year: Option<i32>,
) -> bool {
    use crate::alerts::Flag::*;
    if !p.has(Enabled) || !p.has(News) {
        return false;
    }
    if p.keywords
        .split([',', ';'])
        .map(words)
        .any(|k| !k.is_empty() && post.matches(&k))
    {
        return true;
    }
    if !p.has(AllStudents) && post.hidden(studies, year).is_some() {
        return false;
    }
    if post.topic == TOPICS[1] {
        let has = |k: &str| post.tags.contains(k);
        return (p.has(Scholarship) && (has("hoc bong") || has("hbkk") || has("scholarship")))
            || (p.has(Fees) && (has("hoc phi") || has("tin dung")));
    }
    p.has(match post.topic {
        t if t == TOPICS[0] => Academic,
        t if t == TOPICS[2] => Graduation,
        t if t == TOPICS[3] => Admin,
        t if t == TOPICS[4] => Events,
        _ => General,
    })
}

pub(crate) fn alerts(
    studies: &Studies,
    sites: &[Site],
    p: &crate::alerts::Preferences,
    quiet: bool,
    pending: &mut reminders::Pending,
) -> Result<()> {
    use crate::alerts::Flag::*;
    let path = platform::data_dir().join("news-alerts.json");
    if !p.has(Enabled) || !p.has(News) {
        if path.exists() {
            pending.store(path, &())?;
        }
        return Ok(());
    }
    let now = Local::now().timestamp();
    let previous: Option<(i64, Vec<String>)> = fs::read(&path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok());
    if previous
        .as_ref()
        .is_some_and(|(at, _)| (0..1800).contains(&(now - at)))
    {
        return Ok(());
    }
    let mut posts = fetch(1)?;
    if posts.is_empty() {
        return Ok(());
    }
    let mut unique = std::collections::BTreeSet::new();
    posts.retain(|post| unique.insert(post.link.clone()));
    if reminders::save(&platform::data_dir().join("news-front.json"), &pack(&posts)).is_err() {
        eprintln!("Không lưu được nội dung tin trường.");
    }
    let mut links: Vec<_> = posts.iter().map(|post| post.link.clone()).collect();
    if let Some((_, seen)) = previous {
        let new: Vec<_> = posts
            .iter()
            .filter(|post| !seen.contains(&post.link))
            .collect();
        let year = if !new.is_empty() && !p.has(AllStudents) {
            detect(sites.to_vec()).ok().flatten().or_else(saved_intake)
        } else {
            None
        };
        let hidden = ignored();
        for post in new
            .into_iter()
            .rev()
            .filter(|post| !hidden.contains(&post.link) && wanted(post, p, studies, year))
        {
            pending.queue(
                (
                    now,
                    "Tin trường".into(),
                    format!(
                        "{}\n{} · {}",
                        post.title,
                        post.topic,
                        post.date.format("%d/%m/%Y")
                    ),
                    post.link.clone(),
                    "Mở bài gốc để xem nội dung và tệp đính kèm.".into(),
                ),
                quiet,
            );
        }
        for link in seen {
            if !links.contains(&link) {
                links.push(link);
            }
        }
        links.truncate(CACHE_LIMIT);
    }
    pending.store(path, &(now, links))
}

#[cfg(all(test, not(lumus_mobile)))]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"<rss><channel><item>
        <title>FIT &amp; HCMUS</title>
        <link>https://hcmus.edu.vn/tin/</link>
        <pubDate>Fri, 11 Dec 2026 08:28:10 +0000</pubDate>
        <category><![CDATA[Học bổng]]></category>
    </item></channel></rss>"#;

    #[test]
    fn optional_pdf_reader_can_extract_text() {
        let path = std::path::Path::new("/usr/bin/pdftotext");
        if !path.is_file() {
            return;
        }
        let data=b"%PDF-1.4\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj\n3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800] /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >> endobj\n4 0 obj << /Length 44 >> stream\nBT /F1 15 Tf 40 700 Td (Hoc bong) Tj ET\nendstream\nendobj\n5 0 obj << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> endobj\ntrailer << /Root 1 0 R /Size 6 >>\n%%EOF\n";
        let program = std::process::Command::new(path);
        assert_eq!(
            pdf_text(data.to_vec(), program).as_deref(),
            Some("hoc bong")
        );
    }
    #[test]
    fn demo_bookmarks_are_independent() {
        let mut app = App::new(true).0;
        app.news = State::samples(app.now.date());
        let link = app.news.posts[0].link.clone();
        let _ = app.news_action(Action::Bookmark(link.clone()));
        assert_eq!(app.news.posts.iter().filter(|p| p.link == link).count(), 1);
        let _ = app.news_action(Action::Ignore(link));
        assert_eq!(app.news_rows().total, 4);
    }
    #[test]
    fn only_direct_school_pdfs_are_eligible() {
        let url = "https://hcmus.edu.vn/wp-content/uploads/abc.pdf";
        let html =
            format!(r#"<a href="https://other.com/file.pdf">ignore</a><a href="{url}">ok</a>"#);
        assert_eq!(pdf_link(&html).as_deref(), Some(url));
        assert!(
            pdf_link(&html.replace("https://hcmus.edu.vn", "https://hcmus.edu.vn.example.org"))
                .is_none()
        );
    }
    #[test]
    fn cached_text_drives_topics_keywords_and_ranking() {
        let mut body = parse(&SAMPLE.replace("Học bổng", "Khác"))
            .unwrap()
            .remove(0);
        body.body = "hoc bong dac biet k2024".into();
        let mut cached = unpack(&pack(&[body])).remove(0);
        cached.tags = cached.words.clone();
        cached.classify();
        assert_eq!(cached.topic, TOPICS[1]);
        let mut prefs = crate::alerts::Preferences::default();
        prefs.flags.remove(&crate::alerts::Flag::Scholarship);
        prefs.keywords = "k2024 dac biet".into();
        assert!(wanted(&cached, &prefs, &Studies::default(), None));
        let mut app = App::new(true).0;
        let exact = parse(&SAMPLE.replace("FIT", "K2024").replace("/tin/", "/other/"))
            .unwrap()
            .remove(0);
        let link = exact.link.clone();
        app.news.posts = vec![cached, exact];
        app.query = "k2024".into();
        assert_eq!(app.news_rows().posts[0].0.link, link);
        let _ = app.news_action(Action::Bookmark(link.clone()));
        let _ = app.news_action(Action::Ignore(link.clone()));
        assert_eq!(app.news_rows().total, 1);
        let _ = app.news_action(Action::Saved);
        assert_eq!(app.news_rows().posts[0].0.link, link);
    }
    #[test]
    fn topic_and_keyword_rules_respect_group_and_master_switches() {
        use crate::alerts::{Flag::*, Preferences};
        let mut prefs = Preferences::default();
        prefs.flags.remove(&Scholarship);
        let studies = Studies::default();
        let post = parse(SAMPLE).unwrap().remove(0);
        assert!(!wanted(&post, &prefs, &studies, None));
        let fees = parse(&SAMPLE.replace("Học bổng", "Học phí"))
            .unwrap()
            .remove(0);
        assert!(wanted(&fees, &prefs, &studies, None));
        prefs.keywords = " ,toeic, fit ".into();
        assert!(wanted(&post, &prefs, &studies, None));
        prefs.flags.remove(&News);
        assert!(!wanted(&post, &prefs, &studies, None));
        prefs.flags.insert(News);
        prefs.flags.remove(&Enabled);
        assert!(!wanted(&post, &prefs, &studies, None));
    }
    #[test]
    fn only_school_posts_with_valid_dates() {
        let items = parse(SAMPLE).unwrap();
        assert_eq!(items[0].title, "FIT & HCMUS");
        assert_eq!(items[0].topic, "Học phí & học bổng");
        for bad in [
            "http://hcmus.edu.vn",
            "https://hcmus.edu.vn.example.org",
            "https://me@hcmus.edu.vn",
            "file:///etc",
        ] {
            assert!(parse(&SAMPLE.replace("https://hcmus.edu.vn", bad)).is_err());
        }
        assert!(parse(&SAMPLE.replace("Dec", "???")).is_err());
        assert!(parse("<html/>").is_err());
        assert!(parse("<rss><channel/></rss>").unwrap().is_empty());
    }

    #[test]
    fn student_id_only() {
        use serde_json::json;
        assert_eq!(intake(&json!({"userid":24123456})), None);
        assert_eq!(intake(&json!({"username":"24123456"})), Some(2024));
        assert_eq!(
            intake(&json!({"username":"2412345600@student.hcmus.edu.vn"})),
            Some(2024)
        );
        assert_eq!(
            intake(&json!({"userfullname":"Nguyễn Văn A (24123456)"})),
            Some(2024)
        );
        assert_eq!(intake(&json!({"username":"24123456@example.org"})), None);
    }

    #[test]
    fn keep_shared_and_uncertain_notices() {
        let studies = Studies {
            faculty: Some(FACULTIES[0]),
            program: Some(TALENT),
            major: None,
        };
        let reason = |title: &str, year| {
            let mut post = parse(SAMPLE).unwrap().remove(0);
            post.words = words(title);
            post.hidden(&studies, year)
        };
        for title in [
            "Chương trình đại trà",
            "Học bổng (CT Chuẩn) và (CT Đề án)",
            "Học phí HK1/2025-2026",
            "Sinh viên khóa tuyển 2025 trở về trước",
            "Khóa 2023–2025",
            "Khóa 2025, 2026 và môn chung khóa 2024",
            "Khoa Hóa học, Công nghệ Thông tin",
            "Chuẩn ngoại ngữ đầu ra",
            "Bộ Khoa học và Công nghệ",
        ] {
            assert_eq!(reason(title, Some(2024)), None, "{title}");
        }
        assert_eq!(reason("Lịch học khóa 2025", None), None);
        assert_eq!(reason("Lịch học khóa 2025", Some(2024)), Some("Khóa khác"));
        assert_eq!(
            reason("Nộp học phí CLC, TCTA và Việt – Pháp", Some(2024)),
            Some("Chương trình khác")
        );
        assert_eq!(reason("Khoa Hóa học", None), Some("Khoa khác"));
        assert_eq!(reason("Học bổng sau đại học", None), Some("Sau đại học"));
    }

    #[test]
    fn an_article_is_searchable_by_its_text_and_its_file_names() {
        let html = r#"<head><a href="/x.pdf">ignored: before the article</a></head>
            <div class="entry-content"><p>Sinh viên nộp <b>đơn xin</b> hoãn thi &amp; phúc khảo.</p>
            <a href="https://hcmus.edu.vn/wp-content/uploads/2026/12/Danh-sach-K2024_CNTT%20final.pdf?x=1">Tải về</a>
            <a href="https://hcmus.edu.vn/lien-he/">Liên hệ</a></div></article><footer>bình luận</footer>"#;
        let (files, body) = article_words(html);
        assert_eq!(files, "danh sach k2024 cntt final pdf");
        assert!(body.starts_with("danh sach k2024 cntt final pdf"), "{body}");
        assert!(body.contains("don xin hoan thi"));
        assert!(body.contains("phuc khao"));
        assert!(!body.contains("ignored") && !body.contains("binh luan"));
        assert!(!body.contains("lien he lien he"));
        let tail = r#"<div class="entry-content"><p>Nội dung</p><div class="post-views">Views: 30</div></div><footer>Thẻ: Phòng Đào tạo</footer></article>"#;
        assert_eq!(article_words(tail).1, "noi dung");
        let long = format!("{}<p>{}</p>", "entry-content", "chu ".repeat(5000));
        assert!(article_words(&long).1.chars().count() <= BODY_LIMIT);
    }

    #[test]
    fn file_names_say_which_cohort_a_post_is_for() {
        let studies = Studies {
            faculty: Some(FACULTIES[0]),
            program: None,
            major: None,
        };
        let reason = |files: &str, year| {
            let mut post = parse(SAMPLE).unwrap().remove(0);
            post.words = words("Danh sách sinh viên");
            post.files = words(files);
            post.hidden(&studies, year)
        };
        assert_eq!(
            cohorts("ds k2024 cntt k 2025 khoa2026 khoa 2027 k24"),
            "ds khoa 2024 cntt khoa 2025 khoa 2026 khoa 2027 k24"
        );
        assert_eq!(reason("Danh-sach-K2022.pdf", Some(2024)), Some("Khóa khác"));
        assert_eq!(reason("Danh-sach-K2024.pdf", Some(2024)), None);
        assert_eq!(reason("DS_K.2024_CNTT.xlsx", Some(2024)), None);
        assert_eq!(reason("K2023.pdf K2025.pdf", Some(2024)), Some("Khóa khác"));
        assert_eq!(reason("K2023.pdf K2024.pdf", Some(2024)), None);
        assert_eq!(reason("DS_K2023-2025.pdf", Some(2024)), None);
        assert_eq!(reason("Danh-sach-K2022.pdf", None), None);
        assert_eq!(reason("Mau-don.docx", Some(2024)), None);
    }

    #[test]
    fn attachments_name_the_program_and_graduation_waits_for_year_four() {
        let studies = Studies {
            faculty: Some(FACULTIES[0]),
            program: Some(TALENT),
            major: None,
        };
        let post = |title: &str, files: &str| {
            let mut post = parse(SAMPLE).unwrap().remove(0);
            post.words = words(title);
            post.files = words(files);
            post
        };
        let fees = "Muc-thu-hoc-phi-CTVP.pdf Muc-thu-hoc-phi-CTTT.pdf Muc-thu-hoc-phi-CT-CLCAO.pdf";
        let all = "Mức thu học phí các chương trình năm học 2026-2027";
        assert_eq!(
            post(all, fees).hidden(&studies, None),
            Some("Chương trình khác")
        );
        let with_ours = format!("{fees} Muc-thu-hoc-phi-dai-tra.pdf");
        assert_eq!(post(all, &with_ours).hidden(&studies, None), None);
        assert_eq!(post(all, "").hidden(&studies, None), None);
        // The title outranks a file named after one program.
        assert_eq!(post("Học phí đại trà", fees).hidden(&studies, None), None);

        let mut graduation = post("Nộp đơn xét hoàn tất chương trình", "");
        graduation.topic = "Tốt nghiệp";
        graduation.date = NaiveDate::from_ymd_opt(2026, 12, 7).unwrap();
        assert_eq!(
            graduation.hidden(&studies, Some(2024)),
            Some("Chưa tới năm cuối")
        );
        assert_eq!(graduation.hidden(&studies, Some(2023)), None);
        assert_eq!(graduation.hidden(&studies, None), None);
        graduation.date = NaiveDate::from_ymd_opt(2026, 8, 31).unwrap();
        assert_eq!(
            graduation.hidden(&studies, Some(2023)),
            Some("Chưa tới năm cuối")
        );

        // Freshman news stays until the August after the intake.
        let mut freshman = post("Hướng dẫn cho tân sinh viên", "");
        freshman.date = NaiveDate::from_ymd_opt(2025, 7, 20).unwrap();
        assert_eq!(freshman.hidden(&studies, Some(2024)), None);
        freshman.date = NaiveDate::from_ymd_opt(2025, 9, 5).unwrap();
        assert_eq!(freshman.hidden(&studies, Some(2024)), Some("Tân sinh viên"));
        assert_eq!(freshman.hidden(&studies, Some(2025)), None);
    }

    #[test]
    fn the_cache_keeps_the_body_and_still_reads_the_old_four_columns() {
        let mut posts = parse(SAMPLE).unwrap();
        posts[0].source = "Hạn chót 20/12/2026".into();
        assert_eq!(unpack(&pack(&posts))[0].source, posts[0].source);
        posts[0].body = "danh sach k2024".into();
        assert_eq!(unpack(&pack(&posts))[0].body, "danh sach k2024");
        let old = format!(
            r#"[["{}","{}","{}","{}"]]"#,
            posts[0].title, posts[0].link, posts[0].date, posts[0].topic
        );
        let saved = unpack(old.as_bytes());
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].body, "");
        assert!(saved[0].source.is_empty());
    }

    #[test]
    #[ignore = "reads the school site"]
    fn live_audience() {
        let studies = Studies {
            faculty: Some(FACULTIES[0]),
            program: Some(STANDARD),
            major: None,
        };
        for page in 1..=3 {
            for post in fetch(page).unwrap() {
                println!(
                    "{:?} | {} | {} | files: {}",
                    post.hidden(&studies, Some(2024)),
                    post.topic,
                    post.title.chars().take(60).collect::<String>(),
                    post.files.chars().take(70).collect::<String>()
                );
            }
        }
    }

    #[test]
    #[ignore = "reads the school site"]
    fn live_article_body() {
        let posts = fetch(1).unwrap();
        for post in posts.iter().take(5) {
            println!(
                "{} | {} | {} chars",
                post.title,
                post.topic,
                post.body.len()
            );
        }
        assert!(posts.iter().any(|p| p.body.len() > 200));
        assert!(posts.iter().any(|p| !p.source.is_empty()));
        for post in &posts {
            for hint in personal::deadlines(&post.title, &post.source, Local::now().naive_local()) {
                println!("{} {} · {}", hint.date, hint.time, hint.quote);
            }
        }
    }

    #[test]
    fn cache_restores_public_fields_and_rechecks_links() {
        let posts = parse(SAMPLE).unwrap();
        let bytes = pack(&posts);
        let saved = unpack(&bytes);
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].title, posts[0].title);
        assert_eq!(saved[0].words, posts[0].words);
        assert_eq!(saved[0].topic, posts[0].topic);
        assert_eq!(saved[0].date, posts[0].date);
        assert_eq!(saved[0].link, posts[0].link);
        assert!(unpack(&bytes[..bytes.len() / 2]).is_empty());
        let bad = String::from_utf8(bytes)
            .unwrap()
            .replace("hcmus.edu.vn", "example.org");
        assert!(unpack(bad.as_bytes()).is_empty());
    }

    #[test]
    fn refresh_keeps_cached_tail_through_failure_and_replaces_updated_titles() {
        let mut app = App::new(true).0;
        let feed = |slug: &str| parse(&SAMPLE.replace("/tin/", slug));
        app.news.posts = feed("/old/").unwrap();
        app.news.posts.extend(feed("/older/").unwrap());
        let _ = app.news_action(Action::Loaded(1, Err(NETWORK)));
        assert_eq!(app.news.posts.len(), 2);
        let _ = app.news_action(Action::Loaded(1, feed("/new/")));
        let _ = app.news_action(Action::Loaded(2, Err(NETWORK)));
        assert_eq!(app.news.posts.len(), 3);
        assert_eq!(app.news.retry, 2);
        let updated = SAMPLE.replace("/tin/", "/old/").replace("FIT", "Updated");
        let _ = app.news_action(Action::Loaded(2, parse(&updated)));
        assert!(!app.news.end);
        assert_eq!(app.news.posts[1].title, "Updated & HCMUS");
        let _ = app.news_action(Action::Loaded(3, feed("/third/")));
        assert_eq!(app.news.posts.len(), 3);
        assert!(app.news.posts[2].link.ends_with("/third/"));
        let _ = app.news_action(Action::Loaded(1, Ok(vec![])));
        assert!(app.news.posts.is_empty());
        assert!(app.news.end);
    }

    #[test]
    fn cache_discards_posts_beyond_the_latest_thirty() {
        let posts: Vec<_> = (0..40)
            .map(|i| {
                parse(&SAMPLE.replace("/tin/", &format!("/post-{i}/")))
                    .unwrap()
                    .remove(0)
            })
            .collect();
        let saved = unpack(&pack(&posts));
        assert_eq!(saved.len(), 30);
        assert_eq!(saved.last().unwrap().link, posts[29].link);
    }

    #[test]
    fn all_news_keeps_feed_order_and_highlights_only_a_relevant_post() {
        let mut app = App::new(true).0;
        app.news.all = true;
        app.news.year = Some(2024);
        app.news.posts = parse(&SAMPLE.replace("FIT", "Khóa 2025")).unwrap();
        assert_eq!(app.news_rows().featured, None);
        app.news.posts.extend(parse(SAMPLE).unwrap());
        let page = app.news_rows();
        assert_eq!(page.posts[0].1, Some("Khóa khác"));
        assert_eq!(page.featured, Some(1));
        app.news.all = false;
        assert_eq!(app.news_rows().featured, Some(0));
    }

    #[test]
    fn one_screen_at_a_time_even_offline_and_after_filtering() {
        let mut app = App::new(true).0;
        let _ = app.update(Msg::Section(NEWS));
        app.width = 640.;
        let mut posts = vec![parse(SAMPLE).unwrap().remove(0); CACHE_LIMIT];
        posts.last_mut().unwrap().title = "Thông tin đặc biệt".into();
        app.news.posts = unpack(&pack(&posts));
        app.height = 460.;
        let page = app.news_rows();
        let shown = page.posts.len();
        assert_eq!(page.total, CACHE_LIMIT);
        app.height = 820.;
        assert!(shown > 0 && shown < app.news_rows().posts.len());
        app.height = 460.;
        let _ = app.news_action(Action::More {
            shown,
            fetch: false,
        });
        assert!(app.news_rows().posts.len() > shown);
        assert_eq!(app.row_alpha(1., shown - 1), 1.);
        let _ = app.update(Msg::Frame(app.frame + Duration::from_millis(150)));
        if motion_allowed() {
            assert!(app.row_alpha(1., shown) > app.row_alpha(1., shown + 1));
        }
        assert_eq!(app.row_alpha(1., shown) < 1., motion_allowed());
        assert!(!app.news.loading);
        let _ = app.update(Msg::Search("dac biet".into()));
        assert_eq!(app.news_rows().posts[0].0.title, "Thông tin đặc biệt");
        // A word that is only in the article text or in an attached file's name still finds it.
        let special = app
            .news
            .posts
            .iter_mut()
            .find(|p| p.title == "Thông tin đặc biệt")
            .unwrap();
        special.body = "danh sach k2024 cntt pdf hoan thi".into();
        for query in [
            "k2024 cntt",
            "hoãn thi",
            "hoan  thi pdf",
            "cntt k2024",
            "đặc biệt cntt",
        ] {
            let _ = app.update(Msg::Search(query.into()));
            assert_eq!(app.news_rows().posts.len(), 1, "{query}");
            assert_eq!(app.news_rows().posts[0].0.title, "Thông tin đặc biệt");
        }
        let _ = app.update(Msg::Search(String::new()));
        assert_eq!(app.news_rows().posts.len(), shown);
        let _ = app.news_action(Action::More {
            shown,
            fetch: false,
        });
        let _ = app.news_action(Action::Topic(Some(TOPICS[1])));
        assert_eq!(app.news_rows().posts.len(), shown);
        app.news.posts[0].title = "Tiêu đề rất dài ".repeat(30);
        assert_eq!(app.news_rows().posts.len(), 1);
    }

    #[test]
    fn sparse_topics_fill_the_window_and_stop_when_the_view_changes() {
        let mut app = App::new(true).0;
        app.section = NEWS;
        app.studies.faculty = Some(FACULTIES[0]);
        app.studies.program = Some(TALENT);
        app.news.checked = true;
        app.news.page = INITIAL_PAGES;
        app.news.posts = vec![parse(SAMPLE).unwrap().remove(0); CACHE_LIMIT];
        for post in &mut app.news.posts[..3] {
            post.topic = TOPICS[0];
        }
        app.news.fresh = app.news.posts.len();
        app.preview = false;
        app.width = 1000.;
        app.height = 460.;
        let _ = app.news_action(Action::Topic(Some(TOPICS[0])));
        assert!(!app.news.loading);
        let _ = app.update(Msg::Resize(Size::new(1000., 780.)));
        assert!(app.news.loading);
        let _ = app.news_action(Action::Loaded(
            4,
            parse(&SAMPLE.replace("/tin/", "/other/")),
        ));
        assert!(app.news.loading);
        let _ = app.news_action(Action::Topic(Some(TOPICS[1])));
        let _ = app.news_action(Action::Loaded(5, parse(&SAMPLE.replace("/tin/", "/next/"))));
        assert!(!app.news.loading);
        let _ = app.news_action(Action::Topic(Some(TOPICS[0])));
        assert!(app.news.loading);
        let _ = app.news_action(Action::Loaded(6, Err(NETWORK)));
        assert!(!app.news.loading);
        assert_eq!(app.news.retry, 6);
        let _ = app.news_action(Action::Loaded(6, Ok(vec![])));
        assert!(!app.news.loading);
        assert!(app.news.end);
    }

    #[test]
    fn paging_deduplicates_and_keeps_news_on_failure() {
        let mut app = App::new(true).0;
        let _ = app.update(Msg::Section(NEWS));
        let _ = app.update(Msg::Search("hcmus".into()));
        assert_eq!(app.suggestion, None);
        let _ = app.news_action(Action::Loaded(1, parse(SAMPLE)));
        let _ = app.news_action(Action::Loaded(2, Err(NETWORK)));
        assert_eq!(app.news.posts.len(), 1);
        assert_eq!(app.news.retry, 2);
        let _ = app.news_action(Action::Loaded(2, parse(SAMPLE)));
        assert_eq!(app.news.posts.len(), 1);
        assert!(app.news.end);
        app.news.invalidate_profile();
        let _ = app.news_action(Action::Intake(0, Ok(Some(2024))));
        assert!(app.news.year.is_none());
        assert_eq!(preferences("news", "date").0, NEWS);
    }
}
