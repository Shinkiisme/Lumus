pub use crate::platform::browser;
use crate::{Result, Site, platform};
use base64::{Engine, engine::general_purpose::STANDARD};

fn is_moodle_site(site: Site) -> bool {
    crate::SITES.contains(&site)
}

fn unpack_legacy_moodle_pair(raw: &str) -> Option<&str> {
    let (ws, priv_tok) = raw.split_once(':')?;
    if ws.len() == 32
        && ws.bytes().all(|b| b.is_ascii_hexdigit())
        && !priv_tok.is_empty()
        && priv_tok.len() <= 256
        && priv_tok.bytes().all(|b| b.is_ascii_alphanumeric())
    {
        Some(ws)
    } else {
        None
    }
}

#[cfg(not(lumus_mobile))]
pub(crate) fn clear_courses_profile(site: Site) {
    if is_moodle_site(site) {
        let _ = std::fs::remove_dir_all(
            crate::platform::data_dir()
                .join("courses-webview")
                .join(site.key),
        );
    }
}

#[cfg(not(lumus_mobile))]
pub(crate) fn lock_credentials() -> Result<(std::sync::MutexGuard<'static, ()>, std::fs::File)> {
    static LOGIN_MUTEX: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let guard = LOGIN_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
    let dir = platform::config_dir();
    std::fs::create_dir_all(&dir).map_err(|_| "Không mở được kho đăng nhập.")?;
    let file = std::fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("login.lock"))
        .map_err(|_| "Không mở được kho đăng nhập.")?;
    file.lock().map_err(|_| "Không khoá được kho đăng nhập.")?;
    Ok((guard, file))
}

fn compare_and_replace_pair<R, W>(
    site: Site,
    expected_raw: &str,
    mut read: R,
    mut write: W,
) -> Result<bool>
where
    R: FnMut() -> Result<Option<String>>,
    W: FnMut(&str) -> Result<()>,
{
    if !is_moodle_site(site) {
        return Ok(false);
    }
    let Some(ws) = unpack_legacy_moodle_pair(expected_raw) else {
        return Ok(false);
    };
    if read()?.as_deref() != Some(expected_raw) {
        return Ok(false);
    }
    write(ws)?;
    Ok(read()?.as_deref() == Some(ws))
}

pub(crate) fn migrate_legacy_moodle_pair(site: Site) -> Result<bool> {
    if !is_moodle_site(site) {
        return Ok(false);
    }
    #[cfg(not(lumus_mobile))]
    let _cred_lock = lock_credentials()?;
    #[cfg(lumus_mobile)]
    let _cred_lock = crate::account::LOGIN_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let Some(raw) = platform::read_login(site, false)? else {
        return Ok(false);
    };
    compare_and_replace_pair(
        site,
        &raw,
        || platform::read_login(site, false),
        |ws| platform::save(site, ws),
    )
}

pub fn save(site: Site, token: &str) -> Result<()> {
    #[cfg(not(lumus_mobile))]
    let _cred_lock = lock_credentials()?;
    if is_moodle_site(site) {
        crate::decisions::forget(&platform::data_dir(), site.key)?;
    }
    let _ = crate::submission::clear_web_session(site);
    #[cfg(not(lumus_mobile))]
    clear_courses_profile(site);
    let saved = platform::save(site, token);
    crate::submission::invalidate_web_cache(site);
    #[cfg(not(lumus_mobile))]
    clear_courses_profile(site);
    saved
}

pub fn saved(site: Site) -> Result<Option<String>> {
    // Ordinary reads stay side-effect free so a paused reader can never overwrite a new login or undo logout.
    if let Some(token) = platform::read_login(site, false)? {
        if is_moodle_site(site)
            && let Some(ws) = unpack_legacy_moodle_pair(&token)
        {
            return Ok(Some(ws.to_owned()));
        }
        return Ok(Some(token));
    }
    let Some(raw) = platform::read_login(site, true)? else {
        return Ok(None);
    };
    let unpacked = if is_moodle_site(site) {
        unpack_legacy_moodle_pair(&raw).unwrap_or(&raw).to_owned()
    } else {
        raw
    };
    Ok(Some(unpacked))
}

pub fn logout(site: Site) -> Result<()> {
    #[cfg(not(lumus_mobile))]
    let _cred_lock = lock_credentials()?;
    let web = crate::submission::clear_web_session(site);
    #[cfg(not(lumus_mobile))]
    clear_courses_profile(site);
    let groups = if is_moodle_site(site) {
        crate::submission::clear_groups(site)
            .and(crate::decisions::forget(&platform::data_dir(), site.key))
    } else {
        Ok(())
    };
    let old = platform::clear_login(site, true);
    old.and(platform::clear_login(site, false))
        .and(groups)
        .and(web)
}

pub(crate) fn callback(uri: &str, scheme: &str, expected: &str) -> Option<String> {
    if uri.len() > 2048 {
        return None;
    }
    let encoded = uri.strip_prefix(scheme)?.strip_prefix("://token=")?;
    // GIO normalizes a URI with an empty path by appending a slash.
    let encoded = encoded.strip_suffix('/').unwrap_or(encoded);
    let bytes = STANDARD
        .decode(percent_encoding::percent_decode_str(encoded).collect::<Vec<_>>())
        .ok()?;
    let mut fields = std::str::from_utf8(&bytes).ok()?.split(":::");
    if fields.next()? != expected {
        return None;
    }
    let token = fields.next()?;
    if token.len() != 32 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    // The optional private token is intentionally ignored; web forms use a WebView session.
    Some(token.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn callback_is_bound_to_this_login() {
        let token = "a".repeat(32);
        let encoded = STANDARD.encode(format!("expected:::{token}:::ignored"));
        let uri = format!("lumus://token={encoded}");
        let escaped = format!("lumus://token={}", encoded.replace('=', "%3D"));
        for value in [uri.clone(), format!("{uri}/"), escaped] {
            assert_eq!(callback(&value, "lumus", "expected").as_ref(), Some(&token));
        }
        assert_eq!(callback(&uri, "lumus", "different"), None);
        // A site with a forced scheme answers with moodlemobile:// instead.
        let forced = uri.replace("lumus:", "moodlemobile:");
        assert_eq!(
            callback(&forced, "moodlemobile", "expected").as_ref(),
            Some(&token)
        );
        assert_eq!(callback(&forced, "lumus", "expected"), None);
        assert_eq!(
            callback(&uri.replace("lumus:", "other:"), "lumus", "expected"),
            None
        );
        assert_eq!(callback("lumus://token=invalid", "lumus", "expected"), None);
        assert_eq!(
            callback(
                &format!("lumus://token={}", STANDARD.encode("expected:::bad")),
                "lumus",
                "expected"
            ),
            None
        );
        let two_field = format!(
            "lumus://token={}",
            STANDARD.encode(format!("expected:::{token}"))
        );
        assert_eq!(
            callback(&two_field, "lumus", "expected").as_ref(),
            Some(&token)
        );
    }

    #[test]
    fn legacy_moodle_pair_migration_is_strict() {
        let ws = "0123456789abcdef0123456789abcdef";
        let packed = format!("{ws}:PrivTok123");
        assert_eq!(unpack_legacy_moodle_pair(&packed), Some(ws));
        assert_eq!(unpack_legacy_moodle_pair(ws), None);
        assert_eq!(unpack_legacy_moodle_pair(&format!("{ws}:")), None);
        assert_eq!(unpack_legacy_moodle_pair(&format!("{ws}:a:b")), None);
        assert_eq!(unpack_legacy_moodle_pair("short:PrivTok123"), None);
        assert_eq!(
            unpack_legacy_moodle_pair(&format!("{ws}:{}", "a".repeat(257))),
            None
        );
        assert_eq!(unpack_legacy_moodle_pair("1//0g_opaque:refresh"), None);
        assert!(is_moodle_site(crate::SITES[0]));
        assert!(!is_moodle_site(Site {
            key: "google",
            name: "Google Calendar",
            url: "https://calendar.google.com",
            scheme: "lumus",
        }));

        // Compare-and-replace migrates matching pair with verified read-back only.
        let cell = std::cell::RefCell::new(Some(packed.clone()));
        let mut writes = 0usize;
        assert_eq!(
            compare_and_replace_pair(
                crate::SITES[0],
                &packed,
                || Ok(cell.borrow().clone()),
                |v| {
                    writes += 1;
                    *cell.borrow_mut() = Some(v.to_owned());
                    Ok(())
                }
            ),
            Ok(true)
        );
        assert_eq!(cell.borrow().as_deref(), Some(ws));
        assert_eq!(writes, 1);

        // Logout (None) before replace never resurrects the old token.
        let logged_out: std::cell::RefCell<Option<String>> = std::cell::RefCell::new(None);
        let mut writes = 0usize;
        assert_eq!(
            compare_and_replace_pair(
                crate::SITES[0],
                &packed,
                || Ok(logged_out.borrow().clone()),
                |v| {
                    writes += 1;
                    *logged_out.borrow_mut() = Some(v.to_owned());
                    Ok(())
                }
            ),
            Ok(false)
        );
        assert_eq!(*logged_out.borrow(), None);
        assert_eq!(writes, 0);

        // Replacement with account B before replace never overwrites B.
        let token_b = "fedcba9876543210fedcba9876543210";
        let replaced = std::cell::RefCell::new(Some(token_b.to_owned()));
        let mut writes = 0usize;
        assert_eq!(
            compare_and_replace_pair(
                crate::SITES[0],
                &packed,
                || Ok(replaced.borrow().clone()),
                |v| {
                    writes += 1;
                    *replaced.borrow_mut() = Some(v.to_owned());
                    Ok(())
                }
            ),
            Ok(false)
        );
        assert_eq!(replaced.borrow().as_deref(), Some(token_b));
        assert_eq!(writes, 0);

        // Mismatched read-back returns Ok(false).
        let mut reads = 0usize;
        assert_eq!(
            compare_and_replace_pair(
                crate::SITES[0],
                &packed,
                || {
                    reads += 1;
                    Ok(if reads == 1 {
                        Some(packed.clone())
                    } else {
                        Some("unexpected".into())
                    })
                },
                |_| Ok(())
            ),
            Ok(false)
        );
    }
}
