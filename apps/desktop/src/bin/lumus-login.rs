// macOS opens this small helper app for the login link the browser receives from Moodle.
// It hands the link to the Lumus that is waiting for it, then quits.
#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn socket_dir() -> std::path::PathBuf {
    use std::path::PathBuf;
    let mut buf = [0u8; 1024];
    let len = unsafe {
        libc::confstr(
            libc::_CS_DARWIN_USER_TEMP_DIR,
            buf.as_mut_ptr().cast(),
            buf.len(),
        )
    };
    if len > 1
        && len <= buf.len()
        && let Ok(base) = std::str::from_utf8(&buf[..len - 1])
        && !base.is_empty()
    {
        return PathBuf::from(base).join("io.lumus");
    }
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
        .join("Library/Application Support/Lumus")
}

#[cfg(target_os = "macos")]
fn main() {
    use std::{
        io::Write,
        os::unix::net::UnixStream,
        time::{Duration, Instant},
    };
    use tao::{
        event::{Event, StartCause},
        event_loop::{ControlFlow, EventLoop},
        platform::macos::{ActivationPolicy, EventLoopExtMacOS},
    };
    let socket = socket_dir().join("login.sock");
    let mut event_loop = EventLoop::new();
    event_loop.set_activation_policy(ActivationPolicy::Prohibited);
    // Opened without a link, for example from Finder, there is nothing to wait for.
    let quit_at = Instant::now() + Duration::from_secs(10);
    event_loop.run(move |event, _, flow| {
        *flow = ControlFlow::WaitUntil(quit_at);
        match event {
            Event::Opened { urls } => {
                for url in urls {
                    if matches!(url.scheme(), "lumus" | "moodlemobile")
                        && let Ok(mut app) = UnixStream::connect(&socket)
                    {
                        let _ = app.write_all(url.as_str().as_bytes());
                    }
                }
                *flow = ControlFlow::Exit;
            }
            Event::NewEvents(StartCause::ResumeTimeReached { .. }) => *flow = ControlFlow::Exit,
            _ => {}
        }
    });
}
