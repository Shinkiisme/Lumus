use super::*;
use news::pdf;
use std::sync::{Arc, Weak};
#[path = "news_deadlines.rs"]
mod news_deadlines;
pub(super) use news_deadlines::{Hint, deadlines};

pub(crate) fn deadline_candidates(
    title: &str,
    body: &str,
    now: chrono::NaiveDateTime,
) -> Vec<(String, String, String)> {
    deadlines(title, body, now)
        .into_iter()
        .filter(|h| !h.expired)
        .map(|h| (h.date, h.time, h.quote))
        .collect()
}

#[derive(Default)]
struct NewsDraft {
    hints: Vec<Hint>,
    date: String,
    time: String,
    url: String,
    // The post's own title, kept so a later post about the same thing can be recognised.
    topic: String,
    details: bool,
    scan: Option<Arc<()>>,
    progress: Option<String>,
    touched: bool,
}
impl NewsDraft {
    fn refresh_hints(&mut self) {
        self.hints.sort_by_key(|h| h.expired);
        if !self.touched {
            if self.hints.iter().filter(|h| !h.expired).count() == 1 {
                self.select(0);
            } else {
                self.date.clear();
                self.time.clear();
            }
        }
    }

    fn select(&mut self, index: usize) {
        if let Some(h) = self.hints.get(index).filter(|h| !h.expired) {
            self.date.clone_from(&h.date);
            self.time.clone_from(&h.time);
        }
    }
}

use crate::alerts::{Flag::*, NONE, Preferences, window};
use agenda::PERSONAL;
#[cfg(not(lumus_mobile))]
use iced::widget::column;

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(super) struct Entry {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    inferred: Option<Inferred>,
    id: u64,
    title: String,
    course: String,
    due: String,
    note: String,
    done: bool,
    // The school news post the task was made from, and that post's title.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    source: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    topic: String,
}

#[derive(Default)]
pub(super) struct Editor {
    entry: Entry,
    #[cfg(not(lumus_mobile))]
    original: Entry,
    news: Option<NewsDraft>,
    error: Option<&'static str>,
    #[cfg(not(lumus_mobile))]
    invalid_title: bool,
    #[cfg(not(lumus_mobile))]
    invalid_due: bool,
    #[cfg(not(lumus_mobile))]
    confirm_discard: bool,
    deleting: bool,
}
#[cfg(not(lumus_mobile))]
impl Editor {
    fn dirty(&self) -> bool {
        self.entry != self.original || self.news.as_ref().is_some_and(|n| n.touched)
    }
}
#[derive(Clone, Debug)]
pub(super) enum Action {
    Pdf(Weak<()>, pdf::Update),
    New(bool),
    Edit(u64),
    Title(String),
    Course(String),
    Date(String),
    Time(String),
    Select(usize),
    Details,
    Note(String),
    Done,
    Save,
    Delete,
    Cancel,
    #[cfg(not(lumus_mobile))]
    Discard,
    #[cfg(not(lumus_mobile))]
    KeepEditing,
}
// Android edits the same tasks through plain calls.
#[cfg(lumus_mobile)]
#[path = "../../android/core/src/book/personal.rs"]
pub(crate) mod mobile;

// How a deadline is written: hh:mm dd/mm/yyyy.
const DUE: &str = "%H:%M %d/%m/%Y";
fn path() -> std::path::PathBuf {
    platform::data_dir().join("personal.json")
}
pub(crate) fn modified() -> Option<std::time::SystemTime> {
    fs::metadata(path()).and_then(|m| m.modified()).ok()
}
const ERROR: &str =
    "Không đọc hoặc lưu được việc cá nhân. Các việc đã lưu trước đó vẫn còn nguyên.";
pub(crate) fn lock() -> Result<fs::File> {
    let dir = platform::data_dir();
    fs::create_dir_all(&dir).map_err(|_| ERROR)?;
    let lock = fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("personal.lock"))
        .map_err(|_| ERROR)?;
    for attempt in 0..20 {
        if lock.try_lock().is_ok() {
            return Ok(lock);
        }
        if attempt + 1 < 20 {
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
    }
    Err(ERROR)
}
// Extracts the first HTTP(S) URL from mixed note text such as "<url> nộp trước 5h".
fn note_url(note: &str) -> String {
    note.split_whitespace()
        .find_map(|raw| {
            let mut token = raw.trim_end_matches(['.', ',', ';', ':', '!', '?', '"', '\'']);
            loop {
                let next = if let Some(rest) = token.strip_prefix('(') {
                    rest.strip_suffix(')').unwrap_or(rest)
                } else if let Some(rest) = token.strip_prefix('[') {
                    rest.strip_suffix(']').unwrap_or(rest)
                } else if let Some(rest) = token.strip_prefix('<') {
                    rest.strip_suffix('>').unwrap_or(rest)
                } else if let Some(rest) = token.strip_prefix('"') {
                    rest.strip_suffix('"').unwrap_or(rest)
                } else if let Some(rest) = token.strip_prefix('\'') {
                    rest.strip_suffix('\'').unwrap_or(rest)
                } else {
                    break;
                };
                token = next;
            }
            for (open, close) in [('(', ')'), ('[', ']'), ('<', '>')] {
                while token.ends_with(close)
                    && token.matches(close).count() > token.matches(open).count()
                {
                    token = &token[..token.len() - close.len_utf8()];
                }
            }
            token = token.trim_end_matches(['.', ',', ';', ':', '!', '?', '"', '\'']);
            agenda::browser_url(token)
        })
        .unwrap_or_default()
}
#[cfg(not(lumus_mobile))]
fn validate(title: &str, due: &str) -> Result<NaiveDateTime> {
    if title.trim().is_empty() {
        return Err("Nhập tên việc.");
    }
    exams::typed(due).ok_or_else(|| {
        if halves(due).1.is_empty() {
            "Nhập ngày đến hạn."
        } else {
            "Ngày hoặc giờ chưa hợp lệ. Nhập dd/mm/yyyy và hh:mm."
        }
    })
}

#[cfg(not(lumus_mobile))]
pub(super) fn append(title: &str, due: &str, studies: Studies) -> Result<()> {
    let due = validate(title, due)?;
    if due <= Local::now().naive_local() {
        return Err("Chọn giờ chưa qua.");
    }
    let _guard = lock().map_err(|_| "Đang bận, thử lưu lại.")?;
    if Studies::saved() != studies {
        return Err("Hồ sơ đã thay đổi.");
    }
    let mut entries = load()?;
    let mut entry = Entry::new(title, "", due);
    while entries.iter().any(|e| e.id == entry.id) {
        entry.id += 1;
    }
    entries.push(entry);
    save(&entries)
}

// The student's own tasks as list items.
#[cfg(lumus_mobile)]
pub(super) fn items() -> Result<Vec<Item>> {
    load()?.iter().map(|e| e.item().ok_or(ERROR)).collect()
}
pub(super) fn load() -> Result<Vec<Entry>> {
    match fs::read(path()) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| ERROR),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(_) => Err(ERROR),
    }
}
// The caller holds the lock and read the list just before.
pub(super) fn save(entries: &[Entry]) -> Result<()> {
    fs::create_dir_all(platform::data_dir()).map_err(|_| ERROR)?;
    let bytes = serde_json::to_vec(entries).map_err(|_| ERROR)?;
    reminders::save(&path(), &bytes).map_err(|_| ERROR)
}
impl Entry {
    pub(super) fn id(&self) -> u64 {
        self.id
    }
    pub(super) fn new(title: &str, course: &str, due: chrono::NaiveDateTime) -> Self {
        Self {
            id: Local::now().timestamp_micros() as u64,
            title: title.trim().into(),
            course: course.trim().into(),
            due: due.format(DUE).to_string(),
            ..Self::default()
        }
    }
    pub(super) fn set_due(&mut self, due: chrono::NaiveDateTime) {
        self.due = due.format(DUE).to_string();
        self.edited();
    }
    pub(super) fn set_done(&mut self, done: bool) {
        self.done = done;
    }
    pub(super) fn item(&self) -> Option<Item> {
        let page = if !self.source.is_empty() {
            self.source.clone()
        } else {
            note_url(&self.note)
        };
        let description = if page.is_empty() {
            self.note.clone()
        } else {
            self.note
                .trim()
                .strip_suffix(page.as_str())
                .unwrap_or(&self.note)
                .trim()
                .to_owned()
        };
        Some(Item {
            site: PERSONAL,
            team: false,
            id: self.id,
            title: self.title.clone(),
            course: self.course.clone(),
            due: exams::typed(&self.due)?,
            real: None,
            status: if self.done {
                Status::Submitted
            } else {
                Status::Open
            },
            description: description.into(),
            page,
            links: vec![],
        })
    }
}

#[cfg(not(lumus_mobile))]
fn msg(a: Action) -> Msg {
    Msg::Personal(a)
}
/// The time and the date of a deadline being typed; either may still be missing.
#[cfg(not(lumus_mobile))]
fn halves(due: &str) -> (&str, &str) {
    due.split_once(' ').unwrap_or((due, ""))
}
#[cfg(not(lumus_mobile))]
impl App {
    pub(super) fn draft_insight(
        &mut self,
        finding: &crate::intelligence::Finding,
        course: String,
    ) -> Task<Msg> {
        let date = NaiveDate::parse_from_str(&finding.date, "%Y-%m-%d")
            .map(|d| d.format("%d/%m/%Y").to_string())
            .unwrap_or_default();
        let focus = if date.is_empty() { 1 } else { 2 };
        let entry = Entry {
            title: finding.title.clone(),
            course,
            note: finding.quote.clone(),
            ..Default::default()
        };
        self.lift();
        self.editor = Some(Editor {
            original: entry.clone(),
            entry,
            news: Some(NewsDraft {
                date,
                time: finding.time.clone(),
                details: true,
                ..Default::default()
            }),
            ..Default::default()
        });
        widget::operation::focus(if focus == 1 { "news-date" } else { "news-time" })
    }
    pub(super) fn remind_news(
        &mut self,
        title: String,
        url: String,
        hints: Vec<Hint>,
    ) -> Task<Msg> {
        let mut draft = NewsDraft {
            hints,
            topic: title.clone(),
            url,
            ..Default::default()
        };
        draft.refresh_hints();
        // The article already names its deadline, so skip downloading and OCR of attachments.
        let scan = if self.preview || draft.url.is_empty() || !draft.hints.is_empty() {
            Task::none()
        } else {
            let id = Arc::new(());
            let task = pdf::start(
                draft.url.clone(),
                Arc::downgrade(&id),
                self.now,
                pdf::Audience {
                    program: self.studies.program,
                    year: self.news.year,
                },
            );
            draft.scan = Some(id);
            draft.progress = Some("Đang kiểm tra tệp đính kèm…".to_owned());
            task
        };
        let focus = if draft.date.is_empty() {
            "news-date"
        } else {
            "news-time"
        };
        let entry = Entry {
            title,
            ..Default::default()
        };
        self.lift();
        self.editor = Some(Editor {
            original: entry.clone(),
            entry,
            news: Some(draft),
            ..Default::default()
        });
        Task::batch([widget::operation::focus(focus), scan])
    }
    // The form floats over the page like the other dialogs.
    fn lift(&mut self) {
        self.suggestion = None;
        self.frame = Instant::now();
        self.popup = appear(self.frame, FADE, Easing::EaseOutCubic);
    }
    // Open tasks made from school news: id, title, due, post link and post title. Tasks saved
    // before the link had its own field keep it at the end of the note.
    pub(super) fn tasks_from_news(&self) -> Vec<(u64, &str, &str, &str, &str)> {
        if self.personal_error {
            return vec![];
        }
        self.personal
            .iter()
            .filter(|e| !e.done && e.inferred.is_none())
            .filter_map(|e| {
                let link = if e.source.is_empty() {
                    e.note
                        .split_whitespace()
                        .rfind(|w| w.starts_with("https://"))?
                } else {
                    e.source.as_str()
                };
                Some((
                    e.id,
                    e.title.as_str(),
                    e.due.as_str(),
                    link,
                    e.topic.as_str(),
                ))
            })
            .collect()
    }
    // Moves a task's deadline and saves the list; false when it could not be saved.
    pub(super) fn move_due(&mut self, id: u64, due: &str) -> bool {
        self.update_task(id, |e| due.clone_into(&mut e.due))
    }
    pub(super) fn finish_task(&mut self, id: u64, done: bool) -> bool {
        self.update_task(id, |e| e.done = done)
    }
    fn update_task(&mut self, id: u64, edit: impl FnOnce(&mut Entry)) -> bool {
        if self.preview {
            let Some(e) = self.personal.iter_mut().find(|e| e.id == id) else {
                return false;
            };
            edit(e);
            self.personal_items();
            return true;
        }
        if self.personal_error {
            return false;
        }
        let Ok(_guard) = lock() else {
            return false;
        };
        let Ok(mut entries) = load() else {
            return false;
        };
        let Some(e) = entries.iter_mut().find(|e| e.id == id) else {
            return false;
        };
        edit(e);
        if fs::create_dir_all(platform::data_dir()).is_err()
            || reminders::save(&path(), &serde_json::to_vec(&entries).unwrap()).is_err()
        {
            return false;
        }
        self.personal = entries;
        self.personal_mtime = modified();
        self.personal_items();
        true
    }
    pub(super) fn personal_items(&mut self) {
        self.items.retain(|i| i.site != PERSONAL);
        self.items.extend(
            self.personal
                .iter()
                .filter_map(Entry::item)
                .filter(|i| today::keep(i, self.now)),
        );
        self.items.sort_by_key(Item::cursor);
    }
    pub(super) fn personal_action(&mut self, a: Action) -> Task<Msg> {
        use Action::*;
        match a {
            New(today) => {
                let day = self
                    .day
                    .or(today.then_some(self.now.date()))
                    .map(|d| d.max(self.now.date()).format("%d/%m/%Y").to_string());
                // Most work is due at the end of a day; which day is the student's to say.
                let due = format!("23:59 {}", day.unwrap_or_default());
                let entry = Entry {
                    due,
                    ..Entry::default()
                };
                self.lift();
                self.editor = Some(Editor {
                    original: entry.clone(),
                    entry,
                    ..Editor::default()
                });
                return widget::operation::focus("personal-title");
            }
            Edit(id) => {
                if let Some(entry) = self.personal.iter().find(|e| e.id == id).cloned() {
                    self.clear_popup();
                    self.lift();
                    self.editor = Some(Editor {
                        original: entry.clone(),
                        entry,
                        ..Editor::default()
                    });
                    return widget::operation::focus("personal-title");
                }
                return Task::none();
            }
            Cancel => {
                if let Some(form) = &mut self.editor
                    && form.dirty()
                    && !form.confirm_discard
                {
                    form.confirm_discard = true;
                    return Task::none();
                }
                self.editor = None;
                return Task::none();
            }
            Discard => {
                self.editor = None;
                return Task::none();
            }
            KeepEditing => {
                if let Some(form) = &mut self.editor {
                    form.confirm_discard = false;
                }
                return Task::none();
            }
            _ => {}
        }
        let Some(form) = &mut self.editor else {
            return Task::none();
        };
        if let Pdf(id, update) = a {
            if let Some(n) = &mut form.news
                && n.scan
                    .as_ref()
                    .is_some_and(|s| id.ptr_eq(&Arc::downgrade(s)))
            {
                match update {
                    pdf::Update::Progress(s) => n.progress = Some(s),
                    pdf::Update::Finished(hints, notice) => {
                        n.scan = None;
                        n.progress = notice.map(str::to_owned);
                        for h in hints {
                            news_deadlines::merge(&mut n.hints, h);
                        }
                        n.refresh_hints();
                    }
                }
            }
            return Task::none();
        }
        form.confirm_discard = false;
        form.error = None;
        form.invalid_title = false;
        form.invalid_due = false;
        let e = &mut form.entry;
        let mut focus_time = false;
        if let Some(n) = &mut form.news {
            n.touched |= matches!(a, Date(_) | Time(_) | Select(_));
            match &a {
                Date(s) => {
                    n.date = exams::lay_out(s, exams::DATE);
                    return Task::none();
                }
                Time(s) => {
                    n.time = exams::lay_out(s, exams::TIME);
                    return Task::none();
                }
                Details => n.details = !n.details,
                Select(i) => {
                    n.select(*i);
                    focus_time = true;
                }
                Save => {
                    e.due = format!("{} {}", n.time, n.date);
                    if n.date.is_empty() {
                        form.error = Some("Chọn hoặc nhập ngày đến hạn theo dd/mm/yyyy.");
                        form.invalid_due = true;
                        return Task::none();
                    }
                    if n.time.is_empty() {
                        form.error = Some("Nhập giờ đến hạn theo dạng hh:mm.");
                        form.invalid_due = true;
                        return Task::none();
                    }
                }
                _ => {}
            }
        }
        if focus_time {
            return widget::operation::focus("news-time");
        }
        if !matches!(a, Delete) {
            form.deleting = false;
        }
        match a {
            Title(s) => e.title = s,
            Course(s) => e.course = s,
            Note(s) => e.note = s,
            Date(s) => {
                let (time, _) = halves(&e.due);
                e.due = format!("{time} {}", exams::lay_out(&s, exams::DATE));
            }
            Time(s) => {
                let (_, date) = halves(&e.due);
                e.due = format!("{} {date}", exams::lay_out(&s, exams::TIME));
            }
            Done => e.done = !e.done,
            Delete if !form.deleting => form.deleting = true,
            Delete | Save => {
                if !self.preview && self.personal_error {
                    form.error = Some(ERROR);
                    return Task::none();
                }
                let mut saved = None;
                if matches!(a, Save) {
                    if let Err(error) = validate(&e.title, &e.due) {
                        form.error = Some(error);
                        form.invalid_title = e.title.trim().is_empty();
                        form.invalid_due = !form.invalid_title;
                        return Task::none();
                    }
                    e.title = e.title.trim().to_owned();
                    if e.id == 0 {
                        e.id = Local::now().timestamp_micros() as u64;
                    }
                    let mut entry = e.clone();
                    if let Some(n) = &form.news
                        && !n.url.is_empty()
                    {
                        entry.source.clone_from(&n.url);
                        entry.topic.clone_from(&n.topic);
                        entry.note = if entry.note.trim().is_empty() {
                            n.url.clone()
                        } else {
                            format!("{} {}", entry.note.trim(), n.url)
                        };
                    }
                    entry.edited();
                    saved = Some(entry);
                }
                let id = e.id;
                let entries = if self.preview {
                    let mut entries = self.personal.clone();
                    entries.retain(|x| x.id != id);
                    if let Some(entry) = saved {
                        entries.push(entry);
                    }
                    entries
                } else {
                    let Ok(_guard) = lock() else {
                        form.error = Some(ERROR);
                        return Task::none();
                    };
                    let Ok(mut entries) = load() else {
                        form.error = Some(ERROR);
                        return Task::none();
                    };
                    entries.retain(|x| x.id != id);
                    if let Some(entry) = saved {
                        entries.push(entry);
                    }
                    if matches!(a, Delete) && mark_removed(id).is_err() {
                        form.error = Some(ERROR);
                        return Task::none();
                    }
                    if fs::create_dir_all(platform::data_dir()).is_err()
                        || reminders::save(&path(), &serde_json::to_vec(&entries).unwrap()).is_err()
                    {
                        form.error = Some(ERROR);
                        return Task::none();
                    }
                    entries
                };
                if matches!(a, Delete)
                    && let Some(info) = form.original.report(&self.notice_cards)
                {
                    self.reports.after = Some((self.page, self.section, info));
                }
                self.personal = entries;
                self.personal_mtime = modified();
                self.editor = None;
                self.personal_items();
                return self.check_page();
            }
            _ => {}
        }
        Task::none()
    }
    pub(super) fn personal_view<'a>(&self, p: Colors, form: &'a Editor) -> El<'a> {
        use Action::*;
        let e = &form.entry;
        let mut grid = None;
        let mut field = |id: &'static str,
                         name: &'static str,
                         hint: &'static str,
                         value: &'a str,
                         invalid: bool,
                         layout: Option<exams::Layout>,
                         action: fn(String) -> Action| {
            let input = text_input(hint, value)
                .id(id)
                .size(15)
                .padding([10, 12])
                .on_submit(msg(Save))
                .style(p.input_style(invalid));
            let on_input = move |s| msg(action(s));
            column![
                label(name, 14, p.ink).font(BOLD),
                match layout {
                    Some(exams::DATE) => {
                        let (pick, calendar) =
                            self.date_picker(p, DateField::Personal, value, exams::DATE, |day| {
                                msg(Date(day.format("%d/%m/%Y").to_string()))
                            });
                        grid = calendar;
                        row![date_input(input, value, exams::DATE, on_input), pick]
                            .spacing(4)
                            .align_y(Center)
                            .into()
                    }
                    Some(layout) => date_input(input, value, layout, on_input),
                    None => {
                        // Đóm stands beside the name, whose letters are about this wide.
                        let beside = 7. * name.chars().count() as f32 + 18.;
                        controls::field(input.on_input(on_input), value, 0., beside)
                    }
                }
            ]
            .spacing(6)
            .width(Fill)
        };
        let head = row![
            label(
                if form.news.as_ref().is_some_and(|n| !n.url.is_empty()) {
                    "Nhắc tôi về tin này"
                } else if e.id == 0 {
                    "Thêm việc cá nhân"
                } else {
                    "Việc cá nhân"
                },
                22,
                p.ink
            )
            .font(BOLD),
            gap(),
            form.news
                .as_ref()
                .filter(|n| !n.url.is_empty())
                .map(|n| p.text_action(
                    row![label("Xem tin gốc", 14, p.blue), icon("open", 14, p.blue)]
                        .spacing(6)
                        .align_y(Center),
                    Msg::Open(n.url.clone())
                )),
            p.tip(p.square("close", msg(Cancel)), "Đóng (Esc)")
        ]
        .align_y(Center)
        .spacing(8);
        let title = field(
            "personal-title",
            "Tên việc",
            "Ví dụ: Nộp báo cáo nhóm",
            &e.title,
            form.invalid_title,
            None,
            Title,
        );
        let course = field(
            "personal-course",
            "Môn học",
            "Không bắt buộc",
            &e.course,
            false,
            None,
            Course,
        );
        let note = field(
            "personal-note",
            "Ghi chú hoặc liên kết",
            "Không bắt buộc",
            &e.note,
            false,
            None,
            Note,
        );
        let fields = if let Some(n) = &form.news {
            let mut fields = column![title].spacing(if n.hints.len() > 1 { 9 } else { 14 });
            if let Some(status) = &n.progress {
                fields = fields.push(
                    row![icon("clock", 14, p.muted), label(status, 13, p.muted)]
                        .align_y(Center)
                        .spacing(7),
                );
            }
            let source = |h: &Hint| {
                h.source.as_ref().map(|(name, link)| {
                    intelligence_ui::flush(
                        p.text_action(
                            row![label(name.clone(), 13, p.blue), icon("open", 13, p.blue)]
                                .align_y(Center)
                                .spacing(6),
                            Msg::Open(link.clone()),
                        )
                        .padding([3, 10]),
                    )
                })
            };
            if n.hints.len() > 1 || n.hints.first().is_some_and(|h| h.expired) {
                let mut choices = column![].spacing(4);
                for (i, h) in n.hints.iter().enumerate() {
                    if i == 0 || h.expired != n.hints[i - 1].expired {
                        let heading = if h.expired {
                            label("Đã hết hạn", 14, p.muted)
                        } else {
                            label("Chọn hạn trong tin", 14, p.ink)
                        };
                        choices = choices.push(heading.font(BOLD));
                    }
                    let selected =
                        !h.expired && n.date == h.date && (h.time.is_empty() || n.time == h.time);
                    let ink = if h.expired { p.muted } else { p.ink };
                    let at = column![
                        label(&h.date, 13, if selected { p.blue } else { ink }).font(BOLD),
                        (!h.time.is_empty()).then(|| label(&h.time, 12, p.muted))
                    ]
                    .width(84);
                    let content = row![
                        at,
                        label(&h.quote, 13, ink).width(Fill),
                        selected.then(|| icon("tick", 15, p.blue))
                    ]
                    .align_y(Center)
                    .spacing(6);
                    let choose: El<'_> = if h.expired {
                        container(content).padding([6, 10]).width(Fill).into()
                    } else {
                        p.btn(
                            content,
                            msg(Select(i)),
                            if selected { p.next } else { p.sky },
                        )
                        .padding([6, 10])
                        .width(Fill)
                        .into()
                    };
                    let page = h.source.as_ref().map(|(name, link)| {
                        // "CCCD, trang 1" shows as "Trang 1".
                        let tail = name.rsplit(", ").next().unwrap_or("PDF");
                        let mut chars = tail.chars();
                        let title = chars
                            .next()
                            .map(|c| c.to_uppercase().chain(chars).collect::<String>())
                            .unwrap_or_default();
                        let open = p.text_action(
                            row![label(title, 12, p.blue), icon("open", 13, p.blue)]
                                .align_y(Center)
                                .spacing(4),
                            Msg::Open(link.clone()),
                        );
                        let caption = container(label(name.clone(), 12, p.ink))
                            .padding([4, 8])
                            .style(move |_| p.surface(8));
                        widget::tooltip(open, caption, widget::tooltip::Position::Top).padding(0)
                    });
                    choices = choices.push(row![choose, page].align_y(Center));
                }
                fields = fields.push(choices);
            }
            fields = fields.push(
                row![
                    field(
                        "news-date",
                        "Ngày đến hạn",
                        "dd/mm/yyyy",
                        &n.date,
                        form.invalid_due && n.date.is_empty(),
                        Some(exams::DATE),
                        Date
                    ),
                    field(
                        "news-time",
                        "Giờ đến hạn",
                        "hh:mm",
                        &n.time,
                        form.invalid_due && !n.date.is_empty(),
                        Some(exams::TIME),
                        Time
                    )
                ]
                .spacing(14),
            );
            fields = fields.extend(grid);
            if let [h] = n.hints.as_slice()
                && !h.expired
            {
                fields = fields.push(label(format!("“{}”", h.quote), 14, p.muted));
                if let Some(button) = source(h) {
                    fields = fields.push(button);
                }
            } else if n.hints.is_empty() && n.scan.is_none() {
                fields = fields.push(label(
                    "Chưa tìm thấy hạn rõ ràng. Bạn nhập ngày và giờ ở trên.",
                    13,
                    p.muted,
                ));
            }
            if !n.date.is_empty()
                && n.time.is_empty()
                && n.hints
                    .iter()
                    .any(|h| !h.expired && h.date == n.date && h.time.is_empty())
            {
                fields = fields.push(label(
                    "Chưa xác định được giờ. Bạn nhập thêm giờ đến hạn.",
                    13,
                    p.blue,
                ));
            }
            fields = fields.push(intelligence_ui::flush(p.text_action(
                label(
                    if n.details {
                        "Ẩn chi tiết"
                    } else {
                        "Thêm chi tiết"
                    },
                    14,
                    p.blue,
                ),
                msg(Details),
            )));
            if n.details {
                fields = fields.push(course).push(note);
            }
            fields
        } else {
            let (time, date) = halves(&e.due);
            column![
                title,
                row![
                    course,
                    container(field(
                        "personal-date",
                        "Ngày đến hạn",
                        "dd/mm/yyyy",
                        date,
                        form.invalid_due,
                        Some(exams::DATE),
                        Date
                    ))
                    .width(164),
                    container(field(
                        "personal-time",
                        "Giờ",
                        "hh:mm",
                        time,
                        form.invalid_due && !date.is_empty(),
                        Some(exams::TIME),
                        Time
                    ))
                    .width(80)
                ]
                .spacing(12),
                grid,
                note
            ]
            .spacing(14)
        };
        let content = column![
            head,
            fields,
            form.original
                .report(&self.notice_cards)
                .map(|info| self.reports.view(p, info)),
            (e.id != 0).then(|| p.text_action(
                row![
                    icon(
                        if e.done { "done" } else { "clock" },
                        16,
                        if e.done { p.blue } else { p.muted }
                    ),
                    label(
                        if e.done {
                            "Đã hoàn thành (bấm để hoàn tác)"
                        } else {
                            "Đánh dấu hoàn thành"
                        },
                        14,
                        p.ink
                    )
                ]
                .align_y(Center)
                .spacing(8),
                msg(Done)
            )),
            row![
                icon("bell", 15, p.muted),
                label(
                    if self.sample_note() {
                        "Dữ liệu mẫu. Không lưu khi thoát"
                    } else {
                        "Lưu trên máy này, dùng mốc nhắc của Deadline"
                    },
                    13,
                    p.muted
                )
            ]
            .align_y(Center)
            .spacing(8),
            form.error.map(|s| label(s, 14, p.danger)),
        ]
        .spacing(if self.height < 540. || form.news.is_some() {
            10
        } else {
            18
        });
        // Keep the actions visible while the date grid and the other fields scroll.
        let mut content = column![
            container(vertical_scroll(p, content)).max_height((self.height - 128.).max(200.))
        ]
        .spacing(10);
        if form.confirm_discard {
            content = content.push(
                container(
                    row![
                        label("Bỏ các thay đổi chưa lưu?", 14, p.ink).width(Fill),
                        p.text_action(label("Tiếp tục sửa", 14, p.blue), msg(KeepEditing)),
                        p.danger_btn(label("Bỏ thay đổi", 14, p.danger), msg(Discard))
                    ]
                    .align_y(Center)
                    .spacing(10),
                )
                .padding([8, 12])
                .width(Fill)
                .style(move |_| p.surface(10)),
            );
        } else {
            let delete: Option<El<'_>> = (e.id != 0).then(|| {
                if form.deleting {
                    p.danger_btn(label("Xác nhận xoá", 14, p.danger), msg(Delete))
                        .into()
                } else {
                    p.text_action(label("Xoá", 14, p.danger), msg(Delete))
                        .into()
                }
            });
            content = content.push(
                row![
                    delete,
                    gap(),
                    p.text_action(label("Huỷ", 14, p.muted), msg(Cancel)),
                    submission_ui::primary(
                        p,
                        if e.id == 0 {
                            "Thêm việc"
                        } else {
                            "Lưu thay đổi"
                        },
                        msg(Save)
                    )
                ]
                .align_y(Center)
                .spacing(10),
            );
        }
        container(content.padding(padding::right(10)))
            .width(Fill)
            .padding(if self.height < 540. { 18 } else { 24 })
            .style(move |_| panel(p.raised_panel(), 16).border(p.panel_edge(16)))
            .into()
    }
}

pub(crate) fn alerts(p: &Preferences, quiet: bool, pending: &mut reminders::Pending) -> Result<()> {
    if !p.allows(Deadline, DueTask) {
        return Ok(());
    }
    let history = platform::data_dir().join("personal-alerts.json");
    let mut sent: std::collections::BTreeMap<u64, (i64, i64)> = fs::read(&history)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    let entries = load()?;
    remind(
        &entries,
        &mut sent,
        p,
        quiet,
        Local::now().naive_local(),
        pending,
    );
    pending.store(history, &sent)
}

fn remind(
    entries: &[Entry],
    sent: &mut std::collections::BTreeMap<u64, (i64, i64)>,
    p: &Preferences,
    quiet: bool,
    now: chrono::NaiveDateTime,
    pending: &mut reminders::Pending,
) {
    sent.retain(|id, _| entries.iter().any(|e| e.id == *id));
    for item in entries.iter().filter_map(Entry::item) {
        let left = (item.due - now).num_seconds();
        if left <= 0 || item.status == Status::Submitted {
            sent.remove(&item.id);
            continue;
        }
        let due = item.due.and_utc().timestamp();
        let mark = window(left, &p.task_hours);
        if mark
            < sent
                .get(&item.id)
                .filter(|(d, _)| *d == due)
                .map_or(NONE, |(_, m)| *m)
        {
            // Not recorded, so the first pass after quiet hours sends it.
            if p.holds(quiet, now, item.due, 3600) {
                continue;
            }
            pending.queue(
                (
                    Local::now().timestamp(),
                    "Sắp đến hạn".into(),
                    format!(
                        "{}\n{} · {}",
                        item.title,
                        if item.course.is_empty() {
                            "Cá nhân"
                        } else {
                            &item.course
                        },
                        item.due.format("%H:%M %d/%m")
                    ),
                    format!("personal-{}", item.id),
                    item.description,
                ),
                quiet && !(p.has(Urgent) && left <= 3600),
            );
        }
        sent.insert(item.id, (due, mark));
    }
}

#[cfg(not(lumus_mobile))]
#[test]
fn a_task_reminder_held_by_quiet_hours_pops_up_after_them() {
    let entries = [Entry {
        id: 1,
        title: "Học phí".into(),
        due: "23:59 22/12/2026".into(),
        ..Default::default()
    }];
    let at = |d: u32, h: u32| {
        chrono::NaiveDate::from_ymd_opt(2026, 12, d)
            .unwrap()
            .and_hms_opt(h, 59, 0)
            .unwrap()
    };
    let mut p = Preferences::default();
    p.flags.insert(Quiet);
    let mut sent = Default::default();
    let mut pending = reminders::Pending::default();
    remind(&entries, &mut sent, &p, true, at(21, 23), &mut pending);
    assert_eq!(pending.counts(), (0, 0));
    remind(&entries, &mut sent, &p, false, at(22, 7), &mut pending);
    assert_eq!(pending.counts(), (1, 0));
}

#[cfg(not(lumus_mobile))]
#[test]
fn tasks_from_news_keep_their_post_and_can_be_moved() {
    let mut app = App::new(true).0;
    app.personal = vec![
        Entry {
            id: 1,
            title: "Học phí".into(),
            due: "17:00 18/12/2099".into(),
            note: "Nhớ mang thẻ https://hcmus.edu.vn/tin/".into(),
            ..Default::default()
        },
        Entry {
            id: 2,
            title: "Tự đặt".into(),
            due: "17:00 18/12/2099".into(),
            ..Default::default()
        },
    ];
    let tasks = app.tasks_from_news();
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].3, "https://hcmus.edu.vn/tin/");
    assert!(app.move_due(1, "17:00 23/12/2099"));
    assert_eq!(app.personal[0].due, "17:00 23/12/2099");
    assert!(!app.move_due(9, "17:00 23/12/2099"));
}

#[cfg(not(lumus_mobile))]
#[test]
fn overdue_personal_task_can_be_saved_and_keeps_past_due() {
    use Action::*;
    let mut app = App::new(true).0;
    let _ = app.personal_action(New(true));
    let _ = app.personal_action(Title("Ôn tập cũ".into()));
    let _ = app.personal_action(Time("0900".into()));
    let _ = app.personal_action(Date("01012020".into()));
    let _ = app.personal_action(Save);
    assert!(app.editor.is_none());
    assert_eq!(app.personal.len(), 1);
    assert_eq!(app.personal[0].title, "Ôn tập cũ");
    assert_eq!(app.personal[0].due, "09:00 01/01/2020");
}

#[cfg(not(lumus_mobile))]
#[test]
fn preview_personal_items_survive_reload_and_never_become_assignments() {
    use Action::*;
    let mut app = App::new(true).0;
    let run = |a: &mut App, v| {
        let _ = a.update(msg(v));
    };
    run(&mut app, New(true));
    assert_eq!(
        app.editor.as_ref().unwrap().entry.due,
        app.now.format("23:59 %d/%m/%Y").to_string()
    );
    run(&mut app, Cancel);
    // Outside today's list the day is left to the student, and is asked for on save.
    run(&mut app, New(false));
    assert_eq!(app.editor.as_ref().unwrap().entry.due, "23:59 ");
    run(&mut app, Title("Lab".into()));
    run(&mut app, Save);
    let form = app.editor.as_ref().unwrap();
    assert_eq!(form.error, Some("Nhập ngày đến hạn."));
    run(&mut app, Date("12".into()));
    run(&mut app, Save);
    assert!(app.personal.is_empty());
    run(&mut app, Date("14122026".into()));
    run(&mut app, Time("1945".into()));
    run(&mut app, Save);
    app.personal_items();
    let item = app.items.iter().find(|i| i.site == PERSONAL).unwrap();
    let id = item.id;
    assert!(!item.assignment());
    assert!(
        !agenda::unpack(&agenda::pack(app.now, &app.items))
            .unwrap()
            .1
            .iter()
            .any(|i| i.site == PERSONAL)
    );
    run(&mut app, Edit(id));
    run(&mut app, Done);
    run(&mut app, Save);
    assert!(app.personal[0].done);
    run(&mut app, Edit(id));
    run(&mut app, Delete);
    assert_eq!(app.personal.len(), 1);
    run(&mut app, Delete);
    assert!(app.personal.is_empty());
}

#[cfg(not(lumus_mobile))]
#[test]
fn news_requires_time_and_saves_the_link_only_after_confirmation() {
    use Action::*;
    let mut app = App::new(true).0;
    let url = "https://hcmus.edu.vn/tin/";
    let hints = deadlines("", "Hạn nộp ngày 25/12/2026", app.now);
    let _ = app.remind_news("Học phí".into(), url.into(), hints);
    let draft = app.editor.as_ref().unwrap().news.as_ref().unwrap();
    assert_eq!(draft.date, "25/12/2026");
    assert!(draft.time.is_empty());
    let _ = app.personal_action(Save);
    assert!(app.personal.is_empty());
    let _ = app.personal_action(Time("1630".into()));
    let _ = app.personal_action(Save);
    assert_eq!(app.personal[0].due, "16:30 25/12/2026");
    assert_eq!(app.personal[0].note, url);
    let hints = deadlines(
        "",
        "Hạn nộp 22/12/2026. Hạn bổ sung đến 17h ngày 24/12/2026.",
        app.now,
    );
    let _ = app.remind_news("Hồ sơ".into(), url.into(), hints);
    assert!(
        app.editor
            .as_ref()
            .unwrap()
            .news
            .as_ref()
            .unwrap()
            .date
            .is_empty()
    );
    let _ = app.personal_action(Select(1));
    let _ = app.personal_action(Save);
    assert_eq!(app.personal[1].due, "17:00 24/12/2026");
}

#[cfg(not(lumus_mobile))]
#[test]
fn pdf_results_belong_to_the_open_draft_and_preserve_manual_input() {
    use Action::*;
    let mut app = App::new(true).0;
    let open = |app: &mut App| {
        let _ = app.remind_news("PDF".into(), String::new(), vec![]);
        let draft = app.editor.as_mut().unwrap().news.as_mut().unwrap();
        let id = draft.scan.insert(Arc::new(()));
        Arc::downgrade(id)
    };
    let old = open(&mut app);
    let _ = app.personal_action(Cancel);
    assert!(old.upgrade().is_none());
    let current = open(&mut app);
    let found = deadlines("Hạn nộp ngày 21/12/2026", "", app.now);
    let _ = app.personal_action(Pdf(old, pdf::Update::Finished(found.clone(), None)));
    assert!(
        app.editor
            .as_ref()
            .unwrap()
            .news
            .as_ref()
            .unwrap()
            .hints
            .is_empty()
    );
    let _ = app.personal_action(Date("24122026".into()));
    let _ = app.personal_action(Time("0930".into()));
    let _ = app.personal_action(Pdf(
        current,
        pdf::Update::Finished([found.clone(), found].concat(), None),
    ));
    let draft = app.editor.as_ref().unwrap().news.as_ref().unwrap();
    assert_eq!(draft.hints.len(), 1);
    assert_eq!(draft.time, "09:30");
    assert_eq!(draft.date, "24/12/2026");
}

#[test]
fn expired_hints_are_visible_but_never_selected() {
    let now = exams::typed("14:00 15/12/2026").unwrap();
    let mut draft = NewsDraft {
        hints: deadlines(
            "",
            "Tra cứu học phí đến ngày 06/11/2026. Đóng học phí đến ngày 10/12/2026.",
            now,
        ),
        ..Default::default()
    };
    draft.refresh_hints();
    assert_eq!(draft.hints.len(), 2);
    assert!(draft.date.is_empty());
    draft
        .hints
        .extend(deadlines("", "Hạn nộp 17h ngày 20/12/2026", now));
    draft.refresh_hints();
    assert!(!draft.hints[0].expired);
    draft.select(1);
    assert_eq!(draft.date, "20/12/2026");
    assert_eq!(draft.time, "17:00");
}

pub(super) fn google_update(
    id: u64,
    title: &str,
    end: &str,
    deleted: bool,
    done: bool,
) -> Result<()> {
    #[cfg(lumus_mobile)]
    let _adjust = adjust::mobile::lock()?;
    let _guard = lock()?;
    let mut entries = load()?;
    if entries.iter().any(|e| e.id == id && !e.exportable()) {
        return Err(ERROR);
    }
    if deleted {
        entries.retain(|e| e.id != id);
    } else {
        let due = end
            .parse::<NaiveDateTime>()
            .map_err(|_| ERROR)?
            .format("%H:%M %d/%m/%Y")
            .to_string();
        let title = title.strip_prefix("Việc: ").unwrap_or(title).trim();
        if title.is_empty() {
            return Err(ERROR);
        }
        if let Some(e) = entries.iter_mut().find(|e| e.id == id) {
            e.done = done;
            e.edited();
            e.title = title.into();
            e.due = due;
        } else {
            entries.push(Entry {
                id,
                title: title.into(),
                done,
                due,
                ..Default::default()
            });
        }
    }
    reminders::save(&path(), &serde_json::to_vec(&entries).map_err(|_| ERROR)?)
}

fn removal(id: u64) -> std::path::PathBuf {
    platform::data_dir()
        .join("removed-tasks")
        .join(id.to_string())
}
pub(super) fn set_removed(id: u64, gone: bool) -> Result<()> {
    if gone {
        mark_removed(id)
    } else if removed(id)? {
        fs::remove_file(removal(id)).map_err(|_| ERROR)
    } else {
        Ok(())
    }
}
fn mark_removed(id: u64) -> Result<()> {
    let file = removal(id);
    fs::create_dir_all(file.parent().unwrap()).map_err(|_| ERROR)?;
    reminders::save(&file, b"removed")
}
pub(super) fn removed(id: u64) -> Result<bool> {
    removal(id).try_exists().map_err(|_| ERROR)
}

#[test]
fn note_url_extracts_first_valid_link_from_mixed_note() {
    assert_eq!(
        note_url("https://forms.gle/abc nộp trước 5h"),
        "https://forms.gle/abc"
    );
    assert_eq!(
        note_url("Nộp tại https://forms.gle/abc"),
        "https://forms.gle/abc"
    );
    assert_eq!(
        note_url("Xem (https://en.wikipedia.org/wiki/Foo_(bar)), gấp!"),
        "https://en.wikipedia.org/wiki/Foo_(bar)"
    );
    assert_eq!(note_url("chỉ là ghi chú thường"), "");
}

#[test]
fn recovered_inference_keeps_id() {
    let mut entries = vec![];
    let mut draft = Inference {
        group: "g",
        version: "v1",
        title: "Bài",
        source: "https://fit.hcmus.edu.vn/p/1",
        expected: None,
        due: "17:00 05/01/2099",
    };
    let id = draft.apply(&mut entries).unwrap();
    let mut entries: Vec<Entry> =
        serde_json::from_slice(&serde_json::to_vec(&entries).unwrap()).unwrap();
    assert_eq!(draft.apply(&mut entries), Ok(id));
    assert_eq!(entries.len(), 1);
    assert!(entries[0].exportable());
    entries[0].inferred.as_mut().unwrap().confirmed = false;
    assert!(!entries[0].exportable());
    draft.expected = Some(draft.due);
    draft.due = "19:00 05/01/2099";
    draft.version = "v2";
    assert_eq!(draft.apply(&mut entries), Ok(id));
    assert_eq!(entries[0].due, draft.due);
    entries[0].due = "20:00 05/01/2099".into();
    assert!(draft.apply(&mut entries).is_err());
    assert!(Entry::default().exportable());
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct Inferred {
    group: String,
    version: String,
    confirmed: bool,
    edited: bool,
}
impl Entry {
    #[cfg(not(lumus_mobile))]
    fn report(&self, cards: &[reminders::grouping::Card]) -> Option<ResultInfo> {
        let inferred = self.inferred.as_ref()?;
        if let Some(c) = cards.iter().find(|c| c.group == inferred.group)
            && let Some(n) = c.members.first()
        {
            return Some(ResultInfo::card(n, c, false));
        }
        Some(
            ResultInfo::new(
                Place::Deadline,
                &inferred.group,
                "đề xuất",
                format!("{}\n{}", self.title, self.due),
            )
            .public(&self.source),
        )
    }
    fn edited(&mut self) {
        if let Some(i) = &mut self.inferred {
            i.edited = true;
        }
    }
    fn exportable(&self) -> bool {
        self.inferred.as_ref().is_none_or(|i| i.confirmed)
    }
}
pub(super) fn calendar_items() -> Result<Vec<Item>> {
    load()?
        .iter()
        .filter(|e| e.exportable())
        .map(|e| e.item().ok_or(ERROR))
        .collect()
}

pub(crate) struct Inference<'a> {
    pub group: &'a str,
    pub version: &'a str,
    pub title: &'a str,
    pub source: &'a str,
    pub expected: Option<&'a str>,
    pub due: &'a str,
}

const STALE: &str = "Việc này đã thay đổi. Hãy kiểm tra lại hạn.";
impl Inference<'_> {
    fn apply(&self, entries: &mut Vec<Entry>) -> Result<u64> {
        if exams::typed(self.due).is_none_or(|d| d <= Local::now().naive_local())
            || self.title.trim().is_empty()
            || self.group.is_empty()
        {
            return Err("Nhập hạn trong tương lai theo hh:mm dd/mm/yyyy.");
        }
        if let Some(e) = entries
            .iter_mut()
            .find(|e| e.inferred.as_ref().is_some_and(|i| i.group == self.group))
        {
            let meta = e.inferred.as_mut().unwrap();
            if e.done || meta.edited {
                return Err(STALE);
            }
            if !(meta.version == self.version && e.due == self.due)
                && self.expected != Some(e.due.as_str())
            {
                return Err(STALE);
            }
            meta.confirmed = true;
            meta.version = self.version.into();
            e.due = self.due.into();
            return Ok(e.id);
        }
        if self.expected.is_some()
            || entries.iter().any(|e| {
                !self.source.is_empty()
                    && (e.source == self.source
                        || e.note.split_whitespace().any(|s| s == self.source))
                    || (e.due == self.due && normalize(&e.title) == normalize(self.title))
            })
        {
            return Err(STALE);
        }
        let mut id = Local::now().timestamp_micros() as u64;
        while entries.iter().any(|e| e.id == id) {
            id += 1;
        }
        entries.push(Entry {
            id,
            title: self.title.into(),
            source: self.source.into(),
            topic: self.title.into(),
            due: self.due.into(),
            inferred: Some(Inferred {
                group: self.group.into(),
                version: self.version.into(),
                confirmed: true,
                edited: false,
            }),
            ..Default::default()
        });
        Ok(id)
    }
    pub(crate) fn save(&self) -> Result<u64> {
        change_inferred(|entries| self.apply(entries))
    }
}

fn change_inferred<T>(f: impl FnOnce(&mut Vec<Entry>) -> Result<T>) -> Result<T> {
    #[cfg(lumus_mobile)]
    let _adjust = adjust::mobile::lock()?;
    let _guard = lock()?;
    let mut entries = load()?;
    let result = f(&mut entries)?;
    reminders::save(&path(), &serde_json::to_vec(&entries).map_err(|_| ERROR)?)?;
    Ok(result)
}
pub(crate) fn undo_inferred(group: &str, version: &str, before: &str) -> Result<()> {
    change_inferred(|entries| {
        let pos = entries
            .iter()
            .position(|e| {
                !e.done
                    && e.inferred
                        .as_ref()
                        .is_some_and(|i| i.group == group && i.version == version && !i.edited)
            })
            .ok_or(STALE)?;
        if before.is_empty() {
            entries.remove(pos);
        } else {
            entries[pos].due = before.into();
        }
        Ok(())
    })
}

pub(crate) fn inferred_ids() -> Result<std::collections::BTreeSet<u64>> {
    Ok(load()?
        .into_iter()
        .filter(|e| e.inferred.is_some())
        .map(|e| e.id)
        .collect())
}

// Account cleanup can already own the Android adjustment lock.
pub(crate) fn prune_inferred(
    owner: &str,
    active: &std::collections::BTreeSet<String>,
) -> Result<()> {
    let _lock = lock()?;
    let mut entries = load()?;
    if detach_sources(&mut entries, owner, active) {
        reminders::save(&path(), &serde_json::to_vec(&entries).map_err(|_| ERROR)?)?;
    }
    Ok(())
}

fn detach_sources(
    entries: &mut Vec<Entry>,
    owner: &str,
    active: &std::collections::BTreeSet<String>,
) -> bool {
    let prefix = if owner == "classroom" {
        "https://classroom.google.com/".to_owned()
    } else if let Some(s) = crate::SITES.iter().find(|s| s.key == owner) {
        format!("{}/", s.url)
    } else {
        return false;
    };
    let mut changed = false;
    entries.retain_mut(|e| {
        let Some(meta) = e.inferred.as_mut() else {
            return true;
        };
        if !e.source.starts_with(&prefix) {
            return true;
        }
        changed = true;
        if !active.contains(&meta.group) {
            if !meta.confirmed && !meta.edited {
                return false;
            }
            // An ordinary edit does not grant permission to export to Calendar.
            meta.group.clear();
            meta.version.clear();
        }
        e.note = e.note.replace(&e.source, "").trim().to_owned();
        e.source.clear();
        e.topic.clear();
        true
    });
    changed
}

#[test]
fn signout_preserves_edits_without_allowing_calendar_export() {
    let make = |edited| Entry {
        source: format!("{}/mod/forum/discuss.php?d=3", crate::SITES[0].url),
        inferred: Some(Inferred {
            group: "lost".into(),
            version: "v".into(),
            confirmed: false,
            edited,
        }),
        ..Default::default()
    };
    let mut entries = vec![make(true), make(false)];
    detach_sources(&mut entries, "fit", &Default::default());
    assert_eq!(entries.len(), 1);
    assert!(!entries[0].exportable());
    assert!(entries[0].source.is_empty());
}

#[cfg(all(test, not(lumus_mobile)))]
#[test]
fn personal_task_validates_the_name_date_and_time_together() {
    let due = "19:30 29/02/2028";
    assert!(validate("  ", due).is_err());
    assert!(validate("Ôn bài", "19:30 29/02/2027").is_err());
    assert!(validate("Ôn bài", "25:30 29/02/2028").is_err());
    assert_eq!(
        validate("Ôn bài", due).unwrap().format(DUE).to_string(),
        due
    );
}
