use super::*;
use crate::{
    mcp::Ticket,
    search::score,
    submission::{self, Consent, Draft, FitNhom, FitNhomKind, Outcome, Review, Snapshot},
};
use iced::widget::{checkbox, column, text_editor, text_input};
use std::{path::PathBuf, sync::Arc};
use subjects::size;

#[derive(Clone)]
pub(super) enum Action {
    Start((Site, u64)),
    Loaded(Arc<()>, Result<Box<Snapshot>>),
    Drop(PathBuf),
    Pick,
    Picked(Arc<()>, Result<Vec<PathBuf>>),
    Remove(usize),
    Keep(String, bool),
    FitNhomKind(FitNhomKind),
    FitNhomQuery(String),
    ApplyPreset,
    FitNhomToggle(u64),
    Edit(text_editor::Action),
    Review(bool),
    Prepared(Arc<()>, Result<Box<Review>>, Vec<String>),
    ToggleConsent(u8),
    FocusText,
    CopyProposal,
    ToggleStatement,
    Confirm,
    Finished(Arc<()>, Result<Outcome>),
    Verify,
    WebLogin,
    WebLogged(Arc<()>, Result<()>),
    Back,
    Discard,
    KeepEditing,
    RetryEdit,
}
// Editor events, server snapshots and local paths must stay out of debug output.
impl std::fmt::Debug for Action {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Submission")
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DoneKind {
    Success,
    Warning,
    Error,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ConsentSlot {
    Group,
    Overwrite,
    Statement,
    Confirmed,
}

fn consent_slots(s: &Snapshot, review: &Review) -> Vec<ConsentSlot> {
    let mut slots = Vec::with_capacity(4);
    if s.group.is_some() {
        slots.push(ConsentSlot::Group);
    }
    if review.overwrites {
        slots.push(ConsentSlot::Overwrite);
    }
    if s.statement.is_some() {
        slots.push(ConsentSlot::Statement);
    }
    slots.push(ConsentSlot::Confirmed);
    slots
}

enum Phase {
    Web,
    WebLogin,
    Loading,
    Edit,
    Picking,
    Preparing,
    Review(Box<Review>),
    Sending,
    Checking,
    Done(DoneKind, &'static str),
}

pub(super) struct Flow {
    id: Arc<()>,
    item: Item,
    ticket: Option<Ticket>,
    suggested: Vec<String>,
    snapshot: Option<Snapshot>,
    editor: text_editor::Content,
    draft: Draft,
    fitnhom_query: String,
    file_sizes: Vec<u64>,
    checklist: Vec<String>,
    consent: Consent,
    phase: Phase,
    error: Option<&'static str>,
    // Result of the last status check on the web-form card.
    note: Option<&'static str>,
    note_ok: bool,
    statement_open: bool,
    confirm_back: bool,
    retrying: bool,
    retry_origin: Option<(Site, u64, u64, Option<u64>, u64)>,
    // Set while taking README pictures: no sample-only labels.
    pub(super) capture: bool,
}
fn msg(action: Action) -> Msg {
    Msg::Submit(action)
}
fn top() -> Task<Msg> {
    widget::operation::snap_to("submission", widget::operation::RelativeOffset::START)
}
pub(super) fn shortcut(key: &str, modifiers: keyboard::Modifiers) -> Option<Msg> {
    use keyboard::Modifiers as M;
    let lower = key.to_ascii_lowercase();
    let action = match (modifiers, lower.as_str()) {
        (M::COMMAND, "o") => Action::Pick,
        (M::COMMAND, "l") => Action::FocusText,
        (M::COMMAND, "r") => Action::Review(false),
        (M::COMMAND, "d") => Action::Review(true),
        (M::ALT, "1" | "2" | "3" | "4") => Action::ToggleConsent(lower.as_bytes()[0] - b'0'),
        (mods, "s") if mods == M::COMMAND | M::SHIFT => Action::Confirm,
        _ => return None,
    };
    Some(msg(action))
}
impl Flow {
    // The group choice only exists on Courses. An AI request never opens the browser itself.
    // Still reading the assignment the student asked to submit: stay on its detail dialog.
    pub(super) fn quiet(&self) -> bool {
        self.ticket.is_none() && !self.retrying && matches!(self.phase, Phase::Loading)
    }
    // Writing to Courses (submit or save draft): quitting would stop it halfway.
    pub(super) fn holds_exit(&mut self) -> bool {
        let sending = matches!(self.phase, Phase::Sending);
        if sending {
            self.error = Some("Đang gửi bài, Lumus sẽ đóng được khi gửi xong.");
        }
        sending
    }
    fn has_retained_draft(&self) -> bool {
        self.ticket.is_none()
            && self.retrying
            && (!self.draft.text.is_empty()
                || !self.draft.add.is_empty()
                || !self.draft.remove.is_empty()
                || self.draft.fitnhom_kind.is_some())
    }
    fn dirty(&self) -> bool {
        if matches!(
            self.phase,
            Phase::Web | Phase::Loading | Phase::Done(DoneKind::Error, _)
        ) && self.has_retained_draft()
        {
            return true;
        }
        matches!(self.phase, Phase::Edit)
            && self.snapshot.as_ref().is_some_and(|s| {
                let fitnhom_dirty = s.fitnhom.as_ref().is_some_and(|f| {
                    self.draft.fitnhom_kind != f.selected_kind
                        || submission::normalized_members(
                            self.draft.fitnhom_kind,
                            &self.draft.fitnhom_members,
                        ) != f.selected_members
                });
                s.can_edit()
                    && (self.editor.text() != s.text.as_deref().unwrap_or("")
                        || !self.draft.add.is_empty()
                        || !self.draft.remove.is_empty()
                        || fitnhom_dirty)
            })
    }
    fn opens_browser(&self) -> bool {
        self.ticket.is_none()
            && !self.retrying
            && self.draft.text.is_empty()
            && self.draft.add.is_empty()
            && self.draft.remove.is_empty()
            && self
                .snapshot
                .as_ref()
                .and_then(|s| s.web_form.as_ref())
                .is_some_and(|form| form.fitnhom && !form.needs_web_login)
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
                    DoneKind::Error,
                    other
                        .err()
                        .unwrap_or("Yêu cầu từ trợ lý AI đã hết hạn hoặc bạn đã đổi tài khoản. Hãy đóng và yêu cầu lại."),
                );
                if let Some(t) = &self.ticket {
                    t.finish("blocked");
                }
                return;
            }
        };
        let retrying = self.retrying;
        if retrying
            && self
                .retry_origin
                .is_some_and(|origin| origin != s.attempt_key())
        {
            self.draft = Draft::default();
            self.file_sizes.clear();
            self.editor = text_editor::Content::new();
            self.consent = Consent::default();
            self.retrying = false;
            self.retry_origin = None;
            self.confirm_back = false;
            self.snapshot = Some(s);
            self.phase = Phase::Done(
                DoneKind::Error,
                "Tài khoản, nhóm hoặc lần nộp đã thay đổi nên Lumus không giữ bản đang soạn cũ. Hãy đóng và mở lại bài.",
            );
            return;
        }
        if s.web_form.is_some() {
            if let Some(ticket) = &self.ticket {
                ticket.finish("requires_courses");
            }
            self.phase = Phase::Web;
            self.snapshot = Some(s);
            return;
        }
        if retrying {
            self.draft.remove.retain(|n| s.files.contains(n));
            if let Some(f) = &s.fitnhom {
                let before = self.draft.fitnhom_members.len();
                self.draft
                    .fitnhom_members
                    .retain(|id| f.options.iter().any(|m| m.id == *id));
                if self.draft.fitnhom_members.len() < before {
                    self.error =
                        Some("Một số bạn đã chọn không còn trong danh sách lớp. Hãy kiểm tra lại.");
                }
            } else {
                self.draft.fitnhom_kind = None;
                self.draft.fitnhom_members.clear();
            }
        } else {
            if self.draft.text.is_empty() {
                self.draft.text = s.text.clone().unwrap_or_default();
            }
            if let Some(f) = &s.fitnhom {
                self.draft.fitnhom_kind = f.selected_kind;
                self.draft.fitnhom_members = f.selected_members.clone();
            } else {
                self.draft.fitnhom_kind = None;
                self.draft.fitnhom_members.clear();
            }
        }
        self.retrying = false;
        self.retry_origin = None;
        self.fitnhom_query.clear();
        if !s.allow_text && !self.draft.text.is_empty() {
            self.error = Some("Bài này không nhận nội dung gõ vào. Hãy chọn tệp từ máy.");
            self.draft.text.clear();
        }
        self.editor = text_editor::Content::with_text(&self.draft.text);
        self.snapshot = Some(s);
        self.phase = Phase::Edit;
    }
    fn add(&mut self, files: Vec<PathBuf>) {
        let Some(s) = &self.snapshot else { return };
        if !s.can_edit() || s.max_files == 0 {
            self.error = Some("Bài này không cho thêm tệp.");
            return;
        }
        let mut names: Vec<String> = s
            .files
            .iter()
            .filter(|n| !self.draft.remove.contains(n))
            .map(|n| n.to_lowercase())
            .collect();
        for p in &self.draft.add {
            if let Some(n) = p.file_name().and_then(|n| n.to_str()) {
                names.push(n.to_lowercase());
            }
        }
        let mut total_bytes: u64 = self.file_sizes.iter().sum();
        for path in files {
            if names.len() >= s.max_files {
                self.error = Some("Bài nhận không quá số tệp cho phép. Hãy bỏ bớt tệp.");
                return;
            }
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                self.error = Some("Tên tệp này không dùng được. Hãy đổi tên tệp rồi chọn lại.");
                return;
            };
            if name.contains(['/', '\\', '"', ':'])
                || name.chars().any(char::is_control)
                || name.trim() != name
            {
                self.error = Some("Tên tệp này không dùng được. Hãy đổi tên tệp rồi chọn lại.");
                return;
            }
            let lower = name.to_lowercase();
            if names.contains(&lower) {
                self.error = Some("Đã có tệp trùng tên. Muốn thay thì hãy bỏ tệp cũ trước.");
                return;
            }
            if !submission::allows_extension(&s.extensions, &lower) {
                self.error =
                    Some("Bài này không nhận loại tệp đó. Xem yêu cầu của bài trên Courses.");
                return;
            }
            let Ok(meta) = std::fs::symlink_metadata(&path) else {
                self.error = Some("Không đọc được tệp. Kiểm tra tệp còn ở đúng chỗ rồi chọn lại.");
                return;
            };
            if !meta.is_file() {
                self.error = Some("Chỉ chọn được tệp trên máy, không chọn được thư mục.");
                return;
            }
            let len = meta.len();
            if len == 0
                || (s.max_bytes > 0 && len > s.max_bytes)
                || total_bytes + len > 128 * 1024 * 1024
            {
                self.error = Some("Tệp trống hoặc quá nặng để nộp.");
                return;
            }
            names.push(lower);
            total_bytes += len;
            self.draft.add.push(path);
            self.file_sizes.push(len);
        }
        self.error = None;
        self.confirm_back = false;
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
                // From the dialog, or from a page with no other work open.
                && ticket
                    .as_ref()
                    .map_or(self.detail.is_none_or(|open| open == key), |t| {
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
            fitnhom_query: String::new(),
            file_sizes: vec![],
            checklist: vec![],
            consent: Consent::default(),
            phase: Phase::Loading,
            error: None,
            note: None,
            note_ok: false,
            statement_open: false,
            confirm_back: false,
            retrying: false,
            retry_origin: None,
            capture: false,
        };
        let suggest = flow.ticket.is_none();
        let load = if self.preview {
            flow.load(Ok(Box::new(submission::mock(key.0, key.1))));
            Task::none()
        } else {
            worker(
                move || submission::inspect(key.0, key.1, suggest).map(Box::new),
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
            Back | Discard
                if matches!(
                    f.phase,
                    Phase::Sending | Phase::Checking | Phase::Picking | Phase::WebLogin
                ) =>
            {
                return Task::none();
            }
            Back if matches!(f.phase, Phase::Preparing) => {
                f.id = Arc::new(());
                f.phase = Phase::Edit;
                f.error = None;
                f.confirm_back = false;
            }
            Back if reviewing => {
                f.consent = Consent::default();
                f.phase = Phase::Edit;
                f.error = None;
                f.confirm_back = false;
            }
            Back if f.dirty() && !f.confirm_back => {
                f.confirm_back = true;
                return Task::none();
            }
            KeepEditing => {
                f.confirm_back = false;
                return Task::none();
            }
            Back | Discard => {
                if !matches!(f.phase, Phase::Done(..))
                    && let Some(t) = &f.ticket
                {
                    t.finish("cancelled");
                }
                self.submission = None;
                let reload = if self.again && !self.busy {
                    self.update(Msg::Reload)
                } else {
                    Task::none()
                };
                return Task::batch([self.check_page(), reload]);
            }
            RetryEdit
                if (matches!(f.phase, Phase::Done(..))
                    && (f.snapshot.as_ref().is_some_and(Snapshot::can_edit)
                        || f.has_retained_draft()))
                    || (matches!(f.phase, Phase::Web) && f.has_retained_draft()) =>
            {
                if f.ticket.as_ref().is_some_and(|t| !t.valid()) {
                    f.ticket = None;
                }
                if f.retry_origin.is_none() {
                    f.retry_origin = f.snapshot.as_ref().map(Snapshot::attempt_key);
                }
                if matches!(f.phase, Phase::Done(..))
                    && f.snapshot.as_ref().is_some_and(Snapshot::can_edit)
                    && !f.has_retained_draft()
                {
                    f.draft.text = f.editor.text();
                }
                let next_id = Arc::new(());
                f.id = next_id.clone();
                f.phase = Phase::Loading;
                f.consent = Consent::default();
                f.error = None;
                f.confirm_back = false;
                f.retrying = true;
                let (site, assign_id) = f.item.key();
                let suggest = f.ticket.is_none();
                if self.preview {
                    f.load(Ok(Box::new(submission::mock(site, assign_id))));
                } else {
                    return worker(
                        move || submission::inspect(site, assign_id, suggest).map(Box::new),
                        move |s| msg(Action::Loaded(next_id.clone(), s)),
                    );
                }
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
                    let reload = if self.again && !self.busy {
                        self.update(Msg::Reload)
                    } else {
                        Task::none()
                    };
                    return Task::batch([Task::done(Msg::Open(url)), self.check_page(), reload]);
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
            Pick if editing
                && f.snapshot
                    .as_ref()
                    .is_some_and(|s| s.can_edit() && s.max_files > 0) =>
            {
                f.confirm_back = false;
                f.phase = Phase::Picking;
                let exts: Vec<String> = f
                    .snapshot
                    .as_ref()
                    .map(|s| submission::dialog_extensions(&s.extensions))
                    .unwrap_or_default();
                return worker(
                    move || {
                        let mut dialog = rfd::FileDialog::new().set_title("Chọn tệp nộp bài");
                        if !exts.is_empty() {
                            let refs: Vec<&str> = exts.iter().map(String::as_str).collect();
                            dialog = dialog.add_filter("Tệp nộp bài", &refs);
                        }
                        Ok(dialog.pick_files().unwrap_or_default())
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
            Remove(n)
                if editing
                    && f.snapshot.as_ref().is_some_and(Snapshot::can_edit)
                    && n < f.draft.add.len() =>
            {
                f.draft.add.remove(n);
                if n < f.file_sizes.len() {
                    f.file_sizes.remove(n);
                }
                f.confirm_back = false;
                f.error = None;
            }
            Keep(name, keep) if editing && f.snapshot.as_ref().is_some_and(Snapshot::can_edit) => {
                f.draft.remove.retain(|x| x != &name);
                if !keep && f.snapshot.as_ref().is_some_and(|s| s.files.contains(&name)) {
                    f.draft.remove.push(name);
                }
                f.confirm_back = false;
                f.error = None;
            }
            ApplyPreset if editing && f.ticket.is_none() && f.draft.fitnhom_kind.is_none() => {
                if let Some(fit) = f
                    .snapshot
                    .as_ref()
                    .filter(|s| s.can_edit())
                    .and_then(|s| s.fitnhom.as_ref())
                    && fit.selected_kind.is_none()
                    && let Some(preset) = &fit.preset
                    && (preset.kind == submission::FitNhomKind::Solo || !preset.members.is_empty())
                {
                    f.draft.fitnhom_kind = Some(preset.kind);
                    f.draft.fitnhom_members.clone_from(&preset.members);
                    f.fitnhom_query.clear();
                    f.confirm_back = false;
                    f.error = None;
                }
            }
            FitNhomKind(kind)
                if editing
                    && f.snapshot
                        .as_ref()
                        .is_some_and(|s| s.can_edit() && s.fitnhom.is_some()) =>
            {
                f.draft.fitnhom_kind = Some(kind);
                if kind == submission::FitNhomKind::Solo {
                    f.fitnhom_query.clear();
                }
                f.confirm_back = false;
                f.error = None;
                return Task::none();
            }
            FitNhomQuery(q)
                if editing
                    && f.snapshot
                        .as_ref()
                        .is_some_and(|s| s.can_edit() && s.fitnhom.is_some()) =>
            {
                f.fitnhom_query = q;
                return Task::none();
            }
            FitNhomToggle(uid)
                if editing
                    && f.snapshot.as_ref().is_some_and(|s| {
                        s.can_edit()
                            && s.fitnhom
                                .as_ref()
                                .is_some_and(|fit| fit.options.iter().any(|m| m.id == uid))
                    }) =>
            {
                f.draft.fitnhom_kind = Some(submission::FitNhomKind::Group);
                if let Some(pos) = f.draft.fitnhom_members.iter().position(|&id| id == uid) {
                    f.draft.fitnhom_members.remove(pos);
                } else {
                    f.draft.fitnhom_members.push(uid);
                }
                f.confirm_back = false;
                f.error = None;
                return Task::none();
            }
            FocusText
                if editing
                    && f.snapshot
                        .as_ref()
                        .is_some_and(|s| s.can_edit() && s.allow_text) =>
            {
                return widget::operation::focus("submit-text");
            }
            Edit(action)
                if editing
                    && f.snapshot
                        .as_ref()
                        .is_some_and(|s| s.can_edit() && s.allow_text) =>
            {
                f.editor.perform(action);
                f.confirm_back = false;
                f.error = None;
                return Task::none();
            }
            Review(save_draft)
                if editing
                    && (!save_draft || f.snapshot.as_ref().is_some_and(|s| s.draft_enabled)) =>
            {
                f.confirm_back = false;
                if f.ticket.as_ref().is_some_and(|t| !t.valid()) {
                    f.error = Some("Yêu cầu từ trợ lý AI đã hết hạn. Hãy đóng và yêu cầu lại.");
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
                let description = self.insight.description(&f.item);
                return worker(
                    move || {
                        let review = Box::new(submission::review(s, d)?);
                        let checks = review.checklist(&description);
                        Ok((review, checks))
                    },
                    move |r| match r {
                        Ok((review, checks)) => msg(Prepared(id.clone(), Ok(review), checks)),
                        Err(e) => msg(Prepared(id.clone(), Err(e), Vec::new())),
                    },
                );
            }
            Prepared(tag, r, checks)
                if Arc::ptr_eq(&tag, &id) && matches!(f.phase, Phase::Preparing) =>
            {
                match r {
                    Ok(r) => {
                        f.checklist = checks;
                        f.phase = Phase::Review(r)
                    }
                    Err(e) => {
                        f.phase = Phase::Edit;
                        f.error = Some(e)
                    }
                }
            }
            ToggleConsent(n) if reviewing => {
                let Phase::Review(review) = &f.phase else {
                    return Task::none();
                };
                let Some(s) = &f.snapshot else {
                    return Task::none();
                };
                let slots = consent_slots(s, review);
                let Some(slot) = usize::from(n).checked_sub(1).and_then(|i| slots.get(i)) else {
                    return Task::none();
                };
                let toggle = match slot {
                    ConsentSlot::Group => &mut f.consent.group,
                    ConsentSlot::Overwrite => &mut f.consent.overwrite,
                    ConsentSlot::Statement => &mut f.consent.statement,
                    ConsentSlot::Confirmed => &mut f.consent.confirmed,
                };
                *toggle = !*toggle;
                f.error = None;
                return Task::none();
            }
            Confirm if reviewing => {
                if self.busy || f.ticket.as_ref().is_some_and(|t| !t.valid()) {
                    f.error = Some(if self.busy {
                        "Lumus đang cập nhật bài. Chờ một lúc rồi bấm xác nhận lại."
                    } else {
                        "Yêu cầu từ trợ lý AI đã hết hạn. Hãy đóng và yêu cầu lại."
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
                // Held before looking, so an update cannot slip into its installer in between.
                self.update.hold_install(true);
                if self.update.installing() {
                    self.update.hold_install(false);
                    f.error = Some("Lumus đang cài bản cập nhật. Đợi xong rồi gửi.");
                    return Task::none();
                }
                let ticket = f.ticket.clone();
                let site = f.item.site;
                let preview = self.preview;
                let expected_token = if preview {
                    None
                } else {
                    crate::login::saved(site).ok().flatten()
                };
                f.phase = Phase::Sending;
                f.error = None;
                return worker(
                    move || {
                        Ok(submission::send(approved, || {
                            ticket.as_ref().is_none_or(Ticket::valid)
                                && (preview
                                    || expected_token.as_ref().is_some_and(|tok| {
                                        crate::login::saved(site).ok().flatten().as_deref()
                                            == Some(tok.as_str())
                                    }))
                        }))
                    },
                    move |result| msg(Finished(id.clone(), result)),
                );
            }
            Verify
                if matches!(f.phase, Phase::Done(..) | Phase::Web)
                    && f.snapshot.is_some()
                    && !self.preview =>
            {
                let Some(s) = f.snapshot.clone() else {
                    return Task::none();
                };
                f.error = None;
                f.phase = Phase::Checking;
                return worker(
                    move || Ok(submission::verify(s)),
                    move |out| msg(Finished(id.clone(), out)),
                );
            }
            WebLogin
                if matches!(f.phase, Phase::Web)
                    && !self.preview
                    && f.ticket.is_none()
                    && f.snapshot
                        .as_ref()
                        .and_then(|s| s.web_form.as_ref())
                        .is_some_and(|w| w.needs_web_login) =>
            {
                let Some(s) = &f.snapshot else {
                    return Task::none();
                };
                let site = f.item.site;
                let account = s.account;
                f.error = None;
                f.phase = Phase::WebLogin;
                return worker(
                    move || submission::web_login(site, account),
                    move |res| msg(WebLogged(id.clone(), res)),
                );
            }
            WebLogged(tag, res) if Arc::ptr_eq(&tag, &id) && matches!(f.phase, Phase::WebLogin) => {
                match res {
                    Ok(()) => {
                        let next_id = Arc::new(());
                        f.id = next_id.clone();
                        f.phase = Phase::Loading;
                        f.error = None;
                        let (site, assign_id) = f.item.key();
                        let suggest = f.ticket.is_none();
                        return worker(
                            move || submission::inspect(site, assign_id, suggest).map(Box::new),
                            move |s| msg(Action::Loaded(next_id.clone(), s)),
                        );
                    }
                    Err(e) => {
                        f.error = Some(e);
                        f.phase = Phase::Web;
                    }
                }
            }
            Finished(tag, result)
                if Arc::ptr_eq(&tag, &id)
                    && matches!(f.phase, Phase::Checking | Phase::Sending) =>
            {
                f.id = Arc::new(());
                f.error = None;
                self.update.hold_install(false);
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
                let ok_outcome = match &result {
                    Ok(o) if matches!(o.status, Some(Status::Submitted)) && !o.waiting_team => {
                        DoneKind::Success
                    }
                    Ok(o)
                        if f.draft.save_draft
                            && matches!(o.status, Some(Status::Draft))
                            && !o.waiting_team =>
                    {
                        DoneKind::Success
                    }
                    Ok(o) if o.status.is_some() => DoneKind::Warning,
                    _ => DoneKind::Error,
                };
                let note = result.map_or(
                    "Lumus chưa kiểm tra được. Hãy mở bài trên Courses để xem trước khi nộp lại.",
                    |o| o.message,
                );
                if let Some(s) = f.snapshot.as_mut().filter(|s| s.web_form.is_some()) {
                    s.status = status.unwrap_or(s.status);
                    f.item.status = s.status;
                    f.note = Some(note);
                    f.note_ok = ok_outcome != DoneKind::Error;
                    f.phase = Phase::Web;
                } else {
                    f.item.status = status.unwrap_or(Status::Unknown);
                    f.phase = Phase::Done(ok_outcome, note);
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

pub(super) fn primary(
    p: Colors,
    name: impl Into<std::borrow::Cow<'static, str>>,
    action: Msg,
) -> Primary {
    let external = matches!(action, Msg::Open(_));
    let button = p
        .btn(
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
            border: border::rounded(18),
            ..Default::default()
        });
    Primary {
        button,
        live: true,
        alpha: p.ink.a,
    }
}
// A blue button, which spreads its wings while it can be pressed.
pub(super) struct Primary {
    button: Control<'static>,
    live: bool,
    alpha: f32,
}
impl Primary {
    pub(super) fn padding(mut self, padding: impl Into<iced::Padding>) -> Self {
        self.button = self.button.padding(padding);
        self
    }
    pub(super) fn on_press_maybe(mut self, msg: Option<Msg>) -> Self {
        self.live = msg.is_some();
        self.button = self.button.on_press_maybe(msg);
        self
    }
}
impl From<Primary> for El<'static> {
    fn from(b: Primary) -> Self {
        let (live, alpha) = (b.live, b.alpha);
        controls::with(b.button, controls::Wings { live, alpha })
    }
}

pub(super) fn when_ready(
    p: Colors,
    action: &'static str,
    ready: bool,
    on_press: Action,
) -> Primary {
    when(p, action, ready, msg(on_press))
}
pub(super) fn when(p: Colors, action: &'static str, ready: bool, on_press: Msg) -> Primary {
    if ready {
        primary(p, action, on_press)
    } else {
        let button = control(label(action, 14, p.muted).font(BOLD))
            .padding([10, 16])
            .style(move |_, _| button::Style {
                background: Some(p.sky.into()),
                border: border::rounded(18),
                ..Default::default()
            });
        Primary {
            button,
            live: false,
            alpha: p.ink.a,
        }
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
        let source = if preview && !self.capture {
            "Bản thử, không gửi gì lên Courses"
        } else if self.ticket.is_some() {
            "Đề xuất từ trợ lý AI"
        } else {
            ""
        };
        let topbar = row![
            (!checking).then(|| p.tip(p.square("left", msg(Action::Back)), "Đóng (Esc)")),
            label("Nộp trên Courses", 16, p.ink).font(BOLD),
            gap(),
            label(source, 14, p.blue)
        ]
        .spacing(10)
        .align_y(Center)
        .height(42);
        let due = chrono::DateTime::from_timestamp(s.due, 0)
            .filter(|_| s.due > 0)
            .map_or(self.item.real_due(), |at| {
                at.with_timezone(&Local).naive_local()
            });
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
        let need_login = form.needs_web_login && !preview && self.ticket.is_none();
        if !done {
            card = card.push(
                column![
                    label(
                        if need_login {
                            "Đăng nhập phiên web Courses"
                        } else {
                            "Hoàn tất trong trình duyệt"
                        },
                        16,
                        p.ink
                    )
                    .font(BOLD),
                    label(
                        if need_login {
                            "Đăng nhập phiên web Courses trong cửa sổ riêng (dùng lại khi còn hiệu lực) để chọn cá nhân/nhóm và nộp ngay trong Lumus, hoặc mở trên trình duyệt."
                        } else if form.fitnhom {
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
                    label(
                        if self.ticket.is_some() {
                            "Nội dung AI gợi ý"
                        } else {
                            "Nội dung đã soạn"
                        },
                        14,
                        p.ink
                    )
                    .font(BOLD),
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
            let color = if self.note_ok { p.blue } else { p.danger };
            let bg = if self.note_ok {
                p.tint
            } else {
                mix(p.paper, p.danger, 0.12)
            };
            card = card.push(
                container(
                    row![
                        icon(if self.note_ok { "tick" } else { "alert" }, 16, color),
                        label(note, 14, p.ink).width(Fill)
                    ]
                    .align_y(Center)
                    .spacing(8),
                )
                .padding(12)
                .width(Fill)
                .style(move |_| panel(bg, 8)),
            );
        }
        if let Some(err) = self.error {
            card = card.push(label(err, 14, p.danger));
        }
        let open = Msg::Open(form.url.clone());
        let again = p.text_action(label("Mở lại biểu mẫu", 14, p.blue), open.clone());
        let check = "Tôi đã nộp, kiểm tra";
        let actions = row![gap()].spacing(8).align_y(Center);
        card = card.push(if checking {
            actions.push(when_ready(p, "Đang kiểm tra…", false, Action::Verify))
        } else if self.confirm_back {
            actions
                .push(label("Bỏ bài đang soạn?", 14, p.ink))
                .push(p.text_action(label("Ở lại", 14, p.blue), msg(Action::KeepEditing)))
                .push(p.danger_btn(label("Rời khỏi", 14, p.danger), msg(Action::Discard)))
        } else if done {
            actions
                .push(again)
                .push(primary(p, "Đóng", msg(Action::Back)))
        } else if need_login {
            let actions = if self.has_retained_draft() {
                actions
                    .push(p.text_action(label("Thử tải lại", 14, p.blue), msg(Action::RetryEdit)))
            } else {
                actions
            };
            actions
                .push(p.text_action(label("Mở trên trình duyệt", 14, p.blue), open))
                .push(primary(
                    p,
                    "Đăng nhập phiên web Courses",
                    msg(Action::WebLogin),
                ))
        } else {
            let actions = if self.has_retained_draft() {
                actions
                    .push(p.text_action(label("Thử tải lại", 14, p.blue), msg(Action::RetryEdit)))
            } else {
                actions
            };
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
        reports: &report::Reports,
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
            WebLogin => ("Đăng nhập phiên web Courses", true),
            Loading => ("Kiểm tra bài tập", false),
            Edit => ("Soạn bài nộp", false),
            Picking => ("Chọn tệp", true),
            Preparing => ("Kiểm tra nội dung", false),
            Review(_) => ("Xem lại trước khi gửi", false),
            Sending => ("Đang gửi tới Courses", true),
            Checking => ("Đang kiểm tra", true),
            Done(..) => ("Kết quả", false),
        };
        let source = if preview && !self.capture {
            "Bản thử, không gửi gì lên Courses"
        } else if self.ticket.is_some() {
            "Đề xuất từ trợ lý AI"
        } else {
            ""
        };
        let back = (!locked).then(|| {
            p.tip(
                p.square("left", msg(Action::Back)),
                if matches!(self.phase, Review(_)) {
                    "Quay lại (Esc)"
                } else {
                    "Đóng (Esc)"
                },
            )
        });
        let topbar = row![
            back,
            label(heading, 16, p.ink).font(BOLD),
            gap(),
            label(source, 14, p.blue)
        ]
        .spacing(10)
        .align_y(Center)
        .height(42);
        let site = if preview && !self.capture {
            "Dữ liệu mẫu".to_owned()
        } else if let Some(s) = &self.snapshot
            && !self.capture
        {
            format!("{}, tài khoản #{}", self.item.site.name, s.account)
        } else {
            self.item.site.name.to_owned()
        };
        let mut due = self.item.real_due();
        let mut state = self.item.status;
        if let Some(s) = &self.snapshot {
            if s.due > 0
                && let Some(at) = chrono::DateTime::from_timestamp(s.due, 0)
            {
                due = at.with_timezone(&Local).naive_local();
            }
            if !matches!(self.phase, Done(..)) {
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
                let editable = s.can_edit();
                if !editable {
                    content = content.push(
                        container(
                            row![
                                icon("alert", 16, p.blue),
                                label("Bài này không cho sửa nội dung trên Courses.", 14, p.ink)
                                    .width(Fill)
                            ]
                            .align_y(Center)
                            .spacing(8),
                        )
                        .padding(12)
                        .width(Fill)
                        .style(move |_| panel(p.tint, 10)),
                    );
                }
                if let Some(group) = s.group {
                    content = content.push(label(
                        format!("Bài chung của nhóm {group}. Thay đổi sẽ áp dụng cho cả nhóm."),
                        14,
                        p.danger,
                    ));
                }
                if let Some(fitnhom) = &s.fitnhom {
                    let kind_btn = |title: &'static str, kind: FitNhomKind| -> El<'static> {
                        let active = self.draft.fitnhom_kind == Some(kind);
                        let bg = if active { p.tint } else { p.sky };
                        let border_color = if active { p.blue } else { p.line };
                        let text_color = if active { p.blue } else { p.ink };
                        let body =
                            label(title, 14, text_color).font(if active { BOLD } else { FONT });
                        if editable {
                            control(body)
                                .padding([9, 14])
                                .on_press(msg(Action::FitNhomKind(kind)))
                                .style(move |_, status| button::Style {
                                    background: Some(
                                        if matches!(status, button::Status::Hovered) && !active {
                                            p.tint.into()
                                        } else {
                                            bg.into()
                                        },
                                    ),
                                    border: border::rounded(8).width(1).color(border_color),
                                    ..Default::default()
                                })
                                .into()
                        } else {
                            container(body)
                                .padding([9, 14])
                                .style(move |_| {
                                    panel(bg, 8)
                                        .border(border::rounded(8).width(1).color(border_color))
                                })
                                .into()
                        }
                    };
                    let mut card = column![
                        column![
                            caption("Thành viên nhóm"),
                            label("Bắt buộc chọn hình thức nộp bài.", 14, p.muted)
                        ]
                        .spacing(5),
                        row![
                            kind_btn("Em làm một mình", FitNhomKind::Solo),
                            kind_btn("Bài nhóm", FitNhomKind::Group),
                        ]
                        .spacing(8)
                        .align_y(Center),
                    ]
                    .spacing(9);
                    if self.draft.fitnhom_kind.is_none()
                        && fitnhom.selected_kind.is_none()
                        && let Some(preset) = &fitnhom.preset
                    {
                        if preset.missing > 0 {
                            card = card.push(label(
                                format!(
                                    "{} thành viên nhóm cũ không có trong danh sách lớp này.",
                                    preset.missing
                                ),
                                14,
                                p.danger,
                            ));
                        }
                        if preset.kind == FitNhomKind::Solo || !preset.members.is_empty() {
                            let title = if preset.kind == FitNhomKind::Solo {
                                "Dùng lại lựa chọn làm một mình"
                            } else {
                                "Dùng nhóm gần nhất của môn này"
                            };
                            card = card.push(
                                control(label(title, 14, p.blue).font(BOLD))
                                    .on_press(msg(Action::ApplyPreset))
                                    .padding([9, 14])
                                    .style(button::text),
                            );
                        }
                    }
                    if self.draft.fitnhom_kind == Some(FitNhomKind::Group) {
                        let selected: Vec<_> = fitnhom
                            .options
                            .iter()
                            .filter(|m| self.draft.fitnhom_members.contains(&m.id))
                            .collect();
                        if selected.is_empty() {
                            card = card.push(label("Chưa chọn bạn nào.", 14, p.muted));
                        } else {
                            card = card.push(label(
                                format!("Các bạn cùng làm ({})", selected.len()),
                                14,
                                p.ink,
                            ));
                            for m in selected {
                                let id = m.id;
                                card = card.push(
                                    row![
                                        label(&m.label, 14, p.ink).width(Fill),
                                        editable.then(|| p.text_action(
                                            label("Bỏ", 14, p.blue),
                                            msg(Action::FitNhomToggle(id))
                                        ))
                                    ]
                                    .align_y(Center)
                                    .spacing(8),
                                );
                            }
                        }
                        if editable {
                            let query = normalize(&self.fitnhom_query);
                            let mut matches: Vec<_> = fitnhom
                                .options
                                .iter()
                                .enumerate()
                                .filter_map(|(idx, m)| {
                                    score(&query, &m.label).map(|rank| (rank, idx, m))
                                })
                                .collect();
                            if !query.is_empty() {
                                matches.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
                            }
                            card = card.push(controls::field(
                                text_input("Gõ MSSV hoặc họ tên…", &self.fitnhom_query)
                                    .on_input(|q| msg(Action::FitNhomQuery(q)))
                                    .size(14)
                                    .padding([9, 12])
                                    .style(p.nested_input_style(false)),
                                &self.fitnhom_query,
                                0.,
                                0.,
                            ));
                            let mut list = column![].spacing(6);
                            if matches.is_empty() {
                                list = list.push(label(
                                    "Không tìm thấy bạn cùng lớp phù hợp.",
                                    14,
                                    p.muted,
                                ));
                            } else {
                                for (_, _, m) in matches {
                                    let id = m.id;
                                    let checked = self.draft.fitnhom_members.contains(&id);
                                    list = list.push(hatch::focusable(
                                        p,
                                        checkbox(checked)
                                            .label(&m.label)
                                            .text_size(14)
                                            .style(p.checkbox_style())
                                            .on_toggle(move |_| msg(Action::FitNhomToggle(id))),
                                        msg(Action::FitNhomToggle(id)),
                                        6.,
                                    ));
                                }
                            }
                            card = card.push(
                                container(
                                    scroll_with_fade(
                                        p.paper,
                                        24.,
                                        container(list).width(Fill).padding(padding::right(10)),
                                    )
                                    .thread(4.),
                                )
                                .max_height(180.),
                            );
                        }
                    }
                    content = content.push(
                        container(card)
                            .padding(if compact { 12 } else { 16 })
                            .width(Fill)
                            .style(move |_| p.surface(12)),
                    );
                }
                if s.max_files > 0 && (editable || !s.files.is_empty()) {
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
                            editable.then(|| p.btn(
                                label("Chọn tệp…", 14, p.blue).font(BOLD),
                                msg(Action::Pick),
                                p.tint
                            ))
                        ]
                        .align_y(Center)
                        .spacing(10),
                        (editable && !compact).then(|| label(
                            cmd!("Kéo tệp vào đây hoặc dùng ", "O", "."),
                            14,
                            p.muted
                        ))
                    ]
                    .spacing(9);
                    if editable && !self.suggested.is_empty() {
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
                                editable.then(|| p.text_action(
                                    label(if keep { "Bỏ tệp" } else { "Giữ lại" }, 14, p.blue),
                                    msg(Action::Keep(name.clone(), !keep))
                                ))
                            ]
                            .align_y(Center),
                        );
                    }
                    for (n, path) in self.draft.add.iter().enumerate() {
                        let file_size = self
                            .file_sizes
                            .get(n)
                            .copied()
                            .map(|b| format!(" ({})", size(b)))
                            .unwrap_or_default();
                        let display = format!("{}{file_size}", path.to_string_lossy());
                        files = files.push(line(p.line)).push(
                            row![
                                label(display, 14, p.ink).width(Fill),
                                editable.then(|| p.text_action(
                                    label("Bỏ tệp", 14, p.blue),
                                    msg(Action::Remove(n))
                                ))
                            ]
                            .align_y(Center),
                        );
                    }
                    content = content.push(
                        container(files)
                            .width(Fill)
                            .padding([if compact { 4 } else { 8 }, 0]),
                    );
                }
                if s.allow_text {
                    let word_count = self.editor.text().split_whitespace().count();
                    let over_words = s.max_words > 0 && word_count > s.max_words;
                    let mut title = row![caption("Nội dung hoặc liên kết"), gap()].align_y(Center);
                    if s.max_words > 0 {
                        title = title.push(label(
                            format!("{word_count}/{} từ", s.max_words),
                            14,
                            if over_words { p.danger } else { p.muted },
                        ));
                    } else if word_count > 0 {
                        title = title.push(label(format!("{word_count} từ"), 14, p.muted));
                    }
                    if editable {
                        content = content.push(title).push(
                            text_editor(&self.editor)
                                .id("submit-text")
                                .height(if compact { 82 } else { 122 })
                                .style(p.editor_style(false, false))
                                .padding(12)
                                .font(FONT)
                                .size(16)
                                .placeholder("Nhập nội dung bài nộp…")
                                .on_action(|a| msg(Action::Edit(a))),
                        );
                    } else if !self.draft.text.trim().is_empty() {
                        content =
                            content
                                .push(title)
                                .push(p.body(label(&self.draft.text, 15, p.muted)));
                    }
                }
                if self.confirm_back {
                    foot = foot
                        .push(label("Bỏ bài đang soạn?", 14, p.ink))
                        .push(p.text_action(label("Ở lại", 14, p.blue), msg(Action::KeepEditing)))
                        .push(p.danger_btn(label("Rời khỏi", 14, p.danger), msg(Action::Discard)));
                } else {
                    if editable && s.draft_enabled {
                        foot = foot.push(p.text_action(
                            label("Xem lại bản nháp", 14, p.blue),
                            msg(Action::Review(true)),
                        ));
                    }
                    let ready = s.can_submit();
                    foot = foot.push(when_ready(
                        p,
                        "Xem lại bài nộp",
                        ready,
                        Action::Review(false),
                    ));
                }
            }
            (Review(review), Some(s)) => {
                let mut changes = column![].spacing(9);
                if let Some(fitnhom) = &s.fitnhom {
                    let norm_new = submission::normalized_members(
                        self.draft.fitnhom_kind,
                        &self.draft.fitnhom_members,
                    );
                    let changed = self.draft.fitnhom_kind != fitnhom.selected_kind
                        || norm_new != fitnhom.selected_members;
                    if changed && fitnhom.selected_kind.is_some() {
                        changes = changes
                            .push(label("Thành viên nhóm cũ (sẽ bị thay đổi)", 14, p.danger))
                            .push(label(
                                fitnhom_summary(
                                    fitnhom,
                                    fitnhom.selected_kind,
                                    &fitnhom.selected_members,
                                ),
                                14,
                                p.muted,
                            ))
                            .push(line(p.line));
                    }
                    changes = changes
                        .push(caption("Thành viên nhóm"))
                        .push(label(
                            fitnhom_summary(fitnhom, self.draft.fitnhom_kind, &norm_new),
                            14,
                            p.ink,
                        ))
                        .push(line(p.line));
                }
                for name in &s.files {
                    let (change, color) = if self.draft.remove.contains(name) {
                        ("Bỏ", p.danger)
                    } else {
                        ("Giữ", p.muted)
                    };
                    changes = changes.push(label(format!("{change}: {name}"), 14, color));
                }
                for (path, bytes) in self.draft.add.iter().zip(&review.sizes) {
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    changes =
                        changes.push(label(format!("Thêm: {name}, {}", size(*bytes)), 14, p.ink));
                }
                if let Some(old) = &s.text
                    && *old != self.draft.text
                {
                    changes = changes
                        .push(label("Nội dung cũ (sẽ bị thay thế)", 14, p.danger))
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
                content = content
                    .push(p.body(changes))
                    .push(intelligence_ui::checklist(
                        p,
                        reports,
                        &self.item,
                        self.checklist.clone(),
                    ));
                let slots = consent_slots(s, review);
                let alt = if cfg!(target_os = "macos") {
                    "⌥"
                } else {
                    "Alt+"
                };
                for (idx, slot) in slots.iter().enumerate() {
                    let key_num = (idx + 1) as u8;
                    if *slot == ConsentSlot::Statement
                        && let Some(statement) = &s.statement
                    {
                        content = content
                            .push(caption("Cam kết của trường"))
                            .push(label(statement, 14, p.muted));
                    }
                    let (checked, text) = match slot {
                        ConsentSlot::Group => (
                            self.consent.group,
                            format!(
                                "Tôi xác nhận thao tác này áp dụng cho cả nhóm {} ({alt}{key_num})",
                                s.group.unwrap_or_default()
                            ),
                        ),
                        ConsentSlot::Overwrite => (
                            self.consent.overwrite,
                            format!("Tôi đồng ý thay đổi bài đã lưu trên Courses ({alt}{key_num})"),
                        ),
                        ConsentSlot::Statement => (
                            self.consent.statement,
                            format!("Tôi đồng ý với cam kết trên ({alt}{key_num})"),
                        ),
                        ConsentSlot::Confirmed => (
                            self.consent.confirmed,
                            format!("Tôi đã kiểm tra bài và nội dung sẽ gửi ({alt}{key_num})"),
                        ),
                    };
                    if *slot == ConsentSlot::Confirmed && !preview {
                        let hint = if self.draft.save_draft {
                            "Bản nháp sẽ được lưu trên Courses. Bạn vẫn cần nộp chính thức."
                        } else {
                            "Sau khi nộp, bạn có thể không được phép sửa bài."
                        };
                        content = content.push(label(hint, 14, p.muted));
                    }
                    content = content.push(hatch::focusable(
                        p,
                        checkbox(checked)
                            .label(text)
                            .text_size(14)
                            .style(p.checkbox_style())
                            .on_toggle(move |_| msg(Action::ToggleConsent(key_num))),
                        msg(Action::ToggleConsent(key_num)),
                        6.,
                    ));
                }
                let action = if self.draft.save_draft {
                    "Lưu nháp"
                } else {
                    "Nộp bài"
                };
                let ready = self.consent.confirmed
                    && (s.group.is_none() || self.consent.group)
                    && (!review.overwrites || self.consent.overwrite)
                    && (s.statement.is_none() || self.consent.statement);
                if !ready {
                    foot = foot.push(label("Tích đủ các mục xác nhận để tiếp tục", 13, p.muted));
                }
                foot = foot
                    .push(p.text_action(label("Sửa lại", 14, p.ink), msg(Action::Back)))
                    .push(when_ready(p, action, ready, Action::Confirm));
            }
            (Done(kind, note), _) => {
                let (symbol, color, bg) = match kind {
                    DoneKind::Success => ("tick", p.blue, p.tint),
                    DoneKind::Warning => ("alert", p.ink, mix(p.paper, color!(0xd97706), 0.14)),
                    DoneKind::Error => ("alert", p.danger, mix(p.paper, p.danger, 0.12)),
                };
                content = content.push(
                    container(
                        row![icon(symbol, 18, color), label(*note, 16, p.ink).width(Fill)]
                            .align_y(Center)
                            .spacing(10),
                    )
                    .padding(16)
                    .width(Fill)
                    .style(move |_| {
                        panel(bg, 12).border(border::rounded(12).width(1).color(p.line))
                    }),
                );
                if self.confirm_back {
                    foot = foot
                        .push(label("Bỏ bài đang soạn?", 14, p.ink))
                        .push(p.text_action(label("Ở lại", 14, p.blue), msg(Action::KeepEditing)))
                        .push(p.danger_btn(label("Rời khỏi", 14, p.danger), msg(Action::Discard)));
                } else {
                    if *kind != DoneKind::Success
                        && (self.snapshot.as_ref().is_some_and(Snapshot::can_edit)
                            || self.has_retained_draft())
                    {
                        foot = foot.push(p.text_action(
                            label(
                                if self.has_retained_draft() {
                                    "Thử tải lại"
                                } else {
                                    "Quay lại sửa"
                                },
                                14,
                                p.blue,
                            ),
                            msg(Action::RetryEdit),
                        ));
                    }
                    if !preview && self.snapshot.is_some() {
                        foot = foot.push(
                            p.text_action(label("Kiểm tra lại", 14, p.blue), msg(Action::Verify)),
                        );
                    }
                    foot = foot.push(primary(p, "Đóng", msg(Action::Back)));
                }
            }
            (phase, _) => {
                let text = match phase {
                    Loading => "Đang đọc yêu cầu và quyền nộp bài…",
                    WebLogin => "Hoàn tất đăng nhập trong cửa sổ Courses vừa mở…",
                    Picking => "Chọn tệp trong cửa sổ hệ thống.",
                    Preparing => "Đang kiểm tra tệp và nội dung…",
                    Sending => "Đợi Courses xác nhận. Giữ Lumus mở đến khi gửi xong.",
                    _ => "Đang kiểm tra lại với Courses…",
                };
                content = content.push(label(text, 16, p.muted));
                if matches!(phase, Loading) && self.confirm_back {
                    foot = foot
                        .push(label("Bỏ bài đang soạn?", 14, p.ink))
                        .push(p.text_action(label("Ở lại", 14, p.blue), msg(Action::KeepEditing)))
                        .push(p.danger_btn(label("Rời khỏi", 14, p.danger), msg(Action::Discard)));
                }
            }
        }
        let body = column![
            topbar,
            line(p.line),
            vertical_scroll(
                p,
                container(content).padding(padding::top(if compact { 4 } else { 12 }))
            )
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

fn fitnhom_summary(fitnhom: &FitNhom, kind: Option<FitNhomKind>, members: &[u64]) -> String {
    match kind {
        Some(FitNhomKind::Solo) => "Em làm một mình".into(),
        Some(FitNhomKind::Group) => {
            let names: Vec<_> = members
                .iter()
                .filter_map(|id| fitnhom.options.iter().find(|m| m.id == *id))
                .map(|m| m.label.as_str())
                .collect();
            format!("Bài nhóm: {}", names.join(", "))
        }
        None => "Chưa chọn".into(),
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
            needs_web_login: false,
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
                needs_web_login: false,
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
            needs_web_login: false,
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
    fn exit_is_refused_only_while_sending() {
        let mut app = preview();
        app.update.fake_download();
        let tag = app.submission.as_ref().unwrap().id.clone();
        app.submission.as_mut().unwrap().phase = Phase::Sending;
        assert_eq!(app.update(Msg::Exit).units(), 0);
        assert!(app.submission.as_ref().unwrap().error.is_some());
        // Nor may the page be thrown away: its end is what lets Lumus close again.
        let _ = app.update(msg(Action::Discard));
        assert!(app.submission.is_some());
        // The refused exit must not cancel the download.
        assert!(!app.update.installing());
        // A failed or timed-out send ends the refusal too.
        let _ = app.update(msg(Action::Finished(tag, Err("Lỗi mạng"))));
        assert!(app.update(Msg::Exit).units() > 0);
    }

    #[test]
    fn verified_result_updates_only_the_selected_assignment_until_expiry() {
        let mut app = preview();
        let f = app.submission.as_mut().unwrap();
        let tag = f.id.clone();
        let key = f.item.key();
        let due = f.item.real_due();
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

    #[test]
    fn sequential_consent_shortcuts_and_dirty_back_confirmation() {
        let mut app = preview();
        let f = app.submission.as_mut().unwrap();
        f.editor = text_editor::Content::with_text("Nội dung đã sửa");
        f.draft.text = f.editor.text();
        let _ = app.update(Msg::Escape);
        assert!(app.submission.as_ref().unwrap().confirm_back);
        let _ = app.update(msg(Action::KeepEditing));
        assert!(!app.submission.as_ref().unwrap().confirm_back);
        // With only final confirmation visible, Alt+1 toggles it sequentially.
        let s = app.submission.as_ref().unwrap().snapshot.clone().unwrap();
        let draft = app.submission.as_ref().unwrap().draft.clone();
        app.submission.as_mut().unwrap().phase =
            Phase::Review(Box::new(submission::review(s, draft).unwrap()));
        let _ = app.update(msg(Action::ToggleConsent(1)));
        assert!(app.submission.as_ref().unwrap().consent.confirmed);
        let _ = app.update(msg(Action::Confirm));
        assert!(matches!(app.submission.unwrap().phase, Phase::Sending));

        // Second Back/Discard closes a dirty Edit session.
        let mut app = preview();
        let f = app.submission.as_mut().unwrap();
        f.editor = text_editor::Content::with_text("Sửa dở");
        let _ = app.update(Msg::Escape);
        assert!(app.submission.as_ref().unwrap().confirm_back);
        let _ = app.update(Msg::Escape);
        assert!(app.submission.is_none());
    }

    #[test]
    fn apply_preset_is_explicit_and_respects_moodle_selection() {
        for selected_kind in [None, Some(FitNhomKind::Solo)] {
            let mut app = preview();
            let flow = app.submission.as_mut().unwrap();
            let mut s = flow.snapshot.take().unwrap();
            s.fitnhom = Some(FitNhom {
                options: vec![submission::FitNhomMember {
                    id: 8,
                    label: "A".into(),
                }],
                preset: Some(submission::Preset {
                    kind: FitNhomKind::Group,
                    members: vec![8],
                    missing: 1,
                }),
                selected_kind,
                selected_members: vec![],
            });
            flow.phase = Phase::Loading;
            flow.load(Ok(Box::new(s)));
            assert_eq!(flow.draft.fitnhom_kind, selected_kind);
            let _ = app.update(msg(Action::ApplyPreset));
            let draft = &app.submission.as_ref().unwrap().draft;
            assert_eq!(
                draft.fitnhom_kind,
                selected_kind.or(Some(FitNhomKind::Group))
            );
            assert_eq!(
                draft.fitnhom_members,
                if selected_kind.is_none() {
                    vec![8]
                } else {
                    vec![]
                }
            );
        }
    }
    #[test]
    fn fitnhom_selection_dirty_state_review_and_relogin_fallback() {
        let mut app = preview();
        let flow = app.submission.as_mut().unwrap();
        let mut s = flow.snapshot.take().unwrap();
        s.draft_enabled = false;
        s.fitnhom = Some(FitNhom {
            preset: None,
            options: vec![
                submission::FitNhomMember {
                    id: 19682,
                    label: "CQ-CNTT – Nguyễn Văn A".into(),
                },
                submission::FitNhomMember {
                    id: 19925,
                    label: "CQ-CNTT – Trần Thị B".into(),
                },
            ],
            selected_kind: None,
            selected_members: vec![],
        });
        flow.phase = Phase::Loading;
        flow.load(Ok(Box::new(s)));
        assert!(!app.submission.as_ref().unwrap().dirty());
        let _ = app.update(msg(Action::FitNhomKind(FitNhomKind::Group)));
        assert!(app.submission.as_ref().unwrap().dirty());
        let _ = app.update(msg(Action::FitNhomQuery("tran b".into())));
        assert_eq!(app.submission.as_ref().unwrap().fitnhom_query, "tran b");
        let _ = app.update(msg(Action::FitNhomToggle(19925)));
        let _ = app.view();
        app.submission.as_mut().unwrap().editor = text_editor::Content::with_text("Link bài");
        let _ = app.update(msg(Action::Review(false)));
        let f = app.submission.as_mut().unwrap();
        assert!(matches!(f.phase, Phase::Preparing));
        let rev = submission::review(f.snapshot.clone().unwrap(), f.draft.clone()).unwrap();
        let tag = f.id.clone();
        let _ = app.update(msg(Action::Prepared(tag, Ok(Box::new(rev)), vec![])));
        assert!(matches!(
            app.submission.as_ref().unwrap().phase,
            Phase::Review(_)
        ));
        let _ = app.view();

        // When needs_web_login is true, stay on Phase::Web instead of auto-opening the browser.
        let mut app = preview();
        app.preview = false;
        let flow = app.submission.as_mut().unwrap();
        let mut s = flow.snapshot.take().unwrap();
        s.web_form = Some(submission::WebForm {
            url: flow.item.page.clone(),
            fitnhom: true,
            needs_web_login: true,
        });
        flow.phase = Phase::Loading;
        let tag = flow.id.clone();
        let task = app.update(msg(Action::Loaded(tag, Ok(Box::new(s)))));
        assert!(app.submission.is_some());
        assert!(!app.submission.as_ref().unwrap().opens_browser());
        assert!(matches!(app.submission.as_ref().unwrap().phase, Phase::Web));
        // Only the scroll-to-top task runs; no browser open task is scheduled.
        assert_eq!(task.units(), 1);
        let _ = app.view();

        // WebLogin -> WebLogged(Err) returns to Phase::Web with error; WebLogged(Ok) enters Loading.
        let flow = app.submission.as_mut().unwrap();
        flow.phase = Phase::WebLogin;
        let tag = flow.id.clone();
        let _ = app.update(msg(Action::WebLogged(tag, Err("Đã đóng"))));
        let flow = app.submission.as_ref().unwrap();
        assert!(matches!(flow.phase, Phase::Web));
        assert_eq!(flow.error, Some("Đã đóng"));

        let flow = app.submission.as_mut().unwrap();
        flow.phase = Phase::WebLogin;
        let tag = flow.id.clone();
        let _ = app.update(msg(Action::WebLogged(tag, Ok(()))));
        assert!(matches!(
            app.submission.as_ref().unwrap().phase,
            Phase::Loading
        ));

        // RetryEdit hitting transient fallback preserves draft and never auto-opens browser.
        let mut app = preview();
        let f = app.submission.as_mut().unwrap();
        f.draft.text = "Bài đang viết".into();
        f.draft.fitnhom_kind = Some(FitNhomKind::Group);
        f.draft.fitnhom_members = vec![19682, 19925];
        f.retrying = true;
        let mut fallback = f.snapshot.clone().unwrap();
        fallback.web_form = Some(submission::WebForm {
            url: f.item.page.clone(),
            fitnhom: true,
            needs_web_login: false,
        });
        f.phase = Phase::Loading;
        let tag = f.id.clone();
        let task = app.update(msg(Action::Loaded(tag, Ok(Box::new(fallback)))));
        let f = app.submission.as_ref().unwrap();
        assert!(matches!(f.phase, Phase::Web));
        assert_eq!(f.draft.text, "Bài đang viết");
        assert!(!f.opens_browser());
        assert_eq!(task.units(), 1);

        // RetryEdit with a removed classmate drops only that ID and surfaces a warning.
        let mut app = preview();
        let f = app.submission.as_mut().unwrap();
        f.retrying = true;
        f.draft.fitnhom_kind = Some(FitNhomKind::Group);
        f.draft.fitnhom_members = vec![19682, 19925];
        let mut updated = f.snapshot.clone().unwrap();
        updated.fitnhom = Some(FitNhom {
            preset: None,
            options: vec![submission::FitNhomMember {
                id: 19682,
                label: "CQ-CNTT – Nguyễn Văn A".into(),
            }],
            selected_kind: None,
            selected_members: vec![],
        });
        f.phase = Phase::Loading;
        let tag = f.id.clone();
        let _ = app.update(msg(Action::Loaded(tag, Ok(Box::new(updated)))));
        let f = app.submission.as_ref().unwrap();
        assert_eq!(f.draft.fitnhom_members, vec![19682]);
        assert!(f.error.is_some());
    }

    #[test]
    fn web_logged_initial_load_preserves_saved_text_and_fitnhom() {
        let mut app = preview();
        app.preview = false;
        let f = app.submission.as_mut().unwrap();
        let mut placeholder = f.snapshot.clone().unwrap();
        placeholder.web_form = Some(submission::WebForm {
            url: f.item.page.clone(),
            fitnhom: true,
            needs_web_login: true,
        });
        f.phase = Phase::Loading;
        let tag = f.id.clone();
        let _ = app.update(msg(Action::Loaded(tag, Ok(Box::new(placeholder)))));
        assert!(matches!(app.submission.as_ref().unwrap().phase, Phase::Web));

        let f = app.submission.as_mut().unwrap();
        f.phase = Phase::WebLogin;
        let tag = f.id.clone();
        let _ = app.update(msg(Action::WebLogged(tag, Ok(()))));
        let f = app.submission.as_mut().unwrap();
        assert!(matches!(f.phase, Phase::Loading));
        assert!(!f.retrying);

        let mut loaded = submission::mock(f.item.site, f.item.id);
        loaded.text = Some("Bài đã lưu".into());
        loaded.fitnhom = Some(FitNhom {
            preset: None,
            options: vec![submission::FitNhomMember {
                id: 19682,
                label: "CQ-CNTT – Nguyễn Văn A".into(),
            }],
            selected_kind: Some(FitNhomKind::Group),
            selected_members: vec![19682],
        });
        let tag = f.id.clone();
        let _ = app.update(msg(Action::Loaded(tag, Ok(Box::new(loaded)))));
        let f = app.submission.as_ref().unwrap();
        assert!(matches!(f.phase, Phase::Edit));
        assert_eq!(f.editor.text(), "Bài đã lưu");
        assert_eq!(f.draft.fitnhom_kind, Some(FitNhomKind::Group));
        assert_eq!(f.draft.fitnhom_members, vec![19682]);
        assert!(!f.dirty());
    }

    #[test]
    fn mcp_web_form_stays_browser_only_and_retained_web_draft_prompts_exit() {
        // MCP proposal hitting WebForm(needs_web_login: true) stays browser-only.
        let mut app = preview();
        app.preview = false;
        let site = app.submission.as_ref().unwrap().item.site;
        let status = Arc::new(std::sync::Mutex::new("pending".to_owned()));
        let ticket = crate::mcp::test_ticket(site, 0, status.clone());
        let f = app.submission.as_mut().unwrap();
        f.ticket = Some(ticket);
        let mut web = f.snapshot.clone().unwrap();
        web.web_form = Some(submission::WebForm {
            url: f.item.page.clone(),
            fitnhom: true,
            needs_web_login: true,
        });
        f.phase = Phase::Loading;
        let tag = f.id.clone();
        let _ = app.update(msg(Action::Loaded(tag, Ok(Box::new(web)))));
        assert_eq!(status.lock().unwrap().as_str(), "requires_courses");
        assert!(matches!(app.submission.as_ref().unwrap().phase, Phase::Web));
        let _ = app.update(msg(Action::WebLogin));
        assert!(matches!(app.submission.as_ref().unwrap().phase, Phase::Web));
        let _ = app.view();

        // Retained retry draft on Phase::Web guards Back and allows RetryEdit.
        let mut app = preview();
        let f = app.submission.as_mut().unwrap();
        f.draft.text = "Bài đang sửa".into();
        f.retrying = true;
        let mut fallback = f.snapshot.clone().unwrap();
        fallback.web_form = Some(submission::WebForm {
            url: f.item.page.clone(),
            fitnhom: true,
            needs_web_login: false,
        });
        f.phase = Phase::Loading;
        let tag = f.id.clone();
        let _ = app.update(msg(Action::Loaded(tag, Ok(Box::new(fallback)))));
        let f = app.submission.as_ref().unwrap();
        assert!(matches!(f.phase, Phase::Web));
        assert!(f.dirty());
        let _ = app.update(Msg::Escape);
        assert!(app.submission.as_ref().unwrap().confirm_back);
        let _ = app.update(msg(Action::KeepEditing));
        assert!(!app.submission.as_ref().unwrap().confirm_back);
        let _ = app.update(msg(Action::RetryEdit));
        assert_eq!(app.submission.as_ref().unwrap().draft.text, "Bài đang sửa");
    }

    #[test]
    fn retry_drops_retained_work_on_account_switch_and_protects_loading_and_error() {
        // M7: account change between RetryEdit and Loaded clears retained draft and refuses transfer.
        let mut app = preview();
        let f = app.submission.as_mut().unwrap();
        let mut orig = f.snapshot.clone().unwrap();
        orig.account = 10;
        f.snapshot = Some(orig.clone());
        f.draft.text = "Bài của A".into();
        f.draft.fitnhom_kind = Some(FitNhomKind::Group);
        f.draft.fitnhom_members = vec![19682];
        f.phase = Phase::Done(DoneKind::Error, "Lỗi mạng");
        f.retrying = true;
        f.retry_origin = Some(orig.attempt_key());
        let mut switched = orig.clone();
        switched.account = 20;
        f.phase = Phase::Loading;
        let tag = f.id.clone();
        let _ = app.update(msg(Action::Loaded(tag, Ok(Box::new(switched)))));
        let f = app.submission.as_ref().unwrap();
        assert!(matches!(f.phase, Phase::Done(DoneKind::Error, _)));
        assert!(f.draft.text.is_empty());
        assert!(f.draft.fitnhom_members.is_empty());
        assert!(!f.retrying);

        // L3: Web -> RetryEdit -> Loading -> Loaded(Err) keeps retained draft protected and retryable.
        let mut app = preview();
        app.preview = false;
        let f = app.submission.as_mut().unwrap();
        let mut fallback = f.snapshot.clone().unwrap();
        fallback.web_form = Some(submission::WebForm {
            url: f.item.page.clone(),
            fitnhom: true,
            needs_web_login: false,
        });
        f.snapshot = Some(fallback);
        f.draft.text = "Bản nháp giữ lại".into();
        f.retrying = true;
        f.phase = Phase::Web;
        let _ = app.update(msg(Action::RetryEdit));
        let f = app.submission.as_ref().unwrap();
        assert!(matches!(f.phase, Phase::Loading));
        assert!(f.dirty());
        let _ = app.update(Msg::Escape);
        assert!(app.submission.as_ref().unwrap().confirm_back);
        let _ = app.update(msg(Action::KeepEditing));
        let tag = app.submission.as_ref().unwrap().id.clone();
        let _ = app.update(msg(Action::Loaded(tag, Err("Mất mạng"))));
        let f = app.submission.as_ref().unwrap();
        assert!(matches!(f.phase, Phase::Done(DoneKind::Error, _)));
        assert!(f.dirty());
        let _ = app.update(Msg::Escape);
        assert!(app.submission.as_ref().unwrap().confirm_back);
        let _ = app.update(msg(Action::KeepEditing));
        let _ = app.update(msg(Action::RetryEdit));
        assert_eq!(
            app.submission.as_ref().unwrap().draft.text,
            "Bản nháp giữ lại"
        );
    }
}
