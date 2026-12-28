// Shared inbox decisions. A reference to a submission is not a second submission.
use crate::agenda::normalize;
use regex_lite::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Evidence {
    pub owner: String,
    pub object: String,
    pub target: String,
    pub reference: String,
    pub scope: BTreeMap<String, String>,
    pub action: String,
    pub text_hash: String,
    pub revision: Option<i64>,
    pub due: String,
    pub complete: bool,
    pub correction: bool,
    pub cancelled: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Relation {
    Copy,
    Update,
    Cancel,
    Review,
    Related,
    Separate,
}

fn scope(text: &str) -> BTreeMap<String, String> {
    static TAG: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
        r"\b(hk|hoc ky|k|khoa|dot|nhom|bai tap|bai|lab|lop|ca|nam hoc|[a-z]{2,5})\s*([0-9]+[a-z0-9]*|iii|ii|i)\b"
    ).unwrap()
    });
    let mut out = BTreeMap::<String, String>::new();
    for cap in TAG.captures_iter(&normalize(text)) {
        let tag = match &cap[1] {
            "hoc ky" => "hk",
            "khoa" => "k",
            "bai tap" => "bai",
            "ngay" | "luc" | "den" | "truoc" | "han" | "nam" | "thang" => continue,
            t => t,
        };
        let value = match &cap[2] {
            "i" => "1",
            "ii" => "2",
            "iii" => "3",
            v => v,
        };
        out.entry(tag.into())
            .and_modify(|old| {
                if old != value {
                    *old = "?".into()
                }
            })
            .or_insert_with(|| value.into());
    }
    out
}

fn relation(a: &Evidence, b: &Evidence) -> Relation {
    use Relation::*;
    let same = |x: &str, y: &str| !x.is_empty() && x == y;
    if (!a.target.is_empty() && !b.target.is_empty() && a.target != b.target)
        || a.scope
            .iter()
            .any(|(k, v)| b.scope.get(k).is_some_and(|w| w != v || v == "?"))
    {
        return Separate;
    }
    let origin = same(&a.object, &b.object) && a.owner == b.owner;
    let linked = origin
        || same(&a.reference, &b.object)
        || same(&b.reference, &a.object)
        || same(&a.reference, &b.reference);
    let exact = a.complete
        && b.complete
        && a.scope == b.scope
        && !a.scope.is_empty()
        && same(&a.action, &b.action)
        && same(&a.text_hash, &b.text_hash);
    if !linked && !exact {
        return if same(&a.action, &b.action) && a.scope == b.scope && !a.scope.is_empty() {
            Review
        } else if same(&a.due, &b.due) {
            Related
        } else {
            Separate
        };
    }
    if a.text_hash == b.text_hash && a.due == b.due && origin {
        return Copy;
    }
    if b.cancelled || a.cancelled {
        return Cancel;
    }
    if origin
        && b.correction
        && b.revision
            .zip(a.revision)
            .is_some_and(|(new, old)| new > old)
    {
        return Update;
    }
    if (!a.due.is_empty() && !b.due.is_empty() && a.due != b.due)
        || a.correction != b.correction
        || (origin && a.complete && b.complete && a.text_hash != b.text_hash)
    {
        return Review;
    }
    Copy
}

fn accepts(members: &[Evidence], next: &Evidence) -> bool {
    !members.is_empty() && members.iter().all(|m| relation(m, next) == Relation::Copy)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn separate_targets_and_no_bridge() {
        let make = |id| Evidence {
            target: format!("https://courses.example/mod/assign/view.php?id={id}"),
            ..Default::default()
        };
        let a = make(12);
        let b = make(13);
        assert_eq!(relation(&a, &b), Relation::Separate);
        assert!(!accepts(&[a, b], &Evidence::default()));
    }
}

#[test]
fn identity_and_scope() {
    let make = |s: &str| Evidence {
        scope: scope(s),
        reference: "https://fit.hcmus.edu.vn/p/71".into(),
        ..Default::default()
    };
    for (a, b) in [
        ("K24", "K25"),
        ("HK1", "Học kỳ II"),
        ("Đợt 1", "Đợt 2"),
        ("Bài 1", "Bài 10"),
        ("Nhóm 1", "Nhóm 2"),
    ] {
        assert_eq!(relation(&make(a), &make(b)), Relation::Separate);
        assert!(!accepts(&[make(""), make(a)], &make(b)));
    }
    assert_eq!(relation(&make("HK2"), &make("Học kỳ II")), Relation::Copy);
    let post = |id| Evidence {
        object: format!("https://courses.example/mod/forum/discuss.php?d={id}"),
        ..Default::default()
    };
    assert_eq!(relation(&post(1), &post(2)), Relation::Separate);
}

#[test]
fn clipped_notice_never_creates() {
    crate::intelligence::set_edge_ai_enabled(true);
    let now = chrono::NaiveDate::from_ymd_opt(2027, 1, 1)
        .unwrap()
        .and_hms_opt(8, 0, 0)
        .unwrap();
    let body = "Mở ngày 02/01/2027. Hạn đăng ký 17h ngày 05/01/2027. Công bố ngày 08/01/2027.";
    let check = |s, complete| proposal("Đăng ký học phần", s, now, complete, true);
    assert!(!check(body, false).auto);
    let p = check(body, true);
    assert_eq!(p.due, "17:00 05/01/2027");
    assert!(p.auto, "{p:?}");
    for s in [
        "Hạn nộp ngày 05/01/2027",
        "Hạn nộp bài 1 17h ngày 05/01/2027. Hạn nộp bài 2 17h ngày 05/01/2027.",
        "Không cần nộp trước 17h ngày 05/01/2027.",
    ] {
        assert!(!check(s, true).auto);
    }
    crate::intelligence::set_edge_ai_enabled(false);
    assert!(!check(body, true).auto);
}

#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct Proposal {
    pub due: String,
    pub quote: String,
    pub auto: bool,
}

pub(crate) fn proposal(
    title: &str,
    body: &str,
    now: chrono::NaiveDateTime,
    complete: bool,
    relevant: bool,
) -> Proposal {
    use crate::{intelligence, ui::personal::deadline_candidates};
    static CUE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
        r"\b(han (nop|dang ky|chot|cuoi|moi|dong|thanh toan|gui)|cham nhat|gia han|deadline|nop truoc)\b").unwrap()
    });
    let text = format!("{title}\n{body}");
    let plain = normalize(&text);
    if !CUE.is_match(&plain) {
        return Proposal::default();
    }
    let hints = deadline_candidates(title, body, now);
    let findings = intelligence::analyze(&text, None);
    let tasks: Vec<_> = findings.iter().filter(|f| f.kind == "task").collect();
    let Some((day, time, quote)) = hints.first() else {
        if let Some(f) = tasks
            .first()
            .filter(|f| f.date.is_empty() && !f.quote.is_empty())
        {
            return Proposal {
                quote: f.quote.clone(),
                ..Default::default()
            };
        }
        return Proposal::default();
    };
    let ambiguous = [
        "khong ",
        "chua ",
        "huy ",
        "de xuat",
        "du kien",
        "xin gia han",
        "neu ",
        "tam hoan",
        "tuy chon",
        "da het han",
    ]
    .iter()
    .any(|w| plain.contains(w));
    let explicit = !time.is_empty()
        && hints.len() == 1
        && CUE.find_iter(&plain).count() == 1
        && tasks.len() == 1
        && tasks[0].time == *time
        && text.contains(&tasks[0].quote)
        && chrono::NaiveDate::parse_from_str(day, "%d/%m/%Y")
            .is_ok_and(|d| tasks[0].date == d.to_string());
    Proposal {
        due: if hints.len() == 1 {
            format!("{time} {day}").trim().into()
        } else {
            String::new()
        },
        quote: quote.chars().take(320).collect(),
        auto: complete && relevant && explicit && !ambiguous && intelligence::notices_enabled(),
    }
}
#[path = "grouping/store.rs"]
mod store;
use store::*;
