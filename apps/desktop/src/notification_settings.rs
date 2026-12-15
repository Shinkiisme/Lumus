use super::*;
use crate::alerts::{
    Flag::{self, *},
    Mode, Preferences, TOPICS,
};
use iced::widget::column;

#[derive(Debug, Clone)]
pub(super) enum Action {
    Tab(bool),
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
    prefs: Preferences,
    folds: [Animation<bool>; 4],
    transitions: std::collections::BTreeMap<Flag, Animation<bool>>,
    error: Option<&'static str>,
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
        match action {
            Tab(editing) => {
                settings.editing = editing;
                self.pins.show = false;
                if !editing && !self.preview {
                    self.notices = reminders::recent();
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

        row![
            label("Thông báo", if self.width < 850. { 22 } else { 28 }, p.ink).font(BOLD),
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
        let chip = |name: &'static str, active: bool, action| {
            p.btn(
                label(name, 14, if active { p.blue } else { p.muted }).font(if active {
                    BOLD
                } else {
                    FONT
                }),
                Msg::Alerts(action),
                if active { p.tint } else { CLEAR },
            )
            .padding([7, 10])
        };
        let track = |f| {
            let k = settings.transitions.get(&f).map_or_else(
                || if prefs.has(f) { 1. } else { 0. },
                |a| a.interpolate(0., 1., self.frame),
            );
            container(
                container(space())
                    .width(16)
                    .height(16)
                    .style(move |_| panel(mix(p.muted, p.paper, k), 8)),
            )
            .width(36)
            .height(20)
            .padding(padding::left(2. + 16. * k).top(2))
            .style(move |_| panel(mix(p.hover, p.blue, k), 10))
        };
        let option = |f, name: &'static str| {
            p.settings_btn(
                row![label(name, 14, p.ink).width(Fill), track(f)]
                    .align_y(Center)
                    .spacing(10),
                Msg::Alerts(Toggle(f)),
            )
            .width(Fill)
            .padding([8, 12])
        };
        let mut view = column![self.inbox_header(p)]
            .spacing(12)
            .width(Fill)
            .max_width(680);
        if let Some(e) = settings.error {
            view = view.push(self.notice(p, e));
        }
        let status = if self.preview {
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
                    track(Enabled)
                ]
                .align_y(Center)
                .spacing(12),
                Msg::Alerts(Toggle(Enabled)),
            )
            .padding([11, 14])
            .width(Fill);
        let mut controls = vec![master.into()];
        if !prefs.has(Enabled) {
            return view.push(p.settings_group(controls)).push(label(
                "Đã tắt thông báo. Các lựa chọn của bạn vẫn được lưu.",
                14,
                p.muted,
            ));
        }
        let mut modes = row![].spacing(4).align_y(Center);
        let mut description = "Bạn đang dùng các lựa chọn riêng.";
        for (mode, name, hint) in [
            (
                Mode::Minimal,
                "Tối giản",
                "Chỉ nhận thông báo về deadline và lịch thi.",
            ),
            (
                Mode::Balanced,
                "Cân bằng",
                "Deadline, lịch thi, tin trường theo chủ đề và diễn đàn môn học.",
            ),
            (
                Mode::Full,
                "Đầy đủ",
                "Tất cả chủ đề tin trường, diễn đàn và nhiều mốc nhắc hạn hơn.",
            ),
        ] {
            let mut sample = prefs.clone();
            sample.preset(mode);
            let active = sample == *prefs;
            if active {
                description = hint;
            }
            modes = modes.push(chip(name, active, Preset(mode)));
        }
        controls.push(
            container(column![modes, label(description, 14, p.muted)].spacing(6))
                .padding([10, 14])
                .into(),
        );
        view = view
            .push(p.settings_group(controls))
            .push(label("Nguồn thông báo", 14, p.muted).font(BOLD));
        let mut sources = Vec::new();
        for (i, (group, name, symbol)) in [
            (Deadline, "Deadline", "draft"),
            (Exams, "Lịch thi", "clock"),
            (News, "Tin trường", "globe"),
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
                            track(Forum)
                        ]
                        .spacing(12)
                        .align_y(Center),
                        Msg::Alerts(Toggle(Forum)),
                    )
                    .width(Fill)
                    .padding([11, 14])
                    .into(),
                );
                view = view.push(p.settings_group(std::mem::take(&mut sources)));
            }
            let open = settings.folds[i].interpolate(0., 1., self.frame);
            let summary = match group {
                News => format!(
                    "{} chủ đề",
                    TOPICS.iter().filter(|(f, _)| prefs.has(*f)).count()
                ),
                Quiet => format!("{:02}:00 – {:02}:00", prefs.start, prefs.end),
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
                            .join(" · ")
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
                        label(
                            if prefs.has(group) {
                                summary
                            } else {
                                "Đã tắt".into()
                            },
                            14,
                            p.muted
                        ),
                        crate::icons::rotated_icon("right", 16, accent, (90. * open).round())
                    ]
                    .align_y(Center)
                    .spacing(12),
                    Msg::Alerts(Expand(i)),
                )
                .width(Fill)
                .padding([12, 14]),
                p.settings_btn(track(group), Msg::Alerts(Toggle(group)))
                    .padding([11, 14])
            ]
            .align_y(Center);
            let mut card = column![head];
            if open > 0. {
                let mut body = column![line(p.line)].spacing(4);
                if !prefs.has(group) {
                    body = body.push(label(
                        "Nhóm đang tắt. Bật công tắc bên trên để nhận thông báo.",
                        14,
                        p.muted,
                    ));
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
                            body = body.push(option(f, title));
                        }
                        if prefs.has(opts[2].0) {
                            let mut times = row![label("Nhắc trước", 14, p.muted)]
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
                                let on = if exam {
                                    &prefs.exam_hours
                                } else {
                                    &prefs.task_hours
                                };
                                times = times.push(chip(title, on.contains(&h), Hour(exam, h)));
                            }
                            body = body.push(times);
                        }
                    }
                    News => {
                        let all = prefs.has(AllStudents);
                        let scope = |name, on| {
                            chip(name, on, Toggle(AllStudents))
                                .on_press_maybe((!on).then_some(Msg::Alerts(Toggle(AllStudents))))
                        };
                        body = body.push(
                            row![scope("Dành cho bạn", !all), scope("Tất cả", all)].spacing(4),
                        );
                        for (f, title) in TOPICS {
                            body = body.push(option(f, title));
                        }
                        body = body
                            .push(label(
                                "Ưu tiên từ khoá ngoài bộ lọc · Ngăn cách bằng dấu phẩy",
                                14,
                                p.muted,
                            ))
                            .push(
                                text_input("Học bổng, TOEIC, đăng ký học phần", &prefs.keywords)
                                    .size(14)
                                    .padding(10)
                                    .on_input(|s| Msg::Alerts(Keywords(s))),
                            );
                    }
                    Quiet => {
                        let clock = |start, h: u32| {
                            row![
                                chip("−", false, Clock(start, 23)),
                                label(format!("{h:02}:00"), 16, p.ink),
                                chip("+", false, Clock(start, 1))
                            ]
                            .align_y(Center)
                            .spacing(6)
                        };
                        body = body
                            .push(
                                row![
                                    label("Từ", 14, p.muted),
                                    clock(true, prefs.start),
                                    label("đến", 14, p.muted),
                                    clock(false, prefs.end)
                                ]
                                .spacing(12)
                                .align_y(Center),
                            )
                            .push(option(
                                Urgent,
                                "Vẫn báo hạn nộp còn ≤ 1 giờ và ca thi còn ≤ 2 giờ",
                            ))
                            .push(label(
                                "Các thông báo khác chỉ xuất hiện trong Gần đây.",
                                14,
                                p.muted,
                            ));
                    }
                    _ => unreachable!(),
                }
                let mut block = container(body).padding([8, 12]).width(Fill);
                if open < 1. {
                    block = block
                        .max_height(open * if group == News { 420. } else { 190. })
                        .clip(true);
                }
                card = card.push(block);
            }
            if group == Quiet {
                view = view.push(p.settings_group(vec![card.into()]));
            } else {
                sources.push(card.into());
            }
        }
        view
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
