use super::*;
use iced::widget::{column, row, tooltip};
use planner::{Block, Kind};

type Face<'a> = Element<'a, Action>;

const SIDE: f32 = 12.;
const GAP: f32 = 4.;
const HEAD: f32 = 28.;
const CELL: f32 = 66.;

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

/// What `body` is, for the pointer resting on it.
fn tip<'a>(p: Colors, body: impl Into<Face<'a>>, words: String) -> Face<'a> {
    let words = label(words, 13, p.paper).font(MEDIUM);
    tooltip(
        body,
        container(words).max_width(WIDTH - 60),
        tooltip::Position::Top,
    )
    .padding(8)
    .gap(5)
    .style(move |_| panel(p.ink, 10))
    .into()
}

/// How long bold words are on one line, at the size `planner::BRIEF`.
fn wide(words: &str) -> f32 {
    use iced::advanced::text::{Paragraph as _, Renderer, Text};
    <iced::Renderer as Renderer>::Paragraph::with_text(Text {
        content: words,
        bounds: Size::INFINITE,
        size: iced::Pixels(planner::BRIEF as f32),
        line_height: text::LineHeight::default(),
        font: BOLD,
        align_x: text::Alignment::Left,
        align_y: iced::alignment::Vertical::Top,
        shaping: text::Shaping::Advanced,
        wrapping: text::Wrapping::None,
    })
    .min_width()
}

impl Desktop {
    pub(super) fn view<'a>(&'a self) -> Face<'a> {
        let p = self.colors;
        let eye = || {
            control(
                p,
                centered_icon("eye", 18, p.muted, 32.),
                Action::Eye,
                CLEAR,
            )
        };
        let drag = |body: Face<'a>| {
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
                    drag(label("Lịch đang ẩn", 15, p.ink).font(BOLD).into()),
                    eye(),
                    self.error
                        .map(|_| label("Chưa lưu được lựa chọn", 13, p.danger))
                ]
                .align_x(Center)
                .spacing(2),
            )
            .center(Fill)
            .style(card)
            .into();
        }
        let connect = control(
            p,
            label("Kết nối lịch", 14, p.blue).font(MEDIUM),
            Action::Open(None),
            p.tint,
        )
        .padding([9, 16]);
        let grid: Face<'_> = match &self.week {
            None => container(label("Không đọc được lịch đã lưu", 14, p.danger))
                .center(Fill)
                .into(),
            Some(w) if !w.connected => container(connect).center(Fill).into(),
            Some(w) => {
                let mut grid = Row::new().spacing(GAP);
                for (i, day) in w.days.iter().enumerate() {
                    grid = grid.push(self.day(w, i, day));
                }
                if w.days.iter().all(Vec::is_empty) {
                    stack![
                        grid,
                        container(label("Tuần này không có lớp", 14, p.muted)).center(Fill)
                    ]
                    .into()
                } else {
                    grid.into()
                }
            }
        };
        let hide = self.over.then(|| tip(p, eye(), "Ẩn lịch".into()));
        let mut body = column![
            container(grid).width(Fill).height(HEAD + 2. * CELL + GAP),
            space().height(5),
            drag(self.footer(hide))
        ];
        if let Some(d) = &self.draft {
            body = body.push(space().height(6)).push(self.editor(d));
        }
        let base = container(body)
            .padding(padding::horizontal(SIDE).top(9))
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
                        .padding(padding::bottom(56).right(SIDE)),
                );
        }
        mouse_area(layers)
            .on_enter(Action::Over(true))
            .on_exit(Action::Over(false))
            .into()
    }

    fn day(&self, w: &Week, i: usize, blocks: &[Block]) -> Face<'static> {
        let day = self.start() + chrono::Days::new(i as u64);
        let p = self.colors;
        let open = Action::Open(Some(Target(day, None)));
        let now = day == self.now.date();
        let date = container(
            label(day.day().to_string(), 14, if now { p.paper } else { p.ink }).font(BOLD),
        )
        .center(24)
        .style(move |_| panel(if now { p.ink } else { CLEAR }, 12));
        let head = row![
            label(planner::SHORT[i], 12, if now { p.ink } else { p.muted }).font(if now {
                BOLD
            } else {
                FONT
            }),
            date
        ]
        .spacing(3)
        .align_y(Center);
        let mut col = column![control(
            p,
            container(head).center_x(Fill).center_y(HEAD),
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
        for (at, block) in slots.into_iter().enumerate() {
            let height = if full { 58. } else { CELL };
            if at == 1 {
                col = col.push(space().height(GAP));
            }
            let next = block.is_some_and(|b| w.next.as_ref() == Some(&calendar::key(day, b)));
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
                        border: border::rounded(9),
                        ..Default::default()
                    }),
                )
            };
        }
        if full {
            col = col.push(space().height(2)).push(control(
                p,
                container(label(format!("+{} buổi", blocks.len() - 2), 11, p.blue).font(MEDIUM))
                    .center_x(Fill)
                    .center_y(14),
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
        height: f32,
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
        // What a cell has inside its edges.
        let inside = (WIDTH as f32 - 2. * SIDE - 6. * GAP) / 7. - 11.;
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
        let mut details = if exam {
            format!("{start}   {}", b.title)
        } else {
            format!("{start} – {}   {}", b.end.format("%H:%M"), b.title)
        };
        if !room.is_empty() {
            details = format!("{details}, {room}");
        }
        let flag = changed || clash;
        let (name, size) = planner::brief(&b.title, inside, if flag { 1 } else { 2 }, wide);
        let small = |s, size: u32, height| {
            label(s, size, ink)
                .line_height(text::LineHeight::Absolute(height))
                .wrapping(text::Wrapping::None)
        };
        let big = planner::largest(wide(room), inside, 10..=13) as f32;
        let words = column![
            small(start, 11, 13.into()).color(ink.scale_alpha(0.9)),
            small(name, size, 13.into())
                .font(BOLD)
                .wrapping(text::Wrapping::Word),
            flag.then(|| {
                small(
                    if clash { "Trùng giờ" } else { "Đổi sang" }.into(),
                    10,
                    13.into(),
                )
                .font(MEDIUM)
            }),
            space().height(Fill),
            container(fitted(room, big, 15. / big, BOLD, ink)).height(15)
        ];
        let content = container(words)
            .padding(
                padding::vertical(if height < CELL { 1 } else { 5 })
                    .left(7)
                    .right(4),
            )
            .width(Fill)
            .height(height);
        let tile = hatch::still(
            content.into(),
            paint,
            hatch::Shape {
                cach: 4.,
                day: 1.1,
                ..hatch::shape(10., 0.2, 0.9)
            },
        )
        .map(|_| Action::Drop);
        let hit = button(space())
            .padding(0)
            .width(Fill)
            .height(height)
            .on_press(Action::Open(Some(Target(day, Some(calendar::key(day, b))))))
            .style(move |_, s| button::Style {
                border: paint.edge(p, 10., false, s),
                ..Default::default()
            });
        tip(p, stack![tile, hit], details)
    }

    fn footer<'a>(&'a self, hide: Option<Face<'a>>) -> Face<'a> {
        let p = self.colors;
        let mut footer = Row::new().spacing(7).height(36).align_y(Center);
        if let Some(e) = self.error {
            footer = footer.push(label(e, 13, p.danger));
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
                .width(14)
                .height(14)
                .style(move |_| panel(fill, 7).border(border::rounded(7).width(1).color(edge)));
            footer = footer
                .push(mark)
                .push(label(today::shorten(&i.title, 26), 14, p.ink).font(MEDIUM))
                .push(label(
                    format!("{date}, {}", i.due.format("%H:%M")),
                    13,
                    p.muted,
                ));
        } else if let Some(w) = self.week.as_ref().filter(|w| w.connected) {
            footer = footer.push(label(w.heading.clone(), 14, p.ink).font(MEDIUM));
        }
        let round = |symbol, act| control(p, centered_icon(symbol, 18, p.blue, 32.), act, p.tint);
        footer
            .push(gap())
            .push(hide)
            .push(if self.draft.is_some() {
                tip(p, round("close", Action::Cancel), "Đóng".into())
            } else {
                let add = mouse_area(round("plus", Action::Add))
                    .on_enter(Action::HoverAdd(true))
                    .on_exit(Action::HoverAdd(false));
                tip(p, add, "Thêm hạn".into())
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
        let when = row![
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
            gap(),
            control(
                p,
                label("Lưu", 15, p.on_blue).font(BOLD),
                Action::Save,
                p.blue
            )
            .padding([9, 20])
        ]
        .spacing(8)
        .align_y(Center);
        column![name, when].spacing(6).into()
    }
}
