use super::*;
use crate::{ADVANCED, CLC, ENGLISH, STANDARD, TALENT, VIET_PHAP};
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
const NETWORK: &str = "Không tải được tin trường. Kiểm tra kết nối và thử lại.";
const INVALID: &str = "Không đọc được bản tin từ HCMUS.";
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
    // Words of the attached files' names, which often say which cohort a list is for.
    files: String,
}

const BODY_LIMIT: usize = 6000;
// The topic may also come from the start of the article when the title says too little.
const LEAD: usize = 300;
const FILES: [&str; 10] = [
    "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "zip", "rar", "csv",
];

fn plain(html: &str) -> String {
    let mut inside = false;
    html.chars()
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

// The attached files' words, then those followed by what the article says (for searching).
fn article_words(html: &str) -> (String, String) {
    let start = html
        .find("entry-content")
        .and_then(|i| Some(i + html[i..].find('>')? + 1))
        .unwrap_or(0);
    // The view counter and the tags under the article would match every post.
    let article = html[start..]
        .split("</article>")
        .next()
        .and_then(|a| a.split("<footer").next())
        .and_then(|a| a.split("class=\"post-views").next())
        .unwrap_or_default();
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

fn article(link: &str) -> Option<String> {
    let response = crate::client_with_timeout(Duration::from_secs(8))
        .ok()?
        .get(link)
        .send()
        .ok()?;
    if !response.status().is_success() {
        return None;
    }
    let mut html = String::new();
    response
        .take(1_500_001)
        .read_to_string(&mut html)
        .ok()
        .filter(|n| *n <= 1_500_000)?;
    Some(html)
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
            files: String::new(),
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
    let mut xml = String::new();
    response
        .take(1_000_001)
        .read_to_string(&mut xml)
        .map_err(|_| NETWORK)?;
    if xml.len() > 1_000_000 {
        return Err(INVALID);
    }
    let mut posts = parse(&xml)?;
    let known = fs::read(cache_path()).map_or_else(|_| vec![], |bytes| unpack(&bytes));
    // Articles are read side by side; one that fails keeps its title and excerpt.
    std::thread::scope(|scope| {
        for post in &mut posts {
            if let Some(old) = known
                .iter()
                .find(|k| k.link == post.link && !k.body.is_empty())
            {
                post.body.clone_from(&old.body);
                post.files.clone_from(&old.files);
                continue;
            }
            scope.spawn(|| {
                if let Some((files, body)) = article(&post.link).map(|html| article_words(&html)) {
                    post.files = files;
                    post.body = body;
                }
                if post.topic == "Tin chung" {
                    post.topic = topic(&post.body.chars().take(LEAD).collect::<String>());
                }
            });
        }
    });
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

pub(super) fn detect(sites: Vec<Site>) -> Result<Option<i32>> {
    let client = crate::client()?;
    let mut year = None;
    for site in sites {
        let Ok(Some(token)) = crate::login::saved(site) else {
            continue;
        };
        let Ok(info) = crate::request(site, &client, &token, crate::INFO, None) else {
            continue;
        };
        if crate::check(&info).is_ok()
            && let Some(found) = intake(&info)
        {
            if year.is_some_and(|y| y != found) {
                return Ok(None);
            }
            year = Some(found);
        }
    }
    Ok(year)
}

impl Post {
    fn topic_icon(&self) -> &'static str {
        match self.topic {
            "Học vụ" => "draft",
            "Học phí & học bổng" => "medal",
            "Tốt nghiệp" => "cap",
            "Rèn luyện & hành chính" => "done",
            "Sự kiện" => "star",
            _ => "bell",
        }
    }

    fn hidden(&self, studies: &Studies, year: Option<i32>) -> Option<&'static str> {
        let text = &self.words;
        let has = |key: &str| text.contains(key);
        if (has("sau dai hoc") || has("cao hoc")) && !has("sinh vien") && !has("bac dai hoc") {
            return Some("Sau đại học");
        }
        if let Some(program) = studies.program
            && !has("cac chuong trinh")
        {
            let standard = has("dai tra") || has("chuong trinh chuan") || has("ct chuan");
            let project = has("chuong trinh de an") || has("ct de an") || has("ctda");
            let named = [
                (
                    TALENT,
                    has("chuong trinh tai nang") || has("cu nhan tai nang") || has("ct tai nang"),
                ),
                (CLC, has("chat luong cao") || has("clc")),
                (ADVANCED, has("tien tien") || has("apcs")),
                (ENGLISH, has("tang cuong tieng anh") || has("tcta")),
                (VIET_PHAP, has("viet phap")),
            ];
            let matches = (standard && matches!(program, STANDARD | TALENT))
                || (project && !matches!(program, STANDARD | TALENT))
                || named.iter().any(|&(p, found)| found && p == program);
            if !matches && (standard || project || named.iter().any(|&(_, found)| found)) {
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
            if has("tan sinh vien") && year < self.date.year() - 1 {
                return Some("Tân sinh viên");
            }
        }
        None
    }
}

#[derive(Clone, Debug)]
pub(super) enum Action {
    Sample(String),
    More { shown: usize, fetch: bool },
    Fetch(u32),
    Loaded(u32, Result<Vec<Post>>),
    Intake(u64, Result<Option<i32>>),
    Audience(bool),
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
    posts: Vec<Post>,
    pub(super) revealed: usize,
    // Only the prefix has been confirmed in this refresh. Keep the rest while offline.
    fresh: usize,
    page: u32,
    loading: bool,
    end: bool,
    error: Option<&'static str>,
    retry: u32,
    pub(super) failed_link: Option<String>,
    all: bool,
    topic: Option<&'static str>,
    pub(super) year: Option<i32>,
    generation: u64,
    detecting: bool,
    checked: bool,
}

impl State {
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
                link: String::new(),
                date: today - chrono::Days::new(i as u64),
                topic: topic(&words),
                words,
                tags: String::new(),
                body: String::new(),
                files: String::new(),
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
        if state.page >= INITIAL_PAGES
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

    fn detect_intake(&mut self) -> Task<Msg> {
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
            Action::Sample(title)=>return self.capture(Overlay::Reader((0,"Tin trường · Dữ liệu mẫu".into(),title,String::new(),"Đây là tin minh hoạ. Khi bạn dùng tài khoản thật, chọn một tin để mở bài gốc trên trang trường.".into()))),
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
                    state.year = result.unwrap_or_default();
                    return self.start_news();
                }
                return Task::none();
            }
            Action::Audience(all) if state.all == all => return Task::none(),
            Action::Topic(topic) if state.topic == topic => return Task::none(),
            Action::Audience(all) => state.all = all,
            Action::Topic(topic) => state.topic = topic,
            Action::Reset => {
                state.topic = None;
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
        let mut posts: Vec<_> = state
            .posts
            .iter()
            .filter(|post| {
                state.topic.is_none_or(|t| post.topic == t)
                    && query
                        .split_whitespace()
                        .all(|w| post.words.contains(w) || post.body.contains(w))
            })
            .filter_map(|post| {
                let why = post.hidden(&self.studies, state.year);
                (state.all || why.is_none()).then_some((post, why))
            })
            .collect();
        let total = posts.len();
        let featured = posts.iter().position(|(_, reason)| reason.is_none());
        let start = state.revealed.min(total);
        // Leave room for the heading, both filter rows, divider and the More button.
        let line = |size: f32| text::LineHeight::default().to_absolute(size.into()).0;
        let button = line(14.) + 16.;
        let mut room = self.height - HEADER - self.book_top() - button - 8.;
        if start == 0 {
            let heading = if self.width < 850. { button } else { line(28.) };
            room -= heading + 2. * button + 1. + 4. * 8.;
            if state.error.is_some() {
                room -= 24. + line(14.) + 8.;
            }
        }
        let width = (self.width - 2. * (f32::from(self.pad()) - 4.)).min(LIST_WIDTH);
        let title_width = width - (2 * ENTRY_PAD + DATE_WIDTH + 2 * ENTRY_GAP + ARROW) as f32;
        let row_padding = 2. * 8. + 2. * 8. + 1.;
        let date_height = line(22.) + line(12.);
        let mut shown = start;
        for (post, reason) in &posts[start..] {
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
            let mut content_height = title.min_height();
            if state.topic.is_none() || reason.is_some() {
                content_height += 4. + 16.;
            }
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
            let words = label(name, 14, if on { p.ink } else { p.muted }).font(if on {
                BOLD
            } else {
                FONT
            });
            p.btn(
                stack![room, words],
                Msg::News(action),
                if on { p.hover } else { CLEAR },
            )
            .padding([8, if small { 6 } else { 10 }])
        };
        let refresh: El = if self.preview {
            label("Dữ liệu mẫu", 14, p.muted).into()
        } else if state.loading {
            label("Đang tải…", 14, p.muted).into()
        } else {
            let action = if state.error.is_some() {
                "Thử lại"
            } else {
                "Làm mới"
            };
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
            .into()
        };
        let title = row![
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
            refresh
        ]
        .spacing(10)
        .align_y(Center);
        let year = if state.detecting {
            "Đang xác định khóa…".into()
        } else {
            state
                .year
                .map_or_else(|| "Chưa lọc theo khóa".into(), |y| format!("Khóa {y}"))
        };
        let audience = row![
            filter("Dành cho bạn", !state.all, Action::Audience(false)),
            filter("Tất cả", state.all, Action::Audience(true)),
            gap(),
            (!state.all).then(|| label(year, 12, p.muted))
        ]
        .align_y(Center)
        .spacing(4);
        let mut topics = row![filter(
            "Mọi chủ đề",
            state.topic.is_none(),
            Action::Topic(None)
        )]
        .spacing(4);
        for topic in TOPICS {
            topics = topics.push(filter(
                topic,
                state.topic == Some(topic),
                Action::Topic(Some(topic)),
            ));
        }
        let mut list = column![title, audience, topics, line(p.line)]
            .width(Fill)
            .max_width(LIST_WIDTH)
            .spacing(8);
        if let Some(error) = state.error {
            let message = if !state.posts.is_empty() && state.retry <= INITIAL_PAGES {
                "Không cập nhật được tin trường. Đang hiển thị các tin đã tải."
            } else {
                error
            };
            list = list.push(self.notice(p, message));
        }
        if posts.is_empty() && !state.loading && state.error.is_none() {
            let p = colors.entrance(self.row_alpha(t, 0));
            let (message, action) = if state.topic.is_some() || !self.query.trim().is_empty() {
                ("Không có tin phù hợp", Some(("Xoá bộ lọc", Action::Reset)))
            } else if !state.all && !state.posts.is_empty() {
                (
                    "Các tin đã tải dành cho nhóm khác",
                    Some(("Xem tất cả", Action::Audience(true))),
                )
            } else {
                ("Chưa có tin trường", None)
            };
            list = list.push(self.state_block(
                p,
                "globe",
                message,
                None,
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
            if state.topic.is_none() || reason.is_some() {
                let mut meta = row![].spacing(8).align_y(Center);
                if state.topic.is_none() {
                    meta = meta
                        .push(icon(post.topic_icon(), 16, accent))
                        .push(label(post.topic, 12, accent))
                        .push(gap());
                }
                if let Some(why) = reason {
                    meta = meta.push(label(format!("Đã lọc · {why}"), 12, accent));
                }
                content = content.push(meta);
            }
            if state.failed_link.as_ref() == Some(&post.link) {
                content = content.push(label(
                    "Không mở được trình duyệt. Bấm vào bài để thử lại.",
                    14,
                    p.danger,
                ));
            }
            let row = row![date, content, icon("open", ARROW, accent)]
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
            list = list.push(entry).push(divider);
        }
        let fetch = shown == total;
        if !fetch || (state.page > 0 && !state.end) {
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
                        p.blue,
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
        .any(|k| !k.is_empty() && post.words.contains(&k))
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
    let mut links: Vec<_> = posts.iter().map(|post| post.link.clone()).collect();
    if let Some((_, seen)) = previous {
        let new: Vec<_> = posts
            .iter()
            .filter(|post| !seen.contains(&post.link))
            .collect();
        let year = if !new.is_empty() && !p.has(AllStudents) {
            detect(sites.to_vec()).ok().flatten()
        } else {
            None
        };
        for post in new
            .into_iter()
            .rev()
            .filter(|post| wanted(post, p, studies, year))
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

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"<rss><channel><item>
        <title>FIT &amp; HCMUS</title>
        <link>https://hcmus.edu.vn/tin/</link>
        <pubDate>Fri, 11 Dec 2026 08:28:10 +0000</pubDate>
        <category><![CDATA[Học bổng]]></category>
    </item></channel></rss>"#;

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
    fn the_cache_keeps_the_body_and_still_reads_the_old_four_columns() {
        let mut posts = parse(SAMPLE).unwrap();
        posts[0].body = "danh sach k2024".into();
        assert_eq!(unpack(&pack(&posts))[0].body, "danh sach k2024");
        let old = format!(
            r#"[["{}","{}","{}","{}"]]"#,
            posts[0].title, posts[0].link, posts[0].date, posts[0].topic
        );
        let saved = unpack(old.as_bytes());
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].body, "");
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
