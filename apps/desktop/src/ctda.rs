// The FIT project-program Portal supplies registrations, the faculty PDF supplies dates and rooms.
use super::*;
use pdf_extract::{MediaBox, OutputDev, OutputError, Transform};
use regex_lite::Regex;
const DATES: &str =
    "Thiếu ngày học đúng kỳ. Mở lại Portal và nhập ngày bắt đầu LT, TH và ngày kết thúc.";
const INVALID: &str = "Không đọc được đầy đủ lịch CTĐA. Lịch đã lưu vẫn được giữ.";

#[derive(Deserialize)]
struct Answer {
    year: String,
    semester: u8,
    dates: [String; 3],
    courses: Vec<Course>,
}
#[derive(Deserialize)]
struct Course {
    #[serde(rename = "KyHieu")]
    code: String,
    #[serde(rename = "TenMH")]
    name: String,
    #[serde(rename = "MaLopHP")]
    group: String,
    #[serde(rename = "HocKy")]
    term: String,
    #[serde(rename = "LichHocLT")]
    lt: String,
    #[serde(rename = "LichHocTH")]
    th: String,
}

// Preserve PDF cell coordinates. Flattening the page would mix the six weekday columns.
#[derive(Default)]
struct Cells {
    rows: Vec<(f64, f64, String)>,
    last: Option<(f64, f64)>,
}
impl OutputDev for Cells {
    fn begin_page(
        &mut self,
        _: u32,
        _: &MediaBox,
        _: Option<(f64, f64, f64, f64)>,
    ) -> std::result::Result<(), OutputError> {
        self.last = None;
        Ok(())
    }
    fn end_page(&mut self) -> std::result::Result<(), OutputError> {
        Ok(())
    }
    fn begin_word(&mut self) -> std::result::Result<(), OutputError> {
        Ok(())
    }
    fn end_word(&mut self) -> std::result::Result<(), OutputError> {
        Ok(())
    }
    fn end_line(&mut self) -> std::result::Result<(), OutputError> {
        Ok(())
    }
    fn output_character(
        &mut self,
        t: &Transform,
        w: f64,
        _: f64,
        size: f64,
        ch: &str,
    ) -> std::result::Result<(), OutputError> {
        let (x, y) = (t.m31, t.m32);
        let em = (size * t.m11).abs();
        if self
            .last
            .is_none_or(|(end, base)| (base - y).abs() > 1. || (x - end).abs() > em.max(2.))
        {
            self.rows.push((x, x, String::new()));
        }
        let row = self.rows.last_mut().unwrap();
        row.1 = x + w * em;
        row.2.push_str(ch);
        self.last = Some((x + w * em, y));
        Ok(())
    }
}

#[derive(Default)]
struct Sheet {
    advanced: bool,
    term: String,
    lt: Option<(NaiveDate, NaiveDate)>,
    th: Option<(NaiveDate, NaiveDate)>,
    exam_end: Option<NaiveDate>,
    rooms: BTreeMap<(String, u32, NaiveTime), String>,
}
impl Sheet {
    fn read(path: &std::path::Path) -> Option<Self> {
        let doc = pdf_extract::Document::load(path).ok()?;
        let mut cells = Cells::default();
        pdf_extract::output_doc(&doc, &mut cells).ok()?;
        let mut sheet = Self::default();
        let header =
            Regex::new(r"hk\s*(iii|ii|i|[123])\s+nam hoc\s+(20[0-9]{2})\s*-\s*(20[0-9]{2})")
                .ok()?;
        let mut cols = Vec::new();
        let mut slot = None;
        for (left, right, text) in cells.rows {
            let x = (left + right) / 2.;
            let line = normalize(&text);
            if let Some(c) = header.captures(&line) {
                let year = c[2].parse::<i32>().ok()?;
                if c[3].parse::<i32>().ok()? != year + 1 {
                    return None;
                }
                let term = names((
                    year,
                    match &c[1] {
                        "i" | "1" => 1,
                        "ii" | "2" => 2,
                        _ => 3,
                    },
                ))
                .0;
                if !sheet.term.is_empty() && sheet.term != term {
                    return None;
                }
                sheet.advanced = if line.contains("cttt") {
                    true
                } else if line.contains("clc") || line.contains("tcta") {
                    false
                } else {
                    return None;
                };
                sheet.term = term;
            }
            let dates: Vec<_> = line
                .split_whitespace()
                .filter_map(|v| date(v.trim_end_matches(',')))
                .take(2)
                .collect();
            if let [a, b] = dates.as_slice()
                && a <= b
            {
                if line.starts_with("hoc ly thuyet") {
                    sheet.lt = Some((*a, *b))
                } else if line.starts_with("hoc th") {
                    sheet.th = Some((*a, *b))
                } else if line.starts_with("thi ly thuyet") {
                    sheet.exam_end = Some(*b)
                }
            }
            if line.contains("gio /thu") {
                cols.clear();
                slot = None;
            }
            if cols.len() < 6 && line == (cols.len() + 2).to_string() {
                cols.push(x);
            }
            if let Some(hours) = line.strip_prefix("lt:") {
                slot = NaiveTime::parse_from_str(hours.trim().trim_end_matches('-'), "%H:%M").ok();
            }
            let Some(time) = slot else { continue };
            if cols.len() != 6 {
                continue;
            }
            let Some((key, room)) = text.trim().rsplit_once(") ") else {
                continue;
            };
            if !key.contains('(') || room.len() > 18 || !room.chars().any(|c| c.is_ascii_digit()) {
                continue;
            }
            let step = (cols[5] - cols[0]) / 5.;
            let position = (x - cols[0]) / step;
            let day = position.round();
            if step <= 0. || (position - day).abs() > 0.36 || !(0. ..=5.).contains(&day) {
                continue;
            }
            sheet
                .rooms
                .entry((normalize(key).replace(' ', ""), day as u32, time))
                .and_modify(|old| {
                    if old != room {
                        old.clear()
                    }
                })
                .or_insert(room.to_owned());
        }
        (!sheet.term.is_empty()).then_some(sheet)
    }
    fn room(&self, class: &Class) -> String {
        // FIT uses a 100-minute lecture or a 120-minute lab per slot.
        let minutes = (class.end - class.start).num_minutes();
        if !matches!(
            (class.kind.as_str(), minutes),
            ("LT", 100 | 220) | ("TH", 120 | 240)
        ) {
            return String::new();
        }
        let subject = if self.advanced {
            &class.code
        } else {
            &class.name
        };
        let key = normalize(&format!("{}({}", subject, class.group)).replace(' ', "");
        let lookup = |start| self.rooms.get(&(key.clone(), class.day, start));
        let Some(room) = lookup(class.start) else {
            return String::new();
        };
        // A four-period lecture spans two PDF cells, separated by a twenty-minute break.
        if class.end - class.start > chrono::Duration::hours(2)
            && lookup(class.start + chrono::Duration::hours(2)) != Some(room)
        {
            return String::new();
        }
        room.clone()
    }
}
fn sheet(studies: &crate::Studies, refresh: bool) -> Sheet {
    school::timetable(studies, refresh)
        .and_then(|path| {
            std::panic::catch_unwind(|| Sheet::read(&path))
                .ok()
                .flatten()
        })
        .filter(|s| s.advanced == (studies.program == Some(crate::ADVANCED)))
        .unwrap_or_default()
}
pub(super) fn current(studies: &crate::Studies, today: NaiveDate) -> String {
    let s = sheet(studies, false);
    let pdf_term = current_term(s, today);
    if !pdf_term.is_empty() {
        return pdf_term;
    }
    let term = studies.term(today);
    if matches!(term.0, 2025 | 2026) || crate::academic::starts(true, term.0).is_some() {
        names(term).0
    } else {
        String::new()
    }
}
fn current_term(s: Sheet, today: NaiveDate) -> String {
    if let Some((a, b)) = s.lt
        && (a..=s.exam_end.unwrap_or(b).max(b)).contains(&today)
    {
        s.term
    } else {
        String::new()
    }
}
pub(super) fn import(bytes: &[u8], studies: &crate::Studies, now: NaiveDateTime) -> Result<Data> {
    let answer: Answer = serde_json::from_slice(bytes).map_err(|_| INVALID)?;
    let mut data = strict_load()?;
    let pdf = sheet(studies, true);
    let (term, classes) = lessons(answer, &pdf)?;
    data.classes.retain(|c| c.term != term);
    data.classes.extend(classes);
    if !data.terms.contains(&term) {
        data.terms.push(term);
    }
    data.fetched = now.and_utc().timestamp();
    Ok(data)
}
fn lessons(answer: Answer, pdf: &Sheet) -> Result<(String, Vec<Class>)> {
    let year = answer
        .year
        .get(..4)
        .and_then(|v| v.parse::<i32>().ok())
        .filter(|v| (2000..2100).contains(v))
        .ok_or(INVALID)?;
    if answer.year != format!("{year}-{}", year + 1) || !(1..=3).contains(&answer.semester) {
        return Err(INVALID);
    }
    let term = names((year, answer.semester)).0;
    let matching = pdf.term == term;
    let [lt, th, end] = answer.dates;
    let mut classes = Vec::new();
    let pattern =
        Regex::new(r"(T[2-7]|CN)\s*([0-9]{1,2}:[0-9]{2})\s*[-–]\s*([0-9]{1,2}:[0-9]{2})").unwrap();
    for course in answer.courses {
        if course.term.trim() != format!("{}/{}", answer.semester, &term[..5])
            || course.name.trim().is_empty()
            || !exams::valid(course.code.trim())
        {
            return Err(INVALID);
        }
        for (kind, text, manual, range) in [
            ("LT", course.lt, &lt, pdf.lt),
            ("TH", course.th, &th, pdf.th),
        ] {
            if text.trim().is_empty() {
                continue;
            }
            let (from, until) = if !manual.is_empty() || !end.is_empty() {
                (
                    manual.parse::<NaiveDate>().map_err(|_| DATES)?,
                    end.parse::<NaiveDate>().map_err(|_| DATES)?,
                )
            } else {
                range.filter(|_| matching).ok_or(DATES)?
            };
            if from > until
                || from.year() < year
                || until.year() > year + 1
                || (until - from).num_days() > 180
            {
                return Err(DATES);
            }
            let mut remaining = text.trim();
            while !remaining.is_empty() {
                let c = pattern.captures(remaining).ok_or(INVALID)?;
                let whole = c.get(0).unwrap();
                if whole.start() != 0 {
                    return Err(INVALID);
                }
                remaining =
                    remaining[whole.end()..].trim_start_matches([' ', ',', ';', '\n', '\r', '\t']);
                let day = if &c[1] == "CN" {
                    6
                } else {
                    u32::from(c[1].as_bytes()[1] - b'2')
                };
                let time = |s: &str| NaiveTime::parse_from_str(s, "%H:%M").map_err(|_| INVALID);
                let mut class = Class {
                    term: term.clone(),
                    code: course.code.trim().into(),
                    name: course.name.trim().into(),
                    group: course.group.trim().into(),
                    kind: kind.into(),
                    room: String::new(),
                    day,
                    start: time(&c[2])?,
                    end: time(&c[3])?,
                    from,
                    until,
                };
                if class.start >= class.end {
                    return Err(INVALID);
                }
                if matching {
                    class.room = pdf.room(&class);
                }
                if !classes.contains(&class) {
                    classes.push(class);
                }
            }
        }
    }
    if classes.is_empty() {
        return Err(INVALID);
    }
    Ok((term, classes))
}
#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Answer {
        serde_json::from_str(r#"{"year":"2026-2027","semester":1,"dates":["","",""],"courses":[{"KyHieu":"CSC10012","MaLopHP":"26C10","TenMH":"Cơ sở lập trình","HocKy":"1/26-27","LichHocLT":"T2 07:30-11:10 ","LichHocTH":"T3 13:30-15:30"}]}"#).unwrap()
    }
    #[test]
    fn no_guess_from_standard_calendar_or_other_terms() {
        let mut answer = sample();
        let wrong = Sheet {
            term: "26-27/2".into(),
            lt: Some((date("01/02/2027").unwrap(), date("01/05/2027").unwrap())),
            ..Default::default()
        };
        assert_eq!(lessons(sample(), &wrong).unwrap_err(), DATES);
        answer.dates = [
            "2026-09-28".into(),
            "2026-10-05".into(),
            "2026-12-12".into(),
        ];
        let (_, classes) = lessons(answer, &wrong).unwrap();
        assert_eq!(classes.len(), 2);
        assert_eq!(classes[1].day, 1);
        assert_eq!(classes[1].kind, "TH");
        assert!(classes.iter().all(|c| c.room.is_empty()));
        assert_ne!(classes[0].from, classes[1].from);
    }
    #[test]
    fn reject_partial_or_wrong_registrations() {
        let mut a = sample();
        a.dates = [
            "2026-09-28".into(),
            "2026-10-05".into(),
            "2026-12-12".into(),
        ];
        a.courses[0].lt.push_str("T4 ?");
        assert_eq!(lessons(a, &Sheet::default()).unwrap_err(), INVALID);
        let mut a = sample();
        a.semester = 2;
        assert_eq!(lessons(a, &Sheet::default()).unwrap_err(), INVALID);
    }
    #[test]
    fn room_requires_same_day_and_agreement_across_both_slots() {
        let mut sheet = Sheet {
            term: "26-27/1".into(),
            ..Default::default()
        };
        let mut a = sample();
        a.dates = [
            "2026-09-28".into(),
            "2026-10-05".into(),
            "2026-12-12".into(),
        ];
        let (_, classes) = lessons(a, &sheet).unwrap();
        let c = &classes[0];
        let key = |d, h| {
            (
                "cosolaptrinh(26c10".into(),
                d,
                NaiveTime::from_hms_opt(h, 30, 0).unwrap(),
            )
        };
        sheet.rooms.insert(key(0, 7), "B.44".into());
        sheet.rooms.insert(key(1, 9), "B.44".into());
        assert_eq!(sheet.room(c), "");
        sheet.rooms.insert(key(0, 9), "C.24".into());
        assert_eq!(sheet.room(c), "");
        sheet.rooms.insert(key(0, 9), "B.44".into());
        assert_eq!(sheet.room(c), "B.44");
    }
    #[test]
    #[ignore = "requires both FIT HK1 2026-27 PDFs"]
    fn actual_pdf() {
        for (file, advanced, last, expected) in [
            ("LUMUS_TEST_PDF", false, "12/12/2026", "B.44"),
            ("LUMUS_TEST_APCS", true, "05/12/2026", "I.92"),
        ] {
            let s = Sheet::read(std::path::Path::new(&std::env::var(file).unwrap())).unwrap();
            assert_eq!(s.term, "26-27/1");
            assert_eq!(s.advanced, advanced);
            assert_eq!(s.lt.unwrap().1, date(last).unwrap());
            let mut a = sample();
            if advanced {
                a.courses[0].code = "CS160".into();
                a.courses[0].group = "26A01".into();
                a.courses[0].lt = "T2 07:30-09:10".into();
            }
            let (_, classes) = lessons(a, &s).unwrap();
            assert_eq!(classes[0].room, expected);
            assert_eq!(classes[1].from, date("05/10/2026").unwrap());
            assert_eq!(current_term(s, date("19/12/2026").unwrap()), "26-27/1");
        }
    }
}
