use super::flat;
use chrono::{Datelike, Duration, NaiveDate, NaiveTime, Timelike};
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
        let mut raw: String = chars[start..i].iter().collect();
        // "B2-305", "TV-102": the building and the number are one room. "T2-15" is a Monday.
        if chars.get(i) == Some(&'-') && re!(r"^(?:[a-su-z]\d?|[a-z]{2,3}\d?)$").is_match(&raw) {
            let end = (i + 1..chars.len())
                .find(|&k| !word(chars[k]))
                .unwrap_or(chars.len());
            let number: String = chars[i + 1..end].iter().collect();
            if re!(r"^\d{2,4}[a-e]?$").is_match(&number) {
                raw = format!("{raw}-{number}");
                i = end
            }
        }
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
        // Speech is often written down as "ba mươi phúc", "hai tiến".
        if matches!(raw.as_str(), "phúc" | "tiến") && words.last().is_some_and(|w| number(&flat(w)))
        {
            words.push(if raw == "phúc" { "phút" } else { "tiếng" }.into());
            continue;
        }
        words.push(match raw.as_str() {
            "trc" => "trước".into(),
            "vs" => "với".into(),
            "r" => "rồi".into(),
            _ => raw,
        });
    }
    spell(&mut words, &mut stops);
    stops.retain(|&i| i < words.len());
    (words, stops)
}

// A room said aloud: "E bốn lẻ bốn" is E404, "E hai trăm linh tư" E204.
fn spell(words: &mut Vec<String>, stops: &mut [usize]) {
    let mut i = 0;
    while i + 2 < words.len() {
        // "Ép hai không hai" is F202.
        let named = [
            ("ép", "f"),
            ("dê", "d"),
            ("bê", "b"),
            ("xê", "c"),
            ("gờ", "g"),
            ("giê", "g"),
            ("hát", "h"),
            ("ca", "k"),
            ("đê", "d"),
            ("y", "i"),
            ("pê", "p"),
        ];
        let name =
            (named.iter().find(|x| x.0 == words[i])).map_or(words[i].clone(), |x| x.1.to_owned());
        let letter = matches!(name.as_bytes(), [b'a'..=b'k' | b'p']);
        let mut code = String::new();
        let mut j = i + 1;
        while letter && let Some(w) = words.get(j) {
            let w = flat(w);
            let last = |s: &str| code.ends_with(s);
            match w.as_str() {
                "le" | "linh" | "khong" => code.push('0'),
                "tram" if code.len() == 1 => {}
                "muoi" if flat(&words[j - 1]) == "tram" || code.is_empty() => code.push('1'),
                "muoi" if !last("0") => {}
                _ => match num(&w) {
                    Some(n @ 1..=9) if w != "sau" || words[j] == "sáu" => code += &n.to_string(),
                    _ => break,
                },
            }
            j += 1
        }
        // "Qua C hai lăm" is a room too.
        let said = i > 0
            && [
                "phong", "thanh", "la", "qua", "sang", "o", "tai", "vo", "den",
            ]
            .contains(&flat(&words[i - 1]).as_str());
        if code.len() > 2 || said && code.len() == 2 {
            let gone = j - i - 1;
            words.splice(i..j, [format!("{name}{code}")]);
            for s in stops.iter_mut().filter(|s| **s >= j) {
                *s -= gone
            }
        }
        i += 1
    }
}

pub(super) const ROOM: &str = r"\b(?:(?:hoi truong|giang duong|phong may|phong thi nghiem|ptn)(?: (?:[a-z]\b|\d{1,3}))?|san [a-e]\b|(?:[a-su-z]|[a-z]{2,3})\d?-\d{2,4}[a-e]?|[a-z]{2,3}\d{3}[a-e]?|[l-z]\d{3}[a-e]?|(?:gd|nv|cs|[a-k])\.? ?\d{1,3}[a-z]?(?:\.\d+)?|online|truc tuyen|zoom|meet|teams)\b";
// "e204" is written "E204", and "hoi truong c" "Hội trường C".
pub(super) fn room(said: &str) -> String {
    let words: Vec<_> = flat(said).split(' ').map(str::to_owned).collect();
    let code = |i: usize| {
        let digit = |w: &String| w.contains(|c: char| c.is_ascii_digit());
        let w: &String = &words[i];
        digit(w) || w.len() == 1 || w.len() < 4 && words.get(i + 1).is_some_and(digit)
    };
    let named = [
        ("hoi truong", "Hội trường"),
        ("giang duong", "Giảng đường"),
        ("phong may", "Phòng máy"),
        ("phong thi nghiem", "Phòng thí nghiệm"),
        ("san", "Sân"),
        ("truc tuyen", "Trực tuyến"),
        ("online", "Online"),
        ("zoom", "Zoom"),
        ("meet", "Meet"),
        ("teams", "Teams"),
    ];
    let whole = words.join(" ");
    let (name, rest) = (named.iter())
        .find(|(k, _)| whole.starts_with(k))
        .map_or(("", 0), |(k, v)| (*v, k.split(' ').count()));
    let codes = (rest..words.len()).map(|i| {
        if code(i) {
            words[i].to_uppercase()
        } else {
            words[i].clone()
        }
    });
    let list: Vec<_> = (!name.is_empty())
        .then(|| name.to_owned())
        .into_iter()
        .chain(codes)
        .collect();
    list.join(" ")
}

// Rooms in the text. The "à" of "à 3 giờ" is not a building.
pub(super) fn rooms(f: &str) -> Vec<Mention<String>> {
    (re!(ROOM).find_iter(f))
        .filter(|m| {
            let time = re!(r"^ ?(?:gio|h|g|:|ruoi|phut|tieng|ngay)").is_match(&f[m.end()..]);
            !(time && re!(r"^[a-k] \d").is_match(m.as_str()))
        })
        .map(|m| (m.range(), m.as_str().to_owned()))
        .collect()
}

const WEEKDAY: &str =
    r"(?:thu (?:hai|ba|tu|nam|sau|bay|[2-7])|t[2-7]|chu nhat|cn)(?: (?:tuan )?(?:nay|sau|toi))?";
const NUM: &str = r"(?:\d{1,2}|(?:hai|ba|bon|nam) lam\b|(?:hai|ba|bon|nam)? ?muoi(?: (?:mot|hai|ba|bon|tu|lam|nam|sau|bay|tam|chin))?|mot|hai|ba|bon|tu|nam|sau|bay|tam|chin)";
const PERIOD: &str = "sang|trua|chieu|toi|dem|khuya";

fn num(x: &str) -> Option<i64> {
    let x = x.trim();
    if let Some((a, b)) = x.split_once("muoi") {
        return Some(num(a).unwrap_or(1) * 10 + num(b).unwrap_or(0));
    }
    // "bốn lăm" is 45.
    if let Some(tens) = x.strip_suffix(" lam") {
        return Some(num(tens)? * 10 + 5);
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

pub(super) fn number(word: &str) -> bool {
    num(word).is_some() || word == "muoi"
}

pub(super) fn clocks(f: &str) -> Vec<Mention<NaiveTime>> {
    let clock = re!(format!(
        r"(?:\b({PERIOD})(?: (?:nay|mai|mot|kia|{WEEKDAY}))?(?: ,)?(?: luc)? )?\b({NUM})(?: ?(?:gio|h|g|:)(?: ?kem ({NUM})(?: phut)?| ?(ruoi)| ?({NUM})(?: phut)?)?|( ruoi))(?: kem ({NUM})(?: phut)?)?(?: ({PERIOD})\b)?\b"
    ));
    clock
        .captures_iter(f)
        .filter_map(|m| {
            let get = |i| m.get(i).map(|x| x.as_str());
            let mut end = m.get(0)?.end();
            let mut h = num(&m[2])?;
            let mut minute = get(5);
            if let Some(v) = m.get(5)
                && f[..v.start()].ends_with(' ')
                && re!(r"^ ?(?:/|thang|tiet|buoi|ngay(?: nua| sau| toi|$))").is_match(&f[v.end()..])
            {
                end = f[..v.start()].trim_end().len();
                minute = None;
            }
            if f[end..].starts_with('/') {
                return None;
            }
            // "8h tự học", "3 giờ sau": the next word is not the minutes.
            if let Some(v) = m.get(5)
                && f[..v.start()].ends_with(' ')
                && !v.as_str().starts_with(|c: char| c.is_ascii_digit())
                && !v.as_str().contains(' ')
                && !m[0].contains("phut")
                && (matches!(v.as_str(), "tu" | "sau")
                    || m[2].starts_with(|c: char| c.is_ascii_digit()))
            {
                end = f[..v.start()].trim_end().len();
                minute = None;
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
                Some("dem" | "khuya") if h == 12 => h = 0,
                Some("trua") if h < 4 => h += 12,
                None if (1..=6).contains(&h) && !(minute.is_some() && m[2].starts_with('0')) => {
                    h += 12
                }
                _ => {}
            }
            let t = (h * 60 + mi - get(3).or(get(7)).and_then(num).unwrap_or(0)).rem_euclid(1440)
                as u32;
            // "tối thứ sáu 7 giờ": the day in between is its own mention.
            let near = m
                .get(1)
                .is_none_or(|p| m.get(2).unwrap().start() - p.end() < 10);
            Some((
                m.get(if near { 0 } else { 2 })?.start()..end,
                NaiveTime::from_hms_opt(t / 60, t % 60, 0)?,
            ))
        })
        .chain(
            re!(r"\b(?:nua dem|0h|0 gio)\b")
                .find_iter(f)
                .map(|m| (m.range(), NaiveTime::MIN)),
        )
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
            Some("tuan nay" | "nay") if delta >= 0 => delta,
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
        r"\b(\d{{1,2}})(?:/| thang )(\d{{1,2}})(?:(?:/| nam )(\d{{4}}|\d{{2}}))?\b|\b(?:ngay|mung|mong|hom) ({NUM})(?: thang ({NUM}|gieng)(?: nam (\d{{4}}))?)?\b|\b({NUM}) thang ({NUM})(?: nam (\d{{4}}))?\b"
    ));
    for m in calendar.captures_iter(f) {
        let Some(i) = [1, 4, 7].into_iter().find(|&i| m.get(i).is_some()) else {
            continue;
        };
        // "Hôm sau" is the day after, not the sixth.
        if &m[i] == "sau" && m.get(i + 1).is_none() {
            continue;
        }
        let Some(day) = num(&m[i]) else { continue };
        let month = m.get(i + 1).map(|v| num(v.as_str()).unwrap_or(1) as u32);
        if let (Some(b), Some(y)) = (month, m.get(i + 2).and_then(|y| y.as_str().parse().ok())) {
            let y: i32 = y;
            let d = NaiveDate::from_ymd_opt(if y < 100 { y + 2000 } else { y }, b, day as u32);
            result.extend(
                d.filter(|d| *d >= now)
                    .map(|d| (m.get(0).unwrap().range(), vec![d])),
            );
            continue;
        }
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
    // "Thứ hai ngày 11" is one day, the 11th.
    for i in 1..result.len() {
        let (a, b) = (result[i - 1].0.clone(), result[i].0.clone());
        let weekday = re!(r"^(?:thu |t\d|cn|chu nhat)[^/]*$").is_match(&f[a.clone()]);
        if weekday
            && b.start == a.end + 1
            && re!(r"^(?:ngay |mung |hom )?\d").is_match(&f[b.clone()])
        {
            result[i].0 = a.start..b.end;
            result[i - 1].1.clear();
        }
    }
    result.retain(|x| !x.1.is_empty());
    // "Lớp tuần sau chuyển sang thứ sáu", "thứ bảy cùng tuần": the weekday of that same week.
    let first = result
        .first()
        .and_then(|x| Some((x.0.clone(), *x.1.first()?)));
    if let Some((r, first)) = first
        && let next = re!(r"\b(?:tuan sau|tuan toi)$").is_match(&f[r.clone()])
        && let Some((s, day)) = result.get_mut(1).map(|x| (x.0.clone(), &mut x.1))
        && re!(r"^(?:thu \w+|t\d|cn|chu nhat)$").is_match(&f[s.clone()])
        && (next || f[s.end..].starts_with(" cung tuan"))
        && re!(r"\b(?:qua|sang|thanh|den|vao)\b").is_match(&f[r.end..s.start])
    {
        let monday = first - Duration::days(i64::from(first.weekday().num_days_from_monday()));
        for d in day.iter_mut() {
            *d = monday + Duration::days(i64::from(d.weekday().num_days_from_monday()))
        }
    }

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

// Where the student starts to say it again: "à nhầm", "ý mình là", "khoan".
pub(super) fn again(words: &[String], stops: &[usize]) -> Option<usize> {
    let at = |i: usize| words.get(i).map_or("", String::as_str);
    (1..words.len()).find(|&i| {
        let direct = |w: &str| {
            matches!(
                flat(w).as_str(),
                "toi" | "thanh" | "qua" | "sang" | "la" | "con" | "tu"
            ) || w.starts_with(|c: char| c.is_ascii_digit())
        };
        matches!(at(i), "nhầm" | "lộn" | "nham" | "lon" | "khoan" | "ủa")
            || stops.contains(&i)
                && (matches!(at(i), "í" | "ý" | "ờ" | "ơ") && !super::refuse::verb(at(i + 1))
                    || super::refuse::is(at(i), "sửa đổi chỉnh")
                        && at(i + 1) == "lại"
                        && direct(at(i + 2)))
            || matches!(
                (at(i - 1), at(i)),
                ("xin", "lỗi" | "loi")
                    | ("à" | "a", "không" | "khong")
                    | (
                        "ý" | "y",
                        "là" | "la" | "mình" | "minh" | "em" | "t" | "tui"
                    )
                    | ("nghĩ" | "nghi", "lại" | "lai")
                    | ("đổi", "ý")
                    | ("mới", "đúng")
                    | ("à" | "mà" | "ờ" | "ơ", "quên" | "thôi")
            )
            || stops.contains(&i)
                && stops.contains(&(i + 2))
                && super::refuse::is(at(i), "không ko k hông")
                && flat(at(i + 1)) == "phai"
            || at(i) == "à"
                && stops.contains(&i)
                && !matches!(at(i + 1), "với" | "mà" | "rồi" | "còn" | "nhớ")
                && !super::refuse::verb(at(i + 1))
    })
}

// Quiet hours "từ 11 giờ tới 6 giờ" run through the night. Each time comes with its words.
pub(super) fn night(
    from: (NaiveTime, &str),
    until: Option<(NaiveTime, &str)>,
) -> (NaiveTime, Option<NaiveTime>) {
    let half = Duration::hours(12);
    let noon = NaiveTime::from_hms_opt(12, 0, 0).unwrap();
    // "6 giờ" was taken for the afternoon unless the words say which.
    let dawn = until.map(|(t, said)| {
        let sure = re!(r"chieu|toi|1[3-9]").is_match(said);
        if t > noon && !sure { t - half } else { t }
    });
    let (t, said) = from;
    if t.hour() > 6 && t < noon && !said.contains("sang") && dawn.is_none_or(|u| u <= t) {
        (t + half, dawn)
    } else if t.hour() >= 18 {
        (t, dawn)
    } else {
        (t, until.map(|x| x.0))
    }
}

// Whether a new day, time or room is said.
pub(super) fn detail(f: &str, now: NaiveDate) -> bool {
    !clocks(f).is_empty() || !days(f, now).is_empty() || !rooms(f).is_empty()
}

// "Sang" can be a direction or the morning, "tới" a direction or, without marks, the evening.
// Gives the words without marks, and the same for reading clock times.
pub(super) fn settle(words: &[String]) -> (Vec<String>, Vec<String>) {
    let plain: Vec<_> = words.iter().map(|w| flat(w)).collect();
    let marked = words != plain;
    let mut f = plain.clone();
    for (i, w) in words.iter().enumerate() {
        if w == "sang"
            && (marked
                || plain.get(i + 1).is_some_and(|s| {
                    s.starts_with(|c: char| c.is_ascii_digit()) || num(s).is_some()
                }))
        {
            f[i] = "qua".into()
        }
    }
    // "Bữa nay" is today, "bữa này" is this lesson.
    for i in 1..f.len() {
        if words[i] == "này" && plain[i - 1] == "bua" {
            f[i] = "do".into()
        }
    }
    let mut clock = f.clone();
    for (c, w) in clock.iter_mut().zip(words) {
        // As long as the word it stands for, so places in both texts are the same.
        match w.as_str() {
            "tới" | "tôi" => *c = "qua".into(),
            "từ" => *c = "ra".into(),
            _ => {}
        }
    }
    (f, clock)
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
