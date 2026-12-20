pub use crate::platform::{browser, save};
use crate::{Result, Site, platform};
use base64::{Engine, engine::general_purpose::STANDARD};

pub fn split(stored: &str) -> (&str, Option<&str>) {
    match stored.split_once(':') {
        Some((token, private)) if !private.is_empty() => (token, Some(private)),
        Some((token, _)) => (token, None),
        None => (stored, None),
    }
}

pub fn ws_token(stored: &str) -> &str {
    split(stored).0
}

fn read_raw(site: Site) -> Result<Option<String>> {
    if let Some(token) = platform::read_login(site, false)? {
        return Ok(Some(token));
    }
    let old = platform::read_login(site, true)?;
    // Only retire the old key after reading the new one back successfully.
    if let Some(token) = &old
        && save(site, token).is_ok()
        && platform::read_login(site, false)? == old
    {
        let _ = platform::clear_login(site, true);
    }
    Ok(old)
}

pub fn saved(site: Site) -> Result<Option<String>> {
    Ok(read_raw(site)?.map(|raw| ws_token(&raw).to_owned()))
}

pub fn private_token(site: Site) -> Result<Option<String>> {
    Ok(read_raw(site)?.and_then(|raw| split(&raw).1.map(str::to_owned)))
}

pub fn logout(site: Site) -> Result<()> {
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
    if let Some(private) = fields.next()
        && !private.is_empty()
        && private.len() <= 256
        && private.bytes().all(|b| b.is_ascii_alphanumeric())
    {
        return Some(format!("{token}:{private}"));
    }
    Some(token.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn callback_is_bound_to_this_login() {
        let token = "a".repeat(32);
        let packed = format!("{token}:ignored");
        let encoded = STANDARD.encode(format!("expected:::{token}:::ignored"));
        let uri = format!("lumus://token={encoded}");
        let escaped = format!("lumus://token={}", encoded.replace('=', "%3D"));
        for value in [uri.clone(), format!("{uri}/"), escaped] {
            assert_eq!(callback(&value, "lumus", "expected").as_ref(), Some(&packed));
        }
        assert_eq!(callback(&uri, "lumus", "different"), None);
        // A site with a forced scheme answers with moodlemobile:// instead.
        let forced = uri.replace("lumus:", "moodlemobile:");
        assert_eq!(
            callback(&forced, "moodlemobile", "expected").as_ref(),
            Some(&packed)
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
        // A 2-field callback keeps only the web service token.
        let two_field = format!(
            "lumus://token={}",
            STANDARD.encode(format!("expected:::{token}"))
        );
        assert_eq!(
            callback(&two_field, "lumus", "expected").as_ref(),
            Some(&token)
        );
        // Invalid private tokens are dropped without discarding the web service token.
        for bad in ["", "a:b", "a b", "a\nb"] {
            let bad_uri = format!(
                "lumus://token={}",
                STANDARD.encode(format!("expected:::{token}:::{bad}"))
            );
            assert_eq!(
                callback(&bad_uri, "lumus", "expected").as_ref(),
                Some(&token)
            );
        }
        assert_eq!(split(&packed), (token.as_str(), Some("ignored")));
        assert_eq!(split(&token), (token.as_str(), None));
        assert_eq!(split(&format!("{token}:")), (token.as_str(), None));
        assert_eq!(ws_token(&packed), token.as_str());
        assert_eq!(ws_token(&token), token.as_str());
    }
}
