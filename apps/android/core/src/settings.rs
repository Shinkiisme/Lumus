// Notification settings and the refresh interval, in the desktop's own files.
use crate::alerts::{Flag, Mode, Preferences};
use crate::api::LumusError;
use crate::reminders::{SYNC_CHOICES, sync_minutes};
use crate::{platform, reminders};

#[derive(uniffi::Record)]
pub struct AlertSettings {
    // Flag names as the desktop saves them: "Enabled", "NewTask", "Quiet"…
    pub flags: Vec<String>,
    pub task_hours: Vec<i64>,
    pub exam_hours: Vec<i64>,
    pub keywords: String,
    pub quiet_start: u32,
    pub quiet_end: u32,
    pub sync_minutes: u32,
}

#[derive(uniffi::Enum)]
pub enum AlertMode {
    Minimal,
    Balanced,
    Full,
}

// Android runs background work at most every 15 minutes.
const ANDROID_MINIMUM: u32 = 15;

fn settings(p: Preferences) -> AlertSettings {
    AlertSettings {
        flags: p
            .flags
            .iter()
            .filter_map(|f| serde_json::to_value(f).ok()?.as_str().map(str::to_owned))
            .collect(),
        task_hours: p.task_hours.into_iter().collect(),
        exam_hours: p.exam_hours.into_iter().collect(),
        keywords: p.keywords,
        quiet_start: p.start,
        quiet_end: p.end,
        sync_minutes: sync_minutes().max(ANDROID_MINIMUM),
    }
}

#[uniffi::export]
pub fn alert_settings() -> Result<AlertSettings, LumusError> {
    Ok(settings(Preferences::load()?))
}

/// The settings a preset gives, kept unsaved until `save_alert_settings`.
#[uniffi::export]
pub fn alert_preset(current: AlertSettings, mode: AlertMode) -> Result<AlertSettings, LumusError> {
    let mut p = preferences(&current)?;
    p.preset(match mode {
        AlertMode::Minimal => Mode::Minimal,
        AlertMode::Balanced => Mode::Balanced,
        AlertMode::Full => Mode::Full,
    });
    let mut out = settings(p);
    out.sync_minutes = current.sync_minutes;
    Ok(out)
}

fn preferences(s: &AlertSettings) -> Result<Preferences, LumusError> {
    let mut p = Preferences::load().unwrap_or_default();
    p.flags = s
        .flags
        .iter()
        .filter_map(|f| serde_json::from_value::<Flag>(serde_json::Value::String(f.clone())).ok())
        .collect();
    // Hours ahead of a deadline, at most a week, like the desktop's choices.
    let hours = |list: &[i64]| {
        list.iter()
            .copied()
            .filter(|h| (1..=168).contains(h))
            .collect()
    };
    p.task_hours = hours(&s.task_hours);
    p.exam_hours = hours(&s.exam_hours);
    p.keywords = s.keywords.trim().to_owned();
    if s.quiet_start >= 24 || s.quiet_end >= 24 || s.quiet_start == s.quiet_end {
        return Err("Giờ yên lặng không hợp lệ.".into());
    }
    p.start = s.quiet_start;
    p.end = s.quiet_end;
    Ok(p)
}

#[uniffi::export]
pub fn save_alert_settings(s: AlertSettings) -> Result<(), LumusError> {
    if !SYNC_CHOICES.contains(&s.sync_minutes) || s.sync_minutes < ANDROID_MINIMUM {
        return Err("Khoảng làm mới không hợp lệ.".into());
    }
    let prefs = preferences(&s)?;
    prefs.save()?;
    std::fs::create_dir_all(platform::config_dir())
        .ok()
        .and_then(|_| {
            reminders::save(
                &platform::config_dir().join("sync-minutes"),
                s.sync_minutes.to_string().as_bytes(),
            )
            .ok()
        })
        .ok_or("Không lưu được khoảng làm mới.")?;
    Ok(())
}

/// Refresh intervals Android can keep: its background work runs at most every 15 minutes.
#[uniffi::export]
pub fn sync_choices() -> Vec<u32> {
    SYNC_CHOICES
        .into_iter()
        .filter(|m| *m >= ANDROID_MINIMUM)
        .collect()
}

#[derive(uniffi::Record)]
pub struct NewsTopic {
    pub flag: String,
    pub name: String,
}

/// The news topics a student can follow, with the flag each one sets.
#[uniffi::export]
pub fn news_topics() -> Vec<NewsTopic> {
    use crate::ui::news;
    let year = news::mobile::year().or_else(news::saved_intake);
    news::alert_topics(year, chrono::Local::now().date_naive())
        .filter_map(|(f, name)| {
            Some(NewsTopic {
                flag: serde_json::to_value(f).ok()?.as_str()?.to_owned(),
                name: name.to_string(),
            })
        })
        .collect()
}
