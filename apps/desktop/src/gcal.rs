#[path = "gcal/sync.rs"]
mod bridge;
#[path = "gcal/remote.rs"]
mod remote;
use super::*;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{Duration as Span, Local, NaiveDateTime, TimeZone};
use reqwest::Method;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

// Set when Lumus is built: `LUMUS_GOOGLE_CLIENT_ID=… LUMUS_GOOGLE_CLIENT_SECRET=… cargo build`.
// Google treats the secret of a desktop app as public; it only names the app.
#[cfg(not(lumus_mobile))]
const CLIENT_ID: Option<&str> = option_env!("LUMUS_GOOGLE_CLIENT_ID");
#[cfg(not(lumus_mobile))]
const CLIENT_SECRET: Option<&str> = option_env!("LUMUS_GOOGLE_CLIENT_SECRET");
// Write permission is restricted to calendars this app created.
const SCOPE: &str = "https://www.googleapis.com/auth/calendar.app.created";
const API: &str = "https://www.googleapis.com/calendar/v3";
const TOKEN: &str = "https://oauth2.googleapis.com/token";
// Where the refresh token sits in the system keychain, next to the Courses tokens.
pub(crate) const ACCOUNT: Site = Site {
    key: "google",
    url: "https://calendar.google.com",
    name: "Google Calendar",
    scheme: "",
};
const DAYS_BACK: u64 = 1;
const DAYS_AHEAD: u64 = 35;
// Looked at again now and then even when nothing changed, to import remote changes.
const RECHECK: i64 = 900;
// After a failed run, wait this long before the next automatic try.
const BACKOFF: i64 = 300;
const EXAM_MINUTES: i64 = 90;
const DEADLINE_MINUTES: i64 = 30;

const OFFLINE: &str = "Không kết nối được Google. Kiểm tra mạng rồi thử lại.";
const REVOKED: &str = "Google không còn cho Lumus dùng lịch. Bấm Kết nối lại để cho phép lại.";
const NOT_SET: &str = "Bản Lumus này chưa dùng được với Google Calendar.";

#[cfg(not(lumus_mobile))]
fn credentials() -> Option<(&'static str, &'static str)> {
    Some((CLIENT_ID?, CLIENT_SECRET?)).filter(|(id, secret)| !id.is_empty() && !secret.is_empty())
}
#[cfg(not(lumus_mobile))]
pub(crate) fn available() -> bool {
    credentials().is_some()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct SyncKinds {
    pub lessons: bool,
    pub exams: bool,
    pub deadlines: bool,
    pub personal: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) struct State {
    #[serde(default)]
    pub book: bridge::Book,
    pub(super) calendar: String,
    #[serde(default)]
    subject_colors: BTreeMap<String, u8>,
    #[serde(default)]
    pub(super) kinds: SyncKinds,
    // Digest of the events last written, so an unchanged schedule costs no request.
    pushed: String,
    // When the calendar last matched, and when a run last tried.
    pub at: i64,
    tried: i64,
    pub events: usize,
    pub error: Option<String>,
}
fn path() -> PathBuf {
    platform::data_dir().join("google-calendar.json")
}
// Keep pending edits bound to the original account while detached.
#[cfg(not(lumus_mobile))]
pub(super) fn load() -> Option<State> {
    fs::metadata(path()).ok()?;
    let state = bridge::read().ok()?;
    (available() && !state.book.detached && !state.book.account.is_empty()).then_some(state)
}
#[cfg(not(lumus_mobile))]
pub(super) fn load_kinds() -> SyncKinds {
    bridge::read().map(|s| s.kinds).unwrap_or_default()
}
fn store(state: &State) -> Result<()> {
    fs::create_dir_all(platform::data_dir())
        .map_err(|_| "Không lưu được thông tin kết nối Google trên máy.")?;
    reminders::save(
        &path(),
        &serde_json::to_vec(state)
            .map_err(|_| "Không lưu được thông tin kết nối Google trên máy.")?,
    )
}

#[derive(Debug, PartialEq, Serialize)]
struct Event {
    #[serde(skip)]
    task: Option<u64>,
    #[serde(skip)]
    done: bool,
    #[serde(skip)]
    retired: bool,
    #[serde(skip)]
    lesson: bool,
    #[serde(skip)]
    id: String,
    summary: String,
    color: u8,
    location: String,
    description: String,
    start: NaiveDateTime,
    end: NaiveDateTime,
}
fn digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
// Google accepts ids made of 0-9 and a-v, so hex from a stable key is a valid, repeatable id.
fn event_id(key: &str) -> String {
    format!("cf{}", &digest(key.as_bytes())[..30])
}
impl Event {
    fn new(
        key: &str,
        summary: String,
        color: u8,
        start: NaiveDateTime,
        end: NaiveDateTime,
    ) -> Self {
        Self {
            task: None,
            done: false,
            retired: false,
            lesson: false,
            id: event_id(key),
            summary,
            color,
            location: String::new(),
            description: String::new(),
            start,
            end,
        }
    }
    fn hash(&self) -> String {
        digest(&serde_json::to_vec(self).unwrap_or_default())[..16].to_owned()
    }
    fn body(&self) -> Value {
        let time = |t: &NaiveDateTime| {
            json!({
                "dateTime": Local
                    .from_local_datetime(t)
                    .earliest()
                    .or_else(|| Local.from_local_datetime(t).latest())
                    .map(|t| t.to_rfc3339())
            })
        };
        json!({
            "id": self.id,
            "status": "confirmed",
            "summary": self.summary,
            "colorId": self.color.to_string(),
            "location": self.location,
            "description": self.description,
            "start": time(&self.start),
            "end": time(&self.end),
            "extendedProperties": {"private": {"lumus": self.hash()}},
        })
    }
}

// Reserve tomato for exams, tangerine for deadlines and graphite for personal tasks.
const SUBJECT_COLORS: [u8; 8] = [9, 10, 3, 5, 7, 4, 2, 1];

fn subject_color(colors: &mut BTreeMap<String, u8>, name: &str) -> u8 {
    if let Some(&color) = colors.get(name) {
        return color;
    }
    let color = SUBJECT_COLORS
        .into_iter()
        .min_by_key(|id| colors.values().filter(|&used| used == id).count())
        .unwrap();
    colors.insert(name.to_owned(), color);
    color
}

// Every event the calendar should hold between yesterday and five weeks ahead.
fn wanted(
    now: NaiveDateTime,
    colors: &mut BTreeMap<String, u8>,
    kinds: SyncKinds,
) -> Result<Vec<Event>> {
    let from = now.date() - chrono::Days::new(DAYS_BACK);
    let to = now.date() + chrono::Days::new(DAYS_AHEAD);
    let mut events = vec![];
    let portal = portal::strict_load()?;
    let classes = &portal.classes;
    let ended = subjects::Ended::load()?;
    let changes = adjust::strict_load()?;
    let mut lessons = Vec::new();
    let all = subjects::Ended::default();
    for day in from.iter_days().take_while(|d| *d <= to) {
        let active = adjust::lessons(classes, &changes, day, &ended);
        for lesson in adjust::lessons(classes, &changes, day, &all) {
            let retired = lesson.off
                || !active
                    .iter()
                    .any(|a| !a.off && a.name == lesson.name && a.start == lesson.start);
            lessons.push((day, lesson, retired));
        }
    }
    colors.retain(|name, id| {
        SUBJECT_COLORS.contains(id) && lessons.iter().any(|(_, l, _)| l.name == name)
    });
    for (day, l, retired) in lessons {
        let key = format!("lesson|{}|{day}|{}", l.name, l.start);
        let mut e = Event::new(
            &key,
            l.name.to_owned(),
            subject_color(colors, l.name),
            day.and_time(l.start),
            day.and_time(l.end),
        );
        e.lesson = true;
        e.retired = retired || !kinds.lessons;
        e.location = portal::place(l.room);
        e.description = [
            (!l.kind.is_empty()).then(|| l.kind.to_owned()),
            (!l.group.is_empty()).then(|| format!("Nhóm {}", l.group)),
            l.note.map(str::to_owned),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(", ");
        events.push(e);
    }
    let studies = crate::Studies::saved();
    let sites = crate::synced_sites(&studies, &crate::saved_off());
    if !sites.is_empty() {
        for (key, at, name, detail, place) in exams::scheduled(
            &studies,
            &sites,
            now - Span::minutes(EXAM_MINUTES),
            &portal,
            &changes,
        )? {
            if at.date() > to {
                continue;
            }
            let end = at + Span::minutes(EXAM_MINUTES);
            let mut e = Event::new(&format!("exam|{key}"), format!("Thi {name}"), 11, at, end);
            e.retired = !kinds.exams;
            e.location = place;
            e.description = format!("{detail}\nGiờ kết thúc chỉ là ước tính.");
            events.push(e);
        }
    }
    let mut courses = read_courses()?;
    agenda::aim(&mut courses, &agenda::marks()?, now);
    for (i, mine) in courses
        .into_iter()
        .filter(|i| sites.contains(&i.site))
        .map(|i| (i, false))
        .chain(personal::calendar_items()?.into_iter().map(|i| (i, true)))
    {
        if mine && !kinds.personal {
            continue;
        }
        // A completed personal task keeps its ID and completion flag on both devices.
        if i.due.date() < from || i.due.date() > to {
            continue;
        }
        let key = format!("due|{}|{}", i.site.key, i.id);
        let summary = if mine {
            format!("Việc: {}", i.title)
        } else {
            format!("Hạn nộp: {}", i.title)
        };
        let mut e = Event::new(
            &key,
            summary,
            if mine { 8 } else { 6 },
            i.due - Span::minutes(DEADLINE_MINUTES),
            i.due,
        );
        e.retired = !mine && (i.status == Status::Submitted || !kinds.deadlines);
        if mine {
            e.task = Some(i.id);
            e.done = i.status == Status::Submitted;
        }
        let mut lines = vec![];
        if let Some(real) = i.real {
            lines.push(format!(
                "Mốc của bạn. Hạn thật: {}",
                real.format("%H:%M %d/%m/%Y")
            ));
        }
        if !i.course.is_empty() {
            lines.push(i.course.clone());
        }
        if i.page.starts_with("https://") {
            lines.push(i.page.clone());
        }
        e.description = lines.join("\n");
        events.push(e);
    }
    events.sort_by(|a, b| a.id.cmp(&b.id));
    events.dedup_by(|a, b| a.id == b.id);
    Ok(events)
}
fn read_courses() -> Result<Vec<Item>> {
    const ERROR: &str = "Không đọc được danh sách bài đã lưu. Lumus tạm dừng đồng bộ lịch.";
    match fs::read(cache_path()) {
        Ok(bytes) => agenda::unpack(&bytes).map(|(_, i)| i).ok_or(ERROR),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(_) => Err(ERROR),
    }
}

fn call(
    http: &crate::Http,
    token: &str,
    method: Method,
    url: &str,
    body: Option<Value>,
) -> Result<(u16, Value)> {
    let mut request = http.request(method, url).bearer_auth(token);
    if let Some(body) = body {
        request = request.json(&body);
    }
    let response = request.send().map_err(|_| OFFLINE)?;
    let status = response.status().as_u16();
    if status == 401 {
        return Err(REVOKED);
    }
    let value = response.json().unwrap_or(Value::Null);
    Ok((status, value))
}
const LIMITED: &str = "Google tạm chặn vì cập nhật quá nhiều lần. Lumus sẽ thử lại sau.";
const REFUSED: &str = "Google không nhận cập nhật lịch lần này. Lumus sẽ thử lại sau.";
fn ok(status: u16) -> Result<()> {
    match status {
        200..=299 => Ok(()),
        403 | 429 => Err(LIMITED),
        _ => Err(REFUSED),
    }
}

#[cfg(not(lumus_mobile))]
fn access_token(http: &crate::Http) -> Result<String> {
    let (id, secret) = credentials().ok_or(NOT_SET)?;
    let refresh = platform::saved(ACCOUNT)?.ok_or(REVOKED)?;
    renew(http, id, secret, &refresh, REVOKED)
}

#[cfg(not(lumus_mobile))]
fn renew(
    http: &crate::Http,
    id: &str,
    secret: &str,
    refresh: &str,
    revoked: &'static str,
) -> Result<String> {
    let response = http
        .post(TOKEN)
        .form(&[
            ("client_id", id),
            ("client_secret", secret),
            ("refresh_token", refresh),
            ("grant_type", "refresh_token"),
        ])
        .send()
        .map_err(|_| OFFLINE)?;
    let value: Value = response.json().map_err(|_| OFFLINE)?;
    if value["error"] == "invalid_grant" {
        return Err(revoked);
    }
    value["access_token"]
        .as_str()
        .map(str::to_owned)
        .ok_or(OFFLINE)
}

#[cfg(all(test, not(lumus_mobile)))]
fn ongoing_exam(item: &Value, now: NaiveDateTime) -> bool {
    item["colorId"] == "11"
        && item["end"]["dateTime"]
            .as_str()
            .and_then(|v| chrono::DateTime::parse_from_rfc3339(v).ok())
            .is_some_and(|end| {
                let end = end.with_timezone(&Local).naive_local();
                end > now && end - Span::minutes(EXAM_MINUTES) <= now
            })
}
pub(crate) fn lock() -> Result<fs::File> {
    let dir = platform::data_dir();
    fs::create_dir_all(&dir).map_err(|_| OFFLINE)?;
    #[cfg(all(target_os = "linux", not(lumus_mobile)))]
    platform::ensure_dir(&dir)?;
    let file = fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("google.lock"))
        .map_err(|_| OFFLINE)?;
    file.try_lock()
        .map_err(|_| "Lumus đang đồng bộ Google Calendar. Chờ một lúc rồi thử lại.")?;
    Ok(file)
}
#[cfg(lumus_mobile)]
fn cache_path() -> PathBuf {
    platform::data_dir().join("agenda.json")
}
#[cfg(lumus_mobile)]
#[path = "../../android/core/src/book/google.rs"]
pub(crate) mod mobile;

#[cfg(not(lumus_mobile))]
#[path = "gcal/classroom.rs"]
pub(crate) mod classroom;
#[cfg(not(lumus_mobile))]
pub(crate) use desktop::{Action, background, forget};
#[cfg(not(lumus_mobile))]
#[path = "gcal/editor.rs"]
mod editor;
#[cfg(not(lumus_mobile))]
pub(crate) use editor::Draft;
#[cfg(not(lumus_mobile))]
mod desktop {
    use super::*;
    use iced::widget::column;
    fn sync(force: bool) -> Result<State> {
        let _guard = lock()?;
        sync_locked(force)
    }
    fn sync_locked(force: bool) -> Result<State> {
        let mut state = load().ok_or(NOT_SET)?;
        let now = Local::now();
        if state.kinds == SyncKinds::default() {
            return Ok(state);
        }
        let events = match wanted(now.naive_local(), &mut state.subject_colors, state.kinds) {
            Ok(events) => events,
            Err(e) => {
                state.error = Some(e.into());
                state.tried = now.timestamp();
                store(&state)?;
                return Err(e);
            }
        };
        let digest = digest(
            &serde_json::to_vec(
                &events
                    .iter()
                    .map(|e| (&e.id, e.hash(), e.done, e.retired))
                    .collect::<Vec<_>>(),
            )
            .unwrap_or_default(),
        );
        if !force && (state.calendar.is_empty() || state.at == 0) {
            return Ok(state);
        }
        let since = |t: i64| now.timestamp() - t;
        if !force
            && ((state.error.is_none()
                && state.pushed == digest
                && (0..RECHECK).contains(&since(state.at)))
                || (state.error.is_some() && (0..BACKOFF).contains(&since(state.tried))))
        {
            return Ok(state);
        }
        state.tried = now.timestamp();
        let result = access_token(&crate::client()?)
            .and_then(|token| bridge::run(&mut state, &token, &events, "sync"));
        match result {
            Ok(()) => {
                state.pushed = digest;
                state.at = now.timestamp();
                state.events = state.book.rows.len()
                    + if state.calendar.is_empty() {
                        0
                    } else {
                        events.iter().filter(|e| !e.retired).count()
                    };
                state.error = None;
            }
            Err(e) => state.error = Some(e.to_owned()),
        }
        store(&state)?;
        result.map(|()| state)
    }

    // The caller holds reminders.lock, like the window's cache writer.
    pub(crate) fn background(fresh: Vec<(Site, agenda::Loaded)>) -> Result<()> {
        refresh_background(fresh)?;
        if available()
            && load().is_some()
            && let Err(e) = sync(false)
        {
            crate::shared::errlog::write(format_args!("Google Calendar: {e}"));
        }
        Ok(())
    }
    fn merge_courses(items: &mut Vec<Item>, site: Site, mut fresh: agenda::Loaded) {
        let statuses: BTreeMap<_, _> = items
            .iter()
            .filter(|o| o.site == site)
            .map(|o| (o.id, o.status))
            .collect();
        for i in &mut fresh.items {
            if matches!(i.status, Status::Pending | Status::Unknown)
                && let Some(old) = statuses.get(&i.id)
            {
                i.status = *old;
            }
        }
        items.retain(|i| i.site != site || (fresh.quiz_missing && i.quiz()));
        items.extend(fresh.items);
    }
    fn refresh_background(fresh: Vec<(Site, agenda::Loaded)>) -> Result<()> {
        if !fresh.is_empty() {
            let mut items = read_courses()?;
            for (site, rows) in fresh {
                merge_courses(&mut items, site, rows);
            }
            let now = Local::now().naive_local();
            items.retain(|i| today::keep(i, now));
            items.sort_by_key(Item::cursor);
            reminders::save(&cache_path(), &agenda::pack(now, &items))?;
        }
        Ok(())
    }

    fn random(bytes: usize) -> Result<String> {
        let mut buf = vec![0; bytes];
        getrandom::fill(&mut buf).map_err(|_| "Không bắt đầu được đăng nhập Google. Thử lại.")?;
        Ok(URL_SAFE_NO_PAD.encode(buf))
    }

    fn reply(mut stream: &TcpStream, title: &str, text: &str) {
        let page = format!(
            "<!doctype html><meta charset=\"utf-8\"><title>Lumus</title><body style=\"font-family:sans-serif;max-width:32rem;margin:4rem auto;padding:0 1rem\"><h2>{title}</h2><p>{text}</p>"
        );
        let _ = write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}",
            page.len()
        );
    }

    // Waits for Google to send the browser back to 127.0.0.1 with the code for this sign-in.
    const CANCELLED: &str = "Đã hủy đăng nhập Google.";
    fn wait_for_code(
        listener: &TcpListener,
        expected: &str,
        waiting: &AtomicBool,
    ) -> Result<String> {
        const LATE: &str = "Chờ quá lâu mà chưa đăng nhập xong Google. Bấm Kết nối để thử lại.";
        listener.set_nonblocking(true).map_err(|_| LATE)?;
        let deadline = Instant::now() + Duration::from_secs(180);
        loop {
            if !waiting.load(Ordering::Relaxed) {
                return Err(CANCELLED);
            }
            if Instant::now() > deadline {
                return Err(LATE);
            }
            let mut stream = match listener.accept() {
                Ok((stream, _)) => stream,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(100));
                    continue;
                }
                Err(_) => return Err(LATE),
            };
            let _ = stream.set_nonblocking(false);
            let read_deadline = Instant::now() + Duration::from_secs(2);
            let mut head = [0u8; 8192];
            let mut n = 0;
            while n < head.len() {
                let Some(left) = read_deadline.checked_duration_since(Instant::now()) else {
                    break;
                };
                let _ = stream.set_read_timeout(Some(left.min(Duration::from_millis(500))));
                match stream.read(&mut head[n..]) {
                    Ok(0) => break,
                    Ok(read) => {
                        n += read;
                        if head[..n].windows(4).any(|w| w == b"\r\n\r\n") {
                            break;
                        }
                    }
                    Err(e)
                        if matches!(
                            e.kind(),
                            std::io::ErrorKind::WouldBlock
                                | std::io::ErrorKind::TimedOut
                                | std::io::ErrorKind::Interrupted
                        ) =>
                    {
                        continue;
                    }
                    Err(_) => break,
                }
            }
            let head = String::from_utf8_lossy(&head[..n]);
            let target = head.split(' ').nth(1).unwrap_or_default();
            let Ok(url) = reqwest::Url::parse(&format!("http://127.0.0.1{target}")) else {
                continue;
            };
            let get = |name: &str| {
                url.query_pairs()
                    .find(|(k, _)| k == name)
                    .map(|(_, v)| v.into_owned())
            };
            // A stray request, such as the browser asking for an icon, or another sign-in.
            if get("state").as_deref() != Some(expected) {
                let _ = stream.write_all(
                    b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                );
                continue;
            }
            // Only one of Cancel and the browser callback can finish this wait.
            if !waiting.swap(false, Ordering::Relaxed) {
                return Err(CANCELLED);
            }
            if let Some(code) = get("code") {
                reply(
                    &stream,
                    "Đã nhận mã từ Google",
                    "Bạn có thể đóng thẻ này và quay lại Lumus.",
                );
                return Ok(code);
            }
            reply(
                &stream,
                "Chưa kết nối",
                "Bạn chưa cho phép Lumus. Đóng thẻ này và thử lại trong Lumus nếu muốn.",
            );
            return Err("Bạn chưa cấp quyền cho Lumus.");
        }
    }

    pub(super) fn authorize(
        waiting: &AtomicBool,
        scopes: &str,
        (id, secret): (&str, &str),
        // The account Google should offer first; empty to let the student choose.
        hint: &str,
    ) -> Result<Value> {
        let listener = TcpListener::bind("127.0.0.1:0")
            .map_err(|_| "Không bắt đầu được đăng nhập Google. Thử lại.")?;
        let port = listener
            .local_addr()
            .map_err(|_| "Không bắt đầu được đăng nhập Google. Thử lại.")?
            .port();
        let redirect = format!("http://127.0.0.1:{port}");
        let verifier = random(32)?;
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        let expected = random(16)?;
        let mut url = reqwest::Url::parse("https://accounts.google.com/o/oauth2/v2/auth")
            .map_err(|_| OFFLINE)?;
        url.query_pairs_mut()
            .append_pair("client_id", id)
            .append_pair("redirect_uri", &redirect)
            .append_pair("response_type", "code")
            .append_pair("scope", scopes)
            .append_pair("code_challenge", &challenge)
            .append_pair("code_challenge_method", "S256")
            .append_pair("state", &expected)
            .append_pair("access_type", "offline")
            .append_pair("prompt", "consent");
        if !hint.is_empty() {
            url.query_pairs_mut().append_pair("login_hint", hint);
        }
        platform::open_url(url.as_str())?;
        let code = wait_for_code(&listener, &expected, waiting)?;
        let value: Value = crate::client()?
            .post(TOKEN)
            .form(&[
                ("code", code.as_str()),
                ("client_id", id),
                ("client_secret", secret),
                ("redirect_uri", redirect.as_str()),
                ("grant_type", "authorization_code"),
                ("code_verifier", verifier.as_str()),
            ])
            .send()
            .and_then(|r| r.json())
            .map_err(|_| OFFLINE)?;
        Ok(value)
    }

    fn connect(waiting: &AtomicBool) -> Result<State> {
        let value = authorize(
            waiting,
            &format!(
                "{SCOPE} openid email https://www.googleapis.com/auth/calendar.calendarlist.readonly"
            ),
            credentials().ok_or(NOT_SET)?,
            "",
        )?;
        // The consent screen lets the student untick the calendar permission.
        if !value["scope"]
            .as_str()
            .is_some_and(|s| s.split(' ').any(|s| s == SCOPE))
        {
            return Err(
                "Lumus cần quyền tạo lịch riêng trong Google Calendar. Kết nối lại và cho phép quyền đó.",
            );
        }
        let refresh = value["refresh_token"].as_str().ok_or(OFFLINE)?;
        let _guard = lock()?;
        let mut state = bridge::read()?;
        bridge::run(
            &mut state,
            value["access_token"].as_str().ok_or(OFFLINE)?,
            &[],
            "connect",
        )?;
        state.error = None;
        platform::save(ACCOUNT, refresh)?;
        store(&state)?;
        Ok(state)
    }

    // Google ends everything an account allowed Lumus when any one token is revoked, so this
    // waits for the last of the two connections. An unreadable keychain counts as connected.
    fn last_connection(email: &str, other: Result<Option<String>>, other_email: &str) -> bool {
        match other {
            Ok(None) => true,
            Ok(Some(_)) => !email.is_empty() && !other_email.is_empty() && email != other_email,
            Err(_) => false,
        }
    }
    fn calendar_email() -> String {
        bridge::read().map(|s| s.book.email).unwrap_or_default()
    }
    fn classroom_email() -> String {
        crate::classroom::data()
            .map(|d| d.email)
            .unwrap_or_default()
    }
    // The token to revoke after the local disconnect, read before it is deleted.
    fn calendar_grant() -> Option<String> {
        let token = platform::saved(ACCOUNT).ok().flatten()?;
        let email = classroom_email();
        // With no keychain at all Classroom cannot be connected, and reading it fails.
        let other = platform::read_web(crate::agenda::CLASSROOM)
            .or_else(|e| if email.is_empty() { Ok(None) } else { Err(e) });
        last_connection(&calendar_email(), other, &email).then_some(token)
    }
    pub(super) fn classroom_grant() -> Option<String> {
        let token = platform::read_web(crate::agenda::CLASSROOM)
            .ok()
            .flatten()?;
        let other = platform::saved(ACCOUNT);
        last_connection(&classroom_email(), other, &calendar_email()).then_some(token)
    }
    // Best effort, on its own thread: the local disconnect never waits for Google or fails with it.
    pub(super) fn revoke(token: Option<String>) {
        let Some(token) = token else { return };
        std::thread::spawn(move || {
            let sent = crate::client_with_timeout(Duration::from_secs(5)).and_then(|http| {
                http.post("https://oauth2.googleapis.com/revoke")
                    .form(&[("token", token)])
                    .send()
                    .map_err(|_| OFFLINE)
            });
            if !sent.is_ok_and(|r| r.status().is_success()) {
                crate::shared::errlog::write("Không thu hồi được quyền Google.");
            }
        });
    }

    fn disconnect() -> Result<()> {
        let _guard = lock()?;
        let grant = calendar_grant();
        platform::logout(ACCOUNT)?;
        revoke(grant);
        bridge::detach()
    }
    // Local part only, also used when Lumus data is cleared or the app is removed.
    pub(crate) fn forget() -> Result<()> {
        let mut attempt = 0;
        let _guard = loop {
            match lock() {
                Ok(guard) => break guard,
                Err(_) if attempt < 20 => {
                    attempt += 1;
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
                Err(error) => return Err(error),
            }
        };
        forget_locked()
    }
    fn forget_locked() -> Result<()> {
        let grant = calendar_grant();
        platform::logout(ACCOUNT)?;
        revoke(grant);
        match fs::remove_file(path()) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                Err("Không xoá được thông tin kết nối Google trên máy.")
            }
            _ => Ok(()),
        }
    }

    #[derive(Clone, Debug)]
    pub(crate) enum Action {
        Connect,
        Command(String),
        Edit(String),
        Field(usize, String),
        Save,
        Delete,
        Close,
        Cancel,
        Disconnect,
        Confirm(bool),
        Back,
        Done(Result<()>),
    }

    impl App {
        pub(crate) fn google_action(&mut self, action: Action) -> Task<Msg> {
            match action {
                Action::Command(cmd) if self.preview && cmd.starts_with("kind:") => {
                    match cmd.as_str() {
                        "kind:lessons" => self.google_kinds.lessons = !self.google_kinds.lessons,
                        "kind:exams" => self.google_kinds.exams = !self.google_kinds.exams,
                        "kind:deadlines" => {
                            self.google_kinds.deadlines = !self.google_kinds.deadlines
                        }
                        "kind:personal" => self.google_kinds.personal = !self.google_kinds.personal,
                        _ => {}
                    }
                    Task::none()
                }
                _ if self.preview => Task::none(),
                Action::Connect | Action::Disconnect | Action::Confirm(_) if self.google_busy => {
                    Task::none()
                }
                Action::Edit(id) => {
                    let Some(state) = &self.google else {
                        return Task::none();
                    };
                    let e = if id.is_empty() {
                        let day = self.calendar_date;
                        bridge::RowData {
                            start: format!("{day}T09:00:00"),
                            end: format!("{day}T10:00:00"),
                            ..Default::default()
                        }
                    } else if let Some(e) = state
                        .book
                        .rows
                        .iter()
                        .find(|e| e.calendar == state.calendar && e.id == id)
                    {
                        e.clone()
                    } else {
                        return Task::none();
                    };
                    self.google_draft = Some(Draft::new(e));
                    Task::none()
                }
                Action::Field(n, v) => {
                    if let Some(d) = &mut self.google_draft {
                        d.fields[n] = v;
                        d.error = None;
                    }
                    Task::none()
                }
                Action::Close => {
                    self.google_draft = None;
                    Task::none()
                }
                Action::Delete => {
                    if let Some(d) = &mut self.google_draft {
                        d.deleting = true;
                        d.error = None;
                    }
                    Task::none()
                }
                Action::Save => {
                    if self.google_busy {
                        return Task::none();
                    }
                    if let Some(d) = &mut self.google_draft {
                        match d.command() {
                            Ok(cmd) => {
                                // Keep the draft until the save succeeds so typed text survives an error.
                                d.saving = true;
                                return self.google_action(Action::Command(cmd));
                            }
                            Err(err) => d.error = Some(err),
                        }
                    }
                    Task::none()
                }
                Action::Command(cmd) => {
                    if self.google_busy {
                        return Task::none();
                    }
                    self.google_busy = true;
                    worker(
                        move || {
                            if cmd == "sync" {
                                return sync(true).map(|_| ());
                            }
                            let _guard = lock()?;
                            let mut state = bridge::read()?;
                            if cmd.starts_with("kind:") {
                                bridge::edit(&mut state, &cmd)?;
                                store(&state)?;
                                if state.book.detached
                                    || state.book.account.is_empty()
                                    || state.calendar.is_empty()
                                    || state.at == 0
                                {
                                    return Ok(());
                                }
                                return sync_locked(true).map(|_| ());
                            }
                            if !bridge::edit(&mut state, &cmd)? {
                                bridge::run(
                                    &mut state,
                                    &access_token(&crate::client()?)?,
                                    &[],
                                    &cmd,
                                )?;
                            }
                            store(&state)?;
                            if cmd == "dedup" {
                                return Ok(());
                            }
                            sync_locked(true).map(|_| ())
                        },
                        |r| Msg::Google(Action::Done(r)),
                    )
                }
                Action::Connect => {
                    self.google_busy = true;
                    self.google_error = None;
                    let waiting = Arc::new(AtomicBool::new(true));
                    self.google_waiting = Some(waiting.clone());
                    worker(
                        move || connect(&waiting).map(|_| ()),
                        |r| Msg::Google(Action::Done(r)),
                    )
                }
                Action::Cancel => {
                    if let Some(waiting) = &self.google_waiting {
                        waiting.store(false, Ordering::Relaxed);
                    }
                    Task::none()
                }
                Action::Disconnect => {
                    self.google_confirm = true;
                    Task::none()
                }
                Action::Back => {
                    self.google_confirm = false;
                    Task::none()
                }
                Action::Confirm(_delete) if self.google_confirm => {
                    self.google_confirm = false;
                    self.google_busy = true;
                    self.google_error = None;
                    worker(disconnect, |r| Msg::Google(Action::Done(r)))
                }
                Action::Confirm(_) => Task::none(),
                Action::Done(result) => {
                    self.google_waiting = None;
                    self.google_busy = false;
                    self.google = load();
                    self.google_kinds = load_kinds();
                    if let Ok(entries) = personal::load() {
                        self.personal = entries;
                        self.personal_mtime = personal::modified();
                        self.personal_items();
                    }
                    if let Some(d) = self.google_draft.as_mut().filter(|d| d.saving) {
                        d.saving = false;
                        match &result {
                            Ok(()) => self.google_draft = None,
                            Err(e) => d.error = Some(e),
                        }
                    }
                    self.google_error = result.err().filter(|e| *e != CANCELLED);
                    Task::none()
                }
            }
        }
        // Runs on the clock tick; `sync` itself skips when nothing changed.
        pub(crate) fn google_tick(&mut self) -> Task<Msg> {
            if !available()
                || self.preview
                || self.google_busy
                || self.google_confirm
                || self
                    .google
                    .as_ref()
                    .is_none_or(|s| s.calendar.is_empty() || s.at == 0)
            {
                return Task::none();
            }
            let now = Instant::now();
            if self
                .google_checked
                .is_some_and(|t| now.duration_since(t) < Duration::from_secs(60))
            {
                return Task::none();
            }
            self.google_checked = Some(now);
            self.google_busy = true;
            worker(|| sync(false).map(|_| ()), |r| Msg::Google(Action::Done(r)))
        }
        pub(crate) fn google_on(&self, day: NaiveDate) -> Vec<&bridge::RowData> {
            self.google
                .iter()
                .flat_map(|s| s.book.rows.iter())
                .filter(|e| e.days().contains(&day))
                .collect()
        }
        pub(crate) fn google_chip(&self, p: Colors, e: &bridge::RowData) -> El<'static> {
            let name = self
                .google
                .as_ref()
                .map(|s| s.book.name(&e.calendar))
                .unwrap_or_default();
            let words = format!("{} {}\n{} {}", e.when(), e.title, name, e.location);
            if self
                .google
                .as_ref()
                .is_some_and(|s| s.calendar == e.calendar)
                && e.mark.is_empty()
            {
                p.text_action(
                    label(words, 12, p.blue),
                    Msg::Google(Action::Edit(e.id.clone())),
                )
                .into()
            } else if e.link.is_empty() {
                label(words, 12, p.ink).into()
            } else {
                p.text_action(label(words, 12, p.blue), Msg::Open(e.link.clone()))
                    .into()
            }
        }
        pub(crate) fn google_chip_compact(&self, p: Colors, e: &bridge::RowData) -> El<'static> {
            let name = self
                .google
                .as_ref()
                .map(|s| s.book.name(&e.calendar))
                .unwrap_or_default();
            let full = [
                format!("{} {}", e.when(), e.title),
                format!("{name} {}", e.location).trim().to_owned(),
            ]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
            let one = format!("{} {}", e.when(), e.title);
            let editable = self
                .google
                .as_ref()
                .is_some_and(|s| s.calendar == e.calendar)
                && e.mark.is_empty();
            let color = if editable || !e.link.is_empty() {
                p.blue
            } else {
                p.ink
            };
            let content = fitted(one, 12., 1.3, FONT, color).height(16);
            let msg = if editable {
                Some(Msg::Google(Action::Edit(e.id.clone())))
            } else if !e.link.is_empty() {
                Some(Msg::Open(e.link.clone()))
            } else {
                None
            };
            let body: El<'static> = if let Some(msg) = msg {
                p.btn(content, msg, CLEAR)
                    .padding([3, 8])
                    .width(Fill)
                    .into()
            } else {
                container(content).padding([3, 8]).width(Fill).into()
            };
            #[cfg(debug_assertions)]
            if self.shots.is_some() {
                return body;
            }
            p.tip(body, full)
        }
        pub(crate) fn google_section(&self, p: Colors, pad: u16) -> El<'static> {
            let sample = self.preview.then(|| State {
                events: 42,
                kinds: self.google_kinds,
                at: Local
                    .from_local_datetime(&self.now)
                    .earliest()
                    .map_or(0, |t| t.timestamp()),
                ..State::default()
            });
            let state = sample.as_ref().or(self.google.as_ref());
            if self.google_confirm {
                return column![
                    label("Google Calendar", 16, p.ink).font(BOLD),
                    container(
                        column![
                            label("Ngắt kết nối Google Calendar?", 16, p.ink).font(BOLD),
                            label(
                                "Lịch trên Google và việc riêng trên máy vẫn được giữ.",
                                14,
                                p.muted
                            ),
                            row![
                                p.text_action(
                                    label("Quay lại", 14, p.ink),
                                    Msg::Google(Action::Back)
                                ),
                                gap(),
                                p.danger_btn(
                                    label("Ngắt và giữ lịch", 14, p.danger),
                                    Msg::Google(Action::Confirm(false)),
                                )
                            ]
                            .spacing(10)
                            .align_y(Center)
                        ]
                        .spacing(10)
                    )
                    .padding([pad.max(12), 14])
                    .width(Fill)
                    .style(move |_| p.surface(12))
                ]
                .spacing(if pad < 12 { 6 } else { 10 })
                .into();
            }
            let waiting = self
                .google_waiting
                .as_ref()
                .is_some_and(|w| w.load(Ordering::Relaxed));
            let kinds = state.map(|s| s.kinds).unwrap_or(self.google_kinds);
            let selected = kinds != SyncKinds::default();
            let (first, second, bad) = if !selected {
                (bridge::NO_SELECTION.to_owned(), None, false)
            } else if let Some(e) = self.google_error {
                (e.to_owned(), None, true)
            } else if self.google_waiting.is_some() {
                (
                    if waiting {
                        "Đăng nhập Google trong trình duyệt vừa mở."
                    } else {
                        "Đang xử lý…"
                    }
                    .to_owned(),
                    None,
                    false,
                )
            } else if let Some(s) = state {
                match &s.error {
                    Some(e) => (e.clone(), None, true),
                    None if s.at == 0 => (
                        if !s.calendar.is_empty() {
                            "Đã chọn lịch hiện có để ghi đè. Kiểm tra các mục bên dưới rồi bấm Đồng bộ ngay."
                        } else if !s.book.targets.is_empty() {
                            "Tìm thấy lịch cũ trên Google. Chọn các mục bên dưới rồi chọn lịch để ghi đè."
                        } else {
                            "Chọn các mục cần đồng bộ bên dưới rồi tạo lịch Lumus."
                        }
                        .to_owned(),
                        None,
                        false,
                    ),
                    None => {
                        let at = chrono::DateTime::from_timestamp(s.at, 0)
                            .map(|t| {
                                t.with_timezone(&Local)
                                    .format("%H:%M ngày %d/%m")
                                    .to_string()
                            })
                            .unwrap_or_default();
                        (
                            format!("Đã đồng bộ {} sự kiện", s.events),
                            Some(format!("Cập nhật lúc {at}.")),
                            false,
                        )
                    }
                }
            } else {
                (
                    "Chọn các mục cần đồng bộ bên dưới rồi bấm Kết nối với Google Calendar."
                        .to_owned(),
                    None,
                    false,
                )
            };
            let action: Option<El<'static>> = if self.google_busy {
                if waiting {
                    Some(
                        p.btn(
                            label("Huỷ", 14, p.blue),
                            Msg::Google(Action::Cancel),
                            p.next,
                        )
                        .into(),
                    )
                } else {
                    Some(
                        p.btn(
                            label("Đang đồng bộ…", 14, p.muted),
                            Msg::Google(Action::Cancel),
                            p.sky,
                        )
                        .on_press_maybe(None)
                        .into(),
                    )
                }
            } else if state.is_some() && self.guide.step == 4 {
                None
            } else if state.is_some() {
                Some(
                    p.btn(
                        label("Ngắt kết nối", 14, p.danger),
                        Msg::Google(Action::Disconnect),
                        p.next,
                    )
                    .into(),
                )
            } else {
                Some(
                    p.btn(
                        label("Kết nối", 14, if selected { p.blue } else { p.muted }).font(BOLD),
                        Msg::Google(Action::Connect),
                        p.next,
                    )
                    .on_press_maybe(selected.then_some(Msg::Google(Action::Connect)))
                    .into(),
                )
            };
            let reconnect =
                state.is_some_and(|s| s.error.as_deref() == Some(REVOKED)) && !self.google_busy;
            let mut words =
                column![label(first, 14, if bad { p.danger } else { p.ink })].spacing(3);
            if selected && reconnect {
                words = words.push(p.text_action(
                    label("Kết nối lại", 14, p.blue),
                    Msg::Google(Action::Connect),
                ));
            }
            if let Some(detail) = second {
                words = words.push(label(detail, 12, p.muted));
            }
            if let Some(s) = state.filter(|_| selected && !self.preview) {
                let busy = self.google_busy;
                let link_color = if busy { p.muted } else { p.blue };
                let command = |title: String, cmd: String| {
                    p.text_action(
                        label(title, 14, link_color),
                        Msg::Google(Action::Command(cmd.clone())),
                    )
                    .on_press_maybe((!busy).then_some(Msg::Google(Action::Command(cmd))))
                };
                words = words
                    .push(label(s.book.email.clone(), 14, p.ink))
                    .push(label("Từ hôm qua đến hết 35 ngày tới", 12, p.muted));
                if s.book.account.is_empty() {
                    words = words.push(
                        p.text_action(
                            label("Xác minh tài khoản", 14, link_color),
                            Msg::Google(Action::Connect),
                        )
                        .on_press_maybe((!busy).then_some(Msg::Google(Action::Connect))),
                    );
                } else {
                    for (title, cmd) in bridge::options(s) {
                        if cmd.starts_with("local:") || cmd.starts_with("remote:") {
                            continue;
                        }
                        words = words.push(command(title, cmd));
                    }
                    let conflicts = bridge::conflicts(s);
                    if !conflicts.is_empty() {
                        let mut box_col = column![
                            label(
                                format!(
                                    "{} sự kiện khác nhau giữa máy và Google, chọn bản cần giữ",
                                    conflicts.len()
                                ),
                                13,
                                p.ink
                            )
                            .font(BOLD)
                        ]
                        .spacing(6);
                        for (id, local_desc, remote_desc) in conflicts {
                            box_col = box_col.push(
                                column![
                                    label(format!("Máy: {local_desc}"), 12, p.muted),
                                    label(format!("Google: {remote_desc}"), 12, p.muted),
                                    row![
                                        command("Giữ trên máy".into(), format!("local:{id}")),
                                        command("Giữ Google".into(), format!("remote:{id}"))
                                    ]
                                    .spacing(12)
                                    .align_y(Center)
                                ]
                                .spacing(2),
                            );
                        }
                        words = words.push(
                            container(box_col)
                                .padding(10)
                                .width(Fill)
                                .style(move |_| p.surface(10)),
                        );
                    }
                    if s.calendar.is_empty() && !reconnect {
                        words = words.push(
                            p.text_action(
                                label("Làm mới danh sách lịch", 14, link_color),
                                Msg::Google(Action::Connect),
                            )
                            .on_press_maybe((!busy).then_some(Msg::Google(Action::Connect))),
                        );
                    }
                }
            }
            let mut group_rows: Vec<El<'static>> = vec![
                container(row![words.width(Fill), action].spacing(12).align_y(Center))
                    .padding([pad, 14])
                    .width(Fill)
                    .into(),
            ];
            let choice = |title: &'static str, on: bool, key: &str| {
                let msg = || Msg::Google(Action::Command(format!("kind:{key}")));
                let content = if on {
                    row![
                        icon("tick", 14, p.paper),
                        label(title, 13, p.paper).font(BOLD)
                    ]
                    .spacing(3)
                    .align_y(Center)
                } else {
                    row![label(title, 13, p.ink)]
                };
                control(container(content).center_x(Fill))
                    .on_press_maybe((!self.google_busy).then(msg))
                    .padding([6, 2])
                    .width(Fill)
                    .style(move |_, status| {
                        let bg = if on { p.blue } else { p.paper };
                        let fg = if on { p.ink } else { p.blue };
                        let fill = match status {
                            button::Status::Hovered => mix(bg, fg, 0.08),
                            button::Status::Pressed => mix(bg, fg, 0.16),
                            button::Status::Disabled => mix(bg, p.paper, 0.25),
                            _ => bg,
                        };
                        button::Style {
                            background: Some(fill.into()),
                            border: border::rounded(8).width(1).color(if on {
                                fill
                            } else {
                                p.muted
                            }),
                            ..Default::default()
                        }
                    })
            };
            group_rows.push(
                container(
                    row![
                        choice("Lịch học", kinds.lessons, "lessons"),
                        choice("Lịch thi", kinds.exams, "exams"),
                        choice("Hạn nộp", kinds.deadlines, "deadlines"),
                        choice("Việc riêng", kinds.personal, "personal")
                    ]
                    .spacing(4),
                )
                .padding([6, 8])
                .width(Fill)
                .into(),
            );
            column![
                label("Google Calendar", 16, p.ink).font(BOLD),
                p.settings_group(group_rows)
            ]
            .spacing(if pad < 12 { 6 } else { 10 })
            .into()
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn running_exam_survives_local_pruning() {
            let end = Local::now();
            let event = json!({"colorId":"11","end":{"dateTime":end.to_rfc3339()}});
            assert!(ongoing_exam(&event, end.naive_local() - Span::minutes(30)));
            assert!(!ongoing_exam(&event, end.naive_local()));
            assert!(!ongoing_exam(&event, end.naive_local() - Span::minutes(91)));
        }
        #[test]
        fn only_the_last_connection_revokes() {
            let token = || Ok(Some("t".to_owned()));
            assert!(last_connection("a@x", Ok(None), ""));
            assert!(!last_connection("a@x", token(), "a@x"));
            assert!(!last_connection("a@x", token(), ""));
            assert!(last_connection("a@x", token(), "b@x"));
            assert!(!last_connection("a@x", Err("khoá"), "b@x"));
        }
        #[test]
        fn disconnect_needs_explicit_confirmation() {
            let mut app = App::new(true).0;
            app.preview = false;
            let _ = app.google_action(Action::Disconnect);
            assert!(app.google_confirm && !app.google_busy);
            let _ = app.google_action(Action::Back);
            let _ = app.google_action(Action::Confirm(true));
            assert!(!app.google_confirm && !app.google_busy);
        }
        #[test]
        fn preview_kind_toggle_updates_local_kinds_without_connecting() {
            let mut app = App::new(true).0;
            assert!(app.google.is_none());
            assert_eq!(app.google_kinds, SyncKinds::default());
            let _ = app.google_action(Action::Command("kind:lessons".into()));
            assert!(app.google_kinds.lessons);
            assert!(app.google.is_none());
            assert!(!app.google_busy);
        }
        #[test]
        fn background_merges_due_changes_without_losing_status() {
            let mut old = preview::items()[0].clone();
            old.status = Status::Submitted;
            let mut fresh = old.clone();
            fresh.due += Span::days(1);
            fresh.status = Status::Pending;
            let mut other = old.clone();
            other.site = SITES[1];
            let mut items = vec![old, other];
            merge_courses(
                &mut items,
                fresh.site,
                agenda::Loaded {
                    items: vec![fresh.clone()],
                    quiz_missing: false,
                },
            );
            assert_eq!(items.len(), 2);
            assert_eq!(items[1].due, fresh.due);
            assert_eq!(items[1].status, Status::Submitted);
        }
        #[test]
        fn invalid_source_is_not_an_empty_calendar() {
            assert!(
                read_optional::<Vec<String>>(
                    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml")
                )
                .is_err()
            );
            assert!(agenda::unpack(b"broken").is_none());
        }
        #[test]
        fn ids_are_stable_and_in_googles_alphabet() {
            let id = event_id("due|fit|42");
            assert_eq!(id, event_id("due|fit|42"));
            assert_ne!(id, event_id("due|fit|43"));
            assert!((5..=1024).contains(&id.len()));
            assert!(
                id.bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'v').contains(&b))
            );
        }

        #[test]
        fn subjects_keep_their_color_and_only_share_after_the_palette_is_full() {
            let mut colors = BTreeMap::new();
            for (i, color) in SUBJECT_COLORS.into_iter().enumerate() {
                assert_eq!(subject_color(&mut colors, &i.to_string()), color);
            }
            assert_eq!(subject_color(&mut colors, "1"), SUBJECT_COLORS[1]);
            assert_eq!(subject_color(&mut colors, "extra"), SUBJECT_COLORS[0]);
        }

        #[test]
        fn a_change_shows_in_the_hash_and_the_body_marks_the_event() {
            let at = NaiveDateTime::parse_from_str("2026-12-20 07:30", "%Y-%m-%d %H:%M").unwrap();
            let mut e = Event::new(
                "lesson|A",
                "Cấu trúc dữ liệu".into(),
                9,
                at,
                at + Span::minutes(90),
            );
            let before = e.hash();
            e.location = "I92 (NVC)".into();
            assert_ne!(before, e.hash());
            let previous = e.hash();
            e.color = 3;
            assert_ne!(previous, e.hash());
            let body = e.body();
            assert_eq!(body["colorId"], "3");
            assert_eq!(body["id"], e.id);
            assert_eq!(body["extendedProperties"]["private"]["lumus"], e.hash());
            assert!(
                body["start"]["dateTime"]
                    .as_str()
                    .unwrap()
                    .starts_with("2026-12-20T07:30:00")
            );
        }

        #[test]
        fn cancelled_sign_in_stops_without_a_browser_callback() {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            assert_eq!(
                wait_for_code(&listener, "right", &AtomicBool::new(false)),
                Err(CANCELLED)
            );
        }

        #[test]
        fn the_sign_in_answer_needs_this_sessions_state() {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let port = listener.local_addr().unwrap().port();
            let browser = std::thread::spawn(move || {
                let mut pages = vec![];
                for target in [
                    "/favicon.ico",
                    "/?state=other&code=bad",
                    "/?state=right&code=good",
                ] {
                    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
                    write!(s, "GET {target} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n").unwrap();
                    let mut page = String::new();
                    let _ = s.read_to_string(&mut page);
                    pages.push(page);
                }
                pages
            });
            assert_eq!(
                wait_for_code(&listener, "right", &AtomicBool::new(true)).as_deref(),
                Ok("good")
            );
            let pages = browser.join().unwrap();
            assert!(pages[0].starts_with("HTTP/1.1 404") && pages[1].starts_with("HTTP/1.1 404"));
            assert!(pages[2].contains("Đã nhận mã từ Google"));
        }

        #[test]
        fn wait_for_code_handles_split_request_packets() {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let port = listener.local_addr().unwrap().port();
            let browser = std::thread::spawn(move || {
                let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
                s.write_all(b"GET /?state=right&").unwrap();
                s.flush().unwrap();
                std::thread::sleep(Duration::from_millis(20));
                s.write_all(b"code=chunked HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n")
                    .unwrap();
                s.flush().unwrap();
                let mut page = String::new();
                let _ = s.read_to_string(&mut page);
                page
            });
            assert_eq!(
                wait_for_code(&listener, "right", &AtomicBool::new(true)).as_deref(),
                Ok("chunked")
            );
            assert!(browser.join().unwrap().contains("Đã nhận mã từ Google"));
        }
    }
}
