// Query-only time constraints. Never infer an event date from a record's title.
use super::*;
use chrono::{Duration, Timelike};
use std::cmp::Ordering;
use std::ops::{Range, RangeInclusive};

pub(super) struct Window {
    days: Option<RangeInclusive<NaiveDate>>,
    weekend: bool,
    excluded: u8,
    hours: Option<Range<u32>>,
    clock: Option<Start>,
}

enum Start {
    Compare(Ordering, NaiveTime),
    Between(RangeInclusive<NaiveTime>),
}

fn shift(today: NaiveDate, days: i64) -> Option<NaiveDate> {
    today.checked_add_signed(Duration::days(days))
}

fn single_date(t: &str, today: NaiveDate) -> Option<NaiveDate> {
    if has(t, "hom qua") {
        return (!time::date_mentioned(t))
            .then(|| today.pred_opt())
            .flatten();
    }
    if has(t, "tuan truoc") {
        // Anchor the weekday to last week even if it would otherwise be in the future.
        return time::calendar(
            &t.replace("tuan truoc", "tuan nay"),
            Some(shift(today, -7)?),
        );
    }
    time::calendar(t, Some(today))
}

fn dates(t: &mut String, today: NaiveDate) -> Option<Option<RangeInclusive<NaiveDate>>> {
    static RANGE: LazyLock<Regex> = LazyLock::new(|| {
        let endpoint = r"(?:thu (?:hai|ba|tu|nam|sau|bay|[2-7])|t[2-7]|chu nhat|cn|hom nay|hom qua|(?:ngay )?(?:mai|kia|\d{1,2}/\d{1,2}(?:/\d{2,4})?))";
        Regex::new(&format!(
            r"\btu ({endpoint}) (?:den|toi) (?:het )?({endpoint})\b"
        ))
        .unwrap()
    });
    static NEXT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\b(?:trong )?(\d{1,2}) ngay (?:sap toi|toi|tiep theo|nua)\b").unwrap()
    });
    // "Tuần sau nữa" is "tuần sau" said a week later.
    if has(t, "tuan sau nua") {
        *t = t.replace("tuan sau nua", "tuan sau");
        return dates(t, shift(today, 7)?);
    }
    let current = has(t, "tuan nay");
    let next = any(t, &["tuan sau", "tuan toi"]);
    let previous = has(t, "tuan truoc");
    if previous && (next || current) {
        return None;
    }
    let offset = if previous {
        -7
    } else if next && !current {
        7
    } else {
        0
    };
    let monday = || {
        shift(
            today,
            offset - i64::from(today.weekday().num_days_from_monday()),
        )
    };
    if has(t, "hom kia") {
        if time::date_mentioned(t)
            || has(t, "hom qua")
            || current
            || previous
            || next
            || NEXT.is_match(t)
        {
            return None;
        }
        let day = shift(today, -2)?;
        *t = t.replace("hom kia", " ");
        return Some(Some(day..=day));
    }
    if let Some(caps) = RANGE.captures(t) {
        // A shared week modifier applies to both endpoints.
        let endpoint = |raw: &str| {
            if current || previous || next {
                single_date(&format!("{raw} tuan nay"), monday()?)
            } else {
                single_date(raw, today)
            }
        };
        let start = endpoint(&caps[1])?;
        let end = if current || previous || next {
            endpoint(&caps[2])?
        } else if caps[2].starts_with('t') || matches!(&caps[2], "chu nhat" | "cn") {
            // On Wednesday, an unqualified Monday–Friday span starts next
            // Monday. Resolve its end relative to the start, not to today.
            single_date(&caps[2], start)?
        } else {
            endpoint(&caps[2])?
        };
        t.replace_range(caps.get(0)?.range(), " ");
        if start > end || time::date_mentioned(t) || has(t, "hom qua") || NEXT.is_match(t) {
            return None;
        }
        return Some(Some(start..=end));
    }
    if let Some(caps) = NEXT.captures(t) {
        let count: i64 = caps[1].parse().ok()?;
        if count == 0 || current || previous || next {
            return None;
        }
        let later = caps[0].ends_with(" nua");
        t.replace_range(caps.get(0)?.range(), " ");
        if time::date_mentioned(t) || has(t, "hom qua") || NEXT.is_match(t) {
            return None;
        }
        // "3 ngày nữa" is one date. "Trong 3 ngày tới" includes today.
        return Some(Some(if later {
            let d = shift(today, count)?;
            d..=d
        } else {
            today..=shift(today, count - 1)?
        }));
    }
    if time::date_mentioned(t) || has(t, "hom qua") {
        let d = single_date(t, today)?;
        return Some(Some(d..=d));
    }
    if current || next || previous || has(t, "cuoi tuan") {
        let start = monday()?;
        return Some(Some(
            start..=shift(start, if current && next { 13 } else { 6 })?,
        ));
    }
    Some(None)
}

impl Window {
    pub(super) fn parse(text: &str, t: &mut String, today: NaiveDate) -> Option<Self> {
        static MOT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(?:ngay )?mot\b").unwrap());
        let original = limited(text).to_lowercase();
        let words = || original.split(|c: char| !c.is_alphanumeric());
        if words().any(|w| w == "mốt") {
            if MOT.find_iter(t).count() != 1 {
                return None;
            }
            *t = MOT.replace(t, "ngay kia").into_owned();
        }
        if t.starts_with("sang tuan ")
            && !any(t, &["tuan nay", "tuan sau", "tuan toi", "tuan truoc"])
        {
            t.replace_range(..9, "tuan sau");
        }
        // Remove exceptions before interpreting a shared week modifier.
        // Use a weekday mask so an exclusion applies across a date range.
        static EXCEPT: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"\b(?:ngoai tru|tru|khong tinh|bo qua) (?:ngay )?(thu (?:hai|ba|tu|nam|sau|bay|[2-7])|t[2-7]|chu nhat|cn)(?: ra)?\b").unwrap()
        });
        let mut excluded = 0u8;
        while let Some(c) = EXCEPT.captures(t) {
            let day = single_date(&c[1], today)?;
            excluded |= 1 << day.weekday().num_days_from_monday();
            t.replace_range(c.get(0)?.range(), " ");
        }
        if excluded != 0 {
            *t = t.split_whitespace().collect::<Vec<_>>().join(" ");
        }
        if has(t, "thu bay va chu nhat") {
            *t = t.replacen("thu bay va chu nhat", "cuoi tuan", 1);
        }
        if t.starts_with("hnay ") {
            t.replace_range(..4, "hom nay");
        }
        if !time::date_mentioned(t)
            && !any(
                t,
                &[
                    "hom qua",
                    "tuan nay",
                    "thang nay",
                    "ky nay",
                    "may nay",
                    "dot nay",
                ],
            )
            && (words().any(|w| w == "nay") || has(t, "trong ngay"))
        {
            t.push_str(" hom nay");
        }
        for period in ["sang", "chieu", "toi", "trua"] {
            let yesterday = format!("{period} qua");
            if has(t, &yesterday) {
                *t = t.replacen(&yesterday, &format!("{period} hom qua"), 1);
            }
        }
        // Accent folding merges "mại" and "mai". Mask the course word
        // only while resolving dates, keeping the full title for ranking.
        let days = if original.contains("thương mại") {
            let mut masked = t.replace("thuong mai", "thuongmai");
            let days = dates(&mut masked, today)?;
            *t = masked.replace("thuongmai", "thuong mai");
            days
        } else {
            dates(t, today)?
        };
        let weekend = has(t, "cuoi tuan");
        // Use explicit connectors only. Two unrelated times are ambiguous.
        static CLOCK_SPAN: LazyLock<Regex> = LazyLock::new(|| {
            let clock = r"(?:[0-9]{1,2} *(?:gio|[hg]|:)(?: *[0-9]{2})?)";
            Regex::new(&format!(r"\btu ({clock}) (?:den|toi) ({clock})\b")).unwrap()
        });
        let clock = if let Some(caps) = CLOCK_SPAN.captures(t) {
            let period = if has(t, "chieu") {
                " chieu"
            } else if words().any(|w| w == "tối") {
                " buoi toi"
            } else {
                ""
            };
            let from = time::clock(&format!("{}{period}", &caps[1]))?;
            let until = time::clock(&format!("{}{period}", &caps[2]))?;
            t.replace_range(caps.get(0)?.range(), " ");
            if from > until || time::CLOCK.is_match(t) {
                return None;
            }
            Some(Start::Between(from..=until))
        } else if let Some(m) = time::CLOCK.find(t) {
            let value = time::clock(t)?;
            let before = t[..m.start()].trim_end();
            let (op, start) = if before.ends_with("truoc")
                && has(before, "truoc")
                && !before.ends_with("tuan truoc")
            {
                (Ordering::Less, before.len() - 5)
            } else if before.ends_with("sau")
                && has(before, "sau")
                && !before.ends_with("thu sau")
                && !before.ends_with("tuan sau")
            {
                (Ordering::Greater, before.len() - 3)
            } else {
                (Ordering::Equal, m.start())
            };
            t.replace_range(start..m.end(), " ");
            Some(Start::Compare(op, value))
        } else {
            None
        };
        let hours = if any(
            t,
            &[
                "sang hay chieu",
                "sang hay buoi chieu",
                "sang hoac chieu",
                "sang va chieu",
            ],
        ) {
            *t = t.replace("sang hoac chieu", "sang hay chieu");
            Some(0..18)
        } else if has(&t.replace("sang tao", " "), "sang") {
            Some(0..12)
        } else if has(t, "chieu") {
            Some(12..18)
        } else if has(t, "trua") {
            Some(11..14)
        } else if any(
            t,
            &[
                "toi hom qua",
                "toi nay",
                "toi mai",
                "buoi toi",
                "toi thu",
                "dem nay",
            ],
        ) || words().any(|w| w == "tối")
        {
            Some(18..24)
        } else {
            None
        };
        Some(Self {
            days,
            weekend,
            excluded,
            hours,
            clock,
        })
    }

    pub(super) fn bounds(&self) -> Option<(NaiveDate, u32)> {
        let range = self.days.as_ref()?;
        let days = (*range.end() - *range.start()).num_days() + 1;
        Some((*range.start(), days.clamp(1, 366) as u32))
    }
    // "Lúc 9 giờ mai" is also about the lesson that began before nine.
    pub(super) fn any_clock(mut self) -> Self {
        self.clock = None;
        self
    }
    pub(super) fn part(&self) -> &'static str {
        if self.weekend {
            return "cuối ";
        }
        match self.hours.as_ref().map(|h| (h.start, h.end)) {
            Some((0, 12)) => "sáng ",
            Some((11, _)) => "trưa ",
            Some((12, _)) => "chiều ",
            Some((18, _)) => "tối ",
            _ => "",
        }
    }
    pub(super) fn dated(&self) -> bool {
        self.days.is_some()
    }

    pub(super) fn accepts_date(&self, raw: &str) -> bool {
        if self.days.is_none() && self.excluded == 0 {
            return true;
        }
        raw.parse::<NaiveDate>().is_ok_and(|day| {
            let weekday = day.weekday().num_days_from_monday();
            self.days.as_ref().is_none_or(|days| days.contains(&day))
                && (!self.weekend || weekday >= 5)
                && self.excluded & (1 << weekday) == 0
        })
    }

    pub(super) fn accepts_time(&self, raw: &str) -> bool {
        if self.hours.is_none() && self.clock.is_none() {
            return true;
        }
        let start = raw.split('-').next().unwrap_or_default().trim();
        let Ok(time) = NaiveTime::parse_from_str(start, "%H:%M") else {
            return false;
        };
        self.clock
            .as_ref()
            .is_none_or(|constraint| match constraint {
                Start::Compare(op, bound) => time.cmp(bound) == *op,
                Start::Between(range) => range.contains(&time),
            })
            && self
                .hours
                .as_ref()
                .is_none_or(|hours| hours.contains(&time.hour()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parse(text: &str) -> Option<Window> {
        Window::parse(
            text,
            &mut normalize(text),
            NaiveDate::from_ymd_opt(2026, 12, 30).unwrap(),
        )
    }
    #[test]
    fn weekdays_and_year_boundary() {
        let span = parse("từ thứ hai tới thứ sáu tuần này").unwrap();
        assert!(span.accepts_date("2026-12-28"));
        assert!(span.accepts_date("2027-01-01"));
        assert!(!span.accepts_date("2027-01-02"));
        assert!(
            parse("thứ hai tuần trước")
                .unwrap()
                .accepts_date("2026-12-21")
        );
        assert!(parse("3 ngày nữa").unwrap().accepts_date("2027-01-02"));
        assert!(
            !parse("trong 3 ngày tới")
                .unwrap()
                .accepts_date("2027-01-02")
        );
        assert!(parse("từ thứ sáu đến thứ hai tuần này").is_none());
        assert!(parse("mai hôm qua").is_none());
        assert!(parse("hôm kia").unwrap().accepts_date("2026-12-28"));
        assert!(
            parse("từ thứ hai đến thứ sáu")
                .unwrap()
                .accepts_date("2027-01-06")
        );
        assert!(!parse("Thương mại điện tử").unwrap().dated());
        assert!(parse("Tư duy sáng tạo").unwrap().accepts_time("14:00"));
    }
    #[test]
    fn the_week_after_next() {
        let week = parse("tuần sau nữa thi gì").unwrap();
        assert!(!week.accepts_date("2027-01-10"));
        assert!(week.accepts_date("2027-01-11"));
        assert!(week.accepts_date("2027-01-17"));
        assert!(!week.accepts_date("2027-01-18"));
        let day = parse("thứ sáu tuần sau nữa").unwrap();
        assert!(day.accepts_date("2027-01-15"));
        assert!(!day.accepts_date("2027-01-08"));
    }
    #[test]
    fn start_time_comparison() {
        let early = parse("ngày mai trước 9h").unwrap();
        assert!(early.accepts_time("08:59-10:00"));
        assert!(!early.accepts_time("09:00"));
        assert!(!early.accepts_time(""));
        let late = parse("sau 2h chiều").unwrap();
        assert!(late.accepts_time("14:30"));
        assert!(!late.accepts_time("14:00"));
        assert!(!late.accepts_time("18:00"));
        assert!(parse("thứ sáu 9h").unwrap().accepts_time("09:00"));
        assert!(parse("8h và 10h").is_none());
        let span = parse("chiều mai từ 2h đến 4h30").unwrap();
        assert!(span.accepts_time("16:30-18:00"));
        assert!(!span.accepts_time("16:31"));
        assert!(parse("từ 11h đến 8h").is_none());
    }
}
