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
            Self::Unknown => ("check", "Cần kiểm tra"),
            Self::Open => ("clock", "Chưa nộp"),
            Self::Draft => ("draft", "Bản nháp"),
            Self::Submitted => ("done", "Đã nộp"),
        }
    }
}
#[derive(Clone, Debug)]
pub struct Item {
    pub site: Site,
    pub id: u64,
    pub title: String,
    pub course: String,
    pub due: NaiveDateTime,
    pub status: Status,
    pub description: String,
    pub page: String,
    pub links: Vec<(String, String)>,
}

pub type Cursor = (NaiveDateTime, u64, Site);

impl Item {
    pub fn key(&self) -> (Site, u64) {
        (self.site, self.id)
    }
    pub fn cursor(&self) -> Cursor {
        (self.due, self.id, self.site)
    }
}

// The last synced list, kept so that the window has something to show while it syncs again.
type Row = (
    String,
    u64,
    String,
    String,
    i64,
    u8,
    String,
    String,
    Vec<(String, String)>,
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
        .map(|i| {
            (
                i.site.key.into(),
                i.id,
                i.title.clone(),
                i.course.clone(),
                i.due.and_utc().timestamp(),
                i.status as u8,
                i.description.clone(),
                i.page.clone(),
                i.links.clone(),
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
        .filter_map(
            |(key, id, title, course, due, status, description, page, links)| {
                Some(Item {
                    site: SITES.into_iter().find(|s| s.key == key)?,
                    id,
                    title,
                    course,
                    due: time(due)?,
                    description,
                    page,
                    links,
                    status: *STATUSES.get(usize::from(status))?,
                })
            },
        )
        .collect();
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

fn assignment_links(site: Site, a: &Value) -> Vec<(String, String)> {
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
    for html in ["intro", "activity"]
        .iter()
        .filter_map(|key| a[key].as_str())
    {
        let mut anchor: Option<(usize, String)> = None;
        for (pos, _) in html.match_indices('<') {
            let Some((tag, _)) = html[pos + 1..].split_once('>') else {
                break;
            };
            if tag.trim().eq_ignore_ascii_case("/a") {
                if let Some((start, url)) = anchor.take()
                    && start <= pos
                {
                    add(&reminders::html_text(&html[start..pos]), &url);
                }
            } else if let Some((name, attrs)) = tag.split_once(char::is_whitespace)
                && name.eq_ignore_ascii_case("a")
            {
                anchor = href(attrs).map(|url| (pos + tag.len() + 2, url.replace("&amp;", "&")));
            }
        }
    }
    links
}

pub(crate) fn parse(site: Site, data: &Value) -> Result<Vec<Item>> {
    let mut items = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for course in data["courses"]
        .as_array()
        .ok_or("Thiếu danh sách môn học.")?
    {
        for a in course["assignments"]
            .as_array()
            .ok_or("Thiếu danh sách bài tập.")?
        {
            let timestamp = a["duedate"].as_u64().ok_or("Thiếu trường hạn nộp.")?;
            if timestamp == 0 || a["nosubmissions"] == 1 {
                continue;
            }
            let id = a["id"]
                .as_u64()
                .filter(|id| *id > 0)
                .ok_or("Mã bài không hợp lệ.")?;
            if !seen.insert(id) {
                continue;
            }
            let due = i64::try_from(timestamp)
                .ok()
                .and_then(|t| DateTime::from_timestamp(t, 0))
                .ok_or("Hạn nộp không hợp lệ.")?
                .with_timezone(&Local)
                .naive_local();
            let (page, description) = reminders::assign_page(site, a);
            items.push(Item {
                page,
                description,
                links: assignment_links(site, a),
                site,
                id,
                title: a["name"].as_str().ok_or("Thiếu tên bài.")?.into(),
                course: course["fullname"]
                    .as_str()
                    .or(course["shortname"].as_str())
                    .ok_or("Thiếu tên môn.")?
                    .into(),
                due,
                status: if a["teamsubmission"] == 0 && a["nosubmissions"] == 0 {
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

pub fn load(site: Site) -> Result<Option<Vec<Item>>> {
    let Some(token) = crate::login::saved(site)? else {
        return Ok(None);
    };
    let data = request(site, &crate::client()?, &token, LIST, None)?;
    check(&data)?;
    parse(site, &data).map(Some)
}

pub(crate) fn status(data: &Value) -> Status {
    match data["lastattempt"]["submission"]["status"].as_str() {
        Some("submitted") => Status::Submitted,
        Some("draft") => Status::Draft,
        Some("new" | "reopened") => Status::Open,
        _ => Status::Unknown,
    }
}

pub fn statuses(site: Site, ids: Vec<u64>) -> Result<Vec<(u64, Status)>> {
    let token = crate::login::saved(site)?.ok_or(crate::INVALID_TOKEN)?;
    let client = crate::client()?;
    let mut updates = vec![];
    for id in ids {
        let data = request(site, &client, &token, STATUS, Some(id))?;
        let state = match check(&data) {
            Ok(()) => status(&data),
            Err(crate::INVALID_TOKEN) => return Err(crate::INVALID_TOKEN),
            Err(e) => {
                eprintln!("{e}");
                Status::Unknown
            }
        };
        updates.push((id, state));
    }
    Ok(updates)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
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
        assert_eq!(item.description, "[Ảnh] Đề\n\nĐề SQL");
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
    fn only_absolute_web_links() {
        let a = json!({"intro":"<a href='javascript:alert(1)'>x</a><a href='/doc'>x</a><a href='//host'>x</a><a href='file:///doc'>x</a>"});
        assert!(assignment_links(SITES[0], &a).is_empty());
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
        assert_eq!(item.status, Status::Unknown);
        assert_eq!(
            item.due.and_local_timezone(Local).unwrap().timestamp(),
            1800000000
        );
        assert_eq!(normalize(&item.course), "he dieu hanh");
        assert_eq!(status(&json!({})), Status::Unknown);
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
        .map(|i| i.id)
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
