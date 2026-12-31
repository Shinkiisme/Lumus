// The timetable for Android: the desktop's Portal page script runs in the app's WebView, and the
// lessons of a week come from the same saved snapshot and applied changes as the desktop's.
use super::*;
use crate::api::{LumusError, unix};

#[derive(uniffi::Record)]
pub struct LessonInfo {
    pub code: String,
    pub name: String,
    pub details: String,
    pub kind: String,
    pub group: String,
    pub room: String,
    pub note: String,
    pub start: i64,
    pub end: i64,
    pub off: bool,
    /// For `edit_form`; empty for a sample.
    #[uniffi(default = "")]
    pub id: String,
    /// The student changed this lesson.
    #[uniffi(default = false)]
    pub mine: bool,
}

#[derive(uniffi::Record)]
pub struct LessonDay {
    // "2026-12-14".
    pub date: String,
    pub lessons: Vec<LessonInfo>,
}

#[derive(uniffi::Record)]
pub struct PortalInfo {
    // 0 until the Portal was read.
    pub fetched: i64,
    pub terms: Vec<String>,
    pub classes: u32,
    pub ctda: bool,
}

fn info(data: &Data, ctda: bool) -> PortalInfo {
    PortalInfo {
        fetched: chrono::DateTime::from_timestamp(data.fetched, 0)
            .filter(|_| data.fetched > 0)
            .map_or(0, |t| unix(t.naive_utc())),
        terms: data.terms.clone(),
        classes: data.classes.len() as u32,
        ctda,
    }
}

#[uniffi::export]
pub fn portal_info() -> PortalInfo {
    let studies = Studies::saved();
    info(&active_load(&studies), studies.is_fit_ctda())
}

/// The page script for the Portal, asking for this term and the next.
#[uniffi::export]
pub fn portal_script() -> String {
    script_for(&Studies::saved())
}

fn script_for(studies: &Studies) -> String {
    if studies.is_fit_ctda() {
        return include_str!("../../../../desktop/src/bin/ctda.js").replace(
            "__CURRENT__",
            &ctda::current(studies, Local::now().date_naive()),
        );
    }
    let asked: Vec<String> = term_pair(studies.term(Local::now().date_naive()))
        .into_iter()
        .map(|t| names(t).0)
        .collect();
    include_str!("../../../../desktop/src/bin/portal.js")
        .replace("__TERMS__", &format!("{asked:?}"))
}

/// Warm the session cache during the Portal page requests.
#[uniffi::export]
pub fn portal_prepare() {
    let sites = crate::synced_sites(&Studies::saved(), &crate::saved_off());
    course_dates(sites, Local::now().naive_local());
}

/// Saves what the page script read.
#[uniffi::export]
pub fn portal_save(answer: String) -> std::result::Result<PortalInfo, LumusError> {
    let studies = Studies::saved();
    if studies.is_fit_ctda() {
        let data = ctda::import(answer.as_bytes(), &studies, Local::now().naive_local())?;
        save(&data)?;
        super::exams::mobile::forget();
        return Ok(info(&data, true));
    }
    let sites = crate::synced_sites(&studies, &crate::saved_off());
    let now = Local::now().naive_local();
    let raw: Raw = serde_json::from_str(&answer).map_err(|_| READ)?;
    let asked = term_pair(studies.term(now.date())).map(|t| names(t).0);
    let dates = if raw.error.is_none() {
        course_dates(sites, now)
    } else {
        vec![]
    };
    let data = parse(raw, &asked, &dates, now)?;
    save(&data)?;
    super::exams::mobile::forget();
    Ok(info(&data, false))
}

/// Distinct, sorted subject names overlapping `[ref_date - 45d, ref_date + 45d]`
/// so the Android timetable keeps a stable per-subject palette across weeks.
#[uniffi::export]
pub fn timetable_subjects(ref_date: String) -> Vec<String> {
    let data = active_load(&Studies::saved());
    subjects_for_classes(&data.classes, &ref_date)
}

/// Distinct, sorted subject names for sample timetable mode.
#[uniffi::export]
pub fn sample_timetable_subjects(ref_date: String) -> Vec<String> {
    let data = Data::preview(Local::now().naive_local());
    subjects_for_classes(&data.classes, &ref_date)
}

fn subjects_for_classes(classes: &[Class], ref_date: &str) -> Vec<String> {
    let ref_day = NaiveDate::parse_from_str(ref_date, "%Y-%m-%d")
        .unwrap_or_else(|_| Local::now().date_naive());
    let win_start = ref_day - chrono::Days::new(45);
    let win_end = ref_day + chrono::Days::new(45);
    let mut names = std::collections::BTreeSet::new();
    for c in classes {
        if c.from <= win_end && c.until >= win_start && !c.name.trim().is_empty() {
            names.insert(c.name.clone());
        }
    }
    if names.is_empty() {
        for c in classes {
            if !c.name.trim().is_empty() {
                names.insert(c.name.clone());
            }
        }
    }
    names.into_iter().collect()
}

/// The lessons of `days` days from `from` ("2026-12-14"), with the applied changes.
#[uniffi::export]
pub fn lessons(from: String, days: u32) -> Vec<LessonDay> {
    let data = active_load(&Studies::saved());
    let changes = super::adjust::load();
    let ended = super::subjects::Ended::load().unwrap_or_default();
    lesson_days(&data.classes, &changes, &ended, &from, days)
}

/// The sample timetable of the desktop preview, for the same range; reads and writes nothing.
pub(crate) fn sample_lessons(from: &str, days: u32, now: NaiveDateTime) -> Vec<LessonDay> {
    let data = Data::preview(now);
    lesson_days(&data.classes, &[], &Default::default(), from, days)
}

fn lesson_kind(kind: &str) -> &str {
    match kind {
        "LT" => "Lý thuyết",
        "TH" => "Thực hành",
        _ => kind,
    }
}

fn lesson_days(
    classes: &[Class],
    changes: &[super::adjust::Adjust],
    ended: &super::subjects::Ended,
    from: &str,
    days: u32,
) -> Vec<LessonDay> {
    let Ok(first) = NaiveDate::parse_from_str(from, "%Y-%m-%d") else {
        return vec![];
    };
    first
        .iter_days()
        .take(days.min(62) as usize)
        .map(|day| LessonDay {
            date: day.to_string(),
            lessons: super::adjust::lessons(classes, changes, day, ended)
                .into_iter()
                .map(|l| {
                    let note = l.note.filter(|_| !l.off).unwrap_or("");
                    let kind = lesson_kind(l.kind);
                    let room = place(l.room);
                    LessonInfo {
                        code: l.code.into(),
                        name: l.name.into(),
                        details: [note, kind, l.group, &room]
                            .into_iter()
                            .filter(|s| !s.is_empty())
                            .collect::<Vec<_>>()
                            .join(", "),
                        kind: kind.into(),
                        group: l.group.into(),
                        room,
                        note: note.into(),
                        start: unix(day.and_time(l.start)),
                        end: unix(day.and_time(l.end)),
                        off: l.off,
                        id: format!("l:{}", l.id),
                        mine: l.mine,
                    }
                })
                .collect(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn expands_known_lesson_kinds() {
        assert_eq!(super::lesson_kind("LT"), "Lý thuyết");
        assert_eq!(super::lesson_kind("TH"), "Thực hành");
        assert_eq!(super::lesson_kind("Seminar"), "Seminar");
    }

    #[test]
    fn the_page_script_asks_for_this_term_and_the_next() {
        let script = super::script_for(&crate::Studies::default());
        let asked: Vec<String> = super::terms(chrono::Local::now().date_naive())
            .into_iter()
            .map(|t| super::names(t).0)
            .collect();
        assert!(!script.contains("__TERMS__"));
        assert!(script.contains(&format!("const TERMS = {asked:?};")));
    }

    #[test]
    fn timetable_subjects_returns_sorted_distinct_names() {
        let now = chrono::Local::now().naive_local();
        let data = super::Data::preview(now);
        let names = super::subjects_for_classes(&data.classes, &now.date().to_string());
        assert_eq!(names.len(), 7);
        assert!(names.windows(2).all(|w| w[0] < w[1]));
    }
}
