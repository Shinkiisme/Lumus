use super::*;
use regex_lite::Regex;
use std::sync::LazyLock;

#[derive(Clone, Debug)]
pub(in crate::ui) struct Hint {
    pub(in crate::ui) source: Option<(String, String)>,
    pub(in crate::ui) expired: bool,
    pub(in crate::ui) date: String,
    pub(in crate::ui) time: String,
    pub(in crate::ui) quote: String,
}

// Only suggest explicit dates near an end-of-period cue. Do not infer a year
// from the publication date or a time from the user's reminder preferences.
pub(in crate::ui) fn deadlines(title: &str, body: &str, now: NaiveDateTime) -> Vec<Hint> {
    static DATE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\b(\d{1,2})(?:\s*[/.-]\s*| thang )(\d{1,2})(?:\s*[/.-]\s*| nam )(20\d\d)\b")
            .unwrap()
    });
    static CUE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"\b(?:han (?:chot|cuoi|nop|dang ky|dong|thanh toan|nhan|xac nhan|bo sung|gui|hoan tat|hoan thanh|lam thu tuc)",
            r"|thoi han|cham nhat|muon nhat|het han|ket thuc|den het|den ngay|truoc ngay|nop truoc|han:|den \d|truoc \d|den $|truoc $)"
        )).unwrap()
    });
    static BEFORE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\b(\d{1,2}) *(?:h|gio|:) *(\d{2})? *(?:phut|p)? *,? *(?:ngay *)?$").unwrap()
    });
    static AFTER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^[ ,(]*(?:(?:luc|vao luc) )?(\d{1,2}) *(?:h|gio|:) *(\d{2})?\b").unwrap()
    });
    let mut hints = Vec::new();
    for source in [title, body] {
        let tokens: Vec<_> = source.split_whitespace().collect();
        let text = normalize(&tokens.join(" "));
        let mut last = 0;
        for cap in DATE.captures_iter(&text) {
            let m = cap.get(0).unwrap();
            let prefix = &text[last..m.start()];
            last = m.end();
            let before = prefix
                .rsplit([';', '!', '?'])
                .next()
                .unwrap()
                .rsplit(". ")
                .next()
                .unwrap();
            let Some(cue) = CUE.find_iter(before).last() else {
                continue;
            };
            let context = &before[cue.start()..];
            if context.len() > 100
                || context.contains("quyet dinh so ")
                || context.split_whitespace().any(|w| w == "tu")
            {
                continue;
            }
            let Some(day) = NaiveDate::from_ymd_opt(
                cap[3].parse().unwrap(),
                cap[2].parse().unwrap(),
                cap[1].parse().unwrap(),
            ) else {
                continue;
            };
            let mut expired = day < now.date();
            let time = BEFORE
                .captures(before)
                .or_else(|| AFTER.captures(&text[m.end()..]));
            let mut end = m.end();
            let time = if let Some(t) = time {
                let Some(clock) = day.and_hms_opt(
                    t[1].parse().unwrap(),
                    t.get(2).map_or(0, |v| v.as_str().parse().unwrap()),
                    0,
                ) else {
                    continue;
                };
                expired = clock <= now;
                if let Some(tail) = AFTER.find(&text[end..]) {
                    end += tail.end();
                }
                clock.format("%H:%M").to_string()
            } else {
                String::new()
            };
            let date = day.format("%d/%m/%Y").to_string();
            if hints
                .iter()
                .any(|h: &Hint| h.date == date && h.time == time)
            {
                continue;
            }
            // Map normalized word positions back to the original accented text.
            let start = text[..m.start() - context.len()].split_whitespace().count();
            let stop = text[..end].split_whitespace().count();
            // Keep the subject and cohort of a date range, not just its last date.
            let nearby = &tokens[start.saturating_sub(22)..start];
            let context_start = nearby
                .iter()
                .rposition(|s| s.ends_with(['.', '!', '?']))
                .map_or(0, |i| i + 1);
            let context = &nearby[context_start..];
            let start = if context.iter().any(|s| normalize(s) == "tu") {
                start - context.len()
            } else {
                start
            };
            let quote = tokens[start..stop].join(" ");
            hints.push(Hint {
                expired,
                date,
                time,
                quote,
                source: None,
            });
        }
    }
    hints
}

#[test]
fn detects_end_dates_and_preserves_missing_hours() {
    let now = exams::typed("14:00 15/12/2026").unwrap();
    let hits = deadlines(
        "Ngày đăng 15/12/2026",
        "Đăng ký từ ngày 16/12/2026 đến 17h30 ngày 21/12/2026. Hạn nộp ngày 22 tháng 12 năm 2026. Chậm nhất ngày 24-12-2026 lúc 9:15.",
        now,
    );
    assert_eq!(hits.len(), 3);
    assert_eq!(hits[0].time, "17:30");
    assert!(hits[0].quote.contains("đến 17h30"));
    assert_eq!(hits[1].date, "22/12/2026");
    assert!(hits[1].time.is_empty());
    assert_eq!(hits[2].time, "09:15");
    assert!(hits.iter().all(|h| !h.expired));
    let hits = deadlines(
        "Hạn nộp 31/02/2027",
        "Hạn nộp 14/12/2026. Hạn nộp 14h ngày 15/12/2026. Lễ trao giải 20/12/2026. Hạn cuối 15/12/2026.",
        now,
    );
    assert_eq!(hits.len(), 3);
    assert!(hits[0].expired && hits[1].expired && !hits[2].expired);
}

#[test]
fn tuition_deadline_excludes_the_cited_decision_date() {
    let hits = deadlines(
        "",
        "Hạn đóng học phí theo Quyết định số 2165/QĐ-KHTN ngày 26/10/2023 đến ngày 10/12/2026.",
        exams::typed("14:00 15/12/2026").unwrap(),
    );
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].date, "10/12/2026");
}
