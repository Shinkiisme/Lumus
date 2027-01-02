use super::*;
use crate::intelligence::{self, Fact, Finding, chat};

use iced::widget::column;

#[path = "command_ui.rs"]
mod command_ui;
use std::{
    io::{Cursor as Buffer, Read},
    path::PathBuf,
};

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub(super) enum Mode {
    #[default]
    Closed,
    Minimized,
    Ask,
    Scan,
}

type CachedCurriculum = (crate::Studies, Option<i32>, Vec<(String, String)>);

#[derive(Default)]
pub(super) struct State {
    mode: Mode,
    request: u64,
    command_turn: u64,
    pending: Option<&'static str>,
    content: text_editor::Content,
    question: String,
    // Keep identifiers only. Re-read each assignment when the user asks again.
    scope: std::collections::BTreeSet<(Site, u64)>,
    course: String,
    linking: Option<Finding>,
    expanded: bool,
    attachments: std::collections::BTreeMap<(Site, u64), Vec<String>>,
    date: String,
    note: String,
    results: Vec<Suggestion>,
    chat: Vec<ChatTurn>,
    linked: bool,
    chat_kind: String,
    chat_query: String,
    news_question: Option<(chat::Plan, Option<Answer>)>,
    chat_course: String,
    curriculum: Option<CachedCurriculum>,
    sending: Option<String>,
    revision: u64,
    source_hash: Option<u64>,
    suggestions: Vec<Suggestion>,
    ignored: Vec<String>,
    talk: edits::Talk,
}
impl State {
    pub(super) fn typed(&self) -> &str {
        &self.question
    }
    pub(super) fn asking(&self) -> bool {
        self.mode == Mode::Ask
    }
    pub(super) fn active(&self) -> bool {
        matches!(self.mode, Mode::Scan | Mode::Ask)
    }
    pub(super) fn reset_sources(&mut self) {
        self.scope.clear();
        self.chat.clear();
        self.talk = Default::default();
        self.chat_kind.clear();
        self.chat_query.clear();
        self.chat_course.clear();
        self.curriculum = None;
        self.question.clear();
        if matches!(self.mode, Mode::Ask | Mode::Minimized) {
            self.invalidate();
        }
        self.revision += 1;
        self.source_hash = None;
        self.attachments.clear();
        self.suggestions.clear();
        self.ignored.clear();
    }
    pub(super) fn description(&self, i: &Item) -> String {
        if let Some(extra) = self.attachments.get(&i.key()) {
            format!("{}\n{}", extra.join("\n"), i.description.as_str())
        } else {
            i.description.to_string()
        }
    }
    fn invalidate(&mut self) {
        self.command_turn = 0;
        self.linking = None;
        self.request = self.request.wrapping_add(1);
        self.pending = None;
        self.note.clear();
        self.results.clear();
        self.news_question = None;
        self.sending = None;
    }
}

#[derive(Clone)]
pub(super) struct Suggestion {
    finding: Finding,
    course: String,
    source: Option<Msg>,
}

#[derive(Clone)]
pub(super) struct Answer {
    course: String,
    lesson_code: Option<String>,
    exam_key: Option<String>,
    event: Option<Fact>,
    title: String,
    source: Option<Msg>,
}

struct ChatTurn {
    linked: bool,
    pending: String,
    question: String,
    note: String,
    answers: Vec<Answer>,
    expanded: bool,
    vote: Option<bool>,
    kind: String,
    // A request in words: its card instead of an answer.
    card: Option<command_ui::CardTurn>,
}

impl ChatTurn {
    fn card(card: command_ui::CardTurn) -> Self {
        Self {
            linked: false,
            pending: String::new(),
            question: String::new(),
            note: String::new(),
            answers: vec![],
            expanded: false,
            vote: None,
            kind: String::new(),
            card: Some(card),
        }
    }
    fn report(&self) -> ResultInfo {
        let mut content = format!("{}\n{}", self.question, self.note);
        for a in self
            .answers
            .iter()
            .take(if self.expanded { usize::MAX } else { 3 })
        {
            content.push('\n');
            content.push_str(&a.title);
        }
        ResultInfo::new(
            Place::Chat,
            format!("{}:{}", self.kind, self.question),
            &self.kind,
            content,
        )
    }
}
// A text button's padding is only for its hover shape; its words stay in line with the rest.
pub(super) fn flush<'a>(content: impl Into<El<'a>>) -> El<'a> {
    container(content).padding(padding::left(-10.)).into()
}
// The first question loads the models, which must not hold up the window.
pub(super) fn warm_up() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        std::thread::spawn(|| chat::plan("Mai học gì?", "", &[], "", ""));
    });
}
fn chat_end() -> Task<Msg> {
    widget::operation::snap_to("lumus-chat", widget::operation::RelativeOffset::END)
}

type Attachments = std::collections::BTreeMap<(Site, u64), Vec<String>>;
type SuggestedData = (Vec<Suggestion>, Attachments);

#[derive(Clone)]
pub(super) enum Action {
    Mode(Mode),
    Curriculum(crate::Studies, Option<i32>, Vec<(String, String)>),
    Course(String),
    FromSearch,
    Toggle,
    Link(Box<Finding>),
    Attach((Site, u64)),
    Schedule(Box<Finding>),
    Expand,
    Saved(Result<()>),
    Question(String),
    Prompt(&'static str),
    ExpandReply(usize),
    Vote(usize, bool),
    Revise(usize),
    NewQuestion,
    Ask,
    CommandReady((u64, u64), Box<Result<(edits::Talk, edits::Answer)>>),
    AnswerOnly,
    // Sends a ready sentence.
    Send(String),
    Agree,
    Change,
    Drop,
    Choose(usize),
    Undo,
    Edit(text_editor::Action),
    Date(String),
    Pick(Option<PathBuf>),
    PasteImage,
    Ocr(u64, Result<Option<String>>),
    Scan,
    Findings(u64, Result<Vec<Suggestion>>),
    Suggested(u64, Result<SuggestedData>),
    Answers(u64, Result<(String, Vec<Answer>)>),
    Draft(Box<Suggestion>),
    Ignore(Box<Suggestion>),
}
impl Action {
    /// Changes or sends what is in the chat field.
    pub(super) fn edits(&self) -> bool {
        use Action::*;
        matches!(
            self,
            Question(_) | Ask | Prompt(_) | Send(_) | NewQuestion | Revise(_) | FromSearch
        )
    }
}
impl std::fmt::Debug for Action {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Insight")
    }
}
fn msg(a: Action) -> Msg {
    Msg::Insight(a)
}

fn posted(raw: &str) -> Result<Option<NaiveDate>> {
    if raw.is_empty() {
        return Ok(None);
    }
    NaiveDate::parse_from_str(raw, "%d/%m/%Y")
        .map(Some)
        .map_err(|_| "Ngày đăng chưa đúng. Nhập dd/mm/yyyy.")
}

fn ocr_image(bytes: Vec<u8>) -> Result<String> {
    use ::image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits};
    const BAD: &str = "Không đọc được ảnh. Chọn PNG hoặc JPEG nhỏ hơn hoặc dán chữ.";
    let mut input = ImageReader::new(Buffer::new(bytes))
        .with_guessed_format()
        .map_err(|_| BAD)?;
    if !matches!(input.format(), Some(ImageFormat::Png | ImageFormat::Jpeg)) {
        return Err(BAD);
    }
    let mut limits = Limits::default();
    limits.max_alloc = Some(64 << 20);
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    input.limits(limits);
    let mut decoder = input.into_decoder().map_err(|_| BAD)?;
    if decoder.total_bytes() > 64 << 20 {
        return Err(BAD);
    }
    let orientation = decoder.orientation().map_err(|_| BAD)?;
    let mut image = DynamicImage::from_decoder(decoder).map_err(|_| BAD)?;
    image.apply_orientation(orientation);
    read_image(image)
}
fn read_image(mut image: ::image::DynamicImage) -> Result<String> {
    use ::image::ImageFormat;
    const BAD: &str = "Không đọc được ảnh. Chọn ảnh nhỏ hơn hoặc dán chữ.";
    let (w, h) = (image.width(), image.height());
    if w * h > 2_000_000 {
        let factor = (2_000_000.0 / (w * h) as f64).sqrt();
        image = image.thumbnail((factor * w as f64) as u32, (factor * h as f64) as u32);
    }
    let mut output = Buffer::new(Vec::new());
    image
        .grayscale()
        .write_to(&mut output, ImageFormat::Png)
        .map_err(|_| BAD)?;
    news::pdf::exam_text(output.into_inner())
        .filter(|s| !s.trim().is_empty())
        .map(|s| intelligence::join_lines(&s))
        .ok_or("Chưa nhận dạng được chữ. Kiểm tra OCR tiếng Việt trên máy hoặc dán văn bản.")
}

// None when there is text to paste, which is the field's business.
fn pasted_image() -> Result<Option<String>> {
    const NONE: &str = "Chưa thấy ảnh nào đã sao chép. Bạn chọn ảnh hoặc thả ảnh vào đây nhé.";
    let mut clip = arboard::Clipboard::new().map_err(|_| NONE)?;
    if let Ok([path]) = clip.get().file_list().as_deref() {
        return pick_image(Some(path.clone()));
    }
    if clip.get_text().is_ok_and(|t| !t.trim().is_empty()) {
        return Ok(None);
    }
    let found = clip.get_image().map_err(|_| NONE)?;
    let (w, h) = (found.width as u32, found.height as u32);
    let image = ::image::RgbaImage::from_raw(w, h, found.bytes.into_owned()).ok_or(NONE)?;
    read_image(image.into()).map(Some)
}

fn pick_image(path: Option<PathBuf>) -> Result<Option<String>> {
    const LIMIT: u64 = 10 << 20;
    let Some(path) = path.or_else(|| {
        rfd::FileDialog::new()
            .set_title("Quét thông báo")
            .add_filter("Ảnh", &["png", "jpg", "jpeg"])
            .pick_file()
    }) else {
        return Ok(None);
    };
    if !path.is_file() {
        return Err("Hãy chọn một tệp ảnh.");
    }
    let mut bytes = vec![];
    fs::File::open(path)
        .and_then(|f| f.take(LIMIT + 1).read_to_end(&mut bytes))
        .map_err(|_| "Không đọc được tệp.")?;
    if bytes.len() as u64 > LIMIT {
        return Err("Chọn ảnh tối đa 10 MB.");
    }
    ocr_image(bytes).map(Some)
}

pub(super) fn checklist(
    p: Colors,
    reports: &report::Reports,
    item: &Item,
    lines: Vec<String>,
) -> Option<El<'static>> {
    if lines.is_empty() {
        return None;
    }
    let mut items = column![label("Kiểm tra bài nộp", 15, p.ink).font(BOLD)].spacing(6);
    let info = ResultInfo::new(
        Place::Submission,
        format!("{}/{}", item.site.key, item.id),
        "yêu cầu nộp bài",
        lines.join("\n"),
    );
    for s in lines {
        items = items.push(label(s, 14, p.ink));
    }
    Some(
        column![
            super::line(p.line),
            items.push(reports.view(p, info)).padding([12, 0]),
            super::line(p.line)
        ]
        .width(Fill)
        .into(),
    )
}

fn decision_key(s: &Suggestion) -> String {
    let source = match &s.source {
        Some(Msg::Detail((site, id))) => format!("{}:{id}", site.key),
        Some(Msg::Open(link)) => link.clone(),
        _ => String::new(),
    };
    let f = &s.finding;
    format!("{}|{}|{}|{}|{}", source, s.course, f.quote, f.date, f.time)
}
impl App {
    pub(super) fn close_insight(&mut self) -> Task<Msg> {
        let st = &mut self.insight;
        st.invalidate();
        st.mode = Mode::Closed;
        st.question.clear();
        st.scope.clear();
        st.chat.clear();
        st.talk = Default::default();
        st.chat_kind.clear();
        st.chat_query.clear();
        st.chat_course.clear();
        st.course.clear();
        st.date.clear();
        st.content = text_editor::Content::new();
        Task::none()
    }
    pub(super) fn dismiss_insight(&mut self) -> Task<Msg> {
        if self.insight.mode == Mode::Scan {
            self.insight(Action::Mode(Mode::Ask))
        } else {
            self.insight(Action::Mode(Mode::Minimized))
        }
    }
    pub(super) fn scanning_image(&self) -> bool {
        self.insight.mode == Mode::Scan
            && self.chat_available()
            && self.insight.pending.is_none()
            && self.insight.content.text().trim().is_empty()
    }
    pub(super) fn insight(&mut self, a: Action) -> Task<Msg> {
        use Action::*;
        if self.insight.command_turn != 0 {
            match a {
                Drop => self.insight.invalidate(),
                Agree | Change | Choose(_) | Undo | Ask | Send(_) => return Task::none(),
                _ => {}
            }
        }
        match a {
            Send(text) => {
                self.insight.question = text;
                return self.insight(Ask);
            }
            CommandReady(turn, result) => return self.command_ready(turn, *result),
            Agree => return self.agree(None),
            Change => return self.change_card(),
            Drop => return self.drop_card(),
            Choose(choice) => return self.choose_card(choice),
            Undo => return self.undo_card(),
            Ask => {
                if let Some(task) = self.ask_command() {
                    return task;
                }
            }
            _ => {}
        }
        let mut catalog = chat::Catalog::default();
        let book = matches!(&a, Ask | AnswerOnly).then(|| self.book());
        if book.is_some() {
            for item in self.items.iter().filter(|i| self.visible(i)) {
                catalog.add(&item.course, "");
            }
            for l in &self.portal.classes {
                catalog.add(&l.name, &l.code);
            }
            for e in &self.portal.exams {
                catalog.add(&e.name, &e.code);
            }
            for (name, code) in self.subjects.chat_courses() {
                catalog.add(name, code);
            }
            if let Some((profile, year, pairs)) = &self.insight.curriculum
                && *profile == self.studies
                && *year == self.news.year
                && !self.preview
            {
                catalog.link(pairs);
            }
            for (_, name, _, slot) in self.scheduled_exams(None) {
                catalog.add_exam(slot, name);
            }
        }
        let st = &mut self.insight;
        match a {
            Curriculum(profile, year, pairs) => {
                if self.studies == profile && self.news.year == year && !self.preview {
                    st.curriculum = Some((profile, year, pairs));
                }
            }
            Mode(mode) => {
                if mode == self::Mode::Minimized {
                    // Asking keeps its conversation behind the bar's button; a scan is dropped.
                    if st.mode == self::Mode::Scan {
                        st.invalidate();
                    }
                    st.mode = mode;
                    return Task::none();
                }
                if mode == self::Mode::Ask
                    && matches!(st.mode, self::Mode::Ask | self::Mode::Minimized)
                {
                    st.mode = mode;
                    return Task::batch([widget::operation::focus("ask-lumus"), chat_end()]);
                }
                st.invalidate();
                st.mode = mode;
                if mode == self::Mode::Ask {
                    warm_up();
                    let profile = self.studies;
                    let year = self.news.year;
                    let load = if self.preview {
                        Task::none()
                    } else {
                        worker(
                            move || Ok(school::chat_codes(&profile, year)),
                            move |rows| msg(Curriculum(profile, year, rows.unwrap_or_default())),
                        )
                    };
                    return Task::batch([widget::operation::focus("ask-lumus"), chat_end(), load]);
                }
            }
            Toggle => {
                let hidden = !self.insight.active();
                if !hidden && self.chat_available() {
                    return self.insight(Mode(self::Mode::Minimized));
                }
                self.suggestion = None;
                self.search_open = false;
                self.alerts.editing = false;
                let back = if self.page == Page::Settings {
                    self.update(Msg::Settings)
                } else {
                    Task::none()
                };
                let open = if hidden {
                    self.insight(Mode(self::Mode::Ask))
                } else {
                    Task::none()
                };
                return Task::batch([back, open]);
            }
            FromSearch => {
                // The search panel lies over the chat, and its text would keep filtering the page.
                let q = self.query.clone();
                let clear = self.update(Msg::Search(String::new()));
                self.search_open = false;
                // A question from the search bar has nothing to do with the last conversation.
                let _ = self.insight(NewQuestion);
                let focus = self.insight(Mode(self::Mode::Ask));
                self.insight.question = q;
                return Task::batch([clear, focus, self.insight(Ask)]);
            }
            Course(value) => {
                st.course = value.chars().take(150).collect();
                for s in &mut st.results {
                    s.course.clone_from(&st.course)
                }
            }
            Link(f) => {
                st.linking = if st.linking.as_ref() == Some(&f) {
                    None
                } else {
                    Some(*f)
                }
            }
            Attach(key) if self.editor.is_none() && self.submission.is_none() => {
                if let Some(f) = st.linking.take()
                    && let Some(item) = self.items.iter().find(|i| i.key() == key && i.assignment())
                {
                    if self.preview || crate::decisions::attach(key.0.key, key.1, &f.quote) {
                        let extra = st.attachments.entry(key).or_default();
                        if !extra.contains(&f.quote) {
                            extra.push(f.quote.clone())
                        }
                        st.results.retain(|s| s.finding != f);
                        st.note = format!("Đã gắn yêu cầu vào {}.", item.title);
                        st.revision += 1;
                    } else {
                        st.note = "Chưa lưu được yêu cầu. Hãy thử lại.".into();
                    }
                }
            }
            Schedule(f) => {
                let course = st.course.clone();
                let day = posted(&st.date).ok().flatten();
                if self.propose_scan(&course, &f.quote, day) {
                    self.insight.results.retain(|s| s.finding != *f);
                    self.insight.note =
                        "Đã thêm đề xuất. Kiểm tra phần Thay đổi lịch để duyệt.".into();
                } else {
                    self.insight.note =
                        "Kiểm tra môn, ngày đăng hoặc thêm việc riêng nếu chưa ghép được buổi học."
                            .into();
                }
            }
            Expand => st.expanded = !st.expanded,
            Saved(Err(e)) => st.note = e.into(),
            Prompt(q) => {
                st.question = q.into();
                return self.insight(Ask);
            }
            Question(q) => {
                // Typing the next message must not cancel a reply in flight.
                st.question = q;
            }
            Revise(index) => {
                if st.question.is_empty()
                    && st.sending.is_none()
                    && let Some(turn) = st.chat.get(index)
                {
                    st.question = turn.question.clone();
                    return widget::operation::focus("ask-lumus");
                }
            }
            Vote(index, correct) => {
                if let Some(turn) = st.chat.get_mut(index)
                    && turn.vote.is_none()
                    && turn.pending.is_empty()
                    && (self.preview || crate::decisions::vote(&turn.kind, correct))
                {
                    turn.vote = Some(correct);
                    if !correct {
                        self.reports.open(turn.report());
                        return chat_end();
                    }
                }
            }
            ExpandReply(index) => {
                if let Some(turn) = st.chat.get_mut(index) {
                    turn.expanded = !turn.expanded;
                }
            }
            NewQuestion => {
                st.invalidate();
                st.scope.clear();
                st.chat.clear();
                st.talk = Default::default();
                st.chat_kind.clear();
                st.chat_query.clear();
                st.chat_course.clear();
                st.question.clear();
                return widget::operation::focus("ask-lumus");
            }
            Ask | AnswerOnly => {
                if st.mode != self::Mode::Ask
                    || st.question.trim().is_empty()
                    || st.sending.is_some()
                {
                    return Task::none();
                }
                st.invalidate();
                let query = std::mem::take(&mut st.question);
                let pending = (st.chat.iter().rev())
                    .find(|t| t.card.is_none())
                    .map_or("", |t| t.pending.as_str());
                // A numbered response can refer back through detail turns,
                // but never past a fresh query or an empty result.
                let list = chat::reselect(&query)
                    .then(|| {
                        st.chat
                            .iter()
                            .rev()
                            .filter(|t| t.card.is_none() && t.pending.is_empty())
                            .find(|t| !t.linked || t.answers.len() != 1)
                            .filter(|t| t.answers.len() > 1)
                    })
                    .flatten();
                let previous = list
                    .or_else(|| {
                        (st.chat.iter().rev()).find(|t| t.card.is_none() && t.pending.is_empty())
                    })
                    .map_or(&[][..], |t| t.answers.as_slice());
                let previous_kind = list.map_or(&st.chat_kind, |t| &t.kind);
                // What the calendar itself can say, unless this answers something still asked.
                let asked = chat::contextual_query(&query, previous_kind, &st.chat_query);
                if pending.is_empty()
                    && let Some(note) = book.and_then(|b| b.tell(&asked))
                {
                    st.chat_kind = chat::TOLD.into();
                    st.chat_query = asked;
                    st.chat_course.clear();
                    st.scope.clear();
                    if st.chat.len() >= 20 {
                        st.chat.remove(0);
                    }
                    st.chat.push(ChatTurn {
                        linked: false,
                        vote: None,
                        kind: st.chat_kind.clone(),
                        pending: String::new(),
                        question: query,
                        note,
                        answers: vec![],
                        expanded: false,
                        card: None,
                    });
                    return Task::batch([widget::operation::focus("ask-lumus"), chat_end()]);
                }
                let courses: Vec<_> = previous.iter().map(|a| a.course.clone()).collect();
                let mut plan = chat::plan_turn(
                    &query,
                    previous_kind,
                    &st.chat_query,
                    &courses,
                    pending,
                    &st.chat_course,
                    self.preview,
                    &catalog,
                );
                let course_names = catalog.course_names(&mut plan, &query);
                let exam_keys = catalog.exam_keys(&mut plan, &query);
                if !plan.prompt.is_empty() {
                    let pending = if pending.is_empty() {
                        query.clone()
                    } else {
                        pending.to_owned()
                    };
                    if st.chat.len() >= 20 {
                        st.chat.remove(0);
                    }
                    st.chat.push(ChatTurn {
                        linked: false,
                        vote: None,
                        kind: st.chat_kind.clone(),
                        pending,
                        question: query,
                        note: plan.prompt,
                        answers: vec![],
                        expanded: false,
                        card: None,
                    });
                    return Task::batch([widget::operation::focus("ask-lumus"), chat_end()]);
                }
                let picked = plan.pick.and_then(|i| previous.get(i as usize)).cloned();
                if !plan.follow {
                    st.scope.clear();
                }
                if let Some(Answer {
                    source: Some(Msg::Detail(id)),
                    ..
                }) = &picked
                {
                    st.scope.insert(*id);
                }
                st.linked = picked.is_some() || plan.follow;
                if picked.is_none() {
                    st.chat_query.clone_from(&plan.query);
                }
                st.chat_kind.clone_from(&plan.kind);
                st.chat_course.clone_from(&plan.course);
                st.sending = Some(query);
                if matches!(plan.kind.as_str(), "news" | "search")
                    && let Some(task) = self.prepare_chat_news()
                {
                    self.insight.news_question = Some((plan, picked));
                    return Task::batch([task, chat_end(), widget::operation::focus("ask-lumus")]);
                }
                return self.answer_question(plan, picked, &course_names, &exam_keys);
            }
            Answers(key, r) if key == st.request => {
                let Some(question) = st.sending.take() else {
                    return Task::none();
                };
                let (note, answers) = r.unwrap_or_else(|e| (e.into(), vec![]));
                if st.chat_course.is_empty()
                    && let Some(first) = answers.first()
                    && answers.iter().all(|a| a.course == first.course)
                    && chat::explicit_course(&question, &first.course)
                {
                    st.chat_course.clone_from(&first.course);
                }
                st.scope = answers
                    .iter()
                    .filter_map(|a| match &a.source {
                        Some(Msg::Detail(key)) => Some(*key),
                        _ => None,
                    })
                    .collect();
                if st.chat.len() >= 20 {
                    st.chat.remove(0);
                }
                st.chat.push(ChatTurn {
                    linked: st.linked,
                    vote: None,
                    kind: st.chat_kind.clone(),
                    pending: String::new(),
                    question,
                    note,
                    answers,
                    expanded: false,
                    card: None,
                });
                return chat_end();
            }
            Edit(e) => {
                if matches!(e, text_editor::Action::Edit(_)) {
                    st.invalidate()
                }
                st.content.perform(e);
            }
            Date(s) => {
                st.invalidate();
                st.date = exams::lay_out(&s, exams::DATE);
            }
            Pick(path) => {
                if !self.scanning_image() {
                    return Task::none();
                }
                self.insight.invalidate();
                let key = self.insight.request;
                self.insight.pending = Some("Đang đọc ảnh…");
                return worker(move || pick_image(path), move |r| msg(Ocr(key, r)));
            }
            // Text has been pasted by the field itself by now, which ends `scanning_image`.
            PasteImage => {
                if !self.scanning_image() {
                    return Task::none();
                }
                let st = &mut self.insight;
                st.invalidate();
                let key = st.request;
                st.pending = Some("Đang đọc ảnh…");
                return worker(pasted_image, move |r| msg(Ocr(key, r)));
            }
            Ocr(key, r) if key == st.request => {
                st.pending = None;
                match r {
                    Ok(Some(text)) => {
                        st.content = text_editor::Content::with_text(&text);
                        return self.insight(Scan);
                    }
                    Err(e) => st.note = e.into(),
                    _ => {}
                }
            }
            Scan => {
                st.invalidate();
                let day = match posted(&st.date) {
                    Ok(day) => day,
                    Err(e) => {
                        st.note = e.into();
                        return Task::none();
                    }
                };
                let raw = st.content.text();
                if raw.trim().is_empty() {
                    st.note = "Dán văn bản hoặc chọn ảnh trước.".into();
                    return Task::none();
                }
                let key = st.request;
                st.pending = Some("Đang phân tích…");
                return worker(
                    move || {
                        Ok(intelligence::analyze(&raw, day)
                            .into_iter()
                            .map(|finding| Suggestion {
                                finding,
                                course: String::new(),
                                source: None,
                            })
                            .collect())
                    },
                    move |r| msg(Findings(key, r)),
                );
            }
            Findings(key, r) if key == st.request => {
                st.pending = None;
                match r {
                    Ok(mut rows) => {
                        for s in &mut rows {
                            s.course.clone_from(&st.course)
                        }
                        if rows.is_empty() {
                            st.note =
                                "Chưa thấy yêu cầu rõ ràng. Bạn có thể sửa văn bản rồi thử lại."
                                    .into();
                        }
                        st.results = rows;
                    }
                    Err(e) => st.note = e.into(),
                }
            }
            Suggested(key, Ok((rows, attached))) if key == st.revision => {
                st.suggestions = rows;
                if !self.preview {
                    st.attachments = attached;
                }
            }
            Draft(s) if self.editor.is_none() && self.submission.is_none() => {
                self.clear_popup();
                return self.draft_insight(&s.finding, s.course);
            }
            Ignore(s) => {
                if s.source.is_some() {
                    self.reports.after = Some((
                        self.page,
                        self.section,
                        ResultInfo::new(
                            Place::Deadline,
                            decision_key(&s),
                            "đề xuất",
                            format!(
                                "{} {} {}\n{}",
                                s.finding.title, s.finding.date, s.finding.time, s.finding.quote
                            ),
                        ),
                    ));
                }
                if s.source.is_none() {
                    st.results.retain(|row| row.finding != s.finding);
                    st.linking = None;
                } else {
                    let key = decision_key(&s);
                    st.ignored.push(key.clone());
                    if !self.preview {
                        return worker(
                            move || {
                                if crate::decisions::dismiss(&key) {
                                    Ok(())
                                } else {
                                    Err("Chỉ ẩn được trong lần mở này.")
                                }
                            },
                            |r| msg(Saved(r)),
                        );
                    }
                }
            }
            _ => {}
        }
        Task::none()
    }
    pub(super) fn suggest_tasks(&mut self) -> Task<Msg> {
        let now = self.now;
        let preview = self.preview;
        let assignments: Vec<_> = self
            .items
            .iter()
            .filter(|i| i.assignment() && self.uses(i.site))
            .map(|i| i.key())
            .collect();
        let mut sources = vec![];
        let mut seen = std::collections::BTreeSet::new();
        for (at, kind, body, link, article) in &self.notices {
            if sources.len() == 40 {
                break;
            }
            let meta = body.lines().nth(1).unwrap_or("");
            // Ordinary assignment alerts already have a Courses deadline.
            let undated = kind == "Bài tập mới" && !meta.contains(" · ");
            if !undated
                && !matches!(
                    kind.as_str(),
                    reminders::FORUM_NEW | reminders::FORUM_EDIT | "Tin trường"
                )
                || (!link.is_empty() && !seen.insert(link))
            {
                continue;
            }
            // Discovery time is not a publication date.
            let day = match kind.as_str() {
                reminders::FORUM_NEW => chrono::DateTime::from_timestamp(*at, 0)
                    .map(|d| d.with_timezone(&Local).date_naive()),
                "Tin trường" => meta
                    .rsplit_once(" · ")
                    .and_then(|(_, d)| NaiveDate::parse_from_str(d, "%d/%m/%Y").ok()),
                _ => None,
            };
            sources.push((
                format!(
                    "{}\n{}",
                    body.lines().next().unwrap_or(""),
                    article.chars().take(16000).collect::<String>()
                ),
                day,
                if undated {
                    meta.to_owned()
                } else if kind == "Tin trường" {
                    String::new()
                } else {
                    meta.rsplit_once(" · ")
                        .map_or("", |(course, _)| course)
                        .to_owned()
                },
                Msg::Open(link.clone()),
            ));
        }
        for i in self
            .items
            .iter()
            .filter(|i| {
                i.assignment() && self.uses(i.site) && self.display_status(i) != Status::Submitted
            })
            .take(40)
        {
            sources.push((
                i.description.chars().take(16000).collect(),
                None,
                i.course.clone(),
                Msg::Detail(i.key()),
            ));
        }
        // Skip unchanged snapshots during the regular notices refresh.
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut hash = DefaultHasher::new();
        now.date().hash(&mut hash);
        for (site, id) in &assignments {
            (site.key, *id).hash(&mut hash);
        }
        for (text, date, course, source) in &sources {
            (text, date, course).hash(&mut hash);
            match source {
                Msg::Open(link) => link.hash(&mut hash),
                Msg::Detail((site, id)) => (site.key, *id).hash(&mut hash),
                _ => {}
            }
        }
        let hash = hash.finish();
        if self.insight.source_hash == Some(hash) {
            return Task::none();
        }
        self.insight.source_hash = Some(hash);
        self.insight.revision += 1;
        let rev = self.insight.revision;
        self.insight.suggestions.clear();
        worker(
            move || {
                let mut attached = std::collections::BTreeMap::new();
                let decisions = (!preview).then(crate::decisions::load).and_then(|d| d.ok());
                if let Some(data) = &decisions {
                    for key in assignments {
                        let extra = data.attached(key.0.key, key.1);
                        if !extra.is_empty() {
                            attached.insert(key, extra);
                        }
                    }
                }
                let mut rows = vec![];
                for (text, posted, course, source) in sources {
                    for finding in intelligence::analyze(&text, posted) {
                        let Ok(date) = finding.date.parse::<NaiveDate>() else {
                            continue;
                        };
                        if finding.kind != "task"
                            || date < now.date()
                            || date == now.date()
                                && !finding.time.is_empty()
                                && finding.time <= now.format("%H:%M").to_string()
                            || rows
                                .iter()
                                .any(|s: &Suggestion| s.finding == finding && s.course == course)
                        {
                            continue;
                        }
                        rows.push(Suggestion {
                            finding,
                            course: course.clone(),
                            source: Some(source.clone()),
                        });
                    }
                }
                if let Some(data) = &decisions {
                    rows.retain(|s| !data.dismissed(&decision_key(s)));
                }
                rows.sort_by(|a, b| {
                    (&a.finding.date, &a.finding.time).cmp(&(&b.finding.date, &b.finding.time))
                });
                Ok((rows, attached))
            },
            move |r| msg(Action::Suggested(rev, r)),
        )
    }

    pub(super) fn resume_news_question(&mut self) -> Task<Msg> {
        let Some((plan, pick)) = self.insight.news_question.take() else {
            return Task::none();
        };
        self.answer_question(plan, pick, &[], &[])
    }
    fn answer_question(
        &self,
        plan: chat::Plan,
        picked: Option<Answer>,
        course_names: &[String],
        exam_keys: &[String],
    ) -> Task<Msg> {
        let now = self.now;
        let key = self.insight.request;
        let selected_date = picked
            .as_ref()
            .and_then(|row| row.event.as_ref())
            .filter(|f| f.kind == "lesson")
            .and_then(|f| f.date.parse::<NaiveDate>().ok());
        let mut data = self.chat_data(&plan.kind, &plan.query, selected_date);
        if let Some(row) = picked {
            data.retain(|(f, a)| {
                let same_source = match (&row.source, &a.source) {
                    (Some(Msg::Open(old)), Some(Msg::Open(new))) => old == new,
                    (Some(Msg::Detail(old)), Some(Msg::Detail(new))) => old == new,
                    _ => row.exam_key == a.exam_key && row.lesson_code == a.lesson_code,
                };
                same_source
                    && a.course == row.course
                    && row
                        .event
                        .as_ref()
                        .is_some_and(|old| chat::same_record(old, f))
            });
            if data.len() != 1 {
                data.clear()
            }
        } else if !plan.course.is_empty() {
            data.retain(|(_, a)| {
                if plan.kind == "exams" {
                    a.exam_key
                        .as_ref()
                        .is_some_and(|key| exam_keys.contains(key))
                } else {
                    plan.matches_course(course_names, &a.course, a.lesson_code.as_deref())
                }
            });
        }
        let failed = matches!(plan.kind.as_str(), "news" | "search") && self.news.chat_error();
        let stale = if self.preview {
            None
        } else {
            intelligence::dialogue::freshness(
                &plan.kind,
                self.synced.map(|at| (now - at).num_minutes()),
            )
        };
        let ready = if matches!(plan.kind.as_str(), "lessons" | "schedule") {
            self.preview || !self.portal.classes.is_empty()
        } else {
            self.has_work_source()
        };
        Task::batch([
            widget::operation::focus("ask-lumus"),
            chat_end(),
            worker(
                move || {
                    let (mut note, rows) = planned_answer(plan, now, data, ready);
                    if let Some(hint) = stale
                        && !rows.is_empty()
                    {
                        note.push('\n');
                        note.push_str(hint);
                    }
                    if failed {
                        note = if rows.is_empty() {
                            "Không tải được Tin trường. Bạn thử lại khi có mạng nhé.".into()
                        } else {
                            format!(
                                "{note}\nChưa cập nhật được tin mới, mình đang dùng dữ liệu đã lưu."
                            )
                        }
                    }
                    Ok((note, rows))
                },
                move |r| msg(Action::Answers(key, r)),
            ),
        ])
    }

    #[cfg(test)]
    fn question_data(&self) -> Vec<(Fact, Answer)> {
        self.chat_data("open", "", None)
    }

    fn chat_data(
        &self,
        query_kind: &str,
        query: &str,
        selected_date: Option<NaiveDate>,
    ) -> Vec<(Fact, Answer)> {
        let mut rows = vec![];
        if matches!(query_kind, "inbox" | "search") {
            for (at, kind, body, link, article) in &self.notices {
                let Some(date) =
                    chrono::DateTime::from_timestamp(*at, 0).map(|d| d.with_timezone(&Local))
                else {
                    continue;
                };
                let title = format!("{kind} · {}", body.lines().next().unwrap_or(""));
                let source = if link.is_empty() {
                    Msg::Inbox
                } else {
                    Msg::Open(link.clone())
                };
                rows.push((
                    Fact {
                        kind: "inbox".into(),
                        text: format!("{title}\n{body}\n{}", article.as_str())
                            .chars()
                            .take(16000)
                            .collect(),
                        date: date.date_naive().to_string(),
                        time: date.format("%H:%M").to_string(),
                    },
                    Answer {
                        course: String::new(),
                        lesson_code: None,
                        exam_key: None,
                        event: None,
                        title,
                        source: Some(source),
                    },
                ))
            }
            if query_kind == "inbox" {
                return rows;
            }
        }
        for i in self.items.iter().filter(|i| {
            !matches!(query_kind, "news" | "schedule" | "exams" | "lessons")
                && self.visible(i)
                && (self.insight.scope.is_empty() || self.insight.scope.contains(&i.key()))
        }) {
            let manual =
                self.completed.contains(&i.completion_key()) && i.status != Status::Submitted;
            let kind = if i.site == agenda::PERSONAL && (manual || i.status == Status::Submitted) {
                "personal_done"
            } else if manual {
                "done"
            } else if i.site == agenda::PERSONAL {
                "personal"
            } else {
                match i.status {
                    Status::Open => "open",
                    Status::Draft => "draft",
                    Status::Submitted => "submitted",
                    _ => "unknown",
                }
            };
            let description = self
                .insight
                .description(i)
                .chars()
                .take(16000)
                .collect::<String>();
            let wording = normalize(&format!("{} {}", i.title, description));
            let group = if i.team
                || [
                    "cac nhom",
                    "moi nhom",
                    "bai nhom",
                    "dai dien nhom",
                    "nhom truong",
                ]
                .iter()
                .any(|marker| wording.contains(marker))
            {
                "Bài nhóm · "
            } else {
                ""
            };
            let title = format!(
                "{group}{} · {} · {}",
                i.title,
                i.course,
                if manual {
                    "Đã tự đánh dấu"
                } else if i.site == agenda::PERSONAL {
                    "Việc riêng"
                } else {
                    i.status.label().1
                }
            );
            // The course's deadline answers; the student's mark is said beside it.
            let title = match i.real {
                Some(_) => format!("{title} · mốc của bạn {}", i.due.format("%H:%M %d/%m")),
                None => title,
            };
            let text = format!("{group}{} · {}\n{description}", i.title, i.course);
            rows.push((
                Fact {
                    kind: kind.into(),
                    text,
                    date: i.real_due().date().to_string(),
                    time: i.real_due().format("%H:%M").to_string(),
                },
                Answer {
                    course: i.course.to_string(),
                    lesson_code: None,
                    exam_key: None,
                    event: None,
                    title,
                    source: Some(Msg::Detail(i.key())),
                },
            ));
        }
        if !self.insight.scope.is_empty() {
            return rows;
        }
        let (first, count) = if let Some(date) = selected_date {
            (date, 1)
        } else if matches!(query_kind, "lessons" | "schedule" | "free" | "search") {
            intelligence::lesson_window(query, self.now.date())
        } else {
            (self.now.date(), 0)
        };
        for day in first.iter_days().take(count as usize) {
            for l in self.lessons_on(day).into_iter().filter(|l| !l.off) {
                let title = format!(
                    "{} · {} · {} đến {}",
                    l.name,
                    portal::place(l.room),
                    l.start.format("%H:%M"),
                    l.end.format("%H:%M")
                );
                rows.push((
                    Fact {
                        kind: "lesson".into(),
                        text: format!("{} · {}", l.name, portal::place(l.room)),
                        date: day.to_string(),
                        time: format!("{}-{}", l.start.format("%H:%M"), l.end.format("%H:%M")),
                    },
                    Answer {
                        course: l.name.to_string(),
                        lesson_code: Some(l.code.into()),
                        exam_key: None,
                        event: None,
                        title,
                        source: Some(Msg::SectionShortcut(EXAMS)),
                    },
                ));
            }
        }
        if matches!(query_kind, "exams" | "free" | "schedule" | "search") {
            for (at, name, detail, slot) in self.scheduled_exams(None) {
                let title = format!("{name} · {detail}");
                rows.push((
                    Fact {
                        kind: "exam".into(),
                        text: title.clone(),
                        date: at.date().to_string(),
                        time: at.format("%H:%M").to_string(),
                    },
                    Answer {
                        course: name.to_string(),
                        lesson_code: None,
                        exam_key: Some(slot.into()),
                        event: None,
                        title,
                        source: Some(Msg::ExamList(true)),
                    },
                ));
            }
        }
        if !matches!(query_kind, "news" | "search") {
            return rows;
        }
        for post in self
            .news
            .chat_posts()
            .filter(|p| p.hidden(&self.studies, self.news.year).is_none())
        {
            let (title, _, link, date) = post.change_source();
            rows.push((
                Fact {
                    kind: "news".into(),
                    text: post.chat_text(),
                    date: date.to_string(),
                    time: String::new(),
                },
                Answer {
                    course: String::new(),
                    lesson_code: None,
                    exam_key: None,
                    event: None,
                    title: title.into(),
                    source: Some(Msg::Open(link.into())),
                },
            ));
        }
        rows
    }

    #[cfg(debug_assertions)]
    pub(super) fn reading_sample(&self) -> bool {
        self.insight.sending.is_some() || self.insight.pending.is_some()
    }

    #[cfg(debug_assertions)]
    pub(super) fn chat_sample(&mut self) {
        self.insight.mode = Mode::Ask;
        self.insight.chat.push(ChatTurn {
            card: None,
            linked: false,
            pending: String::new(),
            question: "Mai học gì?".into(),
            note: "Ngày mai bạn có một buổi học.".into(),
            answers: vec![Answer {
                course: "Mạng máy tính".into(),
                lesson_code: None,
                exam_key: None,
                event: None,
                title: "Mạng máy tính, 07:30 đến 10:00, phòng B11".into(),
                source: None,
            }],
            expanded: false,
            vote: None,
            kind: "lịch học".into(),
        });
        let _ = self.insight(Action::Vote(0, false));
    }

    pub(super) fn chat_corner(&self, p: Colors) -> El<'_> {
        static SHADOW: LazyLock<image::Handle> = LazyLock::new(|| shadow_picture(398., 440.));
        // Match the right edge of the centered page, including the scroll gutter.
        let right = (f32::from(self.pad()) - 4.).max((self.width - BODY_MAX) / 2.) + 12.;
        // What was opened in the calendar stays in sight beside the chat.
        let beside = self.calendar_shown() && !self.narrow() && self.inspector(p).is_some();
        let right = right + if beside { 340. } else { 0. };
        let panel = self.insight_panel(p).expect("open chat has a panel");
        let layer = container(soft_shadow(
            opaque(panel),
            &SHADOW,
            if p.dark() { 0.65 } else { 0.24 },
            right,
        ))
        .padding(padding::right((right - BLUR).max(0.)));
        container(layer).align_right(Fill).align_bottom(Fill).into()
    }

    pub(super) fn insight_panel(&self, p: Colors) -> Option<El<'_>> {
        let p = Colors { next: p.paper, ..p };
        let st = &self.insight;
        let mut visible = st.active();
        let note = st
            .pending
            .or_else(|| (!st.note.is_empty()).then_some(st.note.as_str()));
        let mut panel_content = Column::new().spacing(8);
        let close = || {
            p.tip(
                p.small_square("close", msg(Action::Mode(Mode::Minimized))),
                "Đóng",
            )
        };
        match st.mode {
            Mode::Ask => {
                let started = !st.chat.is_empty() || st.sending.is_some();
                panel_content = panel_content.push(
                    row![
                        centered_icon("assistant", 19, p.paper, 32.)
                            .style(move |_| panel(p.blue, 11)),
                        label("Hỏi Lumus", 16, p.ink).font(BOLD),
                        gap(),
                        started.then(|| p.text_action(
                            row![icon("plus", 16, p.blue), label("Chat mới", 14, p.blue)]
                                .align_y(Center)
                                .spacing(5),
                            msg(Action::NewQuestion)
                        )),
                        p.text_action(
                            row![icon("scan", 16, p.blue), label("Quét", 14, p.blue)]
                                .align_y(Center)
                                .spacing(5),
                            msg(Action::Mode(Mode::Scan))
                        )
                        .on_press_maybe(
                            st.sending
                                .is_none()
                                .then_some(msg(Action::Mode(Mode::Scan)))
                        ),
                        close()
                    ]
                    .align_y(Center)
                    .spacing(7),
                );
                let user = |question: &str| {
                    container(
                        container(label(question.to_owned(), 14, p.ink))
                            .padding([8, 12])
                            .style(move |_| panel(p.soft, 14)),
                    )
                    .align_right(Fill)
                };
                if started {
                    let mut messages = Column::new().spacing(9);
                    for (i, turn) in st.chat.iter().enumerate() {
                        if let Some(card) = &turn.card {
                            for said in &card.said {
                                messages = messages.push(user(said));
                            }
                            messages = messages.push(self.card_turn(p, card));
                            continue;
                        }
                        let mut reply = column![label(turn.note.clone(), 14, p.ink)].spacing(6);
                        let limit = if turn.expanded { usize::MAX } else { 3 };
                        for (j, a) in turn.answers.iter().take(limit).enumerate() {
                            let title = if turn.answers.len() > 1 {
                                format!("{}. {}", j + 1, a.title)
                            } else {
                                a.title.clone()
                            };
                            let title = label(title, 14, p.ink);
                            reply = if let Some(target) = &a.source {
                                reply.push(flush(p.text_action(title, target.clone())))
                            } else {
                                reply.push(title)
                            };
                        }
                        if turn.answers.len() > 3 {
                            reply = reply.push(p.text_action(
                                label(
                                    if turn.expanded {
                                        "Thu gọn"
                                    } else {
                                        "Xem tất cả"
                                    },
                                    13,
                                    p.blue,
                                ),
                                msg(Action::ExpandReply(i)),
                            ));
                        }
                        if turn.pending.is_empty() {
                            if turn.vote == Some(false)
                                && st.question.is_empty()
                                && st.sending.is_none()
                            {
                                reply = reply.push(flush(p.text_action(
                                    label("Sửa câu hỏi", 13, p.blue),
                                    msg(Action::Revise(i)),
                                )));
                            }
                            if turn.vote == Some(false) || self.reports.visible(&turn.report()) {
                                reply = reply.push(self.reports.view(p, turn.report()));
                            } else if let Some(correct) = turn.vote {
                                reply = reply.push(label(
                                    if correct {
                                        "Cảm ơn bạn!"
                                    } else {
                                        "Bạn có thể sửa bằng cách nhắn “Ý mình là…”"
                                    },
                                    13,
                                    p.muted,
                                ));
                            } else {
                                reply = reply.push(flush(row![
                                    p.text_action(
                                        label("Đúng", 13, p.blue),
                                        msg(Action::Vote(i, true))
                                    ),
                                    hatch::focusable(
                                        p,
                                        p.text_action(
                                            label("Chưa đúng", 13, p.muted),
                                            msg(Action::Vote(i, false))
                                        ),
                                        msg(Action::Vote(i, false)),
                                        8.
                                    ),
                                ]));
                            }
                        }
                        messages = messages.push(user(&turn.question)).push(
                            container(reply)
                                .padding([9, 12])
                                .style(move |_| panel(p.paper, 14)),
                        );
                    }
                    if let Some(q) = &st.sending {
                        messages = messages.push(user(q)).push(label("Đang tìm…", 14, p.muted));
                    }
                    // Drawn on the CPU, a card touching the scroll's edge leaves a line behind there.
                    let messages = messages.width(Fill).padding([0, 1]);
                    panel_content = panel_content.push(
                        scroll_with_fade(p.next, 24., messages)
                            .thread(8.)
                            .id("lumus-chat")
                            .height((self.height - 276.).clamp(
                                120.,
                                // A card with its buttons is taller than an answer.
                                if st.chat.iter().any(|t| t.card.is_some()) {
                                    440.
                                } else {
                                    350.
                                },
                            )),
                    );
                } else {
                    let prompt = |symbol, words: String, send: Action| {
                        p.rounded_btn(
                            row![
                                icon(symbol, 17, p.blue),
                                label(words, 14, p.ink).width(Fill),
                                icon("right", 14, p.muted)
                            ]
                            .spacing(10)
                            .align_y(Center),
                            msg(send),
                            p.paper,
                            12,
                        )
                        .width(Fill)
                        .padding([8, 12])
                    };
                    let mut welcome =
                        column![label("Bạn cần gì?", 19, p.ink).font(BOLD)].spacing(4);
                    // A short window keeps two of the questions, so nothing has to scroll.
                    let questions = [
                        ("hourglass", "Tuần này còn deadline nào?"),
                        ("today", "Mai học phòng nào?"),
                        ("exam", "Tuần sau thi môn gì?"),
                        ("news", "Có tin học bổng nào?"),
                    ];
                    for (symbol, question) in
                        (questions.into_iter()).take(if self.height < 700. { 2 } else { 4 })
                    {
                        welcome =
                            welcome.push(prompt(symbol, question.into(), Action::Prompt(question)));
                    }
                    for (symbol, shown, sent) in self.examples() {
                        welcome = welcome.push(prompt(symbol, shown, Action::Send(sent)));
                    }
                    panel_content = panel_content.push(container(welcome).padding([10, 0]));
                }
                let send = !st.question.trim().is_empty() && st.sending.is_none();
                let hint = if self.voice.listening(voice_ui::Field::Ask) {
                    "Đang nghe…"
                } else if self.card_view_open().is_some_and(edits::Preview::unsure) {
                    "Gõ số hoặc nói lại"
                } else if self.card_view_open().is_some() {
                    "Nói thêm, ví dụ “à 3 giờ cơ”"
                } else {
                    "Nhắn cho Lumus…"
                };
                if let Some(note) = self.voice_note(p, voice_ui::Field::Ask) {
                    panel_content = panel_content.push(note);
                }
                panel_content = panel_content.push(
                    row![
                        controls::field(
                            text_input(hint, &st.question)
                                .id("ask-lumus")
                                .on_input(|q| msg(Action::Question(q)))
                                .on_submit(msg(Action::Ask))
                                .size(15)
                                .padding([9, 12])
                                .style(p.nested_input_style(false)),
                            &st.question,
                            0.,
                            0.,
                        ),
                        self.mic_button(p, voice_ui::Field::Ask, 36.),
                        p.btn(
                            label("Gửi", 14, if send { p.blue } else { p.muted }),
                            msg(Action::Ask),
                            p.tint
                        )
                        .on_press_maybe(send.then_some(msg(Action::Ask))),
                    ]
                    .align_y(Center)
                    .spacing(8),
                );
                if let Some(at) = self.synced
                    && matches!(
                        st.chat_kind.as_str(),
                        "open"
                            | "group"
                            | "submitted"
                            | "requirements"
                            | "draft"
                            | "status"
                            | "content"
                            | "countdown"
                    )
                {
                    panel_content = panel_content.push(label(
                        format!("Courses, {}", self.updated(at)),
                        12,
                        p.muted,
                    ));
                }
            }
            Mode::Scan => {
                let empty = st.content.text().trim().is_empty();
                let reviewing = !st.results.is_empty();
                let header = row![
                    p.tip(
                        p.small_square("left", msg(Action::Mode(Mode::Ask))),
                        "Quay lại Hỏi Lumus"
                    ),
                    label(
                        if reviewing {
                            "Kết quả quét"
                        } else {
                            "Quét Lumus"
                        },
                        16,
                        p.ink
                    )
                    .font(BOLD),
                    gap(),
                    reviewing.then(|| p.text_action(
                        label("Sửa nội dung", 14, p.blue),
                        msg(Action::Mode(Mode::Scan)),
                    )),
                    empty.then(|| p
                        .text_action(
                            row![icon("scan", 16, p.blue), label("Chọn ảnh", 14, p.blue)]
                                .spacing(5)
                                .align_y(Center),
                            msg(Action::Pick(None))
                        )
                        .on_press_maybe(st.pending.is_none().then_some(msg(Action::Pick(None))))),
                    close()
                ]
                .align_y(Center)
                .spacing(7);
                let mut body = Column::new().spacing(10);
                if reviewing {
                    if let Some(rows) = self.insight_rows(p, true) {
                        body = body.push(rows);
                    } else {
                        body = body.push(label("Không còn mục cần xem.", 14, p.muted));
                    }
                } else {
                    body = body
                        .push(label(
                            "Dán chữ, dán ảnh hoặc thả tệp ảnh vào đây.",
                            14,
                            p.muted,
                        ))
                        .push(
                            text_editor(&st.content)
                                .font(FONT)
                                .size(15)
                                .height(108)
                                .padding([10, 12])
                                .style(p.nested_editor_style(false, false))
                                .on_action(|e| msg(Action::Edit(e))),
                        );
                    let (pick, grid) =
                        self.date_picker(p, DateField::Scan, &st.date, exams::DATE, |day| {
                            msg(Action::Date(day.format("%d/%m/%Y").to_string()))
                        });
                    body = body
                        .push(controls::field(
                            text_input("Mã hoặc tên môn (nếu có)", &st.course)
                                .size(14)
                                .padding([9, 12])
                                .style(p.nested_input_style(false))
                                .on_input(|s| msg(Action::Course(s))),
                            &st.course,
                            0.,
                            0.,
                        ))
                        .push(label(
                            "Ngày đăng giúp xác định “mai” và “tuần sau”.",
                            13,
                            p.muted,
                        ))
                        .push(
                            row![
                                date_input(
                                    text_input("Ngày đăng dd/mm/yyyy", &st.date)
                                        .id("scan-date")
                                        .size(14)
                                        .padding([9, 12])
                                        .style(p.nested_input_style(false)),
                                    &st.date,
                                    exams::DATE,
                                    |s| msg(Action::Date(s)),
                                ),
                                pick,
                                p.btn(label("Phân tích", 14, p.paper), msg(Action::Scan), p.blue)
                                    .on_press_maybe(
                                        (!empty && st.pending.is_none())
                                            .then_some(msg(Action::Scan))
                                    )
                            ]
                            .align_y(Center)
                            .spacing(8),
                        )
                        .extend(grid);
                    if st.content.text().chars().nth(16000).is_some() {
                        body = body.push(label(
                            "Chỉ đọc một phần. Hãy chia nhỏ văn bản.",
                            14,
                            p.danger,
                        ));
                    }
                }
                if let Some(note) = note {
                    body = body.push(label(note, 14, p.muted));
                }
                panel_content = panel_content.push(header).push(
                    container(
                        scroll_with_fade(p.next, 24., body.width(Fill))
                            .thread(8.)
                            .id(if reviewing {
                                "scan-results"
                            } else {
                                "scan-input"
                            }),
                    )
                    .max_height((self.height - 200.).clamp(140., 390.)),
                );
            }
            Mode::Minimized | Mode::Closed => {}
        }
        if st.mode != Mode::Scan
            && let Some(note) = note
        {
            visible = true;
            panel_content = panel_content.push(label(note, 14, p.muted));
        }
        if !st.active()
            && let Some(rows) = self.insight_rows(p, false)
        {
            visible = true;
            panel_content = panel_content.push(rows);
        }
        if st.active() {
            return Some(
                container(panel_content.spacing(12))
                    .width((self.width - 56.).clamp(310., 398.))
                    .padding(16)
                    .style(move |_| {
                        panel(p.next, 18).border(border::rounded(18).width(1).color(p.line))
                    })
                    .into(),
            );
        }
        visible.then(|| {
            container(panel_content)
                .width(Fill)
                .padding(10)
                .style(move |_| panel(p.next, 12))
                .into()
        })
    }
    fn insight_rows(&self, p: Colors, scan: bool) -> Option<Column<'_, Msg>> {
        let st = &self.insight;
        let mut panel_content = Column::new().spacing(10);
        let suggestions = if scan { &st.results } else { &st.suggestions };
        let mut count = 0;
        for s in suggestions {
            let f = &s.finding;
            if !scan && st.ignored.contains(&decision_key(s)) {
                continue;
            }
            if self.items.iter().any(|i| {
                i.site == agenda::PERSONAL
                    && (i.description.as_str() == f.quote || i.title == f.title)
                    && i.course == s.course
            }) {
                continue;
            }
            if let Some(Msg::Detail(key)) = &s.source {
                let Some(item) = self.items.iter().find(|i| {
                    i.key() == *key
                        && self.visible(i)
                        && self.display_status(i) != Status::Submitted
                }) else {
                    continue;
                };
                if item.real_due().date().to_string() == f.date
                    && (f.time.is_empty() || f.time == item.real_due().format("%H:%M").to_string())
                {
                    continue;
                }
            }
            if !scan && !st.expanded && count == 1 {
                count += 1;
                break;
            }

            if count == 0 && !scan {
                panel_content =
                    panel_content.push(label("Việc có thể bạn bỏ sót", 15, p.ink).font(BOLD));
            }
            count += 1;
            let what = match f.kind.as_str() {
                "task" => "Việc cần làm",
                "off" => "Nghỉ học",
                "room" => "Đổi phòng",
                "makeup" => "Học bù",
                "online" => "Học trực tuyến",
                _ => "Yêu cầu",
            };
            let day = f
                .date
                .parse::<NaiveDate>()
                .ok()
                .map(|d| d.format("%d/%m/%Y").to_string())
                .unwrap_or_default();
            let heading = if scan && day.is_empty() {
                format!("{what}, chưa rõ ngày  {}", f.time)
            } else {
                format!("{}  {}  {}", what, day, f.time)
            };
            let info = ResultInfo::new(
                if scan { Place::Scan } else { Place::Deadline },
                decision_key(s),
                if scan { "quét" } else { "đề xuất" },
                format!("{heading}\n{}\n{}", s.course, f.quote),
            );
            let when = match (day.is_empty(), f.time.is_empty()) {
                (true, true) => "chưa rõ ngày".to_owned(),
                (true, false) => format!("{}, chưa rõ ngày", f.time),
                (false, true) => day,
                (false, false) => format!("{}, {day}", f.time),
            };
            let mut card = column![
                label(what, 14, p.muted),
                label(when, 18, p.ink).font(BOLD),
                label(f.quote.clone(), 15, p.ink)
            ]
            .spacing(6);
            if !s.course.is_empty() {
                card = card.push(label(s.course.clone(), 13, p.muted));
            }
            if let Some(Msg::Detail(key)) = &s.source
                && let Some(item) = self.items.iter().find(|i| i.key() == *key)
            {
                card = card.push(label(
                    format!(
                        "Hạn trên Courses của {} là {}. Hãy đối chiếu.",
                        item.title,
                        item.real_due().format("%H:%M %d/%m/%Y")
                    ),
                    13,
                    self.amber(),
                ));
            }
            if scan && f.kind == "requirement" {
                card = card.push(flush(p.text_action(
                    label("Gắn vào bài…", 14, p.blue),
                    msg(Action::Link(Box::new(f.clone()))),
                )));
                if st.linking.as_ref() == Some(f) {
                    let mut found = false;
                    for item in self.items.iter().filter(|i| {
                        i.assignment()
                            && self.visible(i)
                            && self.display_status(i) != Status::Submitted
                    }) {
                        found = true;
                        card = card.push(p.text_action(
                            label(
                                format!("{}, {}, {}", item.title, item.course, item.site.name),
                                14,
                                p.ink,
                            ),
                            msg(Action::Attach(item.key())),
                        ));
                    }
                    if !found {
                        card = card.push(label("Chưa có bài để gắn yêu cầu.", 13, p.muted));
                    }
                }
            }
            if scan && matches!(f.kind.as_str(), "off" | "room" | "makeup" | "online") {
                card = card.push(flush(p.text_action(
                    label("Đề xuất đổi lịch", 14, p.blue),
                    msg(Action::Schedule(Box::new(f.clone()))),
                )));
            }
            let adds = f.kind != "requirement";
            let actions = row![
                adds.then(|| p
                    .rounded_btn(
                        label("Thêm việc", 14, p.on_blue).font(BOLD),
                        msg(Action::Draft(Box::new(s.clone()))),
                        p.blue,
                        18
                    )
                    .padding([8, 16])),
                s.source
                    .clone()
                    .map(|m| p.text_action(label("Xem nguồn", 14, p.blue), m)),
                p.text_action(
                    label("Bỏ qua", 14, p.muted),
                    msg(Action::Ignore(Box::new(s.clone())))
                )
            ]
            .align_y(Center)
            .spacing(6);
            card = card.push(space().height(2)).push(if adds {
                actions.wrap().into()
            } else {
                flush(actions.wrap())
            });
            if !scan || count > 1 {
                panel_content = panel_content.push(line(p.line));
            }
            panel_content = panel_content.push(card.push(self.reports.view(p, info)));
        }
        if !scan && count > 1 {
            panel_content = panel_content.push(p.text_action(
                label(
                    if st.expanded {
                        "Thu gọn"
                    } else {
                        "Xem tất cả"
                    },
                    14,
                    p.blue,
                ),
                msg(Action::Expand),
            ));
        }

        (count > 0).then_some(panel_content)
    }
}

#[cfg(test)]
fn answer(
    question: &str,
    now: NaiveDateTime,
    data: Vec<(Fact, Answer)>,
    follow: bool,
) -> (String, Vec<Answer>) {
    let mut plan = chat::plan(question, "", &[], "", "");
    plan.follow = follow;
    planned_answer(plan, now, data, true)
}

fn planned_answer(
    plan: chat::Plan,
    now: NaiveDateTime,
    data: Vec<(Fact, Answer)>,
    ready: bool,
) -> (String, Vec<Answer>) {
    let (facts, answers): (Vec<_>, Vec<_>) = data.into_iter().unzip();
    let question = &plan.query;
    let kind = plan.kind;
    let requirements = kind == "requirements";
    if plan.pick.is_some() && facts.is_empty() {
        return (
            "Mục vừa chọn đã thay đổi hoặc không còn trong dữ liệu. Bạn tra lại danh sách nhé."
                .into(),
            vec![],
        );
    }
    let hits = if plan.pick.is_some() {
        (0..facts.len()).take(1).collect()
    } else if plan.follow {
        intelligence::follow_up(question, now, &facts)
    } else {
        intelligence::ask_at(question, now, &facts)
    };
    let ambiguous = chat::ambiguous(question, hits.len());
    let warning = chat::review_answer(&kind, &facts, &hits, ready, now);
    let note = if let Some(message) = warning {
        message
    } else if !ambiguous
        && let Some(note) = hits.first().and_then(|&i| {
            intelligence::dialogue::specific_reply(&kind, question, hits.len(), &facts[i], now)
        })
    {
        note
    } else if kind == "free" {
        intelligence::availability_at(question, now, &facts)
    } else {
        let first = hits.first().copied();
        let scene = if ambiguous { "ambiguous" } else { &kind };
        chat::reply(
            scene,
            hits.len(),
            first.map_or("", |i| &answers[i].course),
            first.map_or("", |i| &facts[i].date),
            first.map_or("", |i| &facts[i].time),
            plan.follow || plan.pick.is_some() || !plan.course.is_empty(),
        )
    };
    let note = chat::source_note(question, &kind, hits.len(), note);
    let rows = hits
        .into_iter()
        .map(|i| {
            let mut a = answers[i].clone();
            let f = &facts[i];

            let mut snapshot = f.clone();
            snapshot
                .text
                .truncate(snapshot.text.find('\n').unwrap_or(snapshot.text.len()));
            a.event = Some(snapshot);
            let date = f
                .date
                .parse::<NaiveDate>()
                .ok()
                .map(|d| d.format("%d/%m").to_string())
                .unwrap_or_default();
            let time = if f.kind == "lesson" { "" } else { &f.time };
            if kind == "search" {
                a.title = format!(
                    "{} · {}",
                    intelligence::dialogue::source_label(&f.kind),
                    a.title
                );
            }
            if kind == "schedule" {
                a.title = format!(
                    "{} · {}",
                    if f.kind == "lesson" { "Học" } else { "Thi" },
                    a.title
                )
            }
            a.title = format!("{date} {time}   {}", a.title.replace(" · ", ", "));
            if requirements && !ambiguous {
                let lines = intelligence::checklist(&f.text, &[]);
                if lines.is_empty() {
                    a.title
                        .push_str("\nChưa xác định được yêu cầu. Mở bài để kiểm tra.");
                }
                for line in lines {
                    a.title.push('\n');
                    a.title.push_str(&line);
                }
            }
            a
        })
        .collect();
    (note, rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chat_inbox_search_uses_content_and_cannot_leak_into_school_news() {
        let (mut app, _) = App::new(true);
        app.notices = vec![(
            1797840000,
            "Diễn đàn".into(),
            "Đợt mới".into(),
            "".into(),
            "Xét học bổng".into(),
        )];
        let q = "Hộp thư có tin học bổng nào?";
        let data = app.chat_data("inbox", q, None);
        let (_, answers) = answer(q, app.now, data, false);
        assert_eq!(answers.len(), 1);
        assert!(answers[0].title.contains("Đợt mới"));
        assert!(
            app.chat_data("news", "Tin trường", None)
                .iter()
                .all(|(f, _)| f.kind == "news")
        );
    }

    #[test]
    fn reset_cancels_pending_news_reply() {
        let (mut app, _) = App::new(true);
        app.insight.sending = Some("Có tin học bổng nào?".into());
        app.insight.news_question = Some((chat::Plan::default(), None));
        let _ = app.insight(Action::NewQuestion);
        assert!(app.insight.news_question.is_none());
        let _ = app.resume_news_question();
        assert!(app.insight.chat.is_empty());
    }

    #[test]
    fn idle_assistant_takes_no_row_and_modes_open_independently() {
        let (mut app, _) = App::new(true);
        assert!(app.insight_panel(LIGHT).is_none());
        for mode in [Mode::Ask, Mode::Scan] {
            let _ = app.insight(Action::Mode(mode));
            assert!(app.insight_panel(DARK).is_some());
            let _ = app.close_insight();
            assert!(app.insight_panel(LIGHT).is_none());
        }
    }

    #[test]
    fn minimizing_chat_preserves_draft_and_pending_reply() {
        let (mut app, _) = App::new(true);
        let _ = app.insight(Action::Mode(Mode::Ask));
        let _ = app.insight(Action::Prompt("Mai học phòng nào?"));
        let key = app.insight.request;
        let _ = app.insight(Action::Question("Còn tuần sau?".into()));
        let _ = app.insight(Action::Mode(Mode::Minimized));
        assert!(!app.insight.active());
        assert!(app.insight_panel(LIGHT).is_none());
        let _ = app.insight(Action::Answers(key, Ok(("Phòng A".into(), vec![]))));
        let _ = app.insight(Action::Mode(Mode::Ask));
        assert_eq!(app.insight.chat[0].note, "Phòng A");
        assert_eq!(app.insight.question, "Còn tuần sau?");
        let _ = app.close_insight();
        assert!(app.insight.chat.is_empty() && app.insight.question.is_empty());
    }

    #[test]
    fn a_question_from_search_shows_a_fresh_chat() {
        let (mut app, _) = App::new(true);
        let _ = app.insight(Action::Mode(Mode::Ask));
        let _ = app.insight(Action::Prompt("Mai học phòng nào?"));
        let _ = app.insight(Action::Answers(
            app.insight.request,
            Ok(("Phòng A".into(), vec![])),
        ));
        let _ = app.update(Msg::Escape);
        assert!(!app.insight.active() && app.insight.chat.len() == 1);
        let _ = app.update(Msg::Focus);
        let _ = app.update(Msg::Search("Tuần sau thi môn gì?".into()));
        let _ = app.update(Msg::SearchSubmit);
        // The search panel is gone, so nothing covers the chat or filters the page.
        assert!(app.chat_available() && app.insight.active());
        assert!(app.query.is_empty() && app.insight.chat.is_empty());
        assert_eq!(app.insight.sending.as_deref(), Some("Tuần sau thi môn gì?"));
    }

    #[test]
    fn the_bar_button_opens_hides_and_reopens_the_chat() {
        let (mut app, _) = App::new(true);
        let toggle = || msg(Action::Toggle);
        let _ = app.update(toggle());
        assert!(app.chat_available() && app.insight.active());
        let _ = app.insight(Action::Prompt("Mai học phòng nào?"));
        let _ = app.update(toggle());
        assert!(!app.insight.active() && app.insight.sending.is_some());
        // From Settings, or with the search panel over it, the button brings the chat back.
        let _ = app.update(Msg::Settings);
        let _ = app.update(toggle());
        assert!(app.page != Page::Settings && app.chat_available() && app.insight.active());
        let _ = app.update(Msg::Focus);
        assert!(!app.chat_available());
        let _ = app.update(toggle());
        assert!(app.chat_available() && app.insight.active() && app.insight.sending.is_some());
    }

    #[test]
    fn missing_date_stays_missing() {
        assert_eq!(posted(""), Ok(None));
        assert!(posted("31/02/2026").is_err());
        assert_eq!(
            posted("21/12/2026").unwrap(),
            NaiveDate::from_ymd_opt(2026, 12, 21)
        );
    }

    #[test]
    fn capture_rejects_fake_images() {
        assert!(ocr_image(b"%PDF-".to_vec()).is_err());
        assert!(ocr_image(b"\xff\xd8\xff".to_vec()).is_err());
    }

    #[test]
    fn approved_requirement_is_scoped_to_assignment_and_reset() {
        let (mut app, _) = App::new(true);
        let item = app
            .items
            .iter()
            .find(|item| item.assignment())
            .unwrap()
            .clone();
        let finding = intelligence::analyze("Không nộp node_modules.", None)
            .into_iter()
            .find(|f| f.kind == "requirement")
            .unwrap();
        let _ = app.insight(Action::Link(Box::new(finding)));
        assert!(app.insight.attachments.is_empty());
        let _ = app.insight(Action::Attach(item.key()));
        assert!(app.insight.description(&item).contains("node_modules"));
        app.insight.reset_sources();
        assert!(app.insight.attachments.is_empty());
    }
    #[test]
    fn draft_needs_a_time_and_confirmation() {
        let (mut app, _) = App::new(true);
        let before = app.items.len();
        let f = intelligence::analyze("Các nhóm đăng ký đề tài trước ngày 27/12/2026.", None)
            .into_iter()
            .find(|f| f.kind == "task")
            .unwrap();
        let _ = app.draft_insight(&f, "CSDL".into());
        let _ = app.personal_action(personal::Action::Save);
        assert!(app.editor.is_some());
        assert_eq!(before, app.items.len());
        let _ = app.personal_action(personal::Action::Time("1700".into()));
        let _ = app.personal_action(personal::Action::Save);
        assert_eq!(before + 1, app.items.len());
        let now = app.now;
        assert!(
            answer("Bài nhóm?", now, app.question_data(), false)
                .1
                .iter()
                .any(|a| a.title.contains("đăng ký đề tài"))
        );
        let saved = app
            .items
            .iter_mut()
            .find(|i| i.site == agenda::PERSONAL && i.title.contains("đăng ký đề tài"))
            .unwrap();
        saved.status = Status::Submitted;
        assert!(
            !answer("Bài nhóm?", now, app.question_data(), false)
                .1
                .iter()
                .any(|a| a.title.contains("đăng ký đề tài"))
        );
    }
    #[test]
    fn colloquial_query_keeps_source_indices_and_dates() {
        let day = NaiveDate::from_ymd_opt(2026, 12, 21).unwrap();
        let data = [
            ("L2", "Toán", "2026-12-23", "13:00"),
            ("L1", "Cơ sở dữ liệu E207", "2026-12-22", "13:00"),
            ("L3", "Toán", "2026-12-22", "08:00"),
        ]
        .into_iter()
        .map(|(id, text, date, time)| {
            (
                Fact {
                    kind: "lesson".into(),
                    text: text.into(),
                    date: date.into(),
                    time: time.into(),
                },
                Answer {
                    course: text.to_owned(),
                    lesson_code: None,
                    exam_key: None,
                    event: None,
                    title: id.into(),
                    source: None,
                },
            )
        })
        .collect();
        let (_, rows) = answer(
            "Mai có phải vác xác lên trường không?",
            day.into(),
            data,
            false,
        );
        let titles: Vec<_> = rows
            .iter()
            .map(|row| row.title.split_whitespace().last().unwrap())
            .collect();
        assert_eq!(titles, ["L3", "L1"]);
    }

    #[test]
    fn the_week_after_next_is_not_next_week() {
        let now = NaiveDate::from_ymd_opt(2027, 1, 2).unwrap();
        let data = || {
            [("L1", "2027-01-05"), ("L2", "2027-01-12")]
                .into_iter()
                .map(|(id, date)| {
                    (
                        Fact {
                            kind: "exam".into(),
                            text: "Nhập môn tư duy thuật toán".into(),
                            date: date.into(),
                            time: "15:30".into(),
                        },
                        Answer {
                            course: "Nhập môn tư duy thuật toán".into(),
                            lesson_code: None,
                            exam_key: None,
                            event: None,
                            title: id.into(),
                            source: None,
                        },
                    )
                })
                .collect::<Vec<_>>()
        };
        for (text, id) in [
            ("tuần sau thi gì", "L1"),
            ("tuần sau nữa thi gì", "L2"),
            ("thi gì tuần sau nữa", "L2"),
            ("thứ ba tuần sau nữa có thi không", "L2"),
        ] {
            let (_, rows) = answer(text, now.into(), data(), false);
            assert_eq!(rows.len(), 1, "{text}");
            assert!(rows[0].title.contains(id), "{text}: {}", rows[0].title);
        }
        let (note, rows) = answer(
            "tuần sau nữa thi gì",
            now.into(),
            data()[..1].to_vec(),
            false,
        );
        assert!(rows.is_empty(), "{note}");
        let next = chat::plan("còn tuần sau nữa thì sao", "exams", &[], "", "");
        assert_eq!(next.query, "Lịch thi tuan sau nua");
    }

    #[test]
    fn follow_up_uses_current_items_and_clears_on_reset() {
        let (mut app, _) = App::new(true);
        let _ = app.insight(Action::Mode(Mode::Ask));
        let (_, answer) = app
            .question_data()
            .into_iter()
            .find(|(_, a)| matches!(a.source, Some(Msg::Detail(_))))
            .unwrap();
        app.insight.sending = Some("Còn deadline nào?".into());
        let key = app.insight.request;
        let _ = app.insight(Action::Answers(key, Ok(("1 kết quả".into(), vec![answer]))));
        assert_eq!(app.insight.chat.len(), 1);
        let _ = app.insight(Action::Question("Cái nào gần nhất?".into()));
        let _ = app.insight(Action::Ask);
        assert_eq!(app.question_data().len(), 1);
        assert!(app.insight.question.is_empty());
        let _ = app.insight(Action::Question("Mai học gì?".into()));
        let key = app.insight.request;
        let _ = app.insight(Action::Answers(
            key,
            Ok((
                "1 kết quả".into(),
                vec![app.insight.chat[0].answers[0].clone()],
            )),
        ));
        assert_eq!(app.insight.chat.len(), 2);
        assert_eq!(app.insight.question, "Mai học gì?");
        let _ = app.insight(Action::Ask);
        assert!(app.insight.scope.is_empty());
        let stale = app.insight.request;
        let _ = app.insight(Action::NewQuestion);
        let _ = app.insight(Action::Answers(stale, Ok(("Đã cũ".into(), vec![]))));
        assert!(app.insight.chat.is_empty());
        assert!(app.insight.sending.is_none());
        app.insight.reset_sources();
        assert!(app.insight.scope.is_empty());
    }

    #[test]
    fn profile_change_clears_minimized_news_lookup() {
        let (mut app, _) = App::new(true);
        app.insight.mode = Mode::Minimized;
        app.insight.chat_query = "Có tin học bổng nào?".into();
        app.insight.sending = Some(app.insight.chat_query.clone());
        app.insight.news_question = Some((chat::Plan::default(), None));
        app.insight.reset_sources();
        assert!(app.insight.chat_query.is_empty());
        assert!(app.insight.sending.is_none());
        assert!(app.insight.news_question.is_none());
    }
    #[test]
    fn stale_answers_cannot_cross_account_or_query_changes() {
        let (mut app, _) = App::new(true);
        let _ = app.insight(Action::Mode(Mode::Ask));
        let _ = app.insight(Action::Question("Mai học gì?".into()));
        let old = app.insight.request;
        let _ = app.insight(Action::Question("Bài nháp?".into()));
        let _ = app.insight(Action::Answers(old, Ok(("old".into(), vec![]))));
        assert!(app.insight.note.is_empty());
        let current = app.insight.request;
        app.insight.reset_sources();
        let _ = app.insight(Action::Answers(
            current,
            Ok(("prior account".into(), vec![])),
        ));
        assert!(app.insight.note.is_empty());
    }

    #[test]
    fn invalidate_discards_stale_predictions_but_keeps_decisions() {
        let (mut app, _) = App::new(true);
        let _ = app.insight(Action::Mode(Mode::Ask));
        let request = app.insight.request;
        app.insight.ignored.push("hidden".into());
        let key = app.items.iter().find(|i| i.assignment()).unwrap().key();
        app.insight.attachments.insert(key, vec!["approved".into()]);
        app.insight.invalidate();
        let _ = app.insight(Action::Answers(request, Ok(("old".into(), vec![]))));
        assert!(app.insight.note.is_empty());
        assert_eq!(app.insight.attachments[&key], ["approved"]);
        assert_eq!(app.insight.ignored, ["hidden"]);
    }

    #[test]
    fn scan_stays_in_chat_and_preserves_input() {
        let (mut app, _) = App::new(true);
        let _ = app.insight(Action::Mode(Mode::Ask));
        let _ = app.insight(Action::Question("Mai học gì?".into()));
        let _ = app.insight(Action::Mode(Mode::Scan));
        let raw = "Ngày mai lớp được nghỉ học.";
        app.insight.content = text_editor::Content::with_text(raw);
        let old = app.insight.request;
        let _ = app.insight(Action::Findings(old, Ok(vec![])));
        assert!(!app.overlaid());
        let _ = app.insight(Action::Date("21122026".into()));
        let rows: Vec<_> = intelligence::analyze(raw, posted(&app.insight.date).unwrap())
            .into_iter()
            .map(|finding| Suggestion {
                finding,
                course: String::new(),
                source: None,
            })
            .collect();
        let first_row = rows[0].clone();
        let _ = app.insight(Action::Findings(app.insight.request, Ok(rows)));
        assert!(!app.overlaid() && !app.insight.results.is_empty());
        assert!(app.insight_panel(LIGHT).is_some());
        let _ = app.update(Msg::Escape);
        assert!(app.insight.mode == Mode::Ask);
        assert_eq!(app.insight.content.text().trim(), raw);
        assert_eq!(app.insight.question, "Mai học gì?");
        let _ = app.insight(Action::Findings(old, Ok(vec![first_row.clone()])));
        assert!(app.insight.results.is_empty());
        let _ = app.insight(Action::Mode(Mode::Scan));
        let _ = app.insight(Action::Findings(
            app.insight.request,
            Ok(vec![first_row.clone()]),
        ));
        let _ = app.insight(Action::Draft(Box::new(first_row)));
        assert!(!app.chat_available() && app.editor.is_some());
    }

    #[test]
    fn chat_follows_main_pages_and_hides_in_settings() {
        let (mut app, _) = App::new(true);
        let _ = app.insight(Action::Mode(Mode::Ask));
        let _ = app.insight(Action::Question("Mai học gì?".into()));
        for &(section, _, _) in SECTIONS {
            let _ = app.update(Msg::Section(section));
            assert!(app.chat_available() && app.insight.active());
        }
        let _ = app.update(Msg::Inbox);
        assert!(app.chat_available());
        let _ = app.insight(Action::Mode(Mode::Scan));
        assert!(app.scanning_image());
        let _ = app.update(Msg::Settings);
        assert!(!app.chat_available() && !app.scanning_image());
        let _ = app.update(Msg::Escape);
        assert!(app.scanning_image());
        let _ = app.update(Msg::Escape);
        assert_eq!(app.insight.question, "Mai học gì?");
    }

    #[test]
    fn stale_ocr_cannot_replace_user_input() {
        let (mut a, _) = App::new(true);
        let _ = a.insight(Action::Mode(Mode::Scan));
        let old = a.insight.request;
        let _ = a.insight(Action::Date("21/12/2026".into()));
        let _ = a.insight(Action::Ocr(old, Ok(Some("outdated".into()))));
        assert!(a.insight.content.text().is_empty());
    }
}
