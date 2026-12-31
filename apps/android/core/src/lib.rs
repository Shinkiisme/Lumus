// The Lumus core for Android: the desktop's Moodle, deadline and reminder code, behind UniFFI.
uniffi::setup_scaffolding!();

// Desktop code Android does not call yet stays compiled, so allow it to sit unused.
#[allow(dead_code, unused_imports)]
#[path = "../../../desktop/src/agenda.rs"]
mod agenda;
#[allow(dead_code)]
#[path = "../../../desktop/src/ai_feedback.rs"]
mod ai_feedback;
mod ai_feedback_api;
#[allow(dead_code, unused_imports)]
#[path = "../../../desktop/src/alerts.rs"]
mod alerts;
#[path = "../../../desktop/src/classroom.rs"]
mod classroom;
#[allow(dead_code)]
#[path = "../../../desktop/src/dom.rs"]
mod dom;
mod dom_api;
pub use ai_feedback_api::*;
pub use dom_api::*;
#[allow(dead_code, unused_imports)]
#[path = "../../../desktop/src/login.rs"]
mod login;
mod platform;
#[allow(dead_code, unused_imports)]
#[path = "../../../desktop/src/preview.rs"]
mod preview;
#[allow(dead_code, unused_imports)]
#[path = "../../../desktop/src/reminders.rs"]
mod reminders;
#[allow(dead_code, unused_imports)]
#[path = "../../../desktop/src/shared.rs"]
mod shared;

#[allow(dead_code, unused_imports)]
#[path = "../../../desktop/src/submission.rs"]
mod submission;

use shared::*;

mod account;
mod classroom_api;
pub use classroom_api::*;
#[allow(dead_code)]
#[path = "../../../desktop/src/command.rs"]
mod command;
#[path = "../../../desktop/src/decisions.rs"]
mod decisions;
#[path = "../../../desktop/src/intelligence.rs"]
mod intelligence;
mod intelligence_api;
pub use intelligence_api::*;
mod api;
mod sample;
mod settings;
mod ui;
#[path = "../../../desktop/src/voice.rs"]
mod voice;
mod voice_api;
pub use account::*;
pub use api::*;
pub use platform::Host;
pub use sample::*;
pub use voice_api::*;
