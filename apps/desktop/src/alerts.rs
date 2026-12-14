use crate::{Result, platform, reminders};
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
    General,
    Forum,
    Quiet,
    Urgent,
}
use Flag::*;
pub const TOPICS: [(Flag, &str); 7] = [
    (Academic, "Học vụ"),
    (Scholarship, "Học bổng"),
    (Fees, "Học phí"),
    (Graduation, "Tốt nghiệp"),
    (Admin, "Rèn luyện & hành chính"),
    (Events, "Sự kiện"),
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
        };
        p.preset(Mode::Balanced);
        p
    }
}
impl Preferences {
    pub fn preset(&mut self, m: Mode) {
        self.flags.retain(|f| matches!(f, Quiet | Urgent));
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
            self.flags
                .extend([Forum, News, Academic, Scholarship, Fees, Graduation]);
        }
        if m == Mode::Full {
            self.flags.extend([AllStudents, Admin, Events, General]);
            self.task_hours.extend([1, 6, 72]);
            self.exam_hours.extend([168, 72]);
        }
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
    pub fn load() -> Result<Self> {
        match fs::read(platform::config_dir().join("alerts.json")) {
            Ok(bytes) => serde_json::from_slice::<Self>(&bytes)
                .ok()
                .filter(|p| p.start < 24 && p.end < 24)
                .ok_or("Không đọc được tuỳ chỉnh thông báo."),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(_) => Err("Không đọc được tuỳ chỉnh thông báo."),
        }
    }
    pub fn save(&self) -> Result<()> {
        let dir = platform::config_dir();
        let error = "Không lưu được tuỳ chỉnh thông báo.";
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
    fn quiet_boundaries_and_presets() {
        let mut p = Preferences::default();
        p.flags.insert(Quiet);
        assert!(p.quiet(23) && p.quiet(6) && !p.quiet(7));
        p.preset(Mode::Minimal);
        assert!(!p.has(News) && !p.has(Forum) && p.has(Quiet));
        p.preset(Mode::Full);
        assert_eq!(window(72 * 3600, &p.task_hours), 72);
        assert_eq!(window(3600, &p.task_hours), 1);
        assert_eq!(
            serde_json::from_slice::<Preferences>(&serde_json::to_vec(&p).unwrap()).unwrap(),
            p
        );
    }
}
