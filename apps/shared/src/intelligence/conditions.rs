// Structured constraints must survive lexical ranking and cannot be satisfied
// by the words in an assignment title.
use super::*;

static EXCLUDE_DRAFT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(?:khong tinh|ngoai tru|bo qua|tru|khong lay|khong phai) (?:bai |ban )?nhap\b")
        .unwrap()
});
static EXCLUDE_GROUP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"\b(?:khong tinh|ngoai tru|bo qua|tru|khong lay|khong phai) (?:bai |bai tap )?nhom\b",
    )
    .unwrap()
});
static BOTH: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"\b(?:(?:lich )?hoc(?: gi| mon gi)? (?:va|voi|hay) (?:lich )?thi(?: gi| mon gi)?|(?:lich )?thi(?: gi| mon gi)? (?:va|voi|hay) (?:lich )?hoc(?: gi| mon gi)?)\b"
).unwrap()
});
static DONE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(?:da (?:danh dau )?(?:hoan thanh|lam xong|xong)|hoan thanh roi)\b").unwrap()
});
static DUE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"\b(?:(?:chua|khong) (?:bi )?(?:qua|tre) han|qua han|tre han|con han|chua het han|gan nhat|sap den han nhat|sap den nhat)\b",
    )
    .unwrap()
});
pub(super) fn special(t: &str) -> Option<&'static str> {
    if any(t, &["hop thu", "inbox"]) {
        return Some("inbox");
    }
    if BOTH.is_match(t) && !any(t, &["deadline", "nop", "ranh", "thong bao"]) {
        return Some("schedule");
    }
    if any(
        t,
        &[
            "hoc bong",
            "tin truong",
            "tin tuc",
            "thong bao",
            "hoc phi",
            "scholarship",
        ],
    ) {
        return None;
    }
    if any(t, &["hbkk", "hbkkht"]) {
        return Some("news");
    }
    if DONE.is_match(t) && any(t, &["bai", "viec", "deadline"]) {
        return Some("done");
    }
    if has(t, "viec ca nhan") {
        return Some("personal");
    }
    if EXCLUDE_DRAFT.is_match(t) || EXCLUDE_GROUP.is_match(t) {
        return Some("open");
    }
    if DUE.is_match(t)
        && any(t, &["bai", "deadline", "han nop", "viec", "lab"])
        && !any(t, &["da nop", "yeu cau", "thi", "lich hoc"])
    {
        return Some(if has(t, "nhap") {
            "draft"
        } else if has(t, "nhom") {
            "group"
        } else {
            "open"
        });
    }
    None
}

pub(super) fn clean(t: &str, kind: &str) -> String {
    match kind {
        "inbox" => t.replace("hop thu", " ").replace("inbox", " "),
        "schedule" => BOTH.replace_all(t, "lich hoc").into_owned(),
        "done" => DONE
            .replace_all(t, " ")
            .replace("viec ca nhan", " ")
            .replace("viec nao", " "),
        "personal" => DUE
            .replace_all(t, " ")
            .replace("viec ca nhan", " ")
            .replace("chi hien ", " ")
            .replace("chi ", " "),
        "open" | "draft" | "group" => {
            let s = EXCLUDE_DRAFT.replace_all(t, " ");
            let s = EXCLUDE_GROUP.replace_all(&s, " ");
            DUE.replace_all(&s, " ").into_owned()
        }
        _ => t.to_owned(),
    }
}

pub(in crate::intelligence) fn due(f: &Fact) -> Option<chrono::NaiveDateTime> {
    Some(
        f.date
            .parse::<NaiveDate>()
            .ok()?
            .and_time(NaiveTime::parse_from_str(&f.time, "%H:%M").ok()?),
    )
}

#[derive(Default)]
struct DueFilter {
    late: bool,
    nearest: bool,
    future: bool,
}

fn due_filter(t: &str) -> DueFilter {
    let mut selection = DueFilter::default();
    for token in DUE.find_iter(t) {
        match token.as_str() {
            "qua han" | "tre han" => selection.late = true,
            "gan nhat" | "sap den nhat" | "sap den han nhat" => selection.nearest = true,
            _ => selection.future = true,
        }
    }
    selection.future |= selection.nearest;
    selection
}

pub(in crate::intelligence) fn resolve_due(t: &str, answer: &str) -> String {
    let rest = DUE.replace_all(t, " ");
    let rest = rest
        .split_whitespace()
        .filter(|w| !matches!(*w, "vua" | "va" | "nhung" | "van"))
        .collect::<Vec<_>>()
        .join(" ");
    format!("{rest} {answer}")
}

pub(in crate::intelligence) fn conflicting_due(t: &str) -> bool {
    let filter = due_filter(t);
    filter.late && filter.future
}

pub(in crate::intelligence) fn due_reason(t: &str) -> Option<&'static str> {
    let filter = due_filter(t);
    if filter.late {
        Some("Chưa hoàn thành và đã quá hạn")
    } else if filter.nearest {
        Some("Hạn sắp tới gần nhất")
    } else if filter.future {
        Some("Vẫn còn hạn")
    } else {
        None
    }
}

pub(super) fn constrain(
    t: &str,
    kind: &str,
    now: chrono::NaiveDateTime,
    facts: &[Fact],
    hits: &mut Vec<usize>,
) {
    if kind == "done" && has(t, "viec ca nhan") {
        hits.retain(|&i| facts[i].kind == "personal_done");
    }
    if !matches!(kind, "open" | "group" | "draft" | "personal") {
        return;
    }
    let DueFilter {
        late,
        nearest,
        future,
    } = due_filter(t);
    let exclude_draft = EXCLUDE_DRAFT.is_match(t);
    let exclude_group = EXCLUDE_GROUP.is_match(t);
    if !(late || future || exclude_draft || exclude_group) {
        return;
    }
    use chrono::Timelike;
    let now = now.with_second(0).unwrap().with_nanosecond(0).unwrap();
    hits.retain(|&i| {
        let f = &facts[i];
        !(exclude_draft && f.kind == "draft"
            || exclude_group
                && any(
                    &normalize(limited(&f.text)),
                    &["bai nhom", "bai tap nhom", "do an nhom"],
                ))
            && (!(late || future)
                || due(f).is_some_and(|at| (!late || at < now) && (!future || at >= now)))
    });
    if nearest {
        let first = hits.iter().filter_map(|&i| due(&facts[i])).min();
        hits.retain(|&i| due(&facts[i]) == first);
    }
}
