// Read only unambiguous rows. A notice can amend an existing sitting, never invent one.
use super::*;
use regex_lite::Regex;
use std::sync::LazyLock;

static CLASS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b[12][0-9][A-Z]{1,6}[0-9]{0,3}\b").unwrap());
static DATE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b\d{1,2}[/.-]\d{1,2}[/.-]20\d\d\b").unwrap());
static TIME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b\d{1,2}[:hgH]\d{2}\b").unwrap());
static ROOM: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\bphong (?:thi )?([a-z0-9_.-]+)").unwrap());

fn single_code(line: &str) -> Option<&str> {
    let mut codes = line
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|c| valid(c));
    let code = codes.next()?;
    codes.all(|other| other == code).then_some(code)
}

fn room(line: &str) -> Option<String> {
    let token = ROOM.captures(line)?.get(1)?.as_str().trim_end_matches('.');
    (token.len() <= 16 && token.bytes().any(|c| c.is_ascii_digit()))
        .then(|| token.to_ascii_uppercase())
}

pub(super) fn rows(text: &str, project: bool) -> Vec<(String, Exam)> {
    text.lines()
        .filter_map(|line| {
            let single = |re: &Regex| {
                let mut hits = re.find_iter(line);
                let value = hits.next()?.as_str();
                hits.next().is_none().then_some(value)
            };
            let code = single_code(line)?;
            let class = single(&CLASS)?;
            let date = single(&DATE)?.replace(['.', '-'], "/");
            let time = single(&TIME)?.replace(['H', 'g', 'h'], ":");
            let at = NaiveDateTime::parse_from_str(&format!("{date} {time}"), FORMAT).ok()?;
            let folded = normalize(line);
            let campus =
                if folded.split_whitespace().any(|w| w == "lt") || folded.contains("linh trung") {
                    "LT"
                } else if project || folded.contains("nvc") || folded.contains("nguyen van cu") {
                    "NVC"
                } else {
                    ""
                };
            let place = [room(&folded).unwrap_or_default(), campus.to_string()]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(", ");
            Some((
                code.into(),
                Exam {
                    at,
                    class: class.into(),
                    place,
                    teacher: String::new(),
                },
            ))
        })
        .collect()
}

// Apply updates only within the specified term, exam type and course. Dates without
// a year must match the old sitting. A class restriction never expands to the cohort.
pub(super) fn apply(
    schedule: &mut Schedule,
    pages: &mut Pages,
    term: Term,
    mid: bool,
    link: &str,
    text: &str,
) {
    for line in text.lines() {
        let Some(code) = single_code(line) else {
            continue;
        };
        let key = (term, code.to_owned(), mid);
        let Some(exams) = schedule.get_mut(&key) else {
            continue;
        };
        let folded = normalize(line);
        if [
            "khong thay doi",
            "khong doi",
            "khong huy",
            "khong hoan",
            "neu ",
            "sinh vien vang",
            "xin hoan",
            "don hoan",
            "dang ky hoan",
            "thu tuc hoan",
            "khong du dieu kien",
        ]
        .iter()
        .any(|word| folded.contains(word))
        {
            continue;
        }
        let classes: Vec<_> = CLASS.find_iter(line).map(|m| m.as_str()).collect();
        if classes.is_empty() && folded.split_whitespace().any(|s| s == "lop" || s == "nhom") {
            continue;
        }
        let cancel = [
            "huy lich thi",
            "huy ca thi",
            "hoan thi",
            "khong thi mon",
            "khong thi tap trung",
            "khong to chuc thi",
        ]
        .iter()
        .any(|v| folded.contains(v));
        let change = folded
            .split_once(" sang ")
            .or_else(|| folded.split_once(" thanh "));
        if !cancel
            && (!folded.contains("thi")
                || !["doi", "chuyen", "doi phong", "dieu chinh"]
                    .iter()
                    .any(|w| folded.contains(w))
                || change.is_none())
        {
            continue;
        }
        let (old, new) = change.unwrap_or((&folded, ""));
        let mut touched = false;
        exams.retain_mut(|exam| {
            if !classes.is_empty() && !classes.contains(&exam.class.as_str()) {
                return true;
            }
            let dates = adjust::dated(old, exam.at.date());
            let Some(&(_, _, date)) = dates.first() else {
                return true;
            };
            if TIME.find_iter(old).count() > 1
                || dates.len() != 1
                || date != exam.at.date()
                || adjust::clock(old).is_some_and(|time| time != exam.at.time())
            {
                return true;
            }
            if cancel {
                touched = true;
                return false;
            }
            let next = adjust::dated(new, date);
            if next.len() > 1 || TIME.find_iter(new).count() > 1 {
                return true;
            }
            let day = next.first().map_or(date, |d| d.2);
            let at = day.and_time(adjust::clock(new).unwrap_or(exam.at.time()));
            let before = exam.place.clone();
            if let Some(new_room) = room(new).or_else(|| {
                (old.contains("phong") && new.starts_with(|c: char| c.is_ascii_alphabetic()))
                    .then(|| room(&format!("phong {new}")))
                    .flatten()
            }) {
                let campus = before
                    .rsplit(", ")
                    .next()
                    .filter(|s| matches!(*s, "NVC" | "LT"));
                exam.place =
                    campus.map_or_else(|| new_room.clone(), |c| format!("{new_room}, {c}"));
            }
            touched |= exam.at != at || before != exam.place;
            exam.at = at;
            true
        });
        if touched {
            pages.insert(key, link.into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_changes_and_cancellations_are_scoped() {
        let key = ((2627, 1), "CSC12005".to_string(), false);
        let mut schedule = Schedule::new();
        let mut pages = Pages::new();
        let rows = rows(
            "CSC12005 26C01 25/12/2026 07g30 phòng A12\nCSC12005 26C02 25/12/2026 07:30\nCSC12005 26C03 25/12/2026 07:30 10:00",
            true,
        );
        assert_eq!(rows.len(), 2);
        schedule.insert(key.clone(), rows.into_iter().map(|r| r.1).collect());
        apply(
            &mut schedule,
            &mut pages,
            key.0,
            false,
            "new",
            "Đổi giờ thi CSC12005 lớp 26C01 ngày 25/12 từ 07:30 sang 09:00 phòng B12",
        );
        assert_eq!(schedule[&key][0].at, manual("25/12/2026 09:00").unwrap());
        assert_eq!(schedule[&key][0].place, "B12, NVC");
        apply(
            &mut schedule,
            &mut pages,
            key.0,
            false,
            "new",
            "Hủy ca thi CSC12005 lớp 26C01 ngày 25/12",
        );
        assert_eq!(schedule[&key].len(), 1);
        assert_eq!(schedule[&key][0].class, "26C02");
        apply(
            &mut schedule,
            &mut pages,
            key.0,
            false,
            "new",
            "SV KHÔNG thi môn CSC12005 tập trung vào ngày 25/12 như đã thông báo trước đó.",
        );
        assert!(schedule[&key].is_empty());
    }
}
