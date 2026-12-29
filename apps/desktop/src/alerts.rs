use crate::{Result, platform, reminders};
use chrono::{NaiveDateTime, Timelike};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, fs};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Flag {
    Enabled,
    Deadline,
    NewTask,
    ChangedTask,
    DueTask,
    Exams,
    NewExam,
    ChangedExam,
    DueExam,
    News,
    AllStudents,
    Academic,
    Scholarship,
    Fees,
    Graduation,
    Admin,
    Events,
    Jobs,
    General,
    Forum,
    Quiet,
    Urgent,
    // Lesson changes and deadlines moved by later posts; they stay as they are when a preset is picked.
    Lessons,
    LessonsAuto,
    Moves,
    MovesAuto, // Legacy settings only. Removed on load.
    ChangeAlert,
    // New documents and links in a course.
    Materials,
}
const CHANGES: [Flag; 4] = [Lessons, LessonsAuto, Moves, ChangeAlert];
use Flag::*;
pub const TOPICS: [(Flag, &str); 8] = [
    (Academic, "Học vụ"),
    (Scholarship, "Học bổng"),
    (Fees, "Học phí"),
    (Graduation, "Tốt nghiệp"),
    (Admin, "Rèn luyện & hành chính"),
    (Events, "Sự kiện"),
    (Jobs, "Thực tập & việc làm"),
    (General, "Tin chung"),
];
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Minimal,
    Balanced,
    Full,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Preferences {
    pub flags: BTreeSet<Flag>,
    pub task_hours: BTreeSet<i64>,
    pub exam_hours: BTreeSet<i64>,
    pub keywords: String,
    pub start: u32,
    pub end: u32,
    // 1 once the schedule-change switches exist, 2 once the course documents one does, so older
    // settings get them turned on.
    #[serde(default)]
    pub version: u8,
}
impl Default for Preferences {
    fn default() -> Self {
        let mut p = Self {
            flags: BTreeSet::from([Urgent]),
            task_hours: BTreeSet::new(),
            exam_hours: BTreeSet::new(),
            keywords: String::new(),
            start: 23,
            end: 7,
            version: 2,
        };
        p.flags.extend(CHANGES);
        p.preset(Mode::Balanced);
        p
    }
}
impl Preferences {
    pub fn preset(&mut self, m: Mode) {
        self.flags
            .retain(|f| matches!(f, Quiet | Urgent) || CHANGES.contains(f));
        self.flags.extend([
            Enabled,
            Deadline,
            NewTask,
            ChangedTask,
            DueTask,
            Exams,
            NewExam,
            ChangedExam,
            DueExam,
        ]);
        self.task_hours = BTreeSet::from([24]);
        self.exam_hours = BTreeSet::from([2, 24]);
        if m != Mode::Minimal {
            self.flags.extend([
                Forum,
                Materials,
                News,
                Academic,
                Scholarship,
                Fees,
                Graduation,
            ]);
        }
        if m == Mode::Full {
            self.flags
                .extend([AllStudents, Admin, Events, Jobs, General]);
            self.task_hours.extend([1, 6, 72]);
            self.exam_hours.extend([168, 72]);
        }
    }
    fn upgraded(mut self) -> Self {
        self.flags.remove(&MovesAuto);
        if self.version < 1 {
            self.flags.extend(CHANGES);
            self.version = 1;
        }
        if self.version < 2 {
            // Whoever follows the course forum also wants its new documents.
            if self.has(Forum) {
                self.flags.insert(Materials);
            }
            self.version = 2;
        }
        self
    }
    pub fn has(&self, f: Flag) -> bool {
        self.flags.contains(&f)
    }
    pub fn allows(&self, group: Flag, event: Flag) -> bool {
        self.has(Enabled) && self.has(group) && self.has(event)
    }
    pub fn quiet(&self, hour: u32) -> bool {
        self.has(Quiet)
            && if self.start > self.end {
                hour >= self.start || hour < self.end
            } else {
                (self.start..self.end).contains(&hour)
            }
    }
    /// The end of the quiet hours that hold `now`.
    pub fn quiet_end(&self, now: NaiveDateTime) -> NaiveDateTime {
        let end = now.date().and_hms_opt(self.end, 0, 0).unwrap_or(now);
        // A pass that started quiet may run on into the end hour; that end is today's.
        if now.hour() > self.end {
            end + chrono::Duration::days(1)
        } else {
            end
        }
    }
    /// A reminder for something still ahead when quiet hours end waits for them,
    /// unless it is within `urgent` seconds and urgent ones are let through.
    pub fn holds(&self, quiet: bool, now: NaiveDateTime, due: NaiveDateTime, urgent: i64) -> bool {
        quiet
            && !(self.has(Urgent) && (due - now).num_seconds() <= urgent)
            && due > self.quiet_end(now)
    }
    pub fn load() -> Result<Self> {
        match fs::read(platform::config_dir().join("alerts.json")) {
            Ok(bytes) => serde_json::from_slice::<Self>(&bytes)
                .ok()
                .filter(|p| p.start < 24 && p.end < 24)
                .map(Self::upgraded)
                .ok_or("Không đọc được tuỳ chỉnh thông báo."),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(_) => Err("Không đọc được tuỳ chỉnh thông báo."),
        }
    }
    pub fn save(&self) -> Result<()> {
        // A default panel shown after a read error must never overwrite the original.
        Self::load()?;
        let dir = platform::config_dir();
        let error = "Chưa lưu được tuỳ chỉnh thông báo. Kiểm tra quyền ghi rồi thử lại.";
        fs::create_dir_all(&dir).map_err(|_| error)?;
        reminders::save(
            &dir.join("alerts.json"),
            &serde_json::to_vec(self).map_err(|_| error)?,
        )
        .map_err(|_| error)
    }
}
pub const NONE: i64 = i64::MAX;
pub fn window(left: i64, hours: &BTreeSet<i64>) -> i64 {
    hours
        .iter()
        .copied()
        .find(|h| (1..=168).contains(h) && left <= h * 3600)
        .unwrap_or(NONE)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quiet_hours_hold_only_what_outlasts_them() {
        let at = |d, h, m| {
            chrono::NaiveDate::from_ymd_opt(2026, 12, d)
                .unwrap()
                .and_hms_opt(h, m, 0)
                .unwrap()
        };
        let mut p = Preferences::default();
        p.flags.insert(Quiet);
        // Across midnight: 23:59 the night before is held, a 6:00 deadline is not.
        assert!(p.holds(true, at(21, 23, 59), at(22, 23, 59), 3600));
        assert!(!p.holds(true, at(21, 23, 59), at(22, 6, 0), 3600));
        assert!(!p.holds(false, at(21, 23, 59), at(22, 23, 59), 3600));
        // Urgent ones pass, and a pass running into the end hour still holds.
        assert!(!p.holds(true, at(22, 6, 30), at(22, 7, 20), 3600));
        assert!(p.holds(true, at(22, 7, 0), at(22, 23, 59), 3600));
        // Within one day.
        (p.start, p.end) = (12, 14);
        assert_eq!(p.quiet_end(at(22, 13, 0)), at(22, 14, 0));
        // The same hour twice is never quiet.
        (p.start, p.end) = (7, 7);
        assert!((0..24).all(|h| !p.quiet(h)));
    }
    #[test]
    fn quiet_boundaries_and_presets() {
        let mut p = Preferences::default();
        p.flags.insert(Quiet);
        assert!(p.quiet(23) && p.quiet(6) && !p.quiet(7));
        p.flags.remove(&Moves);
        p.preset(Mode::Minimal);
        assert!(!p.has(News) && !p.has(Forum) && p.has(Quiet));
        assert!(p.has(Lessons) && !p.has(Moves));
        // Settings saved before these switches existed get them on; a later choice is kept.
        let old: Preferences = serde_json::from_str(
            r#"{"flags":["Enabled"],"task_hours":[],"exam_hours":[],"keywords":"","start":23,"end":7}"#,
        )
        .unwrap();
        assert!(old.upgraded().has(ChangeAlert));
        // Course documents follow the forum switch once; turning them off afterwards stays.
        let with = |flags: &str, version: u8| {
            serde_json::from_str::<Preferences>(&format!(
                r#"{{"flags":[{flags}],"task_hours":[],"exam_hours":[],"keywords":"","start":23,"end":7,"version":{version}}}"#
            ))
            .unwrap()
            .upgraded()
        };
        assert!(with(r#""Forum""#, 1).has(Materials));
        assert!(!with(r#""Enabled""#, 1).has(Materials));
        assert!(!with(r#""Forum""#, 2).has(Materials));
        let mut legacy = serde_json::to_value(&p).unwrap();
        legacy["flags"]
            .as_array_mut()
            .unwrap()
            .push("MovesAuto".into());
        assert_eq!(
            serde_json::from_value::<Preferences>(legacy)
                .unwrap()
                .upgraded(),
            p
        );
        p.preset(Mode::Full);
        assert_eq!(window(72 * 3600, &p.task_hours), 72);
        assert_eq!(window(3600, &p.task_hours), 1);
        assert_eq!(
            serde_json::from_slice::<Preferences>(&serde_json::to_vec(&p).unwrap()).unwrap(),
            p
        );
    }
}
