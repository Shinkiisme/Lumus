// A small error log kept on this computer: a Windows release build has no stderr to read.
// Only pass fixed messages and technical causes, never what the student wrote or owns.
use std::{fmt::Display, fs, io::Write, path::Path, path::PathBuf, sync::OnceLock};

pub const FILES: [&str; 2] = ["lumus.log", "lumus.log.1"];
const LIMIT: u64 = 256 << 10;
static DIR: OnceLock<PathBuf> = OnceLock::new();
static VERSION: OnceLock<&str> = OnceLock::new();

// Until this is called, messages only go to stderr, as in tests.
// `version` is the app's own.
pub fn init(dir: PathBuf, version: &'static str) {
    let _ = VERSION.set(version);
    if DIR.set(dir).is_err() {
        return;
    }
    let earlier = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let said = panic_words(info.payload());
        let place = info.location().map(ToString::to_string).unwrap_or_default();
        if let Some(dir) = DIR.get() {
            append(dir, &format!("panic at {place}: {said}"));
        }
        earlier(info);
    }));
}

pub fn write(message: impl Display) {
    let text = message.to_string();
    // Unlike eprintln!, this does not panic when stderr is gone.
    let _ = writeln!(std::io::stderr(), "{text}");
    // Being offline is no fault, and every background pass would say it again.
    if let Some(dir) = DIR.get()
        && !text.contains("Kiểm tra mạng")
    {
        append(dir, &text);
    }
}

// A literal message is safe. A formatted one may quote user text, so keep only what comes first.
fn panic_words(payload: &dyn std::any::Any) -> &str {
    if let Some(fixed) = payload.downcast_ref::<&str>() {
        return fixed;
    }
    let text = payload.downcast_ref::<String>().map_or("", String::as_str);
    text.split([':', '`', '\'', '"']).next().unwrap_or_default()
}

fn append(dir: &Path, text: &str) {
    let mut text: String = text.chars().take(1000).collect();
    // A library's path names the computer's user.
    for home in ["HOME", "USERPROFILE"].iter().filter_map(std::env::var_os) {
        if let Some(home) = home.to_str().filter(|h| h.len() > 1) {
            text = text.replace(home, "~");
        }
    }
    let line = format!(
        "{} {} {}\n",
        chrono::Local::now().format("%F %T"),
        VERSION.get().unwrap_or(&""),
        text.replace('\n', " ")
    );
    let path = dir.join(FILES[0]);
    if fs::metadata(&path).is_ok_and(|m| m.len() + line.len() as u64 > LIMIT) {
        let _ = fs::rename(&path, dir.join(FILES[1]));
    }
    let mut options = fs::File::options();
    options.append(true).create(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let _ = fs::create_dir_all(dir);
    if let Ok(mut file) = options.open(path) {
        let _ = file.write_all(line.as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_log_stays_small_and_keeps_one_older_file() {
        let dir = std::env::temp_dir().join(format!("lumus-errlog-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        for _ in 0..450 {
            append(&dir, &"x".repeat(2000));
        }
        let sizes = FILES.map(|f| fs::metadata(dir.join(f)).unwrap().len());
        assert!(
            sizes.iter().all(|&n| n > LIMIT / 2 && n <= LIMIT),
            "{sizes:?}"
        );
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_panic_message_does_not_carry_what_it_quotes() {
        let quoted = String::from("byte index 3 is inside 'ệ' of `Nộp bài Toán`");
        assert_eq!(panic_words(&quoted), "byte index 3 is inside ");
        let fixed: &str = "window";
        assert_eq!(panic_words(&fixed), "window");
    }
}
