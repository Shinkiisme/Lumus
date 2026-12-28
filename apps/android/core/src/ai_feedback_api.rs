// The shared list of reasons about what Lumus worked out by itself, for the Android screens.
use crate::ai_feedback::{Place, Report, text};

#[derive(Clone, Copy, uniffi::Enum)]
pub enum AiPlace {
    Chat,
    Deadline,
    Group,
    Schedule,
    Scan,
    Submission,
    Missed,
}
impl From<AiPlace> for Place {
    fn from(place: AiPlace) -> Self {
        match place {
            AiPlace::Chat => Self::Chat,
            AiPlace::Deadline => Self::Deadline,
            AiPlace::Group => Self::Group,
            AiPlace::Schedule => Self::Schedule,
            AiPlace::Scan => Self::Scan,
            AiPlace::Submission => Self::Submission,
            AiPlace::Missed => Self::Missed,
        }
    }
}
#[derive(uniffi::Record)]
pub struct AiReason {
    pub code: String,
    pub label: String,
}
#[uniffi::export]
pub fn ai_question(place: AiPlace) -> String {
    Place::from(place).question().into()
}
#[uniffi::export]
pub fn ai_reasons(place: AiPlace) -> Vec<AiReason> {
    Place::from(place)
        .reasons()
        .iter()
        .map(|r| AiReason {
            code: r.code.into(),
            label: r.label.into(),
        })
        .collect()
}
/// The text to send, which the screen shows before Gửi. `content` only when the student ticked it.
#[uniffi::export]
pub fn ai_report(
    place: AiPlace,
    reason: String,
    how: String,
    public_link: String,
    note: String,
    content: String,
) -> Option<String> {
    let report = Report {
        how: &how,
        public_link: &public_link,
        note: &note,
        content: &content,
    };
    text(place.into(), &reason, &report)
}
