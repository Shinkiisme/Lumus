use chrono::{Datelike, Duration, NaiveDate, NaiveTime};
use std::ops::Range;
use unicode_normalization::UnicodeNormalization;

pub(super) type Mention<T> = (Range<usize>, T);

pub(super) fn tokens(text: &str) -> (Vec<String>, Vec<usize>) {
    let s: String = text.to_lowercase().nfc().collect();
    let chars: Vec<_> = s.chars().collect();
    let mut words = Vec::new();
    let mut stops = Vec::new();
    let word = |c: char| c.is_alphanumeric() || c == '_' || c == '*';
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if !word(c) {
            if c == '?' {
                words.push("?".to_string())
            }
            if ",;.!".contains(c)
                && !words.is_empty()
                && chars.get(i + 1).is_none_or(|c| c.is_whitespace())
            {
                stops.push(words.len());
            }
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len()
            && (word(chars[i])
                || ("/:".contains(chars[i]) && chars.get(i + 1).is_some_and(|&c| word(c))))
        {
            i += 1
        }
        let raw: String = chars[start..i].iter().collect();
        if let Some(m) = re!(r"^(\d{1,3})(p|ph|phut|phút|t|tieng|tiếng|r)$").captures(&raw) {
            let unit = match &m[2] {
                "r" => "rưỡi",
                "t" | "tieng" | "tiếng" => "tiếng",
                _ => "phút",
            };
            if m[1].len() < 3 || unit == "phút" {
                words.push(m[1].to_string());
                words.push(unit.into());
                continue;
            }
        }
        if let Some(n) = words
            .last()
            .filter(|s| s.bytes().all(|b| b.is_ascii_digit()))
            && start > 0
            && chars[start - 1] == ' '
            && !stops.contains(&words.len())
        {
            match raw.as_str() {
                "r" if n.len() <= 2 => {
                    words.push("rưỡi".into());
                    continue;
                }
                "t" | "tieng" if n.len() <= 2 => {
                    words.push("tiếng".into());
                    continue;
                }
                "p" | "ph" | "phut" if n.len() <= 3 => {
                    words.push("phút".into());
                    continue;
                }
                _ => {}
            }
        }
        words.push(raw);
    }
    stops.retain(|&i| i < words.len());
    (words, stops)
}

pub(super) const ROOM: &str = r"\b(?:(?:hoi truong|giang duong|phong may|phong thi nghiem|ptn)(?: (?:[a-z]\b|\d{1,3}))?|san [a-e]\b|(?:gd|nv|cs|[a-k])\.? ?\d{1,3}[a-z]?(?:\.\d+)?|online|truc tuyen|zoom|meet|teams)\b";
const NUM: &str = r"(?:\d{1,2}|(?:hai|ba|bon|nam)? ?muoi(?: (?:mot|hai|ba|bon|tu|lam|nam|sau|bay|tam|chin))?|mot|hai|ba|bon|tu|nam|sau|bay|tam|chin)";
const PERIOD: &str = "sang|trua|chieu|toi|dem|khuya";

fn num(x: &str) -> Option<i64> {
    let x = x.trim();
    if let Some((a, b)) = x.split_once("muoi") {
        return Some(num(a).unwrap_or(1) * 10 + num(b).unwrap_or(0));
    }
    Some(match x {
        "mot" => 1,
        "hai" => 2,
        "ba" => 3,
        "tu" | "bon" => 4,
        "nam" | "lam" => 5,
        "sau" => 6,
        "bay" => 7,
        "tam" => 8,
        "chin" => 9,
        _ => x.parse().ok()?,
    })
}

pub(super) fn clocks(f: &str) -> Vec<Mention<NaiveTime>> {
    let clock = re!(format!(
        r"(?:\b({PERIOD})(?: (?:nay|mai|mot|kia))?(?: luc)? )?\b({NUM})(?: ?(?:gio|h|g|:)(?: ?kem ({NUM})(?: phut)?| ?(ruoi)| ?({NUM})(?: phut)?)?|( ruoi))(?: kem ({NUM})(?: phut)?)?(?: ({PERIOD})\b)?\b"
    ));
    clock
        .captures_iter(f)
        .filter_map(|m| {
            let get = |i| m.get(i).map(|x| x.as_str());
            let mut end = m.get(0)?.end();
            let mut h = num(&m[2])?;
            let mut minute = get(5);
            if let Some(v) = m.get(5)
                && re!(r"^ ?(?:/|thang|tiet|buoi|ngay)").is_match(&f[v.end()..])
            {
                end = f[..v.start()].trim_end().len();
                minute = None;
            }
            if f[end..].starts_with('/') {
                return None;
            }
            let mi = if get(4).or(get(6)).is_some() {
                30
            } else {
                minute.and_then(num).unwrap_or(0)
            };
            if h > 24 || mi > 59 {
                return None;
            }
            match get(8).or(get(1)) {
                Some("chieu" | "toi") if h < 12 => h += 12,
                Some("dem" | "khuya") if (4..12).contains(&h) => h += 12,
                Some("trua") if h < 4 => h += 12,
                None if (1..=6).contains(&h) && !(minute.is_some() && m[2].len() == 2) => h += 12,
                _ => {}
            }
            let t = (h * 60 + mi - get(3).or(get(7)).and_then(num).unwrap_or(0)).rem_euclid(1440)
                as u32;
            Some((
                m.get(0)?.start()..end,
                NaiveTime::from_hms_opt(t / 60, t % 60, 0)?,
            ))
        })
        .collect()
}

pub(super) fn days(f: &str, now: NaiveDate) -> Vec<Mention<Vec<NaiveDate>>> {
    let today = i64::from(now.weekday().num_days_from_monday());
    let date = |delta| now.checked_add_signed(Duration::days(delta));
    let mut result = vec![];
    let weekday = re!(
        r"\b(?:thu (hai|ba|tu|nam|sau|bay|[2-7])|t([2-7])|(chu nhat|cn|chu nhut))\b(?: (tuan sau nua|tuan sau|tuan toi|tuan nay|toi|nay|sau))?"
    );
    for m in weekday.captures_iter(f) {
        let w = m
            .get(1)
            .or(m.get(2))
            .and_then(|v| num(v.as_str()))
            .unwrap_or(8)
            - 2;
        let delta = w - today;
        let offset = match m.get(4).map(|x| x.as_str()) {
            Some("tuan sau nua") => delta + 14,
            Some("tuan sau" | "tuan toi") => delta + 7,
            _ => (delta - 1).rem_euclid(7) + 1,
        };
        if let Some(d) = date(offset) {
            result.push((m.get(0).unwrap().range(), vec![d]))
        }
    }
    let relative = re!(
        r"\b(?:(hom nay|bua nay|sang nay|trua nay|chieu nay|toi nay|dem nay|^nay)|(ngay mai|bua mai|sang mai|trua mai|chieu mai|toi mai|mai)|(ngay kia|ngay mot|bua mot|sang mot|chieu mot|toi mot|mot))\b"
    );
    for m in relative.captures_iter(f) {
        let r = m.get(0).unwrap().range();
        if &m[0] == "mot" && !re!(r"^(?: (?:nha|nhe|nghi|di|hoc)\b|$)").is_match(&f[r.end..]) {
            continue;
        }
        let offset = if m.get(1).is_some() {
            0
        } else if m.get(2).is_some() {
            1
        } else {
            2
        };
        if let Some(d) = date(offset) {
            result.push((r, vec![d]))
        }
    }
    let calendar = re!(format!(
        r"\b(\d{{1,2}})(?:/| thang )(\d{{1,2}})(?:/\d{{2,4}})?\b|\b(?:ngay|mung|mong|hom) ({NUM})(?: thang ({NUM}|gieng))?\b|\b({NUM}) thang ({NUM})\b"
    ));
    for m in calendar.captures_iter(f) {
        let Some(i) = [1, 3, 5].into_iter().find(|&i| m.get(i).is_some()) else {
            continue;
        };
        let Some(day) = num(&m[i]) else { continue };
        let month = m.get(i + 1).map(|v| num(v.as_str()).unwrap_or(1) as u32);
        for q in now.month0()..=now.month0() + 12 {
            let mm = q % 12 + 1;
            if month.is_none_or(|b| b == mm || b == 0)
                && let Some(d) =
                    NaiveDate::from_ymd_opt(now.year() + (q / 12) as i32, mm, day as u32)
                && d >= now
            {
                result.push((m.get(0).unwrap().range(), vec![d]));
                break;
            }
        }
    }
    let week = re!(
        r"\b(?:(cuoi tuan sau|cuoi tuan toi)|(cuoi tuan(?: nay)?)|(dau tuan(?: sau| toi)?)|(tuan sau nua)|(tuan sau|tuan toi)|(tuan nay))\b"
    );
    for m in week.captures_iter(f) {
        let range = [12..14, 5..7, 7..9, 14..21, 7..14, today..7]
            .into_iter()
            .enumerate()
            .find(|(i, _)| m.get(i + 1).is_some())
            .unwrap()
            .1;
        result.push((
            m.get(0).unwrap().range(),
            range.filter_map(|x| date(x - today)).collect(),
        ));
    }
    result.sort_by_key(|(r, _)| (r.start, std::cmp::Reverse(r.end)));
    let mut end = 0;
    result.retain(|(r, v)| {
        if r.start < end || v.is_empty() {
            return false;
        }
        end = r.end;
        true
    });
    result
}

pub(super) fn duration(f: &str, shift: bool) -> Option<i64> {
    elapsed(f, shift).map(|(_, v)| v)
}

pub(super) fn minutes(f: &str) -> Option<u32> {
    if let Ok(n) = f.parse() {
        return Some(n);
    }
    let (span, v) = elapsed(f, false)?;
    (span.len() == f.len()).then_some(v)?.try_into().ok()
}

fn elapsed(f: &str, shift: bool) -> Option<Mention<i64>> {
    let pattern = if shift {
        re!(format!(
            r"\b(?:(\d+|{NUM}) (phut|tieng|gio|ngay|tuan)( ruoi)?|nua (tieng|gio))\b"
        ))
    } else {
        re!(format!(
            r"\b(?:({NUM}|\d+|vai) (phut|tieng|gio|ngay|tuan|hom|h)( ruoi)?|nua (tieng|gio|ngay)|(\d+)h)\b"
        ))
    };
    let m = pattern.captures(f)?;
    let mut v = if let Some(half) = m.get(4) {
        if half.as_str() == "ngay" { 720 } else { 30 }
    } else {
        let s = m.get(1).or_else(|| m.get(5))?.as_str();
        let n = if s == "vai" { 2 } else { num(s)? };
        let unit = match m.get(2).map(|x| x.as_str()) {
            Some("phut") => 1,
            Some("ngay" | "hom") => 1440,
            Some("tuan") => 10080,
            _ => 60,
        };
        n.checked_mul(unit)?.checked_add(if m.get(3).is_none() {
            0
        } else if shift {
            30
        } else {
            unit / 2
        })?
    };
    if shift
        && re!(r"\b(som|len|truoc|day len)\b").is_match(f)
        && !re!(r"\b(tre|lui|xuong|sau|muon|lai)\b").is_match(f)
    {
        v = -v
    }
    Some((m.get(0)?.range(), v))
}
