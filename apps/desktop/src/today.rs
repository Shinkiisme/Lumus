// The Today page: what is still due today, exams today and tomorrow, unread notices, and
// a look at tomorrow. It only rearranges data the other sections already hold.
use super::*;
use crate::reminders::Notice;
use iced::widget::column;
use std::collections::BTreeSet;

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
    item.due > now || (item.status != Status::Submitted && study_day(item.due) == study_day(now))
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
    let today = study_day(now);
    let mut open: Vec<&Item> = items.filter(|i| i.status != Status::Submitted).collect();
    open.sort_by_key(|i| i.due);
    let mut plan = Plan::default();
    for i in open {
        let day = study_day(i.due);
        if day == today {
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
    plan.notices = notices
        .iter()
        .enumerate()
        .filter(|(_, n)| n.0 >= since && !read.contains(&notice_key(n)))
        .map(|(i, _)| i)
        .take(ATTENTION)
        .collect();
    plan
}

impl App {
    pub(super) fn today_page(&self, colors: Colors, t: f32) -> Column<'_, Msg> {
        let p = colors.entrance(stage(t, 0));
        let now = self.now;
        let day = study_day(now);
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
                .filter(|i| i.site == agenda::PERSONAL || self.uses(i.site)),
            &self.notices,
            &self.read,
            now,
            since,
        );
        let exams_today = self.exams_on(cal_day);
        let exams_tomorrow = self.exams_on(next_cal_day);
        // A lesson that has ended is no longer news.
        let lessons: Vec<_> = self
            .lessons_on(cal_day)
            .into_iter()
            .filter(|l| cal_day.and_time(l.end) > now)
            .collect();
        let held = lessons.iter().filter(|l| !l.off).count();
        let tomorrow_lessons: Vec<_> = self
            .lessons_on(next_cal_day)
            .into_iter()
            .filter(|l| !l.off)
            .collect();
        let lessons_tomorrow = tomorrow_lessons.len();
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
        let mut page = column![
            container(head_row).center_y(48),
            label(parts.join(", "), 16, p.muted),
        ]
        .width(Fill);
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
        if SITES.into_iter().any(|site| self.waiting(site)) {
            page = page.push(space().height(12)).push(
                Row::with_children(self.connect_buttons(p))
                    .spacing(8)
                    .wrap(),
            );
        } else if !self.preview && !SITES.iter().any(|s| self.uses(*s)) {
            page = page.push(space().height(12)).push(self.state_block(
                p,
                "refresh",
                "Bạn đang tắt đồng bộ mọi trang",
                Some("Bật nguồn Courses trong Cài đặt để xem bài tập.".into()),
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
            page = page
                .push(heading("Cần làm hôm nay", p))
                .push(self.today_rows(colors, &plan.today, &mut next_alpha, true, false));
        }

        if !lessons.is_empty() {
            page = page.push(heading("Lịch học", p));
            for (n, c) in lessons.iter().enumerate() {
                let alpha = next_alpha();
                let start = cal_day.and_time(c.start);
                let end = cal_day.and_time(c.end);
                let remain = if c.off {
                    "Nghỉ".to_owned()
                } else if now >= start {
                    format!("Đang học · đến {}", c.end.format("%H:%M"))
                } else {
                    format!("đến {}", c.end.format("%H:%M"))
                };
                let room = portal::place(c.room);
                let note = c.note.filter(|_| !c.off).unwrap_or("");
                let details = [note, c.kind, c.group, room.as_str()]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(", ");
                let row_colors = colors.fade(alpha * if c.off { 0.62 } else { 1. });
                page = page.push(self.timeline_row(
                    row_colors,
                    TimelineRow {
                        alpha,
                        at: start,
                        title: c.name,
                        subtitle: details,
                        remain,
                        // A lesson only says when; there is nothing to open.
                        action: None,
                        active: !c.off && now >= start && now < end,
                        show_date: false,
                        overdue: false,
                        expanded: false,
                        prev: n > 0,
                        next: n + 1 < lessons.len(),
                    },
                ));
            }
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
                            "Đã tự cập nhật"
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

        let exams: Vec<_> = exams_today
            .iter()
            .map(|e| (e, "Hôm nay"))
            .chain(exams_tomorrow.iter().map(|e| (e, "Ngày mai")))
            .collect();
        if !exams.is_empty() {
            page = page.push(heading("Lịch thi", p));
            for (n, ((at, name, details), when)) in exams.iter().enumerate() {
                let alpha = next_alpha();
                page = page.push(self.timeline_row(
                    colors.fade(alpha),
                    TimelineRow {
                        alpha,
                        at: *at,
                        title: name,
                        subtitle: details.clone(),
                        remain: (*when).into(),
                        action: Some(Msg::Section(EXAMS)),
                        active: false,
                        show_date: true,
                        overdue: false,
                        expanded: false,
                        prev: n > 0,
                        next: n + 1 < exams.len(),
                    },
                ));
            }
        }

        if !plan.notices.is_empty() {
            let mut rows = Vec::new();
            for &n in &plan.notices {
                let alpha = next_alpha();
                let p = colors.fade(alpha);
                let (at, kind, body, _, _) = &self.notices[n];
                let body = reminders::tidy(body);
                let (title, source) = body.split_once('\n').unwrap_or((&body, ""));
                let time = chrono::DateTime::from_timestamp(*at, 0)
                    .map(|t| {
                        let local = t.with_timezone(&Local);
                        if local.date_naive() < cal_day {
                            format!("Hôm qua {}", local.format("%H:%M"))
                        } else {
                            local.format("%H:%M").to_string()
                        }
                    })
                    .unwrap_or_default();
                let mut entry = column![
                    label(kind, 12, p.muted).font(BOLD),
                    label(title.to_owned(), 16, p.ink).font(BOLD)
                ]
                .spacing(4)
                .width(Fill);
                if !source.is_empty() {
                    entry = entry.push(label(source.to_owned(), 14, p.muted));
                }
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
        if !plan.tomorrow.is_empty() {
            tomorrow.push(format!("{} việc", plan.tomorrow.len()));
        }
        if lessons_tomorrow > 0 {
            tomorrow.push(format!("{lessons_tomorrow} buổi học"));
        }
        page = page.push(heading("Ngày mai", p)).push(label(
            if tomorrow.is_empty() {
                if !exams_tomorrow.is_empty() {
                    "Không có hạn nộp hay buổi học nào khác (có ca thi ở trên).".to_owned()
                } else {
                    "Ngày mai chưa có việc nào".to_owned()
                }
            } else {
                tomorrow.join(", ")
            },
            14,
            p.muted,
        ));
        // With today done, tomorrow's lessons are what to get ready for: where and when.
        let free = plan.today.is_empty() && lessons.is_empty() && exams_today.is_empty();
        if free && !tomorrow_lessons.is_empty() {
            page = page.push(space().height(10));
            for (n, c) in tomorrow_lessons.iter().enumerate() {
                let alpha = next_alpha();
                let room = portal::place(c.room);
                let details = [c.note.unwrap_or(""), c.kind, c.group, room.as_str()]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(", ");
                page = page.push(self.timeline_row(
                    colors.fade(alpha),
                    TimelineRow {
                        alpha,
                        at: next_cal_day.and_time(c.start),
                        title: c.name,
                        subtitle: details,
                        remain: format!("đến {}", c.end.format("%H:%M")),
                        // A lesson only says when; there is nothing to open.
                        action: None,
                        active: false,
                        show_date: false,
                        overdue: false,
                        expanded: false,
                        prev: n > 0,
                        next: n + 1 < tomorrow_lessons.len(),
                    },
                ));
            }
        }
        if !plan.tomorrow.is_empty() {
            let shown = &plan.tomorrow[..plan.tomorrow.len().min(TOMORROW_ROWS)];
            let mut rows = self.today_rows(colors, shown, &mut next_alpha, false, false);
            rows = column![space().height(10), rows];
            page = page.push(rows);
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
        // A free day is the time to start what is due later in the week.
        if free {
            let ahead = upcoming(
                self.items
                    .iter()
                    .filter(|i| i.site == agenda::PERSONAL || self.uses(i.site)),
                now,
            );
            let exam = (2..=14)
                .map(|d| cal_day + chrono::Days::new(d))
                .find_map(|d| self.exams_on(d).into_iter().next());
            // The exam and the work in one line of time, each with how many days are left.
            let mut rows: Vec<(NaiveDateTime, &str, String, Msg)> = ahead
                .iter()
                .map(|i| {
                    (
                        i.due,
                        i.title.as_str(),
                        i.course.clone(),
                        Msg::Detail(i.key()),
                    )
                })
                .collect();
            if let Some((at, name, details)) = exam {
                rows.push((at, name, details, Msg::Section(EXAMS)));
            }
            rows.sort_by_key(|r| r.0);
            if !rows.is_empty() {
                let far = rows.iter().any(|r| (study_day(r.0) - day).num_days() > 7);
                page = page.push(heading(
                    if far {
                        "Sắp tới"
                    } else {
                        "Làm trước cho tuần này"
                    },
                    p,
                ));
            }
            let count = rows.len();
            for (n, (at, title, subtitle, action)) in rows.into_iter().enumerate() {
                let alpha = next_alpha();
                page = page.push(self.timeline_row(
                    colors.fade(alpha),
                    TimelineRow {
                        alpha,
                        at,
                        title,
                        subtitle,
                        remain: exams::countdown(study_day(at), day),
                        action: Some(action),
                        active: false,
                        show_date: true,
                        overdue: false,
                        expanded: false,
                        prev: n > 0,
                        next: n + 1 < count,
                    },
                ));
            }
        }
        page.max_width(680)
    }
    fn today_rows<'a>(
        &self,
        colors: Colors,
        rows: &[&'a Item],
        alpha: &mut dyn FnMut() -> f32,
        first_active: bool,
        // The line continues from rows above, such as tomorrow's lessons.
        joined: bool,
    ) -> Column<'a, Msg> {
        let now = self.now;
        let mut list = Column::new().width(Fill);
        let mut active = first_active;
        for (n, i) in rows.iter().enumerate() {
            let alpha = alpha();
            let p = colors.fade(alpha);
            let late = i.due <= now;
            let mut subtitle = if i.site == agenda::PERSONAL && i.course.is_empty() {
                "Cá nhân".to_owned()
            } else {
                i.course.clone()
            };
            if i.status != Status::Open {
                if !subtitle.is_empty() {
                    subtitle.push_str(", ");
                }
                subtitle.push_str(task_label(i).1);
            }
            list = list.push(self.timeline_row(
                p,
                TimelineRow {
                    alpha,
                    at: i.due,
                    title: &i.title,
                    subtitle,
                    remain: if late {
                        "Đã quá hạn".into()
                    } else {
                        remaining(i, now)
                    },
                    action: Some(Msg::Detail(i.key())),
                    active: active && !late,
                    show_date: false,
                    overdue: late,
                    expanded: false,
                    prev: n > 0 || joined,
                    next: n + 1 < rows.len(),
                },
            ));
            // The first row still to do is the one to look at, as in the Deadline list.
            active &= late;
        }
        list
    }
}

// Open work due after tomorrow and within the week, soonest first.
fn upcoming<'a>(items: impl Iterator<Item = &'a Item>, now: NaiveDateTime) -> Vec<&'a Item> {
    let day = study_day(now);
    let mut list: Vec<&Item> = items
        .filter(|i| i.status != Status::Submitted)
        .filter(|i| (2..=7).contains(&(study_day(i.due) - day).num_days()))
        .collect();
    list.sort_by_key(|i| i.due);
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
            description: String::new(),
            page: String::new(),
            links: vec![],
        }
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
    fn only_recent_unread_notices_need_attention() {
        let now = NaiveDateTime::parse_from_str("2026-12-15 18:00", "%Y-%m-%d %H:%M").unwrap();
        let notice = |at: i64, body: &str| -> Notice {
            (
                at,
                "Bài tập mới".into(),
                body.into(),
                String::new(),
                String::new(),
            )
        };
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
    }
}
