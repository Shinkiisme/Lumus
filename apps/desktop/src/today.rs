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

pub(super) fn plan<'a>(
    items: &'a [Item],
    notices: &[Notice],
    read: &BTreeSet<String>,
    now: NaiveDateTime,
    since: i64,
) -> Plan<'a> {
    let today = study_day(now);
    let mut open: Vec<&Item> = items
        .iter()
        .filter(|i| i.status != Status::Submitted)
        .collect();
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
        let next_day = day + chrono::Days::new(1);
        let since = now
            .and_local_timezone(Local)
            .earliest()
            .map_or(0, |at| at.timestamp())
            - 86_400;
        let plan = plan(&self.items, &self.notices, &self.read, now, since);
        let exams_today = self.exams_on(day);
        let exams_tomorrow = self.exams_on(next_day);

        let mut parts = vec![if plan.today.is_empty() {
            "Hôm nay không còn việc nào".to_owned()
        } else {
            format!("Hôm nay còn {} việc", plan.today.len())
        }];
        if plan.late > 0 {
            parts.push(format!("{} đã quá hạn", plan.late));
        }
        if plan.drafts > 0 {
            parts.push(format!("{} bản nháp", plan.drafts));
        }
        if !exams_today.is_empty() {
            parts.push(format!("{} ca thi", exams_today.len()));
        }
        let title = format!("{}, {} tháng {}", weekday(day), day.day(), day.month());
        let mut page = column![
            container(label(title, if self.width < 850. { 22 } else { 28 }, p.ink).font(BOLD))
                .center_y(48),
            label(parts.join(" · "), 16, p.muted),
        ]
        .width(Fill);
        if self.width < 940. {
            page = page.push(space().height(6)).push(self.assignment_sync(p));
        }
        if let Some(message) = self.error.as_deref() {
            page = page.push(space().height(12)).push(self.notice(p, message));
        }

        let mut index = 0;
        let mut next_alpha = || {
            index += 1;
            self.row_alpha(t, index - 1)
        };
        let heading = |name: &'static str, p: Colors| {
            column![
                space().height(28),
                label(name, 16, p.ink).font(BOLD),
                space().height(10)
            ]
        };

        if !plan.today.is_empty() {
            page = page
                .push(heading("Cần làm hôm nay", p))
                .push(self.today_rows(colors, &plan.today, &mut next_alpha, true));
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
                        action: Msg::Section(EXAMS),
                        active: false,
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
                let (title, source) = body.split_once('\n').unwrap_or((body, ""));
                let time = chrono::DateTime::from_timestamp(*at, 0)
                    .map(|t| t.with_timezone(&Local).format("%H:%M").to_string())
                    .unwrap_or_default();
                let mut entry = column![
                    label(kind, 12, p.muted).font(BOLD),
                    label(title, 16, p.ink).font(BOLD)
                ]
                .spacing(4)
                .width(Fill);
                if !source.is_empty() {
                    entry = entry.push(label(source, 14, p.muted));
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
                .push(
                    row![
                        heading("Cần chú ý", p).width(Fill),
                        p.text_action(label("Xem tất cả", 14, p.blue), Msg::Inbox)
                    ]
                    .align_y(iced::Bottom),
                )
                .push(p.settings_group(rows));
        }

        let mut tomorrow = vec![];
        if !plan.tomorrow.is_empty() {
            tomorrow.push(format!("{} việc", plan.tomorrow.len()));
        }
        if !exams_tomorrow.is_empty() {
            tomorrow.push(format!("{} ca thi", exams_tomorrow.len()));
        }
        page = page.push(heading("Ngày mai", p)).push(label(
            if tomorrow.is_empty() {
                "Ngày mai chưa có việc nào".to_owned()
            } else {
                tomorrow.join(" · ")
            },
            14,
            p.muted,
        ));
        if !plan.tomorrow.is_empty() {
            let shown = &plan.tomorrow[..plan.tomorrow.len().min(TOMORROW_ROWS)];
            page = page.push(space().height(10)).push(self.today_rows(
                colors,
                shown,
                &mut next_alpha,
                false,
            ));
            if plan.tomorrow.len() > TOMORROW_ROWS {
                page = page.push(p.text_action(
                    label(
                        format!("Xem cả {} việc trong Deadline", plan.tomorrow.len()),
                        14,
                        p.blue,
                    ),
                    Msg::Section(ASSIGNMENTS),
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
                    subtitle.push_str("  ·  ");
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
                    action: Msg::Detail(i.key()),
                    active: active && !late,
                    prev: n > 0,
                    next: n + 1 < rows.len(),
                },
            ));
            // The first row still to do is the one to look at, as in the Deadline list.
            active &= late;
        }
        list
    }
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
