use super::{Class, Mode};
use crate::{Studies, parse_course_term};
use chrono::{DateTime, Local};

pub(super) struct Decision {
    pub group: &'static str,
    pub reason: &'static str,
    pub follow: bool,
}

// Classroom uses free-form names. Only trust explicit semester codes.
fn parse_term(s: &str) -> Option<(i32, u8)> {
    parse_course_term(&s.to_uppercase().replace([' ', '/', '(', ')'], "_"))
}

pub(super) fn foreign_term(c: &Class, current: (i32, u8)) -> bool {
    parse_term(&c.name).is_some_and(|t| t != current)
        || parse_term(&c.section).is_some_and(|t| t != current)
}

pub(super) fn classify(c: &Class, studies: &Studies, now: DateTime<Local>, mode: Mode) -> Decision {
    if c.archived {
        return Decision {
            group: "Đã kết thúc",
            reason: "Đã lưu trữ trên Classroom",
            follow: false,
        };
    }
    let term = studies.term(now.date_naive());
    let term_at = |ts| {
        DateTime::from_timestamp(ts, 0).map(|t| studies.term(t.with_timezone(&Local).date_naive()))
    };
    let name = parse_term(&c.name);
    let section = parse_term(&c.section);
    let code = name.or(section);
    let conflict = name.zip(section).is_some_and(|(a, b)| a != b);
    let upcoming = c
        .work
        .iter()
        .any(|w| w.due.is_some_and(|d| d > now.timestamp()));
    let posted = c
        .work
        .iter()
        .any(|w| w.created.and_then(term_at) == Some(term));
    let created = c.created.and_then(term_at);
    let old = code.or(created).is_some_and(|t| t < term);
    let (group, reason, auto) = if conflict {
        (
            "Chưa xác định",
            "Tên lớp và phân lớp ghi hai học kỳ khác nhau",
            true,
        )
    } else if code.is_some_and(|t| t != term) && (posted || upcoming) {
        (
            "Chưa xác định",
            "Mã học kỳ khác nhưng có bài mới hoặc hạn sắp tới",
            true,
        )
    } else if code == Some(term) {
        ("Đang học", "Mã lớp thuộc học kỳ hiện tại", true)
    } else if upcoming {
        ("Đang học", "Có hạn nộp sắp tới", true)
    } else if posted {
        ("Có khả năng đang học", "Có bài đăng trong kỳ này", true)
    } else if old && created != Some(term) && c.work.iter().all(|w| w.created.is_some()) {
        (
            "Có thể đã kết thúc",
            "Lớp từ kỳ trước và chưa thấy bài mới",
            false,
        )
    } else {
        ("Chưa xác định", "Chưa đủ thông tin về học kỳ", true)
    };
    Decision {
        group,
        reason,
        follow: match mode {
            Mode::Auto => auto,
            Mode::Follow => true,
            Mode::Off => false,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::classroom::Work;
    use chrono::TimeZone;

    #[test]
    fn old_class_reappears_unless_switched_off() {
        let now = Local.with_ymd_and_hms(2026, 12, 17, 12, 0, 0).unwrap();
        let check = |c: &Class, mode| classify(c, &Studies::default(), now, mode);
        let mut c = Class::default();
        assert!(check(&c, Mode::Auto).follow);
        c.name = "HK2_25-26".into();
        assert!(!check(&c, Mode::Auto).follow);
        assert!(check(&c, Mode::Follow).follow);
        c.work.push(Work {
            created: Some(now.timestamp() - 3600),
            ..Work::default()
        });
        assert!(check(&c, Mode::Auto).follow);
        assert_eq!(check(&c, Mode::Auto).group, "Chưa xác định");
        assert!(!check(&c, Mode::Off).follow);
        c.work[0].created = None;
        c.work[0].due = Some(now.timestamp() + 5);
        assert!(check(&c, Mode::Auto).follow);
        c.archived = true;
        assert!(!check(&c, Mode::Follow).follow);
        c.archived = false;
        assert!(check(&c, Mode::Auto).follow);
    }

    #[test]
    fn recalculate_on_term_change_and_classify_in_local_time() {
        let start = Local.with_ymd_and_hms(2026, 12, 17, 12, 0, 0).unwrap();
        let next = Local.with_ymd_and_hms(2027, 3, 1, 12, 0, 0).unwrap();
        let studies = Studies::default();
        let mut c = Class {
            section: "CQ2627HK1_CSC10007".into(),
            ..Class::default()
        };
        assert_eq!(classify(&c, &studies, start, Mode::Auto).group, "Đang học");
        assert!(!classify(&c, &studies, next, Mode::Auto).follow);
        c.name = "HK2_26-27".into();
        assert_eq!(
            classify(&c, &studies, next, Mode::Auto).group,
            "Chưa xác định"
        );
        let mut first = next.date_naive();
        while studies.term(first.pred_opt().unwrap()) == studies.term(next.date_naive()) {
            first = first.pred_opt().unwrap();
        }
        let ts = first
            .and_hms_opt(0, 15, 0)
            .unwrap()
            .and_local_timezone(Local)
            .earliest()
            .unwrap()
            .timestamp();
        let c = Class {
            created: Some(start.timestamp()),
            work: vec![Work {
                created: Some(ts),
                ..Work::default()
            }],
            ..Class::default()
        };
        assert_eq!(
            classify(&c, &studies, next, Mode::Auto).group,
            "Có khả năng đang học"
        );
    }

    #[test]
    fn foreign_term_detects_other_and_conflicting_semesters() {
        let same = Class {
            name: "CTDL".into(),
            section: "CQ2627HK1_CSC10007".into(),
            ..Class::default()
        };
        assert!(!foreign_term(&same, (2026, 1)));
        assert!(foreign_term(&same, (2026, 2)));

        let conflicting = Class {
            name: "CTDL HK2 25-26".into(),
            section: "HK1 26-27".into(),
            ..Class::default()
        };
        assert!(foreign_term(&conflicting, (2026, 1)));

        let plain = Class {
            name: "Cấu trúc dữ liệu".into(),
            ..Class::default()
        };
        assert!(!foreign_term(&plain, (2026, 1)));
    }
}
