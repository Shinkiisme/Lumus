use super::*;
use crate::mcp::{self, Permissions};
use iced::widget::column;

pub(super) fn requests() -> impl iced::futures::Stream<Item = Msg> {
    iced::stream::channel(
        1,
        async |mut sender: iced::futures::channel::mpsc::Sender<Msg>| {
            std::thread::spawn(move || mcp::listen(|r| sender.try_send(Msg::Ai(r)).is_ok()));
            std::future::pending::<()>().await
        },
    )
}

#[derive(Clone, Debug)]
pub(super) enum Action {
    Open,
    Close,
    Enable,
    List,
    Details,
    Prepare,
    Schedule,
    Copy,
}
// What to paste into the AI app, with this copy of CourseFlow as the server.
fn config(preview: bool) -> String {
    // Sample data shows a typical path instead of this machine's folders.
    let exe = if preview {
        "/home/USERNAME/.local/bin/courseflow-poc".to_owned()
    } else {
        std::env::current_exe()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    // Written by hand: serde_json would sort "args" before "command".
    let exe = serde_json::to_string(&exe).unwrap_or_default();
    format!(
        "{{\n  \"mcpServers\": {{\n    \"courseflow\": {{\n      \"command\": {exe},\n      \"args\": [\"--mcp\"]\n    }}\n  }}\n}}"
    )
}
#[derive(Default)]
pub(super) struct Settings {
    pub open: bool,
    perms: Permissions,
    error: Option<&'static str>,
}
impl App {
    pub(super) fn ai_action(&mut self, action: Action) -> Task<Msg> {
        use Action::*;
        let mut next = self.ai.perms;
        match action {
            Open => {
                self.ai.open = true;
                self.ai.error = None;
                if !self.preview {
                    self.ai.perms = Permissions::load()
                }
                return Task::none();
            }
            Close => {
                self.ai.open = false;
                return Task::none();
            }
            Enable => next.enabled = !next.enabled,
            List => next.list = !next.list,
            Details => next.details = !next.details,
            Prepare => next.prepare = !next.prepare,
            Schedule => next.schedule = !next.schedule,
            Copy => return iced::clipboard::write(config(self.preview)),
        }
        if !self.preview
            && let Err(e) = next.save()
        {
            self.ai.error = Some(e);
            return Task::none();
        }
        self.ai.error = None;
        self.ai.perms = next;
        Task::none()
    }
    pub(super) fn ai_view(&self, p: Colors) -> El<'static> {
        use Action::*;
        let a = self.ai.perms;
        let option = |title: &'static str, on: bool, action| {
            let knob = container(space())
                .width(16)
                .height(16)
                .style(move |_| panel(if on { p.paper } else { p.muted }, 8));
            let track = container(knob)
                .width(36)
                .height(20)
                .padding(padding::left(if on { 18 } else { 2 }).top(2))
                .style(move |_| panel(if on { p.blue } else { p.hover }, 10));
            p.settings_btn(
                row![label(title, 16, p.ink).width(Fill), track]
                    .spacing(12)
                    .align_y(Center),
                Msg::AiSettings(action),
            )
            .padding([11, 14])
            .width(Fill)
            .into()
        };
        let header = row![
            p.square("left", Msg::AiSettings(Close)),
            label("Kết nối AI (MCP)", 22, p.ink).font(BOLD)
        ]
        .spacing(8)
        .align_y(Center);
        let about = "MCP cho phép trợ lý AI trên máy tính, như Claude Desktop, Cursor hay VS Code, hỏi CourseFlow về việc học của bạn. Ví dụ bạn gõ “Tuần này mình còn bài nào chưa nộp?”, trợ lý đọc danh sách từ CourseFlow rồi trả lời.";
        let notice = "Chỉ bật khi bạn dùng trợ lý AI. Mọi ứng dụng chạy trên tài khoản máy tính này đều dùng được những quyền bạn bật, và trợ lý có thể gửi dữ liệu đó tới máy chủ của hãng AI.";
        let mut page = column![
            header,
            label(about, 16, p.ink),
            label(notice, 14, p.muted),
            p.settings_group(vec![option("Cho phép kết nối AI", a.enabled, Enable)])
        ]
        .spacing(16)
        .max_width(680);
        if self.preview {
            page = page.push(label("Dữ liệu mẫu. Không mở kết nối thật.", 14, p.muted));
        }
        if let Some(e) = self.ai.error {
            page = page.push(label(e, 14, p.danger))
        }
        if a.enabled {
            let options = p.settings_group(vec![
                option("Xem danh sách bài tập và hạn nộp", a.list, List),
                option("Đọc yêu cầu của bài tập", a.details, Details),
                option("Chuẩn bị bài để tôi duyệt", a.prepare, Prepare),
                option(
                    "Đọc thông báo lớp và đề xuất đổi lịch học",
                    a.schedule,
                    Schedule,
                ),
            ]);
            let review = "Bạn chọn tệp và xác nhận trong CourseFlow trước khi gửi. Trợ lý không thể tự nộp bài. Đề xuất đổi lịch học chỉ hiện ở trang Hôm nay để bạn áp dụng hoặc bỏ qua.";
            let steps = [
                "Bật những quyền trợ lý cần ở trên. Quyền nào tắt thì trợ lý không thấy phần đó.",
                "Mở phần máy chủ MCP trong ứng dụng AI (với Claude Desktop: Settings, Developer, Edit Config) rồi dán đoạn cấu hình bên dưới.",
                "Khởi động lại ứng dụng AI. Giữ CourseFlow mở trong lúc hỏi trợ lý. Sau mỗi lần đổi quyền, khởi động lại ứng dụng AI.",
            ];
            let mut how = column![label("Cách kết nối", 16, p.ink).font(BOLD)].spacing(10);
            for (n, step) in steps.into_iter().enumerate() {
                how = how.push(
                    row![
                        label(format!("{}.", n + 1), 14, p.blue)
                            .font(BOLD)
                            .width(18),
                        label(step, 14, p.ink).width(Fill)
                    ]
                    .spacing(6),
                );
            }
            let snippet =
                container(label(config(self.preview), 13, p.ink).font(iced::Font::MONOSPACE))
                    .padding([12, 14])
                    .width(Fill)
                    .style(move |_| p.surface(10));
            page = page
                .push(column![label("Quyền của trợ lý", 16, p.ink).font(BOLD), options].spacing(8))
                .push(label(review, 14, p.muted))
                .push(how)
                .push(snippet)
                .push(row![
                    gap(),
                    p.btn(
                        label("Chép cấu hình", 14, p.blue).font(BOLD),
                        Msg::AiSettings(Copy),
                        p.tint
                    )
                    .padding([8, 14])
                ]);
        }
        container(quiet_scroll(
            container(page).padding([20, 28]).center_x(Fill),
        ))
        .width(Fill)
        .height(Fill)
        .style(move |_| panel(p.paper, 0))
        .into()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn config_is_json_with_command_first() {
        let text = super::config(true);
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(value["mcpServers"]["courseflow"]["args"][0], "--mcp");
        assert!(text.find("command").unwrap() < text.find("args").unwrap());
    }
}
