// Development only. `LUMUS_SHOTS=<dir> cargo run --bin lumus -- --preview` walks the screens of the
// README, writes each as a PPM file into <dir> and exits.
use super::*;
use std::path::PathBuf;

pub(super) struct Run {
    dir: PathBuf,
    scene: usize,
    ready: bool,
    pending: bool,
    settled: bool,
    // Ticks to wait first, while the script resizes the window.
    warmup: u8,
}

const SCENES: [&str; 26] = [
    "today",
    "today-dark",
    "home-dark",
    "exams",
    "news",
    "planner-month",
    "subjects",
    "subject",
    "chat",
    "settings",
    "settings-dark",
    "mcp",
    "home",
    "detail",
    "inbox",
    "welcome",
    "faculty",
    "guide",
    "guide-article",
    "guide-article-dark",
    "guide-keys",
    "notifications",
    "submit-compose",
    "submit-review",
    "planner",
    "done",
];

impl Run {
    pub(super) fn from_env(preview: bool) -> Option<Self> {
        let dir = std::env::var_os("LUMUS_SHOTS")?;
        preview.then(|| Self {
            dir: dir.into(),
            scene: 0,
            ready: false,
            pending: false,
            settled: false,
            warmup: 5,
        })
    }
}

impl App {
    // Every tick either builds the next screen or photographs the one on show.
    pub(super) fn shot(&mut self, taken: Option<window::Screenshot>) -> Task<Msg> {
        let Some(run) = self.shots.as_mut() else {
            return Task::none();
        };
        if run.scene == SCENES.len() || (run.pending && taken.is_none()) {
            return Task::none();
        }
        if run.warmup > 0 {
            run.warmup -= 1;
            return Task::none();
        }
        if let Some(shot) = taken {
            let name = SCENES[run.scene];
            let mut ppm =
                format!("P6\n{} {}\n255\n", shot.size.width, shot.size.height).into_bytes();
            ppm.extend(
                shot.rgba
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .flat_map(|p| [p[0], p[1], p[2]]),
            );
            let _ = fs::create_dir_all(&run.dir);
            let _ = fs::write(run.dir.join(format!("{name}.ppm")), ppm);
            run.scene += 1;
            run.ready = false;
            run.settled = false;
            run.pending = false;
            if run.scene == SCENES.len() {
                return quit();
            }
            return Task::none();
        }
        if run.ready {
            if self.enter.is_animating(self.frame)
                || self.arriving.is_animating(self.frame)
                || self.popup.is_animating(self.frame)
                || self.hidden_exams.is_animating(self.frame)
                || self.splash.is_some()
                || self.guide.logo_animating(self.frame)
                || self.switches.iter().any(|s| s.is_animating(self.frame))
            {
                let _ = self.update(Msg::Frame(Instant::now()));
                return Task::none();
            }
            // The compositor can still be showing the previous frame when the animation ends.
            if !run.settled {
                run.settled = true;
                let _ = self.update(Msg::Frame(Instant::now()));
                return Task::none();
            }
            run.pending = true;
            return window::latest()
                .and_then(window::screenshot)
                .map(|shot| Msg::Shot(Some(shot)));
        }
        run.ready = true;
        let name = SCENES[run.scene];
        self.dark = name.ends_with("-dark");
        // Today shows the timetable by the hour; the planner opens on the week with an exam.
        self.calendar_week = matches!(name, "today" | "today-dark" | "done" | "planner");
        self.calendar_date =
            self.now.date() + chrono::Days::new(if name == "planner" { 1 } else { 0 });
        // Leave whatever the last screen opened.
        self.studies.faculty = Some(FACULTIES[0]);
        self.studies.major = FACULTIES[0].majors.first().copied();
        self.studies.program = Some(crate::STANDARD);
        self.splash = None;
        self.clear_popup();
        self.submission = None;
        self.picked = None;
        self.today_day = None;
        self.ai.open = false;
        self.feedback.open = false;
        let mut tasks = vec![
            self.update(Msg::Guide(guide::Action::Close)),
            self.update(Msg::Escape),
            self.update(Msg::Escape),
        ];
        let key = self.items[0].key();
        let mut send = |app: &mut App, msg: Msg| tasks.push(app.update(msg));
        match name {
            "today" | "today-dark" => send(self, Msg::Section(TODAY)),
            "done" => {
                send(self, Msg::Section(TODAY));
                let task = self.items[0].completion_key();
                send(self, Msg::Complete(task, true));
                send(self, Msg::ShowDone);
            }
            "planner" | "planner-month" => {
                send(self, Msg::Section(TODAY));
                send(self, Msg::Planner);
            }
            "home" | "home-dark" => send(self, Msg::Section(ASSIGNMENTS)),
            "exams" => send(self, Msg::Section(EXAMS)),
            "news" => send(self, Msg::Section(NEWS)),
            "detail" => send(self, Msg::Detail(key)),
            "inbox" => send(self, Msg::Inbox),
            "faculty" => {
                send(self, Msg::Settings);
                send(self, Msg::Pick(Picker::Faculty));
            }
            "subjects" => send(self, Msg::Section(SUBJECTS)),
            "subject" => {
                if let Some(id) = self.first_subject_id() {
                    send(self, Msg::Subjects(subjects::Action::Select(id)));
                }
            }
            "chat" => {
                use intelligence_ui::{Action, Mode};
                send(self, Msg::Section(TODAY));
                send(self, Msg::Insight(Action::Mode(Mode::Ask)));
                send(self, Msg::Insight(Action::Prompt("Mai học gì?")));
            }
            "settings" | "settings-dark" => {
                self.google_kinds.lessons = true;
                self.google_kinds.exams = true;
                send(self, Msg::Settings);
            }
            "mcp" => {
                send(self, Msg::Settings);
                send(self, Msg::AiSettings(mcp_settings::Action::Open));
                send(self, Msg::AiSettings(mcp_settings::Action::Enable));
                send(self, Msg::AiSettings(mcp_settings::Action::List));
                send(self, Msg::AiSettings(mcp_settings::Action::Details));
            }
            "welcome" => {
                send(self, Msg::Guide(guide::Action::Replay));
                send(self, Msg::Guide(guide::Action::Next));
            }
            "guide" | "guide-article" | "guide-article-dark" | "guide-keys" => {
                send(self, Msg::Guide(guide::Action::Help));
                if name != "guide" {
                    send(
                        self,
                        Msg::Guide(guide::Action::Topic(if name == "guide-keys" {
                            10
                        } else {
                            1
                        })),
                    );
                }
            }
            "notifications" => {
                send(self, Msg::Settings);
                send(self, Msg::Alerts(notification_settings::Action::Tab(true)));
            }
            "submit-compose" | "submit-review" => {
                send(self, Msg::Detail(key));
                send(self, Msg::Submit(submission_ui::Action::Start(key)));
            }
            _ => {}
        }
        if name == "submit-review"
            && let Some(flow) = self.submission.as_mut()
        {
            flow.sample_text("Em gửi bài làm của nhóm em. Cảm ơn thầy cô.");
            tasks.push(self.update(Msg::Submit(submission_ui::Action::Review(false))));
        }
        // The Escapes above cleared the selection the Deadline page opens with.
        self.picked = None;
        Task::batch(tasks)
    }
}
