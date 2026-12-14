use crate::{
    DISCUSSIONS, FORUMS, LIST, Result, STATUS,
    agenda::{self, Status},
    check, client, login, request,
};
use chrono::Local;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::Write,
    process::Command,
};

// Per account, store only assignment IDs, due timestamps and the last reminder window.
type History = BTreeMap<u64, (i64, i64)>;
// Sent notifications, newest first: (unix seconds, kind, body).
pub type Notice = (i64, String, String);
const KEPT: usize = 10;
const UNNOTIFIED: i64 = 25;
const STATE_ERROR: &str = "Không đọc hoặc ghi được lịch sử nhắc hạn.";

fn window(left: i64) -> i64 {
    if left <= 24 * 3600 { 24 } else { UNNOTIFIED }
}

fn plan(previous: Option<(i64, i64)>, due: i64, now: i64) -> Option<&'static str> {
    if due <= now {
        return None;
    }
    match previous {
        None => Some("Bài tập mới"),
        Some((old, _)) if old != due => Some("Hạn nộp đã thay đổi"),
        Some((_, sent)) if window(due - now) < sent => Some("Sắp đến hạn"),
        _ => None,
    }
}

fn notify(title: &str, body: &str) -> Result<()> {
    let icon =
        gio::glib::user_data_dir().join("icons/hicolor/128x128/apps/io.courseflow.Desktop.png");
    let ok = Command::new("/usr/bin/notify-send")
        .args(["-a", "CourseFlow", "-i"])
        .arg(icon)
        .args(["--", title, &gio::glib::markup_escape_text(body)])
        .status()
        .is_ok_and(|s| s.success());
    if ok {
        Ok(())
    } else {
        Err("Không gửi được thông báo hệ thống.")
    }
}

fn data_dir() -> std::path::PathBuf {
    gio::glib::user_data_dir().join("courseflow")
}

pub fn recent() -> Vec<Notice> {
    read_notices(&data_dir().join("notices.json"))
}

// An unreadable log only empties the list; it must not stop reminders.
fn read_notices(path: &std::path::Path) -> Vec<Notice> {
    fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn record(path: &std::path::Path, notice: Notice) -> Result<()> {
    let mut all = read_notices(path);
    all.insert(0, notice);
    all.truncate(KEPT);
    save(path, &serde_json::to_vec(&all).map_err(|_| STATE_ERROR)?)
}

fn save(path: &std::path::Path, bytes: &[u8]) -> Result<()> {
    let temp = path.with_extension("tmp");
    let mut file = File::create(&temp).map_err(|_| STATE_ERROR)?;
    file.write_all(bytes)
        .and_then(|_| file.flush())
        .and_then(|_| file.sync_all())
        .and_then(|_| fs::rename(temp, path))
        .map_err(|_| STATE_ERROR)
}

pub fn run() -> Result<()> {
    let dir = data_dir();
    fs::create_dir_all(&dir).map_err(|_| STATE_ERROR)?;
    let lock = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("reminders.lock"))
        .map_err(|_| STATE_ERROR)?;
    lock.try_lock().map_err(|_| "Đang kiểm tra nhắc hạn.")?;
    let result = match login::saved()? {
        Some(token) => sync(&dir, &token),
        None => Err(crate::INVALID_TOKEN),
    };
    // A persistent byte suppresses repeated sign-in prompts until a successful sync.
    if result == Err(crate::INVALID_TOKEN) {
        if lock.metadata().map_err(|_| STATE_ERROR)?.len() == 0 {
            notify(
                "Cần đăng nhập lại",
                "Mở CourseFlow để tiếp tục nhận nhắc hạn.",
            )?;
            lock.set_len(1).map_err(|_| STATE_ERROR)?;
        }
    } else if result.is_ok() {
        lock.set_len(0).map_err(|_| STATE_ERROR)?;
    }
    result
}

// (discussion id, title, author) of unseen topics created after `since`; replies are ignored.
fn fresh(data: &Value, since: i64, seen: &BTreeSet<u64>) -> Vec<(u64, String, String)> {
    let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
    data["discussions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|d| d["created"].as_i64().is_some_and(|at| at > since))
        .filter_map(|d| {
            let id = d["discussion"].as_u64()?;
            (!seen.contains(&id)).then(|| (id, text(&d["name"]), text(&d["userfullname"])))
        })
        .collect()
}

fn forums(
    dir: &std::path::Path,
    account: u64,
    courses: &Value,
    fetch: impl Fn(&str, Option<u64>) -> Result<Value>,
) -> Result<()> {
    let path = dir.join(format!("forums-{account}.json"));
    let (since, mut seen): (i64, BTreeSet<u64>) = match fs::read(&path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| STATE_ERROR)?,
        // The first run reaches back one day instead of announcing every old topic.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            (chrono::Utc::now().timestamp() - 24 * 3600, BTreeSet::new())
        }
        Err(_) => return Err(STATE_ERROR),
    };
    let store = |seen: &BTreeSet<u64>| {
        save(
            &path,
            &serde_json::to_vec(&(since, seen)).map_err(|_| STATE_ERROR)?,
        )
    };
    store(&seen)?;
    let forums = fetch(FORUMS, None)?;
    for forum in forums.as_array().ok_or("Sai định dạng diễn đàn.")? {
        let Some(id) = forum["id"].as_u64() else {
            continue;
        };
        if forum["numdiscussions"] == 0 {
            continue;
        }
        let data = match fetch(DISCUSSIONS, Some(id)) {
            Ok(data) => data,
            Err(crate::INVALID_TOKEN) => return Err(crate::INVALID_TOKEN),
            // One closed forum must not hide the others.
            Err(e) => {
                eprintln!("{e}");
                continue;
            }
        };
        let course = courses["courses"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|c| c["id"] == forum["course"])
            .and_then(|c| c["fullname"].as_str())
            .or(forum["name"].as_str())
            .unwrap_or_default();
        for (topic, title, author) in fresh(&data, since, &seen) {
            let kind = "Bài mới trên diễn đàn";
            let body = format!("{title}\n{course} · {author}");
            notify(kind, &body)?;
            seen.insert(topic);
            store(&seen)?;
            let notice = (chrono::Utc::now().timestamp(), kind.to_string(), body);
            if let Err(e) = record(&dir.join("notices.json"), notice) {
                eprintln!("{e}");
            }
        }
    }
    Ok(())
}

fn sync(dir: &std::path::Path, token: &str) -> Result<()> {
    let client = client()?;
    let fetch = |method: &str, id| {
        let data = request(&client, token, method, id)?;
        // The forum list is a bare array, which carries no error fields.
        if !data.is_array() {
            check(&data)?;
        }
        Ok::<_, &'static str>(data)
    };
    let account = fetch("core_webservice_get_site_info", None)?["userid"]
        .as_u64()
        .filter(|id| *id > 0)
        .ok_or("Không xác định được tài khoản Moodle.")?;
    let path = dir.join(format!("reminders-{account}.json"));
    let list = fetch(LIST, None)?;
    let items = agenda::parse(&list)?;
    // Forum trouble must not stop deadline reminders.
    match forums(dir, account, &list, fetch) {
        Err(crate::INVALID_TOKEN) => return Err(crate::INVALID_TOKEN),
        Err(e) => eprintln!("Diễn đàn: {e}"),
        Ok(()) => (),
    }
    let mut history: History = match fs::read(&path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| STATE_ERROR)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let now = Local::now().naive_local();
            let initial: History = items
                .iter()
                .filter(|i| i.due > now)
                .map(|i| (i.id, (i.due.and_utc().timestamp(), UNNOTIFIED)))
                .collect();
            save(
                &path,
                &serde_json::to_vec(&initial).map_err(|_| STATE_ERROR)?,
            )?;
            println!("Đã ghi nhận {} hạn nộp hiện có.", initial.len());
            return Ok(());
        }
        Err(_) => return Err(STATE_ERROR),
    };
    let mut sent = 0;
    for item in items {
        let due = item.due.and_utc().timestamp();
        let now = Local::now().naive_local().and_utc().timestamp();
        let old = history.get(&item.id).copied();
        let Some(kind) = plan(old, due, now) else {
            continue;
        };
        let status = if item.status == Status::Pending {
            match fetch(STATUS, Some(item.id)) {
                Ok(data) => agenda::status(&data),
                Err(crate::INVALID_TOKEN) => return Err(crate::INVALID_TOKEN),
                Err(e) => {
                    eprintln!("{e}");
                    Status::Unknown
                }
            }
        } else {
            item.status
        };
        let left = (item.due - Local::now().naive_local()).num_seconds();
        if left <= 0 {
            continue;
        }
        let mut mark = window(left);
        if status == Status::Unknown && old.is_some_and(|(date, _)| date == due) {
            continue;
        }
        let mut notice = None;
        if status != Status::Submitted {
            let note = if status == Status::Unknown {
                " · Cần kiểm tra trạng thái"
            } else {
                ""
            };
            let body = format!(
                "{}\n{} · {}{}",
                item.title,
                item.course,
                item.due.format("%H:%M ngày %d/%m"),
                note
            );
            notify(kind, &body)?;
            notice = Some((chrono::Utc::now().timestamp(), kind.to_string(), body));
            sent += 1;
        } else {
            mark = 0
        }
        history.insert(item.id, (due, mark));
        save(
            &path,
            &serde_json::to_vec(&history).map_err(|_| STATE_ERROR)?,
        )?;
        // Logged after the history, so a failed log never repeats a notification.
        if let Some(notice) = notice
            && let Err(e) = record(&dir.join("notices.json"), notice)
        {
            eprintln!("{e}");
        }
    }
    println!("Đã gửi {sent} thông báo.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn notices_keep_the_newest() {
        let path = std::env::temp_dir().join(format!("cf-notices-{}.json", std::process::id()));
        for at in 0..12 {
            record(&path, (at, "Bài tập mới".into(), "Lab".into())).unwrap();
        }
        let all = read_notices(&path);
        fs::remove_file(&path).unwrap();
        assert_eq!((all.len(), all[0].0, all[9].0), (10, 11, 2));
    }
    #[test]
    fn only_recent_unseen_topics() {
        let data = serde_json::json!({"discussions": [
            {"discussion": 1, "created": 50, "name": "old", "userfullname": "A"},
            {"discussion": 2, "created": 150, "name": "seen", "userfullname": "A"},
            {"discussion": 3, "created": 150, "name": "new", "userfullname": "B"},
        ]});
        let topics = fresh(&data, 100, &BTreeSet::from([2]));
        assert_eq!(topics, [(3, "new".into(), "B".into())]);
    }
    #[test]
    fn new_changed_or_24h() {
        assert_eq!(plan(None, 90000, 0), Some("Bài tập mới"));
        assert_eq!(plan(None, 100, 100), None);
        assert_eq!(plan(Some((86401, 25)), 86401, 0), None);
        assert_eq!(plan(Some((86400, 25)), 86400, 0), Some("Sắp đến hạn"));
        for sent in [24, 6, 1, 0] {
            assert_eq!(plan(Some((3600, sent)), 3600, 0), None);
        }
        for due in [91000, 3600] {
            assert_eq!(plan(Some((90000, 24)), due, 0), Some("Hạn nộp đã thay đổi"));
        }
    }
}
