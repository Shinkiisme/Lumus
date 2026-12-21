use super::*;
use chrono::Duration;

static DATE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(\d{1,2})(?:/| thang |[-.])(\d{1,2})(?:(?:/| nam |[-.])(\d{4}|\d{2}))?\b")
        .unwrap()
});
pub(super) static CLOCK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(\d{1,2}) *(?:[hg]|gio|:)(?: *(\d{2}))?\b").unwrap());
static DAY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(?:thu (hai|ba|tu|nam|sau|bay|[2-7])|t([2-7])|chu nhat|cn)\b").unwrap()
});

fn weekday(d: &str) -> i64 {
    match d {
        "hai" | "2" => 0,
        "ba" | "3" => 1,
        "tu" | "4" => 2,
        "nam" | "5" => 3,
        "sau" | "6" => 4,
        "bay" | "7" => 5,
        _ => 6,
    }
}
pub(super) fn calendar(text: &str, posted: Option<NaiveDate>) -> Option<NaiveDate> {
    let mut dates = DATE.captures_iter(text);
    let mut days = DAY.captures_iter(text);
    let day = days.next().map(|cap| {
        weekday(
            cap.get(1)
                .or_else(|| cap.get(2))
                .map_or("cn", |m| m.as_str()),
        )
    });
    if days.next().is_some() {
        return None;
    }
    let mut refs = [
        (2, &["ngay kia"][..]),
        (1, &["mai"][..]),
        (
            0,
            &[
                "hom nay",
                "sang nay",
                "trua nay",
                "chieu nay",
                "toi nay",
                "dem nay",
            ][..],
        ),
    ]
    .into_iter()
    .filter(|(_, phrases)| any(text, phrases))
    .map(|(d, _)| d);
    let relative = refs.next();
    if refs.next().is_some() {
        return None;
    }
    if let Some(c) = dates.next() {
        if dates.next().is_some() {
            return None;
        }
        let d = c[1].parse().ok()?;
        let m = c[2].parse().ok()?;
        // Use the same proximity window as the timetable reader across New Year.
        let date = if let Some(y) = c.get(3) {
            let year = y.as_str().parse::<i32>().ok()? + if y.len() == 2 { 2000 } else { 0 };
            NaiveDate::from_ymd_opt(year, m, d)?
        } else {
            let base = posted?;
            [base.year(), base.year() - 1, base.year() + 1]
                .into_iter()
                .filter_map(|y| NaiveDate::from_ymd_opt(y, m, d))
                .filter(|day| (-150..=210).contains(&(*day - base).num_days()))
                .min_by_key(|day| (*day - base).num_days().abs())?
        };
        if let (Some(delta), Some(base)) = (relative, posted)
            && (date - base).num_days() != delta
        {
            return None;
        }
        if day.is_some_and(|d| d != i64::from(date.weekday().num_days_from_monday())) {
            return None;
        }
        return Some(date);
    }
    let base = posted?;
    let today = i64::from(base.weekday().num_days_from_monday());
    if let Some(n) = relative {
        if day.is_some_and(|d| d != (today + n) % 7) {
            return None;
        }
        return base.checked_add_signed(Duration::days(n));
    }
    let mut delta = day? - today;
    if has(text, "tuan sau") || has(text, "tuan toi") || delta < 0 && !has(text, "tuan nay") {
        delta += 7
    }
    base.checked_add_signed(Duration::days(delta))
}
pub(super) fn clock(text: &str) -> Option<NaiveTime> {
    // In “18h 27/12”, 27 is the day, not the minute.
    let text = DATE.replace_all(text, " ");
    let text = text.as_ref();
    let mut times = CLOCK.captures_iter(text);
    let c = times.next()?;
    if times.next().is_some() || c[0].ends_with(':') {
        return None;
    }
    let mut h = c[1].parse::<u32>().ok()?;
    // Normalization merges "tối", "tôi" and "tới". Only accept an adjacent
    // period marker or an explicit phrase (never "tuần tới").
    let after = text[c.get(0)?.end()..].trim_start();
    let pm = any(
        text,
        &["chieu", "buoi toi", "toi mai", "toi nay", "toi thu"],
    ) || after.split_whitespace().next() == Some("toi");
    if h < 12 && pm && !has(text, "sang") {
        h += 12
    }
    NaiveTime::from_hms_opt(h, c.get(2).map_or(Some(0), |m| m.as_str().parse().ok())?, 0)
}
pub(super) fn date_mentioned(text: &str) -> bool {
    DATE.is_match(text)
        || DAY.is_match(text)
        || any(
            text,
            &[
                "mai",
                "hom nay",
                "ngay kia",
                "sang nay",
                "trua nay",
                "chieu nay",
                "toi nay",
                "dem nay",
            ],
        )
}
