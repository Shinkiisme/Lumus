use super::*;
use crate::alerts::{
    Flag::{self, *},
    Mode, Preferences,
};
use iced::widget::column;

#[derive(Debug, Clone)]
pub(super) enum Action {
    Tab(bool),
    Back,
    Preset(Mode),
    Toggle(Flag),
    Expand(usize),
    Hour(bool, i64),
    Keywords(String),
    Clock(bool, u32),
}
use Action::*;
pub(super) struct Panel {
    pub(super) editing: bool,
    pub(super) from_settings: bool,
    pub(super) prefs: Preferences,
    folds: [Animation<bool>; 5],
    transitions: std::collections::BTreeMap<Flag, Animation<bool>>,
    error: Option<&'static str>,
}
const MODES: [(Mode, &str, &str); 3] = [
    (
        Mode::Minimal,
        "Tối giản",
        "Chỉ nhận thông báo về deadline và lịch thi.",
    ),
    (
        Mode::Balanced,
        "Cân bằng",
        "Deadline, lịch thi, tin trường theo chủ đề và diễn đàn, tài liệu môn học.",
    ),
    (
        Mode::Full,
        "Đầy đủ",
        "Tất cả chủ đề tin trường, diễn đàn và nhiều mốc nhắc hạn hơn.",
    ),
];
fn in_mode(prefs: &Preferences, mode: Mode) -> bool {
    let mut sample = prefs.clone();
    sample.preset(mode);
    sample == *prefs
}
// What Settings says about all of this in one word.
pub(super) fn mode_name(prefs: &Preferences) -> &'static str {
    if !prefs.has(Flag::Enabled) {
        return "Đang tắt";
    }
    let mode = MODES.into_iter().find(|m| in_mode(prefs, m.0));
    mode.map_or("Tuỳ chỉnh", |m| m.1)
}

impl Panel {
    pub(super) fn new(preview: bool) -> Self {
        let prefs = if preview {
            Ok(Preferences::default())
        } else {
            Preferences::load()
        };
        Self {
            editing: false,
            from_settings: false,
            transitions: Default::default(),
            error: prefs.as_ref().err().copied(),
            prefs: prefs.unwrap_or_default(),
            folds: std::array::from_fn(|_| switch(false)),
        }
    }
    pub(super) fn moving(&self, at: Instant) -> bool {
        self.folds
            .iter()
            .chain(self.transitions.values())
            .any(|f| f.is_animating(at))
    }
}
fn toggle<T: Ord + Copy>(set: &mut std::collections::BTreeSet<T>, value: T) {
    if !set.remove(&value) {
        set.insert(value);
    }
}
impl App {
    pub(super) fn alert_action(&mut self, action: Action) -> Task<Msg> {
        let settings = &mut self.alerts;
        let prefs = &mut settings.prefs;
        let was_enabled = prefs.has(Enabled);
        match action {
            Tab(editing) => {
                settings.from_settings = editing
                    && (self.page == Page::Settings
                        || (self.page == Page::Inbox && settings.from_settings));
                settings.editing = editing;
                self.pins.show = false;
                if !editing && !self.preview {
                    self.set_notices(reminders::recent());
                }
                self.page = Page::Inbox;
                self.suggestion = None;
                self.picker = None;
                self.enter_page();
                return widget::operation::snap_to(
                    "book",
                    widget::operation::RelativeOffset::START,
                );
            }
            Back => {
                settings.editing = false;
                let back_settings = std::mem::take(&mut settings.from_settings);
                self.below = 0.;
                self.enter_page();
                return if back_settings {
                    self.page = Page::Settings;
                    Task::none()
                } else {
                    widget::operation::snap_to("book", widget::operation::RelativeOffset::START)
                };
            }
            Expand(i) => {
                self.frame = Instant::now();
                let f = &mut settings.folds[i];
                flip(f, !f.value(), self.frame);
                return Task::none();
            }
            Toggle(f) => {
                self.frame = Instant::now();
                let animation = settings
                    .transitions
                    .entry(f)
                    .or_insert_with(|| switch(prefs.has(f)));
                toggle(&mut prefs.flags, f);
                flip(animation, prefs.has(f), self.frame);
            }
            Preset(mode) => {
                settings.transitions.clear();
                prefs.preset(mode)
            }
            Hour(exam, h) => {
                let hours = if exam {
                    &mut prefs.exam_hours
                } else {
                    &mut prefs.task_hours
                };
                if hours.len() > 1 || !hours.contains(&h) {
                    toggle(hours, h);
                }
            }
            Keywords(s) => prefs.keywords = s,
            Clock(start, delta) => {
                let (v, other) = if start {
                    (&mut prefs.start, prefs.end)
                } else {
                    (&mut prefs.end, prefs.start)
                };
                *v = (*v + delta) % 24;
                if *v == other {
                    *v = (*v + delta) % 24;
                }
            }
        }
        if !self.preview {
            settings.error = prefs.save().err();
            if settings.error.is_none() && !was_enabled && prefs.has(Enabled) {
                welcome::permission();
                if self.first_run == welcome::Step::Remind {
                    self.progress_intro(welcome::Step::Done);
                }
            }
        }
        Task::none()
    }
    pub(super) fn inbox_header(&self, p: Colors) -> El<'static> {
        let tab = |name: String, on: bool, msg: Msg| {
            p.btn(
                label(name, 14, if on { p.blue } else { p.muted }).font(if on {
                    BOLD
                } else {
                    FONT
                }),
                msg,
                if on { p.tint } else { CLEAR },
            )
        };
        let editing = self.alerts.editing;
        let pinned = self.pins.show && !editing;
        let count = self.pins.list().len();

        let back = (editing && self.alerts.from_settings).then(|| {
            p.tip(
                p.square("left", Msg::Alerts(Back)),
                "Quay lại Cài đặt (Esc)",
            )
        });

        row![
            back,
            editing.then(
                || label("Thông báo", if self.width < 850. { 22 } else { 28 }, p.ink).font(BOLD)
            ),
            gap(),
            tab(
                "Gần đây".into(),
                !editing && !pinned,
                Msg::Alerts(Tab(false))
            ),
            tab(
                if count == 0 {
                    "Đã ghim".into()
                } else {
                    format!("Đã ghim {count}")
                },
                pinned,
                Msg::Pins(pins::Action::Show(true))
            ),
            tab("Tuỳ chỉnh".into(), editing, Msg::Alerts(Tab(true)))
        ]
        .spacing(4)
        .align_y(Center)
        .height(48)
        .into()
    }
    pub(super) fn alert_settings(&self, p: Colors) -> Column<'_, Msg> {
        let settings = &self.alerts;
        let prefs = &settings.prefs;
        let topics = news::alert_topics(self.news.year, self.now.date());
        let chip_with = |pal: Colors, name: &'static str, active: bool, action| {
            pal.btn(
                label(name, 14, if active { pal.blue } else { pal.muted }).font(if active {
                    BOLD
                } else {
                    FONT
                }),
                Msg::Alerts(action),
                if active { pal.tint } else { CLEAR },
            )
            .padding([7, 10])
        };
        let track_with = |pal: Colors, f| {
            let k = settings.transitions.get(&f).map_or_else(
                || if prefs.has(f) { 1. } else { 0. },
                |a| a.interpolate(0., 1., self.frame),
            );
            super::toggle(pal, k)
        };
        let option_with = |pal: Colors, f, name: &'static str| {
            pal.settings_btn(
                row![label(name, 14, pal.ink).width(Fill), track_with(pal, f)]
                    .align_y(Center)
                    .spacing(10),
                Msg::Alerts(Toggle(f)),
            )
            .width(Fill)
            .padding([8, 12])
        };
        // What to be told about sits beside how to be told, once the window has the room.
        let wide = self.width >= 1000.;
        let page = column![
            self.guided(p, 0, self.inbox_header(p)),
            settings.error.map(|e| self.notice(p, e))
        ]
        .spacing(12)
        .width(Fill)
        .max_width(if wide { BODY_MAX } else { 680. });
        let mut view = Column::new().spacing(12).width(Fill);
        let status = if self.sample_note() {
            "Xem trước"
        } else if settings.error.is_none() {
            "Tự động lưu"
        } else {
            ""
        };
        let master = p
            .settings_btn(
                row![
                    icon("bell", 16, p.muted),
                    label("Nhận thông báo", 16, p.ink).font(BOLD).width(Fill),
                    label(status, 12, p.muted),
                    track_with(p, Enabled)
                ]
                .align_y(Center)
                .spacing(12),
                Msg::Alerts(Toggle(Enabled)),
            )
            .padding([11, 14])
            .width(Fill);
        let mut controls = vec![master.into()];
        if !prefs.has(Enabled) {
            return page
                .push(self.guided(p, 6, p.settings_group(controls)))
                .push(
                    container(label(
                        "Đã tắt thông báo. Các lựa chọn của bạn vẫn được lưu.",
                        14,
                        p.muted,
                    ))
                    .padding([0, 14]),
                );
        }
        let mut modes = Vec::new();
        let mut description = "Bạn đang dùng các lựa chọn riêng.";
        for (mode, name, hint) in MODES {
            let active = in_mode(prefs, mode);
            if active {
                description = hint;
            }
            modes.push((name.to_owned(), active, Msg::Alerts(Preset(mode))));
        }
        controls.push(
            container(
                column![segmented(p, 92, modes), label(description, 14, p.muted)].spacing(10),
            )
            .padding([12, 14])
            .into(),
        );
        view = view.push(self.guided(p, 6, p.settings_group(controls)));
        let mut told = column![
            container(label("Nguồn thông báo", 16, p.ink).font(BOLD))
                .center_y(44)
                .padding([0, 14])
        ]
        .width(Fill);
        let mut sources = Vec::new();
        for (i, (group, name, symbol)) in [
            (Deadline, "Deadline", "hourglass"),
            (Exams, "Lịch thi", "exam"),
            (News, "Tin trường", "news"),
            (Lessons, "Thay đổi lịch", "refresh"),
            (Quiet, "Giờ yên lặng", "moon"),
        ]
        .into_iter()
        .enumerate()
        {
            if group == Quiet {
                sources.push(
                    p.settings_btn(
                        row![
                            icon("forum", 16, p.muted),
                            label("Diễn đàn môn học", 16, p.ink).width(Fill),
                            track_with(p, Forum)
                        ]
                        .spacing(12)
                        .align_y(Center),
                        Msg::Alerts(Toggle(Forum)),
                    )
                    .width(Fill)
                    .padding([11, 14])
                    .into(),
                );
                sources.push(
                    p.settings_btn(
                        row![
                            icon("book", 16, p.muted),
                            label("Tài liệu và liên kết mới", 16, p.ink).width(Fill),
                            track_with(p, Materials)
                        ]
                        .spacing(12)
                        .align_y(Center),
                        Msg::Alerts(Toggle(Materials)),
                    )
                    .width(Fill)
                    .padding([11, 14])
                    .into(),
                );
                told = told.push(self.guided(p, 0, p.settings_group(std::mem::take(&mut sources))));
            }
            let open = settings.folds[i].interpolate(0., 1., self.frame);
            let on = prefs.has(group);
            let summary = match group {
                News => format!(
                    "{} chủ đề",
                    topics.clone().filter(|(f, _)| prefs.has(*f)).count()
                ),
                Quiet => format!("{:02}:00 – {:02}:00", prefs.start, prefs.end),
                Lessons => if prefs.has(LessonsAuto) {
                    "Tự cập nhật"
                } else {
                    "Hỏi trước"
                }
                .into(),
                _ => {
                    let (due, hours) = if group == Exams {
                        (DueExam, &prefs.exam_hours)
                    } else {
                        (DueTask, &prefs.task_hours)
                    };
                    if prefs.has(due) {
                        hours
                            .iter()
                            .rev()
                            .map(|h| {
                                if *h > 24 && h % 24 == 0 {
                                    format!("{} ngày", h / 24)
                                } else {
                                    format!("{h} giờ")
                                }
                            })
                            .collect::<Vec<_>>()
                            .join(", ")
                    } else {
                        String::new()
                    }
                }
            };
            let accent = mix(p.muted, p.blue, open);
            let head = row![
                p.settings_btn(
                    row![
                        icon(symbol, 16, accent),
                        label(name, 16, mix(p.ink, p.blue, open)).width(Fill),
                        label(if on { summary } else { "Đã tắt".into() }, 14, p.muted),
                        crate::icons::rotated_icon("right", 16, accent, (90. * open).round())
                    ]
                    .align_y(Center)
                    .spacing(12),
                    Msg::Alerts(Expand(i)),
                )
                .width(Fill)
                .padding([12, 14]),
                p.settings_btn(track_with(p, group), Msg::Alerts(Toggle(group)))
                    .padding([11, 14])
            ]
            .align_y(Center);
            let mut card = column![head];
            if open > 0. {
                let mut body = column![line(p.line)].spacing(4);
                let sub = if on { p } else { p.fade(0.45) };
                // Anything that is not a switch lines up with the text of the switches.
                let inset = |el: El<'static>| container(el).padding([0, 12]);
                if !on {
                    let off_copy = if group == Quiet {
                        "Giờ yên lặng đang tắt, nên thông báo vẫn đến cả ban đêm. Bật công tắc bên phải để dùng."
                    } else {
                        "Nhóm này đang tắt. Bật công tắc bên phải để nhận thông báo."
                    };
                    body = body.push(inset(label(off_copy, 14, p.muted).into()));
                }
                match group {
                    Deadline | Exams => {
                        let exam = group == Exams;
                        let opts = if exam {
                            [
                                (NewExam, "Có lịch thi mới"),
                                (ChangedExam, "Đổi ngày, giờ hoặc phòng thi"),
                                (DueExam, "Sắp đến giờ thi"),
                            ]
                        } else {
                            [
                                (NewTask, "Bài tập mới"),
                                (ChangedTask, "Thay đổi hạn nộp"),
                                (DueTask, "Sắp đến hạn"),
                            ]
                        };
                        for (f, title) in opts {
                            body = body.push(option_with(sub, f, title));
                        }
                        if prefs.has(opts[2].0) {
                            let mut times = row![label("Nhắc trước", 14, sub.muted)]
                                .align_y(Center)
                                .spacing(6);
                            let choices = if exam {
                                [
                                    (168, "7 ngày"),
                                    (72, "3 ngày"),
                                    (24, "24 giờ"),
                                    (2, "2 giờ"),
                                ]
                            } else {
                                [(72, "3 ngày"), (24, "24 giờ"), (6, "6 giờ"), (1, "1 giờ")]
                            };
                            for (h, title) in choices {
                                let chosen = if exam {
                                    &prefs.exam_hours
                                } else {
                                    &prefs.task_hours
                                };
                                let on = chosen.contains(&h);
                                let ink = if on { sub.blue } else { sub.muted };
                                let face = row![
                                    controls::clock(sub, h * 60, on),
                                    label(title, 14, ink).font(if on { BOLD } else { FONT })
                                ]
                                .spacing(7)
                                .align_y(Center);
                                let msg = Msg::Alerts(Hour(exam, h));
                                let ground = if on { sub.tint } else { CLEAR };
                                times = times.push(sub.btn(face, msg, ground).padding([7, 10]));
                            }
                            let times = times.wrap().vertical_spacing(4);
                            body = body.push(inset(times.into())).push(inset(
                                label(
                                    "Mốc 1 giờ (deadline) và 2 giờ (lịch thi) vẫn có thể báo trong Giờ yên lặng nếu bật cảnh báo khẩn.",
                                    12,
                                    sub.muted,
                                )
                                .into(),
                            ));
                        }
                    }
                    News => {
                        let all = prefs.has(AllStudents);
                        let toggle = || Msg::Alerts(Toggle(AllStudents));
                        body = body.push(inset(segmented(
                            sub,
                            100,
                            vec![
                                ("Dành cho bạn".into(), !all, toggle()),
                                ("Tất cả".into(), all, toggle()),
                            ],
                        )));
                        for (f, title) in topics.clone() {
                            body = body.push(option_with(sub, f, title));
                        }
                        body = body
                            .push(inset(
                                label(
                                    "Từ khoá ưu tiên ngoài bộ lọc, ngăn cách bằng dấu phẩy",
                                    14,
                                    sub.muted,
                                )
                                .into(),
                            ))
                            .push(inset(controls::field(
                                text_input("Học bổng, TOEIC, đăng ký học phần", &prefs.keywords)
                                    .size(14)
                                    .padding([9, 12])
                                    .style(sub.nested_input_style(false))
                                    .on_input(|s| Msg::Alerts(Keywords(s))),
                                &prefs.keywords,
                                0.,
                                380.,
                            )));
                    }
                    Lessons => {
                        body = body
                            .push(option_with(
                                sub,
                                LessonsAuto,
                                "Tự cập nhật lịch học khi diễn đàn môn báo rõ",
                            ))
                            .push(option_with(sub, Moves, "Đề xuất dời hạn từ tin trường"))
                            .push(option_with(
                                sub,
                                ChangeAlert,
                                "Báo lên máy khi lịch hoặc hạn thay đổi",
                            ))
                            .push(inset(
                                label(
                                    "Lumus chỉ thêm hoặc dời hạn khi bạn xác nhận.",
                                    14,
                                    sub.muted,
                                )
                                .into(),
                            ));
                    }
                    Quiet => {
                        let clock = |start, h: u32| {
                            row![
                                chip_with(sub, "−", false, Clock(start, 23)),
                                label(format!("{h:02}:00"), 16, sub.ink),
                                chip_with(sub, "+", false, Clock(start, 1))
                            ]
                            .align_y(Center)
                            .spacing(6)
                        };
                        body = body
                            .push(inset(
                                row![
                                    label("Từ", 14, sub.muted),
                                    clock(true, prefs.start),
                                    label("đến", 14, sub.muted),
                                    clock(false, prefs.end)
                                ]
                                .spacing(12)
                                .align_y(Center)
                                .into(),
                            ))
                            .push(option_with(
                                sub,
                                Urgent,
                                "Vẫn báo hạn nộp còn ≤ 1 giờ và ca thi còn ≤ 2 giờ",
                            ))
                            .push(inset(
                                label(
                                    "Các thông báo khác chỉ xuất hiện trong Gần đây.",
                                    14,
                                    sub.muted,
                                )
                                .into(),
                            ));
                    }
                    _ => unreachable!(),
                }
                let mut block = container(body).padding([8, 12]).width(Fill);
                if open < 1. {
                    block = block
                        .max_height(
                            open * match group {
                                News => 490.,
                                Lessons => 340.,
                                _ => 240.,
                            },
                        )
                        .clip(true);
                }
                card = card.push(block);
            }
            if group == Quiet {
                let quiet = self.guided(p, 0, p.settings_group(vec![card.into()]));
                if wide {
                    view = view.push(quiet);
                } else {
                    told = told.push(space().height(12)).push(quiet);
                }
            } else {
                sources.push(card.into());
            }
        }
        if wide {
            page.push(row![view, told].spacing(48))
        } else {
            page.push(view).push(told)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preview_switches_tabs_without_losing_custom_settings() {
        let mut app = App::new(true).0;
        let _ = app.update(Msg::Settings);
        let _ = app.update(Msg::Alerts(Tab(true)));
        assert_eq!(app.page, Page::Inbox);
        for a in [
            Expand(2),
            Toggle(Fees),
            Keywords("TOEIC".into()),
            Hour(true, 72),
            Toggle(Enabled),
            Toggle(Enabled),
            Tab(false),
            Tab(true),
        ] {
            let _ = app.update(Msg::Alerts(a));
        }
        assert!(app.alerts.editing && app.alerts.folds[2].value());
        assert!(!app.alerts.prefs.has(Fees));
        assert!(app.alerts.prefs.exam_hours.contains(&72));
        assert_eq!(app.alerts.prefs.keywords, "TOEIC");
        app.show("");
        assert!(!app.alerts.editing);
    }
}
