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
    sync::Mutex,
    time::{Duration, SystemTime},
};

const SAVE: &str = "mod_assign_save_submission";
const SUBMIT: &str = "mod_assign_submit_for_grading";
const MAX_FORM_BYTES: u64 = 4 * 1024 * 1024;
#[cfg(lumus_mobile)]
use std::time::Instant;
#[cfg(not(lumus_mobile))]
#[path = "web_store.rs"]
mod web_store;
#[cfg(not(lumus_mobile))]
pub use web_store::keep_alive_web_sessions;
const NO: &str =
    "Bài chưa mở, đã khoá hoặc bạn không có quyền nộp. Hãy mở bài trên Courses để xem.";

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
struct StoredCookie {
    name: String,
    value: String,
    domain: String,
    host_only: bool,
    path: String,
    secure: bool,
    expires_at: Option<SystemTime>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
struct WebSession {
    cookies: Vec<StoredCookie>,
    allowed_host: String,
    verified_fp: Option<[u8; 32]>,
    sesskey: Option<String>,
    verified_at: SystemTime,
    last_touch: Option<SystemTime>,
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
    fn new(cookies: Vec<StoredCookie>, allowed_host: String) -> Self {
        Self {
            cookies,
            allowed_host: allowed_host.to_ascii_lowercase(),
            verified_fp: None,
            sesskey: None,
            verified_at: SystemTime::now(),
            last_touch: None,
        }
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
        if !self.allowed_host.is_empty() && !host.eq_ignore_ascii_case(&self.allowed_host) {
            return Vec::new();
        }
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
        header_session_fingerprint(&self.cookie_header_for(url, now)).is_some()
    }
}

fn extract_single_moodle_session(cookie_header: &str) -> Option<(String, String)> {
    let mut found: Option<(String, String)> = None;
    for pair in cookie_header.split(';') {
        let Some((name, value)) = pair.split_once('=') else {
            continue;
        };
        let name = name.trim();
        let value = value.trim();
        if !name.starts_with("MoodleSession") {
            continue;
        }
        if value.is_empty() || found.is_some() {
            return None;
        }
        found = Some((name.to_owned(), value.to_owned()));
    }
    found
}

fn moodle_session_fingerprint(name: &str, value: &str) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(name.as_bytes());
    hasher.update(b"=");
    hasher.update(value.as_bytes());
    hasher.finalize().into()
}

fn header_session_fingerprint(cookie_header: &str) -> Option<[u8; 32]> {
    let (name, value) = extract_single_moodle_session(cookie_header)?;
    Some(moodle_session_fingerprint(&name, &value))
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum SessionHeaderChange {
    Unchanged,
    Deleted,
    Rotated(String, String),
}

fn response_moodle_session_change(
    headers: &HeaderMap,
    req_url: &Url,
    now: SystemTime,
) -> SessionHeaderChange {
    let Some(req_host) = req_url.host_str().map(str::to_ascii_lowercase) else {
        return SessionHeaderChange::Unchanged;
    };
    let fallback_path = default_cookie_path(req_url.path());
    let req_path = if req_url.path().is_empty() {
        "/"
    } else {
        req_url.path()
    };
    let mut outcome = SessionHeaderChange::Unchanged;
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
        if !name.starts_with("MoodleSession") {
            continue;
        }
        let value = value.trim();
        let mut domain = req_host.clone();
        let mut host_only = true;
        let mut path = fallback_path.clone();
        let mut max_age: Option<i64> = None;
        let mut expires: Option<SystemTime> = None;
        let mut invalid_domain = false;
        for attr in parts {
            let attr = attr.trim();
            let Some((k, v)) = attr.split_once('=') else {
                continue;
            };
            let val = v.trim();
            match k.trim().to_ascii_lowercase().as_str() {
                "domain" => {
                    let cleaned = val.trim_start_matches('.').to_ascii_lowercase();
                    if cleaned.is_empty() || !domain_matches(&req_host, &cleaned, false) {
                        invalid_domain = true;
                    } else {
                        domain = cleaned;
                        host_only = false;
                    }
                }
                "path" if val.starts_with('/') => path = val.to_owned(),
                "max-age" => {
                    if let Ok(secs) = val.parse::<i64>() {
                        max_age = Some(secs);
                    }
                }
                "expires" => expires = parse_http_date(val),
                _ => {}
            }
        }
        if invalid_domain
            || !domain_matches(&req_host, &domain, host_only)
            || !path_matches(req_path, &path)
        {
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
        let deleted = expires_at.is_some_and(|exp| exp <= now)
            || value.is_empty()
            || value.eq_ignore_ascii_case("deleted");
        let next = if deleted {
            SessionHeaderChange::Deleted
        } else {
            SessionHeaderChange::Rotated(name.to_owned(), value.to_owned())
        };
        outcome = match (outcome, next) {
            (SessionHeaderChange::Unchanged, n) => n,
            (SessionHeaderChange::Rotated(n1, v1), SessionHeaderChange::Rotated(n2, v2))
                if n1 == n2 && v1 == v2 =>
            {
                SessionHeaderChange::Rotated(n1, v1)
            }
            _ => SessionHeaderChange::Deleted,
        };
    }
    outcome
}

#[cfg(any(not(lumus_mobile), test))]
struct CachedWebSession {
    site: Site,
    token_hash: [u8; 32],
    account: u64,
    revision: u64,
    session: WebSession,
}

#[cfg(lumus_mobile)]
const ANDROID_VERIFY_TTL: Duration = Duration::from_secs(5 * 60);

#[cfg(lumus_mobile)]
struct VerifiedAndroidSession {
    site: Site,
    token_hash: [u8; 32],
    account: u64,
    verified_fp: [u8; 32],
    host_gen: u64,
    verified_at: Instant,
}

struct WebSessionStore {
    gens: [u64; crate::SITES.len()],
    #[cfg(any(not(lumus_mobile), test))]
    next_rev: u64,
    #[cfg(any(not(lumus_mobile), test))]
    entries: Vec<CachedWebSession>,
    #[cfg(lumus_mobile)]
    android_verified: Vec<VerifiedAndroidSession>,
}

static WEB_SESSIONS: Mutex<WebSessionStore> = Mutex::new(WebSessionStore {
    gens: [0; crate::SITES.len()],
    #[cfg(any(not(lumus_mobile), test))]
    next_rev: 0,
    #[cfg(any(not(lumus_mobile), test))]
    entries: Vec::new(),
    #[cfg(lumus_mobile)]
    android_verified: Vec::new(),
});

fn site_index(site: Site) -> usize {
    crate::SITES.iter().position(|s| *s == site).unwrap_or(0)
}

fn site_gen(site: Site) -> u64 {
    let store = WEB_SESSIONS.lock().unwrap_or_else(|e| e.into_inner());
    store.gens[site_index(site)]
}

fn token_hash(token: &str) -> [u8; 32] {
    Sha256::digest(token.as_bytes()).into()
}

// The caller holds the credential lock when clearing persistent state.
pub fn clear_web_session(site: Site) -> Result<()> {
    invalidate_web_cache(site);
    #[cfg(not(lumus_mobile))]
    if crate::SITES.contains(&site) {
        return web_store::remove(site);
    }
    Ok(())
}

pub fn invalidate_web_cache(site: Site) {
    let mut store = WEB_SESSIONS.lock().unwrap_or_else(|e| e.into_inner());
    let idx = site_index(site);
    store.gens[idx] = store.gens[idx].wrapping_add(1);
    #[cfg(any(not(lumus_mobile), test))]
    store.entries.retain(|entry| entry.site != site);
    #[cfg(lumus_mobile)]
    store.android_verified.retain(|entry| entry.site != site);
}

#[cfg(lumus_mobile)]
pub fn clear_all_web_sessions() {
    let mut store = WEB_SESSIONS.lock().unwrap_or_else(|e| e.into_inner());
    for g in &mut store.gens {
        *g = g.wrapping_add(1);
    }
    #[cfg(test)]
    store.entries.clear();
    store.android_verified.clear();
}

#[cfg(any(not(lumus_mobile), test))]
fn cached_web_session(site: Site, hash: [u8; 32], account: u64) -> Option<(WebSession, u64, u64)> {
    #[cfg(not(lumus_mobile))]
    let _lock = web_store::guard(site, hash).ok()?;
    let store = WEB_SESSIONS.lock().unwrap_or_else(|e| e.into_inner());
    #[cfg(not(lumus_mobile))]
    let store = {
        let mut store = store;
        web_store::hydrate(&mut store, site, hash, Some(account))?;
        store
    };
    let session_gen = store.gens[site_index(site)];
    store
        .entries
        .iter()
        .find(|entry| entry.site == site && entry.token_hash == hash && entry.account == account)
        .map(|entry| (entry.session.clone(), session_gen, entry.revision))
}

#[cfg(any(not(lumus_mobile), test))]
fn store_new_web_session(
    site: Site,
    hash: [u8; 32],
    account: u64,
    session: WebSession,
    expected_gen: u64,
) -> bool {
    #[cfg(not(lumus_mobile))]
    let Ok(_lock) = web_store::guard(site, hash) else {
        return false;
    };
    let mut store = WEB_SESSIONS.lock().unwrap_or_else(|e| e.into_inner());
    let idx = site_index(site);
    if store.gens[idx] != expected_gen {
        return false;
    }
    store.gens[idx] = store.gens[idx].wrapping_add(1);
    store.next_rev = store.next_rev.wrapping_add(1);
    let rev = store.next_rev;
    store.entries.retain(|entry| entry.site != site);
    #[cfg(not(lumus_mobile))]
    web_store::persist(site, hash, account, &session);
    store.entries.push(CachedWebSession {
        site,
        token_hash: hash,
        account,
        revision: rev,
        session,
    });
    true
}

#[cfg(any(not(lumus_mobile), test))]
fn refresh_web_session(
    site: Site,
    hash: [u8; 32],
    account: u64,
    mut session: WebSession,
    expected_gen: u64,
    expected_rev: u64,
) -> bool {
    #[cfg(not(lumus_mobile))]
    let Ok(_lock) = web_store::guard(site, hash) else {
        return false;
    };
    let mut store = WEB_SESSIONS.lock().unwrap_or_else(|e| e.into_inner());
    let idx = site_index(site);
    if store.gens[idx] != expected_gen {
        return false;
    }
    let next_rev = store.next_rev.wrapping_add(1);
    if let Some(entry) = store.entries.iter_mut().find(|entry| {
        entry.site == site
            && entry.token_hash == hash
            && entry.account == account
            && entry.revision == expected_rev
    }) {
        // A form read can predate a concurrent keep-alive reservation.
        session.last_touch = entry.session.last_touch;
        #[cfg(not(lumus_mobile))]
        web_store::persist(site, hash, account, &session);
        entry.session = session;
        entry.revision = next_rev;
        store.next_rev = next_rev;
        true
    } else {
        false
    }
}

fn evict_web_session(
    site: Site,
    hash: [u8; 32],
    account: u64,
    expected_gen: u64,
    expected_rev: Option<u64>,
) {
    #[cfg(not(lumus_mobile))]
    let Ok(_lock) = web_store::guard(site, hash) else {
        return;
    };
    let mut store = WEB_SESSIONS.lock().unwrap_or_else(|e| e.into_inner());
    let idx = site_index(site);
    if store.gens[idx] != expected_gen {
        return;
    }
    #[cfg(any(not(lumus_mobile), test))]
    if let Some(rev) = expected_rev {
        let matches = store.entries.iter().any(|entry| {
            entry.site == site
                && entry.token_hash == hash
                && entry.account == account
                && entry.revision == rev
        });
        if !matches {
            return;
        }
    }
    #[cfg(all(lumus_mobile, not(test)))]
    let _ = expected_rev;
    #[cfg(not(lumus_mobile))]
    let _ = web_store::remove(site);
    store.gens[idx] = store.gens[idx].wrapping_add(1);
    #[cfg(any(not(lumus_mobile), test))]
    store.entries.retain(|entry| {
        !(entry.site == site && entry.token_hash == hash && entry.account == account)
    });
    #[cfg(lumus_mobile)]
    store.android_verified.retain(|entry| {
        !(entry.site == site && entry.token_hash == hash && entry.account == account)
    });
}

#[cfg(lumus_mobile)]
fn android_session_verified(
    site: Site,
    hash: [u8; 32],
    account: u64,
    cookie_fp: [u8; 32],
    host_gen: u64,
) -> Option<u64> {
    let mut store = WEB_SESSIONS.lock().unwrap_or_else(|e| e.into_inner());
    store
        .android_verified
        .retain(|e| e.verified_at.elapsed() < ANDROID_VERIFY_TTL);
    let session_gen = store.gens[site_index(site)];
    store
        .android_verified
        .iter()
        .any(|e| {
            e.site == site
                && e.token_hash == hash
                && e.account == account
                && e.verified_fp == cookie_fp
                && e.host_gen == host_gen
        })
        .then_some(session_gen)
}

#[cfg(lumus_mobile)]
fn mark_android_session_verified(
    site: Site,
    hash: [u8; 32],
    account: u64,
    verified_fp: [u8; 32],
    host_gen: u64,
    expected_gen: u64,
) -> bool {
    let mut store = WEB_SESSIONS.lock().unwrap_or_else(|e| e.into_inner());
    let idx = site_index(site);
    if store.gens[idx] != expected_gen {
        return false;
    }
    store.android_verified.retain(|e| {
        !(e.site == site && e.token_hash == hash && e.account == account)
            && e.verified_at.elapsed() < ANDROID_VERIFY_TTL
    });
    store.android_verified.push(VerifiedAndroidSession {
        site,
        token_hash: hash,
        account,
        verified_fp,
        host_gen,
        verified_at: Instant::now(),
    });
    true
}

#[cfg(lumus_mobile)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WebLoginStatus {
    Verified,
    WrongAccount,
    NeedsLogin,
    Failed,
}

enum WebCookies {
    #[cfg(any(not(lumus_mobile), test))]
    Jar(WebSession),
    #[cfg(lumus_mobile)]
    Android {
        host_gen: u64,
        verified_fp: Option<[u8; 32]>,
        mutated_stale: bool,
    },
}

impl WebCookies {
    fn header_for_verified(&self, url: &Url, now: SystemTime) -> Option<(String, [u8; 32])> {
        match self {
            #[cfg(any(not(lumus_mobile), test))]
            Self::Jar(jar) => {
                let hdr = jar.cookie_header_for(url, now);
                let fp = header_session_fingerprint(&hdr)?;
                if jar.verified_fp.is_some_and(|expected| expected != fp) {
                    return None;
                }
                Some((hdr, fp))
            }
            #[cfg(lumus_mobile)]
            Self::Android {
                host_gen,
                verified_fp,
                mutated_stale,
            } => {
                let _ = now;
                if *mutated_stale {
                    return None;
                }
                let snap = crate::platform::web_cookies_snapshot(url.as_str());
                if snap.generation != *host_gen {
                    return None;
                }
                let hdr = snap.cookies?;
                let fp = header_session_fingerprint(&hdr)?;
                if verified_fp.is_some_and(|expected| expected != fp) {
                    return None;
                }
                Some((hdr, fp))
            }
        }
    }
    fn has_any_moodle_session(hdr: &str) -> bool {
        hdr.split(';').any(|p| {
            p.split_once('=')
                .is_some_and(|(k, _)| k.trim().starts_with("MoodleSession"))
        })
    }
    fn draft_matches_fp(&self, url: &Url, now: SystemTime, expected: [u8; 32]) -> bool {
        match self {
            #[cfg(any(not(lumus_mobile), test))]
            Self::Jar(jar) => {
                let hdr = jar.cookie_header_for(url, now);
                !Self::has_any_moodle_session(&hdr)
                    || header_session_fingerprint(&hdr) == Some(expected)
            }
            #[cfg(lumus_mobile)]
            Self::Android {
                host_gen,
                mutated_stale,
                ..
            } => {
                let _ = now;
                if *mutated_stale {
                    return false;
                }
                let snap = crate::platform::web_cookies_snapshot(url.as_str());
                if snap.generation != *host_gen {
                    return false;
                }
                let Some(hdr) = snap.cookies else {
                    return true;
                };
                !Self::has_any_moodle_session(&hdr)
                    || header_session_fingerprint(&hdr) == Some(expected)
            }
        }
    }
    fn set_verified_fp(&mut self, fp: [u8; 32]) {
        match self {
            #[cfg(any(not(lumus_mobile), test))]
            Self::Jar(jar) => jar.verified_fp = Some(fp),
            #[cfg(lumus_mobile)]
            Self::Android { verified_fp, .. } => *verified_fp = Some(fp),
        }
    }
    fn apply_headers(&mut self, headers: &HeaderMap, req_url: &Url, now: SystemTime) -> bool {
        match self {
            #[cfg(any(not(lumus_mobile), test))]
            Self::Jar(jar) => {
                jar.apply_headers(headers, req_url, now);
                true
            }
            #[cfg(lumus_mobile)]
            Self::Android {
                host_gen,
                mutated_stale,
                ..
            } => {
                let _ = now;
                for raw in headers
                    .get_all(SET_COOKIE)
                    .iter()
                    .filter_map(|v| v.to_str().ok())
                {
                    if !crate::platform::set_web_cookie_if(req_url.as_str(), raw, *host_gen) {
                        *mutated_stale = true;
                        return false;
                    }
                }
                true
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WebIdentity {
    Verified,
    WrongAccount,
    NeedsLogin,
    Fallback,
}

fn parse_moodle_cfg(html: &str, site_url: &str) -> Option<(String, Option<u64>)> {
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
        if tag_name_eq(after, "script")
            && let Some(open_end) = find_tag_end(after)
        {
            let body_start = start + 1 + open_end + 1;
            let body_tail = &html[body_start..];
            let (body, next_pos) = match find_script_close(body_tail, "script") {
                Some((close_rel, close_end)) => (&body_tail[..close_rel], body_start + close_end),
                None => (body_tail, html.len()),
            };
            if let Some(parsed) = extract_moodle_cfg_object(body, site_url) {
                return Some(parsed);
            }
            pos = next_pos;
            continue;
        }
        if let Some(open_end) = find_tag_end(after) {
            pos = start + 1 + open_end + 1;
        } else {
            pos = start + 1;
        }
    }
    None
}

fn extract_moodle_cfg_object(script: &str, site_url: &str) -> Option<(String, Option<u64>)> {
    let mut search = 0;
    while let Some(rel) = script[search..].find("M.cfg") {
        let idx = search + rel;
        search = idx + 5;
        if idx > 0 {
            let prev = script.as_bytes()[idx - 1];
            if prev.is_ascii_alphanumeric() || prev == b'_' || prev == b'$' {
                continue;
            }
        }
        let rest = script[idx + 5..].trim_start();
        let Some(rest) = rest.strip_prefix('=') else {
            continue;
        };
        let rest = rest.trim_start();
        if !rest.starts_with('{') {
            continue;
        }
        let mut depth = 0usize;
        let mut in_str = false;
        let mut escaped = false;
        let mut end = None;
        for (i, ch) in rest.char_indices() {
            if in_str {
                if escaped {
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == '"' {
                    in_str = false;
                }
            } else {
                match ch {
                    '"' => in_str = true,
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            end = Some(i + 1);
                            break;
                        }
                    }
                    _ => {}
                }
            }
        }
        let Some(obj_end) = end else { continue };
        let Ok(val) = serde_json::from_str::<Value>(&rest[..obj_end]) else {
            continue;
        };
        let Some(wwwroot) = val["wwwroot"].as_str().map(|s| s.trim_end_matches('/')) else {
            continue;
        };
        if wwwroot != site_url.trim_end_matches('/') {
            continue;
        }
        let Some(sesskey) = val["sesskey"].as_str().filter(|s| !s.is_empty()) else {
            continue;
        };
        let sesskey = sesskey.to_owned();
        let uid = match val.get("userId") {
            Some(Value::Number(n)) => n.as_u64(),
            Some(Value::String(s)) => s.trim().parse::<u64>().ok(),
            _ => None,
        };
        return Some((sesskey, uid));
    }
    None
}

#[derive(Debug, PartialEq, Eq)]
enum DashboardRedirect {
    Follow(Url),
    Login,
    Reject,
}

fn safe_dashboard_redirect(site_url: &str, current: &Url, location: &str) -> DashboardRedirect {
    let Ok(next) = current.join(location) else {
        return DashboardRedirect::Reject;
    };
    if next.origin().ascii_serialization() != site_url
        || !next.username().is_empty()
        || next.password().is_some()
    {
        return DashboardRedirect::Reject;
    }
    if next.path().contains("/login/") {
        DashboardRedirect::Login
    } else if matches!(
        next.path(),
        "/my" | "/my/" | "/my/index.php" | "/my/courses.php"
    ) {
        DashboardRedirect::Follow(next)
    } else {
        DashboardRedirect::Reject
    }
}

fn probe_session_user_ajax(
    client: &Client,
    site: Site,
    referer: &Url,
    sesskey: &str,
    expected_account: u64,
    active_fp: [u8; 32],
    cookies: &mut WebCookies,
) -> (WebIdentity, Option<[u8; 32]>) {
    let Ok(mut ajax_url) = Url::parse(&format!("{}/lib/ajax/service.php", site.url)) else {
        return (WebIdentity::Fallback, None);
    };
    ajax_url
        .query_pairs_mut()
        .append_pair("sesskey", sesskey)
        .append_pair("info", "core_session_time_remaining");
    let now = SystemTime::now();
    let Some((ajax_cookie, ajax_fp)) = cookies.header_for_verified(&ajax_url, now) else {
        return (WebIdentity::NeedsLogin, None);
    };
    if ajax_fp != active_fp {
        return (WebIdentity::NeedsLogin, None);
    }
    let body = serde_json::json!([{
        "index": 0,
        "methodname": "core_session_time_remaining",
        "args": {}
    }]);
    let Ok(resp) = client
        .post(ajax_url.clone())
        .header(COOKIE, ajax_cookie)
        .header(REFERER, referer.as_str())
        .json(&body)
        .send()
    else {
        return (WebIdentity::Fallback, None);
    };
    let change = response_moodle_session_change(resp.headers(), &ajax_url, now);
    if !cookies.apply_headers(resp.headers(), &ajax_url, now) {
        return (WebIdentity::NeedsLogin, None);
    }
    if !resp.status().is_success() {
        return (WebIdentity::Fallback, None);
    }
    let next_fp = match change {
        SessionHeaderChange::Unchanged => active_fp,
        SessionHeaderChange::Deleted => return (WebIdentity::NeedsLogin, None),
        SessionHeaderChange::Rotated(_, _) => return (WebIdentity::NeedsLogin, None),
    };
    let Ok(json) = resp.json::<Value>() else {
        return (WebIdentity::Fallback, None);
    };
    let Some(entry) = json.as_array().and_then(|arr| arr.first()) else {
        return (WebIdentity::Fallback, None);
    };
    if entry["error"].as_bool() != Some(false) {
        return (WebIdentity::NeedsLogin, None);
    }
    let Some(uid) = entry["data"]["userid"]
        .as_u64()
        .or_else(|| entry["data"]["userid"].as_str()?.trim().parse().ok())
    else {
        return (WebIdentity::Fallback, None);
    };
    match uid {
        0 | 1 => (WebIdentity::NeedsLogin, None),
        u if u == expected_account => (WebIdentity::Verified, Some(next_fp)),
        _ => (WebIdentity::WrongAccount, None),
    }
}

fn verify_web_session_user(
    client: &Client,
    site: Site,
    expected_account: u64,
    cookies: &mut WebCookies,
) -> (WebIdentity, Option<[u8; 32]>) {
    let Ok(mut current_url) = Url::parse(&format!("{}/my/index.php", site.url)) else {
        return (WebIdentity::Fallback, None);
    };
    let Ok(view_url) = Url::parse(&format!("{}/mod/assign/view.php", site.url)) else {
        return (WebIdentity::Fallback, None);
    };
    let Ok(draft_url) = Url::parse(&format!("{}/repository/draftfiles_ajax.php", site.url)) else {
        return (WebIdentity::Fallback, None);
    };
    let finalize = |cookies: &WebCookies, res: (WebIdentity, Option<[u8; 32]>)| {
        if let (WebIdentity::Verified, Some(vfp)) = res {
            let now = SystemTime::now();
            let view_ok = cookies
                .header_for_verified(&view_url, now)
                .is_some_and(|(_, fp)| fp == vfp);
            if !view_ok || !cookies.draft_matches_fp(&draft_url, now, vfp) {
                return (WebIdentity::NeedsLogin, None);
            }
        }
        res
    };
    let now = SystemTime::now();
    let Some((_, my_fp)) = cookies.header_for_verified(&current_url, now) else {
        return (WebIdentity::NeedsLogin, None);
    };
    let Some((_, view_fp)) = cookies.header_for_verified(&view_url, now) else {
        return (WebIdentity::NeedsLogin, None);
    };
    if my_fp != view_fp {
        return (WebIdentity::NeedsLogin, None);
    }
    let mut active_fp = my_fp;

    for _hop in 0..=2 {
        let now = SystemTime::now();
        let Some((cookie, sent_fp)) = cookies.header_for_verified(&current_url, now) else {
            return (WebIdentity::NeedsLogin, None);
        };
        if sent_fp != active_fp {
            return (WebIdentity::NeedsLogin, None);
        }
        let Ok(response) = client
            .get(current_url.clone())
            .header(COOKIE, cookie)
            .send()
        else {
            return (WebIdentity::Fallback, None);
        };
        let change = response_moodle_session_change(response.headers(), &current_url, now);
        if !cookies.apply_headers(response.headers(), &current_url, now) {
            return (WebIdentity::NeedsLogin, None);
        }
        let status = response.status();
        let rotated_fp = match change {
            SessionHeaderChange::Unchanged => None,
            SessionHeaderChange::Deleted => return (WebIdentity::NeedsLogin, None),
            SessionHeaderChange::Rotated(name, val) => {
                let fp = moodle_session_fingerprint(&name, &val);
                cookies.set_verified_fp(fp);
                active_fp = fp;
                Some(fp)
            }
        };
        if matches!(status.as_u16(), 301 | 302 | 303 | 307 | 308) {
            let Some(loc) = response
                .headers()
                .get(LOCATION)
                .and_then(|v| v.to_str().ok())
            else {
                return (WebIdentity::Fallback, None);
            };
            return match safe_dashboard_redirect(site.url, &current_url, loc) {
                DashboardRedirect::Follow(next) => {
                    current_url = next;
                    continue;
                }
                DashboardRedirect::Login => (WebIdentity::NeedsLogin, None),
                DashboardRedirect::Reject => (WebIdentity::Fallback, None),
            };
        }
        if !status.is_success() {
            return (WebIdentity::Fallback, None);
        }
        let mut bytes = Vec::new();
        if response
            .take(MAX_FORM_BYTES + 1)
            .read_to_end(&mut bytes)
            .is_err()
            || bytes.len() as u64 > MAX_FORM_BYTES
        {
            return (WebIdentity::Fallback, None);
        }
        let Ok(html) = String::from_utf8(bytes) else {
            return (WebIdentity::Fallback, None);
        };
        let Some((sesskey, cfg_uid)) = parse_moodle_cfg(&html, site.url) else {
            return (WebIdentity::Fallback, None);
        };
        #[cfg(not(lumus_mobile))]
        {
            let WebCookies::Jar(jar) = cookies;
            jar.sesskey = Some(sesskey.clone());
            jar.verified_at = SystemTime::now();
        }
        if rotated_fp.is_some() {
            // Re-verify using the rotated cookie before trusting its identity.
            let res = probe_session_user_ajax(
                client,
                site,
                &current_url,
                &sesskey,
                expected_account,
                active_fp,
                cookies,
            );
            return finalize(cookies, res);
        }
        if let Some(uid) = cfg_uid {
            let res = match uid {
                0 | 1 => (WebIdentity::NeedsLogin, None),
                u if u == expected_account => (WebIdentity::Verified, Some(active_fp)),
                _ => (WebIdentity::WrongAccount, None),
            };
            return finalize(cookies, res);
        }
        let res = probe_session_user_ajax(
            client,
            site,
            &current_url,
            &sesskey,
            expected_account,
            active_fp,
            cookies,
        );
        return finalize(cookies, res);
    }
    (WebIdentity::Fallback, None)
}

#[cfg(lumus_mobile)]
pub fn verify_android_web_session(site: Site, account: u64) -> WebLoginStatus {
    let Ok(token) = login::saved(site) else {
        return WebLoginStatus::Failed;
    };
    let Some(token) = token else {
        return WebLoginStatus::NeedsLogin;
    };
    let Ok(client) = crate::client() else {
        return WebLoginStatus::Failed;
    };
    let Ok(my_url) = Url::parse(&format!("{}/my/index.php", site.url)) else {
        return WebLoginStatus::Failed;
    };
    let snap = crate::platform::web_cookies_snapshot(my_url.as_str());
    let Some(raw) = snap.cookies else {
        return WebLoginStatus::NeedsLogin;
    };
    let Some(fp) = header_session_fingerprint(&raw) else {
        return WebLoginStatus::NeedsLogin;
    };
    let hash = token_hash(&token);
    let expected_gen = site_gen(site);
    let mut cookies = WebCookies::Android {
        host_gen: snap.generation,
        verified_fp: Some(fp),
        mutated_stale: false,
    };
    let (identity, verified_fp) = verify_web_session_user(&client, site, account, &mut cookies);
    match (identity, verified_fp) {
        (WebIdentity::Verified, Some(vfp)) => {
            if !mark_android_session_verified(
                site,
                hash,
                account,
                vfp,
                snap.generation,
                expected_gen,
            ) {
                WebLoginStatus::Failed
            } else {
                WebLoginStatus::Verified
            }
        }
        (WebIdentity::WrongAccount, _) => {
            evict_web_session(site, hash, account, expected_gen, None);
            WebLoginStatus::WrongAccount
        }
        (WebIdentity::NeedsLogin, _) => {
            evict_web_session(site, hash, account, expected_gen, None);
            WebLoginStatus::NeedsLogin
        }
        _ => WebLoginStatus::Failed,
    }
}

#[cfg(any(not(lumus_mobile), test))]
fn map_portal_error(stderr: &str) -> &'static str {
    const WEBKIT: &str = "Máy chưa cài thành phần trình duyệt (WebKitGTK 4.1) để mở cửa sổ đăng nhập Courses. Hãy dùng Mở trên trình duyệt.";
    const WEBVIEW2: &str = "Máy chưa có Microsoft Edge WebView2 Runtime để mở cửa sổ đăng nhập Courses. Hãy dùng Mở trên trình duyệt.";
    const TIMEOUT: &str = "Đã hết thời gian chờ đăng nhập phiên web Courses. Hãy thử lại.";
    const MISSING_SESSION: &str =
        "Courses chưa trả về cookie phiên đăng nhập. Hãy đăng nhập lại rồi thử lại.";
    const CLOSED: &str = "Cửa sổ đăng nhập Courses đã đóng trước khi hoàn tất.";

    let error = stderr.to_lowercase();
    if error.contains("timed out") {
        TIMEOUT
    } else if error.contains("missing-session") {
        MISSING_SESSION
    } else if cfg!(windows) && error.contains("webview2-missing") {
        WEBVIEW2
    } else if cfg!(target_os = "linux") && error.contains("webkit") {
        WEBKIT
    } else {
        CLOSED
    }
}

#[cfg(not(lumus_mobile))]
pub fn web_login(site: Site, account: u64) -> Result<()> {
    const MISSING: &str =
        "Chưa mở được cửa sổ đăng nhập Courses. Hãy dùng Mở trên trình duyệt để nộp.";
    const VERIFY_FAILED: &str = "Đã đăng nhập nhưng Lumus chưa xác minh được tài khoản trên Courses. Hãy thử lại hoặc mở trên trình duyệt.";
    const MISSING_SESSION: &str =
        "Courses chưa trả về cookie phiên đăng nhập. Hãy đăng nhập lại rồi thử lại.";
    const WRONG_ACCOUNT: &str = "Phiên web đang đăng nhập tài khoản khác với tài khoản trong Lumus. Hãy thử lại và đăng nhập đúng tài khoản.";

    let token = login::saved(site)?.ok_or(crate::INVALID_TOKEN)?;
    let expected_gen = site_gen(site);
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
        return Err(map_portal_error(&String::from_utf8_lossy(&stderr)));
    }
    if stdout.len() as u64 > LIMIT {
        return Err(MISSING);
    }
    let view_url = Url::parse(&format!("{}/mod/assign/view.php", site.url)).map_err(|_| INVALID)?;
    let draft_url =
        Url::parse(&format!("{}/repository/draftfiles_ajax.php", site.url)).map_err(|_| INVALID)?;
    let jar = parse_exported_cookies(&stdout, &view_url)?;
    let now = SystemTime::now();
    if !jar.has_moodle_session(&view_url, now) {
        return Err(MISSING_SESSION);
    }
    let hash = token_hash(&token);
    let mut cookies = WebCookies::Jar(jar);
    let (identity, verified_fp) =
        verify_web_session_user(&crate::client()?, site, account, &mut cookies);
    let vfp = match (identity, verified_fp) {
        (WebIdentity::Verified, Some(fp)) => fp,
        (WebIdentity::WrongAccount, _) => {
            evict_web_session(site, hash, account, expected_gen, None);
            return Err(WRONG_ACCOUNT);
        }
        (WebIdentity::NeedsLogin, _) => {
            evict_web_session(site, hash, account, expected_gen, None);
            return Err(MISSING_SESSION);
        }
        _ => return Err(VERIFY_FAILED),
    };
    let WebCookies::Jar(mut jar) = cookies;
    jar.verified_fp = Some(vfp);
    let now = SystemTime::now();
    let view_fp = header_session_fingerprint(&jar.cookie_header_for(&view_url, now));
    let draft_fp = header_session_fingerprint(&jar.cookie_header_for(&draft_url, now));
    if view_fp != Some(vfp) || draft_fp.is_some_and(|fp| fp != vfp) {
        return Err(MISSING_SESSION);
    }
    if login::saved(site)?.as_ref() != Some(&token) {
        return Err(CHANGED);
    }
    if !store_new_web_session(site, hash, account, jar, expected_gen) {
        return Err(CHANGED);
    }
    Ok(())
}

#[cfg(any(not(lumus_mobile), test))]
fn parse_exported_cookies(bytes: &[u8], site_url: &Url) -> Result<WebSession> {
    let raw: Vec<Value> = serde_json::from_slice(bytes).map_err(|_| INVALID)?;
    let host_lower = site_url.host_str().ok_or(INVALID)?.to_ascii_lowercase();
    let now = SystemTime::now();
    let mut cookies = Vec::new();
    for item in raw {
        let Some(name) = item["name"].as_str().filter(|s| !s.is_empty()) else {
            continue;
        };
        let Some(value) = item["value"].as_str().filter(|s| !s.is_empty()) else {
            continue;
        };
        // cookie::Cookie::domain() strips any leading dot, so accept matching parent domains
        // and confine the resulting WebSession strictly to `host_lower`.
        let (domain, host_only) = match item["domain"].as_str().filter(|s| !s.is_empty()) {
            Some(dom) => {
                let starts_dot = dom.starts_with('.');
                let cleaned = dom.trim_start_matches('.').to_ascii_lowercase();
                if !domain_matches(&host_lower, &cleaned, false) {
                    continue;
                }
                let host_only = cleaned == host_lower && !starts_dot;
                (cleaned, host_only)
            }
            None => (host_lower.clone(), true),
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
    Ok(WebSession::new(cookies, host_lower))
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

pub fn inspect(site: Site, id: u64, suggest: bool) -> Result<Snapshot> {
    let mut s = read(site, id)?;
    if suggest {
        groups::suggest(&mut s);
    }
    if s.web_form.is_some() && s.web_editable != Some(true)
        || s.web_form.is_none() && !s.edit && !s.submit
    {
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
    fn active_web_session(
        &self,
        account: u64,
        url: &Url,
    ) -> std::result::Result<(WebCookies, u64, Option<u64>), bool /* wrong_or_missing */> {
        let hash = token_hash(&self.token);
        let now = SystemTime::now();
        #[cfg(not(lumus_mobile))]
        {
            if let Some((jar, session_gen, rev)) = cached_web_session(self.site, hash, account) {
                let cookies = WebCookies::Jar(jar);
                if cookies.header_for_verified(url, now).is_some() {
                    return Ok((cookies, session_gen, Some(rev)));
                }
                evict_web_session(self.site, hash, account, session_gen, Some(rev));
            }
            Err(true)
        }
        #[cfg(lumus_mobile)]
        {
            let _ = url;
            let Ok(my_url) = Url::parse(&format!("{}/my/index.php", self.site.url)) else {
                return Err(false);
            };
            let snap = crate::platform::web_cookies_snapshot(my_url.as_str());
            let Some(initial_cookie) = snap.cookies else {
                return Err(true);
            };
            let Some(fp) = header_session_fingerprint(&initial_cookie) else {
                return Err(true);
            };
            if let Some(session_gen) =
                android_session_verified(self.site, hash, account, fp, snap.generation)
            {
                let cookies = WebCookies::Android {
                    host_gen: snap.generation,
                    verified_fp: Some(fp),
                    mutated_stale: false,
                };
                if cookies.header_for_verified(url, now).is_some() {
                    return Ok((cookies, session_gen, None));
                }
                evict_web_session(self.site, hash, account, session_gen, None);
                return Err(true);
            }
            let expected_gen = site_gen(self.site);
            let mut cookies = WebCookies::Android {
                host_gen: snap.generation,
                verified_fp: Some(fp),
                mutated_stale: false,
            };
            let (identity, verified_fp) =
                verify_web_session_user(&self.client, self.site, account, &mut cookies);
            match (identity, verified_fp) {
                (WebIdentity::Verified, Some(vfp)) => {
                    cookies.set_verified_fp(vfp);
                    if !mark_android_session_verified(
                        self.site,
                        hash,
                        account,
                        vfp,
                        snap.generation,
                        expected_gen,
                    ) {
                        return Err(false);
                    }
                    Ok((cookies, expected_gen, None))
                }
                (WebIdentity::WrongAccount | WebIdentity::NeedsLogin, _) => {
                    evict_web_session(self.site, hash, account, expected_gen, None);
                    Err(true)
                }
                _ => Err(false),
            }
        }
    }
    fn fetch_web_form(
        &self,
        account: u64,
        cmid: u64,
        fitnhom_mode: FitNhomMode,
        allow_text: bool,
        need_statement: bool,
        web: (WebCookies, u64, Option<u64>),
    ) -> std::result::Result<(WebPost, Option<FitNhom>), bool /* needs_web_login */> {
        let (mut cookies, expected_gen, expected_rev) = web;
        let hash = token_hash(&self.token);
        let raw_url = format!(
            "{}/mod/assign/view.php?id={cmid}&action=editsubmission",
            self.site.url
        );
        let Ok(url) = Url::parse(&raw_url) else {
            return Err(false);
        };
        let now = SystemTime::now();
        let Some((cookie, _sent_fp)) = cookies.header_for_verified(&url, now) else {
            evict_web_session(self.site, hash, account, expected_gen, expected_rev);
            return Err(true);
        };
        let Ok(response) = self.client.get(url.clone()).header(COOKIE, cookie).send() else {
            return Err(false);
        };
        let change = response_moodle_session_change(response.headers(), &url, now);
        if !cookies.apply_headers(response.headers(), &url, now) {
            evict_web_session(self.site, hash, account, expected_gen, expected_rev);
            return Err(true);
        }
        let status = response.status();
        if !matches!(change, SessionHeaderChange::Unchanged) {
            evict_web_session(self.site, hash, account, expected_gen, expected_rev);
            return Err(true);
        }
        if matches!(status.as_u16(), 301 | 302 | 303 | 307 | 308) {
            let to_login = response
                .headers()
                .get(LOCATION)
                .and_then(|v| v.to_str().ok())
                .and_then(|loc| url.join(loc).ok())
                .is_some_and(|next| {
                    next.origin().ascii_serialization() == self.site.url
                        && next.path().contains("/login/")
                });
            if to_login {
                evict_web_session(self.site, hash, account, expected_gen, expected_rev);
                return Err(true);
            }
            return Err(false);
        }
        if !status.is_success() {
            return Err(false);
        }
        if cookies.header_for_verified(&url, now).is_none() {
            evict_web_session(self.site, hash, account, expected_gen, expected_rev);
            return Err(true);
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
        match parse_web_form(
            self.site.url,
            cmid,
            account,
            &html,
            fitnhom_mode,
            allow_text,
            need_statement,
        ) {
            Ok(parsed) => {
                #[cfg(not(lumus_mobile))]
                if let Some(rev) = expected_rev {
                    let WebCookies::Jar(mut jar) = cookies;
                    jar.sesskey = Some(parsed.0.sesskey.clone());
                    let _ = refresh_web_session(self.site, hash, account, jar, expected_gen, rev);
                }
                Ok(parsed)
            }
            Err(FormError::WrongAccount) => {
                evict_web_session(self.site, hash, account, expected_gen, expected_rev);
                Err(true)
            }
            Err(FormError::Invalid) => Err(false),
        }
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
        let hash = token_hash(&self.token);
        let action_url = Url::parse(&fresh.action_url).map_err(|_| INVALID)?;
        let (mut cookies, expected_gen, expected_rev) = self
            .active_web_session(r.snap.account, &action_url)
            .map_err(|_| CHANGED)?;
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
                    let Some((hdr, _)) = cookies.header_for_verified(&delete_url, now) else {
                        evict_web_session(
                            self.site,
                            hash,
                            r.snap.account,
                            expected_gen,
                            expected_rev,
                        );
                        return Err(CHANGED);
                    };
                    let res = self
                        .client
                        .post(delete_url.clone())
                        .header(COOKIE, hdr)
                        .header(REFERER, &referer)
                        .form(&[
                            ("sesskey", fresh.sesskey.as_str()),
                            ("itemid", &form_item.to_string()),
                            ("filepath", "/"),
                            ("filename", name.as_str()),
                        ])
                        .send()
                        .map_err(|_| INVALID)?;
                    let change = response_moodle_session_change(res.headers(), &delete_url, now);
                    if !cookies.apply_headers(res.headers(), &delete_url, now)
                        || !matches!(change, SessionHeaderChange::Unchanged)
                        || cookies.header_for_verified(&delete_url, now).is_none()
                    {
                        evict_web_session(
                            self.site,
                            hash,
                            r.snap.account,
                            expected_gen,
                            expected_rev,
                        );
                        return Err(CHANGED);
                    }
                    let resp: Value = res
                        .error_for_status()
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
                let Some((hdr, _)) = cookies.header_for_verified(&list_url, now) else {
                    evict_web_session(self.site, hash, r.snap.account, expected_gen, expected_rev);
                    return Err(CHANGED);
                };
                let res = self
                    .client
                    .post(list_url.clone())
                    .header(COOKIE, hdr)
                    .header(REFERER, &referer)
                    .form(&[
                        ("sesskey", fresh.sesskey.as_str()),
                        ("itemid", &form_item.to_string()),
                        ("filepath", "/"),
                    ])
                    .send()
                    .map_err(|_| INVALID)?;
                let change = response_moodle_session_change(res.headers(), &list_url, now);
                if !cookies.apply_headers(res.headers(), &list_url, now)
                    || !matches!(change, SessionHeaderChange::Unchanged)
                    || cookies.header_for_verified(&list_url, now).is_none()
                {
                    evict_web_session(self.site, hash, r.snap.account, expected_gen, expected_rev);
                    return Err(CHANGED);
                }
                let listing: Value = res
                    .error_for_status()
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
        let Some((hdr, _)) = cookies.header_for_verified(&action_url, now) else {
            evict_web_session(self.site, hash, r.snap.account, expected_gen, expected_rev);
            return Err(CHANGED);
        };
        let response = self
            .client
            .post(action_url.clone())
            .header(COOKIE, hdr)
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
        let change = response_moodle_session_change(response.headers(), &action_url, now);
        let applied = cookies.apply_headers(response.headers(), &action_url, now);
        let result =
            check_web_save_response(self.site.url, fresh.cmid, status, location.as_deref());
        if applied
            && result != Err(CHANGED)
            && matches!(change, SessionHeaderChange::Unchanged)
            && cookies.header_for_verified(&action_url, now).is_some()
        {
            #[cfg(not(lumus_mobile))]
            if let Some(rev) = expected_rev {
                let WebCookies::Jar(jar) = cookies;
                let _ =
                    refresh_web_session(self.site, hash, r.snap.account, jar, expected_gen, rev);
            }
        } else {
            evict_web_session(self.site, hash, r.snap.account, expected_gen, expected_rev);
        }
        result
    }
    fn write(&self, method: &str, fields: &[(&str, String)]) -> Result<()> {
        if !self.token_valid() {
            return Err(CHANGED);
        }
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

fn find_rawtext_close(body: &str, tag: &str) -> Option<(usize, usize)> {
    let mut pos = 0;
    while let Some(rel) = body[pos..].find("</") {
        let start = pos + rel;
        let after = &body[start + 2..];
        if tag_name_eq(after, tag)
            && let Some(end) = after.find('>')
        {
            return Some((start, start + 2 + end + 1));
        }
        pos = start + 2;
    }
    None
}

fn find_script_close(body: &str, tag: &str) -> Option<(usize, usize)> {
    find_rawtext_close(body, tag)
}

fn skip_rawtext(s: &str, tag: &str) -> usize {
    let open_end = find_tag_end(s).map_or(s.len(), |i| i + 1);
    let body = &s[open_end..];
    find_rawtext_close(body, tag).map_or(s.len(), |(_, end)| open_end + end)
}

fn skip_template(s: &str) -> usize {
    let open_end = find_tag_end(s).map_or(s.len(), |i| i + 1);
    let mut pos = open_end;
    let mut depth = 1usize;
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
        let raw_tag = if tag_name_eq(after, "script") {
            Some("script")
        } else if tag_name_eq(after, "style") {
            Some("style")
        } else if tag_name_eq(after, "textarea") {
            Some("textarea")
        } else {
            None
        };
        if let Some(tag) = raw_tag {
            pos = start + 1 + skip_rawtext(after, tag);
            continue;
        }
        if tag_name_eq(after, "template")
            && let Some(end) = find_tag_end(after)
        {
            depth += 1;
            pos = start + 1 + end + 1;
            continue;
        }
        if let Some(closing) = after.strip_prefix('/')
            && tag_name_eq(closing, "template")
            && let Some(end) = closing.find('>')
        {
            depth -= 1;
            pos = start + 2 + end + 1;
            if depth == 0 {
                return pos;
            }
            continue;
        }
        if let Some(end) = find_tag_end(after) {
            pos = start + 1 + end + 1;
        } else {
            pos = start + 1;
        }
    }
    s.len()
}

fn find_option_end(body: &str) -> (usize, usize) {
    let mut pos = 0;
    while let Some(rel) = body[pos..].find('<') {
        let start = pos + rel;
        let after = &body[start + 1..];
        if let Some(after_comment) = after.strip_prefix("!--") {
            pos = start
                + 4
                + after_comment
                    .find("-->")
                    .map_or(after_comment.len(), |i| i + 3);
            continue;
        }
        if let Some(closing) = after.strip_prefix('/') {
            if tag_name_eq(closing, "option")
                && let Some(end) = closing.find('>')
            {
                return (start, start + 2 + end + 1);
            }
            if tag_name_eq(closing, "optgroup") || tag_name_eq(closing, "select") {
                return (start, start);
            }
        } else if tag_name_eq(after, "option") || tag_name_eq(after, "optgroup") {
            return (start, start);
        }
        if let Some(end) = find_tag_end(after) {
            pos = start + 1 + end + 1;
        } else {
            pos = start + 1;
        }
    }
    (body.len(), body.len())
}

fn find_closing_tag(s: &str, name: &str) -> Option<(usize, usize)> {
    let skip_raw = !name.eq_ignore_ascii_case("script")
        && !name.eq_ignore_ascii_case("style")
        && !name.eq_ignore_ascii_case("textarea")
        && !name.eq_ignore_ascii_case("template");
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
        if skip_raw {
            if tag_name_eq(after, "template") {
                pos = start + 1 + skip_template(after);
                continue;
            }
            let raw_tag = if tag_name_eq(after, "script") {
                Some("script")
            } else if tag_name_eq(after, "style") {
                Some("style")
            } else if tag_name_eq(after, "textarea") {
                Some("textarea")
            } else {
                None
            };
            if let Some(tag) = raw_tag {
                pos = start + 1 + skip_rawtext(after, tag);
                continue;
            }
        }
        if let Some(closing) = after.strip_prefix('/')
            && tag_name_eq(closing, name)
            && let Some(end) = closing.find('>')
        {
            return Some((start, start + 2 + end + 1));
        }
        if let Some(open_end) = find_tag_end(after) {
            pos = start + 1 + open_end + 1;
        } else {
            pos = start + 1;
        }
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
        if tag_name_eq(after, "template") {
            pos = start + 1 + skip_template(after);
            continue;
        }
        let raw_tag = if tag_name_eq(after, "script") {
            Some("script")
        } else if tag_name_eq(after, "style") {
            Some("style")
        } else if tag_name_eq(after, "textarea") {
            Some("textarea")
        } else {
            None
        };
        if let Some(tag) = raw_tag {
            pos = start + 1 + skip_rawtext(after, tag);
            continue;
        }
        if tag_name_eq(after, "input")
            && let Some(open_end) = find_tag_end(after)
        {
            let attrs = parse_attrs(&after[5..open_end]);
            let input_type = attr_val(&attrs, "type")
                .unwrap_or("text")
                .to_ascii_lowercase();
            if input_type == "hidden"
                && attr_val(&attrs, "name") == Some("_qf__mod_assign_submission_form")
                && attr_val(&attrs, "value") == Some("1")
                && !has_attr(&attrs, "disabled")
            {
                return true;
            }
            pos = start + 1 + open_end + 1;
            continue;
        }
        if let Some(open_end) = find_tag_end(after) {
            pos = start + 1 + open_end + 1;
        } else {
            pos = start + 1;
        }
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
        if tag_name_eq(after, "template") {
            pos = start + 1 + skip_template(after);
            continue;
        }
        let raw_tag = if tag_name_eq(after, "script") {
            Some("script")
        } else if tag_name_eq(after, "style") {
            Some("style")
        } else if tag_name_eq(after, "textarea") {
            Some("textarea")
        } else {
            None
        };
        if let Some(tag) = raw_tag {
            pos = start + 1 + skip_rawtext(after, tag);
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
        if let Some(open_end) = find_tag_end(after) {
            pos = start + 1 + open_end + 1;
        } else {
            pos = start + 1;
        }
    }
    Err(INVALID)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FormError {
    WrongAccount,
    Invalid,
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

fn set_unique_u64(slot: &mut Option<u64>, val: &str) -> Result<()> {
    let parsed = val.trim().parse::<u64>().map_err(|_| INVALID)?;
    if let Some(existing) = *slot
        && existing != parsed
    {
        return Err(INVALID);
    }
    *slot = Some(parsed);
    Ok(())
}

fn parse_select_options(inner: &str, account: u64) -> Result<(Vec<FitNhomMember>, Vec<u64>)> {
    let mut options: Vec<FitNhomMember> = Vec::new();
    let mut selected = Vec::new();
    let mut disabled_optgroup = false;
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
        if tag_name_eq(after, "template") {
            pos = start + 1 + skip_template(after);
            continue;
        }
        if tag_name_eq(after, "script") {
            pos = start + 1 + skip_rawtext(after, "script");
            continue;
        }
        if tag_name_eq(after, "optgroup")
            && let Some(open_end) = find_tag_end(after)
        {
            let attrs = parse_attrs(&after[8..open_end]);
            disabled_optgroup = has_attr(&attrs, "disabled");
            pos = start + 1 + open_end + 1;
            continue;
        }
        if let Some(closing) = after.strip_prefix('/')
            && tag_name_eq(closing, "optgroup")
            && let Some(end) = closing.find('>')
        {
            disabled_optgroup = false;
            pos = start + 2 + end + 1;
            continue;
        }
        if tag_name_eq(after, "option")
            && let Some(open_end) = find_tag_end(after)
        {
            let attrs = parse_attrs(&after[6..open_end]);
            let body_start = start + 1 + open_end + 1;
            let body = &inner[body_start..];
            let (close_rel, close_end) = find_option_end(body);
            let is_disabled = disabled_optgroup || has_attr(&attrs, "disabled");
            let is_selected = has_attr(&attrs, "selected");
            let parsed_id = attr_val(&attrs, "value")
                .and_then(|v| v.trim().parse::<u64>().ok())
                .filter(|&id| id > 0);
            if is_selected && (is_disabled || parsed_id.is_none() || parsed_id == Some(account)) {
                return Err(INVALID);
            }
            if !is_disabled && let Some(id) = parsed_id.filter(|&id| id != account) {
                let label = html_text(&body[..close_rel]).trim().to_owned();
                if let Some(existing) = options.iter().find(|m| m.id == id) {
                    if existing.label != label {
                        return Err(INVALID);
                    }
                } else {
                    options.push(FitNhomMember { id, label });
                }
                if is_selected && !selected.contains(&id) {
                    selected.push(id);
                }
            }
            pos = body_start + close_end;
            continue;
        }
        if let Some(open_end) = find_tag_end(after) {
            pos = start + 1 + open_end + 1;
        } else {
            pos = start + 1;
        }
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
) -> std::result::Result<(WebPost, Option<FitNhom>), FormError> {
    let invalid = |_| FormError::Invalid;
    let (form_attrs, inner) = find_submission_form(html).map_err(invalid)?;
    let raw_action = attr_val(&form_attrs, "action").unwrap_or("");
    let base =
        Url::parse(&format!("{site_url}/mod/assign/view.php")).map_err(|_| FormError::Invalid)?;
    let action_url = if raw_action.is_empty() {
        base
    } else {
        base.join(raw_action).map_err(|_| FormError::Invalid)?
    };
    if action_url.origin().ascii_serialization() != site_url
        || !action_url.username().is_empty()
        || action_url.password().is_some()
        || action_url.path() != "/mod/assign/view.php"
    {
        return Err(FormError::Invalid);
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
        if tag_name_eq(after, "template") {
            pos = start + 1 + skip_template(after);
            continue;
        }
        if tag_name_eq(after, "script") || tag_name_eq(after, "style") {
            let tag = if tag_name_eq(after, "script") {
                "script"
            } else {
                "style"
            };
            pos = start + 1 + skip_rawtext(after, tag);
            continue;
        }
        if tag_name_eq(after, "input")
            && let Some(open_end) = find_tag_end(after)
        {
            let attrs = parse_attrs(&after[5..open_end]);
            let disabled = has_attr(&attrs, "disabled");
            if let Some(name) = attr_val(&attrs, "name").filter(|n| !n.is_empty()) {
                if !allowed_field_name(name, fitnhom_mode) || name == "fitnhom_tv[]" {
                    return Err(FormError::Invalid);
                }
                let input_type = attr_val(&attrs, "type")
                    .unwrap_or("text")
                    .to_ascii_lowercase();
                let val = attr_val(&attrs, "value").unwrap_or("");
                match name {
                    "id" => {
                        if disabled || input_type != "hidden" {
                            return Err(FormError::Invalid);
                        }
                        set_unique(&mut id_val, val).map_err(invalid)?;
                    }
                    "action" => {
                        if disabled || input_type != "hidden" {
                            return Err(FormError::Invalid);
                        }
                        set_unique(&mut action_val, val).map_err(invalid)?;
                    }
                    "userid" => {
                        if disabled || input_type != "hidden" {
                            return Err(FormError::Invalid);
                        }
                        set_unique(&mut userid_val, val).map_err(invalid)?;
                    }
                    "sesskey" => {
                        if disabled || input_type != "hidden" {
                            return Err(FormError::Invalid);
                        }
                        set_unique(&mut sesskey_val, val).map_err(invalid)?;
                    }
                    "lastmodified" => {
                        if disabled || input_type != "hidden" {
                            return Err(FormError::Invalid);
                        }
                        set_unique(&mut lastmodified_val, val).map_err(invalid)?;
                    }
                    "_qf__mod_assign_submission_form" => {
                        if disabled || input_type != "hidden" || val != "1" {
                            return Err(FormError::Invalid);
                        }
                    }
                    "mform_isexpanded_id_submissionheader" if !disabled => {
                        set_unique(&mut expanded, val).map_err(invalid)?;
                    }
                    "files_filemanager" => {
                        if disabled || input_type != "hidden" {
                            return Err(FormError::Invalid);
                        }
                        set_unique_u64(&mut form_draft_itemid, val).map_err(invalid)?;
                    }
                    "onlinetext_editor[itemid]" => {
                        if disabled || input_type != "hidden" {
                            return Err(FormError::Invalid);
                        }
                        set_unique_u64(&mut onlinetext_itemid, val).map_err(invalid)?;
                    }
                    "onlinetext_editor[text]" => {
                        if disabled {
                            return Err(FormError::Invalid);
                        }
                        has_onlinetext_text = true;
                    }
                    "submissionstatement" => {
                        if disabled || input_type != "checkbox" {
                            return Err(FormError::Invalid);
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
                        if disabled
                            || input_type != "hidden"
                            || val != "_qf__force_multiselect_submission"
                        {
                            return Err(FormError::Invalid);
                        }
                        has_fitnhom_tv_hidden = true;
                    }
                    "fitnhom_loai" => {
                        saw_any_fitnhom = true;
                        if disabled || input_type != "radio" {
                            return Err(FormError::Invalid);
                        }
                        match val {
                            "MOT" => {
                                if has_mot {
                                    return Err(FormError::Invalid);
                                }
                                has_mot = true;
                                if has_attr(&attrs, "checked") {
                                    if selected_kind.is_some() {
                                        return Err(FormError::Invalid);
                                    }
                                    selected_kind = Some(FitNhomKind::Solo);
                                }
                            }
                            "NHOM" => {
                                if has_nhom {
                                    return Err(FormError::Invalid);
                                }
                                has_nhom = true;
                                if has_attr(&attrs, "checked") {
                                    if selected_kind.is_some() {
                                        return Err(FormError::Invalid);
                                    }
                                    selected_kind = Some(FitNhomKind::Group);
                                }
                            }
                            _ => return Err(FormError::Invalid),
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
                return Err(FormError::Invalid);
            };
            if let Some(name) = attr_val(&attrs, "name").filter(|n| !n.is_empty()) {
                if !matches!(name, "submitbutton" | "cancel") {
                    return Err(FormError::Invalid);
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
                if name != "onlinetext_editor[text]" {
                    return Err(FormError::Invalid);
                }
                if has_attr(&attrs, "disabled") {
                    return Err(FormError::Invalid);
                }
                has_onlinetext_text = true;
            }
            let body_start = start + 1 + open_end + 1;
            let body = &inner[body_start..];
            let close = find_rawtext_close(body, "textarea").map_or(body.len(), |(_, end)| end);
            pos = body_start + close;
            continue;
        }
        if tag_name_eq(after, "select")
            && let Some(open_end) = find_tag_end(after)
        {
            let attrs = parse_attrs(&after[6..open_end]);
            let name_opt = attr_val(&attrs, "name").filter(|n| !n.is_empty());
            if let Some(name) = name_opt
                && !matches!(name, "fitnhom_tv[]" | "onlinetext_editor[format]")
            {
                return Err(FormError::Invalid);
            }
            let body_start = start + 1 + open_end + 1;
            let body = &inner[body_start..];
            let Some((close_rel, close_end)) = find_closing_tag(body, "select") else {
                return Err(FormError::Invalid);
            };
            if name_opt == Some("fitnhom_tv[]") && fitnhom_mode == FitNhomMode::Forbidden {
                return Err(FormError::Invalid);
            }
            if attr_val(&attrs, "id") == Some("id_fitnhom_tv") || name_opt == Some("fitnhom_tv[]") {
                if has_fitnhom_select {
                    return Err(FormError::Invalid);
                }
                saw_any_fitnhom = true;
                if has_attr(&attrs, "disabled")
                    || !has_attr(&attrs, "multiple")
                    || attr_val(&attrs, "id") != Some("id_fitnhom_tv")
                    || name_opt != Some("fitnhom_tv[]")
                {
                    return Err(FormError::Invalid);
                }
                has_fitnhom_select = true;
                let (opts, sel) =
                    parse_select_options(&body[..close_rel], account).map_err(invalid)?;
                options = opts;
                selected_members = sel;
            }
            pos = body_start + close_end;
            continue;
        }
        if let Some(open_end) = find_tag_end(after) {
            pos = start + 1 + open_end + 1;
        } else {
            pos = start + 1;
        }
    }

    if userid_val.as_deref() != Some(&account.to_string()) {
        return if userid_val
            .as_deref()
            .and_then(|s| s.parse::<u64>().ok())
            .is_some_and(|u| u > 1 && u != account)
        {
            Err(FormError::WrongAccount)
        } else {
            Err(FormError::Invalid)
        };
    }
    let sesskey = sesskey_val
        .filter(|s| !s.is_empty())
        .ok_or(FormError::Invalid)?;
    let lastmodified = lastmodified_val
        .as_deref()
        .and_then(|s| s.parse::<i64>().ok())
        .filter(|&n| n >= 0)
        .ok_or(FormError::Invalid)?;
    let submit_label = submit_label.ok_or(FormError::Invalid)?;
    if id_val.as_deref() != Some(&cmid.to_string())
        || action_val.as_deref() != Some("savesubmission")
    {
        return Err(FormError::Invalid);
    }
    let has_fitnhom = fitnhom_mode == FitNhomMode::Required || saw_any_fitnhom;
    if (need_statement && !has_statement_field)
        || (allow_text && !has_onlinetext_text)
        || (has_fitnhom && (!has_mot || !has_nhom || !has_fitnhom_tv_hidden || !has_fitnhom_select))
    {
        return Err(FormError::Invalid);
    }
    let fitnhom = has_fitnhom.then_some(FitNhom {
        preset: None,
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
    s.course = a["course"].as_u64().filter(|id| *id != 0);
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
    let can_edit_flag = if yes(&last["canedit"]) {
        Some(true)
    } else if no(&last["canedit"]) {
        Some(false)
    } else {
        None
    };
    let locked_flag = if yes(&last["locked"]) {
        Some(true)
    } else if no(&last["locked"]) {
        Some(false)
    } else {
        None
    };
    s.web_editable = match (can_edit_flag, locked_flag) {
        (Some(true), Some(false)) => Some(true),
        (Some(false), _) | (_, Some(true)) => Some(false),
        _ => None,
    };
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
        s.token_hash = token_hash(&self.token);
        *self.latest_web_post.borrow_mut() = None;
        let ambiguous_fit = self.site.key == "fit" && meta.sub_is_null && !meta.fitnhom_detected;
        let needs_web =
            meta.fitnhom_detected || ambiguous_fit || (s.statement.is_some() && !s.draft_enabled);
        if needs_web {
            if meta.cmid == 0 {
                return Err(INVALID);
            }
            if s.web_editable == Some(false) && s.status == Status::Submitted {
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
                let (cookies, expected_gen, expected_rev) =
                    match self.active_web_session(s.account, &view_url) {
                        Ok(triple) => triple,
                        Err(needs_web_login) => {
                            fallback_web_form(
                                self.site,
                                meta.cmid,
                                meta.fitnhom_detected || ambiguous_fit,
                                needs_web_login,
                                &mut s,
                            );
                            return Ok(s);
                        }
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
                    (cookies, expected_gen, expected_rev),
                ) {
                    Ok((web_post, fitnhom_form)) => {
                        // Opening editsubmission on Moodle can create the initial submission row.
                        if meta.sub_is_null {
                            let refreshed = fetch(STATUS, Some(self.id))?;
                            if login::saved(self.site)?.as_ref() != Some(&self.token) {
                                return Err(CHANGED);
                            }
                            let (mut next_s, next_meta) =
                                parse_api(self.site, a, &info, &refreshed["lastattempt"])?;
                            next_s.token_hash = token_hash(&self.token);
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
    fn token_valid(&self) -> bool {
        login::saved(self.site).ok().flatten().as_deref() == Some(self.token.as_str())
    }
    fn download(&self, m: &Remote) -> Result<Vec<u8>> {
        if !self.token_valid() {
            return Err(CHANGED);
        }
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
        if !self.token_valid() {
            return Err(CHANGED);
        }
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
        assert_eq!(
            parse(site, &a, &info, &last).unwrap().web_editable,
            Some(false)
        );
        last.as_object_mut().unwrap().remove("locked");
        assert_eq!(parse(site, &a, &info, &last).unwrap().web_editable, None);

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
            ) == Err(FormError::WrongAccount)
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

        // R9 hardening: </form> inside textarea & quoted attr are ignored; duplicate/malformed itemids,
        // missing multiple, duplicate select, disabled selected option/optgroup, and wrong element types fail.
        let with_tricky_text = html("", "", "", r#"<div data-x="</form>"></div>"#, btn_input)
            .replace(
                r#"<textarea name="onlinetext_editor[text]"></textarea>"#,
                r#"<textarea name="onlinetext_editor[text]">literal </form> <input name="evil"></textarea>"#,
            );
        assert!(
            parse_web_form(
                site_url,
                42,
                15001,
                &with_tricky_text,
                FitNhomMode::Required,
                true,
                true,
            )
            .is_ok()
        );
        for bad_extra in [
            r#"<input type="hidden" name="files_filemanager" value="999">"#,
            r#"<input type="hidden" name="onlinetext_editor[itemid]" value="999">"#,
            r#"<input type="hidden" name="files_filemanager" value="not-num">"#,
            r#"<select name="fitnhom_tv[]" id="id_fitnhom_tv" multiple=""></select>"#,
            r#"<input type="hidden" name="fitnhom_tv[]" value="19682">"#,
            r#"<textarea name="fitnhom_loai">MOT</textarea>"#,
        ] {
            assert!(
                parse_web_form(
                    site_url,
                    42,
                    15001,
                    &html("", "", "", bad_extra, btn_input),
                    FitNhomMode::Required,
                    true,
                    true,
                )
                .is_err(),
                "expected rejection for {bad_extra}"
            );
        }
        assert!(
            parse_web_form(
                site_url,
                42,
                15001,
                &html("", "", "", "", btn_input).replace(r#"multiple="""#, ""),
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
                &html("", "", "", "", btn_input).replace(
                    r#"<option value="19999" disabled>CQ-CNTT – Disabled</option>"#,
                    r#"<option value="19999" disabled selected>CQ-CNTT – Disabled</option>"#,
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
                &html("", "", "", "", btn_input).replace(
                    r#"<option value="19999" disabled>CQ-CNTT – Disabled</option>"#,
                    r#"<optgroup label="x" disabled><option value="19999" selected>Disabled</option></optgroup>"#,
                ),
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

        let mut jar = WebSession::new(vec![], "courses.fit.hcmus.edu.vn".into());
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

        // Parent-domain cookies exported without a leading dot (as cookie::Cookie::domain() emits)
        // are accepted, confined strictly to the configured host, and rotated/deleted properly.
        let exported = serde_json::to_vec(&json!([
            {
                "name": "MoodleSession",
                "value": "parent1",
                "domain": "hcmus.edu.vn",
                "path": "/",
                "secure": true,
                "expires": null
            },
            {
                "name": "Evil",
                "value": "drop",
                "domain": "evil.example",
                "path": "/",
                "secure": true,
                "expires": null
            }
        ]))
        .unwrap();
        let mut parent_jar = parse_exported_cookies(&exported, &base_url).unwrap();
        assert!(parent_jar.has_moodle_session(&base_url, now));
        let sibling = Url::parse("https://courses.hcmus.edu.vn/mod/assign/view.php").unwrap();
        assert!(parent_jar.cookie_header_for(&sibling, now).is_empty());
        let mut rot = HeaderMap::new();
        rot.append(
            SET_COOKIE,
            "MoodleSession=deleted; Domain=.hcmus.edu.vn; Path=/; Max-Age=0"
                .parse()
                .unwrap(),
        );
        parent_jar.apply_headers(&rot, &base_url, now);
        assert!(!parent_jar.has_moodle_session(&base_url, now));

        // Per-site generation isolation + L1 jar revisions:
        // clearing site B must not reject site A; replacing a jar advances revision so
        // stale refresh/evict calls cannot clobber the newer jar.
        let site_a = crate::SITES[0];
        let site_b = crate::SITES[1];
        let hash = token_hash("tok-test");
        let gen_a = site_gen(site_a);
        clear_web_session(site_b).unwrap();
        let stored_ok = store_new_web_session(
            site_a,
            hash,
            42,
            {
                let mut jar = WebSession::new(
                    vec![StoredCookie {
                        name: "MoodleSession".into(),
                        value: "fresh".into(),
                        domain: "courses.fit.hcmus.edu.vn".into(),
                        host_only: true,
                        path: "/".into(),
                        secure: true,
                        expires_at: None,
                    }],
                    "courses.fit.hcmus.edu.vn".into(),
                );
                jar.verified_fp = Some(moodle_session_fingerprint("MoodleSession", "fresh"));
                jar
            },
            gen_a,
        );
        assert!(stored_ok);
        let (_, gen_rev1, rev1) = cached_web_session(site_a, hash, 42).unwrap();
        let stale_gen = gen_a;
        assert!(!store_new_web_session(
            site_a,
            hash,
            42,
            WebSession::new(vec![], "courses.fit.hcmus.edu.vn".into()),
            stale_gen,
        ));
        // Replace with rev2 at current generation.
        assert!(store_new_web_session(
            site_a,
            hash,
            42,
            {
                let mut jar = WebSession::new(
                    vec![StoredCookie {
                        name: "MoodleSession".into(),
                        value: "newer".into(),
                        domain: "courses.fit.hcmus.edu.vn".into(),
                        host_only: true,
                        path: "/".into(),
                        secure: true,
                        expires_at: None,
                    }],
                    "courses.fit.hcmus.edu.vn".into(),
                );
                jar.verified_fp = Some(moodle_session_fingerprint("MoodleSession", "newer"));
                jar
            },
            gen_rev1,
        ));
        let (_, gen_rev2, rev2) = cached_web_session(site_a, hash, 42).unwrap();
        assert_ne!(rev1, rev2);
        assert!(!refresh_web_session(
            site_a,
            hash,
            42,
            WebSession::new(vec![], "courses.fit.hcmus.edu.vn".into()),
            gen_rev1,
            rev1,
        ));
        evict_web_session(site_a, hash, 42, gen_rev1, Some(rev1));
        assert!(cached_web_session(site_a, hash, 42).is_some());
        evict_web_session(site_a, hash, 42, gen_rev2, Some(rev2));
        assert!(cached_web_session(site_a, hash, 42).is_none());

        // H1: unambiguous single MoodleSession extraction and split-path check.
        assert!(header_session_fingerprint("MoodleSession=abc").is_some());
        assert!(header_session_fingerprint("MoodleSession=abc; MoodleSession=abc").is_none());
        assert!(header_session_fingerprint("MoodleSession=abc; MoodleSessionfit=xyz").is_none());
        assert!(header_session_fingerprint("MoodleSession=").is_none());
        let split_jar = WebSession::new(
            vec![
                StoredCookie {
                    name: "MoodleSession".into(),
                    value: "AAA".into(),
                    domain: "courses.fit.hcmus.edu.vn".into(),
                    host_only: true,
                    path: "/my".into(),
                    secure: true,
                    expires_at: None,
                },
                StoredCookie {
                    name: "MoodleSession".into(),
                    value: "BBB".into(),
                    domain: "courses.fit.hcmus.edu.vn".into(),
                    host_only: true,
                    path: "/mod/assign".into(),
                    secure: true,
                    expires_at: None,
                },
            ],
            "courses.fit.hcmus.edu.vn".into(),
        );
        let fp_my = header_session_fingerprint(&split_jar.cookie_header_for(&other_path, now));
        let fp_view = header_session_fingerprint(&split_jar.cookie_header_for(&base_url, now));
        assert_ne!(fp_my, fp_view);

        // L4: bounded same-origin dashboard redirects.
        assert!(matches!(
            safe_dashboard_redirect(
                "https://courses.fit.hcmus.edu.vn",
                &other_path,
                "/my/courses.php"
            ),
            DashboardRedirect::Follow(_)
        ));
        assert_eq!(
            safe_dashboard_redirect(
                "https://courses.fit.hcmus.edu.vn",
                &other_path,
                "/login/index.php"
            ),
            DashboardRedirect::Login
        );
        assert_eq!(
            safe_dashboard_redirect(
                "https://courses.fit.hcmus.edu.vn",
                &other_path,
                "/mod/assign/view.php?id=1"
            ),
            DashboardRedirect::Reject
        );
        assert_eq!(
            safe_dashboard_redirect(
                "https://courses.fit.hcmus.edu.vn",
                &other_path,
                "https://evil.example/my/courses.php"
            ),
            DashboardRedirect::Reject
        );

        // M8: implicit </option> boundaries preserve every selected member; <template> is skipped.
        let omitted_html = r#"<form action="https://courses.fit.hcmus.edu.vn/mod/assign/view.php" method="post">
          <template><input type="hidden" name="evil_tpl" value="1"></template>
          <input type="hidden" name="id" value="42">
          <input type="hidden" name="action" value="savesubmission">
          <input type="hidden" name="userid" value="15001">
          <input type="hidden" name="sesskey" value="abc">
          <input type="hidden" name="lastmodified" value="10">
          <input type="hidden" name="_qf__mod_assign_submission_form" value="1">
          <input type="radio" name="fitnhom_loai" value="MOT">
          <input type="radio" name="fitnhom_loai" value="NHOM" checked>
          <input type="hidden" name="fitnhom_tv" value="_qf__force_multiselect_submission">
          <select name="fitnhom_tv[]" id="id_fitnhom_tv" multiple="">
            <option value="19682">A
            <option value="19925" selected>B
            <option value="19926" selected>C</option>
          </select>
          <input type="submit" name="submitbutton" value="Save">
        </form>"#;
        let (_, fit_omitted) = parse_web_form(
            "https://courses.fit.hcmus.edu.vn",
            42,
            15001,
            omitted_html,
            FitNhomMode::Required,
            false,
            false,
        )
        .unwrap();
        assert_eq!(fit_omitted.unwrap().selected_members, vec![19925, 19926]);

        // parse_moodle_cfg extracts M.cfg with escaped slashes/nested braces and ignores comments/wrong wwwroot.
        let cfg_html = r#"<html><head>
        <!-- <script>M.cfg = {"wwwroot":"https:\/\/courses.fit.hcmus.edu.vn","sesskey":"bad","userId":1};</script> -->
        <script>
          const fakeM = {};
          fakeM.cfg = {"wwwroot":"https:\/\/courses.fit.hcmus.edu.vn","sesskey":"nope","userId":2};
          M.cfg = {"wwwroot":"https:\/\/courses.fit.hcmus.edu.vn","sesskey":"good123","meta":{"note":"} { \"x\""},"userId":15001};
        </script></head></html>"#;
        assert_eq!(
            parse_moodle_cfg(cfg_html, "https://courses.fit.hcmus.edu.vn"),
            Some(("good123".into(), Some(15001)))
        );
        assert_eq!(
            parse_moodle_cfg(cfg_html, "https://courses.hcmus.edu.vn"),
            None
        );
        let no_uid = r#"<script>M.cfg={}; M.cfg={"wwwroot":"https:\/\/courses.fit.hcmus.edu.vn","sesskey":"k9"};</script>"#;
        assert_eq!(
            parse_moodle_cfg(no_uid, "https://courses.fit.hcmus.edu.vn"),
            Some(("k9".into(), None))
        );

        // map_portal_error maps missing-session explicitly.
        assert!(map_portal_error("lumus-portal: missing-session").contains("cookie"));
        assert!(map_portal_error("lumus-portal: timed out").contains("hết thời gian"));
        assert!(map_portal_error("other").contains("đóng"));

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
