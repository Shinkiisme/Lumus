use crate::{LIST, Result, SITES, STATUS, Site, check, request};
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
type Row = (String, u64, String, String, i64, u8);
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
        .filter_map(|(key, id, title, course, due, status)| {
            Some(Item {
                site: SITES.into_iter().find(|s| s.key == key)?,
                id,
                title,
                course,
                due: time(due)?,
                status: *STATUSES.get(usize::from(status))?,
            })
        })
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
            items.push(Item {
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
