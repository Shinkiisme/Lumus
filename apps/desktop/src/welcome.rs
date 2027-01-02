use super::*;
use iced::widget::{column, row};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Step {
    Faculty,
    More,
    Login,
    Remind,
    Done,
}
#[derive(Clone, Copy, Debug)]
pub(super) enum Action {
    More,
    Login(bool),
    Remind(bool),
}

pub(super) fn permission() {
    #[cfg(target_os = "macos")]
    platform::ask_notifications();
    #[cfg(target_os = "linux")]
    platform::background();
}
impl Step {
    pub(super) fn load(preview: bool, studies: Studies) -> Self {
        if preview {
            return Self::Done;
        }
        let dir = platform::config_dir();
        match fs::read_to_string(dir.join("first-run")).as_deref() {
            Ok("remind") => Self::Remind,
            Ok("login") => Self::Login,
            Ok("choose") => Self::Faculty,
            _ if studies.faculty.is_none()
                && !dir.join("welcome-seen").exists()
                && !dir.join("alerts.json").exists() =>
            {
                Self::Faculty
            }
            _ => Self::Done,
        }
    }
    pub(super) fn visible(self) -> bool {
        matches!(self, Self::Faculty | Self::More | Self::Login)
    }
}
impl App {
    pub(super) fn progress_intro(&mut self, step: Step) {
        self.first_run = step;
        self.save_setting(
            platform::config_dir().join("first-run"),
            match step {
                Step::Login => "login",
                Step::Remind => "remind",
                Step::Done => "done",
                _ => "choose",
            },
        );
    }
    pub(super) fn welcome_action(&mut self, action: Action) -> Task<Msg> {
        match action {
            Action::More => self.first_run = Step::More,
            Action::Login(connect) => {
                self.progress_intro(Step::Remind);
                self.section = TODAY;
                self.enter_page();
                let site = if self.studies.is_fit_ctda() {
                    SITES[2]
                } else {
                    self.sites().first().copied().unwrap_or(SITES[1])
                };
                let login = if connect {
                    self.update(Msg::Connect(site))
                } else {
                    Task::none()
                };
                return Task::batch([
                    top(),
                    login,
                    self.update(Msg::Reload),
                    self.start_exams(false),
                    self.start_news(),
                    self.detect_intake(),
                    self.sync_school(),
                ]);
            }
            Action::Remind(on) => {
                if on {
                    self.alerts.prefs.task_hours.insert(24);
                    if !self.alerts.prefs.has(crate::alerts::Flag::Enabled) {
                        return self.update(Msg::Alerts(notification_settings::Action::Toggle(
                            crate::alerts::Flag::Enabled,
                        )));
                    }
                }
                self.progress_intro(Step::Done);
            }
        }
        top()
    }
    pub(super) fn remind_prompt(&self, p: Colors) -> Option<El<'static>> {
        if self.first_run != Step::Remind || !self.open_work().any(|i| i.site != agenda::PERSONAL) {
            return None;
        }
        let action = |name, on| {
            let m = Msg::Welcome(Action::Remind(on));
            hatch::focusable(
                p,
                p.text_action(
                    label(name, 15, if on { p.blue } else { p.muted }),
                    m.clone(),
                ),
                m,
                10.,
            )
        };
        Some(
            row![
                label("Nhắc bạn trước hạn một ngày?", 16, p.ink).font(BOLD),
                action("Bật nhắc", true),
                action("Để sau", false)
            ]
            .spacing(12)
            .align_y(Center)
            .wrap()
            .into(),
        )
    }
    pub(super) fn welcome_view(&self, p: Colors) -> El<'_> {
        let login = self.first_run == Step::Login;
        let brand = row![logo(38.), label("Lumus", 21, p.ink).font(BOLD)]
            .spacing(12)
            .align_y(Center);
        let title = if login {
            "Lấy lịch học và\ndeadline từ Courses"
        } else {
            "Hôm nay học gì?\nTối nay nộp gì?"
        };
        let short = self.height < 570.;
        let mut body = column![
            brand,
            space().height(if short { 26 } else { 50 }),
            sized(title, 38., p.ink)
                .font(BOLD)
                .line_height(text::LineHeight::Relative(1.18))
        ]
        .width(Fill)
        .max_width(440);
        let quiet = |title, m: Msg| {
            let words = sized(title, 15.5, p.blue).font(BOLD);
            let link = hatch::focusable(p, p.text_action(words, m.clone()), m, 16.);
            // In line with the words above, on either side.
            container(link).padding(padding::left(-10.).right(-10.))
        };
        if login {
            body = body.push(space().height(30));
            for (name, title, copy) in [
                (
                    "today",
                    "Lịch học và phòng",
                    "Tự cập nhật khi lớp đổi phòng hay học bù",
                ),
                ("hourglass", "Deadline", "Nhắc bạn trước giờ nộp"),
                (
                    "shield",
                    "Riêng tư",
                    "Bạn đăng nhập trên trang của trường. Lumus không lưu mật khẩu.",
                ),
            ] {
                body = body
                    .push(
                        row![
                            icon(name, 23, p.blue),
                            column![
                                sized(title, 16.5, p.ink).font(BOLD),
                                label(copy, 15, p.muted)
                            ]
                            .max_width(350)
                        ]
                        .spacing(16),
                    )
                    .push(space().height(22));
            }
            let m = Msg::Welcome(Action::Login(true));
            let go = hatch::focusable(
                p,
                p.rounded_btn(
                    container(label("Đăng nhập Courses", 16, p.on_blue).font(BOLD)).center_y(50),
                    m.clone(),
                    p.blue,
                    25,
                )
                .padding([0, 24]),
                m,
                25.,
            );
            let skip = Msg::Welcome(Action::Login(false));
            body = body.push(space().height(12)).push(
                row![
                    go,
                    hatch::focusable(
                        p,
                        p.text_action(label("Để sau", 16, p.muted).font(BOLD), skip.clone()),
                        skip,
                        16.
                    )
                ]
                .spacing(18)
                .align_y(Center)
                .wrap(),
            );
        } else {
            let mut choices = Vec::new();
            let question = if let Some(faculty) = self.studies.faculty {
                for program in faculty.available_programs(None) {
                    choices.push((program.name, Msg::Program(program)));
                }
                "Bạn học chương trình nào?"
            } else {
                let others = self.first_run == Step::More;
                for &faculty in FACULTIES.iter().filter(|f| {
                    others || matches!(f.key, "cntt" | "toan" | "vatly" | "hoa" | "sinh")
                }) {
                    choices.push((faculty.name, Msg::Faculty(faculty)));
                }
                if !others {
                    choices.push(("Khoa khác", Msg::Welcome(Action::More)));
                }
                "Bạn học khoa nào?"
            };
            body = body
                .push(space().height(34))
                .push(label(question, 18, p.ink).font(BOLD))
                .push(space().height(6));
            let mut rows = Column::new();
            for (i, (name, m)) in choices.into_iter().enumerate() {
                if i > 0 {
                    rows = rows.push(line(p.line));
                }
                let row = row![
                    sized(name, 16.5, p.ink).font(MEDIUM).width(Fill),
                    icon("right", 18, p.muted)
                ]
                .height(if i == 0 { 50 } else { 49 })
                .align_y(Center);
                rows = rows.push(Colors::outset(hatch::focusable(
                    p,
                    p.settings_btn(row, m.clone()).width(Fill).padding([0, 12]),
                    m,
                    12.,
                )));
            }
            body = body.push(p.flow(rows));
            body = body.push(space().height(10)).push(row![
                quiet(
                    "Xem thử trước",
                    Msg::Guide(guide::Action::Go(guide::To::Demo))
                ),
                gap(),
                (self.studies.faculty.is_some() || self.first_run == Step::More)
                    .then(|| quiet("Quay lại", Msg::Back))
            ]);
        }
        if let Some(error) = self.guide.error {
            body = body.push(label(error, 14, p.danger));
        }
        let side = if self.width < 1020. { 28. } else { 64. };
        let form = container(body)
            .padding(
                iced::Padding::new(0.)
                    .top(if short { 24 } else { 44 })
                    .bottom(32)
                    .left(side)
                    // Clear of the scroll thread, 14 in from the edge.
                    .right(32.),
            )
            .width(Fill);
        let sheet = vertical_scroll(p, form)
            .thread(-14.)
            .id("book")
            .height(Fill)
            .width(Fill);
        if self.width < 900. {
            return sheet.into();
        }
        let width = (self.width / 2.).round();
        let wall = svg(hatch::welcome_wall(p.dark()))
            .width(Fill)
            .height(Fill)
            .content_fit(iced::ContentFit::Cover);
        row![sheet, container(wall).width(width).height(Fill).clip(true)].into()
    }
}

#[test]
fn choosing_a_program_and_deferring_login_leads_to_today() {
    let (mut app, _) = App::new(true);
    app.first_run = Step::Faculty;
    app.studies = Studies::default();
    let _ = app.update(Msg::Faculty(FACULTIES[0]));
    assert_eq!(app.first_run, Step::Faculty);
    let _ = app.update(Msg::Program(FACULTIES[0].available_programs(None)[0]));
    assert_eq!(app.first_run, Step::Login);
    let _ = app.update(Msg::Welcome(Action::Login(false)));
    assert_eq!(app.first_run, Step::Remind);
    assert_eq!(app.section, TODAY);
    assert!(app.connecting.is_none());
    let _ = app.update(Msg::Welcome(Action::Remind(false)));
    assert_eq!(app.first_run, Step::Done);
}
