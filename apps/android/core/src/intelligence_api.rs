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

#[uniffi::export]
pub fn ask_lumus(text: String, today: String, facts: Vec<StudyFact>) -> Vec<u32> {
    let Ok(day) = today.parse::<NaiveDate>() else {
        return vec![];
    };
    let rows = study_rows(facts);
    intelligence::ask(&text, day, &rows)
        .into_iter()
        .filter_map(|i| u32::try_from(i).ok())
        .collect()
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
    fn unknown_reference_is_not_today() {
        assert!(
            analyze_text("Mai học bù".into(), String::new())
                .iter()
                .all(|r| r.date.is_empty())
        );
        assert!(ask_lumus("mai thi gì".into(), "invalid".into(), vec![]).is_empty());
    }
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
pub fn availability_summary(text: String, today: String, facts: Vec<StudyFact>) -> String {
    let Ok(day) = today.parse::<NaiveDate>() else {
        return String::new();
    };
    intelligence::availability(&text, day, &study_rows(facts))
}
