// The Deadline page: the list by day or by subject, and beside it the chosen work.
use super::today::{add_button, heading, shorten};
use super::*;
use iced::widget::{column, row};

// Which work the detail shows: what was picked while it is still listed, otherwise the
// nearest one still ahead.
pub(super) fn chosen(
    keys: &[((Site, u64), bool)],
    picked: Option<(Site, u64)>,
) -> Option<(Site, u64)> {
    match picked {
        Some(key) if keys.iter().any(|k| k.0 == key) => Some(key),
        _ => keys
            .iter()
            .find(|k| k.1)
            .or_else(|| keys.first())
            .map(|k| k.0),
    }
}

// Only Courses says whether an assignment is handed in alone or as a group.
pub(super) fn hand_in(i: &Item) -> Option<&'static str> {
    (i.assignment() && i.site != agenda::CLASSROOM && i.site != agenda::PERSONAL).then_some(
        if i.team {
            "nộp nhóm"
        } else {
            "nộp cá nhân"
        },
    )
}

// "21:00 hôm nay, còn 8 giờ".
pub(super) fn due_line(i: &Item, now: NaiveDateTime) -> String {
    let time = i.due.format("%H:%M");
    let days = (i.due.date() - now.date()).num_days();
    let when = match days {
        0 => format!("{time} hôm nay"),
        1 => format!("{time} ngày mai"),
        _ => format!(
            "{} {} lúc {time}",
            weekday(i.due.date()),
            i.due.format("%d/%m")
        ),
    };
    let left = today::today_remaining(i, now);
    if i.status == Status::Submitted {
        when
    } else if i.due <= now {
        format!("{when}, đã quá hạn")
    } else {
        let mut left = left.chars();
        let left = left
            .next()
            .map(|c| c.to_lowercase().chain(left).collect::<String>())
            .unwrap_or_default();
        format!("{when}, {left}")
    }
}

impl App {
    pub(super) fn split(&self) -> bool {
        !self.narrow()
            && self.page == Page::Agenda
            && self.section == ASSIGNMENTS
            && (self.preview || self.ready())
    }
    // Open work under the current search, day and status filter, in the order shown.
    pub(super) fn due_order(&self) -> Vec<&Item> {
        let query = self.assignment_query();
        let mut rows: Vec<&Item> = self
            .items
            .iter()
            .filter(|i| self.day.is_none_or(|d| i.due.date() == d) && self.matches(i, &query))
            .filter(|i| match self.filter {
                Some(status) => self.display_status(i) == status,
                None => self.display_status(i) != Status::Submitted,
            })
            .collect();
        if self.group == Group::Course {
            group_courses(&mut rows);
        }
        rows
    }
    pub(super) fn selected_key(&self) -> Option<(Site, u64)> {
        let keys: Vec<_> = self
            .due_order()
            .into_iter()
            .map(|i| (i.key(), i.due > self.now))
            .collect();
        chosen(&keys, self.picked)
    }
    // Arrow keys: the neighbour in the list, scrolled into view.
    pub(super) fn move_selection(&mut self, step: isize) -> Task<Msg> {
        let now = self.selected_key();
        let rows = self.due_order();
        if rows.is_empty() {
            return Task::none();
        }
        let last = rows.len() - 1;
        let next = match rows.iter().position(|i| Some(i.key()) == now) {
            Some(n) => n.saturating_add_signed(step).min(last),
            None => 0,
        };
        let key = rows[next].key();
        let cursor = rows[next].cursor();
        self.picked = Some(key);
        self.through = self.through.max(Some(cursor));
        Task::batch([
            self.check_page(),
            widget::operation::snap_to(
                "book",
                widget::operation::RelativeOffset {
                    x: 0.,
                    y: next as f32 / last.max(1) as f32,
                },
            ),
        ])
    }
    // Enter: hand in the chosen work, or open where it is done.
    pub(super) fn activate_selection(&mut self) -> Task<Msg> {
        let Some(i) = self
            .selected_key()
            .and_then(|key| self.items.iter().find(|i| i.key() == key))
        else {
            return Task::none();
        };
        if i.status == Status::Submitted {
            return Task::none();
        }
        if i.assignment() {
            let key = i.key();
            self.update(Msg::Submit(submission_ui::Action::Start(key)))
        } else if i.page.is_empty() {
            Task::none()
        } else {
            let page = i.page.clone();
            self.update(Msg::Open(page))
        }
    }

    // The width of the list's rows, without the 12 they reach past the text on each side.
    fn list_width(&self) -> f32 {
        let width = (self.width - 2. * self.gutter()).min(BODY_MAX);
        if self.split() {
            (width * 0.45).round()
        } else {
            width
        }
    }
    pub(super) fn due_split<'a>(&'a self, p: Colors, t: f32) -> El<'a> {
        let rows = self.due_order();
        let cursor = rows
            .iter()
            .any(|i| !self.loaded(i))
            .then_some(self.through)
            .flatten();
        let list = scroll_with_fade(
            p.paper,
            32.,
            container(self.work_list(p, self.due_list(p, t)))
                .padding(iced::Padding::ZERO.top(16.).bottom(32.)),
        )
        .id("book")
        .width(Fill)
        .height(Fill)
        .on_scroll(move |v| {
            Msg::Scroll(
                cursor,
                v.absolute_offset().y,
                v.absolute_offset_reversed().y,
            )
        });
        let key = self.selected_key();
        let detail: El<'a> = match self.items.iter().find(|i| Some(i.key()) == key) {
            Some(i) => vertical_scroll(
                p,
                container(self.due_detail(p, i)).padding(iced::Padding::ZERO.top(16.).bottom(32.)),
            )
            .id("side")
            .width(Fill)
            .height(Fill)
            .into(),
            None => space().width(Fill).into(),
        };
        let side = self.gutter();
        container(
            row![
                container(list).width(self.list_width() + 24.).height(Fill),
                detail
            ]
            .spacing(44)
            .height(Fill),
        )
        .max_width(BODY_MAX + 2. * side)
        .padding(iced::Padding::ZERO.left(side - 12.).right(side))
        .center_x(Fill)
        .into()
    }

    // The header, filter and rows; the narrow page shows only this.
    pub(super) fn due_list<'a>(&'a self, p: Colors, t: f32) -> Column<'a, Msg> {
        let rows = self.due_order();
        let q = p.entrance(stage(t, 0));
        let width = self.list_width();
        let filter = control(centered_icon("filter", 18, p.ink, 34.))
            .padding(0)
            .on_press(Msg::FilterMenu)
            .style(move |_, _| button::Style {
                background: Some(p.soft.into()),
                border: border::rounded(17),
                ..Default::default()
            });
        let filter = hatch::focusable(p, p.tip(filter, "Lọc"), Msg::FilterMenu, 17.);
        // What is narrowing the list, each named in blue with a way to clear it.
        let chip = |words: String, msg: Msg| {
            p.btn(
                row![sized(words, 14.5, p.blue), icon("close", 11, p.blue)]
                    .spacing(6)
                    .align_y(Center),
                msg,
                CLEAR,
            )
            .padding([4, 6])
        };
        let mut tools = row![].spacing(6).align_y(Center);
        if let Some(status) = self.filter {
            tools = tools.push(chip(self.status_name(status).into(), Msg::ClearFilter));
        }
        if let Some(day) = self.day {
            tools = tools.push(chip(format!("Ngày {}", day.format("%d/%m")), Msg::Reset));
        }
        if !self.query.trim().is_empty() {
            tools = tools.push(chip(
                format!("“{}”", shorten(&self.query, 16)),
                Msg::Search(String::new()),
            ));
        }
        let mut tools = Some(tools.push(filter).push(add_button(q, false)).into());
        let mut page = Column::new().width(Fill).push(self.after_report(p));
        if !self.preview && (self.busy || self.classroom.busy()) {
            page = page.push(container(sized("Đang cập nhật", 14.5, p.muted)).padding([0, 12]));
        }
        if self.personal_error {
            page = page
                .push(space().height(8))
                .push(self.notice(p, "Không đọc được việc cá nhân đã lưu trên máy."));
        }
        let connect = rows.is_empty()
            && self.synced.is_none()
            && !self.classroom.connected()
            && (self.error.is_none() || self.busy)
            && SITES.iter().any(|&site| self.waiting(site));
        if !connect && !self.classroom.connected() && SITES.into_iter().any(|s| self.waiting(s)) {
            page = page.push(space().height(8)).push(
                container(
                    Row::with_children(self.connect_buttons(p))
                        .spacing(8)
                        .wrap(),
                )
                .padding([0, 12]),
            );
        }
        if rows.is_empty() {
            page = page.push(heading(q, "Deadline".into(), tools.take()));
            let alpha = p.entrance(self.row_alpha(t, 0));
            let state = if self.filter.is_some() {
                self.state_block(
                    alpha,
                    "search",
                    "Không có bài phù hợp bộ lọc",
                    None,
                    Some(row![p.btn(
                        label("Đặt lại bộ lọc", 14, p.blue).font(BOLD),
                        Msg::ClearFilter,
                        p.next,
                    )]),
                )
            } else {
                self.assignment_state(alpha, connect, !self.query.trim().is_empty())
            };
            page = page
                .push(space().height(20))
                .push(container(state).padding([0, 12]));
        } else {
            if let Some(message) = self.error.as_deref() {
                page = page.push(space().height(8)).push(self.notice(p, message));
            }
            let selected = self.split().then(|| self.selected_key()).flatten();
            let shown = rows.partition_point(|i| self.loaded(i));
            // Course order is not deadline order, so course mode loads everything.
            let shown = if self.group == Group::Course {
                rows.len()
            } else {
                shown
            };
            for (idx, i) in rows.iter().take(shown).enumerate() {
                let mut alpha = self.row_alpha(t, idx);
                if matches!(&self.change, Some(Change::Sites(sites)) if sites.contains(&i.site)) {
                    alpha = alpha.min(self.changed_alpha());
                }
                let p = p.fade(alpha);
                let same = |other: &Item| {
                    if self.group == Group::Course {
                        course_key(i) == course_key(other)
                    } else {
                        other.due.date() == i.due.date()
                    }
                };
                if idx == 0 || !same(rows[idx - 1]) {
                    let day = i.due.date();
                    let name = if self.group == Group::Course {
                        let name = if i.course.is_empty() {
                            i.site.name
                        } else {
                            planner::short_name(&i.course)
                        };
                        shorten(name, 34)
                    } else {
                        match (day - self.now.date()).num_days() {
                            0 => "Hôm nay".to_owned(),
                            1 => "Ngày mai".to_owned(),
                            _ if day.year() == self.now.year()
                                || (day - self.now.date()).num_days().abs() < 31 =>
                            {
                                format!("{}, {} tháng {}", weekday(day), day.day(), day.month())
                            }
                            _ => day.format("%d/%m/%Y").to_string(),
                        }
                    };
                    if idx > 0 {
                        page = page.push(space().height(12));
                    }
                    page = page.push(heading(p, name, tools.take()));
                    if idx == 0 {
                        page = page.push(space().height(4));
                    }
                }
                let msg = if self.split() {
                    Msg::Select(Some(i.key()))
                } else {
                    Msg::Detail(i.key())
                };
                page = page.push(self.work_row(p, i, 60., selected == Some(i.key()), msg, width));
            }
        }
        // Finished work, folded at the end.
        if self.filter.is_none() {
            let done: Vec<&Item> = self
                .items
                .iter()
                .filter(|i| {
                    self.display_status(i) == Status::Submitted
                        && self.day.is_none_or(|d| i.due.date() == d)
                        && self.matches(i, &self.assignment_query())
                })
                .collect();
            if !done.is_empty() {
                page = page
                    .push(space().height(16))
                    .push(self.done_toggle(p, done.len()));
                if self.show_done {
                    for i in done {
                        page = page.push(completed_task(p, i, true, self.classroom.status(i)));
                    }
                }
            }
        }
        page
    }

    pub(super) fn done_toggle(&self, p: Colors, count: usize) -> El<'static> {
        let arrow =
            crate::icons::rotated_icon("right", 13, p.muted, if self.show_done { 90. } else { 0. });
        p.btn(
            row![
                label(format!("Đã xong {count}"), 14, p.muted).font(BOLD),
                arrow
            ]
            .spacing(6)
            .align_y(Center),
            Msg::ShowDone,
            CLEAR,
        )
        .padding([6, 12])
        .into()
    }

    fn status_name(&self, status: Status) -> &'static str {
        match status {
            Status::Open if self.items.iter().any(|i| i.site == agenda::PERSONAL) => "Cần làm",
            Status::Open => "Chưa nộp",
            Status::Draft => "Bản nháp",
            Status::Submitted => "Đã xong",
            _ => "Cần kiểm tra",
        }
    }

    // The filter opens over the list, so nothing under it moves; a click outside closes it.
    pub(super) fn filter_layer(&self, p: Colors) -> Option<El<'_>> {
        if !(self.filter_open && self.section == ASSIGNMENTS && self.page == Page::Agenda) {
            return None;
        }
        const WIDTH: f32 = 232.;
        // Under the filter button, left of the plus.
        let left = if self.split() {
            self.gutter() + self.list_width() - WIDTH - 40.
        } else {
            self.width - WIDTH - self.gutter()
        };
        let outside =
            widget::mouse_area(space().width(Fill).height(Fill)).on_press(Msg::FilterMenu);
        let menu = container(self.filter_menu(p))
            .padding(6)
            .width(WIDTH)
            .style(move |_| {
                panel(p.raised_panel(), 14)
                    .border(border::rounded(14).width(1).color(p.rule.scale_alpha(0.5)))
            });
        Some(
            stack![
                outside,
                container(widget::opaque(menu))
                    .padding(padding::top(shell::BAR + 56.).left(left.max(0.)))
            ]
            .into(),
        )
    }

    fn filter_menu(&self, p: Colors) -> El<'_> {
        let query = self.assignment_query();
        let found: Vec<_> = self
            .items
            .iter()
            .filter(|i| self.day.is_none_or(|d| i.due.date() == d) && self.matches(i, &query))
            .collect();
        let choice = |words: &'static str, kept: &[&Item], on: bool, msg: Msg| {
            // One circle for each course, the soonest first.
            let mut circles = Vec::new();
            for i in kept {
                let circle = hatch::tick_colors(p, self.circle_course(i));
                if circles.len() < 5 && !circles.contains(&circle) {
                    circles.push(circle);
                }
            }
            controls::row_of_flow(
                p.settings_btn(
                    row![
                        container(on.then(|| icon("tick", 14, p.blue))).width(14),
                        label(words, 14, p.ink).width(Fill),
                        (!kept.is_empty()).then(|| controls::fan(circles, 200.))
                    ]
                    .spacing(8)
                    .align_y(Center),
                    msg,
                )
                .padding([8, 8])
                .width(Fill),
            )
        };
        let mut list = Column::new();
        for status in [
            Status::Open,
            Status::Draft,
            Status::Submitted,
            Status::Unknown,
        ] {
            let mut kept: Vec<&Item> = found
                .iter()
                .copied()
                .filter(|i| self.display_status(i) == status)
                .collect();
            kept.sort_by_key(|i| i.due);
            let on = self.filter == Some(status);
            if !kept.is_empty() || on {
                list = list.push(choice(
                    self.status_name(status),
                    &kept,
                    on,
                    Msg::Filter(status),
                ));
            }
        }
        let by_course = self.group == Group::Course;
        list = list
            .push(container(line(p.line)).padding([4, 0]))
            .push(choice(
                "Nhóm theo môn",
                &[],
                by_course,
                Msg::Group(if by_course {
                    Group::Date
                } else {
                    Group::Course
                }),
            ));
        p.flow(list)
    }

    // The course block at the head of a piece of work: course, title, and when it is due.
    fn due_head<'a>(&'a self, p: Colors, i: &'a Item) -> El<'a> {
        let course = (!i.course.is_empty()).then(|| planner::short_name(&i.course));
        // Work of no course has no block to wear.
        let paint = (i.site != agenda::PERSONAL || course.is_some())
            .then(|| self.course_paint(p, &i.course, hatch::Kind::Normal));
        let ink = paint.map_or(p.ink, |paint| paint.text);
        let name = course.unwrap_or(if i.site == agenda::PERSONAL {
            "Việc riêng"
        } else {
            i.site.name
        });
        let line = due_line(i, self.now);
        let (when, left) = line.split_once(", ").unwrap_or((&line, ""));
        let when = match i.real {
            Some(_) => format!("Mốc của bạn: {when}"),
            None => when.to_owned(),
        };
        let real = i.real.map(|real| {
            let words = format!("Hạn thật: {}", real.format("%H:%M %d/%m"));
            sized(words, 15.5, ink)
        });
        let mut due = vec![widget::span(when).font(BOLD)];
        if !left.is_empty() {
            due.push(widget::span(format!(", {left}")));
        }
        let due: widget::text::Rich<'_, (), Msg> = widget::rich_text(due).size(17).color(ink);
        let content = column![
            sized(name.to_owned(), 15.5, ink.scale_alpha(hatch::QUIET)),
            space().height(4),
            container(
                sized(shorten(&i.title, 66), 25., ink)
                    .font(BOLD)
                    .line_height(text::LineHeight::Relative(1.24))
            )
            .max_width(284),
            space().height(Fill),
            due,
            real,
        ]
        .padding(iced::Padding {
            top: 22.,
            right: 26.,
            bottom: 20.,
            left: 26.,
        })
        .width(Fill)
        .height(190);
        match paint {
            Some(paint) => hatch::block(content, paint, hatch::shape(22., 0.5, 0.82)),
            None => container(content).style(move |_| panel(p.soft, 22)).into(),
        }
    }

    pub(super) fn due_detail<'a>(&'a self, p: Colors, i: &'a Item) -> Column<'a, Msg> {
        let mut about = vec![];
        if !i.course.is_empty() && i.site != agenda::PERSONAL {
            about.push(i.site.name.to_owned());
        }
        if let Some(how) = hand_in(i) {
            about.push(how.to_owned());
        }
        about.push(
            self.classroom
                .status(i)
                .unwrap_or(task_label(i).1)
                .to_lowercase(),
        );
        if let Some(note) = night_note(i.due) {
            about.push(note.to_lowercase());
        }
        let mut about = about.join(", ");
        if let Some(first) = about.chars().next() {
            about.replace_range(..first.len_utf8(), &first.to_uppercase().to_string());
        }
        let mut body = column![self.due_head(p, i), space().height(26)];
        if i.description.is_empty() {
            body = body.push(sized("Không có mô tả.", 15., p.muted));
        } else {
            body = body.push(self.copyable(p, &i.description));
        }
        if !i.links.is_empty() {
            body = body.push(space().height(20));
            for (name, url) in &i.links {
                // Others write these names, so say where each one really goes.
                let host = reqwest::Url::parse(url)
                    .ok()
                    .and_then(|u| u.host_str().map(String::from))
                    .unwrap_or_default();
                let content = row![
                    icon("file", 20, p.blue),
                    sized(agenda::link_title(name, url), 16., p.ink)
                        .font(MEDIUM)
                        .width(Fill),
                    sized(host, 14., p.muted)
                ]
                .spacing(11)
                .align_y(Center);
                body = body
                    .push(
                        control(content)
                            .width(Fill)
                            .padding([14, 16])
                            .on_press(Msg::Open(url.clone()))
                            .style(move |_, status| button::Style {
                                background: Some(
                                    if matches!(
                                        status,
                                        button::Status::Hovered | button::Status::Pressed
                                    ) {
                                        p.line
                                    } else {
                                        p.soft
                                    }
                                    .into(),
                                ),
                                text_color: p.ink,
                                border: border::rounded(14),
                                ..Default::default()
                            }),
                    )
                    .push(space().height(8));
            }
        }
        body = body
            .push(space().height(if i.links.is_empty() { 26 } else { 18 }))
            .push(self.work_actions(p, i));
        body = body
            .push(space().height(8))
            .push(sized(about, 14.5, p.muted));
        if i.site != agenda::PERSONAL {
            let key = i.completion_key();
            if i.status != Status::Submitted {
                let words = if self.marks.get(&key).is_some_and(|m| m.due.is_some()) {
                    "Sửa mốc của bạn"
                } else {
                    "Đặt mốc của bạn"
                };
                body = body
                    .push(space().height(8))
                    .push(row![self.edit_button(p, words, key)]);
            }
        }
        body
    }

    // The one filled action of a piece of work, one quiet one beside it, and the rest behind ⋯.
    fn work_actions(&self, p: Colors, i: &Item) -> El<'static> {
        let done = i.status == Status::Submitted;
        let site = if i.site == agenda::CLASSROOM {
            "Mở trên Classroom"
        } else {
            "Mở trên Courses"
        };
        let ready = self.submission.is_none();
        let mut primary: Option<(&'static str, Option<Msg>)> = None;
        let mut second: Option<(&'static str, Msg)> = None;
        let mut rest: Vec<(&'static str, Msg)> = vec![];
        if i.site == agenda::PERSONAL {
            let edit = Msg::Personal(personal::Action::Edit(i.id));
            if done {
                primary = Some(("Chỉnh sửa", Some(edit)));
            } else {
                primary = Some(("Đã xong", Some(Msg::FinishTask(i.id, true))));
                second = Some(("Chỉnh sửa", edit));
            }
            let page = if i.page.is_empty() {
                agenda::browser_url(&i.description).unwrap_or_default()
            } else {
                i.page.clone()
            };
            if !page.is_empty() {
                let link = ("Mở liên kết", Msg::Open(page));
                if second.is_none() {
                    second = Some(link);
                } else {
                    rest.push(link);
                }
            }
        } else if i.assignment() && !done {
            primary = Some((
                if ready { "Nộp bài" } else { "Đang mở…" },
                ready.then(|| Msg::Submit(submission_ui::Action::Start(i.key()))),
            ));
            if !i.page.is_empty() {
                second = Some((site, Msg::Open(i.page.clone())));
            }
        } else if !i.page.is_empty() {
            primary = Some((site, Some(Msg::Open(i.page.clone()))));
        }
        if !done && i.site != agenda::PERSONAL {
            rest.push((
                "Đánh dấu đã nộp trong Lumus",
                Msg::Complete(i.completion_key(), true),
            ));
        }
        let pill = |name: &'static str, filled: bool, msg: Option<Msg>| {
            control(
                container(
                    sized(name, 15.5, if filled { p.on_blue } else { p.ink })
                        .font(BOLD)
                        .wrapping(text::Wrapping::None),
                )
                .center_y(46),
            )
            .padding([0, 23])
            .on_press_maybe(msg)
            .style(move |_, status| {
                let over = matches!(status, button::Status::Hovered | button::Status::Pressed);
                button::Style {
                    background: Some(
                        match (filled, over) {
                            (true, over) => mix(p.blue, p.ink, if over { 0.15 } else { 0. }),
                            (false, true) => p.line,
                            (false, false) => p.soft,
                        }
                        .into(),
                    ),
                    text_color: p.ink,
                    border: border::rounded(23),
                    ..Default::default()
                }
            })
        };
        let mut actions = Row::new().spacing(10).align_y(Center);
        if let Some((name, msg)) = primary {
            actions = actions.push(pill(name, true, msg));
        }
        if let Some((name, msg)) = second {
            actions = actions.push(pill(name, false, Some(msg)));
        }
        let open = self.detail_menu;
        if !rest.is_empty() {
            let more = control(centered_icon("more", 20, p.ink, 46.))
                .padding(0)
                .on_press(Msg::DetailMenu)
                .style(move |_, _| button::Style {
                    background: Some(if open { p.line } else { p.soft }.into()),
                    border: border::rounded(23),
                    ..Default::default()
                });
            actions = actions.push(hatch::focusable(
                p,
                p.tip(more, "Thao tác khác"),
                Msg::DetailMenu,
                23.,
            ));
        }
        let mut block = column![actions.wrap()].spacing(8);
        if open && !rest.is_empty() {
            let mut menu = column![];
            for (name, msg) in rest {
                menu = menu.push(
                    p.btn(sized(name, 15., p.ink), msg, CLEAR)
                        .width(Fill)
                        .padding([8, 12]),
                );
            }
            block = block.push(
                container(menu)
                    .padding(6)
                    .width(320)
                    .style(move |_| panel(p.soft, 14)),
            );
        }
        block.into()
    }
}

// A row on the page itself: no box until hovered or chosen.
pub(super) fn flat_row<'a>(
    p: Colors,
    content: impl Into<El<'a>>,
    msg: Msg,
    selected: bool,
) -> Control<'a> {
    control(content)
        .width(Fill)
        .on_press(msg)
        .style(move |_, status| button::Style {
            background: if selected {
                Some(p.tint.into())
            } else {
                matches!(status, button::Status::Hovered | button::Status::Pressed)
                    .then(|| p.hover.scale_alpha(0.55).into())
            },
            text_color: p.ink,
            border: border::rounded(8),
            ..Default::default()
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_work_ahead_is_chosen_until_another_is_picked() {
        let key = |id| (SITES[0], id);
        let keys = [(key(1), false), (key(2), true), (key(3), true)];
        assert_eq!(chosen(&keys, None), Some(key(2)));
        assert_eq!(chosen(&keys, Some(key(3))), Some(key(3)));
        assert_eq!(chosen(&keys, Some(key(9))), Some(key(2)));
        assert_eq!(chosen(&[(key(1), false)], None), Some(key(1)));
        assert_eq!(chosen(&[], None), None);
    }

    #[test]
    fn arrows_move_the_selection_and_escape_keeps_it() {
        let (mut app, _) = App::new(true);
        app.width = 1000.;
        let _ = app.update(Msg::Section(ASSIGNMENTS));
        let first = app.selected_key().unwrap();
        let _ = app.update(Msg::MoveSuggestion(1));
        assert_ne!(app.selected_key(), Some(first));
        let _ = app.update(Msg::MoveSuggestion(-1));
        assert_eq!(app.selected_key(), Some(first));
        let _ = app.update(Msg::Escape);
        assert_eq!(app.selected_key(), Some(first));
        let _ = app.update(Msg::ChooseSuggestion);
        assert!(app.submission.is_some());
    }

    #[test]
    fn the_filter_holds_status_and_grouping() {
        let (mut app, _) = App::new(true);
        let _ = app.update(Msg::Section(ASSIGNMENTS));
        let all = app.due_order().len();
        let _ = app.update(Msg::FilterMenu);
        assert!(app.filter_open);
        let _ = app.update(Msg::Filter(Status::Draft));
        assert!(app.due_order().iter().all(|i| i.status == Status::Draft));
        assert!(app.due_order().len() < all);
        let _ = app.update(Msg::Escape);
        assert!(!app.filter_open);
        assert_eq!(app.filter, Some(Status::Draft));
    }

    #[test]
    fn the_due_line_says_when_and_how_long() {
        let (app, _) = App::new(true);
        let mut i = app.items.iter().find(|i| i.due > app.now).unwrap().clone();
        assert_eq!(due_line(&i, app.now), "21:00 hôm nay, còn 2 giờ 30 phút");
        i.due = app.now - chrono::Duration::hours(1);
        assert_eq!(due_line(&i, app.now), "17:30 hôm nay, đã quá hạn");
    }
}
