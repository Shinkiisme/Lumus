// Shared task frames. Strip only the question, leaving identifiers, subject,
// submission state and calendar constraints for structured retrieval.
use super::*;

static OUTPUT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
    r"\b(?:(?:phai|can) (?:nop|gui|up|upload|tai len)(?: (?:nhung|cac))?(?: (?:file|tep|tai lieu|san pham))? (?:gi|nao)|",
    r"(?:nop|gui|up|upload|tai len) (?:nhung |cac )?(?:file|tep|tai lieu) (?:gi|nao)|",
    r"(?:can|yeu cau|gom) (?:nhung )?(?:file|tep|tai lieu) (?:gi|nao)|",
    r"(?:yeu cau|checklist) (?:cua |cho )?(?:bai|lab)|nop kem gi)\b"
)).unwrap()
});
static STATUS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"\b(?:(?:da )?(?:nop|gui)(?: roi)? chua|tinh trang (?:nop(?: bai)?|bai nop)|trang thai (?:nop(?: bai)?|bai nop))\b"
).unwrap()
});
// "đã nộp X chưa" asks about X regardless of its recorded state.
// Remove only the verb and question particles, keeping the full object.
static CONFIRM_END: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?: (?:roi|xong))?(?: hay)? (?:chua|(?:dung|phai)(?: vay)? (?:khong|k)|chua vay)(?: (?:nhe|nhi|ha|a|vay|ta|nha))?$").unwrap()
});
static CONFIRM_VERB: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(?:(?:da|chua) )?(?:nop|gui|up|upload)(?: (?:roi|xong))?\b").unwrap()
});
static SPEAKER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:hinh nhu )?(?:(?:minh|to|em|toi|tui|t) )?").unwrap());

fn confirmation(t: &str) -> Option<String> {
    let end = CONFIRM_END.find(t)?;
    let core = &t[..end.start()];
    if !CONFIRM_VERB.is_match(core)
        || any(
            core,
            &[
                "bai nao",
                "nhung bai",
                "cac bai",
                "nop gi",
                "gui gi",
                "khi nao",
                "bao gio",
                "may gio",
                "phai nop",
                "can nop",
                "da nop tien",
            ],
        )
    {
        return None;
    }
    let clean = SPEAKER.replace(core, "");
    Some(
        CONFIRM_VERB
            .replace(&clean, " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" "),
    )
}

static BODY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"\b(?:(?:xem |doc )?(?:noi dung|mo ta)(?: cua)?|de bai (?:viet|ghi|noi) gi|de bai la gi)\b"
).unwrap()
});
static REMAINING: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"\b(?:con (?:han )?(?:bao lau|may (?:tieng|gio|ngay|phut)|bao nhieu (?:ngay|gio|tieng|phut))(?: nua)?(?: (?:thi |la )?(?:den han|toi han|het han|phai nop))?|bao lau nua (?:den han|toi han|het han|phai nop))\b"
).unwrap()
});
static REFERENCE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"^(?:(?:the |vay )?(?:con )?(?:(?:cai )?(?:bai|muc|cai|lab) (?:do|nay|ay|vua roi|luc nay)|no) )(.*)$"
).unwrap()
});
static EVERYWHERE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"^(?:tim|tra|kiem tra)(?: giup (?:minh|em))? (?:tren |trong )?(?:moi noi|tat ca cac nguon|tat ca nguon)(?: ve)?[ :]+"
).unwrap()
});

pub(super) fn across(t: &str) -> bool {
    EVERYWHERE.is_match(t)
}

pub(super) fn frame(t: &str) -> Option<&'static str> {
    if across(t) {
        return Some("search");
    }
    // “thì đến hạn” folds to “thi den han”; this is not an exam.
    let context = REMAINING.replace_all(t, " ");
    if any(
        &context,
        &[
            "thong bao",
            "hoc bong",
            "hop thu",
            "tin truong",
            "lich thi",
            "lich hoc",
            "thi",
            "ranh",
        ],
    ) {
        return None;
    }
    let task = any(
        t,
        &["lab", "bai", "deadline", "han nop", "btl", "do an", "quiz"],
    );
    if task && REMAINING.is_match(t) {
        return Some("countdown");
    }
    if task && BODY.is_match(t) && !any(t, &["yeu cau", "dinh dang", "file"]) {
        return Some("content");
    }
    if (task || query::LAB_NUMBER.is_match(t))
        && !any(t, &["bai nhom", "bai nao", "nhung bai"])
        && (STATUS.is_match(t) || confirmation(t).is_some())
    {
        return Some("status");
    }
    if OUTPUT.is_match(t)
        && (task || has(t, "nop"))
        && !any(
            t,
            &[
                "da nop",
                "da gui",
                "bai nao",
                "chua nop gi",
                "con phai nop gi",
            ],
        )
    {
        return Some("requirements");
    }
    None
}
pub(super) fn strip(t: &str, kind: &str) -> String {
    if kind == "status"
        && let Some(object) = confirmation(t)
    {
        return object;
    }
    let pattern = match kind {
        "requirements" => &*OUTPUT,
        "content" => &*BODY,
        "status" => &*STATUS,
        "countdown" => &*REMAINING,
        "search" => &*EVERYWHERE,
        _ => return t.to_owned(),
    };
    // "yêu cầu Lab 8" needs the Lab marker for strict number matching.
    let cleaned = pattern.replace_all(
        t,
        |c: &regex_lite::Captures<'_>| if c[0].ends_with(" lab") { " lab " } else { " " },
    );
    cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
}
pub(super) fn reference(t: &str) -> Option<&'static str> {
    let short = REFERENCE
        .captures(t)
        .and_then(|c| c.get(1))
        .map_or(t, |m| m.as_str());
    let short = [" nhe", " nhi", " vay", " a"]
        .iter()
        .find_map(|suffix| short.strip_suffix(suffix))
        .unwrap_or(short);
    let whole = |r: &Regex| r.find(short).is_some_and(|m| m.as_str() == short);
    if whole(&REMAINING) {
        Some("countdown")
    } else if whole(&STATUS)
        || confirmation(short)
            .is_some_and(|s| matches!(s.as_str(), "" | "bai" | "bai nay" | "bai do" | "no"))
    {
        Some("status")
    } else if whole(&BODY) {
        Some("content")
    } else if whole(&OUTPUT)
        || matches!(
            short,
            "nop gi" | "nop nhung gi" | "yeu cau gi" | "can gi" | "can nhung gi"
        )
    {
        Some("requirements")
    } else if matches!(
        short,
        "han khi nao"
            | "han luc nao"
            | "den han luc nao"
            | "nop may gio"
            | "bao gio phai nop"
            | "han nop la khi nao"
    ) {
        Some("open")
    } else {
        None
    }
}

pub(crate) fn source_label(kind: &str) -> &'static str {
    match kind {
        "lesson" => "Lịch học",
        "exam" => "Lịch thi",
        "news" => "Tin trường",
        "inbox" => "Hộp thư",
        "personal" | "personal_done" => "Việc cá nhân",
        _ => "Courses",
    }
}

fn remaining(now: chrono::NaiveDateTime, row: &Fact) -> String {
    use chrono::Timelike;
    if matches!(row.kind.as_str(), "done" | "submitted" | "personal_done") {
        return "Mục này đã hoàn thành theo dữ liệu đang lưu.".into();
    }
    let Some(due) = query::due(row) else {
        return "Chưa đủ ngày và giờ để tính thời gian còn lại.".into();
    };
    let minutes = (due - now.with_second(0).unwrap().with_nanosecond(0).unwrap()).num_minutes();
    if minutes == 0 {
        return "Đến hạn ngay trong phút này.".into();
    }
    let n = minutes.unsigned_abs();
    let parts = [(n / 1440, "ngày"), (n % 1440 / 60, "giờ"), (n % 60, "phút")]
        .into_iter()
        .filter(|(n, _)| *n != 0)
        .map(|(n, unit)| format!("{n} {unit}"))
        .collect::<Vec<_>>()
        .join(" ");
    if minutes < 0 {
        format!("Đã quá hạn {parts}.")
    } else {
        format!("Còn {parts} nữa là đến hạn.")
    }
}

// Return a grounded answer only when a single source supports the claim.
// This runs after the cross-record conflict check in both clients.
pub(crate) fn specific_reply(
    kind: &str,
    query: &str,
    count: usize,
    first: &Fact,
    now: chrono::NaiveDateTime,
) -> Option<String> {
    if kind == "search" {
        return Some(format!(
            "Mình tìm thấy {count} mục phù hợp. Mỗi kết quả có ghi nguồn để bạn mở xem."
        ));
    }
    if count > 1 && matches!(kind, "content" | "status" | "countdown") {
        return Some(format!(
            "Có {count} mục phù hợp. Bạn chọn số thứ tự để mình xem đúng mục nhé."
        ));
    }
    if count != 1 {
        return None;
    }
    let title = first.text.lines().next().unwrap_or_default();
    let short = title.chars().take(96).collect::<String>();
    Some(match kind {
        "countdown" => remaining(now, first),
        "status" => match first.kind.as_str() {
            "submitted" => "Courses ghi nhận bạn đã nộp bài.",
            "draft" => "Bài đang ở dạng nháp. Mình chưa thấy xác nhận nộp.",
            "open" => "Theo dữ liệu Courses đã lưu, bài này chưa nộp.",
            "done" => "Bạn đã đánh dấu xong trên máy. Mình chưa thấy Courses xác nhận nộp.",
            _ => "Chưa xác minh được trạng thái nộp. Bạn mở bài trên Courses để kiểm tra nhé.",
        }
        .into(),
        "content" => {
            let text = first.text.split_once('\n').map_or("", |(_, s)| s.trim());
            if text.is_empty() {
                return Some(
                    "Bài này chưa có mô tả trên máy. Bạn mở bài gốc để xem thêm nhé.".into(),
                );
            }
            let excerpt = text.chars().take(420).collect::<String>();
            let tail = if excerpt.len() < text.len() {
                "…"
            } else {
                ""
            };
            format!("Mô tả của {short}\n{excerpt}{tail}")
        }
        "requirements" if !short.is_empty() => format!("Mình tìm thấy bài “{short}”."),
        "news" if !short.is_empty() => format!("Có một tin phù hợp, “{short}”."),
        "open" | "draft"
            if any(
                &query::query_text(query),
                &["gan nhat", "sap den nhat", "sap den han nhat"],
            ) =>
        {
            format!("{short} có hạn gần nhất. {}", remaining(now, first))
        }
        _ => return None,
    })
}

pub(crate) fn freshness(kind: &str, age_minutes: Option<i64>) -> Option<&'static str> {
    if !matches!(
        kind,
        "open"
            | "draft"
            | "status"
            | "requirements"
            | "content"
            | "countdown"
            | "submitted"
            | "group"
    ) {
        return None;
    }
    match age_minutes {
        Some(age) if age >= 24 * 60 => Some(
            "Courses chưa cập nhật trong 24 giờ qua. Bạn nên đồng bộ trước khi dựa vào hạn nộp hoặc trạng thái bài.",
        ),
        Some(age) if age < -5 => {
            Some("Thời điểm đồng bộ nằm trong tương lai. Bạn kiểm tra giờ trên máy nhé.")
        }
        _ => None,
    }
}
