use super::*;
use crate::intelligence::{self, Fact, Finding};

use iced::widget::column;
use std::{
    io::{Cursor as Buffer, Read},
    path::PathBuf,
};

#[derive(Default, Clone, Copy, PartialEq)]
pub(super) enum Mode {
    #[default]
    Closed,
    Ask,
    Scan,
}

#[derive(Default)]
pub(super) struct State {
    mode: Mode,
    pub(super) reviewing: bool,
    request: u64,
    pending: Option<&'static str>,
    content: text_editor::Content,
    question: String,
    course: String,
    linking: Option<Finding>,
    expanded: bool,
    attachments: std::collections::BTreeMap<(Site, u64), Vec<String>>,
    date: String,
    note: String,
    results: Vec<Suggestion>,
    answers: Vec<Answer>,
    revision: u64,
    source_hash: Option<u64>,
    suggestions: Vec<Suggestion>,
    ignored: Vec<String>,
}
impl State {
    pub(super) fn active(&self) -> bool {
        self.mode != Mode::Closed
    }
    pub(super) fn invalidate_predictions(&mut self) {
        self.invalidate();
        // The next suggest_tasks starts a new revision, even for identical inputs.
        self.source_hash = None;
        self.suggestions.clear();
    }
    pub(super) fn reset_sources(&mut self) {
        if self.mode == Mode::Ask {
            self.invalidate();
            self.question.clear();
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
    pub(super) fn can_review(&self, key: u64) -> bool {
        self.mode == Mode::Scan && self.request == key && !self.results.is_empty()
    }
    fn invalidate(&mut self) {
        self.reviewing = false;
        self.linking = None;
        self.request = self.request.wrapping_add(1);
        self.pending = None;
        self.note.clear();
        self.results.clear();
        self.answers.clear();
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
    title: String,
    source: Option<Msg>,
}

type Attachments = std::collections::BTreeMap<(Site, u64), Vec<String>>;
type SuggestedData = (Vec<Suggestion>, Attachments);

#[derive(Clone)]
pub(super) enum Action {
    Mode(Mode),
    Course(String),
    FromSearch,
    Link(Box<Finding>),
    Attach((Site, u64)),
    Schedule(Box<Finding>),
    Expand,
    Saved(Result<()>),
    Question(String),
    Ask,
    Edit(text_editor::Action),
    Date(String),
    Pick(Option<PathBuf>),
    Ocr(u64, Result<Option<String>>),
    Scan,
    Findings(u64, Result<Vec<Suggestion>>),
    Suggested(u64, Result<SuggestedData>),
    Answers(u64, Result<(String, Vec<Answer>)>),
    Draft(Box<Suggestion>),
    Ignore(Box<Suggestion>),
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
        .ok_or("Chưa nhận dạng được chữ. Kiểm tra OCR tiếng Việt trên máy hoặc dán văn bản.")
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
        return Err("Chọn ảnh tối đa 10 MiB.");
    }
    ocr_image(bytes).map(Some)
}

pub(super) fn checklist(p: Colors, lines: Vec<String>) -> Option<El<'static>> {
    if lines.is_empty() {
        return None;
    }
    let mut items = column![label("Kiểm tra bài nộp", 15, p.ink).font(BOLD)].spacing(6);
    for s in lines {
        items = items.push(label(s, 14, p.ink));
    }
    Some(
        container(items)
            .padding(12)
            .width(Fill)
            .style(move |_| panel(p.next, 10))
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
        st.course.clear();
        st.date.clear();
        st.content = text_editor::Content::new();
        Task::none()
    }
    pub(super) fn scanning_image(&self) -> bool {
        self.insight.mode == Mode::Scan
            && self.section == TODAY
            && self.page == Page::Agenda
            && !self.overlaid()
            && self.editor.is_none()
            && self.insight.pending.is_none()
            && self.insight.content.text().trim().is_empty()
    }
    pub(super) fn insight(&mut self, a: Action) -> Task<Msg> {
        use Action::*;
        let st = &mut self.insight;
        match a {
            Mode(mode) => {
                if mode == self::Mode::Closed {
                    return self.close_insight();
                }
                st.invalidate();
                st.mode = mode;
                if mode == self::Mode::Ask {
                    return widget::operation::focus("ask-lumus");
                }
            }
            FromSearch => {
                let q = self.query.clone();
                let page = self.update(Msg::Section(TODAY));
                let focus = self.insight(Mode(self::Mode::Ask));
                self.insight.question = q;
                return Task::batch([page, focus, self.insight(Ask)]);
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
            Question(q) => {
                st.invalidate();
                st.question = q.chars().take(300).collect();
            }
            Ask => {
                if st.question.trim().is_empty() {
                    return Task::none();
                }
                st.invalidate();
                st.pending = Some("Đang tìm…");
                let key = st.request;
                let query = st.question.clone();
                let today = self.now.date();
                let data = self.question_data();
                return worker(
                    move || Ok(answer(&query, today, data)),
                    move |r| msg(Answers(key, r)),
                );
            }
            Answers(key, r) if key == st.request => {
                st.pending = None;
                match r {
                    Ok((s, answers)) => {
                        st.note = s;
                        st.answers = answers
                    }
                    Err(e) => st.note = e.into(),
                }
            }
            Edit(e) => {
                if matches!(e, text_editor::Action::Edit(_)) {
                    st.invalidate()
                }
                st.content.perform(e);
            }
            Date(s) => {
                st.invalidate();
                st.date = exams::mask_digits(&st.date, &s, 8, &[(2, '/'), (4, '/')]);
                return exams::after_mask("scan-date", &s, &st.date);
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
                        if st.can_review(key) && !self.overlaid() && self.editor.is_none() {
                            return self.capture(Overlay::Scan(key));
                        }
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
        for (at, kind, body, link, article) in self.notices.iter().take(40) {
            if !matches!(
                kind.as_str(),
                reminders::FORUM_NEW | reminders::FORUM_EDIT | "Tin trường"
            ) || !seen.insert(link)
            {
                continue;
            }
            // Edits and school announcements are timestamped at detection, not publication.
            let day = chrono::DateTime::from_timestamp(*at, 0)
                .filter(|_| kind == reminders::FORUM_NEW)
                .map(|d| d.with_timezone(&Local).date_naive());
            sources.push((
                format!(
                    "{}\n{}",
                    body.lines().next().unwrap_or(""),
                    article.chars().take(16000).collect::<String>()
                ),
                day,
                if kind == "Tin trường" {
                    String::new()
                } else {
                    body.lines()
                        .nth(1)
                        .unwrap_or("")
                        .rsplit_once(" · ")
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
                Ok((rows, attached))
            },
            move |r| msg(Action::Suggested(rev, r)),
        )
    }

    fn question_data(&self) -> Vec<(Fact, Answer)> {
        let mut rows = vec![];
        for i in self.items.iter().filter(|i| self.visible(i)) {
            let manual =
                self.completed.contains(&i.completion_key()) && i.status != Status::Submitted;
            let kind = if manual || (i.site == agenda::PERSONAL && i.status == Status::Submitted) {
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
                .take(4000)
                .collect::<String>();
            let wording = normalize(&format!("{} {}", i.title, description));
            let group = if i.team || wording.contains("cac nhom ") || wording.contains("moi nhom ")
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
            let text = format!("{title}\n{description}");
            rows.push((
                Fact {
                    kind: kind.into(),
                    text,
                    date: i.due.date().to_string(),
                    time: i.due.format("%H:%M").to_string(),
                },
                Answer {
                    title,
                    source: Some(Msg::Detail(i.key())),
                },
            ));
        }
        for offset in 0..=35 {
            let day = self.now.date() + chrono::Days::new(offset);
            for l in self.lessons_on(day).into_iter().filter(|l| !l.off) {
                let title = format!(
                    "{} · {} · {} – {}",
                    l.name,
                    portal::place(l.room),
                    l.start.format("%H:%M"),
                    l.end.format("%H:%M")
                );
                rows.push((
                    Fact {
                        kind: "lesson".into(),
                        text: title.clone(),
                        date: day.to_string(),
                        time: format!("{}-{}", l.start.format("%H:%M"), l.end.format("%H:%M")),
                    },
                    Answer {
                        title,
                        source: Some(Msg::Planner),
                    },
                ));
            }
            for (at, name, detail) in self.exams_on(day) {
                let title = format!("{name} · {detail}");
                rows.push((
                    Fact {
                        kind: "exam".into(),
                        text: title.clone(),
                        date: day.to_string(),
                        time: at.format("%H:%M").to_string(),
                    },
                    Answer {
                        title,
                        source: Some(Msg::Section(EXAMS)),
                    },
                ));
            }
        }
        for post in self.news.posts.iter().take(200) {
            let (title, _, link, date) = post.change_source();
            rows.push((
                Fact {
                    kind: "news".into(),
                    text: title.into(),
                    date: date.to_string(),
                    time: String::new(),
                },
                Answer {
                    title: title.into(),
                    source: Some(Msg::Open(link.into())),
                },
            ));
        }
        rows
    }

    pub(super) fn insight_actions(&self, p: Colors) -> El<'static> {
        let open = self.insight.active();
        let next = if open { Mode::Closed } else { Mode::Ask };
        p.tip(
            p.btn(
                container(icon("assistant", 20, p.blue)).center(34),
                msg(Action::Mode(next)),
                if open { p.tint } else { CLEAR },
            )
            .padding(0),
            if open {
                "Đóng trợ lý"
            } else {
                "Hỏi Lumus và quét thông báo"
            },
        )
    }

    pub(super) fn insight_panel(&self, p: Colors) -> Option<El<'_>> {
        let st = &self.insight;
        let mut visible = st.active();
        let mut panel_content = Column::new().spacing(8);
        let close = || {
            p.tip(
                p.small_square("close", msg(Action::Mode(Mode::Closed))),
                "Đóng",
            )
        };
        match st.mode {
            Mode::Ask => {
                panel_content = panel_content.push(
                    row![
                        text_input("Hỏi Lumus…", &st.question)
                            .id("ask-lumus")
                            .on_input(|q| msg(Action::Question(q)))
                            .on_submit(msg(Action::Ask))
                            .size(15)
                            .padding([9, 12])
                            .style(p.nested_input_style(false)),
                        p.btn(label("Hỏi", 14, p.blue), msg(Action::Ask), p.tint),
                        p.text_action(
                            row![icon("scan", 16, p.blue), label("Quét", 14, p.blue)]
                                .align_y(Center)
                                .spacing(6),
                            msg(Action::Mode(Mode::Scan))
                        ),
                        close()
                    ]
                    .align_y(Center)
                    .spacing(8),
                );
                if let Some(at) = self.synced {
                    panel_content = panel_content.push(label(
                        format!("Courses · {}", self.updated(at)),
                        13,
                        p.muted,
                    ));
                }
                for answer in &st.answers {
                    let title = label(answer.title.clone(), 14, p.ink);
                    panel_content = if let Some(target) = &answer.source {
                        panel_content.push(p.text_action(title, target.clone()))
                    } else {
                        panel_content.push(title)
                    };
                }
            }
            Mode::Scan => {
                let empty = st.content.text().trim().is_empty();
                let hint = if empty {
                    "Dán thông báo hoặc thả ảnh PNG, JPEG"
                } else {
                    "Ngày đăng giúp xác định “mai” và “tuần sau”."
                };
                panel_content = panel_content
                    .push(
                        row![
                            p.tip(
                                p.small_square("left", msg(Action::Mode(Mode::Ask))),
                                "Quay lại Hỏi Lumus"
                            ),
                            label(hint, 13, p.muted),
                            gap(),
                            empty.then(|| p.text_action(
                                label("Chọn ảnh", 14, p.blue),
                                msg(Action::Pick(None))
                            )),
                            close()
                        ]
                        .align_y(Center)
                        .spacing(6),
                    )
                    .push(
                        text_editor(&st.content)
                            .font(FONT)
                            .size(15)
                            .height(if empty { 68 } else { 98 })
                            .padding([10, 12])
                            .style(p.nested_editor_style(false, false))
                            .on_action(|e| msg(Action::Edit(e))),
                    );
                if !empty || !st.date.is_empty() || !st.course.is_empty() {
                    panel_content = panel_content.push(
                        row![
                            text_input("Ngày đăng dd/mm/yyyy", &st.date)
                                .id("scan-date")
                                .width(195)
                                .size(14)
                                .padding([9, 12])
                                .style(p.nested_input_style(false))
                                .on_input(|s| msg(Action::Date(s))),
                            text_input("Mã hoặc tên môn (nếu có)", &st.course)
                                .size(14)
                                .padding([9, 12])
                                .style(p.nested_input_style(false))
                                .on_input(|s| msg(Action::Course(s))),
                            p.btn(label("Phân tích", 14, p.blue), msg(Action::Scan), p.tint)
                        ]
                        .align_y(Center)
                        .spacing(8),
                    );
                }
                if st.content.text().chars().nth(16000).is_some() {
                    panel_content = panel_content.push(label(
                        "Chỉ đọc một phần. Hãy chia nhỏ văn bản.",
                        14,
                        p.danger,
                    ));
                }
            }
            Mode::Closed => {}
        }
        if let Some(note) = st
            .pending
            .or_else(|| (!st.note.is_empty()).then_some(st.note.as_str()))
        {
            visible = true;
            panel_content = panel_content.push(label(note, 14, p.muted));
        }
        if st.mode == Mode::Closed
            && let Some(rows) = self.insight_rows(p, false)
        {
            visible = true;
            panel_content = panel_content.push(rows);
        }
        visible.then(|| {
            container(panel_content)
                .width(Fill)
                .padding(10)
                .style(move |_| panel(p.next, 12))
                .into()
        })
    }
    pub(super) fn scan_detail(&self, p: Colors) -> El<'_> {
        let header = p.heading(
            row![
                icon("scan", 20, p.blue),
                label("Kết quả quét", 22, p.ink).font(BOLD)
            ]
            .spacing(10)
            .align_y(Center),
        );
        let mut body = Column::new().spacing(12);
        if !self.insight.note.is_empty() {
            body = body.push(label(&self.insight.note, 14, p.muted));
        }
        if let Some(rows) = self.insight_rows(p, true) {
            body = body.push(rows);
        } else if self.insight.note.is_empty() {
            body = body.push(label("Không còn mục cần xem.", 14, p.muted));
        }
        body = body.push(p.text_action(label("Sửa nội dung quét", 14, p.blue), Msg::Close));
        self.article(p, header, body.into(), "", None, None)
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
                if item.due.date().to_string() == f.date
                    && (f.time.is_empty() || f.time == item.due.format("%H:%M").to_string())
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
                format!("{what}  ·  Chưa rõ ngày  {}", f.time)
            } else {
                format!("{}  {}  {}", what, day, f.time)
            };
            let mut card = column![
                label(heading, 13, p.blue).font(BOLD),
                label(f.quote.clone(), 14, p.ink)
            ]
            .spacing(5);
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
                        item.due.format("%H:%M %d/%m/%Y")
                    ),
                    13,
                    self.amber(),
                ));
            }
            if scan && f.kind == "requirement" {
                card = card.push(p.text_action(
                    label("Gắn vào bài…", 14, p.blue),
                    msg(Action::Link(Box::new(f.clone()))),
                ));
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
                                format!("{} · {} · {}", item.title, item.course, item.site.name),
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
                card = card.push(p.text_action(
                    label("Đề xuất đổi lịch", 14, p.blue),
                    msg(Action::Schedule(Box::new(f.clone()))),
                ));
            }
            card = card.push(
                row![
                    (f.kind != "requirement").then(|| p.text_action(
                        label("Thêm việc", 14, p.blue),
                        msg(Action::Draft(Box::new(s.clone())))
                    )),
                    s.source
                        .clone()
                        .map(|m| p.text_action(label("Xem nguồn", 14, p.blue), m)),
                    p.text_action(
                        label("Bỏ qua", 14, p.muted),
                        msg(Action::Ignore(Box::new(s.clone())))
                    )
                ]
                .spacing(6)
                .wrap(),
            );
            if !scan || count > 1 {
                panel_content = panel_content.push(line(p.line));
            }
            panel_content = panel_content.push(card);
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

fn answer(question: &str, today: NaiveDate, data: Vec<(Fact, Answer)>) -> (String, Vec<Answer>) {
    let (facts, answers): (Vec<_>, Vec<_>) = data.into_iter().unzip();
    let kind = intelligence::query_kind(question);
    let hits = intelligence::ask(question, today, &facts);
    let note = match kind.as_str() {
        "unsupported" => {
            "Hãy hỏi từng việc, ví dụ “Mai học phòng nào?” hoặc “Bài nào đang nháp?”.".to_string()
        }
        "free" => intelligence::availability(question, today, &facts),
        _ if hits.is_empty() => {
            "Chưa tìm thấy trong dữ liệu đã lưu. Kiểm tra nguồn và lần đồng bộ gần nhất.".into()
        }
        _ if hits.len() > 20 => format!("20 kết quả đầu trong {} mục", hits.len()),
        _ => format!("{} kết quả", hits.len()),
    };
    let rows = hits
        .into_iter()
        .take(20)
        .map(|i| {
            let mut a = answers[i].clone();
            let f = &facts[i];
            let date = f
                .date
                .parse::<NaiveDate>()
                .ok()
                .map(|d| d.format("%d/%m").to_string())
                .unwrap_or_default();
            let time = if f.kind == "lesson" { "" } else { &f.time };
            a.title = format!("{date} {time}   {}", a.title);
            if kind == "requirements" {
                for line in intelligence::checklist(&f.text, &[]) {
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
    fn idle_assistant_takes_no_row_and_modes_open_independently() {
        let (mut app, _) = App::new(true);
        assert!(app.insight_panel(LIGHT).is_none());
        for mode in [Mode::Ask, Mode::Scan] {
            let _ = app.insight(Action::Mode(mode));
            assert!(app.insight_panel(DARK).is_some());
            let _ = app.insight(Action::Mode(Mode::Closed));
            assert!(app.insight_panel(LIGHT).is_none());
        }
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
        let day = app.now.date();
        assert!(
            answer("Bài nhóm?", day, app.question_data())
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
            !answer("Bài nhóm?", day, app.question_data())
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
                    title: id.into(),
                    source: None,
                },
            )
        })
        .collect();
        let (_, rows) = answer("Mai có phải vác xác lên trường không?", day, data);
        let titles: Vec<_> = rows
            .iter()
            .map(|row| row.title.split_whitespace().last().unwrap())
            .collect();
        assert_eq!(titles, ["L3", "L1"]);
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
    fn changing_edge_ai_discards_stale_predictions_but_keeps_decisions() {
        let (mut app, _) = App::new(true);
        let _ = app.insight(Action::Mode(Mode::Ask));
        let _ = app.suggest_tasks();
        let request = app.insight.request;
        let revision = app.insight.revision;
        app.insight.ignored.push("hidden".into());
        let key = app.items.iter().find(|i| i.assignment()).unwrap().key();
        app.insight.attachments.insert(key, vec!["approved".into()]);
        app.scanned.insert("prior".into());
        let _ = app.update(Msg::EdgeAi(false));
        assert!(!app.edge_ai.value());
        assert!(!app.scanned.contains("prior"));
        assert!(app.insight.revision > revision);
        assert!(app.insight.source_hash.is_some());
        let _ = app.insight(Action::Answers(request, Ok(("old".into(), vec![]))));
        assert!(app.insight.note.is_empty());
        assert_eq!(app.insight.attachments[&key], ["approved"]);
        assert_eq!(app.insight.ignored, ["hidden"]);
        let _ = app.update(Msg::EdgeAi(true));
        assert!(app.edge_ai.value());
    }

    #[test]
    fn scan_detail_only_opens_for_current_results_and_preserves_input() {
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
        assert!(app.insight.reviewing && app.overlaid());
        let _ = app.update(Msg::Escape);
        assert!(!app.popup.value());
        app.clear_popup();
        assert_eq!(app.insight.content.text().trim(), raw);
        let _ = app.insight(Action::Mode(Mode::Ask));
        assert_eq!(app.insight.question, "Mai học gì?");
        let _ = app.update(Msg::Frost(Overlay::Scan(old), None));
        assert!(!app.overlaid());
        let _ = app.insight(Action::Mode(Mode::Scan));
        let _ = app.insight(Action::Findings(
            app.insight.request,
            Ok(vec![first_row.clone()]),
        ));
        assert!(app.insight.reviewing && app.overlaid());
        let _ = app.insight(Action::Draft(Box::new(first_row)));
        assert!(
            !app.insight.reviewing
                && !app.overlaid()
                && app.frost.is_none()
                && app.editor.is_some()
        );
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
