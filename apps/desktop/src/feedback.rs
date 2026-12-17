// Sends a note from the settings page to the developer's Google Form.
// The text goes out only when the user presses Gửi, together with the app version and system.
use super::*;
use crate::client_with_timeout;
use iced::widget::{column, text_editor, text_input};

const FORM: &str = "https://docs.google.com/forms/d/e/1FAIpQLSf2KcDhV3gs59iwMC7yrZOyvN5XNDYVhNVk6azHIzb5b7B_rg/formResponse";
const MAX_TEXT: usize = 2000;
const MAX_CONTACT: usize = 200;
const PAUSE: Duration = Duration::from_secs(20);
const FAILED: &str = "Không gửi được. Kiểm tra kết nối rồi thử lại.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Bug,
    Idea,
}
impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Bug => "Lỗi",
            Kind::Idea => "Góp ý",
        }
    }
}
#[derive(Clone, Debug)]
pub(super) enum Action {
    Open,
    Close,
    Kind(Kind),
    Edit(text_editor::Action),
    Contact(String),
    Send,
    Sent(Result<()>),
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Editing,
    Sending,
    Sent,
    Failed(&'static str),
}
pub(super) struct State {
    pub open: bool,
    kind: Kind,
    editor: text_editor::Content,
    contact: String,
    phase: Phase,
    last: Option<Instant>,
    truncated: bool,
}
impl Default for State {
    fn default() -> Self {
        Self {
            open: false,
            kind: Kind::Bug,
            editor: text_editor::Content::new(),
            contact: String::new(),
            phase: Phase::Editing,
            last: None,
            truncated: false,
        }
    }
}

// Whether the edit would push the note past its limit.
fn too_long(action: &text_editor::Action, len: usize) -> bool {
    use text_editor::{Action::Edit, Edit::*};
    match action {
        Edit(Insert(_) | Enter) => len >= MAX_TEXT,
        Edit(Paste(text)) => len + text.chars().count() > MAX_TEXT,
        _ => false,
    }
}
fn fields<'a>(
    kind: Kind,
    text: &'a str,
    contact: &'a str,
    system: &'a str,
) -> [(&'static str, &'a str); 5] {
    [
        ("entry.1346705726", kind.name()),
        ("entry.263170167", text),
        ("entry.551721612", contact),
        ("entry.232110111", env!("CARGO_PKG_VERSION")),
        ("entry.178295501", system),
    ]
}
fn submit(kind: Kind, text: &str, contact: &str) -> Result<()> {
    let text: String = text.chars().take(MAX_TEXT).collect();
    let system = format!("{} {}", std::env::consts::OS, std::env::consts::ARCH);
    let response = client_with_timeout(Duration::from_secs(15))?
        .post(FORM)
        .form(&fields(kind, &text, contact, &system))
        .send()
        .map_err(|_| FAILED)?;
    // A form that wants a sign-in answers with a redirect, which counts as a failure.
    response.status().is_success().then_some(()).ok_or(FAILED)
}

impl App {
    pub(super) fn feedback_action(&mut self, action: Action) -> Task<Msg> {
        let f = &mut self.feedback;
        match action {
            Action::Open => {
                f.open = true;
                f.truncated = false;
                if matches!(f.phase, Phase::Sent | Phase::Failed(_)) {
                    f.phase = Phase::Editing;
                }
            }
            Action::Close => {
                f.open = false;
                f.truncated = false;
                if matches!(f.phase, Phase::Sent | Phase::Failed(_)) {
                    f.phase = Phase::Editing;
                }
                self.enter_page();
            }
            Action::Kind(_) | Action::Edit(_) | Action::Contact(_)
                if f.phase == Phase::Sending =>
            {
                return Task::none();
            }
            Action::Kind(kind) => f.kind = kind,
            Action::Edit(edit) => {
                let len = f.editor.text().chars().count();
                if too_long(&edit, len) {
                    if let text_editor::Action::Edit(text_editor::Edit::Paste(text)) = edit {
                        let room = MAX_TEXT.saturating_sub(len);
                        let clipped: String = text.chars().take(room).collect();
                        if !clipped.is_empty() {
                            f.editor.perform(text_editor::Action::Edit(
                                text_editor::Edit::Paste(std::sync::Arc::new(clipped)),
                            ));
                        }
                        f.truncated = true;
                        f.phase = Phase::Editing;
                    }
                    return Task::none();
                }
                f.truncated = false;
                f.editor.perform(edit);
                f.phase = Phase::Editing;
            }
            Action::Contact(text) => {
                f.contact = text.chars().take(MAX_CONTACT).collect();
                f.truncated = false;
                f.phase = Phase::Editing;
            }
            Action::Send => {
                let text = f.editor.text().trim().to_owned();
                if text.is_empty() || f.phase == Phase::Sending || self.preview {
                    return Task::none();
                }
                if f.last.is_some_and(|at| at.elapsed() < PAUSE) {
                    f.phase = Phase::Failed("Bạn vừa gửi xong, hãy đợi một chút rồi gửi tiếp.");
                    return Task::none();
                }
                f.truncated = false;
                f.phase = Phase::Sending;
                let (kind, contact) = (f.kind, f.contact.trim().to_owned());
                return worker(
                    move || submit(kind, &text, &contact),
                    |sent| Msg::Feedback(Action::Sent(sent)),
                );
            }
            Action::Sent(Ok(())) => {
                f.editor = text_editor::Content::new();
                f.contact.clear();
                f.truncated = false;
                f.phase = Phase::Sent;
                f.last = Some(Instant::now());
            }
            Action::Sent(Err(error)) => f.phase = Phase::Failed(error),
        }
        Task::none()
    }
    pub(super) fn feedback_view(&self, p: Colors) -> El<'_> {
        let f = &self.feedback;
        let locked = f.phase == Phase::Sending;
        let note = |symbol: &'static str, message: String, color: Color| -> El<'static> {
            row![icon(symbol, 16, color), label(message, 14, color).width(Fill)]
                .spacing(8)
                .align_y(Center)
                .into()
        };
        let kinds = segmented_sized(
            p,
            96,
            14,
            vec![
                (
                    "Báo lỗi".into(),
                    f.kind == Kind::Bug,
                    Msg::Feedback(Action::Kind(Kind::Bug)),
                ),
                (
                    "Góp ý".into(),
                    f.kind == Kind::Idea,
                    Msg::Feedback(Action::Kind(Kind::Idea)),
                ),
            ],
        );
        let header = row![
            p.tip(
                p.square("left", Msg::Feedback(Action::Close)),
                "Đóng (Esc)"
            ),
            label("Góp ý và báo lỗi", 22, p.ink).font(BOLD)
        ]
        .spacing(8)
        .align_y(Center);
        let hint = match f.kind {
            Kind::Bug => "Bạn đang làm gì và điều gì đã xảy ra?",
            Kind::Idea => "Bạn muốn Lumus làm thêm hoặc làm khác đi điều gì?",
        };
        let editor = text_editor(&f.editor)
            .height(if self.height < 620. { 110 } else { 180 })
            .style(move |_, status| {
                let focused = !locked && matches!(status, text_editor::Status::Focused { .. });
                text_editor::Style {
                    background: p.sky.into(),
                    border: border::rounded(12).width(1).color(if focused {
                        p.blue
                    } else if !locked && matches!(status, text_editor::Status::Hovered) {
                        p.rule
                    } else {
                        p.line
                    }),
                    value: if locked { p.muted } else { p.ink },
                    selection: p.tint,
                    placeholder: p.muted,
                }
            })
            .padding(12)
            .font(FONT)
            .size(16)
            .placeholder(hint)
            .on_action(|a| Msg::Feedback(Action::Edit(a)));
        let contact = text_input("Email hoặc cách liên hệ (không bắt buộc)", &f.contact)
            .on_input_maybe((!locked).then_some(|t| Msg::Feedback(Action::Contact(t))))
            .size(14)
            .padding([10, 12])
            .style(p.input_style(false));
        let ready =
            !f.editor.text().trim().is_empty() && !locked && !self.preview;
        let name = if locked { "Đang gửi…" } else { "Gửi" };
        let left = f.editor.text().chars().count();
        let status: El<'static> = match f.phase {
            Phase::Sent => note("tick", "Đã gửi, cảm ơn bạn.".into(), p.blue),
            Phase::Failed(error) => note("alert", error.into(), p.danger),
            _ if f.truncated => note(
                "alert",
                format!("Nội dung dán đã bị cắt bớt do vượt quá {MAX_TEXT} ký tự."),
                self.amber(),
            ),
            _ if self.preview => {
                label("Dữ liệu mẫu. Không gửi thật.", 14, p.muted)
                    .width(Fill)
                    .into()
            }
            _ if left + 200 >= MAX_TEXT => label(
                format!("Còn {} ký tự", MAX_TEXT.saturating_sub(left)),
                14,
                p.muted,
            )
            .width(Fill)
            .into(),
            _ => space().width(Fill).into(),
        };
        let privacy = column![
            label(
                format!(
                    "Gửi tới nhà phát triển qua Google Forms, kèm phiên bản {} và hệ điều hành.",
                    env!("CARGO_PKG_VERSION")
                ),
                13,
                p.muted
            ),
            label("Đừng dán mật khẩu hay mã đăng nhập.", 13, p.muted)
        ]
        .spacing(2);
        let page = column![
            header,
            kinds,
            column![editor, contact, privacy].spacing(12),
            row![
                status,
                submission_ui::when(p, name, ready, Msg::Feedback(Action::Send))
            ]
            .spacing(12)
            .align_y(Center)
        ]
        .spacing(16)
        .max_width(680);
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
    use super::*;
    use std::sync::Arc;

    #[test]
    fn the_note_cannot_outgrow_its_limit() {
        let type_in = text_editor::Action::Edit(text_editor::Edit::Insert('a'));
        assert!(!too_long(&type_in, MAX_TEXT - 1));
        assert!(too_long(&type_in, MAX_TEXT));
        let paste = text_editor::Action::Edit(text_editor::Edit::Paste(Arc::new("abc".into())));
        assert!(too_long(&paste, MAX_TEXT - 2));
        assert!(!too_long(&paste, MAX_TEXT - 3));
        let delete = text_editor::Action::Edit(text_editor::Edit::Backspace);
        assert!(!too_long(&delete, MAX_TEXT));
    }

    #[test]
    fn the_form_gets_the_note_version_and_system_only() {
        let sent = fields(Kind::Idea, "Thêm lịch tuần", "a@b.c", "linux x86_64");
        let keys: Vec<_> = sent.iter().map(|(key, _)| *key).collect();
        assert_eq!(keys.len(), 5);
        assert!(keys.iter().all(|key| key.starts_with("entry.")));
        assert_eq!(sent[0].1, "Góp ý");
        assert_eq!(sent[3].1, env!("CARGO_PKG_VERSION"));
    }
}
