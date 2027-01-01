// All date and intent decisions are made by the same Rust implementation as desktop.
use crate::intelligence::{self, Fact};
use chrono::NaiveDate;

#[uniffi::export]
pub fn set_edge_ai_enabled(enabled: bool) {
    intelligence::set_edge_ai_enabled(enabled);
}

#[uniffi::export]
pub fn edge_ai_ready() -> bool {
    intelligence::edge_ai_ready()
}

#[derive(uniffi::Record)]
pub struct InsightRow {
    pub kind: String,
    pub title: String,
    pub quote: String,
    pub date: String,
    pub time: String,
}

#[derive(uniffi::Record)]
pub struct StudyFact {
    pub kind: String,
    pub text: String,
    pub date: String,
    pub time: String,
}

#[uniffi::export]
pub fn analyze_text(text: String, posted: String) -> Vec<InsightRow> {
    intelligence::analyze(&text, posted.parse().ok())
        .into_iter()
        .map(|f| InsightRow {
            kind: f.kind,
            title: f.title,
            quote: f.quote,
            date: f.date,
            time: f.time,
        })
        .collect()
}

#[uniffi::export]
pub fn check_requirements(text: String, names: Vec<String>) -> Vec<String> {
    intelligence::checklist(&text, &names)
}

#[uniffi::export]
pub fn query_kind(text: String) -> String {
    intelligence::query_kind(&text)
}

// Keep date-only callers compatible. Chat passes the local minute for deadline comparisons.
fn local_clock(value: &str) -> Option<chrono::NaiveDateTime> {
    chrono::NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M")
        .ok()
        .or_else(|| value.parse::<NaiveDate>().ok()?.and_hms_opt(0, 0, 0))
}

#[uniffi::export]
pub fn ask_lumus(text: String, today: String, facts: Vec<StudyFact>) -> Vec<u32> {
    let Some(now) = local_clock(&today) else {
        return vec![];
    };
    let rows = study_rows(facts);
    intelligence::ask_at(&text, now, &rows)
        .into_iter()
        .filter_map(|i| u32::try_from(i).ok())
        .collect()
}

#[uniffi::export]
pub fn follows_last_answer(text: String) -> bool {
    intelligence::is_follow_up(&text)
}

#[uniffi::export]
pub fn follow_up_requirements(text: String) -> bool {
    intelligence::asks_requirements(&text)
}

// Only the previous turn's assignment IDs, resolved against current data,
// are included by the caller. Indices refer to that exact order.
#[uniffi::export]
pub fn ask_follow_up(text: String, now: String, facts: Vec<StudyFact>) -> Vec<u32> {
    let Ok(now) = chrono::NaiveDateTime::parse_from_str(&now, "%Y-%m-%dT%H:%M") else {
        return vec![];
    };
    intelligence::follow_up(&text, now, &study_rows(facts))
        .into_iter()
        .filter_map(|i| u32::try_from(i).ok())
        .collect()
}
#[uniffi::export]
pub fn dismiss_insight(key: String) -> bool {
    crate::decisions::dismiss(&key)
}
#[uniffi::export]
pub fn insight_dismissed(key: String) -> bool {
    crate::decisions::dismissed(&key)
}
#[uniffi::export]
pub fn attached_requirements(site: String, id: u64) -> Vec<String> {
    crate::decisions::attached(&site, id)
}
#[uniffi::export]
pub fn attach_requirement(site: String, id: u64, quote: String) -> bool {
    crate::decisions::attach(&site, id, &quote)
}

fn study_rows(facts: Vec<StudyFact>) -> Vec<Fact> {
    facts
        .into_iter()
        .map(|f| Fact {
            kind: f.kind,
            text: f.text,
            date: f.date,
            time: f.time,
        })
        .collect()
}

#[uniffi::export]
pub fn contextual_question(text: String, previous: String, prior_query: String) -> String {
    intelligence::chat::contextual_query(&text, &previous, &prior_query)
}

#[derive(uniffi::Record)]
pub struct LessonWindow {
    pub from: String,
    pub days: u32,
}

#[uniffi::export]
pub fn chat_lesson_window(text: String, today: String) -> Option<LessonWindow> {
    let (first, days) = intelligence::lesson_window(&text, today.parse().ok()?);
    Some(LessonWindow {
        from: first.to_string(),
        days,
    })
}

#[uniffi::export]
pub fn availability_summary(text: String, today: String, facts: Vec<StudyFact>) -> String {
    let Some(now) = local_clock(&today) else {
        return String::new();
    };
    intelligence::availability_at(&text, now, &study_rows(facts))
}

#[derive(uniffi::Record)]
pub struct ChatPlan {
    pub course_names: Vec<String>,
    pub course_code: String,
    pub exam_keys: Vec<String>,
    pub query: String,
    pub course: String,
    pub pick: Option<u32>,
    pub prompt: String,
    pub follow: bool,
    pub kind: String,
}

#[uniffi::export]
pub fn plan_chat(
    text: String,
    previous: String,
    courses: Vec<String>,
    pending: String,
    focus: String,
) -> ChatPlan {
    let p = intelligence::chat::plan(&text, &previous, &courses, &pending, &focus);
    p.into()
}

#[uniffi::export]
pub fn personalized_chat(
    text: String,
    previous: String,
    courses: Vec<String>,
    pending: String,
    focus: String,
    sample: bool,
) -> ChatPlan {
    intelligence::chat::personalized(&text, &previous, &courses, &pending, &focus, sample).into()
}

#[uniffi::export]
pub fn reselect_chat(text: String) -> bool {
    intelligence::chat::reselect(&text)
}

#[uniffi::export]
pub fn rate_chat(correct: bool) -> bool {
    crate::decisions::vote("", correct)
}

#[uniffi::export]
pub fn rate_chat_kind(kind: String, correct: bool) -> bool {
    crate::decisions::vote(&kind, correct)
}

impl From<intelligence::chat::Plan> for ChatPlan {
    fn from(p: intelligence::chat::Plan) -> Self {
        ChatPlan {
            course_names: vec![],
            course_code: p.course_code,
            exam_keys: vec![],
            query: p.query,
            course: p.course,
            pick: p.pick,
            prompt: p.prompt,
            follow: p.follow,
            kind: p.kind,
        }
    }
}

#[uniffi::export]
pub fn chat_reply(
    query: String,
    kind: String,
    count: u32,
    course: String,
    date: String,
    time: String,
    follow: bool,
) -> String {
    let n = count as usize;
    let kind = if intelligence::chat::ambiguous(&query, n) {
        "ambiguous"
    } else {
        &kind
    };
    let note = intelligence::chat::reply(kind, n, &course, &date, &time, follow);
    intelligence::chat::source_note(&query, kind, n, note)
}

#[uniffi::export]
pub fn explicit_chat_course(question: String, course: String) -> bool {
    intelligence::chat::explicit_course(&question, &course)
}

#[uniffi::export]
pub fn ambiguous_lab(question: String, count: u32) -> bool {
    intelligence::chat::ambiguous(&question, count as usize)
}

#[allow(clippy::too_many_arguments)]
#[uniffi::export]
pub fn study_chat(
    text: String,
    previous: String,
    courses: Vec<String>,
    pending: String,
    focus: String,
    sample: bool,
    names: Vec<String>,
    codes: std::collections::HashMap<String, String>,
    exams: std::collections::HashMap<String, String>,
) -> ChatPlan {
    study_chat_turn(
        text,
        previous,
        String::new(),
        courses,
        pending,
        focus,
        sample,
        names,
        codes,
        exams,
    )
}

#[allow(clippy::too_many_arguments)]
#[uniffi::export]
pub fn study_chat_turn(
    text: String,
    previous: String,
    prior_query: String,
    courses: Vec<String>,
    pending: String,
    focus: String,
    sample: bool,
    names: Vec<String>,
    codes: std::collections::HashMap<String, String>,
    exams: std::collections::HashMap<String, String>,
) -> ChatPlan {
    let mut catalog = intelligence::chat::Catalog::default();
    for name in names {
        catalog.add(&name, "");
    }
    for (name, code) in codes {
        catalog.add(&name, &code);
    }
    if !sample {
        crate::ui::extend_chat_catalog(&mut catalog);
    }
    for (slot, name) in exams {
        catalog.add_exam(&slot, &name);
    }
    let mut plan = intelligence::chat::plan_turn(
        &text,
        &previous,
        &prior_query,
        &courses,
        &pending,
        &focus,
        sample,
        &catalog,
    );
    let course_names = catalog.course_names(&mut plan, &text);
    let exam_keys = catalog.exam_keys(&mut plan, &text);
    ChatPlan {
        course_names,
        exam_keys,
        ..plan.into()
    }
}

#[uniffi::export]
pub fn review_chat_answer(
    kind: String,
    facts: Vec<StudyFact>,
    hits: Vec<u32>,
    ready: bool,
    now: String,
) -> Option<String> {
    let now = local_clock(&now).unwrap_or_else(|| chrono::Local::now().naive_local());
    let indices = hits.into_iter().map(|n| n as usize).collect::<Vec<_>>();
    intelligence::chat::review_answer(&kind, &study_rows(facts), &indices, ready, now)
}

#[uniffi::export]
pub fn chat_evidence(
    kind: String,
    available_kinds: Vec<String>,
    rows: Vec<StudyFact>,
) -> Option<String> {
    intelligence::chat::evidence_note(
        &kind,
        available_kinds
            .iter()
            .any(|s| intelligence::chat::relevant(&kind, s)),
        &study_rows(rows),
    )
}

#[test]
fn chat_uses_local_code_without_sending_the_course_as_a_search_term() {
    set_edge_ai_enabled(true);
    let name = "Kỹ thuật đo lường".to_string();
    let result = study_chat(
        "Hôm nay học EE300 ở đâu?".into(),
        String::new(),
        vec![],
        String::new(),
        String::new(),
        true,
        vec![name.clone()],
        [(name.clone(), "EE300".to_string())].into(),
        Default::default(),
    );
    assert_eq!(result.kind, "lessons");
    assert_eq!(result.course, name);
    assert!(!result.query.contains("EE300"));
    assert!(chat_evidence("lessons".into(), vec!["open".into()], vec![]).is_some());
}

#[test]
fn chat_returns_only_matching_exam_slots() {
    let name = "Sinh học phân tử";
    let slot = "2627-1-BIO10001-false";
    let result = study_chat(
        "ngày thi sinh học phân tử".into(),
        String::new(),
        vec![],
        String::new(),
        String::new(),
        true,
        vec![],
        [(name.into(), "BIO10001".into())].into(),
        [
            (slot.into(), "Sinh học phân tử - CNTN2024".into()),
            ("BIO10002".into(), "Sinh học phân tử - CLC".into()),
        ]
        .into(),
    );
    assert_eq!(result.kind, "exams");
    assert_eq!(result.exam_keys, [slot]);
}

#[test]
fn chat_exposes_course_aliases_for_android_filters() {
    let p = study_chat(
        "Mai học EE300 ở đâu?".into(),
        String::new(),
        vec![],
        String::new(),
        String::new(),
        true,
        vec![
            "Kỹ thuật đo lường - 24TN".into(),
            "Kỹ thuật đo lường 2".into(),
        ],
        [("Kỹ thuật đo lường".into(), "EE300".into())].into(),
        Default::default(),
    );
    assert_eq!(p.course_code, "EE300");
    assert_eq!(
        p.course_names,
        ["Kỹ thuật đo lường", "Kỹ thuật đo lường - 24TN"]
    );
}

#[test]
fn chat_api_accepts_legacy_dates_and_checks_local_deadline_minute() {
    let row = || StudyFact {
        kind: "open".into(),
        text: "Lab".into(),
        date: "2026-12-21".into(),
        time: "12:00".into(),
    };
    assert_eq!(
        ask_lumus(
            "Còn bài nào chưa nộp?".into(),
            "2026-12-21".into(),
            vec![row()]
        ),
        vec![0]
    );
    assert!(ask_lumus("Bài quá hạn".into(), "2026-12-21T12:00".into(), vec![row()]).is_empty());
    assert_eq!(
        ask_lumus("Bài quá hạn".into(), "2026-12-21T12:01".into(), vec![row()]),
        vec![0]
    );
    let range = chat_lesson_window("Hôm qua học gì?".into(), "2026-12-21".into()).unwrap();
    assert_eq!((range.from, range.days), ("2026-12-20".to_owned(), 1));
}

// Only the first row is needed for a single-result reply. Conflict checks
// run before calling this, using the full matched set.
#[uniffi::export]
pub fn grounded_reply(
    kind: String,
    query: String,
    count: u32,
    first: StudyFact,
    now: String,
) -> Option<String> {
    let now = local_clock(&now)?;
    if intelligence::chat::ambiguous(&query, count as usize) {
        return None;
    }
    let f = Fact {
        kind: first.kind,
        text: first.text,
        date: first.date,
        time: first.time,
    };
    intelligence::dialogue::specific_reply(&kind, &query, count as usize, &f, now)
        .map(|note| intelligence::chat::source_note(&query, &kind, count as usize, note))
}
#[uniffi::export]
pub fn chat_source_label(kind: String) -> String {
    intelligence::dialogue::source_label(&kind).into()
}
#[uniffi::export]
pub fn chat_freshness(kind: String, age_minutes: i64) -> Option<String> {
    intelligence::dialogue::freshness(&kind, Some(age_minutes)).map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn colloquial_query_keeps_source_indices_and_dates() {
        let q = "Mai có phải vác xác lên trường không?";
        let today = "2026-12-21";
        let facts = || {
            [
                ("Toán", "2026-12-23", "13:00"),
                ("Cơ sở dữ liệu E207", "2026-12-22", "13:00"),
                ("Toán", "2026-12-22", "08:00"),
            ]
            .into_iter()
            .map(|(text, date, time)| StudyFact {
                kind: "lesson".into(),
                text: text.into(),
                date: date.into(),
                time: time.into(),
            })
            .collect()
        };
        assert_eq!(query_kind(q.into()), "lessons");
        assert_eq!(ask_lumus(q.into(), today.into(), facts()), vec![2, 1]);
        assert!(ask_lumus("Mai ngày 25/12/2026 học gì?".into(), today.into(), facts()).is_empty());
        assert!(ask_lumus(q.into(), today.into(), vec![]).is_empty());
    }

    #[test]
    fn nearest_follow_up_uses_local_time_and_keeps_ties() {
        let rows = || {
            ["14:00", "17:00", "12:00", "14:00"]
                .map(|time| StudyFact {
                    kind: "open".into(),
                    text: "Bài tập".into(),
                    date: "2026-12-21".into(),
                    time: time.into(),
                })
                .into_iter()
                .collect()
        };
        assert_eq!(
            ask_follow_up(
                "Cái nào gần nhất?".into(),
                "2026-12-21T13:30".into(),
                rows()
            ),
            vec![0, 3]
        );
        assert!(ask_follow_up("Cái nào gần nhất?".into(), "invalid".into(), rows()).is_empty());
    }

    #[test]
    fn unknown_reference_is_not_today() {
        assert!(
            analyze_text("Mai học bù".into(), String::new())
                .iter()
                .all(|r| r.date.is_empty())
        );
        assert!(ask_lumus("mai thi gì".into(), "invalid".into(), vec![]).is_empty());
    }
}
