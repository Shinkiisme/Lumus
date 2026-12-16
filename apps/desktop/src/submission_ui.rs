use super::*;
use crate::{
    mcp::Ticket,
    submission::{self, Consent, Draft, Outcome, Review, Snapshot},
};
use iced::widget::{checkbox, column, text_editor};
use std::{path::PathBuf, sync::Arc};

#[derive(Clone)]
pub(super) enum Action {
    Start((Site, u64)),
    Loaded(Arc<()>, Result<Box<Snapshot>>),
    Drop(PathBuf),
    Pick,
    Picked(Arc<()>, Result<Vec<PathBuf>>),
    Remove(usize),
    Keep(String, bool),
    Edit(text_editor::Action),
    Review(bool),
    Prepared(Arc<()>, Result<Box<Review>>),
    ToggleConsent(u8),
    FocusText,
    CopyProposal,
    ToggleStatement,
    Confirm,
    Finished(Arc<()>, Result<Outcome>),
    Verify,
    Back,
}
// Editor events, server snapshots and local paths must stay out of debug output.
impl std::fmt::Debug for Action {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Submission")
    }
}

enum Phase {
    Web,
    Loading,
    Edit,
    Picking,
    Preparing,
    Review(Box<Review>),
    Sending,
    Checking,
    Done(&'static str),
}

pub(super) struct Flow {
    id: Arc<()>,
    item: Item,
    ticket: Option<Ticket>,
    suggested: Vec<String>,
    snapshot: Option<Snapshot>,
    editor: text_editor::Content,
    draft: Draft,
    consent: Consent,
    phase: Phase,
    error: Option<&'static str>,
    // Result of the last status check on the web-form card.
    note: Option<&'static str>,
    statement_open: bool,
}
fn msg(action: Action) -> Msg {
    Msg::Submit(action)
}
fn top() -> Task<Msg> {
    widget::operation::snap_to("submission", widget::operation::RelativeOffset::START)
}
pub(super) fn shortcut(key: &str, modifiers: keyboard::Modifiers) -> Option<Msg> {
    use keyboard::Modifiers as M;
    let action = match (modifiers, key) {
        (M::COMMAND, "o") => Action::Pick,
        (M::COMMAND, "l") => Action::FocusText,
        (M::COMMAND, "r") => Action::Review(false),
        (M::COMMAND, "d") => Action::Review(true),
        (M::ALT, "1" | "2" | "3" | "4") => Action::ToggleConsent(key.as_bytes()[0] - b'0'),
        (mods, "s" | "S") if mods == M::COMMAND | M::SHIFT => Action::Confirm,
        _ => return None,
    };
    Some(msg(action))
}
pub(super) fn size(n: u64) -> String {
    if n >= 1_048_576 {
        format!("{:.1} MiB", n as f64 / 1_048_576.)
    } else if n >= 1024 {
        format!("{:.1} KiB", n as f64 / 1024.)
    } else {
        format!("{n} byte")
    }
}
impl Flow {
    // The group choice only exists on Courses. An AI request never opens the browser itself.
    // Still reading the assignment the student asked to submit: stay on its detail dialog.
    pub(super) fn quiet(&self) -> bool {
        self.ticket.is_none() && matches!(self.phase, Phase::Loading)
    }
    fn opens_browser(&self) -> bool {
        self.ticket.is_none()
            && self
                .snapshot
                .as_ref()
                .and_then(|s| s.web_form.as_ref())
                .is_some_and(|form| form.fitnhom)
    }
    fn load(&mut self, result: Result<Box<Snapshot>>) {
        let s = match result {
            Ok(s)
                if self
                    .ticket
                    .as_ref()
                    .is_none_or(|t| t.account == s.account && t.valid()) =>
            {
                *s
            }
            other => {
                self.phase = Phase::Done(
                    other
                        .err()
                        .unwrap_or("Yêu cầu AI đã hết hiệu lực hoặc tài khoản đã thay đổi."),
                );
                if let Some(t) = &self.ticket {
                    t.finish("blocked");
                }
                return;
            }
        };
        if s.web_form.is_some() {
            if let Some(ticket) = &self.ticket {
                ticket.finish("requires_courses");
            }
            self.phase = Phase::Web;
            self.snapshot = Some(s);
            return;
        }
        if self.draft.text.is_empty() {
            self.draft.text = s.text.clone().unwrap_or_default();
        } else if !s.allow_text {
            self.error = Some("Bài này không nhận văn bản. Hãy chọn tệp trên máy.");
            self.draft.text.clear();
        }
        self.editor = text_editor::Content::with_text(&self.draft.text);
        self.snapshot = Some(s);
        self.phase = Phase::Edit;
    }
    fn add(&mut self, files: Vec<PathBuf>) {
        let Some(s) = &self.snapshot else { return };
        let total = s.files.len() - self.draft.remove.len() + self.draft.add.len() + files.len();
        if total > s.max_files {
            self.error = Some("Vượt số tệp được phép. Hãy bỏ bớt tệp.");
        } else {
            self.error = None;
            self.draft.add.extend(files);
        }
    }
}

impl App {
    pub(super) fn begin_ai(
        &mut self,
        key: (Site, u64),
        text: String,
        files: Vec<String>,
        ticket: Ticket,
    ) -> Task<Msg> {
        self.begin_submission(key, text, files, Some(ticket))
    }
    fn begin_submission(
        &mut self,
        key: (Site, u64),
        text: String,
        suggested: Vec<String>,
        ticket: Option<Ticket>,
    ) -> Task<Msg> {
        let item = self
            .items
            .iter()
            .find(|i| i.key() == key && i.assignment() && self.visible(i));
        let Some(item) = item.filter(|_| {
            self.submission.is_none()
                && self.uninstall.is_none()
                && self.picker.is_none()
                && !self.guide.visible()
                && self.reading.is_none()
                && ticket.as_ref().map_or(self.detail == Some(key), |t| {
                    !self.preview && self.detail.is_none() && t.valid()
                })
        }) else {
            if let Some(t) = ticket {
                t.finish("blocked");
            }
            return Task::none();
        };
        let id = Arc::new(());
        let mut flow = Flow {
            id: id.clone(),
            item: item.clone(),
            ticket,
            suggested,
            snapshot: None,
            editor: text_editor::Content::new(),
            draft: Draft {
                text,
                ..Default::default()
            },
            consent: Consent::default(),
            phase: Phase::Loading,
            error: None,
            note: None,
            statement_open: false,
        };
        let load = if self.preview {
            flow.load(Ok(Box::new(submission::mock(key.0, key.1))));
            Task::none()
        } else {
            worker(
                move || submission::inspect(key.0, key.1).map(Box::new),
                move |s| msg(Action::Loaded(id.clone(), s)),
            )
        };
        let quiet = flow.quiet();
        self.submission = Some(flow);
        if !quiet {
            self.enter_page();
        }
        Task::batch([load, top()])
    }
    pub(super) fn submit_action(&mut self, a: Action) -> Task<Msg> {
        use Action::*;
        if let Start(key) = a {
            return self.begin_submission(key, String::new(), vec![], None);
        }
        let Some(f) = self.submission.as_mut() else {
            if let Review(false) = a
                && let Some(key) = self.detail
                && self.popup.value()
            {
                return self.begin_submission(key, String::new(), vec![], None);
            }
            return Task::none();
        };
        let id = f.id.clone();
        let editing = matches!(f.phase, Phase::Edit);
        let reviewing = matches!(f.phase, Phase::Review(_));
        match a {
            Back if matches!(f.phase, Phase::Sending | Phase::Checking | Phase::Picking) => {
                return Task::none();
            }
            Back if reviewing => {
                f.consent = Consent::default();
                f.phase = Phase::Edit;
                f.error = None;
            }
            Back => {
                if !matches!(f.phase, Phase::Done(_))
                    && let Some(t) = &f.ticket
                {
                    t.finish("cancelled");
                }
                self.submission = None;
                return self.check_page();
            }
            Loaded(tag, r) if Arc::ptr_eq(&tag, &id) && matches!(f.phase, Phase::Loading) => {
                f.load(r);
                if f.opens_browser()
                    && let Some(url) = f
                        .snapshot
                        .as_ref()
                        .and_then(|s| s.web_form.as_ref())
                        .map(|form| form.url.clone())
                {
                    self.submission = None;
                    return Task::batch([Task::done(Msg::Open(url)), self.check_page()]);
                }
                self.enter_page();
            }
            ToggleStatement if matches!(f.phase, Phase::Web) => {
                f.statement_open = !f.statement_open;
                return Task::none();
            }
            CopyProposal if matches!(f.phase, Phase::Web) && !f.draft.text.is_empty() => {
                return iced::clipboard::write(f.draft.text.clone());
            }
            Pick if editing && f.snapshot.as_ref().is_some_and(|s| s.max_files > 0) => {
                f.phase = Phase::Picking;
                return worker(
                    || {
                        Ok(rfd::FileDialog::new()
                            .set_title("Chọn tệp nộp bài")
                            .pick_files()
                            .unwrap_or_default())
                    },
                    move |files| msg(Picked(id.clone(), files)),
                );
            }
            Drop(path) if editing => f.add(vec![path]),
            Picked(tag, files) if Arc::ptr_eq(&tag, &id) && matches!(f.phase, Phase::Picking) => {
                f.phase = Phase::Edit;
                match files {
                    Ok(files) => f.add(files),
                    Err(e) => f.error = Some(e),
                }
            }
            Remove(n) if editing && n < f.draft.add.len() => {
                f.draft.add.remove(n);
                f.error = None;
            }
            Keep(name, keep) if editing => {
                f.draft.remove.retain(|x| x != &name);
                if !keep && f.snapshot.as_ref().is_some_and(|s| s.files.contains(&name)) {
                    f.draft.remove.push(name);
                }
                f.error = None;
            }
            FocusText if editing => return widget::operation::focus("submit-text"),
            Edit(action) if editing => {
                f.editor.perform(action);
                f.error = None;
                return Task::none();
            }
            Review(save_draft)
                if editing
                    && (!save_draft || f.snapshot.as_ref().is_some_and(|s| s.draft_enabled)) =>
            {
                if f.ticket.as_ref().is_some_and(|t| !t.valid()) {
                    f.error = Some("Yêu cầu AI đã hết hiệu lực. Hãy đóng và yêu cầu lại.");
                    return Task::none();
                }
                let Some(s) = f.snapshot.clone() else {
                    return Task::none();
                };
                f.phase = Phase::Preparing;
                f.draft.save_draft = save_draft;
                f.draft.text = f.editor.text();
                f.error = None;
                let d = f.draft.clone();
                return worker(
                    move || submission::review(s, d).map(Box::new),
                    move |r| msg(Prepared(id.clone(), r)),
                );
            }
            Prepared(tag, r) if Arc::ptr_eq(&tag, &id) && matches!(f.phase, Phase::Preparing) => {
                match r {
                    Ok(r) => f.phase = Phase::Review(r),
                    Err(e) => {
                        f.phase = Phase::Edit;
                        f.error = Some(e)
                    }
                }
            }
            ToggleConsent(n) if reviewing => {
                let toggle = match n {
                    1 => &mut f.consent.group,
                    2 => &mut f.consent.overwrite,
                    3 => &mut f.consent.statement,
                    4 => &mut f.consent.confirmed,
                    _ => return Task::none(),
                };
                *toggle = !*toggle;
                f.error = None;
                return Task::none();
            }
            Confirm if reviewing => {
                if self.busy || f.ticket.as_ref().is_some_and(|t| !t.valid()) {
                    f.error = Some(if self.busy {
                        "Đang đồng bộ. Hãy đợi rồi xác nhận lại."
                    } else {
                        "Quyền gửi yêu cầu đã hết hiệu lực."
                    });
                    return Task::none();
                }
                let Phase::Review(review) = &f.phase else {
                    return Task::none();
                };
                let approved = match (**review).clone().approve(f.consent.clone()) {
                    Ok(approved) => approved,
                    Err(e) => {
                        f.error = Some(e);
                        return Task::none();
                    }
                };
                let ticket = f.ticket.clone();
                f.phase = Phase::Sending;
                f.error = None;
                return worker(
                    move || {
                        Ok(submission::send(approved, || {
                            ticket.as_ref().is_none_or(Ticket::valid)
                        }))
                    },
                    move |result| msg(Finished(id.clone(), result)),
                );
            }
            Verify
                if matches!(f.phase, Phase::Done(_) | Phase::Web)
                    && f.snapshot.is_some()
                    && !self.preview =>
            {
                let Some(s) = f.snapshot.clone() else {
                    return Task::none();
                };
                f.phase = Phase::Checking;
                return worker(
                    move || Ok(submission::verify(s)),
                    move |out| msg(Finished(id.clone(), out)),
                );
            }
            Finished(tag, result)
                if Arc::ptr_eq(&tag, &id)
                    && matches!(f.phase, Phase::Checking | Phase::Sending) =>
            {
                f.id = Arc::new(());
                let status = result.as_ref().ok().and_then(|o| o.status);
                if matches!(f.phase, Phase::Sending)
                    && let Some(t) = &f.ticket
                {
                    t.finish(if result.as_ref().is_ok_and(|o| o.waiting_team) {
                        "waiting_team"
                    } else {
                        match status {
                            Some(Status::Submitted) => "submitted",
                            Some(Status::Draft) => "draft",
                            _ => "unverified",
                        }
                    });
                }
                let note = result.map_or(
                    "Chưa xác minh được. Hãy kiểm tra trên Courses trước khi thử lại.",
                    |o| o.message,
                );
                if let Some(s) = f.snapshot.as_mut().filter(|s| s.web_form.is_some()) {
                    s.status = status.unwrap_or(s.status);
                    f.item.status = s.status;
                    f.note = Some(note);
                    f.phase = Phase::Web;
                } else {
                    f.item.status = status.unwrap_or(Status::Unknown);
                    f.phase = Phase::Done(note);
                }
                if let Some(status) = status
                    && let Some(item) = self.items.iter_mut().find(|i| i.key() == f.item.key())
                {
                    item.status = status;
                    self.stale.retain(|k| *k != f.item.key());
                    self.save_cache();
                }
            }
            _ => return Task::none(),
        }
        top()
    }
}

pub(super) fn primary(p: Colors, name: &'static str, action: Msg) -> widget::Button<'static, Msg> {
    let external = matches!(action, Msg::Open(_));
    p.btn(
        row![
            label(name, 14, p.paper).font(BOLD),
            external.then(|| icon("open", 15, p.paper))
        ]
        .spacing(10)
        .align_y(Center),
        action,
        p.blue,
    )
    .padding([10, 16])
    .style(move |_, status| button::Style {
        background: Some(
            mix(
                p.blue,
                p.ink,
                match status {
                    button::Status::Pressed => 0.25,
                    button::Status::Hovered => 0.13,
                    _ => 0.,
                },
            )
            .into(),
        ),
        border: border::rounded(8),
        ..Default::default()
    })
}

pub(super) fn when_ready(
    p: Colors,
    action: &'static str,
    ready: bool,
    on_press: Action,
) -> widget::Button<'static, Msg> {
    when(p, action, ready, msg(on_press))
}
pub(super) fn when(
    p: Colors,
    action: &'static str,
    ready: bool,
    on_press: Msg,
) -> widget::Button<'static, Msg> {
    if ready {
        primary(p, action, on_press)
    } else {
        button(label(action, 14, p.muted).font(BOLD))
            .padding([10, 16])
            .style(move |_, _| button::Style {
                background: Some(p.sky.into()),
                border: border::rounded(8),
                ..Default::default()
            })
    }
}

impl Flow {
    // For AI requests and statement-only forms: what to do in the browser, then check back.
    fn web_card<'a>(
        &'a self,
        p: Colors,
        s: &'a Snapshot,
        preview: bool,
        compact: bool,
        now: NaiveDateTime,
    ) -> El<'a> {
        let Some(form) = &s.web_form else {
            return gap().into();
        };
        let checking = matches!(self.phase, Phase::Checking);
        let source = if preview {
            "Mô phỏng. Không gửi lên Courses"
        } else if self.ticket.is_some() {
            "Đề xuất từ trợ lý AI"
        } else {
            ""
        };
        let topbar = row![
            (!checking).then(|| p.square("left", msg(Action::Back))),
            label("Nộp trên Courses", 16, p.ink).font(BOLD),
            gap(),
            label(source, 14, p.blue)
        ]
        .spacing(10)
        .align_y(Center)
        .height(42);
        let due = chrono::DateTime::from_timestamp(s.due, 0)
            .filter(|_| s.due > 0)
            .map_or(self.item.due, |at| at.with_timezone(&Local).naive_local());
        let (symbol, state) = s.status.label();
        let minutes = (due - now).num_minutes();
        let left = match minutes {
            _ if s.status == Status::Submitted || minutes <= 0 => String::new(),
            1440.. => format!("Còn {} ngày", minutes / 1440),
            60.. => format!("Còn {} giờ", minutes / 60),
            _ => format!("Còn {minutes} phút"),
        };
        let done = s.status == Status::Submitted && self.note.is_some();
        let mut card = column![
            column![
                label(
                    format!("{}, {}", self.item.site.name, self.item.course),
                    14,
                    p.muted
                ),
                label(&self.item.title, 22, p.ink).font(BOLD),
            ]
            .spacing(6),
            row![
                column![
                    label(
                        format!("Hạn {}", due.format("%H:%M, %d/%m/%Y")),
                        14,
                        p.muted
                    ),
                    (!left.is_empty()).then(|| label(left, 14, p.ink)),
                ]
                .spacing(2),
                gap(),
                icon(symbol, 16, p.muted),
                label(state, 14, p.ink).font(BOLD),
            ]
            .spacing(8)
            .align_y(Center),
            line(p.line),
        ]
        .spacing(if compact { 12 } else { 18 });
        if !done {
            card = card.push(
            column![
                label("Hoàn tất trong trình duyệt", 16, p.ink).font(BOLD),
                label(
                    if form.fitnhom {
                        "Chọn cá nhân hoặc nhóm, thêm bài, tích cam kết rồi lưu. Bài nhóm: tìm bạn bằng MSSV hoặc họ tên."
                    } else {
                        "Thêm tệp hoặc nội dung, tích cam kết rồi lưu."
                    },
                    14,
                    p.muted
                ),
            ]
            .spacing(6),
            );
        }
        if !self.suggested.is_empty() {
            card = card.push(
                column![
                    label("Tệp AI gợi ý", 14, p.ink).font(BOLD),
                    label(self.suggested.join(", "), 14, p.ink)
                ]
                .spacing(4),
            );
        }
        if !self.draft.text.is_empty() {
            card = card.push(
                column![
                    label("Nội dung AI gợi ý", 14, p.ink).font(BOLD),
                    label(&self.draft.text, 14, p.ink),
                    p.text_action(
                        label("Sao chép nội dung", 14, p.blue),
                        msg(Action::CopyProposal)
                    )
                    .padding([6, 0]),
                ]
                .spacing(4),
            );
        }
        if let Some(statement) = s.statement.as_ref().filter(|_| !done) {
            let open = self.statement_open;
            card = card.push(
                column![
                    p.text_action(
                        label(
                            if open {
                                "Ẩn cam kết"
                            } else {
                                "Xem cam kết của trường"
                            },
                            14,
                            p.blue
                        ),
                        msg(Action::ToggleStatement)
                    )
                    .padding([6, 0]),
                    open.then(|| label(statement, 14, p.muted)),
                ]
                .spacing(6),
            );
        }
        if let Some(note) = self.note {
            card = card.push(
                container(label(note, 14, p.ink))
                    .padding(12)
                    .width(Fill)
                    .style(move |_| panel(p.tint, 8)),
            );
        }
        let open = Msg::Open(form.url.clone());
        let again = p.text_action(label("Mở lại biểu mẫu", 14, p.blue), open.clone());
        let check = "Tôi đã nộp, kiểm tra";
        let actions = row![gap()].spacing(8).align_y(Center);
        card = card.push(if checking {
            actions.push(when_ready(p, "Đang kiểm tra…", false, Action::Verify))
        } else if done {
            actions
                .push(again)
                .push(primary(p, "Đóng", msg(Action::Back)))
        } else {
            actions
                .push(p.text_action(label(check, 14, p.blue), msg(Action::Verify)))
                .push(primary(p, "Mở biểu mẫu nộp bài", open))
        });
        let card = container(card)
            .padding(if compact { 18 } else { 32 })
            .max_width(560)
            .style(move |_| panel(p.paper, 16).border(border::rounded(16).color(p.line).width(1)));
        let body = column![
            topbar,
            line(p.line),
            container(vertical_scroll(p, container(card).center_x(Fill)).id("submission"))
                .center_y(Fill),
            self.error.map(|e| label(e, 14, p.danger)),
        ]
        .max_width(680)
        .spacing(if compact { 6 } else { 12 });
        container(body)
            .padding([if compact { 8 } else { 16 }, 24])
            .center_x(Fill)
            .height(Fill)
            .style(move |_| panel(p.paper, 0))
            .into()
    }

    pub(super) fn view(
        &self,
        p: Colors,
        preview: bool,
        compact: bool,
        now: NaiveDateTime,
    ) -> El<'_> {
        use Phase::*;
        if let Some(s) = &self.snapshot
            && s.web_form.is_some()
            && matches!(self.phase, Web | Checking)
        {
            return self.web_card(p, s, preview, compact, now);
        }
        let (heading, locked) = match self.phase {
            Web => ("Nộp trên Courses", false),
            Loading => ("Kiểm tra bài tập", false),
            Edit => ("Soạn bài nộp", false),
            Picking => ("Chọn tệp", true),
            Preparing => ("Kiểm tra nội dung", false),
            Review(_) => ("Xem lại trước khi gửi", false),
            Sending => ("Đang gửi tới Courses", true),
            Checking => ("Đang kiểm tra", true),
            Done(_) => ("Kết quả", false),
        };
        let source = if preview {
            "Mô phỏng. Không gửi lên Courses"
        } else if self.ticket.is_some() {
            "Đề xuất từ trợ lý AI"
        } else {
            "CourseFlow"
        };
        let back = (!locked).then(|| p.square("left", msg(Action::Back)));
        let topbar = row![
            back,
            label(heading, 16, p.ink).font(BOLD),
            gap(),
            label(source, 14, p.blue)
        ]
        .spacing(10)
        .align_y(Center)
        .height(42);
        let site = if preview {
            "Dữ liệu mẫu".to_owned()
        } else if let Some(s) = &self.snapshot {
            format!("{}, tài khoản #{}", self.item.site.name, s.account)
        } else {
            self.item.site.name.to_owned()
        };
        let mut due = self.item.due;
        let mut state = self.item.status;
        if let Some(s) = &self.snapshot {
            if s.due > 0
                && let Some(at) = chrono::DateTime::from_timestamp(s.due, 0)
            {
                due = at.with_timezone(&Local).naive_local();
            }
            if !matches!(self.phase, Done(_)) {
                state = s.status;
            }
        }
        let mut content = column![
            label(format!("{site}, {}", self.item.course), 14, p.muted),
            label(&self.item.title, 22, p.ink).font(BOLD),
            row![
                icon("clock", 16, p.muted),
                label(
                    format!("Hạn nộp {}", due.format("%H:%M, %d/%m/%Y")),
                    14,
                    p.muted
                ),
                gap(),
                label(state.label().1, 14, p.muted)
            ]
            .align_y(Center)
            .spacing(8),
            space().height(2)
        ]
        .spacing(if compact { 6 } else { 10 });
        let mut foot = Row::new().align_y(Center).spacing(8);
        if !locked && !self.item.page.is_empty() {
            foot = foot.push(
                p.text_action(
                    row![
                        label("Mở trên Courses", 14, p.blue),
                        icon("open", 15, p.blue)
                    ]
                    .spacing(8)
                    .align_y(Center),
                    Msg::Open(self.item.page.clone()),
                ),
            );
        }
        foot = foot.push(gap());
        let caption = |s| label(s, 14, p.ink).font(BOLD);
        match (&self.phase, &self.snapshot) {
            (Edit, Some(s)) => {
                if let Some(group) = s.group {
                    content = content.push(label(
                        format!("Bài chung của nhóm {group}. Thay đổi sẽ áp dụng cho cả nhóm."),
                        14,
                        p.danger,
                    ));
                }
                if s.max_files > 0 {
                    let mut rules = format!("Tối đa {} tệp", s.max_files);
                    if s.max_bytes > 0 {
                        rules.push_str(&format!(", {}/tệp", size(s.max_bytes)));
                    }
                    if !s.extensions.is_empty() {
                        rules.push_str(&format!(", {}", s.extensions));
                    }
                    let mut files = column![
                        row![
                            column![caption("Tệp nộp bài"), label(rules, 14, p.muted)]
                                .spacing(5)
                                .width(Fill),
                            p.btn(
                                label("Chọn tệp…", 14, p.blue).font(BOLD),
                                msg(Action::Pick),
                                p.tint
                            )
                        ]
                        .align_y(Center)
                        .spacing(10),
                        (!compact).then(|| label(
                            cmd!("Kéo tệp vào đây hoặc dùng ", "O", "."),
                            14,
                            p.muted
                        ))
                    ]
                    .spacing(9);
                    if !self.suggested.is_empty() {
                        files = files.push(label(
                            format!(
                                "AI gợi ý {}. Bạn tự chọn tệp từ máy.",
                                self.suggested.join(", ")
                            ),
                            14,
                            p.blue,
                        ));
                    }
                    for name in &s.files {
                        let keep = !self.draft.remove.contains(name);
                        files = files.push(line(p.line)).push(
                            row![
                                label(
                                    format!("{}: {name}", if keep { "Giữ lại" } else { "Sẽ bỏ" }),
                                    14,
                                    if keep { p.ink } else { p.danger }
                                )
                                .width(Fill),
                                p.text_action(
                                    label(if keep { "Bỏ tệp" } else { "Giữ lại" }, 14, p.blue),
                                    msg(Action::Keep(name.clone(), !keep))
                                )
                            ]
                            .align_y(Center),
                        );
                    }
                    for (n, path) in self.draft.add.iter().enumerate() {
                        files = files.push(line(p.line)).push(
                            row![
                                label(path.to_string_lossy(), 14, p.ink).width(Fill),
                                p.text_action(label("Bỏ tệp", 14, p.blue), msg(Action::Remove(n)))
                            ]
                            .align_y(Center),
                        );
                    }
                    content = content.push(
                        container(files)
                            .padding(if compact { 12 } else { 16 })
                            .width(Fill)
                            .style(move |_| p.surface(12)),
                    );
                }
                if s.allow_text {
                    let mut title = row![caption("Nội dung hoặc liên kết"), gap()].align_y(Center);
                    if s.max_words > 0 {
                        title =
                            title.push(label(format!("Tối đa {} từ", s.max_words), 14, p.muted));
                    }
                    content = content.push(title).push(
                        text_editor(&self.editor)
                            .id("submit-text")
                            .height(if compact { 82 } else { 122 })
                            .style(move |_, status| text_editor::Style {
                                background: p.sky.into(),
                                border: border::rounded(12).width(1).color(match status {
                                    text_editor::Status::Focused { .. } => p.blue,
                                    text_editor::Status::Hovered => p.rule,
                                    _ => p.line,
                                }),
                                value: p.ink,
                                selection: p.tint,
                                placeholder: p.muted,
                            })
                            .padding(12)
                            .font(FONT)
                            .size(16)
                            .placeholder("Nhập nội dung bài nộp…")
                            .on_action(|a| msg(Action::Edit(a))),
                    );
                }
                if s.draft_enabled {
                    foot = foot.push(p.text_action(
                        label("Xem lại bản nháp", 14, p.blue),
                        msg(Action::Review(true)),
                    ));
                }
                foot = foot.push(primary(p, "Xem lại bài nộp", msg(Action::Review(false))));
            }
            (Review(review), Some(s)) => {
                let mut changes = column![].spacing(9);
                for name in &s.files {
                    let (change, color) = if self.draft.remove.contains(name) {
                        ("Bỏ", p.danger)
                    } else {
                        ("Giữ", p.muted)
                    };
                    changes = changes.push(label(format!("{change}: {name}"), 14, color));
                }
                for (path, bytes) in self.draft.add.iter().zip(&review.sizes) {
                    changes = changes.push(label(
                        format!("Thêm: {}, {}", path.display(), size(*bytes)),
                        14,
                        p.ink,
                    ));
                }
                if let Some(old) = &s.text
                    && *old != self.draft.text
                {
                    changes = changes
                        .push(label("Nội dung sẽ thay thế", 14, p.danger))
                        .push(label(old, 16, p.muted))
                        .push(line(p.line));
                }
                if !self.draft.text.is_empty() {
                    changes = changes
                        .push(caption(if s.text.as_ref() == Some(&self.draft.text) {
                            "Giữ nguyên nội dung"
                        } else {
                            "Nội dung mới"
                        }))
                        .push(label(&self.draft.text, 16, p.ink));
                } else if s.text.is_some() {
                    changes = changes.push(label("Sẽ bỏ phần văn bản.", 14, p.danger));
                }
                content = content.push(p.body(changes));
                if let Some(group) = s.group {
                    content = content.push(
                        checkbox(self.consent.group)
                            .label(format!(
                                "Tôi xác nhận thao tác này áp dụng cho cả nhóm {group} (Alt+1)"
                            ))
                            .text_size(14)
                            .on_toggle(|_| msg(Action::ToggleConsent(1))),
                    );
                }
                if review.overwrites {
                    content = content.push(
                        checkbox(self.consent.overwrite)
                            .label("Tôi đồng ý thay đổi bài đã lưu trên Courses (Alt+2)")
                            .text_size(14)
                            .on_toggle(|_| msg(Action::ToggleConsent(2))),
                    );
                }
                if let Some(statement) = &s.statement {
                    content = content
                        .push(caption("Cam kết của trường"))
                        .push(label(statement, 14, p.muted))
                        .push(
                            checkbox(self.consent.statement)
                                .label("Tôi đồng ý với cam kết trên (Alt+3)")
                                .text_size(14)
                                .on_toggle(|_| msg(Action::ToggleConsent(3))),
                        );
                }
                let (action, hint) = if self.draft.save_draft {
                    (
                        "Lưu nháp",
                        "Bản nháp sẽ được lưu trên Courses. Bạn vẫn cần nộp chính thức.",
                    )
                } else {
                    (
                        "Nộp bài",
                        "Sau khi nộp, bạn có thể không được phép sửa bài.",
                    )
                };
                if !preview {
                    content = content.push(label(hint, 14, p.muted));
                }
                content = content.push(
                    checkbox(self.consent.confirmed)
                        .label("Tôi đã kiểm tra bài và nội dung sẽ gửi (Alt+4)")
                        .text_size(14)
                        .on_toggle(|_| msg(Action::ToggleConsent(4))),
                );
                let ready = self.consent.confirmed
                    && (s.group.is_none() || self.consent.group)
                    && (!review.overwrites || self.consent.overwrite)
                    && (s.statement.is_none() || self.consent.statement);
                foot = foot
                    .push(p.text_action(label("Sửa lại", 14, p.ink), msg(Action::Back)))
                    .push(when_ready(p, action, ready, Action::Confirm));
            }
            (Done(note), _) => {
                content = content.push(p.body(label(*note, 16, p.ink)));
                if !preview && self.snapshot.is_some() {
                    foot = foot.push(
                        p.text_action(label("Kiểm tra lại", 14, p.blue), msg(Action::Verify)),
                    );
                }
                foot = foot.push(primary(p, "Đóng", msg(Action::Back)));
            }
            (phase, _) => {
                let text = match phase {
                    Loading => "Đang đọc yêu cầu và quyền nộp bài…",
                    Picking => "Chọn tệp trong cửa sổ hệ thống.",
                    Preparing => "Đang kiểm tra tệp và nội dung…",
                    Sending => "Đợi Courses xác nhận. Đóng cửa sổ không huỷ thao tác đã gửi.",
                    _ => "Đang đối chiếu với Courses…",
                };
                content = content.push(label(text, 16, p.muted));
            }
        }
        let body = column![
            topbar,
            line(p.line),
            vertical_scroll(p, container(content).padding(padding::right(16)))
                .id("submission")
                .height(Fill),
            self.error.map(|e| label(e, 14, p.danger)),
            line(p.line),
            foot.height(42)
        ]
        .width(Fill)
        .max_width(680)
        .spacing(if compact { 6 } else { 12 });
        container(body)
            .padding([if compact { 8 } else { 16 }, 24])
            .center_x(Fill)
            .height(Fill)
            .style(move |_| panel(p.paper, 0))
            .into()
    }
}

#[cfg(debug_assertions)]
impl Flow {
    // For the README pictures made by shots.rs.
    pub(super) fn sample_text(&mut self, text: &str) {
        self.editor.perform(widget::text_editor::Action::Edit(
            widget::text_editor::Edit::Paste(Arc::new(text.into())),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn preview() -> App {
        let mut app = App::new(true).0;
        let key = app.items[0].key();
        let _ = app.update(Msg::Detail(key));
        let _ = app.update(Msg::Submit(Action::Start(key)));
        app
    }
    #[test]
    fn web_form_cannot_be_confirmed_by_shortcuts() {
        let mut app = preview();
        let flow = app.submission.as_mut().unwrap();
        let mut snapshot = flow.snapshot.take().unwrap();
        snapshot.web_form = Some(submission::WebForm {
            url: flow.item.page.clone(),
            fitnhom: true,
        });
        flow.draft.text = "Nội dung mẫu".into();
        flow.suggested = vec!["Bai.zip".into()];
        flow.load(Ok(Box::new(snapshot)));
        assert_eq!(flow.draft.text, "Nội dung mẫu");
        assert_eq!(flow.suggested, ["Bai.zip"]);
        let _ = app.view();
        for action in [
            Action::Review(false),
            Action::ToggleConsent(4),
            Action::Confirm,
            Action::Verify,
        ] {
            let _ = app.update(msg(action));
            assert!(matches!(app.submission.as_ref().unwrap().phase, Phase::Web));
        }
    }
    #[test]
    fn a_group_choice_goes_to_the_browser_without_a_page() {
        for fitnhom in [true, false] {
            let mut app = preview();
            let flow = app.submission.as_mut().unwrap();
            let mut snapshot = flow.snapshot.take().unwrap();
            snapshot.web_form = Some(submission::WebForm {
                url: flow.item.page.clone(),
                fitnhom,
            });
            flow.phase = Phase::Loading;
            assert!(flow.quiet());
            let tag = flow.id.clone();
            let _ = app.view();
            let task = app.update(msg(Action::Loaded(tag, Ok(Box::new(snapshot)))));
            assert_eq!(app.submission.is_none(), fitnhom);
            assert_eq!(app.detail, Some(app.items[0].key()));
            assert!(task.units() > 0);
        }
    }
    #[test]
    fn closing_the_detail_abandons_a_quiet_load() {
        let mut app = preview();
        app.submission.as_mut().unwrap().phase = Phase::Loading;
        let _ = app.update(Msg::Escape);
        assert!(app.submission.is_none());
        assert!(!app.popup.value());
    }
    #[test]
    fn a_status_check_stays_on_the_web_card() {
        let mut app = preview();
        let flow = app.submission.as_mut().unwrap();
        flow.snapshot.as_mut().unwrap().web_form = Some(submission::WebForm {
            url: flow.item.page.clone(),
            fitnhom: true,
        });
        flow.phase = Phase::Web;
        app.preview = false;
        for (outcome, status) in [
            (Err("Mất mạng"), Status::Open),
            (
                Ok(Outcome {
                    status: Some(Status::Submitted),
                    waiting_team: false,
                    message: "Đã nộp",
                }),
                Status::Submitted,
            ),
        ] {
            let _ = app.update(msg(Action::Verify));
            let flow = app.submission.as_ref().unwrap();
            assert!(matches!(flow.phase, Phase::Checking));
            let tag = flow.id.clone();
            let _ = app.update(msg(Action::Finished(tag, outcome)));
            let flow = app.submission.as_ref().unwrap();
            assert!(matches!(flow.phase, Phase::Web));
            assert!(flow.note.is_some());
            assert_eq!(flow.snapshot.as_ref().unwrap().status, status);
            let _ = app.view();
        }
        assert_eq!(app.items[0].status, Status::Submitted);
    }
    #[test]
    fn recheck_ignores_previous_result() {
        let mut app = preview();
        let flow = app.submission.as_mut().unwrap();
        let old = flow.id.clone();
        flow.phase = Phase::Sending;
        let _ = app.update(msg(Action::Finished(
            old.clone(),
            Ok(Outcome {
                status: Some(Status::Draft),
                waiting_team: false,
                message: "Bản nháp",
            }),
        )));
        assert_eq!(app.items[0].status, Status::Draft);
        app.preview = false;
        let _ = app.update(msg(Action::Verify));
        let _ = app.update(msg(Action::Finished(old, Err("Cũ"))));
        assert!(matches!(app.submission.unwrap().phase, Phase::Checking));
    }
    #[test]
    fn enter_does_not_submit_and_escape_returns_to_details() {
        let mut app = preview();
        let _ = app.update(Msg::ChooseSuggestion);
        assert!(matches!(
            app.submission.as_ref().unwrap().phase,
            Phase::Edit
        ));
        let _ = app.update(Msg::Escape);
        assert!(app.submission.is_none());
        assert_eq!(app.detail, Some(app.items[0].key()));
    }
    #[test]
    fn callbacks_are_bound_to_the_active_session() {
        let mut app = preview();
        app.submission.as_mut().unwrap().phase = Phase::Picking;
        let _ = app.update(Msg::Submit(Action::Picked(
            Arc::new(()),
            Ok(vec!["wrong.pdf".into()]),
        )));
        assert!(app.submission.unwrap().draft.add.is_empty());
    }
    #[test]
    fn back_keeps_text_but_invalidates_approval() {
        let mut app = preview();
        let flow = app.submission.as_mut().unwrap();
        flow.editor = text_editor::Content::with_text("Xem lại");
        flow.draft.text = flow.editor.text();
        flow.phase = Phase::Review(Box::new(
            submission::review(flow.snapshot.clone().unwrap(), flow.draft.clone()).unwrap(),
        ));
        flow.consent.group = true;
        let _ = app.update(Msg::Escape);
        let flow = app.submission.unwrap();
        assert_eq!(flow.editor.text(), "Xem lại");
        assert!(!flow.consent.group);
        assert!(matches!(flow.phase, Phase::Edit));
    }
    #[test]
    fn group_changes_need_each_confirmation_and_cannot_send_twice() {
        let mut app = preview();
        let f = app.submission.as_mut().unwrap();
        let s = f.snapshot.as_mut().unwrap();
        s.text = Some("Bản cũ".into());
        s.statement = Some("Cam kết".into());
        s.group = Some(7);
        f.draft.text = "Bản mới".into();
        f.phase = Phase::Review(Box::new(
            submission::review(s.clone(), f.draft.clone()).unwrap(),
        ));
        for n in [4, 1, 2, 3] {
            let _ = app.update(msg(Action::Confirm));
            assert!(matches!(
                app.submission.as_ref().unwrap().phase,
                Phase::Review(_)
            ));
            let _ = app.update(msg(Action::ToggleConsent(n)));
        }
        let _ = app.update(Msg::ChooseSuggestion);
        assert!(matches!(
            app.submission.as_ref().unwrap().phase,
            Phase::Review(_)
        ));
        let _ = app.update(msg(Action::Confirm));
        assert!(matches!(
            app.submission.as_ref().unwrap().phase,
            Phase::Sending
        ));
        assert_eq!(app.update(msg(Action::Confirm)).units(), 0);
        let _ = app.update(Msg::Escape);
        assert!(app.submission.is_some());
    }
    #[test]
    fn verified_result_updates_only_the_selected_assignment_until_expiry() {
        let mut app = preview();
        let f = app.submission.as_mut().unwrap();
        let tag = f.id.clone();
        let key = f.item.key();
        let due = f.item.due;
        f.phase = Phase::Sending;
        app.stale.push(key);
        let other = app.items[1].status;
        let _ = app.update(msg(Action::Finished(
            tag,
            Ok(Outcome {
                status: Some(Status::Submitted),
                waiting_team: false,
                message: "Đã nộp",
            }),
        )));
        assert_eq!(app.items[0].status, Status::Submitted);
        assert!(app.visible(&app.items[0]));
        assert!(!app.stale.contains(&key));
        assert_eq!(app.items[1].status, other);
        app.advance_clock(due);
        assert!(app.items.iter().all(|i| i.key() != key));
    }
}
