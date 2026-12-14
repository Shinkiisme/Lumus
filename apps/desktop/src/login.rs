pub use crate::platform::{browser, save, saved};
use base64::{Engine, engine::general_purpose::STANDARD};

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
    // The optional private token is not needed for read-only REST calls.
    Some(token.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn callback_is_bound_to_this_login() {
        let token = "a".repeat(32);
        let encoded = STANDARD.encode(format!("expected:::{token}:::ignored"));
        let uri = format!("courseflow://token={encoded}");
        let escaped = format!("courseflow://token={}", encoded.replace('=', "%3D"));
        for value in [uri.clone(), format!("{uri}/"), escaped] {
            assert_eq!(
                callback(&value, "courseflow", "expected").as_ref(),
                Some(&token)
            );
        }
        assert_eq!(callback(&uri, "courseflow", "different"), None);
        // A site with a forced scheme answers with moodlemobile:// instead.
        let forced = uri.replace("courseflow:", "moodlemobile:");
        assert_eq!(
            callback(&forced, "moodlemobile", "expected").as_ref(),
            Some(&token)
        );
        assert_eq!(callback(&forced, "courseflow", "expected"), None);
        assert_eq!(
            callback(
                &uri.replace("courseflow:", "other:"),
                "courseflow",
                "expected"
            ),
            None
        );
        assert_eq!(
            callback("courseflow://token=invalid", "courseflow", "expected"),
            None
        );
        assert_eq!(
            callback(
                &format!("courseflow://token={}", STANDARD.encode("expected:::bad")),
                "courseflow",
                "expected"
            ),
            None
        );
    }
}
