// What a student can say about something Lumus worked out by itself, asked right where it is
// shown. Both apps use this one list, and send the result through the form of "Góp ý và báo lỗi".

/// Where the result was shown.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    /// An answer of Hỏi Lumus.
    Chat,
    /// A deadline taken from a notice, added or proposed.
    Deadline,
    /// Notices put together in one card.
    Group,
    /// A class moved, cancelled or made up because of a notice.
    Schedule,
    /// What Quét read from a picture or a text.
    Scan,
    /// The list of what a hand-in needs.
    Submission,
    /// A notice Lumus made nothing of.
    Missed,
}
/// A ready-made reason: a name that never changes, for counting, and the words on the button.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Reason {
    pub code: &'static str,
    pub label: &'static str,
}
const fn reason(code: &'static str, label: &'static str) -> Reason {
    Reason { code, label }
}
const OTHER: Reason = reason("other", "Khác");
const LONGEST: usize = 1900;
const NOTE: usize = 300;

impl Place {
    pub const ALL: [Self; 7] = [
        Self::Chat,
        Self::Deadline,
        Self::Group,
        Self::Schedule,
        Self::Scan,
        Self::Submission,
        Self::Missed,
    ];
    pub fn code(self) -> &'static str {
        match self {
            Self::Chat => "chat",
            Self::Deadline => "deadline",
            Self::Group => "group",
            Self::Schedule => "schedule",
            Self::Scan => "scan",
            Self::Submission => "submission",
            Self::Missed => "missed",
        }
    }
    pub fn question(self) -> &'static str {
        match self {
            Self::Missed => "Lumus bỏ sót gì?",
            _ => "Sai ở đâu?",
        }
    }
    pub fn reasons(self) -> &'static [Reason] {
        match self {
            Self::Chat => {
                const {
                    &[
                        reason("intent", "Hiểu sai câu hỏi"),
                        reason("course", "Sai môn"),
                        reason("time", "Sai ngày giờ"),
                        reason("missing", "Thiếu kết quả"),
                        reason("stale", "Thông tin cũ"),
                        OTHER,
                    ]
                }
            }
            Self::Deadline => {
                const {
                    &[
                        reason("time", "Sai ngày giờ"),
                        reason("not_deadline", "Không phải hạn nộp"),
                        reason("not_mine", "Không dành cho mình"),
                        reason("duplicate", "Đã có rồi"),
                        OTHER,
                    ]
                }
            }
            Self::Group => {
                const {
                    &[
                        reason("different", "Hai tin khác nhau"),
                        reason("course", "Sai môn"),
                        reason("change", "Báo thay đổi sai"),
                        OTHER,
                    ]
                }
            }
            Self::Schedule => {
                const {
                    &[
                        reason("time", "Sai ngày giờ"),
                        reason("room", "Sai phòng"),
                        reason("not_mine", "Không phải lớp mình"),
                        reason("no_change", "Không có thay đổi"),
                        OTHER,
                    ]
                }
            }
            Self::Scan => {
                const {
                    &[
                        reason("text", "Đọc sai chữ"),
                        reason("time", "Sai ngày giờ"),
                        reason("course", "Sai môn"),
                        reason("missing", "Bỏ sót nội dung"),
                        OTHER,
                    ]
                }
            }
            Self::Submission => {
                const {
                    &[
                        reason("wrong", "Yêu cầu sai"),
                        reason("missing", "Thiếu yêu cầu"),
                        reason("file", "Nhận sai tệp"),
                        OTHER,
                    ]
                }
            }
            Self::Missed => {
                const {
                    &[
                        reason("deadline", "Hạn nộp"),
                        reason("schedule", "Đổi lịch học"),
                        reason("exam", "Lịch thi"),
                        reason("duplicate", "Tin trùng chưa gộp"),
                        OTHER,
                    ]
                }
            }
        }
    }
}

/// One report. Only `place` and `reason` always go out; the rest is what the caller has.
#[derive(Clone, Default, Debug)]
pub struct Report<'a> {
    /// How the result came about, in Lumus' own words: "tự thêm", "đề xuất", the kind of question.
    pub how: &'a str,
    /// Address of a public school post. Never a Courses or Classroom address.
    pub public_link: &'a str,
    /// What the student typed under "Khác".
    pub note: &'a str,
    /// What Lumus showed, only when the student ticked "Gửi kèm nội dung này".
    pub content: &'a str,
}

/// The text that is sent. The screen shows exactly this before Gửi. None for an unknown reason.
pub fn text(place: Place, reason: &str, report: &Report<'_>) -> Option<String> {
    let reason = place.reasons().iter().find(|r| r.code == reason)?;
    let mut out = format!(
        "AI/{}/{}\nLý do: {}",
        place.code(),
        reason.code,
        reason.label
    );
    let note: String = report.note.trim().chars().take(NOTE).collect();
    for (name, value) in [
        ("Cách tạo", report.how.trim().to_owned()),
        ("Tin gốc", report.public_link.trim().to_owned()),
        ("Ghi chú", mask(&note)),
        ("Nội dung", mask(report.content.trim())),
    ] {
        if !value.is_empty() {
            out.push_str(&format!("\n{name}: {value}"));
        }
    }
    Some(out.chars().take(LONGEST).collect())
}

// Hides addresses and long numbers: e-mail, student number, phone. Dates and room names stay.
fn mask(text: &str) -> String {
    text.split_inclusive(char::is_whitespace)
        .map(|word| {
            let bare = word.trim_end();
            let digits = bare.chars().filter(char::is_ascii_digit).count();
            let dated = bare.contains('/') || bare.contains(':');
            if bare.contains('@') || digits >= 7 && !dated || bare.contains("://") {
                format!("…{}", &word[bare.len()..])
            } else {
                word.to_owned()
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_place_offers_a_few_distinct_reasons_and_a_free_one() {
        for place in Place::ALL {
            let all = place.reasons();
            assert!((4..=6).contains(&all.len()), "{place:?}");
            assert_eq!(all.last(), Some(&OTHER), "{place:?}");
            for (i, r) in all.iter().enumerate() {
                assert!(all[..i].iter().all(|o| o.code != r.code), "{place:?}");
                assert!(text(place, r.code, &Report::default()).is_some());
            }
        }
    }

    #[test]
    fn a_report_says_no_more_than_the_student_chose() {
        let plain = text(Place::Chat, "time", &Report::default()).unwrap();
        assert_eq!(plain, "AI/chat/time\nLý do: Sai ngày giờ");
        assert_eq!(text(Place::Chat, "room", &Report::default()), None);
        let full = text(
            Place::Deadline,
            "other",
            &Report {
                how: "tự thêm",
                public_link: "https://www.fit.hcmus.edu.vn/tin/123",
                note: "gọi 0901234567",
                content: "Hạn 17:00 05/01/2027 phòng F206\nan@student.hcmus.edu.vn 24123456 https://courses/x?d=1",
            },
        )
        .unwrap();
        assert_eq!(
            full,
            "AI/deadline/other\nLý do: Khác\nCách tạo: tự thêm\n\
             Tin gốc: https://www.fit.hcmus.edu.vn/tin/123\nGhi chú: gọi …\n\
             Nội dung: Hạn 17:00 05/01/2027 phòng F206\n… … …"
        );
    }

    #[test]
    fn a_long_report_fits_the_form() {
        let long = "ơ ".repeat(5000);
        let report = Report {
            note: &long,
            content: &long,
            ..Report::default()
        };
        let sent = text(Place::Scan, "text", &report).unwrap();
        assert_eq!(sent.chars().count(), LONGEST);
    }
}
