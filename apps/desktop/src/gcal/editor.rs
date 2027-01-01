// Only the selected instance is edited here. Google owns recurrence rules and guest lists.
use super::*;
use iced::widget::column;

#[derive(Default)]
pub(crate) struct Draft {
    event: bridge::RowData,
    pub(super) fields: [String; 4],
    pub(super) deleting: bool,
    pub(super) saving: bool,
    pub(super) error: Option<&'static str>,
}

fn display(s: &str) -> String {
    if let Ok(t) = s.parse::<NaiveDateTime>() {
        return t.format("%d/%m/%Y %H:%M").to_string();
    }
    s.parse::<NaiveDate>()
        .map(|d| d.format("%d/%m/%Y").to_string())
        .unwrap_or_default()
}
fn time(s: &str) -> Option<String> {
    NaiveDateTime::parse_from_str(s.trim(), "%d/%m/%Y %H:%M")
        .map(|t| t.format("%Y-%m-%dT%H:%M:%S").to_string())
        .or_else(|_| NaiveDate::parse_from_str(s.trim(), "%d/%m/%Y").map(|d| d.to_string()))
        .ok()
}
impl Draft {
    pub fn new(event: bridge::RowData) -> Self {
        let fields = [
            event.title.clone(),
            display(&event.start),
            display(&event.end),
            event.location.clone(),
        ];
        Self {
            event,
            fields,
            ..Self::default()
        }
    }
    pub(super) fn command(&self) -> Result<String> {
        let mut e = self.event.clone();
        if self.deleting {
            e.deleted = true;
        } else {
            e.title = self.fields[0].trim().to_owned();
            e.start = time(&self.fields[1]).ok_or("Kiểm tra tên và thời gian sự kiện.")?;
            e.end = time(&self.fields[2]).ok_or("Kiểm tra tên và thời gian sự kiện.")?;
            e.location = self.fields[3].trim().to_owned();
            e.body()?;
        }
        let json = serde_json::to_string(&e).map_err(|_| "Kiểm tra tên và thời gian sự kiện.")?;
        let cmd = format!("event:{json}");
        bridge::valid_draft(&cmd)?;
        Ok(cmd)
    }
}
impl App {
    pub fn google_editor(&self, p: Colors) -> Option<El<'_>> {
        let d = self.google_draft.as_ref()?;
        let invalid = d.error.is_some();
        let mut grid = None;
        let mut input = |n: usize, title: &'static str, hint: &'static str| {
            let input = text_input(hint, &d.fields[n])
                .on_submit(Msg::Google(Action::Save))
                .size(14)
                .padding([9, 12])
                .style(p.nested_input_style(invalid));
            let on_input = move |v| Msg::Google(Action::Field(n, v));
            column![
                label(title, 12, p.muted).font(BOLD),
                if matches!(n, 1 | 2) {
                    let (pick, calendar) = self.date_picker(
                        p,
                        DateField::Google(n),
                        &d.fields[n],
                        exams::DATE_TIME,
                        |day| on_input(date_input::with_day(&d.fields[n], exams::DATE_TIME, day)),
                    );
                    if calendar.is_some() {
                        grid = calendar;
                    }
                    row![
                        date_input(input, &d.fields[n], exams::DATE_TIME, on_input),
                        pick
                    ]
                    .spacing(4)
                    .align_y(Center)
                    .into()
                } else {
                    El::from(input.on_input(on_input))
                }
            ]
            .spacing(4)
            .width(Fill)
        };
        let mut c = column![
            row![
                label(
                    if d.deleting {
                        "Xoá sự kiện này?"
                    } else if d.event.series.is_empty() {
                        "Sự kiện Lumus"
                    } else {
                        "Sửa lần này"
                    },
                    16,
                    p.ink
                )
                .font(BOLD)
                .width(Fill),
                p.tip(p.square("close", Msg::Google(Action::Close)), "Đóng (Esc)")
            ]
            .align_y(Center)
            .spacing(8)
        ]
        .spacing(10);
        if !d.deleting {
            let location = input(3, "Địa điểm", "Không bắt buộc");
            c = c
                .push(input(0, "Tên sự kiện", "Nhập tên sự kiện"))
                .push(
                    row![
                        input(1, "Bắt đầu", "dd/mm/yyyy hh:mm"),
                        input(2, "Kết thúc", "dd/mm/yyyy hh:mm")
                    ]
                    .spacing(10),
                )
                .extend(grid)
                .push(label(
                    "Định dạng dd/mm/yyyy hh:mm. Bỏ giờ nếu cả ngày (ngày kết thúc không tính).",
                    12,
                    p.muted,
                ))
                .push(location);
        }
        if let Some(err) = d.error {
            c = c.push(label(err, 14, p.danger));
        }
        let mut actions = row![
            p.text_action(label("Huỷ", 14, p.muted), Msg::Google(Action::Close)),
            if d.deleting {
                p.danger_btn(
                    label("Xác nhận xoá", 14, p.danger),
                    Msg::Google(Action::Save),
                )
                .into()
            } else {
                El::from(submission_ui::primary(p, "Lưu", Msg::Google(Action::Save)))
            }
        ]
        .align_y(Center)
        .spacing(10);
        if !d.event.id.is_empty() && !d.deleting {
            actions = actions
                .push(p.text_action(label("Xoá", 14, p.danger), Msg::Google(Action::Delete)));
            if !d.event.link.is_empty() {
                actions = actions.push(p.text_action(
                    label(
                        if d.event.series.is_empty() {
                            "Mở trên Google"
                        } else {
                            "Sửa cả chuỗi trên Google"
                        },
                        14,
                        p.blue,
                    ),
                    Msg::Open(d.event.link.clone()),
                ));
            }
        }
        Some(
            container(
                column![
                    container(scroll_with_fade(p.paper, 20., c))
                        .max_height((self.height - 200.).max(160.)),
                    row![gap(), actions]
                ]
                .spacing(10)
                .padding(padding::right(14)),
            )
            .id("google-editor")
            .padding(16)
            .width(Fill)
            .style(move |_| p.surface(12))
            .into(),
        )
    }
}
