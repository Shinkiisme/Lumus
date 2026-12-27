// The Today page: what is still due today, exams today and tomorrow, unread notices, and
// a look at tomorrow. It only rearranges data the other sections already hold.
use super::*;
use crate::reminders::Notice;
use iced::widget::column;
use std::collections::{BTreeMap, BTreeSet};

const ATTENTION: usize = 3;
const TOMORROW_ROWS: usize = 3;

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
    pub(super) drafts: usize,
    pub(super) late: usize,
    // Indexes into the recent notices: unread, at or after `since`, newest first.
    pub(super) notices: Vec<usize>,
}

#[cfg(test)]
pub(super) fn plan<'a>(
    items: &'a [Item],
    notices: &[Notice],
    read: &BTreeSet<String>,
    now: NaiveDateTime,
    since: i64,
) -> Plan<'a> {
    plan_with(items.iter(), notices, read, now, since)
}

pub(super) fn plan_with<'a>(
    items: impl Iterator<Item = &'a Item>,
    notices: &[Notice],
    read: &BTreeSet<String>,
    now: NaiveDateTime,
    since: i64,
) -> Plan<'a> {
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
    plan.drafts = plan
        .today
        .iter()
        .filter(|i| i.status == Status::Draft)
        .count();
    plan.late = plan.today.iter().filter(|i| i.due <= now).count();
    let since_day =
        chrono::DateTime::from_timestamp(since, 0).map(|t| t.with_timezone(&Local).date_naive());
    plan.notices = notices
        .iter()
        .enumerate()
        .filter(|(_, n)| {
            n.0 >= since
                && (n.1 != "Tin trường" || reminders::notice_day(n) >= since_day)
                && !read.contains(&notice_key(n))
        })
        .map(|(i, _)| i)
        .take(ATTENTION)
        .collect();
    plan
}

impl App {
    pub(super) fn today_page(&self, colors: Colors, t: f32) -> Column<'_, Msg> {
        let p = colors.entrance(stage(t, 0));
        let now = self.now;
        let cal_day = now.date();
        let next_cal_day = cal_day + chrono::Days::new(1);
        let since = now
            .and_local_timezone(Local)
            .earliest()
            .map_or(0, |at| at.timestamp())
            - 86_400;
        let plan = plan_with(
            self.items
                .iter()
                .filter(|i| i.site == agenda::PERSONAL || self.uses(i.site))
                .filter(|i| !self.completed.contains(&i.completion_key())),
            &self.notices,
            &self.read,
            now,
            since,
        );
        let exams_today = self.exams_on(cal_day);
        let exams_tomorrow = self.exams_on(next_cal_day);
        let exam_count = exams_tomorrow.len();
        // A lesson that has ended is no longer news.
        let today_slots = self.lessons_on(cal_day);
        let next_slots = self.lessons_on(next_cal_day);
        let finished = self.items.iter().filter(|i| {
            (i.site == agenda::PERSONAL || self.uses(i.site))
                && self.display_status(i) == Status::Submitted
        });
        let ended = [(cal_day, &today_slots), (next_cal_day, &next_slots)]
            .into_iter()
            .flat_map(|(day, slots)| slots.iter().map(move |l| (day, l)))
            .filter(|(day, l)| self.completed.contains(&lesson_key(*day, l)));
        let mut count = 0;
        let mut done = BTreeMap::<NaiveDate, Vec<El<'static>>>::new();
        for (day, l) in ended {
            count += 1;
            if self.show_done {
                let details = format!(
                    "Buổi học · {} – {}",
                    l.start.format("%H:%M"),
                    l.end.format("%H:%M")
                );
                done.entry(day).or_default().push(completed_row(
                    colors,
                    l.name.to_string(),
                    details,
                    None,
                    Some(Msg::Complete(lesson_key(day, l), false)),
                ));
            }
        }
        for i in finished {
            count += 1;
            if self.show_done {
                done.entry(i.due.date()).or_default().push(completed_task(
                    colors,
                    i,
                    false,
                    self.classroom.status(i),
                ));
            }
        }
        let lessons: Vec<_> = today_slots
            .into_iter()
            .filter(|l| {
                cal_day.and_time(l.end) > now && !self.completed.contains(&lesson_key(cal_day, l))
            })
            .collect();
        let held = lessons.iter().filter(|l| !l.off).count();
        let tomorrow_lessons: Vec<_> = next_slots
            .into_iter()
            .filter(|l| !l.off && !self.completed.contains(&lesson_key(next_cal_day, l)))
            .collect();
        let free = plan.today.is_empty() && lessons.is_empty() && exams_today.is_empty();
        let palette = self.subject_palette(
            cal_day,
            lessons.iter().chain(&tomorrow_lessons).map(|c| c.name),
        );
        let changes = self.changes_to_show();

        let mut parts = vec![if !plan.today.is_empty() {
            format!("Hôm nay còn {} việc", plan.today.len())
        } else if held > 0 || !exams_today.is_empty() {
            "Không còn deadline hôm nay".to_owned()
        } else {
            "Hôm nay không còn việc nào".to_owned()
        }];
        if plan.late > 0 {
            parts.push(format!("{} đã quá hạn", plan.late));
        }
        if plan.drafts > 0 {
            parts.push(format!("{} bản nháp", plan.drafts));
        }
        if held > 0 {
            parts.push(format!("{held} buổi học"));
        }
        if !exams_today.is_empty() {
            parts.push(format!("{} ca thi", exams_today.len()));
        }
        let title = format!(
            "{}, {} tháng {}",
            weekday(cal_day),
            cal_day.day(),
            cal_day.month()
        );
        let heading = |name: &'static str, p: Colors| {
            column![
                space().height(28),
                label(name, 16, p.ink).font(BOLD),
                space().height(10)
            ]
        };
        let mut head_row = row![
            label(title, if self.width < 850. { 22 } else { 28 }, p.ink)
                .font(BOLD)
                .width(Fill)
        ]
        .align_y(Center);
        head_row = head_row.spacing(6).push(filter_button(
            p,
            format!("Đã xong · {count}"),
            self.show_done,
            Msg::ShowDone,
        ));
        if self.width < 940. {
            head_row = head_row.push(
                p.btn(
                    row![
                        icon("today", 14, p.blue),
                        label("Mở lịch", 14, p.blue).font(BOLD)
                    ]
                    .spacing(6)
                    .align_y(Center),
                    Msg::Planner,
                    p.next,
                ),
            );
        }
        let mut page = column![container(head_row).center_y(48)].width(Fill);
        if self.show_done {
            if done.is_empty() {
                page = page.push(label("Chưa có mục nào đã xong.", 14, p.muted));
            }
            for (day, entries) in done {
                page = page
                    .push(label(day.format("%d/%m").to_string(), 14, p.muted).font(BOLD))
                    .push(p.settings_group(entries));
            }
        }
        page = if free {
            page.push(
                container(
                    row![
                        icon("done", 16, p.blue),
                        label("Hôm nay không có lịch học hay deadline nào", 14, p.muted)
                    ]
                    .spacing(8)
                    .align_y(Center),
                )
                .width(Fill)
                .padding([10, 12])
                .style(move |_| panel(p.next, 10)),
            )
        } else {
            page.push(label(parts.join(", "), 16, p.muted))
        };
        if !self.insight.active()
            && let Some(panel) = self.insight_panel(p)
        {
            page = page.push(space().height(10)).push(panel);
        }
        if let Some(editor) = self.google_editor(p) {
            page = page.push(space().height(12)).push(editor);
        }
        let google_today = self.google_on(cal_day);
        if !google_today.is_empty() {
            let mut gcols = Column::new().spacing(4);
            for e in google_today {
                gcols = gcols.push(self.google_chip(p, e));
            }
            page = page
                .push(heading("Sự kiện Google Calendar", p))
                .push(p.settings_group(vec![container(gcols).padding([8, 12]).width(Fill).into()]));
        }
        if self.width < 940. {
            page = page.push(space().height(6)).push(self.assignment_sync(p));
        }
        if !self.classroom.connected() && SITES.into_iter().any(|site| self.waiting(site)) {
            page = page.push(space().height(12)).push(
                Row::with_children(self.connect_buttons(p))
                    .spacing(8)
                    .wrap(),
            );
        } else if !self.preview
            && !self.classroom.connected()
            && !SITES.iter().any(|s| self.uses(*s))
        {
            page = page.push(space().height(12)).push(self.state_block(
                p,
                "refresh",
                "Bạn đã tắt đồng bộ Courses",
                Some("Bật lại trong Cài đặt để xem bài tập.".into()),
                Some(row![p.btn(
                    label("Mở Cài đặt", 14, p.blue),
                    Msg::Settings,
                    p.next
                )]),
            ));
        }
        if self.busy && self.items.is_empty() {
            page = page.push(space().height(16)).push(self.skeleton(p));
        }
        if let Some(message) = self.error.as_deref() {
            page = page.push(space().height(12)).push(self.notice(p, message));
        }

        let mut index = 0;
        let mut next_alpha = || {
            index += 1;
            self.row_alpha(t, index - 1)
        };

        if !plan.today.is_empty() {
            let rows = plan
                .today
                .iter()
                .enumerate()
                .map(|(n, i)| {
                    today_task_row(
                        colors.fade(next_alpha()),
                        i,
                        self.classroom.status(i),
                        now,
                        n == plan.late,
                        false,
                    )
                })
                .collect();
            page = page
                .push(heading("Cần làm hôm nay", p))
                .push(p.settings_group(rows));
        }

        if !lessons.is_empty() {
            let rows = lessons
                .iter()
                .map(|c| lesson_row(colors.fade(next_alpha()), c, cal_day, now, &palette))
                .collect();
            page = page
                .push(heading("Lịch học", p))
                .push(p.settings_group(rows));
        }

        if !changes.is_empty() {
            let mut rows = Vec::new();
            for (i, a) in changes {
                let alpha = next_alpha();
                let p = colors.fade(alpha);
                let pending = a.state == adjust::State::Pending;
                let mut actions = row![].spacing(8).align_y(Center);
                if pending {
                    if a.missing_time() {
                        actions = actions
                            .push(label("Thiếu giờ cụ thể — xem bài gốc", 13, p.muted))
                            .push(p.text_action(
                                label("Bỏ qua", 14, p.muted),
                                Msg::Adjust(adjust::Action::Dismiss(i)),
                            ));
                    } else {
                        actions = actions
                            .push(p.btn(
                                label("Áp dụng", 14, p.blue).font(BOLD),
                                Msg::Adjust(adjust::Action::Accept(i)),
                                p.next,
                            ))
                            .push(p.text_action(
                                label("Bỏ qua", 14, p.muted),
                                Msg::Adjust(adjust::Action::Dismiss(i)),
                            ));
                    }
                } else {
                    actions = actions
                        .push(p.btn(
                            label("Đã hiểu", 14, p.blue).font(BOLD),
                            Msg::Adjust(adjust::Action::Acknowledge(i)),
                            p.next,
                        ))
                        .push(p.text_action(
                            label("Hoàn tác", 14, p.muted),
                            Msg::Adjust(adjust::Action::Dismiss(i)),
                        ));
                }
                if !a.link.is_empty() {
                    actions = actions.push(
                        p.text_action(
                            row![label("Bài gốc", 14, p.muted), icon("open", 13, p.muted)]
                                .spacing(5)
                                .align_y(Center),
                            Msg::Open(a.link.clone()),
                        ),
                    );
                }
                let mut card_col = column![
                    label(
                        if pending {
                            "Cần xác nhận"
                        } else {
                            if a.auto {
                                "Đã tự cập nhật"
                            } else {
                                "Đã áp dụng"
                            }
                        },
                        12,
                        if pending {
                            self.amber().scale_alpha(p.ink.a)
                        } else {
                            p.muted
                        }
                    )
                    .font(BOLD),
                    label(&a.name, 16, p.ink).font(BOLD),
                    label(a.summary(), 14, p.ink),
                ]
                .spacing(4)
                .width(Fill);
                if !a.quote.is_empty() {
                    card_col = card_col.push(label(format!("“{}”", a.quote), 13, p.muted));
                }
                card_col = card_col.push(space().height(2)).push(actions.wrap());
                rows.push(
                    container(card_col)
                        .padding(row_padding(13., 14., alpha))
                        .into(),
                );
            }
            page = page
                .push(heading("Thay đổi lịch", p))
                .push(p.settings_group(rows));
        }

        if !exams_today.is_empty() || exam_count > 0 {
            let rows = exams_today
                .into_iter()
                .chain(exams_tomorrow)
                .map(|exam| today_exam_row(colors.fade(next_alpha()), exam, cal_day))
                .collect();
            page = page
                .push(heading("Lịch thi", p))
                .push(p.settings_group(rows));
        }

        if !plan.notices.is_empty() {
            let mut rows = Vec::new();
            for &n in &plan.notices {
                let alpha = next_alpha();
                let p = colors.fade(alpha);
                let (at, kind, body, _, _) = &self.notices[n];
                let time = chrono::DateTime::from_timestamp(*at, 0)
                    .filter(|_| kind != "Tin trường")
                    .map(|t| {
                        let local = t.with_timezone(&Local);
                        if local.date_naive() < cal_day {
                            format!("Hôm qua {}", local.format("%H:%M"))
                        } else {
                            local.format("%H:%M").to_string()
                        }
                    })
                    .unwrap_or_default();
                let entry = notice_summary(p, kind, body);
                rows.push(
                    p.settings_btn(
                        row![entry, label(time, 14, p.muted)]
                            .spacing(16)
                            .align_y(Center),
                        Msg::Read(n),
                    )
                    .width(Fill)
                    .padding(row_padding(13., 14., alpha))
                    .into(),
                );
            }
            page = page
                .push(space().height(28))
                .push(
                    row![
                        label("Cần chú ý", 16, p.ink).font(BOLD).width(Fill),
                        p.text_action(label("Xem tất cả", 14, p.blue), Msg::Inbox)
                    ]
                    .align_y(Center),
                )
                .push(space().height(10))
                .push(p.settings_group(rows));
        }

        let mut tomorrow = vec![];
        if !tomorrow_lessons.is_empty() {
            tomorrow.push(format!("{} buổi học", tomorrow_lessons.len()));
        }
        let personal = plan
            .tomorrow
            .iter()
            .filter(|i| i.site == agenda::PERSONAL)
            .count();
        let (group, unit) = if personal == 0 {
            ("Deadline", "deadline")
        } else if personal == plan.tomorrow.len() {
            ("Việc riêng", "việc riêng")
        } else {
            ("Việc cần làm", "việc")
        };
        if !plan.tomorrow.is_empty() {
            tomorrow.push(format!("{} {unit}", plan.tomorrow.len()));
        }
        if exam_count > 0 {
            tomorrow.push(format!("{exam_count} ca thi ở trên"));
        }
        if tomorrow.is_empty() {
            tomorrow.push("Ngày mai chưa có việc nào".into());
        }
        let subgroup = |name| {
            column![
                space().height(16),
                label(name, 13, p.muted).font(BOLD),
                space().height(6)
            ]
        };
        page = page
            .push(space().height(28))
            .push(
                row![
                    label("Ngày mai", 16, p.ink).font(BOLD),
                    label(
                        format!(
                            "{}, {}",
                            weekday(next_cal_day),
                            next_cal_day.format("%d/%m")
                        ),
                        14,
                        p.muted
                    )
                ]
                .spacing(10)
                .align_y(Center),
            )
            .push(space().height(6))
            .push(label(tomorrow.join(", "), 14, p.muted));
        if show_tomorrow_lessons(lessons.is_empty(), !tomorrow_lessons.is_empty()) {
            let rows = tomorrow_lessons
                .iter()
                .map(|c| lesson_row(colors.fade(next_alpha()), c, next_cal_day, now, &palette))
                .collect();
            page = page.push(subgroup("Lịch học")).push(p.settings_group(rows));
        }
        if !plan.tomorrow.is_empty() {
            let rows = plan
                .tomorrow
                .iter()
                .take(TOMORROW_ROWS)
                .map(|i| {
                    today_task_row(
                        colors.fade(next_alpha()),
                        i,
                        self.classroom.status(i),
                        now,
                        false,
                        false,
                    )
                })
                .collect();
            page = page.push(subgroup(group)).push(p.settings_group(rows));
            if plan.tomorrow.len() > TOMORROW_ROWS {
                page = page.push(space().height(6)).push(p.text_action(
                    label(
                        format!("Xem cả {} việc trong Deadline", plan.tomorrow.len()),
                        14,
                        p.blue,
                    ),
                    Msg::Section(ASSIGNMENTS),
                ));
            }
        }
        // Show upcoming work and the nearest exam (2..=14 days) even when today still has items.
        let ahead = upcoming(
            self.items
                .iter()
                .filter(|i| i.site == agenda::PERSONAL || self.uses(i.site))
                .filter(|i| !self.completed.contains(&i.completion_key())),
            now,
        );
        let exam = (2..=14)
            .map(|d| cal_day + chrono::Days::new(d))
            .find_map(|d| self.exams_on(d).into_iter().next());
        let mut rows: Vec<_> = ahead
            .iter()
            .map(|i| {
                today_task_row(
                    colors.fade(next_alpha()),
                    i,
                    self.classroom.status(i),
                    now,
                    false,
                    true,
                )
            })
            .collect();
        if let Some(exam) = exam {
            let pos = ahead.partition_point(|i| i.due <= exam.0);
            rows.insert(
                pos,
                today_exam_row(colors.fade(next_alpha()), exam, cal_day),
            );
        }
        if !rows.is_empty() {
            let target = if ahead.is_empty() { EXAMS } else { ASSIGNMENTS };
            page = page
                .push(space().height(28))
                .push(
                    row![
                        label("Sắp tới", 16, p.ink).font(BOLD).width(Fill),
                        p.text_action(label("Xem tất cả", 14, p.blue), Msg::Section(target))
                    ]
                    .align_y(Center),
                )
                .push(space().height(10))
                .push(p.settings_group(rows));
        }
        page
    }
}

fn lesson_kind(kind: &str) -> &str {
    match kind {
        "LT" => "Lý thuyết",
        "TH" => "Thực hành",
        _ => kind,
    }
}

fn today_remaining(i: &Item, now: NaiveDateTime) -> String {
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

fn time_column(p: Colors, top: String, bottom: String, accent: Color) -> Column<'static, Msg> {
    column![
        label(top, 15, accent).font(BOLD),
        label(bottom, 12, p.muted)
    ]
    .width(64)
    .align_x(iced::Right)
    .spacing(3)
}

fn row_info<'a>(p: Colors, title: &'a str, ink: Color, details: String) -> Column<'a, Msg> {
    column![
        label(title, 15, ink).font(BOLD),
        (!details.is_empty()).then(|| label(details, 13, p.muted))
    ]
    .spacing(4)
    .width(Fill)
}

fn pill(text: impl Into<String>, ink: Color, bg: Color) -> El<'static> {
    container(label(text.into(), 13, ink).font(BOLD))
        .padding([4, 9])
        .style(move |_| panel(bg, 12))
        .into()
}

fn lesson_key(day: NaiveDate, l: &adjust::Lesson<'_>) -> String {
    format!("l:{day}:{}:{}:{}:{}", l.start, l.kind, l.group, l.name)
}

fn lesson_row<'a>(
    p: Colors,
    c: &adjust::Lesson<'a>,
    day: NaiveDate,
    now: NaiveDateTime,
    palette: &BTreeMap<String, usize>,
) -> El<'a> {
    let live = !c.off && now >= day.and_time(c.start) && now < day.and_time(c.end);
    let ink = if c.off { p.muted } else { p.ink };
    let time = time_column(
        p,
        c.start.format("%H:%M").to_string(),
        c.end.format("%H:%M").to_string(),
        if live { p.blue } else { ink },
    );
    let accent = if c.off {
        p.rule
    } else {
        planner::subject_accent(p, palette, c.name).scale_alpha(p.ink.a)
    };
    let dot = container(space())
        .width(8)
        .height(8)
        .style(move |_| panel(accent, 4));
    let details = [c.note.unwrap_or(""), lesson_kind(c.kind), c.group]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    let info = row_info(p, c.name, ink, details);
    let room = portal::place(c.room);
    let content = row![
        if c.off {
            space().width(16).into()
        } else {
            completion_tick(
                p,
                Msg::Complete(lesson_key(day, c), true),
                "Đánh dấu đã kết thúc",
            )
        },
        time,
        container(dot).center_x(14),
        info,
        c.off.then(|| pill("Nghỉ", p.muted, p.hover)),
        live.then(|| pill("Đang học", p.blue, p.tint)),
        (!room.is_empty()).then(|| container(label(room, 13, ink).font(BOLD))
            .padding([4, 9])
            .style(move |_| panel(p.paper.scale_alpha(p.ink.a), 12)
                .border(border::rounded(12).width(1).color(p.line)))),
    ]
    .spacing(10)
    .align_y(Center);
    container(content)
        .width(Fill)
        .padding(row_padding(13., 14., p.ink.a))
        .into()
}

fn danger_pill(p: Colors, text: String) -> El<'static> {
    pill(
        text,
        p.danger,
        mix(p.sky.scale_alpha(p.ink.a), p.danger, 0.09),
    )
}

fn today_task_row<'a>(
    p: Colors,
    i: &'a Item,
    classroom_status: Option<&str>,
    now: NaiveDateTime,
    active: bool,
    show_date: bool,
) -> El<'a> {
    let personal = i.site == agenda::PERSONAL;
    let late = i.due <= now;
    let accent = if late {
        p.danger
    } else if active {
        p.blue
    } else {
        p.ink
    };
    let sub = if show_date {
        i.due.format("%d/%m").to_string()
    } else if personal {
        "Việc riêng".into()
    } else {
        "Hạn nộp".into()
    };
    let time = time_column(p, i.due.format("%H:%M").to_string(), sub, accent);
    let course = if personal && i.course.is_empty() {
        "Cá nhân"
    } else {
        &i.course
    };
    let night = night_note(i.due);
    let details = [
        course,
        if i.site == agenda::CLASSROOM {
            "Classroom"
        } else {
            ""
        },
        if let Some(status) = classroom_status {
            status
        } else if i.status != Status::Open {
            i.status.label().1
        } else {
            ""
        },
        night.as_deref().unwrap_or(""),
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join(" · ");
    let info = row_info(p, &i.title, p.ink, details);
    let text = today_remaining(i, now);
    let countdown = if late {
        danger_pill(p, text)
    } else if active {
        pill(text, p.blue, p.tint)
    } else {
        let (ink, bg) = match (personal, p.dark()) {
            (false, false) => (color!(0x9a4d09), color!(0xffefd9)),
            (false, true) => (color!(0xffbd78), color!(0x493222)),
            (true, false) => (color!(0x046c56), color!(0xdaf5ec)),
            (true, true) => (color!(0x69dbbb), color!(0x173e37)),
        };
        pill(text, ink.scale_alpha(p.ink.a), bg.scale_alpha(p.ink.a))
    };
    p.settings_btn(
        row![
            task_tick(p, i),
            time,
            container(planner::Mark::due(i).view(p)).center_x(14),
            info,
            countdown
        ]
        .spacing(10)
        .align_y(Center),
        Msg::Detail(i.key()),
    )
    .width(Fill)
    .padding(row_padding(13., 14., p.ink.a))
    .into()
}

fn today_exam_row<'a>(
    p: Colors,
    (at, name, details): (NaiveDateTime, &'a str, String),
    today: NaiveDate,
) -> El<'a> {
    let time = time_column(
        p,
        at.format("%d/%m").to_string(),
        at.format("%H:%M").to_string(),
        p.ink,
    );
    let info = row_info(p, name, p.ink, details);
    let when = if at.date() == today + chrono::Days::new(1) {
        "Ngày mai".into()
    } else {
        exams::countdown(at.date(), today)
    };
    p.settings_btn(
        row![
            time,
            container(planner::Mark::Exam.view(p)).center_x(14),
            info,
            danger_pill(p, when),
            icon("right", 15, p.muted)
        ]
        .spacing(10)
        .align_y(Center),
        Msg::Section(EXAMS),
    )
    .width(Fill)
    .padding(row_padding(13., 14., p.ink.a))
    .into()
}

fn show_tomorrow_lessons(today_lessons_empty: bool, tomorrow_lessons_not_empty: bool) -> bool {
    today_lessons_empty && tomorrow_lessons_not_empty
}

// Prefer this week, looking a week further only if it has no open work.
fn upcoming<'a>(items: impl Iterator<Item = &'a Item>, now: NaiveDateTime) -> Vec<&'a Item> {
    let day = now.date();
    let mut list: Vec<&Item> = items
        .filter(|i| i.status != Status::Submitted)
        .filter(|i| (2..=14).contains(&(study_day(i.due) - day).num_days()))
        .collect();
    list.sort_by_key(|i| i.due);
    let week = list.partition_point(|i| (study_day(i.due) - day).num_days() <= 7);
    if week > 0 {
        list.truncate(week);
    }
    list.truncate(TOMORROW_ROWS);
    list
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
    fn upcoming_prefers_this_week_then_falls_back_through_day_fourteen() {
        let now = item(0, "2026-12-01 12:00", Status::Open).due;
        let items = [
            item(7, "2026-12-08 12:00", Status::Open),
            item(2, "2026-12-03 12:00", Status::Draft),
            item(3, "2026-12-04 12:00", Status::Submitted),
            item(14, "2026-12-15 12:00", Status::Open),
            item(8, "2026-12-09 12:00", Status::Open),
            item(15, "2026-12-16 12:00", Status::Open),
        ];
        let ids = |start: usize| {
            upcoming(items[start..].iter(), now)
                .iter()
                .map(|i| i.id)
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(0), [2, 7]);
        assert_eq!(ids(2), [8, 14]);
        assert!(ids(5).is_empty());
    }

    #[test]
    fn show_tomorrow_lessons_only_when_today_has_no_remaining_lessons() {
        assert!(show_tomorrow_lessons(true, true));
        assert!(!show_tomorrow_lessons(false, true));
        assert!(!show_tomorrow_lessons(true, false));
        assert!(!show_tomorrow_lessons(false, false));
    }

    #[test]
    fn upcoming_still_returns_ahead_work_when_today_is_busy() {
        let now = item(0, "2026-12-19 15:42", Status::Open).due;
        let items = [
            item(1, "2026-12-20 00:00", Status::Open),
            item(2, "2026-12-20 23:59", Status::Open),
            item(3, "2026-12-27 23:59", Status::Open),
        ];
        let ids: Vec<_> = upcoming(items.iter(), now).iter().map(|i| i.id).collect();
        assert_eq!(ids, [3]);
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
        let items = vec![
            item(1, "2026-12-15 23:59", Status::Draft),
            item(2, "2026-12-15 09:00", Status::Open),
            item(3, "2026-12-15 21:00", Status::Submitted),
            // Midnight still counts as tonight.
            item(4, "2026-12-16 00:00", Status::Open),
            item(5, "2026-12-16 17:00", Status::Unknown),
            item(6, "2026-12-17 09:00", Status::Open),
            item(7, "2026-12-14 23:00", Status::Open),
        ];
        let plan = plan(&items, &[], &BTreeSet::new(), now, 0);
        let ids = |rows: &[&Item]| rows.iter().map(|i| i.id).collect::<Vec<_>>();
        assert_eq!(ids(&plan.today), [2, 1, 4]);
        assert_eq!(ids(&plan.tomorrow), [5]);
        assert_eq!(plan.drafts, 1);
        assert_eq!(plan.late, 1);
    }

    #[test]
    fn after_midnight_tomorrow_is_the_next_calendar_day() {
        let now = NaiveDateTime::parse_from_str("2026-12-20 01:55", "%Y-%m-%d %H:%M").unwrap();
        let items = vec![
            // Last night's work stays in Today until 05:00.
            item(1, "2026-12-19 20:00", Status::Open),
            item(2, "2026-12-20 00:30", Status::Open),
            // Due this evening: Today, not Ngày mai.
            item(3, "2026-12-20 21:00", Status::Open),
            item(4, "2026-12-21 09:00", Status::Open),
            item(5, "2026-12-22 12:00", Status::Open),
        ];
        let plan = plan(&items, &[], &BTreeSet::new(), now, 0);
        let ids = |rows: &[&Item]| rows.iter().map(|i| i.id).collect::<Vec<_>>();
        assert_eq!(ids(&plan.today), [1, 2, 3]);
        assert_eq!(ids(&plan.tomorrow), [4]);
        let ahead: Vec<_> = upcoming(items.iter(), now).iter().map(|i| i.id).collect();
        assert_eq!(ahead, [5]);
        assert_eq!(today_remaining(&items[4], now), "Còn 2 ngày");
    }

    #[test]
    fn only_recent_unread_notices_need_attention() {
        let now = NaiveDateTime::parse_from_str("2026-12-15 18:00", "%Y-%m-%d %H:%M").unwrap();
        let notice = |at: i64, body: &str| -> Notice {
            (
                at,
                "Bài tập mới".into(),
                body.into(),
                String::new(),
                String::new().into(),
            )
        };
        let mut stale = notice(450, "Bài cũ\nHọc vụ · 07/11/2026");
        stale.1 = "Tin trường".into();
        let notices = vec![
            notice(500, "a"),
            notice(400, "b"),
            notice(300, "c"),
            notice(200, "d"),
            notice(50, "old"),
        ];
        let read = BTreeSet::from([notice_key(&notices[1])]);
        let plan = plan(&[], &notices, &read, now, 100);
        assert_eq!(plan.notices, [0, 2, 3]);
        let since = now
            .and_local_timezone(Local)
            .earliest()
            .unwrap()
            .timestamp()
            - 86_400;
        stale.0 = since + 100;
        assert!(
            self::plan(&[], &[stale], &read, now, since)
                .notices
                .is_empty()
        );
    }
}
