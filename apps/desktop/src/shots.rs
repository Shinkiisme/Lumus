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

const SCENES: [&str; 44] = [
    "today",
    "today-dark",
    "today-noon",
    "today-noon-dark",
    "today-crowded",
    "today-empty",
    "today-nodata",
    "today-day",
    "home",
    "home-dark",
    "home-filter",
    "home-long",
    "home-empty",
    "home-nodata",
    "news",
    "news-dark",
    "subjects",
    "subjects-dark",
    "subject",
    "inbox",
    "inbox-dark",
    "inbox-undo",
    "done",
    "detail",
    "chat",
    "settings",
    "settings-dark",
    "mcp",
    "welcome",
    "faculty",
    "guide",
    "guide-article",
    "guide-article-dark",
    "guide-keys",
    "tour",
    "notifications",
    "submit-compose",
    "submit-review",
    "calendar",
    "calendar-dark",
    "calendar-month",
    "calendar-open",
    "calendar-clash",
    "exams-all",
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
        self.scene(name)
    }

    // Every screen starts from the same fresh sample app, so none sees what another left.
    fn scene(&mut self, name: &str) -> Task<Msg> {
        let mut fresh = App::new(true).0;
        fresh.shots = self.shots.take();
        fresh.width = self.width;
        fresh.height = self.height;
        fresh.display_scale = self.display_scale;
        fresh.text_scale = self.text_scale;
        *self = fresh;
        self.splash = None;
        self.dark = name.ends_with("-dark");
        let name = name.trim_end_matches("-dark");
        self.studies.faculty = Some(FACULTIES[0]);
        self.studies.major = FACULTIES[0].majors.first().copied();
        self.studies.program = Some(crate::STANDARD);
        // Today shows the timetable by the hour; the planner opens on the week with an exam.
        self.calendar_week = !matches!(name, "calendar-month");
        self.calendar_date =
            self.now.date() + chrono::Days::new(if name.starts_with("calendar") { 1 } else { 0 });
        let day = self.now.date();
        let at = |h, m| day.and_hms_opt(h, m, 0).unwrap();
        let long = "Đồ án cuối kỳ: phân tích, thiết kế và cài đặt hệ thống quản lý thư viện trực tuyến nhiều chi nhánh";
        match name {
            "today-noon" => self.now = at(10, 40),
            "today-crowded" => {
                self.now = at(10, 40);
                let base = self.items[0].clone();
                for n in 0..6u64 {
                    let mut i = base.clone();
                    i.id = 9000 + n;
                    i.title = format!("Bài tập lớn số {}: {long}", n + 1);
                    i.course = "Nhập môn công nghệ phần mềm và quản lý dự án".into();
                    i.due = at(16 + n as u32, 0);
                    self.items.push(i);
                }
            }
            // Three lessons at once and one long name, on the same morning.
            "calendar-clash" => {
                let base = self.portal.classes[0].clone();
                for (n, name) in ["Nhập môn công nghệ phần mềm", long, "Xác suất thống kê"]
                    .iter()
                    .enumerate()
                {
                    let mut class = base.clone();
                    class.code = format!("CLASH{n}");
                    class.name = (*name).into();
                    self.portal.classes.push(class);
                }
            }
            "home-long" => {
                self.items[0].title = long.into();
                self.items[0].description = "Cài đặt các thao tác thêm, xoá, tìm kiếm trên cây nhị phân. Nộp một tệp nén gồm mã nguồn và báo cáo.".into();
                self.items[0].links = vec![(
                    "Lab05-de-bai.pdf".into(),
                    "https://courses.fit.hcmus.edu.vn/a.pdf".into(),
                )];
            }
            "today-empty" | "home-empty" => self.clear_sample(),
            "today-nodata" | "home-nodata" => {
                self.clear_sample();
                self.preview = false;
                self.synced = None;
                self.disconnected = SITES.to_vec();
            }
            _ => {}
        }
        let key = self.items.first().map_or((SITES[0], 0), |i| i.key());
        let mut tasks = vec![self.update(Msg::Guide(guide::Action::Close))];
        let mut send = |app: &mut App, msg: Msg| tasks.push(app.update(msg));
        match name {
            "today-day" => send(self, Msg::TodayDay(Some(day + chrono::Days::new(1)))),
            "done" => {
                let task = self.items[0].completion_key();
                send(self, Msg::Complete(task, true));
                send(self, Msg::ShowDone);
            }
            "calendar" | "calendar-month" | "calendar-clash" => send(self, Msg::Section(EXAMS)),
            "calendar-open" => {
                send(self, Msg::Section(EXAMS));
                let day = self.now.date() + chrono::Days::new(1);
                let lesson = self
                    .lessons_on(day)
                    .first()
                    .map(|l| today::lesson_key(day, l));
                send(
                    self,
                    Msg::CalOpen(lesson.map(|key| planner::CalPick::Lesson(day, key))),
                );
            }
            "exams-all" => send(self, Msg::ExamList(true)),
            "home" | "home-long" | "home-empty" | "home-nodata" => {
                send(self, Msg::Section(ASSIGNMENTS))
            }
            "home-filter" => {
                send(self, Msg::Section(ASSIGNMENTS));
                send(self, Msg::FilterMenu);
            }
            "news" => send(self, Msg::Section(NEWS)),
            "detail" => send(self, Msg::Detail(key)),
            "inbox-undo" => {
                send(self, Msg::Inbox);
                send(self, Msg::Forget(0));
            }
            "inbox" => send(self, Msg::Inbox),
            "faculty" => {
                send(self, Msg::Settings);
                send(self, Msg::Pick(Picker::Faculty));
            }
            "subjects" => send(self, Msg::Section(SUBJECTS)),
            "subject" => {
                send(self, Msg::Section(SUBJECTS));
                if let Some(id) = self.first_subject_id() {
                    send(self, Msg::Subjects(subjects::Action::Select(id)));
                }
            }
            "chat" => {
                use intelligence_ui::{Action, Mode};
                send(self, Msg::Insight(Action::Mode(Mode::Ask)));
                send(self, Msg::Insight(Action::Prompt("Mai học gì?")));
            }
            "settings" => {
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
            "guide" | "guide-article" | "guide-keys" => {
                send(self, Msg::Guide(guide::Action::Help));
                if name != "guide" {
                    let topic = if name == "guide-keys" { 10 } else { 1 };
                    send(self, Msg::Guide(guide::Action::Topic(topic)));
                }
            }
            "tour" => self.guide.step = 5,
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
        Task::batch(tasks)
    }

    fn clear_sample(&mut self) {
        self.items.clear();
        self.portal = Default::default();
        self.exams = Default::default();
        self.changes.clear();
        self.news = Default::default();
        self.subjects = Default::default();
        self.notices.clear();
        self.notice_cards.clear();
        self.raw_notices.clear();
    }
}
