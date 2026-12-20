pub use crate::platform::browser;
use crate::{Result, Site, platform};
use base64::{Engine, engine::general_purpose::STANDARD};

pub fn save(site: Site, token: &str) -> Result<()> {
    crate::submission::clear_web_session(site);
    let saved = platform::save(site, token);
    crate::submission::clear_web_session(site);
    saved
}

pub fn saved(site: Site) -> Result<Option<String>> {
    if let Some(token) = platform::read_login(site, false)? {
        return Ok(Some(token));
    }
    let old = platform::read_login(site, true)?;
    // Only retire the old key after reading the new one back successfully.
    if let Some(token) = &old
        && platform::save(site, token).is_ok()
        && platform::read_login(site, false)? == old
    {
        let _ = platform::clear_login(site, true);
    }
    Ok(old)
}

pub fn logout(site: Site) -> Result<()> {
    crate::submission::clear_web_session(site);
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
}
