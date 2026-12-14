use crate::{
    DISCUSSIONS, FORUMS, INVALID_TOKEN, LIST, Result, SITES, STATUS, Site,
    agenda::{self, Status, night_note},
    check, client, login, request,
};
use chrono::Local;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{BufRead, BufReader, Write},
    os::unix::process::CommandExt,
    process::{Command, Stdio},
};

// Per account, store only assignment IDs, due timestamps and the last reminder window.
type History = BTreeMap<u64, (i64, i64)>;
// Sent notifications, newest first: (unix seconds, kind, body, Courses link, content).
pub type Notice = (i64, String, String, String, String);
type State = (std::path::PathBuf, Vec<u8>);
#[derive(Default)]
struct Pending {
    notices: Vec<Notice>,
    files: Vec<State>,
}

fn filename(site: Site, kind: &str, account: u64) -> String {
    if site == SITES[0] {
        format!("{kind}-{account}.json")
    } else {
        format!("{kind}-{}-{account}.json", site.key)
    }
}
const KEPT: usize = 5;
const UNNOTIFIED: i64 = 25;
const STATE_ERROR: &str = "Không đọc hoặc ghi được lịch sử nhắc hạn.";

// Readable text from Moodle's HTML; images and attachments stay on the Courses page.
fn html_text(html: &str) -> String {
    let mut text = String::new();
    for (n, part) in html.split('<').enumerate() {
        let rest = match part.split_once('>') {
            Some((tag, rest)) if n > 0 => {
                let name = tag.split([' ', '/']).find(|s| !s.is_empty()).unwrap_or("");
                match name {
                    "br" | "p" | "div" | "tr" | "h1" | "h2" | "h3" | "h4" => text.push('\n'),
                    "li" if !tag.starts_with('/') => text.push_str("\n• "),
                    _ => (),
                }
                rest
            }
            _ => {
                if n > 0 {
                    text.push('<');
                }
                part
            }
        };
        text.push_str(&rest.replace(['\r', '\n'], " "));
    }
    // &amp; goes last so that escaped entities are not decoded twice.
    for (entity, c) in [
        ("&nbsp;", " "),
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&quot;", "\""),
        ("&#39;", "'"),
        ("&#039;", "'"),
        ("&amp;", "&"),
    ] {
        text = text.replace(entity, c);
    }
    let mut lines: Vec<&str> = text.lines().map(str::trim).collect();
    lines.dedup_by(|a, b| a.is_empty() && b.is_empty());
    lines.join("\n").trim().to_string()
}

// (page link, description). Assignment pages use the course module ID, not the assignment ID.
fn assign_page(site: Site, list: &Value, id: u64) -> (String, String) {
    let found = list["courses"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| c["assignments"].as_array())
        .flatten()
        .find(|a| a["id"].as_u64() == Some(id));
    let link = found
        .and_then(|a| a["cmid"].as_u64())
        .map(|cmid| format!("{}/mod/assign/view.php?id={cmid}", site.url))
        .unwrap_or_default();
    let intro = found.and_then(|a| a["intro"].as_str()).unwrap_or_default();
    (link, html_text(intro))
}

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

// The popup waits for a click in its own unit, so it outlives the oneshot reminder service.
fn notify(title: &str, body: &str, link: &str) -> Result<()> {
    const ERROR: &str = "Không gửi được thông báo hệ thống.";
    let mut child = Command::new("/usr/bin/systemd-run")
        .args(["--user", "--collect", "--quiet", "--pipe"])
        .args(["--expand-environment=no", "--"])
        .arg(std::env::current_exe().map_err(|_| ERROR)?)
        .args(["--popup", title, body, link])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|_| ERROR)?;
    let mut id = String::new();
    let read = BufReader::new(child.stdout.take().ok_or(ERROR)?).read_line(&mut id);
    match read {
        Ok(n) if n > 0 => Ok(()),
        _ => Err(ERROR),
    }
}

// Shows one popup, reports that it was sent, then opens the app if it gets clicked.
pub fn popup(title: &str, body: &str, link: &str) -> Result<()> {
    const ERROR: &str = "Không gửi được thông báo hệ thống.";
    let mut child = Command::new("/usr/bin/notify-send")
        .args(["-p", "-A", "default=Mở", "-a", "CourseFlow"])
        .args(["-i", "io.courseflow.Desktop"])
        .args(["--", title, &gio::glib::markup_escape_text(body)])
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|_| ERROR)?;
    let mut lines = BufReader::new(child.stdout.take().ok_or(ERROR)?).lines();
    let id = lines.next().and_then(|l| l.ok()).ok_or(ERROR)?;
    println!("{id}");
    let clicked = lines.map_while(|l| l.ok()).any(|l| l == "default");
    let _ = child.wait();
    if clicked {
        // exec keeps the app inside this unit; a child would be killed when the unit ends.
        let _ = Command::new(std::env::current_exe().map_err(|_| ERROR)?)
            .args(["--open", link])
            .exec();
        return Err("Không mở được CourseFlow.");
    }
    Ok(())
}

// Assignments without a deadline to track are announced once; returns the new seen list.
fn undated(
    site: Site,
    list: &Value,
    seen: Option<&BTreeSet<u64>>,
    batch: &mut Vec<Notice>,
) -> BTreeSet<u64> {
    let mut ids = seen.cloned().unwrap_or_default();
    for course in list["courses"].as_array().into_iter().flatten() {
        let name = course["fullname"].as_str().unwrap_or_default();
        for a in course["assignments"].as_array().into_iter().flatten() {
            let Some(id) = a["id"].as_u64() else { continue };
            if a["duedate"] != 0 && a["nosubmissions"] != 1 {
                continue;
            }
            let past = a["duedate"]
                .as_i64()
                .is_some_and(|due| due != 0 && due <= chrono::Utc::now().timestamp());
            if ids.insert(id) && seen.is_some() && !past {
                let (link, intro) = assign_page(site, list, id);
                batch.push((
                    chrono::Utc::now().timestamp(),
                    "Bài tập mới".into(),
                    format!("{}\n{name}", a["name"].as_str().unwrap_or_default()),
                    link,
                    intro,
                ));
            }
        }
    }
    ids
}

// One popup per run, however many items it found.
fn summary(batch: &[Notice]) -> Option<(String, String)> {
    const LINES: usize = 4;
    match batch {
        [] => None,
        [(_, kind, body, ..)] => Some((kind.clone(), body.clone())),
        _ => {
            let mut lines: Vec<String> = batch
                .iter()
                .take(LINES)
                .map(|(_, kind, body, ..)| format!("{kind}: {}", body.lines().next().unwrap_or("")))
                .collect();
            if batch.len() > LINES {
                lines.push(format!("và {} thông báo khác", batch.len() - LINES));
            }
            Some((format!("{} thông báo mới", batch.len()), lines.join("\n")))
        }
    }
}

pub(crate) fn data_dir() -> std::path::PathBuf {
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

pub(crate) fn save(path: &std::path::Path, bytes: &[u8]) -> Result<()> {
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
    let mut mask = lock.metadata().map_err(|_| STATE_ERROR)?.len();
    let mut pending = Pending::default();
    let mut result = Ok(());
    let active = crate::synced_sites(&crate::Studies::saved(), &crate::saved_off());
    for (index, site) in SITES.into_iter().enumerate() {
        if !active.contains(&site) {
            continue;
        }
        let sync_result = login::saved(site)
            .and_then(|token| token.map(|token| sync(&dir, site, &token)).transpose());
        if let Err(e) = pending.collect(index, sync_result, &mut mask, notify) {
            eprintln!("{}: {e}", site.name);
            result = Err(e);
        }
    }
    if lock.set_len(mask).is_err() {
        result = Err(STATE_ERROR);
    }
    // State is saved only after the popup, so a failed one is retried next run.
    if let Some((title, body)) = summary(&pending.notices) {
        // A single item opens itself; a group opens the notification list.
        let link = match pending.notices.as_slice() {
            [one] => one.3.as_str(),
            _ => "",
        };
        // Moodle text may contain NUL, which cannot be passed as a process argument.
        notify(&title, &body.replace('\0', "�"), link)?;
    }
    for (path, bytes) in pending.files {
        if let Err(e) = save(&path, &bytes) {
            result = Err(e);
        }
    }
    if !pending.notices.is_empty() {
        println!("Đã gộp {} thông báo.", pending.notices.len());
    }
    for notice in pending.notices {
        if let Err(e) = record(&dir.join("notices.json"), notice) {
            eprintln!("{e}");
        }
    }
    result
}

impl Pending {
    fn collect(
        &mut self,
        index: usize,
        result: Result<Option<Pending>>,
        mask: &mut u64,
        send: impl FnOnce(&str, &str, &str) -> Result<()>,
    ) -> Result<()> {
        // Lock length 1 retains the original FIT sign-in warning.
        let bit = 1 << index;
        match result {
            Ok(Some(data)) => {
                for (at, kind, body, link, content) in data.notices {
                    self.notices.push((
                        at,
                        kind,
                        format!("{} · {body}", SITES[index].name),
                        link,
                        content,
                    ));
                }
                self.files.extend(data.files);
                *mask &= !bit;
            }
            Ok(None) => *mask &= !bit,
            Err(INVALID_TOKEN) if *mask & bit == 0 => {
                send(
                    "Cần đăng nhập lại",
                    &format!(
                        "Mở CourseFlow để đăng nhập lại {} và tiếp tục nhận nhắc hạn.",
                        SITES[index].name
                    ),
                    "",
                )?;
                *mask |= bit;
                return Err(INVALID_TOKEN);
            }
            Err(e) => return Err(e),
        }
        Ok(())
    }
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
    site: Site,
    dir: &std::path::Path,
    account: u64,
    courses: &Value,
    fetch: impl Fn(&str, Option<u64>) -> Result<Value>,
    batch: &mut Vec<Notice>,
) -> Result<State> {
    let path = dir.join(filename(site, "forums", account));
    let (since, mut seen): (i64, BTreeSet<u64>) = match fs::read(&path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| STATE_ERROR)?,
        // The first run reaches back one day instead of announcing every old topic.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            (chrono::Utc::now().timestamp() - 24 * 3600, BTreeSet::new())
        }
        Err(_) => return Err(STATE_ERROR),
    };
    let state = |seen: &BTreeSet<u64>| serde_json::to_vec(&(since, seen)).map_err(|_| STATE_ERROR);
    // Written now so that `since` stays fixed even if this run fails later.
    save(&path, &state(&seen)?)?;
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
            let message = data["discussions"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|d| d["discussion"].as_u64() == Some(topic))
                .and_then(|d| d["message"].as_str())
                .unwrap_or_default();
            batch.push((
                chrono::Utc::now().timestamp(),
                "Bài mới trên diễn đàn".into(),
                format!("{title}\n{course} · {author}"),
                format!("{}/mod/forum/discuss.php?d={topic}", site.url),
                html_text(message),
            ));
            seen.insert(topic);
        }
    }
    let bytes = state(&seen)?;
    Ok((path, bytes))
}

fn sync(dir: &std::path::Path, site: Site, token: &str) -> Result<Pending> {
    let client = client()?;
    let fetch = |method: &str, id| {
        let data = request(site, &client, token, method, id)?;
        // The forum list is a bare array, which carries no error fields.
        if !data.is_array() {
            check(&data)?;
        }
        Ok::<_, &'static str>(data)
    };
    let account = crate::account(&fetch(crate::INFO, None)?)?;
    let path = dir.join(filename(site, "reminders", account));
    let list = fetch(LIST, None)?;
    let items = agenda::parse(site, &list)?;
    let mut batch = Vec::new();
    // Forum trouble must not stop deadline reminders.
    let forum_state = match forums(site, dir, account, &list, fetch, &mut batch) {
        Err(crate::INVALID_TOKEN) => return Err(crate::INVALID_TOKEN),
        Err(e) => {
            eprintln!("Diễn đàn: {e}");
            None
        }
        Ok(state) => Some(state),
    };
    let undated_path = dir.join(filename(site, "assigns", account));
    let seen: Option<BTreeSet<u64>> = match fs::read(&undated_path) {
        Ok(bytes) => Some(serde_json::from_slice(&bytes).map_err(|_| STATE_ERROR)?),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(_) => return Err(STATE_ERROR),
    };
    let seen = undated(site, &list, seen.as_ref(), &mut batch);
    let mut fresh_items = items;
    let mut history: History = match fs::read(&path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| STATE_ERROR)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let now = Local::now().naive_local();
            // The first run only records what already exists.
            let initial = fresh_items
                .drain(..)
                .filter(|i| i.due > now)
                .map(|i| (i.id, (i.due.and_utc().timestamp(), UNNOTIFIED)))
                .collect::<History>();
            println!("Đã ghi nhận {} hạn nộp hiện có.", initial.len());
            initial
        }
        Err(_) => return Err(STATE_ERROR),
    };
    for item in fresh_items {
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
        if status != Status::Submitted {
            let note = if status == Status::Unknown {
                " · Cần kiểm tra trạng thái"
            } else {
                ""
            };
            let mut due = item.due.format("%H:%M ngày %d/%m").to_string();
            if let Some(night) = night_note(item.due) {
                due = format!("{due} ({night})");
            }
            let body = format!("{}\n{} · {due}{note}", item.title, item.course);
            let (link, intro) = assign_page(site, &list, item.id);
            batch.push((
                chrono::Utc::now().timestamp(),
                kind.to_string(),
                body,
                link,
                intro,
            ));
        } else {
            mark = 0
        }
        history.insert(item.id, (due, mark));
    }
    let mut files = vec![
        (path, serde_json::to_vec(&history).map_err(|_| STATE_ERROR)?),
        (
            undated_path,
            serde_json::to_vec(&seen).map_err(|_| STATE_ERROR)?,
        ),
    ];
    files.extend(forum_state);
    Ok(Pending {
        notices: batch,
        files,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn state_files_keep_fit_names() {
        for kind in ["reminders", "forums", "assigns"] {
            assert_eq!(filename(SITES[0], kind, 7), format!("{kind}-7.json"));
            assert_eq!(filename(SITES[2], kind, 7), format!("{kind}-ctda-7.json"));
            assert_eq!(filename(SITES[1], kind, 7), format!("{kind}-hcmus-7.json"));
        }
    }

    #[test]
    fn expiry_and_failures_are_isolated() {
        let mut pending = Pending::default();
        let mut mask = 1;
        let mut alerts = vec![];
        for index in [0, 1, 1] {
            assert_eq!(
                pending.collect(index, Err(INVALID_TOKEN), &mut mask, |_, body, _| {
                    alerts.push(body.to_string());
                    Ok(())
                }),
                Err(INVALID_TOKEN)
            );
        }
        assert_eq!(mask, 3);
        assert_eq!(alerts.len(), 1);
        assert!(alerts[0].contains("HCMUS"));
        let success = Pending {
            notices: vec![(0, "New".into(), "Lab".into(), "".into(), "".into())],
            files: vec![("fit.json".into(), vec![1])],
        };
        pending
            .collect(0, Ok(Some(success)), &mut mask, |_, _, _| panic!())
            .unwrap();
        assert!(
            pending
                .collect(1, Err("offline"), &mut mask, |_, _, _| panic!())
                .is_err()
        );
        assert_eq!(mask, 2);
        assert_eq!(pending.files.len(), 1);
        assert_eq!(pending.notices.len(), 1);
        assert!(pending.notices[0].2.starts_with("FIT · "));
        pending
            .collect(1, Ok(None), &mut mask, |_, _, _| panic!())
            .unwrap();
        assert_eq!(mask, 0);
    }

    #[test]
    fn undated_assignments_are_announced_once() {
        let list = serde_json::json!({"courses":[{"fullname":"OS","assignments":[
            {"id":1,"cmid":9,"name":"Lab","duedate":0},
            {"id":2,"duedate":1800000000,"nosubmissions":0}
        ]}]});
        let mut batch = Vec::new();
        let first = undated(SITES[0], &list, None, &mut batch);
        assert!(batch.is_empty() && first.contains(&1) && !first.contains(&2));
        let seen = undated(SITES[0], &list, Some(&BTreeSet::new()), &mut batch);
        assert_eq!(batch.len(), 1);
        undated(SITES[0], &list, Some(&seen), &mut batch);
        assert_eq!(batch.len(), 1);
    }

    #[test]
    fn notices_keep_the_newest() {
        let path = std::env::temp_dir().join(format!("cf-notices-{}.json", std::process::id()));
        for at in 0..12 {
            let notice = (at, "Bài tập mới".into(), "Lab".into(), "".into(), "".into());
            record(&path, notice).unwrap();
        }
        let all = read_notices(&path);
        fs::remove_file(&path).unwrap();
        assert_eq!((all.len(), all[0].0, all[4].0), (5, 11, 7));
    }
    #[test]
    fn notice_content() {
        let list = serde_json::json!({"courses": [{"assignments": [
            {"id": 7, "cmid": 42, "intro": "<p>Nộp&nbsp;A &amp;lt; B</p>\n<ul><li>một</li></ul><br/>hết"}
        ]}]});
        let (link, text) = assign_page(SITES[1], &list, 7);
        assert_eq!(
            link,
            "https://courses.hcmus.edu.vn/mod/assign/view.php?id=42"
        );
        assert_eq!(text, "Nộp A &lt; B\n\n• một\nhết");
        assert_eq!(html_text("a < b"), "a < b");
    }
    #[test]
    fn popups_are_grouped() {
        let one: Notice = (0, "K".into(), "Lab\nMôn".into(), "".into(), "".into());
        assert_eq!(summary(&[]), None);
        assert_eq!(
            summary(std::slice::from_ref(&one)),
            Some(("K".into(), "Lab\nMôn".into()))
        );
        let (title, body) = summary(&vec![one; 6]).unwrap();
        assert_eq!(title, "6 thông báo mới");
        assert_eq!(body.lines().count(), 5);
        assert!(body.starts_with("K: Lab\n") && body.ends_with("và 2 thông báo khác"));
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
