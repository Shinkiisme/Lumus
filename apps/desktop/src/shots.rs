// Development only. `LUMUS_SHOTS=<dir> cargo run --bin lumus -- --preview` walks the screens of the
// README, writes each as a PPM file into <dir> and exits.
use super::*;
use std::path::PathBuf;

pub(super) struct Run {
    dir: PathBuf,
    scenes: Vec<&'static str>,
    scene: usize,
    ready: bool,
    pending: bool,
    settled: bool,
    follow_up: bool,
    // Ticks to wait first, while the script resizes the window.
    warmup: u8,
}

const SCENES: &[&str] = &[
    "today",
    "today-dark",
    "today-running",
    "today-running-dark",
    "today-early",
    "today-early-dark",
    "today-five",
    "today-five-dark",
    "today-free",
    "today-free-dark",
    "today-exam",
    "today-done",
    "today-done-dark",
    "today-change",
    "today-change-dark",
    "today-notice",
    "today-notice-dark",
    "today-notice-open",
    "today-notice-done",
    "today-notice-look",
    "calendar-off",
    "calendar-off-shown",
    "today-nodata",
    "today-eating",
    "today-night-dark",
    "home",
    "home-dark",
    "home-more",
    "home-filter",
    "home-long",
    "home-empty",
    "home-nodata",
    "detail",
    "detail-dark",
    "search",
    "search-dark",
    "done",
    "news",
    "news-dark",
    "news-topic",
    "subjects",
    "subjects-dark",
    "subjects-exam",
    "subjects-loading",
    "subject",
    "subject-rest",
    "subjects-rest",
    "subject-classroom",
    "classroom-missing",
    "inbox",
    "inbox-dark",
    "materials",
    "suggestion",
    "inbox-undo",
    "chat",
    "chat-dark",
    "news-open",
    "news-table",
    "news-reminder",
    "chat-fees",
    "chat-follow",
    "chat-follow-dark",
    "scan-empty",
    "scan-result",
    "scan-result-dark",
    "submit-check",
    "submit-check-complete",
    "chat-report",
    "chat-report-dark",
    "deadline-report",
    "deadline-report-dark",
    "settings",
    "settings-dark",
    "mcp",
    "welcome",
    "welcome-dark",
    "signin",
    "signin-dark",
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
    "edit-lesson",
    "edit-lesson-dark",
    "edit-exam",
    "edit-exam-dark",
    "edit-deadline",
    "edit-deadline-dark",
    "command-card",
    "command-card-dark",
    "command-ways",
    "command-ways-dark",
    "command-ask",
    "command-ask-dark",
    "command-done",
    "command-end",
    "command-end-dark",
    "command-end-one",
    "command-end-done",
    "command-done-dark",
    "ask-empty",
    "ask-empty-dark",
    "edit-open",
    "edit-open-dark",
    "edit-detail",
    "edit-detail-dark",
    "edit-exams",
    "edit-toast",
    "edit-toast-dark",
];

// A request about the sample week that can be understood in several ways.
pub(super) const UNSURE: &str = "nghỉ buổi học thứ hai";

impl Run {
    pub(super) fn eating(&self) -> bool {
        self.scenes.get(self.scene) == Some(&"today-eating")
    }

    pub(super) fn from_env(preview: bool) -> Option<Self> {
        let dir = std::env::var_os("LUMUS_SHOTS")?;
        let selected = std::env::var("LUMUS_SHOT_SCENES").unwrap_or_default();
        // Any scene can also be asked for in the dark, listed above or not.
        let scenes: Vec<&'static str> = if selected.is_empty() {
            SCENES.to_vec()
        } else {
            selected
                .split(',')
                .filter(|s| SCENES.contains(&s.trim_end_matches("-dark")))
                .map(|s| &*s.to_owned().leak())
                .collect()
        };
        (preview && !scenes.is_empty()).then(|| Self {
            scenes,
            dir: dir.into(),
            scene: 0,
            ready: false,
            pending: false,
            settled: false,
            follow_up: false,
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
        if run.scene == run.scenes.len() || (run.pending && taken.is_none()) {
            return Task::none();
        }
        // The website draws its own Đóm on top of these pictures.
        if std::env::var_os("LUMUS_SHOT_PLAIN").is_some() {
            self.dom = std::cell::RefCell::new(crate::dom::Dom::new(1, false));
        }
        if run.warmup > 0 {
            run.warmup -= 1;
            return Task::none();
        }
        if let Some(shot) = taken {
            // A busy renderer can deliver multiple timer ticks before drawing the new
            // scene. Wait for a real composite before taking the picture we keep.
            if !run.settled {
                run.settled = true;
                run.pending = false;
                return Task::none();
            }
            let name = run.scenes[run.scene];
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
            if run.scene == run.scenes.len() {
                return quit();
            }
            return Task::none();
        }
        if run.ready {
            if self.reading_sample() {
                return Task::none();
            }
            let run = self.shots.as_mut().unwrap();
            // A reply may start another worker. Wait for it before following up.
            if std::mem::take(&mut run.follow_up) {
                use intelligence_ui::Action;
                let action = match run.scenes[run.scene].trim_end_matches("-dark") {
                    "command-done" | "command-end-done" => Action::Agree,
                    "chat-follow" => Action::Prompt("Còn tuần trước?"),
                    _ => unreachable!(),
                };
                return self.update(Msg::Insight(action));
            }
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
            run.pending = true;
            return window::latest()
                .and_then(window::screenshot)
                .map(|shot| Msg::Shot(Some(shot)));
        }
        run.ready = true;
        let name = run.scenes[run.scene];
        run.follow_up = matches!(
            name.trim_end_matches("-dark"),
            "command-done" | "command-end-done" | "chat-follow"
        );
        self.scene(name)
    }

    // Every screen starts from the same fresh sample app, so none sees what another left.
    pub(super) fn scene(&mut self, name: &str) -> Task<Msg> {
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
        self.calendar_week = name != "calendar-month";
        let (month, date, hour, minute) = match name {
            "today-running" => (12, 28, 13, 50),
            "today-early" => (12, 28, 7, 10),
            "today-five" => (12, 28, 11, 40),
            "today-free" | "today-exam" => (1, 1, 12, 20),
            "today-night" => (12, 28, 22, 30),
            "news" | "inbox" | "materials" | "deadline-report" => (12, 28, 12, 40),
            _ => (12, 28, 12, 20),
        };
        self.design_week(month, date, hour, minute);
        let day = self.now.date();
        let at = self
            .now
            .and_local_timezone(Local)
            .earliest()
            .unwrap()
            .timestamp();
        let long = "Đồ án cuối kỳ: phân tích, thiết kế và cài đặt hệ thống quản lý thư viện trực tuyến nhiều chi nhánh";
        match name {
            "today-five" | "today-early" => {
                let base = self.portal.classes[0].clone();
                let today = base.day;
                self.portal.classes.retain(|c| c.day != today);
                for (n, (name, room, from, to)) in [
                    ("Phương pháp nghiên cứu khoa học", "C41", (7, 30), (9, 10)),
                    ("Toán rời rạc", "B11", (9, 20), (11, 0)),
                    ("Cơ sở dữ liệu", "C23", (12, 40), (14, 20)),
                    ("Nhập môn công nghệ phần mềm", "E202", (14, 30), (16, 10)),
                    ("Kỹ năng mềm", "F204", (16, 20), (18, 0)),
                ]
                .into_iter()
                .enumerate()
                {
                    let time = |(h, m)| chrono::NaiveTime::from_hms_opt(h, m, 0).unwrap();
                    let mut class = base.clone();
                    class.code = format!("FIVE{n}");
                    class.name = name.into();
                    class.room = format!("cs2:{room}");
                    class.start = time(from);
                    class.end = time(to);
                    self.portal.classes.push(class);
                }
            }
            "today-exam" => {
                self.portal.classes.clear();
                let at = (day + chrono::Days::new(11)).and_hms_opt(9, 55, 0).unwrap();
                self.exams = exams::State::sample("Cơ sở trí tuệ nhân tạo", at, "");
            }
            "subjects-exam" | "subjects-rest" => {
                let name = self.portal.classes[0].name.clone();
                self.portal.classes.truncate(2);
                self.portal.classes.remove(0);
                let at = (day + chrono::Days::new(20)).and_hms_opt(9, 55, 0).unwrap();
                self.exams = exams::State::sample(&name, at, "");
            }
            "today-change" => {
                self.portal.classes[0].room = "cs2:E105".into();
                self.changes = adjust::preview(&self.portal, self.now);
                let makeup = &mut self.changes[1];
                makeup.date = day + chrono::Days::new(1);
                makeup.start = chrono::NaiveTime::from_hms_opt(13, 0, 0);
                makeup.end = chrono::NaiveTime::from_hms_opt(15, 30, 0);
                makeup.quote = "Lớp học bù ngày 29/12 ở phòng F104 từ 13:00 đến 15:30.".into();
            }
            // Read from the text by the same code as real news.
            "today-notice" | "today-notice-open" | "today-notice-done" | "today-notice-look"
            | "calendar-off" | "calendar-off-shown" => {
                let (title, text) = if name.ends_with("look") {
                    ("Thông báo điều chỉnh lịch học một số học phần", "")
                } else {
                    (
                        "Thông báo nghỉ Tết Dương lịch năm 2027",
                        "<p>Sinh viên được nghỉ học từ ngày 30/12/2026 đến hết ngày 03/01/2027.</p>",
                    )
                };
                let html = format!("<div class=\"entry-content\">{text}</div>");
                let link = "https://hcmus.edu.vn/tin";
                self.news.posts =
                    vec![news::sample_post("hcmus", title, &html, link, "2026-12-27")];
                self.scanned.clear();
                self.scan_changes();
                if name.ends_with("open") {
                    self.change_open = self.changes.first().map(|a| a.id.clone());
                }
                if name.ends_with("done") || name.starts_with("calendar") {
                    let _ = self.update(Msg::Adjust(adjust::Action::Accept(0)));
                }
                if name.starts_with("calendar") {
                    let _ = self.update(Msg::Section(EXAMS));
                    let _ = self.update(Msg::ShowOff(name.ends_with("shown")));
                }
            }
            "today-eating" => {
                let _ = self.update(Msg::HandIn(self.items[0].key()));
            }
            "today-done" | "today-night" => {
                for i in self.items.iter_mut().filter(|i| i.due.date() == day) {
                    i.status = Status::Submitted;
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
            "home-long" => self.items[0].title = long.into(),
            "home-empty" => self.clear_sample(),
            "today-nodata" | "home-nodata" => {
                self.clear_sample();
                self.synced = None;
                self.disconnected = SITES.to_vec();
            }
            _ => {}
        }
        let key = self.items.first().map_or((SITES[0], 0), |i| i.key());
        let mut tasks = vec![self.update(Msg::Guide(guide::Action::Close))];
        let mut send = |app: &mut App, msg: Msg| tasks.push(app.update(msg));
        match name {
            "done" => {
                self.items.truncate(2);
                send(self, Msg::Section(ASSIGNMENTS));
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
            "home" | "home-long" | "home-empty" | "home-nodata" | "detail" => {
                send(self, Msg::Section(ASSIGNMENTS));
                if name == "detail" {
                    send(self, Msg::Detail(key));
                }
            }
            "home-more" => {
                send(self, Msg::Section(ASSIGNMENTS));
                send(self, Msg::DetailMenu);
            }
            "search" => {
                send(self, Msg::Section(ASSIGNMENTS));
                send(self, Msg::Focus);
                send(self, Msg::Search("Lab".into()));
            }
            "home-filter" => {
                send(self, Msg::Section(ASSIGNMENTS));
                send(self, Msg::FilterMenu);
            }
            "news" | "news-topic" | "news-open" | "news-table" | "news-reminder" => {
                self.news = news::State::design_posts(self.now.date());
                // Real posts, from a copy of news.json.
                if let Some(path) = std::env::var_os("LUMUS_SHOT_NEWS") {
                    self.news.keep(&std::fs::read(path).unwrap());
                }
                send(self, Msg::Section(NEWS));
                if name == "news-topic" {
                    send(
                        self,
                        Msg::News(news::Action::Topic(Some("Rèn luyện & hành chính"))),
                    );
                } else if name != "news" {
                    send(
                        self,
                        Msg::News(news::Action::Read(Some(
                            if name == "news-table" {
                                "preview-6"
                            } else {
                                "preview-0"
                            }
                            .into(),
                        ))),
                    );
                }
                if name == "news-reminder" {
                    send(self, Msg::News(news::Action::Remind("preview-0".into())));
                }
            }
            "scan-empty" | "scan-result" => {
                use intelligence_ui::{Action, Mode};
                send(self, Msg::Insight(Action::Mode(Mode::Scan)));
                if name == "scan-result" {
                    send(self, Msg::Insight(Action::Date("28122026".into())));
                    if let Some(path) = self
                        .shots
                        .as_ref()
                        .map(|s| s.dir.join("notice.png"))
                        .filter(|p| p.is_file())
                    {
                        send(self, Msg::Insight(Action::Pick(Some(path))));
                    } else {
                        let text =
                            "Cơ sở dữ liệu: nộp phiếu chọn đề tài trước 11:00 ngày 06/01/2027.";
                        send(
                            self,
                            Msg::Insight(Action::Edit(text_editor::Action::Edit(
                                text_editor::Edit::Paste(std::sync::Arc::new(text.into())),
                            ))),
                        );
                        send(self, Msg::Insight(Action::Scan));
                    }
                }
            }
            "chat-fees" | "chat-follow" => {
                use intelligence_ui::{Action, Mode};
                self.news = news::State::design_posts(day);
                send(self, Msg::Insight(Action::Mode(Mode::Ask)));
                send(
                    self,
                    Msg::Insight(Action::Prompt("Có tin học phí tuần này?")),
                );
            }
            "chat-report" => {
                send(self, Msg::Section(TODAY));
                self.chat_sample();
            }
            "deadline-report" | "suggestion" => {
                let n: Notice = (
                    at,
                    "Diễn đàn".into(),
                    "Lab 05: Cây tìm kiếm nhị phân\nLập trình nâng cao".into(),
                    String::new(),
                    "Nộp một tệp nén gồm mã nguồn và báo cáo.".into(),
                );
                let card = reminders::grouping::Card {
                    members: vec![n.clone()],
                    group: "lab05".into(),
                    quote: "“Nộp bài trước 21:00 ngày 28/12/2026.”".into(),
                    due: "21:00 28/12/2026".into(),
                    actions: vec![
                        ("confirm", String::new(), "Thêm hạn".into()),
                        ("dismiss", String::new(), "Bỏ qua".into()),
                    ],
                    ..Default::default()
                };
                if name == "deadline-report" {
                    self.reports.open(ResultInfo::card(&n, &card, false));
                }
                send(self, Msg::Inbox);
                self.notice_cards = vec![card];
                self.notices = vec![n];
                send(self, Msg::Read(0));
            }
            "inbox-undo" => {
                send(self, Msg::Inbox);
                send(self, Msg::Forget(0));
            }
            "inbox" | "materials" => {
                send(self, Msg::Inbox);
                self.notices = [
                    (
                        0,
                        12,
                        35,
                        reminders::MATERIALS_NEW,
                        "Bài giảng SQL.pdf",
                        "Cơ sở dữ liệu",
                    ),
                    (
                        0,
                        12,
                        30,
                        "Sắp đến hạn",
                        "Lab 05 còn hơn 8 giờ",
                        "Nộp trước 21:00 hôm nay",
                    ),
                    (
                        0,
                        9,
                        12,
                        "Đổi phòng",
                        "Kỹ năng mềm đổi phòng",
                        "Học ở E202 thay cho E105",
                    ),
                    (
                        0,
                        8,
                        40,
                        "Học bù",
                        "Học bù Cơ sở dữ liệu",
                        "Thứ Ba, 13:00 ở F104",
                    ),
                    (
                        1,
                        16,
                        20,
                        "Bài mới",
                        "Bài mới: Quản lý bộ nhớ ảo",
                        "Hệ điều hành, nộp ngày 2 tháng 1",
                    ),
                    (1, 10, 5, "Điểm", "Có điểm Bài tập 3", "Cơ sở dữ liệu"),
                ]
                .into_iter()
                .map(|(offset, h, m, kind, title, about)| {
                    let at = (self.now.date() - chrono::Days::new(offset))
                        .and_hms_opt(h, m, 0)
                        .unwrap()
                        .and_local_timezone(Local)
                        .earliest()
                        .unwrap()
                        .timestamp();
                    (
                        at,
                        kind.into(),
                        format!("{title}\n{about}"),
                        if kind == reminders::MATERIALS_NEW {
                            "https://courses.fit.hcmus.edu.vn/course/view.php?id=1".into()
                        } else {
                            String::new()
                        },
                        about.into(),
                    )
                })
                .collect();
                self.read = self.notices.iter().skip(3).map(notice_key).collect();
                if name == "materials" {
                    let notice = &mut self.notices[0];
                    notice.3 = "https://courses.fit.hcmus.edu.vn/course/view.php?id=101".into();
                    notice.4 = reminders::Article::Courses {
                        text: "Bài giảng SQL.pdf\nTuần 5: Truy vấn dữ liệu".into(),
                        anchors: vec![(
                            0,
                            "Bài giảng SQL.pdf".len(),
                            "https://example.edu/sql.pdf".into(),
                        )],
                    };
                    send(self, Msg::Read(0));
                }
            }
            "faculty" => {
                send(self, Msg::Settings);
                send(self, Msg::Pick(Picker::Faculty));
            }
            "subjects" | "subjects-exam" => send(self, Msg::Section(SUBJECTS)),
            "subjects-loading" => {
                send(self, Msg::Section(SUBJECTS));
                self.subjects.loading = true;
            }
            "subjects-rest" => {
                send(self, Msg::Section(SUBJECTS));
                self.end_all();
            }
            "subject" | "subject-rest" => {
                send(self, Msg::Section(SUBJECTS));
                if name == "subject-rest" {
                    self.end_all();
                    self.exams = Default::default();
                }
                if let Some(id) = self.first_subject_id(false) {
                    send(self, Msg::Subjects(subjects::Action::Select(id)));
                }
            }
            "subject-classroom" => {
                self.classroom.sample(crate::preview::COURSES[0], false, at);
                send(self, Msg::Section(SUBJECTS));
                if let Some(id) = self.first_subject_id(true) {
                    send(self, Msg::Subjects(subjects::Action::Select(id)));
                }
            }
            "classroom-missing" => {
                self.classroom.sample(crate::preview::COURSES[0], true, at);
                send(self, Msg::Settings);
                let source = sync_ui::Modal::Source(sync_ui::Source::Classroom);
                send(self, Msg::SyncHub(sync_ui::Action::Open(source)));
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
                self.studies = Studies::default();
                self.first_run = welcome::Step::Faculty;
            }
            "signin" => self.first_run = welcome::Step::Login,
            "guide" | "guide-article" | "guide-keys" => {
                send(self, Msg::Guide(guide::Action::Help));
                if name != "guide" {
                    let topic = if name == "guide-keys" { 18 } else { 1 };
                    send(self, Msg::Guide(guide::Action::Topic(topic)));
                }
            }
            "tour" => self.guide.step = 5,
            "notifications" => {
                send(self, Msg::Settings);
                send(self, Msg::Alerts(notification_settings::Action::Tab(true)));
            }
            "submit-compose" | "submit-review" | "submit-check" | "submit-check-complete" => {
                if name.starts_with("submit-check") {
                    self.items[0].description = "Nộp mã nguồn C++ và báo cáo PDF.".into();
                }
                send(self, Msg::Detail(key));
                send(self, Msg::Submit(submission_ui::Action::Start(key)));
                if let Some(flow) = self.submission.as_mut() {
                    flow.capture = true;
                }
            }
            "edit-lesson" | "edit-open" | "edit-toast" => {
                send(self, Msg::Section(EXAMS));
                let day = self.now.date() + chrono::Days::new(1);
                let lesson = (self.lessons_on(day).first())
                    .map(|l| (today::lesson_key(day, l), format!("l:{}", l.id)));
                if let Some((key, id)) = lesson {
                    if name == "edit-open" {
                        let pick = planner::CalPick::Lesson(day, key);
                        send(self, Msg::CalOpen(Some(pick)));
                    } else {
                        send(self, Msg::Edit(edit_ui::Action::Open(id)));
                    }
                }
                if name == "edit-toast" {
                    let typed = edit_ui::Action::Type(edit_ui::Field::Start, "13:00".into());
                    send(self, Msg::Edit(typed));
                    send(self, Msg::Edit(edit_ui::Action::Save));
                }
            }
            "edit-exam" => {
                send(self, Msg::Section(EXAMS));
                if let Some(e) = self.exams.listed(self.now).into_iter().next() {
                    send(
                        self,
                        Msg::Edit(edit_ui::Action::Open(format!("x:{}", e.key))),
                    );
                }
            }
            "edit-exams" => {
                send(self, Msg::Section(EXAMS));
                send(self, Msg::ExamList(true));
                if let Some(e) = self.exams.listed(self.now).into_iter().next() {
                    send(self, Msg::Exam(exams::Action::Edit(e.key)));
                }
            }
            "edit-deadline" | "edit-detail" => {
                send(self, Msg::Section(ASSIGNMENTS));
                let id = self.items[0].completion_key();
                send(self, Msg::Edit(edit_ui::Action::Open(id)));
                if name == "edit-deadline" {
                    let mark = edit_ui::Action::Type(edit_ui::Field::Start, "20:00".into());
                    send(self, Msg::Edit(mark));
                }
                if name == "edit-detail" {
                    let day = self.now.date() + chrono::Days::new(2);
                    send(self, Msg::Edit(edit_ui::Action::Day(day)));
                    send(self, Msg::Edit(edit_ui::Action::Save));
                    send(self, Msg::Edit(edit_ui::Action::Dismiss));
                    send(self, Msg::Detail(key));
                }
            }
            "ask-empty" | "command-card" | "command-ways" | "command-ask" | "command-done"
            | "command-end" | "command-end-one" | "command-end-done" => {
                use intelligence_ui::{Action, Mode};
                send(self, Msg::Insight(Action::Mode(Mode::Ask)));
                if name != "ask-empty" {
                    let words = match name {
                        "command-ways" => UNSURE.into(),
                        "command-end" => "đánh dấu tất cả các môn đã kết thúc".into(),
                        "command-end-one" | "command-end-done" => "kết thúc môn Kỹ năng mềm".into(),
                        "command-ask" => "dời buổi học sang thứ sáu".into(),
                        _ => "dời Kỹ năng mềm sang thứ sáu 1 giờ chiều".into(),
                    };
                    send(self, Msg::Insight(Action::Send(words)));
                }
            }
            _ => {}
        }
        if name.starts_with("submit-check")
            && let Some(run) = &self.shots
        {
            let mut files = vec![run.dir.join("Lab05.cpp")];
            if name == "submit-check-complete" {
                files.push(run.dir.join("BaoCao.pdf"));
            }
            if files.iter().all(|path| path.is_file()) {
                for path in files {
                    tasks.push(self.update(Msg::Submit(submission_ui::Action::Drop(path))));
                }
                tasks.push(self.update(Msg::Submit(submission_ui::Action::Review(false))));
            }
        }
        if name == "submit-review"
            && let Some(flow) = self.submission.as_mut()
        {
            flow.sample_text("Em gửi bài làm của nhóm em. Cảm ơn thầy cô.");
            tasks.push(self.update(Msg::Submit(submission_ui::Action::Review(false))));
        }
        // A queued frame can arrive after a screenshot tick on a slow compositor.
        self.enter = Animation::new(true);
        self.arriving = Animation::new(true);
        self.popup = Animation::new(self.popup.value());
        Task::batch(tasks)
    }

    // The sample week counted from Monday 28/12/2026, with the work and exam the design shows.
    pub(super) fn design_week(&mut self, month: u32, date: u32, hour: u32, minute: u32) {
        let day = |m, d| {
            let year = if m == 1 { 2027 } else { 2026 };
            chrono::NaiveDate::from_ymd_opt(year, m, d).unwrap()
        };
        let monday = day(12, 28).and_hms_opt(12, 20, 0).unwrap();
        self.portal = portal::Data::preview(monday);
        // The room of the pictures; "today-change" puts the old one back and moves it.
        self.portal.classes[0].room = "cs2:E202".into();
        self.now = day(month, date).and_hms_opt(hour, minute, 0).unwrap();
        self.calendar_date = self.now.date();
        self.changes.clear();
        self.exams = exams::State::sample(
            "Cấu trúc dữ liệu",
            day(12, 31).and_hms_opt(7, 30, 0).unwrap(),
            "C32",
        );
        let base = self.items[0].clone();
        self.items = [
            ("Lab 05: Cây tìm kiếm nhị phân", "Lập trình nâng cao", (12, 28), (21, 0), "Cài đặt các thao tác thêm, xoá, tìm kiếm trên cây nhị phân. Nộp một tệp nén gồm mã nguồn và báo cáo."),
            ("Truy vấn SQL nâng cao", "Cơ sở dữ liệu", (12, 28), (23, 59), "Viết mười câu truy vấn có nhóm, lồng nhau và hàm cửa sổ."),
            ("Phân tích gói tin Wireshark", "Mạng máy tính", (12, 29), (17, 0), ""),
            ("Cài đặt thuật toán A*", "Trí tuệ nhân tạo", (12, 29), (23, 59), ""),
            ("Quản lý bộ nhớ ảo", "Hệ điều hành", (1, 2), (23, 59), ""),
            ("Đồ án cuối kỳ", "Cơ sở dữ liệu", (1, 9), (23, 59), ""),
        ]
        .into_iter()
        .enumerate()
        .map(|(n, (title, course, (m, d), (h, min), about))| {
            let mut i = base.clone();
            i.id = 100 + n as u64;
            i.title = title.into();
            i.course = course.into();
            i.due = day(m, d).and_hms_opt(h, min, 0).unwrap();
            i.status = Status::Open;
            i.description = about.into();
            i.page = "https://courses.fit.hcmus.edu.vn/mod/assign".into();
            i.links = if n == 0 {
                vec![(
                    "Lab05-de-bai.pdf".into(),
                    "https://courses.fit.hcmus.edu.vn/a.pdf".into(),
                )]
            } else {
                vec![]
            };
            // Work whose day has passed was handed in.
            if i.due < self.now {
                i.status = Status::Submitted;
            }
            i
        })
        .collect();
        self.advance_clock(self.now);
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

#[test]
fn design_scenes_keep_the_expected_classes_and_work() {
    let (mut app, _) = App::new(true);
    for (scene, count) in [
        ("today", 2),
        ("today-early", 5),
        ("today-five", 3),
        ("today-free", 0),
    ] {
        let _ = app.scene(scene);
        let day = app.now.date();
        assert_eq!(
            app.blocks(day)
                .iter()
                .filter(|b| b.end > app.now.time())
                .count(),
            count,
            "{scene}"
        );
    }
    for scene in ["today-nodata", "home-nodata"] {
        let _ = app.scene(scene);
        assert!(app.preview && app.items.is_empty());
    }
    let _ = app.scene("home");
    app.sync_copy();
    assert_eq!(app.copy.1.text(), app.items[0].description.as_str());
}

// A busy but believable term: 60 deadlines, 10 courses, 200 notices, 150 posts, 20 exams.
#[cfg(test)]
fn crowd(app: &mut App) {
    const NAMES: [&str; 10] = [
        "Lập trình nâng cao",
        "Cơ sở dữ liệu",
        "Mạng máy tính",
        "Trí tuệ nhân tạo",
        "Hệ điều hành",
        "Kỹ năng mềm",
        "Cấu trúc dữ liệu và giải thuật",
        "Toán rời rạc",
        "Nhập môn công nghệ phần mềm",
        "Xác suất thống kê",
    ];
    let today = app.now.date();
    let after = |n: u64| today + chrono::Days::new(n);
    let base = app.items[0].clone();
    app.items = (0..60u64)
        .map(|n| {
            let mut i = base.clone();
            i.id = 1000 + n;
            i.course = NAMES[n as usize % 10].into();
            i.title = format!("Bài tập {n}: phân tích và cài đặt");
            i.due = after(n / 3).and_hms_opt(23, 59, 0).unwrap();
            i.status = Status::Open;
            i
        })
        .collect();
    app.items.sort_by_key(Item::cursor);
    let class = app.portal.classes[0].clone();
    let days: Vec<_> = app.portal.classes.iter().map(|c| c.day).collect();
    app.portal.classes = (0..10)
        .map(|n| {
            let time = |h| chrono::NaiveTime::from_hms_opt(h, 30, 0).unwrap();
            let mut c = class.clone();
            c.code = format!("CSC{:05}", 10000 + n);
            c.name = NAMES[n].into();
            c.day = days[n % days.len()];
            c.start = time(if n % 2 == 0 { 7 } else { 13 });
            c.end = time(if n % 2 == 0 { 11 } else { 16 });
            c
        })
        .collect();
    app.exams.portal = (0..20)
        .map(|n| portal::Exam {
            term: "2026-2027/1".into(),
            code: format!("CSC{:05}", 10000 + n % 10),
            name: NAMES[n % 10].into(),
            class: "24_1".into(),
            mid: n < 10,
            at: after(3 + n as u64 * 2).and_hms_opt(9, 55, 0).unwrap(),
            room: "cs2:E105".into(),
            place: String::new(),
        })
        .collect();
    app.exams.merge_portal();
    let at = app
        .now
        .and_local_timezone(Local)
        .earliest()
        .unwrap()
        .timestamp();
    app.set_notices(
        (0..200i64)
            .map(|n| {
                (
                    at - n * 3600,
                    ["Bài mới", "Đổi phòng", "Điểm", "Diễn đàn"][n as usize % 4].into(),
                    format!("Thông báo số {n}\n{}", NAMES[n as usize % 10]),
                    String::new(),
                    "Nộp trước 23:59 ngày 30/12. Xem thêm trên Courses.".into(),
                )
            })
            .collect(),
    );
    app.news = news::State::samples(today);
    app.news.posts = (0..150u64)
        .map(|n| {
            let day = (today - chrono::Days::new(n / 3)).to_string();
            let topic = ["Đăng ký học phần", "Học bổng", "Học phí", "Hội thảo việc làm", "Thi cuối kỳ"];
            news::sample_post(
                ["hcmus", "fit", "ktdbcl"][n as usize % 3],
                &format!("{} học kỳ 2 năm học 2026-2027, đợt {n}", topic[n as usize % 5]),
                "<div class=\"entry-content\"><p>Sinh viên khoá 2024 đăng ký trước 17h00 ngày 30/12/2026.</p></div>",
                &format!("https://hcmus.edu.vn/tin-{n}"),
                &day,
            )
        })
        .collect();
    app.advance_clock(app.now);
}

// How long each part of a frame takes, on the graphics card of this computer:
// CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true cargo test --release --bin lumus frame_times -- --ignored --nocapture
#[test]
#[ignore = "measures, needs a graphics card"]
fn frame_times() {
    use iced::Point;
    use iced::advanced::{clipboard, renderer};
    use iced::futures::FutureExt;
    use iced_runtime::user_interface::{Cache, UserInterface};
    for font in [
        &include_bytes!("../assets/LumusSans-Regular.ttf")[..],
        &include_bytes!("../assets/LumusSans-Medium.ttf")[..],
        &include_bytes!("../assets/LumusSans-SemiBold.ttf")[..],
    ] {
        iced::advanced::graphics::text::font_system()
            .write()
            .unwrap()
            .load_font(font.into());
    }
    let mut gpu = <iced::Renderer as renderer::Headless>::new(FONT, 16.into(), Some("wgpu"))
        .now_or_never()
        .flatten()
        .unwrap();
    let (scale, size) = (1.25, Size::new(1520., 810.));
    let pixels = Size::new(1900, 1012);
    let pictures = std::env::var_os("LUMUS_FRAME_PICTURES").map(PathBuf::from);
    for crowded in [false, true] {
        let (mut app, _) = App::new(true);
        let _ = app.update(Msg::ScreenScale(scale));
        let _ = app.update(Msg::Resize(size));
        let _ = app.scene("today");
        let _ = app.update(Msg::ScreenScale(scale));
        if crowded {
            crowd(&mut app);
        }
        let mut cache = Cache::new();
        let mut play = |what: &str,
                        app: &mut App,
                        cursor: Point,
                        sweep: f32,
                        event: Option<iced::Event>| {
            let mut rows: Vec<[f32; 6]> = vec![];
            let mut last = None;
            for n in 0..90 {
                // A sweeping pointer goes from card to card.
                let cursor = iced::mouse::Cursor::Available(Point::new(
                    cursor.x,
                    cursor.y + sweep * (n % 30) as f32,
                ));
                let mut t = vec![Instant::now()];
                let now = t[0];
                let _ = app.update(Msg::Frame(now));
                t.push(Instant::now());
                let mut ui =
                    UserInterface::build(app.view(), size, std::mem::take(&mut cache), &mut gpu);
                t.push(Instant::now());
                let mut events = vec![iced::Event::Window(window::Event::RedrawRequested(now))];
                if sweep != 0. {
                    events.push(iced::Event::Mouse(iced::mouse::Event::CursorMoved {
                        position: cursor.position().unwrap(),
                    }));
                }
                events.extend(event.clone().filter(|_| n % 3 == 0));
                let mut said = vec![];
                let _ = ui.update(&events, cursor, &mut gpu, &mut clipboard::Null, &mut said);
                t.push(Instant::now());
                let style = renderer::Style {
                    text_color: LIGHT.ink,
                };
                ui.draw(&mut gpu, &Theme::Light, &style, cursor);
                cache = ui.into_cache();
                t.push(Instant::now());
                last = Some(renderer::Headless::screenshot(
                    &mut gpu,
                    pixels,
                    scale,
                    Color::WHITE,
                ));
                t.push(Instant::now());
                for msg in said {
                    let _ = app.update(msg);
                }
                let mut row = [0.; 6];
                for i in 0..5 {
                    row[i] = (t[i + 1] - t[i]).as_secs_f32() * 1000.;
                }
                row[5] = row[..5].iter().sum();
                rows.push(row);
                std::thread::sleep(Duration::from_millis(2));
            }
            let mut line = format!("{what:<28}");
            for (i, part) in ["update", "view", "events", "draw", "gpu", "all"]
                .iter()
                .enumerate()
            {
                let mut v: Vec<f32> = rows.iter().map(|r| r[i]).collect();
                v.sort_by(f32::total_cmp);
                line += &format!("{part} {:.1}/{:.1}/{:.1}  ", v[45], v[85], v[89]);
            }
            println!("{line}");
            if let (Some(dir), Some(rgba)) = (&pictures, last) {
                let mut ppm = format!("P6 {} {} 255\n", pixels.width, pixels.height).into_bytes();
                ppm.extend(
                    rgba.as_chunks::<4>()
                        .0
                        .iter()
                        .flat_map(|p| [p[0], p[1], p[2]]),
                );
                let name = what.replace([' ', ','], "-");
                let set = if crowded { "big" } else { "small" };
                fs::write(dir.join(format!("{set}-{name}.ppm")), ppm).unwrap();
            }
        };
        let (away, middle) = (Point::new(700., 800.), Point::new(700., 420.));
        let wheel = iced::Event::Mouse(iced::mouse::Event::WheelScrolled {
            delta: iced::mouse::ScrollDelta::Lines { x: 0., y: -1. },
        });
        println!(
            "{} data: middle, slow and slowest of 90 frames, ms",
            if crowded { "big" } else { "small" }
        );
        play("today", &mut app, away, 0., None);
        for (name, section) in [
            ("to assignments", ASSIGNMENTS),
            ("to calendar", EXAMS),
            ("to subjects", SUBJECTS),
            ("to news", NEWS),
            ("back to assignments", ASSIGNMENTS),
            ("back to calendar", EXAMS),
            ("back to subjects", SUBJECTS),
        ] {
            let _ = app.update(Msg::Section(section));
            play(name, &mut app, away, 0., None);
            play(
                &format!("{name}, scroll"),
                &mut app,
                middle,
                0.,
                Some(wheel.clone()),
            );
            play(
                &format!("{name}, hover"),
                &mut app,
                Point::new(420., 180.),
                18.,
                None,
            );
        }
        let _ = app.update(Msg::ExamList(true));
        let _ = app.update(Msg::Section(EXAMS));
        let _ = app.update(Msg::ExamList(true));
        play("exam list", &mut app, away, 0., None);
        let _ = app.update(Msg::Section(NEWS));
        let _ = app.update(Msg::News(news::Action::Read(Some(
            "https://hcmus.edu.vn/tin-0".into(),
        ))));
        play("news open", &mut app, away, 0., None);
        let _ = app.update(Msg::Section(ASSIGNMENTS));
        let _ = app.update(Msg::Focus);
        let _ = app.update(Msg::Search("bai".into()));
        play("search", &mut app, away, 0., None);
        let _ = app.update(Msg::Search(String::new()));
        let _ = app.update(Msg::Inbox);
        play("inbox", &mut app, away, 0., None);
        play("inbox, scroll", &mut app, middle, 0., Some(wheel.clone()));
        let _ = app.update(Msg::Settings);
        play("settings", &mut app, away, 0., None);
    }
}

// The work on the window's thread outside a frame, on made-up saved files. Needs a temporary
// XDG_DATA_HOME and XDG_CONFIG_HOME, and a session bus of its own (dbus-run-session).
#[test]
#[ignore = "measures"]
fn window_thread_times() {
    for name in ["XDG_DATA_HOME", "XDG_CONFIG_HOME", "XDG_CACHE_HOME"] {
        let dir = std::env::var_os(name)
            .map(PathBuf::from)
            .unwrap_or_default();
        assert!(
            dir.starts_with(std::env::temp_dir()),
            "{name} must be temporary"
        );
    }
    let ms = |t: Instant| t.elapsed().as_secs_f32() * 1000.;
    let (mut app, _) = App::new(true);
    let _ = app.scene("today");
    crowd(&mut app);
    for dir in [platform::data_dir(), platform::config_dir()] {
        fs::create_dir_all(dir).unwrap();
    }
    for (name, value) in [("faculty", "cntt"), ("program", "chuan")] {
        fs::write(platform::config_dir().join(name), value).unwrap();
    }
    let data = platform::data_dir();
    let notices = serde_json::to_vec(&app.notices).unwrap();
    fs::write(data.join("notices.json"), notices).unwrap();
    // Installed long ago, so no made-up notice is older than the install.
    fs::write(data.join("notification-start"), "1").unwrap();
    fs::write(cache_path(), agenda::pack(app.now, &app.items)).unwrap();
    for n in 0..3 {
        let t = Instant::now();
        let _ = App::new(false);
        println!("App::new {n}: {:.1} ms", ms(t));
    }
    for site in SITES {
        let t = Instant::now();
        let _ = crate::login::migrate_legacy_moodle_pair(site);
        println!("migrate {}: {:.1} ms", site.key, ms(t));
    }
    let (mut real, _) = App::new(false);
    real.first_run = welcome::Step::Done;
    real.guide.step = 0;
    real.news = std::mem::take(&mut app.news);
    real.portal = std::mem::take(&mut app.portal);
    let mut all = vec![];
    for _ in 0..30 {
        let t = Instant::now();
        let _ = real.update(Msg::Tick);
        all.push(ms(t));
    }
    println!("first Tick {:.1} ms", all[0]);
    all.sort_by(f32::total_cmp);
    println!("Tick middle {:.1}, slowest {:.1} ms", all[15], all[29]);
    let t = Instant::now();
    let _ = reminders::try_recent();
    println!("  read notices {:.1} ms", ms(t));
    let rows = real.raw_notices.clone();
    let t = Instant::now();
    real.set_notices(rows);
    println!("  set_notices {:.1} ms", ms(t));
    let t = Instant::now();
    real.scan_changes();
    println!("  scan_changes {:.1} ms", ms(t));
    let t = Instant::now();
    let _ = real.suggest_tasks();
    println!("  suggest_tasks {:.1} ms", ms(t));
    let t = Instant::now();
    real.refresh_classroom_items();
    println!("  classroom items {:.1} ms", ms(t));
    let t = Instant::now();
    let _ = real.check_page();
    println!("  check_page {:.1} ms", ms(t));
}
