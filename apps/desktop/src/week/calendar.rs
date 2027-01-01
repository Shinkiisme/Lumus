use super::*;
use planner::{Block, Kind};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

pub(super) struct Week {
    pub days: [Vec<Block>; 7],
    pub palette: BTreeMap<String, usize>,
    pub connected: bool,
    pub next: Option<String>,
    pub heading: String,
    pub due: Option<Item>,
    pub countdown: bool,
}

fn items(path: &std::path::Path, sites: &[Site]) -> Result<Vec<Item>> {
    const ERROR: &str = "Không đọc được hạn nộp.";
    match fs::read(path) {
        Ok(bytes) => {
            let (_, mut list) = agenda::unpack(&bytes).ok_or(ERROR)?;
            list.retain(|i| sites.contains(&i.site));
            Ok(list)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(_) => Err(ERROR),
    }
}

impl Week {
    pub fn read(now: NaiveDateTime, start: NaiveDate, studies: Studies) -> Result<Self> {
        let sites = crate::synced_sites(&studies, &crate::saved_off());
        let portal = portal::strict_load()?;
        let changes = adjust::strict_load()?;
        let ended = subjects::Ended::load()?;
        let completed = agenda::completed()?;
        let exams = exams::scheduled(&studies, &sites, now, &portal, &changes)?;
        let mut work = items(&cache_path(), &sites)?;
        work.extend(crate::classroom::reminder_items()?.rows);
        work.extend(personal::load()?.iter().filter_map(personal::Entry::item));
        agenda::aim(&mut work, &agenda::marks()?, now);
        work.retain(|i| today::keep(i, now));
        let today = now.date();
        let palette = planner::palette(
            today,
            &portal.classes,
            exams.iter().map(|e| e.2.as_str()),
            &work,
            false,
        );
        let due = work
            .into_iter()
            .filter(|i| {
                i.due > now
                    && i.status != Status::Submitted
                    && !completed.contains(&i.completion_key())
            })
            .min_by_key(Item::cursor);
        let blocks = |day| {
            let lessons = adjust::lessons(&portal.classes, &changes, day, &ended);
            let tests = exams
                .iter()
                .filter(|e| e.1.date() == day)
                .map(|e| (e.1, e.2.as_str(), e.4.clone()));
            let mut list = planner::blocks(day, lessons, false, tests);
            list.sort_by_key(|b| (b.start, b.end));
            list
        };
        let open = |day| {
            blocks(day)
                .into_iter()
                .filter(|b| !completed.contains(&b.key))
                .collect::<Vec<_>>()
        };
        let current = open(today);
        let upcoming = current.iter().find(|b| b.end > now.time());
        let (next, heading) = if let Some(b) = upcoming {
            let (time, _) = today::countdown(today.and_time(b.start), today.and_time(b.end), now);
            let when = if b.start <= now.time() {
                "nữa là hết tiết"
            } else if b.kind == Kind::Exam {
                "đến giờ thi"
            } else {
                "đến giờ học"
            };
            (Some(key(today, b)), format!("{time} {when}"))
        } else if let Some((day, b)) =
            today::next_day(today, exams.iter().map(|e| e.1.date()), open)
        {
            let name = if day == today.succ_opt().unwrap() {
                "ngày mai".into()
            } else {
                day.format("%d/%m").to_string()
            };
            (
                Some(key(day, &b)),
                if current.is_empty() {
                    today::coming_up(
                        b.kind == Kind::Exam,
                        &b.start.format("%H:%M").to_string(),
                        &name,
                    )
                } else {
                    "Hôm nay xong rồi".into()
                },
            )
        } else {
            (
                None,
                today::day_over(
                    current.iter().any(|b| b.kind == Kind::Lesson),
                    current.iter().any(|b| b.kind == Kind::Exam),
                )
                .into(),
            )
        };
        let days = std::array::from_fn(|i| blocks(start + chrono::Days::new(i as u64)));
        Ok(Self {
            days,
            palette,
            connected: !portal.classes.is_empty() || !exams.is_empty() || portal.fetched > 0,
            next,
            heading,
            due,
            countdown: upcoming.is_some(),
        })
    }
}

// Use the same identity as Lịch, without sending the lesson key (which contains a name).
pub(super) fn key(day: NaiveDate, b: &Block) -> String {
    format!("{:x}", Sha256::digest(format!("{:?}", b.pick(day))))
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Target {
    Ask,
    Day(NaiveDate, Option<String>),
}
impl Target {
    pub(crate) fn parse(s: &str) -> Option<Self> {
        if s == "week/ask" {
            return Some(Self::Ask);
        }
        let mut parts = s.strip_prefix("week/")?.split('/');
        let date = parts.next()?;
        let day = date.parse::<NaiveDate>().ok()?;
        if !(1900..=9999).contains(&day.year()) || date != day.to_string() {
            return None;
        }
        let key = parts.next();
        if parts.next().is_some()
            || key.is_some_and(|k| k.len() != 64 || !k.bytes().all(|c| c.is_ascii_hexdigit()))
        {
            return None;
        }
        Some(Self::Day(day, key.map(str::to_owned)))
    }
    pub(super) fn link(&self) -> String {
        match self {
            Self::Ask => "week/ask".into(),
            Self::Day(day, None) => format!("week/{day}"),
            Self::Day(day, Some(key)) => format!("week/{day}/{key}"),
        }
    }
}

impl App {
    pub(in crate::ui) fn open_link(&mut self, link: &str) -> Task<Msg> {
        let Some(target) = Target::parse(link) else {
            if !link.starts_with("week/") {
                self.show(link)
            }
            return Task::none();
        };
        self.splash = None;
        self.clear_popup();
        self.guide.close();
        self.picker = None;
        self.alerts.editing = false;
        self.popup = switch(false);
        self.suggestion = None;
        match target {
            Target::Ask if self.insight.asking() && self.chat_available() => {
                widget::operation::focus("ask-lumus")
            }
            Target::Ask => self.ask_lumus(),
            Target::Day(day, id) => {
                if self.insight.asking() {
                    let _ = self.insight(intelligence_ui::Action::Mode(
                        intelligence_ui::Mode::Minimized,
                    ));
                }
                let task = self.update(Msg::Section(EXAMS));
                self.day = None;
                self.calendar_week = true;
                self.calendar_date = day;
                self.cal_open = Some(
                    id.and_then(|id| {
                        // On cold launch the asynchronous exam cache may still be loading.
                        if let Some(block) = self.blocks(day).iter().find(|b| key(day, b) == id) {
                            return Some(block.pick(day));
                        }
                        let sites = crate::synced_sites(&self.studies, &self.off);
                        let tests = exams::scheduled(
                            &self.studies,
                            &sites,
                            self.now,
                            &self.portal,
                            &self.changes,
                        )
                        .ok()?;
                        let tests = tests
                            .iter()
                            .filter(|e| e.1.date() == day)
                            .map(|e| (e.1, e.2.as_str(), String::new()));
                        planner::blocks(day, vec![], false, tests)
                            .iter()
                            .find(|b| key(day, b) == id)
                            .map(|b| b.pick(day))
                    })
                    .unwrap_or(planner::CalPick::Day(day)),
                );
                task
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn launch_targets_are_strict_and_do_not_send_names() {
        for bad in [
            "week/2027-01-01/private",
            "week/2027-02-29",
            "week/ask/",
            "week/2027-1-1",
            "week/0001-01-01",
            "week/2027-01-01/",
        ] {
            assert_eq!(Target::parse(bad), None);
        }
        let (mut app, _) = App::new(true);
        let (day, b) = app.next_day_with_blocks().unwrap();
        let target = Target::Day(day, Some(key(day, &b)));
        let link = target.link();
        assert!(!link.contains(&b.title));
        assert_eq!(Target::parse(&link), Some(target));
        let _ = app.open_link(&link);
        assert_eq!(app.cal_open, Some(b.pick(day)));
        assert_eq!(app.section, EXAMS);
        assert_eq!(app.calendar_date, day);
        let _ = app.open_link("week/ask");
        assert!(app.insight.asking());
        let _ = app.open_link(&format!("week/{day}/{}", "0".repeat(64)));
        assert!(!app.insight.asking());
        assert_eq!(app.cal_open, Some(planner::CalPick::Day(day)));
    }
    #[test]
    fn desktop_cache_alone_and_disabled_sites() {
        let path = std::env::temp_dir()
            .join(format!("lumus-week-{}", std::process::id()))
            .join("items.json");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let sample = preview::items();
        let rows = agenda::pack(Local::now().naive_local(), &sample);
        fs::write(&path, rows).unwrap();
        assert!(!items(&path, &SITES).unwrap().is_empty());
        assert!(items(&path, &[]).unwrap().is_empty());
        fs::write(&path, b"[").unwrap();
        assert!(items(&path, &SITES).is_err());
    }
}
