// The Deadline page: the list by day or by subject, and beside it the chosen work.
use super::*;
use iced::widget::{column, row};

const LIST: f32 = 360.;

// Which work the detail shows: what was picked while it is still listed, otherwise the
// nearest one still ahead. `picked` is Some(None) after Esc.
pub(super) fn chosen(
    keys: &[((Site, u64), bool)],
    picked: Option<Option<(Site, u64)>>,
) -> Option<(Site, u64)> {
    match picked {
        Some(None) => None,
        Some(Some(key)) if keys.iter().any(|k| k.0 == key) => Some(key),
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
    pub(super) fn due_tone(&self, p: Colors, i: &Item) -> Color {
        if i.status == Status::Submitted {
            p.muted
        } else if i.due <= self.now {
            p.danger
        } else if i.due.date() == self.now.date() {
            p.due
        } else {
            p.muted
        }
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
        self.picked = Some(Some(key));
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
            container(self.due_list(p, t)).padding(iced::Padding::new(12.).top(24.).bottom(32.)),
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
                container(self.due_detail(p, i).max_width(720)).padding([28, 32]),
            )
            .id("side")
            .width(Fill)
            .height(Fill)
            .into(),
            None => container(label(
                if rows.is_empty() {
                    ""
                } else {
                    "Chọn một bài để xem chi tiết. Dùng phím mũi tên để đổi bài."
                },
                14,
                p.muted,
            ))
            .padding(32)
            .center(Fill)
            .into(),
        };
        row![
            container(list).width(LIST).height(Fill),
            container(space())
                .width(1)
                .height(Fill)
                .style(move |_| panel(p.line, 0)),
            detail
        ]
        .height(Fill)
        .into()
    }

    // The header, filter and rows; the narrow page shows only this.
    pub(super) fn due_list<'a>(&'a self, p: Colors, t: f32) -> Column<'a, Msg> {
        let rows = self.due_order();
        let q = p.entrance(stage(t, 0));
        let tool = |symbol: &'static str, ink: Color, on: bool, msg: Msg, hint: &'static str| {
            p.tip(
                p.btn(
                    container(icon(symbol, 20, ink)).center(32),
                    msg,
                    if on { p.tint } else { CLEAR },
                )
                .padding(0),
                hint,
            )
        };
        let header = row![
            label("Deadline", 26, q.ink).font(BOLD).width(Fill),
            tool("filter", p.muted, self.filter_open, Msg::FilterMenu, "Lọc"),
            tool(
                "plus",
                p.blue,
                false,
                Msg::Personal(personal::Action::New),
                "Thêm việc"
            ),
        ]
        .spacing(4)
        .align_y(Center);
        let mut page = column![container(header).padding([0, 12])].width(Fill);
        // What is narrowing the list, each removable.
        let mut active = Row::new().spacing(4);
        let chip = |words: String, msg: Msg| {
            p.btn(
                row![label(words, 13, p.blue), icon("close", 11, p.blue)]
                    .spacing(6)
                    .align_y(Center),
                msg,
                p.tint,
            )
            .padding([4, 8])
        };
        let mut narrowed = false;
        if let Some(status) = self.filter {
            narrowed = true;
            active = active.push(chip(self.status_name(status).into(), Msg::ClearFilter));
        }
        if let Some(day) = self.day {
            narrowed = true;
            active = active.push(chip(format!("Ngày {}", day.format("%d/%m")), Msg::Reset));
        }
        if narrowed {
            page = page
                .push(space().height(4))
                .push(container(active.wrap()).padding([0, 12]));
        }
        if self.personal_error {
            page = page
                .push(space().height(8))
                .push(self.notice(p, "Không đọc được việc cá nhân đã lưu trên máy."));
        }
        let connect = rows.is_empty()
            && !self.preview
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
                    let (name, right) = if self.group == Group::Course {
                        let name = if i.course.is_empty() {
                            i.site.name
                        } else {
                            &i.course
                        };
                        let count = rows[idx..].iter().take_while(|o| same(o)).count();
                        (name.to_owned(), format!("{count} bài"))
                    } else {
                        let date = if day.year() == self.now.year() {
                            format!("{}/{}", day.day(), day.month())
                        } else {
                            format!("{}/{}/{}", day.day(), day.month(), day.year())
                        };
                        (day_name(day, self.now.date()).to_owned(), date)
                    };
                    page = page.push(
                        container(
                            row![
                                label(name, 13, p.ink).font(BOLD).width(Fill),
                                label(right, 13, p.muted)
                            ]
                            .spacing(12),
                        )
                        .padding(padding::horizontal(12).top(16).bottom(4)),
                    );
                }
                page = page.push(self.due_row(p, i, selected == Some(i.key())));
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
        page.push(space().height(12))
            .push(container(self.assignment_sync(p)).padding([0, 12]))
    }

    pub(super) fn done_toggle(&self, p: Colors, count: usize) -> El<'static> {
        let arrow =
            crate::icons::rotated_icon("right", 13, p.muted, if self.show_done { 90. } else { 0. });
        p.btn(
            row![
                label(format!("Đã xong ({count})"), 13, p.muted).font(BOLD),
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
        let left = if self.split() {
            self.side_width() + LIST - WIDTH - 12.
        } else {
            self.width - WIDTH - self.gutter()
        };
        let outside =
            widget::mouse_area(space().width(Fill).height(Fill)).on_press(Msg::FilterMenu);
        let menu = container(self.filter_menu(p))
            .padding(6)
            .width(WIDTH)
            .style(move |_| panel(p.paper, 8).border(border::rounded(8).width(1).color(p.line)));
        Some(
            stack![
                outside,
                container(widget::opaque(menu))
                    .padding(padding::top(self.book_top() + 40.).left(left.max(0.)))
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
        let choice = |words: &'static str, count: Option<usize>, on: bool, msg: Msg| {
            p.btn(
                row![
                    container(on.then(|| icon("tick", 14, p.blue))).width(14),
                    label(words, 14, p.ink).width(Fill),
                    count.map(|n| label(n.to_string(), 13, p.muted))
                ]
                .spacing(8)
                .align_y(Center),
                msg,
                CLEAR,
            )
            .padding([6, 8])
            .width(Fill)
        };
        let mut list = Column::new();
        for status in [
            Status::Open,
            Status::Draft,
            Status::Submitted,
            Status::Unknown,
        ] {
            let count = found
                .iter()
                .filter(|i| self.display_status(i) == status)
                .count();
            let on = self.filter == Some(status);
            if count > 0 || on {
                list = list.push(choice(
                    self.status_name(status),
                    Some(count),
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
                None,
                by_course,
                Msg::Group(if by_course {
                    Group::Date
                } else {
                    Group::Course
                }),
            ));
        list.into()
    }

    fn due_row<'a>(&'a self, p: Colors, i: &'a Item, selected: bool) -> El<'a> {
        let course = if i.site == agenda::PERSONAL && i.course.is_empty() {
            "Việc riêng"
        } else if i.course.is_empty() {
            i.site.name
        } else {
            &i.course
        };
        let mut sub = course.to_owned();
        if i.site == agenda::CLASSROOM {
            sub.push_str(", Classroom");
        }
        let classroom = self.classroom.status(i);
        if let Some(state) = classroom.filter(|s| *s == "Đã huỷ nộp") {
            sub = format!("{sub}, {state}");
        } else if i.status != Status::Open {
            sub = format!("{sub}, {}", task_label(i).1.to_lowercase());
        }
        if let Some(note) = night_note(i.due) {
            sub = format!("{sub}, {}", note.to_lowercase());
        }
        let tone = self.due_tone(p, i);
        let time_ink = if tone == p.muted { p.ink } else { tone };
        let mut time = column![label(i.due.format("%H:%M").to_string(), 14, time_ink).font(BOLD)]
            .align_x(iced::Right);
        if self.group == Group::Course {
            time = time.push(label(i.due.format("%d/%m").to_string(), 12, p.muted));
        }
        let content = row![
            task_tick(p, i),
            column![
                label(i.title.as_str(), 14, p.ink).font(BOLD),
                label(sub, 13, p.muted)
            ]
            .spacing(1)
            .width(Fill),
            time
        ]
        .spacing(12)
        .align_y(Center);
        let msg = if self.split() {
            Msg::Select(Some(i.key()))
        } else {
            Msg::Detail(i.key())
        };
        flat_row(p, content, msg, selected).padding([9, 12]).into()
    }

    pub(super) fn due_detail<'a>(&'a self, p: Colors, i: &'a Item) -> Column<'a, Msg> {
        let state = self.classroom.status(i).unwrap_or(task_label(i).1);
        let mut about = vec![if i.course.is_empty() {
            i.site.name.to_owned()
        } else {
            i.course.clone()
        }];
        if !self.preview && !i.course.is_empty() && i.site != agenda::PERSONAL {
            about.push(i.site.name.to_owned());
        }
        if let Some(how) = hand_in(i) {
            about.push(how.to_owned());
        }
        about.push(state.to_lowercase());
        let tone = self.due_tone(p, i);
        let mut head = column![
            label(i.title.as_str(), 26, p.ink).font(BOLD),
            label(due_line(i, self.now), 16, tone).font(BOLD),
            label(about.join(", "), 14, p.muted),
        ]
        .spacing(4);
        if let Some(note) = night_note(i.due) {
            head = head.push(label(note, 13, p.muted));
        }
        let mut body = column![head, space().height(20)];
        body = body.push(self.work_actions(p, i, false));
        body = body
            .push(space().height(24))
            .push(line(p.line))
            .push(space().height(20));
        if i.description.is_empty() {
            body = body.push(label("Không có mô tả.", 14, p.muted));
        } else {
            body = body.push(self.copyable(p, &i.description));
        }
        if i.assignment() {
            body = body
                .push(space().height(12))
                .push(intelligence_ui::checklist(
                    p,
                    crate::intelligence::checklist(&self.insight.description(i), &[]),
                ));
        }
        if !i.links.is_empty() {
            body = body
                .push(space().height(20))
                .push(label("Tệp và liên kết", 14, p.ink).font(BOLD))
                .push(space().height(4));
            for (name, url) in &i.links {
                // Others write these names, so say where each one really goes.
                let host = reqwest::Url::parse(url)
                    .ok()
                    .and_then(|u| u.host_str().map(String::from))
                    .unwrap_or_default();
                let content = row![
                    icon("file", 18, p.muted),
                    label(agenda::link_title(name, url), 14, p.ink).width(Fill),
                    label(host, 13, p.muted)
                ]
                .spacing(10)
                .align_y(Center);
                body =
                    body.push(flat_row(p, content, Msg::Open(url.clone()), false).padding([8, 0]));
            }
        }
        body
    }

    // The one filled action of a piece of work, and what else can be done with it.
    pub(super) fn work_actions(&self, p: Colors, i: &Item, brief: bool) -> El<'static> {
        let done = i.status == Status::Submitted;
        let mut actions = Row::new().spacing(8).align_y(Center);
        let link = |name: &'static str, msg: Msg| {
            p.text_action(label(name, 14, p.blue).font(BOLD), msg)
                .padding([10, 12])
        };
        let site = if i.site == agenda::CLASSROOM {
            "Mở trên Classroom"
        } else {
            "Mở trên Courses"
        };
        if i.site == agenda::PERSONAL {
            if done {
                actions = actions.push(submission_ui::primary(
                    p,
                    "Chỉnh sửa",
                    Msg::Personal(personal::Action::Edit(i.id)),
                ));
            } else {
                actions = actions
                    .push(submission_ui::primary(
                        p,
                        "Đã xong",
                        Msg::FinishTask(i.id, true),
                    ))
                    .push(link(
                        "Chỉnh sửa",
                        Msg::Personal(personal::Action::Edit(i.id)),
                    ));
            }
            let page = if i.page.is_empty() {
                agenda::browser_url(&i.description).unwrap_or_default()
            } else {
                i.page.clone()
            };
            if !page.is_empty() {
                actions = actions.push(link("Mở liên kết", Msg::Open(page)));
            }
        } else if i.assignment() && !done {
            let ready = self.submission.is_none();
            actions = actions.push(submission_ui::when_ready(
                p,
                if ready { "Nộp bài" } else { "Đang mở…" },
                ready,
                submission_ui::Action::Start(i.key()),
            ));
        } else if !i.page.is_empty() {
            actions = actions.push(submission_ui::primary(p, site, Msg::Open(i.page.clone())));
        }
        if brief {
            actions = actions.push(link("Xem đề", Msg::Detail(i.key())));
        } else if i.assignment() && !done && !i.page.is_empty() {
            actions = actions.push(link(site, Msg::Open(i.page.clone())));
        }
        if !brief && !done && i.site != agenda::PERSONAL {
            actions = actions.push(link(
                "Đánh dấu đã nộp trong Lumus",
                Msg::Complete(i.completion_key(), true),
            ));
        }
        actions.wrap().into()
    }
}

// A row on the page itself: no box until hovered or chosen.
pub(super) fn flat_row<'a>(
    p: Colors,
    content: impl Into<El<'a>>,
    msg: Msg,
    selected: bool,
) -> widget::Button<'a, Msg> {
    button(content)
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
        assert_eq!(chosen(&keys, Some(Some(key(3)))), Some(key(3)));
        assert_eq!(chosen(&keys, Some(Some(key(9)))), Some(key(2)));
        assert_eq!(chosen(&keys, Some(None)), None);
        assert_eq!(chosen(&[(key(1), false)], None), Some(key(1)));
        assert_eq!(chosen(&[], None), None);
    }

    #[test]
    fn arrows_move_the_selection_and_escape_clears_it() {
        let (mut app, _) = App::new(true);
        app.width = 1000.;
        let _ = app.update(Msg::Section(ASSIGNMENTS));
        let first = app.selected_key().unwrap();
        let _ = app.update(Msg::MoveSuggestion(1));
        assert_ne!(app.selected_key(), Some(first));
        let _ = app.update(Msg::MoveSuggestion(-1));
        assert_eq!(app.selected_key(), Some(first));
        let _ = app.update(Msg::Escape);
        assert_eq!(app.selected_key(), None);
        let _ = app.update(Msg::MoveSuggestion(1));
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
