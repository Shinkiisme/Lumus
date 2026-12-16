// macOS opens this small helper app for the login link the browser receives from Moodle.
// It hands the link to the CourseFlow that is waiting for it, then quits.
#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    use std::{
        io::Write,
        os::unix::net::UnixStream,
        path::PathBuf,
        time::{Duration, Instant},
    };
    use tao::{
        event::{Event, StartCause},
        event_loop::{ControlFlow, EventLoop},
        platform::macos::{ActivationPolicy, EventLoopExtMacOS},
    };
    let socket = PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
        .join("Library/Application Support/CourseFlow/login.sock");
    let mut event_loop = EventLoop::new();
    event_loop.set_activation_policy(ActivationPolicy::Prohibited);
    // Opened without a link, for example from Finder, there is nothing to wait for.
    let quit_at = Instant::now() + Duration::from_secs(10);
    event_loop.run(move |event, _, flow| {
        *flow = ControlFlow::WaitUntil(quit_at);
        match event {
            Event::Opened { urls } => {
                for url in urls {
                    if matches!(url.scheme(), "courseflow" | "moodlemobile")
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
