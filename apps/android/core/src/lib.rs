// The Lumus core for Android: the desktop's Moodle, deadline and reminder code, behind UniFFI.
uniffi::setup_scaffolding!();

// Desktop code Android does not call yet stays compiled, so allow it to sit unused.
#[allow(dead_code, unused_imports)]
#[path = "../../../desktop/src/agenda.rs"]
mod agenda;
mod ai_feedback_api;
#[allow(dead_code, unused_imports)]
#[path = "../../../desktop/src/alerts.rs"]
mod alerts;
#[path = "../../../desktop/src/classroom.rs"]
mod classroom;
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

use lumus_shared::{ai_feedback, command, decisions, dom, intelligence, voice};
use shared::*;

mod account;
mod classroom_api;
pub use classroom_api::*;
mod intelligence_api;
pub use intelligence_api::*;
mod api;
mod sample;
mod settings;
mod ui;
mod voice_api;
pub use account::*;
pub use api::*;
pub use platform::Host;
pub use sample::*;
pub use voice_api::*;
