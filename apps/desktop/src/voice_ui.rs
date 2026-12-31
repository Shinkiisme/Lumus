// The microphone button in the search field and in the chat, and what it needs on first use.
use super::*;
use iced::widget::{column, row};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering::Relaxed},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Field {
    #[default]
    Search,
    Ask,
}

#[derive(Clone, Debug)]
pub(super) enum Action {
    Press(Field),
    Fetch,
    Cancel,
    // From the thread of the given run; one that was cancelled is no longer listened to.
    From(u32, Event),
}

#[derive(Clone, Debug)]
pub(super) enum Event {
    Loaded(f32),
    Fetched(std::result::Result<(), String>),
    Level(f32),
    Heard(String),
    Done(std::result::Result<String, String>),
}

#[derive(Default, PartialEq)]
enum Phase {
    #[default]
    Off,
    Offer,
    Loading(f32),
    Listening,
    Failed(String),
}

#[derive(Default)]
pub(super) struct State {
    run: u32,
    field: Field,
    phase: Phase,
    // How loud it is, 0 to 1.
    level: f32,
    // What the chat field held before; speech goes after it.
    draft: String,
    stop: Arc<AtomicBool>,
    // The student stopped the recording in Hỏi Lumus, so what was said is sent.
    send: bool,
}

impl State {
    fn cancel(&mut self) {
        self.stop.store(true, Relaxed);
        self.run += 1;
        self.phase = Phase::Off;
    }
    pub(super) fn listening(&self, field: Field) -> bool {
        self.phase == Phase::Listening && self.field == field
    }
    // A thread's way back to the window, for the run that starts now.
    fn begin(&mut self, phase: Phase) -> (Task<Msg>, impl Fn(Event) + Clone + use<>) {
        self.cancel();
        self.phase = phase;
        self.level = 0.;
        self.stop = Default::default();
        let run = self.run;
        let (send, recv) = iced::futures::channel::mpsc::unbounded();
        let tell = move |event| {
            let _ = send.unbounded_send(Msg::Voice(Action::From(run, event)));
        };
        (Task::stream(recv), tell)
    }
}

impl App {
    fn voice_visible(&self) -> bool {
        match self.voice.field {
            Field::Search => self.search_open || self.suggestion.is_some(),
            Field::Ask => self.insight.asking() && self.chat_available(),
        }
    }

    // The microphone closes as soon as its field is gone or someone types instead. A download goes
    // on in the background. True when the message did its work here: Escape first stops the listening.
    pub(super) fn guard_voice(&mut self, msg: &Msg) -> bool {
        if matches!(self.voice.phase, Phase::Off | Phase::Loading(_))
            || matches!(msg, Msg::Frame(_))
        {
            return false;
        }
        let typed = matches!(
            msg,
            Msg::Search(_) | Msg::SearchSubmit | Msg::ChooseSuggestion
        ) || matches!(msg, Msg::Insight(a) if a.edits());
        let escape = matches!(msg, Msg::Escape | Msg::Unfocus);
        let stopped = escape && self.voice.phase == Phase::Listening;
        if typed || escape || !self.voice_visible() {
            self.voice.cancel();
        }
        stopped
    }

    pub(super) fn voice_action(&mut self, action: Action) -> Task<Msg> {
        match action {
            Action::Press(field) if self.voice.listening(field) => {
                // The words heard so far come back as the result.
                self.voice.send = field == Field::Ask;
                self.voice.stop.store(true, Relaxed);
            }
            Action::Press(field) => {
                let loading = matches!(self.voice.phase, Phase::Loading(_));
                if !loading {
                    self.voice.cancel();
                }
                self.voice.field = field;
                if loading {
                    return Task::none();
                }
                if !crate::voice::ready() {
                    self.voice.phase = Phase::Offer;
                    return Task::none();
                }
                return self.start_listening();
            }
            Action::Fetch => {
                let (task, tell) = self.voice.begin(Phase::Loading(0.));
                let stop = self.voice.stop.clone();
                std::thread::spawn(move || {
                    let shown = std::cell::Cell::new(0.);
                    let result = crate::voice::download(|share| {
                        if share - shown.get() >= 0.01 {
                            shown.set(share);
                            tell(Event::Loaded(share));
                        }
                        !stop.load(Relaxed)
                    });
                    tell(Event::Fetched(result));
                });
                return task;
            }
            Action::Cancel => self.voice.cancel(),
            Action::From(run, _) if run != self.voice.run => {}
            Action::From(_, event) => match event {
                Event::Loaded(share) => self.voice.phase = Phase::Loading(share),
                Event::Fetched(Ok(())) => {
                    self.voice.phase = Phase::Off;
                    if self.voice_visible() {
                        return self.start_listening();
                    }
                }
                Event::Level(level) => self.voice.level = level,
                Event::Heard(text) => return self.voice_text(text),
                Event::Done(Ok(text)) => {
                    let send = std::mem::take(&mut self.voice.send) && !text.trim().is_empty();
                    let task = self.voice_text(text);
                    self.voice.cancel();
                    if send {
                        return task.chain(self.insight(intelligence_ui::Action::Ask));
                    }
                    // Ready for Enter, or for a correction.
                    let field = match self.voice.field {
                        Field::Search => "search",
                        Field::Ask => "ask-lumus",
                    };
                    return task
                        .chain(widget::operation::focus(field))
                        .chain(widget::operation::move_cursor_to_end(field));
                }
                Event::Fetched(Err(e)) | Event::Done(Err(e)) => self.voice.phase = Phase::Failed(e),
            },
        }
        Task::none()
    }

    fn start_listening(&mut self) -> Task<Msg> {
        self.voice.draft = match self.voice.field {
            Field::Search => String::new(),
            Field::Ask => self.insight.typed().trim().to_owned(),
        };
        let mut names: Vec<String> = self.items.iter().map(|i| i.course.clone()).collect();
        names.sort();
        names.dedup();
        names.truncate(40);
        self.voice.send = false;
        let (task, tell) = self.voice.begin(Phase::Listening);
        let stop = self.voice.stop.clone();
        std::thread::spawn(move || {
            let (send, sound) = std::sync::mpsc::channel();
            let told = tell.clone();
            let mic = std::thread::spawn(move || {
                crate::mic::record(|piece| {
                    let power: f32 = piece.iter().map(|s| s * s).sum();
                    let loud = (power / piece.len().max(1) as f32).sqrt();
                    told(Event::Level((loud * 8.).min(1.)));
                    !stop.load(Relaxed) && send.send(piece).is_ok()
                })
            });
            let heard = tell.clone();
            let text = crate::voice::listen(&names, sound, move |t| heard(Event::Heard(t.into())));
            // The listener is gone, so the microphone closes too; its own error explains a silence.
            let mic = mic.join().unwrap_or(Ok(()));
            tell(Event::Done(match (text, mic) {
                (Err(_), Err(e)) => Err(e),
                (text, _) => text,
            }));
        });
        task
    }

    fn voice_text(&mut self, text: String) -> Task<Msg> {
        // Not typing, so it must not end the listening.
        let voice = std::mem::take(&mut self.voice);
        let task = match voice.field {
            Field::Search => {
                let text = text.trim_end_matches(['.', '?', '!', ',']);
                self.update(Msg::Search(text.into()))
            }
            Field::Ask => {
                let text = format!("{} {text}", voice.draft);
                self.insight(intelligence_ui::Action::Question(text.trim().into()))
            }
        };
        self.voice = voice;
        task
    }

    pub(super) fn mic_button(&self, p: Colors, field: Field, size: f32) -> El<'static> {
        let on = self.voice.listening(field);
        let level = if on { self.voice.level } else { 0. };
        // While it listens, a ring around the button deepens with the voice.
        let inner = if on { size - 6. } else { size };
        let sign: El<'static> = if on {
            let square = container(space())
                .center(10)
                .style(move |_| panel(p.on_blue, 3));
            container(square).center(inner).into()
        } else {
            centered_icon("mic", (size * 0.55) as u32, p.muted, inner).into()
        };
        let face = p
            .rounded_btn(
                sign,
                Msg::Voice(Action::Press(field)),
                if on { p.blue } else { CLEAR },
                (inner / 2.) as u32,
            )
            .padding(0);
        let halo = p
            .blue
            .scale_alpha(if on { 0.12 + 0.35 * level } else { 0. });
        let ring = container(face)
            .center(size)
            .style(move |_| panel(halo, (size / 2.) as u32));
        p.tip(
            ring,
            if on {
                "Dừng nghe"
            } else {
                "Nói thay vì gõ"
            },
        )
    }

    pub(super) fn voice_note(&self, p: Colors, field: Field) -> Option<El<'_>> {
        if self.voice.field != field {
            return None;
        }
        let act = |a| Msg::Voice(a);
        let quiet = |text| p.text_action(label(text, 14, p.muted), act(Action::Cancel));
        let line = |s: &str| label(s.to_owned(), 14, p.muted).width(Fill);
        let content: El<'_> = match &self.voice.phase {
            Phase::Off | Phase::Listening => return None,
            Phase::Offer => column![
                label("Tải bộ nghe tiếng Việt", 15, p.ink).font(BOLD),
                line(
                    "Nặng 37 MB, chỉ tải một lần. Lumus nghe và chép chữ ngay trên máy, không gửi giọng nói đi đâu."
                ),
                row![submission_ui::primary(p, "Tải", act(Action::Fetch)), quiet("Để sau")].spacing(6),
            ]
            .spacing(8)
            .into(),
            Phase::Loading(share) => row![
                line(&format!("Đang tải bộ nghe, {:.0}%", share * 100.)),
                quiet("Huỷ")
            ]
            .align_y(Center)
            .into(),
            Phase::Failed(e) => {
                let again = if crate::voice::ready() {
                    Action::Press(field)
                } else {
                    Action::Fetch
                };
                let again = p.text_action(label("Thử lại", 14, p.blue), act(again));
                row![line(e), again].spacing(8).align_y(Center).into()
            }
        };
        let tint = p.soft;
        Some(
            container(content)
                .padding(12)
                .width(Fill)
                .style(move |_| panel(tint, 12))
                .into(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hears(app: &mut App, field: Field) -> impl Fn(Event) -> Msg + use<> {
        app.voice.field = field;
        app.voice.draft = app.insight.typed().into();
        let _ = app.voice.begin(Phase::Listening);
        let run = app.voice.run;
        move |e| Msg::Voice(Action::From(run, e))
    }

    #[test]
    fn speech_fills_the_search_without_ending_itself() {
        let (mut app, _) = App::new(true);
        let _ = app.update(Msg::Focus);
        let say = hears(&mut app, Field::Search);
        let _ = app.update(say(Event::Heard("Cơ sở".into())));
        assert!(app.query == "Cơ sở" && app.voice.listening(Field::Search));
        let _ = app.update(say(Event::Done(Ok("Cơ sở dữ liệu?".into()))));
        assert!(app.query == "Cơ sở dữ liệu" && app.voice.phase == Phase::Off);
    }

    #[test]
    fn speech_follows_the_draft_and_is_not_sent() {
        let (mut app, _) = App::new(true);
        let _ = app.insight(intelligence_ui::Action::Toggle);
        let _ = app.insight(intelligence_ui::Action::Question("Mai".into()));
        let say = hears(&mut app, Field::Ask);
        let _ = app.update(say(Event::Heard("học".into())));
        let _ = app.update(say(Event::Done(Ok("học phòng nào?".into()))));
        assert_eq!(app.insight.typed(), "Mai học phòng nào?");
    }

    #[test]
    fn stopping_the_recording_sends_the_sentence() {
        let (mut app, _) = App::new(true);
        let _ = app.insight(intelligence_ui::Action::Toggle);
        let say = hears(&mut app, Field::Ask);
        let _ = app.update(Msg::Voice(Action::Press(Field::Ask)));
        let _ = app.update(say(Event::Done(Ok("Mai học phòng nào?".into()))));
        assert_eq!(app.insight.typed(), "");
    }

    #[test]
    fn typing_or_leaving_closes_the_microphone() {
        let (mut app, _) = App::new(true);
        let _ = app.insight(intelligence_ui::Action::Toggle);
        for leave in [
            Msg::Insight(intelligence_ui::Action::Question("Gõ".into())),
            Msg::Unfocus,
            Msg::Insight(intelligence_ui::Action::Toggle),
        ] {
            let say = hears(&mut app, Field::Ask);
            let stop = app.voice.stop.clone();
            let _ = app.update(leave);
            // The microphone reports how loud it is ten times a second, so this comes at once.
            let _ = app.update(say(Event::Level(0.1)));
            assert!(stop.load(Relaxed) && app.voice.phase == Phase::Off);
            let _ = app.update(say(Event::Heard("muộn".into())));
            assert_eq!(app.insight.typed(), "Gõ");
        }
    }

    #[test]
    fn escape_stops_listening_before_it_closes_the_chat() {
        let (mut app, _) = App::new(true);
        let _ = app.insight(intelligence_ui::Action::Toggle);
        let _ = hears(&mut app, Field::Ask);
        let _ = app.update(Msg::Escape);
        assert!(app.voice.phase == Phase::Off && app.insight.asking());
        let _ = app.update(Msg::Escape);
        assert!(!app.insight.asking());
    }
}
