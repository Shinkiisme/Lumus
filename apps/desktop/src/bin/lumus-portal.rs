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
    let ctda = terms.len() == 2 && terms[0] == "ctda" && (terms[1].is_empty() || term(&terms[1]));
    let host = if ctda {
        "portal.ctdb.hcmus.edu.vn"
    } else {
        HOST
    };
    let start = if ctda { "Login?returnurl=%2f" } else { "" };
    if !ctda && (terms.is_empty() || !terms.iter().all(|t| term(t))) {
        std::process::exit(2);
    }
    let event_loop = EventLoopBuilder::<String>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let window = WindowBuilder::new()
        .with_title("Đăng nhập Portal HCMUS - Lumus")
        .with_inner_size(LogicalSize::new(1040.0, 780.0))
        .build(&event_loop)
        .expect("window");
    let mut context = WebContext::new(Some(profile.into()));
    let builder = WebViewBuilder::new_with_web_context(&mut context)
        .with_url(format!("https://{host}/{start}"))
        .with_initialization_script(if ctda {
            include_str!("ctda.js").replace("__CURRENT__", &terms[1])
        } else {
            script().replace("__TERMS__", &format!("{terms:?}"))
        })
        .with_navigation_handler(|url| allowed_portal_url(&url))
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_ipc_handler(move |request| {
            let uri = request.uri();
            if uri.scheme_str() == Some("https")
                && uri.host() == Some(host)
                && request.body().len() <= LIMIT
            {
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
            Event::UserEvent(body) => {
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
}
