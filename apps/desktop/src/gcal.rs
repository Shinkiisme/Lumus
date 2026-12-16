// Copies lessons, exams and deadlines into a "CourseFlow" calendar in the student's Google account.
// One way only: that calendar is a mirror, so each run makes it match what CourseFlow shows.
use super::*;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{Duration as Span, Local, NaiveDateTime, TimeZone};
use iced::widget::column;
use reqwest::{Method, blocking::Client};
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

// Set when CourseFlow is built: `COURSEFLOW_GOOGLE_CLIENT_ID=… COURSEFLOW_GOOGLE_CLIENT_SECRET=… cargo build`.
// Google treats the secret of a desktop app as public; it only names the app.
const CLIENT_ID: Option<&str> = option_env!("COURSEFLOW_GOOGLE_CLIENT_ID");
const CLIENT_SECRET: Option<&str> = option_env!("COURSEFLOW_GOOGLE_CLIENT_SECRET");
// Only calendars this app made, never the student's other calendars.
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
// Looked at again now and then even when nothing changed, to put back events deleted by hand.
const RECHECK: i64 = 6 * 3600;
// After a failed run, wait this long before the next automatic try.
const BACKOFF: i64 = 300;
const EXAM_MINUTES: i64 = 90;
const DEADLINE_MINUTES: i64 = 30;

const OFFLINE: &str = "Không kết nối được Google. Thử lại sau.";
const REVOKED: &str = "Google đã thu hồi quyền. Kết nối lại Google Calendar.";
const NOT_SET: &str = "Bản CourseFlow này chưa có mã ứng dụng Google.";

fn credentials() -> Option<(&'static str, &'static str)> {
    Some((CLIENT_ID?, CLIENT_SECRET?)).filter(|(id, secret)| !id.is_empty() && !secret.is_empty())
}
pub(crate) fn available() -> bool {
    credentials().is_some()
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) struct State {
    calendar: String,
    #[serde(default)]
    subject_colors: BTreeMap<String, u8>,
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
// Some while connected: the file is written on connect and removed on disconnect.
pub(super) fn load() -> Option<State> {
    let state = serde_json::from_slice(&fs::read(path()).ok()?).ok()?;
    available().then_some(state)
}
fn store(state: &State) -> Result<()> {
    fs::create_dir_all(platform::data_dir()).map_err(|_| "Không lưu được trạng thái Google.")?;
    reminders::save(
        &path(),
        &serde_json::to_vec(state).map_err(|_| "Không lưu được trạng thái Google.")?,
    )
}

#[derive(Debug, PartialEq, Serialize)]
struct Event {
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
        let time = |t: &NaiveDateTime| json!({"dateTime": Local.from_local_datetime(t).earliest().map(|t| t.to_rfc3339())});
        json!({
            "id": self.id,
            "status": "confirmed",
            "summary": self.summary,
            "colorId": self.color.to_string(),
            "location": self.location,
            "description": self.description,
            "start": time(&self.start),
            "end": time(&self.end),
            "extendedProperties": {"private": {"courseflow": self.hash()}},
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
fn wanted(now: NaiveDateTime, colors: &mut BTreeMap<String, u8>) -> Result<Vec<Event>> {
    let from = now.date() - chrono::Days::new(DAYS_BACK);
    let to = now.date() + chrono::Days::new(DAYS_AHEAD);
    let mut events = vec![];
    let portal = portal::strict_load()?;
    let classes = &portal.classes;
    let changes = adjust::strict_load()?;
    let mut lessons = Vec::new();
    for day in from.iter_days().take_while(|d| *d <= to) {
        for lesson in adjust::lessons(classes, &changes, day) {
            if !lesson.off {
                lessons.push((day, lesson));
            }
        }
    }
    colors.retain(|name, id| {
        SUBJECT_COLORS.contains(id) && lessons.iter().any(|(_, l)| l.name == name)
    });
    for (day, l) in lessons {
        let key = format!("lesson|{}|{day}|{}", l.name, l.start);
        let mut e = Event::new(
            &key,
            l.name.to_owned(),
            subject_color(colors, l.name),
            day.and_time(l.start),
            day.and_time(l.end),
        );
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
            e.location = place;
            e.description = format!("{detail}\nGiờ kết thúc chỉ là ước tính.");
            events.push(e);
        }
    }
    let courses = read_courses()?;
    for (i, mine) in courses
        .into_iter()
        .filter(|i| sites.contains(&i.site))
        .map(|i| (i, false))
        .chain(personal::items()?.into_iter().map(|i| (i, true)))
    {
        // Done work leaves the calendar; what is left is what still has to be handed in.
        if i.status == Status::Submitted || i.due.date() < from || i.due.date() > to {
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
        let mut lines = vec![];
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
    const ERROR: &str = "Không đọc được danh sách bài. Tạm dừng đồng bộ lịch.";
    match fs::read(cache_path()) {
        Ok(bytes) => agenda::unpack(&bytes).map(|(_, i)| i).ok_or(ERROR),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(_) => Err(ERROR),
    }
}

fn call(
    http: &Client,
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
fn ok(status: u16) -> Result<()> {
    match status {
        200..=299 => Ok(()),
        403 | 429 => Err("Google đang giới hạn số lần gọi. CourseFlow sẽ thử lại sau."),
        _ => Err("Google từ chối cập nhật lịch. CourseFlow sẽ thử lại sau."),
    }
}

fn access_token(http: &Client) -> Result<String> {
    let (id, secret) = credentials().ok_or(NOT_SET)?;
    let refresh = platform::saved(ACCOUNT)?.ok_or(REVOKED)?;
    let response = http
        .post(TOKEN)
        .form(&[
            ("client_id", id),
            ("client_secret", secret),
            ("refresh_token", refresh.as_str()),
            ("grant_type", "refresh_token"),
        ])
        .send()
        .map_err(|_| OFFLINE)?;
    let value: Value = response.json().map_err(|_| OFFLINE)?;
    if value["error"] == "invalid_grant" {
        return Err(REVOKED);
    }
    value["access_token"]
        .as_str()
        .map(str::to_owned)
        .ok_or(OFFLINE)
}

// The CourseFlow calendar, made again when the student deleted it.
fn calendar(http: &Client, token: &str, state: &mut State) -> Result<String> {
    if !state.calendar.is_empty() {
        let url = format!("{API}/calendars/{}", state.calendar);
        let (status, _) = call(http, token, Method::GET, &url, None)?;
        if status != 404 && status != 410 {
            ok(status)?;
            return Ok(state.calendar.clone());
        }
    }
    let body = json!({
        "summary": "CourseFlow",
        "description": "Lịch học, lịch thi và hạn nộp do CourseFlow tự cập nhật. Sửa ở đây sẽ bị ghi đè.",
        "timeZone": "Asia/Ho_Chi_Minh",
    });
    let (status, value) = call(
        http,
        token,
        Method::POST,
        &format!("{API}/calendars"),
        Some(body),
    )?;
    ok(status)?;
    state.calendar = value["id"].as_str().ok_or(OFFLINE)?.to_owned();
    // Saved at once, so a run that fails later does not make a second calendar.
    store(state)?;
    Ok(state.calendar.clone())
}

// Events CourseFlow wrote in the window, by id, with the hash they were written with.
fn existing(
    http: &Client,
    token: &str,
    base: &str,
    now: NaiveDateTime,
) -> Result<BTreeMap<String, (String, bool)>> {
    let edge = |t: NaiveDateTime| {
        Local
            .from_local_datetime(&t)
            .earliest()
            .map(|t| t.to_rfc3339())
    };
    let from = (now.date() - chrono::Days::new(DAYS_BACK)).and_time(Default::default());
    let to = (now.date() + chrono::Days::new(DAYS_AHEAD + 1)).and_time(Default::default());
    let mut found = BTreeMap::new();
    let mut page = String::new();
    loop {
        let mut url = reqwest::Url::parse(&format!("{base}/events")).map_err(|_| OFFLINE)?;
        url.query_pairs_mut()
            .append_pair("timeMin", &edge(from).unwrap_or_default())
            .append_pair("timeMax", &edge(to).unwrap_or_default())
            .append_pair("singleEvents", "true")
            .append_pair("maxResults", "2500")
            .append_pair(
                "fields",
                "items(id,colorId,end,extendedProperties),nextPageToken",
            );
        if !page.is_empty() {
            url.query_pairs_mut().append_pair("pageToken", &page);
        }
        let (status, value) = call(http, token, Method::GET, url.as_str(), None)?;
        ok(status)?;
        for item in value["items"].as_array().into_iter().flatten() {
            // Events the student added by hand carry no mark and are left alone.
            if let (Some(id), Some(hash)) = (
                item["id"].as_str(),
                item["extendedProperties"]["private"]["courseflow"].as_str(),
            ) {
                found.insert(id.to_owned(), (hash.to_owned(), ongoing_exam(item, now)));
            }
        }
        match value["nextPageToken"].as_str() {
            Some(next) => page = next.to_owned(),
            None => return Ok(found),
        }
    }
}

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
fn push(state: &mut State, events: &[Event], now: NaiveDateTime) -> Result<()> {
    let http = crate::client()?;
    let token = access_token(&http)?;
    let id = calendar(&http, &token, state)?;
    let encoded = percent_encoding::utf8_percent_encode(&id, percent_encoding::NON_ALPHANUMERIC);
    let base = format!("{API}/calendars/{encoded}");
    let mut old = existing(&http, &token, &base, now)?;
    for e in events {
        let hash = e.hash();
        let put = format!("{base}/events/{}", e.id);
        match old.remove(&e.id) {
            Some((h, _)) if h == hash => {}
            Some(_) => ok(call(&http, &token, Method::PUT, &put, Some(e.body()))?.0)?,
            None => {
                let (status, _) = call(
                    &http,
                    &token,
                    Method::POST,
                    &format!("{base}/events"),
                    Some(e.body()),
                )?;
                // 409: the id exists, deleted by hand or outside the window, so bring it back.
                if status == 409 {
                    ok(call(&http, &token, Method::PUT, &put, Some(e.body()))?.0)?;
                } else {
                    ok(status)?;
                }
            }
        }
    }
    for (id, (_, ongoing)) in old {
        // The local exam list prunes started exams before their scheduled end.
        if ongoing {
            continue;
        }
        let (status, _) = call(
            &http,
            &token,
            Method::DELETE,
            &format!("{base}/events/{id}"),
            None,
        )?;
        if status != 404 && status != 410 {
            ok(status)?;
        }
    }
    Ok(())
}

// Brings the Google calendar in line with CourseFlow. Without `force` it does nothing when the
// events did not change, and waits a while after a failure.
fn lock() -> Result<fs::File> {
    let dir = platform::data_dir();
    fs::create_dir_all(&dir).map_err(|_| OFFLINE)?;
    let file = fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("google.lock"))
        .map_err(|_| OFFLINE)?;
    file.try_lock()
        .map_err(|_| "Google Calendar đang đồng bộ. Hãy thử lại sau.")?;
    Ok(file)
}
fn sync(force: bool) -> Result<State> {
    let _guard = lock()?;
    sync_locked(force)
}
fn sync_locked(force: bool) -> Result<State> {
    let mut state = load().ok_or(NOT_SET)?;
    let now = Local::now();
    let events = match wanted(now.naive_local(), &mut state.subject_colors) {
        Ok(events) => events,
        Err(e) => {
            state.error = Some(e.into());
            state.tried = now.timestamp();
            store(&state)?;
            return Err(e);
        }
    };
    let digest = digest(
        &serde_json::to_vec(&events.iter().map(|e| (&e.id, e.hash())).collect::<Vec<_>>())
            .unwrap_or_default(),
    );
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
    let result = push(&mut state, &events, now.naive_local());
    match result {
        Ok(()) => {
            state.pushed = digest;
            state.at = now.timestamp();
            state.events = events.len();
            state.error = None;
        }
        Err(e) => state.error = Some(e.to_owned()),
    }
    store(&state)?;
    result.map(|()| state)
}

// The background task's turn: quiet when Google is not connected.
pub(crate) fn background(fresh: Vec<(Site, agenda::Loaded)>) {
    if load().is_some()
        && let Err(e) = refresh_background(fresh)
    {
        eprintln!("Google Calendar: {e}");
    }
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
    let _guard = lock()?;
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
    sync_locked(false).map(|_| ())
}

fn random(bytes: usize) -> Result<String> {
    let mut buf = vec![0; bytes];
    getrandom::fill(&mut buf).map_err(|_| "Không tạo được mã phiên.")?;
    Ok(URL_SAFE_NO_PAD.encode(buf))
}

fn reply(mut stream: &TcpStream, title: &str, text: &str) {
    let page = format!(
        "<!doctype html><meta charset=\"utf-8\"><title>CourseFlow</title><body style=\"font-family:sans-serif;max-width:32rem;margin:4rem auto;padding:0 1rem\"><h2>{title}</h2><p>{text}</p>"
    );
    let _ = write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}",
        page.len()
    );
}

// Waits for Google to send the browser back to 127.0.0.1 with the code for this sign-in.
const CANCELLED: &str = "Đã hủy đăng nhập Google.";
fn wait_for_code(listener: &TcpListener, expected: &str, waiting: &AtomicBool) -> Result<String> {
    const LATE: &str = "Hết thời gian chờ đăng nhập Google. Thử lại.";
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
        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
        let mut head = vec![0; 8192];
        let n = stream.read(&mut head).unwrap_or(0);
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
                "Đã kết nối Google Calendar",
                "Bạn có thể đóng thẻ này và quay lại CourseFlow.",
            );
            return Ok(code);
        }
        reply(
            &stream,
            "Chưa kết nối",
            "Bạn chưa cho phép CourseFlow. Đóng thẻ này và thử lại trong CourseFlow nếu muốn.",
        );
        return Err("Bạn chưa cho phép CourseFlow dùng Google Calendar.");
    }
}

// Signs in with Google in the browser (PKCE, answer on 127.0.0.1), keeps the refresh token in the
// system keychain and fills the calendar once.
fn connect(waiting: &AtomicBool) -> Result<State> {
    let (id, secret) = credentials().ok_or(NOT_SET)?;
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|_| "Không mở được cổng đăng nhập.")?;
    let port = listener
        .local_addr()
        .map_err(|_| "Không mở được cổng đăng nhập.")?
        .port();
    let redirect = format!("http://127.0.0.1:{port}");
    let verifier = random(32)?;
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let expected = random(16)?;
    let mut url =
        reqwest::Url::parse("https://accounts.google.com/o/oauth2/v2/auth").map_err(|_| OFFLINE)?;
    url.query_pairs_mut()
        .append_pair("client_id", id)
        .append_pair("redirect_uri", &redirect)
        .append_pair("response_type", "code")
        .append_pair("scope", SCOPE)
        .append_pair("code_challenge", &challenge)
        .append_pair("code_challenge_method", "S256")
        .append_pair("state", &expected)
        .append_pair("access_type", "offline")
        .append_pair("prompt", "consent");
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
    // The consent screen lets the student untick the calendar permission.
    if !value["scope"]
        .as_str()
        .is_some_and(|s| s.split(' ').any(|s| s == SCOPE))
    {
        return Err("Cần cho phép CourseFlow tạo và quản lý lịch riêng của nó.");
    }
    let refresh = value["refresh_token"].as_str().ok_or(OFFLINE)?;
    let _guard = lock()?;
    let mut state = load().unwrap_or_default();
    state.error = None;
    platform::save(ACCOUNT, refresh)?;
    store(&state)?;
    sync_locked(true)
}

fn disconnect(delete: bool) -> Result<()> {
    let _guard = lock()?;
    if delete {
        let state = load().ok_or(NOT_SET)?;
        if !state.calendar.is_empty() {
            let http = crate::client()?;
            let token = access_token(&http)?;
            let id = percent_encoding::utf8_percent_encode(
                &state.calendar,
                percent_encoding::NON_ALPHANUMERIC,
            );
            let (status, _) = call(
                &http,
                &token,
                Method::DELETE,
                &format!("{API}/calendars/{id}"),
                None,
            )?;
            if !matches!(status, 404 | 410) {
                ok(status)?;
            }
        }
    }
    if let Ok(http) = crate::client()
        && let Ok(Some(refresh)) = platform::saved(ACCOUNT)
    {
        let _ = http
            .post("https://oauth2.googleapis.com/revoke")
            .form(&[("token", refresh.as_str())])
            .send();
    }
    forget_locked()
}
// Local part only, also used when CourseFlow data is cleared or the app is removed.
pub(crate) fn forget() -> Result<()> {
    let _guard = lock()?;
    forget_locked()
}
fn forget_locked() -> Result<()> {
    platform::logout(ACCOUNT)?;
    match fs::remove_file(path()) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err("Không xoá được trạng thái Google.")
        }
        _ => Ok(()),
    }
}

#[derive(Clone, Debug)]
pub(super) enum Action {
    Connect,
    Cancel,
    Disconnect,
    Confirm(bool),
    Back,
    Done(Result<()>),
}

impl App {
    pub(super) fn google_action(&mut self, action: Action) -> Task<Msg> {
        match action {
            _ if self.preview => Task::none(),
            Action::Connect | Action::Disconnect | Action::Confirm(_) if self.google_busy => {
                Task::none()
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
            Action::Confirm(delete) if self.google_confirm => {
                self.google_confirm = false;
                self.google_busy = true;
                self.google_error = None;
                worker(move || disconnect(delete), |r| Msg::Google(Action::Done(r)))
            }
            Action::Confirm(_) => Task::none(),
            Action::Done(result) => {
                self.google_waiting = None;
                self.google_busy = false;
                self.google = load();
                self.google_error = result.err().filter(|e| *e != CANCELLED);
                Task::none()
            }
        }
    }
    // Runs on the clock tick; `sync` itself skips when nothing changed.
    pub(super) fn google_tick(&mut self) -> Task<Msg> {
        if self.preview || self.google_busy || self.google_confirm || self.google.is_none() {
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
    pub(super) fn google_section(&self, p: Colors, pad: u16) -> El<'static> {
        let sample = self.preview.then(|| State {
            events: 42,
            at: Local
                .from_local_datetime(&self.now)
                .earliest()
                .map_or(0, |t| t.timestamp()),
            ..State::default()
        });
        let state = sample.as_ref().or(self.google.as_ref());
        if self.google_confirm {
            return column![
                label("Ngắt kết nối Google Calendar?", 16, p.ink),
                label(
                    "Xoá lịch sẽ xoá cả sự kiện bạn tự thêm vào lịch CourseFlow.",
                    14,
                    p.muted
                ),
                p.btn(
                    label("Ngắt và giữ lịch", 14, p.blue).font(BOLD),
                    Msg::Google(Action::Confirm(false)),
                    p.next
                ),
                p.text_action(
                    label("Ngắt và xoá lịch trên Google", 14, p.danger),
                    Msg::Google(Action::Confirm(true))
                ),
                p.text_action(label("Quay lại", 14, p.ink), Msg::Google(Action::Back))
            ]
            .spacing(6)
            .into();
        }
        let waiting = self
            .google_waiting
            .as_ref()
            .is_some_and(|w| w.load(Ordering::Relaxed));
        let (first, second, bad) = if let Some(e) = self.google_error {
            (e.to_owned(), None, true)
        } else if self.google_waiting.is_some() {
            (
                if waiting {
                    "Đăng nhập Google trong trình duyệt."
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
                None if s.at == 0 => ("Đang chép lịch lên Google…".to_owned(), None, false),
                None => {
                    let at = chrono::DateTime::from_timestamp(s.at, 0)
                        .map(|t| {
                            t.with_timezone(&Local)
                                .format("%H:%M ngày %d/%m")
                                .to_string()
                        })
                        .unwrap_or_default();
                    (
                        format!("Lịch CourseFlow có {} sự kiện", s.events),
                        Some(format!(
                            "Cập nhật lúc {at}. Đồng bộ một chiều từ CourseFlow."
                        )),
                        false,
                    )
                }
            }
        } else {
            (
                "Tự chép lịch học, lịch thi và hạn nộp vào lịch CourseFlow trên Google.".to_owned(),
                None,
                false,
            )
        };
        let action = if self.google_busy {
            waiting.then(|| {
                p.btn(
                    label("Hủy", 14, p.blue),
                    Msg::Google(Action::Cancel),
                    p.next,
                )
            })
        } else if state.is_some() && self.guide.step == 4 {
            None
        } else if state.is_some() {
            Some(p.btn(
                label("Ngắt kết nối", 14, p.danger),
                Msg::Google(Action::Disconnect),
                p.next,
            ))
        } else {
            Some(p.btn(
                label("Kết nối", 14, p.blue).font(BOLD),
                Msg::Google(Action::Connect),
                p.next,
            ))
        };
        let reconnect =
            state.is_some_and(|s| s.error.as_deref() == Some(REVOKED)) && !self.google_busy;
        let mut words = column![label(first, 14, if bad { p.danger } else { p.ink })].spacing(3);
        if reconnect {
            words = words.push(p.text_action(
                label("Kết nối lại", 14, p.blue),
                Msg::Google(Action::Connect),
            ));
        }
        if let Some(detail) = second {
            words = words.push(label(detail, 12, p.muted));
        }
        column![
            label("Google Calendar", 16, p.ink).font(BOLD),
            p.settings_group(vec![
                container(row![words.width(Fill), action].spacing(12).align_y(Center))
                    .padding([pad, 14])
                    .width(Fill)
                    .into()
            ])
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
        assert_eq!(
            body["extendedProperties"]["private"]["courseflow"],
            e.hash()
        );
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
        assert!(pages[2].contains("Đã kết nối Google Calendar"));
    }
}
