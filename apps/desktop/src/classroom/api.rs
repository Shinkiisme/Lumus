use super::{Class, Work};
use crate::Result;
use chrono::{DateTime, NaiveDate, Utc};
use reqwest::blocking::Client;
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const OFFLINE: &str = "Chưa kết nối được Google Classroom. Kiểm tra mạng rồi thử lại.";
const DENIED: &str =
    "Cần quyền đọc lớp và bài tập. Kiểm tra Classroom API và quyền truy cập rồi kết nối lại.";
const INVALID: &str = "Dữ liệu Classroom không đầy đủ. Hãy thử lại.";
const EXPIRED: &str = "Phiên Classroom hết hạn. Ngắt kết nối rồi kết nối lại.";
fn due(work: &Value) -> Result<Option<DateTime<Utc>>> {
    let date = &work["dueDate"];
    if date.is_null() {
        return Ok(None);
    }
    let date: NaiveDate = NaiveDate::from_ymd_opt(
        serde_json::from_value(date["year"].clone()).map_err(|_| INVALID)?,
        serde_json::from_value(date["month"].clone()).map_err(|_| INVALID)?,
        serde_json::from_value(date["day"].clone()).map_err(|_| INVALID)?,
    )
    .ok_or(INVALID)?;
    // Missing TimeOfDay components are zero; an absent time defaults to 23:59 UTC.
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Time {
        hours: u32,
        minutes: u32,
        seconds: u32,
    }
    let time: Time = if work["dueTime"].is_null() {
        Time {
            hours: 23,
            minutes: 59,
            seconds: 0,
        }
    } else {
        serde_json::from_value(work["dueTime"].clone()).map_err(|_| INVALID)?
    };
    Ok(Some(
        date.and_hms_opt(time.hours, time.minutes, time.seconds)
            .ok_or(INVALID)?
            .and_utc(),
    ))
}

fn pages(key: &str, mut fetch: impl FnMut(&str) -> Result<Value>) -> Result<Vec<Value>> {
    let mut token = String::new();
    let mut seen = BTreeSet::new();
    let mut rows = Vec::new();
    loop {
        let mut page = fetch(&token)?;
        if !page.is_object() {
            return Err(INVALID);
        }
        if let Some(items) = page.get_mut(key) {
            rows.append(items.as_array_mut().ok_or(INVALID)?);
        }
        match page.get("nextPageToken") {
            None => return Ok(rows),
            Some(Value::String(next)) if next.is_empty() => return Ok(rows),
            Some(Value::String(next)) if seen.insert(next.clone()) => token = next.clone(),
            _ => return Err(INVALID),
        }
    }
}

fn direct_classroom_link(raw: &str) -> String {
    if raw.starts_with("https://classroom.google.com/") && raw != "https://classroom.google.com/" {
        raw.into()
    } else {
        String::new()
    }
}

fn read(http: &Client, access: &str, endpoint: &str) -> Result<Vec<Class>> {
    let list = |path: &str, key: &str, fields: &str, filters: &[(&str, &str)]| {
        pages(key, |page| {
            let mut request = http
                .get(format!("{endpoint}{path}"))
                .bearer_auth(access)
                .query(filters)
                .query(&[("fields", fields)]);
            if !page.is_empty() {
                request = request.query(&[("pageToken", page)])
            }
            let response = request.send().map_err(|_| OFFLINE)?;
            match response.status().as_u16() {
                200 => response.json().map_err(|_| INVALID),
                401 => Err(EXPIRED),
                403 => {
                    let error = response.json::<Value>().unwrap_or_default();
                    match error["error"]["details"][0]["reason"].as_str() {
                        Some("SERVICE_DISABLED") => {
                            Err("Google Classroom API chưa bật trong dự án OAuth này.")
                        }
                        Some("ACCESS_TOKEN_SCOPE_INSUFFICIENT") => {
                            Err("Google báo thiếu quyền truy cập Classroom.")
                        }
                        _ => Err(match key {
                            "courses" => "Google từ chối đọc danh sách lớp.",
                            "courseWork" => "Google từ chối đọc bài tập trong lớp.",
                            _ => "Google từ chối đọc trạng thái nộp bài.",
                        }),
                    }
                }
                429 => Err("Google đang giới hạn lượt đọc. Thử lại sau."),
                _ => Err(OFFLINE),
            }
        })
    };

    let courses = list(
        "",
        "courses",
        "nextPageToken,courses(id,name,section,creationTime,courseState,alternateLink)",
        &[
            ("studentId", "me"),
            ("courseStates", "ACTIVE"),
            ("courseStates", "ARCHIVED"),
        ],
    )?;
    let mut classes = Vec::new();
    for c in courses {
        let id = required(&c, "id")?;
        let archived = match required(&c, "courseState")? {
            "ACTIVE" => false,
            "ARCHIVED" => true,
            _ => return Err(INVALID),
        };
        let mut class = Class {
            id: id.into(),
            name: required(&c, "name")?.into(),
            section: c["section"].as_str().unwrap_or_default().into(),
            link: direct_classroom_link(c["alternateLink"].as_str().unwrap_or_default()),
            created: created(&c)?,
            archived,
            work: Vec::new(),
        };
        if !archived {
            let path = format!("/{id}/courseWork");
            let work = list(
                &path,
                "courseWork",
                "nextPageToken,courseWork(id,title,creationTime,dueDate,dueTime,alternateLink)",
                &[],
            )?;
            if !work.is_empty() {
                let submissions = list(
                    &format!("{path}/-/studentSubmissions"),
                    "studentSubmissions",
                    "nextPageToken,studentSubmissions(courseWorkId,state)",
                    &[("userId", "me")],
                )?;
                class.work = assignments(work, &submissions)?;
            }
        }
        classes.push(class);
    }
    Ok(classes)
}

fn required<'a>(v: &'a Value, field: &str) -> Result<&'a str> {
    v[field].as_str().filter(|s| !s.is_empty()).ok_or(INVALID)
}

fn created(v: &Value) -> Result<Option<i64>> {
    v.get("creationTime")
        .map(|_| {
            DateTime::parse_from_rfc3339(required(v, "creationTime")?)
                .map(|time| time.timestamp())
                .map_err(|_| INVALID)
        })
        .transpose()
}

fn assignments(work: Vec<Value>, submissions: &[Value]) -> Result<Vec<Work>> {
    let mut states = BTreeMap::new();
    for s in submissions {
        states.insert(required(s, "courseWorkId")?, required(s, "state")?);
    }
    work.into_iter()
        .map(|w| {
            let id = required(&w, "id")?;
            Ok(Work {
                id: id.into(),
                title: required(&w, "title")?.into(),
                created: created(&w)?,
                due: due(&w)?.map(|t| t.timestamp()),
                state: states.get(id).copied().unwrap_or_default().into(),
                link: direct_classroom_link(w["alternateLink"].as_str().unwrap_or_default()),
            })
        })
        .collect()
}

pub(super) fn identity(http: &Client, token: &str) -> Result<(String, String)> {
    let response = http
        .get("https://openidconnect.googleapis.com/v1/userinfo")
        .bearer_auth(token)
        .send()
        .map_err(|_| OFFLINE)?;
    match response.status().as_u16() {
        401 => return Err(EXPIRED),
        403 => return Err(DENIED),
        200 => {}
        _ => return Err(OFFLINE),
    }
    let profile: Value = response.json().map_err(|_| INVALID)?;
    Ok((
        required(&profile, "sub")?.into(),
        required(&profile, "email")?.into(),
    ))
}

pub(super) fn fetch(http: &Client, token: &str) -> Result<Vec<Class>> {
    read(http, token, "https://classroom.googleapis.com/v1/courses")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::{io::Write, net::TcpListener, time::Duration};

    #[test]
    fn classroom_reads_only_own_work_across_pages() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = format!("http://{}/courses", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            use std::io::{BufRead, BufReader};
            for (path, filter, body) in [
                (
                    "/courses?",
                    "studentId=me",
                    json!({"courses":[{"id":"9","name":"Math","courseState":"ACTIVE","alternateLink":"https://classroom.google.com/c/9"},{"id":"10","name":"Old","courseState":"ARCHIVED","alternateLink":"https://classroom.google.com/"}]}),
                ),
                (
                    "/courses/9/courseWork?",
                    "fields=",
                    json!({"nextPageToken":"more"}),
                ),
                (
                    "/courses/9/courseWork?",
                    "pageToken=more",
                    json!({"courseWork":[{"id":"2","title":"Lab","dueDate":{"year":2026,"month":12,"day":31},"dueTime":{"hours":18},"alternateLink":"https://classroom.google.com/c/9"}]}),
                ),
                (
                    "/courses/9/courseWork/-/studentSubmissions?",
                    "userId=me",
                    json!({"studentSubmissions":[{"courseWorkId":"2","state":"TURNED_IN"}]}),
                ),
            ] {
                let (mut stream, _) = listener.accept().unwrap();
                let mut request = String::new();
                BufReader::new(&stream).read_line(&mut request).unwrap();
                assert!(request.starts_with(&format!("GET {path}")) && request.contains(filter));
                assert!(!request.to_lowercase().contains("grade"));
                let body = body.to_string();
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
            }
        });
        let http = Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(3))
            .build()
            .unwrap();
        let rows = read(&http, "test", &endpoint).unwrap();
        server.join().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].link, "https://classroom.google.com/c/9");
        assert!(rows[1].link.is_empty());

        assert!(rows[1].archived && rows[1].work.is_empty());
        let row = &rows[0].work[0];
        assert_eq!(row.state, "TURNED_IN");
        assert!(!row.link.is_empty());
        let vn = chrono::FixedOffset::east_opt(7 * 3600).unwrap();
        let due = DateTime::from_timestamp(row.due.unwrap(), 0).unwrap();
        assert_eq!(
            due.with_timezone(&vn).to_rfc3339(),
            "2027-01-01T01:00:00+07:00"
        );
    }

    #[test]
    fn undated_work_and_missing_submissions_survive() {
        let list=(0..4).map(|n|json!({"id":n.to_string(),"title":"Task","alternateLink":"https://example.org"})).collect();
        let rows = assignments(list, &[]).unwrap();
        assert_eq!(rows.len(), 4);
        assert!(
            rows.iter()
                .all(|w| w.due.is_none() && w.link.is_empty() && w.state.is_empty())
        );
        let date = json!({"dueDate":{"year":2026,"month":12,"day":27}});
        assert_eq!(
            due(&date).unwrap().unwrap().to_rfc3339(),
            "2026-12-27T23:59:00+00:00"
        );
        assert!(due(&json!({"dueDate":{"year":2026,"month":2,"day":30}})).is_err());
        assert_eq!(direct_classroom_link(""), "");
        assert_eq!(direct_classroom_link("https://classroom.google.com/"), "");
        assert_eq!(direct_classroom_link("https://example.org/c/9"), "");
        assert_eq!(
            direct_classroom_link("https://classroom.google.com/c/9"),
            "https://classroom.google.com/c/9"
        );
    }

    #[test]
    fn reject_partial_lists_and_pagination_cycles() {
        assert_eq!(
            pages("courses", |p| if p.is_empty() {
                Ok(json!({"courses":[{}],"nextPageToken":"p"}))
            } else {
                Err(OFFLINE)
            }),
            Err(OFFLINE)
        );
        assert_eq!(
            pages("courses", |p| Ok(
                json!({"nextPageToken":if p=="p"{"q"}else{"p"}})
            )),
            Err(INVALID)
        );
    }
}
