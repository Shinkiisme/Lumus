// Desktop only. Acquire the credential lock before WEB_SESSIONS. Never hold either
// across Moodle requests. A response must still own the revision it started with.
use super::*;
use crate::platform;

const LIMIT_BYTES: usize = 2400;
const INTERVAL: Duration = Duration::from_secs(25 * 60);

#[derive(serde::Serialize, serde::Deserialize)]
struct Secret {
    site: String,
    hash: [u8; 32],
    account: u64,
    jar: WebSession,
}

fn valid(site: Site, jar: &WebSession, now: SystemTime) -> bool {
    let Some(fp) = jar.verified_fp else {
        return false;
    };
    let Ok(mut url) = Url::parse(site.url) else {
        return false;
    };
    if url.host_str() != Some(jar.allowed_host.as_str()) {
        return false;
    }
    [
        "/my/index.php",
        "/mod/assign/view.php",
        "/repository/draftfiles_ajax.php",
    ]
    .iter()
    .all(|path| {
        url.set_path(path);
        let header = jar.cookie_header_for(&url, now);
        header_session_fingerprint(&header) == Some(fp)
            || (*path == "/repository/draftfiles_ajax.php"
                && !WebCookies::has_any_moodle_session(&header))
    })
}

fn encode(site: Site, hash: [u8; 32], account: u64, jar: &WebSession) -> Option<String> {
    let now = SystemTime::now();
    if !valid(site, jar, now) {
        return None;
    }
    let mut secret = Secret {
        site: site.key.into(),
        hash,
        account,
        jar: jar.clone(),
    };
    secret.jar.cookies.retain(|c| {
        c.expires_at.is_none_or(|t| t > now)
            && (c.name.starts_with("MoodleSession") || c.domain == jar.allowed_host)
    });
    let mut raw = serde_json::to_string(&secret).ok()?;
    if raw.len() > LIMIT_BYTES {
        secret
            .jar
            .cookies
            .retain(|c| c.name.starts_with("MoodleSession"));
        raw = serde_json::to_string(&secret).ok()?;
    }
    (raw.len() <= LIMIT_BYTES).then_some(raw)
}

fn decode(raw: &str, site: Site, hash: [u8; 32], account: Option<u64>) -> Option<Secret> {
    if raw.len() > LIMIT_BYTES {
        return None;
    }
    let s: Secret = serde_json::from_str(raw).ok()?;
    (s.site == site.key
        && s.hash == hash
        && s.account > 1
        && account.is_none_or(|id| id == s.account)
        && valid(site, &s.jar, SystemTime::now()))
    .then_some(s)
}

pub(super) fn guard(
    site: Site,
    hash: [u8; 32],
) -> Result<Option<(std::sync::MutexGuard<'static, ()>, std::fs::File)>> {
    if cfg!(test) {
        return Ok(None);
    }
    let lock = login::lock_credentials()?;
    if login::saved(site)?.is_none_or(|token| token_hash(&token) != hash) {
        return Err(CHANGED);
    }
    Ok(Some(lock))
}

#[cfg(test)]
thread_local! {
    static SECRETS: RefCell<std::collections::BTreeMap<Site,String>> = const { RefCell::new(std::collections::BTreeMap::new()) };
}

pub(super) fn remove(site: Site) -> Result<()> {
    #[cfg(test)]
    {
        SECRETS.with_borrow_mut(|s| s.remove(&site));
    }
    if cfg!(test) {
        return Ok(());
    }
    platform::clear_web(site)
}

fn load(site: Site) -> Option<String> {
    #[cfg(test)]
    if cfg!(test) {
        return SECRETS.with_borrow(|s| s.get(&site).cloned());
    }
    platform::read_web(site).ok().flatten()
}

pub(super) fn persist(site: Site, hash: [u8; 32], account: u64, jar: &WebSession) {
    if let Some(raw) = encode(site, hash, account, jar) {
        #[cfg(test)]
        if cfg!(test) {
            SECRETS.with_borrow_mut(|s| s.insert(site, raw));
            return;
        }
        if platform::save_web(site, &raw).is_ok() {
            return;
        }
    }
    // Never leave an older cookie behind after replacing a RAM-only session.
    let _ = remove(site);
}

pub(super) fn hydrate(
    store: &mut WebSessionStore,
    site: Site,
    hash: [u8; 32],
    account: Option<u64>,
) -> Option<()> {
    let idx = site_index(site);
    if let Some(entry) = store.entries.iter().find(|e| e.site == site) {
        if entry.token_hash == hash
            && account.is_none_or(|a| a == entry.account)
            && valid(site, &entry.session, SystemTime::now())
        {
            return Some(());
        }
        store.entries.retain(|e| e.site != site);
    } else {
        let raw = load(site)?;
        if let Some(s) = decode(&raw, site, hash, account) {
            store.next_rev = store.next_rev.wrapping_add(1);
            store.entries.push(CachedWebSession {
                site,
                token_hash: hash,
                account: s.account,
                revision: store.next_rev,
                session: s.jar,
            });
            return Some(());
        }
    }
    store.gens[idx] = store.gens[idx].wrapping_add(1);
    let _ = remove(site);
    None
}

fn reserve(site: Site, hash: [u8; 32], now: SystemTime) -> Option<(u64, u64, u64)> {
    let _lock = guard(site, hash).ok()?;
    let mut store = WEB_SESSIONS.lock().unwrap_or_else(|e| e.into_inner());
    hydrate(&mut store, site, hash, None)?;
    let generation = store.gens[site_index(site)];
    let entry = store.entries.iter_mut().find(|e| e.site == site)?;
    let jar = &mut entry.session;
    if now
        .duration_since(jar.last_touch.unwrap_or(jar.verified_at))
        .is_ok_and(|d| d < INTERVAL)
    {
        return None;
    }
    jar.last_touch = Some(now);
    Some((entry.account, generation, entry.revision))
}

pub fn keep_alive_web_sessions(sites: &[Site]) {
    if cfg!(test) {
        return;
    }
    let Ok(client) = crate::client() else { return };
    for &site in sites {
        let Ok(Some(token)) = login::saved(site) else {
            continue;
        };
        let hash = token_hash(&token);
        let Some((uid, generation, rev)) = reserve(site, hash, SystemTime::now()) else {
            continue;
        };
        let Ok(current) = request(site, &client, &token, INFO, None).and_then(|info| {
            check(&info)?;
            account(&info)
        }) else {
            continue;
        };
        if current != uid {
            evict_web_session(site, hash, uid, generation, Some(rev));
            continue;
        }
        // The account check may have raced a logout, cookie rotation or form refresh.
        let Some((jar, current_gen, current_rev)) = cached_web_session(site, hash, uid) else {
            continue;
        };
        if current_gen != generation || current_rev != rev {
            continue;
        }
        let mut cookies = WebCookies::Jar(jar);
        let result = touch(&client, site, uid, &mut cookies);
        let WebCookies::Jar(jar) = cookies;
        match result {
            WebIdentity::Verified => {
                refresh_web_session(site, hash, uid, jar, generation, rev);
            }
            WebIdentity::WrongAccount | WebIdentity::NeedsLogin => {
                evict_web_session(site, hash, uid, generation, Some(rev))
            }
            WebIdentity::Fallback => {}
        }
    }
}

fn touch(client: &crate::Http, site: Site, uid: u64, cookies: &mut WebCookies) -> WebIdentity {
    let WebCookies::Jar(jar) = &*cookies;
    if jar.sesskey.is_none() {
        let (identity, fp) = verify_web_session_user(client, site, uid, cookies);
        if let (WebIdentity::Verified, Some(fp)) = (identity, fp) {
            cookies.set_verified_fp(fp);
        } else {
            return identity;
        }
    }
    let WebCookies::Jar(jar) = &*cookies;
    let Some(key) = jar.sesskey.as_deref() else {
        return WebIdentity::Fallback;
    };
    let Ok(mut url) = Url::parse(&format!("{}/lib/ajax/service.php", site.url)) else {
        return WebIdentity::Fallback;
    };
    url.query_pairs_mut()
        .append_pair("sesskey", key)
        .append_pair("info", "core_session_touch");
    let Some((header, _)) = cookies.header_for_verified(&url, SystemTime::now()) else {
        return WebIdentity::NeedsLogin;
    };
    let Ok(resp) = client
        .post(url.clone())
        .header(COOKIE, header)
        .header(REFERER, format!("{}/my/index.php", site.url))
        .json(&serde_json::json!([{"index":0,"methodname":"core_session_touch","args":{}}]))
        .send()
    else {
        return WebIdentity::Fallback;
    };
    let headers = resp.headers().clone();
    let status = resp.status().as_u16();
    let json = serde_json::from_reader::<_, Value>(resp.take(MAX_FORM_BYTES)).ok();
    handle_touch(
        site,
        cookies,
        &url,
        status,
        &headers,
        json.as_ref(),
        |cookies| verify_web_session_user(client, site, uid, cookies).0,
    )
}

fn handle_touch(
    site: Site,
    cookies: &mut WebCookies,
    url: &Url,
    status: u16,
    headers: &HeaderMap,
    json: Option<&Value>,
    verify: impl FnOnce(&mut WebCookies) -> WebIdentity,
) -> WebIdentity {
    let now = SystemTime::now();
    let change = response_moodle_session_change(headers, url, now);
    if change == SessionHeaderChange::Deleted
        || status == 401
        || headers
            .get(LOCATION)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|l| safe_dashboard_redirect(site.url, url, l) == DashboardRedirect::Login)
    {
        return WebIdentity::NeedsLogin;
    }
    let Some(body) = json else {
        return WebIdentity::Fallback;
    };
    let entry = body.get(0).unwrap_or(body);
    if matches!(
        entry["exception"]["errorcode"]
            .as_str()
            .or(entry["errorcode"].as_str()),
        Some(
            "loginrequired"
                | "requireloginerror"
                | "sessionerroruser"
                | "invalidsesskey"
                | "sessionexpired"
                | "notloggedin"
        )
    ) {
        return WebIdentity::NeedsLogin;
    }
    if status != 200 || entry["error"] != false || !(entry["data"] == true || entry["data"] == 1) {
        return WebIdentity::Fallback;
    }
    cookies.apply_headers(headers, url, now);
    if let SessionHeaderChange::Rotated(name, value) = change {
        cookies.set_verified_fp(moodle_session_fingerprint(&name, &value));
        let result = verify(cookies);
        if result != WebIdentity::Verified {
            return result;
        }
    }
    let WebCookies::Jar(jar) = cookies;
    if valid(site, jar, now) {
        WebIdentity::Verified
    } else {
        WebIdentity::NeedsLogin
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn verified(site: Site) -> WebSession {
        let url = Url::parse(site.url).unwrap();
        let mut jar = parse_exported_cookies(
            br#"[{"name":"MoodleSession","value":"session","path":"/","secure":true}]"#,
            &url,
        )
        .unwrap();
        jar.verified_fp = Some(moodle_session_fingerprint("MoodleSession", "session"));
        jar.sesskey = Some("example".into());
        jar
    }

    #[test]
    fn secret_is_compact_and_bound_to_account_cookie_and_site() {
        let site = crate::SITES[0];
        let hash = token_hash("a");
        let mut jar = verified(site);
        let mut extra = jar.cookies[0].clone();
        extra.name = "optional".into();
        extra.value = "v".repeat(LIMIT_BYTES);
        jar.cookies.push(extra);
        let raw = encode(site, hash, 42, &jar).unwrap();
        assert!(raw.len() <= LIMIT_BYTES);
        let mut s = decode(&raw, site, hash, Some(42)).unwrap();
        assert_eq!(s.jar.cookies.len(), 1);
        assert!(decode(&raw, site, hash, Some(43)).is_none());
        assert!(decode(&raw, site, token_hash("b"), Some(42)).is_none());
        assert!(decode(&raw, crate::SITES[1], hash, None).is_none());
        for change in ["host", "expired", "fingerprint", "shadow"] {
            s.jar = verified(site);
            match change {
                "host" => s.jar.allowed_host = "other.example".into(),
                "expired" => s.jar.cookies[0].expires_at = Some(SystemTime::UNIX_EPOCH),
                "fingerprint" => s.jar.verified_fp = Some([0; 32]),
                _ => {
                    let mut shadow = s.jar.cookies[0].clone();
                    shadow.path = "/repository".into();
                    s.jar.cookies.push(shadow);
                }
            }
            assert!(decode(&serde_json::to_string(&s).unwrap(), site, hash, None).is_none());
        }
        jar.cookies[0].value = "s".repeat(LIMIT_BYTES);
        jar.verified_fp = Some(moodle_session_fingerprint(
            "MoodleSession",
            &jar.cookies[0].value,
        ));
        assert!(valid(site, &jar, SystemTime::now()));
        assert!(encode(site, hash, 42, &jar).is_none());
    }

    #[test]
    fn restart_throttle_refresh_and_logout_reject_stale_writes() {
        let site = crate::SITES[2];
        let hash = token_hash("c");
        let jar = verified(site);
        let now = jar.verified_at;
        assert!(store_new_web_session(site, hash, 42, jar, site_gen(site)));
        invalidate_web_cache(site);
        let (jar, generation, rev) = cached_web_session(site, hash, 42).unwrap();
        assert_eq!(jar.sesskey.as_deref(), Some("example"));
        assert!(reserve(site, hash, now).is_none());
        let mut refreshed = jar.clone();
        assert_eq!(
            reserve(site, hash, now + INTERVAL),
            Some((42, generation, rev))
        );
        assert!(reserve(site, hash, now + INTERVAL).is_none());
        refreshed.sesskey = Some("updated".into());
        assert!(refresh_web_session(
            site, hash, 42, refreshed, generation, rev
        ));
        assert!(!refresh_web_session(
            site,
            hash,
            42,
            jar.clone(),
            generation,
            rev
        ));
        evict_web_session(site, hash, 42, generation, Some(rev));
        invalidate_web_cache(site);
        assert!(reserve(site, hash, now + INTERVAL).is_none());
        let (newer, generation, rev) = cached_web_session(site, hash, 42).unwrap();
        assert_eq!(newer.sesskey.as_deref(), Some("updated"));
        clear_web_session(site).unwrap();
        assert!(!refresh_web_session(site, hash, 42, newer, generation, rev));
        assert!(cached_web_session(site, hash, 42).is_none());
        assert!(store_new_web_session(site, hash, 42, jar, site_gen(site)));
        let (_, generation, rev) = cached_web_session(site, hash, 42).unwrap();
        evict_web_session(site, hash, 42, generation, Some(rev));
        assert!(load(site).is_none());
        let mut big = verified(site);
        big.sesskey = Some("k".repeat(LIMIT_BYTES));
        assert!(store_new_web_session(site, hash, 42, big, site_gen(site)));
        assert!(cached_web_session(site, hash, 42).is_some());
        assert!(load(site).is_none());
        clear_web_session(site).unwrap();
    }

    #[test]
    fn touch_requires_reverification_on_rotation_and_distinguishes_transient_failures() {
        let site = crate::SITES[0];
        let url = Url::parse(&format!("{}/lib/ajax/service.php", site.url)).unwrap();
        let ok = json!([{"error":false,"data":true}]);
        let expired = json!([{"error":true,"exception":{"errorcode":"loginrequired"}}]);
        let mut cookies = WebCookies::Jar(verified(site));
        let mut headers = HeaderMap::new();
        let no_probe = |_: &mut WebCookies| panic!("unexpected verification");
        assert_eq!(
            handle_touch(site, &mut cookies, &url, 503, &headers, None, no_probe),
            WebIdentity::Fallback
        );
        assert_eq!(
            handle_touch(site, &mut cookies, &url, 200, &headers, Some(&ok), no_probe),
            WebIdentity::Verified
        );
        assert_eq!(
            handle_touch(
                site,
                &mut cookies,
                &url,
                200,
                &headers,
                Some(&expired),
                no_probe
            ),
            WebIdentity::NeedsLogin
        );
        headers.insert(LOCATION, "/login/index.php".parse().unwrap());
        assert_eq!(
            handle_touch(site, &mut cookies, &url, 302, &headers, None, no_probe),
            WebIdentity::NeedsLogin
        );
        headers.clear();
        headers.insert(
            SET_COOKIE,
            "MoodleSession=deleted; Path=/; Max-Age=0".parse().unwrap(),
        );
        assert_eq!(
            handle_touch(site, &mut cookies, &url, 200, &headers, Some(&ok), no_probe),
            WebIdentity::NeedsLogin
        );
        headers.insert(
            SET_COOKIE,
            "MoodleSession=changed; Path=/; Secure".parse().unwrap(),
        );
        for identity in [WebIdentity::WrongAccount, WebIdentity::Verified] {
            cookies = WebCookies::Jar(verified(site));
            assert_eq!(
                handle_touch(site, &mut cookies, &url, 200, &headers, Some(&ok), |_| {
                    identity
                }),
                identity
            );
        }
        assert_eq!(
            cookies
                .header_for_verified(&url, SystemTime::now())
                .unwrap()
                .1,
            moodle_session_fingerprint("MoodleSession", "changed")
        );
    }
}
