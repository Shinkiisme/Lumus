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

#[derive(Clone, Debug, PartialEq)]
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
// What to paste into the AI app, with this copy of Lumus as the server.
fn config(preview: bool) -> String {
    // Sample data shows a typical path instead of this machine's folders.
    let exe = if preview {
        "/home/USERNAME/.local/bin/lumus".to_owned()
    } else {
        std::env::current_exe()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    // Inside Flatpak the AI app, on the host, starts Lumus through flatpak.
    let (exe, args) = if crate::flatpak() {
        (
            "flatpak".to_owned(),
            "\"run\", \"io.github.Shinkiisme.Lumus\", \"--mcp\"",
        )
    } else {
        (exe, "\"--mcp\"")
    };
    // Written by hand: serde_json would sort "args" before "command".
    let exe = serde_json::to_string(&exe).unwrap_or_default();
    format!(
        "{{\n  \"mcpServers\": {{\n    \"lumus\": {{\n      \"command\": {exe},\n      \"args\": [{args}]\n    }}\n  }}\n}}"
    )
}
#[derive(Default)]
pub(super) struct Settings {
    pub open: bool,
    perms: Permissions,
    error: Option<&'static str>,
    copied: bool,
}
impl App {
    pub(super) fn ai_action(&mut self, action: Action) -> Task<Msg> {
        use Action::*;
        let mut next = self.ai.perms;
        match action {
            Open => {
                self.ai.open = true;
                self.ai.error = None;
                self.ai.copied = false;
                if !self.preview {
                    self.ai.perms = Permissions::load()
                }
                return Task::none();
            }
            Close => {
                self.enter_page();
                self.ai.open = false;
                self.ai.copied = false;
                return Task::none();
            }
            Enable => next.enabled = !next.enabled,
            List => next.list = !next.list,
            Details => next.details = !next.details,
            Prepare => next.prepare = !next.prepare,
            Schedule => next.schedule = !next.schedule,
            Copy => {
                self.ai.copied = true;
                return iced::clipboard::write(config(self.preview));
            }
        }
        if !self.preview
            && let Err(e) = next.save()
        {
            self.ai.error = Some(e);
            return Task::none();
        }
        self.ai.error = None;
        self.ai.copied = false;
        self.ai.perms = next;
        self.animate(Change::Permission(action));
        Task::none()
    }
    pub(super) fn ai_view(&self, p: Colors) -> El<'static> {
        use Action::*;
        let a = self.ai.perms;
        let option = |title: &'static str, on: bool, action: Action| {
            let track = toggle(
                p,
                self.switch_progress(Change::Permission(action.clone()), on),
            );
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
            p.tip(p.square("left", Msg::AiSettings(Close)), "Đóng (Esc)"),
            label("Kết nối AI (MCP)", 22, p.ink).font(BOLD)
        ]
        .spacing(8)
        .align_y(Center);
        let about = "MCP cho phép trợ lý AI trên máy tính, như Claude Desktop, Cursor hay VS Code, hỏi Lumus về việc học của bạn. Ví dụ bạn gõ “Tuần này mình còn bài nào chưa nộp?”, trợ lý đọc danh sách từ Lumus rồi trả lời.";
        let notice = "Chỉ bật khi bạn dùng trợ lý AI. Mọi ứng dụng chạy trên tài khoản máy tính này đều dùng được những quyền bạn bật, và trợ lý có thể gửi dữ liệu đó tới máy chủ của hãng AI.";
        let state_copy = if a.enabled {
            "Đang bật — trợ lý AI có thể hỏi dữ liệu theo các quyền bạn chọn khi Lumus đang mở."
        } else {
            "Đang tắt — trợ lý AI không thể truy cập dữ liệu của Lumus."
        };
        let mut page = column![
            header,
            label(about, 16, p.ink),
            container(
                row![
                    icon("shield", 16, p.muted),
                    label(notice, 14, p.muted).width(Fill)
                ]
                .spacing(10)
                .align_y(iced::Alignment::Start),
            )
            .padding(12)
            .width(Fill)
            .style(move |_| p.surface(10)),
            p.settings_group(vec![option("Cho phép kết nối AI", a.enabled, Enable)]),
            label(state_copy, 13, if a.enabled { p.blue } else { p.muted }),
        ]
        .spacing(16)
        .max_width(680);
        if self.preview && self.shots.is_none() {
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
            let review = "Bạn chọn tệp và xác nhận trong Lumus trước khi gửi. Trợ lý không thể tự nộp bài. Đề xuất đổi lịch học chỉ hiện ở trang Hôm nay để bạn áp dụng hoặc bỏ qua.";
            let steps = [
                "Bật những quyền trợ lý cần ở trên. Quyền nào tắt thì trợ lý không thấy phần đó.",
                "Mở phần máy chủ MCP trong ứng dụng AI (với Claude Desktop: Settings, Developer, Edit Config) rồi dán đoạn cấu hình bên dưới.",
                "Khởi động lại ứng dụng AI. Giữ Lumus mở trong lúc hỏi trợ lý. Sau mỗi lần đổi quyền, khởi động lại ứng dụng AI.",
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
                        row![
                            self.ai.copied.then(|| icon("tick", 14, p.blue)),
                            label(
                                if self.ai.copied {
                                    "Đã sao chép"
                                } else {
                                    "Chép cấu hình"
                                },
                                14,
                                p.blue
                            )
                            .font(BOLD)
                        ]
                        .spacing(6)
                        .align_y(Center),
                        Msg::AiSettings(Copy),
                        p.tint
                    )
                    .padding([8, 14])
                ]);
        }
        container(vertical_scroll(
            p,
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
        assert_eq!(value["mcpServers"]["lumus"]["args"][0], "--mcp");
        assert!(text.find("command").unwrap() < text.find("args").unwrap());
    }
}
