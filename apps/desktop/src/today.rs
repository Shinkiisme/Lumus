// The Today page: the week strip, the nearest deadline, the rest of the day, and the hours
// beside them. It only rearranges data the other sections already hold.
use super::*;
use iced::widget::{column, row};

// A deadline before 05:00 belongs to the night before, as the timeline already says.
fn study_day(at: NaiveDateTime) -> NaiveDate {
    if at.hour() < 5 {
        at.date() - chrono::Days::new(1)
    } else {
        at.date()
    }
}

pub(super) fn keep(item: &Item, now: NaiveDateTime) -> bool {
    item.due > now
        || ((item.site == agenda::PERSONAL || item.status != Status::Submitted)
            && study_day(item.due) == study_day(now))
}
#[derive(Default)]
pub(super) struct Plan<'a> {
    // Not submitted, due today, including ones already past.
    pub(super) today: Vec<&'a Item>,
    pub(super) tomorrow: Vec<&'a Item>,
}

pub(super) fn plan<'a>(items: impl Iterator<Item = &'a Item>, now: NaiveDateTime) -> Plan<'a> {
    // Days follow the calendar, so after midnight Ngày mai still means the date shown beside
    // it. Last night's deadlines (before 05:00) stay in Today until morning.
    let today = now.date();
    let night = study_day(now);
    let mut open: Vec<&Item> = items.filter(|i| i.status != Status::Submitted).collect();
    open.sort_by_key(|i| i.due);
    let mut plan = Plan::default();
    for i in open {
        let day = study_day(i.due);
        if day == today || day == night {
            plan.today.push(i);
        } else if day == today + chrono::Days::new(1) {
            plan.tomorrow.push(i);
        }
    }
    plan
}

// The one deadline shown large: the next one ahead, or the latest missed one still on today.
pub(super) fn focal<'a>(
    open: impl Iterator<Item = &'a Item>,
    now: NaiveDateTime,
) -> Option<&'a Item> {
    let mut list: Vec<&Item> = open
        .filter(|i| i.status != Status::Submitted)
        .filter(|i| i.due > now || study_day(i.due) == study_day(now))
        .collect();
    list.sort_by_key(|i| i.due);
    list.iter()
        .find(|i| i.due > now)
        .or_else(|| list.last())
        .copied()
}

// Whether none of today's lessons, given by when they end, is still to come.
fn lessons_over(mut ends: impl Iterator<Item = NaiveDateTime>, now: NaiveDateTime) -> bool {
    ends.all(|end| end <= now)
}

// The seven days from today that hold the chosen one, so the strip looks ahead.
pub(super) fn week_of(today: NaiveDate, chosen: NaiveDate) -> [NaiveDate; 7] {
    let weeks = (chosen - today).num_days().div_euclid(7);
    let first = today + chrono::Duration::weeks(weeks);
    std::array::from_fn(|n| first + chrono::Days::new(n as u64))
}

// Cuts long text at a word and marks the cut.
pub(super) fn shorten(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_owned();
    }
    let cut: String = s.chars().take(max.saturating_sub(1)).collect();
    let end = cut
        .rfind(' ')
        .filter(|&n| n > cut.len() / 2)
        .unwrap_or(cut.len());
    format!("{}…", cut[..end].trim_end_matches([' ', ',', ':']))
}

impl App {
    // Work of this student that is neither handed in nor marked done.
    fn open_work(&self) -> impl Iterator<Item = &Item> {
        self.items
            .iter()
            .filter(|i| i.site == agenda::PERSONAL || self.uses(i.site))
            .filter(|i| {
                i.status != Status::Submitted && !self.completed.contains(&i.completion_key())
            })
    }

    fn week_strip(&self, p: Colors, chosen: NaiveDate) -> El<'static> {
        let today = self.now.date();
        let mut strip = Row::new().width(Fill);
        for day in week_of(today, chosen) {
            let due: Vec<_> = self
                .open_work()
                .filter(|i| study_day(i.due) == day)
                .collect();
            let lessons = self.lessons_on(day);
            let (note, note_ink) = if !self.exams_on(day).is_empty() {
                ("Thi".to_owned(), p.danger)
            } else if !lessons.is_empty() && lessons.iter().all(|l| l.off) {
                ("Nghỉ".to_owned(), p.muted)
            } else if !due.is_empty() {
                let unit = if due.iter().any(|i| i.site == agenda::PERSONAL) {
                    "việc"
                } else {
                    "bài"
                };
                (format!("{} {unit}", due.len()), p.muted)
            } else {
                (" ".to_owned(), p.muted)
            };
            let on = day == chosen;
            let lead = on || day == today;
            let cell = column![
                label(
                    ["T2", "T3", "T4", "T5", "T6", "T7", "CN"]
                        [day.weekday().num_days_from_monday() as usize],
                    13,
                    if lead { p.blue } else { p.muted }
                )
                .font(if lead { BOLD } else { FONT }),
                label(day.day().to_string(), 20, if on { p.blue } else { p.ink }).font(BOLD),
                label(note, 12, note_ink),
            ]
            .padding(padding::top(6).bottom(8));
            let edge = container(space())
                .width(Fill)
                .height(2)
                .style(move |_| panel(if on { p.blue } else { p.line }, 0));
            let press = button(cell)
                .width(Fill)
                .padding(0)
                .on_press(Msg::TodayDay(Some(day)))
                .style(move |_, status| button::Style {
                    background: matches!(status, button::Status::Hovered | button::Status::Pressed)
                        .then(|| p.hover.scale_alpha(0.55).into()),
                    text_color: p.ink,
                    ..Default::default()
                });
            strip = strip.push(column![press, edge].width(Fill));
        }
        strip.into()
    }

    pub(super) fn today_page(&self, colors: Colors, t: f32) -> Column<'_, Msg> {
        let p = colors.entrance(stage(t, 0));
        let now = self.now;
        let today = now.date();
        let day = self.today_day.unwrap_or(today);
        let is_today = day == today;
        // Before any source answered, nothing may claim there is nothing due.
        let connected = self.preview || self.synced.is_some() || self.classroom.connected();

        let plan = plan(self.open_work(), now);
        let mut due: Vec<&Item> = if is_today {
            plan.today.clone()
        } else {
            let mut list: Vec<_> = self
                .open_work()
                .filter(|i| study_day(i.due) == day)
                .collect();
            list.sort_by_key(|i| i.due);
            list
        };
        let main = if is_today {
            focal(self.open_work(), now)
        } else {
            due.first().copied()
        };
        due.retain(|i| main.is_none_or(|m| m.key() != i.key()));

        let title = format!("{}, {} tháng {}", weekday(day), day.day(), day.month());
        let mut head = row![label(title, 26, p.ink).font(BOLD).width(Fill)]
            .spacing(8)
            .align_y(Center);
        if !is_today {
            head = head.push(p.text_action(label("Về hôm nay", 14, p.blue), Msg::TodayDay(None)));
        }
        for (symbol, hint, step) in [("left", "7 ngày trước", -7), ("right", "7 ngày sau", 7)]
        {
            let to = day + chrono::Duration::days(step);
            head = head.push(p.tip(p.small_square(symbol, Msg::TodayDay(Some(to))), hint));
        }
        head = head.push(
            p.text_action(
                row![
                    icon("plus", 18, p.blue),
                    label("Thêm việc", 14, p.blue).font(BOLD)
                ]
                .spacing(6)
                .align_y(Center),
                Msg::Personal(personal::Action::New),
            ),
        );
        let page = column![head, space().height(8), self.week_strip(p, day)].width(Fill);

        let mut index = 0;
        let mut next_alpha = || {
            index += 1;
            self.row_alpha(t, index - 1)
        };
        let mut left = Column::new().width(Fill);

        // One hint at a time: sign in again first, then what was read from a notice.
        if !self.classroom.connected()
            && connected
            && SITES.into_iter().any(|site| self.waiting(site))
        {
            left = left
                .push(
                    Row::with_children(self.connect_buttons(p))
                        .spacing(8)
                        .wrap(),
                )
                .push(space().height(16));
        } else if !self.insight.active()
            && let Some(panel) = self.insight_panel(p)
        {
            left = left.push(panel).push(space().height(16));
        }
        if let Some(message) = self.error.as_deref() {
            left = left.push(self.notice(p, message)).push(space().height(16));
        }
        if self.personal_error {
            left = left
                .push(self.notice(p, "Không đọc được việc cá nhân đã lưu trên máy."))
                .push(space().height(16));
        }
        if let Some(editor) = self.google_editor(p) {
            left = left.push(editor).push(space().height(16));
        }

        let changes = if is_today {
            self.changes_to_show()
        } else {
            vec![]
        };
        // Changes to answer, and applied ones that no lesson today shows, stand above the day
        // as one line each.
        let lessons = self.lessons_on(today);
        let above: Vec<_> = changes
            .into_iter()
            .filter(|(_, a)| !lessons.iter().any(|l| a.on_lesson(today, l)))
            .collect();
        for &(n, a) in &above {
            left = left
                .push(self.change_row(colors.fade(next_alpha()), n, a))
                .push(line(p.line));
        }
        if !above.is_empty() {
            left = left.push(space().height(20));
        }

        if let Some(i) = main {
            left = left.push(self.focal_block(colors.fade(next_alpha()), i));
        } else if !connected {
            left = left.push(self.no_data(p)).push(space().height(24));
        } else if due.is_empty() {
            left = left.push(label(
                if is_today {
                    "Không còn deadline nào sắp tới."
                } else {
                    "Ngày này không có deadline."
                },
                15,
                p.muted,
            ));
            if let Some(time) = self.synced {
                left = left
                    .push(space().height(4))
                    .push(label(self.updated(time), 13, p.muted));
            }
        }

        let mut rows: Vec<El<'_>> = due
            .into_iter()
            .map(|i| self.day_row(colors.fade(next_alpha()), i))
            .collect();
        for (at, name, details) in self.exams_on(day) {
            rows.push(exam_row(
                colors.fade(next_alpha()),
                name,
                details,
                at.format("%H:%M").to_string(),
                String::new(),
            ));
        }
        // Timed events are in the day beside this; the all-day ones have no time there.
        for e in self
            .google_on(day)
            .into_iter()
            .filter(|e| e.start.len() == 10)
        {
            rows.push(container(self.google_chip(p, e)).padding([8, 0]).into());
        }
        if !rows.is_empty() {
            left = left.push(space().height(24));
            for entry in rows {
                left = left.push(line(p.line)).push(entry);
            }
        }

        // The lesson picked on the hours: its details and what can be done with it.
        if let Some(key) = self.lesson_open.as_deref()
            && let Some(l) = self
                .lessons_on(day)
                .into_iter()
                .find(|l| lesson_key(day, l) == key)
        {
            left = left.push(line(p.line)).push(self.lesson_detail(p, day, &l));
        }
        if is_today {
            let next_day = today + chrono::Days::new(1);
            let lessons = self
                .lessons_on(next_day)
                .iter()
                .filter(|l| !l.off && !self.completed.contains(&lesson_key(next_day, l)))
                .count();
            let personal = plan
                .tomorrow
                .iter()
                .filter(|i| i.site == agenda::PERSONAL)
                .count();
            let summary = [
                (lessons, "buổi học"),
                (plan.tomorrow.len() - personal, "bài"),
                (personal, "việc riêng"),
                (self.exams_on(next_day).len(), "ca thi"),
            ]
            .into_iter()
            .filter(|(n, _)| *n > 0)
            .map(|(n, unit)| format!("{n} {unit}"))
            .collect::<Vec<_>>()
            .join(", ");
            let summary = if !summary.is_empty() {
                summary
            } else if connected {
                "Chưa có gì".into()
            } else {
                "Chưa có dữ liệu".into()
            };
            let done_for_today = lessons_over(
                self.lessons_on(today)
                    .iter()
                    .filter(|l| !l.off && !self.completed.contains(&lesson_key(today, l)))
                    .map(|l| today.and_time(l.end)),
                now,
            );
            let coming = self.lessons_on(next_day);
            // The day's own lessons are over: tomorrow's are read out in full.
            let full = done_for_today && lessons > 0;
            let summary = if full {
                summary
                    .split(", ")
                    .filter(|part| !part.ends_with("buổi học"))
                    .collect::<Vec<_>>()
                    .join(", ")
            } else {
                summary
            };
            left = left.push(line(p.line)).push(
                due::flat_row(
                    p,
                    row![
                        label("Ngày mai", 14, p.ink).font(BOLD).width(Fill),
                        label(summary, 14, p.muted)
                    ]
                    .spacing(12),
                    Msg::TodayDay(Some(next_day)),
                    false,
                )
                .padding([14, 0]),
            );
            if full {
                for l in coming
                    .iter()
                    .filter(|l| !self.completed.contains(&lesson_key(next_day, l)))
                {
                    let name = if l.off {
                        format!("Nghỉ: {}", l.name)
                    } else {
                        l.name.to_owned()
                    };
                    let room = portal::room_words(l.room);
                    let mut words = column![label(name, 14, if l.off { p.muted } else { p.ink })];
                    if !room.is_empty() && !l.off {
                        words = words.push(label(room, 13, p.muted));
                    }
                    left = left.push(
                        due::flat_row(
                            p,
                            row![
                                label(l.start.format("%H:%M").to_string(), 14, p.muted).width(44),
                                words.width(Fill)
                            ]
                            .spacing(12),
                            Msg::TodayDay(Some(next_day)),
                            false,
                        )
                        .padding([8, 0]),
                    );
                }
            }
            // The next exam within two weeks, so it never comes as a surprise.
            if let Some((at, name, details)) = (2..=14)
                .map(|d| today + chrono::Days::new(d))
                .find_map(|d| self.exams_on(d).into_iter().next())
            {
                left = left.push(line(p.line)).push(exam_row(
                    colors.fade(next_alpha()),
                    name,
                    details,
                    at.format("%d/%m").to_string(),
                    exams::countdown(at.date(), today),
                ));
            }
        }

        left = self.done_section(colors, left, day);
        left = left.push(space().height(16)).push(self.assignment_sync(p));

        let marks: Vec<&Item> = self
            .open_work()
            .filter(|i| study_day(i.due) == day)
            .collect();
        let mut hours = column![self.ruler(p, day, &marks)].spacing(8);
        if !self.preview && self.portal.terms.is_empty() {
            hours = hours
                .push(label("Chưa có thời khoá biểu.", 13, p.muted))
                .push(
                    p.text_action(
                        label("Lấy từ Portal", 13, p.blue),
                        Msg::SyncHub(sync_ui::Action::Open(sync_ui::Modal::Source(
                            sync_ui::Source::Portal,
                        ))),
                    )
                    .padding([4, 0]),
                );
        }
        let gap = if self.width - self.side_width() < 620. {
            20.
        } else {
            40.
        };
        page.push(space().height(24))
            .push(row![left, container(hours).width(self.ruler_width())].spacing(gap))
    }

    fn done_section<'a>(
        &'a self,
        colors: Colors,
        mut left: Column<'a, Msg>,
        day: NaiveDate,
    ) -> Column<'a, Msg> {
        let finished: Vec<&Item> = self
            .items
            .iter()
            .filter(|i| {
                (i.site == agenda::PERSONAL || self.uses(i.site))
                    && self.display_status(i) == Status::Submitted
            })
            .collect();
        let ended: Vec<_> = self
            .lessons_on(day)
            .into_iter()
            .filter(|l| self.completed.contains(&lesson_key(day, l)))
            .collect();
        let count = finished.len() + ended.len();
        if count == 0 {
            return left;
        }
        left = left
            .push(line(colors.line))
            .push(space().height(8))
            .push(self.done_toggle(colors, count));
        if !self.show_done {
            return left;
        }
        for l in ended {
            left = left.push(completed_row(
                colors,
                l.name.to_string(),
                format!(
                    "Buổi học, {} đến {}",
                    l.start.format("%H:%M"),
                    l.end.format("%H:%M")
                ),
                None,
                Some(Msg::Complete(lesson_key(day, &l), false)),
            ));
        }
        for i in finished {
            left = left.push(completed_task(colors, i, true, self.classroom.status(i)));
        }
        left
    }

    fn no_data(&self, p: Colors) -> El<'_> {
        let (words, action): (&str, Option<El<'_>>) =
            if !self.preview && !self.classroom.connected() && !SITES.iter().any(|s| self.uses(*s))
            {
                (
                    "Bạn đã tắt đồng bộ Courses. Bật lại trong Cài đặt để xem deadline.",
                    Some(submission_ui::primary(p, "Mở Cài đặt", Msg::Settings).into()),
                )
            } else if self.busy {
                return column![
                    label("Đang lấy deadline từ Courses…", 14, p.muted),
                    space().height(8),
                    self.skeleton(p)
                ]
                .into();
            } else {
                (
                    "Chưa có dữ liệu. Đăng nhập Courses để xem deadline của bạn.",
                    Some(
                        Row::with_children(self.sign_in_buttons(p))
                            .spacing(8)
                            .wrap()
                            .into(),
                    ),
                )
            };
        column![label(words, 15, p.ink)]
            .extend(action)
            .spacing(16)
            .into()
    }

    fn focal_block<'a>(&'a self, p: Colors, i: &'a Item) -> El<'a> {
        let course = if i.course.is_empty() {
            if i.site == agenda::PERSONAL {
                "Việc riêng".to_owned()
            } else {
                i.site.name.to_owned()
            }
        } else {
            i.course.clone()
        };
        let mut about = vec![course];
        if let Some(state) = self.classroom.status(i) {
            about.push(state.to_lowercase());
        } else if i.status != Status::Open {
            about.push(task_label(i).1.to_lowercase());
        }
        if let Some(how) = due::hand_in(i) {
            about.insert(1, how.to_owned());
        }
        let tone = self.due_tone(p, i);
        let small = self.width - self.side_width() < 620.;
        let long = i.title.chars().count() > 45;
        let size = if small || long { 24 } else { 30 };
        // Two lines at most; the detail has the whole name.
        let room = self.width - self.side_width() - 2. * self.gutter() - self.ruler_width() - 40.;
        let title = shorten(&i.title, (room / (size as f32 * 0.56) * 1.9) as usize);
        let mut block = column![
            label(title, size, p.ink).font(BOLD),
            label(due::due_line(i, self.now), 16, tone).font(BOLD),
            label(about.join(", "), 14, p.muted),
        ]
        .spacing(4);
        if let Some(note) = night_note(i.due) {
            block = block.push(label(note, 13, p.muted));
        }
        block
            .push(space().height(12))
            .push(self.work_actions(p, i, true))
            .into()
    }

    fn day_row<'a>(&'a self, p: Colors, i: &'a Item) -> El<'a> {
        let course = if i.site == agenda::PERSONAL && i.course.is_empty() {
            "Việc riêng"
        } else {
            &i.course
        };
        let mut sub = course.to_owned();
        if i.site == agenda::CLASSROOM {
            sub.push_str(", Classroom");
        }
        if let Some(state) = self.classroom.status(i) {
            sub = format!("{sub}, {}", state.to_lowercase());
        } else if i.status != Status::Open {
            sub = format!("{sub}, {}", task_label(i).1.to_lowercase());
        }
        if let Some(note) = night_note(i.due) {
            sub = format!("{sub}, {}", note.to_lowercase());
        }
        let tone = self.due_tone(p, i);
        let ink = if tone == p.muted { p.ink } else { tone };
        let mut when = column![label(i.due.format("%H:%M").to_string(), 15, ink).font(BOLD)]
            .align_x(iced::Right);
        let left = today_remaining(i, self.now);
        if !left.is_empty() {
            when = when.push(label(left, 13, p.muted));
        }
        due::flat_row(
            p,
            row![
                task_tick(p, i),
                column![
                    label(i.title.as_str(), 15, p.ink).font(BOLD),
                    label(sub, 13, p.muted)
                ]
                .spacing(1)
                .width(Fill),
                when
            ]
            .spacing(12)
            .align_y(Center),
            Msg::Detail(i.key()),
            false,
        )
        .padding([12, 0])
        .into()
    }

    // A change read from a school notice on one line; opening it shows the sentence it came
    // from.
    fn change_row<'a>(&self, p: Colors, n: usize, a: &'a adjust::Adjust) -> El<'a> {
        let open = self.change_open.as_deref() == Some(a.id.as_str());
        let mut words = a.summary();
        if let Some(first) = words.chars().next() {
            words.replace_range(..first.len_utf8(), &first.to_lowercase().to_string());
        }
        let toggle = (!open).then(|| a.id.clone());
        let head = row![
            due::flat_row(
                p,
                label(format!("{} {words}", a.name), 14, p.ink),
                Msg::ChangeOpen(toggle),
                false,
            )
            .padding([8, 0]),
            self.change_actions(p, n, a),
        ]
        .spacing(8)
        .align_y(Center);
        let mut block = column![head];
        if open {
            block = block.push(self.change_source(p, a)).push(space().height(8));
        }
        block.into()
    }

    fn change_actions(&self, p: Colors, n: usize, a: &adjust::Adjust) -> El<'static> {
        let act = |name: &'static str, ink: Color, action: adjust::Action| {
            p.text_action(label(name, 14, ink).font(BOLD), Msg::Adjust(action))
                .padding([6, 8])
        };
        let skip = act("Bỏ qua", p.muted, adjust::Action::Dismiss(n));
        if a.state != adjust::State::Pending {
            row![
                act("Đã hiểu", p.blue, adjust::Action::Acknowledge(n)),
                act("Hoàn tác", p.muted, adjust::Action::Dismiss(n))
            ]
        } else if a.missing_time() {
            row![skip]
        } else {
            row![act("Áp dụng", p.blue, adjust::Action::Accept(n)), skip]
        }
        .spacing(4)
        .into()
    }

    // The sentence the change came from, and where to read it.
    fn change_source<'a>(&self, p: Colors, a: &'a adjust::Adjust) -> El<'a> {
        let mut block = Column::new().spacing(4);
        if a.missing_time() {
            block = block.push(label("Thiếu giờ cụ thể, xem bài gốc.", 13, p.muted));
        }
        if !a.quote.is_empty() {
            block = block.push(label(format!("“{}”", a.quote), 13, p.muted));
        }
        if !a.link.is_empty() {
            block = block.push(
                p.text_action(
                    row![label("Bài gốc", 13, p.blue), icon("open", 13, p.blue)]
                        .spacing(5)
                        .align_y(Center),
                    Msg::Open(a.link.clone()),
                )
                .padding([4, 0]),
            );
        }
        block.into()
    }

    pub(super) fn lesson_detail<'a>(
        &'a self,
        p: Colors,
        day: NaiveDate,
        l: &adjust::Lesson<'_>,
    ) -> El<'a> {
        let room = portal::room_words(l.room);
        let about = [
            format!("{} đến {}", l.start.format("%H:%M"), l.end.format("%H:%M")),
            match l.note.unwrap_or("") {
                "Đổi phòng" => "Đã đổi phòng".to_owned(),
                note => note.to_owned(),
            },
            room,
            lesson_kind(l.kind).to_owned(),
            l.group.to_owned(),
        ]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
        let mut block = column![
            row![
                label(l.name.to_owned(), 15, p.ink).font(BOLD).width(Fill),
                p.tip(p.small_square("close", Msg::LessonOpen(None)), "Đóng")
            ]
            .align_y(Center),
            label(about, 14, p.muted)
        ]
        .spacing(2);
        if !l.off {
            block = block.push(
                p.text_action(
                    label("Đánh dấu đã kết thúc", 14, p.blue),
                    Msg::Complete(lesson_key(day, l), true),
                )
                .padding([6, 0]),
            );
        }
        for (n, a) in self.changes_to_show() {
            if a.on_lesson(day, l) {
                block = block
                    .push(space().height(8))
                    .push(label(a.summary(), 14, p.ink))
                    .push(self.change_source(p, a))
                    .push(self.change_actions(p, n, a));
            }
        }
        block.padding([12, 0]).into()
    }
}

fn exam_row(p: Colors, name: &str, details: String, time: String, note: String) -> El<'static> {
    let mut when = column![label(time, 15, p.danger).font(BOLD)].align_x(iced::Right);
    if !note.is_empty() {
        when = when.push(label(note, 13, p.muted));
    }
    due::flat_row(
        p,
        row![
            column![
                label(format!("Thi: {name}"), 15, p.ink).font(BOLD),
                label(details, 13, p.muted)
            ]
            .spacing(1)
            .width(Fill),
            when
        ]
        .spacing(12)
        .align_y(Center),
        Msg::Section(EXAMS),
        false,
    )
    .padding([12, 0])
    .into()
}

fn lesson_kind(kind: &str) -> &str {
    match kind {
        "LT" => "Lý thuyết",
        "TH" => "Thực hành",
        _ => kind,
    }
}

pub(super) fn today_remaining(i: &Item, now: NaiveDateTime) -> String {
    let text = remaining(i, now);
    if i.status == Status::Submitted || !text.is_empty() {
        return text;
    }
    let delta = i.due - now;
    if delta.num_hours() < 48 {
        format!("Còn {} giờ", ((delta.num_minutes() + 30) / 60).max(1))
    } else {
        exams::countdown(study_day(i.due), now.date())
    }
}

pub(super) fn lesson_key(day: NaiveDate, l: &adjust::Lesson<'_>) -> String {
    format!("l:{day}:{}:{}:{}:{}", l.start, l.kind, l.group, l.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: u64, due: &str, status: Status) -> Item {
        Item {
            team: false,
            site: SITES[0],
            id,
            title: format!("Bài {id}"),
            course: "Môn".into(),
            due: NaiveDateTime::parse_from_str(due, "%Y-%m-%d %H:%M").unwrap(),
            status,
            description: String::new().into(),
            page: String::new(),
            links: vec![],
        }
    }

    #[test]
    fn today_remaining_covers_status_hours_and_study_days() {
        let now = item(0, "2026-12-01 12:00", Status::Open).due;
        let text = |due, status| today_remaining(&item(1, due, status), now);
        assert_eq!(text("2026-12-01 11:00", Status::Submitted), "");
        assert_eq!(text("2026-12-01 12:00", Status::Open), "Đã quá hạn");
        assert_eq!(text("2026-12-01 13:15", Status::Open), "Còn 1 giờ 15 phút");
        assert_eq!(text("2026-12-02 13:30", Status::Open), "Còn 26 giờ");
        assert_eq!(text("2026-12-03 12:00", Status::Open), "Còn 2 ngày");
        assert_eq!(text("2026-12-04 01:00", Status::Open), "Còn 2 ngày");
    }

    #[test]
    fn completing_one_lesson_does_not_hide_another_session() {
        let day = NaiveDate::from_ymd_opt(2026, 12, 15).unwrap();
        let mut l = adjust::Lesson {
            code: "MTH10001",
            name: "Toán",
            group: "A",
            kind: "LT",
            room: "",
            start: "07:30:00".parse().unwrap(),
            end: "09:00:00".parse().unwrap(),
            off: false,
            note: None,
        };
        let key = lesson_key(day, &l);
        assert_ne!(key, lesson_key(day + chrono::Days::new(7), &l));
        l.kind = "TH";
        assert_ne!(key, lesson_key(day, &l));
    }

    #[test]
    fn lesson_kind_expands_known_abbreviations() {
        assert_eq!(lesson_kind("LT"), "Lý thuyết");
        assert_eq!(lesson_kind("TH"), "Thực hành");
        assert_eq!(lesson_kind("Seminar"), "Seminar");
    }

    #[test]
    fn today_splits_at_the_study_day_and_skips_submitted() {
        let now = NaiveDateTime::parse_from_str("2026-12-15 18:00", "%Y-%m-%d %H:%M").unwrap();
        let items = [
            item(1, "2026-12-15 23:59", Status::Draft),
            item(2, "2026-12-15 09:00", Status::Open),
            item(3, "2026-12-15 21:00", Status::Submitted),
            // Midnight still counts as tonight.
            item(4, "2026-12-16 00:00", Status::Open),
            item(5, "2026-12-16 17:00", Status::Unknown),
            item(6, "2026-12-17 09:00", Status::Open),
            item(7, "2026-12-14 23:00", Status::Open),
        ];
        let plan = plan(items.iter(), now);
        let ids = |rows: &[&Item]| rows.iter().map(|i| i.id).collect::<Vec<_>>();
        assert_eq!(ids(&plan.today), [2, 1, 4]);
        assert_eq!(ids(&plan.tomorrow), [5]);
        assert_eq!(focal(items.iter(), now).map(|i| i.id), Some(1));
    }

    #[test]
    fn after_midnight_tomorrow_is_the_next_calendar_day() {
        let now = NaiveDateTime::parse_from_str("2026-12-20 01:55", "%Y-%m-%d %H:%M").unwrap();
        let items = [
            // Last night's work stays in Today until 05:00.
            item(1, "2026-12-19 20:00", Status::Open),
            item(2, "2026-12-20 00:30", Status::Open),
            // Due this evening: Today, not Ngày mai.
            item(3, "2026-12-20 21:00", Status::Open),
            item(4, "2026-12-21 09:00", Status::Open),
            item(5, "2026-12-22 12:00", Status::Open),
        ];
        let plan = plan(items.iter(), now);
        let ids = |rows: &[&Item]| rows.iter().map(|i| i.id).collect::<Vec<_>>();
        assert_eq!(ids(&plan.today), [1, 2, 3]);
        assert_eq!(ids(&plan.tomorrow), [4]);
        assert_eq!(today_remaining(&items[4], now), "Còn 2 ngày");
    }

    #[test]
    fn the_large_deadline_is_the_next_one_ahead_or_the_last_missed_today() {
        let now = item(0, "2026-12-15 18:00", Status::Open).due;
        let pick = |items: &[Item]| focal(items.iter(), now).map(|i| i.id);
        let mut items = vec![
            item(1, "2026-12-14 12:00", Status::Open),
            item(2, "2026-12-15 09:00", Status::Open),
            item(3, "2026-12-15 17:00", Status::Open),
            item(4, "2026-12-19 09:00", Status::Open),
            item(5, "2026-12-15 21:00", Status::Submitted),
        ];
        assert_eq!(pick(&items), Some(4));
        items.remove(3);
        assert_eq!(pick(&items), Some(3));
        assert_eq!(pick(&items[..1]), None);
    }

    #[test]
    fn the_week_strip_looks_ahead_from_today() {
        let day = |m, d| NaiveDate::from_ymd_opt(2026, m, d).unwrap();
        let week = week_of(day(12, 13), day(12, 13));
        assert_eq!((week[0], week[6]), (day(12, 13), day(12, 19)));
        assert_eq!(week_of(day(12, 13), day(12, 19))[0], day(12, 13));
        assert_eq!(week_of(day(12, 13), day(12, 20))[0], day(12, 20));
        assert_eq!(week_of(day(12, 13), day(12, 12))[0], day(12, 6));
    }

    #[test]
    fn tomorrow_is_read_in_full_only_once_todays_lessons_are_over() {
        let now = item(0, "2026-12-15 13:00", Status::Open).due;
        let at = |h| now.date().and_hms_opt(h, 0, 0).unwrap();
        assert!(lessons_over([].into_iter(), now));
        assert!(lessons_over([at(9), at(13)].into_iter(), now));
        assert!(!lessons_over([at(9), at(15)].into_iter(), now));
    }

    #[test]
    fn long_names_are_cut_at_a_word() {
        assert_eq!(shorten("Cây tìm kiếm", 20), "Cây tìm kiếm");
        assert_eq!(
            shorten("Cây tìm kiếm nhị phân cân bằng", 16),
            "Cây tìm kiếm…"
        );
        assert_eq!(shorten("Abcdefghijklmnop", 8), "Abcdefg…");
    }

    #[test]
    fn choosing_a_day_on_the_strip_and_coming_back() {
        let (mut app, _) = App::new(true);
        let next = app.now.date() + chrono::Days::new(1);
        let _ = app.update(Msg::TodayDay(Some(next)));
        assert_eq!(app.today_day, Some(next));
        let _ = app.update(Msg::TodayDay(Some(app.now.date())));
        assert_eq!(app.today_day, None);
        let _ = app.update(Msg::TodayDay(Some(next)));
        let _ = app.update(Msg::Section(ASSIGNMENTS));
        assert_eq!(app.today_day, None);
    }
}
