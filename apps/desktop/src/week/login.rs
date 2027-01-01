// The login entry is the preference. It is independent of the reminder schedule.
use super::*;
use std::process::Command;
const ERROR: &str = "Không đổi được cài đặt lịch trên màn hình nền.";

#[cfg(unix)]
fn path() -> std::path::PathBuf {
    #[cfg(target_os = "linux")]
    return platform::config_dir()
        .with_file_name("autostart")
        .join("io.lumus.Week.desktop");
    #[cfg(target_os = "macos")]
    return platform::config_dir()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("LaunchAgents/io.lumus.Week.plist");
}

#[cfg(target_os = "linux")]
fn entry(exe: &str) -> String {
    // Exec quoting is parsed after desktop-entry string escaping.
    let mut escaped = String::new();
    for c in exe.chars() {
        match c {
            '%' => escaped.push_str("%%"),
            '\\' => escaped.push_str(r"\\\\"),
            '"' | '`' | '$' => {
                escaped.push_str(r"\\");
                escaped.push(c)
            }
            _ => escaped.push(c),
        }
    }
    format!(
        "[Desktop Entry]\nType=Application\nName=Lumus Week\nExec=\"{escaped}\" --widget --login\nTerminal=false\n"
    )
}
#[cfg(target_os = "macos")]
fn entry(exe: &str) -> String {
    let exe = exe
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>Label</key><string>io.lumus.Week</string>
<key>ProgramArguments</key><array><string>{exe}</string><string>--widget</string><string>--login</string></array>
<key>RunAtLoad</key><true/>
</dict></plist>"#
    )
}
#[cfg(windows)]
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(windows)]
const VALUE: &str = "Lumus Week";

pub(crate) fn enabled() -> bool {
    #[cfg(unix)]
    return !crate::flatpak() && path().is_file();
    #[cfg(windows)]
    return windows_registry::CURRENT_USER
        .open(RUN)
        .and_then(|k| k.get_string(VALUE))
        .is_ok();
}

fn register() -> Result<()> {
    let path_exe = std::env::current_exe().map_err(|_| ERROR)?;
    let exe = path_exe
        .to_str()
        .filter(|s| !s.contains(['\n', '\r']))
        .ok_or(ERROR)?;
    #[cfg(unix)]
    {
        let dest = path();
        fs::create_dir_all(dest.parent().unwrap()).map_err(|_| ERROR)?;
        let text = entry(exe);
        if fs::read_to_string(&dest).ok().as_ref() != Some(&text) {
            reminders::save(&dest, text.as_bytes())?;
        }
        Ok(())
    }
    #[cfg(windows)]
    windows_registry::CURRENT_USER
        .create(RUN)
        .and_then(|k| k.set_string(VALUE, format!(r#""{exe}" --widget --login"#)))
        .map_err(|_| ERROR)
}

pub(crate) fn refresh() -> Result<()> {
    if enabled() {
        register()?;
    }
    Ok(())
}

pub(crate) fn disable() -> Result<()> {
    #[cfg(unix)]
    if let Err(e) = fs::remove_file(path())
        && e.kind() != std::io::ErrorKind::NotFound
    {
        return Err(ERROR);
    }
    #[cfg(windows)]
    if enabled() {
        windows_registry::CURRENT_USER
            .create(RUN)
            .and_then(|k| k.remove_value(VALUE))
            .map_err(|_| ERROR)?;
    }
    stop()
}

// The installer must release the program file without changing the login preference.
pub(crate) fn stop() -> Result<()> {
    let lock = platform::data_dir().join("widget.lock");
    if !lock.exists() {
        return Ok(());
    }
    let file = fs::File::options()
        .write(true)
        .open(lock)
        .map_err(|_| ERROR)?;
    if file.try_lock().is_ok() {
        return Ok(());
    }
    reminders::save(
        &stop_path(),
        Local::now().timestamp_micros().to_string().as_bytes(),
    )?;
    for _ in 0..60 {
        std::thread::sleep(Duration::from_millis(50));
        if file.try_lock().is_ok() {
            return Ok(());
        }
    }
    Err("Chưa đóng được lịch trên màn hình nền.")
}

pub(super) fn stop_path() -> std::path::PathBuf {
    platform::data_dir().join("widget.stop")
}

pub(crate) fn set(on: bool) -> Result<()> {
    if !on {
        return disable();
    }
    register()?;
    if start().is_err() {
        disable()?;
        return Err(ERROR);
    }
    Ok(())
}

pub(crate) fn ensure_running() {
    if !enabled() {
        return;
    }
    // Avoid starting a forwarder on every widget click. The child takes the actual lock.
    if let Ok(file) = fs::File::options()
        .write(true)
        .open(platform::data_dir().join("widget.lock"))
        && file.try_lock().is_err()
    {
        return;
    }
    let _ = start();
}

fn start() -> Result<()> {
    let Ok(mut child) = std::env::current_exe()
        .and_then(|exe| Command::new(exe).args(["--widget", "--login"]).spawn())
    else {
        return Err(ERROR);
    };
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

#[cfg(all(test, target_os = "linux"))]
#[test]
fn desktop_entry_quotes_the_executable_and_escapes_field_codes() {
    let value = entry(r#"/home/a b/100%/$dir/"week""#);
    assert!(
        value
            .lines()
            .any(|line| line == r#"Exec="/home/a b/100%%/\\$dir/\\"week\\"" --widget --login"#)
    );
}
