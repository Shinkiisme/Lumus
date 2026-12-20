use super::*;
use crate::{INFO, LIST, STATUS, account, check, login, reminders::html_text, request};
use reqwest::{
    Url,
    blocking::{
        Client,
        multipart::{Form, Part},
    },
    header::{COOKIE, HeaderMap, LOCATION, REFERER, SET_COOKIE},
};
use serde_json::Value;
use std::{
    cell::RefCell,
    io::Read,
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant, SystemTime},
};

const SAVE: &str = "mod_assign_save_submission";
const SUBMIT: &str = "mod_assign_submit_for_grading";
const MAX_FORM_BYTES: u64 = 4 * 1024 * 1024;
const WEB_SESSION_TTL: Duration = Duration::from_secs(45 * 60);
const NO: &str =
    "Bài chưa mở, đã khoá hoặc bạn không có quyền nộp. Hãy mở bài trên Courses để xem.";

#[derive(Clone, Debug)]
struct StoredCookie {
    name: String,
    value: String,
    domain: String,
    host_only: bool,
    path: String,
    secure: bool,
    expires_at: Option<SystemTime>,
}

#[derive(Clone, Debug)]
struct WebSession {
    cookies: Vec<StoredCookie>,
    created_at: Instant,
}

fn default_cookie_path(req_path: &str) -> String {
    if !req_path.starts_with('/') {
        return "/".into();
    }
    match req_path.rfind('/') {
        Some(0) | None => "/".into(),
        Some(idx) => req_path[..idx].to_owned(),
    }
}

fn domain_matches(req_host: &str, cookie_domain: &str, host_only: bool) -> bool {
    let req = req_host.to_ascii_lowercase();
    let dom = cookie_domain.trim_start_matches('.').to_ascii_lowercase();
    if req.is_empty() || dom.is_empty() {
        return false;
    }
    if host_only {
        req == dom
    } else {
        req == dom || req.ends_with(&format!(".{dom}"))
    }
}

fn path_matches(req_path: &str, cookie_path: &str) -> bool {
    if req_path == cookie_path {
        return true;
    }
    if req_path.starts_with(cookie_path) {
        return cookie_path.ends_with('/')
            || req_path.as_bytes().get(cookie_path.len()) == Some(&b'/');
    }
    false
}

fn parse_http_date(raw: &str) -> Option<SystemTime> {
    let s = raw.trim();
    if let Ok(dt) = chrono::DateTime::parse_from_rfc2822(s) {
        return Some(dt.with_timezone(&chrono::Utc).into());
    }
    for fmt in [
        "%a, %d-%b-%Y %H:%M:%S GMT",
        "%a, %d-%b-%y %H:%M:%S GMT",
        "%a, %d %b %Y %H:%M:%S GMT",
    ] {
        if let Ok(naive) = chrono::NaiveDateTime::parse_from_str(s, fmt) {
            return Some(naive.and_utc().into());
        }
    }
    None
}

impl WebSession {
    fn new(cookies: Vec<StoredCookie>) -> Self {
        Self {
            cookies,
            created_at: Instant::now(),
        }
    }
    fn is_expired(&self) -> bool {
        self.created_at.elapsed() >= WEB_SESSION_TTL
    }
    fn upsert(&mut self, next: StoredCookie, remove: bool) {
        self.cookies
            .retain(|c| !(c.name == next.name && c.domain == next.domain && c.path == next.path));
        if !remove {
            self.cookies.push(next);
        }
    }
    fn apply_headers(&mut self, headers: &HeaderMap, req_url: &Url, now: SystemTime) {
        let Some(req_host) = req_url.host_str().map(str::to_ascii_lowercase) else {
            return;
        };
        let fallback_path = default_cookie_path(req_url.path());
        for raw in headers
            .get_all(SET_COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok())
        {
            let mut parts = raw.split(';');
            let Some(pair) = parts.next() else {
                continue;
            };
            let Some((name, value)) = pair.split_once('=') else {
                continue;
            };
            let name = name.trim();
            if name.is_empty() {
                continue;
            }
            let value = value.trim();
            let mut domain = req_host.clone();
            let mut host_only = true;
            let mut path = fallback_path.clone();
            let mut secure = false;
            let mut max_age: Option<i64> = None;
            let mut expires: Option<SystemTime> = None;
            let mut invalid_domain = false;

            for attr in parts {
                let attr = attr.trim();
                if attr.eq_ignore_ascii_case("secure") {
                    secure = true;
                    continue;
                }
                let Some((k, v)) = attr.split_once('=') else {
                    continue;
                };
                let key = k.trim().to_ascii_lowercase();
                let val = v.trim();
                match key.as_str() {
                    "domain" => {
                        let cleaned = val.trim_start_matches('.').to_ascii_lowercase();
                        if cleaned.is_empty() || !domain_matches(&req_host, &cleaned, false) {
                            invalid_domain = true;
                        } else {
                            domain = cleaned;
                            host_only = false;
                        }
                    }
                    "path" if val.starts_with('/') => {
                        path = val.to_owned();
                    }
                    "max-age" => {
                        if let Ok(secs) = val.parse::<i64>() {
                            max_age = Some(secs);
                        }
                    }
                    "expires" => {
                        expires = parse_http_date(val);
                    }
                    _ => {}
                }
            }
            if invalid_domain {
                continue;
            }
            let expires_at = if let Some(secs) = max_age {
                if secs <= 0 {
                    Some(SystemTime::UNIX_EPOCH)
                } else {
                    now.checked_add(Duration::from_secs(secs as u64))
                }
            } else {
                expires
            };
            let expired = expires_at.is_some_and(|exp| exp <= now);
            let remove = expired || value.is_empty() || value.eq_ignore_ascii_case("deleted");
            self.upsert(
                StoredCookie {
                    name: name.to_owned(),
                    value: value.to_owned(),
                    domain,
                    host_only,
                    path,
                    secure,
                    expires_at,
                },
                remove,
            );
        }
    }
    fn matching(&self, url: &Url, now: SystemTime) -> Vec<&StoredCookie> {
        let Some(host) = url.host_str() else {
            return Vec::new();
        };
        let req_path = if url.path().is_empty() {
            "/"
        } else {
            url.path()
        };
        let is_https = url.scheme() == "https";
        self.cookies
            .iter()
            .filter(|c| {
                (!c.secure || is_https)
                    && domain_matches(host, &c.domain, c.host_only)
                    && path_matches(req_path, &c.path)
                    && c.expires_at.is_none_or(|exp| exp > now)
            })
            .collect()
    }
    fn cookie_header_for(&self, url: &Url, now: SystemTime) -> String {
        self.matching(url, now)
            .into_iter()
            .map(|c| format!("{}={}", c.name, c.value))
            .collect::<Vec<_>>()
            .join("; ")
    }
    fn has_moodle_session(&self, url: &Url, now: SystemTime) -> bool {
        self.matching(url, now)
            .into_iter()
            .any(|c| c.name.starts_with("MoodleSession") && !c.value.is_empty())
    }
}

struct CachedWebSession {
    site: Site,
    token_hash: [u8; 32],
    account: u64,
    session: WebSession,
}

static WEB_SESSIONS: Mutex<Vec<CachedWebSession>> = Mutex::new(Vec::new());
static WEB_SESSION_GEN: AtomicU64 = AtomicU64::new(0);

fn token_hash(token: &str) -> [u8; 32] {
    Sha256::digest(token.as_bytes()).into()
}

pub fn clear_web_session(site: Site) {
    WEB_SESSION_GEN.fetch_add(1, Ordering::SeqCst);
    WEB_SESSIONS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .retain(|entry| entry.site != site);
}

#[cfg(lumus_mobile)]
pub fn clear_all_web_sessions() {
    WEB_SESSION_GEN.fetch_add(1, Ordering::SeqCst);
    WEB_SESSIONS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clear();
}

fn cached_web_session(site: Site, hash: [u8; 32], account: u64) -> Option<WebSession> {
    let mut cache = WEB_SESSIONS.lock().unwrap_or_else(|e| e.into_inner());
    cache.retain(|entry| !entry.session.is_expired());
    cache
        .iter()
        .find(|entry| entry.site == site && entry.token_hash == hash && entry.account == account)
        .map(|entry| entry.session.clone())
}

fn store_web_session(
    site: Site,
    hash: [u8; 32],
    account: u64,
    session: WebSession,
    expected_gen: u64,
) {
    if WEB_SESSION_GEN.load(Ordering::SeqCst) != expected_gen {
        return;
    }
    let mut cache = WEB_SESSIONS.lock().unwrap_or_else(|e| e.into_inner());
    if WEB_SESSION_GEN.load(Ordering::SeqCst) != expected_gen {
        return;
    }
    if let Some(entry) = cache
        .iter_mut()
        .find(|entry| entry.site == site && entry.token_hash == hash && entry.account == account)
    {
        entry.session = session;
    } else {
        cache.push(CachedWebSession {
            site,
            token_hash: hash,
            account,
            session,
        });
    }
}

#[cfg(not(lumus_mobile))]
pub fn web_login(site: Site, account: u64) -> Result<()> {
    const MISSING: &str =
        "Chưa mở được cửa sổ đăng nhập Courses. Hãy dùng Mở trên trình duyệt để nộp.";
    const WEBKIT: &str = "Máy chưa cài thành phần trình duyệt (WebKitGTK 4.1) để mở cửa sổ đăng nhập Courses. Hãy dùng Mở trên trình duyệt.";
    const WEBVIEW2: &str = "Máy chưa có Microsoft Edge WebView2 Runtime để mở cửa sổ đăng nhập Courses. Hãy dùng Mở trên trình duyệt.";
    const TIMEOUT: &str = "Đã hết thời gian chờ đăng nhập phiên web Courses. Hãy thử lại.";
    const CLOSED: &str = "Cửa sổ đăng nhập Courses đã đóng trước khi hoàn tất.";
    const WRONG_ACCOUNT: &str = "Phiên web đang đăng nhập tài khoản khác với tài khoản trong Lumus. Hãy thử lại và đăng nhập đúng tài khoản.";

    let token = login::saved(site)?.ok_or(crate::INVALID_TOKEN)?;
    let expected_gen = WEB_SESSION_GEN.load(Ordering::SeqCst);
    let exe = std::env::current_exe()
        .map_err(|_| MISSING)?
        .with_file_name(if cfg!(windows) {
            "lumus-portal.exe"
        } else {
            "lumus-portal"
        });
    if !exe.is_file() {
        return Err(MISSING);
    }
    let profile = crate::platform::data_dir()
        .join("courses-webview")
        .join(site.key);
    let mut cmd = std::process::Command::new(exe);
    cmd.arg(&profile)
        .args(["courses", site.key, &account.to_string()])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::process::CommandExt;
        let parent = unsafe { libc::getpid() };
        unsafe {
            cmd.pre_exec(move || {
                if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM) == -1 {
                    return Err(std::io::Error::last_os_error());
                }
                if libc::getppid() != parent {
                    libc::_exit(1);
                }
                Ok(())
            });
        }
    }
    let mut child = cmd.spawn().map_err(|_| MISSING)?;
    const LIMIT: u64 = 256 * 1024;
    let mut out_pipe = child.stdout.take();
    let mut err_pipe = child.stderr.take();
    let read_out = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(p) = out_pipe.take() {
            let _ = p.take(LIMIT + 1).read_to_end(&mut buf);
        }
        buf
    });
    let read_err = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(p) = err_pipe.take() {
            let _ = p.take(LIMIT + 1).read_to_end(&mut buf);
        }
        buf
    });
    let status = child.wait().map_err(|_| MISSING)?;
    let stdout = read_out.join().unwrap_or_default();
    let stderr = read_err.join().unwrap_or_default();
    if !status.success() {
        let error = String::from_utf8_lossy(&stderr).to_lowercase();
        if error.contains("wrong-account") {
            clear_web_session(site);
            let _ = std::fs::remove_dir_all(&profile);
            return Err(WRONG_ACCOUNT);
        }
        return Err(if error.contains("timed out") {
            TIMEOUT
        } else if cfg!(windows) && error.contains("webview2-missing") {
            WEBVIEW2
        } else if cfg!(target_os = "linux") && error.contains("webkit") {
            WEBKIT
        } else {
            CLOSED
        });
    }
    if stdout.len() as u64 > LIMIT {
        return Err(MISSING);
    }
    let view_url = Url::parse(&format!("{}/mod/assign/view.php", site.url)).map_err(|_| INVALID)?;
    let jar = parse_exported_cookies(&stdout, &view_url)?;
    let now = SystemTime::now();
    if !jar.has_moodle_session(&view_url, now) {
        return Err(MISSING);
    }
    if login::saved(site)?.as_ref() != Some(&token) {
        return Err(CHANGED);
    }
    store_web_session(site, token_hash(&token), account, jar, expected_gen);
    Ok(())
}

#[cfg(any(not(lumus_mobile), test))]
fn parse_exported_cookies(bytes: &[u8], site_url: &Url) -> Result<WebSession> {
    let raw: Vec<Value> = serde_json::from_slice(bytes).map_err(|_| INVALID)?;
    let host = site_url.host_str().ok_or(INVALID)?;
    let now = SystemTime::now();
    let mut cookies = Vec::new();
    for item in raw {
        let Some(name) = item["name"].as_str().filter(|s| !s.is_empty()) else {
            continue;
        };
        let Some(value) = item["value"].as_str().filter(|s| !s.is_empty()) else {
            continue;
        };
        let (domain, host_only) = match item["domain"].as_str().filter(|s| !s.is_empty()) {
            Some(dom) => {
                let starts_dot = dom.starts_with('.');
                let cleaned = dom.trim_start_matches('.').to_ascii_lowercase();
                if !domain_matches(host, &cleaned, !starts_dot) {
                    continue;
                }
                (cleaned, !starts_dot)
            }
            None => (host.to_ascii_lowercase(), true),
        };
        let path = item["path"]
            .as_str()
            .filter(|p| p.starts_with('/'))
            .unwrap_or("/")
            .to_owned();
        let secure = item["secure"].as_bool().unwrap_or(false);
        let expires_at = item["expires"].as_i64().and_then(|ts| {
            if ts <= 0 {
                Some(SystemTime::UNIX_EPOCH)
            } else {
                SystemTime::UNIX_EPOCH.checked_add(Duration::from_secs(ts as u64))
            }
        });
        if expires_at.is_some_and(|exp| exp <= now) {
            continue;
        }
        cookies.push(StoredCookie {
            name: name.to_owned(),
            value: value.to_owned(),
            domain,
            host_only,
            path,
            secure,
            expires_at,
        });
    }
    Ok(WebSession::new(cookies))
}

#[cfg(lumus_mobile)]
fn load_android_web_session(url: &Url) -> Option<WebSession> {
    let raw = crate::platform::web_cookies(url.as_str())?;
    let host = url.host_str()?.to_ascii_lowercase();
    let cookies = raw
        .split(';')
        .filter_map(|pair| {
            let (name, value) = pair.split_once('=')?;
            let name = name.trim();
            let value = value.trim();
            (!name.is_empty() && !value.is_empty()).then(|| StoredCookie {
                name: name.to_owned(),
                value: value.to_owned(),
                domain: host.clone(),
                host_only: true,
                path: "/".into(),
                secure: true,
                expires_at: None,
            })
        })
        .collect();
    let jar = WebSession::new(cookies);
    jar.has_moodle_session(url, SystemTime::now())
        .then_some(jar)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FitNhomMode {
    Required,
    Optional,
    Forbidden,
}

#[derive(Clone, Copy, Debug)]
struct ApiMeta {
    fitnhom_detected: bool,
    sub_is_null: bool,
    rest_timemodified: i64,
    cmid: u64,
}

fn draftfiles_delete_ok(resp: &Value) -> bool {
    resp.is_object()
        && resp.get("error").is_none()
        && (resp.get("filepath").is_some() || resp.get("tree").is_some())
}

pub fn inspect(site: Site, id: u64) -> Result<Snapshot> {
    let s = read(site, id)?;
    if s.web_form.is_some() && !s.web_editable || s.web_form.is_none() && !s.edit && !s.submit {
        return Err(NO);
    }
    Ok(s)
}
pub(super) fn read(site: Site, id: u64) -> Result<Snapshot> {
    Session::new(site, id)?.inspect()
}
pub(super) struct Session {
    client: Client,
    transfer: Client,
    token: String,
    site: Site,
    id: u64,
    latest_web_post: RefCell<Option<WebPost>>,
}
impl Session {
    pub(super) fn new(site: Site, id: u64) -> Result<Self> {
        Ok(Self {
            client: crate::client()?,
            transfer: crate::client_with_timeout(Duration::from_secs(240))?,
            token: login::saved(site)?.ok_or(crate::INVALID_TOKEN)?,
            site,
            id,
            latest_web_post: RefCell::new(None),
        })
    }
    fn active_web_session(&self, account: u64, url: &Url) -> Option<WebSession> {
        let hash = token_hash(&self.token);
        if let Some(jar) = cached_web_session(self.site, hash, account)
            && jar.has_moodle_session(url, SystemTime::now())
        {
            return Some(jar);
        }
        #[cfg(lumus_mobile)]
        if let Some(jar) = load_android_web_session(url) {
            return Some(jar);
        }
        None
    }
    fn fetch_web_form(
        &self,
        account: u64,
        cmid: u64,
        fitnhom_mode: FitNhomMode,
        allow_text: bool,
        need_statement: bool,
        mut jar: WebSession,
    ) -> std::result::Result<(WebPost, Option<FitNhom>), bool /* needs_web_login */> {
        let expected_gen = WEB_SESSION_GEN.load(Ordering::SeqCst);
        let hash = token_hash(&self.token);
        let raw_url = format!(
            "{}/mod/assign/view.php?id={cmid}&action=editsubmission",
            self.site.url
        );
        let Ok(url) = Url::parse(&raw_url) else {
            return Err(false);
        };
        let now = SystemTime::now();
        let cookie = jar.cookie_header_for(&url, now);
        if cookie.is_empty() {
            return Err(true);
        }
        let Ok(response) = self.client.get(url.clone()).header(COOKIE, cookie).send() else {
            return Err(false);
        };
        jar.apply_headers(response.headers(), &url, now);
        let status = response.status();
        if matches!(status.as_u16(), 301 | 302 | 303 | 307 | 308) {
            let to_login = response
                .headers()
                .get(LOCATION)
                .and_then(|v| v.to_str().ok())
                .and_then(|loc| url.join(loc).ok())
                .is_some_and(|next| next.path().contains("/login/"));
            if to_login {
                clear_web_session(self.site);
                return Err(true);
            }
            return Err(false);
        }
        if !status.is_success() {
            return Err(false);
        }
        if jar.has_moodle_session(&url, now) {
            store_web_session(self.site, hash, account, jar, expected_gen);
        }
        let mut bytes = Vec::new();
        if response
            .take(MAX_FORM_BYTES + 1)
            .read_to_end(&mut bytes)
            .is_err()
            || bytes.len() as u64 > MAX_FORM_BYTES
        {
            return Err(false);
        }
        let Ok(html) = String::from_utf8(bytes) else {
            return Err(false);
        };
        parse_web_form(
            self.site.url,
            cmid,
            account,
            &html,
            fitnhom_mode,
            allow_text,
            need_statement,
        )
        .map_err(|_| false)
    }
    fn save_web_form(
        &self,
        r: &Review,
        fresh: &WebPost,
        item: u64,
        valid: &dyn Fn() -> bool,
    ) -> Result<()> {
        let reviewed = r.snap.web_post.as_ref().ok_or(INVALID)?;
        if fresh.lastmodified != reviewed.lastmodified {
            return Err(CHANGED);
        }
        let expected_gen = WEB_SESSION_GEN.load(Ordering::SeqCst);
        let hash = token_hash(&self.token);
        let action_url = Url::parse(&fresh.action_url).map_err(|_| INVALID)?;
        let mut jar = self
            .active_web_session(r.snap.account, &action_url)
            .ok_or(CHANGED)?;
        let referer = format!(
            "{}/mod/assign/view.php?id={}&action=editsubmission",
            self.site.url, fresh.cmid
        );
        let mut fields = vec![
            ("id", fresh.cmid.to_string()),
            ("action", "savesubmission".into()),
            ("userid", r.snap.account.to_string()),
            ("sesskey", fresh.sesskey.clone()),
            ("lastmodified", reviewed.lastmodified.to_string()),
            ("_qf__mod_assign_submission_form", "1".into()),
        ];
        if let Some(exp) = &fresh.expanded {
            fields.push(("mform_isexpanded_id_submissionheader", exp.clone()));
        }
        if r.snap.max_files > 0 {
            let draft_item = if item > 0 {
                item
            } else if !r.snap.files.is_empty() {
                let form_item = fresh.form_draft_itemid.filter(|&i| i > 0).ok_or(INVALID)?;
                let delete_url = Url::parse(&format!(
                    "{}/repository/draftfiles_ajax.php?action=delete",
                    self.site.url
                ))
                .map_err(|_| INVALID)?;
                for name in &r.snap.files {
                    if !valid() || login::saved(self.site)?.as_ref() != Some(&self.token) {
                        return Err(CHANGED);
                    }
                    let now = SystemTime::now();
                    if !jar.has_moodle_session(&delete_url, now) {
                        return Err(CHANGED);
                    }
                    let resp: Value = self
                        .client
                        .post(delete_url.clone())
                        .header(COOKIE, jar.cookie_header_for(&delete_url, now))
                        .header(REFERER, &referer)
                        .form(&[
                            ("sesskey", fresh.sesskey.as_str()),
                            ("itemid", &form_item.to_string()),
                            ("filepath", "/"),
                            ("filename", name.as_str()),
                        ])
                        .send()
                        .and_then(|res| res.error_for_status())
                        .and_then(|res| res.json())
                        .map_err(|_| INVALID)?;
                    if !draftfiles_delete_ok(&resp) {
                        return Err(INVALID);
                    }
                }
                if !valid() || login::saved(self.site)?.as_ref() != Some(&self.token) {
                    return Err(CHANGED);
                }
                let list_url = Url::parse(&format!(
                    "{}/repository/draftfiles_ajax.php?action=list",
                    self.site.url
                ))
                .map_err(|_| INVALID)?;
                let now = SystemTime::now();
                let listing: Value = self
                    .client
                    .post(list_url.clone())
                    .header(COOKIE, jar.cookie_header_for(&list_url, now))
                    .header(REFERER, &referer)
                    .form(&[
                        ("sesskey", fresh.sesskey.as_str()),
                        ("itemid", &form_item.to_string()),
                        ("filepath", "/"),
                    ])
                    .send()
                    .and_then(|res| res.error_for_status())
                    .and_then(|res| res.json())
                    .map_err(|_| INVALID)?;
                if !listing["list"].as_array().is_some_and(Vec::is_empty) {
                    return Err(INVALID);
                }
                form_item
            } else {
                fresh.form_draft_itemid.unwrap_or(0)
            };
            fields.push(("files_filemanager", draft_item.to_string()));
        }
        if r.snap.allow_text {
            let text = &r.draft.text;
            let (body, format) = if r.snap.text.as_ref() == Some(text) {
                r.snap.raw_text.clone().ok_or(INVALID)?
            } else {
                (text.clone(), 2)
            };
            fields.extend([
                ("onlinetext_editor[text]", body),
                ("onlinetext_editor[format]", format.to_string()),
                (
                    "onlinetext_editor[itemid]",
                    fresh.onlinetext_itemid.unwrap_or(0).to_string(),
                ),
            ]);
        }
        if fresh.has_fitnhom {
            let loai = match r.draft.fitnhom_kind {
                Some(FitNhomKind::Solo) => "MOT",
                Some(FitNhomKind::Group) => "NHOM",
                None => return Err(INVALID),
            };
            fields.push(("fitnhom_loai", loai.into()));
            fields.push(("fitnhom_tv", "_qf__force_multiselect_submission".into()));
            if r.draft.fitnhom_kind == Some(FitNhomKind::Group) {
                for &uid in &r.draft.fitnhom_members {
                    fields.push(("fitnhom_tv[]", uid.to_string()));
                }
            }
        }
        if fresh.has_statement {
            if r.snap.statement.is_none() {
                return Err(INVALID);
            }
            fields.push(("submissionstatement", "1".into()));
        }
        fields.push(("submitbutton", fresh.submit_label.clone()));

        if !valid() || login::saved(self.site)?.as_ref() != Some(&self.token) {
            return Err(CHANGED);
        }
        let now = SystemTime::now();
        if !jar.has_moodle_session(&action_url, now) {
            return Err(CHANGED);
        }
        let response = self
            .client
            .post(action_url.clone())
            .header(COOKIE, jar.cookie_header_for(&action_url, now))
            .header(REFERER, &referer)
            .form(&fields)
            .send()
            .map_err(|_| INVALID)?;
        let status = response.status().as_u16();
        let location = response
            .headers()
            .get(LOCATION)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        jar.apply_headers(response.headers(), &action_url, now);
        if jar.has_moodle_session(&action_url, now) {
            store_web_session(self.site, hash, r.snap.account, jar, expected_gen);
        }
        let result =
            check_web_save_response(self.site.url, fresh.cmid, status, location.as_deref());
        if result == Err(CHANGED) {
            clear_web_session(self.site);
        }
        result
    }
    fn write(&self, method: &str, fields: &[(&str, String)]) -> Result<()> {
        let response: Value = self
            .client
            .post(format!("{}/webservice/rest/server.php", self.site.url))
            .form(
                &[
                    ("wstoken", self.token.as_str()),
                    ("wsfunction", method),
                    ("moodlewsrestformat", "json"),
                    ("assignmentid", &self.id.to_string()),
                ]
                .into_iter()
                .chain(fields.iter().map(|(k, v)| (*k, v.as_str())))
                .collect::<Vec<_>>(),
            )
            .send()
            .and_then(|r| r.error_for_status())
            .and_then(|r| r.json())
            .map_err(|_| INVALID)?;
        if response.as_array().is_some_and(Vec::is_empty) {
            Ok(())
        } else {
            Err(INVALID)
        }
    }
}

fn check_web_save_response(
    site_url: &str,
    cmid: u64,
    status: u16,
    location: Option<&str>,
) -> Result<()> {
    if !matches!(status, 301 | 302 | 303 | 307 | 308) {
        return Err(INVALID);
    }
    let loc = location.ok_or(INVALID)?;
    let base = Url::parse(&format!("{site_url}/mod/assign/view.php")).map_err(|_| INVALID)?;
    let target = base.join(loc).map_err(|_| INVALID)?;
    if target.origin().ascii_serialization() != site_url
        || !target.username().is_empty()
        || target.password().is_some()
    {
        return Err(INVALID);
    }
    if target.path().contains("/login/") {
        return Err(CHANGED);
    }
    let expected_id = cmid.to_string();
    let mut ids = target
        .query_pairs()
        .filter(|(k, _)| k == "id")
        .map(|(_, v)| v);
    let id_ok = ids.next().as_deref() == Some(expected_id.as_str()) && ids.next().is_none();
    let editing = target
        .query_pairs()
        .any(|(k, v)| k == "action" && v == "editsubmission");
    if target.path() == "/mod/assign/view.php" && id_ok && !editing {
        Ok(())
    } else {
        Err(INVALID)
    }
}

fn decode_attr(raw: &str) -> String {
    if !raw.contains('&') {
        return raw.to_owned();
    }
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        if let Some(semi) = after.find(';')
            && semi <= 12
        {
            let entity = &after[..semi];
            let decoded = match entity {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ if entity.starts_with('#') => entity
                    .strip_prefix("#x")
                    .or_else(|| entity.strip_prefix("#X"))
                    .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                    .or_else(|| entity[1..].parse::<u32>().ok())
                    .and_then(char::from_u32),
                _ => None,
            };
            if let Some(ch) = decoded {
                out.push(ch);
                rest = &after[semi + 1..];
                continue;
            }
        }
        out.push('&');
        rest = after;
    }
    out.push_str(rest);
    out
}

fn tag_name_eq(slice: &str, name: &str) -> bool {
    let Some(rest) = slice
        .get(..name.len())
        .filter(|prefix| prefix.eq_ignore_ascii_case(name))
        .and_then(|_| slice.get(name.len()..))
    else {
        return false;
    };
    rest.is_empty()
        || rest
            .as_bytes()
            .first()
            .is_some_and(|b| b.is_ascii_whitespace() || *b == b'>' || *b == b'/')
}

fn find_tag_end(s: &str) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut quote = 0u8;
    for (i, &b) in bytes.iter().enumerate() {
        if quote != 0 {
            if b == quote {
                quote = 0;
            }
        } else if b == b'"' || b == b'\'' {
            quote = b;
        } else if b == b'>' {
            return Some(i);
        }
    }
    None
}

type Attr = (String, Option<String>);

fn parse_attrs(mut s: &str) -> Vec<Attr> {
    let mut attrs = Vec::new();
    loop {
        s = s.trim_start();
        if s.is_empty() || s == "/" {
            break;
        }
        let name_len = s
            .bytes()
            .take_while(|b| !b.is_ascii_whitespace() && *b != b'=' && *b != b'>' && *b != b'/')
            .count();
        if name_len == 0 {
            let step = s.chars().next().map_or(1, char::len_utf8);
            s = &s[step..];
            continue;
        }
        let name = s[..name_len].to_ascii_lowercase();
        s = s[name_len..].trim_start();
        if let Some(after_eq) = s.strip_prefix('=') {
            let after_eq = after_eq.trim_start();
            if let Some(&q @ (b'"' | b'\'')) = after_eq.as_bytes().first() {
                let inner = &after_eq[1..];
                let end = inner.find(q as char).unwrap_or(inner.len());
                attrs.push((name, Some(decode_attr(&inner[..end]))));
                s = inner.get(end + 1..).unwrap_or("");
            } else {
                let val_len = after_eq
                    .bytes()
                    .take_while(|b| !b.is_ascii_whitespace() && *b != b'>')
                    .count();
                attrs.push((name, Some(decode_attr(&after_eq[..val_len]))));
                s = &after_eq[val_len..];
            }
        } else {
            attrs.push((name, None));
        }
    }
    attrs
}

fn has_attr(attrs: &[Attr], name: &str) -> bool {
    attrs.iter().any(|(k, _)| k == name)
}

fn attr_val<'a>(attrs: &'a [Attr], name: &str) -> Option<&'a str> {
    attrs
        .iter()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.as_deref().unwrap_or(""))
}

fn skip_script_or_style(s: &str, tag: &str) -> usize {
    let open_end = find_tag_end(s).map_or(s.len(), |i| i + 1);
    let body = &s[open_end..];
    let mut pos = 0;
    while let Some(rel) = body[pos..].find("</") {
        let start = pos + rel;
        let after = &body[start + 2..];
        if tag_name_eq(after, tag)
            && let Some(end) = after.find('>')
        {
            return open_end + start + 2 + end + 1;
        }
        pos = start + 2;
    }
    s.len()
}

fn find_closing_tag(s: &str, name: &str) -> Option<(usize, usize)> {
    let skip_code = !name.eq_ignore_ascii_case("script") && !name.eq_ignore_ascii_case("style");
    let mut pos = 0;
    while let Some(rel) = s[pos..].find('<') {
        let start = pos + rel;
        let after = &s[start + 1..];
        if let Some(after_comment) = after.strip_prefix("!--") {
            pos = start
                + 4
                + after_comment
                    .find("-->")
                    .map_or(after_comment.len(), |i| i + 3);
            continue;
        }
        if skip_code && (tag_name_eq(after, "script") || tag_name_eq(after, "style")) {
            let tag = if tag_name_eq(after, "script") {
                "script"
            } else {
                "style"
            };
            pos = start + 1 + skip_script_or_style(after, tag);
            continue;
        }
        if let Some(closing) = after.strip_prefix('/')
            && tag_name_eq(closing, name)
            && let Some(end) = closing.find('>')
        {
            return Some((start, start + 2 + end + 1));
        }
        pos = start + 1;
    }
    None
}

fn has_qf_submission_marker(inner: &str) -> bool {
    let mut pos = 0;
    while let Some(rel) = inner[pos..].find('<') {
        let start = pos + rel;
        let after = &inner[start + 1..];
        if let Some(after_comment) = after.strip_prefix("!--") {
            pos = start
                + 4
                + after_comment
                    .find("-->")
                    .map_or(after_comment.len(), |i| i + 3);
            continue;
        }
        if tag_name_eq(after, "script") || tag_name_eq(after, "style") {
            let tag = if tag_name_eq(after, "script") {
                "script"
            } else {
                "style"
            };
            pos = start + 1 + skip_script_or_style(after, tag);
            continue;
        }
        if tag_name_eq(after, "input")
            && let Some(open_end) = find_tag_end(after)
        {
            let attrs = parse_attrs(&after[5..open_end]);
            if attr_val(&attrs, "name") == Some("_qf__mod_assign_submission_form")
                && attr_val(&attrs, "value") == Some("1")
                && !has_attr(&attrs, "disabled")
            {
                return true;
            }
            pos = start + 1 + open_end + 1;
            continue;
        }
        pos = start + 1;
    }
    false
}

fn find_submission_form(html: &str) -> Result<(Vec<Attr>, &str)> {
    let mut pos = 0;
    while let Some(rel) = html[pos..].find('<') {
        let start = pos + rel;
        let after = &html[start + 1..];
        if let Some(after_comment) = after.strip_prefix("!--") {
            pos = start
                + 4
                + after_comment
                    .find("-->")
                    .map_or(after_comment.len(), |i| i + 3);
            continue;
        }
        if tag_name_eq(after, "script") || tag_name_eq(after, "style") {
            let tag = if tag_name_eq(after, "script") {
                "script"
            } else {
                "style"
            };
            pos = start + 1 + skip_script_or_style(after, tag);
            continue;
        }
        if tag_name_eq(after, "form")
            && let Some(open_end) = find_tag_end(after)
        {
            let attrs = parse_attrs(&after[4..open_end]);
            let inner_start = start + 1 + open_end + 1;
            let body = &html[inner_start..];
            let Some((close_rel, close_end)) = find_closing_tag(body, "form") else {
                return Err(INVALID);
            };
            let inner = &body[..close_rel];
            if attr_val(&attrs, "method").is_some_and(|m| m.eq_ignore_ascii_case("post"))
                && has_qf_submission_marker(inner)
            {
                return Ok((attrs, inner));
            }
            pos = inner_start + close_end;
            continue;
        }
        pos = start + 1;
    }
    Err(INVALID)
}

fn allowed_field_name(name: &str, fitnhom_mode: FitNhomMode) -> bool {
    if matches!(name, "fitnhom_loai" | "fitnhom_tv" | "fitnhom_tv[]") {
        return fitnhom_mode != FitNhomMode::Forbidden;
    }
    matches!(
        name,
        "id" | "action"
            | "userid"
            | "sesskey"
            | "lastmodified"
            | "_qf__mod_assign_submission_form"
            | "mdlscrollto"
            | "submitbutton"
            | "cancel"
            | "submissionstatement"
            | "files_filemanager"
    ) || name.starts_with("mform_isexpanded_")
        || name.starts_with("onlinetext_editor[")
}

fn set_unique(slot: &mut Option<String>, val: &str) -> Result<()> {
    if let Some(existing) = slot.as_deref()
        && existing != val
    {
        return Err(INVALID);
    }
    *slot = Some(val.to_owned());
    Ok(())
}

fn parse_select_options(inner: &str, account: u64) -> Result<(Vec<FitNhomMember>, Vec<u64>)> {
    let mut options: Vec<FitNhomMember> = Vec::new();
    let mut selected = Vec::new();
    let mut pos = 0;
    while let Some(rel) = inner[pos..].find('<') {
        let start = pos + rel;
        let after = &inner[start + 1..];
        if let Some(after_comment) = after.strip_prefix("!--") {
            pos = start
                + 4
                + after_comment
                    .find("-->")
                    .map_or(after_comment.len(), |i| i + 3);
            continue;
        }
        if tag_name_eq(after, "option")
            && let Some(open_end) = find_tag_end(after)
        {
            let attrs = parse_attrs(&after[6..open_end]);
            let body_start = start + 1 + open_end + 1;
            let body = &inner[body_start..];
            let Some((close_rel, close_end)) = find_closing_tag(body, "option") else {
                return Err(INVALID);
            };
            if !has_attr(&attrs, "disabled")
                && let Some(id) = attr_val(&attrs, "value")
                    .and_then(|v| v.trim().parse::<u64>().ok())
                    .filter(|&id| id > 0 && id != account)
            {
                let label = html_text(&body[..close_rel]).trim().to_owned();
                if let Some(existing) = options.iter().find(|m| m.id == id) {
                    if existing.label != label {
                        return Err(INVALID);
                    }
                } else {
                    options.push(FitNhomMember { id, label });
                }
                if has_attr(&attrs, "selected") && !selected.contains(&id) {
                    selected.push(id);
                }
            }
            pos = body_start + close_end;
            continue;
        }
        pos = start + 1;
    }
    selected.sort_unstable();
    selected.dedup();
    Ok((options, selected))
}

fn parse_web_form(
    site_url: &str,
    cmid: u64,
    account: u64,
    html: &str,
    fitnhom_mode: FitNhomMode,
    allow_text: bool,
    need_statement: bool,
) -> Result<(WebPost, Option<FitNhom>)> {
    let (form_attrs, inner) = find_submission_form(html)?;
    let raw_action = attr_val(&form_attrs, "action").unwrap_or("");
    let base = Url::parse(&format!("{site_url}/mod/assign/view.php")).map_err(|_| INVALID)?;
    let action_url = if raw_action.is_empty() {
        base
    } else {
        base.join(raw_action).map_err(|_| INVALID)?
    };
    if action_url.origin().ascii_serialization() != site_url
        || !action_url.username().is_empty()
        || action_url.password().is_some()
        || action_url.path() != "/mod/assign/view.php"
    {
        return Err(INVALID);
    }
    let mut id_val = None;
    let mut action_val = None;
    let mut userid_val = None;
    let mut sesskey_val = None;
    let mut lastmodified_val = None;
    let mut expanded = None;
    let mut form_draft_itemid = None;
    let mut onlinetext_itemid = None;
    let mut has_statement_field = false;
    let mut has_onlinetext_text = false;
    let mut saw_any_fitnhom = false;
    let mut has_mot = false;
    let mut has_nhom = false;
    let mut has_fitnhom_tv_hidden = false;
    let mut selected_kind = None;
    let mut has_fitnhom_select = false;
    let mut options = Vec::new();
    let mut selected_members = Vec::new();
    let mut submit_label: Option<String> = None;

    let mut pos = 0;
    while let Some(rel) = inner[pos..].find('<') {
        let start = pos + rel;
        let after = &inner[start + 1..];
        if let Some(after_comment) = after.strip_prefix("!--") {
            pos = start
                + 4
                + after_comment
                    .find("-->")
                    .map_or(after_comment.len(), |i| i + 3);
            continue;
        }
        if tag_name_eq(after, "script") || tag_name_eq(after, "style") {
            let tag = if tag_name_eq(after, "script") {
                "script"
            } else {
                "style"
            };
            pos = start + 1 + skip_script_or_style(after, tag);
            continue;
        }
        if tag_name_eq(after, "input")
            && let Some(open_end) = find_tag_end(after)
        {
            let attrs = parse_attrs(&after[5..open_end]);
            let disabled = has_attr(&attrs, "disabled");
            if let Some(name) = attr_val(&attrs, "name").filter(|n| !n.is_empty()) {
                if !allowed_field_name(name, fitnhom_mode) {
                    return Err(INVALID);
                }
                let input_type = attr_val(&attrs, "type")
                    .unwrap_or("text")
                    .to_ascii_lowercase();
                let val = attr_val(&attrs, "value").unwrap_or("");
                match name {
                    "id" => {
                        if disabled {
                            return Err(INVALID);
                        }
                        set_unique(&mut id_val, val)?;
                    }
                    "action" => {
                        if disabled {
                            return Err(INVALID);
                        }
                        set_unique(&mut action_val, val)?;
                    }
                    "userid" => {
                        if disabled {
                            return Err(INVALID);
                        }
                        set_unique(&mut userid_val, val)?;
                    }
                    "sesskey" => {
                        if disabled {
                            return Err(INVALID);
                        }
                        set_unique(&mut sesskey_val, val)?;
                    }
                    "lastmodified" => {
                        if disabled {
                            return Err(INVALID);
                        }
                        set_unique(&mut lastmodified_val, val)?;
                    }
                    "mform_isexpanded_id_submissionheader" if !disabled => {
                        expanded = Some(val.to_owned());
                    }
                    "files_filemanager" if !disabled => {
                        form_draft_itemid = val.parse::<u64>().ok();
                    }
                    "onlinetext_editor[itemid]" if !disabled => {
                        onlinetext_itemid = val.parse::<u64>().ok();
                    }
                    "onlinetext_editor[text]" => {
                        if disabled {
                            return Err(INVALID);
                        }
                        has_onlinetext_text = true;
                    }
                    "submissionstatement" => {
                        if disabled || input_type != "checkbox" {
                            return Err(INVALID);
                        }
                        has_statement_field = true;
                    }
                    "submitbutton" if !disabled && input_type == "submit" => {
                        if submit_label.is_none() && !val.trim().is_empty() {
                            submit_label = Some(val.trim().to_owned());
                        }
                    }
                    "fitnhom_tv" => {
                        saw_any_fitnhom = true;
                        if disabled || input_type != "hidden" {
                            return Err(INVALID);
                        }
                        if val == "_qf__force_multiselect_submission" {
                            has_fitnhom_tv_hidden = true;
                        }
                    }
                    "fitnhom_loai" => {
                        saw_any_fitnhom = true;
                        if disabled || input_type != "radio" {
                            return Err(INVALID);
                        }
                        match val {
                            "MOT" => {
                                has_mot = true;
                                if has_attr(&attrs, "checked") {
                                    if selected_kind.is_some() {
                                        return Err(INVALID);
                                    }
                                    selected_kind = Some(FitNhomKind::Solo);
                                }
                            }
                            "NHOM" => {
                                has_nhom = true;
                                if has_attr(&attrs, "checked") {
                                    if selected_kind.is_some() {
                                        return Err(INVALID);
                                    }
                                    selected_kind = Some(FitNhomKind::Group);
                                }
                            }
                            _ => return Err(INVALID),
                        }
                    }
                    _ => {}
                }
            }
            pos = start + 1 + open_end + 1;
            continue;
        }
        if tag_name_eq(after, "button")
            && let Some(open_end) = find_tag_end(after)
        {
            let attrs = parse_attrs(&after[6..open_end]);
            let body_start = start + 1 + open_end + 1;
            let body = &inner[body_start..];
            let Some((close_rel, close_end)) = find_closing_tag(body, "button") else {
                return Err(INVALID);
            };
            if let Some(name) = attr_val(&attrs, "name").filter(|n| !n.is_empty()) {
                if !allowed_field_name(name, fitnhom_mode) {
                    return Err(INVALID);
                }
                let btn_type = attr_val(&attrs, "type")
                    .unwrap_or("submit")
                    .to_ascii_lowercase();
                if name == "submitbutton"
                    && !has_attr(&attrs, "disabled")
                    && btn_type == "submit"
                    && submit_label.is_none()
                {
                    let label = attr_val(&attrs, "value")
                        .filter(|v| !v.trim().is_empty())
                        .map(|v| v.trim().to_owned())
                        .unwrap_or_else(|| html_text(&body[..close_rel]).trim().to_owned());
                    if !label.is_empty() {
                        submit_label = Some(label);
                    }
                }
            }
            pos = body_start + close_end;
            continue;
        }
        if tag_name_eq(after, "textarea")
            && let Some(open_end) = find_tag_end(after)
        {
            let attrs = parse_attrs(&after[8..open_end]);
            if let Some(name) = attr_val(&attrs, "name").filter(|n| !n.is_empty()) {
                if !allowed_field_name(name, fitnhom_mode) {
                    return Err(INVALID);
                }
                if name == "onlinetext_editor[text]" {
                    if has_attr(&attrs, "disabled") {
                        return Err(INVALID);
                    }
                    has_onlinetext_text = true;
                }
            }
            let body_start = start + 1 + open_end + 1;
            let body = &inner[body_start..];
            let close = find_closing_tag(body, "textarea").map_or(body.len(), |(_, end)| end);
            pos = body_start + close;
            continue;
        }
        if tag_name_eq(after, "select")
            && let Some(open_end) = find_tag_end(after)
        {
            let attrs = parse_attrs(&after[6..open_end]);
            if let Some(name) = attr_val(&attrs, "name").filter(|n| !n.is_empty())
                && !allowed_field_name(name, fitnhom_mode)
            {
                return Err(INVALID);
            }
            let body_start = start + 1 + open_end + 1;
            let body = &inner[body_start..];
            let Some((close_rel, close_end)) = find_closing_tag(body, "select") else {
                return Err(INVALID);
            };
            if attr_val(&attrs, "id") == Some("id_fitnhom_tv")
                || attr_val(&attrs, "name") == Some("fitnhom_tv[]")
            {
                saw_any_fitnhom = true;
                if has_attr(&attrs, "disabled")
                    || attr_val(&attrs, "id") != Some("id_fitnhom_tv")
                    || attr_val(&attrs, "name") != Some("fitnhom_tv[]")
                {
                    return Err(INVALID);
                }
                has_fitnhom_select = true;
                let (opts, sel) = parse_select_options(&body[..close_rel], account)?;
                options = opts;
                selected_members = sel;
            }
            pos = body_start + close_end;
            continue;
        }
        pos = start + 1;
    }

    let sesskey = sesskey_val.filter(|s| !s.is_empty()).ok_or(INVALID)?;
    let lastmodified = lastmodified_val
        .as_deref()
        .and_then(|s| s.parse::<i64>().ok())
        .filter(|&n| n >= 0)
        .ok_or(INVALID)?;
    let submit_label = submit_label.ok_or(INVALID)?;
    if id_val.as_deref() != Some(&cmid.to_string())
        || action_val.as_deref() != Some("savesubmission")
        || userid_val.as_deref() != Some(&account.to_string())
    {
        return Err(INVALID);
    }
    let has_fitnhom = fitnhom_mode == FitNhomMode::Required || saw_any_fitnhom;
    if (need_statement && !has_statement_field)
        || (allow_text && !has_onlinetext_text)
        || (has_fitnhom && (!has_mot || !has_nhom || !has_fitnhom_tv_hidden || !has_fitnhom_select))
    {
        return Err(INVALID);
    }
    let fitnhom = has_fitnhom.then_some(FitNhom {
        options,
        selected_kind,
        selected_members,
    });
    Ok((
        WebPost {
            cmid,
            action_url: action_url.to_string(),
            sesskey,
            lastmodified,
            expanded,
            form_draft_itemid,
            onlinetext_itemid,
            has_statement: has_statement_field,
            has_fitnhom,
            submit_label,
        },
        fitnhom,
    ))
}

fn fallback_web_form(
    site: Site,
    cmid: u64,
    fitnhom: bool,
    needs_web_login: bool,
    s: &mut Snapshot,
) {
    s.edit = false;
    s.submit = false;
    s.fitnhom = None;
    s.web_post = None;
    s.web_form = Some(WebForm {
        url: format!(
            "{}/mod/assign/view.php?id={cmid}&action=editsubmission",
            site.url
        ),
        fitnhom,
        needs_web_login,
    });
}

fn yes(v: &Value) -> bool {
    v == true || v == 1
}
fn no(v: &Value) -> bool {
    v == false || v == 0
}
fn parse_api(site: Site, a: &Value, info: &Value, last: &Value) -> Result<(Snapshot, ApiMeta)> {
    let id = a["id"].as_u64().ok_or(INVALID)?;
    let mut s = mock(site, id);
    s.mock = false;
    s.account = account(info)?;
    if !no(&a["nosubmissions"])
        || !yes(&last["submissionsenabled"])
        || [
            "teamsubmission",
            "submissiondrafts",
            "requiresubmissionstatement",
        ]
        .iter()
        .any(|key| !yes(&a[*key]) && !no(&a[*key]))
    {
        return Err(INVALID);
    }
    let team = yes(&a["teamsubmission"]);
    if team {
        s.group =
            Some(last["submissiongroup"].as_u64().filter(|i| *i > 0).ok_or(
                "Chưa rõ bạn thuộc nhóm nào của bài này. Hãy mở bài trên Courses để xem.",
            )?);
        s.pending = last["submissiongroupmemberswhoneedtosubmit"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_u64)
            .collect();
    }
    let sub = &last[if team { "teamsubmission" } else { "submission" }];
    let sub_is_null = sub.is_null();
    let mut rest_timemodified = 0;
    if sub.is_object() {
        if team && sub["groupid"].as_u64() != s.group || !team && sub["userid"] != s.account {
            return Err(INVALID);
        }
        s.attempt = sub["attemptnumber"].as_u64().ok_or(INVALID)?;
        rest_timemodified = sub["timemodified"].as_i64().unwrap_or(0);
    } else if !sub_is_null {
        return Err(INVALID);
    }
    s.status = match sub["status"].as_str() {
        Some("draft") => Status::Draft,
        Some("submitted") => Status::Submitted,
        Some("new" | "reopened") => Status::Open,
        None if sub_is_null => Status::Open,
        _ => return Err(INVALID),
    };
    s.draft_enabled = yes(&a["submissiondrafts"]);
    if yes(&a["requiresubmissionstatement"]) {
        let text = html_text(a["submissionstatement"].as_str().ok_or(INVALID)?);
        if text.is_empty() {
            return Err(INVALID);
        }
        s.statement = Some(text)
    }
    let configs = a["configs"].as_array().ok_or(INVALID)?;
    let cfg = |p: &str, k: &str| {
        configs
            .iter()
            .find(|v| v["subtype"] == "assignsubmission" && v["plugin"] == p && v["name"] == k)
            .and_then(|v| v["value"].as_str())
            .unwrap_or("")
    };
    if configs.iter().any(|v| {
        v["subtype"] == "assignsubmission"
            && v["name"] == "enabled"
            && v["value"] == "1"
            && !matches!(
                v["plugin"].as_str(),
                Some("file" | "onlinetext" | "comments" | "fitnhom")
            )
    }) {
        return Err(INVALID);
    }
    // FIT exposes the choice as a plugin in status and/or config, independently of Moodle teams.
    let fitnhom_in_status = ["submission", "teamsubmission"].iter().any(|key| {
        last[*key]["plugins"]
            .as_array()
            .is_some_and(|plugins| plugins.iter().any(|p| p["type"] == "fitnhom"))
    });
    let fitnhom_in_config = cfg("fitnhom", "enabled") == "1";
    let fitnhom_detected = fitnhom_in_status || fitnhom_in_config;
    let needs_web = fitnhom_detected || (s.statement.is_some() && !s.draft_enabled);
    let cmid = a["cmid"].as_u64().unwrap_or(0);
    s.web_editable = yes(&last["canedit"]) && no(&last["locked"]);
    let has = |name: &str| {
        info["functions"]
            .as_array()
            .is_some_and(|f| f.iter().any(|v| v["name"] == name))
    };
    let upload = cfg("file", "enabled") == "1";
    s.max_files = if upload {
        cfg("file", "maxfilesubmissions")
            .parse()
            .map_err(|_| INVALID)?
    } else {
        0
    };
    s.max_bytes = cfg("file", "maxsubmissionsizebytes").parse().unwrap_or(0);
    if let Some(cap) = info["usermaxuploadfilesize"].as_u64().filter(|n| *n > 0)
        && (s.max_bytes == 0 || cap < s.max_bytes)
    {
        s.max_bytes = cap;
    }
    s.extensions = cfg("file", "filetypeslist").to_string();
    s.allow_text = cfg("onlinetext", "enabled") == "1";
    if s.allow_text && cfg("onlinetext", "wordlimitenabled") == "1" {
        s.max_words = cfg("onlinetext", "wordlimit")
            .parse()
            .map_err(|_| INVALID)?;
    }
    if s.max_files == 0 && !s.allow_text {
        return Err(INVALID);
    }
    let extension = last["extensionduedate"].as_i64().unwrap_or(0);
    s.due = extension.max(a["duedate"].as_i64().ok_or(INVALID)?);
    let now = chrono::Utc::now().timestamp();
    let cutoff = a["cutoffdate"].as_i64().ok_or(INVALID)?;
    let ready = no(&last["locked"])
        && now >= a["allowsubmissionsfromdate"].as_i64().ok_or(INVALID)?
        && (cutoff == 0 || now < cutoff.max(extension))
        && last["timelimit"].as_i64().unwrap_or(0) == 0
        && a["timelimit"].as_i64().unwrap_or(0) == 0
        && (!s.draft_enabled || has(SUBMIT));
    s.edit = ready
        && yes(&last["canedit"])
        && (needs_web || has(SAVE))
        && (!upload || yes(&info["uploadfiles"]));
    s.submit = ready && s.draft_enabled && yes(&last["cansubmit"]);
    s.policy = Sha256::digest(serde_json::to_vec(a).map_err(|_| INVALID)?).to_vec();
    s.version = Sha256::digest(serde_json::to_vec(&(a, last)).map_err(|_| INVALID)?).to_vec();
    let meta = ApiMeta {
        fitnhom_detected,
        sub_is_null,
        rest_timemodified,
        cmid,
    };
    if sub_is_null {
        return Ok((s, meta));
    }
    let plugins = sub["plugins"].as_array().ok_or(INVALID)?;
    if upload
        && !plugins.iter().any(|p| {
            p["type"] == "file" && p["fileareas"].as_array().is_some_and(|a| !a.is_empty())
        })
        || s.allow_text
            && !plugins
                .iter()
                .any(|p| p["type"] == "onlinetext" && p["editorfields"].is_array())
    {
        return Err(INVALID);
    }
    for plugin in plugins {
        for area in plugin["fileareas"].as_array().into_iter().flatten() {
            for f in area["files"].as_array().ok_or(INVALID)? {
                if plugin["type"] != "file"
                    || !upload
                    || f["filepath"].as_str().is_some_and(|p| p != "/")
                {
                    return Err(INVALID);
                }
                let n = f["filename"].as_str().ok_or(INVALID)?;
                if name(std::path::Path::new(n))? != n
                    || s.files.iter().any(|old| old.eq_ignore_ascii_case(n))
                {
                    return Err(INVALID);
                }
                s.files.push(n.into());
                s.remote.push(Remote {
                    url: f["fileurl"].as_str().ok_or(INVALID)?.into(),
                    size: f["filesize"].as_u64().ok_or(INVALID)?,
                });
            }
        }
        for editor in plugin["editorfields"].as_array().into_iter().flatten() {
            let raw = editor["text"].as_str().ok_or(INVALID)?;
            if raw.is_empty() {
                continue;
            }
            if plugin["type"] != "onlinetext"
                || !s.allow_text
                || s.text.is_some()
                || raw.contains("@@PLUGINFILE@@")
            {
                return Err(INVALID);
            }
            let format = editor["format"].as_u64().ok_or(INVALID)?;
            let plain = match format {
                1 => html_text(raw),
                2 => raw.into(),
                _ => return Err(INVALID),
            };
            if plain.contains("[Ảnh]") || plain.trim().is_empty() {
                return Err(INVALID);
            }
            s.text = Some(plain);
            s.raw_text = Some((raw.into(), format));
        }
    }
    if matches!(s.status, Status::Submitted | Status::Draft)
        && s.text.is_none()
        && s.files.is_empty()
    {
        return Err(INVALID);
    }
    Ok((s, meta))
}
fn uploaded(v: &Value, item: u64, n: &str, size: usize) -> Result<u64> {
    let f = &v[0];
    if !v.as_array().is_some_and(|v| v.len() == 1)
        || f["filename"] != n
        || f["filearea"] != "draft"
        || f["filepath"] != "/"
        || f["filesize"] != size
        || !f["error"].is_null()
    {
        return Err(INVALID);
    }
    f["itemid"]
        .as_u64()
        .filter(|i| *i != 0 && (item == 0 || *i == item))
        .ok_or(INVALID)
}
impl Courses for Session {
    fn inspect(&self) -> Result<Snapshot> {
        if login::saved(self.site)?.as_ref() != Some(&self.token) {
            return Err(CHANGED);
        }
        let fetch = |method, id| -> Result<Value> {
            let v = request(self.site, &self.client, &self.token, method, id)?;
            check(&v)?;
            Ok(v)
        };
        let info = fetch(INFO, None)?;
        let list = fetch(LIST, None)?;
        let a = list["courses"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .flat_map(|c| c["assignments"].as_array().into_iter().flatten())
            .find(|a| a["id"] == self.id)
            .ok_or(NO)?;
        let status = fetch(STATUS, Some(self.id))?;
        if login::saved(self.site)?.as_ref() != Some(&self.token) {
            return Err(CHANGED);
        }
        let (mut s, mut meta) = parse_api(self.site, a, &info, &status["lastattempt"])?;
        *self.latest_web_post.borrow_mut() = None;
        let ambiguous_fit = self.site.key == "fit" && meta.sub_is_null && !meta.fitnhom_detected;
        let needs_web =
            meta.fitnhom_detected || ambiguous_fit || (s.statement.is_some() && !s.draft_enabled);
        if needs_web {
            if meta.cmid == 0 {
                return Err(INVALID);
            }
            if !s.web_editable && s.status == Status::Submitted {
                // Genuine server lock after submit: keep web_form absent so verification matches.
                s.web_form = None;
                s.web_post = None;
                s.fitnhom = None;
                return Ok(s);
            }
            if s.edit {
                let view_url = Url::parse(&format!(
                    "{}/mod/assign/view.php?id={}",
                    self.site.url, meta.cmid
                ))
                .map_err(|_| INVALID)?;
                let Some(jar) = self.active_web_session(s.account, &view_url) else {
                    fallback_web_form(
                        self.site,
                        meta.cmid,
                        meta.fitnhom_detected || ambiguous_fit,
                        true,
                        &mut s,
                    );
                    return Ok(s);
                };
                let fitnhom_mode = if meta.fitnhom_detected {
                    FitNhomMode::Required
                } else if ambiguous_fit {
                    FitNhomMode::Optional
                } else {
                    FitNhomMode::Forbidden
                };
                let need_statement = s.statement.is_some() && !s.draft_enabled;
                match self.fetch_web_form(
                    s.account,
                    meta.cmid,
                    fitnhom_mode,
                    s.allow_text,
                    need_statement,
                    jar,
                ) {
                    Ok((web_post, fitnhom_form)) => {
                        // Opening editsubmission on Moodle can create the initial submission row.
                        if meta.sub_is_null {
                            let refreshed = fetch(STATUS, Some(self.id))?;
                            if login::saved(self.site)?.as_ref() != Some(&self.token) {
                                return Err(CHANGED);
                            }
                            let (next_s, next_meta) =
                                parse_api(self.site, a, &info, &refreshed["lastattempt"])?;
                            s = next_s;
                            meta = next_meta;
                        }
                        if ambiguous_fit
                            && !web_post.has_fitnhom
                            && !meta.fitnhom_detected
                            && !(s.statement.is_some() && !s.draft_enabled)
                        {
                            s.web_form = None;
                            s.web_post = None;
                            s.fitnhom = None;
                        } else if web_post.lastmodified == meta.rest_timemodified
                            && web_post.has_fitnhom == meta.fitnhom_detected
                            && (!web_post.has_statement || s.statement.is_some())
                        {
                            *self.latest_web_post.borrow_mut() = Some(web_post.clone());
                            s.web_post = Some(web_post);
                            s.fitnhom = fitnhom_form;
                        } else {
                            fallback_web_form(
                                self.site,
                                meta.cmid,
                                meta.fitnhom_detected || web_post.has_fitnhom,
                                false,
                                &mut s,
                            );
                        }
                    }
                    Err(needs_web_login) => {
                        fallback_web_form(
                            self.site,
                            meta.cmid,
                            meta.fitnhom_detected || ambiguous_fit,
                            needs_web_login,
                            &mut s,
                        );
                    }
                }
            } else {
                fallback_web_form(
                    self.site,
                    meta.cmid,
                    meta.fitnhom_detected || ambiguous_fit,
                    false,
                    &mut s,
                );
            }
        }
        if login::saved(self.site)?.as_ref() != Some(&self.token) {
            return Err(CHANGED);
        }
        Ok(s)
    }
    fn download(&self, m: &Remote) -> Result<Vec<u8>> {
        let url = reqwest::Url::parse(&m.url).map_err(|_| INVALID)?;
        if url.origin().ascii_serialization() != self.site.url
            || url.password().is_some()
            || !url.username().is_empty()
            || !url.path().starts_with("/webservice/pluginfile.php/")
            || m.size > LIMIT
        {
            return Err(INVALID);
        }
        let mut buf = vec![];
        self.transfer
            .get(url)
            .query(&[("token", &self.token)])
            .send()
            .and_then(|r| r.error_for_status())
            .map_err(|_| INVALID)?
            .take(m.size + 1)
            .read_to_end(&mut buf)
            .map_err(|_| INVALID)?;
        if buf.len() as u64 != m.size {
            return Err(INVALID);
        }
        Ok(buf)
    }
    fn upload(&self, item: u64, n: &str, b: &[u8]) -> Result<u64> {
        let size = b.len();
        let form = Form::new()
            .text("token", self.token.clone())
            .text("itemid", item.to_string())
            .part("file_1", Part::bytes(b.to_vec()).file_name(n.to_owned()));
        let v: Value = self
            .transfer
            .post(format!("{}/webservice/upload.php", self.site.url))
            .multipart(form)
            .send()
            .and_then(|r| r.error_for_status())
            .and_then(|r| r.json())
            .map_err(|_| INVALID)?;
        uploaded(&v, item, n, size)
    }
    fn save(&self, r: &Review, item: u64, valid: &dyn Fn() -> bool) -> Result<()> {
        if r.snap.web_post.is_some() {
            let fresh = self.latest_web_post.borrow().clone().ok_or(CHANGED)?;
            return self.save_web_form(r, &fresh, item, valid);
        }
        let mut f = vec![];
        if r.snap.max_files > 0 {
            f.push(("plugindata[files_filemanager]", item.to_string()));
        }
        if r.snap.allow_text {
            let text = &r.draft.text;
            let (body, format) = if r.snap.text.as_ref() == Some(text) {
                r.snap.raw_text.clone().ok_or(INVALID)?
            } else {
                (text.clone(), 2)
            };
            f.extend([
                ("plugindata[onlinetext_editor][text]", body),
                ("plugindata[onlinetext_editor][format]", format.to_string()),
                ("plugindata[onlinetext_editor][itemid]", "0".into()),
            ]);
        }
        self.write(SAVE, &f)
    }
    fn submit(&self, statement: bool) -> Result<()> {
        self.write(
            SUBMIT,
            &[("acceptsubmissionstatement", u8::from(statement).to_string())],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn upload_requires_exact_draft_and_file() {
        let mut files = json!([{"itemid":52,"filearea":"draft","filepath":"/","filename":"Bài.zip","filesize":3}]);
        assert_eq!(uploaded(&files, 0, "Bài.zip", 3), Ok(52));
        assert_eq!(uploaded(&files, 52, "Bài.zip", 3), Ok(52));
        assert!(uploaded(&files, 62, "Bài.zip", 3).is_err());
        assert!(uploaded(&files, 52, "Bai.zip", 3).is_err());
        assert!(uploaded(&files, 52, "Bài.zip", 8).is_err());
        files[0]["error"] = json!("duplicate");
        assert!(uploaded(&files, 52, "Bài.zip", 3).is_err());
    }

    fn parse(site: Site, a: &Value, info: &Value, last: &Value) -> Result<Snapshot> {
        let (mut s, meta) = parse_api(site, a, info, last)?;
        if meta.fitnhom_detected || (s.statement.is_some() && !s.draft_enabled) {
            if meta.cmid == 0 {
                return Err(INVALID);
            }
            fallback_web_form(site, meta.cmid, meta.fitnhom_detected, false, &mut s);
        }
        Ok(s)
    }

    #[test]
    fn fitnhom_needs_the_web_form_even_when_moodle_calls_it_individual() {
        let a = json!({"id":8,"cmid":42,"nosubmissions":0,"submissiondrafts":0,"teamsubmission":0,
            "requiresubmissionstatement":1,"submissionstatement":"<p>Cam kết</p>",
            "configs":[{"subtype":"assignsubmission","plugin":"file","name":"enabled","value":"1"},
                {"subtype":"assignsubmission","plugin":"file","name":"maxfilesubmissions","value":"1"}],
            "duedate":123,"cutoffdate":0,"allowsubmissionsfromdate":0});
        let info = json!({"userid":15,"uploadfiles":true});
        let mut last = json!({"submissionsenabled":true,"canedit":true,"locked":false,
            "submission":{"userid":15,"attemptnumber":0,"status":"new","plugins":[{"type":"fitnhom"},{"type":"file","fileareas":[{"area":"submission_files","files":[]}]}]}});
        let site = crate::SITES[0];
        let snap = parse(site, &a, &info, &last).unwrap();
        assert!(snap.group.is_none());
        let form = snap.web_form.as_ref().unwrap();
        assert!(form.fitnhom);
        assert_eq!(
            form.url,
            "https://courses.fit.hcmus.edu.vn/mod/assign/view.php?id=42&action=editsubmission"
        );
        assert_eq!(snap.statement.as_deref(), Some("Cam kết"));
        assert!(
            review(
                snap,
                Draft {
                    text: "test".into(),
                    ..Default::default()
                }
            )
            .is_err()
        );
        last["locked"] = json!(true);
        assert!(!parse(site, &a, &info, &last).unwrap().web_editable);

        // Config-only detection works even when lastattempt omits plugins (first submission).
        let mut a_cfg = a.clone();
        a_cfg["configs"].as_array_mut().unwrap().push(json!({
            "subtype":"assignsubmission","plugin":"fitnhom","name":"enabled","value":"1"
        }));
        let last_null =
            json!({"submissionsenabled":true,"canedit":true,"locked":false,"submission":null});
        let (_, meta) = parse_api(site, &a_cfg, &info, &last_null).unwrap();
        assert!(meta.fitnhom_detected);
        assert!(meta.sub_is_null);
    }

    #[test]
    fn parses_real_fitnhom_html_and_rejects_tampered_forms() {
        let site_url = "https://courses.fit.hcmus.edu.vn";
        let html = |checked_mot: &str,
                    checked_nhom: &str,
                    selected_opt: &str,
                    extra: &str,
                    submit_el: &str| {
            format!(
                r#"<html><body>
                <!-- <form method="post"><input name="_qf__mod_assign_submission_form" value="1"></form> -->
                <script>var tpl = '<input name="evil_script_field" value="1"></form>';</script>
                <form action="{site_url}/mod/assign/view.php" method="post" class="mform">
                  <!-- </form> -->
                  <script>var nested = "</form>";</script>
                  <input type="hidden" name="id" value="42">
                  <input type="hidden" name="action" value="savesubmission">
                  <input type="hidden" name="userid" value="15001">
                  <input type="hidden" name="sesskey" value="abc123">
                  <input type="hidden" name="lastmodified" value="1700000000">
                  <input type="hidden" name="_qf__mod_assign_submission_form" value="1">
                  <input type="hidden" name="mform_isexpanded_id_submissionheader" value="1">
                  <input type="checkbox" name="submissionstatement" id="id_submissionstatement" value="1">
                  <input type="radio" name="fitnhom_loai" value="MOT" {checked_mot}>
                  <input type="radio" name="fitnhom_loai" value="NHOM" {checked_nhom}>
                  <input type="hidden" name="fitnhom_tv" value="_qf__force_multiselect_submission">
                  <select name="fitnhom_tv[]" id="id_fitnhom_tv" multiple="">
                    <option value="19682" {selected_opt}>CQ-CNTT – Nguyễn Văn A</option>
                    <option value="19925">CQ-CNTT – Trần Thị B</option>
                    <option value="19999" disabled>CQ-CNTT – Disabled</option>
                    <option value="15001">CQ-CNTT – Self</option>
                  </select>
                  <input type="text" id="form_autocomplete_input-1" placeholder="Gõ MSSV">
                  <textarea name="onlinetext_editor[text]"></textarea>
                  <input type="hidden" name="onlinetext_editor[format]" value="1">
                  <input type="hidden" name="onlinetext_editor[itemid]" value="777">
                  <input type="hidden" name="files_filemanager" value="888">
                  {extra}
                  {submit_el}
                  <input type="submit" name="cancel" value="Hủy">
                </form></body></html>"#
            )
        };
        let btn_input = r#"<input type="submit" name="submitbutton" value="Lưu những thay đổi">"#;
        let btn_tag = r#"<button type="submit" name="submitbutton">Lưu thay đổi</button>"#;

        let (web, fit) = parse_web_form(
            site_url,
            42,
            15001,
            &html("", "", "", "", btn_input),
            FitNhomMode::Required,
            true,
            true,
        )
        .unwrap();
        assert_eq!(web.sesskey, "abc123");
        assert_eq!(web.lastmodified, 1_700_000_000);
        assert_eq!(web.form_draft_itemid, Some(888));
        assert_eq!(web.onlinetext_itemid, Some(777));
        assert_eq!(web.expanded.as_deref(), Some("1"));
        assert!(web.has_statement);
        assert!(web.has_fitnhom);
        assert_eq!(web.submit_label, "Lưu những thay đổi");
        let fit = fit.unwrap();
        assert_eq!(fit.selected_kind, None);
        assert!(fit.selected_members.is_empty());
        assert_eq!(fit.options.len(), 2);
        assert_eq!(fit.options[0].id, 19682);
        assert_eq!(fit.options[0].label, "CQ-CNTT – Nguyễn Văn A");

        // Accepts <button type="submit" name="submitbutton">.
        let (web_btn, _) = parse_web_form(
            site_url,
            42,
            15001,
            &html("checked", "", "", "", btn_tag),
            FitNhomMode::Optional,
            true,
            true,
        )
        .unwrap();
        assert_eq!(web_btn.submit_label, "Lưu thay đổi");
        assert!(web_btn.has_fitnhom);

        // Rejects cancel-only forms without fabricating submitbutton.
        assert!(
            parse_web_form(
                site_url,
                42,
                15001,
                &html("", "", "", "", ""),
                FitNhomMode::Required,
                true,
                true,
            )
            .is_err()
        );

        // Forbidden mode rejects unexpected fitnhom controls instead of silently dropping them.
        assert!(
            parse_web_form(
                site_url,
                42,
                15001,
                &html("", "", "", "", btn_input),
                FitNhomMode::Forbidden,
                true,
                true,
            )
            .is_err()
        );

        // Rejects non-POST form, disabled radio, duplicate conflicting id, and invalid lastmodified.
        assert!(
            parse_web_form(
                site_url,
                42,
                15001,
                &html("", "", "", "", btn_input).replace(r#"method="post""#, r#"method="get""#),
                FitNhomMode::Required,
                true,
                true,
            )
            .is_err()
        );
        assert!(
            parse_web_form(
                site_url,
                42,
                15001,
                &html("disabled", "", "", "", btn_input),
                FitNhomMode::Required,
                true,
                true,
            )
            .is_err()
        );
        assert!(
            parse_web_form(
                site_url,
                42,
                15001,
                &html(
                    "",
                    "",
                    "",
                    r#"<input type="hidden" name="id" value="99">"#,
                    btn_input
                ),
                FitNhomMode::Required,
                true,
                true,
            )
            .is_err()
        );
        assert!(
            parse_web_form(
                site_url,
                42,
                15001,
                &html("", "", "", "", btn_input)
                    .replace(r#"value="1700000000""#, r#"value="not-a-timestamp""#),
                FitNhomMode::Required,
                true,
                true,
            )
            .is_err()
        );

        // Rejects unknown named fields, wrong userid, wrong cmid, missing sesskey, or wrong origin.
        assert!(
            parse_web_form(
                site_url,
                42,
                15001,
                &html(
                    "",
                    "",
                    "",
                    r#"<input name="extra_required" value="x">"#,
                    btn_input
                ),
                FitNhomMode::Required,
                true,
                true,
            )
            .is_err()
        );
        assert!(
            parse_web_form(
                site_url,
                42,
                99999,
                &html("", "", "", "", btn_input),
                FitNhomMode::Required,
                true,
                true,
            )
            .is_err()
        );
        assert!(
            parse_web_form(
                site_url,
                99,
                15001,
                &html("", "", "", "", btn_input),
                FitNhomMode::Required,
                true,
                true,
            )
            .is_err()
        );
        assert!(
            parse_web_form(
                site_url,
                42,
                15001,
                &html("", "", "", "", btn_input).replace(r#"value="abc123""#, r#"value="""#),
                FitNhomMode::Required,
                true,
                true,
            )
            .is_err()
        );
        assert!(
            parse_web_form(
                site_url,
                42,
                15001,
                &html("", "", "", "", btn_input).replace(site_url, "https://evil.example"),
                FitNhomMode::Required,
                true,
                true,
            )
            .is_err()
        );

        let (_, nhom) = parse_web_form(
            site_url,
            42,
            15001,
            &html("", "checked", "selected", "", btn_input),
            FitNhomMode::Required,
            true,
            true,
        )
        .unwrap();
        let nhom = nhom.unwrap();
        assert_eq!(nhom.selected_kind, Some(FitNhomKind::Group));
        assert_eq!(nhom.selected_members, vec![19682]);
    }

    #[test]
    fn cookie_jar_scoping_expiry_generation_and_delete_checks() {
        let base_url = Url::parse("https://courses.fit.hcmus.edu.vn/mod/assign/view.php").unwrap();
        let other_path = Url::parse("https://courses.fit.hcmus.edu.vn/my/").unwrap();
        let other_host = Url::parse("https://evil.example/mod/assign/view.php").unwrap();
        let now = SystemTime::now();

        let mut jar = WebSession::new(vec![]);
        let mut headers = HeaderMap::new();
        headers.append(
            SET_COOKIE,
            "MoodleSession=abc123; Path=/mod/assign; Secure; HttpOnly"
                .parse()
                .unwrap(),
        );
        headers.append(
            SET_COOKIE,
            "Evil=nope; Domain=evil.example; Path=/".parse().unwrap(),
        );
        headers.append(SET_COOKIE, "Old=gone; Max-Age=0".parse().unwrap());
        jar.apply_headers(&headers, &base_url, now);
        assert!(jar.has_moodle_session(&base_url, now));
        assert_eq!(
            jar.cookie_header_for(&base_url, now),
            "MoodleSession=abc123"
        );
        assert!(jar.cookie_header_for(&other_path, now).is_empty());
        assert!(jar.cookie_header_for(&other_host, now).is_empty());

        let mut expired = HeaderMap::new();
        expired.append(
            SET_COOKIE,
            "MoodleSession=abc123; Path=/mod/assign; Expires=Thu, 01 Jan 1970 00:00:00 GMT"
                .parse()
                .unwrap(),
        );
        jar.apply_headers(&expired, &base_url, now);
        assert!(!jar.has_moodle_session(&base_url, now));

        // Stale generation cannot repopulate after clear_web_session.
        let site = crate::SITES[0];
        let hash = token_hash("tok-test");
        let stale_gen = WEB_SESSION_GEN.load(Ordering::SeqCst);
        clear_web_session(site);
        store_web_session(
            site,
            hash,
            42,
            WebSession::new(vec![StoredCookie {
                name: "MoodleSession".into(),
                value: "stale".into(),
                domain: "courses.fit.hcmus.edu.vn".into(),
                host_only: true,
                path: "/".into(),
                secure: true,
                expires_at: None,
            }]),
            stale_gen,
        );
        assert!(cached_web_session(site, hash, 42).is_none());

        // draftfiles_delete_ok rejects JSON false and error objects.
        assert!(!draftfiles_delete_ok(&json!(false)));
        assert!(!draftfiles_delete_ok(&json!({"error": "missing"})));
        assert!(!draftfiles_delete_ok(&json!({})));
        assert!(draftfiles_delete_ok(&json!({"filepath": "/", "tree": []})));

        let site_url = "https://courses.fit.hcmus.edu.vn";
        assert!(
            check_web_save_response(site_url, 42, 303, Some("/mod/assign/view.php?id=42")).is_ok()
        );
        assert!(
            check_web_save_response(
                site_url,
                42,
                303,
                Some("https://courses.fit.hcmus.edu.vn/mod/assign/view.php?id=42&rownum=0")
            )
            .is_ok()
        );
        assert!(
            check_web_save_response(site_url, 42, 303, Some("/mod/assign/view.php?id=42&id=99"))
                .is_err()
        );
        assert!(check_web_save_response(site_url, 42, 200, None).is_err());
        assert!(
            check_web_save_response(
                site_url,
                42,
                303,
                Some("/mod/assign/view.php?id=42&action=editsubmission")
            )
            .is_err()
        );
        assert_eq!(
            check_web_save_response(site_url, 42, 303, Some("/login/index.php")),
            Err(CHANGED)
        );
        assert!(
            check_web_save_response(
                site_url,
                42,
                303,
                Some("https://evil.example/mod/assign/view.php?id=42")
            )
            .is_err()
        );
    }

    #[test]
    fn permissions_and_team_are_separate() {
        let mut a = json!({"id":8,"nosubmissions":0,"submissiondrafts":1,"teamsubmission":1,"requiresubmissionstatement":1,
      "submissionstatement":"<p>Cam kết</p>","configs":[{"subtype":"assignsubmission","plugin":"onlinetext","name":"enabled","value":"1"}],
      "duedate":1,"cutoffdate":0,"allowsubmissionsfromdate":0});
        let mut info = json!({"userid":15,"functions":[{"name":SAVE},{"name":SUBMIT}]});
        let mut last = json!({"submissionsenabled":true,"canedit":true,"locked":false,"extensionduedate":4,"submission":{"userid":15,"attemptnumber":0,"status":"new","plugins":[{"type":"onlinetext","editorfields":[]}]}});
        let site = crate::SITES[0];
        assert!(parse(site, &a, &info, &last).is_err());
        last["submissiongroup"] = json!(36);
        last["teamsubmission"] = json!({"status":"draft","attemptnumber":1,"groupid":36,"plugins":[{"type":"onlinetext","editorfields":[{"text":"<p>Team</p>","format":1}]}]});
        let s = parse(site, &a, &info, &last).unwrap();
        assert_eq!(s.group, Some(36));
        assert!(s.edit);
        assert_eq!(s.due, 4);
        assert_eq!(s.text.as_deref(), Some("Team"));
        assert_eq!(s.statement.as_deref(), Some("Cam kết"));
        last["locked"] = json!(true);
        assert!(!parse(site, &a, &info, &last).unwrap().edit);
        last["locked"] = json!(false);
        info["functions"] = json!([]);
        assert!(!parse(site, &a, &info, &last).unwrap().edit);
        a["submissiondrafts"] = json!(0);
        assert!(parse(site, &a, &info, &last).is_err());
        a["submissiondrafts"] = json!(1);
        a["teamsubmission"] = json!(0);
        assert_eq!(parse(site, &a, &info, &last).unwrap().status, Status::Open);
    }
}
