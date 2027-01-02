use super::*;
#[path = "news_filter.rs"]
mod filter;
#[path = "news_pdf.rs"]
pub(super) mod pdf;

pub(crate) fn academic_pdf(url: &str) -> bool {
    pdf::target(url).is_some()
}
#[path = "news_read.rs"]
pub(super) mod read;
#[path = "news_sources.rs"]
mod sources;
#[cfg(not(lumus_mobile))]
#[path = "news_strip.rs"]
mod strip;
use crate::{ADVANCED, ENGLISH, STANDARD, TALENT};
#[cfg(not(lumus_mobile))]
use iced::widget::column;
use reqwest::Url;
use std::io::Read;

const CACHE_LIMIT: usize = 60;
const SAVED_LIMIT: usize = 30;
const NEWS_PAGE_SIZE: usize = 20;
const AUTO_FILL_MAX_BATCHES: u32 = 5;
const LIST_WIDTH: f32 = 1000.;
const NETWORK: &str = "Không tải được tin trường. Kiểm tra mạng rồi thử lại.";
const INVALID: &str = "Không đọc được tin trường lúc này. Thử lại sau.";
const TOPICS: [&str; 6] = [
    "Học vụ",
    "Học phí & học bổng",
    "Tốt nghiệp",
    "Rèn luyện & hành chính",
    "Sự kiện",
    "Thực tập & việc làm",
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
    complete: bool,
    // Words of the attached files' names, which often say which cohort a list is for.
    files: String,
    fetched: i64,
    origin: String,
}

// The topic may also come from the start of the article when the title says too little.
const LEAD: usize = 300;
const FILES: [&str; 10] = [
    "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "zip", "rar", "csv",
];

fn plain(html: &str) -> String {
    sources::plain(html)
}

fn content(html: &str) -> &str {
    sources::extract_content(html)
}

#[cfg(all(test, not(lumus_mobile)))]
fn article_words(html: &str) -> (String, String) {
    sources::extract_article_parts(html)
}

// A post as it is once its page was read.
#[cfg(all(any(test, debug_assertions), not(lumus_mobile)))]
pub(super) fn sample_post(origin: &str, title: &str, html: &str, link: &str, date: &str) -> Post {
    let (files, body) = sources::extract_article_parts(html);
    Post {
        title: title.into(),
        link: link.into(),
        date: date.parse().unwrap(),
        topic: topic(&words(title)),
        words: words(title),
        tags: words(title),
        body,
        source: sources::clean_source(html),
        complete: true,
        files,
        fetched: 1,
        origin: origin.into(),
    }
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

#[cfg(all(test, not(lumus_mobile)))]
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
#[cfg(all(test, not(lumus_mobile)))]
fn pdf_text(input: Vec<u8>, mut program: std::process::Command) -> Option<String> {
    let bytes = pdf::run(
        program.args(["-l", "8", "-enc", "UTF-8", "-", "-"]),
        &input,
        128 * 1024,
    )?;
    Some(words(&String::from_utf8_lossy(&bytes)))
}

fn article(link: &str) -> Option<String> {
    sources::get_body(link, 8, 1_500_000, "*/*")
        .filter(|(code, _)| *code == 200)
        .map(|(_, body)| body)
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
    if has(&[
        "hoc bong",
        "hbkk",
        "hoc phi",
        "tin dung",
        "vay von",
        "scholarship",
    ]) {
        TOPICS[1]
    } else if has(&[
        "tot nghiep",
        "hoan tat chuong trinh",
        "trao bang",
        "nhan bang",
    ]) && !has(&[
        "chuan trinh do",
        "chuan dau ra",
        "quy dinh ve viec hoc ngoai ngu",
        "quy che",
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
        "tuyen dung",
        "viec lam",
        "thuc tap sinh",
        "intern",
        "internship",
        "fresher",
        "job fair",
        "ngay hoi viec lam",
        "co hoi nghe nghiep",
        "tuyen thuc tap",
    ]) {
        TOPICS[5]
    } else if has(&[
        "hoc phan",
        "thoi khoa bieu",
        "giang day",
        "danh gia giang day",
        "khao sat",
        "phuc khao",
        "dinh chinh",
        "chuan dau ra",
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
        "ky niem",
        "hoi thi",
        "dat giai",
    ]) {
        TOPICS[4]
    } else {
        "Tin chung"
    }
}

fn school_link(raw: &str) -> Option<String> {
    sources::school_link(raw)
}

#[cfg(not(lumus_mobile))]
pub(super) fn is_school_link(raw: &str) -> bool {
    sources::school_link(raw).is_some()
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
                p.origin.as_str(),
                if p.complete { "1" } else { "0" },
                // The text keeps its lines, and since "2" its tables.
                "2",
            ]
            .map(str::to_owned)
        })
        .collect();
    serde_json::to_vec(&rows).unwrap_or_default()
}

fn unpack(bytes: &[u8]) -> Vec<Post> {
    // Older caches have four or eight columns.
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
            let link = school_link(link)?;
            let origin = row
                .get(8)
                .filter(|s| !s.is_empty())
                .cloned()
                .unwrap_or_else(|| sources::origin_from_url(&link).to_owned());
            Some(Post {
                words: words(title),
                tags: String::new(),
                body: row.get(4).cloned().unwrap_or_default(),
                files: row.get(5).cloned().unwrap_or_default(),
                complete: row.get(9).is_some_and(|v| v == "1"),
                source: row.get(7).cloned().unwrap_or_default(),
                // Text saved before lines or tables were kept is read again at the next refresh.
                fetched: row
                    .get(6)
                    .filter(|_| row.get(10).is_some_and(|v| v == "2"))
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0),
                title: title.clone(),
                link,
                origin,
                date: date.parse().ok()?,
                topic: TOPICS
                    .into_iter()
                    .find(|t| t == topic)
                    .unwrap_or("Tin chung"),
            })
        })
        .collect()
}

// A newer build may skip rows it cannot decode. Never replace the saved
// collection with that partial view on the next bookmark or undo.
fn save_bookmarks(posts: &[Post]) -> Result<()> {
    let path = platform::data_dir().join("news-saved.json");
    let error = "Không đọc được danh sách tin đã lưu.";
    match fs::read(&path) {
        Ok(bytes) => {
            let rows: Vec<Vec<String>> = serde_json::from_slice(&bytes).map_err(|_| error)?;
            if unpack(&bytes).len() != rows.len() {
                return Err(error);
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => return Err(error),
    }
    fs::create_dir_all(platform::data_dir()).map_err(|_| error)?;
    reminders::save(&path, &pack(posts))
}

fn save_ignored(hidden: &std::collections::BTreeSet<String>) -> Result<()> {
    let path = platform::data_dir().join("news-ignored.json");
    super::read_optional::<std::collections::BTreeSet<String>>(path.clone())?;
    fs::create_dir_all(platform::data_dir()).map_err(|_| "Không lưu được lựa chọn.")?;
    reminders::save(&path, &serde_json::to_vec(hidden).unwrap())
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

#[cfg(all(test, not(lumus_mobile)))]
fn parse(xml: &str) -> Result<Vec<Post>> {
    sources::parse_rss(xml, "hcmus", false)
}

fn fetch_batch(
    cursor: Option<&sources::FeedCursor>,
    studies: &Studies,
) -> Result<(Vec<Post>, sources::FeedCursor)> {
    sources::fetch_batch(cursor, studies)
}

fn extend_buffered_ready(dest: &mut Vec<Post>, cursor: &sources::FeedCursor) {
    for buffered in cursor.buffered().iter().filter(|p| p.fetched > 0) {
        if !dest.iter().any(|existing| existing.link == buffered.link) {
            dest.push(buffered.clone());
        }
    }
    dest.sort_by_key(|p| std::cmp::Reverse(p.date));
}

fn snapshot_posts(posts: &[Post], cursor: &sources::FeedCursor) -> Vec<Post> {
    let mut snapshot: Vec<Post> = posts.iter().filter(|p| p.fetched > 0).cloned().collect();
    extend_buffered_ready(&mut snapshot, cursor);
    snapshot
}

fn save_snapshot(posts: &[Post], cursor: &sources::FeedCursor) {
    // The desktop's tests run beside the real app and must not replace the posts it keeps.
    if cfg!(all(test, not(lumus_mobile))) {
        return;
    }
    let snapshot = snapshot_posts(posts, cursor);
    if fs::create_dir_all(platform::data_dir()).is_err()
        || reminders::save(&cache_path(), &pack(&snapshot)).is_err()
    {
        crate::shared::errlog::write("Không lưu được tin trường.");
        return;
    }
    if let Err(err) = enrich_notifications(&snapshot) {
        crate::shared::errlog::write(err)
    }
}

fn enrich_notifications(posts: &[Post]) -> Result<()> {
    if !posts.iter().any(|p| p.complete) {
        return Ok(());
    }
    let Ok(_lock) = reminders::lock() else {
        return Ok(());
    };
    let dir = platform::data_dir();
    let mut index = reminders::grouping::Index::load(&dir)?;
    if index.groups.is_empty() {
        return Ok(());
    }
    let prefs = crate::alerts::Preferences::load()?;
    let studies = crate::Studies::saved();
    let year = saved_intake();
    let hidden = ignored();
    let raw = reminders::try_recent()?;
    let mut changed = std::collections::BTreeSet::new();
    for post in posts.iter().filter(|post| {
        post.complete && !hidden.contains(&post.link) && wanted(post, &prefs, &studies, year)
    }) {
        if let Some(n) = raw.iter().find(|n| {
            n.1 == "Tin trường"
                && n.3 == post.link
                && n.2.lines().next() == Some(post.title.as_str())
        }) {
            index.enrich(n, post.evidence(), &mut changed);
        }
    }
    if !changed.is_empty() {
        index.save(&dir)?;
    }
    Ok(())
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
pub(crate) fn saved_intake() -> Option<i32> {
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
        crate::shared::errlog::write("Không lưu được khoá học.");
    }
    Ok((year, answered))
}

pub(crate) enum Block<'a> {
    Line {
        text: &'a str,
        item: bool,
        head: bool,
    },
    Table {
        rows: Vec<Vec<Cell>>,
    },
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Cell {
    pub text: String,
    // How many columns it covers.
    pub span: usize,
    // The cell above reaches down here.
    pub joined: bool,
}
fn table_row(line: &str) -> Vec<Cell> {
    let mut row: Vec<Cell> = Vec::new();
    for cell in line.split(sources::CELL) {
        if cell.contains(sources::BESIDE)
            && let Some(left) = row.last_mut()
        {
            left.span += 1;
            continue;
        }
        let text: Vec<_> = cell
            .split(sources::LINE)
            .filter(|l| !l.trim().is_empty())
            .map(|l| {
                let item = if l.starts_with('\t') { "• " } else { "" };
                format!("{item}{}", l.trim())
            })
            .collect();
        row.push(Cell {
            text: text.join("\n"),
            span: 1,
            joined: cell.contains(sources::ABOVE),
        });
    }
    row
}
// How wide each column is when the table has this much room: always its longest word, then a
// share of what is left by how long its lines are. More than `room` in all when words need it.
pub(crate) fn column_widths(rows: &[Vec<Cell>], room: f32) -> Vec<u16> {
    let columns = rows[0].iter().map(|c| c.span).sum();
    // A letter is about 8.5 wide, a cell's padding 20.
    let width = |letters: usize, most: usize| letters.min(most) as f32 * 8.5 + 20.;
    let mut sizes = vec![(20f32, 20f32); columns];
    for row in rows {
        let mut at = 0;
        for cell in row {
            if cell.span == 1 && at < columns {
                let words = cell.text.split_whitespace().map(|w| w.chars().count());
                let lines = cell.text.lines().map(|l| l.chars().count());
                let (word, line) = &mut sizes[at];
                *word = word.max(width(words.max().unwrap_or(0), 16));
                *line = line.max(width(lines.max().unwrap_or(0), 34));
            }
            at += cell.span;
        }
    }
    let least: f32 = sizes.iter().map(|(word, _)| word).sum();
    let wanted: f32 = sizes.iter().map(|(word, line)| line - word).sum();
    let share = (room - least).max(0.) / wanted.max(1.);
    sizes
        .iter()
        .map(|(word, line)| (word + (line - word) * share).ceil() as u16)
        .collect()
}
// The text as it was before tables were kept, which is what the notice reader was measured on.
fn untabled(source: &str) -> String {
    if !source.contains(sources::CELL) {
        return source.to_owned();
    }
    let lines = source.split(['\n', sources::LINE]).filter_map(|line| {
        let text = line.split_whitespace().collect::<Vec<_>>().join(" ");
        let item = line.trim_start_matches(sources::CELL).starts_with('\t');
        (!text.is_empty()).then(|| format!("{}{text}", if item { "\t" } else { "" }))
    });
    lines.collect::<Vec<_>>().join("\n")
}

impl Post {
    // The article as one run of words, for everything that reads dates and changes from it.
    pub(crate) fn text(&self) -> String {
        self.source.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    fn evidence(&self) -> (String, bool, i64) {
        (
            self.text(),
            self.complete,
            self.date
                .and_hms_opt(0, 0, 0)
                .unwrap()
                .and_utc()
                .timestamp(),
        )
    }

    // What the lesson-change reader needs: title, original text, link and the day it was posted.
    pub(super) fn change_source(&self) -> (&str, String, &str, NaiveDate) {
        (&self.title, self.text(), &self.link, self.date)
    }
    // The same with the article's own lines, for the reader of general notices.
    pub(super) fn lines(&self) -> (&str, String, &str, NaiveDate) {
        (&self.title, untabled(&self.source), &self.link, self.date)
    }
    // The article as it is drawn. Articles often open by repeating their title.
    pub(super) fn blocks(&self) -> Vec<Block<'_>> {
        let mut out: Vec<Block> = Vec::new();
        for line in self.source.lines() {
            if line.contains(sources::CELL) {
                let row = table_row(line);
                let columns = |row: &[Cell]| row.iter().map(|c| c.span).sum::<usize>();
                match out.last_mut() {
                    Some(Block::Table { rows }) if columns(&rows[0]) == columns(&row) => {
                        rows.push(row)
                    }
                    _ => out.push(Block::Table { rows: vec![row] }),
                }
            } else if !line.trim().is_empty()
                && !(out.is_empty() && self.words.contains(&words(line)))
            {
                let line = line.trim_end();
                let dash = read::bullet(line.trim_start());
                out.push(Block::Line {
                    text: dash.unwrap_or(line.trim_start()),
                    item: dash.is_some() || line.starts_with('\t'),
                    head: false,
                });
            }
        }
        read::headings(out)
    }
    // Whether the post, or one sentence of it, is for this student whatever they left unsaid
    // about their faculty, programme and intake.
    pub(super) fn surely_for(
        &self,
        sentence: Option<&str>,
        studies: &Studies,
        year: Option<i32>,
    ) -> bool {
        let part;
        let post = match sentence {
            Some(s) => {
                part = Post {
                    words: words(s),
                    title: s.to_owned(),
                    body: String::new(),
                    files: String::new(),
                    source: String::new(),
                    ..self.clone()
                };
                &part
            }
            None => self,
        };
        // Another faculty's own page.
        if crate::FACULTIES
            .iter()
            .any(|f| f.key == self.origin && studies.faculty.is_none_or(|mine| mine.key != f.key))
        {
            return false;
        }
        let faculties: Vec<_> = match studies.faculty {
            None => crate::FACULTIES.iter().copied().map(Some).collect(),
            mine => vec![mine],
        };
        let programs: Vec<_> = match studies.program {
            None => crate::PROGRAMS.iter().copied().map(Some).collect(),
            mine => vec![mine],
        };
        let now = self.date.year();
        let years: Vec<_> = match year {
            None => (now - 4..=now).map(Some).collect(),
            mine => vec![mine],
        };
        faculties.iter().all(|&faculty| {
            programs.iter().all(|&program| {
                let studies = Studies {
                    faculty,
                    program,
                    major: studies.major,
                };
                years
                    .iter()
                    .all(|&year| post.hidden(&studies, year).is_none())
            })
        })
    }
    pub(crate) fn chat_text(&self) -> String {
        // The combined tuition/scholarship label cannot establish which topic a post covers.
        let topic = if self.topic == TOPICS[1] {
            ""
        } else {
            self.topic
        };
        let body = if self.body.is_empty() {
            &self.source
        } else {
            &self.body
        };
        format!("{}\n{} {} {}", self.title, topic, body, self.files)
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
    #[cfg(lumus_mobile)]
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

    pub(super) fn hidden(&self, studies: &Studies, year: Option<i32>) -> Option<&'static str> {
        filter::hidden(self, studies, year)
    }
}

// An article line with its label in bold ("Thời gian: …") and its addresses as links.
#[cfg(not(lumus_mobile))]
fn spans(line: &str, p: Colors) -> Vec<widget::text::Span<'_, String>> {
    let label = line
        .char_indices()
        .find(|(_, c)| *c == ':')
        .filter(|(i, _)| {
            line[..*i].chars().count() <= 40
                && line[..*i]
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_uppercase() || c.is_numeric())
                && line[i + 1..].chars().next().is_none_or(char::is_whitespace)
        })
        .map_or(0, |(i, _)| i + 1);
    let (head, mut rest) = line.split_at(label);
    let mut out = Vec::new();
    if !head.is_empty() {
        out.push(widget::span(head).color(p.ink).font(BOLD));
    }
    while let Some(at) = rest
        .find("https://")
        .into_iter()
        .chain(rest.find("http://"))
        .min()
    {
        let end = rest[at..]
            .find(|c: char| c.is_whitespace())
            .map_or(rest.len(), |n| at + n);
        let link = rest[at..end].trim_end_matches(['.', ',', ';', ')', '"', '”']);
        out.push(widget::span(&rest[..at]).color(p.ink));
        out.push(widget::span(link).color(p.blue).link(link.to_owned()));
        rest = &rest[at + link.len()..];
    }
    out.push(widget::span(rest).color(p.ink));
    out
}

// The words that name the deadline, with a light behind them.
#[cfg(not(lumus_mobile))]
fn marked<'a>(
    spans: Vec<widget::text::Span<'a, String>>,
    mark: Option<&str>,
    p: Colors,
) -> Vec<widget::text::Span<'a, String>> {
    let Some(mark) = mark else {
        return spans;
    };
    let mut out = Vec::new();
    let mut found = false;
    for span in spans {
        let at = span
            .text
            .find(mark)
            .filter(|_| !found && span.link.is_none());
        let Some(at) = at else {
            out.push(span);
            continue;
        };
        found = true;
        let light = color!(0xffd45c).scale_alpha(if p.dark() { 0.28 } else { 0.55 });
        for (text, lit) in [
            (&span.text[..at], false),
            (mark, true),
            (&span.text[at + mark.len()..], false),
        ] {
            let mut piece = span.clone();
            piece.text = text.to_owned().into();
            out.push(if lit {
                piece.background(light).border(border::rounded(4))
            } else {
                piece
            });
        }
    }
    out
}
#[cfg(not(lumus_mobile))]
fn part(n: usize) -> widget::Id {
    widget::Id::from(format!("news-part-{n}"))
}

#[cfg(not(lumus_mobile))]
fn rich(spans: Vec<widget::text::Span<'_, String>>, size: f32) -> El<'_> {
    widget::rich_text(spans)
        .size(size)
        .width(Fill)
        .line_height(text::LineHeight::Relative(1.6))
        .wrapping(text::Wrapping::WordOrGlyph)
        .on_link_click(Msg::Open)
        .into()
}

#[cfg(not(lumus_mobile))]
fn table(p: Colors, rows: &[Vec<Cell>]) -> El<'static> {
    // The narrowest the article gets beside the list.
    let widths = column_widths(rows, 420.);
    let mut out = Column::new().width(Fill);
    for (i, cells) in rows.iter().enumerate() {
        let mut at = 0;
        let mut row = Row::new().width(Fill);
        for cell in cells {
            let share = widths[at..at + cell.span].iter().sum();
            at += cell.span;
            // The first row names the columns; one cell across them all names a group of rows.
            let heading = i == 0 || cell.span == widths.len();
            let lines = cell.text.lines().map(|text| {
                let spans = spans(text, p).into_iter().map(|s| {
                    let s = s.to_static();
                    if heading { s.font(BOLD) } else { s }
                });
                rich(spans.collect(), 14.)
            });
            let rule = (i > 1 && !cell.joined).then(|| line(p.line));
            row = row.push(
                column![rule, Column::with_children(lines).padding([7, 9])]
                    .width(iced::Length::FillPortion(share)),
            );
        }
        out = out.push(if i == 0 {
            container(row).style(move |_| panel(p.soft, 10))
        } else {
            container(row)
        });
    }
    out.into()
}

// Year 4 starts each September; that covers graduating early at 3.5 years.
fn too_early(year: Option<i32>, day: NaiveDate) -> bool {
    year.and_then(|y| NaiveDate::from_ymd_opt(y + 3, 9, 1))
        .is_some_and(|d| day < d)
}

fn graduation_alerts(year: Option<i32>, day: NaiveDate) -> bool {
    year.is_some() && !too_early(year, day)
}

pub(crate) fn alert_topics(
    year: Option<i32>,
    day: NaiveDate,
) -> impl Iterator<Item = (crate::alerts::Flag, &'static str)> + Clone {
    let graduation = graduation_alerts(year, day);
    crate::alerts::TOPICS
        .into_iter()
        .filter(move |(flag, _)| *flag != crate::alerts::Flag::Graduation || graduation)
}

// Android drives this tab through plain calls instead of the Iced state machine.
#[cfg(lumus_mobile)]
#[path = "../../android/core/src/book/news.rs"]
pub(crate) mod mobile;

#[cfg(not(lumus_mobile))]
#[derive(Clone, Debug)]
enum Undo {
    Bookmark(usize, Box<Post>),
    Ignore(String),
}

#[derive(Clone, Debug)]
pub(super) enum Action {
    Remind(String),
    #[cfg(not(lumus_mobile))]
    Read(Option<String>),
    #[cfg(not(lumus_mobile))]
    Menu,
    #[cfg(not(lumus_mobile))]
    Cited,
    // To the post above or below, in the list beside the open one.
    #[cfg(not(lumus_mobile))]
    Step(isize),
    #[cfg(not(lumus_mobile))]
    Filters,
    Refresh,
    FetchMore,
    Retry,
    Scroll {
        shown: usize,
        batches: u32,
        remaining: f32,
        #[cfg(not(lumus_mobile))]
        offset_y: f32,
        #[cfg(not(lumus_mobile))]
        viewport_h: f32,
    },
    #[cfg(not(lumus_mobile))]
    Measure {
        link: String,
        height: f32,
    },
    #[cfg(not(lumus_mobile))]
    MeasureHeader(f32),
    #[cfg(not(lumus_mobile))]
    Preview {
        generation: u64,
        posts: Vec<Post>,
    },
    Loaded {
        generation: u64,
        reset: bool,
        result: Result<(Vec<Post>, sources::FeedCursor)>,
    },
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

#[cfg(not(lumus_mobile))]
const ESTIMATED_ROW_H: f32 = 72.0;
#[cfg(not(lumus_mobile))]
const OVERSCAN_PX: f32 = 560.0;
#[cfg(not(lumus_mobile))]
const DEFAULT_HEADER_H: f32 = 160.0;

#[cfg(not(lumus_mobile))]
#[derive(Clone)]
struct CachedMeta {
    hidden: Option<&'static str>,
    due: Option<read::Due>,
}

#[cfg(not(lumus_mobile))]
#[derive(Default)]
struct NewsMetaCache {
    day: NaiveDate,
    saved_only: bool,
    studies: Studies,
    year: Option<i32>,
    posts_rev: u64,
    len: usize,
    first_link: String,
    last_link: String,
    first_title: String,
    entries: Vec<CachedMeta>,
}

#[cfg(not(lumus_mobile))]
#[derive(Debug, PartialEq)]
struct VirtualWindow {
    start: usize,
    end: usize,
    top_spacer: f32,
    bottom_spacer: f32,
}

#[cfg(not(lumus_mobile))]
fn compute_window<F: FnMut(usize) -> f32>(
    count: usize,
    list_scroll_y: f32,
    viewport_h: f32,
    overscan: f32,
    mut height_of: F,
) -> VirtualWindow {
    if count == 0 {
        return VirtualWindow {
            start: 0,
            end: 0,
            top_spacer: 0.0,
            bottom_spacer: 0.0,
        };
    }
    let win_top = (list_scroll_y - overscan).max(0.0);
    let win_bottom = list_scroll_y.max(0.0) + viewport_h.max(200.0) + overscan;
    let mut y = 0.0_f32;
    let mut top_spacer = 0.0_f32;
    let mut bottom_spacer = 0.0_f32;
    let mut start: Option<usize> = None;
    let mut end = 0usize;
    let mut last_h = ESTIMATED_ROW_H;

    for i in 0..count {
        let h = height_of(i).max(1.0);
        last_h = h;
        let next_y = y + h;
        if start.is_none() {
            if next_y <= win_top {
                top_spacer += h;
            } else {
                start = Some(i);
                end = i + 1;
            }
        } else if y <= win_bottom {
            end = i + 1;
        } else {
            bottom_spacer += h;
        }
        y = next_y;
    }

    match start {
        Some(s) => VirtualWindow {
            start: s,
            end,
            top_spacer,
            bottom_spacer,
        },
        None => VirtualWindow {
            start: count - 1,
            end: count,
            top_spacer: (y - last_h).max(0.0),
            bottom_spacer: 0.0,
        },
    }
}

#[cfg(not(lumus_mobile))]
struct NewsPage<'a> {
    posts: Vec<(&'a Post, Option<&'static str>, Option<read::Due>)>,
    // So many at the start are there because they are due soon.
    pinned: usize,
    total: usize,
    featured: Option<usize>,
    room_for_more: bool,
}

#[cfg(not(lumus_mobile))]
impl NewsPage<'_> {
    // The post shown beside the list: the chosen one, or the first meant for the student.
    fn open(&self, state: &State) -> usize {
        let chosen = state.selection.as_ref();
        chosen
            .and_then(|link| self.posts.iter().position(|p| &p.0.link == link))
            .or(self.featured)
            .unwrap_or_default()
    }
}

#[derive(Default)]
pub(super) struct State {
    #[cfg(not(lumus_mobile))]
    pub(super) selection: Option<String>,
    #[cfg(not(lumus_mobile))]
    pub(super) menu: bool,
    // The posts opened before.
    read: Vec<String>,
    #[cfg(not(lumus_mobile))]
    pub(super) filters: bool,
    pub(super) posts: Vec<Post>,
    shown_limit: usize,
    #[cfg(not(lumus_mobile))]
    scroll_y: f32,
    #[cfg(not(lumus_mobile))]
    viewport_h: f32,
    #[cfg(not(lumus_mobile))]
    header_h: f32,
    #[cfg(not(lumus_mobile))]
    row_heights: std::collections::HashMap<String, f32>,
    #[cfg(not(lumus_mobile))]
    posts_rev: u64,
    #[cfg(not(lumus_mobile))]
    meta_cache: std::cell::RefCell<NewsMetaCache>,
    // Only the prefix has been confirmed in this refresh. Keep the rest while offline.
    fresh: usize,
    cursor: Option<sources::FeedCursor>,
    fetch_gen: u64,
    batches: u32,
    loading: bool,
    end: bool,
    error: Option<&'static str>,
    retry_initial: bool,
    preference_error: Option<&'static str>,
    #[cfg(not(lumus_mobile))]
    undo: Option<Undo>,
    pub(super) failed_link: Option<String>,
    all: bool,
    saved_only: bool,
    saved: Vec<Post>,
    ignored: std::collections::BTreeSet<String>,
    pub(super) topic: Option<&'static str>,
    pub(super) year: Option<i32>,
    generation: u64,
    detecting: bool,
    checked: bool,
}

impl State {
    /// Posts from the last three weeks may still have a deadline ahead, and not all are here yet.
    fn shallow(&self, today: NaiveDate) -> bool {
        let oldest = self.posts.iter().map(|p| p.date).min();
        oldest.is_some_and(|day| (today - day).num_days() < 21)
    }
    pub(super) fn new(preview: bool) -> Self {
        if preview {
            return Self::default();
        }
        let saved = fs::read(platform::data_dir().join("news-saved.json"))
            .map_or_else(|_| vec![], |b| unpack(&b));
        Self {
            saved,
            ignored: ignored(),
            read: read::opened(),
            shown_limit: NEWS_PAGE_SIZE,
            ..Self::default()
        }
    }
    #[cfg(all(debug_assertions, not(lumus_mobile)))]
    pub(super) fn keep(&mut self, kept: &[u8]) {
        self.posts = unpack(kept);
    }
    #[cfg(all(debug_assertions, not(lumus_mobile)))]
    pub(super) fn design_posts(today: NaiveDate) -> Self {
        let mut state = Self::samples(today);
        let base = state.posts[0].clone();
        state.posts = [
            "Đăng ký học phần học kỳ 2",
            "Học bổng khuyến khích học tập học kỳ 1",
            "Thông báo thu học phí học kỳ 2",
            "Hội thảo việc làm ngành Công nghệ thông tin",
            "Kế hoạch tổ chức thi cuối kỳ",
            "Xét tốt nghiệp đợt 1 năm 2027",
            "Lịch nhận thẻ sinh viên",
        ]
        .into_iter()
        .enumerate()
        .map(|(i, title)| {
            let words = words(title);
            Post {
                link: format!("preview-{i}"),
                date: today - chrono::Days::new([0, 1, 2, 4, 6, 7, 10][i]),
                origin: format!("sample{i}"),
                title: title.into(),
                topic: topic(&words),
                words,
                source: String::new(),
                ..base.clone()
            }
        })
        .collect();
        state.posts[0].source = format!(
            "Đăng ký học phần trên Portal trước 17:00 ngày {}.\nSinh viên kiểm tra điều kiện tiên quyết trước khi đăng ký.",
            (today + chrono::Days::new(7)).format("%d/%m/%Y")
        );
        state.posts[0].complete = true;
        state.posts[6].source = sources::clean_source(
            "<article><p>Sinh viên nhận thẻ theo lịch sau:</p><table>
            <tr><td>Đợt</td><td>Nội dung</td><td>Nơi nhận</td><td>Thời gian</td></tr>
            <tr><td>1</td><td>Nhận thẻ mới</td><td>Phòng Công tác Sinh viên</td><td>Từ 08:00 đến 11:00 các ngày trong tuần</td></tr>
            <tr><td colspan='4'>Sinh viên làm lại thẻ</td></tr>
            <tr><td rowspan='2'>2</td><td>Nộp đơn, kèm:<ul><li>Ảnh 3x4</li><li>Bản sao căn cước</li></ul></td><td rowspan='2'>Phòng Đào tạo</td><td>Chậm nhất 07 ngày kể từ ngày mất thẻ</td></tr>
            <tr><td>Nhận thẻ làm lại</td><td>Sau 15 ngày</td></tr></table>
            <p>Khi nhận, sinh viên mang theo căn cước.</p></article>",
        );
        let title = "Thời hạn đóng học phí học kỳ 1";
        state.posts.insert(
            1,
            Post {
                title: title.into(),
                link: "preview-fees".into(),
                date: today,
                words: words(title),
                topic: topic(&words(title)),
                source: "Sinh viên kiểm tra học phí trên Portal.".into(),
                origin: "sample-fees".into(),
                ..base
            },
        );
        state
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
                complete: false,
                source: match i {
                    0 => format!(
                        "Hạn đăng ký đến 17h00 ngày {}.",
                        (today + chrono::Days::new(7)).format("%d/%m/%Y")
                    ),
                    1 => "Hạn nộp hồ sơ ngày 25/12/2026.".into(),
                    2 => "Hạn nộp đơn 20/12/2026. Hạn bổ sung hồ sơ 28/12/2026.".into(),
                    _ => String::new(),
                },
                files: String::new(),
                fetched: 0,
                origin: "hcmus".into(),
            }
        })
        .collect();
        Self {
            posts,
            batches: 1,
            shown_limit: NEWS_PAGE_SIZE,
            end: true,
            ..Self::default()
        }
    }

    #[cfg(not(lumus_mobile))]
    pub(super) fn chat_posts(&self) -> impl Iterator<Item = &Post> {
        let mut seen = std::collections::BTreeSet::new();
        self.posts
            .iter()
            .chain(&self.saved)
            .filter(move |p| !self.ignored.contains(&p.link) && seen.insert(&p.link))
    }
    #[cfg(not(lumus_mobile))]
    pub(super) fn chat_error(&self) -> bool {
        self.error.is_some()
    }
    pub(super) fn reset_scroll(&mut self) {
        self.shown_limit = NEWS_PAGE_SIZE;
        #[cfg(not(lumus_mobile))]
        {
            self.scroll_y = 0.0;
        }
    }

    #[cfg(not(lumus_mobile))]
    pub(super) fn clear_layout_cache(&mut self) {
        self.row_heights.clear();
        self.header_h = 0.0;
    }

    #[cfg(not(lumus_mobile))]
    fn row_height(&self, link: &str) -> f32 {
        self.row_heights
            .get(link)
            .copied()
            .unwrap_or(ESTIMATED_ROW_H)
    }

    #[cfg(not(lumus_mobile))]
    fn ensure_meta(
        &self,
        posts: &[Post],
        saved_only: bool,
        studies: &Studies,
        now: NaiveDateTime,
    ) -> std::cell::Ref<'_, [CachedMeta]> {
        let first_link = posts.first().map_or("", |p| p.link.as_str());
        let last_link = posts.last().map_or("", |p| p.link.as_str());
        let first_title = posts.first().map_or("", |p| p.title.as_str());
        {
            let cache = self.meta_cache.borrow();
            if cache.saved_only == saved_only
                && cache.day == now.date()
                && cache.studies == *studies
                && cache.year == self.year
                && cache.posts_rev == self.posts_rev
                && cache.len == posts.len()
                && cache.first_link == first_link
                && cache.last_link == last_link
                && cache.first_title == first_title
                && cache.entries.len() == posts.len()
            {
                return std::cell::Ref::map(cache, |c| c.entries.as_slice());
            }
        }
        let entries = posts
            .iter()
            .map(|post| CachedMeta {
                hidden: post.hidden(studies, self.year),
                due: post.due(now),
            })
            .collect();
        {
            let mut cache = self.meta_cache.borrow_mut();
            cache.day = now.date();
            cache.saved_only = saved_only;
            cache.studies = *studies;
            cache.year = self.year;
            cache.posts_rev = self.posts_rev;
            cache.len = posts.len();
            cache.first_link = first_link.to_owned();
            cache.last_link = last_link.to_owned();
            cache.first_title = first_title.to_owned();
            cache.entries = entries;
        }
        std::cell::Ref::map(self.meta_cache.borrow(), |c| c.entries.as_slice())
    }

    pub(super) fn invalidate_profile(&mut self) {
        self.generation += 1;
        self.fetch_gen += 1;
        self.year = None;
        self.detecting = false;
        self.checked = false;
        self.cursor = None;
        self.batches = 0;
        self.loading = false;
        self.end = false;
        self.error = None;
        self.shown_limit = NEWS_PAGE_SIZE;
        #[cfg(not(lumus_mobile))]
        {
            self.scroll_y = 0.0;
            self.clear_layout_cache();
            self.posts_rev = self.posts_rev.wrapping_add(1);
        }
    }
}

#[cfg(not(lumus_mobile))]
impl App {
    pub(super) fn prepare_chat_news(&mut self) -> Option<Task<Msg>> {
        if self.preview || !self.news.posts.is_empty() {
            return None;
        }
        if self.news.loading {
            return Some(Task::none());
        }
        if self.news.batches != 0 {
            return None;
        }
        self.news.posts = cached();
        self.news.posts_rev = self.news.posts_rev.wrapping_add(1);
        if !self.news.posts.is_empty() {
            return None;
        }
        Some(self.news_action(Action::Refresh))
    }
    pub(super) fn start_news(&mut self) -> Task<Msg> {
        if self.section != NEWS || self.page != Page::Agenda || !self.ready() || self.preview {
            return Task::none();
        }
        if self.news.batches == 0 && self.news.error.is_none() && !self.news.loading {
            if let Ok(bytes) = fs::read(cache_path()) {
                self.news.posts = unpack(&bytes);
                self.news.posts_rev = self.news.posts_rev.wrapping_add(1);
            }
            return self.news_action(Action::Refresh);
        }
        let intake = if self.news.checked {
            Task::none()
        } else {
            self.detect_intake()
        };
        // A sparse topic may need older cursor batches, and so may a deadline posted weeks ago. Typing a search should never scan the archive.
        let state = &self.news;
        if !state.saved_only
            && state.batches > 0
            && state.batches < AUTO_FILL_MAX_BATCHES
            && !state.loading
            && !state.end
            && state.error.is_none()
            && self.query.trim().is_empty()
            && (self.news_rows().room_for_more || state.shallow(self.now.date()))
        {
            return Task::batch([intake, self.news_action(Action::FetchMore)]);
        }
        intake
    }

    pub(super) fn news_scroll_cursor(&self) -> (usize, u32) {
        let shown = self.news_rows().posts.len();
        (shown, self.news.batches)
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
        let before = (visible
            && match &action {
                Action::Loaded {
                    generation,
                    result: Ok(_),
                    ..
                } => *generation == self.news.fetch_gen,
                Action::Preview { generation, .. } => {
                    *generation == self.news.fetch_gen && self.news.loading
                }
                _ => false,
            })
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
                    let hints = personal::deadlines(&title, &post.text(), self.now);
                    let url = if self.preview { String::new() } else { link };
                    return self.remind_news(title, url, hints);
                }
                return Task::none();
            }
            Action::Read(link) => {
                if let Some(link) = &link
                    && read::open(&mut state.read, link)
                    && !self.preview
                {
                    read::save_opened(&state.read);
                }
                state.selection = link;
                state.menu = false;
                return widget::operation::scroll_to(
                    if self.width >= 900. {
                        "school-reader"
                    } else {
                        "book"
                    },
                    widget::scrollable::AbsoluteOffset::<f32>::default(),
                );
            }
            Action::Menu => {
                state.menu = !state.menu;
                return Task::none();
            }
            Action::Cited => return keys::reveal("news-cited"),
            Action::Step(by) => {
                let page = self.news_rows();
                let next = page
                    .open(&self.news)
                    .checked_add_signed(by)
                    .and_then(|i| page.posts.get(i));
                let Some(link) = next.map(|row| row.0.link.clone()) else {
                    return Task::none();
                };
                let read = self.news_action(Action::Read(Some(link)));
                return read.chain(keys::reveal("news-open"));
            }
            Action::Filters => {
                state.filters = !state.filters;
                state.selection = None;
                return top();
            }
            Action::Refresh => {
                if state.loading || self.preview {
                    return Task::none();
                }
                state.fetch_gen += 1;
                let generation = state.fetch_gen;
                state.shown_limit = NEWS_PAGE_SIZE;
                state.scroll_y = 0.0;
                state.loading = true;
                state.failed_link = None;
                state.error = None;
                state.preference_error = None;
                state.undo = None;
                let studies = self.studies;
                let (tx, rx) = iced::futures::channel::mpsc::unbounded();
                std::thread::spawn(move || {
                    let result = sources::fetch_initial_with_preview(&studies, |posts| {
                        let _ = tx.unbounded_send(Msg::News(Action::Preview { generation, posts }));
                    });
                    let _ = tx.unbounded_send(Msg::News(Action::Loaded {
                        generation,
                        reset: true,
                        result,
                    }));
                });
                let load = Task::stream(rx);
                self.reset_scroll_fades();
                return Task::batch([load, self.detect_intake(), top()]);
            }
            Action::FetchMore => {
                if state.loading || state.end || self.preview {
                    return Task::none();
                }
                let Some(prev) = state.cursor.clone() else {
                    return Task::none();
                };
                let generation = state.fetch_gen;
                state.loading = true;
                state.error = None;
                let studies = self.studies;
                return worker(
                    move || fetch_batch(Some(&prev), &studies),
                    move |result| {
                        Msg::News(Action::Loaded {
                            generation,
                            reset: false,
                            result,
                        })
                    },
                );
            }
            Action::Retry => {
                let next = if state.retry_initial || state.batches == 0 || state.cursor.is_none() {
                    Action::Refresh
                } else {
                    Action::FetchMore
                };
                return self.news_action(next);
            }
            Action::Measure { link, height } => {
                if height.is_finite()
                    && height > 20.0
                    && state
                        .row_heights
                        .get(&link)
                        .is_none_or(|&prev| (prev - height).abs() >= 0.5)
                {
                    state.row_heights.insert(link, height);
                }
                return Task::none();
            }
            Action::MeasureHeader(height) => {
                if height.is_finite() && height > 20.0 && (state.header_h - height).abs() >= 1.0 {
                    state.header_h = height;
                }
                return Task::none();
            }
            Action::Scroll {
                shown,
                batches,
                remaining,
                offset_y,
                viewport_h,
            } => {
                self.above = offset_y.max(0.);
                self.below = remaining.max(0.);
                self.news.scroll_y = offset_y.max(0.0);
                if viewport_h > 0.0 {
                    self.news.viewport_h = viewport_h;
                }
                if self.section != NEWS || remaining > 300. {
                    return Task::none();
                }
                let (cur_shown, cur_total) = {
                    let page = self.news_rows();
                    (page.posts.len(), page.total)
                };
                if cur_shown != shown || self.news.batches != batches || self.news.loading {
                    return Task::none();
                }
                if cur_shown < cur_total {
                    self.news.shown_limit = cur_shown + NEWS_PAGE_SIZE;
                    self.animate(Change::Rows(cur_shown));
                    if self.news.shown_limit >= cur_total
                        && !self.news.saved_only
                        && !self.news.end
                        && self.news.error.is_none()
                        && self.news.batches > 0
                        && self.query.trim().is_empty()
                    {
                        return self.news_action(Action::FetchMore);
                    }
                    return Task::none();
                }
                if !self.news.saved_only
                    && !self.news.end
                    && self.news.error.is_none()
                    && self.news.batches > 0
                    && self.query.trim().is_empty()
                {
                    return self.news_action(Action::FetchMore);
                }
                return Task::none();
            }
            Action::Preview { generation, posts } => {
                if generation != state.fetch_gen || !state.loading || posts.is_empty() {
                    return Task::none();
                }
                let mut merged = Vec::with_capacity(posts.len() + state.posts.len());
                let mut seen = std::collections::BTreeSet::new();
                for post in posts.into_iter().chain(std::mem::take(&mut state.posts)) {
                    if seen.insert(post.link.clone()) {
                        merged.push(post);
                    }
                }
                merged.sort_by_key(|p| std::cmp::Reverse(p.date));
                state.posts = merged;
                state.posts_rev = state.posts_rev.wrapping_add(1);
                if let Some(first) = before
                    && self.news_rows().posts.len() > first
                {
                    self.animate(Change::Rows(first));
                }
                return Task::none();
            }
            Action::Loaded {
                generation,
                reset,
                result,
            } => {
                if generation != state.fetch_gen {
                    return Task::none();
                }
                state.loading = false;
                match result {
                    Err(e) => {
                        state.error = Some(e);
                        state.retry_initial = reset;
                    }
                    Ok((posts, next_cursor)) => {
                        state.error = None;
                        if reset {
                            state.fresh = 0;
                            state.batches = 1;
                            state.shown_limit = NEWS_PAGE_SIZE;
                        } else {
                            state.batches = state.batches.saturating_add(1);
                        }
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
                        if reset {
                            state.posts.truncate(state.fresh);
                        } else {
                            state.shown_limit =
                                state.shown_limit.max(state.posts.len()).max(NEWS_PAGE_SIZE);
                        }
                        state.end = next_cursor.is_exhausted();
                        if reset {
                            state.row_heights.retain(|link, _| {
                                state.posts.iter().any(|p| &p.link == link)
                                    || state.saved.iter().any(|p| &p.link == link)
                            });
                        }
                        state.posts_rev = state.posts_rev.wrapping_add(1);
                        if !self.preview && (reset || state.posts.len() <= CACHE_LIMIT) {
                            save_snapshot(&state.posts, &next_cursor);
                        }
                        state.cursor = Some(next_cursor);
                    }
                }
                if let Some(first) = before
                    && self.news_rows().posts.len() > first
                {
                    self.animate(Change::Rows(first));
                }
                return Task::batch([self.start_news(), self.resume_news_question()]);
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
                    if saved.len() >= SAVED_LIMIT {
                        state.preference_error =
                            Some("Đã lưu 30 tin. Bỏ lưu một tin trước khi thêm.");
                        return Task::none();
                    }
                    saved.insert(0, post.clone());
                    None
                } else {
                    None
                };
                if !self.preview && save_bookmarks(&saved).is_err() {
                    state.preference_error = Some("Chưa lưu được tin này. Thử lại.");
                    return Task::none();
                }
                state.preference_error = None;
                state.undo = removed.map(|(idx, post)| Undo::Bookmark(idx, Box::new(post)));
                state.saved = saved;
                state.posts_rev = state.posts_rev.wrapping_add(1);
                return Task::none();
            }
            Action::Ignore(link) => {
                let mut hidden = state.ignored.clone();
                let hid = !hidden.remove(&link);
                if hid {
                    hidden.insert(link.clone());
                }
                if !self.preview && save_ignored(&hidden).is_err() {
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
                            if saved.len() >= SAVED_LIMIT {
                                state.preference_error =
                                    Some("Đã lưu 30 tin. Bỏ lưu một tin trước khi thêm.");
                                return Task::none();
                            }
                            saved.insert(idx.min(saved.len()), *post);
                        }
                        if !self.preview && save_bookmarks(&saved).is_err() {
                            state.preference_error = Some("Chưa lưu được tin này. Thử lại.");
                            return Task::none();
                        }
                        state.preference_error = None;
                        state.saved = saved;
                        state.posts_rev = state.posts_rev.wrapping_add(1);
                    }
                    Undo::Ignore(link) => {
                        let mut hidden = state.ignored.clone();
                        hidden.remove(&link);
                        if !self.preview && save_ignored(&hidden).is_err() {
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
        state.reset_scroll();
        self.reset_scroll_fades();
        self.animate(Change::Rows(0));
        Task::batch([top(), self.start_news()])
    }

    fn news_rows(&self) -> NewsPage<'_> {
        let state = &self.news;
        let query = words(&self.query);
        let source_posts = if state.saved_only {
            &state.saved
        } else {
            &state.posts
        };
        let meta = state.ensure_meta(source_posts, state.saved_only, &self.studies, self.now);
        let mut rows: Vec<_> = source_posts
            .iter()
            .enumerate()
            .filter(|(_, post)| state.topic.is_none_or(|t| post.topic == t) && post.matches(&query))
            .filter_map(|(idx, post)| {
                let why = if state.ignored.contains(&post.link) {
                    Some("Không quan tâm")
                } else {
                    meta[idx].hidden
                };
                (state.saved_only || state.all || why.is_none()).then_some((idx, post, why))
            })
            .collect();
        if !query.is_empty() {
            rows.sort_by_key(|(_, p, _)| std::cmp::Reverse(p.relevance(&query)));
        }
        let total = rows.len();
        let mut pinned = 0;
        if query.is_empty() && !state.saved_only {
            let today = self.now.date();
            let tasks = self.tasks_from_news();
            let cares = |post: &Post| {
                state.topic.is_some()
                    || post.duty()
                    || state.saved.iter().any(|p| p.link == post.link)
                    || tasks.iter().any(|t| t.3 == post.link)
            };
            let mut soon: Vec<_> = rows
                .iter()
                .enumerate()
                .filter(|(_, (_, post, why))| why.is_none() && cares(post))
                .filter_map(|(at, (idx, ..))| Some((meta[*idx].due.as_ref()?, at)))
                .filter(|(due, _)| !due.expired && (due.day - today).num_days() <= read::SOON_DAYS)
                .map(|(due, at)| (due.day, at))
                .collect();
            soon.sort_unstable();
            soon.truncate(read::PINNED);
            pinned = soon.len();
            let mut first: Vec<_> = soon.iter().map(|&(_, at)| rows[at]).collect();
            first.extend(
                (0..total)
                    .filter(|at| !soon.iter().any(|s| s.1 == *at))
                    .map(|at| rows[at]),
            );
            rows = first;
        }
        let featured = rows.iter().position(|(_, _, reason)| reason.is_none());
        let min_rows = ((self.height - 200.).max(200.) / 84.).ceil().max(4.) as usize;
        let limit = state.shown_limit.max(NEWS_PAGE_SIZE).max(min_rows);
        let shown = total.min(limit);
        rows.truncate(shown);
        let posts = rows
            .into_iter()
            .map(|(idx, post, why)| (post, why, meta[idx].due.clone()))
            .collect();
        NewsPage {
            posts,
            pinned,
            total,
            featured,
            room_for_more: shown == total && total < min_rows,
        }
    }

    fn post_meta(&self, post: &Post) -> String {
        let origin = if self.preview {
            match post.origin.as_str() {
                "sample0" | "sample5" => Some("Phòng Đào tạo"),
                "sample1" | "sample6" => Some("Công tác Sinh viên"),
                "sample2" => Some("Kế hoạch Tài chính"),
                "sample3" => Some("Khoa Công nghệ Thông tin"),
                "sample4" => Some("Phòng Khảo thí"),
                _ => None,
            }
        } else {
            None
        }
        .or_else(|| sources::origin_label(&post.origin))
        .unwrap_or("Trường ĐH Khoa học Tự nhiên");
        let date = match (self.now.date() - post.date).num_days() {
            0 => "hôm nay".into(),
            1 => "hôm qua".into(),
            _ if post.date.year() == self.now.year() => {
                format!("{} tháng {}", post.date.day(), post.date.month())
            }
            _ => post.date.format("%d/%m/%Y").to_string(),
        };
        format!("{origin}, {date}")
    }

    // A day on a small calendar leaf.
    fn leaf(p: Colors, day: NaiveDate, on: bool) -> El<'static> {
        let (ink, paper) = if on {
            (p.blue, p.tint)
        } else {
            (p.muted, p.soft)
        };
        container(
            column![
                sized(format!("Tháng {}", day.month()), 10., ink).font(MEDIUM),
                sized(day.day().to_string(), 20., ink)
                    .font(BOLD)
                    .line_height(text::LineHeight::Relative(1.1))
            ]
            .align_x(Center),
        )
        .center_x(52)
        .center_y(48)
        .style(move |_| panel(paper, 13))
        .into()
    }
    fn time_left(&self, due: &read::Due) -> String {
        match (due.day - self.now.date()).num_days() {
            _ if due.expired => "đã hết hạn".into(),
            0 => "hạn hôm nay".into(),
            1 => "hạn ngày mai".into(),
            n if n <= read::SOON_DAYS => format!("còn {n} ngày"),
            _ if due.day.year() == self.now.year() => {
                format!("hạn {}/{}", due.day.day(), due.day.month())
            }
            _ => due.day.format("hạn %-d/%-m/%Y").to_string(),
        }
    }

    /// The parts of the open post its thread marks, by the id of their heading.
    pub(super) fn news_parts(&self) -> Vec<widget::Id> {
        let page = self.news_rows();
        let Some((post, ..)) = page.posts.get(page.open(&self.news)) else {
            return vec![];
        };
        let heads = post.blocks();
        let heads = heads
            .iter()
            .filter(|b| matches!(b, Block::Line { head: true, .. }));
        (0..heads.count()).map(part).collect()
    }

    pub(super) fn school_reader(&self, p: Colors) -> El<'_> {
        let state = &self.news;
        let page = self.news_rows();
        let Some((post, _, due)) = page.posts.get(page.open(state)) else {
            return space().into();
        };
        let post = *post;
        let mut body = Column::new().width(Fill);
        if self.width < 900. {
            body = body.push(p.text_action(
                label("‹ Tin trường", 15, p.blue),
                Msg::News(Action::Read(None)),
            ));
        }
        let saved = state.saved.iter().any(|s| s.link == post.link);
        let tool = |name, hint, on: bool, action| {
            let shape = container(icon(name, 18, if on { p.blue } else { p.ink })).center(34);
            let button = p
                .btn(shape, Msg::News(action), if on { p.tint } else { CLEAR })
                .padding(0);
            p.tip(button, hint)
        };
        body = body
            .push(
                row![
                    strip::picture(post.topic, 56., true, false),
                    column![
                        sized(
                            &post.title,
                            match post.title.chars().count() {
                                ..=60 => 25.,
                                61..=110 => 22.,
                                _ => 20.,
                            },
                            p.ink
                        )
                        .font(BOLD)
                        .line_height(text::LineHeight::Relative(1.27)),
                        sized(self.post_meta(post), 15., p.muted)
                    ]
                    .spacing(4)
                    .width(Fill),
                    tool(
                        "bookmark",
                        if saved { "Bỏ lưu" } else { "Lưu tin" },
                        saved,
                        Action::Bookmark(post.link.clone())
                    ),
                    tool("more", "Thêm", state.menu, Action::Menu)
                ]
                .spacing(4),
            )
            .push(space().height(16));
        let missed = ResultInfo::new(
            Place::Missed,
            &post.link,
            "tin trường",
            format!("{}\n{}", post.title, post.text()),
        )
        .public(&post.link);
        if state.menu {
            let hidden = state.ignored.contains(&post.link);
            let act = |title, action| p.text_action(label(title, 14, p.blue), Msg::News(action));
            body = body.push(
                row![
                    act("Nhắc tôi", Action::Remind(post.link.clone())),
                    (!state.saved_only).then(|| act(
                        if hidden { "Hiện lại" } else { "Ẩn tin" },
                        Action::Ignore(post.link.clone())
                    ))
                ]
                .spacing(10)
                .wrap(),
            );
        }
        if state.menu || self.reports.visible(&missed) {
            body = body.push(self.reports.view(p, missed));
        }
        let blocks = post.blocks();
        let cited = due.as_ref().and_then(|d| Post::cited(&blocks, d));
        if let Some(due) = due {
            let mut left = read::capital(&self.time_left(due));
            if !due.time.is_empty() {
                left = format!("{left}, lúc {}", due.time);
            }
            let note = if cited.is_some() {
                "Xem câu ghi hạn".into()
            } else {
                today::shorten(&due.quote, 90)
            };
            let card = row![
                Self::leaf(p, due.day, !due.expired),
                column![
                    sized(left, 16., p.ink).font(BOLD),
                    sized(note, 14., if cited.is_some() { p.blue } else { p.muted })
                ]
                .width(Fill)
            ]
            .spacing(13)
            .align_y(Center);
            let card: El = match cited {
                Some(_) => p
                    .rounded_btn(card, Msg::News(Action::Cited), CLEAR, 16)
                    .width(Fill)
                    .padding([8, 10])
                    .into(),
                None => container(card).padding([8, 10]).width(Fill).into(),
            };
            let remind = Msg::News(Action::Remind(post.link.clone()));
            let remind = (!due.expired).then(|| {
                hatch::focusable(
                    p,
                    p.rounded_btn(
                        container(label("Nhắc tôi", 15, p.on_blue).font(BOLD)).center_y(42),
                        remind.clone(),
                        p.blue,
                        15,
                    )
                    .padding([0, 18]),
                    remind,
                    15.,
                )
            });
            body = body
                .push(
                    container(row![card, remind].spacing(8).align_y(Center))
                        .padding(padding::right(10))
                        .style(move |_| panel(p.soft, 18)),
                )
                .push(space().height(16));
        }
        if let Some(who) = post.audience() {
            body = body
                .push(sized("Dành cho", 14., p.muted))
                .push(sized(who, 16., p.ink))
                .push(space().height(6));
        }
        let mut heads = 0;
        for (i, block) in blocks.into_iter().enumerate() {
            body = match block {
                Block::Line {
                    text, head: true, ..
                } => {
                    let name = sized(text, 17.5, p.ink).font(BOLD);
                    heads += 1;
                    body.push(space().height(22))
                        .push(container(name).id(part(heads - 1)))
                }
                Block::Line { text, item, .. } => {
                    let mark = cited.filter(|c| c.0 == i).map(|c| c.1);
                    let words = row![
                        item.then(|| sized("•", 16., p.ink3).width(18)),
                        rich(marked(spans(text, p), mark, p), 16.)
                    ]
                    .width(Fill);
                    let gap = space().height(if item { 5 } else { 10 });
                    body.push(gap).push(match mark {
                        Some(_) => container(words).id("news-cited"),
                        None => container(words),
                    })
                }
                Block::Table { rows } => body.push(space().height(14)).push(table(p, &rows)),
            };
        }
        if !post.files.trim().is_empty() {
            body = body.push(space().height(18)).push(
                row![
                    icon("file", 18, p.muted),
                    sized("Bài gốc có tệp đính kèm", 15., p.muted)
                ]
                .spacing(9)
                .align_y(Center),
            );
        }
        let open = Msg::Open(post.link.clone());
        let button = p
            .rounded_btn(
                label("Mở bài gốc", 15, p.ink).font(BOLD),
                open.clone(),
                p.soft,
                15,
            )
            .padding([12, 18])
            .on_press_maybe((!self.preview).then_some(open.clone()));
        let original: El = if self.preview {
            p.tip(button, "Dữ liệu mẫu")
        } else {
            hatch::focusable(p, button, open, 15.)
        };
        body.push(space().height(18)).push(original).into()
    }
    pub(super) fn news_list(&self, colors: Colors, t: f32) -> Column<'_, Msg> {
        let p = colors.entrance(stage(t, 0));
        let state = &self.news;
        let page = self.news_rows();
        let opened = page.open(state);
        let NewsPage {
            posts,
            pinned,
            total,
            room_for_more,
            ..
        } = page;
        let shown = posts.len();
        if self.width < 900. && state.selection.is_some() && !posts.is_empty() {
            return column![self.school_reader(p)];
        }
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
            .padding([8, 10])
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
                    Msg::News(if state.error.is_some() {
                        Action::Retry
                    } else {
                        Action::Refresh
                    }),
                    CLEAR,
                )
                .into(),
            )
        };
        let title = row![
            label(format!("{shown}/{total} tin"), 14, p.muted),
            gap(),
            refresh
        ]
        .spacing(8)
        .padding(padding::left(14))
        .align_y(Center);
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
        // Graduation news means nothing before the final year, so its topic is not offered.
        let early = !state.all && !state.saved_only && too_early(state.year, self.now.date());
        let topics: Vec<_> = TOPICS
            .into_iter()
            .filter(|t| !(early && *t == TOPICS[2]))
            .collect();
        let objects = Row::with_children(topics.iter().map(|&topic| {
            let on = state.topic == Some(topic);
            let msg = Msg::News(Action::Topic((!on).then_some(topic)));
            let name = sized(
                topic.replace(" & ", ",\n"),
                12.5,
                if on { p.blue } else { p.muted },
            )
            .font(if on { BOLD } else { MEDIUM })
            .line_height(text::LineHeight::Relative(1.2))
            .align_x(Center);
            let cell = column![strip::picture(topic, 32., on, false), name]
                .spacing(1)
                .align_x(Center)
                .width(Fill);
            let button = p.rounded_btn(cell, msg.clone(), CLEAR, 14).padding([2, 0]);
            hatch::focusable(p, button.width(Fill).height(80), msg, 14.)
        }));
        let objects = strip::strip(objects, topics, state.topic, p.dark());
        let mut header_col = column![objects].width(Fill).spacing(6);
        if let Some(topic) = state.topic {
            header_col = header_col.push(
                row![
                    sized(topic.replace(" & ", " và "), 20., p.ink)
                        .font(BOLD)
                        .width(Fill),
                    p.text_action(
                        label("Xem tất cả", 14, p.blue).font(BOLD),
                        Msg::News(Action::Topic(None))
                    )
                ]
                .padding(padding::left(14))
                .align_y(Center),
            );
        }
        if state.filters || state.saved_only || state.all || posts.is_empty() {
            header_col = header_col.push(audience).push(title);
        }
        if let Some(error) = state.preference_error {
            let amber = self.amber().scale_alpha(p.ink.a);
            let wash = self.amber_wash().scale_alpha(p.ink.a);
            let edge = amber.scale_alpha(0.32);
            header_col = header_col.push(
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
            header_col = header_col.push(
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
            let message = if !state.posts.is_empty() && state.retry_initial {
                "Không cập nhật được tin mới. Đang hiện các tin đã tải trước đó."
            } else {
                error
            };
            header_col = header_col.push(self.notice(p, message));
        }
        let mut list = column![
            widget::sensor(header_col).on_resize(|s| Msg::News(Action::MeasureHeader(s.height)))
        ]
        .width(Fill)
        .max_width(LIST_WIDTH)
        .spacing(4);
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
                    Msg::News(Action::Retry),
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
        if !posts.is_empty() {
            let viewport_h = if state.viewport_h > 0.0 {
                state.viewport_h
            } else {
                self.height.max(400.0)
            };
            let header_h = if state.header_h > 0.0 {
                state.header_h
            } else {
                DEFAULT_HEADER_H
            };
            let win = compute_window(
                shown,
                (state.scroll_y - header_h).max(0.0),
                viewport_h,
                OVERSCAN_PX,
                |i| state.row_height(&posts[i].0.link),
            );
            let mut rendered_rows: Vec<El<'_>> =
                Vec::with_capacity(win.end.saturating_sub(win.start));
            let today = self.now.date();
            let grouped = self.query.trim().is_empty() && !state.saved_only;
            let heading = |i: usize| match i {
                _ if !grouped => None,
                _ if i < pinned => Some("Sắp hết hạn"),
                _ => Some(read::period(posts[i].0.date, today)),
            };
            for (i, (post, reason, due)) in posts.iter().enumerate().take(win.end).skip(win.start) {
                let alpha = self.row_alpha(t, i);
                let p = colors.fade(alpha);
                let active = self.width >= 900. && opened == i;
                let new = reason.is_none() && post.unread(&state.read, today);
                let side: El = match due {
                    Some(due) if i < pinned => Self::leaf(p, due.day, true),
                    _ => strip::picture(post.topic, 37., false, new),
                };
                let near = due.as_ref().filter(|d| !d.expired);
                let topic = state
                    .topic
                    .is_none()
                    .then(|| post.topic.replace(" & ", ", "));
                let about = [topic, reason.map(str::to_lowercase)];
                let mut about = about.into_iter().flatten().collect::<Vec<_>>().join(", ");
                if due.is_some() && !about.is_empty() {
                    about.push_str(", ");
                }
                let mut content = column![
                    // Three lines at most; the reader has the whole title.
                    sized(
                        today::shorten(&read::headline(&post.title), 130),
                        15.5,
                        if reason.is_some() { p.muted } else { p.ink }
                    )
                    .font(if new { BOLD } else { FONT })
                    .line_height(text::LineHeight::Relative(1.32)),
                    (!about.is_empty() || due.is_some()).then(|| row![
                        sized(about, 13.5, p.muted),
                        due.as_ref().map(|d| sized(
                            self.time_left(d),
                            13.5,
                            if near.is_some() { p.blue } else { p.muted }
                        )
                        .font(if near.is_some() { BOLD } else { FONT }))
                    ])
                ]
                .spacing(1)
                .width(Fill);
                if state.failed_link.as_ref() == Some(&post.link) {
                    content = content.push(label(
                        "Không mở được trình duyệt. Bấm Mở bài gốc để thử lại.",
                        14,
                        p.danger,
                    ));
                }
                let msg = Msg::News(Action::Read(Some(post.link.clone())));
                let entry = control(
                    row![
                        container(side).center_x(52),
                        content,
                        if i < pinned {
                            let drop = Msg::News(Action::Ignore(post.link.clone()));
                            let cross = container(icon("close", 13, p.muted)).center(32);
                            p.tip(p.btn(cross, drop, CLEAR).padding(0), "Ẩn tin")
                        } else {
                            sized(
                                format!("{}/{}", post.date.day(), post.date.month()),
                                13.5,
                                p.muted,
                            )
                            .into()
                        }
                    ]
                    .spacing(12)
                    .align_y(Center),
                )
                .on_press(msg.clone())
                .width(Fill)
                .padding(row_padding(7., 10., alpha))
                .style(today::row_style(p, active));
                let mut entry = container(hatch::focusable(p, entry, msg, 15.));
                if active {
                    entry = entry.id("news-open");
                }
                let name = heading(i).filter(|name| i == 0 || heading(i - 1) != Some(*name));
                let slot = column![
                    name.map(|name| container(sized(name, 14., p.muted).font(BOLD))
                        .padding(padding::top(if i == 0 { 2 } else { 14 }).bottom(3).left(14))),
                    entry,
                    space().height(4)
                ];
                let link_show = post.link.clone();
                let link_resize = post.link.clone();
                let measured = widget::sensor(slot)
                    .key_ref(post.link.as_str())
                    .anticipate(1200.)
                    .on_show(move |s| {
                        Msg::News(Action::Measure {
                            link: link_show.clone(),
                            height: s.height,
                        })
                    })
                    .on_resize(move |s| {
                        Msg::News(Action::Measure {
                            link: link_resize.clone(),
                            height: s.height,
                        })
                    });
                rendered_rows.push(measured.into());
            }
            let rows_col = Column::with_children(rendered_rows).width(Fill).spacing(0);
            list = list.push(
                column![
                    space().height(win.top_spacer),
                    self.work_list(p, rows_col),
                    space().height(win.bottom_spacer),
                ]
                .width(Fill)
                .spacing(0),
            );
        }
        let at_end_of_loaded = shown == total;
        if !state.saved_only && shown > 0 {
            if state.loading && state.batches > 0 {
                list = list
                    .push(container(label("Đang tải thêm tin cũ…", 14, p.muted)).center_x(Fill));
            } else if state.error.is_some() && !state.retry_initial {
                let retry = p.btn(
                    label("Thử lại", 14, p.blue),
                    Msg::News(Action::Retry),
                    p.next,
                );
                list = list.push(container(retry).center_x(Fill));
            } else if state.end && at_end_of_loaded && shown > NEWS_PAGE_SIZE {
                list =
                    list.push(container(label("Đã hiển thị hết tin", 14, p.muted)).center_x(Fill));
            } else if !state.end
                && at_end_of_loaded
                && state.batches >= AUTO_FILL_MAX_BATCHES
                && room_for_more
                && self.query.trim().is_empty()
            {
                let more = p.btn(
                    label("Tải thêm tin cũ", 14, p.blue),
                    Msg::News(Action::FetchMore),
                    p.next,
                );
                list = list.push(container(more).center_x(Fill));
            }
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
    // Audience and keyword overrides must not bypass the year requirement.
    if post.topic == TOPICS[2] && !graduation_alerts(year, post.date) {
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
            || (p.has(Fees) && (has("hoc phi") || has("tin dung") || has("vay von")));
    }
    p.has(match post.topic {
        t if t == TOPICS[0] => Academic,
        t if t == TOPICS[2] => Graduation,
        t if t == TOPICS[3] => Admin,
        t if t == TOPICS[4] => Events,
        t if t == TOPICS[5] => Jobs,
        _ => General,
    })
}

// Sources can recover independently. An unseen link from before the previous
// successful poll is backlog, not a new announcement. Feeds only share a date.
fn new_announcements<'a>(
    posts: &'a [Post],
    seen: &[String],
    since: NaiveDate,
    today: NaiveDate,
) -> Vec<&'a Post> {
    posts
        .iter()
        .filter(|p| (since..=today).contains(&p.date) && !seen.contains(&p.link))
        .collect()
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
    let (mut posts, cursor) = fetch_batch(None, studies)?;
    extend_buffered_ready(&mut posts, &cursor);
    if posts.is_empty() {
        return Ok(());
    }
    let mut unique = std::collections::BTreeSet::new();
    posts.retain(|post| unique.insert(post.link.clone()));
    if reminders::save(&platform::data_dir().join("news-front.json"), &pack(&posts)).is_err() {
        crate::shared::errlog::write("Không lưu được nội dung tin trường.");
    }
    let today = Local::now().date_naive();
    // Do not mark future-dated posts seen until their publication day.
    let mut links: Vec<_> = posts
        .iter()
        .filter(|post| post.date <= today)
        .map(|post| post.link.clone())
        .collect();
    if let Some((last, seen)) = previous {
        let since = chrono::DateTime::from_timestamp(last, 0)
            .map(|t| t.with_timezone(&Local).date_naive())
            .unwrap_or(today);
        let mut new = new_announcements(&posts, &seen, since, today);
        if let Ok(index) = reminders::grouping::Index::load(&platform::data_dir()) {
            new.extend(posts.iter().filter(|post| {
                post.date <= today
                    && post.complete
                    && seen.contains(&post.link)
                    && index.changed_news(&post.link, &post.title, &post.text())
            }));
        }
        let year = if !new.is_empty()
            && (!p.has(AllStudents) || new.iter().any(|post| post.topic == TOPICS[2]))
        {
            detect(sites.to_vec()).ok().flatten().or_else(saved_intake)
        } else {
            None
        };
        let hidden = ignored();
        for post in new
            .into_iter()
            .filter(|post| !hidden.contains(&post.link) && wanted(post, p, studies, year))
        {
            pending
                .details
                .news
                .insert(post.link.clone(), post.evidence());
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

    #[test]
    fn the_first_sample_post_never_expires() {
        let today = NaiveDate::from_ymd_opt(2040, 6, 1).unwrap();
        let post = &State::samples(today).posts[0];
        let now = today.and_hms_opt(12, 0, 0).unwrap();
        assert!(
            personal::deadlines(&post.title, &post.text(), now)
                .iter()
                .any(|h| !h.expired)
        );
    }

    #[test]
    fn article_lines_are_kept_and_read_as_before() {
        let html = r#"<article><div><div>Nội dung như sau:</div><div><br></div>
            <div><b>1. Thời gian:</b> 05/7/2027 –
            13/8/2027</div><ul><li><p>Miễn phí</p></li><li>Có <b>chứng nhận</b></li></ul>
            Hạn chót<br/>25/12/2026</div></article>"#;
        let post = |source: String| Post {
            source,
            ..State::samples(NaiveDate::from_ymd_opt(2026, 12, 20).unwrap()).posts[0].clone()
        };
        let post = post(sources::clean_source(html));
        assert_eq!(
            post.source,
            "Nội dung như sau:\n1. Thời gian: 05/7/2027 – 13/8/2027\n\tMiễn phí\n\tCó chứng nhận\nHạn chót\n25/12/2026"
        );
        // What the date and change readers get is the plain run of words they always got.
        let flat = plain(content(html));
        assert_eq!(
            post.text(),
            flat.split_whitespace().collect::<Vec<_>>().join(" ")
        );

        let p = LIGHT;
        let texts = |line| {
            spans(line, p)
                .iter()
                .map(|s| (s.text.to_string(), s.link.clone()))
                .collect::<Vec<_>>()
        };
        assert_eq!(texts("Đối tượng: khoá 2025")[0].0, "Đối tượng:");
        assert_eq!(texts("từ 7:30 đến 9:00").len(), 1);
        let url = "https://bit.ly/a";
        assert_eq!(
            texts("Xem https://bit.ly/a."),
            [
                ("Xem ".into(), None),
                (url.into(), Some(url.into())),
                (".".into(), None)
            ]
        );
    }

    #[test]
    fn tables_keep_their_rows_and_the_readers_keep_their_lines() {
        let html = r#"<article><p>2.1. Quy trình:</p><table><colgroup><col></colgroup><tbody>
            <tr><td><p><strong>Bước</strong></p></td><td><p>Nội dung</p></td><td><p>Thời gian</p></td></tr>
            <tr><td colspan="3"><p>MIỄN 100%</p></td></tr>
            <tr><td rowspan="2">1.&nbsp;</td><td><p>Đơn</p><ul><li><p>Bản sao</p></li></ul></td><td>07 ngày</td></tr>
            <tr><td></td><td>Cuối kỳ</td></tr><tr><td> </td><td></td><td></td></tr>
            </tbody></table><table><tr><td>Nơi nhận:<br>Sinh viên</td><td><b>TRƯỞNG PHÒNG</b></td></tr></table>
            <p>Hết</p></article>"#;
        let post = Post {
            source: sources::clean_source(html),
            ..State::samples(NaiveDate::from_ymd_opt(2026, 12, 20).unwrap()).posts[0].clone()
        };
        assert_eq!(
            post.lines().1,
            "2.1. Quy trình:\nBước\nNội dung\nThời gian\nMIỄN 100%\n1.\nĐơn\n\tBản sao\n07 ngày\nCuối kỳ\nNơi nhận:\nSinh viên TRƯỞNG PHÒNG\nHết"
        );
        let blocks = post.blocks();
        let [Block::Line { .. }, Block::Table { rows }, rest @ ..] = &blocks[..] else {
            panic!("no table: {:?}", post.source)
        };
        // The signature stays text.
        assert_eq!(rest.len(), 3);
        let cells: Vec<Vec<_>> = rows
            .iter()
            .map(|r| {
                r.iter()
                    .map(|c| (c.text.as_str(), c.span, c.joined))
                    .collect()
            })
            .collect();
        assert_eq!(
            cells,
            [
                vec![
                    ("Bước", 1, false),
                    ("Nội dung", 1, false),
                    ("Thời gian", 1, false)
                ],
                vec![("MIỄN 100%", 3, false)],
                vec![
                    ("1.", 1, false),
                    ("Đơn\n• Bản sao", 1, false),
                    ("07 ngày", 1, false)
                ],
                vec![("", 1, true), ("", 1, false), ("Cuối kỳ", 1, false)],
            ]
        );
        let widths = column_widths(rows, 400.);
        assert!(
            widths[0] >= 54 && widths.iter().sum::<u16>() <= 403,
            "{widths:?}"
        );
        assert!(column_widths(rows, 100.).iter().sum::<u16>() > 100);
        // A page that ends inside a table is still read.
        assert_eq!(
            sources::clean_source("<article><table><tr><td>a</td><td>b</td></tr><tr><td>c"),
            "a b\nc"
        );
    }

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
    fn chat_news_uses_saved_articles_once_and_respects_ignored_links() {
        let mut state = State::default();
        let mut post = parse(SAMPLE).unwrap().remove(0);
        post.title = "Thông báo".into();
        post.body = "hoc bong toan phan".into();
        let mut saved = post.clone();
        saved.link.push_str("saved/");
        state.posts.push(post.clone());
        state.saved = vec![post.clone(), saved.clone()];
        assert_eq!(state.chat_posts().count(), 2);
        state.ignored.insert(post.link);
        let results = state.chat_posts().collect::<Vec<_>>();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].link, saved.link);
        assert!(results[0].chat_text().contains("hoc bong toan phan"));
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
    fn graduation_settings_and_delivery_wait_for_fourth_year() {
        use crate::alerts::{Flag::*, Preferences};
        let mut prefs = Preferences::default();
        prefs.flags.insert(AllStudents);
        prefs.keywords = "FIT".into();
        let mut post = parse(SAMPLE).unwrap().remove(0);
        post.topic = TOPICS[2];
        for (year, month, day, eligible) in [
            (None, 9, 1, false),
            (Some(2024), 9, 1, false),
            (Some(2023), 8, 31, false),
            (Some(2023), 9, 1, true),
            (Some(2022), 9, 1, true),
        ] {
            post.date = NaiveDate::from_ymd_opt(2026, month, day).unwrap();
            assert_eq!(
                alert_topics(year, post.date).any(|(f, _)| f == Graduation),
                eligible
            );
            assert_eq!(wanted(&post, &prefs, &Studies::default(), year), eligible);
        }
    }

    #[test]
    fn recovered_feeds_do_not_notify_old_posts_or_reverse_new_ones() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 20).unwrap();
        let posts: Vec<_> = [1, 0, -1, -2, -17, -20, -43]
            .into_iter()
            .map(|days| {
                let mut post = parse(SAMPLE).unwrap().remove(0);
                post.date = today + chrono::Duration::days(days);
                post.link = days.to_string();
                post
            })
            .collect();
        let new = new_announcements(
            &posts,
            &["-1".into()],
            today - chrono::Duration::days(2),
            today,
        );
        assert_eq!(
            new.iter().map(|p| p.link.as_str()).collect::<Vec<_>>(),
            ["0", "-2"]
        );
        assert_eq!(new_announcements(&posts, &[], today, today).len(), 1);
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
        assert!(article_words(&long).1.ends_with("chu chu"));
        // A long article is kept to its last line.
        let long = format!("{long}<p>Dòng cuối.</p>");
        assert!(sources::clean_source(&long).ends_with("\nDòng cuối."));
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
        let (mut posts, mut cursor) = fetch_batch(None, &studies).unwrap();
        for _ in 0..2 {
            if cursor.is_exhausted() {
                break;
            }
            let (more, next) = fetch_batch(Some(&cursor), &studies).unwrap();
            posts.extend(more);
            cursor = next;
        }
        for post in posts {
            println!(
                "{:?} | {} | {} | files: {}",
                post.hidden(&studies, Some(2024)),
                post.topic,
                post.title.chars().take(60).collect::<String>(),
                post.files.chars().take(70).collect::<String>()
            );
        }
    }

    #[test]
    #[ignore = "reads the school site"]
    fn live_article_body() {
        let (posts, _) = fetch_batch(None, &Studies::default()).unwrap();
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
            for hint in personal::deadlines(&post.title, &post.text(), Local::now().naive_local()) {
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
        assert_eq!(saved[0].origin, "hcmus");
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
        let g = app.news.fetch_gen;
        let _ = app.news_action(Action::Loaded {
            generation: g,
            reset: true,
            result: Err(NETWORK),
        });
        assert_eq!(app.news.posts.len(), 2);
        assert!(app.news.retry_initial);
        let mut refresh_posts = feed("/new/").unwrap();
        let updated = SAMPLE.replace("/tin/", "/old/").replace("FIT", "Updated");
        refresh_posts.extend(parse(&updated).unwrap());
        let _ = app.news_action(Action::Loaded {
            generation: g,
            reset: true,
            result: Ok((refresh_posts, sources::FeedCursor::has_more_for_test())),
        });
        assert_eq!(app.news.posts.len(), 2);
        assert_eq!(app.news.batches, 1);
        assert!(!app.news.end);
        assert_eq!(app.news.posts[1].title, "Updated & HCMUS");
        let _ = app.news_action(Action::Loaded {
            generation: g,
            reset: false,
            result: Err(NETWORK),
        });
        assert_eq!(app.news.posts.len(), 2);
        assert!(!app.news.retry_initial);
        let _ = app.news_action(Action::Loaded {
            generation: g,
            reset: false,
            result: Ok((feed("/third/").unwrap(), sources::FeedCursor::exhausted())),
        });
        assert_eq!(app.news.posts.len(), 3);
        assert!(app.news.posts[2].link.ends_with("/third/"));
        assert!(app.news.end);
        let _ = app.news_action(Action::Loaded {
            generation: g,
            reset: true,
            result: Ok((vec![], sources::FeedCursor::exhausted())),
        });
        assert!(app.news.posts.is_empty());
        assert!(app.news.end);
    }

    #[test]
    fn cache_discards_posts_beyond_sixty_and_bookmarks_cap_at_thirty() {
        let posts: Vec<_> = (0..75)
            .map(|i| {
                parse(&SAMPLE.replace("/tin/", &format!("/post-{i}/")))
                    .unwrap()
                    .remove(0)
            })
            .collect();
        let saved = unpack(&pack(&posts));
        assert_eq!(saved.len(), CACHE_LIMIT);
        assert_eq!(saved.last().unwrap().link, posts[CACHE_LIMIT - 1].link);

        let mut app = App::new(true).0;
        app.news.posts = posts;
        for i in 0..SAVED_LIMIT {
            let link = app.news.posts[i].link.clone();
            let _ = app.news_action(Action::Bookmark(link));
            assert!(app.news.preference_error.is_none());
        }
        assert_eq!(app.news.saved.len(), SAVED_LIMIT);
        let extra = app.news.posts[SAVED_LIMIT].link.clone();
        let _ = app.news_action(Action::Bookmark(extra));
        assert_eq!(app.news.saved.len(), SAVED_LIMIT);
        assert!(app.news.preference_error.is_some());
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
    fn infinite_scroll_reveals_locally_without_duplicates_and_search_stays_local() {
        let mut app = App::new(true).0;
        let _ = app.update(Msg::Section(NEWS));
        app.width = 640.;
        app.height = 460.;
        let mut posts: Vec<_> = (0..CACHE_LIMIT)
            .map(|i| {
                parse(&SAMPLE.replace("/tin/", &format!("/post-{i}/")))
                    .unwrap()
                    .remove(0)
            })
            .collect();
        posts.last_mut().unwrap().title = "Thông tin đặc biệt".into();
        posts.last_mut().unwrap().words = words("Thông tin đặc biệt");
        app.news.posts = unpack(&pack(&posts));
        let page = app.news_rows();
        let shown = page.posts.len();
        assert_eq!(shown, NEWS_PAGE_SIZE);
        assert_eq!(page.total, CACHE_LIMIT);

        // Threshold > 300px ignored.
        let _ = app.news_action(Action::Scroll {
            shown,
            batches: 0,
            remaining: 301.,
            offset_y: 0.,
            viewport_h: 460.,
        });
        assert_eq!(app.news_rows().posts.len(), shown);

        // Near bottom reveals the next 20 items cleanly.
        let _ = app.news_action(Action::Scroll {
            shown,
            batches: 0,
            remaining: 150.,
            offset_y: 0.,
            viewport_h: 460.,
        });
        assert_eq!(app.news_rows().posts.len(), shown + NEWS_PAGE_SIZE);
        // Duplicate scroll frame with stale shown count is ignored.
        let _ = app.news_action(Action::Scroll {
            shown,
            batches: 0,
            remaining: 120.,
            offset_y: 0.,
            viewport_h: 460.,
        });
        assert_eq!(app.news_rows().posts.len(), shown + NEWS_PAGE_SIZE);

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
        let _ = app.news_action(Action::Scroll {
            shown,
            batches: 0,
            remaining: 150.,
            offset_y: 0.,
            viewport_h: 460.,
        });
        assert_eq!(app.news_rows().posts.len(), shown + NEWS_PAGE_SIZE);
        let _ = app.news_action(Action::Topic(Some(TOPICS[1])));
        assert_eq!(app.news_rows().posts.len(), shown);
    }

    #[test]
    fn sparse_topics_fill_the_window_and_stop_when_the_view_changes() {
        let mut app = App::new(true).0;
        app.section = NEWS;
        app.studies.faculty = Some(FACULTIES[0]);
        app.studies.program = Some(TALENT);
        app.news.checked = true;
        app.news.batches = 1;
        app.news.cursor = Some(sources::FeedCursor::has_more_for_test());
        app.news.posts = vec![parse(SAMPLE).unwrap().remove(0); 30];
        for post in &mut app.news.posts[..4] {
            post.topic = TOPICS[0];
        }
        // Posts reach back far enough only once one is three weeks old.
        let today = app.now.date();
        for post in &mut app.news.posts {
            post.date = today;
        }
        app.news.posts[29].date = today - chrono::Days::new(20);
        assert!(app.news.shallow(today));
        app.news.posts[29].date = today - chrono::Days::new(21);
        assert!(!app.news.shallow(today));
        app.news.fresh = app.news.posts.len();
        app.preview = false;
        app.width = 1000.;
        app.height = 460.;
        let _ = app.news_action(Action::Topic(Some(TOPICS[0])));
        assert!(!app.news.loading);
        let _ = app.update(Msg::Resize(Size::new(1000., 780.)));
        assert!(app.news.loading);
        let g = app.news.fetch_gen;
        let _ = app.news_action(Action::Loaded {
            generation: g,
            reset: false,
            result: Ok((
                parse(&SAMPLE.replace("/tin/", "/other/")).unwrap(),
                sources::FeedCursor::has_more_for_test(),
            )),
        });
        assert!(app.news.loading);
        let _ = app.news_action(Action::Topic(Some(TOPICS[1])));
        let _ = app.news_action(Action::Loaded {
            generation: g,
            reset: false,
            result: Ok((
                parse(&SAMPLE.replace("/tin/", "/next/")).unwrap(),
                sources::FeedCursor::has_more_for_test(),
            )),
        });
        assert!(!app.news.loading);
        let _ = app.news_action(Action::Topic(Some(TOPICS[0])));
        assert!(app.news.loading);
        let _ = app.news_action(Action::Loaded {
            generation: g,
            reset: false,
            result: Err(NETWORK),
        });
        assert!(!app.news.loading);
        assert!(!app.news.retry_initial);
        let _ = app.news_action(Action::Retry);
        assert!(app.news.loading);
        let _ = app.news_action(Action::Loaded {
            generation: g,
            reset: false,
            result: Ok((vec![], sources::FeedCursor::has_more_for_test())),
        });
        assert!(app.news.loading);
        let _ = app.news_action(Action::Loaded {
            generation: g,
            reset: false,
            result: Ok((vec![], sources::FeedCursor::has_more_for_test())),
        });
        assert_eq!(app.news.batches, AUTO_FILL_MAX_BATCHES);
        // Stops auto-filling once AUTO_FILL_MAX_BATCHES is reached.
        assert!(!app.news.loading);
        let _ = app.news_action(Action::FetchMore);
        assert!(app.news.loading);
        let _ = app.news_action(Action::Loaded {
            generation: g,
            reset: false,
            result: Ok((vec![], sources::FeedCursor::exhausted())),
        });
        assert!(!app.news.loading);
        assert!(app.news.end);
    }

    #[test]
    fn paging_deduplicates_and_keeps_news_on_failure() {
        let mut app = App::new(true).0;
        let _ = app.update(Msg::Section(NEWS));
        let _ = app.update(Msg::Search("hcmus".into()));
        assert_eq!(app.suggestion_count(), 0);
        let g = app.news.fetch_gen;
        let _ = app.news_action(Action::Loaded {
            generation: g,
            reset: true,
            result: Ok((
                parse(SAMPLE).unwrap(),
                sources::FeedCursor::has_more_for_test(),
            )),
        });
        let _ = app.news_action(Action::Loaded {
            generation: g,
            reset: false,
            result: Err(NETWORK),
        });
        assert_eq!(app.news.posts.len(), 1);
        assert!(!app.news.retry_initial);
        let _ = app.news_action(Action::Loaded {
            generation: g,
            reset: false,
            result: Ok((parse(SAMPLE).unwrap(), sources::FeedCursor::exhausted())),
        });
        assert_eq!(app.news.posts.len(), 1);
        assert!(app.news.end);
        let stale_gen = app.news.fetch_gen;
        app.news.invalidate_profile();
        let _ = app.news_action(Action::Loaded {
            generation: stale_gen,
            reset: true,
            result: Ok((
                parse(&SAMPLE.replace("/tin/", "/stale/")).unwrap(),
                sources::FeedCursor::exhausted(),
            )),
        });
        assert_eq!(app.news.posts.len(), 1);
        let _ = app.news_action(Action::Intake(0, Ok(Some(2024))));
        assert!(app.news.year.is_none());
        assert_eq!(preferences("news", "date").0, NEWS);
    }

    #[test]
    fn cursor_pagination_urls_and_parser_cursors() {
        let wp_spec = sources::SourceSpec {
            origin: "hcmus",
            kind: sources::Kind::WpJson,
            url: "https://hcmus.edu.vn/wp-json/wp/v2/posts?categories=3&per_page=2&_fields=date,link,title,content",
            limit: 2,
            timeout_secs: 10,
            paginated: true,
            force_jobs: false,
        };
        assert_eq!(
            sources::source_url_for(wp_spec, &sources::SourceCursor::Initial).as_deref(),
            Some(wp_spec.url)
        );
        assert_eq!(
            sources::source_url_for(
                wp_spec,
                &sources::SourceCursor::BeforeTimestamp("2026-12-10T08:00:00+07:00".into()),
            )
            .as_deref(),
            Some(
                "https://hcmus.edu.vn/wp-json/wp/v2/posts?categories=3&per_page=2&_fields=date,link,title,content&before=2026-12-10T08:00:00%2B07:00"
            )
        );
        assert!(sources::source_url_for(wp_spec, &sources::SourceCursor::Exhausted).is_none());

        let chem_spec = sources::SourceSpec {
            origin: "hoa",
            kind: sources::Kind::ChemJson,
            url: "https://chemistry.hcmus.edu.vn/api/blog-posts?size=10&sort=id,desc",
            limit: 10,
            timeout_secs: 10,
            paginated: true,
            force_jobs: false,
        };
        assert_eq!(
            sources::source_url_for(chem_spec, &sources::SourceCursor::LessThanId(30101))
                .as_deref(),
            Some(
                "https://chemistry.hcmus.edu.vn/api/blog-posts?size=10&sort=id,desc&id.lessThan=30101"
            )
        );

        let ctsv_spec = sources::SourceSpec {
            origin: "ctsv",
            kind: sources::Kind::CtsvJson,
            url: "https://ctsv.hcmus.edu.vn/api/news",
            limit: 10,
            timeout_secs: 10,
            paginated: true,
            force_jobs: false,
        };
        assert_eq!(
            sources::source_url_for(
                ctsv_spec,
                &sources::SourceCursor::CtsvPage {
                    next_page: 2,
                    total_pages: 5,
                },
            )
            .as_deref(),
            Some("https://ctsv.hcmus.edu.vn/api/news?page=2&limit=10")
        );

        let wp_json = r#"[
            {"date":"2026-12-15T10:00:00","link":"https://hcmus.edu.vn/p1/","title":{"rendered":"Tin 1"},"content":{"rendered":"<p>Noi dung 1</p>"}},
            {"date":"2026-12-10T07:30:00","link":"https://hcmus.edu.vn/p2/","title":{"rendered":"Tin 2"},"content":{"rendered":"<p>Noi dung 2</p>"}}
        ]"#;
        let (wp_posts, oldest_ts, raw_len) =
            sources::parse_wp_json_with_cursor(wp_json, "hcmus", false).unwrap();
        assert_eq!(wp_posts.len(), 2);
        assert_eq!(raw_len, 2);
        assert_eq!(oldest_ts.as_deref(), Some("2026-12-10T07:30:00"));

        let chem_json = r#"[
            {"id":30120,"blogPostSlug":"a","blogPostTitleVi":"Hoa 1","timeToPublish":"2026-12-12T00:00:00Z","blogPostDescriptionVi":"Mo ta"},
            {"id":30101,"blogPostSlug":"b","blogPostTitleVi":"Hoa 2","timeToPublish":"2026-12-08T00:00:00Z","blogPostDescriptionVi":"Mo ta 2"}
        ]"#;
        let (chem_posts, min_id, chem_raw) =
            sources::parse_chem_json_with_cursor(chem_json, false).unwrap();
        assert_eq!(chem_posts.len(), 2);
        assert_eq!(chem_raw, 2);
        assert_eq!(min_id, Some(30101));

        let ctsv_json = r#"{
            "meta":{"total":15,"page":1,"limit":10,"totalPages":3},
            "data":[
                {"categoryId":10,"slug":"sdh","title":"Thac si","createdAt":"2026-12-14T00:00:00Z","content":"abc"},
                {"categoryId":1,"slug":"hb","title":"Hoc bong DH","createdAt":"2026-12-13T00:00:00Z","content":"<p>Sinh vien</p>","attachments":[{"fileName":"ds-K2024.pdf"}]}
            ]
        }"#;
        let (ctsv_posts, total_pages, ctsv_raw) =
            sources::parse_ctsv_json_with_cursor(ctsv_json).unwrap();
        assert_eq!(total_pages, 3);
        assert_eq!(ctsv_raw, 2);
        assert_eq!(ctsv_posts.len(), 1);
        assert_eq!(ctsv_posts[0].files, "ds k2024 pdf");

        let phys_json = r#"{
            "hasMore":true,
            "items":[{"slug":"vat-ly-1","title":{"vi":"Thong bao vat ly"},"publishedAt":"2026-12-11T00:00:00Z","excerpt":{"vi":"Tom tat"}}]
        }"#;
        let (phys_posts, has_more, phys_raw) =
            sources::parse_phys_json_with_cursor(phys_json, false).unwrap();
        assert!(has_more);
        assert_eq!(phys_raw, 1);
        assert_eq!(phys_posts[0].origin, "vatly");
    }

    #[test]
    fn multi_host_links_html_entities_and_balanced_content() {
        for host in sources::ALLOWED_HOSTS {
            let link = format!("https://{host}/thong-bao/test");
            assert_eq!(sources::school_link(&link).as_deref(), Some(link.as_str()));
        }
        assert!(sources::school_link("http://fit.hcmus.edu.vn/a").is_none());
        assert!(sources::school_link("https://evil.example.org/a").is_none());
        assert!(sources::school_link("https://me@hcmus.edu.vn/a").is_none());
        assert!(sources::school_link("https://hcmus.edu.vn:8443/a").is_none());

        assert_eq!(
            sources::unescape_html("K&#x1EBF; ho&#7841;ch &ecirc; &agrave; &ndash; 2026"),
            "Kế hoạch ê à – 2026"
        );

        let vlhn_html = r#"<html><body>
            <div itemprop="articleBody"><div class="inner"><p>Thông báo thực tập đại học</p></div></div>
            <div class="sidebar"><h4>Bảo vệ luận án tiến sĩ</h4></div>
        </body></html>"#;
        let body = plain(sources::extract_content(vlhn_html));
        assert!(body.contains("Thông báo thực tập đại học"), "{body}");
        assert!(!body.contains("tiến sĩ"), "{body}");

        for &f in &*FACULTIES {
            let specs = sources::specs_for(&Studies {
                faculty: Some(f),
                major: None,
                program: Some(STANDARD),
            });
            assert!(specs.iter().any(|s| s.origin == f.key), "{}", f.key);
            assert!(specs.iter().any(|s| s.origin == "ktdbcl"));
        }
        let fit_std = sources::specs_for(&Studies {
            faculty: Some(FACULTIES[0]),
            major: None,
            program: Some(STANDARD),
        });
        assert!(!fit_std.iter().any(|s| s.origin == "ctda"));
        let fit_en = sources::specs_for(&Studies {
            faculty: Some(FACULTIES[0]),
            major: None,
            program: Some(ENGLISH),
        });
        assert!(fit_en.iter().any(|s| s.origin == "ctda"));
        assert!(
            !fit_en
                .iter()
                .any(|s| s.url.contains("thong-bao-he-chinh-quy"))
        );

        let chem_1 = sources::specs_for(&Studies {
            faculty: Some(FACULTIES[5]),
            major: Some(FACULTIES[5].majors[0]),
            program: Some(STANDARD),
        });
        assert!(chem_1.iter().any(|s| s.url.contains("1603")));
        let phys_ocean = sources::specs_for(&Studies {
            faculty: Some(FACULTIES[2]),
            major: Some(FACULTIES[2].majors[5]),
            program: Some(STANDARD),
        });
        assert!(
            phys_ocean
                .iter()
                .any(|s| s.url.contains("oceanology") && s.timeout_secs == 2)
        );
    }

    #[test]
    fn upgraded_undergrad_filters_and_jobs_topic() {
        let make = |title: &str, body: &str, origin: &str, topic_str: &'static str| Post {
            title: title.into(),
            link: "https://hcmus.edu.vn/test/".into(),
            date: NaiveDate::from_ymd_opt(2026, 12, 10).unwrap(),
            topic: topic_str,
            words: words(title),
            tags: words(title),
            body: words(body),
            complete: false,
            source: String::new(),
            files: String::new(),
            fetched: 0,
            origin: origin.into(),
        };
        let std_cntt = Studies {
            faculty: Some(FACULTIES[0]),
            major: Some(FACULTIES[0].majors[4]), // Trí tuệ nhân tạo
            program: Some(STANDARD),
        };
        assert_eq!(
            make(
                "Tuyển viên chức giảng viên năm 2026",
                "",
                "hcmus",
                TOPICS[3]
            )
            .hidden(&std_cntt, Some(2024)),
            Some("Viên chức & giảng viên")
        );
        assert_eq!(
            make("Tuyển sinh trình độ thạc sĩ đợt 2", "", "hcmus", TOPICS[0])
                .hidden(&std_cntt, Some(2024)),
            Some("Sau đại học")
        );
        assert_eq!(
            make(
                "Thông báo chuyển tiếp sinh viên đại học lên thạc sĩ",
                "",
                "cntt",
                TOPICS[0]
            )
            .hidden(&std_cntt, Some(2023)),
            None
        );
        assert_eq!(
            make("Thời khóa biểu HK1", "", "ctda", TOPICS[0]).hidden(&std_cntt, Some(2024)),
            Some("Chương trình khác")
        );
        assert_eq!(
            make(
                "Trang bị công nghệ tiên tiến cho phòng lab",
                "",
                "hcmus",
                TOPICS[4]
            )
            .hidden(&std_cntt, Some(2024)),
            None
        );
        assert_eq!(
            make("Học phí Chương trình Tiên tiến", "", "hcmus", TOPICS[1])
                .hidden(&std_cntt, Some(2024)),
            Some("Chương trình khác")
        );
        let toan = Studies {
            faculty: Some(FACULTIES[1]),
            major: Some(FACULTIES[1].majors[0]), // Toán học
            program: Some(STANDARD),
        };
        assert_eq!(
            make(
                "Đăng ký chuyên ngành Khoa học Dữ liệu",
                "",
                "toan",
                TOPICS[0]
            )
            .hidden(&toan, Some(2024)),
            Some("Khác ngành")
        );
        assert_eq!(
            make(
                "Ngày hội việc làm công nghệ",
                "dành cho sinh viên từ năm 3 trở lên",
                "cntt",
                TOPICS[5],
            )
            .hidden(&std_cntt, Some(2026)),
            None
        );
        assert_eq!(
            topic(&words(
                "Công ty ABC tuyển dụng thực tập sinh AI Intern 2026"
            )),
            TOPICS[5]
        );
        let mut balanced = crate::alerts::Preferences::default();
        balanced.preset(crate::alerts::Mode::Balanced);
        let mut full = crate::alerts::Preferences::default();
        full.preset(crate::alerts::Mode::Full);
        let job_post = make("Tuyển thực tập sinh", "", "cntt", TOPICS[5]);
        assert!(!wanted(&job_post, &balanced, &std_cntt, Some(2026)));
        assert!(wanted(&job_post, &full, &std_cntt, Some(2026)));

        let lang_reg =
            "Quy định về việc học ngoại ngữ và chuẩn trình độ ngoại ngữ khi tốt nghiệp đại học";
        let reg_topic = topic(&words(lang_reg));
        assert_eq!(reg_topic, TOPICS[0]);
        assert_eq!(
            make(lang_reg, "", "hcmus", reg_topic).hidden(&std_cntt, Some(2025)),
            None
        );
        assert_eq!(
            make(
                "Buổi phỏng vấn ứng viên bậc Thạc sĩ và Tiến sĩ",
                "giữa Đại học Houston và sinh viên, học viên Trường ĐH KHTN",
                "dtvt",
                TOPICS[4],
            )
            .hidden(&std_cntt, Some(2024)),
            None
        );
        assert_eq!(
            make(
                "Học bổng Tiến sĩ toàn phần",
                "tuyển các bạn sinh viên muốn apply Đã hoàn thành bằng Thạc sĩ",
                "vatlieu",
                TOPICS[1],
            )
            .hidden(&std_cntt, Some(2024)),
            Some("Sau đại học")
        );
        assert_eq!(
            make(
                "Học bổng Thắp sáng ước mơ",
                "đối với sinh viên năm 2 trở lên điều kiện đối với sinh viên năm 1",
                "diachat",
                TOPICS[1],
            )
            .hidden(&std_cntt, Some(2026)),
            None
        );
        assert_eq!(
            make(
                "Chương trình trao đổi sinh viên",
                "chi phí lưu trú và văn hóa toàn cầu tại đại học khoa học tự nhiên",
                "hcmus",
                TOPICS[4],
            )
            .hidden(&std_cntt, Some(2024)),
            None
        );

        let mut b03 = make(
            "Quyết định về chuẩn trình độ ngoại ngữ",
            "Áp dụng từ khóa tuyển năm 2026.",
            "hcmus",
            TOPICS[0],
        );
        b03.files = "QD-2464_QD-chuan-NN-2026_DT_TN-1.pdf QD-2465_QD-chuan-NN-2026_de-an-cac-nganh_tru-CNTT-1.pdf QD-2466_QD-chuan-NN-2026_CNTT-TCTA-1.pdf QD-2467_QD-chuan-NN-2026_KHMT_TT-1.pdf".into();
        for program in [STANDARD, TALENT, ENGLISH, ADVANCED] {
            let mut profile = std_cntt;
            profile.program = Some(program);
            assert_eq!(b03.hidden(&profile, Some(2024)), None, "{program:?}");
        }

        let mut b04 = make(
            "Thông báo chương trình trao đổi sinh viên",
            "Thời gian: từ tháng 01/2027 đến tháng 05/2027. Điều kiện: Đang là sinh viên năm cuối hoặc năm áp cuối trong thời gian trao đổi",
            "hcmus",
            TOPICS[4],
        );
        b04.date = NaiveDate::from_ymd_opt(2026, 7, 27).unwrap();
        assert_eq!(b04.hidden(&std_cntt, Some(2024)), None);
        assert_eq!(b04.hidden(&std_cntt, Some(2025)), Some("Khóa khác"));
    }

    #[test]
    fn gzip_response_decoding_and_limit_guard() {
        use flate2::Compression;
        use flate2::write::GzEncoder;
        use std::io::Write;

        let plain = b"Xin chao HCMUS! ".repeat(20);
        assert_eq!(
            sources::decode_response_body(&plain[..], false, plain.len()).as_deref(),
            Some(std::str::from_utf8(&plain).unwrap())
        );
        assert!(sources::decode_response_body(&plain[..], false, plain.len() - 1).is_none());

        let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(&plain).unwrap();
        let gz = encoder.finish().unwrap();
        assert_eq!(
            sources::decode_response_body(&gz[..], true, plain.len()).as_deref(),
            Some(std::str::from_utf8(&plain).unwrap())
        );

        let bomb_src = b"A".repeat(4096);
        let mut bomb_enc = GzEncoder::new(Vec::new(), Compression::best());
        bomb_enc.write_all(&bomb_src).unwrap();
        let bomb_gz = bomb_enc.finish().unwrap();
        assert!(bomb_gz.len() < 200);
        assert!(sources::decode_response_body(&bomb_gz[..], true, 1024).is_none());
    }

    #[test]
    fn http_validator_cache_stores_and_evicts() {
        sources::clear_http_cache();
        for i in 0..33 {
            sources::http_cache_store(
                &format!("https://hcmus.edu.vn/p/{i}"),
                Some(format!("\"e{i}\"")),
                Some("Wed, 18 Dec 2026 00:00:00 GMT".into()),
                format!("body-{i}"),
            );
        }
        assert!(sources::http_cache_lookup("https://hcmus.edu.vn/p/0").is_none());
        let last = sources::http_cache_lookup("https://hcmus.edu.vn/p/32").unwrap();
        assert_eq!(last.0.as_deref(), Some("\"e32\""));
        assert_eq!(last.2, "body-32");
        sources::clear_http_cache();
    }

    #[test]
    fn only_duties_and_chosen_posts_stand_on_top() {
        let mut app = App::new(true).0;
        let day = app.now.date() + chrono::Days::new(3);
        let post = |title: &str, topic: &'static str| Post {
            title: title.into(),
            source: format!("Hạn đăng ký đến hết ngày {}.", day.format("%d/%m/%Y")),
            link: format!("https://hcmus.edu.vn/{}", words(title).replace(' ', "-")),
            date: app.now.date(),
            topic,
            ..parse(SAMPLE).unwrap().remove(0)
        };
        app.news.posts = vec![
            post("Hội thảo Singapore", TOPICS[4]),
            post("Nộp học phí học kỳ 2", TOPICS[1]),
            post("Học bổng doanh nghiệp", TOPICS[1]),
        ];
        app.news.posts_rev += 1;
        let top = |app: &App| {
            let page = app.news_rows();
            let on_top = page.posts.iter().take(page.pinned);
            on_top.map(|p| p.0.title.clone()).collect::<Vec<_>>()
        };
        assert_eq!(top(&app), ["Nộp học phí học kỳ 2"]);
        app.news.saved = vec![app.news.posts[0].clone()];
        assert_eq!(top(&app), ["Hội thảo Singapore", "Nộp học phí học kỳ 2"]);
        app.news.saved.clear();
        app.news.topic = Some(TOPICS[1]);
        assert_eq!(top(&app), ["Nộp học phí học kỳ 2", "Học bổng doanh nghiệp"]);
        app.section = NEWS;
        let _ = app.update(Msg::Escape);
        assert_eq!(app.news.topic, None);
        let fees = app.news.posts[1].link.clone();
        let _ = app.news_action(Action::Ignore(fees));
        assert!(top(&app).is_empty());
    }

    #[test]
    fn a_deadline_from_a_later_post_moves_only_when_accepted() {
        let mut app = App::new(true).0;
        app.changes.clear();
        app.personal = serde_json::from_str(
            r#"[{"id":1,"title":"Nộp hồ sơ xét học bổng học kỳ 1","course":"","due":"17:00 18/12/2099","note":"","done":false,"source":"https://fit.hcmus.edu.vn/cu"}]"#,
        )
        .unwrap();
        let post = |source: &str, link: &str| Post {
            title: "Gia hạn nộp hồ sơ xét học bổng học kỳ 1".into(),
            source: source.into(),
            link: link.into(),
            date: app.now.date(),
            ..parse(SAMPLE).unwrap().remove(0)
        };
        app.news.posts = vec![post(
            "Hạn nộp đến ngày 23/12/2099.",
            "https://fit.hcmus.edu.vn/moi",
        )];
        app.scan_changes();
        assert_eq!(app.tasks_from_news()[0].2, "17:00 18/12/2099");
        let id = app.changes[0].id.clone();
        let accept = |app: &mut App| {
            let _ = app.update(Msg::Adjust(adjust::Action::Accept(0)));
        };
        // A day without an hour waits for the student's own.
        accept(&mut app);
        assert_eq!(app.tasks_from_news()[0].2, "17:00 18/12/2099");
        let _ = app.update(Msg::ChangeTime(id, "1900".into()));
        accept(&mut app);
        assert_eq!(app.tasks_from_news()[0].2, "19:00 23/12/2099");
        let _ = app.update(Msg::Adjust(adjust::Action::Dismiss(0)));
        assert_eq!(app.tasks_from_news()[0].2, "17:00 18/12/2099");
    }
    #[test]
    fn preview_streams_before_loaded_and_ignores_stale_generation() {
        let mut app = App::new(true).0;
        app.section = NEWS;
        let cached_post = Post {
            fetched: 100,
            origin: "hcmus".into(),
            ..parse(&SAMPLE.replace("/tin/", "/cached/"))
                .unwrap()
                .remove(0)
        };
        app.news.posts = vec![cached_post];
        app.news.loading = true;
        app.news.fetch_gen = 2;

        let fresh_post = Post {
            title: "Tin mới từ Preview".into(),
            fetched: 200,
            origin: "ctsv".into(),
            words: words("Tin mới từ Preview"),
            date: NaiveDate::from_ymd_opt(2026, 12, 15).unwrap(),
            ..parse(&SAMPLE.replace("/tin/", "/fresh/"))
                .unwrap()
                .remove(0)
        };

        // Stale generation preview is ignored.
        let _ = app.news_action(Action::Preview {
            generation: 1,
            posts: vec![fresh_post.clone()],
        });
        assert_eq!(app.news.posts.len(), 1);
        assert_eq!(app.news.posts[0].link, "https://hcmus.edu.vn/cached/");

        // Current generation preview merges ahead of cached posts and keeps loading = true.
        let _ = app.news_action(Action::Preview {
            generation: 2,
            posts: vec![fresh_post.clone()],
        });
        assert!(app.news.loading);
        assert_eq!(app.news.posts.len(), 2);
        assert_eq!(app.news.posts[0].link, "https://hcmus.edu.vn/fresh/");
        assert_eq!(app.news.posts[1].link, "https://hcmus.edu.vn/cached/");

        // Loaded finalizes the list with buffered lazy (fetched == 0) posts excluded from snapshot.
        let buffered_ready = Post {
            fetched: 210,
            origin: "hcmus".into(),
            ..parse(&SAMPLE.replace("/tin/", "/buf-ready/"))
                .unwrap()
                .remove(0)
        };
        let buffered_lazy = Post {
            fetched: 0,
            origin: "cntt".into(),
            ..parse(&SAMPLE.replace("/tin/", "/buf-lazy/"))
                .unwrap()
                .remove(0)
        };
        let cursor =
            sources::FeedCursor::with_buffered_for_test(vec![buffered_ready, buffered_lazy]);
        let _ = app.news_action(Action::Loaded {
            generation: 2,
            reset: true,
            result: Ok((vec![fresh_post.clone()], cursor.clone())),
        });
        assert!(!app.news.loading);
        assert_eq!(app.news.posts.len(), 1);

        // Post-Loaded preview is ignored because loading == false.
        let late_post = Post {
            fetched: 300,
            ..parse(&SAMPLE.replace("/tin/", "/late/")).unwrap().remove(0)
        };
        let _ = app.news_action(Action::Preview {
            generation: 2,
            posts: vec![late_post],
        });
        assert_eq!(app.news.posts.len(), 1);

        let snap = snapshot_posts(&app.news.posts, &cursor);
        let round_trip = unpack(&pack(&snap));
        assert!(
            round_trip
                .iter()
                .any(|p| p.link == "https://hcmus.edu.vn/fresh/")
        );
        assert!(
            round_trip
                .iter()
                .any(|p| p.link == "https://hcmus.edu.vn/buf-ready/")
        );
        assert!(
            !round_trip
                .iter()
                .any(|p| p.link == "https://hcmus.edu.vn/buf-lazy/")
        );
    }

    #[test]
    #[ignore = "reads LUMUS_VALIDATION_DIR dataset"]
    fn validation_regression() {
        let Ok(dir) = std::env::var("LUMUS_VALIDATION_DIR") else {
            panic!("set LUMUS_VALIDATION_DIR to run validation_regression");
        };
        let dir = std::path::Path::new(&dir);
        let docs_val: Vec<serde_json::Value> =
            serde_json::from_slice(&fs::read(dir.join("blind_meta.json")).unwrap()).unwrap();
        let posts: std::collections::BTreeMap<String, Post> = docs_val
            .into_iter()
            .map(|d| {
                let id = d["id"].as_str().unwrap().to_owned();
                let title = d["title"].as_str().unwrap_or_default().to_owned();
                let raw_files = d["files"].as_str().unwrap_or_default();
                let body = words(&format!(
                    "{raw_files} {}",
                    d["body"].as_str().unwrap_or_default()
                ));
                let origin = d["source"].as_str().unwrap_or("hcmus").to_owned();
                let mut p = Post {
                    words: words(&title),
                    tags: words(&title),
                    title,
                    link: d["url"].as_str().unwrap_or_default().to_owned(),
                    date: d["date"].as_str().unwrap().parse().unwrap(),
                    topic: "Tin chung",
                    body,
                    complete: false,
                    source: String::new(),
                    files: words(raw_files),
                    fetched: 0,
                    origin,
                };
                p.classify();
                (id, p)
            })
            .collect();

        let in_profile_feed = |origin: &str, studies: &Studies| -> bool {
            origin == "hcmus"
                || (origin == "ctda"
                    && studies.faculty.is_some_and(|f| f.key == "cntt")
                    && !matches!(studies.program, Some(STANDARD | TALENT)))
                || studies.faculty.is_some_and(|f| f.key == origin)
        };

        let eval_set = |prof_file: &str, label_file: &str| -> (f64, f64, f64) {
            let prof_txt = fs::read_to_string(dir.join(prof_file)).unwrap();
            let prof_txt = prof_txt.strip_prefix('\u{feff}').unwrap_or(&prof_txt);
            let mut profiles = std::collections::BTreeMap::new();
            for line in prof_txt.lines().skip(1).filter(|l| !l.trim().is_empty()) {
                let cols: Vec<_> = line
                    .split(',')
                    .map(|s| s.trim_matches(['"', '\r']))
                    .collect();
                let id = cols[0].to_owned();
                let fkey = cols[1];
                let major_name = cols[3];
                let prog_code = cols[4];
                let year: i32 = cols[6].parse().unwrap();
                let faculty = FACULTIES.into_iter().find(|f| f.key == fkey).unwrap();
                let major = faculty
                    .majors
                    .iter()
                    .copied()
                    .find(|(n, _)| *n == major_name);
                let program = Some(match prog_code {
                    "S" => STANDARD,
                    "T" => ENGLISH,
                    "A" => ADVANCED,
                    "N" => TALENT,
                    "C" => ENGLISH,
                    "V" => continue,
                    other => panic!("unknown program code {other}"),
                });
                profiles.insert(
                    id,
                    (
                        Studies {
                            faculty: Some(faculty),
                            major,
                            program,
                        },
                        year,
                    ),
                );
            }
            let lbl_txt = fs::read_to_string(dir.join(label_file)).unwrap();
            let lbl_txt = lbl_txt.strip_prefix('\u{feff}').unwrap_or(&lbl_txt);
            let mut lines = lbl_txt.lines().filter(|l| !l.trim().is_empty());
            let header: Vec<_> = lines
                .next()
                .unwrap()
                .split(',')
                .map(|s| s.trim_matches(['"', '\r']))
                .collect();
            let mut stats = [(0usize, 0usize, 0usize); 3]; // 0=central, 1=in_feed, 2=all_routed
            for line in lines {
                let cols: Vec<_> = line
                    .split(',')
                    .map(|s| s.trim_matches(['"', '\r']))
                    .collect();
                let post = &posts[cols[0]];
                let is_central = post.origin == "hcmus" || post.origin == "ctda";
                for (pid, val) in header[1..].iter().zip(&cols[1..]) {
                    let (studies, year) = &profiles[*pid];
                    let truth_keep = *val == "1";
                    let in_feed = in_profile_feed(&post.origin, studies);
                    let visible = post.hidden(studies, Some(*year)).is_none();
                    let routed = in_feed && visible;
                    let mut record = |slot: usize, pred: bool| match (pred, truth_keep) {
                        (true, true) => stats[slot].0 += 1,
                        (true, false) => stats[slot].1 += 1,
                        (false, true) => stats[slot].2 += 1,
                        (false, false) => {}
                    };
                    if is_central {
                        record(0, visible);
                    }
                    if in_feed {
                        record(1, visible);
                    }
                    record(2, routed);
                }
            }
            let report = |name: &str, (tp, fp, fn_): (usize, usize, usize)| -> f64 {
                let p = tp as f64 / (tp + fp).max(1) as f64;
                let r = tp as f64 / (tp + fn_).max(1) as f64;
                let f1 = if tp + fp + fn_ == 0 {
                    0.0
                } else {
                    2.0 * tp as f64 / (2 * tp + fp + fn_) as f64
                };
                println!(
                    "{label_file} [{name}]: TP={tp} FP={fp} FN={fn_} P={p:.4} R={r:.4} F1={f1:.4}"
                );
                f1
            };
            (
                report("central", stats[0]),
                report("in_feed", stats[1]),
                report("all_routed", stats[2]),
            )
        };

        let (c32, f32, _) = eval_set("archive/opt-ten/profiles.csv", "blind_labels_32.csv");
        let (cu, fu, _) = eval_set("profiles_unseen.csv", "blind_labels_unseen.csv");
        assert!(c32 >= 0.85, "central_32={c32}");
        assert!(f32 >= 0.85, "in_feed_32={f32}");
        assert!(cu >= 0.85, "central_unseen={cu}");
        assert!(fu >= 0.85, "in_feed_unseen={fu}");
    }

    #[test]
    #[ignore = "reads live school websites"]
    fn live_multi_source_smoke() {
        let cases = [
            (
                "cntt-std",
                Studies {
                    faculty: Some(FACULTIES[0]),
                    major: None,
                    program: Some(STANDARD),
                },
            ),
            (
                "cntt-en",
                Studies {
                    faculty: Some(FACULTIES[0]),
                    major: None,
                    program: Some(ENGLISH),
                },
            ),
            (
                "hoa",
                Studies {
                    faculty: Some(FACULTIES[5]),
                    major: Some(FACULTIES[5].majors[0]),
                    program: Some(STANDARD),
                },
            ),
            (
                "vatly",
                Studies {
                    faculty: Some(FACULTIES[2]),
                    major: Some(FACULTIES[2].majors[0]),
                    program: Some(STANDARD),
                },
            ),
            (
                "toan",
                Studies {
                    faculty: Some(FACULTIES[1]),
                    major: None,
                    program: Some(STANDARD),
                },
            ),
        ];
        let mut warm_target = None;
        for (name, studies) in cases {
            sources::clear_http_cache();
            let t0 = Instant::now();
            let mut preview_info: Option<(usize, u128)> = None;
            let (b1, cur1) = sources::fetch_initial_with_preview(&studies, |p| {
                preview_info = Some((p.len(), t0.elapsed().as_millis()));
            })
            .unwrap();
            let ms1 = t0.elapsed().as_millis();
            assert!(!b1.is_empty(), "{name} batch 1 empty");
            let mut seen1 = std::collections::BTreeSet::new();
            for p in &b1 {
                assert!(!p.title.trim().is_empty(), "{name} empty title");
                assert!(p.link.starts_with("https://"), "{name} bad link {}", p.link);
                assert!(
                    seen1.insert(p.link.clone()),
                    "{name} duplicate in b1: {}",
                    p.link
                );
            }
            assert!(
                b1.windows(2).all(|w| w[0].date >= w[1].date),
                "{name} b1 out of order"
            );
            let t1 = Instant::now();
            let (b2, _cur2) = fetch_batch(Some(&cur1), &studies).unwrap();
            let ms2 = t1.elapsed().as_millis();
            let mut seen2 = std::collections::BTreeSet::new();
            for p in &b2 {
                assert!(!p.title.trim().is_empty(), "{name} empty title in b2");
                assert!(p.link.starts_with("https://"), "{name} bad link {}", p.link);
                assert!(!seen1.contains(&p.link), "{name} duplicate {}", p.link);
                assert!(
                    seen2.insert(p.link.clone()),
                    "{name} duplicate in b2: {}",
                    p.link
                );
            }
            assert!(
                b2.windows(2).all(|w| w[0].date >= w[1].date),
                "{name} b2 out of order"
            );
            if !b2.is_empty() {
                assert!(
                    b1.last().unwrap().date >= b2[0].date,
                    "{name} out of order: {:?} < {:?}",
                    b1.last().unwrap().date,
                    b2[0].date
                );
            }
            let preview_str =
                preview_info.map_or_else(|| "none".into(), |(n, ms)| format!("{n}@{ms}ms"));
            println!(
                "{name}: preview={preview_str}, batch1={} posts ({}ms) [{}..{}], batch2={} posts ({}ms)",
                b1.len(),
                ms1,
                b1.last().unwrap().date,
                b1[0].date,
                b2.len(),
                ms2
            );
            if name == "cntt-std" {
                let tw = Instant::now();
                let (bw, _) = sources::fetch_initial_with_preview(&studies, |_| {}).unwrap();
                let warm_ms = tw.elapsed().as_millis();
                assert!(!bw.is_empty(), "cntt-std warm refresh empty");
                warm_target = Some(warm_ms);
            }
        }
        if let Some(warm_ms) = warm_target {
            println!("cntt-std warm_refresh: {warm_ms}ms");
        }
    }

    #[test]
    fn virtual_window_bounds_rows_and_preserves_total_height() {
        let empty = compute_window(0, 100.0, 600.0, OVERSCAN_PX, |_| 88.0);
        assert_eq!(
            empty,
            VirtualWindow {
                start: 0,
                end: 0,
                top_spacer: 0.0,
                bottom_spacer: 0.0,
            }
        );

        let heights_10 = [80.0_f32; 10];
        let win_10 = compute_window(10, 0.0, 600.0, OVERSCAN_PX, |i| heights_10[i]);
        assert_eq!(win_10.start, 0);
        assert_eq!(win_10.end, 10);
        assert_eq!(win_10.top_spacer, 0.0);
        assert_eq!(win_10.bottom_spacer, 0.0);

        let heights_500: Vec<f32> = (0..500).map(|i| 72.0 + (i % 4) as f32 * 24.0).collect();
        let total: f32 = heights_500.iter().sum();
        for scroll_y in [0.0, 1200.0, 25_000.0, 999_999.0] {
            let w = compute_window(500, scroll_y, 700.0, OVERSCAN_PX, |i| heights_500[i]);
            assert!(w.start < w.end && w.end <= 500, "scroll={scroll_y}: {w:?}");
            assert!(
                w.end - w.start <= 30,
                "scroll={scroll_y} rendered {} rows",
                w.end - w.start
            );
            let visible_sum: f32 = heights_500[w.start..w.end].iter().sum();
            let reconstructed = w.top_spacer + visible_sum + w.bottom_spacer;
            assert!(
                (reconstructed - total).abs() < 0.1,
                "scroll={scroll_y}: reconstructed={reconstructed} total={total}"
            );
        }
    }

    #[test]
    fn scroll_updates_virtual_offset_measure_and_meta_cache() {
        let mut app = App::new(true).0;
        let _ = app.update(Msg::Section(NEWS));
        app.news.end = true;
        app.news.posts = vec![
            Post {
                title: "Thông báo tuyển sinh khóa 2025".into(),
                words: words("Thông báo tuyển sinh khóa 2025"),
                origin: "hcmus".into(),
                ..parse(SAMPLE).unwrap().remove(0)
            },
            Post {
                title: "Lịch thi cuối kỳ đại trà".into(),
                words: words("Lịch thi cuối kỳ đại trà"),
                origin: "cntt".into(),
                ..parse(&SAMPLE.replace("/tin/", "/tin-2/"))
                    .unwrap()
                    .remove(0)
            },
        ];
        app.news.posts_rev = app.news.posts_rev.wrapping_add(1);
        app.news.year = Some(2024);
        app.studies.faculty = Some(FACULTIES[0]);
        app.studies.program = Some(STANDARD);

        // Scroll keeps updating scroll_y and viewport_h even when remaining > 300 and end == true.
        let _ = app.news_action(Action::Scroll {
            shown: 2,
            batches: 1,
            remaining: 900.,
            offset_y: 420.,
            viewport_h: 640.,
        });
        assert_eq!(app.above, 420.0);
        assert_eq!(app.news.scroll_y, 420.0);
        assert_eq!(app.news.viewport_h, 640.0);

        // Measure and MeasureHeader store finite > 20.0 values and ignore invalid ones.
        let link = app.news.posts[0].link.clone();
        let _ = app.news_action(Action::Measure {
            link: link.clone(),
            height: 112.0,
        });
        let _ = app.news_action(Action::Measure {
            link: link.clone(),
            height: f32::NAN,
        });
        let _ = app.news_action(Action::Measure {
            link: link.clone(),
            height: 10.0,
        });
        let _ = app.news_action(Action::MeasureHeader(188.0));
        let _ = app.news_action(Action::MeasureHeader(f32::INFINITY));
        assert_eq!(app.news.row_height(&link), 112.0);
        assert_eq!(app.news.header_h, 188.0);

        app.news.all = true;
        // Meta cache matches direct Post::hidden(), and invalidates on studies/year change.
        let rows = app.news_rows();
        assert_eq!(rows.posts.len(), app.news.posts.len());
        assert_eq!(rows.posts[0].1, Some("Khóa khác"));
        for &(post, why, _) in &rows.posts {
            assert_eq!(why, post.hidden(&app.studies, app.news.year));
        }

        app.studies.program = Some(ENGLISH);
        app.news.year = Some(2025);
        let updated = app.news_rows();
        assert_eq!(updated.posts.len(), app.news.posts.len());
        assert_eq!(updated.posts[0].1, None);
        assert_eq!(updated.posts[1].1, Some("Chương trình khác"));
        for &(post, why, _) in &updated.posts {
            assert_eq!(why, post.hidden(&app.studies, app.news.year));
        }

        // Width resize clears layout cache, and reset_scroll() zeroes scroll_y.
        let old_width = app.width;
        let _ = app.update(Msg::Resize(Size::new(old_width + 120.0, app.height)));
        assert_eq!(app.news.row_height(&link), ESTIMATED_ROW_H);
        assert_eq!(app.news.header_h, 0.0);

        let _ = app.news_action(Action::Scroll {
            shown: 2,
            batches: 1,
            remaining: 600.,
            offset_y: 350.,
            viewport_h: 640.,
        });
        app.news.reset_scroll();
        assert_eq!(app.news.scroll_y, 0.0);
        let _ = app.news_action(Action::Scroll {
            shown: 2,
            batches: 1,
            remaining: 600.,
            offset_y: 200.,
            viewport_h: 640.,
        });
        assert_eq!(app.above, 200.0);
        let _ = app.news_action(Action::Reset);
        assert_eq!(app.above, 0.0);
        assert_eq!(app.below, 0.0);
    }

    #[test]
    fn news_list_tree_diff_survives_scroll_growth_and_reset() {
        use iced::advanced::widget::Tree;
        use iced::advanced::widget::tree::{State as TreeState, Tag};

        let row_sensor_sample: El<'_> = widget::sensor(space()).key_ref("k").into();
        let row_sensor_tag = Tree::new(row_sensor_sample.as_widget()).tag;
        let hdr_sensor_sample: El<'_> = widget::sensor(space()).into();
        let hdr_sensor_tag = Tree::new(hdr_sensor_sample.as_widget()).tag;

        fn check_tree(tree: &Tree, row_tag: Tag, hdr_tag: Tag, saw_row_sensor: &mut bool) {
            if tree.tag != Tag::stateless() {
                assert!(
                    !matches!(tree.state, TreeState::None),
                    "stateful tag {:?} paired with State::None",
                    tree.tag
                );
            }
            if tree.tag == row_tag || tree.tag == hdr_tag {
                assert!(matches!(tree.state, TreeState::Some(_)));
                if tree.tag == row_tag {
                    *saw_row_sensor = true;
                }
            }
            for child in &tree.children {
                check_tree(child, row_tag, hdr_tag, saw_row_sensor);
            }
        }

        let mut app = App::new(true).0;
        let _ = app.update(Msg::Section(NEWS));
        app.width = 960.;
        app.height = 720.;
        let all_posts: Vec<Post> = (0..60)
            .map(|i| Post {
                title: format!("Thông báo số {i}"),
                link: format!("https://hcmus.edu.vn/post-{i}/"),
                date: NaiveDate::from_ymd_opt(2026, 12, 18)
                    .unwrap()
                    .checked_sub_days(chrono::Days::new(i))
                    .unwrap(),
                origin: "hcmus".into(),
                ..parse(SAMPLE).unwrap().remove(0)
            })
            .collect();
        app.news.posts = all_posts.clone();
        app.news.posts_rev = app.news.posts_rev.wrapping_add(1);
        app.news.shown_limit = 20;

        let mut tree = {
            let el0: El<'_> = app.news_list(LIGHT, 1.0).into();
            Tree::new(el0.as_widget())
        };
        let mut saw = false;
        check_tree(&tree, row_sensor_tag, hdr_sensor_tag, &mut saw);
        assert!(saw);

        for limit in [21usize, 40, 60] {
            app.news.shown_limit = limit;
            {
                let el: El<'_> = app.news_list(LIGHT, 1.0).into();
                tree.diff(el.as_widget());
            }
            let mut saw = false;
            check_tree(&tree, row_sensor_tag, hdr_sensor_tag, &mut saw);
            assert!(saw);
        }

        for scroll_y in [0.0_f32, 800.0, 2500.0, 4000.0, 0.0] {
            app.news.scroll_y = scroll_y;
            {
                let el: El<'_> = app.news_list(LIGHT, 1.0).into();
                tree.diff(el.as_widget());
            }
            let mut saw = false;
            check_tree(&tree, row_sensor_tag, hdr_sensor_tag, &mut saw);
            assert!(saw);
        }

        // Emptying and restoring posts transitions cleanly through state_block without tag mismatch.
        app.news.posts.clear();
        app.news.posts_rev = app.news.posts_rev.wrapping_add(1);
        {
            let empty_el: El<'_> = app.news_list(LIGHT, 1.0).into();
            tree.diff(empty_el.as_widget());
        }
        let mut saw = false;
        check_tree(&tree, row_sensor_tag, hdr_sensor_tag, &mut saw);
        assert!(!saw);

        app.news.posts = all_posts;
        app.news.posts_rev = app.news.posts_rev.wrapping_add(1);
        app.news.reset_scroll();
        {
            let restored_el: El<'_> = app.news_list(LIGHT, 1.0).into();
            tree.diff(restored_el.as_widget());
        }
        let mut saw = false;
        check_tree(&tree, row_sensor_tag, hdr_sensor_tag, &mut saw);
        assert!(saw);
    }

    #[test]
    fn filters_unsupported_modes_and_skips_english_ctda_posts() {
        let make = |title: &str, body: &str, origin: &str| Post {
            title: title.into(),
            link: "https://hcmus.edu.vn/x/".into(),
            date: NaiveDate::from_ymd_opt(2026, 12, 10).unwrap(),
            topic: TOPICS[0],
            words: words(title),
            tags: words(title),
            body: words(body),
            complete: false,
            source: String::new(),
            files: String::new(),
            fetched: 0,
            origin: origin.into(),
        };
        let std_cntt = Studies {
            faculty: Some(FACULTIES[0]),
            major: Some(FACULTIES[0].majors[4]),
            program: Some(STANDARD),
        };
        for title in [
            "Thông báo lịch thi hệ đào tạo từ xa",
            "Tuyển sinh vừa làm vừa học đợt 2",
            "Thông báo học vụ văn bằng 2",
        ] {
            assert_eq!(
                make(title, "", "hcmus").hidden(&std_cntt, Some(2024)),
                Some("Hệ đào tạo khác"),
                "{title}"
            );
        }
        assert_eq!(
            make(
                "Lịch nghỉ Tết đối với sinh viên hệ chính quy, vừa làm vừa học",
                "",
                "hcmus"
            )
            .hidden(&std_cntt, Some(2024)),
            None
        );
        assert_eq!(
            make("Thông báo tuyển sinh liên thông ĐH-ThS", "", "cntt")
                .hidden(&std_cntt, Some(2024)),
            Some("Sau đại học")
        );
        assert_eq!(
            make(
                "Học bổng Thạc sĩ Khoa học",
                "tuyển các bạn sinh viên đã tốt nghiệp đại học",
                "hcmus"
            )
            .hidden(&std_cntt, Some(2024)),
            Some("Sau đại học")
        );
        assert_eq!(
            make(
                "Thông báo chuyển tiếp sinh viên đại học lên thạc sĩ",
                "",
                "cntt"
            )
            .hidden(&std_cntt, Some(2023)),
            None
        );

        let raw = r#"[
            {"date":"2026-12-10T09:00:00","link":"https://www.ctda.hcmus.edu.vn/en/sample-post/","title":{"rendered":"English notice"},"content":{"rendered":""}},
            {"date":"2026-12-11T09:00:00","link":"https://www.ctda.hcmus.edu.vn/vi/thong-bao-mau/","title":{"rendered":"Thông báo tiếng Việt"},"content":{"rendered":""}}
        ]"#;
        let (posts, _, raw_len) = sources::parse_wp_json_with_cursor(raw, "ctda", false).unwrap();
        assert_eq!(raw_len, 2);
        assert_eq!(posts.len(), 1);
        assert_eq!(
            posts[0].link,
            "https://www.ctda.hcmus.edu.vn/vi/thong-bao-mau/"
        );
    }
}
