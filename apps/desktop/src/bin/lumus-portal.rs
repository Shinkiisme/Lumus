// A window on the official HCMUS Portal. The student signs in there (CAPTCHA included); the page then
// reads one term's timetable and exams and this program prints them for Lumus, then exits.
// The window hides as soon as the sign-in is done, and comes back if the Portal asks again.
// It is a separate program so Lumus itself still starts on machines without a system web view.
#![cfg_attr(windows, windows_subsystem = "windows")]
use std::io::Write;
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::WindowBuilder,
};
use wry::{NewWindowResponse, WebContext, WebViewBuilder};

const HOST: &str = "new-portal4.hcmus.edu.vn";
const SCRIPT: &str = include_str!("portal.js");
// Two schedules of a term are a few dozen rows; anything far larger is not from the Portal page.
const LIMIT: usize = 2 << 20;

// "26-27/1": the only values ever written into the page script.
fn term(term: &str) -> bool {
    let b = term.as_bytes();
    b.len() == 7
        && b[2] == b'-'
        && b[5] == b'/'
        && [0, 1, 3, 4].iter().all(|&i| b[i].is_ascii_digit())
        && matches!(b[6], b'1'..=b'3')
}

fn allowed_portal_url(raw: &str) -> bool {
    if raw == "about:blank" {
        return true;
    }
    let Ok(url) = reqwest::Url::parse(raw) else {
        return false;
    };
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.host_str().is_some_and(|host| {
            let host = host.to_ascii_lowercase();
            host == "hcmus.edu.vn"
                || host.ends_with(".hcmus.edu.vn")
                // The sign-in page embeds reCAPTCHA in an iframe, which the handler also sees.
                || (matches!(host.as_str(), "www.google.com" | "www.recaptcha.net")
                    && url.path().starts_with("/recaptcha/"))
        })
}

fn courses_host(key: &str) -> Option<&'static str> {
    match key {
        "fit" => Some("courses.fit.hcmus.edu.vn"),
        "hcmus" => Some("courses.hcmus.edu.vn"),
        "ctda" => Some("courses.ctda.hcmus.edu.vn"),
        _ => None,
    }
}

fn allowed_courses_url(raw: &str, site_host: &str) -> bool {
    if raw == "about:blank" {
        return true;
    }
    let Ok(url) = reqwest::Url::parse(raw) else {
        return false;
    };
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
    {
        return false;
    }
    let Some(host) = url.host_str().map(str::to_ascii_lowercase) else {
        return false;
    };
    let site_host = site_host.to_ascii_lowercase();
    let path = url.path();
    host == site_host
        || host == "hcmus.edu.vn"
        || host.ends_with(".hcmus.edu.vn")
        || matches!(
            host.as_str(),
            "accounts.google.com"
                | "accounts.youtube.com"
                | "oauth2.googleapis.com"
                | "login.microsoftonline.com"
                | "login.live.com"
                | "login.microsoft.com"
                | "account.live.com"
        )
        || host.ends_with(".msauth.net")
        || host.ends_with(".msftauth.net")
        || (matches!(host.as_str(), "www.google.com" | "www.recaptcha.net")
            && (path.starts_with("/recaptcha/") || path.starts_with("/accounts/")))
}

fn ipc_origin_ok(uri: &wry::http::Uri, host: &str) -> bool {
    uri.scheme_str() == Some("https")
        && uri.host().is_some_and(|h| h.eq_ignore_ascii_case(host))
        && matches!(uri.port_u16(), None | Some(443))
        && uri.authority().is_some_and(|a| !a.as_str().contains('@'))
}

// Debug builds can try another page script, to look at the Portal's forms while fixing a read.
fn script() -> String {
    #[cfg(debug_assertions)]
    if let Some(path) = std::env::var_os("LUMUS_PORTAL_SCRIPT") {
        return std::fs::read_to_string(path).unwrap_or_default();
    }
    SCRIPT.to_owned()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some((profile, terms)) = args.split_first() else {
        eprintln!("usage: lumus-portal <profile-dir> <yy-yy/n>...");
        std::process::exit(2);
    };
    let courses_mode = if terms.len() == 3 && terms[0] == "courses" {
        let Some(host) = courses_host(&terms[1]) else {
            std::process::exit(2);
        };
        let Some(uid) = terms[2].parse::<u64>().ok().filter(|&n| n > 0) else {
            std::process::exit(2);
        };
        Some((host, uid))
    } else {
        None
    };
    let ctda = courses_mode.is_none()
        && terms.len() == 2
        && terms[0] == "ctda"
        && (terms[1].is_empty() || term(&terms[1]));
    let host = if let Some((h, _)) = courses_mode {
        h
    } else if ctda {
        "portal.ctdb.hcmus.edu.vn"
    } else {
        HOST
    };
    let start = if courses_mode.is_some() {
        "my/"
    } else if ctda {
        "Login?returnurl=%2f"
    } else {
        ""
    };
    if courses_mode.is_none() && !ctda && (terms.is_empty() || !terms.iter().all(|t| term(t))) {
        std::process::exit(2);
    }
    let event_loop = EventLoopBuilder::<String>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let title = if courses_mode.is_some() {
        "Đăng nhập Courses - Lumus"
    } else {
        "Đăng nhập Portal HCMUS - Lumus"
    };
    let window = WindowBuilder::new()
        .with_title(title)
        .with_inner_size(LogicalSize::new(1040.0, 780.0))
        .build(&event_loop)
        .expect("window");
    let mut context = WebContext::new(Some(profile.into()));
    let init_script = if let Some((h, uid)) = courses_mode {
        include_str!("courses.js")
            .replace("__ORIGIN__", &format!("https://{h}"))
            .replace("__USERID__", &uid.to_string())
    } else if ctda {
        include_str!("ctda.js").replace("__CURRENT__", &terms[1])
    } else {
        script().replace("__TERMS__", &format!("{terms:?}"))
    };
    let is_courses = courses_mode.is_some();
    let ipc_limit = if is_courses { 4096 } else { LIMIT };
    let builder = WebViewBuilder::new_with_web_context(&mut context)
        .with_url(format!("https://{host}/{start}"))
        .with_initialization_script(init_script)
        .with_navigation_handler(move |url| {
            if is_courses {
                allowed_courses_url(&url, host)
            } else {
                allowed_portal_url(&url)
            }
        })
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_ipc_handler(move |request| {
            if ipc_origin_ok(request.uri(), host) && request.body().len() <= ipc_limit {
                let _ = proxy.send_event(request.into_body());
            }
        });
    // WKWebView ignores the profile folder, so keep nothing once the window closes.
    #[cfg(target_os = "macos")]
    let builder = builder.with_incognito(true);
    #[cfg(target_os = "linux")]
    let webview = {
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        builder.build_gtk(window.default_vbox().expect("gtk box"))
    };
    #[cfg(not(target_os = "linux"))]
    let webview = builder.build(&window);
    // Windows 10 without the WebView2 Runtime fails here; the parent maps this marker to advice.
    #[cfg(windows)]
    let webview = webview.unwrap_or_else(|error| {
        // Only a missing runtime gets the install advice; other failures stay a plain close.
        if wry::webview_version().is_err() {
            eprintln!("lumus-portal: webview2-missing: {error}");
        } else {
            eprintln!("lumus-portal: {error}");
        }
        std::process::exit(1);
    });
    #[cfg(not(windows))]
    let webview = webview.expect("web view");
    #[cfg(target_os = "macos")]
    window.set_focus();
    // Bound total helper lifetime so a hidden WebView cannot outlive a crashed parent window.
    std::thread::spawn(|| {
        // Long enough for CAPTCHA and OTP, which the student does by hand.
        std::thread::sleep(std::time::Duration::from_secs(15 * 60));
        eprintln!("lumus-portal: timed out");
        std::process::exit(1);
    });
    event_loop.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        let _keep = (&webview, &window);
        match event {
            Event::UserEvent(body) if body == "hide" || body == "show" => {
                window.set_visible(body == "show");
            }
            Event::UserEvent(body) if is_courses && body == "wrong-account" => {
                window.set_title("Sai tài khoản Courses – hãy đăng xuất rồi đăng nhập lại - Lumus");
                window.set_visible(true);
            }
            Event::UserEvent(body) if is_courses && body == "ready" => {
                let paths = [
                    "/mod/assign/view.php",
                    "/my/index.php",
                    "/repository/draftfiles_ajax.php",
                    "/lib/ajax/service.php",
                ];
                let mut seen = std::collections::BTreeSet::new();
                let mut exported: Vec<serde_json::Value> = Vec::new();
                let mut has_session = false;
                for (idx, path) in paths.iter().enumerate() {
                    let cookies = match webview.cookies_for_url(&format!("https://{host}{path}")) {
                        Ok(list) => list,
                        Err(error) => {
                            if idx == 0 {
                                eprintln!("lumus-portal: {error}");
                                std::process::exit(1);
                            }
                            continue;
                        }
                    };
                    if idx == 0 {
                        has_session = cookies.iter().any(|c| {
                            c.name().starts_with("MoodleSession") && !c.value().is_empty()
                        });
                    }
                    for c in cookies {
                        let key = (
                            c.name().to_owned(),
                            c.domain().unwrap_or("").to_owned(),
                            c.path().unwrap_or("/").to_owned(),
                        );
                        if seen.insert(key) {
                            exported.push(serde_json::json!({
                                "name": c.name(),
                                "value": c.value(),
                                "domain": c.domain(),
                                "path": c.path(),
                                "secure": c.secure().unwrap_or(false),
                                "expires": c.expires_datetime().map(|dt| dt.unix_timestamp()),
                            }));
                        }
                    }
                }
                if !has_session {
                    eprintln!("lumus-portal: missing-session");
                    std::process::exit(1);
                }
                let ok = serde_json::to_vec(&exported).ok().is_some_and(|bytes| {
                    let mut out = std::io::stdout().lock();
                    out.write_all(&bytes).and_then(|_| out.flush()).is_ok()
                });
                std::process::exit(if ok { 0 } else { 1 });
            }
            Event::UserEvent(body) => {
                if is_courses {
                    return;
                }
                let mut out = std::io::stdout().lock();
                let ok = out.write_all(body.as_bytes()).and_then(|_| out.flush());
                std::process::exit(if ok.is_ok() { 0 } else { 1 });
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => std::process::exit(1),
            _ => {}
        }
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_plain_terms_reach_the_page_script() {
        assert!(super::term("26-27/1"));
        assert!(!super::term("26-27'/1"));
        assert!(!super::term("26-27/4"));
        assert!(!super::term("2627/1"));
    }

    #[test]
    fn portal_navigation_allows_only_hcmus_https() {
        assert!(super::allowed_portal_url("about:blank"));
        assert!(super::allowed_portal_url(
            "https://new-portal4.hcmus.edu.vn/"
        ));
        assert!(super::allowed_portal_url(
            "https://sso.hcmus.edu.vn/cas/login"
        ));
        assert!(super::allowed_portal_url("https://hcmus.edu.vn/"));
        assert!(!super::allowed_portal_url(
            "http://new-portal4.hcmus.edu.vn/"
        ));
        assert!(!super::allowed_portal_url("https://evil-hcmus.edu.vn/"));
        assert!(!super::allowed_portal_url(
            "https://example.org/?q=hcmus.edu.vn"
        ));
        assert!(!super::allowed_portal_url("file:///etc/passwd"));
        assert!(super::allowed_portal_url(
            "https://WWW.google.com/recaptcha/api2/anchor?k=x"
        ));
        assert!(super::allowed_portal_url(
            "https://www.recaptcha.net/recaptcha/api2/bframe"
        ));
        assert!(!super::allowed_portal_url(
            "https://www.google.com/search?q=x"
        ));
        assert!(!super::allowed_portal_url(
            "http://www.google.com/recaptcha/a"
        ));
    }

    #[test]
    fn courses_hosts_and_navigation_rules() {
        let host = "courses.fit.hcmus.edu.vn";
        assert_eq!(super::courses_host("fit"), Some(host));
        assert_eq!(super::courses_host("hcmus"), Some("courses.hcmus.edu.vn"));
        assert_eq!(
            super::courses_host("ctda"),
            Some("courses.ctda.hcmus.edu.vn")
        );
        assert_eq!(super::courses_host("evil"), None);
        assert!(super::allowed_courses_url("about:blank", host));
        assert!(super::allowed_courses_url(
            "https://courses.fit.hcmus.edu.vn/my/",
            host
        ));
        assert!(super::allowed_courses_url(
            "https://sso.hcmus.edu.vn/cas/login",
            host
        ));
        assert!(super::allowed_courses_url(
            "https://accounts.google.com/o/oauth2/v2/auth",
            host
        ));
        assert!(super::allowed_courses_url(
            "https://www.google.com/recaptcha/api2/anchor",
            host
        ));
        assert!(super::allowed_courses_url(
            "https://www.google.com/accounts/ServiceLogin",
            host
        ));
        assert!(super::allowed_courses_url(
            "https://login.microsoftonline.com/common",
            host
        ));
        assert!(super::allowed_courses_url(
            "https://aadcdn.msauth.net/shared/1.0/content/js/app.js",
            host
        ));
        assert!(!super::allowed_courses_url(
            "https://evil.example/login",
            host
        ));
        assert!(!super::allowed_courses_url(
            "https://courses.fit.hcmus.edu.vn.evil.com/my/",
            host
        ));
        assert!(!super::allowed_courses_url(
            "https://courses.fit.hcmus.edu.vn:8443/my/",
            host
        ));
        assert!(!super::allowed_courses_url(
            "https://www.google.com/search?q=x",
            host
        ));
        assert!(!super::allowed_courses_url(
            "http://courses.fit.hcmus.edu.vn/my/",
            host
        ));
        assert!(!super::allowed_courses_url(
            "https://user:pass@courses.fit.hcmus.edu.vn/",
            host
        ));
        assert!(!super::allowed_courses_url("javascript:alert(1)", host));
        assert!(!super::allowed_courses_url("file:///etc/passwd", host));

        assert!(super::ipc_origin_ok(
            &"https://courses.fit.hcmus.edu.vn/my/".parse().unwrap(),
            host
        ));
        assert!(super::ipc_origin_ok(
            &"https://courses.fit.hcmus.edu.vn:443/my/".parse().unwrap(),
            host
        ));
        assert!(!super::ipc_origin_ok(
            &"http://courses.fit.hcmus.edu.vn/my/".parse().unwrap(),
            host
        ));
        assert!(!super::ipc_origin_ok(
            &"https://courses.fit.hcmus.edu.vn:8443/my/".parse().unwrap(),
            host
        ));
        assert!(!super::ipc_origin_ok(
            &"https://user@courses.fit.hcmus.edu.vn/my/".parse().unwrap(),
            host
        ));
        assert!(!super::ipc_origin_ok(
            &"https://courses.fit.hcmus.edu.vn.evil.com/my/"
                .parse()
                .unwrap(),
            host
        ));
    }
}
