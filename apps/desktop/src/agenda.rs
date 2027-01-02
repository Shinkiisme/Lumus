use crate::{LIST, Result, SITES, STATUS, Site, check, reminders, request};
use chrono::{DateTime, Local, NaiveDateTime};
use serde_json::Value;
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Status {
    Pending,
    Open,
    Draft,
    Submitted,
    Unknown,
}
impl Status {
    pub fn label(self) -> (&'static str, &'static str) {
        match self {
            Self::Pending => ("clock", "Chưa kiểm tra"),
            Self::Unknown => ("alert", "Cần kiểm tra"),
            Self::Open => ("clock", "Chưa nộp"),
            Self::Draft => ("draft", "Bản nháp"),
            Self::Submitted => ("done", "Đã nộp"),
        }
    }
}
#[derive(Clone, Debug)]
pub struct Item {
    pub team: bool,
    pub site: Site,
    pub id: u64,
    pub title: String,
    pub course: String,
    pub due: NaiveDateTime,
    // The course's own deadline, while `due` is the student's mark.
    pub real: Option<NaiveDateTime>,
    pub status: Status,
    pub description: reminders::Article,
    pub page: String,
    pub links: Vec<(String, String)>,
}

pub type Cursor = (NaiveDateTime, u64, Site);

// Moodle assignment and quiz IDs are separate sequences. Keep existing assignment keys.
const QUIZ: u64 = 1 << 63;
impl Item {
    // When the course wants it, whatever mark the student set.
    pub fn real_due(&self) -> NaiveDateTime {
        self.real.unwrap_or(self.due)
    }
    pub fn quiz(&self) -> bool {
        self.id & QUIZ != 0
    }
    pub fn assignment(&self) -> bool {
        !self.quiz() && self.site != PERSONAL && self.site != CLASSROOM
    }

    pub fn key(&self) -> (Site, u64) {
        (self.site, self.id)
    }
    pub fn cursor(&self) -> Cursor {
        (self.due, self.id, self.site)
    }
}

// Classroom and personal items are projected from their own stores.
pub const CLASSROOM: Site = Site {
    key: "classroom",
    name: "Classroom",
    url: "https://classroom.google.com",
    scheme: "",
};

pub const PERSONAL: Site = Site {
    key: "personal",
    name: "Cá nhân",
    url: "",
    scheme: "",
};

#[derive(serde::Serialize, serde::Deserialize)]
struct Row(
    String,
    u64,
    String,
    String,
    i64,
    u8,
    reminders::Article,
    String,
    Vec<(String, String)>,
    #[serde(default)] bool,
);
const STATUSES: [Status; 5] = [
    Status::Pending,
    Status::Open,
    Status::Draft,
    Status::Submitted,
    Status::Unknown,
];

pub fn pack(synced: NaiveDateTime, items: &[Item]) -> Vec<u8> {
    let rows: Vec<Row> = items
        .iter()
        .filter(|i| i.site != PERSONAL && i.site != CLASSROOM)
        .map(|i| {
            Row(
                i.site.key.into(),
                i.id,
                i.title.clone(),
                i.course.clone(),
                i.real_due().and_utc().timestamp(),
                i.status as u8,
                i.description.clone(),
                i.page.clone(),
                i.links.clone(),
                i.team,
            )
        })
        .collect();
    serde_json::to_vec(&(synced.and_utc().timestamp(), rows)).unwrap_or_default()
}

pub fn unpack(bytes: &[u8]) -> Option<(NaiveDateTime, Vec<Item>)> {
    let time = |t| Some(DateTime::from_timestamp(t, 0)?.naive_utc());
    let (synced, rows): (i64, Vec<Row>) = serde_json::from_slice(bytes).ok()?;
    let items = rows
        .into_iter()
        .map(
            |Row(key, id, title, course, due, status, description, page, links, team)| {
                Some(Item {
                    team,
                    site: SITES.into_iter().find(|s| s.key == key)?,
                    id,
                    title,
                    course,
                    due: time(due)?,
                    real: None,
                    description,
                    page,
                    links,
                    status: *STATUSES.get(usize::from(status))?,
                })
            },
        )
        .collect::<Option<Vec<_>>>()?;
    Some((time(synced)?, items))
}

pub fn normalize(value: &str) -> String {
    value
        .trim()
        .to_lowercase()
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .collect::<String>()
        .replace('đ', "d")
}

pub(crate) fn browser_url(raw: &str) -> Option<String> {
    let (scheme, _) = raw.split_once("://")?;
    if !scheme.eq_ignore_ascii_case("https") && !scheme.eq_ignore_ascii_case("http") {
        return None;
    }
    let mut url = reqwest::Url::parse(raw).ok()?;
    if let Some(query) = url.query() {
        let clean = query
            .split('&')
            .filter(|pair| {
                let key = pair.split('=').next().unwrap_or_default();
                !percent_encoding::percent_decode_str(key)
                    .decode_utf8_lossy()
                    .eq_ignore_ascii_case("token")
            })
            .collect::<Vec<_>>()
            .join("&");
        url.set_query((!clean.is_empty()).then_some(&clean));
    }
    Some(url.into())
}

pub(crate) fn href(mut attrs: &str) -> Option<&str> {
    while !attrs.is_empty() {
        attrs = attrs.trim_start();
        let end = attrs
            .find(['=', ' ', '\t', '\r', '\n'])
            .unwrap_or(attrs.len());
        let (name, rest) = attrs.split_at(end);
        attrs = rest.trim_start();
        let Some(value) = attrs.strip_prefix('=') else {
            continue;
        };
        let value = value.trim_start();
        let field;
        if let Some(quote @ ('\'' | '"')) = value.chars().next() {
            (field, attrs) = value[1..].split_once(quote)?;
        } else {
            (field, attrs) = value.split_at(value.find(char::is_whitespace).unwrap_or(value.len()));
        }
        if name.eq_ignore_ascii_case("href") {
            return Some(field.trim());
        }
    }
    None
}

// Keep the full URL in the copyable description, not on the button as well.
pub(crate) fn link_title<'a>(name: &'a str, url: &str) -> &'a str {
    if name.trim() == url || browser_url(name.trim()).is_some() {
        "Mở liên kết"
    } else {
        name
    }
}

// Older notices stored the bullet as its own paragraph. Repair only at display
// time so that read, pin and delete still use the original notice identity.
pub(crate) fn readable_text(text: &str) -> String {
    if !text.contains('•') {
        return text.to_owned();
    }
    let mut lines = text.lines();
    let mut out = Vec::new();
    let mut after_item = false;
    while let Some(line) = lines.next() {
        if line.trim() == "•" {
            let mut rest = lines.clone();
            if let Some(next) = rest.find(|l| !l.trim().is_empty())
                && !next.trim_start().starts_with('•')
            {
                if after_item {
                    while out.last().is_some_and(|s: &String| s.trim().is_empty()) {
                        out.pop();
                    }
                }
                out.push(format!("{} {}", line.trim_end(), next.trim_start()));
                lines = rest;
                after_item = true;
                continue;
            }
        }
        if !line.trim().is_empty() {
            after_item = false;
        }
        out.push(line.to_owned());
    }
    out.join("\n")
}

// Only legacy plain text lacks HTML anchor information.
pub(crate) fn article_parts(text: &str) -> Vec<(String, Option<String>)> {
    let mut parts = Vec::new();
    for line in text.split_inclusive('\n') {
        let mut rest = line;
        while let Some(pos) = rest
            .find("https://")
            .into_iter()
            .chain(rest.find("http://"))
            .min()
        {
            let token = rest[pos..]
                .split([' ', '\t', '\r', '\n', '<', '>', '"'])
                .next()
                .unwrap();
            let mut addr = token.trim_end_matches(['.', ',', ';', ':', '!']);
            for (open, close) in [('(', ')'), ('[', ']')] {
                if addr.ends_with(close) && addr.matches(close).count() > addr.matches(open).count()
                {
                    addr = &addr[..addr.len() - 1];
                }
            }
            let prefix = &rest[..pos];
            rest = &rest[pos + addr.len()..];
            let Some(url) = browser_url(addr) else {
                parts.push((format!("{prefix}{addr}"), None));
                continue;
            };
            if !prefix.is_empty() {
                parts.push((prefix.to_owned(), None));
            }
            let shown = if reqwest::Url::parse(addr).is_ok_and(|u| u.as_str() != url) {
                url.clone()
            } else {
                addr.to_owned()
            };
            parts.push((shown, Some(url)));
        }
        if !rest.is_empty() {
            parts.push((rest.to_owned(), None));
        }
    }
    parts
}

fn assignment_links(
    site: Site,
    a: &Value,
    description: &reminders::Article,
) -> Vec<(String, String)> {
    let mut links = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut add = |label: &str, raw: &str| {
        if let Some(url) = browser_url(raw)
            && seen.insert(url.clone())
        {
            let label = if label.is_empty() { &url } else { label };
            links.push((label.to_owned(), url));
        }
    };
    for file in a["introattachments"].as_array().into_iter().flatten() {
        let Some(path) = file["fileurl"]
            .as_str()
            .and_then(|url| url.strip_prefix(site.url))
            .filter(|path| path.starts_with('/'))
        else {
            continue;
        };
        let path = path
            .strip_prefix("/webservice/pluginfile.php/")
            .map_or_else(|| path.to_owned(), |tail| format!("/pluginfile.php/{tail}"));
        add(
            file["filename"].as_str().unwrap_or_default(),
            &format!("{}{path}", site.url),
        );
    }
    if let reminders::Article::Courses { text, anchors } = description {
        for (a, b, url) in anchors {
            if let Some(label) = text.get(*a..*b) {
                add(label, url);
            }
        }
    }
    links
}

pub(crate) fn parse(site: Site, data: &Value) -> Result<Vec<Item>> {
    let mut items = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for course in data["courses"].as_array().ok_or(crate::UNREADABLE)? {
        for a in course["assignments"].as_array().ok_or(crate::UNREADABLE)? {
            let timestamp = a["duedate"].as_u64().ok_or(crate::UNREADABLE)?;
            if timestamp == 0 || a["nosubmissions"] == 1 {
                continue;
            }
            let id = a["id"]
                .as_u64()
                .filter(|id| *id > 0)
                .ok_or(crate::UNREADABLE)?;
            if !seen.insert(id) {
                continue;
            }
            let due = i64::try_from(timestamp)
                .ok()
                .and_then(|t| DateTime::from_timestamp(t, 0))
                .ok_or(crate::UNREADABLE)?
                .with_timezone(&Local)
                .naive_local();
            if id >= QUIZ {
                return Err(crate::UNREADABLE);
            }
            let (page, description) = reminders::assign_page(site, a);
            items.push(Item {
                team: a["teamsubmission"] == 1,
                page,
                links: assignment_links(site, a, &description),
                description,
                site,
                id,
                // Moodle sends names HTML-escaped, so "=>" arrives as "=&gt;".
                title: reminders::html_text(a["name"].as_str().ok_or(crate::UNREADABLE)?),
                course: reminders::html_text(
                    course["fullname"]
                        .as_str()
                        .or(course["shortname"].as_str())
                        .ok_or(crate::UNREADABLE)?,
                ),
                real: None,
                due,
                status: if (a["teamsubmission"] == 0 || a["teamsubmission"] == 1)
                    && a["nosubmissions"] == 0
                {
                    Status::Pending
                } else {
                    Status::Unknown
                },
            });
        }
    }
    items.sort_by_key(Item::cursor);
    Ok(items)
}

#[derive(Clone, Debug)]
pub struct Loaded {
    pub items: Vec<Item>,
    pub quiz_missing: bool,
}
pub fn load(site: Site) -> Result<Option<Loaded>> {
    let Some(token) = crate::login::saved(site)? else {
        return Ok(None);
    };
    let client = crate::client()?;
    let course_ids = crate::active_courses(site, &client, &token)?;
    let (data, quizzes) = std::thread::scope(|scope| {
        let quiz = scope.spawn(|| {
            crate::request_courses(site, &client, &token, crate::QUIZZES, course_ids.as_deref())
        });
        (
            crate::request_courses(site, &client, &token, LIST, course_ids.as_deref()),
            quiz.join().unwrap(),
        )
    });
    let data = data?;
    check(&data)?;
    let mut items = parse(site, &data)?;
    let quiz_missing = match quizzes.and_then(|q| {
        check(&q)?;
        Ok(q)
    }) {
        Ok(q) if q["quizzes"].is_array() => {
            add_quizzes(&mut items, site, &data, &q);
            false
        }
        Err(crate::INVALID_TOKEN) => return Err(crate::INVALID_TOKEN),
        _ => true,
    };
    Ok(Some(Loaded {
        items,
        quiz_missing,
    }))
}

pub fn add_quizzes(items: &mut Vec<Item>, site: Site, list: &Value, data: &Value) {
    for q in data["quizzes"].as_array().into_iter().flatten() {
        let (Some(id), Some(cm), Some(title), Some(due)) = (
            q["id"].as_u64().filter(|i| (1..QUIZ).contains(i)),
            q["coursemodule"].as_u64().filter(|i| *i > 0),
            q["name"].as_str(),
            q["timeclose"]
                .as_i64()
                .filter(|t| *t > 0)
                .and_then(|t| DateTime::from_timestamp(t, 0)),
        ) else {
            continue;
        };
        let course = list["courses"]
            .as_array()
            .and_then(|cs| cs.iter().find(|c| c["id"] == q["course"]))
            .and_then(|c| c["fullname"].as_str())
            .unwrap_or("Quiz");
        let mut description = Vec::new();
        if let Some(open) = q["timeopen"]
            .as_i64()
            .filter(|t| *t > 0)
            .and_then(|t| DateTime::from_timestamp(t, 0))
        {
            description.push(format!(
                "Mở lúc {}",
                open.with_timezone(&Local).format("%H:%M %d/%m/%Y")
            ));
        }
        if let Some(limit) = q["timelimit"].as_u64().filter(|t| *t > 0) {
            description.push(format!(
                "Thời lượng {} phút {} giây",
                limit / 60,
                limit % 60
            ));
        }
        let page = format!("{}/mod/quiz/view.php?id={cm}", site.url);
        let intro = reminders::html_article(q["intro"].as_str().unwrap_or_default(), &page);
        items.push(Item {
            site,
            id: id | QUIZ,
            team: false,
            title: format!("Quiz: {}", reminders::html_text(title)),
            course: reminders::html_text(course),
            due: due.with_timezone(&Local).naive_local(),
            real: None,
            status: Status::Pending,
            description: intro.prepend(description.join("\n")),
            page,
            links: vec![],
        });
    }
}

pub fn lookup(
    id: u64,
    team: bool,
    fetch: impl FnOnce(&str, Option<u64>) -> Result<Value>,
) -> Result<Status> {
    let quiz = id & QUIZ != 0;
    let data = fetch(
        if quiz { crate::ATTEMPTS } else { STATUS },
        Some(id & !QUIZ),
    )?;
    check(&data)?;
    if quiz {
        return Ok(match data["attempts"].as_array() {
            Some(attempts) if attempts.iter().any(|a| a["state"] == "finished") => {
                Status::Submitted
            }
            Some(a)
                if a.is_empty() && !data["warnings"].as_array().is_some_and(|w| !w.is_empty()) =>
            {
                Status::Open
            }
            _ => Status::Unknown,
        });
    }
    Ok(status(&data, team))
}
pub(crate) fn status(data: &Value, team: bool) -> Status {
    let last = &data["lastattempt"];
    if team
        && last["submissiongroupmemberswhoneedtosubmit"]
            .as_array()
            .is_some_and(|v| !v.is_empty())
    {
        return Status::Unknown;
    }
    match last[if team { "teamsubmission" } else { "submission" }]["status"].as_str() {
        Some("submitted") => Status::Submitted,
        Some("draft") => Status::Draft,
        Some("new" | "reopened") => Status::Open,
        _ => Status::Unknown,
    }
}

fn statuses_with(
    ids: &[(u64, bool)],
    fetch: impl Fn(u64, bool) -> Result<Status> + Sync,
) -> Result<Vec<(u64, Status)>> {
    if ids.len() < 2 {
        return ids
            .iter()
            .copied()
            .map(|(id, team)| match fetch(id, team) {
                Ok(s) => Ok((id, s)),
                Err(crate::INVALID_TOKEN) => Err(crate::INVALID_TOKEN),
                Err(e) => {
                    crate::shared::errlog::write(e);
                    Ok((id, Status::Unknown))
                }
            })
            .collect();
    }
    let results: Vec<Result<(u64, Status)>> = std::thread::scope(|scope| {
        let jobs: Vec<_> = ids
            .iter()
            .copied()
            .map(|(id, team)| {
                let fetch = &fetch;
                scope.spawn(move || match fetch(id, team) {
                    Ok(s) => Ok((id, s)),
                    Err(crate::INVALID_TOKEN) => Err(crate::INVALID_TOKEN),
                    Err(e) => {
                        crate::shared::errlog::write(e);
                        Ok((id, Status::Unknown))
                    }
                })
            })
            .collect();
        jobs.into_iter().map(|job| job.join().unwrap()).collect()
    });
    results.into_iter().collect()
}

pub fn statuses(site: Site, ids: Vec<(u64, bool)>) -> Result<Vec<(u64, Status)>> {
    let token = crate::login::saved(site)?.ok_or(crate::INVALID_TOKEN)?;
    let client = crate::client()?;
    statuses_with(&ids, |id, team| {
        lookup(id, team, |method, arg| {
            request(site, &client, &token, method, arg)
        })
    })
}

pub(crate) type Completed = std::collections::BTreeSet<String>;

impl Item {
    pub(crate) fn completion_key(&self) -> String {
        format!("d:{}:{}", self.site.key, self.id)
    }
}

// What the student set for one thing themselves. Keys are completion keys, "x:" and an exam's key,
// or "l:" and a lesson's id.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(crate) struct Mark {
    // When they want course work done, and the course's deadline at that time.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub due: Option<NaiveDateTime>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub was: Option<NaiveDateTime>,
    // Remind this many minutes before.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<u32>,
}
pub(crate) type Marks = std::collections::BTreeMap<String, Mark>;

pub(crate) fn marks() -> Result<Marks> {
    let error = "Không đọc được các mốc của bạn.";
    match std::fs::read(crate::platform::data_dir().join("marks.json")) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| error),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Marks::new()),
        Err(_) => Err(error),
    }
}
pub(crate) fn save_marks(marks: &Marks) -> Result<()> {
    let error = "Không lưu được mốc của bạn.";
    let dir = crate::platform::data_dir();
    // A file that cannot be read must never be overwritten.
    crate::agenda::marks()?;
    std::fs::create_dir_all(&dir).map_err(|_| error)?;
    let bytes = serde_json::to_vec(marks).map_err(|_| error)?;
    reminders::save(&dir.join("marks.json"), &bytes).map_err(|_| error)
}
// Shows the student's marks as the deadlines. A mark that passed gives way to a later real one.
pub(crate) fn aim(items: &mut [Item], marks: &Marks, now: NaiveDateTime) {
    for i in items.iter_mut().filter(|i| i.site != PERSONAL) {
        let real = i.real.take().unwrap_or(i.due);
        i.due = real;
        if let Some(due) = marks.get(&i.completion_key()).and_then(|m| m.due)
            && due != real
            && (due > now || real <= now)
        {
            i.due = due;
            i.real = Some(real);
        }
    }
}

pub(crate) fn completed() -> Result<Completed> {
    let path = crate::platform::data_dir().join("completed.json");
    match std::fs::read(path) {
        Ok(bytes) => {
            serde_json::from_slice(&bytes).map_err(|_| "Không đọc được danh sách đã xong.")
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Completed::new()),
        Err(_) => Err("Không đọc được danh sách đã xong."),
    }
}

pub(crate) fn set_completed(key: String, done: bool) -> Result<Completed> {
    edit_completed(|keys| {
        if done {
            keys.insert(key)
        } else {
            keys.remove(&key)
        }
    })
}

pub(crate) fn clear_classroom_completed() -> Result<()> {
    edit_completed(|keys| {
        let count = keys.len();
        keys.retain(|key| !key.starts_with("d:classroom:"));
        keys.len() != count
    })
    .map(|_| ())
}

fn edit_completed(change: impl FnOnce(&mut Completed) -> bool) -> Result<Completed> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut keys = completed()?;
    if !change(&mut keys) {
        return Ok(keys);
    }
    let dir = crate::platform::data_dir();
    std::fs::create_dir_all(&dir).map_err(|_| "Không lưu được danh sách đã xong.")?;
    reminders::save(
        &dir.join("completed.json"),
        &serde_json::to_vec(&keys).unwrap(),
    )?;
    Ok(keys)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn legacy_notice_lists_keep_paragraphs_and_indentation() {
        let old = "1. Yêu cầu hình thức\n\n•\n\nĐộ dài: 2 trang A4.\n\n•\n\nĐịnh dạng: PDF.\n\n2. Nội dung";
        let fixed =
            "1. Yêu cầu hình thức\n\n• Độ dài: 2 trang A4.\n• Định dạng: PDF.\n\n2. Nội dung";
        assert_eq!(readable_text(old), fixed);
        assert_eq!(readable_text(fixed), fixed);
        assert_eq!(readable_text("  •\r\n\r\n  Con\r\n\r\n•"), "  • Con\n\n•");
    }

    #[test]
    fn project_description_links_preserve_the_destination_and_context() {
        let url = "https://docs.google.com/document/d/sample/edit?usp=drive_link&rtpof=true#here";
        let site = SITES[0];
        let article =
            reminders::html_article(&format!("Yêu cầu: <a href='{url}'>{url}</a>"), site.url);
        assert_eq!(
            article.parts(),
            vec![("Yêu cầu: ".into(), None), (url.into(), Some(url.into()))]
        );
        let html = "Đề · <a href='/a'><b>Đề</b></a> · <a href='/b'>Đề</a> https://plain.test";
        let article = reminders::html_article(html, site.url);
        assert_eq!(
            article.parts(),
            vec![
                ("Đề · ".into(), None),
                ("Đề".into(), Some(format!("{}/a", site.url))),
                (" · ".into(), None),
                ("Đề".into(), Some(format!("{}/b", site.url))),
                (" https://plain.test".into(), None)
            ]
        );
    }

    #[test]
    fn notice_links_survive_formatting_and_storage() {
        let html = "<pre>  a   </pre><table><tr><td>Đề</td><td><a href='file.php?a=1&amp;b=2'>Đề &amp; bài</a></td></tr></table>";
        let article = reminders::html_article(html, "https://example.org/mod/view.php")
            .prepend("Lưu ý".into());
        let notice: reminders::Notice = (1, "Tin".into(), "Bài".into(), "".into(), article);
        let cached: reminders::Notice =
            serde_json::from_slice(&serde_json::to_vec(&notice).unwrap()).unwrap();
        let parts = cached.4.parts();
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0].1, None);
        assert_eq!(
            parts[1],
            (
                "Đề & bài".into(),
                Some("https://example.org/mod/file.php?a=1&b=2".into())
            )
        );
        let old: reminders::Notice = serde_json::from_str(r#"[1,"Tin","Bài","","Đề"]"#).unwrap();
        assert_eq!(old.4.parts(), vec![("Đề".into(), None)]);
    }

    #[test]
    fn assignment_content_and_cache() {
        let site = SITES[1];
        let data = json!({"courses":[{"fullname":"SQL","assignments":[{
            "id":1,"cmid":42,"name":"Lab","duedate":1800000000,
            "intro":r#"<img src="x"> <a title="a b" HREF = 'https://example.org/doc?a=1&amp;token=x&amp;b=2#part'><b>Đề</b></a>"#,
            "activity":"<a href='https://example.org/doc?a=1&amp;b=2#part'>Đề</a> <a href=http://example.org/sql>SQL</a>",
            "introattachments":[
                {"filename":"Lab.pdf","fileurl":format!("{}/webservice/pluginfile.php/1/Lab.pdf?token=x",site.url)},
                {"fileurl":format!("{}.invalid/webservice/pluginfile.php/2",site.url)},
                {"fileurl":format!("{}@example.org/3",site.url)},
                {"fileurl":"file:///4"}
            ]
        }]}]});
        let items = parse(site, &data).unwrap();
        let item = &items[0];
        assert_eq!(item.description.as_str(), "[Ảnh] Đề\n\nĐề SQL");
        assert_eq!(item.page, format!("{}/mod/assign/view.php?id=42", site.url));
        assert_eq!(
            item.links,
            vec![
                (
                    "Lab.pdf".into(),
                    format!("{}/pluginfile.php/1/Lab.pdf", site.url)
                ),
                ("Đề".into(), "https://example.org/doc?a=1&b=2#part".into()),
                ("SQL".into(), "http://example.org/sql".into()),
            ]
        );
        let bytes = pack(item.due, &items);
        let (synced, cached) = unpack(&bytes).unwrap();
        assert!(pack(synced, &cached) == bytes);
    }

    #[test]
    fn raw_link_labels_are_compact() {
        let url = "https://docs.google.com/document/d/example/edit";
        assert_eq!(link_title(url, url), "Mở liên kết");
        assert_eq!(link_title("Đề bài", url), "Đề bài");
    }

    #[test]
    fn only_web_links() {
        let a = json!({"intro":"<a href='javascript:alert(1)'>x</a><a href='/doc'>x</a><a href='//host'>x</a><a href='file:///doc'>x</a>"});
        let site = SITES[0];
        let (_, article) = reminders::assign_page(site, &a);
        assert_eq!(
            assignment_links(site, &a, &article),
            vec![
                ("x".into(), format!("{}/doc", site.url)),
                ("x".into(), "https://host/".into())
            ]
        );
        assert_eq!(
            browser_url("https://example.org/?%74oken=x&TOKEN=y").as_deref(),
            Some("https://example.org/")
        );
    }

    #[test]
    fn old_cache_is_ignored() {
        let old = json!([1, [[SITES[0].key, 1, "Lab", "SQL", 2, 0]]]);
        assert!(unpack(&serde_json::to_vec(&old).unwrap()).is_none());
    }

    #[test]
    fn names_arrive_html_escaped_and_are_shown_as_text() {
        let list = json!({"courses":[{"id":1,"fullname":"CSDL &amp; SQL","assignments":[{"id":7,"name":"Lab 1 =&gt; nộp","duedate":1800000000,"nosubmissions":0,"teamsubmission":0}]}]});
        let mut items = parse(SITES[0], &list).unwrap();
        add_quizzes(
            &mut items,
            SITES[0],
            &list,
            &json!({"quizzes":[{"id":7,"course":1,"coursemodule":23,"name":"Ôn &lt;1&gt;","timeclose":1800000000}]}),
        );
        assert_eq!(
            (items[0].title.as_str(), items[0].course.as_str()),
            ("Lab 1 => nộp", "CSDL & SQL")
        );
        assert_eq!(
            (items[1].title.as_str(), items[1].course.as_str()),
            ("Quiz: Ôn <1>", "CSDL & SQL")
        );
    }

    #[test]
    fn quiz_keys_are_independent_and_do_not_allow_submissions() {
        let site = SITES[0];
        let list = json!({"courses":[{"id":1,"fullname":"SQL","assignments":[{"id":7,"name":"Lab","duedate":1800000000,"nosubmissions":0,"teamsubmission":0}]}]});
        let mut items = parse(site, &list).unwrap();
        add_quizzes(
            &mut items,
            site,
            &list,
            &json!({"quizzes":[{"id":7,"course":1,"coursemodule":23,"name":"SQL","timeclose":1800000000,"timelimit":1200},{"id":8,"name":"No close","coursemodule":9,"timeclose":0}]}),
        );
        assert_eq!(items.len(), 2);
        assert_ne!(items[0].key(), items[1].key());
        assert!(!items[1].assignment() && items[1].page.ends_with("/quiz/view.php?id=23"));
        assert_eq!(
            lookup(items[1].id, false, |m, id| {
                assert_eq!((m, id), (crate::ATTEMPTS, Some(7)));
                Ok(json!({"attempts":[{"state":"finished"}]}))
            })
            .unwrap(),
            Status::Submitted
        );
        assert_eq!(
            status(
                &json!({"lastattempt":{"teamsubmission":{"status":"submitted"},"submissiongroupmemberswhoneedtosubmit":[99]}}),
                true
            ),
            Status::Unknown
        );
        let mut cache: Value = serde_json::from_slice(&pack(items[0].due, &items)).unwrap();
        cache[1][0].as_array_mut().unwrap().pop();
        assert_eq!(
            unpack(&serde_json::to_vec(&cache).unwrap())
                .unwrap()
                .1
                .len(),
            2
        );
    }
    #[test]
    fn local_deadlines_and_team_status() {
        let data = json!({"courses":[{"fullname":"Hệ điều hành","assignments":[
            {"id":1,"duedate":0},{"id":2,"duedate":500,"nosubmissions":1},
            {"id":3,"cmid":123,"name":"Lab","duedate":1800000000,"nosubmissions":0,"teamsubmission":1},
            {"id":3,"cmid":123,"name":"Lab","duedate":1800000000,"nosubmissions":0,"teamsubmission":1}
        ]}]});
        let list = parse(crate::SITES[0], &data).unwrap();
        assert_eq!(list.len(), 1);
        let item = &list[0];
        assert_eq!(item.id, 3);
        assert_eq!(item.status, Status::Pending);
        assert!(item.team);
        assert_eq!(
            status(
                &json!({"lastattempt":{"submission":{"status":"new"},"teamsubmission":{"status":"submitted"}}}),
                true
            ),
            Status::Submitted
        );
        assert_eq!(
            item.due.and_local_timezone(Local).unwrap().timestamp(),
            1800000000
        );
        assert_eq!(normalize(&item.course), "he dieu hanh");
        assert_eq!(status(&json!({}), false), Status::Unknown);
    }

    #[test]
    fn parallel_statuses_preserve_order_and_propagate_expired_token() {
        let ids = [(10, false), (20, true), (30, false)];
        let barrier = std::sync::Barrier::new(3);
        let rows = statuses_with(&ids, |id, team| {
            barrier.wait();
            match (id, team) {
                (10, false) => Ok(Status::Submitted),
                (20, true) => Err("temporary"),
                _ => Ok(Status::Draft),
            }
        })
        .unwrap();
        assert_eq!(
            rows,
            vec![
                (10, Status::Submitted),
                (20, Status::Unknown),
                (30, Status::Draft)
            ]
        );
        let expired = statuses_with(&ids, |id, _| {
            if id == 20 {
                Err(crate::INVALID_TOKEN)
            } else {
                Ok(Status::Open)
            }
        });
        assert_eq!(expired, Err(crate::INVALID_TOKEN));
    }
}

#[test]
#[ignore = "requires an existing Courses session"]
fn live_read_only() {
    let token = crate::login::saved(crate::SITES[0]).unwrap().unwrap();
    let data = request(
        crate::SITES[0],
        &crate::client().unwrap(),
        &token,
        LIST,
        None,
    )
    .unwrap();
    check(&data).unwrap();
    let items = parse(crate::SITES[0], &data).unwrap();
    let now = Local::now().naive_local();
    let future = items.iter().filter(|i| i.due >= now).count();
    let recent = items
        .iter()
        .filter(|i| (i.due - now).num_days().abs() < 30)
        .count();
    println!(
        "{} deadlines, {future} upcoming, {recent} within 30 days",
        items.len()
    );
    let ids: Vec<_> = items
        .iter()
        .filter(|i| i.status == Status::Pending && i.due >= now)
        .map(|i| (i.id, i.team))
        .collect();
    let updates = statuses(crate::SITES[0], ids).unwrap();
    let confirmed = updates
        .iter()
        .filter(|(_, s)| *s != Status::Unknown)
        .count();
    println!(
        "{confirmed}/{} individual statuses confirmed",
        updates.len()
    );
    assert_eq!(
        updates.len(),
        items
            .iter()
            .filter(|i| i.status == Status::Pending && i.due >= now)
            .count()
    );
}

pub fn weekday(day: chrono::NaiveDate) -> &'static str {
    [
        "Thứ Hai",
        "Thứ Ba",
        "Thứ Tư",
        "Thứ Năm",
        "Thứ Sáu",
        "Thứ Bảy",
        "Chủ nhật",
    ][chrono::Datelike::weekday(&day).num_days_from_monday() as usize]
}

// A deadline in the small hours reads as that day's evening, so say which night it ends.
pub fn night_note(due: chrono::NaiveDateTime) -> Option<String> {
    use chrono::Timelike;
    if due.hour() >= 5 {
        return None;
    }
    let before = due.date().pred_opt()?;
    let (night, date) = (weekday(before), before.format("%d/%m"));
    Some(if due.hour() == 0 && due.minute() == 0 {
        format!("tức 24:00 {night} {date}")
    } else {
        format!("đêm {night} {date}, rạng {}", weekday(due.date()))
    })
}

#[cfg(test)]
mod night_tests {
    #[test]
    fn small_hours_name_the_night_before() {
        let note = |hour, minute| {
            chrono::NaiveDate::from_ymd_opt(2026, 12, 20)
                .and_then(|day| day.and_hms_opt(hour, minute, 0))
                .and_then(super::night_note)
        };
        assert_eq!(note(0, 0).as_deref(), Some("tức 24:00 Thứ Bảy 19/12"));
        assert_eq!(
            note(1, 30).as_deref(),
            Some("đêm Thứ Bảy 19/12, rạng Chủ nhật")
        );
        assert_eq!((note(5, 0), note(23, 59)), (None, None));
    }
}
