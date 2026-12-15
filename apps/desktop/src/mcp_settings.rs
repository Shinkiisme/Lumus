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
        let notice = "Khi bật, các ứng dụng chạy cùng tài khoản máy tính có thể dùng những quyền bạn chọn. Trợ lý AI có thể gửi dữ liệu cho nhà cung cấp của họ.";
        let mut page = column![
            header,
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
            let instructions = "Giữ CourseFlow mở. Trong ứng dụng AI, thêm máy chủ MCP kiểu stdio với đường dẫn CourseFlow và đối số --mcp. Khởi động lại kết nối sau khi đổi quyền.";
            page = page
                .push(column![label("Quyền của trợ lý", 16, p.ink).font(BOLD), options].spacing(8))
                .push(label(review, 14, p.muted))
                .push(label("Cách kết nối", 16, p.ink).font(BOLD))
                .push(label(instructions, 14, p.muted));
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
