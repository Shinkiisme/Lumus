// Only the selected instance is edited here. Google owns recurrence rules and guest lists.
use super::*;
use iced::widget::column;

#[derive(Default)]
pub(crate) struct Draft {
    event: bridge::RowData,
    pub(super) fields: [String; 4],
    pub(super) deleting: bool,
    pub(super) error: bool,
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
    pub(super) fn command(&self) -> Option<String> {
        let mut e = self.event.clone();
        if self.deleting {
            e.deleted = true;
        } else {
            e.title = self.fields[0].trim().to_owned();
            e.start = time(&self.fields[1])?;
            e.end = time(&self.fields[2])?;
            e.location = self.fields[3].trim().to_owned();
            e.body().ok()?;
        }
        Some(format!("event:{}", serde_json::to_string(&e).ok()?))
    }
}
impl App {
    pub fn google_editor(&self, p: Colors) -> Option<El<'_>> {
        let d = self.google_draft.as_ref()?;
        let input = |n: usize, h: &str| {
            text_input(h, &d.fields[n])
                .on_input(move |v| Msg::Google(Action::Field(n, v)))
                .size(14)
        };
        let button =
            |s: &str, a: Action| p.text_action(label(s.to_owned(), 14, p.blue), Msg::Google(a));
        let mut c = column![label(
            if d.deleting {
                "Xoá sự kiện này?"
            } else if d.event.series.is_empty() {
                "Sự kiện Lumus"
            } else {
                "Sửa lần này"
            },
            16,
            p.ink
        )]
        .spacing(8);
        if !d.deleting {
            c = c
                .push(input(0, "Tên sự kiện"))
                .push(row![input(1, "Bắt đầu"), input(2, "Kết thúc")].spacing(8))
                .push(label(
                    "Ngày/tháng/năm giờ:phút. Bỏ giờ nếu cả ngày, ngày kết thúc không tính.",
                    13,
                    p.muted,
                ))
                .push(input(3, "Địa điểm"));
        }
        if d.error {
            c = c.push(label("Kiểm tra tên và thời gian sự kiện.", 14, p.danger));
        }
        let mut actions = row![
            button(
                if d.deleting {
                    "Xác nhận xoá"
                } else {
                    "Lưu"
                },
                Action::Save
            ),
            button("Huỷ", Action::Close)
        ]
        .spacing(12);
        if !d.event.id.is_empty() && !d.deleting {
            actions = actions.push(button("Xoá", Action::Delete));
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
        Some(c.push(actions).into())
    }
}
