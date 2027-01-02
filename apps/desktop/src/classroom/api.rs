use super::{Attachment, Class, Post, Work};
use crate::{Result, ui::subjects::web_link};
use chrono::{DateTime, NaiveDate, Utc};
#[cfg(test)]
use reqwest::blocking::Client;
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const OFFLINE: &str = "Chưa kết nối được Google Classroom. Kiểm tra mạng rồi thử lại.";
const DENIED: &str =
    "Cần quyền đọc lớp và bài tập. Kiểm tra Classroom API và quyền truy cập rồi kết nối lại.";
const INVALID: &str = "Dữ liệu Classroom không đầy đủ. Hãy thử lại.";
const EXPIRED: &str = "Phiên Classroom hết hạn. Ngắt kết nối rồi kết nối lại.";
const UNGRANTED: &str = "Google báo thiếu quyền truy cập Classroom.";
// Only the names and addresses of what is attached.
const ATTACHED: &str = "materials(driveFile(driveFile(title,alternateLink)),youtubeVideo(title,alternateLink),link(title,url),form(title,formUrl),gem(title,url),notebook(title,url))";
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

// The first line of a post: enough to name it, on screen and in a notice.
fn headline(text: Option<&str>) -> String {
    let line = text
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or_default();
    let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
    match line.char_indices().nth(80) {
        Some((end, _)) => format!("{}…", line[..end].trim_end()),
        None => line,
    }
}

// A kind Lumus does not know is skipped.
fn attachments(item: &Value) -> Vec<Attachment> {
    let mut found: Vec<Attachment> = Vec::new();
    for m in item["materials"].as_array().into_iter().flatten() {
        let Some((title, url)) = [
            (&m["driveFile"]["driveFile"], "alternateLink"),
            (&m["youtubeVideo"], "alternateLink"),
            (&m["link"], "url"),
            (&m["form"], "formUrl"),
            (&m["gem"], "url"),
            (&m["notebook"], "url"),
        ]
        .into_iter()
        .find_map(|(kind, field)| Some((&kind["title"], web_link(kind[field].as_str()?)?))) else {
            continue;
        };
        let url = String::from(url);
        let mut title = headline(title.as_str());
        if title.is_empty() {
            title = url.clone();
        }
        if found.iter().all(|f| f.url != url) {
            found.push(Attachment { title, url });
        }
    }
    found
}

fn posts(rows: Vec<Value>, name: &str) -> Result<Vec<Post>> {
    rows.iter()
        .map(|p| {
            Ok(Post {
                id: required(p, "id")?.into(),
                title: headline(p[name].as_str()),
                link: direct_classroom_link(p["alternateLink"].as_str().unwrap_or_default()),
                updated: required(p, "updateTime")?.into(),
                files: attachments(p),
            })
        })
        .collect()
}

/// The classes, and whether a permission for materials or announcements is missing.
fn read(
    http: &crate::Http,
    access: &str,
    endpoint: &str,
    previous: &[Class],
) -> Result<(Vec<Class>, bool)> {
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
                    let reason = |name: &str| {
                        error["error"]["details"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .any(|d| d["reason"] == name)
                    };
                    if reason("SERVICE_DISABLED") {
                        Err("Google Classroom API chưa bật trong dự án OAuth này.")
                    } else if reason("ACCESS_TOKEN_SCOPE_INSUFFICIENT") {
                        Err(UNGRANTED)
                    } else {
                        Err(match key {
                            "courses" => "Google từ chối đọc danh sách lớp.",
                            "courseWork" => "Google từ chối đọc bài tập trong lớp.",
                            _ => "Google từ chối đọc trạng thái nộp bài.",
                        })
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
    // A permission that is missing is asked about once. Any other trouble keeps what the class had.
    let optional = |ungranted: &mut bool,
                    path: String,
                    key: &str,
                    name: &str,
                    kept: Option<&Vec<Post>>|
     -> Result<Option<Vec<Post>>> {
        if *ungranted {
            return Ok(None);
        }
        let fields = format!("nextPageToken,{key}(id,{name},alternateLink,updateTime,{ATTACHED})");
        match list(&path, key, &fields, &[]).and_then(|rows| posts(rows, name)) {
            Ok(rows) => Ok(Some(rows)),
            Err(EXPIRED) => Err(EXPIRED),
            Err(UNGRANTED) => {
                *ungranted = true;
                Ok(None)
            }
            Err(e) => {
                crate::shared::errlog::write(format_args!("Classroom: {e}"));
                Ok(kept.cloned())
            }
        }
    };
    let (mut no_materials, mut no_announcements) = (false, false);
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
            materials: None,
            announcements: None,
            attached: !archived,
        };
        if !archived {
            let path = format!("/{id}/courseWork");
            let work = list(
                &path,
                "courseWork",
                &format!(
                    "nextPageToken,courseWork(id,title,creationTime,dueDate,dueTime,alternateLink,{ATTACHED})"
                ),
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
            let kept = previous.iter().find(|p| p.id == class.id);
            class.materials = optional(
                &mut no_materials,
                format!("/{id}/courseWorkMaterials"),
                "courseWorkMaterial",
                "title",
                kept.and_then(|k| k.materials.as_ref()),
            )?;
            class.announcements = optional(
                &mut no_announcements,
                format!("/{id}/announcements"),
                "announcements",
                "text",
                kept.and_then(|k| k.announcements.as_ref()),
            )?;
        }
        classes.push(class);
    }
    Ok((classes, no_materials || no_announcements))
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
                files: attachments(&w),
            })
        })
        .collect()
}

pub(super) fn identity(http: &crate::Http, token: &str) -> Result<(String, String)> {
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

pub(super) fn fetch(
    http: &crate::Http,
    token: &str,
    previous: &[Class],
) -> Result<(Vec<Class>, bool)> {
    read(
        http,
        token,
        "https://classroom.googleapis.com/v1/courses",
        previous,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::{io::Write, net::TcpListener, time::Duration};

    // Answers each request by what it asks for, until `asked` requests have come.
    fn serve(
        asked: usize,
        answer: impl Fn(&str) -> (u16, Value) + Send + 'static,
    ) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = format!("http://{}/courses", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            use std::io::{BufRead, BufReader};
            (0..asked)
                .map(|_| {
                    let (mut stream, _) = listener.accept().unwrap();
                    let mut request = String::new();
                    BufReader::new(&stream).read_line(&mut request).unwrap();
                    let (status, body) = answer(&request);
                    let body = body.to_string();
                    write!(
                        stream,
                        "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    )
                    .unwrap();
                    request
                })
                .collect()
        });
        (endpoint, server)
    }

    fn local() -> crate::Http {
        Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(3))
            .build()
            .unwrap()
            .into()
    }

    fn two_classes() -> Value {
        json!({"courses":[
            {"id":"9","name":"Math","courseState":"ACTIVE"},
            {"id":"10","name":"Code","courseState":"ACTIVE"}
        ]})
    }

    // Coursework is empty; `lists` answers the two optional lists.
    fn optional_only(
        lists: impl Fn(&str) -> (u16, Value) + Send + 'static,
    ) -> impl Fn(&str) -> (u16, Value) + Send + 'static {
        move |request| {
            if request.starts_with("GET /courses?") {
                (200, two_classes())
            } else if request.contains("/courseWork?") {
                (200, json!({}))
            } else {
                lists(request)
            }
        }
    }

    fn ungranted() -> (u16, Value) {
        // The reason is not the first detail.
        (
            403,
            json!({"error":{"details":[{"@type":"x"},{"reason":"ACCESS_TOKEN_SCOPE_INSUFFICIENT"}]}}),
        )
    }

    #[test]
    fn a_missing_permission_is_asked_once_and_never_fails_the_sync() {
        // Old permissions only: courses, two courseWork, and one try at each optional list.
        let (endpoint, server) = serve(5, optional_only(|_| ungranted()));
        let (rows, missing) = read(&local(), "test", &endpoint, &[]).unwrap();
        let asked = server.join().unwrap();
        assert!(missing);
        assert!(
            rows.iter()
                .all(|c| c.materials.is_none() && c.announcements.is_none() && c.attached)
        );
        assert_eq!(
            asked.iter().filter(|r| r.contains("announcements")).count(),
            1
        );

        // One of the two: the other is read for every class.
        let (endpoint, server) = serve(
            6,
            optional_only(|r| {
                if r.contains("courseWorkMaterials") {
                    ungranted()
                } else {
                    (200, json!({}))
                }
            }),
        );
        let (rows, missing) = read(&local(), "test", &endpoint, &[]).unwrap();
        server.join().unwrap();
        assert!(missing);
        assert!(
            rows.iter()
                .all(|c| c.materials.is_none() && c.announcements.is_some())
        );
    }

    #[test]
    fn one_class_that_fails_keeps_what_it_had() {
        let previous: Vec<Class> = serde_json::from_value(json!([{
            "id":"9","name":"Math","section":"","created":null,"archived":false,"work":[],
            "materials":[{"id":"m","title":"Kept","link":"","updated":"a","files":[]}]
        }]))
        .unwrap();
        for status in [403, 404, 429, 500] {
            let (endpoint, server) = serve(
                7,
                optional_only(move |r| {
                    if r.starts_with("GET /courses/9/courseWorkMaterials") {
                        (status, json!({}))
                    } else {
                        (200, json!({}))
                    }
                }),
            );
            let (rows, missing) = read(&local(), "test", &endpoint, &previous).unwrap();
            server.join().unwrap();
            assert!(!missing);
            assert_eq!(rows[0].materials.as_ref().unwrap()[0].title, "Kept");
            assert!(rows[1].materials.as_ref().unwrap().is_empty());
        }
        let (endpoint, server) = serve(3, optional_only(|_| (401, json!({}))));
        assert_eq!(
            read(&local(), "test", &endpoint, &previous).err(),
            Some(EXPIRED)
        );
        server.join().unwrap();
    }

    #[test]
    fn every_kind_of_attachment_is_listed_across_pages() {
        let kinds = json!([
            {"driveFile":{"driveFile":{"title":"Slide.pdf","alternateLink":"https://drive.google.com/a"}}},
            {"youtubeVideo":{"title":"Video","alternateLink":"https://youtu.be/b"}},
            {"link":{"url":"https://example.org/c"}},
            {"form":{"title":"Phiếu","formUrl":"https://docs.google.com/forms/d"}},
            {"gem":{"title":"Gem","url":"https://gemini.google.com/gem/e"}},
            {"notebook":{"title":"Sổ","url":"https://notebooklm.google.com/f"}},
            {"hologram":{"title":"Unknown","url":"https://example.org/g"}},
            {"link":{"title":"Not a web address","url":"javascript:alert(1)"}},
            {"link":{"title":"Twice","url":"https://example.org/c"}}
        ]);
        let long = format!("\n  {}  \nsecond line", "a".repeat(100));
        let (endpoint, server) = serve(6, move |r| {
            let body = if r.starts_with("GET /courses?") {
                json!({"courses":[{"id":"9","name":"Math","courseState":"ACTIVE"}]})
            } else if r.contains("/courseWork?") {
                json!({"courseWork":[{"id":"w","title":"Lab","materials":kinds}]})
            } else if r.contains("studentSubmissions") {
                json!({})
            } else if r.contains("announcements") {
                json!({"announcements":[{"id":"p","text":long,"updateTime":"t"}]})
            } else if r.contains("pageToken=more") {
                json!({"courseWorkMaterial":[{"id":"m2","title":"Two","updateTime":"t"}]})
            } else {
                json!({"nextPageToken":"more","courseWorkMaterial":[
                    {"id":"m1","title":"One","updateTime":"t","materials":kinds}]})
            };
            (200, body)
        });
        let (rows, _) = read(&local(), "test", &endpoint, &[]).unwrap();
        let asked = server.join().unwrap();
        assert!(asked.iter().all(|r| !r.to_lowercase().contains("grade")));
        let materials = rows[0].materials.as_ref().unwrap();
        assert_eq!(materials.len(), 2);
        let titles: Vec<_> = materials[0].files.iter().map(|f| &f.title).collect();
        assert_eq!(
            titles,
            [
                "Slide.pdf",
                "Video",
                "https://example.org/c",
                "Phiếu",
                "Gem",
                "Sổ"
            ]
        );
        assert_eq!(rows[0].work[0].files.len(), 6);
        assert_eq!(
            rows[0].announcements.as_ref().unwrap()[0].title,
            format!("{}…", "a".repeat(80))
        );
    }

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
                ("/courses/9/courseWorkMaterials?", "fields=", json!({})),
                ("/courses/9/announcements?", "fields=", json!({})),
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
            .unwrap()
            .into();
        let (rows, _) = read(&http, "test", &endpoint, &[]).unwrap();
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
