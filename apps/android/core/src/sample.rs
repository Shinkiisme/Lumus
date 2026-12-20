// "Thử dữ liệu mẫu": the desktop preview's data, shifted to this week, for the Android app to show
// without signing in. Nothing here reads or writes the data dirs or the network.
use crate::api::{Deadlines, NoticeInfo, SiteInfo, deadline, unix};
use crate::ui::exams::mobile::{self as exam_book, ExamBook};
use crate::ui::news::mobile::{self as news_book, NewsBook};
use crate::ui::portal::mobile::{self as portal_book, LessonDay, PortalInfo};
use crate::ui::subjects::mobile::{self as subject_book, SubjectDetail, SubjectList};
use chrono::{Duration, Local, NaiveDate};

/// The desktop preview shows this day as "today".
const BASE: (i32, u32, u32) = (2026, 12, 13);

#[derive(uniffi::Record)]
pub struct SampleData {
    pub deadlines: Deadlines,
    pub notices: Vec<NoticeInfo>,
    pub exams: ExamBook,
    pub news: NewsBook,
    pub subjects: SubjectList,
    pub details: Vec<SubjectDetail>,
    pub portal: PortalInfo,
    pub sites: Vec<SiteInfo>,
}

#[uniffi::export]
pub fn sample_data() -> SampleData {
    build(Local::now().date_naive())
}

/// The sample timetable for any range, in the shape of `lessons`.
#[uniffi::export]
pub fn sample_lessons(from: String, days: u32) -> Vec<LessonDay> {
    portal_book::sample_lessons(&from, days, Local::now().naive_local())
}

fn build(today: NaiveDate) -> SampleData {
    let shift = today - NaiveDate::from_ymd_opt(BASE.0, BASE.1, BASE.2).unwrap();
    let now = today.and_hms_opt(8, 0, 0).unwrap();
    let mut items = crate::preview::items();
    for i in &mut items {
        i.due += shift;
    }
    let (subjects, details) = subject_book::sample(today);
    SampleData {
        deadlines: Deadlines {
            synced: unix(now),
            items: items
                .into_iter()
                .filter(|i| i.due.date() >= today)
                .map(deadline)
                .collect(),
            failures: vec![],
            quiz_missing: false,
            epoch: 0,
        },
        notices: crate::preview::notices()
            .into_iter()
            .map(|(at, kind, body, link, content)| {
                let (content, anchors) = content.mobile();
                NoticeInfo {
                    at: at + shift.num_seconds(),
                    kind,
                    body: crate::reminders::tidy(&body),
                    link,
                    content,
                    anchors,
                }
            })
            .collect(),
        // The preview's exams sit on 16/12; move the first to three days from today.
        exams: exam_book::sample(
            (today + Duration::days(3) - NaiveDate::from_ymd_opt(2026, 12, 16).unwrap()).num_days(),
        ),
        news: news_book::sample(today),
        portal: PortalInfo {
            fetched: unix(now),
            terms: vec![subjects.current.clone()],
            classes: 4,
            ctda: false,
        },
        subjects,
        details,
        sites: crate::SITES
            .iter()
            .take(1)
            .map(|s| SiteInfo {
                key: s.key.into(),
                name: s.name.into(),
                url: s.url.into(),
                signed_in: true,
                enabled: true,
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sample_set_is_complete_and_never_in_the_past() {
        let today = Local::now().date_naive();
        let s = build(today);
        let due: Vec<i64> = s.deadlines.items.iter().map(|d| d.due).collect();
        assert!(due.len() >= 8 && due.windows(2).all(|w| w[0] <= w[1]));
        assert!(
            s.deadlines
                .items
                .iter()
                .all(|d| d.title.len() > 3 && !d.course.is_empty())
        );
        assert_eq!(s.notices.len(), 2);
        assert!(!s.exams.rows.is_empty());
        let now = Local::now().timestamp();
        assert!(s.exams.rows.iter().any(|r| r.at.is_some()));
        assert!(s.exams.rows.iter().all(|r| r.at.is_none_or(|at| at >= now)));
        assert_eq!(s.news.posts.len(), 5);
        assert_eq!(s.subjects.subjects.len(), 5);
        assert_eq!(s.details.len(), 5);
        assert!(
            s.subjects
                .subjects
                .iter()
                .all(|i| s.details.iter().any(|d| d.id == i.id))
        );
        assert!(s.sites.iter().all(|x| x.signed_in && x.enabled));
        // The timetable repeats weekly, so any week has lessons.
        let week = sample_lessons(today.to_string(), 7);
        assert_eq!(week.len(), 7);
        assert!(week.iter().map(|d| d.lessons.len()).sum::<usize>() >= 4);
    }
}
