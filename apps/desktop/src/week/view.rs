use super::*;
use iced::widget::{column, row, tooltip};
use planner::{Block, Kind};

type Face<'a> = Element<'a, Action>;

fn control<'a>(
    p: Colors,
    body: impl Into<Face<'a>>,
    action: Action,
    bg: Color,
) -> button::Button<'a, Action> {
    button(body)
        .padding(0)
        .on_press(action)
        .style(move |_, status| {
            let shade = match status {
                button::Status::Hovered => {
                    if bg == CLEAR {
                        p.soft
                    } else {
                        mix(bg, p.ink, 0.08)
                    }
                }
                button::Status::Pressed => {
                    if bg == CLEAR {
                        p.hover
                    } else {
                        mix(bg, p.ink, 0.16)
                    }
                }
                _ => bg,
            };
            button::Style {
                background: Some(shade.into()),
                border: border::rounded(18),
                text_color: p.ink,
                ..Default::default()
            }
        })
}

fn divider(color: Color) -> Face<'static> {
    container(space())
        .width(Fill)
        .height(1)
        .style(move |_| panel(color, 0))
        .into()
}

impl Desktop {
    pub(super) fn view(&self) -> Face<'_> {
        let p = self.colors;
        let eye = control(
            p,
            centered_icon("eye", 18, p.muted, 32.),
            Action::Eye,
            CLEAR,
        );
        let drag = |body: Face<'static>| {
            mouse_area(body)
                .on_press(Action::Drag)
                .on_move(Action::Move)
                .interaction(mouse::Interaction::Grab)
        };
        let radius = if ROUND { 20 } else { 0 };
        let card = move |_: &Theme| {
            panel(p.paper, radius).border(border::rounded(radius).width(1).color(p.line))
        };
        if self.place.hidden {
            return container(
                column![
                    drag(label("Lịch đang ẩn", 18, p.ink).font(BOLD).into()),
                    eye,
                    self.error
                        .map(|_| label("Chưa lưu được lựa chọn", 13, p.danger))
                ]
                .align_x(Center)
                .spacing(10),
            )
            .center(Fill)
            .style(card)
            .into();
        }
        let title = planner::week_title(self.start()).replace(" đến ", " – ");
        let dom = crate::dom::Dom::new(1, true)
            .pose()
            .svg(64., p.dark(), (0., 8.));
        let heading = self
            .week
            .as_ref()
            .filter(|w| w.connected)
            .map(|w| w.heading.clone())
            .unwrap_or_default();
        let top = row![
            container(label(title, 20, p.ink).font(BOLD)).padding(padding::right(9)),
            control(
                p,
                centered_icon("left", 18, p.ink, 32.),
                Action::Shift(-1),
                p.soft
            ),
            control(
                p,
                centered_icon("right", 18, p.ink, 32.),
                Action::Shift(1),
                p.soft
            ),
            gap(),
            crate::icons::drawing(svg::Handle::from_memory(dom.into_bytes()), 42., None),
            label(heading, 14, p.ink).font(MEDIUM),
            space().width(7),
            eye
        ]
        .spacing(7)
        .align_y(Center)
        .height(42);
        let connect = control(
            p,
            label("Kết nối lịch", 15, p.blue).font(MEDIUM),
            Action::Open(None),
            p.tint,
        )
        .padding([9, 16]);
        let grid: Face<'_> = match &self.week {
            None => container(label("Không đọc được lịch đã lưu", 16, p.danger))
                .center(Fill)
                .into(),
            Some(w) if !w.connected => container(connect).center(Fill).into(),
            Some(w) => {
                let mut grid = Row::new().spacing(7);
                for (i, day) in w.days.iter().enumerate() {
                    grid = grid.push(self.day(w, i, day));
                }
                if w.days.iter().all(Vec::is_empty) {
                    stack![
                        grid,
                        container(label("Tuần này không có lớp", 16, p.muted)).center(Fill)
                    ]
                    .into()
                } else {
                    grid.into()
                }
            }
        };
        let mut body = column![
            drag(top.into()),
            space().height(10),
            container(grid).width(Fill).height(260),
            space().height(18),
            divider(p.line),
            space().height(13),
            self.footer()
        ];
        if let Some(d) = &self.draft {
            body = body.push(space().height(14)).push(self.editor(d));
        }
        let base = container(body)
            .padding(padding::top(16).left(23).right(23))
            .width(Fill)
            .height(Fill)
            .style(card);
        let mut layers = stack![base];
        if let Some(d) = &self.draft
            && let Some(month) = d.month
        {
            let grid = App::month_grid(
                self.now.date(),
                p,
                month,
                d.selected(),
                DateField::Personal,
                Msg::PlannerDay,
            )
            .map(|message| match message {
                Msg::PlannerDay(day) => Action::Pick(day),
                Msg::DatePicker(next) => Action::Calendar(next.map(|(_, month)| month)),
                _ => Action::Calendar(None),
            });
            let popup = container(grid)
                .width(344)
                .padding(5)
                .style(move |_| container::Style {
                    border: border::rounded(16).width(1).color(p.ink.scale_alpha(0.22)),
                    ..panel(p.paper, 16)
                });
            layers = layers
                .push(mouse_area(space().width(Fill).height(Fill)).on_press(Action::Calendar(None)))
                .push(
                    container(widget::opaque(popup))
                        .align_right(Fill)
                        .align_bottom(Fill)
                        .padding(padding::bottom(72).right(23)),
                );
        }
        layers.into()
    }

    fn day(&self, w: &Week, i: usize, blocks: &[Block]) -> Face<'static> {
        let day = self.start() + chrono::Days::new(i as u64);
        let p = self.colors;
        let open = Action::Open(Some(Target::Day(day, None)));
        let now = day == self.now.date();
        let date = container(
            label(day.day().to_string(), 15, if now { p.paper } else { p.ink }).font(BOLD),
        )
        .center(28)
        .style(move |_| panel(if now { p.ink } else { CLEAR }, 14));
        let head = row![
            label(planner::SHORT[i], 13, if now { p.ink } else { p.muted }).font(if now {
                BOLD
            } else {
                FONT
            }),
            date
        ]
        .spacing(5)
        .align_y(Center);
        let mut col = column![control(
            p,
            container(head).center_x(Fill).center_y(34),
            open.clone(),
            CLEAR
        )]
        .width(Fill);
        let full = blocks.len() > 2;
        let mut slots = [None, None];
        if let Some(b) = blocks.first() {
            let first = usize::from(blocks.len() == 1 && b.start.hour() >= 12);
            slots[first] = Some(b);
            if blocks.len() > 1 {
                slots[1] = blocks.get(1);
            }
            // Keep the next appointment visible even on a packed day.
            if full
                && let Some(next) = blocks
                    .iter()
                    .skip(2)
                    .find(|b| w.next.as_ref() == Some(&calendar::key(day, b)))
            {
                slots[1] = Some(next);
            }
        }
        let groups = planner::clusters(blocks);
        for block in slots {
            let height = if full { 94 } else { 106 };
            let next = block.is_some_and(|b| w.next.as_ref() == Some(&calendar::key(day, b)));
            let stroke = container(space())
                .width(Fill)
                .height(2)
                .style(move |_| panel(if next { p.ink } else { CLEAR }, 1));
            col = col.push(container(stroke).padding([0, 8]).center_y(7));
            col = if let Some(b) = block {
                let clash = groups
                    .iter()
                    .any(|g| g.len() > 1 && g.iter().any(|x| std::ptr::eq(*x, b)));
                col.push(self.tile(w, day, b, height, next, clash))
            } else {
                col.push(
                    control(
                        p,
                        container(divider(p.line)).height(height).width(Fill),
                        open.clone(),
                        CLEAR,
                    )
                    .style(move |_, s| button::Style {
                        background: match s {
                            button::Status::Hovered => Some(p.soft.into()),
                            button::Status::Pressed => Some(p.hover.into()),
                            _ => None,
                        },
                        border: border::rounded(10),
                        ..Default::default()
                    }),
                )
            };
        }
        if full {
            col = col.push(control(
                p,
                container(label(format!("+{} buổi", blocks.len() - 2), 13, p.blue).font(MEDIUM))
                    .center_x(Fill)
                    .center_y(24),
                open,
                CLEAR,
            ));
        }
        col.into()
    }
    fn tile(
        &self,
        w: &Week,
        day: NaiveDate,
        b: &Block,
        height: u32,
        next: bool,
        clash: bool,
    ) -> Face<'static> {
        let p = self.colors;
        let index = planner::subject_index(&w.palette, &b.title);
        let exam = b.kind == Kind::Exam;
        let kind = if exam {
            hatch::Kind::Exam
        } else if next {
            hatch::Kind::Next
        } else {
            hatch::Kind::Normal
        };
        let paint = hatch::paint(index, kind, p.dark());
        let ink = paint.text;
        let name = planner::short_name(&b.title);
        let room = if exam {
            exams::room(&b.detail)
        } else {
            b.detail
                .rsplit(", ")
                .next()
                .unwrap_or("")
                .trim_start_matches("phòng ")
                .split(" (")
                .next()
                .unwrap_or("")
        };
        let changed = b.detail.starts_with("Đã đổi phòng");
        let time = b.start.format("%H:%M").to_string();
        let start = if exam { format!("Thi  {time}") } else { time };
        let details = if exam {
            format!("{start}   {}", b.title)
        } else {
            format!("{start} – {}   {}", b.end.format("%H:%M"), b.title)
        };
        let height_small = height < 100 || changed || clash;
        let mut words = column![
            label(start, 13, ink.scale_alpha(0.9)).height(20),
            container(
                label(
                    today::shorten(name, if height_small { 23 } else { 30 }),
                    14,
                    ink
                )
                .font(BOLD)
                .line_height(iced::Pixels(18.))
            )
            .height(Fill)
            .clip(true)
        ];
        if changed || clash {
            words = words.push(
                label(if clash { "Trùng giờ" } else { "Đổi sang" }, 12, ink)
                    .font(MEDIUM)
                    .height(16),
            );
        }
        let words = words.push(
            label(today::shorten(room, 10), 16, ink)
                .font(BOLD)
                .height(21),
        );
        let content = container(words)
            .padding([if height_small { 5 } else { 9 }, 10])
            .width(Fill)
            .height(height);
        let tile = hatch::still(
            content.into(),
            paint,
            hatch::Shape {
                cach: 4.8,
                day: 1.1,
                ..hatch::shape(11., 0.2, 0.9)
            },
        )
        .map(|_| Action::Drop);
        let hit = button(space())
            .padding(0)
            .width(Fill)
            .height(height)
            .on_press(Action::Open(Some(Target::Day(
                day,
                Some(calendar::key(day, b)),
            ))))
            .style(move |_, s| button::Style {
                border: paint.edge(p, 11., false, s),
                ..Default::default()
            });
        tooltip(
            stack![tile, hit],
            label(details, 14, p.paper).font(MEDIUM),
            tooltip::Position::Top,
        )
        .padding(9)
        .gap(6)
        .style(move |_| panel(p.ink, 10))
        .into()
    }

    fn footer(&self) -> Face<'_> {
        let p = self.colors;
        let mut footer = Row::new().spacing(7).height(35).align_y(Center);
        if let Some(e) = self.error {
            footer = footer.push(label(e, 14, p.danger));
        } else if let Some(w) = &self.week
            && let Some(i) = &w.due
        {
            let date = match (i.due.date() - self.now.date()).num_days() {
                0 => "Hôm nay".into(),
                1 => "Ngày mai".into(),
                _ => i.due.format("%d/%m").to_string(),
            };
            let (fill, edge) =
                hatch::tick_colors(p, Some(planner::subject_index(&w.palette, &i.course)));
            let mark = container(space())
                .width(16)
                .height(16)
                .style(move |_| panel(fill, 8).border(border::rounded(8).width(1).color(edge)));
            footer = footer
                .push(mark)
                .push(label(today::shorten(&i.title, 36), 15, p.ink).font(MEDIUM))
                .push(space().width(1))
                .push(label(
                    format!("{date}, {}", i.due.format("%H:%M")),
                    14,
                    p.muted,
                ));
        }
        let action = |symbol, name, act, bg| {
            control(
                p,
                row![
                    icon(symbol, 18, p.blue),
                    label(name, 14, p.blue).font(MEDIUM)
                ]
                .spacing(5)
                .align_y(Center),
                act,
                bg,
            )
            .padding([8, 13])
        };
        footer
            .push(gap())
            .push(action(
                "assistant",
                "Hỏi Lumus",
                Action::Open(Some(Target::Ask)),
                CLEAR,
            ))
            .push(if self.draft.is_some() {
                action("close", "Đóng", Action::Cancel, p.tint).into()
            } else {
                Face::from(
                    mouse_area(action("plus", "Thêm hạn", Action::Add, p.tint))
                        .on_enter(Action::HoverAdd(true))
                        .on_exit(Action::HoverAdd(false)),
                )
            })
            .into()
    }
    fn editor<'a>(&self, d: &'a Draft) -> Face<'a> {
        let p = self.colors;
        let name = text_input("Tên việc", &d.name)
            .id("week-name")
            .size(15)
            .padding(9)
            .on_input(Action::Name)
            .on_submit(Action::Save)
            .style(p.input_style(false));
        let field = |s: &str, layout, width| {
            date_input(
                text_input("", s)
                    .id(if layout == exams::DATE {
                        "week-date"
                    } else {
                        "week-time"
                    })
                    .size(15)
                    .width(width)
                    .padding(9)
                    .style(p.input_style(false))
                    .on_submit(Msg::Personal(personal::Action::Save)),
                s,
                layout,
                |s| Msg::Personal(personal::Action::Date(s)),
            )
            .map(move |m| match m {
                Msg::Personal(personal::Action::Date(s)) => {
                    if layout == exams::DATE {
                        Action::Date(s)
                    } else {
                        Action::Time(s)
                    }
                }
                _ => Action::Save,
            })
        };
        row![
            name,
            field(&d.date, exams::DATE, 126),
            control(
                p,
                centered_icon("today", 18, p.blue, 32.),
                Action::Calendar(Some(date_input::picker_month(
                    d.selected(),
                    self.now.date()
                ))),
                CLEAR
            ),
            field(&d.time, exams::TIME, 80),
            control(
                p,
                label("Lưu", 15, p.on_blue).font(BOLD),
                Action::Save,
                p.blue
            )
            .padding([9, 20])
        ]
        .spacing(8)
        .align_y(Center)
        .into()
    }
}
