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
            r"|thoi han|cham nhat|muon nhat|het han|ket thuc|den het|het ngay|den ngay|truoc ngay|nop truoc|han:|den \d|truoc \d|den $|truoc $)"
        )).unwrap()
    });
    static BEFORE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"\b(\d{1,2}) *(?:h|gio|g|:) *(\d{2})? *(?:phut|p)? *,? *",
            r"(?:(?:thu (?:hai|ba|tu|nam|sau|bay|[2-7])|chu nhat) *,? *)?(?:ngay *)?$"
        ))
        .unwrap()
    });
    static AFTER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^[ ,(]*(?:(?:luc|vao luc) )?(\d{1,2}) *(?:h|gio|g|:) *(\d{2})?\b").unwrap()
    });
    let mut hints = Vec::new();
    for source in [title, body] {
        let tokens: Vec<_> = source.split_whitespace().collect();
        let text = normalize(&tokens.join(" "));
        // "từ" (from) starts a range; "Tư" and "tư vấn" only look like it without accents.
        let from = |i: usize| {
            use unicode_normalization::UnicodeNormalization;
            let bare = |s: &str| {
                s.trim_matches(|c: char| !c.is_alphanumeric())
                    .nfc()
                    .collect::<String>()
                    .to_lowercase()
            };
            let word = bare(tokens[i]);
            word == "từ"
                || (word == "tu" && tokens.get(i + 1).is_none_or(|next| bare(next) != "van"))
        };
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
            let words = |end: usize| text[..end].split_whitespace().count();
            if context.len() > 100
                || context.contains("quyet dinh so ")
                || (words(m.start() - context.len())..words(m.start())).any(from)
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
                let hour = t[1].parse().unwrap();
                let minute = t.get(2).map_or(0, |v| v.as_str().parse().unwrap());
                if let Some(tail) = AFTER.find(&text[end..]) {
                    end += tail.end();
                }
                // "24:00" means the end of that day.
                let clock = match (hour, minute) {
                    (24, 0) => day.and_hms_opt(23, 59, 0),
                    _ => day.and_hms_opt(hour, minute, 0),
                };
                clock.map_or_else(String::new, |clock| {
                    expired = clock <= now;
                    clock.format("%H:%M").to_string()
                })
            } else if ["den het", "het ngay"]
                .iter()
                .any(|end| before.trim_end_matches([' ', ':']).ends_with(end))
            {
                expired = day.and_hms_opt(23, 59, 0).unwrap() <= now;
                "23:59".into()
            } else {
                String::new()
            };
            let date = day.format("%d/%m/%Y").to_string();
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
            let start = if (start - context.len()..start).any(from) {
                start - context.len()
            } else {
                start
            };
            let quote = tokens[start..stop].join(" ");
            merge(
                &mut hints,
                Hint {
                    expired,
                    date,
                    time,
                    quote,
                    source: None,
                },
            );
        }
    }
    hints
}

// A date without an hour is the same deadline as that date with one: OCR often
// misreads the hour ("l1 giờ 30"), so keep the hour from one copy and the page from the other.
pub(in crate::ui) fn merge(hints: &mut Vec<Hint>, h: Hint) {
    let same = |old: &&mut Hint| {
        old.date == h.date && (old.time == h.time || old.time.is_empty() || h.time.is_empty())
    };
    let Some(old) = hints.iter_mut().find(same) else {
        return hints.push(h);
    };
    if old.time.is_empty() && !h.time.is_empty() {
        old.time = h.time;
        old.expired = h.expired;
    }
    if old.source.is_none() {
        old.source = h.source;
    }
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
    assert_eq!(hits.len(), 2);
    assert!(hits[0].expired && hits[1].expired);
    assert_eq!(hits[1].time, "14:00");
}

#[test]
fn an_unread_hour_merges_into_the_same_date() {
    let now = exams::typed("14:00 15/12/2026").unwrap();
    let mut hints = deadlines(
        "",
        "Thời hạn thực hiện: trước 11 giờ 30, ngày 17/11/2026.",
        now,
    );
    for mut h in deadlines(
        "",
        "Thời hạn thực hiện: trước l1 giờ 30, ngày 17/11/2026.",
        now,
    ) {
        assert!(h.time.is_empty());
        h.source = Some(("CCCD · Trang 1".into(), "https://example.com".into()));
        merge(&mut hints, h);
    }
    assert_eq!(hints.len(), 1);
    assert_eq!(hints[0].time, "11:30");
    assert!(hints[0].source.is_some());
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

#[test]
fn midnight_weekdays_and_tu_van_keep_the_deadline() {
    let now = exams::typed("14:00 15/12/2026").unwrap();
    let read = |body: &str| {
        deadlines("", body, now)
            .into_iter()
            .map(|h| format!("{} {}", h.time, h.date))
            .collect::<Vec<_>>()
    };
    for (body, want) in [
        ("Nộp đến hết 23/12/2026", "23:59 23/12/2026"),
        ("Nộp hết ngày 23/12/2026", "23:59 23/12/2026"),
        ("Nộp đến hết ngày 23/12/2026", "23:59 23/12/2026"),
        ("Hạn chót: 24h00 ngày 23/12/2026", "23:59 23/12/2026"),
        ("Hạn nộp đến 24 giờ ngày 23/12/2026", "23:59 23/12/2026"),
        ("Hạn nộp: 23/12/2026 (24:00)", "23:59 23/12/2026"),
        ("Hạn nộp đến 25h00 ngày 23/12/2026", " 23/12/2026"),
        ("Hạn nộp đến 17g00 ngày 23/12/2026", "17:00 23/12/2026"),
        (
            "Hạn chót đến 17h00 thứ Tư ngày 23/12/2026",
            "17:00 23/12/2026",
        ),
        ("Hạn nộp phiếu đăng ký tư vấn: 23/12/2026", " 23/12/2026"),
        ("Han nop phieu dang ky tu van: 23/12/2026", " 23/12/2026"),
        (
            "Thời hạn từ ngày 16/12/2026 đến ngày 23/12/2026",
            " 23/12/2026",
        ),
        (
            "Thoi han tu ngay 16/12/2026 den ngay 23/12/2026",
            " 23/12/2026",
        ),
        (
            "Han thu tu ngay 16/12/2026 den ngay 23/12/2026",
            " 23/12/2026",
        ),
    ] {
        assert_eq!(read(body), [want], "{body}");
    }
    let midnight = exams::typed("23:59 23/12/2026").unwrap();
    assert!(deadlines("", "Hạn chót: 24h00 ngày 23/12/2026", midnight)[0].expired);
}
