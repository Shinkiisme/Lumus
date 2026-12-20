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

pub fn save(site: Site, token: &str) -> Result<()> {
    crate::submission::clear_web_session(site);
    #[cfg(not(lumus_mobile))]
    clear_courses_profile(site);
    let saved = platform::save(site, token);
    crate::submission::clear_web_session(site);
    #[cfg(not(lumus_mobile))]
    clear_courses_profile(site);
    saved
}

pub fn saved(site: Site) -> Result<Option<String>> {
    if let Some(token) = platform::read_login(site, false)? {
        if is_moodle_site(site)
            && let Some(ws) = unpack_legacy_moodle_pair(&token)
        {
            if platform::save(site, ws).is_ok() {
                let _ = platform::read_login(site, false);
            }
            return Ok(Some(ws.to_owned()));
        }
        return Ok(Some(token));
    }
    let old = platform::read_login(site, true)?;
    // Only retire the old key after reading the new one back successfully.
    if let Some(raw) = old {
        let migrated = if is_moodle_site(site) {
            unpack_legacy_moodle_pair(&raw).unwrap_or(&raw).to_owned()
        } else {
            raw
        };
        if platform::save(site, &migrated).is_ok()
            && platform::read_login(site, false)?.as_deref() == Some(migrated.as_str())
        {
            let _ = platform::clear_login(site, true);
        }
        return Ok(Some(migrated));
    }
    Ok(None)
}

pub fn logout(site: Site) -> Result<()> {
    crate::submission::clear_web_session(site);
    #[cfg(not(lumus_mobile))]
    clear_courses_profile(site);
    let old = platform::clear_login(site, true);
    old.and(platform::clear_login(site, false))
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
    }
}
