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
        r"\b(hk|hoc ky|k|khoa|dot|nhom|bai tap|bai|lab|lop|ca|nam hoc|csc|mth|phy|che|bio|sta|eng)\s*([0-9]+[a-z0-9]*|iii|ii|i)\b"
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
    if !linked
        && a.owner == b.owner
        && a.owner != "news"
        && !a.object.is_empty()
        && !b.object.is_empty()
    {
        return Separate;
    }
    if !a.reference.is_empty() && !b.reference.is_empty() && a.reference != b.reference {
        return Separate;
    }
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
#[test]
fn copy_does_not_spend_due() {
    let sent = BTreeSet::from([Delivery::New]);
    assert!(!select(&sent, &Delivery::New, false));
    assert!(select(&sent, &Delivery::Changed("v2".into()), false));
    assert!(select(&sent, &Delivery::Due(8, 1234, 1), false));
    assert!(!select(&sent, &Delivery::Due(8, 1234, 1), true));
}

use super::{Notice, Pending};
use crate::agenda;
use chrono::Local;
pub(crate) use store::Index;

pub(crate) fn alias(n: &Notice) -> String {
    #[cfg(lumus_mobile)]
    let n = &(n.0, &n.1, super::tidy(&n.2), &n.3, &n.4);
    hash(&serde_json::to_string(n).expect("notice fields are strings and integers"))
}

fn select(sent: &BTreeSet<Delivery>, event: &Delivery, quiet: bool) -> bool {
    !quiet && !sent.contains(event)
}

#[derive(Default)]
pub(crate) struct Details {
    // URLs are used before formatting the Courses and Classroom prefixes.
    pub news: BTreeMap<String, (String, bool, bool, i64)>,
    pub forum_revisions: BTreeMap<String, i64>,
    pub assignments: BTreeMap<String, (String, i64, i64)>,
}

fn reference(n: &Notice) -> String {
    let mut urls = BTreeSet::new();
    for (_, link) in n.4.parts() {
        let Some(link) = link else { continue };
        let Ok(u) = reqwest::Url::parse(&link) else {
            continue;
        };
        let host = u.host_str().unwrap_or_default();
        let path = u.path();
        let item = if host == "classroom.google.com" {
            path.contains("/a/") && path.contains("/c/")
        } else if crate::SITES
            .iter()
            .any(|s| link.starts_with(&format!("{}/", s.url)))
        {
            matches!(
                path,
                "/mod/assign/view.php" | "/mod/quiz/view.php" | "/mod/forum/discuss.php"
            ) && u
                .query_pairs()
                .any(|(k, v)| matches!(k.as_ref(), "id" | "d") && v.parse::<u64>().is_ok())
        } else {
            (host == "hcmus.edu.vn" || host.ends_with(".hcmus.edu.vn"))
                && (path.trim_matches('/').contains('/')
                    || path.chars().any(|c| c.is_ascii_digit()))
                && !path.contains("form")
        };
        if item {
            urls.insert(link);
        }
    }
    if urls.len() == 1 {
        urls.pop_first().unwrap()
    } else {
        String::new()
    }
}

fn member(n: &Notice, details: &Details) -> Option<(Member, Delivery)> {
    let link = agenda::browser_url(&n.3)?;
    let kind = n.1.as_str();
    let school = kind == "Tin trường";
    let forum = matches!(kind, super::FORUM_NEW | super::FORUM_EDIT);
    let assignment = details.assignments.get(&n.3);
    if !school && !forum && assignment.is_none() && kind != "Bài tập mới" {
        return None;
    }
    let owner = if school {
        "news"
    } else if super::classroom_notice(n) {
        if !link.contains("/a/") {
            return None;
        }
        "classroom"
    } else {
        crate::SITES
            .iter()
            .find(|s| link.starts_with(&format!("{}/", s.url)))?
            .key
    };
    let heading = n.2.lines().next()?;
    let title = if school {
        heading
    } else {
        heading.split_once(" · ").map_or(heading, |(_, t)| t)
    };
    let mut e = Evidence {
        object: link,
        owner: owner.into(),
        ..Default::default()
    };
    let mut proposal_out = Proposal::default();
    let delivery = if !school && !forum {
        e.target = assignment.map_or_else(|| e.object.clone(), |(target, _, _)| target.clone());
        e.scope = scope(title);
        if let Some((_, due, _)) = assignment {
            e.due = chrono::DateTime::from_timestamp(*due, 0)?
                .format("%H:%M %d/%m/%Y")
                .to_string();
        }
        e.text_hash = hash(&format!("{}\n{}", e.target, e.due));
        match (kind, assignment) {
            ("Sắp đến hạn", Some((_, due, mark))) => Delivery::Due(0, *due, *mark),
            ("Hạn nộp đã thay đổi", _) => Delivery::Changed(e.text_hash.clone()),
            _ => Delivery::New,
        }
    } else {
        let (body, complete, relevant, revision) = if school {
            let (body, complete, relevant, revision) = details.news.get(&n.3)?;
            (body.as_str(), *complete, *relevant, *revision)
        } else {
            (n.4.as_str(), !n.4.is_empty(), true, n.0)
        };
        let plain = normalize(&format!("{title}\n{body}"));
        e.scope = scope(&plain);
        if forum && let Some(course) = n.2.lines().nth(1) {
            let course = course.rsplit_once(" · ").map_or(course, |(name, _)| name);
            e.scope.insert("course".into(), normalize(course));
        }
        let audience = e.scope.get("k").is_none_or(|k| {
            crate::ui::news::saved_intake()
                .is_some_and(|y| *k == y.to_string() || *k == (y % 100).to_string())
        });
        let targeted = ["lop", "nhom", "ca"]
            .iter()
            .any(|tag| e.scope.contains_key(*tag));
        e.complete = complete;
        e.revision = if forum {
            details.forum_revisions.get(&n.3).copied()
        } else {
            Some(revision)
        };
        e.cancelled = [
            "huy han",
            "huy thong bao",
            "huy lich",
            "khong con phai",
            "huy yeu cau",
            "thu hoi",
            "huy nop",
        ]
        .iter()
        .any(|w| plain.contains(w));
        e.correction = ["gia han", "doi han", "han moi", "dinh chinh", "lui han"]
            .iter()
            .any(|w| plain.contains(w));
        e.reference = reference(n);
        if e.reference.is_empty() && !body.is_empty() {
            let mut copy = n.clone();
            copy.4 = body.into();
            e.reference = reference(&copy);
        }
        e.action = [
            "dang ky",
            "nop bai",
            "dong hoc phi",
            "nop ho so",
            "nop bao cao",
            "nghi hoc",
            "doi phong",
            "hoc bu",
        ]
        .into_iter()
        .find(|w| plain.contains(w))
        .unwrap_or_default()
        .into();
        e.text_hash = hash(&plain.split_whitespace().collect::<Vec<_>>().join(" "));
        proposal_out = proposal(
            title,
            body,
            Local::now().naive_local(),
            complete,
            relevant && audience && !targeted && !e.cancelled,
        );
        e.due = proposal_out.due.clone();
        if kind == super::FORUM_EDIT {
            Delivery::Changed(e.text_hash.clone())
        } else {
            Delivery::New
        }
    };
    Some((
        Member {
            evidence: e,
            title: title.to_owned(),
            aliases: BTreeSet::from([alias(n)]),
            proposal: proposal_out,
        },
        delivery,
    ))
}

impl Index {
    pub(crate) fn changed_news(&self, link: &str, title: &str, body: &str) -> bool {
        let key = hash(&format!("news\n{link}"));
        self.groups
            .values()
            .find_map(|g| g.members.get(&key))
            .is_some_and(|m| {
                !body.is_empty()
                    && m.evidence.text_hash
                        != hash(
                            &normalize(&format!("{title}\n{body}"))
                                .split_whitespace()
                                .collect::<Vec<_>>()
                                .join(" "),
                        )
            })
    }

    // Work on a snapshot. The caller persists it only after the operating system accepts delivery.
    #[cfg(test)]
    fn prepare(&mut self, p: &Pending) -> Vec<Notice> {
        self.prepare_groups(p, &mut BTreeSet::new())
    }
    pub(super) fn prepare_groups(
        &mut self,
        p: &Pending,
        changed: &mut BTreeSet<String>,
    ) -> Vec<Notice> {
        let mut out = vec![];
        let mut rows = vec![];
        for (list, quiet) in [(&p.notices, false), (&p.silent, true)] {
            for n in list {
                if let Some((m, event)) = member(n, &p.details) {
                    rows.push((m, event, n, quiet))
                } else if !quiet {
                    out.push(n.clone());
                }
            }
        }
        rows.sort_by_cached_key(|(m, _, _, quiet)| (*quiet, m.evidence.target.is_empty(), m.key()));
        for (m, mut event, n, quiet) in rows {
            let key = m.key();
            let old = self
                .groups
                .values()
                .find(|g| g.members.contains_key(&key))
                .map(|g| (g.version.clone(), g.members[&key].evidence.complete));
            let id = self.classify(m);
            let g = self.groups.get_mut(&id).unwrap();
            if old.as_ref().map_or_else(
                || g.members.len() == 1 || (g.source == key && (g.task.is_none() || g.official())),
                |(previous, _)| *previous != g.version,
            ) {
                changed.insert(id.clone());
            }
            if let Some((previous, complete)) = old
                && g.version != previous
                && complete
                && event == Delivery::New
            {
                event = Delivery::Changed(g.version.clone());
            }
            if matches!(event, Delivery::New) && !g.sent.is_empty() {
                continue;
            }
            if select(&g.sent, &event, quiet) {
                g.sent.insert(event);
                out.push(n.clone());
            }
        }
        super::newest_first(&mut out);
        out
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Card {
    pub members: Vec<Notice>,
    pub group: String,
    pub version: String,
    pub sources: Vec<(String, String)>,
    pub before: String,
    pub due: String,
    pub quote: String,
    pub actions: Vec<(&'static str, String, String)>,
}
pub(crate) fn project(index: &Index, raw: &[Notice]) -> Vec<(Notice, Card)> {
    let mut known = BTreeMap::new();
    for (id, g) in &index.groups {
        for m in g.members.values() {
            for a in &m.aliases {
                known.insert(a, (id, g));
            }
        }
    }
    let mut shown = BTreeMap::new();
    let mut out: Vec<(Notice, Card)> = Vec::new();
    for n in raw {
        let Some(&(id, g)) = known.get(&alias(n)) else {
            out.push((
                n.clone(),
                Card {
                    members: vec![n.clone()],
                    ..Default::default()
                },
            ));
            continue;
        };
        let pos = *shown.entry(id).or_insert_with(|| {
            out.push((n.clone(), g.review(index, id)));
            out.len() - 1
        });
        out[pos].1.members.push(n.clone());
    }
    out
}

#[test]
fn repeated_notice_is_one_card_across_passes() {
    let mut index = Index::default();
    let url = "https://www.fit.hcmus.edu.vn/news/123";
    let mut p = Pending::default();
    p.details
        .news
        .insert(url.into(), ("Tin mới".into(), true, true, 1));
    p.queue(
        (
            100,
            "Tin trường".into(),
            "Đăng ký HK2".into(),
            url.into(),
            "".into(),
        ),
        false,
    );
    p.queue(
        (
            101,
            super::FORUM_NEW.into(),
            "FIT · Đăng ký HK2".into(),
            format!("{}/mod/forum/discuss.php?d=552", crate::SITES[0].url),
            url.into(),
        ),
        false,
    );
    assert_eq!(index.prepare(&p).len(), 1);
    assert_eq!(project(&index, &p.notices).len(), 1);
    assert!(index.prepare(&p).is_empty());
    assert_eq!(project(&index, &p.notices)[0].1.sources.len(), 2);
}
#[test]
fn stale_action_is_rejected() {
    let mut index = Index::default();
    let id = index.classify(Member {
        evidence: Evidence {
            object: "a".into(),
            text_hash: "v1".into(),
            ..Default::default()
        },
        ..Default::default()
    });
    assert!(index.action(&id, "v0", "dismiss", "", "").is_err());
    assert!(index.action(&id, "v1", "unknown", "", "").is_err());
    index.prune("");
    assert!(index.action(&id, "v1", "confirm", "", "").is_err());
}

const STALE: &str = "Thông báo đã thay đổi. Hãy mở lại để kiểm tra.";
fn label(owner: &str) -> String {
    match owner {
        "news" => "Tin trường",
        "classroom" => "Classroom",
        _ => crate::SITES
            .iter()
            .find(|s| s.key == owner)
            .map_or("Courses", |s| s.name),
    }
    .into()
}
impl Group {
    fn token(&self) -> String {
        hash(&format!(
            "{}:{}:{:?}:{}:{}:{}:{}:{:?}",
            self.version,
            self.source,
            self.task,
            self.dismissed,
            self.confirmed,
            self.conflict,
            self.candidate,
            self.members.keys().collect::<Vec<_>>()
        ))
    }
    fn review(&self, index: &Index, id: &str) -> Card {
        let mut c = Card {
            group: id.into(),
            version: self.token(),
            before: self.before.clone(),
            ..Default::default()
        };
        for (key, m) in &self.members {
            let name = label(&m.evidence.owner);
            c.sources.push((name.clone(), m.evidence.object.clone()));
            if self.members.len() > 1 && key != &self.source {
                c.actions
                    .push(("split", key.clone(), format!("Tách {name} · {}", m.title)));
            }
        }
        let Some(m) = self.selected() else { return c };
        c.due = if self.confirmed {
            m.proposal.due.clone()
        } else {
            m.evidence.due.clone()
        };
        if self.dismissed {
            return c;
        }
        if self.conflict {
            c.quote = "Cần kiểm tra lại thông tin giữa các phiên bản.".into();
        }
        if !self.official() && !m.proposal.quote.is_empty() {
            c.quote.push_str(&format!("\n“{}”", m.proposal.quote));
            if !self.confirmed && !m.evidence.cancelled {
                if !c.due.is_empty() && c.due.contains(':') {
                    c.actions.push((
                        "confirm",
                        String::new(),
                        if self.task.is_some() {
                            "Xác nhận hạn"
                        } else {
                            "Thêm hạn"
                        }
                        .into(),
                    ));
                }
                c.actions
                    .push(("edit", String::new(), "Lưu hạn đã sửa".into()));
                if self.task.is_some() && !self.conflict {
                    c.actions.push(("undo", String::new(), "Hoàn tác".into()));
                }
            }
            if self.confirmed {
                c.quote.push_str("\nĐã xác nhận hạn.");
            } else if self.task.is_some() && !self.conflict {
                c.quote.push_str("\nĐã tự thêm trên máy.");
            }
        }
        if let Some(other) = index.groups.get(&self.candidate)
            && self.task.is_none()
            && !(self.official() && other.official())
            && let Some(target) = other.selected()
        {
            c.actions.push((
                "merge",
                self.candidate.clone(),
                format!("Gộp với {}", target.title),
            ));
            c.sources.push((
                format!("Đối chiếu · {}", label(&target.evidence.owner)),
                target.evidence.object.clone(),
            ));
        }
        if !self.confirmed
            && (self.conflict
                || self.task.is_none() && !m.proposal.quote.is_empty() && !self.official())
        {
            c.actions.push(("dismiss", String::new(), "Bỏ qua".into()));
        }
        c
    }
}

impl Index {
    fn action(
        &mut self,
        id: &str,
        version: &str,
        action: &str,
        member: &str,
        due: &str,
    ) -> crate::Result<()> {
        let g = self.groups.get(id).ok_or(STALE)?;
        if version != g.token()
            || !g
                .review(self, id)
                .actions
                .iter()
                .any(|(a, m, _)| *a == action && m == member)
        {
            return Err(STALE);
        }
        let m = g.selected().ok_or(STALE)?;
        match action {
            "dismiss" => self.groups.get_mut(id).unwrap().dismissed = true,
            "split" => {
                let g = self.groups.get_mut(id).unwrap();
                let row = g.members.remove(member).ok_or(STALE)?;
                for other in g.members.keys() {
                    self.splits.insert(pair(member, other));
                }
                let mut split = Group {
                    sent: g.sent.clone(),
                    conflict: true,
                    ..Default::default()
                };
                split.members.insert(member.into(), row);
                split.reset_source(member.into());
                let mut new_id = member.to_string();
                while self.groups.contains_key(&new_id) {
                    new_id = hash(&new_id);
                }
                self.groups.insert(new_id, split);
            }
            "merge" => {
                let from = self.groups.remove(id).ok_or(STALE)?;
                let other = self.groups.get_mut(member).ok_or(STALE)?;
                other.members.extend(from.members);
                other.sent.extend(from.sent);
                if !from.before.is_empty() {
                    other.conflict = true;
                }
                for group in self.groups.values_mut().filter(|g| g.candidate == id) {
                    group.candidate.clear();
                }
            }
            "edit" | "confirm" => {
                let due = if action == "edit" {
                    due.trim()
                } else {
                    &m.proposal.due
                };
                let expected = if g.task.is_some() {
                    Some(if g.conflict && !g.before.is_empty() {
                        g.before.as_str()
                    } else {
                        m.proposal.due.as_str()
                    })
                } else {
                    None
                };
                let task = crate::ui::personal::Inference {
                    group: id,
                    version: &g.version,
                    title: &m.title,
                    source: &m.evidence.object,
                    expected,
                    due,
                    confirm: true,
                }
                .save()?;
                let due = due.to_owned();
                let g = self.groups.get_mut(id).unwrap();
                g.task = Some(task);
                g.confirmed = true;
                g.conflict = false;
                g.members.get_mut(&g.source).unwrap().proposal.due = due;
            }
            "undo" => {
                crate::ui::personal::undo_inferred(id, &g.version, &g.before)?;
                let g = self.groups.get_mut(id).unwrap();
                if g.before.is_empty() {
                    g.task = None;
                }
                g.dismissed = true;
            }
            _ => return Err(STALE),
        }
        Ok(())
    }
}
pub(crate) fn act(
    id: &str,
    version: &str,
    action: &str,
    member: &str,
    due: &str,
) -> crate::Result<()> {
    let _guard = super::lock()?;
    let _classroom = crate::classroom::guard()?;
    let dir = super::data_dir();
    let mut index = Index::load(&dir)?;
    index.action(id, version, action, member, due)?;
    index.save(&dir)
}

pub(crate) fn prune_owner(owner: &str) -> crate::Result<()> {
    let dir = super::data_dir();
    let mut index = match Index::load(&dir) {
        Ok(index) => index,
        Err(e) => {
            crate::ui::personal::prune_inferred(owner, &BTreeSet::new())?;
            return Err(e);
        }
    };
    let affected = index
        .groups
        .values()
        .any(|g| g.members.values().any(|m| m.evidence.owner == owner));
    index.prune(owner);
    crate::ui::personal::prune_inferred(owner, &index.groups.keys().cloned().collect())?;
    if affected {
        index.save(&dir)?;
    }
    Ok(())
}
#[cfg(test)]
#[path = "grouping/replay.rs"]
mod replay;

impl Index {
    fn reconcile(
        &mut self,
        changed: &BTreeSet<String>,
        moves: bool,
        mut save: impl FnMut(crate::ui::personal::Inference<'_>) -> crate::Result<u64>,
    ) {
        for id in changed {
            let Some(g) = self.groups.get_mut(id) else {
                continue;
            };
            if g.dismissed || g.confirmed || g.conflict || g.official() {
                continue;
            }
            let Some(m) = g.selected() else { continue };
            if !m.proposal.auto || m.evidence.cancelled || !m.evidence.reference.is_empty() {
                continue;
            }
            let expected = if g.task.is_some() {
                if !moves || !m.evidence.correction || g.before.is_empty() {
                    g.conflict = true;
                    continue;
                }
                Some(g.before.as_str())
            } else {
                if m.evidence.correction {
                    g.conflict = true;
                    continue;
                }
                None
            };
            let draft = crate::ui::personal::Inference {
                group: id,
                version: &g.version,
                title: &m.title,
                source: &m.evidence.object,
                expected,
                due: &m.proposal.due,
                confirm: false,
            };
            match save(draft) {
                Ok(task) => g.task = Some(task),
                Err(_) => g.conflict = true,
            }
        }
    }
    pub(crate) fn apply_deadlines(
        &mut self,
        changed: &BTreeSet<String>,
        prefs: &crate::alerts::Preferences,
    ) {
        use crate::alerts::Flag::*;
        if prefs.has(Enabled) && prefs.has(Deadline) && crate::intelligence::notices_enabled() {
            self.reconcile(changed, prefs.has(Moves) && prefs.has(MovesAuto), |draft| {
                draft.save()
            });
        }
    }
    pub(super) fn personal_reminder(&mut self, n: &Notice, changed: &BTreeSet<String>) -> bool {
        let Some(task) =
            n.3.strip_prefix("personal-")
                .and_then(|s| s.parse::<u64>().ok())
        else {
            return false;
        };
        let Some((id, g)) = self.groups.iter_mut().find(|(_, g)| g.task == Some(task)) else {
            return false;
        };
        if let Some(m) = g.members.get_mut(&g.source) {
            m.aliases.insert(alias(n));
        }
        changed.contains(id) && !g.conflict && !g.confirmed && !g.dismissed
    }
}

impl Index {
    // Foreground reads may complete a preview, but may not consume a new delivery.
    pub(crate) fn enrich(
        &mut self,
        n: &Notice,
        data: (String, bool, bool, i64),
        changed: &mut BTreeSet<String>,
    ) {
        let id = alias(n);
        if !self.groups.values().any(|g| {
            g.members.values().any(|m| {
                m.aliases.contains(&id) && !m.evidence.complete && m.evidence.object == n.3
            })
        }) {
            return;
        }
        let mut details = Details::default();
        details.news.insert(n.3.clone(), data);
        if let Some((m, _)) = member(n, &details) {
            changed.insert(self.classify(m));
        }
    }
}
