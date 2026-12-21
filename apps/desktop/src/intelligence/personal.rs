// Only explicit nickname commands write to disk. Resolving a nickname
// narrows the current live records, never adds records to an answer.
use super::*;
use crate::decisions;

fn response(message: impl Into<String>) -> Plan {
    Plan {
        prompt: message.into(),
        ..Plan::default()
    }
}

pub(crate) fn personalized(
    text: &str,
    previous: &str,
    courses: &[String],
    pending: &str,
    focus: &str,
    sample: bool,
) -> Plan {
    let raw = normalize(text.trim_end_matches(['?', '!', '.', ' ']));
    let save = raw.strip_prefix("goi mon nay la ");
    if let Some(name) = save.or_else(|| raw.strip_prefix("quen biet danh ")) {
        if sample {
            return response("Mình chỉ lưu biệt danh trên máy khi bạn dùng dữ liệu của mình.");
        }
        if !(3..=24).contains(&name.len()) || !name.bytes().all(|c| c.is_ascii_alphabetic()) {
            return response("Chọn biệt danh viết liền từ 3 đến 24 chữ cái nhé.");
        }
        let target = if save.is_some() {
            let Some(c) = courses
                .first()
                .filter(|c| !c.is_empty() && courses.iter().all(|s| s == *c))
            else {
                return response("Bạn chọn một môn trong danh sách rồi đặt biệt danh nhé.");
            };
            Some(c.as_str())
        } else {
            None
        };
        if !decisions::nickname(name, target) {
            return response("Mình chưa lưu được thay đổi. Bạn thử lại nhé.");
        }
        return response(if let Some(c) = target {
            format!("Mình đã nhớ môn {name} là {c} trên máy này. Gõ “quên biệt danh {name}” để bỏ.")
        } else {
            format!("Đã bỏ biệt danh {name}.")
        });
    }
    if !sample
        && has(&raw, "mon")
        && let Ok(data) = decisions::load()
    {
        static LABEL: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"\bmon ([a-z]{3,24})\b").unwrap());
        if let Some(caps) = LABEL.captures(&raw)
            && let Some(c) = data.course(&caps[1])
        {
            let rest = raw.replacen(&caps[0], " ", 1);
            let rest = rest.split_whitespace().collect::<Vec<_>>().join(" ");
            if matches!(
                rest.as_str(),
                "" | "con" | "the con" | "con thi sao" | "the con thi sao"
            ) {
                return switch_course(previous, c);
            }
            // Resolve the name before intent classification. A nickname can
            // itself be a common study word, e.g. "nhap".
            let mut p = plan(&rest, previous, &[], "", "");
            p.course = c.to_owned();
            return p;
        }
    }
    plan(text, previous, courses, pending, focus)
}

fn switch_course(previous: &str, course: &str) -> Plan {
    let kind = match previous {
        "lessons" | "exams" | "submitted" | "draft" | "group" => previous,
        _ => "open",
    };
    Plan {
        query: base(kind).into(),
        kind: kind.into(),
        course: course.into(),
        ..Plan::default()
    }
}

// A complete correction replaces the prior request. A short date or
// subject correction inherits only the relevant part of the last intent.
pub(super) fn correction(t: &str, previous: &str) -> Option<String> {
    if matches!(previous, "" | "unsupported") {
        return None;
    }
    let t = t.trim_end_matches(['?', '!', '.', ' ']);
    let rest = [
        "khong, y minh la ",
        "khong phai, ",
        "y minh la ",
        "minh nham, ",
        "nham, ",
        "sua lai thanh ",
        "khong, ",
    ]
    .iter()
    .find_map(|prefix| t.strip_prefix(prefix));
    let next = rest.unwrap_or(t);
    let subject = ["the con mon ", "vay con mon ", "con mon "]
        .iter()
        .find_map(|prefix| next.strip_prefix(prefix))
        .or_else(|| rest.and_then(|s| s.strip_prefix("mon ")));
    if let Some(c) = subject {
        let c = c.strip_suffix(" thi sao").unwrap_or(c);
        let kind = if previous == "requirements" {
            "open"
        } else {
            previous
        };
        if !c.is_empty()
            && !any(
                c,
                &[
                    "do", "nay", "ay", "kia", "thi", "nop", "hoc gi", "lich", "bai", "tin",
                ],
            )
        {
            return Some(format!("{} mon {c}", base(kind)));
        }
    }
    rest.map(str::to_owned)
}
