// A shortcut hint: Cmd shows as ⌘ on macOS, Ctrl elsewhere.
macro_rules! cmd {
    ($key:literal) => {
        cmd!("", $key, "")
    };
    ($before:literal, $key:literal, $after:literal) => {
        if cfg!(target_os = "macos") {
            concat!($before, "⌘", $key, $after)
        } else {
            concat!($before, "Ctrl+", $key, $after)
        }
    };
}

#[path = "accounts.rs"]
mod accounts;
#[path = "adjust.rs"]
mod adjust;
#[path = "exams.rs"]
pub(crate) mod exams;
#[path = "feedback.rs"]
mod feedback;
#[path = "gcal.rs"]
pub(crate) mod gcal;
#[path = "guide.rs"]
mod guide;
#[path = "intelligence_ui.rs"]
mod intelligence_ui;
#[path = "mcp_settings.rs"]
mod mcp_settings;
#[path = "news.rs"]
pub(crate) mod news;
#[path = "notification_settings.rs"]
mod notification_settings;
#[path = "personal.rs"]
pub(crate) mod personal;
#[path = "pins.rs"]
mod pins;
#[path = "planner.rs"]
mod planner;
#[path = "portal.rs"]
mod portal;
#[path = "school.rs"]
pub(crate) mod school;
#[cfg(debug_assertions)]
#[path = "shots.rs"]
mod shots;
#[path = "splash.rs"]
mod splash;
#[path = "subjects.rs"]
pub(crate) mod subjects;
#[path = "submission_ui.rs"]
mod submission_ui;
#[path = "sync_ui.rs"]
mod sync_ui;
#[path = "today.rs"]
mod today;
#[path = "update.rs"]
mod update;
use crate::{
    FACULTIES, Faculty, INVALID_TOKEN, Major, PROGRAMS, Program, Result, SAVE_FAILED, SITES, Site,
    Studies,
    agenda::{self, Cursor, Item, Status, night_note, normalize, weekday},
    icons::icon,
    platform::{self, motion_allowed},
    preview, read_optional,
    reminders::{self, Notice},
    reveal::{self, Reveal},
    search::{TYPO, score},
    sites_for,
};
use chrono::{Datelike, Local, Months, NaiveDate, NaiveDateTime, Timelike};
use iced::{
    Alignment::Center,
    Animation, Color, Element, Fill, Font, Size, Subscription, Task, Theme,
    animation::Easing,
    border, color, event, font, keyboard, padding,
    widget::{
        self, Column, Row, button, checkbox, column, container, image, mouse_area, opaque, row,
        scrollable, space, stack, svg, text, text_editor, text_input,
    },
    window,
};
const SPIN_STEP: Duration = Duration::from_millis(100);
static SPIN_EPOCH: LazyLock<Instant> = LazyLock::new(Instant::now);
static LOGO: LazyLock<svg::Handle> =
    LazyLock::new(|| svg::Handle::from_memory(&include_bytes!("../assets/logo.svg")[..]));
use std::sync::LazyLock;
use std::{
    fs,
    time::{Duration, Instant},
};

const PAGE_SIZE: usize = 16;
const AUTHOR: &str = "Shinkii";
const FONT: Font = Font::with_name("Geist");
const BOLD: Font = Font {
    weight: font::Weight::Semibold,
    ..FONT
};
const CLEAR: Color = Color::TRANSPARENT;
type El<'a> = Element<'a, Msg>;
#[derive(Clone, Debug)]
enum Overlay {
    Detail((Site, u64)),
    Reader(Notice),
    Calendar,
    Sync(sync_ui::Modal),
}
#[derive(Clone, Debug)]
enum Msg {
    Insight(intelligence_ui::Action),
    Google(gcal::Action),
    Classroom(gcal::classroom::Action),
    SyncHub(sync_ui::Action),
    DismissSaveError,
    CopyText(text_editor::Action),
    CopyArticle,
    Ai(crate::mcp::Incoming),
    AiSettings(mcp_settings::Action),
    Submit(submission_ui::Action),
    Guide(guide::Action),
    Update(update::Action),
    Pins(pins::Action),
    ReadPinned(usize),
    SyncEvery(u32),
    // None opens the Portal window; Some carries what it read.
    Portal(
        Option<(
            std::sync::Arc<std::sync::atomic::AtomicBool>,
            Result<portal::Data>,
        )>,
    ),
    PortalCancel,
    Adjust(adjust::Action),
    #[cfg(debug_assertions)]
    Shot(Option<window::Screenshot>),
    // Delete the n-th notice of the recent list, leaving any pinned copy.
    Forget(usize),
    Feedback(feedback::Action),
    Alerts(notification_settings::Action),
    TextScale(TextScale),
    Zoom(i32),
    External(Option<String>),
    Reload,
    Connect(Site),
    Faculty(Faculty),
    Major(Option<Major>),
    Program(Program),
    Back,
    Settings,
    Uninstall,
    Pick(Picker),
    ConfirmUninstall,
    Uninstalled(Result<Vec<String>>),
    Maintained(Result<()>),
    Exit,
    Sync(Site, bool),
    Connected(Site, Result<()>),
    Loaded(Result<[Result<Option<agenda::Loaded>>; SITES.len()]>),
    Checked(Site, Result<Vec<(u64, Status)>>),
    Shift(i32),
    ToggleMonth,
    Day(NaiveDate),
    // The calendar by the week (true) or the month.
    CalendarView(bool),
    // Open the large calendar over the page.
    Planner,
    // In the large calendar: show the week of a day, or that day's work in the list.
    PlannerWeek(NaiveDate),
    PlannerDay(NaiveDate),
    PlannerToday,
    PlannerExams,
    PlannerToggleDue,
    PlannerScroll(f32, f32),
    Section(Section),
    SectionShortcut(Section),
    Group(Group),
    Exam(exams::Action),
    School(school::Action),
    News(news::Action),
    Search(String),
    MoveSuggestion(isize),
    ChooseSuggestion,
    DismissSuggestions,
    Focus,
    Escape,
    Unfocus,
    Tab(bool),
    ClearFilter,
    Reset,
    Detail((Site, u64)),
    Close,
    Toggle,
    Snapshot(window::Screenshot),
    Frost(Overlay, Option<window::Screenshot>),
    Inbox,
    Open(String),
    NoticeDue(String),
    NoticeDecision(String, String, &'static str, String),
    Read(usize),
    Accounts(accounts::Action),
    Subjects(subjects::Action),
    Personal(personal::Action),
    ReadAll,
    Source(&'static str),
    Filter(Status),
    Complete(String, bool),
    FinishTask(u64, bool),
    ShowDone,
    Tick,
    Opened(window::Id, Size),
    Resize(Size),
    Frame(Instant),
    DismissSplash,
    // The cursor is set only while more rows wait to be shown; the numbers are scrolled top distance and distance left below.
    Scroll(Option<Cursor>, f32, f32),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Group {
    Date,
    Course,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Section(&'static str);
const TODAY: Section = Section("today");
const ASSIGNMENTS: Section = Section("assignments");
const EXAMS: Section = Section("exams");
const SUBJECTS: Section = Section("subjects");
const NEWS: Section = Section("news");
const HEADER: f32 = 76.;
const HEADER_MAX: f32 = 1400.;
const BODY_MAX: f32 = 1408.;
const NO_MAJOR: &str = "Không chọn ngành";
const SECTIONS: &[(Section, &str, &str)] = &[
    (TODAY, "today", "Hôm nay"),
    (ASSIGNMENTS, "hourglass", "Deadline"),
    (SUBJECTS, "book", "Môn học"),
    (EXAMS, "exam", "Lịch thi"),
    (NEWS, "news", "Tin trường"),
];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Agenda,
    Settings,
    Inbox,
}

// The setting whose list of choices is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Picker {
    Faculty,
    Major,
    Program,
}

enum Uninstall {
    Confirm,
    Running,
    Failed(String),
}

struct TimelineRow<'a> {
    mark: Option<planner::Mark>,
    tick: Option<El<'static>>,
    alpha: f32,
    at: NaiveDateTime,
    title: &'a str,
    subtitle: String,
    remain: String,
    action: Option<Msg>,
    active: bool,
    show_date: bool,
    overdue: bool,
    expanded: bool,
    prev: bool,
    next: bool,
}
// Only the content affected by the latest interaction gets a second entrance.
#[derive(Debug, PartialEq)]
enum Change {
    Article,
    SubjectList,
    SubjectDetail(bool),
    Permission(mcp_settings::Action),
    ReviewChoice(usize),
    Tool,
    Rows(usize),
    Submitted,
    Sites(Vec<Site>),
    Exam(String),
    Calendar(i32),
    UpdateAuto,
    Suggestions,
}

struct App {
    insight: intelligence_ui::State,
    submission: Option<submission_ui::Flow>,
    guide: guide::Guide,
    update: update::State,
    pins: pins::State,
    feedback: feedback::State,
    ai: mcp_settings::Settings,
    picker: Option<Picker>,
    // The welcome questions ask for a major after the faculty; skipping it also counts.
    major_asked: bool,
    uninstall: Option<Uninstall>,
    preview: bool,
    dark: bool,
    text_scale: TextScale,
    display_scale: f32,
    section: Section,
    tab_from: f32,
    group: Group,
    exams: exams::State,
    school: [school::State; 3],
    news: news::State,
    subjects: subjects::State,
    ended: subjects::Ended,
    width: f32,
    now: NaiveDateTime,
    calendar_date: NaiveDate,
    show_month: bool,
    // Beside the lists and in the large calendar: the week by the hour instead of the month.
    calendar_week: bool,
    planner: bool,
    // Work opened from the large calendar goes back to it when closed.
    planner_back: bool,
    planner_due_expanded: bool,
    planner_above: f32,
    planner_below: f32,
    day: Option<NaiveDate>,
    query: String,
    suggestion: Option<usize>,
    detail: Option<(Site, u64)>,
    items: Vec<Item>,
    through: Option<Cursor>,
    // How far the page has scrolled down and how far remains; fades at top and bottom say more waits off-screen.
    above: f32,
    below: f32,
    // Rows showing a status from the previous sync, still to be checked again.
    stale: Vec<(Site, u64)>,
    height: f32,
    busy: bool,
    rechecking: bool,
    connecting: Option<Site>,
    studies: Studies,
    off: Vec<Site>,
    // The choice of sites changed during a sync, so that result is out of date.
    again: bool,
    error: Option<String>,
    disconnected: Vec<Site>,
    expired: Vec<Site>,
    synced: Option<NaiveDateTime>,
    // The background reminder check, which refreshes no list shown here.
    checked: Option<NaiveDateTime>,
    sync_minutes: u32,
    // The timetable and exams last read from the Portal, a read in progress, and its error.
    portal: portal::Data,
    portal_busy: bool,
    portal_cancel: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    portal_error: Option<&'static str>,
    // Google Calendar while connected, a sign-in or sync running, and the last failure.
    google: Option<gcal::State>,
    google_kinds: gcal::SyncKinds,
    google_draft: Option<gcal::Draft>,
    classroom: gcal::classroom::Panel,
    sync_modal: Option<sync_ui::Modal>,
    google_busy: bool,
    google_confirm: bool,
    save_error: bool,
    google_waiting: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    google_error: Option<&'static str>,
    google_checked: Option<Instant>,
    // Lesson changes read from notices, and the notices already read for them this session.
    changes: Vec<adjust::Adjust>,
    scanned: std::collections::HashSet<String>,
    #[cfg(debug_assertions)]
    shots: Option<shots::Run>,
    // When the window last asked Courses on its own, so a failure is not retried every minute.
    refreshed: Option<NaiveDateTime>,
    alerts: notification_settings::Panel,
    notices: Vec<Notice>,
    raw_notices: Vec<Notice>,
    notice_cards: Vec<reminders::grouping::Card>,
    notice_due: String,
    read: std::collections::BTreeSet<String>,
    source: &'static str,
    filter: Option<Status>,
    completed: agenda::Completed,
    show_done: bool,
    personal: Vec<personal::Entry>,
    personal_mtime: Option<std::time::SystemTime>,
    personal_error: bool,
    editor: Option<personal::Editor>,
    accounts: Option<accounts::Panel>,
    page: Page,
    // Return here when Settings closes via Escape or the gear.
    under: Page,
    frost: Option<image::Handle>,
    reading: Option<Notice>,
    // The open article's text, in a read-only editor so it can be selected and copied.
    copy: (String, text_editor::Content),
    // Entrance transitions of the main column and the detail dialog.
    enter: Animation<bool>,
    // Site switches animate independently of page and list changes.
    hidden_exams: Animation<bool>,
    switches: [Animation<bool>; SITES.len()],
    change: Option<Change>,
    arriving: Animation<bool>,
    popup: Animation<bool>,
    reveal: Option<Reveal>,
    splash: Option<splash::ColdSplash>,
    frame: Instant,
}

fn theme_path() -> std::path::PathBuf {
    platform::config_dir().join("theme")
}
fn theme_is_dark(saved: Option<&str>) -> bool {
    saved.map(str::trim) == Some("dark")
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TextScale {
    Small,
    Normal,
    Large,
    ExtraLarge,
}
impl TextScale {
    const ALL: [Self; 4] = [Self::Small, Self::Normal, Self::Large, Self::ExtraLarge];
    // Use the user's preference as a ceiling. Leave enough layout space for
    // the toolbar and both settings columns even at laptop window sizes.
    fn fit(self, width: f32, height: f32) -> f32 {
        (width / 760.)
            .min(height / 540.)
            .clamp(Self::Small.factor(), self.factor())
    }
    fn key(self) -> &'static str {
        match self {
            Self::Small => "small",
            Self::Normal => "normal",
            Self::Large => "large",
            Self::ExtraLarge => "xlarge",
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Small => "Nhỏ",
            Self::Normal => "Mặc định",
            Self::Large => "Lớn",
            Self::ExtraLarge => "Rất lớn",
        }
    }
    fn percent(self) -> &'static str {
        match self {
            Self::Small => "90%",
            Self::Normal => "100%",
            Self::Large => "110%",
            Self::ExtraLarge => "125%",
        }
    }
    fn factor(self) -> f32 {
        match self {
            Self::Small => 0.9,
            Self::Normal => 1.0,
            Self::Large => 1.1,
            Self::ExtraLarge => 1.25,
        }
    }
    fn parse(saved: Option<&str>) -> Self {
        match saved.map(str::trim) {
            Some("small") => Self::Small,
            Some("large") => Self::Large,
            Some("xlarge") => Self::ExtraLarge,
            _ => Self::Normal,
        }
    }
    fn step(self, delta: i32) -> Self {
        let idx = Self::ALL.iter().position(|&s| s == self).unwrap_or(1) as i32;
        let next = (idx + delta).clamp(0, (Self::ALL.len() - 1) as i32) as usize;
        Self::ALL[next]
    }
}
fn text_scale_path() -> std::path::PathBuf {
    platform::config_dir().join("text-scale")
}
fn preferences(section: &str, group: &str) -> (Section, Group) {
    // Older versions stored the exam schedule as an assignment grouping.
    let key = if section.is_empty() && group == "exams" {
        "exams"
    } else {
        section
    };
    let section = SECTIONS
        .iter()
        .find_map(|&(id, _, _)| (id.0 == key).then_some(id))
        .unwrap_or(TODAY);
    let group = if group == "course" {
        Group::Course
    } else {
        Group::Date
    };
    (section, group)
}
// One line per distinct error; sites that report the same error share its line.
fn add_site_error(message: &mut String, name: &str, error: &str) {
    // A line without "name: " (a general error) has no names and stays as it is.
    let mut lines: Vec<(Vec<String>, String)> = message
        .lines()
        .map(|l| match l.split_once(": ") {
            Some((names, e)) => {
                let names = names.split(" và ").flat_map(|n| n.split(", "));
                (names.map(str::to_owned).collect(), e.to_owned())
            }
            None => (Vec::new(), l.to_owned()),
        })
        .collect();
    match lines
        .iter_mut()
        .find(|(names, e)| !names.is_empty() && e == error)
    {
        Some((names, _)) if names.iter().any(|n| n == name) => (),
        Some((names, _)) => names.push(name.to_owned()),
        None => lines.push((vec![name.to_owned()], error.to_owned())),
    }
    *message = lines
        .iter()
        .map(|(names, e)| match names.split_last() {
            None => e.clone(),
            Some((only, [])) => format!("{only}: {e}"),
            Some((last, rest)) => format!("{} và {last}: {e}", rest.join(", ")),
        })
        .collect::<Vec<_>>()
        .join("\n");
}

fn cache_path() -> std::path::PathBuf {
    platform::data_dir().join("items.json")
}
fn requests() -> impl iced::futures::Stream<Item = Msg> {
    iced::stream::channel(
        4,
        async |mut sender: iced::futures::channel::mpsc::Sender<Msg>| {
            std::thread::spawn(move || {
                platform::listen(|link| {
                    let _ = sender.try_send(Msg::External(link));
                });
            });
            std::future::pending::<()>().await
        },
    )
}

// Windows and Mesa can stand in for a graphics card in software, which is slower and heavier
// than drawing on the CPU directly, so then ask for that instead.
fn avoid_software_gpu() {
    use iced::wgpu::{Backends, DeviceType, Instance, InstanceDescriptor};
    if std::env::var_os("ICED_BACKEND").is_some() {
        return;
    }
    let instance = Instance::new(&InstanceDescriptor::from_env_or_default());
    let software = instance
        .enumerate_adapters(Backends::from_env().unwrap_or_default())
        .iter()
        .all(|adapter| adapter.get_info().device_type == DeviceType::Cpu);
    drop(instance);
    if software {
        eprintln!("Không có card đồ hoạ, vẽ bằng CPU.");
        // SAFETY: the instance is gone and the app has not started a thread of its own.
        unsafe { std::env::set_var("ICED_BACKEND", "tiny-skia") };
    }
}

// Uninstall must not race a startup worker that can register a new reminder.
static UNINSTALLING: std::sync::Mutex<bool> = std::sync::Mutex::new(false);

#[cfg(debug_assertions)]
fn shot_window_size(preview: bool) -> Option<(f32, f32)> {
    if !preview || std::env::var_os("LUMUS_SHOTS").is_none() {
        return None;
    }
    let raw = std::env::var("LUMUS_SHOT_SIZE").ok()?;
    let (w, h) = raw.split_once('x')?;
    let w = w.parse::<f32>().ok()?.max(640.);
    let h = h.parse::<f32>().ok()?.max(460.);
    Some((w, h))
}

pub fn run(preview: bool, open: Option<String>) -> Result<()> {
    if !preview && !platform::single_instance(open.as_deref())? {
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    if !preview {
        platform::prepare();
    }
    #[cfg(target_os = "linux")]
    if !preview {
        platform::background();
    }
    if !preview {
        std::thread::spawn(crate::academic::refresh);
    }
    avoid_software_gpu();
    let boot = move || {
        let (mut app, task) = App::new(preview);
        if preview {
            app.news = news::State::samples(app.now.date());
        }
        if let Some(link) = &open {
            app.splash = None;
            app.show(link);
        }
        if app.guide.step != 0 {
            app.setup_page();
        }
        let task = if preview {
            task
        } else {
            Task::batch([
                task,
                worker(
                    || {
                        let removing = UNINSTALLING.lock().unwrap_or_else(|e| e.into_inner());
                        if *removing {
                            return Ok(());
                        }
                        let reminders = platform::maintain();
                        reminders.and(crate::prune_profiles())
                    },
                    Msg::Maintained,
                ),
            ])
        };
        let insights = app.suggest_tasks();
        (app, Task::batch([task, insights]))
    };
    let update = |app: &mut App, msg: Msg| {
        let task = app.update(msg);
        app.sync_copy();
        task
    };
    #[cfg(debug_assertions)]
    let shot_size = shot_window_size(preview);
    #[cfg(not(debug_assertions))]
    let shot_size: Option<(f32, f32)> = None;
    let (win_w, win_h) = shot_size.unwrap_or((1000., 600.));
    iced::application(boot, update, App::view)
        .title(if preview {
            "Lumus - Dữ liệu mẫu"
        } else {
            "Lumus"
        })
        .font(&include_bytes!("../assets/Geist-Regular.ttf")[..])
        .font(&include_bytes!("../assets/Geist-SemiBold.ttf")[..])
        .default_font(FONT)
        .theme(|app: &App| if app.dark { Theme::Dark } else { Theme::Light })
        .scale_factor(|app: &App| app.display_scale)
        .window(window::Settings {
            // Small enough to sit whole on a 1366x768 laptop, title bar and taskbar included.
            size: Size::new(win_w, win_h),
            position: window::Position::Centered,
            min_size: Some(if shot_size.is_some() {
                Size::new(win_w, win_h)
            } else {
                Size::new(640., 460.)
            }),
            max_size: shot_size.map(|(w, h)| Size::new(w, h)),
            resizable: shot_size.is_none(),
            // Without this Windows shows its generic program icon on the title bar.
            #[cfg(windows)]
            icon: window::icon::from_rgba(
                include_bytes!("../assets/logo-64.rgba").to_vec(),
                64,
                64,
            )
            .ok(),
            #[cfg(target_os = "linux")]
            platform_specific: window::settings::PlatformSpecific {
                application_id: crate::app_id().into(),
                ..Default::default()
            },
            exit_on_close_request: false,
            ..Default::default()
        })
        .subscription(|app| {
            let minute = Duration::from_secs(60);
            let interval = app
                .items
                .iter()
                .find(|i| i.due > app.now)
                .and_then(|i| (i.due - app.now).to_std().ok())
                .unwrap_or(minute)
                .clamp(Duration::from_millis(100), minute);
            let moving = app.reveal.is_some()
                || app.splash.is_some()
                || app.guide.logo_animating(app.frame)
                || app.guide.scrolling()
                || app.enter.is_animating(app.frame)
                || app.arriving.is_animating(app.frame)
                || app.alerts.moving(app.frame)
                || app.hidden_exams.is_animating(app.frame)
                || app.switches.iter().any(|s| s.is_animating(app.frame))
                || app.popup.is_animating(app.frame);
            Subscription::batch([
                Subscription::run(requests),
                if app.preview {
                    Subscription::none()
                } else {
                    Subscription::run(mcp_settings::requests)
                },
                if moving {
                    if std::env::var_os("ICED_BACKEND").is_some_and(|v| v == "tiny-skia") {
                        iced::time::every(Duration::from_millis(16)).map(Msg::Frame)
                    } else {
                        window::frames().map(Msg::Frame)
                    }
                } else if app.spinning() {
                    // A spinner needs no more than ten frames a second.
                    iced::time::every(SPIN_STEP).map(Msg::Frame)
                } else {
                    Subscription::none()
                },
                iced::time::every(interval).map(|_| Msg::Tick),
                #[cfg(debug_assertions)]
                if app.shots.is_some() {
                    iced::time::every(Duration::from_millis(350)).map(|_| Msg::Shot(None))
                } else {
                    Subscription::none()
                },
                event::listen_with(|e, status, id| match e {
                    iced::Event::Window(window::Event::FileDropped(path)) => {
                        Some(Msg::Submit(submission_ui::Action::Drop(path)))
                    }
                    iced::Event::Window(window::Event::Opened { size, .. }) => {
                        Some(Msg::Opened(id, size))
                    }
                    iced::Event::Window(window::Event::CloseRequested | window::Event::Closed) => {
                        Some(Msg::Exit)
                    }
                    iced::Event::Window(window::Event::Resized(size)) => Some(Msg::Resize(size)),
                    iced::Event::Keyboard(keyboard::Event::KeyPressed {
                        key,
                        modifiers,
                        repeat,
                        ..
                    }) => match key.as_ref() {
                        keyboard::Key::Named(keyboard::key::Named::Tab)
                            if !modifiers.control() && !modifiers.alt() =>
                        {
                            Some(Msg::Tab(modifiers.shift()))
                        }
                        keyboard::Key::Named(keyboard::key::Named::ArrowLeft)
                            if !repeat
                                && modifiers.is_empty()
                                && status == event::Status::Ignored =>
                        {
                            Some(Msg::Guide(guide::Action::Prev))
                        }
                        keyboard::Key::Named(keyboard::key::Named::ArrowRight)
                            if !repeat
                                && modifiers.is_empty()
                                && status == event::Status::Ignored =>
                        {
                            Some(Msg::Guide(guide::Action::Next))
                        }
                        keyboard::Key::Named(keyboard::key::Named::ArrowDown) => {
                            Some(Msg::MoveSuggestion(1))
                        }
                        keyboard::Key::Named(keyboard::key::Named::ArrowUp) => {
                            Some(Msg::MoveSuggestion(-1))
                        }
                        keyboard::Key::Named(keyboard::key::Named::Enter)
                            if modifiers.is_empty() && status == event::Status::Ignored =>
                        {
                            Some(Msg::ChooseSuggestion)
                        }
                        keyboard::Key::Named(keyboard::key::Named::Escape) => {
                            Some(if status == event::Status::Ignored {
                                Msg::Escape
                            } else {
                                Msg::Unfocus
                            })
                        }
                        keyboard::Key::Character("/") if status == event::Status::Ignored => {
                            Some(Msg::Focus)
                        }
                        keyboard::Key::Character(key) if !repeat => shortcut(key, modifiers)
                            .or_else(|| submission_ui::shortcut(key, modifiers)),
                        _ => None,
                    },
                    _ => None,
                }),
            ])
        })
        .run()
        .map_err(|_| "Lumus không mở được cửa sổ. Hãy thử mở lại ứng dụng.")
}

const FADE: u64 = 220;
const ROW_DELAY: u64 = 55;
const ROW_DURATION: u64 = 260;
const ENTER: u64 = 100 + 8 * ROW_DELAY + ROW_DURATION;

fn short_progress(t: f32) -> f32 {
    (t * ENTER as f32 / 330.).min(1.)
}

// Shift content within its existing padding so the list never changes height.
fn row_padding(vertical: f32, horizontal: f32, alpha: f32) -> iced::Padding {
    let lift = ((1. - alpha) * vertical.min(12.)).round();
    iced::Padding::new(horizontal)
        .top(vertical + lift)
        .bottom(vertical - lift)
}

fn tab_index(section: Section) -> f32 {
    SECTIONS
        .iter()
        .position(|s| s.0 == section)
        .unwrap_or_default() as f32
}

fn glide(t: f32) -> f32 {
    t * t * (3. - 2. * t)
}

fn shortcut(key: &str, modifiers: keyboard::Modifiers) -> Option<Msg> {
    if modifiers == (keyboard::Modifiers::COMMAND | keyboard::Modifiers::SHIFT) {
        return matches!(key, "+" | "=").then_some(Msg::Zoom(1));
    }
    if modifiers != keyboard::Modifiers::COMMAND {
        return None;
    }
    match key {
        "1" => Some(Msg::SectionShortcut(SECTIONS[0].0)),
        "2" => Some(Msg::SectionShortcut(SECTIONS[1].0)),
        "3" => Some(Msg::SectionShortcut(SECTIONS[2].0)),
        "4" => Some(Msg::SectionShortcut(SECTIONS[3].0)),
        "5" => Some(Msg::SectionShortcut(SECTIONS[4].0)),
        "," => Some(Msg::Settings),
        "k" | "K" | "f" | "F" => Some(Msg::Focus),
        "=" | "+" => Some(Msg::Zoom(1)),
        "-" => Some(Msg::Zoom(-1)),
        "0" => Some(Msg::TextScale(TextScale::Normal)),
        _ => None,
    }
}

fn appear(at: Instant, millis: u64, easing: Easing) -> Animation<bool> {
    if !motion_allowed() {
        return Animation::new(true);
    }
    Animation::new(false)
        .duration(Duration::from_millis(millis))
        .easing(easing)
        .go(true, at)
}
// Reverse from the current position, or snap when desktop animations are off.
fn flip(state: &mut Animation<bool>, on: bool, at: Instant) {
    if motion_allowed() {
        state.go_mut(on, at);
    } else {
        *state = switch(on);
    }
}
// How softly a shadow fades around its card, and how far below the card it falls.
const BLUR: f32 = 28.;
const DROP: f32 = 8.;
// iced's software renderer leaves a real shadow out of the areas it repaints, so this one is a
// picture, computed once and stretched under the card: far cheaper to repaint than layers.
// It is made at about the card's size: the fade is too soft for a small stretch to show, but a
// squashed one turns into a hard grey box.
// Suggestion titles need more room than the search field has.
const SUGGEST: f32 = 320.;
// From no match to five rows of suggestions.
fn suggest_height(rows: usize) -> f32 {
    if rows == 0 {
        40.
    } else {
        56. * rows as f32 + 12.
    }
}
static SUGGEST_SHADOWS: LazyLock<[image::Handle; 6]> =
    LazyLock::new(|| std::array::from_fn(|n| shadow_picture(SUGGEST, suggest_height(n) + 32.)));
fn shadow_picture(width: f32, height: f32) -> image::Handle {
    let radius = 12.;
    let (full_w, full_h) = (width + 2. * BLUR, height + 2. * BLUR);
    let mut pixels = Vec::with_capacity((full_w * full_h) as usize * 4);
    for y in 0..full_h as u32 {
        for x in 0..full_w as u32 {
            // Signed distance from the card's rounded outline.
            let qx = (x as f32 - full_w / 2.).abs() - width / 2. + radius;
            let qy = (y as f32 - full_h / 2.).abs() - height / 2. + radius;
            let distance = qx.max(0.).hypot(qy.max(0.)) + qx.max(qy).min(0.) - radius;
            let k = ((BLUR - distance) / (2. * BLUR)).clamp(0., 1.);
            let alpha = k * k * (3. - 2. * k);
            pixels.extend_from_slice(&[5, 8, 20, (255. * alpha) as u8]);
        }
    }
    image::Handle::from_rgba(full_w as u32, full_h as u32, pixels)
}
fn soft_shadow<'a>(
    card: impl Into<El<'a>>,
    shadow: &image::Handle,
    strength: f32,
    right: f32,
) -> El<'a> {
    // Less room above than below, which drops the picture under the card.
    let room = padding::top(BLUR - DROP)
        .right(right.min(BLUR))
        .bottom(BLUR + DROP)
        .left(BLUR);
    let picture = image(shadow.clone())
        .width(Fill)
        .height(Fill)
        .content_fit(iced::ContentFit::Fill)
        .filter_method(image::FilterMethod::Linear)
        .opacity(strength);
    stack![container(card).padding(room)]
        .push_under(picture)
        .into()
}
fn day_summary(lessons: usize, deadlines: usize, exams: usize, personal: usize) -> String {
    [
        (lessons, "buổi học"),
        (deadlines, "deadline"),
        (exams, "ca thi"),
        (personal, "việc riêng"),
    ]
    .into_iter()
    .filter(|(n, _)| *n > 0)
    .map(|(n, kind)| format!("{n} {kind}"))
    .collect::<Vec<_>>()
    .join(", ")
}

fn mix(a: Color, b: Color, k: f32) -> Color {
    let at = |x: f32, y: f32| x + (y - x) * k;
    Color::from_rgba(at(a.r, b.r), at(a.g, b.g), at(a.b, b.b), at(a.a, b.a))
}
// The track and knob of an on/off control, `k` running from 0 (off) to 1 (on).
fn toggle(p: Colors, k: f32) -> El<'static> {
    let dark = p.dark();
    let off_track = if dark {
        mix(p.sky, p.rule, 0.35)
    } else {
        mix(p.line, p.rule, 0.55)
    };
    let off_edge = if dark {
        p.rule
    } else {
        mix(p.rule, p.muted, 0.45)
    };
    let off_knob = if dark {
        mix(p.muted, p.ink, 0.35)
    } else {
        mix(p.muted, p.ink, 0.15)
    };
    let edge = mix(off_edge, p.blue, k).scale_alpha(p.ink.a);
    let track = mix(off_track, p.blue, k).scale_alpha(p.ink.a);
    let knob = container(space())
        .width(16)
        .height(16)
        .style(move |_| panel(mix(off_knob, p.paper, k), 8));
    container(knob)
        .width(36)
        .height(20)
        .padding(padding::left(2. + 16. * k).top(2))
        .style(move |_| panel(track, 10).border(border::rounded(10).width(1).color(edge)))
        .into()
}
fn switch(on: bool) -> Animation<bool> {
    Animation::new(on)
        .duration(Duration::from_millis(180))
        .easing(Easing::EaseInOutCubic)
}
fn enter(at: Instant) -> Animation<bool> {
    appear(at, ENTER, Easing::Linear)
}
// Keep text readable from the first frame. Delays never grow with a long list.
fn stage(t: f32, delay: u64) -> f32 {
    let x = ((t * ENTER as f32 - delay as f32) / FADE as f32).clamp(0., 1.);
    1. - 0.32 * (1. - x).powi(3)
}

fn row_stage(t: f32, index: usize) -> f32 {
    let delay = 100 + index.min(8) as u64 * ROW_DELAY;
    let x = ((t * ENTER as f32 - delay as f32) / ROW_DURATION as f32).clamp(0., 1.);
    1. - (1. - x).powi(3)
}

async fn background<T: Send + 'static>(
    job: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    // A plain thread: closing the window must not wait for a job, such as a 3-minute login.
    let (done, result) = iced::futures::channel::oneshot::channel();
    std::thread::spawn(move || done.send(job()));
    result
        .await
        .unwrap_or(Err("Việc đang làm bị dừng giữa chừng. Hãy thử lại."))
}

fn worker<T: Send + 'static>(
    job: impl FnOnce() -> Result<T> + Send + 'static,
    msg: impl Fn(Result<T>) -> Msg + Send + 'static,
) -> Task<Msg> {
    Task::perform(background(job), msg)
}
fn quit() -> Task<Msg> {
    platform::stop_watch_input();
    iced::exit()
}
impl App {
    fn new(preview: bool) -> (Self, Task<Msg>) {
        if !preview {
            for site in SITES {
                let _ = crate::login::migrate_legacy_moodle_pair(site);
            }
        }
        let now = if preview {
            NaiveDate::from_ymd_opt(2026, 12, 13)
                .unwrap()
                .and_hms_opt(18, 30, 0)
                .unwrap()
        } else {
            Local::now().naive_local()
        };
        let read = |name| {
            if preview {
                String::new()
            } else {
                fs::read_to_string(platform::config_dir().join(name)).unwrap_or_default()
            }
        };
        crate::intelligence::set_edge_ai_enabled(true);
        let studies = if preview {
            Studies::default()
        } else {
            Studies::saved()
        };
        let (section, group) = preferences(&read("section"), &read("group"));
        let personal = if preview {
            Ok(vec![])
        } else {
            personal::load()
        };
        let portal = if preview {
            portal::Data::preview(now)
        } else {
            portal::active_load(&studies)
        };
        #[cfg(debug_assertions)]
        let (init_w, init_h) = shot_window_size(preview).unwrap_or((1000., 600.));
        #[cfg(not(debug_assertions))]
        let (init_w, init_h) = (1000., 600.);
        let now_instant = Instant::now();
        let dark = !preview && theme_is_dark(fs::read_to_string(theme_path()).ok().as_deref());
        let text_scale = if preview {
            TextScale::Normal
        } else {
            TextScale::parse(fs::read_to_string(text_scale_path()).ok().as_deref())
        };
        let display_scale = text_scale.fit(init_w, init_h);
        let guide = guide::Guide::new(preview, dark, now_instant);
        let splash = (!preview && motion_allowed() && !guide.visible())
            .then(|| splash::ColdSplash::new(now_instant, dark));
        let completed = if preview {
            Ok(Default::default())
        } else {
            agenda::completed()
        };
        let completion_error = completed.as_ref().err().map(|e| e.to_string());
        let mut app = Self {
            personal_error: personal.is_err(),
            personal: personal.unwrap_or_default(),
            personal_mtime: if preview { None } else { personal::modified() },
            editor: None,
            accounts: None,
            guide,
            update: update::State::new(preview),
            pins: pins::State::new(preview),
            feedback: feedback::State::default(),
            ai: mcp_settings::Settings::default(),
            insight: Default::default(),
            submission: None,
            preview,
            dark,
            text_scale,
            display_scale,
            section,
            tab_from: tab_index(section),
            group,
            news: news::State::new(preview),
            subjects: subjects::State::default(),
            ended: if preview {
                Default::default()
            } else {
                subjects::Ended::load().unwrap_or_default()
            },
            school: Default::default(),
            exams: if preview {
                exams::State::preview()
            } else {
                exams::State::with_portal(&portal)
            },
            changes: if preview {
                adjust::preview(&portal, now)
            } else {
                adjust::load()
            },
            scanned: Default::default(),
            portal,
            portal_busy: false,
            portal_cancel: None,
            portal_error: None,
            google: if preview { None } else { gcal::load() },
            google_kinds: if preview {
                gcal::SyncKinds::default()
            } else {
                gcal::load_kinds()
            },
            google_draft: None,
            classroom: Default::default(),
            sync_modal: None,
            google_busy: false,
            google_confirm: false,
            save_error: false,
            google_waiting: None,
            google_error: None,
            google_checked: None,
            width: init_w / display_scale,
            now,
            calendar_date: now.date(),
            show_month: false,
            calendar_week: !preview
                && fs::read_to_string(platform::config_dir().join("calendar-view"))
                    .is_ok_and(|v| v == "week"),
            planner: false,
            planner_back: false,
            planner_due_expanded: false,
            planner_above: 0.,
            planner_below: 0.,
            day: None,
            query: String::new(),
            suggestion: None,
            detail: None,
            items: vec![],
            through: None,
            above: 0.,
            below: 0.,
            stale: vec![],
            height: init_h / display_scale,
            busy: false,
            rechecking: false,
            connecting: None,
            studies,
            off: if preview { vec![] } else { crate::saved_off() },
            again: false,
            error: completion_error,
            disconnected: vec![],
            expired: vec![],
            synced: None,
            checked: if preview {
                None
            } else {
                reminders::last_check()
            },
            sync_minutes: if preview {
                5
            } else {
                reminders::sync_minutes()
            },
            refreshed: None,
            #[cfg(debug_assertions)]
            shots: shots::Run::from_env(preview),
            alerts: notification_settings::Panel::new(preview),
            filter: None,
            completed: completed.unwrap_or_default(),
            show_done: false,
            source: "Tất cả",
            read: serde_json::from_str(&read("read.json")).unwrap_or_default(),
            raw_notices: vec![],
            notice_cards: vec![],
            notice_due: String::new(),
            notices: if preview {
                preview::notices()
            } else {
                reminders::recent()
            },
            picker: None,
            major_asked: false,
            uninstall: None,
            page: Page::Agenda,
            under: Page::Agenda,
            frost: None,
            reading: None,
            copy: (String::new(), text_editor::Content::new()),
            enter: enter(now_instant),
            switches: SITES.map(|_| switch(true)),
            change: None,
            hidden_exams: switch(false),
            arriving: Animation::new(true),
            popup: Animation::new(false),
            reveal: None,
            splash,
            frame: now_instant,
        };
        // The year read from the student number last time, until the accounts answer again.
        if !preview {
            app.news.year = news::saved_intake();
            let raw = std::mem::take(&mut app.notices);
            app.set_notices(raw);
        }
        app.switches = SITES.map(|site| switch(!app.off.contains(&site)));
        let task = if preview {
            app.items = preview::items();
            app.advance_clock(now);
            let _ = app.check_page();
            Task::none()
        } else {
            if app.ready()
                && let Some((synced, items)) = fs::read(cache_path())
                    .ok()
                    .and_then(|bytes| agenda::unpack(&bytes))
            {
                app.synced = Some(synced);
                app.items = items;
                app.expire_cached(now);
            }
            app.personal_items();
            app.refresh_classroom_items();
            if app.news.posts.is_empty() {
                app.news.posts = news::cached();
            }
            app.scan_changes();
            let reload = app.update(Msg::Reload);
            Task::batch([
                reload,
                app.check_page(),
                app.start_exams(true),
                app.detect_intake(),
                app.start_news(),
                app.start_update_check(),
                app.ensure_subjects(),
                app.sync_school(),
            ])
        };
        (app, task)
    }
    fn tab_position(&self) -> f32 {
        let t = self.enter.interpolate(0., 1., self.frame);
        self.tab_from
            + (tab_index(self.section) - self.tab_from) * glide((short_progress(t) * 1.3).min(1.))
    }
    fn enter_page(&mut self) {
        self.tab_from = tab_index(self.section);
        self.frame = Instant::now();
        self.enter = enter(self.frame);
        self.change = None;
        self.reveal = None;
        self.google_draft = None;
    }
    pub(super) fn any_worker_busy(&self) -> bool {
        self.update.updating()
            || self.busy
            || self.connecting.is_some()
            || self.classroom.busy()
            || self.subjects.downloading()
            || (self.google_busy && self.google_waiting.is_none())
    }
    pub(super) fn cancel_background_waits(&mut self) {
        if let Some(cancel) = self.portal_cancel.take() {
            cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        self.portal_busy = false;
        if let Some(waiting) = &self.google_waiting {
            waiting.store(false, std::sync::atomic::Ordering::Relaxed);
        }
        self.classroom.cancel();
        self.subjects.cancel_prompt();
    }
    fn pin_error_banner(&self, p: Colors, message: &str) -> El<'static> {
        let amber = self.amber().scale_alpha(p.ink.a);
        let wash = self.amber_wash().scale_alpha(p.ink.a);
        let edge = amber.scale_alpha(0.32);
        container(
            row![
                icon("alert", 16, amber),
                label(message.to_owned(), 14, p.ink).width(Fill),
                p.text_action(
                    label("Đóng", 13, p.muted),
                    Msg::Pins(pins::Action::DismissError),
                )
            ]
            .align_y(Center)
            .spacing(8),
        )
        .padding([8, 12])
        .width(Fill)
        .style(move |_| panel(wash, 12).border(border::rounded(12).width(1).color(edge)))
        .into()
    }
    fn animate(&mut self, change: Change) {
        self.frame = Instant::now();
        self.arriving = if matches!(change, Change::Rows(_)) {
            enter(self.frame)
        } else {
            appear(self.frame, FADE, Easing::EaseOutCubic)
        };
        self.change = Some(change);
    }
    fn page_offset(&self) -> f32 {
        let remaining = 1. - short_progress(self.enter.interpolate(0., 1., self.frame));
        (18. * remaining.powi(3)).round()
    }
    fn transition(&self, change: Change) -> f32 {
        if self.change == Some(change) {
            self.arriving.interpolate(0., 1., self.frame)
        } else {
            1.
        }
    }
    fn switch_progress(&self, change: Change, on: bool) -> f32 {
        let t = self.transition(change);
        if on { t } else { 1. - t }
    }
    fn changed_alpha(&self) -> f32 {
        self.arriving.interpolate(0.68, 1., self.frame)
    }
    fn row_alpha(&self, t: f32, index: usize) -> f32 {
        let alpha = row_stage(t, index);
        if let Some(Change::Rows(first)) = self.change
            && index >= first
        {
            alpha.min(row_stage(
                self.arriving.interpolate(0., 1., self.frame),
                index - first,
            ))
        } else {
            alpha
        }
    }
    fn reset_scroll_fades(&mut self) {
        self.above = 0.;
        self.below = 0.;
    }
    fn show(&mut self, link: &str) {
        self.clear_popup();
        self.popup = switch(false);
        self.guide.close();
        self.suggestion = None;
        if !self.preview {
            self.set_notices(reminders::recent());
        }
        self.enter_page();
        self.popup = appear(self.frame, FADE, Easing::EaseOutCubic);
        self.frost = None;
        self.picker = None;
        self.alerts.editing = false;
        self.page = Page::Inbox;
        self.pins.show = false;
        self.source = "Tất cả";
        self.detail = None;
        self.reading = self
            .notices
            .iter()
            .chain(self.pins.list())
            .find(|n| {
                !link.is_empty()
                    && self
                        .members(n)
                        .iter()
                        .any(|item| platform::notice_id(item) == link)
            })
            .cloned();
        if let Some(n) = &self.reading {
            self.notice_due = self.card(n).map(|c| c.due.clone()).unwrap_or_default();
            self.mark_read(self.members(n).iter().map(notice_key).collect());
        }
    }
    fn mark_read(&mut self, keys: Vec<String>) {
        if !self.preview
            && read_optional::<std::collections::BTreeSet<String>>(
                platform::config_dir().join("read.json"),
            )
            .is_err()
        {
            self.save_error = true;
            return;
        }
        self.read.extend(keys);
        let known: std::collections::BTreeSet<_> = self
            .notices
            .iter()
            .chain(self.pins.list())
            .flat_map(|n| self.members(n))
            .map(notice_key)
            .collect();
        self.read.retain(|k| known.contains(k));
        self.save_setting(
            platform::config_dir().join("read.json"),
            &serde_json::to_string(&self.read).unwrap_or_default(),
        );
    }
    fn site_error(&mut self, site: Site, error: &str) {
        if error == INVALID_TOKEN {
            self.expired.push(site);
        }
        add_site_error(self.error.get_or_insert_with(String::new), site.name, error);
    }
    fn save_setting(&mut self, path: std::path::PathBuf, value: &str) {
        if !self.preview
            && fs::create_dir_all(path.parent().unwrap())
                .and_then(|_| {
                    reminders::save(&path, value.as_bytes()).map_err(std::io::Error::other)
                })
                .is_err()
        {
            self.save_error = true;
        }
    }
    fn save_cache(&self) {
        if let Some(synced) = self.synced.filter(|_| !self.preview)
            && fs::create_dir_all(platform::data_dir())
                .map_err(|_| ())
                .and_then(|_| {
                    let _guard = reminders::lock().map_err(|_| ())?;
                    let path = cache_path();
                    let disk = fs::read(&path)
                        .ok()
                        .and_then(|b| agenda::unpack(&b))
                        .map(|(_, rows)| rows)
                        .unwrap_or_default();
                    let mut merged = self.items.clone();
                    for item in &mut merged {
                        if matches!(item.status, Status::Pending | Status::Unknown)
                            && let Some(known) = disk
                                .iter()
                                .find(|d| d.key() == item.key())
                                .map(|d| d.status)
                                .filter(|s| !matches!(s, Status::Pending | Status::Unknown))
                        {
                            item.status = known;
                        }
                    }
                    let bytes = agenda::pack(synced, &merged);
                    reminders::save(&path, &bytes).map_err(|_| ())
                })
                .is_err()
        {
            SAVE_FAILED.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }
    // Applies a new choice of sites; hidden rows go at once, missing ones after the sync.
    fn switch_theme(&mut self) {
        self.dark = !self.dark;
        self.save_setting(theme_path(), if self.dark { "dark" } else { "light" });
    }
    fn set_text_scale(&mut self, next: TextScale) -> Task<Msg> {
        if self.text_scale == next {
            return Task::none();
        }
        self.text_scale = next;
        self.save_setting(text_scale_path(), next.key());
        // Iced updates Viewport without emitting Resized on scale_factor changes.
        self.update(Msg::Resize(Size::new(self.width, self.height)))
    }
    // An open window refreshes the list itself, unless the person is in the middle of something.
    fn refresh_due(&self) -> bool {
        let now = Local::now().naive_local();
        let wait = chrono::Duration::minutes(self.sync_minutes.into());
        let idle = !self.busy
            && self.ready()
            && self.submission.is_none()
            && self.editor.is_none()
            && self.connecting.is_none()
            && self.uninstall.is_none();
        idle && self.sites().iter().any(|s| !self.off.contains(s))
            && self.synced.is_none_or(|t| now - t >= wait)
            && self.refreshed.is_none_or(|t| now - t >= wait)
    }
    fn clear_stale_classroom_detail(&mut self) {
        if self.detail.is_some_and(|key| {
            key.0 == agenda::CLASSROOM && !self.items.iter().any(|i| i.key() == key)
        }) {
            self.clear_popup();
        }
    }
    fn refresh_classroom_items(&mut self) {
        if self.preview || !self.ready() {
            return;
        }
        if self.classroom.load(&mut self.items) {
            self.pins = pins::State::new(false);
            self.set_notices(reminders::recent());
            self.completed = agenda::completed().unwrap_or_default();
            self.insight.reset_sources();
            if self
                .reading
                .as_ref()
                .is_some_and(|n| n.3.starts_with("https://classroom.google.com/"))
            {
                self.clear_popup();
            }
        }
        self.clear_stale_classroom_detail();
        self.advance_clock(self.now);
    }
    fn resync(&mut self) -> Task<Msg> {
        self.subjects.reset();
        self.detail = None;
        self.through = None;
        let reload = self.update(Msg::Reload);
        Task::batch([reload, self.check_page()])
    }
    fn update(&mut self, msg: Msg) -> Task<Msg> {
        if matches!(msg, Msg::Exit) {
            // Checked first: can_exit cancels a download.
            if self.submission.as_mut().is_some_and(|f| f.holds_exit()) {
                return Task::none();
            }
            return if self.update.can_exit() {
                quit()
            } else {
                Task::none()
            };
        }
        if matches!(msg, Msg::DismissSplash) {
            self.splash = None;
            return Task::none();
        }
        if matches!(msg, Msg::Escape) && self.splash.take().is_some() {
            return Task::none();
        }
        if self.google_confirm
            && (self.page != Page::Settings
                || matches!(msg, Msg::Close | Msg::Escape | Msg::Settings))
        {
            self.google_confirm = false;
            if matches!(msg, Msg::Escape) {
                return Task::none();
            }
        }

        if self.google_draft.is_some() {
            match msg {
                Msg::Escape => return self.google_action(gcal::Action::Close),
                Msg::Close => return Task::none(),
                _ => {}
            }
        }

        if let Some(panel) = &self.accounts {
            let cancel = panel.confirming();
            match msg {
                Msg::Accounts(_) => {}
                _ if panel.locked() => return Task::none(),
                Msg::Escape | Msg::Close if cancel => {
                    return self.account_action(accounts::Action::Cancel);
                }
                Msg::Escape | Msg::Close => {
                    self.enter_page();
                    return self.account_action(accounts::Action::Close);
                }
                Msg::Settings
                | Msg::SectionShortcut(_)
                | Msg::ChooseSuggestion
                | Msg::Focus
                | Msg::MoveSuggestion(_)
                | Msg::Search(_)
                | Msg::External(_) => return Task::none(),
                _ => {}
            }
        }
        if self.editor.is_some() {
            match msg {
                Msg::Escape => return self.personal_action(personal::Action::Cancel),
                // A stray click beside the form must not throw away what was typed.
                Msg::Close
                | Msg::Settings
                | Msg::SectionShortcut(_)
                | Msg::ChooseSuggestion
                | Msg::Focus
                | Msg::MoveSuggestion(_)
                | Msg::Search(_)
                | Msg::External(_) => return Task::none(),
                _ => {}
            }
        }
        if let Some(quiet) = self.submission.as_ref().map(submission_ui::Flow::quiet) {
            match msg {
                // The detail dialog is still up, so closing it abandons the request.
                Msg::Escape | Msg::Close if quiet => {
                    self.submission = None;
                    if self.again && !self.busy {
                        let next = if matches!(msg, Msg::Close) {
                            Msg::Close
                        } else {
                            Msg::Escape
                        };
                        return Task::batch([self.update(next), self.update(Msg::Reload)]);
                    }
                }
                Msg::Escape | Msg::Close => return self.submit_action(submission_ui::Action::Back),
                Msg::SectionShortcut(_)
                | Msg::Settings
                | Msg::ChooseSuggestion
                | Msg::Focus
                | Msg::MoveSuggestion(_)
                | Msg::External(_)
                | Msg::Guide(_)
                | Msg::Search(_)
                | Msg::Frost(..)
                | Msg::Snapshot(_)
                | Msg::Reload => return Task::none(),
                _ => {}
            }
        }
        if self.ai.open {
            match msg {
                Msg::Escape | Msg::Close => return self.ai_action(mcp_settings::Action::Close),
                Msg::External(_) => self.ai.open = false,
                Msg::SectionShortcut(_)
                | Msg::Settings
                | Msg::ChooseSuggestion
                | Msg::Focus
                | Msg::MoveSuggestion(_)
                | Msg::Search(_) => return Task::none(),
                _ => {}
            }
        }
        if self.feedback.open {
            match msg {
                Msg::Escape | Msg::Close => {
                    return self.feedback_action(feedback::Action::Close);
                }
                Msg::External(_) => self.feedback.open = false,
                Msg::SectionShortcut(_)
                | Msg::Settings
                | Msg::ChooseSuggestion
                | Msg::Focus
                | Msg::MoveSuggestion(_)
                | Msg::Search(_) => return Task::none(),
                _ => {}
            }
        }
        if self.guide.step != 0 {
            match msg {
                Msg::Escape | Msg::Close if self.picker.is_none() => {
                    return self.guide_action(guide::Action::Skip);
                }
                Msg::SectionShortcut(section) if self.guide.step == 5 => {
                    return self.update(Msg::Section(section));
                }
                Msg::SectionShortcut(_)
                | Msg::Focus
                | Msg::Settings
                | Msg::MoveSuggestion(_)
                | Msg::ChooseSuggestion
                | Msg::Search(_) => return Task::none(),
                _ => {}
            }
        }
        if self.guide.visible() {
            match msg {
                Msg::Escape | Msg::Close => return self.guide_action(guide::Action::Close),
                Msg::ChooseSuggestion => return self.guide_action(guide::Action::Next),
                Msg::SectionShortcut(_) | Msg::Focus | Msg::Settings | Msg::MoveSuggestion(_) => {
                    return Task::none();
                }
                _ => {}
            }
        }
        if self.planner
            && self.google_draft.is_none()
            && matches!(msg, Msg::Guide(guide::Action::Prev | guide::Action::Next))
        {
            let step = if matches!(msg, Msg::Guide(guide::Action::Prev)) {
                -1
            } else {
                1
            };
            return self.update(Msg::Shift(step));
        }
        if matches!(msg, Msg::SectionShortcut(_) | Msg::Settings) && self.overlaid() {
            if self.popup.value() || !self.popup.is_animating(self.frame) {
                return Task::none();
            }
            self.clear_popup();
        }
        if matches!(msg, Msg::Section(_) | Msg::Inbox) && self.overlaid() && !self.popup.value() {
            self.clear_popup();
        }
        if self.uninstall.is_some() && matches!(msg, Msg::Close | Msg::Escape) {
            if matches!(self.uninstall, Some(Uninstall::Confirm)) {
                self.uninstall = None;
                self.enter_page();
            }
            return Task::none();
        }
        if matches!(
            self.uninstall,
            Some(Uninstall::Running | Uninstall::Failed(_))
        ) && !matches!(msg, Msg::Uninstalled(_) | Msg::Frame(_) | Msg::Exit)
        {
            return Task::none();
        }
        if self.uninstall.is_some() && matches!(msg, Msg::External(_) | Msg::ChooseSuggestion) {
            return Task::none();
        }
        if self.again
            && self.submission.is_none()
            && matches!(msg, Msg::Loaded(_) | Msg::Checked(..))
        {
            self.busy = false;
            return self.update(Msg::Reload);
        }
        if self.overlaid() && matches!(msg, Msg::Focus | Msg::Search(_)) {
            return Task::none();
        }
        if matches!(msg, Msg::Accounts(_) | Msg::Faculty(_) | Msg::Sync(..)) {
            let _ = self.close_insight();
        }
        if matches!(
            msg,
            Msg::Accounts(accounts::Action::Confirm)
                | Msg::Faculty(_)
                | Msg::Sync(..)
                | Msg::Connected(..)
        ) {
            self.insight.reset_sources();
        }
        match msg {
            Msg::Section(s) if self.page == Page::Agenda && s == self.section => {}
            Msg::Section(_) if self.page == Page::Agenda => {
                let from = self.tab_position();
                self.enter_page();
                self.tab_from = from;
            }
            Msg::Accounts(
                accounts::Action::Open | accounts::Action::Ask(_) | accounts::Action::Cancel,
            )
            | Msg::Feedback(feedback::Action::Open)
            | Msg::AiSettings(mcp_settings::Action::Open) => self.animate(Change::Tool),
            Msg::Accounts(accounts::Action::Close) => self.enter_page(),
            Msg::Day(_) | Msg::Group(_) | Msg::Reset => self.animate(Change::Rows(0)),
            Msg::ToggleMonth | Msg::CalendarView(_) | Msg::PlannerWeek(_) => {
                self.animate(Change::Calendar(0))
            }
            Msg::Shift(step) => self.animate(Change::Calendar(step.signum())),
            Msg::Settings
            | Msg::Inbox
            | Msg::Section(_)
            | Msg::Faculty(_)
            | Msg::Major(_)
            | Msg::Program(_)
            | Msg::Back
            | Msg::Pick(_)
            | Msg::Uninstall => self.enter_page(),
            _ => {}
        }
        match msg {
            Msg::DismissSplash => return Task::none(),
            Msg::AiSettings(action) => {
                if matches!(action, mcp_settings::Action::Open) {
                    self.sync_modal = None;
                }
                return self.ai_action(action);
            }
            Msg::Update(action) => return self.update_action(action),
            Msg::Pins(action) => return self.pin_action(action),
            Msg::Feedback(action) => {
                if matches!(action, feedback::Action::Open) {
                    self.sync_modal = None;
                }
                return self.feedback_action(action);
            }
            Msg::Tab(shift) => {
                if self.editor.is_some() {
                    return self.personal_action(personal::Action::Tab(shift));
                }
                if self.overlaid()
                    && self.google_draft.is_none()
                    && self.submission.is_none()
                    && !self.feedback.open
                    && !self.ai.open
                {
                    return Task::none();
                }
                return if shift {
                    widget::operation::focus_previous()
                } else {
                    widget::operation::focus_next()
                };
            }
            Msg::Unfocus => {
                if self.suggestion.take().is_some() {
                    return self.update(Msg::Focus);
                }
                return Task::none();
            }
            Msg::ClearFilter => {
                self.filter = None;
                self.reset_scroll_fades();
            }
            Msg::Ai(request) => {
                if self.accounts.is_some()
                    || self.editor.is_some()
                    || self.feedback.open
                    || self.guide.step != 0
                    || self.guide.visible()
                    || self.preview
                    || !request.ticket.valid()
                {
                    request.ticket.finish("blocked");
                    return Task::none();
                }
                let open = self.begin_ai(request.key, request.text, request.files, request.ticket);
                if self.submission.is_some() {
                    self.ai.open = false;
                    return Task::batch([open, window::latest().and_then(window::gain_focus)]);
                }
                return open;
            }
            Msg::Insight(a) => return self.insight(a),
            Msg::Submit(submission_ui::Action::Drop(path))
                if self.submission.is_none() && self.scanning_image() =>
            {
                return self.insight(intelligence_ui::Action::Pick(Some(path)));
            }
            Msg::Escape if self.insight.active() && self.chat_available() => {
                return self.dismiss_insight();
            }
            Msg::Submit(action) => return self.submit_action(action),
            Msg::External(link) => {
                self.sync_modal = None;
                if let Some(link) = link {
                    self.show(&link);
                }
                return focus_window_task();
            }
            Msg::Accounts(a) => {
                if matches!(a, accounts::Action::Open) {
                    self.sync_modal = None;
                }
                return self.account_action(a);
            }
            Msg::Personal(a) => return self.personal_action(a),
            Msg::ReadAll => {
                self.mark_read(
                    self.notices
                        .iter()
                        .flat_map(|n| self.members(n))
                        .map(notice_key)
                        .collect(),
                );
                return Task::none();
            }
            Msg::Source(s) => {
                self.source = s;
                self.reset_scroll_fades();
                return top();
            }
            Msg::ShowDone => self.show_done = !self.show_done,
            Msg::FinishTask(id, done) => {
                if !self.finish_task(id, done) {
                    self.error = Some("Không lưu được việc cá nhân.".into());
                }
                return self.check_page();
            }
            Msg::Complete(key, done) => {
                if self.preview {
                    if done {
                        self.completed.insert(key);
                    } else {
                        self.completed.remove(&key);
                    }
                } else {
                    match agenda::set_completed(key, done) {
                        Ok(keys) => self.completed = keys,
                        Err(e) => self.error = Some(e.into()),
                    }
                }
                return self.check_page();
            }
            Msg::Filter(status) => {
                self.filter = if self.filter == Some(status) {
                    None
                } else {
                    Some(status)
                };
            }
            Msg::NoticeDue(value) => self.notice_due = value,
            Msg::NoticeDecision(id, version, action, member) => {
                if self.preview {
                    return Task::none();
                }
                match reminders::grouping::act(&id, &version, action, &member, &self.notice_due) {
                    Ok(()) => {
                        self.clear_popup();
                        self.set_notices(reminders::recent());
                        if let Ok(entries) = personal::load() {
                            self.personal = entries;
                            self.personal_items();
                        }
                        self.error = None;
                    }
                    Err(e) => self.pins.error = Some(e.into()),
                }
                return Task::none();
            }
            Msg::Read(n) => {
                if let Some(notice) = self.notices.get(n) {
                    return self.capture(Overlay::Reader(notice.clone()));
                }
                return Task::none();
            }
            Msg::Forget(n) => {
                if let Some(notice) = self.notices.get(n) {
                    if !self.preview
                        && let Err(e) = reminders::forget(self.members(notice))
                    {
                        self.error = Some(e.into());
                        return Task::none();
                    }
                    self.error = None;
                    self.notices.remove(n);
                    self.mark_read(vec![]);
                }
                return Task::none();
            }
            Msg::ReadPinned(n) => {
                if let Some(notice) = self.pins.list().get(n) {
                    return self.capture(Overlay::Reader(notice.clone()));
                }
                return Task::none();
            }
            Msg::Open(link) => {
                let opened =
                    agenda::browser_url(&link).is_some_and(|url| platform::open_url(&url).is_ok());
                if self.page == Page::Agenda && self.section == NEWS {
                    self.news.failed_link = (!opened).then_some(link);
                } else if !opened {
                    self.error = Some(
                        "Không mở được liên kết. Kiểm tra trình duyệt mặc định của máy.".into(),
                    );
                }
                return Task::none();
            }
            Msg::Frame(at) => {
                self.frame = at;
                if !self.arriving.is_animating(at) {
                    self.change = None;
                }
                if !self.popup.value() && !self.popup.is_animating(at) {
                    self.clear_popup();
                }
                if self.reveal.as_mut().is_some_and(|r| !r.grow(at)) {
                    self.reveal = None;
                }
                if self.splash.as_mut().is_some_and(|s| !s.tick(at, self.dark)) {
                    self.splash = None;
                }
                self.guide.logo_tick(at, self.dark);
                return self.guide.scroll_frame(at);
            }
            Msg::Connect(site) if self.connecting.is_none() && !self.preview && self.ready() => {
                self.connecting = Some(site);
                return worker(
                    move || platform::connect(site),
                    move |result| Msg::Connected(site, result),
                );
            }
            Msg::Connect(_) => return Task::none(),
            // Only the first run goes back: nothing has synced yet.
            Msg::Back => {
                // From the programs go back to the majors, from the majors to the faculties.
                if self.major_asked && !self.studies.faculty.is_some_and(|f| f.majors.len() <= 1) {
                    self.major_asked = false;
                    self.studies.major = None;
                    self.save_setting(platform::config_dir().join("major"), "");
                } else {
                    self.major_asked = false;
                    self.studies = Studies::default();
                }
                self.reset_scroll_fades();
                return top();
            }
            Msg::Faculty(_) | Msg::Major(_) | Msg::Program(_) => {
                self.picker = None;
                let before = self.sites();
                let profile = self.studies;
                let dir = platform::config_dir();
                match msg {
                    Msg::Faculty(f) if self.studies.faculty != Some(f) => {
                        let major = (f.majors.len() == 1).then(|| f.majors[0]);
                        let available = f.available_programs(major);
                        let program = (available.len() == 1).then(|| available[0]);
                        self.major_asked = major.is_some();
                        self.studies = Studies {
                            faculty: Some(f),
                            major,
                            program,
                        };
                        self.save_setting(dir.join("program"), program.map_or("", |p| p.key));
                        self.save_setting(dir.join("major"), major.map_or("", |m| m.0));
                        self.save_setting(dir.join("faculty"), f.key);
                    }
                    Msg::Major(major) => {
                        self.major_asked = true;
                        let was_none = self.studies.program.is_none();
                        self.studies.major = major;
                        self.save_setting(dir.join("major"), major.map_or("", |m| m.0));
                        if profile.major != major
                            && let Some(p) = crate::preferred_program(major)
                        {
                            self.studies.program = Some(p);
                            self.save_setting(dir.join("program"), p.key);
                        } else if let (Some(f), Some(p)) =
                            (self.studies.faculty, self.studies.program)
                            && !f.offers(major, p)
                        {
                            self.studies.program = None;
                            self.save_setting(dir.join("program"), "");
                        }
                        if let Some(f) = self.studies.faculty
                            && self.studies.program.is_none()
                            && (was_none || f.key != FACULTIES[0].key)
                        {
                            let available = f.available_programs(major);
                            if available.len() == 1 {
                                let program = available[0];
                                self.studies.program = Some(program);
                                self.save_setting(dir.join("program"), program.key);
                            }
                        }
                    }
                    Msg::Program(program) => {
                        self.studies.program = Some(program);
                        self.save_setting(dir.join("program"), program.key);
                    }
                    _ => {}
                }
                let changed = profile != self.studies;
                if changed {
                    self.news.invalidate_profile();
                    if !self.preview {
                        let portal = portal::active_load(&self.studies);
                        self.exams.portal = portal.exams.clone();
                        self.exams.merge_portal();
                        self.portal = portal;
                        self.scanned.clear();
                        self.scan_changes();
                        self.refresh_classroom_items();
                    }
                }
                let reload = if self.sites() == before {
                    Task::none()
                } else {
                    self.resync()
                };
                let reload = if changed {
                    Task::batch([
                        reload,
                        self.start_exams(false),
                        self.start_news(),
                        self.detect_intake(),
                        self.sync_school(),
                    ])
                } else {
                    Task::batch([reload, self.fetch_school(school::Kind::Curriculum)])
                };
                return if self.page == Page::Settings {
                    reload
                } else {
                    self.reset_scroll_fades();
                    Task::batch([reload, top()])
                };
            }
            Msg::Sync(site, on) => {
                self.frame = Instant::now();
                for (known, switch_) in SITES.iter().zip(&mut self.switches) {
                    if *known == site {
                        flip(switch_, on, self.frame);
                    }
                }
                self.off.retain(|s| *s != site);
                if !on {
                    self.off.push(site);
                }
                let keys: Vec<_> = self.off.iter().map(|s| s.key).collect();
                self.save_setting(crate::off_path(), &keys.join("\n"));
                self.news.invalidate_profile();
                return Task::batch([self.resync(), self.start_exams(false), self.detect_intake()]);
            }
            Msg::Connected(site, result) => {
                self.connecting = None;
                if let Err(e) = result {
                    self.error = Some(format!("{}: {e}", site.name));
                    return Task::none();
                }
                crate::submission::invalidate_web_cache(site);
                crate::login::clear_courses_profile(site);
                self.news.invalidate_profile();
                self.subjects.reset();
                if !self.preview {
                    self.pins = pins::State::new(false);
                    self.set_notices(reminders::recent());
                    if self.reading.is_some() {
                        self.clear_popup();
                    }
                }
                let reload = if self.busy {
                    self.again = true;
                    Task::none()
                } else {
                    self.update(Msg::Reload)
                };
                #[cfg(all(target_os = "linux", not(test)))]
                if !self.preview {
                    platform::focus_app();
                }
                return Task::batch([
                    reload,
                    self.start_exams(false),
                    self.detect_intake(),
                    self.start_news(),
                    focus_window_task(),
                ]);
            }
            Msg::Reload if !self.busy && !self.preview && self.ready() => {
                self.busy = true;
                self.rechecking = false;
                self.refreshed = Some(Local::now().naive_local());
                self.again = false;
                self.error = None;
                let used = SITES.map(|site| self.uses(site));
                let load = worker(
                    move || {
                        let sites: Vec<_> = SITES
                            .into_iter()
                            .zip(used)
                            .filter_map(|(s, yes)| yes.then_some(s))
                            .collect();
                        let mut results = crate::across_sites(&sites, agenda::load).into_iter();
                        let _ = std::thread::Builder::new().spawn(move || {
                            crate::submission::keep_alive_web_sessions(&sites);
                        });
                        Ok(used.map(|yes| {
                            if yes {
                                results.next().unwrap()
                            } else {
                                Ok(None)
                            }
                        }))
                    },
                    Msg::Loaded,
                );
                let intake = if self.news.year.is_none() && self.studies.major.is_some() {
                    self.detect_intake()
                } else {
                    Task::none()
                };
                return Task::batch([
                    load,
                    intake,
                    self.classroom.update(gcal::classroom::Action::Sync),
                ]);
            }
            Msg::Reload => {
                self.again = self.busy;
                return Task::none();
            }
            Msg::Loaded(Ok(results)) => {
                // Animate rows of a site that was not showing; a refresh must not flash the list.
                let now = Local::now().naive_local();
                let arrived: Vec<_> = SITES
                    .into_iter()
                    .zip(&results)
                    .filter(|(site, result)| {
                        matches!(result, Ok(Some(data)) if data.items.iter().any(|i| i.due > now))
                            && !self.items.iter().any(|i| i.site == *site)
                    })
                    .map(|(site, _)| site)
                    .collect();
                if self.page == Page::Agenda && self.section == ASSIGNMENTS && !arrived.is_empty() {
                    self.animate(Change::Sites(arrived));
                }
                let old = std::mem::take(&mut self.items);
                self.stale.clear();
                self.disconnected.clear();
                self.expired.clear();
                for (site, result) in SITES.into_iter().zip(results) {
                    match result {
                        Ok(Some(agenda::Loaded {
                            mut items,
                            quiz_missing,
                        })) => {
                            if quiz_missing && self.uses(site) {
                                self.site_error(
                                    site,
                                    "Chưa lấy được hạn Quiz. Bạn xem Quiz trực tiếp trên Courses.",
                                );
                                items.extend(
                                    old.iter().filter(|i| i.site == site && i.quiz()).cloned(),
                                );
                            }
                            // Keep the known status on screen until the new check finishes.
                            for item in items.iter_mut().filter(|i| i.status == Status::Pending) {
                                if let Some(last) = old.iter().find(|o| o.key() == item.key())
                                    && last.status != Status::Pending
                                {
                                    item.status = last.status;
                                    self.stale.push(item.key());
                                }
                            }
                            self.items.extend(items);
                            self.synced = Some(Local::now().naive_local());
                        }
                        Ok(None) => {
                            if self.uses(site) {
                                self.disconnected.push(site)
                            }
                        }
                        Err(e) => {
                            // A failed refresh keeps what that site already showed.
                            if e != INVALID_TOKEN {
                                self.items
                                    .extend(old.iter().filter(|i| i.site == site).cloned());
                            }
                            if self.uses(site) {
                                self.site_error(site, e);
                            }
                        }
                    }
                }
                self.personal_items();
                self.refresh_classroom_items();
                self.check_exam_login();
                self.busy = false;
                self.rechecking = false;
                self.advance_clock(Local::now().naive_local());
                self.save_cache();
                if self.guide.step == 2
                    && self.error.is_none()
                    && self.sites().iter().any(|&s| self.uses(s))
                    && !SITES.into_iter().any(|s| self.waiting(s))
                {
                    return Task::batch([
                        self.check_page(),
                        self.guide_action(guide::Action::Forward),
                    ]);
                }
                // The list may be in use already, so keep its place and any open dialog.
                return Task::batch([self.check_page(), self.suggest_tasks()]);
            }
            Msg::Loaded(Err(e)) => {
                self.error = Some(e.into());
                self.busy = false;
                self.rechecking = false;
                return Task::none();
            }
            Msg::Checked(site, Err(e)) => {
                self.busy = false;
                self.rechecking = false;
                self.site_error(site, e);
                self.stale.retain(|key| key.0 != site);
                for item in &mut self.items {
                    if item.site == site && item.status == Status::Pending {
                        item.status = Status::Unknown;
                    }
                }
                return self.check_page();
            }
            Msg::Checked(site, Ok(states)) => {
                self.busy = false;
                self.rechecking = false;
                let mut submitted = false;
                let query = self.assignment_query();
                for (id, status) in states {
                    self.stale.retain(|key| *key != (site, id));
                    if let Some(idx) = self.items.iter().position(|i| i.key() == (site, id)) {
                        let item = &self.items[idx];
                        submitted |= status == Status::Submitted
                            && matches!(item.status, Status::Open | Status::Draft)
                            && self.loaded(item)
                            && self.in_scope(item, &query);
                        self.items[idx].status = status
                    }
                }
                if submitted
                    && self.page == Page::Agenda
                    && self.section == ASSIGNMENTS
                    && motion_allowed()
                {
                    self.frame = Instant::now();
                    self.arriving = appear(self.frame, 680, Easing::Linear);
                    self.change = Some(Change::Submitted);
                }
                self.save_cache();
                return self.check_page();
            }
            Msg::Opened(id, size) => {
                let watch = window::run(id, platform::watch_input).discard();
                return Task::batch([watch, self.update(Msg::Resize(size))]);
            }
            Msg::Resize(size) => {
                // Iced reports sizes in the previous viewport's logical units.
                let width = size.width * self.display_scale;
                let height = size.height * self.display_scale;
                self.display_scale = self.text_scale.fit(width, height);
                let size = Size::new(width / self.display_scale, height / self.display_scale);
                let width_changed = (size.width - self.width).abs() > 1.0;
                self.reveal = None;
                self.frost = None;
                self.reset_scroll_fades();
                self.width = size.width;
                self.height = size.height;
                if width_changed {
                    self.news.clear_layout_cache();
                }
                return Task::batch([self.check_page(), self.start_news()]);
            }
            Msg::Scroll(cursor, above, remaining) => {
                self.above = above.max(0.);
                self.below = remaining.max(0.);
                let Some(cursor) = cursor else {
                    return Task::none();
                };
                if self.section != ASSIGNMENTS || remaining > 300. || self.through != Some(cursor) {
                    return Task::none();
                }
                let query = self.assignment_query();
                let shown = self
                    .items
                    .iter()
                    .take_while(|i| self.loaded(i))
                    .filter(|i| self.in_scope(i, &query))
                    .count();
                self.extend_page();
                if self.through != Some(cursor) {
                    self.animate(Change::Rows(shown));
                }
                return self.check_page();
            }
            Msg::Tick => {
                self.save_error |= SAVE_FAILED.swap(false, std::sync::atomic::Ordering::Relaxed);
                let mut tasks = vec![];
                if !self.preview {
                    self.expire_cached(Local::now().naive_local());
                    if self.editor.is_none()
                        && personal::modified() != self.personal_mtime
                        && let Ok(entries) = personal::load()
                    {
                        self.personal = entries;
                        self.personal_mtime = personal::modified();
                        self.personal_error = false;
                        self.personal_items();
                    }
                    if let Ok(notices) = reminders::try_recent() {
                        self.set_notices(notices);
                        tasks.push(self.suggest_tasks());
                    }
                    self.checked = reminders::last_check();
                    self.scan_changes();
                    if self.accounts.is_none() && self.uninstall.is_none() {
                        tasks.push(self.ensure_subjects());
                        if self.refresh_due() {
                            tasks.push(self.update(Msg::Reload));
                        }
                    }
                }
                if self.accounts.is_none() && self.uninstall.is_none() {
                    tasks.push(self.check_page());
                    if !self.preview && self.ready() && self.exams.due() {
                        tasks.push(self.exam_action(exams::Action::Retry));
                    }
                    tasks.push(self.google_tick());
                    if !self.preview && self.ready() && !self.classroom.busy() {
                        self.refresh_classroom_items();
                        tasks.push(self.classroom.tick(self.sync_minutes));
                    }
                }
                return Task::batch(tasks);
            }
            #[cfg(debug_assertions)]
            Msg::Shot(shot) => return self.shot(shot),
            Msg::Portal(None) => {
                if self.preview || self.portal_busy {
                    return Task::none();
                }
                let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
                self.portal_busy = true;
                self.portal_cancel = Some(cancel.clone());
                self.portal_error = None;
                let sites = crate::synced_sites(&self.studies, &self.off);
                let now = self.now;
                let flag = cancel.clone();
                let done_flag = cancel;
                return worker(
                    move || {
                        let data = portal::fetch(sites, now, flag.clone())?;
                        if flag.load(std::sync::atomic::Ordering::Relaxed) {
                            return Err(portal::CANCELLED);
                        }
                        portal::save(&data)?;
                        Ok(data)
                    },
                    move |r| Msg::Portal(Some((done_flag.clone(), r))),
                );
            }
            Msg::PortalCancel => {
                if let Some(cancel) = self.portal_cancel.take() {
                    cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                }
                self.portal_busy = false;
                return Task::none();
            }
            Msg::Adjust(action) => return self.adjust_action(action),
            Msg::Portal(Some((tag, result))) => {
                if !self
                    .portal_cancel
                    .as_ref()
                    .is_some_and(|cur| std::sync::Arc::ptr_eq(cur, &tag))
                {
                    return Task::none();
                }
                self.portal_busy = false;
                self.portal_cancel = None;
                match result {
                    Ok(data) => {
                        self.exams.portal = data.exams.clone();
                        self.exams.merge_portal();
                        self.portal = data;
                        // Classes changed, so every notice is read again against them.
                        self.scanned.clear();
                        self.scan_changes();
                        if self.guide.step == 3 {
                            return self.guide_action(guide::Action::Forward);
                        }
                    }
                    Err(e) if e != portal::CANCELLED => self.portal_error = Some(e),
                    Err(_) => {}
                }
                return Task::none();
            }
            Msg::SyncEvery(minutes) => {
                if reminders::SYNC_CHOICES.contains(&minutes) {
                    self.sync_minutes = minutes;
                    self.save_setting(
                        platform::config_dir().join("sync-minutes"),
                        &minutes.to_string(),
                    );
                }
                return Task::none();
            }
            Msg::MoveSuggestion(step) => {
                if let Some(index) = self.suggestion {
                    let last = self.suggestions().len().saturating_sub(1);
                    self.suggestion = Some(index.min(last).saturating_add_signed(step).min(last));
                }
                return Task::none();
            }
            Msg::ChooseSuggestion => {
                if let Some(index) = self.suggestion {
                    let rows = self.suggestions();
                    if let Some(item) = rows.get(index).or_else(|| rows.last()) {
                        return self.update(Msg::Detail(item.key()));
                    }
                }
                return Task::none();
            }
            Msg::CopyArticle => return iced::clipboard::write(self.copy.1.text()),
            Msg::CopyText(action) => {
                if !action.is_edit() {
                    self.copy.1.perform(action);
                }
            }
            Msg::DismissSuggestions => {
                self.suggestion = None;
                return Task::none();
            }
            // From the large calendar the work opens in its place, over the same veil.
            Msg::Detail(id) if self.planner => {
                self.planner = false;
                self.planner_back = true;
                self.google_draft = None;
                self.detail = Some(id);
                return self.check_page();
            }
            Msg::Detail(id) => return self.capture(Overlay::Detail(id)),
            Msg::Uninstall => {
                if self.page == Page::Settings && !crate::flatpak() {
                    self.uninstall = Some(Uninstall::Confirm);
                }
                return Task::none();
            }
            Msg::ConfirmUninstall => {
                if matches!(self.uninstall, Some(Uninstall::Confirm)) && !self.any_worker_busy() {
                    if self.preview {
                        self.uninstall = None;
                    } else {
                        self.cancel_background_waits();
                        self.uninstall = Some(Uninstall::Running);
                        return worker(
                            || {
                                *UNINSTALLING.lock().unwrap_or_else(|e| e.into_inner()) = true;
                                exams::stop_saves();
                                Ok(platform::uninstall())
                            },
                            Msg::Uninstalled,
                        );
                    }
                }
                return Task::none();
            }
            Msg::Maintained(result) => {
                if let Err(error) = result {
                    self.error = Some(error.into());
                }
                return Task::none();
            }
            Msg::Uninstalled(result) => {
                let errors = result.unwrap_or_else(|e| vec![e.into()]);
                if errors.is_empty() {
                    return quit();
                }
                *UNINSTALLING.lock().unwrap_or_else(|e| e.into_inner()) = false;
                exams::resume_saves();
                self.uninstall = Some(Uninstall::Failed(errors.join("\n")));
                return Task::none();
            }
            Msg::Guide(action) => return self.guide_action(action),
            Msg::Subjects(action) => return self.subject_action(action),
            Msg::DismissSaveError => {
                self.save_error = false;
                return Task::none();
            }
            Msg::Classroom(action) => {
                let finished = matches!(action, gcal::classroom::Action::Done(..));
                if self.preview || (!self.ready() && !finished) {
                    return Task::none();
                }
                let was_connected = self.classroom.connected();
                let task = self.classroom.update(action);
                if finished {
                    self.refresh_classroom_items();
                    self.sync_subjects_after_classroom();
                    if was_connected
                        && !self.classroom.connected()
                        && self.sync_modal
                            == Some(sync_ui::Modal::Source(sync_ui::Source::Classroom))
                    {
                        self.sync_modal = Some(sync_ui::Modal::Catalog);
                    }
                    return Task::batch([task, self.check_page()]);
                }
                return task;
            }
            Msg::SyncHub(action) => {
                match action {
                    sync_ui::Action::Open(modal) => {
                        if self.sync_modal.is_none() {
                            return self.capture(Overlay::Sync(modal));
                        }
                        self.sync_modal = Some(modal);
                    }
                    sync_ui::Action::Close if self.guide.step == 0 => {
                        self.frame = Instant::now().max(self.frame);
                        flip(&mut self.popup, false, self.frame);
                        if !self.popup.is_animating(self.frame) {
                            self.clear_popup();
                        }
                    }
                    sync_ui::Action::Close => {}
                }
                return Task::none();
            }
            Msg::Google(action) => {
                let connecting = self.google_waiting.is_some();
                let task = self.google_action(action);
                if self.guide.step == 4
                    && connecting
                    && self
                        .google
                        .as_ref()
                        .is_some_and(|s| !s.book.account.is_empty())
                    && !self.google_busy
                    && self.google_error.is_none()
                {
                    return Task::batch([task, self.guide_action(guide::Action::Forward)]);
                }
                return task;
            }
            Msg::Exit => return quit(),
            Msg::Pick(picker) => {
                self.picker = Some(picker);
                if self.guide.step != 0 {
                    self.reset_scroll_fades();
                    return top();
                }
                return Task::none();
            }
            Msg::Close | Msg::Escape if self.picker.is_some() => {
                self.picker = None;
                self.enter_page();
                return Task::none();
            }
            Msg::Close | Msg::Escape if self.sync_modal.is_some() && self.guide.step == 0 => {
                return self.update(Msg::SyncHub(sync_ui::Action::Close));
            }
            Msg::Close if self.page == Page::Settings => return self.update(Msg::Settings),
            Msg::Close if self.planner_back && self.detail.is_some() => {
                self.planner_back = false;
                self.detail = None;
                self.planner = true;
                return Task::none();
            }
            Msg::Close => {
                self.frame = Instant::now().max(self.frame);
                flip(&mut self.popup, false, self.frame);
                if !self.popup.is_animating(self.frame) {
                    self.clear_popup();
                }
                return Task::none();
            }
            Msg::Escape if self.overlaid() => {
                return self.update(Msg::Close);
            }
            Msg::Escape if self.page == Page::Settings => return self.update(Msg::Settings),
            Msg::Escape if self.page == Page::Inbox => {
                if self.alerts.editing {
                    self.alerts.editing = false;
                    self.reset_scroll_fades();
                    self.enter_page();
                    return if self.alerts.from_settings {
                        self.alerts.from_settings = false;
                        self.page = Page::Settings;
                        Task::none()
                    } else {
                        top()
                    };
                }
                self.page = Page::Agenda;
                self.reset_scroll_fades();
                self.enter_page();
                return Task::none();
            }
            Msg::Escape
                if self.page == Page::Agenda
                    && self.section == EXAMS
                    && self.exams.cancel_edit() =>
            {
                return Task::none();
            }
            Msg::Escape
                if self.page == Page::Agenda
                    && self.section == SUBJECTS
                    && self.subjects.cancel_prompt() =>
            {
                return Task::none();
            }
            Msg::Escape
                if self.page == Page::Agenda
                    && self.section == SUBJECTS
                    && self.subjects.selected() =>
            {
                return self.subject_action(subjects::Action::Back);
            }
            Msg::Escape if self.suggestion.take().is_some() => {
                // TextInput unfocuses itself on Escape.
                return self.update(Msg::Focus);
            }
            Msg::Escape => {
                let clear = if self.query.is_empty() {
                    Task::none()
                } else {
                    self.update(Msg::Search(String::new()))
                };
                return Task::batch([clear, widget::operation::focus("unfocused")]);
            }
            Msg::Focus => {
                let focus = widget::operation::focus("search");
                return if self.page == Page::Settings {
                    Task::batch([self.update(Msg::Settings), focus])
                } else {
                    focus
                };
            }
            // The picture of the old theme is taken before anything changes.
            Msg::Toggle if self.reveal.is_none() && motion_allowed() => {
                return window::latest()
                    .and_then(window::screenshot)
                    .map(Msg::Snapshot);
            }
            Msg::Toggle => {
                self.reveal = None;
                self.switch_theme();
                return Task::none();
            }
            Msg::TextScale(scale) => return self.set_text_scale(scale),
            Msg::Zoom(delta) => return self.set_text_scale(self.text_scale.step(delta)),
            Msg::Snapshot(shot) => {
                // The theme button sits one button in from the right end of the centred header bar.
                let bar = (self.width - 2. * f32::from(self.pad())).min(HEADER_MAX);
                let y = if self.save_error { 78. } else { 37.5 };
                let button = ((self.width + bar) / 2. - 70., y);
                self.switch_theme();
                self.frame = Instant::now();
                if self.reveal.take().is_none()
                    && (shot.size.width as f32 / shot.scale_factor - self.width).abs() <= 1.
                    && (shot.size.height as f32 / shot.scale_factor - self.height).abs() <= 1.
                {
                    self.reveal = Some(Reveal::new(shot, button, self.frame));
                }
                return Task::none();
            }
            Msg::Frost(overlay, shot) => {
                let is_sync = matches!(overlay, Overlay::Sync(_));
                if (self.page == Page::Settings) != is_sync {
                    return Task::none();
                }
                if self.overlaid() {
                    if !self.popup.value() {
                        self.clear_popup();
                    } else {
                        return Task::none();
                    }
                }
                self.suggestion = None;
                self.frame = Instant::now();
                self.popup = appear(self.frame, FADE, Easing::EaseOutCubic);
                self.frost = shot.as_ref().map(reveal::frost);
                match overlay {
                    Overlay::Detail(id) => {
                        self.detail = Some(id);
                        return self.check_page();
                    }
                    Overlay::Reader(notice) => self.reading = Some(notice),
                    Overlay::Calendar => self.planner = true,
                    Overlay::Sync(modal) => self.sync_modal = Some(modal),
                }
                return Task::none();
            }
            Msg::Settings => {
                self.suggestion = None;
                self.sync_modal = None;
                self.reset_scroll_fades();
                if self.page == Page::Settings {
                    self.page = self.under;
                } else {
                    self.under = self.page;
                    self.page = Page::Settings;
                }
            }
            Msg::Inbox => {
                self.alerts.editing = false;
                self.alerts.from_settings = false;
                self.pins.show = false;
                self.pins.error = None;
                self.suggestion = None;
                self.reset_scroll_fades();
                self.page = if self.page == Page::Inbox {
                    Page::Agenda
                } else {
                    Page::Inbox
                };
                if self.preview {
                    self.notices = preview::notices()
                } else {
                    self.set_notices(reminders::recent())
                }
            }
            Msg::Reset => {
                self.filter = None;
                self.page = Page::Agenda;
                self.query.clear();
                self.suggestion = None;
                self.calendar_date = self.now.date();
                self.day = None;
                self.reset_scroll_fades();
            }
            Msg::ToggleMonth => self.show_month = !self.show_month,
            Msg::CalendarView(week) => {
                self.calendar_week = week;
                self.planner_due_expanded = false;
                self.planner_above = 0.;
                self.planner_below = 0.;
                self.save_setting(
                    platform::config_dir().join("calendar-view"),
                    if week { "week" } else { "month" },
                );
            }
            Msg::Planner => {
                self.planner_due_expanded = false;
                self.planner_above = 0.;
                self.planner_below = 0.;
                return self.capture(Overlay::Calendar);
            }
            Msg::PlannerToday => {
                self.calendar_date = self.now.date();
                self.day = None;
                self.planner_due_expanded = false;
                self.planner_above = 0.;
                self.planner_below = 0.;
                self.animate(Change::Calendar(0));
            }
            Msg::PlannerWeek(day) => {
                self.calendar_date = day;
                self.planner_due_expanded = false;
                self.planner_above = 0.;
                self.planner_below = 0.;
                if !self.calendar_week {
                    return self.update(Msg::CalendarView(true));
                }
            }
            Msg::PlannerDay(day) => {
                let close = self.update(Msg::Close);
                self.page = Page::Agenda;
                self.section = ASSIGNMENTS;
                self.day = Some(day);
                self.calendar_date = day;
                self.show_month = false;
                self.reset_scroll_fades();
                self.animate(Change::Rows(0));
                return Task::batch([close, self.check_page()]);
            }
            Msg::PlannerExams => {
                let close = self.update(Msg::Close);
                return Task::batch([close, self.update(Msg::Section(EXAMS))]);
            }
            Msg::PlannerToggleDue => {
                self.planner_due_expanded = !self.planner_due_expanded;
                self.planner_above = 0.;
                self.planner_below = 0.;
            }
            Msg::PlannerScroll(above, below) => {
                self.planner_above = above;
                self.planner_below = below;
            }
            Msg::Shift(n) => {
                let next = if self.week_mode() {
                    self.calendar_date
                        .checked_add_signed(chrono::Duration::weeks(i64::from(n)))
                } else if n > 0 {
                    first(self.calendar_date).checked_add_months(Months::new(1))
                } else {
                    first(self.calendar_date).checked_sub_months(Months::new(1))
                };
                if let Some(m) = next.filter(|m| (1..=9999).contains(&m.year())) {
                    self.calendar_date = if !self.week_mode() && first(m) == first(self.now.date())
                    {
                        self.now.date()
                    } else {
                        m
                    };
                    self.day = None;
                    self.planner_due_expanded = false;
                    self.planner_above = 0.;
                    self.planner_below = 0.;
                }
            }
            Msg::School(action) => return self.school_action(action),
            Msg::Exam(action) => return self.exam_action(action),
            Msg::Alerts(action) => {
                if matches!(action, notification_settings::Action::Tab(true)) {
                    self.sync_modal = None;
                }
                return self.alert_action(action);
            }
            Msg::News(action) => return self.news_action(action),
            Msg::SectionShortcut(section) => {
                if self.page != Page::Settings && !self.preview && !self.ready() {
                    return Task::none();
                }
                return self.update(Msg::Section(section));
            }
            Msg::Section(section) => {
                let from_other_page = self.page != Page::Agenda;
                self.page = Page::Agenda;
                self.suggestion = None;
                self.reset_scroll_fades();
                if section != self.section {
                    self.query.clear();
                }
                self.section = section;
                if from_other_page {
                    self.tab_from = tab_index(section);
                }
                if self.guide.step == 0 {
                    self.section_tip(section);
                    self.save_setting(platform::config_dir().join("section"), section.0);
                }
            }
            Msg::Group(group) => {
                self.group = group;
                self.reset_scroll_fades();
                self.save_setting(
                    platform::config_dir().join("group"),
                    match group {
                        Group::Course => "course",
                        Group::Date => "date",
                    },
                );
            }
            Msg::Day(d) => {
                self.page = Page::Agenda;
                if self.section == TODAY {
                    self.section = ASSIGNMENTS;
                }
                self.day = (self.day != Some(d)).then_some(d);
                self.calendar_date = d;
                self.show_month = false;
                self.reset_scroll_fades();
            }
            Msg::Search(q) => {
                self.page = Page::Agenda;
                self.reset_scroll_fades();
                // Search looks through assignments, so typing on Today moves there.
                if self.section == TODAY && !q.trim().is_empty() {
                    self.section = ASSIGNMENTS;
                }
                let suggest = self.section == ASSIGNMENTS && !q.trim().is_empty();
                if suggest && self.suggestion.is_none() {
                    self.animate(Change::Suggestions);
                }
                self.suggestion = suggest.then_some(0);
                self.query = q;
                if self.section == SUBJECTS && self.subjects.selected() {
                    return self.subject_action(subjects::Action::Back);
                }
            }
        }
        if self.page != Page::Settings {
            self.picker = None;
            self.uninstall = None;
        }
        if !self.overlaid() {
            self.frost = None;
        }
        self.through = None;
        self.news.reset_scroll();
        let refresh = if self.section == EXAMS && self.page == Page::Agenda && self.exams.due() {
            self.exam_action(exams::Action::Retry)
        } else {
            Task::none()
        };
        let mut tasks = vec![
            refresh,
            self.ensure_subjects(),
            self.start_news(),
            self.check_page(),
        ];
        if !self.overlaid() {
            tasks.push(widget::operation::snap_to(
                "book",
                widget::operation::RelativeOffset::START,
            ));
            tasks.push(widget::operation::snap_to(
                "side",
                widget::operation::RelativeOffset::START,
            ));
        }
        Task::batch(tasks)
    }
    fn article_text(&self) -> &str {
        if let Some((.., content)) = &self.reading {
            if content.is_empty() {
                "Không có nội dung."
            } else {
                content
            }
        } else if let Some(i) = self.items.iter().find(|i| Some(i.key()) == self.detail) {
            if i.description.is_empty() {
                "Không có mô tả."
            } else {
                &i.description
            }
        } else {
            ""
        }
    }
    fn sync_copy(&mut self) {
        if self.copy.0 != self.article_text() {
            let text = self.article_text().to_owned();
            let readable = agenda::readable_text(&text);
            self.copy = (text, text_editor::Content::with_text(&readable));
        }
    }
    // Text that can be selected and copied but not changed.
    fn copyable(&self, p: Colors, article: &reminders::Article) -> El<'_> {
        if article.has_links() {
            let parts = article.parts();
            if parts.iter().any(|(_, url)| url.is_some()) {
                let spans = parts
                    .into_iter()
                    .map(|(value, url)| {
                        let span = widget::span(value);
                        match url {
                            Some(link) => span.color(p.blue).underline(true).link(link),
                            None => span.color(p.ink),
                        }
                    })
                    .collect::<Vec<_>>();
                return column![
                    widget::rich_text(spans)
                        .wrapping(text::Wrapping::WordOrGlyph)
                        .size(16)
                        .on_link_click(Msg::Open),
                    p.text_action(label("Sao chép nội dung", 14, p.blue), Msg::CopyArticle),
                ]
                .spacing(8)
                .into();
            }
        }
        text_editor(&self.copy.1)
            .on_action(Msg::CopyText)
            .size(16)
            .padding(0)
            // Iced treats this finite height as unbounded and passes wheel events
            // to the parent scrollable while still laying out selectable text.
            .max_height(i32::MAX as f32)
            .style(move |_, _| text_editor::Style {
                background: CLEAR.into(),
                border: border::rounded(0),
                placeholder: p.muted,
                value: p.ink,
                selection: p.selection,
            })
            .into()
    }
    fn overlaid(&self) -> bool {
        self.detail.is_some() || self.reading.is_some() || self.planner || self.sync_modal.is_some()
    }
    fn clear_popup(&mut self) {
        self.planner = false;
        self.planner_back = false;
        self.planner_due_expanded = false;
        self.planner_above = 0.;
        self.planner_below = 0.;
        self.google_draft = None;
        self.sync_modal = None;
        self.frost = None;
        self.reading = None;
        self.detail = None;
    }
    fn capture(&mut self, overlay: Overlay) -> Task<Msg> {
        self.reveal = None;
        if let Overlay::Reader(n) = &overlay {
            self.notice_due = self.card(n).map(|c| c.due.clone()).unwrap_or_default();
            self.mark_read(self.members(n).iter().map(notice_key).collect());
        }
        if self.preview {
            return self.update(Msg::Frost(overlay, None));
        }
        window::latest()
            .then(|id| match id {
                Some(id) => window::screenshot(id).map(Some),
                None => Task::done(None),
            })
            .map(move |shot| Msg::Frost(overlay.clone(), shot))
    }
    fn expire_cached(&mut self, now: NaiveDateTime) {
        let before = self.items.len();
        self.advance_clock(now);
        if before != self.items.len() {
            self.save_cache();
        }
        self.expire_exams();
    }
    fn advance_clock(&mut self, now: NaiveDateTime) {
        if self.day.is_none() && self.calendar_date == self.now.date() {
            self.calendar_date = now.date();
        }
        self.now = now;
        self.items.retain(|i| today::keep(i, now));
        if self
            .detail
            .is_some_and(|id| !self.items.iter().any(|i| i.key() == id))
        {
            self.detail = None;
            self.frost = None;
        }
    }
    fn assignment_query(&self) -> String {
        if self.section == ASSIGNMENTS {
            normalize(&self.query)
        } else {
            String::new()
        }
    }
    fn display_status(&self, i: &Item) -> Status {
        if self.completed.contains(&i.completion_key()) {
            Status::Submitted
        } else {
            bucket(i)
        }
    }
    fn in_scope(&self, item: &Item, query: &str) -> bool {
        if self.section == ASSIGNMENTS
            && self.filter.is_none()
            && self.display_status(item) == Status::Submitted
        {
            return false;
        }
        self.day.is_none_or(|day| day == item.due.date()) && self.matches(item, query)
    }
    fn loaded(&self, item: &Item) -> bool {
        self.through.is_some_and(|cursor| item.cursor() <= cursor)
    }
    fn extend_page(&mut self) {
        let query = self.assignment_query();
        let start = self
            .items
            .partition_point(|i| self.through.is_some_and(|cursor| i.cursor() <= cursor));
        if let Some(last) = self.items[start..]
            .iter()
            .filter(|i| self.in_scope(i, &query))
            .take(PAGE_SIZE)
            .last()
        {
            self.through = Some(last.cursor());
        }
    }
    fn check_page(&mut self) -> Task<Msg> {
        let query = self.assignment_query();
        // Fill tall windows and replace rows removed by status updates or expiry.
        let min_rows = if self.section == ASSIGNMENTS
            && (self.group == Group::Course || self.filter.is_some())
        {
            self.items.len()
        } else {
            PAGE_SIZE.max((self.height / 64.).ceil() as usize)
        };
        let minimum = self
            .items
            .iter()
            .filter(|i| self.in_scope(i, &query))
            .take(min_rows)
            .last()
            .map(Item::cursor);
        self.through = self.through.max(minimum);
        if self.busy || self.preview || self.submission.is_some() {
            return Task::none();
        }
        let mut pending: Vec<_> = self
            .items
            .iter()
            .filter(|i| {
                i.site != agenda::CLASSROOM
                    && self.uses(i.site)
                    && ((i.status == Status::Pending
                        && (i.due <= self.now || (self.loaded(i) && self.in_scope(i, &query))))
                        || self.stale.contains(&i.key()))
            })
            .collect();
        // Unchecked rows come first; the rest already show their last known status.
        pending.sort_by_key(|i| (Some(i.key()) != self.detail, i.status != Status::Pending));
        if pending.is_empty() {
            return Task::none();
        }
        let site = pending[0].site;
        let ids: Vec<_> = pending
            .into_iter()
            .filter(|i| i.site == site)
            .take(4)
            .map(|i| (i.id, i.team))
            .collect();
        self.rechecking =
            self.synced.is_some() && ids.iter().all(|(id, _)| self.stale.contains(&(site, *id)));
        self.busy = true;
        worker(
            move || agenda::statuses(site, ids),
            move |result| Msg::Checked(site, result),
        )
    }
    fn ready(&self) -> bool {
        self.studies
            .faculty
            .is_some_and(|f| f.key != FACULTIES[0].key || self.studies.program.is_some())
    }
    fn sites(&self) -> &'static [Site] {
        if self.preview || self.ready() {
            crate::sites_for(self.studies.faculty, self.studies.program)
        } else {
            &[]
        }
    }
    fn uses(&self, site: Site) -> bool {
        site == agenda::CLASSROOM || (self.sites().contains(&site) && !self.off.contains(&site))
    }
    fn visible(&self, i: &Item) -> bool {
        (i.site == agenda::PERSONAL || self.uses(i.site)) && today::keep(i, self.now)
    }
    fn rank(&self, i: &Item, q: &str) -> Option<u8> {
        self.visible(i)
            .then(|| score(q, &i.title).max(score(q, &i.course)))
            .flatten()
    }
    // Typos match too much among short Vietnamese words, so they count only when nothing
    // matches as typed.
    fn matches(&self, i: &Item, q: &str) -> bool {
        match self.rank(i, q) {
            Some(TYPO) => !self.items.iter().any(|o| self.rank(o, q) > Some(TYPO)),
            rank => rank.is_some(),
        }
    }
    // Assignments only: typing a course's name lists that course's assignments.
    fn suggestions(&self) -> Vec<&Item> {
        let q = normalize(&self.query);
        let mut rows: Vec<_> = self
            .items
            .iter()
            .filter_map(|i| Some((self.rank(i, &q)?, i)))
            .collect();
        rows.sort_by_key(|&(rank, i)| (std::cmp::Reverse(rank), i.due));
        if rows.first().is_some_and(|row| row.0 > TYPO) {
            rows.retain(|row| row.0 > TYPO);
        }
        rows.into_iter().take(5).map(|(_, i)| i).collect()
    }
}

fn notice_key(n: &Notice) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(serde_json::to_vec(n).unwrap()))
}
fn source(n: &Notice) -> &'static str {
    if n.1 == "Tin trường" {
        "Tin trường"
    } else if n.1.contains("diễn đàn") {
        "Diễn đàn"
    } else if n.1.contains("thi") {
        "Lịch thi"
    } else {
        "Deadline"
    }
}
fn notice_heading<'a>(kind: &str, body: &'a str) -> (String, &'a str) {
    let title = body.lines().next().unwrap_or_default();
    let label = match kind {
        reminders::FORUM_NEW => "Diễn đàn",
        reminders::FORUM_EDIT => "Diễn đàn · Đã sửa",
        "Sắp đến hạn" => "Nhắc hạn nộp",
        _ => kind,
    };
    match title.split_once(" · ").or_else(|| title.split_once(", ")) {
        Some((site @ ("FIT" | "HCMUS" | "CTĐA" | "CTDA" | "Classroom"), title)) => {
            (format!("{label} · {site}"), title)
        }
        _ => (label.to_owned(), title),
    }
}

fn notice_summary(p: Colors, kind: &str, body: &str) -> Column<'static, Msg> {
    let (heading, title) = notice_heading(kind, body);
    let (symbol, ink) = match kind {
        reminders::FORUM_NEW | reminders::FORUM_EDIT => ("message", p.blue),
        "Tin trường" => ("news", completed_color(p)),
        k if k.contains("hạn") || k.starts_with("Hạn") => (
            "clock",
            if p.dark() {
                color!(0xffbd78)
            } else {
                color!(0x9a4d09)
            },
        ),
        k if k.contains("thi") => ("exam", p.danger),
        k if k.contains("học") => ("today", p.blue),
        _ => ("bell", p.blue),
    };
    column![
        row![icon(symbol, 15, ink), label(heading, 13, ink).font(BOLD)]
            .spacing(6)
            .align_y(Center),
        label(title.to_owned(), 16, p.ink).font(BOLD),
        body.lines()
            .nth(1)
            .filter(|s| !s.is_empty())
            .map(|s| label(s.to_owned(), 14, p.muted))
    ]
    .spacing(4)
    .width(Fill)
}

fn task_label(i: &Item) -> (&'static str, &'static str) {
    match (i.site, i.status) {
        (agenda::PERSONAL, Status::Submitted) => ("done", "Đã hoàn thành"),
        (agenda::PERSONAL, _) => ("clock", "Chưa hoàn thành"),
        _ => i.status.label(),
    }
}
fn bucket(i: &Item) -> Status {
    if i.status == Status::Pending {
        Status::Unknown
    } else {
        i.status
    }
}
fn completed_color(p: Colors) -> Color {
    (if p.dark() {
        color!(0x69dbbb)
    } else {
        color!(0x04765f)
    })
    .scale_alpha(p.ink.a)
}

fn completed_row(
    p: Colors,
    title: String,
    details: String,
    open: Option<Msg>,
    undo: Option<Msg>,
) -> El<'static> {
    let info = row![
        icon("done", 17, completed_color(p)),
        column![
            label(title, 15, p.ink).font(BOLD),
            label(details, 13, p.muted)
        ]
        .spacing(4)
        .width(Fill)
    ]
    .spacing(10)
    .align_y(Center);
    let content: El<'static> = match open {
        Some(msg) => p
            .settings_btn(info, msg)
            .padding([10, 8])
            .width(Fill)
            .into(),
        None => container(info).padding([10, 8]).width(Fill).into(),
    };
    row![
        content,
        undo.map(|msg| p.text_action(
            row![icon("undo", 15, p.blue), label("Hoàn tác", 13, p.blue)]
                .spacing(5)
                .align_y(Center),
            msg
        ))
    ]
    .align_y(Center)
    .spacing(8)
    .into()
}

fn completed_task(
    p: Colors,
    i: &Item,
    show_date: bool,
    classroom_status: Option<&str>,
) -> El<'static> {
    let (state, undo) = if i.site == agenda::PERSONAL {
        ("Việc cá nhân", Some(Msg::FinishTask(i.id, false)))
    } else if i.status == Status::Submitted {
        (
            match classroom_status {
                Some("Đã trả bài") => "Đã trả bài trên Classroom",
                Some(_) => "Đã nộp trên Classroom",
                None => "Đã nộp trên Courses",
            },
            None,
        )
    } else {
        (
            "Bạn đã đánh dấu",
            Some(Msg::Complete(i.completion_key(), false)),
        )
    };
    let time = i
        .due
        .format(if show_date { "%d/%m %H:%M" } else { "%H:%M" })
        .to_string();
    let details = [time.as_str(), &i.course, state]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    completed_row(
        p,
        i.title.clone(),
        details,
        Some(Msg::Detail(i.key())),
        undo,
    )
}

fn completion_tick(p: Colors, msg: Msg, hint: &'static str) -> El<'static> {
    let mark = button(icon("tick", 12, p.paper))
        .padding(2)
        .on_press(msg)
        .style(move |_, status| {
            let selected = matches!(status, button::Status::Hovered | button::Status::Pressed);
            let fill = if selected { p.blue } else { p.paper };
            let edge = if selected {
                p.blue
            } else {
                mix(p.muted, p.rule, 0.3)
            };
            button::Style {
                background: Some(fill.into()),
                border: border::rounded(9).width(1.3).color(edge),
                ..Default::default()
            }
        });
    p.tip(mark, hint)
}

fn task_tick(p: Colors, i: &Item) -> El<'static> {
    if i.site == agenda::PERSONAL {
        completion_tick(p, Msg::FinishTask(i.id, true), "Đánh dấu đã xong")
    } else {
        completion_tick(
            p,
            Msg::Complete(i.completion_key(), true),
            "Đánh dấu đã nộp trong Lumus",
        )
    }
}

fn filter_button(p: Colors, name: String, on: bool, msg: Msg) -> widget::Button<'static, Msg> {
    let mut c = p;
    if !on {
        c.hover = c.hover.scale_alpha(0.55);
    }
    c.btn(
        row![
            name.starts_with("Đã xong")
                .then(|| icon("done", 15, p.blue)),
            label(name, 13, if on { p.blue } else { p.muted }).font(if on { BOLD } else { FONT })
        ]
        .spacing(6)
        .align_y(Center),
        msg,
        if on { p.tint } else { CLEAR },
    )
    .padding([6, 8])
}
// Choices in one pill, the chosen one raised. Each segment has the same width, so choosing moves
// nothing.
fn segmented(p: Colors, width: u32, choices: Vec<(String, bool, Msg)>) -> El<'static> {
    segmented_sized(p, width, 13, choices)
}
// A smaller switch fits a header line: shorter segments, smaller words.
fn segmented_sized(
    p: Colors,
    width: u32,
    size: u32,
    choices: Vec<(String, bool, Msg)>,
) -> El<'static> {
    let small = size < 13;
    let dark = p.dark();
    let track_bg = (if dark { p.bar } else { p.hover }).scale_alpha(p.ink.a);
    let active_bg = (if dark { color!(0x353945) } else { p.paper }).scale_alpha(p.ink.a);
    let active_edge = (if dark {
        p.rule.scale_alpha(0.5)
    } else {
        p.rule
    })
    .scale_alpha(p.ink.a);
    let mut track = Row::new().spacing(2);
    for (name, on, msg) in choices {
        let words =
            label(name, size, if on { p.ink } else { p.muted }).font(if on { BOLD } else { FONT });
        let r = if small { 6 } else { 8 };
        let mut c = p;
        c.hover = c.hover.scale_alpha(0.55);
        track = track.push(
            c.rounded_btn(
                container(words).center_x(width),
                msg.clone(),
                if on { active_bg } else { CLEAR },
                r,
            )
            .style(move |_, s| {
                let hovered = matches!(s, button::Status::Hovered | button::Status::Pressed);
                button::Style {
                    background: Some(
                        if on {
                            active_bg
                        } else if s == button::Status::Pressed {
                            p.tint
                        } else if hovered {
                            c.hover
                        } else {
                            CLEAR
                        }
                        .into(),
                    ),
                    text_color: p.ink,
                    border: if on {
                        border::rounded(r).width(1).color(active_edge)
                    } else {
                        border::rounded(r)
                    },
                    ..Default::default()
                }
            })
            .padding([if small { 4 } else { 6 }, 0])
            .on_press_maybe((!on).then_some(msg)),
        );
    }
    container(track)
        .padding(if small { 2 } else { 3 })
        .style(move |_| {
            panel(track_bg, if small { 8 } else { 11 }).border(
                border::rounded(if small { 8 } else { 11 })
                    .width(1)
                    .color(p.line),
            )
        })
        .into()
}
fn first(date: NaiveDate) -> NaiveDate {
    date.with_day(1).unwrap()
}

fn course_key(item: &Item) -> (Site, &str) {
    (item.site, &item.course)
}

fn group_courses(rows: &mut [&Item]) {
    // Rows arrive in deadline order. A stable sort keeps that order within each course.
    let mut first = std::collections::BTreeMap::new();
    for (idx, i) in rows.iter().enumerate() {
        first.entry(course_key(i)).or_insert(idx);
    }
    rows.sort_by_key(|i| first[&course_key(i)]);
}

fn day_name(day: NaiveDate, today: NaiveDate) -> &'static str {
    match (day - today).num_days() {
        0 => "Hôm nay",
        1 => "Ngày mai",
        _ => weekday(day),
    }
}
fn remaining(i: &Item, now: NaiveDateTime) -> String {
    if i.status == Status::Submitted {
        return String::new();
    }
    if i.due <= now {
        return "Đã quá hạn".into();
    }
    let tonight = i.due.hour() < 5 && (i.due - now).num_hours() < 24;
    if i.due.date() != now.date() && !tonight {
        return String::new();
    }
    let mins = ((i.due - now).num_seconds() + 59) / 60;
    if mins < 60 {
        format!("Còn {mins} phút")
    } else if mins % 60 == 0 {
        format!("Còn {} giờ", mins / 60)
    } else {
        format!("Còn {} giờ {} phút", mins / 60, mins % 60)
    }
}

#[derive(Clone, Copy)]
struct Colors {
    ink: Color,
    paper: Color,
    sky: Color,
    hover: Color,
    line: Color,
    muted: Color,
    rule: Color,
    blue: Color,
    danger: Color,
    tint: Color,
    next: Color,
    selection: Color,
    bar: Color,
}
const DARK: Colors = Colors {
    ink: color!(0xf3f4f8),
    paper: color!(0x141519),
    sky: color!(0x22242b),
    hover: color!(0x2b2e37),
    line: color!(0x383c47),
    muted: color!(0xb9bdc9),
    rule: color!(0x767a88),
    blue: color!(0xa7ccff),
    danger: color!(0xff9999),
    tint: color!(0x2c3a50),
    next: color!(0x262b36),
    selection: color!(0x35507a),
    bar: color!(0x18191e),
};
const LIGHT: Colors = Colors {
    ink: color!(0x161719),
    paper: Color::WHITE,
    sky: color!(0xf5f6f8),
    hover: color!(0xecedf0),
    line: color!(0xd9dde3),
    muted: color!(0x4b505b),
    rule: color!(0xa3a9b3),
    blue: color!(0x1d5fbf),
    danger: color!(0xb42328),
    tint: color!(0xdfecff),
    next: color!(0xf2f7ff),
    selection: color!(0xb7d5ff),
    bar: Color::WHITE,
};
fn label<'a>(s: impl Into<std::borrow::Cow<'a, str>>, size: u32, c: Color) -> widget::Text<'a> {
    text(s.into())
        .size(size)
        .color(c)
        .wrapping(text::Wrapping::WordOrGlyph)
}
fn focus_window_task() -> Task<Msg> {
    #[cfg(not(target_os = "linux"))]
    return window::latest()
        .and_then(|id| window::minimize(id, false).chain(window::gain_focus(id)));
    #[cfg(target_os = "linux")]
    return window::latest().and_then(window::gain_focus);
}

fn panel(bg: Color, r: u32) -> container::Style {
    container::Style::default()
        .background(bg)
        .border(border::rounded(r))
}
fn edge_gradient(paper: Color, strength: f32, top: bool) -> iced::gradient::Linear {
    let edge = paper.scale_alpha(strength);
    let clear = paper.scale_alpha(0.);
    iced::gradient::Linear::new(std::f32::consts::PI)
        .add_stop(0., if top { edge } else { clear })
        .add_stop(1., if top { clear } else { edge })
}
// Fades the page into its background where more waits off-screen, above or below.
fn scroll_fades<'a>(paper: Color, above: f32, below: f32) -> El<'a> {
    const HEIGHT: f32 = 48.;
    let top_strength = (above / HEIGHT).clamp(0., 1.);
    let bottom_strength = (below / HEIGHT).clamp(0., 1.);
    let top_veil = edge_gradient(paper, top_strength, true);
    let bottom_veil = edge_gradient(paper, bottom_strength, false);
    column![
        container(space())
            .width(Fill)
            .height(HEIGHT)
            .style(move |_| container::Style::default().background(top_veil)),
        space().height(Fill),
        container(space())
            .width(Fill)
            .height(HEIGHT)
            .style(move |_| container::Style::default().background(bottom_veil)),
    ]
    .into()
}
fn line(c: Color) -> El<'static> {
    container(space())
        .width(Fill)
        .height(1)
        .style(move |_| panel(c, 0))
        .into()
}
fn gap() -> widget::Space {
    space().width(Fill)
}
impl Colors {
    fn dark(self) -> bool {
        self.paper.r < 0.5
    }
    fn entrance(self, t: f32) -> Self {
        let mut p = self.fade(t);
        // White paper washes out translucent glyphs much faster than dark paper.
        if self.paper == LIGHT.paper {
            p.ink = self.ink.scale_alpha(0.2 + 0.8 * t);
            p.muted = self.muted.scale_alpha(0.9 + 0.1 * t);
            p.blue = self.blue.scale_alpha(0.9 + 0.1 * t);
            p.danger = self.danger.scale_alpha(0.9 + 0.1 * t);
        }
        p
    }
    fn fade(mut self, t: f32) -> Self {
        for c in [
            &mut self.ink,
            &mut self.muted,
            &mut self.blue,
            &mut self.danger,
            &mut self.rule,
            &mut self.line,
            &mut self.tint,
            &mut self.next,
            &mut self.selection,
            &mut self.hover,
        ] {
            *c = c.scale_alpha(t);
        }
        self
    }
    fn btn<'a>(self, content: impl Into<El<'a>>, msg: Msg, bg: Color) -> widget::Button<'a, Msg> {
        self.rounded_btn(content, msg, bg, 8)
    }
    fn danger_btn<'a>(self, content: impl Into<El<'a>>, msg: Msg) -> widget::Button<'a, Msg> {
        let idle = mix(self.paper, self.danger, 0.12).scale_alpha(self.ink.a);
        let hovered = mix(self.paper, self.danger, 0.20).scale_alpha(self.ink.a);
        let pressed = mix(self.paper, self.danger, 0.28).scale_alpha(self.ink.a);
        let edge = self.danger.scale_alpha(0.42);
        button(content)
            .on_press(msg)
            .padding([8, 12])
            .style(move |_, s| button::Style {
                background: Some(
                    match s {
                        button::Status::Pressed => pressed,
                        button::Status::Hovered => hovered,
                        button::Status::Disabled => self.sky.scale_alpha(self.ink.a),
                        _ => idle,
                    }
                    .into(),
                ),
                text_color: if matches!(s, button::Status::Disabled) {
                    self.muted
                } else {
                    self.danger
                },
                border: border::rounded(8).width(1).color(match s {
                    button::Status::Disabled => self.line,
                    _ => edge,
                }),
                ..Default::default()
            })
    }
    fn field_colors(
        self,
        nested: bool,
        invalid: bool,
        hovered: bool,
        focused: bool,
        disabled: bool,
    ) -> (Color, Color, Color) {
        let dark = self.dark();
        let base = if nested {
            if dark {
                mix(self.bar, self.paper, 0.35)
            } else {
                self.paper
            }
        } else {
            self.sky
        };
        let bg = if disabled {
            mix(base, self.sky, 0.45)
        } else if invalid {
            mix(base, self.danger, if dark { 0.10 } else { 0.05 })
        } else if focused {
            if nested {
                if dark {
                    mix(base, self.sky, 0.25)
                } else {
                    base
                }
            } else if dark {
                mix(self.sky, self.hover, 0.45)
            } else {
                mix(self.sky, self.paper, 0.32)
            }
        } else if hovered {
            if nested {
                mix(base, self.sky, if dark { 0.35 } else { 0.45 })
            } else {
                mix(self.sky, self.hover, if dark { 0.45 } else { 0.55 })
            }
        } else {
            base
        };
        // Keep the edge identical across idle, hover, and focus so clicking never draws a focus ring.
        let edge = if invalid {
            self.danger.scale_alpha(if dark { 0.78 } else { 0.68 })
        } else if nested {
            self.line.scale_alpha(if dark { 0.72 } else { 0.75 })
        } else {
            self.line.scale_alpha(if dark { 0.68 } else { 0.58 })
        };
        let placeholder =
            mix(self.muted, base, if dark { 0.24 } else { 0.14 }).scale_alpha(self.ink.a);
        (
            bg.scale_alpha(self.ink.a),
            edge.scale_alpha(self.ink.a),
            placeholder,
        )
    }
    pub(super) fn input_style(
        self,
        invalid: bool,
    ) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
        self.text_input_style(false, invalid)
    }
    pub(super) fn nested_input_style(
        self,
        invalid: bool,
    ) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
        self.text_input_style(true, invalid)
    }
    fn text_input_style(
        self,
        nested: bool,
        invalid: bool,
    ) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
        move |_, status| {
            let disabled = matches!(status, text_input::Status::Disabled);
            let hovered = matches!(status, text_input::Status::Hovered);
            let focused = matches!(status, text_input::Status::Focused { .. });
            let (background, edge, placeholder) =
                self.field_colors(nested, invalid, hovered, focused, disabled);
            text_input::Style {
                background: background.into(),
                border: border::rounded(10).width(1).color(edge),
                icon: self.muted,
                placeholder,
                value: if disabled { self.muted } else { self.ink },
                selection: self.selection,
            }
        }
    }
    pub(super) fn editor_style(
        self,
        invalid: bool,
        locked: bool,
    ) -> impl Fn(&Theme, text_editor::Status) -> text_editor::Style {
        self.text_editor_style(false, invalid, locked)
    }
    pub(super) fn nested_editor_style(
        self,
        invalid: bool,
        locked: bool,
    ) -> impl Fn(&Theme, text_editor::Status) -> text_editor::Style {
        self.text_editor_style(true, invalid, locked)
    }
    fn text_editor_style(
        self,
        nested: bool,
        invalid: bool,
        locked: bool,
    ) -> impl Fn(&Theme, text_editor::Status) -> text_editor::Style {
        move |_, status| {
            let disabled = locked || matches!(status, text_editor::Status::Disabled);
            let hovered = !locked && matches!(status, text_editor::Status::Hovered);
            let focused = !locked && matches!(status, text_editor::Status::Focused { .. });
            let (background, edge, placeholder) =
                self.field_colors(nested, invalid, hovered, focused, disabled);
            text_editor::Style {
                background: background.into(),
                border: border::rounded(12).width(1).color(edge),
                placeholder,
                value: if disabled { self.muted } else { self.ink },
                selection: self.selection,
            }
        }
    }
    pub(super) fn checkbox_style(self) -> impl Fn(&Theme, checkbox::Status) -> checkbox::Style {
        move |_, status| {
            let (checked, hovered) = match status {
                checkbox::Status::Active { is_checked } => (is_checked, false),
                checkbox::Status::Hovered { is_checked } => (is_checked, true),
                checkbox::Status::Disabled { is_checked } => (is_checked, false),
            };
            checkbox::Style {
                background: if checked {
                    self.blue
                } else if hovered {
                    self.hover
                } else {
                    self.sky
                }
                .scale_alpha(self.ink.a)
                .into(),
                icon_color: self.paper.scale_alpha(self.ink.a),
                border: border::rounded(6).width(1).color(if checked || hovered {
                    self.blue
                } else {
                    self.rule
                }),
                text_color: Some(self.ink),
            }
        }
    }
    fn text_action<'a>(mut self, content: impl Into<El<'a>>, msg: Msg) -> widget::Button<'a, Msg> {
        self.hover = self.hover.scale_alpha(0.7);
        self.btn(content, msg, CLEAR).padding([6, 10])
    }
    fn rounded_btn<'a>(
        self,
        content: impl Into<El<'a>>,
        msg: Msg,
        bg: Color,
        radius: u32,
    ) -> widget::Button<'a, Msg> {
        let press_k = if self.dark() { 0.18 } else { 0.10 };
        button(content)
            .on_press(msg)
            .padding([8, 12])
            .style(move |_, s| button::Style {
                background: Some(
                    match s {
                        button::Status::Pressed => mix(self.hover, self.blue, press_k),
                        button::Status::Hovered => self.hover,
                        _ => bg,
                    }
                    .into(),
                ),
                text_color: match s {
                    button::Status::Disabled => self.muted,
                    _ => self.ink,
                },
                border: border::rounded(radius),
                ..Default::default()
            })
    }
    // Only the picker marks a selection. Elsewhere a chevron leads to the next choice.
    fn card(
        self,
        height: u32,
        symbol: &'static str,
        name: &'static str,
        note: String,
        selected: Option<bool>,
        msg: Msg,
    ) -> El<'static> {
        let compact = height < 64;
        let mut words = column![label(name, 14, self.ink).font(BOLD)]
            .spacing(4)
            .width(Fill);
        if !note.is_empty() {
            words = words.push(label(note, 12, self.muted));
        }
        let on = selected == Some(true);
        let mut content = row![
            container(icon(symbol, 22, if on { self.blue } else { self.muted }))
                .center(if compact { 32 } else { 44 })
                .style(move |_| panel(if on { self.tint } else { self.hover }, 8)),
            words,
        ]
        .spacing(if compact { 8 } else { 12 })
        .align_y(Center);
        match selected {
            None => content = content.push(icon("right", 16, self.muted)),
            Some(true) => content = content.push(icon("tick", 16, self.blue)),
            Some(false) => {}
        }
        button(
            container(content)
                .width(Fill)
                .height(iced::Length::Shrink)
                .padding([if compact { 8 } else { 10 }, if compact { 8 } else { 12 }]),
        )
        .on_press(msg)
        .width(Fill)
        .padding(0)
        .style(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: Some(
                    if on {
                        self.tint
                    } else if hovered {
                        self.hover
                    } else {
                        self.sky.scale_alpha(self.ink.a)
                    }
                    .into(),
                ),
                text_color: self.ink,
                border: border::rounded(12).width(1).color(if hovered || on {
                    self.blue
                } else {
                    self.line
                }),
                ..Default::default()
            }
        })
        .into()
    }
    fn settings_btn<'a>(self, content: impl Into<El<'a>>, msg: Msg) -> widget::Button<'a, Msg> {
        // Keep the full hit target while insetting the highlight inside the row.
        self.btn(content, msg, CLEAR).style(move |_, status| {
            let fill = match status {
                button::Status::Hovered => mix(self.sky, self.line, 0.44),
                button::Status::Pressed => mix(self.sky, self.blue, 0.18),
                _ => CLEAR,
            };
            button::Style {
                background: Some(fill.scale_alpha(self.ink.a).into()),
                border: border::rounded(11)
                    .width(4)
                    .color(self.sky.scale_alpha(self.ink.a)),
                text_color: self.ink,
                ..Default::default()
            }
        })
    }
    fn settings_group<'a>(self, rows: Vec<El<'a>>) -> El<'a> {
        let mut group = Column::new();
        for (i, item) in rows.into_iter().enumerate() {
            if i > 0 {
                group = group.push(container(line(self.line)).padding([0, 14]));
            }
            group = group.push(item);
        }
        container(group)
            .padding(2)
            .style(move |_| self.surface(12))
            .into()
    }
    fn surface(self, radius: u32) -> container::Style {
        panel(self.sky.scale_alpha(self.ink.a), radius)
            .border(border::rounded(radius).color(self.line).width(1))
    }
    fn body<'a>(self, content: impl Into<El<'a>>) -> El<'a> {
        container(content)
            .width(Fill)
            .padding(20)
            .style(move |_| self.surface(16))
            .into()
    }
    fn heading<'a>(self, title: impl Into<El<'a>>) -> El<'a> {
        row![
            container(title).width(Fill),
            self.tip(self.square("close", Msg::Close), "Đóng (Esc)")
        ]
        .spacing(12)
        .align_y(iced::Alignment::Start)
        .into()
    }
    fn tip(
        self,
        content: impl Into<El<'static>>,
        hint: impl Into<std::borrow::Cow<'static, str>>,
    ) -> El<'static> {
        let base = if self.dark() { DARK } else { LIGHT };
        let caption = container(label(hint, 12, base.ink))
            .padding([4, 8])
            .style(move |_| {
                panel(base.bar, 8).border(
                    border::rounded(8)
                        .color(if self.dark() { base.rule } else { base.line })
                        .width(1),
                )
            });
        widget::tooltip(content, caption, widget::tooltip::Position::Bottom)
            .padding(8)
            .gap(4)
            .into()
    }
    fn small_square(self, name: &str, msg: Msg) -> El<'static> {
        self.btn(container(icon(name, 16, self.ink)).center(30), msg, CLEAR)
            .padding(0)
            .into()
    }
    fn square(self, name: &str, msg: Msg) -> El<'static> {
        self.btn(container(icon(name, 20, self.ink)).center(40), msg, CLEAR)
            .padding(0)
            .into()
    }
}
fn faculty_icon(key: &str) -> &'static str {
    match key {
        "cntt" => "code",
        "toan" => "sigma",
        "vatly" => "atom",
        "dtvt" => "signal",
        "vatlieu" => "layers",
        "hoa" => "flask",
        "sinh" => "dna",
        "diachat" => "mountain",
        "moitruong" => "leaf",
        _ => "circles",
    }
}
fn program_icon(key: &str) -> &'static str {
    match key {
        "tcta" => "globe",
        "tientien" => "trend",
        "tainang" => "star",
        _ => "cap",
    }
}
fn task_page<'a>(p: Colors, content: Column<'a, Msg>) -> El<'a> {
    container(vertical_scroll(
        p,
        container(content.max_width(680))
            .padding([20, 28])
            .center_x(Fill),
    ))
    .width(Fill)
    .height(Fill)
    .style(move |_| panel(p.paper, 0))
    .into()
}
// No visible bar; the wheel and touchpad still scroll.
fn hidden_scroll<'a>(content: impl Into<El<'a>>) -> widget::Scrollable<'a, Msg> {
    scrollable(content).direction(scrollable::Direction::Vertical(
        scrollable::Scrollbar::hidden(),
    ))
}

// Put the gradient inside the scroller. Iced supplies the visible rectangle in
// content coordinates, including after resizes and programmatic scrolling.
fn vertical_scroll<'a>(p: Colors, content: impl Into<El<'a>>) -> widget::Scrollable<'a, Msg> {
    scroll_with_fade(p.paper, 48., content)
}

fn scroll_with_fade<'a>(
    background: Color,
    height: f32,
    content: impl Into<El<'a>>,
) -> widget::Scrollable<'a, Msg> {
    hidden_scroll(
        widget::Stack::new()
            .push(content)
            .push(Element::new(ScrollFade { background, height })),
    )
}

struct ScrollFade {
    background: Color,
    height: f32,
}

impl iced::advanced::Widget<Msg, Theme, iced::Renderer> for ScrollFade {
    fn size(&self) -> Size<iced::Length> {
        Size::new(Fill, Fill)
    }

    fn layout(
        &mut self,
        _: &mut iced::advanced::widget::Tree,
        _: &iced::Renderer,
        limits: &iced::advanced::layout::Limits,
    ) -> iced::advanced::layout::Node {
        iced::advanced::layout::Node::new(limits.max())
    }

    fn draw(
        &self,
        _: &iced::advanced::widget::Tree,
        renderer: &mut iced::Renderer,
        _: &Theme,
        _: &iced::advanced::renderer::Style,
        layout: iced::advanced::Layout<'_>,
        _: iced::mouse::Cursor,
        viewport: &iced::Rectangle,
    ) {
        use iced::advanced::{Renderer as _, renderer::Quad};
        let bounds = layout.bounds();
        let Some(view) = bounds.intersection(viewport) else {
            return;
        };
        let height = self.height.min(view.height / 3.);
        for (top, distance) in [
            (true, view.y - bounds.y),
            (false, bounds.y + bounds.height - (view.y + view.height)),
        ] {
            if distance < 0.5 {
                continue;
            }
            let y = if top {
                view.y
            } else {
                view.y + view.height - height
            };
            let fade = edge_gradient(self.background, (distance / height).min(1.), top);
            renderer.fill_quad(
                Quad {
                    bounds: iced::Rectangle { y, height, ..view },
                    ..Default::default()
                },
                fade,
            );
        }
    }
}

// Every step of a choice starts at the top.
fn top() -> Task<Msg> {
    widget::operation::snap_to("book", widget::operation::RelativeOffset::START)
}
impl App {
    fn header(&self, p: Colors) -> El<'_> {
        let small = self.width < 1230.;
        let compact_brand = self.width < 980.;
        let logo = svg(LOGO.clone()).width(32).height(32);
        // Hide the wordmark below 1230px so all 5 section tabs fit comfortably down to 980px.
        let mut brand = row![logo].spacing(9).align_y(Center);
        if !small {
            brand = brand.push(label("Lumus", 22, p.ink).font(BOLD));
        }
        // Say what it looks through: the narrow field has room for less.
        let hint = if self.width < 740. {
            "Tìm kiếm"
        } else if self.section == SUBJECTS {
            if small {
                "Tìm môn"
            } else {
                "Tìm môn, mã môn"
            }
        } else if self.section == NEWS {
            "Tìm tin trường"
        } else if self.section == EXAMS {
            if small {
                "Tìm ca thi"
            } else {
                "Tìm môn, lớp, phòng thi"
            }
        } else if small {
            "Tìm bài, môn"
        } else {
            "Tìm bài hoặc môn học"
        };
        let has_query = !self.query.is_empty();
        let search = text_input(hint, &self.query)
            .on_input(Msg::Search)
            .id("search")
            .size(14)
            .padding(iced::Padding {
                top: 9.,
                right: if has_query || !compact_brand {
                    32.
                } else {
                    10.
                },
                bottom: 9.,
                left: 34.,
            })
            .style(p.input_style(false));
        let trailing: Option<El<'_>> = if has_query {
            Some(
                container(
                    p.tip(
                        p.btn(
                            icon("close", 12, p.muted),
                            Msg::Search(String::new()),
                            CLEAR,
                        )
                        .padding([4, 5]),
                        "Xoá tìm kiếm (Esc)",
                    ),
                )
                .padding(padding::right(6))
                .center_y(Fill)
                .align_right(Fill)
                .into(),
            )
        } else if !compact_brand {
            Some(
                container(
                    container(label("/", 12, p.muted))
                        .center(19)
                        .style(move |_| {
                            panel(CLEAR, 4).border(border::rounded(4).width(1).color(p.rule))
                        }),
                )
                .padding(padding::right(8))
                .center_y(Fill)
                .align_right(Fill)
                .into(),
            )
        } else {
            None
        };
        let leading = container(icon("search", 15, p.muted))
            .padding(padding::left(11))
            .center_y(Fill);
        let mut field = stack![search, leading];
        if let Some(trailing) = trailing {
            field = field.push(trailing);
        }
        let field = container(field).width(self.field_width());
        let page_button = |name, msg, active: bool| {
            p.btn(
                container(icon(name, 20, if active { p.blue } else { p.ink })).center(40),
                msg,
                if active { p.tint } else { CLEAR },
            )
            .padding(0)
        };
        let mut tabs = Row::new().spacing(4).height(Fill);
        // The first run has nowhere else to go yet.
        if self.preview || self.ready() {
            for (idx, &(section, symbol, name)) in SECTIONS.iter().enumerate() {
                // Icon-only tabs say their name in the tooltip.
                let num = match idx {
                    0 => "1",
                    1 => "2",
                    2 => "3",
                    3 => "4",
                    _ => "5",
                };
                let tip = if self.compact_tabs() {
                    let prefix = if cfg!(target_os = "macos") {
                        "⌘"
                    } else {
                        "Ctrl+"
                    };
                    std::borrow::Cow::Owned(format!("{name} ({prefix}{num})"))
                } else {
                    std::borrow::Cow::Borrowed(match idx {
                        0 => cmd!("1"),
                        1 => cmd!("2"),
                        2 => cmd!("3"),
                        3 => cmd!("4"),
                        _ => cmd!("5"),
                    })
                };
                // Centred outside the tooltip, so it opens under the tab and not under the header.
                let tab = p.tip(self.tab(p, section, symbol, name), tip);
                tabs = tabs.push(container(tab).center_y(Fill));
            }
        }
        if self.guide.step == 5 {
            let t = self.step_progress();
            let tabs = container(tabs)
                .center_x(Fill)
                .padding([0, 6])
                .height(50)
                .style(move |_| {
                    panel(p.tint.scale_alpha(t), 12)
                        .border(border::rounded(12).width(2).color(p.blue.scale_alpha(t)))
                });
            let tour = column![container(tabs).center_y(HEADER), self.setup_hint(p)]
                .max_width(640)
                .width(Fill);
            let bar = row![container(brand).center_y(HEADER), tour]
                .spacing(16)
                .width(Fill);
            return container(container(bar).max_width(HEADER_MAX))
                .padding([0, self.pad()])
                .center_x(Fill)
                .style(move |_| panel(p.bar, 0))
                .into();
        }
        let bar = row![
            brand,
            space().width(if small { 4 } else { 24 }),
            tabs,
            gap(),
            ((self.preview || self.ready()) && self.page == Page::Agenda)
                .then(|| mouse_area(field).on_press(Msg::Focus)),
            p.tip(
                stack![
                    page_button("bell", Msg::Inbox, self.page == Page::Inbox),
                    self.notices
                        .iter()
                        .any(|n| !self.read.contains(&notice_key(n)))
                        .then(|| container(container(space()).width(9).height(9).style(
                            move |_| {
                                panel(p.blue, 5).border(border::rounded(5).width(1.5).color(p.bar))
                            }
                        ))
                        .padding(padding::left(25).top(6)))
                ],
                "Thông báo"
            ),
            p.tip(
                p.square(if self.dark { "sun" } else { "moon" }, Msg::Toggle),
                if self.dark {
                    "Chuyển sang giao diện sáng"
                } else {
                    "Chuyển sang giao diện tối"
                }
            ),
            p.tip(
                stack![
                    page_button("gear", Msg::Settings, self.page == Page::Settings),
                    self.update.version().map(|_| container(
                        container(space())
                            .width(9)
                            .height(9)
                            .style(move |_| panel(p.blue, 5)
                                .border(border::rounded(5).width(1.5).color(p.bar)))
                    )
                    .padding(padding::left(25).top(6)))
                ],
                cmd!("Cài đặt (", ",", ")")
            ),
        ]
        .spacing(10)
        .height(Fill)
        .align_y(Center);
        let ground = container(column![space().height(Fill), line(p.line)])
            .width(Fill)
            .height(HEADER)
            .style(move |_| panel(p.bar, 0));
        let bar = container(container(bar).max_width(HEADER_MAX))
            .padding([0, self.pad()])
            .center_x(Fill)
            .center_y(HEADER);
        stack![ground, bar].into()
    }
    fn tab(&self, p: Colors, section: Section, symbol: &str, name: &'static str) -> El<'static> {
        let selected = self.page == Page::Agenda && self.section == section;
        let progress = short_progress(self.enter.interpolate(0., 1., self.frame));
        let active_bg = mix(p.tint, p.hover, progress);
        let symbol_color = if selected {
            mix(p.muted, p.blue, progress)
        } else {
            p.muted
        };
        let compact = self.compact_tabs();
        // The name takes the button's colour, which is how hovering shows.
        let mut words = widget::text(name)
            .size(14)
            .font(if selected { BOLD } else { FONT });
        if compact {
            // Only the chosen tab is named here, and its name fades in.
            words = words.color(p.ink.scale_alpha(0.2 + 0.8 * progress));
        }
        // An invisible bold copy keeps the width, so choosing a tab moves nothing.
        let room = widget::text(name).size(14).font(BOLD).color(CLEAR);
        let content = row![
            (compact || self.width >= 740.).then(|| icon(symbol, 16, symbol_color)),
            (selected || !compact).then(|| stack![room, words])
        ]
        .spacing(if !compact && self.width < 1230. { 6 } else { 8 })
        .align_y(Center);
        let press = button(container(content).center_y(Fill))
            .padding([
                0,
                if self.width < 740. && !selected {
                    9
                } else if self.width < 740. || (!compact && self.width < 1230.) {
                    8
                } else if compact && !selected {
                    10
                } else {
                    12
                },
            ])
            .height(32)
            .on_press_maybe((!selected).then_some(Msg::Section(section)))
            .style(move |_, status| {
                let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                button::Style {
                    background: (selected || hovered).then(|| {
                        if selected {
                            active_bg
                        } else if status == button::Status::Pressed {
                            p.tint
                        } else {
                            p.hover.scale_alpha(0.6)
                        }
                        .into()
                    }),
                    text_color: if selected || hovered { p.ink } else { p.muted },
                    border: border::rounded(8),
                    ..Default::default()
                }
            });
        // Each tab draws its share of the indicator, even at compact widths.
        let x = self.tab_position() - tab_index(section) + 0.5;
        let left = (x - 0.14).clamp(0., 1.);
        let right = (x + 0.14).clamp(0., 1.);
        if self.page != Page::Agenda || right <= left {
            return press.into();
        }
        let portion = |w: f32| iced::Length::FillPortion((w * 1000.).round().max(1.) as u16);
        let marker = container(space())
            .height(3)
            .width(portion(right - left))
            .style(move |_| panel(p.blue, 2));
        let track = row![
            space().width(portion(left)),
            marker,
            space().width(portion(1. - right))
        ];
        stack![press, container(track).align_bottom(Fill)].into()
    }
    // Between the narrow header and 980px, every tab name does not fit.
    fn compact_tabs(&self) -> bool {
        self.guide.step != 5 && self.width < 980.
    }
    fn book_top(&self) -> f32 {
        if self.width < 940. { 12. } else { 28. }
    }
    fn pad(&self) -> u16 {
        if self.width < 1024. {
            16
        } else if self.width < 1440. {
            32
        } else {
            48
        }
    }
    fn field_width(&self) -> f32 {
        if self.width < 740. {
            110.
        } else if self.width < 940. {
            150.
        } else if self.width < 1230. {
            180.
        } else if self.width < 1440. {
            230.
        } else {
            280.
        }
    }
    fn field_left(&self) -> f32 {
        let bar = (self.width - 2. * f32::from(self.pad())).min(HEADER_MAX);
        (self.width + bar) / 2. - self.field_width() - 3. * (40. + 10.)
    }
    fn search_menu(&self, p: Colors, index: usize) -> El<'_> {
        let p = if self.change == Some(Change::Suggestions) {
            p.entrance(self.changed_alpha())
        } else {
            p
        };
        let rows = self.suggestions();
        let selected = index.min(rows.len().saturating_sub(1));
        let mut list = Column::new().spacing(4).width(Fill);
        let shadow = &SUGGEST_SHADOWS[rows.len()];
        if rows.is_empty() {
            list = list.push(container(label("Không có gợi ý phù hợp", 12, p.muted)).padding(4));
        }
        for (n, i) in rows.into_iter().enumerate() {
            let ink = if n == selected { p.blue } else { p.ink };
            let line = |s, size, color| {
                container(label(s, size, color).wrapping(text::Wrapping::None))
                    .width(Fill)
                    .clip(true)
            };
            let due_text = if i.due.date() == self.now.date() {
                i.due.format("Hôm nay %H:%M").to_string()
            } else {
                i.due.format("%d/%m").to_string()
            };
            let state_text = match i.status {
                Status::Submitted => Some("Đã nộp"),
                Status::Draft => Some("Bản nháp"),
                _ => None,
            };
            let right = match state_text {
                Some(st) => format!("{st} · {due_text}"),
                None => due_text,
            };
            let content = column![
                line(&i.title, 14, ink),
                row![line(&i.course, 12, p.muted), label(right, 12, p.muted)].spacing(6)
            ];
            list = list.push(
                p.btn(
                    content.spacing(4),
                    Msg::Detail(i.key()),
                    if n == selected { p.tint } else { CLEAR },
                )
                .padding(8)
                .width(Fill),
            );
        }
        list = list.push(p.text_action(
            label("Hỏi Lumus", 14, p.blue),
            Msg::Insight(intelligence_ui::Action::FromSearch),
        ));
        let card = container(list)
            .padding(8)
            .width(SUGGEST)
            .style(move |_| panel(p.bar, 12).border(border::rounded(12).width(1).color(p.line)));
        let strength = if self.dark { 0.55 } else { 0.2 };
        // Ends where the field ends.
        let left = self.field_left() + self.field_width() - SUGGEST;
        let lift = if self.change == Some(Change::Suggestions) {
            self.arriving.interpolate(6_f32, 0., self.frame).round()
        } else {
            0.
        };
        let place = container(soft_shadow(opaque(card), shadow, strength, BLUR))
            .padding(padding::left(left - BLUR).top(62. - (BLUR - DROP) - lift));
        // Keep header controls directly clickable in one click while clicking below dismisses suggestions.
        let outside = || {
            opaque(mouse_area(space().width(Fill).height(Fill)).on_press(Msg::DismissSuggestions))
        };
        let backdrop = container(outside()).padding(padding::top(HEADER));
        stack![backdrop, place].into()
    }
    fn save_error_banner(&self, p: Colors) -> El<'static> {
        let amber = self.amber();
        let wash = self.amber_wash();
        let inner = row![
            icon("alert", 16, amber),
            label(
                "Không lưu được thay đổi. Máy có thể hết dung lượng hoặc không cho Lumus ghi.",
                14,
                p.ink
            )
            .width(Fill),
            p.text_action(label("Đóng", 14, p.blue).font(BOLD), Msg::DismissSaveError)
        ]
        .spacing(10)
        .align_y(Center);
        container(column![
            container(container(inner).max_width(HEADER_MAX))
                .padding([6, self.pad()])
                .center_x(Fill),
            line(p.line)
        ])
        .width(Fill)
        .style(move |_| panel(wash, 0))
        .into()
    }
    fn view<'a>(&'a self) -> El<'a> {
        if let Some(splash) = &self.splash
            && splash.is_opaque()
        {
            let p = if self.dark { DARK } else { LIGHT };
            return splash.view(p);
        }
        let base: El<'a> = if let Some(reveal) = &self.reveal {
            let old = Column::with_children(reveal.strips.iter().map(|(strip, height)| {
                image(strip.clone())
                    .width(Fill)
                    .height(*height)
                    .content_fit(iced::ContentFit::Fill)
                    .filter_method(image::FilterMethod::Linear)
                    .into()
            }));
            stack![self.screen(), old].into()
        } else {
            self.screen()
        };
        if let Some(splash) = &self.splash {
            let p = if self.dark { DARK } else { LIGHT };
            return stack![base, splash.view(p)].into();
        }
        base
    }
    fn screen<'a>(&'a self) -> El<'a> {
        let p = if self.dark { DARK } else { LIGHT };
        let p = p.fade(0.68 + 0.32 * self.transition(Change::Tool));
        let body = self.screen_body(p);
        if self.save_error {
            column![self.save_error_banner(p), body].into()
        } else {
            body
        }
    }
    fn chat_available(&self) -> bool {
        self.page != Page::Settings
            && (self.page != Page::Inbox || !self.alerts.editing)
            && (self.preview || self.ready())
            && self.guide.step == 0
            && self.picker.is_none()
            && self.uninstall.is_none()
            && self.suggestion.is_none()
            && self.editor.is_none()
            && self.google_draft.is_none()
            && self.accounts.is_none()
            && !self.ai.open
            && !self.feedback.open
            && !self.overlaid()
    }
    fn screen_body<'a>(&'a self, p: Colors) -> El<'a> {
        if let Some(panel) = &self.accounts {
            return panel.view(p, self.any_worker_busy(), &self.subjects);
        }
        if let Some(flow) = self.submission.as_ref().filter(|f| !f.quiet()) {
            return flow.view(p, self.preview, self.height < 540., self.now);
        }
        if self.ai.open {
            return self.ai_view(p);
        }
        if self.feedback.open {
            return self.feedback_view(p);
        }
        if let Some(guide) = self.guide_view(p) {
            return guide;
        }
        let query = self.assignment_query();
        let found: Vec<_> = self
            .items
            .iter()
            .filter(|i| self.matches(i, &query))
            .collect();
        let on_day = |i: &&Item| self.day.is_none_or(|d| i.due.date() == d);
        let mut rows: Vec<_> = found.iter().copied().filter(on_day).collect();
        let mut filters = Row::new().spacing(4).align_y(Center);
        let personal = rows.iter().any(|i| i.site == agenda::PERSONAL);
        if self.section == ASSIGNMENTS {
            for (status, title) in [
                (
                    Status::Open,
                    if personal {
                        "Cần làm"
                    } else {
                        "Chưa nộp"
                    },
                ),
                (Status::Draft, "Bản nháp"),
                (Status::Submitted, "Đã xong"),
                (Status::Unknown, "Cần kiểm tra"),
            ] {
                let count = rows
                    .iter()
                    .filter(|i| self.display_status(i) == status)
                    .count();
                let active = self.filter == Some(status);
                if count > 0 || active {
                    filters = filters.push(filter_button(
                        p,
                        format!("{title} · {count}"),
                        active,
                        Msg::Filter(status),
                    ));
                }
            }
            if let Some(status) = self.filter {
                rows.retain(|i| self.display_status(i) == status);
            } else {
                rows.retain(|i| self.display_status(i) != Status::Submitted);
            }
        }
        let shown = rows.partition_point(|i| self.loaded(i));
        let exams = self.section == EXAMS;
        let upcoming = self.upcoming();
        let title = match self.day {
            None if exams => "Lịch thi".into(),
            Some(d) => format!("Ngày {}", d.format("%d/%m")),
            None => "Sắp đến hạn".into(),
        };
        let t = self.enter.interpolate(0., 1., self.frame);
        let alpha = if self.guide.step != 0 {
            1.
        } else {
            stage(t, 0)
        };
        let faded = p.entrance(alpha);
        let mut heading =
            row![label(title, if self.width < 850. { 22 } else { 28 }, faded.ink).font(BOLD)]
                .spacing(8)
                .align_y(Center);
        let (count, unit) = if exams {
            (
                upcoming
                    .iter()
                    .filter(|at| self.day.is_none_or(|d| at.date() == d))
                    .count(),
                "ca thi",
            )
        } else {
            (rows.len(), if personal { "việc" } else { "bài" })
        };
        if count > 0 {
            heading = heading.push(label(format!("{count} {unit}"), 14, faded.muted));
        }
        let away = if self.week_mode() {
            self.calendar_date.iso_week() != self.now.date().iso_week()
        } else {
            first(self.calendar_date) != first(self.now.date())
        };
        if !self.query.trim().is_empty()
            || self.day.is_some()
            || away
            || (self.filter.is_some() && !exams)
        {
            heading = heading.push(faded.text_action(label("Đặt lại", 14, faded.blue), Msg::Reset))
        }
        let compact = self.width < 940.;
        let choosing = self.page == Page::Agenda && !self.preview && !self.ready();
        let news = self.page == Page::Agenda && !choosing && self.section == NEWS;
        let agenda = self.page == Page::Agenda && !choosing && !news && self.section != SUBJECTS;
        let assignments = agenda && self.section == ASSIGNMENTS;
        let connect_here = assignments
            && rows.is_empty()
            && !self.preview
            && self.synced.is_none()
            && !self.classroom.connected()
            && (self.error.is_none() || self.busy)
            && SITES.iter().any(|&site| self.waiting(site));
        let settings = self.page == Page::Settings;
        let short = (settings && self.short_settings()) || (choosing && self.height < 560.);
        let top_padding = if short { 12. } else { self.book_top() };
        let calendar = || {
            let pad = if compact {
                6.
            } else if self.height < 680. {
                12.
            } else {
                16.
            };
            let mut inset = iced::Padding::new(pad);
            if let Some(Change::Calendar(direction)) = self.change {
                let travel = self.arriving.interpolate(pad, 0., self.frame).round();
                if direction == 0 {
                    inset = inset.top(pad + travel).bottom(pad - travel);
                } else {
                    let dx = direction as f32 * travel;
                    inset = inset.left(pad + dx).right(pad - dx);
                }
            }
            container(self.calendar(p, &found, &upcoming))
                .padding(inset)
                .style(move |_| p.surface(12))
        };
        let sync = || {
            if exams {
                self.exam_sync(p)
            } else {
                self.assignment_sync(p)
            }
        };
        let agenda_head = |heading| {
            let head = container(heading).center_y(48);
            let mut head = stack![head];
            if assignments && self.change == Some(Change::Submitted) {
                let t = self.arriving.interpolate(0., 1., self.frame);
                let width = 180. * (1. - (1. - t).powi(3));
                let color = p.blue.scale_alpha((1. - t).powi(2));
                let pulse = container(space())
                    .width(width)
                    .height(3)
                    .style(move |_| panel(color, 2));
                head = head.push(container(pulse).align_bottom(Fill));
            }
            let mut top = column![head].width(Fill);
            if compact {
                top = top.push(space().height(6)).push(calendar()).push(sync());
            }
            top.push(space().height(if compact || assignments { 8 } else { 20 }))
        };
        let book = if let Some(state) = &self.uninstall {
            column![self.uninstall_dialog(faded, state)].max_width(520)
        } else if let Some(picker) = self.picker {
            self.picker_list(faded, picker).max_width(640)
        } else if settings {
            self.settings(faded)
        } else if self.page == Page::Inbox {
            if self.alerts.editing {
                self.alert_settings(faded)
            } else {
                self.recent(p, t).max_width(820)
            }
        } else if choosing {
            column![self.questions(p, t).max_width(760)]
                .width(Fill)
                .align_x(Center)
        } else if self.section == TODAY {
            self.today_page(p, t)
        } else if self.section == SUBJECTS {
            self.subjects_view(faded)
        } else if self.section == NEWS {
            self.news_list(p, t)
        } else if exams {
            agenda_head(heading).push(self.exam_list(p, t))
        } else {
            if self.group == Group::Course {
                group_courses(&mut rows);
            }
            // Raised pill inside recessed track, matching segmented().
            let dark = p.dark();
            let track_bg = (if dark { p.bar } else { p.hover }).scale_alpha(alpha);
            let active_bg = (if dark { color!(0x353945) } else { p.paper }).scale_alpha(alpha);
            let active_edge = (if dark {
                p.rule.scale_alpha(0.5)
            } else {
                p.rule
            })
            .scale_alpha(alpha);
            let segment = |name: &'static str, group| {
                let selected = self.group == group;
                let words = label(name, 14, if selected { faded.ink } else { faded.muted })
                    .font(if selected { BOLD } else { FONT });
                // An invisible bold copy keeps the width, so switching moves nothing.
                let room = label(name, 14, CLEAR).font(BOLD);
                let msg = Msg::Group(group);
                // Fainter than the chosen half, so hovering never looks like two are chosen.
                let mut c = faded;
                c.hover = c.hover.scale_alpha(0.55);
                c.rounded_btn(stack![room, words], msg.clone(), CLEAR, 8)
                    .style(move |_, s| {
                        let hovered =
                            matches!(s, button::Status::Hovered | button::Status::Pressed);
                        button::Style {
                            background: Some(
                                if selected {
                                    active_bg
                                } else if s == button::Status::Pressed {
                                    faded.tint
                                } else if hovered {
                                    c.hover
                                } else {
                                    CLEAR
                                }
                                .into(),
                            ),
                            text_color: faded.ink,
                            border: if selected {
                                border::rounded(8).width(1).color(active_edge)
                            } else {
                                border::rounded(8)
                            },
                            ..Default::default()
                        }
                    })
                    .padding([8, 12])
                    .on_press_maybe((!selected).then_some(msg))
            };
            let track = container(
                row![
                    segment("Theo ngày", Group::Date),
                    segment("Theo môn", Group::Course)
                ]
                .spacing(4),
            )
            .padding(4)
            .style(move |_| {
                panel(track_bg, 12).border(border::rounded(12).width(1).color(faded.line))
            });
            let mut book = agenda_head(heading.push(gap()).push(track));
            let add = p
                .btn(
                    row![
                        icon("plus", 16, p.blue),
                        label("Thêm việc", 14, p.blue).font(BOLD)
                    ]
                    .spacing(6)
                    .align_y(Center),
                    Msg::Personal(personal::Action::New),
                    p.next,
                )
                .padding([7, 12]);
            if self.personal_error {
                book = book
                    .push(self.notice(p, "Không đọc được việc cá nhân đã lưu trên máy."))
                    .push(space().height(8));
            }
            book = book
                .push(
                    row![container(filters.wrap()).width(Fill), add]
                        .align_y(Center)
                        .spacing(6),
                )
                .push(space().height(16));
            if !connect_here
                && !self.classroom.connected()
                && SITES.into_iter().any(|site| self.waiting(site))
            {
                book = book
                    .push(Row::with_children(self.connect_buttons(faded)).spacing(8))
                    .push(space().height(12));
            }
            if rows.is_empty() && self.filter.is_some() {
                book.push(self.state_block(
                    p.entrance(self.row_alpha(t, 0)),
                    "search",
                    "Không có bài phù hợp bộ lọc",
                    None,
                    Some(row![p.btn(
                        label("Đặt lại bộ lọc", 14, p.blue).font(BOLD),
                        Msg::ClearFilter,
                        p.next,
                    )]),
                ))
            } else if rows.is_empty() {
                book.push(self.assignment_state(
                    p.entrance(self.row_alpha(t, 0)),
                    connect_here,
                    !query.is_empty(),
                ))
            } else {
                if let Some(message) = self.error.as_deref() {
                    book = book
                        .push(self.notice(faded, message))
                        .push(space().height(12));
                }
                book.push(self.timeline(p, &rows, shown, t))
            }
        };

        let scroll = |content, id| {
            let content = container(content).center_x(Fill).padding(
                iced::Padding::new(0.)
                    // Slide vertically so titles keep their final line breaks.
                    .top(
                        top_padding
                            + if id == "book" && self.guide.step == 0 {
                                self.page_offset()
                            } else {
                                0.
                            },
                    )
                    .bottom(if settings {
                        16
                    } else if self.chat_available() && (!agenda || compact || id == "side") {
                        // The last row can scroll clear of the floating chat button.
                        80
                    } else {
                        48
                    })
                    .right(12),
            );
            let pane = if id == "book" {
                hidden_scroll(content)
            } else {
                vertical_scroll(p, content)
            };
            pane.id(id).height(Fill)
        };
        let book = if let Some(tip) = self.current_tip(p) {
            column![tip, book].spacing(12)
        } else {
            book
        };
        let book = if let Some(note) = self.term_notice(p) {
            column![note, book].spacing(12)
        } else {
            book
        };
        let assignments_more = if assignments && shown < rows.len() {
            self.through
        } else {
            None
        };
        let news_cursor = news.then(|| self.news_scroll_cursor());
        let book_scroll = scroll(book, "book").width(Fill).on_scroll(move |v| {
            let offset_y = v.absolute_offset().y;
            let remaining = v.absolute_offset_reversed().y;
            if let Some((shown_n, batches)) = news_cursor {
                Msg::News(news::Action::Scroll {
                    shown: shown_n,
                    batches,
                    remaining,
                    offset_y,
                    viewport_h: v.bounds().height,
                })
            } else {
                Msg::Scroll(assignments_more, offset_y, remaining)
            }
        });
        let left_col: El<'_> = stack![book_scroll, scroll_fades(p.paper, self.above, self.below)]
            .width(Fill)
            .into();
        let mut layout = row![left_col].spacing(if compact {
            16
        } else if self.width >= 1440. {
            40
        } else {
            32
        });
        if agenda && !compact {
            let side = column![sync(), calendar()].spacing(8).width(Fill);
            layout = layout.push(scroll(side, "side").width((self.width * 0.31).clamp(260., 440.)));
        }
        let body = container(container(layout).max_width(BODY_MAX))
            .center_x(Fill)
            .padding([0, self.pad().saturating_sub(4)]);
        // Keep the input in the same widget tree when suggestions appear.
        let (header, body): (El<'_>, El<'_>) = if self.guide.step == 5 {
            (self.header(p), self.guided(p, 0, body))
        } else {
            (self.guided(p, 0, self.header(p)), body.into())
        };
        let header = (!settings || self.height >= 565. || self.guide.step != 0).then_some(header);
        let page = stack![
            container(column![header, body])
                .width(Fill)
                .height(Fill)
                .style(move |_| panel(p.paper, 0))
        ];
        let t = self.popup.interpolate(0., 1., self.frame);
        // Separate the two layers of text, even in preview without a blurred image.
        let faded = p.fade((1.5 * t - 0.5).max(0.));
        let mut wide = 552.;
        let content = if let Some(form) = &self.editor {
            self.personal_view(faded, form)
        } else if self.planner {
            let pad = if self.height < 560. { 24. } else { 64. };
            wide = (self.width - 48.).min(1440.);
            self.planner_view(faded, wide, (self.height - pad).max(320.))
        } else if let Some(notice) = &self.reading {
            self.reader(faded, notice)
        } else if let Some(modal) = self.sync_modal {
            wide = 520.;
            self.sync_modal_view(faded, modal)
        } else if let Some(i) = self.items.iter().find(|i| Some(i.key()) == self.detail) {
            self.dialog(faded, i)
        } else if let Some(index) = self.suggestion {
            return page.push(self.search_menu(p, index)).into();
        } else if self.chat_available() {
            return page.push(self.chat_corner(p)).into();
        } else {
            return page.into();
        };
        page.push(self.layer(content, t, wide)).into()
    }
    // The first run's questions: the faculty, then the programme for those who are asked.
    fn questions(&self, p: Colors, t: f32) -> Column<'static, Msg> {
        let faded = p.entrance(stage(t, 0));
        let asking_major =
            self.studies.faculty.is_some() && self.studies.major.is_none() && !self.major_asked;
        let title = match self.studies.faculty {
            None => "Bạn học khoa nào?",
            Some(_) if asking_major => "Bạn học ngành nào?",
            Some(_) => "Bạn học chương trình nào?",
        };
        let short = self.height < 560.;
        let height = if short {
            52
        } else if self.width < 720. {
            56
        } else {
            64
        };
        let cards: Vec<El<'static>> = match self.studies.faculty {
            None => FACULTIES
                .into_iter()
                .enumerate()
                .map(|(n, f)| {
                    let note = format!("{} ngành", f.majors.len());
                    let c = p.entrance(row_stage(t, n / 2));
                    c.card(
                        height,
                        faculty_icon(f.key),
                        f.name,
                        note,
                        None,
                        Msg::Faculty(f),
                    )
                })
                .collect(),
            Some(faculty) if asking_major => {
                let skip = p.entrance(row_stage(t, 0)).card(
                    height,
                    "circles",
                    "Bỏ qua",
                    "Chọn ngành sau trong Cài đặt".into(),
                    None,
                    Msg::Major(None),
                );
                std::iter::once(skip)
                    .chain(faculty.majors.iter().enumerate().map(|(n, &m)| {
                        p.entrance(row_stage(t, n.div_ceil(2))).card(
                            height,
                            "cap",
                            m.0,
                            String::new(),
                            None,
                            Msg::Major(Some(m)),
                        )
                    }))
                    .collect()
            }
            Some(faculty) => PROGRAMS
                .into_iter()
                .filter(|program| faculty.offers(self.studies.major, *program))
                .enumerate()
                .map(|(n, program)| {
                    let sites: Vec<&str> = sites_for(Some(faculty), Some(program))
                        .iter()
                        .map(|site| site.name)
                        .collect();
                    let note = format!("Đồng bộ {}", sites.join(" và "));
                    let c = p.entrance(row_stage(t, n / 2));
                    c.card(
                        height,
                        program_icon(program.key),
                        program.name,
                        note,
                        None,
                        Msg::Program(program),
                    )
                })
                .collect(),
        };
        let mut list = Column::new()
            .spacing(if short { 6 } else { 12 })
            .width(Fill);
        if let Some(faculty) = self.studies.faculty {
            let back = row![
                icon("left", 16, faded.muted),
                label(
                    self.studies
                        .major
                        .filter(|_| !asking_major)
                        .map_or(faculty.name, |m| m.0),
                    14,
                    faded.muted
                )
            ]
            .spacing(4)
            .align_y(Center);
            list = list.push(faded.btn(back, Msg::Back, CLEAR).padding(8));
        }
        list = list.push(
            column![
                label(title, if self.width < 850. { 22 } else { 28 }, faded.ink).font(BOLD),
                label(
                    "Chọn xong ứng dụng mới đồng bộ. Bạn có thể đổi trong Cài đặt.",
                    14,
                    faded.muted,
                ),
                space().height(8),
            ]
            .spacing(8)
            .width(Fill)
            .align_x(Center),
        );
        let cols = if self.width < 700. { 1 } else { 2 };
        let mut cards = cards.into_iter().peekable();
        while cards.peek().is_some() {
            let mut line = Row::new().spacing(if short { 6 } else { 12 });
            for _ in 0..cols {
                line = line.push(cards.next().unwrap_or_else(|| gap().into()));
            }
            list = list.push(line);
        }
        list
    }
    fn updated(&self, time: NaiveDateTime) -> String {
        // A list kept from an earlier day says which day.
        let format = if time.date() == self.now.date() {
            "%H:%M"
        } else {
            "%H:%M ngày %d/%m"
        };
        format!("Cập nhật lúc {}", time.format(format))
    }
    fn amber(&self) -> Color {
        if self.dark {
            color!(0xeac28b)
        } else {
            color!(0x855219)
        }
    }
    fn amber_wash(&self) -> Color {
        if self.dark {
            color!(0x2b2318)
        } else {
            color!(0xfdf3e7)
        }
    }
    fn notice<'a>(&self, p: Colors, message: &'a str) -> El<'a> {
        let amber = self.amber().scale_alpha(p.ink.a);
        let wash = self.amber_wash().scale_alpha(p.ink.a);
        let edge = amber.scale_alpha(0.32);
        let notice = row![
            icon("alert", 16, amber),
            label(message, 14, p.ink).width(Fill)
        ]
        .align_y(Center)
        .spacing(8);
        container(notice)
            .padding(12)
            .style(move |_| panel(wash, 12).border(border::rounded(12).width(1).color(edge)))
            .into()
    }
    fn state_block<'a>(
        &self,
        p: Colors,
        symbol: &str,
        title: impl Into<std::borrow::Cow<'a, str>>,
        description: Option<String>,
        actions: Option<Row<'a, Msg>>,
    ) -> El<'a> {
        let (ink, bg) = if symbol == "alert" {
            (
                self.amber().scale_alpha(p.ink.a),
                self.amber_wash().scale_alpha(p.ink.a),
            )
        } else {
            (p.muted, p.hover)
        };
        let mut block = column![
            container(icon(symbol, 20, ink))
                .center(40)
                .style(move |_| panel(bg, 10)),
            space().height(12),
            label(title, 16, p.ink).font(BOLD)
        ];
        if let Some(description) = description {
            block = block
                .push(space().height(4))
                .push(container(label(description, 14, p.muted)).max_width(420));
        }
        if let Some(actions) = actions {
            block = block
                .push(space().height(16))
                .push(actions.spacing(8).align_y(Center));
        }
        block.into()
    }
    fn assignment_state(&self, p: Colors, connect: bool, searching: bool) -> El<'_> {
        let action =
            |name: &'static str, msg| Some(row![p.btn(label(name, 14, p.blue), msg, p.next)]);
        if connect {
            let description = if self.busy {
                "Đang chờ bạn đăng nhập trên trình duyệt…"
            } else {
                "Lumus sẽ mở trình duyệt để bạn đăng nhập từng trang Courses."
            };
            self.state_block(
                p,
                "user",
                "Đăng nhập Courses để lấy deadline",
                Some(description.into()),
                Some(Row::with_children(self.connect_buttons(p))),
            )
        } else if !self.preview
            && !self.classroom.connected()
            && !SITES.iter().any(|s| self.uses(*s))
        {
            self.state_block(
                p,
                "refresh",
                "Bạn đã tắt đồng bộ Courses",
                Some("Bật lại trong Cài đặt để xem bài tập.".into()),
                action("Mở Cài đặt", Msg::Settings),
            )
        } else if let Some(message) = &self.error {
            let retry = if SITES.into_iter().any(|site| self.waiting(site)) {
                Some(Row::with_children(self.connect_buttons(p)))
            } else {
                action("Thử lại", Msg::Reload)
            };
            self.state_block(
                p,
                "alert",
                "Chưa đồng bộ được",
                Some(message.clone()),
                retry,
            )
        } else if self.busy {
            self.skeleton(p)
        } else if searching {
            let desc = if let Some(day) = self.day {
                format!(
                    "Không tìm thấy “{}” trong ngày {}",
                    self.query,
                    day.format("%d/%m")
                )
            } else {
                format!("Không tìm thấy “{}”", self.query)
            };
            self.state_block(
                p,
                "search",
                "Không có bài phù hợp",
                Some(desc),
                action("Xoá tìm kiếm", Msg::Search(String::new())),
            )
        } else if let Some(day) = self.day {
            self.state_block(
                p,
                "today",
                format!("Ngày {} không có bài nào", day.format("%d/%m")),
                None,
                action("Xem tất cả", Msg::Reset),
            )
        } else {
            self.state_block(
                p,
                "done",
                "Không có bài sắp đến hạn",
                self.synced.map(|time| self.updated(time)),
                None,
            )
        }
    }
    // Something runs that the student waits on: sync, a browser sign-in or the Portal window.
    fn spinning(&self) -> bool {
        !self.preview && (self.busy || self.connecting.is_some() || self.portal_busy)
    }
    fn spinner(&self, size: u32, color: Color) -> widget::Svg<'static> {
        let step = self
            .frame
            .saturating_duration_since(*SPIN_EPOCH)
            .as_millis()
            / SPIN_STEP.as_millis();
        crate::icons::rotated_icon("refresh", size, color, (step % 12) as f32 * 30.)
    }
    fn waiting(&self, site: Site) -> bool {
        self.uses(site) && (self.expired.contains(&site) || self.disconnected.contains(&site))
    }
    fn connect_buttons(&self, p: Colors) -> impl Iterator<Item = El<'static>> {
        SITES
            .into_iter()
            .filter(|&site| self.waiting(site))
            .map(move |site| {
                let action = if self.expired.contains(&site) {
                    "Đăng nhập lại"
                } else {
                    "Kết nối"
                };
                let msg = Msg::Connect(site);
                let locked = self.connecting.is_some();
                let color = if locked { p.muted } else { p.blue };
                let content: El<'static> = if self.connecting == Some(site) {
                    row![
                        self.spinner(14, p.blue),
                        label(format!("Đang chờ đăng nhập {}…", site.name), 14, p.blue)
                    ]
                    .spacing(6)
                    .align_y(Center)
                    .into()
                } else {
                    label(format!("{action} {}", site.name), 14, color)
                        .font(BOLD)
                        .into()
                };
                p.btn(content, msg.clone(), p.next)
                    .on_press_maybe((!locked).then_some(msg))
                    .into()
            })
    }
    fn assignment_sync(&self, p: Colors) -> El<'static> {
        let enabled =
            self.classroom.connected() || self.sites().iter().any(|s| !self.off.contains(s));
        let status = if self.preview {
            "Dữ liệu mẫu, 18:30".into()
        } else if let Some(site) = self.connecting {
            format!("Đang chờ bạn đăng nhập {} trên trình duyệt…", site.name)
        } else if self.ready() && !enabled {
            "Đã tắt đồng bộ".into()
        } else if self.classroom.stale()
            && let Some(last) = self.classroom.updated()
        {
            format!("Classroom chưa đồng bộ · {}", self.updated(last))
        } else if let Some(time) = self.synced.or_else(|| self.classroom.updated()) {
            let mut status = self.updated(time);
            if let Some(check) = self.checked.filter(|c| *c > time) {
                let fmt = if check.date() == self.now.date() {
                    "%H:%M"
                } else {
                    "%H:%M ngày %d/%m"
                };
                status.push_str(&format!(", kiểm tra nhắc hạn lúc {}", check.format(fmt)));
            }
            status
        } else if self.busy {
            "Đang tải bài tập…".into()
        } else {
            "Chưa đồng bộ".into()
        };
        let reload = (!self.preview && !self.busy && !self.classroom.busy() && enabled)
            .then_some(Msg::Reload);
        self.sync_bar(
            p,
            status,
            reload,
            self.error.is_some() || self.classroom.stale(),
        )
    }
    fn sync_bar(&self, p: Colors, status: String, reload: Option<Msg>, retry: bool) -> El<'static> {
        let settings = self.page == Page::Settings;
        let mut sync = row![
            settings.then(|| label("Đồng bộ", 16, p.ink).font(BOLD)),
            label(status, 12, p.muted).width(Fill)
        ]
        .align_y(Center)
        .spacing(10);
        if let Some(msg) = reload {
            let action = row![
                icon("refresh", 14, p.blue),
                label(if retry { "Thử lại" } else { "Làm mới" }, 14, p.blue)
            ]
            .align_y(Center)
            .spacing(6);
            sync = sync.push(
                p.btn(action, msg, if settings { p.next } else { CLEAR })
                    .padding([8, 8]),
            );
        } else if self.busy && !self.preview {
            let label_text = if self.rechecking {
                "Kiểm tra trạng thái…"
            } else {
                "Đang đồng bộ…"
            };
            let busy = row![self.spinner(14, p.blue), label(label_text, 14, p.muted)]
                .align_y(Center)
                .spacing(6);
            sync = sync.push(
                p.btn(busy, Msg::Reload, if settings { p.sky } else { CLEAR })
                    .padding([8, 8])
                    .on_press_maybe(None),
            );
        }
        container(sync)
            .padding([if self.height < 680. { 0 } else { 6 }, 0])
            .into()
    }
    fn courses_sync_content(&self, p: Colors) -> Column<'_, Msg> {
        let live = self.preview || self.ready();
        let pad = self.settings_pad().min(12);
        // Courses: which sites to follow, and how often, in one card.
        let mut rows: Vec<El<'static>> = Vec::new();
        if live {
            for &site in self.sites() {
                let n = SITES.iter().position(|s| *s == site).unwrap_or(0);
                let k = self.switches[n].interpolate(0., 1., self.frame);
                let on = !self.off.contains(&site);
                let site_status = if !on {
                    "Đã tắt".to_owned()
                } else if self.connecting == Some(site) {
                    "Đang đăng nhập…".to_owned()
                } else if self.expired.contains(&site) {
                    "Phiên hết hạn".to_owned()
                } else if self.disconnected.contains(&site) {
                    "Chưa kết nối".to_owned()
                } else if self.busy && self.synced.is_none() {
                    "Đang đồng bộ…".to_owned()
                } else if self.synced.is_some() {
                    let count = self
                        .items
                        .iter()
                        .filter(|i| i.site == site && today::keep(i, self.now))
                        .count();
                    format!("Đã kết nối · {count} bài")
                } else {
                    "Chưa đồng bộ".to_owned()
                };
                let content = row![
                    label(site.name, 14, p.ink),
                    gap(),
                    label(site_status, 12, p.muted),
                    toggle(p, k)
                ]
                .spacing(8)
                .align_y(Center);
                rows.push(
                    p.settings_btn(content, Msg::Sync(site, !on))
                        .padding([pad, 14])
                        .width(Fill)
                        .into(),
                );
            }
            let every = segmented(
                p,
                if self.width < 800. { 25 } else { 34 },
                reminders::SYNC_CHOICES
                    .into_iter()
                    .map(|m| (m.to_string(), self.sync_minutes == m, Msg::SyncEvery(m)))
                    .collect(),
            );
            rows.push(
                container(
                    row![
                        label("Tự làm mới", 14, p.ink),
                        gap(),
                        every,
                        label("phút", 13, p.muted)
                    ]
                    .spacing(8)
                    .align_y(Center),
                )
                .padding([pad.min(8), 14])
                .width(Fill)
                .into(),
            );
        }
        let mut courses = column![self.assignment_sync(p)].spacing(6);
        if !rows.is_empty() {
            courses = courses.push(p.settings_group(rows));
        }
        let waiting = SITES.into_iter().any(|site| self.waiting(site));
        let mut note = column![courses].spacing(8);
        if waiting {
            note = note.push(
                Row::with_children(self.connect_buttons(p))
                    .spacing(8)
                    .wrap(),
            );
        }
        note
    }
    // The timetable and exams from the Portal: what was read and when, and the button to read again.
    fn portal_section(&self, p: Colors, pad: u16) -> El<'static> {
        let pdf = if !self.preview && self.studies.is_fit_ctda() {
            let status = self.school_status(school::Kind::Timetable);
            let bad_pdf = self.school_error(school::Kind::Timetable);
            let label_text = match status {
                "Mở PDF" => "Mở TKB (PDF)",
                "Đang tải PDF…" => "Đang tải…",
                _ => "Tải TKB (PDF)",
            };
            let mut words = column![
                label("Thời khoá biểu CTĐA", 14, p.ink),
                label(
                    "Thời khoá biểu (PDF), lịch thi chi tiết và kế hoạch năm học lấy từ ctda.hcmus.edu.vn.",
                    12,
                    p.muted,
                ),
            ]
            .spacing(3);
            if bad_pdf {
                words = words.push(label(status, 12, p.danger));
            }
            let action = p.btn(
                row![
                    label(label_text, 14, p.blue).font(BOLD),
                    icon("file", 14, p.blue),
                ]
                .spacing(6)
                .align_y(Center),
                school::Kind::Timetable.open(),
                p.next,
            );
            Some(
                column![p.settings_group(vec![
                    container(row![words.width(Fill), action].spacing(12).align_y(Center))
                        .padding([pad, 14])
                        .width(Fill)
                        .into(),
                ]),]
                .spacing(if pad < 12 { 6 } else { 10 })
                .into(),
            )
        } else {
            None::<El>
        };
        let (first, second, bad) = if self.portal_busy {
            (
                "Đăng nhập trong cửa sổ Portal vừa mở. Cửa sổ tự ẩn khi xong.".to_owned(),
                None,
                false,
            )
        } else if self.portal.terms.is_empty() {
            if let Some(e) = self.portal_error {
                (e.to_owned(), None, true)
            } else {
                (
                    if self.studies.is_fit_ctda() {
                        "Đăng nhập Portal CTĐA để lấy lịch học."
                    } else {
                        "Lấy thời khoá biểu và lịch thi một lần mỗi học kỳ."
                    }
                    .to_owned(),
                    None,
                    false,
                )
            }
        } else {
            let at = (self.portal.fetched > 0)
                .then(|| {
                    chrono::DateTime::from_timestamp(self.portal.fetched, 0)
                        // Stored as local wall time labelled UTC, as the exam cache is.
                        .map(|t| t.format("%H:%M ngày %d/%m").to_string())
                })
                .flatten();
            let detail = match at {
                Some(t) => format!("Lấy lúc {t}"),
                None => "Dữ liệu mẫu".into(),
            };
            (
                format!(
                    "HK {}: {} buổi học, {} ca thi",
                    self.portal.terms.join(", "),
                    self.portal.classes.len(),
                    self.portal.exams.len()
                ),
                Some(detail),
                false,
            )
        };
        let action: El<'static> = if self.portal_busy {
            row![
                p.btn(
                    row![self.spinner(14, p.blue), label("Đang mở…", 14, p.muted)]
                        .spacing(6)
                        .align_y(Center),
                    Msg::Portal(None),
                    p.sky
                )
                .on_press_maybe(None),
                p.text_action(label("Huỷ", 14, p.muted), Msg::PortalCancel)
            ]
            .spacing(8)
            .align_y(Center)
            .into()
        } else {
            let name = if bad || (self.portal_error.is_some() && !self.preview) {
                "Thử lại"
            } else if self.portal.terms.is_empty() {
                "Lấy từ Portal"
            } else {
                "Lấy lại"
            };
            let msg = (!self.preview).then_some(Msg::Portal(None));
            p.btn(
                label(name, 14, if self.preview { p.muted } else { p.blue }).font(BOLD),
                Msg::Portal(None),
                if self.preview { p.sky } else { p.next },
            )
            .on_press_maybe(msg)
            .into()
        };
        let mut words = column![label(first, 14, if bad { p.danger } else { p.ink })].spacing(3);
        if let Some(detail) = second {
            words = words.push(label(detail, 12, p.muted));
        }
        if let Some(e) = self
            .portal_error
            .filter(|_| !self.portal.terms.is_empty() && !self.portal_busy)
        {
            words = words.push(label(format!("{e} Dữ liệu cũ vẫn được giữ."), 12, p.danger));
        }
        column![
            label(
                if self.studies.is_fit_ctda() {
                    "Portal CTĐA · CNTT"
                } else {
                    "Portal HCMUS"
                },
                16,
                p.ink
            )
            .font(BOLD),
            p.settings_group(vec![
                container(row![words.width(Fill), action].spacing(12).align_y(Center))
                    .padding([pad, 14])
                    .width(Fill)
                    .into()
            ])
        ]
        .extend(pdf)
        .spacing(if pad < 12 { 6 } else { 10 })
        .into()
    }
    // Two columns on a laptop screen: rows tighten so both halves fit without scrolling.
    fn short_settings(&self) -> bool {
        self.height < 900.
    }
    // Iced reports logical dimensions after system and text scaling.
    fn settings_pad(&self) -> u16 {
        if !self.short_settings() {
            13
        } else if self.height < 540. {
            1
        } else if self.height < 660. {
            2
        } else if self.height < 760. {
            5
        } else {
            8
        }
    }
    fn study_rows(&self, c: Colors) -> Vec<El<'static>> {
        let pad = [self.settings_pad(), 14];
        let fixed_row = |name: &'static str, value: &'static str| -> El<'static> {
            container(
                row![
                    label(name, 14, c.ink),
                    label(value, 14, c.muted).width(Fill).align_x(iced::Right),
                ]
                .spacing(10)
                .align_y(Center),
            )
            .padding(pad)
            .width(Fill)
            .into()
        };
        let choice = |name: &'static str, value: &'static str, picker| {
            let required = self.guide.step == 1
                && !self.ready()
                && picker
                    == if self.studies.faculty.is_none() {
                        Picker::Faculty
                    } else {
                        Picker::Program
                    };
            let accent = if required { c.blue } else { c.muted };
            let content = row![
                label(name, 14, c.ink),
                label(value, 14, accent).width(Fill).align_x(iced::Right),
                icon("right", 16, accent)
            ]
            .spacing(10)
            .align_y(Center);
            c.settings_btn(content, Msg::Pick(picker))
                .padding(pad)
                .width(Fill)
                .into()
        };
        let faculty = self.studies.faculty;
        let mut choices = vec![choice(
            "Khoa",
            faculty.map_or("Chọn khoa", |f| f.name),
            Picker::Faculty,
        )];
        if let Some(f) = faculty {
            if f.majors.len() <= 1 {
                choices.push(fixed_row(
                    "Ngành",
                    self.studies
                        .major
                        .or_else(|| f.majors.first().copied())
                        .map_or(NO_MAJOR, |m| m.0),
                ));
            } else {
                choices.push(choice(
                    "Ngành",
                    self.studies.major.map_or(NO_MAJOR, |m| m.0),
                    Picker::Major,
                ));
            }
            let programs = f.available_programs(self.studies.major);
            if programs.len() <= 1 {
                choices.push(fixed_row(
                    "Chương trình",
                    self.studies
                        .program
                        .or_else(|| programs.first().copied())
                        .map_or(crate::STANDARD.name, |p| p.name),
                ));
            } else {
                choices.push(choice(
                    "Chương trình",
                    self.studies.program.map_or("Chọn chương trình", |p| p.name),
                    Picker::Program,
                ));
            }
        }
        choices
    }
    fn settings(&self, c: Colors) -> Column<'_, Msg> {
        let short = self.short_settings();
        let row_pad = [self.settings_pad(), 14];
        let head = row![
            c.tip(c.square("left", Msg::Settings), "Quay lại (Esc)"),
            label("Cài đặt", if self.width < 850. { 22 } else { 28 }, c.ink).font(BOLD)
        ]
        .spacing(8)
        .align_y(Center);
        let mut choices = self.study_rows(c);
        if self.studies.faculty.is_some() && self.guide.step != 1 {
            choices.push(
                c.settings_btn(
                    row![
                        label("Chương trình đào tạo", 14, c.ink),
                        label(
                            self.school_status(school::Kind::Curriculum),
                            14,
                            if self.school_error(school::Kind::Curriculum) {
                                c.danger
                            } else {
                                c.muted
                            }
                        )
                        .width(Fill)
                        .align_x(iced::Right),
                        icon("file", 16, c.muted)
                    ]
                    .spacing(10)
                    .align_y(Center),
                    school::Kind::Curriculum.open(),
                )
                .padding(row_pad)
                .width(Fill)
                .into(),
            );
        }
        let section = |title: &'static str, group: El<'static>| {
            column![label(title, 16, c.ink).font(BOLD), group].spacing(if short { 6 } else { 10 })
        };
        let studies = self.guided(
            c,
            1,
            section("Thông tin học tập", c.settings_group(choices)),
        );
        let links = c.settings_group(vec![
            container(
                row![
                    row![
                        icon("type", 16, c.muted),
                        column![
                            label("Cỡ chữ", 14, c.ink),
                            label(
                                if self.display_scale < self.text_scale.factor() {
                                    format!("Đang dùng {:.0}%", self.display_scale * 100.)
                                } else {
                                    self.text_scale.label().to_owned()
                                },
                                12,
                                c.muted
                            )
                        ]
                        .spacing(2)
                    ]
                    .spacing(8)
                    .align_y(Center),
                    gap(),
                    c.tip(
                        segmented_sized(
                            c,
                            if self.width < 800. { 36 } else { 42 },
                            12,
                            TextScale::ALL
                                .into_iter()
                                .map(|s| (
                                    s.percent().into(),
                                    self.text_scale == s,
                                    Msg::TextScale(s),
                                ))
                                .collect(),
                        ),
                        "Phím tắt: Ctrl + / - / 0",
                    )
                ]
                .align_y(Center)
                .spacing(8),
            )
            .padding(row_pad)
            .width(Fill)
            .into(),
            c.settings_btn(
                row![
                    icon("bell", 16, c.muted),
                    label("Thông báo", 14, c.ink),
                    gap(),
                    label("Tuỳ chỉnh", 14, c.muted),
                    icon("right", 16, c.muted)
                ]
                .align_y(Center)
                .spacing(8),
                Msg::Alerts(notification_settings::Action::Tab(true)),
            )
            .padding(row_pad)
            .width(Fill)
            .into(),
            c.settings_btn(
                row![
                    icon("plug", 16, c.muted),
                    label("Kết nối AI (MCP)", 14, c.ink),
                    gap(),
                    icon("right", 16, c.muted)
                ]
                .align_y(Center)
                .spacing(8),
                Msg::AiSettings(mcp_settings::Action::Open),
            )
            .padding(row_pad)
            .width(Fill)
            .into(),
            c.settings_btn(
                row![
                    icon("user", 16, c.muted),
                    label("Tài khoản và dữ liệu", 14, c.ink),
                    gap(),
                    icon("right", 16, c.muted)
                ]
                .align_y(Center)
                .spacing(8),
                Msg::Accounts(accounts::Action::Open),
            )
            .padding(row_pad)
            .width(Fill)
            .into(),
            c.settings_btn(
                row![
                    icon("shield", 16, c.muted),
                    label("Quyền riêng tư và dữ liệu", 14, c.ink),
                    gap(),
                    icon("right", 16, c.muted)
                ]
                .align_y(Center)
                .spacing(8),
                Msg::Guide(guide::Action::Privacy),
            )
            .padding(row_pad)
            .width(Fill)
            .into(),
            c.settings_btn(
                row![
                    icon("forum", 16, c.muted),
                    label("Góp ý và báo lỗi", 14, c.ink),
                    gap(),
                    icon("right", 16, c.muted)
                ]
                .align_y(Center)
                .spacing(8),
                Msg::Feedback(feedback::Action::Open),
            )
            .padding(row_pad)
            .width(Fill)
            .into(),
            c.settings_btn(
                row![
                    icon("help", 16, c.muted),
                    label("Hướng dẫn sử dụng", 14, c.ink),
                    gap(),
                    icon("right", 16, c.muted)
                ]
                .align_y(Center)
                .spacing(8),
                Msg::Guide(guide::Action::Help),
            )
            .padding(row_pad)
            .width(Fill)
            .into(),
        ]);
        let spacing = if !short {
            20
        } else if self.height >= 760. {
            16
        } else if self.height >= 660. {
            12
        } else if self.height < 560.
            || self.error.is_some()
            || SITES.into_iter().any(|site| self.waiting(site))
        {
            5
        } else {
            10
        };
        let error = self.error.as_deref().map(|message| self.notice(c, message));
        let links = self.guided(c, 0, section("Ứng dụng", links));
        let update = self.guided(c, 0, self.update_setting(c));
        let about = self.guided(c, 0, self.about(c));
        // On short windows the title bar has room for the footer.
        let mut left = column![studies, self.guided(c, 0, self.sync_card(c))]
            .spacing(spacing)
            .width(Fill);
        let col_gap = if self.width < 800. { 12 } else { 28 };
        let head = if self.inline_about() {
            row![container(head).width(Fill), container(about).width(Fill)]
                .spacing(col_gap)
                .align_y(Center)
        } else {
            left = left.push(about);
            head
        };
        let right = column![update, links].spacing(spacing).width(Fill);
        column![head, error, row![left, right].spacing(col_gap)]
            .spacing(spacing)
            .max_width(1120)
    }
    fn inline_about(&self) -> bool {
        self.width < 960. || self.height < 660.
    }
    // Who made the app, and the two things nobody opens often: the source and the uninstaller.
    fn about(&self, p: Colors) -> El<'static> {
        let logo = svg(LOGO.clone()).width(32).height(32);
        let name = column![
            row![
                label("Lumus", 14, p.ink).font(BOLD),
                label(env!("CARGO_PKG_VERSION"), 14, p.muted)
            ]
            .spacing(6),
            label(format!("© 2026 {AUTHOR}"), 12, p.muted)
        ]
        .spacing(2);
        let link = |words: El<'static>, msg| p.btn(words, msg, CLEAR).padding([4, 6]);
        let remove: El<'static> = if crate::flatpak() {
            label("Gỡ cài đặt do Flatpak quản lý", 12, p.muted).into()
        } else {
            p.btn(
                row![
                    icon("trash", 13, p.danger),
                    label("Gỡ Lumus…", 13, p.danger)
                ]
                .spacing(6)
                .align_y(Center),
                Msg::Uninstall,
                CLEAR,
            )
            .padding(padding::top(4).bottom(4).left(6).right(0))
            .into()
        };
        let actions = row![
            link(
                row![
                    label(
                        if self.width < 980. * self.display_scale {
                            "GitHub"
                        } else {
                            "Mã nguồn trên GitHub"
                        },
                        13,
                        p.blue
                    ),
                    icon("open", 13, p.blue)
                ]
                .spacing(6)
                .align_y(Center)
                .into(),
                Msg::Open("https://github.com/Shinkiisme/Lumus".into()),
            ),
            remove
        ]
        .spacing(8)
        .align_y(Center);
        let identity = row![logo, name].spacing(10).align_y(Center);
        row![identity, gap(), actions]
            .align_y(Center)
            .width(Fill)
            .into()
    }
    fn picker_list(&self, p: Colors, picker: Picker) -> Column<'static, Msg> {
        let height = if self.height < 560. { 56 } else { 64 };
        let chosen = |on: bool| Some(on);
        let faculty = self.studies.faculty;
        let (title, cards): (_, Vec<El<'static>>) = match picker {
            Picker::Faculty => (
                "Chọn khoa",
                FACULTIES
                    .into_iter()
                    .map(|f| {
                        let note = format!("{} ngành", f.majors.len());
                        let on = chosen(faculty == Some(f));
                        p.card(
                            height,
                            faculty_icon(f.key),
                            f.name,
                            note,
                            on,
                            Msg::Faculty(f),
                        )
                    })
                    .collect(),
            ),
            Picker::Major => {
                let none = chosen(self.studies.major.is_none());
                let mut cards = vec![p.card(
                    height,
                    "circles",
                    NO_MAJOR,
                    String::new(),
                    none,
                    Msg::Major(None),
                )];
                cards.extend(faculty.iter().flat_map(|f| f.majors).map(|&m| {
                    let on = chosen(self.studies.major == Some(m));
                    p.card(height, "cap", m.0, String::new(), on, Msg::Major(Some(m)))
                }));
                ("Chọn ngành", cards)
            }
            Picker::Program => (
                "Chọn chương trình học",
                PROGRAMS
                    .into_iter()
                    .filter(|program| {
                        faculty.is_some_and(|f| f.offers(self.studies.major, *program))
                    })
                    .map(|program| {
                        let sites: Vec<&str> = sites_for(faculty, Some(program))
                            .iter()
                            .map(|site| site.name)
                            .collect();
                        let note = format!("Đồng bộ {}", sites.join(" và "));
                        let on = chosen(self.studies.program == Some(program));
                        let symbol = program_icon(program.key);
                        p.card(
                            height,
                            symbol,
                            program.name,
                            note,
                            on,
                            Msg::Program(program),
                        )
                    })
                    .collect(),
            ),
        };
        let head = row![
            p.tip(p.square("left", Msg::Close), "Quay lại (Esc)"),
            label(title, if self.width < 850. { 22 } else { 28 }, p.ink).font(BOLD)
        ]
        .align_y(Center)
        .spacing(8);
        let grid = widget::Grid::with_children(cards)
            .columns(if self.width < 700. { 1 } else { 2 })
            .spacing(8)
            .height(iced::Length::Shrink);
        column![head, grid].spacing(12)
    }
    fn layer<'a>(&self, content: El<'a>, t: f32, width: f32) -> El<'a> {
        let lift = 22. * (1. - t);
        let scale = 1. - 0.055 * (1. - t).powi(2);
        let t = (t * 3.).min(1.);
        let content = widget::float(container(content).max_width(width))
            .scale(scale)
            .translate(move |_, _| iced::Vector::new(0., lift))
            .style(|_| Default::default());
        let pad = if self.height < 560. { 12 } else { 32 };
        let body = hidden_scroll(container(opaque(content)).padding([pad, 24]).center_x(Fill));
        let shade = if self.dark {
            Color::from_rgb8(8, 9, 13)
        } else {
            Color::from_rgb8(214, 218, 228)
        };
        // Without a picture there is nothing to show through, so the veil is nearly solid.
        let veil = if self.frost.is_some() { 0.58 } else { 0.82 };
        let veil = container(space())
            .width(Fill)
            .height(Fill)
            .style(move |_| panel(shade.scale_alpha(veil * t), 0));
        let mut layer = widget::Stack::new().width(Fill).height(Fill);
        if let Some(frost) = &self.frost {
            layer = layer.push(
                widget::image(frost.clone())
                    .content_fit(iced::ContentFit::Fill)
                    .opacity(t)
                    .width(Fill)
                    .height(Fill),
            );
        }
        let content = container(body).center(Fill);
        let layer = layer.push(veil).push(content);
        opaque(mouse_area(layer).on_press(Msg::Close))
    }
    fn uninstall_dialog<'a>(&self, p: Colors, state: &'a Uninstall) -> El<'a> {
        let mut view = column![].spacing(16);
        match state {
            Uninstall::Confirm => {
                let mut card = column![
                    label("Các mục sau sẽ bị xoá khỏi máy này", 16, p.ink),
                    label(
                        if cfg!(target_os = "macos") {
                            "•  Ứng dụng Lumus.app\n•  Tác vụ nhắc hạn\n•  Đăng nhập Courses và Google trong Keychain\n•  Cài đặt, tài liệu và dữ liệu Lumus, kể cả bản cũ"
                        } else {
                            "•  Ứng dụng và mục trong menu\n•  Tác vụ nhắc hạn\n•  Đăng nhập Courses và Google\n•  Cài đặt, tài liệu và dữ liệu Lumus, kể cả bản cũ"
                        },
                        16,
                        p.ink
                    )
                ]
                .spacing(16);
                card = card.push(label(
                    "Bài trên Courses và lịch trên Google vẫn được giữ.",
                    14,
                    p.muted,
                ));
                if self.preview {
                    card = card.push(label("Chế độ xem trước sẽ không xoá gì.", 14, p.muted));
                } else if self.any_worker_busy() {
                    card = card.push(label(
                        "Chờ đồng bộ hoặc tải xuống xong rồi hãy gỡ.",
                        14,
                        p.muted,
                    ));
                }
                let can_remove = !self.any_worker_busy();
                view = view
                    .push(p.heading(label("Gỡ Lumus?", 22, p.ink).font(BOLD)))
                    .push(p.body(card))
                    .push(
                        row![
                            gap(),
                            p.btn(label("Huỷ", 14, p.ink), Msg::Close, CLEAR)
                                .style(move |_, s| {
                                    let bg = match s {
                                        button::Status::Hovered => p.hover,
                                        button::Status::Pressed => p.tint,
                                        _ => p.sky.scale_alpha(p.ink.a),
                                    };
                                    button::Style {
                                        background: Some(bg.into()),
                                        text_color: p.ink,
                                        border: border::rounded(8).width(1).color(p.line),
                                        ..Default::default()
                                    }
                                }),
                            p.danger_btn(
                                label("Gỡ Lumus", 14, if can_remove { p.danger } else { p.muted })
                                    .font(BOLD),
                                Msg::ConfirmUninstall,
                            )
                            .on_press_maybe(can_remove.then_some(Msg::ConfirmUninstall))
                        ]
                        .spacing(12),
                    );
            }
            Uninstall::Running => view = view.push(p.body(label("Đang gỡ Lumus…", 16, p.ink))),
            Uninstall::Failed(errors) => {
                view = view
                    .push(label("Chưa gỡ xong Lumus", 22, p.danger).font(BOLD))
                    .push(
                        p.body(
                            container(vertical_scroll(
                                p,
                                container(label(errors.as_str(), 16, p.ink))
                                    .padding(padding::right(14)),
                            ))
                            .max_height((self.height - HEADER - 240.).max(120.)),
                        ),
                    )
                    .push(row![
                        gap(),
                        p.danger_btn(label("Thoát", 14, p.danger).font(BOLD), Msg::Exit)
                    ]);
            }
        }
        view.into()
    }
    fn recent(&self, colors: Colors, t: f32) -> Column<'_, Msg> {
        let p = colors.entrance(stage(t, 0));
        let title = self.inbox_header(p);
        let pinned = self.pins.show;
        let list = if pinned {
            self.pins.list()
        } else {
            &self.notices
        };
        let mut page = column![container(title).center_y(48)].width(Fill);
        if let Some(message) = self.pins.error.as_deref() {
            page = page
                .push(space().height(8))
                .push(self.pin_error_banner(p, message));
        }
        if !pinned && let Some(message) = self.error.as_deref() {
            page = page.push(space().height(8)).push(self.notice(p, message));
        }
        if pinned && self.pins.undo.is_some() {
            page = page.push(space().height(8)).push(
                container(
                    row![
                        label("Đã bỏ ghim thông báo", 14, p.ink).width(Fill),
                        p.btn(
                            label("Hoàn tác", 14, p.blue).font(BOLD),
                            Msg::Pins(pins::Action::Undo),
                            p.tint,
                        )
                    ]
                    .align_y(Center)
                    .spacing(8),
                )
                .padding([8, 12])
                .width(Fill)
                .style(move |_| p.surface(12)),
            );
        }
        if list.is_empty() {
            let (symbol, heading, hint) = if pinned {
                (
                    "pin",
                    "Chưa ghim thông báo nào",
                    "Bấm biểu tượng ghim ở thông báo quan trọng để giữ lại trên máy.",
                )
            } else {
                (
                    "bell",
                    "Chưa có thông báo nào",
                    "Nhắc hạn và bài mới sẽ hiện ở đây.",
                )
            };
            return page.push(space().height(20)).push(self.state_block(
                p,
                symbol,
                heading,
                Some(hint.into()),
                None,
            ));
        }
        if pinned {
            page = page.push(space().height(4)).push(label(
                "Lưu trên máy cho đến khi bạn bỏ ghim.",
                14,
                p.muted,
            ));
        }
        if !pinned {
            let mut bar = Row::new().spacing(4);
            for s in ["Tất cả", "Deadline", "Lịch thi", "Tin trường", "Diễn đàn"] {
                bar = bar.push(filter_button(
                    p,
                    s.to_string(),
                    self.source == s,
                    Msg::Source(s),
                ));
            }
            let mark_all = list
                .iter()
                .filter(|n| {
                    self.source == "Tất cả"
                        || self.members(n).iter().any(|m| source(m) == self.source)
                })
                .any(|n| !self.read.contains(&notice_key(n)))
                .then(|| {
                    p.text_action(
                        row![
                            icon("tick", 16, p.blue),
                            label("Đánh dấu tất cả đã đọc", 14, p.blue)
                        ]
                        .spacing(5)
                        .align_y(Center),
                        Msg::ReadAll,
                    )
                });
            page = page.push(space().height(8)).push(
                row![container(bar.wrap()).width(Fill), mark_all]
                    .spacing(4)
                    .align_y(Center),
            );
            if !list.iter().any(|n| {
                self.source == "Tất cả" || self.members(n).iter().any(|m| source(m) == self.source)
            }) {
                return page.push(space().height(20)).push(self.state_block(
                    p,
                    "bell",
                    "Chưa có thông báo từ nguồn này",
                    None,
                    Some(row![p.btn(
                        label("Xem tất cả", 14, p.blue).font(BOLD),
                        Msg::Source("Tất cả"),
                        p.next,
                    )]),
                ));
            }
        }
        let read: fn(usize) -> Msg = if pinned { Msg::ReadPinned } else { Msg::Read };
        let pin: fn(usize) -> pins::Action = if pinned {
            pins::Action::Unpin
        } else {
            pins::Action::Recent
        };
        let forget: Option<fn(usize) -> Msg> = (!pinned).then_some(Msg::Forget);
        page.push(self.notice_groups(colors, t, list, read, pin, forget))
    }
    // The notices of each day, every row opening the reader and carrying its pin.
    fn notice_groups<'a>(
        &self,
        colors: Colors,
        t: f32,
        list: &'a [Notice],
        read: fn(usize) -> Msg,
        pin: fn(usize) -> pins::Action,
        forget: Option<fn(usize) -> Msg>,
    ) -> Column<'a, Msg> {
        let p = colors.entrance(stage(t, 0));
        let mut page = Column::new().width(Fill);
        let stamp = |at| chrono::DateTime::from_timestamp(at, 0).map(|t| t.with_timezone(&Local));
        let date = reminders::notice_day;
        let mut index = 0;
        let mut visible = 0;
        let mut shown = std::collections::BTreeSet::new();
        for day in list.chunk_by(|a, b| date(a) == date(b)) {
            let name = date(&day[0]).map_or_else(
                || "Khác".into(),
                |day| match (self.now.date() - day).num_days() {
                    0 => "Hôm nay".into(),
                    1 => "Hôm qua".into(),
                    _ => day.format("%d/%m/%Y").to_string(),
                },
            );
            let mut rows = Vec::new();

            for notice in day {
                if self.pins.show
                    && self
                        .card(notice)
                        .is_some_and(|c| !shown.insert(c.group.as_str()))
                {
                    index += 1;
                    continue;
                }
                if !self.pins.show
                    && self.source != "Tất cả"
                    && !self
                        .members(notice)
                        .iter()
                        .any(|m| source(m) == self.source)
                {
                    index += 1;
                    continue;
                }
                let (at, kind, body, _, _) = notice;
                let alpha = row_stage(t, visible);
                let p = colors.fade(alpha);
                let time = if kind == "Tin trường" {
                    String::new()
                } else {
                    stamp(*at).map_or_else(String::new, |t| t.format("%H:%M").to_string())
                };
                let mut entry = notice_summary(p, kind, body);
                if let Some(card) = self.card(notice) {
                    let mut info = vec![];
                    if card.sources.len() > 1 {
                        info.push(format!("{} nguồn", card.sources.len()));
                    }
                    if !card.quote.is_empty() {
                        info.push(if card.due.is_empty() {
                            "Kiểm tra hạn".into()
                        } else {
                            format!("Hạn {}", card.due)
                        });
                    }
                    if !info.is_empty() {
                        entry = entry.push(label(info.join(" · "), 13, p.blue));
                    }
                }
                let pinned = self.members(notice).iter().any(|m| self.pins.has(m));
                let pin = p.tip(
                    p.btn(
                        container(icon("pin", 16, if pinned { p.blue } else { p.muted }))
                            .center(30),
                        Msg::Pins(pin(index)),
                        CLEAR,
                    )
                    .padding(0),
                    if pinned { "Bỏ ghim" } else { "Ghim" },
                );
                let forget = forget.map(|forget| {
                    p.tip(
                        button(container(icon("trash", 16, p.muted)).center(30))
                            .on_press(forget(index))
                            .padding(0)
                            .style(move |_, s| {
                                let bg = match s {
                                    button::Status::Hovered => mix(p.paper, p.danger, 0.14),
                                    button::Status::Pressed => mix(p.paper, p.danger, 0.24),
                                    _ => CLEAR,
                                };
                                button::Style {
                                    background: Some(bg.into()),
                                    border: border::rounded(8),
                                    ..Default::default()
                                }
                            }),
                        "Xoá thông báo này",
                    )
                });
                let unread = !self.pins.show && !self.read.contains(&notice_key(notice));
                let content = row![
                    entry,
                    row![
                        unread.then(|| container(space())
                            .width(7)
                            .height(7)
                            .style(move |_| panel(p.blue, 4))),
                        label(time, 14, p.muted),
                        pin,
                        forget
                    ]
                    .spacing(6)
                    .align_y(Center)
                ]
                .spacing(16);
                rows.push(
                    p.settings_btn(content, read(index))
                        .width(Fill)
                        .padding(row_padding(13., 14., alpha))
                        .into(),
                );
                index += 1;
                visible += 1;
            }
            if rows.is_empty() {
                continue;
            }
            page = page
                .push(space().height(18))
                .push(label(name, 16, p.ink).font(BOLD))
                .push(space().height(8))
                .push(p.settings_group(rows));
        }
        page
    }
    fn timeline<'a>(&self, colors: Colors, rows: &[&'a Item], shown: usize, t: f32) -> El<'a> {
        let mut list = Column::new().width(Fill);
        let next_task = rows
            .iter()
            .take(shown)
            .position(|i| self.display_status(i) != Status::Submitted);
        for (idx, i) in rows.iter().take(shown).enumerate() {
            let mut alpha = self.row_alpha(t, idx);
            if matches!(&self.change, Some(Change::Sites(sites)) if sites.contains(&i.site)) {
                alpha = alpha.min(self.changed_alpha());
            }
            let p = colors.fade(alpha);
            let day = i.due.date();
            let same_section = |other: &Item| {
                if self.group == Group::Course {
                    course_key(i) == course_key(other)
                } else {
                    other.due.date() == day
                }
            };
            let prev = idx > 0 && same_section(rows[idx - 1]);
            let next = rows.get(idx + 1).is_some_and(|i| same_section(i));
            let date = day.format(if day.year() == self.now.year() {
                "%d/%m"
            } else {
                "%d/%m/%Y"
            });
            if !prev {
                if idx > 0 {
                    list = list.push(space().height(24))
                }
                let count = rows[idx..].iter().take_while(|i| same_section(i)).count();
                let unit = if rows[idx..idx + count]
                    .iter()
                    .any(|i| i.site == agenda::PERSONAL)
                {
                    "việc"
                } else {
                    "bài"
                };
                let header = if self.group == Group::Course {
                    row![
                        label(
                            if i.course.is_empty() {
                                i.site.name
                            } else {
                                &i.course
                            },
                            16,
                            p.ink
                        )
                        .font(BOLD)
                        .width(Fill),
                        label(format!("{count} {unit}"), 13, p.muted)
                    ]
                } else {
                    row![
                        label(day_name(day, self.now.date()), 16, p.ink).font(BOLD),
                        label(format!("{date}, {count} {unit}"), 13, p.muted),
                        line(p.line)
                    ]
                };
                list = list
                    .push(header.spacing(12).align_y(Center))
                    .push(space().height(12))
            }
            if self.display_status(i) == Status::Submitted {
                if prev {
                    list = list.push(line(p.line));
                }
                list = list.push(completed_task(
                    p,
                    i,
                    self.group == Group::Course,
                    self.classroom.status(i),
                ));
                continue;
            }
            let mut subtitle = match (self.preview, self.group == Group::Course) {
                _ if i.site == agenda::PERSONAL && i.course.is_empty() => "Cá nhân".into(),
                (true, true) => String::new(),
                (true, false) => i.course.clone(),
                (false, true) => i.site.name.to_owned(),
                (false, false) if i.course.is_empty() => i.site.name.to_owned(),
                (false, false) => format!("{}, {}", i.site.name, i.course),
            };
            let classroom_status = self.classroom.status(i);
            if i.status != Status::Open || classroom_status == Some("Đã huỷ nộp") {
                if !subtitle.is_empty() {
                    subtitle.push_str(", ");
                }
                subtitle.push_str(classroom_status.unwrap_or(task_label(i).1))
            }
            let overdue = i.due <= self.now;
            let row = self.timeline_row(
                p,
                TimelineRow {
                    alpha,
                    at: i.due,
                    mark: Some(planner::Mark::due(i)),
                    tick: Some(task_tick(p, i)),
                    title: &i.title,
                    subtitle,
                    remain: remaining(i, self.now),
                    action: Some(Msg::Detail(i.key())),
                    active: next_task == Some(idx),
                    show_date: self.group == Group::Course,
                    overdue,
                    expanded: false,
                    prev,
                    next,
                },
            );
            list = list.push(row);
        }
        list.into()
    }
    fn rail(
        p: Colors,
        accent: Color,
        active: bool,
        prev: bool,
        next: bool,
        mark: Option<planner::Mark>,
    ) -> El<'static> {
        let axis = |visible| {
            container(space()).width(1).height(Fill).style(move |_| {
                panel(
                    if visible {
                        p.rule.scale_alpha(if p.dark() { 0.6 } else { 0.85 })
                    } else {
                        CLEAR
                    },
                    0,
                )
            })
        };
        let dot = container(space()).width(12).height(12).style(move |_| {
            panel(if active { accent } else { p.paper }, 6)
                .border(border::rounded(6).color(accent).width(2))
        });
        column![
            axis(prev),
            mark.map_or_else(|| El::from(dot), |m| container(m.view(p)).center(14).into()),
            axis(next)
        ]
        .width(14)
        .height(Fill)
        .align_x(Center)
        .into()
    }
    fn skeleton(&self, p: Colors) -> El<'static> {
        use iced::Length::FillPortion;
        let narrow = self.width < 940.;
        let bar = move |w, h| {
            container(space())
                .width(w)
                .height(h)
                .style(move |_| panel(p.line, 4))
        };
        let mut list = Column::new();
        for i in 0..3 {
            let time = container(bar(40.into(), 12))
                .width(if self.group == Group::Course { 80 } else { 52 })
                .align_x(iced::Right);
            let info = column![
                row![bar(FillPortion(11), 14), space().width(FillPortion(9))],
                row![bar(FillPortion(3), 10), space().width(FillPortion(7))]
            ]
            .spacing(12)
            .width(Fill);
            list = list.push(
                row![time, Self::rail(p, p.rule, false, i > 0, i < 2, None), info]
                    .spacing(if narrow { 8 } else { 16 })
                    .padding([0, if narrow { 4 } else { 12 }])
                    .align_y(Center)
                    .height(80),
            );
        }
        list.into()
    }
    fn timeline_row<'a>(&self, p: Colors, entry: TimelineRow<'a>) -> El<'a> {
        let TimelineRow {
            mark,
            tick,
            alpha,
            at,
            title,
            subtitle,
            remain,
            action,
            active,
            show_date,
            overdue,
            expanded,
            prev,
            next,
        } = entry;
        let narrow = self.width < 940.;
        let exam = self.section == EXAMS;
        let date = at.format(if exam || at.year() == self.now.year() {
            "%d/%m"
        } else {
            "%d/%m/%Y"
        });
        let bg = if active { p.next } else { CLEAR };
        let rail_color = if overdue {
            p.danger
        } else if active {
            p.blue
        } else {
            p.rule
        };
        let rail = Self::rail(p, rail_color, active, prev, next, mark);
        let mut info = column![label(title, 16, p.ink).font(if active { BOLD } else { FONT })]
            .spacing(8)
            .width(Fill);
        if !subtitle.is_empty() {
            info = info.push(label(subtitle, 14, p.muted));
        }
        if !exam && let Some(note) = night_note(at) {
            info = info.push(label(note, 12, p.muted).font(BOLD));
        }

        let meta = if remain.is_empty() {
            None
        } else {
            let (pill_bg, pill_fg, bold) = if overdue {
                (
                    mix(p.paper, p.danger, 0.12).scale_alpha(p.ink.a),
                    p.danger,
                    true,
                )
            } else if active {
                (p.tint, p.blue, false)
            } else {
                (CLEAR, p.muted, false)
            };
            Some(
                container(label(remain, 14, pill_fg).font(if bold { BOLD } else { FONT }))
                    .padding([4, 8])
                    .style(move |_| panel(pill_bg, 8)),
            )
        };
        let time = label(
            at.format("%H:%M").to_string(),
            16,
            if overdue {
                p.danger
            } else if active {
                p.blue
            } else {
                p.ink
            },
        );
        let time_width = if show_date || exam { 80 } else { 52 };
        let inset = if narrow { 4 } else { 12 };
        let spacing = if narrow { 8 } else { 16 };
        let when: El<'a> = if show_date || exam {
            column![label(date.to_string(), 12, p.muted), time]
                .width(time_width)
                .align_x(iced::Right)
                .spacing(4)
                .into()
        } else {
            time.width(time_width).align_x(iced::Right).into()
        };
        let leading = (!exam).then(|| tick.unwrap_or_else(|| space().width(20).into()));
        let mut content = row![
            leading,
            when,
            rail,
            container(info).padding(row_padding(if narrow { 10. } else { 16. }, 0., alpha))
        ]
        .spacing(spacing)
        .align_y(Center)
        .height(iced::Length::Shrink);
        if let Some(meta) = meta {
            content = content.push(meta);
        }
        if exam {
            let chevron: El<'static> =
                crate::icons::rotated_icon("right", 16, p.muted, if expanded { 90. } else { 0. })
                    .into();
            content = content.push(chevron);
        }
        let entry: El<'a> = match action {
            Some(action) => p
                .rounded_btn(content, action, bg, 12)
                .width(Fill)
                .padding([0, inset])
                .into(),
            None => container(content)
                .width(Fill)
                .padding([0, inset])
                .style(move |_| panel(bg, 12))
                .into(),
        };
        if !next {
            return entry;
        }
        // Continue the timeline across the gap between hover backgrounds.
        let connector = container(space())
            .width(1)
            .height(4)
            .style(move |_| panel(p.rule.scale_alpha(if p.dark() { 0.6 } else { 0.85 }), 0));
        column![
            entry,
            container(container(connector).center_x(14)).padding(padding::left(
                u32::from(inset) + time_width + spacing + if exam { 0 } else { 20 + spacing }
            ))
        ]
        .into()
    }
    fn week_mode(&self) -> bool {
        if self.planner || self.width >= 940. {
            self.calendar_week
        } else {
            !self.show_month
        }
    }
    fn week_start(&self) -> NaiveDate {
        self.calendar_date
            - chrono::Days::new(self.calendar_date.weekday().num_days_from_monday() as u64)
    }
    fn calendar<'a>(&self, p: Colors, items: &[&'a Item], upcoming: &[NaiveDateTime]) -> El<'a> {
        let narrow = self.width < 940.;
        let weekly = self.week_mode();
        let m = if weekly {
            self.week_start()
        } else {
            first(self.calendar_date)
        };
        let cell_height = if narrow {
            34
        } else if self.height < 680. {
            38
        } else {
            46
        };
        let mut grid = Column::new().width(Fill);
        if !narrow {
            // One line at >=1107px, two clean rows below so controls never clip at 1000px.
            let end = m + chrono::Days::new(6);
            let title = if weekly && m.month() == end.month() {
                if m.year() == self.now.year() {
                    format!("{}–{}/{}", m.day(), end.day(), m.month())
                } else {
                    format!("{}–{}/{}/{}", m.day(), end.day(), m.month(), m.year())
                }
            } else if weekly {
                if m.year() == end.year() && end.year() == self.now.year() {
                    format!("{}/{}–{}/{}", m.day(), m.month(), end.day(), end.month())
                } else if m.year() == end.year() {
                    format!(
                        "{}/{}–{}/{}/{}",
                        m.day(),
                        m.month(),
                        end.day(),
                        end.month(),
                        end.year()
                    )
                } else {
                    format!(
                        "{}/{}/{:02}–{}/{}/{:02}",
                        m.day(),
                        m.month(),
                        m.year().rem_euclid(100),
                        end.day(),
                        end.month(),
                        end.year().rem_euclid(100),
                    )
                }
            } else if m.year() == self.now.year() {
                format!("Tháng {}", m.month())
            } else {
                format!("Tháng {}/{}", m.month(), m.year())
            };
            let (back, ahead) = if weekly {
                ("Tuần trước", "Tuần sau")
            } else {
                ("Tháng trước", "Tháng sau")
            };
            let views = segmented_sized(
                p,
                44,
                12,
                vec![
                    ("Tuần".into(), weekly, Msg::CalendarView(true)),
                    ("Tháng".into(), !weekly, Msg::CalendarView(false)),
                ],
            );
            let nav = row![
                p.tip(p.small_square("left", Msg::Shift(-1)), back),
                p.tip(p.small_square("right", Msg::Shift(1)), ahead),
                p.tip(p.small_square("expand", Msg::Planner), "Phóng to lịch"),
            ]
            .spacing(2)
            .align_y(Center);
            if self.width < 1107. {
                grid = grid
                    .push(
                        row![
                            label(title, 15, p.ink)
                                .font(BOLD)
                                .wrapping(text::Wrapping::None),
                            gap(),
                            nav
                        ]
                        .spacing(4)
                        .align_y(Center),
                    )
                    .push(space().height(6))
                    .push(container(views).center_x(Fill))
                    .push(space().height(8));
            } else {
                let header = row![
                    label(title, 15, p.ink)
                        .font(BOLD)
                        .wrapping(text::Wrapping::None),
                    gap(),
                    views,
                    space().width(4),
                    nav
                ]
                .spacing(2)
                .align_y(Center);
                grid = grid.push(header).push(space().height(8));
            }
        } else if !weekly {
            let month_title = if m.year() == self.now.year() {
                format!("Tháng {}", m.month())
            } else {
                format!("Tháng {}/{}", m.month(), m.year())
            };
            let header = row![
                label(month_title, 16, p.ink).font(BOLD),
                gap(),
                p.btn(label("Xem tuần", 14, p.blue), Msg::ToggleMonth, CLEAR),
                p.tip(p.square("left", Msg::Shift(-1)), "Tháng trước"),
                p.tip(p.square("right", Msg::Shift(1)), "Tháng sau"),
                p.tip(p.square("expand", Msg::Planner), "Phóng to lịch"),
            ]
            .align_y(Center);
            grid = grid.push(header).push(space().height(6));
        }
        if !narrow {
            let body = if weekly {
                let p = if matches!(self.change, Some(Change::Calendar(_))) {
                    p.entrance(self.changed_alpha())
                } else {
                    p
                };
                self.mini_week(p, items)
            } else {
                self.month_grid(p, items, upcoming, m, cell_height)
            };
            return grid.push(body).into();
        }
        grid.push(self.month_grid(p, items, upcoming, m, cell_height))
            .into()
    }
    fn month_grid<'a>(
        &self,
        p: Colors,
        items: &[&'a Item],
        upcoming: &[NaiveDateTime],
        m: NaiveDate,
        cell_height: u32,
    ) -> El<'a> {
        let narrow = self.width < 940.;
        let weekly = self.week_mode() && narrow;
        let mut grid = Column::new().width(Fill);
        let mut names = Row::new();
        for s in ["T2", "T3", "T4", "T5", "T6", "T7", "CN"] {
            names = names.push(container(label(s, 12, p.muted)).center_x(Fill).center_y(
                if weekly {
                    18
                } else if self.height < 680. {
                    24
                } else {
                    32
                },
            ));
        }
        grid = grid.push(names);
        let p = if matches!(self.change, Some(Change::Calendar(_))) {
            p.entrance(self.changed_alpha())
        } else {
            p
        };
        let offset = if weekly {
            0
        } else {
            m.weekday().num_days_from_monday()
        };
        let mut index = 0;
        let mut day = m;
        while day.month() == m.month() {
            let mut week = Row::new().width(Fill);
            for _ in 0..7 {
                if index < offset || (!weekly && day.month() != m.month()) {
                    week = week.push(gap());
                    index += 1;
                    continue;
                }
                let due = Self::due_on(items, day);
                let personal = due.iter().filter(|i| i.site == agenda::PERSONAL).count();
                let deadlines = due.len() - personal;
                let today = day == self.now.date();
                let selected = self.day == Some(day);
                let exams = upcoming.iter().filter(|at| at.date() == day).count();
                let lessons = self.lessons_on(day).iter().filter(|l| !l.off).count();
                let google = self.google_on(day).len();
                let empty = due.is_empty() && exams == 0 && google == 0;
                let color = if today {
                    p.paper
                } else if lessons > 0 || !empty {
                    p.ink
                } else {
                    p.muted
                };
                let num = label(day.day().to_string(), 14, color).font(if empty && !today {
                    FONT
                } else {
                    BOLD
                });
                let dots = planner::marks(p, lessons > 0, exams > 0, &due, google > 0);
                let size = if narrow {
                    24
                } else if self.height < 680. {
                    26
                } else {
                    30
                };
                let circle =
                    container(num)
                        .center(size)
                        .padding(padding::top(1))
                        .style(move |_| {
                            let base = panel(
                                if today {
                                    p.blue
                                } else if selected {
                                    p.tint
                                } else {
                                    CLEAR
                                },
                                size / 2,
                            );
                            if today && selected {
                                base.border(border::rounded(size / 2).width(2).color(p.ink))
                            } else {
                                base
                            }
                        });
                let content = container(column![circle, dots].align_x(Center).spacing(2))
                    .center_x(Fill)
                    .center_y(cell_height);
                let cell = button(content)
                    .width(Fill)
                    .padding(0)
                    .on_press(Msg::Day(day))
                    .style(move |_, s| {
                        let bg = match s {
                            button::Status::Hovered => mix(p.sky, p.blue, 0.07),
                            button::Status::Pressed => p.tint,
                            _ => CLEAR,
                        };
                        button::Style {
                            background: Some(bg.into()),
                            border: border::rounded(cell_height / 2),
                            ..Default::default()
                        }
                    });
                week = if lessons > 0 || !empty {
                    week.push(p.tip(
                        cell,
                        day_summary(lessons, deadlines, exams, personal + google),
                    ))
                } else {
                    week.push(cell)
                };
                index += 1;
                day = day.succ_opt().unwrap()
            }
            grid = grid.push(week);
            if weekly {
                let end = m + chrono::Days::new(6);
                let month = if m.month() == end.month() {
                    format!("Tháng {}", m.month())
                } else {
                    format!("Tháng {}–{}", m.month(), end.month())
                };
                let month = if self.calendar_date.year() != self.now.year() {
                    format!("{month}/{}", self.calendar_date.year())
                } else {
                    month
                };
                let toggle = column![
                    label(month, 14, p.ink).font(BOLD),
                    label("Xem tháng", 12, p.blue)
                ]
                .spacing(2);
                let strip = row![
                    p.btn(toggle, Msg::ToggleMonth, CLEAR),
                    p.tip(p.square("left", Msg::Shift(-1)), "Tuần trước"),
                    grid,
                    p.tip(p.square("right", Msg::Shift(1)), "Tuần sau"),
                    p.tip(p.square("expand", Msg::Planner), "Phóng to lịch")
                ]
                .align_y(Center)
                .width(Fill);
                grid = column![strip];
                break;
            }
        }
        grid = grid.push(
            container(planner::legend(p))
                .padding(padding::top(6))
                .center_x(Fill),
        );
        grid.into()
    }
    fn reader<'a>(&'a self, p: Colors, notice: &'a Notice) -> El<'a> {
        let (_, kind, body, link, article) = notice;
        let pinned = self.members(notice).iter().any(|m| self.pins.has(m));
        let body = reminders::tidy(body);
        let (title, source) = body.split_once('\n').unwrap_or((&body, ""));
        let header = p.heading(
            column![
                label(title.to_owned(), 22, p.ink).font(BOLD),
                row![
                    icon("bell", 16, p.muted),
                    label(kind, 14, p.muted),
                    p.text_action(
                        row![
                            icon("pin", 14, if pinned { p.blue } else { p.muted }),
                            label(
                                if pinned { "Bỏ ghim" } else { "Ghim" },
                                14,
                                if pinned { p.blue } else { p.muted }
                            )
                        ]
                        .spacing(6)
                        .align_y(Center),
                        Msg::Pins(pins::Action::Reading)
                    )
                ]
                .spacing(8)
                .align_y(Center)
            ]
            .spacing(8),
        );
        let mut content = Column::new().spacing(12);
        if let Some(message) = self.pins.error.as_deref() {
            content = content.push(self.pin_error_banner(p, message));
        }
        if !source.is_empty() {
            content = content.push(label(source.to_owned(), 14, p.muted));
        }
        if let Some(card) = self.card(notice) {
            if !card.quote.is_empty() {
                content = content.push(label(card.quote.trim(), 14, p.ink));
            }
            if !card.due.is_empty() {
                let before = if card.before.is_empty() {
                    String::new()
                } else {
                    format!("{} → ", card.before)
                };
                content =
                    content.push(label(format!("Hạn {before}{}", card.due), 15, p.blue).font(BOLD));
            }
            for (name, url) in &card.sources {
                if url != link && agenda::browser_url(url).is_some() {
                    content = content.push(p.text_action(
                        label(format!("Mở {name}"), 14, p.blue),
                        Msg::Open(url.clone()),
                    ));
                }
            }
            for (action, member, name) in &card.actions {
                if *action == "edit" {
                    content = content.push(
                        text_input("hh:mm dd/mm/yyyy", &self.notice_due)
                            .on_input(Msg::NoticeDue)
                            .padding(8)
                            .size(14),
                    );
                }
                content = content.push(p.text_action(
                    label(name.as_str(), 14, p.blue),
                    Msg::NoticeDecision(
                        card.group.clone(),
                        card.version.clone(),
                        action,
                        member.clone(),
                    ),
                ));
            }
        }
        let body_text = if article.is_empty() {
            label("Không có nội dung.", 14, p.muted).into()
        } else {
            self.copyable(p, article)
        };
        content = content.push(body_text);
        self.article(
            p,
            header,
            content.into(),
            if link.starts_with("personal-") {
                ""
            } else {
                link
            },
            None,
            None,
        )
    }
    fn article<'a>(
        &self,
        p: Colors,
        header: El<'a>,
        body: El<'a>,
        link: &str,
        submit: Option<(Site, u64)>,
        personal_edit: Option<(u64, bool)>,
    ) -> El<'a> {
        let short = self.height < 560.;
        let mut view = column![
            header,
            line(p.line),
            container(vertical_scroll(p, body).width(Fill))
                .max_height((self.height - if short { 204. } else { 264. }).clamp(130., 440.))
        ]
        .spacing(if short { 12 } else { 18 });
        // A notice can use the Classroom root to identify its source even if
        // Google returned no direct link for that assignment.
        let link = if link == "https://classroom.google.com/" && personal_edit.is_none() {
            ""
        } else {
            link
        };
        if !link.is_empty() || submit.is_some() || personal_edit.is_some() {
            let name = if news::is_school_link(link) {
                "Mở trên trang trường"
            } else if link.starts_with("https://classroom.google.com/") {
                "Mở trên Classroom"
            } else if personal_edit.is_some() {
                "Mở liên kết"
            } else {
                "Mở trên Courses"
            };
            let mut actions = row![].align_y(Center).spacing(10);
            if let Some((id, done)) = personal_edit {
                actions = actions.push(
                    p.btn(
                        label(
                            if done {
                                "Chỉnh sửa"
                            } else {
                                "Chỉnh sửa / Hoàn thành"
                            },
                            14,
                            p.blue,
                        )
                        .font(BOLD),
                        Msg::Personal(personal::Action::Edit(id)),
                        p.next,
                    ),
                );
            }
            actions = actions.push(gap());
            if let Some(key) = submit {
                if !link.is_empty() {
                    actions = actions.push(
                        p.text_action(
                            row![label(name, 14, p.blue), icon("open", 15, p.blue)]
                                .spacing(8)
                                .align_y(Center),
                            Msg::Open(link.to_owned()),
                        ),
                    );
                }
                // Only a quiet load leaves this dialog on screen with a request open.
                let ready = self.submission.is_none();
                actions = actions.push(submission_ui::when_ready(
                    p,
                    if ready { "Nộp bài" } else { "Đang mở…" },
                    ready,
                    submission_ui::Action::Start(key),
                ));
            } else if !link.is_empty() {
                actions = actions.push(submission_ui::primary(p, name, Msg::Open(link.to_owned())));
            }
            view = view.push(actions);
        }
        container(view)
            .width(Fill)
            .padding(if short { 18 } else { 24 })
            .style(move |_| {
                panel(p.paper.scale_alpha(p.ink.a), 16)
                    .border(border::rounded(16).color(p.line).width(1))
            })
            .into()
    }
    fn dialog<'a>(&'a self, p: Colors, i: &'a Item) -> El<'a> {
        let (symbol, state) = task_label(i);
        let state = self.classroom.status(i).unwrap_or(state);
        let overdue = i.due <= self.now && i.status != Status::Submitted;
        let course = row![
            icon(
                if i.site == agenda::PERSONAL {
                    "user"
                } else {
                    "book"
                },
                16,
                p.muted
            ),
            label(
                if i.course.is_empty() {
                    i.site.name.to_string()
                } else {
                    let source = if self.preview && i.site != agenda::PERSONAL {
                        "Dữ liệu mẫu"
                    } else {
                        i.site.name
                    };
                    format!("{}, {source}", i.course)
                },
                14,
                p.muted
            )
        ]
        .spacing(8)
        .align_y(Center);
        let header = p.heading(column![label(&i.title, 22, p.ink).font(BOLD), course].spacing(8));
        let date = format!(
            "{}, {}",
            day_name(i.due.date(), self.now.date()),
            i.due.format("%d/%m/%Y")
        );
        let mut due = column![
            label(
                if i.quiz() {
                    "Đóng Quiz"
                } else {
                    "Hạn nộp"
                },
                14,
                p.muted
            ),
            row![
                label(i.due.format("%H:%M").to_string(), 22, p.ink).font(BOLD),
                label(date, 14, p.ink)
            ]
            .spacing(10)
            .align_y(Center)
        ]
        .spacing(6);
        if let Some(note) = night_note(i.due) {
            due = due.push(label(note, 14, p.muted));
        }
        let left = remaining(i, self.now);
        let status = column![
            row![
                icon(symbol, 16, p.muted),
                label(state, 14, p.ink).font(BOLD)
            ]
            .align_y(Center)
            .spacing(6),
            (!left.is_empty()).then(|| {
                label(left, 14, if overdue { p.danger } else { p.blue }).font(if overdue {
                    BOLD
                } else {
                    FONT
                })
            })
        ]
        .align_x(iced::Right)
        .spacing(6);
        let mut body = column![row![due, gap(), status].align_y(Center), line(p.line)].spacing(16);
        if i.description.is_empty() {
            body = body.push(label("Không có mô tả.", 14, p.muted));
        } else {
            body = body.push(self.copyable(p, &i.description));
        }
        if i.assignment() {
            body = body.push(intelligence_ui::checklist(
                p,
                crate::intelligence::checklist(&self.insight.description(i), &[]),
            ));
        }
        if !i.links.is_empty() {
            body = body.push(label("Tệp và liên kết", 14, p.muted).font(BOLD));
            for (name, url) in &i.links {
                // Others write these names, so say where each one really goes.
                let host = reqwest::Url::parse(url)
                    .ok()
                    .and_then(|u| u.host_str().map(String::from))
                    .unwrap_or_default();
                let link = column![
                    label(agenda::link_title(name, url), 14, p.blue),
                    label(host, 12, p.muted)
                ]
                .spacing(4);
                body = body.push(p.btn(link, Msg::Open(url.clone()), p.next).width(Fill));
            }
        }
        let personal_edit =
            (i.site == agenda::PERSONAL).then_some((i.id, i.status == Status::Submitted));
        let link = if i.site == agenda::PERSONAL {
            if !i.page.is_empty() {
                i.page.clone()
            } else {
                agenda::browser_url(&i.description).unwrap_or_default()
            }
        } else {
            i.page.clone()
        };
        self.article(
            p,
            header,
            body.into(),
            &link,
            i.assignment().then_some(i.key()),
            personal_edit,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn same_error_from_several_sites_is_shown_once() {
        let mut m = String::new();
        add_site_error(&mut m, "FIT", "Lỗi A.");
        add_site_error(&mut m, "HCMUS", "Lỗi B.");
        add_site_error(&mut m, "HCMUS", "Lỗi A.");
        assert_eq!(m, "FIT và HCMUS: Lỗi A.\nHCMUS: Lỗi B.");
        add_site_error(&mut m, "FIT", "Lỗi A.");
        add_site_error(&mut m, "CTĐA", "Lỗi A.");
        assert_eq!(m, "FIT, HCMUS và CTĐA: Lỗi A.\nHCMUS: Lỗi B.");
        let mut general = "Chung.".to_owned();
        add_site_error(&mut general, "FIT", "Chung.");
        assert_eq!(general, "Chung.\nFIT: Chung.");
    }
    fn loaded(items: Vec<Item>) -> Result<Option<agenda::Loaded>> {
        Ok(Some(agenda::Loaded {
            items,
            quiz_missing: false,
        }))
    }
    fn many_items() -> App {
        let (mut app, _) = App::new(true);
        app.section = ASSIGNMENTS;
        let template = app.items[0].clone();
        app.items = (1..=39)
            .map(|id| Item {
                id,
                title: format!("Lab {id}"),
                status: Status::Pending,
                ..template.clone()
            })
            .collect();
        let _ = app.update(Msg::Reset);
        app
    }
    #[test]
    fn completion_is_local_to_one_site_and_reversible() {
        let mut app = many_items();
        let item = app.items[0].clone();
        let key = item.completion_key();
        let _ = app.update(Msg::Complete(key.clone(), true));
        assert_eq!(app.items[0].status, Status::Pending);
        assert_eq!(app.display_status(&item), Status::Submitted);
        assert!(!app.in_scope(&item, ""));
        let mut other = item.clone();
        other.site = *SITES.iter().find(|s| **s != item.site).unwrap();
        assert_ne!(app.display_status(&other), Status::Submitted);
        let _ = app.update(Msg::Complete(key, false));
        assert_eq!(app.display_status(&item), bucket(&item));
    }
    #[test]
    fn reading_a_group_marks_its_pinned_and_recent_copies() {
        let mut app = App::new(true).0;
        app.notices[0].0 += 123;
        let head = app.notices[0].clone();
        let pin = app.pins.list()[0].clone();
        app.read.clear();
        app.notice_cards.push(reminders::grouping::Card {
            group: "test".into(),
            members: vec![head.clone(), pin.clone()],
            due: "17:00 05/01/2099".into(),
            ..Default::default()
        });
        let _ = app.update(Msg::Read(0));
        assert!(app.read.contains(&notice_key(&head)));
        assert!(app.read.contains(&notice_key(&pin)));
        assert_eq!(app.notice_due, "17:00 05/01/2099");
    }
    #[test]
    fn read_and_filter_do_not_mix_notices_with_matching_links() {
        let mut app = App::new(true).0;
        let mut n = app.notices[0].clone();
        n.0 += 1;
        app.notices.push(n.clone());
        let _ = app.update(Msg::Read(0));
        assert!(!app.read.contains(&notice_key(&n)));
        let _ = app.update(Msg::ReadAll);
        assert!(app.read.contains(&notice_key(&n)));
        let _ = app.update(Msg::Close);
        let _ = app.update(Msg::Filter(Status::Draft));
        assert_eq!(app.filter, Some(Status::Draft));
        let _ = app.update(Msg::Reset);
        assert_eq!(app.filter, None);
    }
    #[test]
    fn initial_failure_retries_after_interval() {
        let mut app = App::new(true).0;
        app.studies.faculty = Some(FACULTIES[1]);
        app.synced = None;
        app.busy = false;
        let now = Local::now().naive_local();
        app.refreshed = Some(now);
        assert!(!app.refresh_due());
        app.refreshed = Some(now - chrono::Duration::minutes(61));
        assert!(app.refresh_due());
    }
    #[test]
    fn only_listed_refresh_intervals_are_accepted() {
        let mut app = App::new(true).0;
        let _ = app.update(Msg::SyncEvery(15));
        assert_eq!(app.sync_minutes, 15);
        let _ = app.update(Msg::SyncEvery(7));
        assert_eq!(app.sync_minutes, 15);
    }
    #[test]
    fn forgetting_one_notice_keeps_the_others() {
        let mut app = App::new(true).0;
        let (first, second) = (app.notices[0].clone(), app.notices[1].clone());
        let before = app.notices.len();
        let _ = app.update(Msg::Forget(0));
        assert_eq!(app.notices.len(), before - 1);
        assert_eq!(app.notices[0], second);
        assert!(!app.notices.contains(&first));
        let _ = app.update(Msg::Forget(before));
        assert_eq!(app.notices.len(), before - 1);
    }
    #[test]
    fn page_shortcuts() {
        use keyboard::Modifiers;
        let ctrl = Modifiers::COMMAND;
        assert!(matches!(
            shortcut("1", ctrl),
            Some(Msg::SectionShortcut(TODAY))
        ));
        assert!(matches!(
            shortcut("2", ctrl),
            Some(Msg::SectionShortcut(ASSIGNMENTS))
        ));
        assert!(matches!(
            shortcut("3", ctrl),
            Some(Msg::SectionShortcut(SUBJECTS))
        ));
        assert!(matches!(
            shortcut("4", ctrl),
            Some(Msg::SectionShortcut(EXAMS))
        ));
        assert!(matches!(
            shortcut("5", ctrl),
            Some(Msg::SectionShortcut(NEWS))
        ));
        assert!(matches!(shortcut(",", ctrl), Some(Msg::Settings)));
        assert!(matches!(shortcut("k", ctrl), Some(Msg::Focus)));
        assert!(matches!(shortcut("f", ctrl), Some(Msg::Focus)));
        assert!(shortcut("1", Modifiers::empty()).is_none());
        assert!(shortcut("2", ctrl | Modifiers::SHIFT).is_none());
        assert!(shortcut("6", ctrl).is_none());
        let mut app = many_items();
        app.detail = Some(app.items[0].key());
        let _ = app.update(shortcut("3", ctrl).unwrap());
        let _ = app.update(shortcut(",", ctrl).unwrap());
        assert_eq!(app.section, ASSIGNMENTS);
        assert_eq!(app.page, Page::Agenda);
        app.detail = None;
        app.page = Page::Inbox;
        let _ = app.update(shortcut(",", ctrl).unwrap());
        let _ = app.update(Msg::Pick(Picker::Faculty));
        assert_eq!(app.page, Page::Settings);
        let _ = app.update(shortcut(",", ctrl).unwrap());
        assert_eq!(app.page, Page::Inbox);
        assert!(app.picker.is_none());
        let _ = app.update(Msg::Settings);
        let _ = app.update(Msg::Pick(Picker::Faculty));
        let _ = app.update(shortcut("4", ctrl).unwrap());
        assert_eq!(app.section, EXAMS);
        assert!(app.picker.is_none());
        assert_eq!(app.page, Page::Agenda);
        let _ = app.update(shortcut("3", ctrl).unwrap());
        assert_eq!(app.section, SUBJECTS);
    }

    #[test]
    fn suggestions_follow_typing_and_escape() {
        let mut app = many_items();
        let _ = app.update(Msg::Search("  ".into()));
        assert_eq!(app.suggestion, None);
        let _ = app.update(Msg::Search("missing".into()));
        assert_eq!(app.suggestion, Some(0));
        assert!(app.suggestions().is_empty());
        let _ = app.update(Msg::Escape);
        assert_eq!(app.suggestion, None);
        assert_eq!(app.query, "missing");
        let _ = app.update(Msg::Escape);
        assert!(app.query.is_empty());
        let _ = app.update(Msg::Search("Lab".into()));
        let _ = app.update(Msg::DismissSuggestions);
        assert_eq!(app.suggestion, None);
        assert_eq!(app.query, "Lab");
    }

    #[test]
    fn a_course_name_suggests_its_assignments() {
        let mut app = many_items();
        app.day = Some(app.items[0].due.date().succ_opt().unwrap());
        for item in &mut app.items {
            item.course = "Cấu trúc dữ liệu".into();
        }
        app.items[0].status = Status::Submitted;
        let _ = app.update(Msg::Search("ctdl".into()));
        assert_eq!(app.suggestions().len(), 5);
        assert!(
            app.suggestions()
                .iter()
                .any(|i| i.status == Status::Submitted)
        );
        for step in [1, 1, -1] {
            let _ = app.update(Msg::MoveSuggestion(step));
        }
        let _ = app.update(Msg::ChooseSuggestion);
        assert_eq!(app.detail, Some(app.items[1].key()));
        assert_eq!(app.suggestion, None);
    }

    #[test]
    fn suggestions_rank_without_reordering_the_list() {
        let mut app = many_items();
        app.items[0].title = "My lab".into();
        app.items[1].title = "Lab".into();
        for (n, item) in app.items.iter_mut().enumerate() {
            item.due += chrono::Duration::minutes(n as i64);
        }
        let _ = app.update(Msg::Search("lab".into()));
        let rows = app.suggestions();
        assert_eq!((rows[0].id, rows[1].id), (2, 3));
        assert_eq!(app.items[0].id, 1);
        let _ = app.update(Msg::Sync(SITES[0], false));
        assert!(app.suggestions().is_empty());
    }

    #[test]
    fn typos_count_only_when_nothing_matches_as_typed() {
        let mut app = many_items();
        for item in &mut app.items {
            item.course = "Vật lý".into();
        }
        app.items[0].title = "Lập trình".into();
        app.items[1].title = "Mạng máy tính".into();
        assert!(app.matches(&app.items[0], "trinh"));
        assert!(!app.matches(&app.items[1], "trinh"));
        let _ = app.update(Msg::Search("trinh".into()));
        assert_eq!(app.suggestions().len(), 1);
        app.items.remove(0);
        assert!(app.matches(&app.items[0], "trinh"));
        assert_eq!(app.suggestions().len(), 1);
    }

    #[test]
    fn closing_does_not_wait_for_background_jobs() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        runtime.spawn(background(|| {
            std::thread::sleep(Duration::from_secs(5));
            Ok(())
        }));
        runtime.block_on(tokio::task::yield_now());
        let closing = Instant::now();
        drop(runtime);
        assert!(closing.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn a_switched_off_site_is_hidden() {
        // The preview rows all belong to FIT, and preview writes no settings.
        let mut app = many_items();
        let _ = app.update(Msg::Sync(SITES[0], false));
        assert!(!app.items.iter().any(|i| app.matches(i, "")));
        let _ = app.update(Msg::Sync(SITES[0], true));
        assert!(app.items.iter().any(|i| app.matches(i, "")));
    }

    #[test]
    fn switching_a_site_leaves_the_list_in_place() {
        let mut app = many_items();
        let (before, then) = (app.enter.clone(), Instant::now());
        let _ = app.update(Msg::Sync(SITES[1], false));
        assert_eq!(app.enter.value(), before.value());
        assert!(!app.enter.is_animating(then + Duration::from_secs(5)));
        assert!(!app.switches[1].value() && app.switches[0].value());
        let mut other = app.items[0].clone();
        other.site = SITES[1];
        other.due = Local::now().naive_local() + chrono::Duration::days(1);
        let _ = app.update(Msg::Loaded(Ok([
            loaded(app.items.clone()),
            loaded(vec![other]),
            Ok(None),
        ])));
        assert_eq!(app.change, Some(Change::Sites(vec![SITES[1]])));
    }

    #[test]
    fn settings_and_inbox_are_exclusive() {
        let mut app = many_items();
        for close in [
            Msg::Escape,
            Msg::Focus,
            Msg::Settings,
            Msg::Reset,
            Msg::Day(app.now.date()),
            Msg::Search("Lab".into()),
        ] {
            let _ = app.update(Msg::Settings);
            assert_eq!(app.page, Page::Settings);
            let _ = app.update(close);
            assert_eq!(app.page, Page::Agenda);
        }
        let _ = app.update(Msg::Settings);
        let _ = app.update(Msg::Inbox);
        assert_eq!(app.page, Page::Inbox);
        let _ = app.update(Msg::Settings);
        assert_eq!(app.page, Page::Settings);
        let _ = app.update(Msg::Escape);
        assert_eq!(app.page, Page::Inbox);
        app.preview = false;
        let _ = app.update(Msg::Settings);
        assert_eq!(app.page, Page::Settings);
        assert!(app.frost.is_none());
    }

    #[test]
    fn welcome_asks_major_between_faculty_and_program() {
        let mut app = many_items();
        let _ = app.update(Msg::Faculty(FACULTIES[0]));
        assert!(!app.major_asked);
        let _ = app.update(Msg::Major(None));
        assert!(app.major_asked);
        let _ = app.update(Msg::Back);
        assert!(!app.major_asked);
        assert_eq!(app.studies.faculty, Some(FACULTIES[0]));
        let _ = app.update(Msg::Back);
        assert!(app.studies.faculty.is_none());
    }

    #[test]
    fn only_a_change_of_sites_restarts_sync() {
        let mut app = many_items();
        let _ = app.update(Msg::Settings);
        let _ = app.update(Msg::Faculty(FACULTIES[0]));
        let _ = app.update(Msg::Program(crate::STANDARD));
        app.busy = true;
        let _ = app.update(Msg::Program(crate::TALENT));
        assert!(!app.again);
        let _ = app.update(Msg::Program(crate::ENGLISH));
        assert!(app.again);
    }

    #[test]
    fn notice_labels_keep_titles_and_separate_sites() {
        assert_eq!(
            notice_heading("Sắp đến hạn", "Classroom · Lab 1\nMôn học"),
            ("Nhắc hạn nộp · Classroom".into(), "Lab 1")
        );
        assert_eq!(
            notice_heading(reminders::FORUM_NEW, "FIT · Seminar, nhóm 2\nMôn học"),
            ("Diễn đàn · FIT".into(), "Seminar, nhóm 2")
        );
        assert_eq!(
            notice_heading("Sắp đến hạn", "Lab, bài 1\nMôn học"),
            ("Nhắc hạn nộp".into(), "Lab, bài 1")
        );
    }

    #[test]
    fn inbox_reader_repairs_saved_bullets_without_changing_the_notice() {
        let mut app = many_items();
        let old = "Yêu cầu\n\n•\n\nĐộ dài: 2 trang A4.\n\n•\n\nĐịnh dạng: PDF.";
        let _ = app.update(Msg::Inbox);
        app.notices = vec![(
            1,
            "Sắp đến hạn".into(),
            "Seminar".into(),
            String::new(),
            old.into(),
        )];
        let _ = app.update(Msg::Read(0));
        app.sync_copy();
        assert_eq!(
            app.copy.1.text(),
            "Yêu cầu\n\n• Độ dài: 2 trang A4.\n• Định dạng: PDF."
        );
        assert_eq!(app.reading.as_ref().unwrap().4.as_str(), old);
    }

    #[test]
    fn preview_detail_opens_without_a_screenshot() {
        let mut app = many_items();
        let id = app.items[0].key();
        let _ = app.update(Msg::Detail(id));
        assert_eq!(app.detail, Some(id));
        assert!(app.frost.is_none());
        app.sync_copy();
        assert_eq!(app.copy.1.text(), app.article_text());
    }

    #[test]
    fn work_opened_from_the_large_calendar_returns_to_it() {
        let mut app = many_items();
        let _ = app.update(Msg::Planner);
        assert!(app.planner);
        let _ = app.update(Msg::Detail(app.items[0].key()));
        let _ = app.update(Msg::Escape);
        assert!(app.planner && app.detail.is_none() && !app.planner_back);
    }

    #[test]
    fn planner_day_and_today_update_calendar_and_filters() {
        let mut app = many_items();
        let target = app.now.date() + chrono::Days::new(4);
        let _ = app.update(Msg::Planner);
        assert!(app.planner);
        let _ = app.update(Msg::PlannerDay(target));
        assert!(!app.popup.value());
        let _ = app.update(Msg::Frame(app.frame + Duration::from_millis(FADE)));
        assert!(!app.planner);
        assert_eq!(app.section, ASSIGNMENTS);
        assert_eq!(app.day, Some(target));
        assert_eq!(app.calendar_date, target);
        let _ = app.update(Msg::PlannerToday);
        assert_eq!(app.calendar_date, app.now.date());
        assert_eq!(app.day, None);
    }

    #[test]
    fn planner_due_toggle_expands_and_resets() {
        let mut app = many_items();
        let _ = app.update(Msg::Planner);
        assert!(!app.planner_due_expanded);
        let _ = app.update(Msg::PlannerToggleDue);
        assert!(app.planner_due_expanded);
        let _ = app.update(Msg::Shift(1));
        assert!(!app.planner_due_expanded);
        let _ = app.update(Msg::PlannerToggleDue);
        assert!(app.planner_due_expanded);
        let _ = app.update(Msg::Close);
        let _ = app.update(Msg::Frame(app.frame + Duration::from_millis(FADE)));
        assert!(!app.planner_due_expanded);
    }

    #[test]
    fn uninstall_requires_confirmation_and_preview_never_starts_it() {
        let mut app = many_items();
        let _ = app.update(Msg::Settings);
        for cancel in [Msg::Escape, Msg::Close, Msg::ConfirmUninstall] {
            let _ = app.update(Msg::Uninstall);
            assert!(matches!(app.uninstall, Some(Uninstall::Confirm)));
            let _ = app.view();
            let _ = app.update(cancel);
            assert!(app.uninstall.is_none());
            assert_eq!(app.page, Page::Settings);
        }
        let exits = [
            Msg::Section(ASSIGNMENTS),
            Msg::SectionShortcut(EXAMS),
            Msg::Inbox,
            Msg::Settings,
            Msg::Focus,
            Msg::Search("Lab".into()),
        ];
        for exit in exits.clone() {
            let _ = app.update(Msg::Uninstall);
            let _ = app.update(exit);
            assert_ne!(app.page, Page::Settings);
            assert!(app.uninstall.is_none());
            let _ = app.update(Msg::Settings);
        }
        app.preview = false;
        let _ = app.update(Msg::ConfirmUninstall);
        assert!(app.uninstall.is_none());
        let _ = app.update(Msg::Uninstall);
        assert!(matches!(app.uninstall, Some(Uninstall::Confirm)));
        // Drop the unpolled task. No uninstall code runs.
        let _ = app.update(Msg::ConfirmUninstall);
        for close in exits.into_iter().chain([Msg::Escape, Msg::Close]) {
            let _ = app.update(close);
            assert_eq!(app.page, Page::Settings);
            assert!(matches!(app.uninstall, Some(Uninstall::Running)));
        }
        let _ = app.update(Msg::Uninstalled(Ok(vec!["A".into(), "B".into()])));
        assert!(matches!(app.uninstall, Some(Uninstall::Failed(ref s)) if s == "A\nB"));
        let _ = app.update(Msg::Escape);
        assert!(matches!(app.uninstall, Some(Uninstall::Failed(_))));
        assert_eq!(app.page, Page::Settings);
    }

    #[test]
    fn chip_design_defaults_to_talent_and_keeps_an_explicit_choice() {
        let mut app = many_items();
        let _ = app.update(Msg::Settings);
        let faculty = FACULTIES.into_iter().find(|f| f.key == "dtvt").unwrap();
        let major = faculty
            .majors
            .iter()
            .copied()
            .find(|m| m.0 == "Thiết kế vi mạch")
            .unwrap();
        let _ = app.update(Msg::Faculty(faculty));
        let _ = app.update(Msg::Program(crate::STANDARD));
        let _ = app.update(Msg::Major(Some(major)));
        assert_eq!(app.studies.program, Some(crate::TALENT));
        let _ = app.update(Msg::Program(crate::STANDARD));
        let _ = app.update(Msg::Major(Some(major)));
        assert_eq!(app.studies.program, Some(crate::STANDARD));
    }

    #[test]
    fn settings_keep_only_compatible_choices() {
        let mut app = many_items();
        let _ = app.update(Msg::Settings);
        let it = FACULTIES[0];
        assert!(PROGRAMS.into_iter().all(|p| it.offers(None, p)));
        let _ = app.update(Msg::Faculty(it));
        let _ = app.update(Msg::Resize(Size::new(640., 460.)));
        let _ = app.view();
        let _ = app.update(Msg::Program(crate::ADVANCED));
        let _ = app.update(Msg::Major(Some(it.majors[3])));
        assert_eq!(app.studies.program, Some(crate::ADVANCED));
        let _ = app.update(Msg::Major(Some(it.majors[4])));
        assert_eq!(app.studies.program, None);
        assert!(!app.ready());
        let _ = app.update(Msg::Program(crate::STANDARD));
        let _ = app.update(Msg::Faculty(FACULTIES[1]));
        assert!(app.ready());
        assert_eq!(app.studies.major, None);
        assert_eq!(app.studies.program, None);
        assert_eq!(app.page, Page::Settings);
    }

    #[test]
    fn connect_runs_while_reload_is_busy_and_queues_resync() {
        let mut app = many_items();
        app.preview = false;
        app.studies.faculty = Some(FACULTIES[0]);
        app.studies.program = Some(crate::STANDARD);
        app.busy = true;
        let _ = app.update(Msg::Connect(SITES[1]));
        assert_eq!(app.connecting, Some(SITES[1]));
        assert!(app.busy);
        let _ = app.update(Msg::Connected(SITES[1], Ok(())));
        assert_eq!(app.connecting, None);
        assert!(app.busy);
        assert!(app.again);
    }

    #[test]
    fn a_choice_made_during_a_sync_syncs_again() {
        let mut app = many_items();
        app.preview = false;
        app.studies.faculty = Some(FACULTIES[0]);
        app.studies.program = Some(crate::STANDARD);
        app.busy = true;
        let _ = app.update(Msg::Reload);
        assert!(app.again);
        let rows = app.items.len();
        // The outdated result is dropped; the new tasks are never run.
        let _ = app.update(Msg::Loaded(Ok([Ok(None), Ok(None), Ok(None)])));
        assert!(app.busy && !app.again);
        assert_eq!(app.items.len(), rows);
    }

    #[test]
    fn a_new_sync_keeps_known_statuses_until_they_are_checked_again() {
        let mut app = many_items();
        let mut item = app.items[0].clone();
        item.due = Local::now().naive_local() + chrono::Duration::days(2);
        app.items = vec![item.clone()];
        app.items[0].status = Status::Submitted;
        // What is written to disk reads back the same, to the second.
        let (_, cached) = agenda::unpack(&agenda::pack(item.due, &app.items)).unwrap();
        assert_eq!(cached[0].key(), item.key());
        assert_eq!(cached[0].status, Status::Submitted);
        assert_eq!(
            cached[0].due.and_utc().timestamp(),
            item.due.and_utc().timestamp()
        );
        app.items = cached;
        let _ = app.update(Msg::Loaded(Ok([
            loaded(vec![item.clone()]),
            Ok(None),
            Ok(None),
        ])));
        assert_eq!(app.items[0].status, Status::Submitted);
        assert_eq!(app.stale, [item.key()]);
        let _ = app.update(Msg::Checked(item.site, Ok(vec![(item.id, Status::Open)])));
        assert_eq!(app.items[0].status, Status::Open);
        assert!(app.stale.is_empty());
    }

    #[test]
    fn nothing_syncs_before_a_faculty_is_chosen() {
        let mut app = many_items();
        app.preview = false;
        app.studies.faculty = None;
        app.busy = false;
        let _ = app.update(Msg::Reload);
        assert!(!app.busy);
        app.studies.faculty = Some(FACULTIES[0]);
        let _ = app.update(Msg::Reload);
        let _ = app.check_page();
        assert!(!app.busy);
        assert!(app.sites().is_empty());
        app.studies.program = Some(crate::STANDARD);
        // The task is dropped unrun, so this touches no network or keyring.
        let _ = app.update(Msg::Reload);
        assert!(app.busy);
    }

    #[test]
    fn sites_follow_faculty_and_program() {
        assert_eq!(crate::sites_for(None, None), &SITES[..2]);
        for faculty in *FACULTIES {
            for program in PROGRAMS.into_iter().map(Some).chain([None]) {
                let expected = if faculty != FACULTIES[0] {
                    &SITES[1..2]
                } else if matches!(program, None | Some(crate::STANDARD | crate::TALENT)) {
                    &SITES[..2]
                } else {
                    &SITES[1..]
                };
                assert_eq!(crate::sites_for(Some(faculty), program), expected);
            }
        }
        let studies = Studies {
            faculty: Some(FACULTIES[0]),
            major: None,
            program: Some(crate::ENGLISH),
        };
        assert_eq!(crate::synced_sites(&studies, &[SITES[1]]), [SITES[2]]);
        // The preview rows all belong to FIT.
        let mut app = many_items();
        let _ = app.update(Msg::Faculty(FACULTIES[1]));
        assert!(!app.items.iter().any(|i| app.matches(i, "")));
        let _ = app.update(Msg::Faculty(FACULTIES[0]));
        assert!(app.items.iter().any(|i| app.matches(i, "")));
    }

    #[test]
    fn classroom_deadline_is_visible_even_with_courses_off() {
        let mut app = many_items();
        app.off = SITES.to_vec();
        let mut item = app.items[0].clone();
        item.site = agenda::CLASSROOM;
        item.due = app.now + chrono::Duration::hours(1);
        assert!(app.visible(&item));
        assert!(!item.assignment());
        assert!(!app.sites().contains(&item.site));
    }

    #[test]
    fn stale_classroom_detail_closes_without_affecting_courses_detail() {
        let mut app = many_items();
        let courses_key = app.items[0].key();
        app.detail = Some(courses_key);
        app.clear_stale_classroom_detail();
        assert_eq!(app.detail, Some(courses_key));

        app.detail = Some((agenda::CLASSROOM, 999));
        app.clear_stale_classroom_detail();
        assert_eq!(app.detail, None);
    }

    #[test]
    fn same_id_on_both_sites_has_independent_status() {
        let mut app = many_items();
        let mut fit = app.items[0].clone();
        fit.due = Local::now().naive_local() + chrono::Duration::days(2);
        let other = Item {
            site: SITES[1],
            ..fit.clone()
        };
        let _ = app.update(Msg::Loaded(Ok([
            loaded(vec![fit.clone()]),
            loaded(vec![other.clone()]),
            Ok(None),
        ])));
        assert_eq!(app.items.len(), 2);
        assert!(app.items[0].cursor() < app.items[1].cursor());
        let _ = app.update(Msg::Checked(
            other.site,
            Ok(vec![(other.id, Status::Submitted)]),
        ));
        assert_eq!(app.items[0].status, Status::Pending);
        assert_eq!(app.items[1].status, Status::Submitted);
        let _ = app.update(Msg::Loaded(Ok([
            Err(INVALID_TOKEN),
            loaded(vec![other.clone()]),
            Ok(None),
        ])));
        assert_eq!(app.items[0].key(), other.key());
        assert_eq!(app.expired, [fit.site]);
        assert!(app.error.as_deref().unwrap().contains("FIT"));
        let _ = app.update(Msg::Loaded(Ok([Ok(None), Err("offline"), Ok(None)])));
        assert_eq!(app.items.len(), 1);
        assert_eq!(app.items[0].key(), other.key());
    }

    #[test]
    fn courses_follow_first_deadline_and_keep_sites_separate() {
        let mut app = many_items();
        for (idx, item) in app.items.iter_mut().take(5).enumerate() {
            item.due += chrono::Duration::days(idx as i64);
            item.course = if idx == 1 || idx == 4 { "A" } else { "Z" }.into();
            item.site = SITES[usize::from(idx == 2)];
        }
        let mut rows: Vec<_> = app.items[..5].iter().collect();
        group_courses(&mut rows);
        assert_eq!(
            rows.iter().map(|i| i.id).collect::<Vec<_>>(),
            [1, 4, 2, 5, 3]
        );
    }

    #[test]
    fn picker_closes_on_a_choice_and_on_escape() {
        let mut app = many_items();
        let _ = app.update(Msg::Settings);
        let _ = app.update(Msg::Pick(Picker::Faculty));
        let _ = app.view();
        let _ = app.update(Msg::Escape);
        assert_eq!((app.picker, app.page), (None, Page::Settings));
        let _ = app.update(Msg::Pick(Picker::Faculty));
        let _ = app.update(Msg::Faculty(FACULTIES[1]));
        assert_eq!((app.picker, app.page), (None, Page::Settings));
        assert_eq!(app.studies.faculty, Some(FACULTIES[1]));
    }

    #[test]
    fn section_preserves_assignment_grouping() {
        assert_eq!(preferences("", "exams"), (EXAMS, Group::Date));
        assert_eq!(preferences("assignments", "exams").0, ASSIGNMENTS);
        assert_eq!(preferences("exams", "course"), (EXAMS, Group::Course));
        let mut app = many_items();
        let _ = app.update(Msg::Group(Group::Course));
        let _ = app.update(Msg::Settings);
        let _ = app.update(Msg::Section(EXAMS));
        assert_eq!(app.page, Page::Agenda);
        assert!(!app.loaded(app.items.last().unwrap()));
        let _ = app.update(Msg::Inbox);
        let _ = app.update(Msg::Section(ASSIGNMENTS));
        assert_eq!(app.page, Page::Agenda);
        assert_eq!(app.group, Group::Course);
        assert!(app.loaded(app.items.last().unwrap()));
    }

    #[test]
    fn course_mode_loads_every_row_and_date_mode_pages_again() {
        let mut app = many_items();
        let first = app.through.unwrap();
        let _ = app.update(Msg::Scroll(Some(first), 120., 0.));
        assert_eq!(app.above, 120.);
        let _ = app.update(Msg::Group(Group::Course));
        assert_eq!(app.above, 0.);
        assert!(app.items.iter().all(|i| app.loaded(i)));
        let _ = app.update(Msg::Group(Group::Date));
        assert_eq!(app.through, Some(first));
        assert!(!app.loaded(app.items.last().unwrap()));
        let _ = app.update(Msg::Scroll(Some(first), 0., 0.));
        assert_eq!(app.through.unwrap().1, 32);
    }

    #[test]
    fn cursor_breaks_deadline_ties_and_ignores_duplicate_scrolls() {
        let mut app = many_items();
        let first = app.through.unwrap();
        assert_eq!(first.1, 16);
        let _ = app.update(Msg::Scroll(Some(first), 0., 301.));
        assert_eq!(app.through, Some(first));
        for _ in 0..3 {
            let _ = app.update(Msg::Scroll(Some(first), 0., 150.));
        }
        assert_eq!(app.through.unwrap().1, 32);
        let _ = app.update(Msg::Scroll(Some(app.through.unwrap()), 0., 0.));
        assert_eq!(app.through.unwrap().1, 39);
        let _ = app.update(Msg::Search("lab 39".into()));
        assert_eq!(app.through.unwrap().1, 39);
        let _ = app.update(Msg::Search(String::new()));
        assert_eq!(app.through, Some(first));
        assert!(!app.loaded(app.items.last().unwrap()));
    }
    #[test]
    fn submitted_cursor_is_hidden_without_skipping_the_next_row() {
        let mut app = many_items();
        let _ = app.update(Msg::Checked(SITES[0], Ok(vec![(16, Status::Submitted)])));
        assert_eq!(app.through.unwrap().1, 17);
        let _ = app.update(Msg::Scroll(Some(app.through.unwrap()), 0., 50.));
        let ids: Vec<_> = app
            .items
            .iter()
            .filter(|i| app.loaded(i) && app.in_scope(i, ""))
            .map(|i| i.id)
            .collect();
        assert_eq!(ids, (1..=33).filter(|id| *id != 16).collect::<Vec<_>>());
        let _ = app.update(Msg::Day(app.now.date()));
        assert_eq!(app.through.unwrap().1, 17);
    }
    #[test]
    fn offline_cleanup_keeps_submitted_status_until_due_and_preserves_sync_time() {
        let mut app = App::new(true).0;
        let mut item = app.items[0].clone();
        let synced = app.now;
        item.due = synced + chrono::Duration::minutes(1);
        item.status = Status::Submitted;
        app.synced = Some(synced);
        app.items = vec![item.clone()];
        app.expire_cached(item.due - chrono::Duration::seconds(1));
        assert_eq!(app.items[0].status, Status::Submitted);
        assert!(app.in_scope(&app.items[0], ""));
        assert!(remaining(&app.items[0], app.now).is_empty());
        app.expire_cached(item.due);
        assert!(app.items.is_empty());
        assert_eq!(app.synced, Some(synced));
    }
    #[test]
    fn overdue_draft_survives_until_study_day_ends() {
        let (mut app, _) = App::new(true);
        let draft = app
            .items
            .iter()
            .find(|i| i.status == Status::Draft)
            .unwrap()
            .clone();
        app.day = Some(draft.due.date());
        app.detail = Some(draft.key());
        app.advance_clock(draft.due - chrono::Duration::seconds(1));
        assert_eq!(app.detail, Some(draft.key()));
        app.advance_clock(draft.due);
        assert_eq!(app.detail, Some(draft.key()));
        assert!(today::plan(&app.items, &[], &Default::default(), draft.due, 0).late > 0);
        app.advance_clock(draft.due + chrono::Duration::days(1));
        assert_eq!(app.detail, None);
        assert!(!app.items.iter().any(|i| app.matches(i, "truy van sql")));
        assert!(!app.items.iter().any(|i| i.key() == draft.key()));
    }
    #[test]
    fn tab_motion_continues_from_interrupted_position() {
        let mut app = many_items();
        let _ = app.update(Msg::Section(NEWS));
        let _ = app.update(Msg::Frame(app.frame + Duration::from_millis(90)));
        let midway = app.tab_position();
        if motion_allowed() {
            assert!(midway > 0. && midway < 2.);
        }
        let _ = app.update(Msg::Section(EXAMS));
        if motion_allowed() {
            assert_eq!(app.tab_position(), midway);
        }
        let _ = app.update(Msg::Frame(app.frame + Duration::from_millis(ENTER)));
        assert_eq!(app.tab_position(), tab_index(EXAMS));
    }
    #[test]
    fn submission_feedback_requires_a_known_unsubmitted_assignment() {
        for status in [
            Status::Pending,
            Status::Open,
            Status::Draft,
            Status::Submitted,
        ] {
            let mut app = many_items();
            app.items[0].status = status;
            let (site, id) = app.items[0].key();
            let _ = app.update(Msg::Checked(site, Ok(vec![(id, Status::Submitted)])));
            assert_eq!(
                app.change == Some(Change::Submitted),
                motion_allowed() && matches!(status, Status::Open | Status::Draft)
            );
            let _ = app.update(Msg::Frame(app.frame + Duration::from_secs(1)));
            assert_eq!(app.change, None);
        }
    }
    #[test]
    fn entrance_stages() {
        assert_eq!(row_stage(0., usize::MAX), 0.);
        assert_eq!(row_stage(0.1, 0), 0.);
        assert_eq!(row_stage(0.3, 5), 0.);
        assert!(row_stage(0.3, 0) > row_stage(0.3, 5));
        assert_eq!(row_stage(1., usize::MAX), 1.);
    }
    #[test]
    fn dismissing_a_popup_releases_it_even_when_interrupted() {
        for elapsed in [40, 250] {
            let mut app = many_items();
            let _ = app.update(Msg::Detail(app.items[0].key()));
            let _ = app.update(Msg::Frame(app.frame + Duration::from_millis(elapsed)));
            let opening = app.popup.interpolate(0., 1., app.frame);
            let _ = app.update(Msg::Escape);
            assert!(!app.popup.value());
            let _ = app.update(Msg::Frame(app.frame + Duration::from_millis(60)));
            assert!(app.popup.interpolate(0., 1., app.frame) < opening);
            let _ = app.update(Msg::Frame(app.frame + Duration::from_millis(FADE)));
            assert!(app.detail.is_none() && app.frost.is_none());
            let _ = app.update(Msg::Inbox);
            let _ = app.update(Msg::Read(0));
            let _ = app.update(Msg::Close);
            let _ = app.update(Msg::SectionShortcut(NEWS));
            assert_eq!(app.section, NEWS);
            assert!(app.reading.is_none());
        }
    }
    #[test]
    fn background_deadlines_do_not_replay_another_page() {
        let mut app = many_items();
        let _ = app.update(Msg::Section(NEWS));
        let _ = app.update(Msg::Frame(app.frame + Duration::from_secs(1)));
        let mut item = app.items.pop().unwrap();
        item.due = Local::now().naive_local() + chrono::Duration::days(1);
        app.items.clear();
        let _ = app.update(Msg::Loaded(Ok([loaded(vec![item]), Ok(None), Ok(None)])));
        assert!(!app.enter.is_animating(app.frame));
        assert!(app.change.is_none());
    }
    #[test]
    fn theme_reveal_drops_an_outdated_picture() {
        let mut app = many_items();
        app.width = 640.;
        app.height = 460.;
        let dark = app.dark;
        let shot = window::Screenshot::new(vec![0; 640 * 460 * 4], Size::new(640, 460), 1.);
        let _ = app.update(Msg::Snapshot(shot.clone()));
        assert!(app.reveal.is_some());
        let _ = app.update(Msg::Toggle);
        assert!(app.reveal.is_none());
        assert_eq!(app.dark, dark);
        let _ = app.update(Msg::Snapshot(shot.clone()));
        let _ = app.update(Msg::Resize(Size::new(900., 600.)));
        assert!(app.reveal.is_none());
        let _ = app.update(Msg::Snapshot(shot));
        assert!(app.reveal.is_none());
        assert_eq!(app.dark, dark);
    }
    #[test]
    fn transitions_finish() {
        let (mut app, _) = App::new(true);
        let _ = app.update(Msg::Inbox);
        assert_eq!(app.enter.is_animating(app.frame), motion_allowed());
        let start = app.page_offset();
        assert_eq!(start, if motion_allowed() { 18. } else { 0. });
        let _ = app.update(Msg::Frame(app.frame + Duration::from_millis(80)));
        if motion_allowed() {
            assert!(app.page_offset() > 0. && app.page_offset() < start);
        }
        let _ = app.update(Msg::Frame(app.frame + Duration::from_secs(1)));
        assert!(!app.enter.is_animating(app.frame));
        assert_eq!(app.page_offset(), 0.);
        assert_eq!(app.enter.interpolate(0., 1., app.frame), 1.);
    }
    #[test]
    fn calendar_summary_keeps_all_counts_on_busy_days() {
        assert_eq!(
            day_summary(2, 5, 1, 3),
            "2 buổi học, 5 deadline, 1 ca thi, 3 việc riêng"
        );
        assert_eq!(day_summary(0, 4, 0, 0), "4 deadline");
    }

    #[test]
    fn compact_weeks_cross_months_and_preserve_the_selected_day() {
        let (mut app, _) = App::new(true);
        app.width = 640.;
        let date = NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
        let _ = app.update(Msg::ToggleMonth);
        assert!(!app.week_mode());
        let _ = app.update(Msg::Day(date));
        assert!(app.week_mode());
        assert_eq!(app.day, Some(date));
        assert_eq!(app.week_start(), date - chrono::Days::new(3));
        let _ = app.update(Msg::Shift(1));
        assert_eq!(app.day, None);
        assert_eq!(
            app.week_start(),
            NaiveDate::from_ymd_opt(2027, 1, 4).unwrap()
        );
        let _ = app.update(Msg::Reset);
        assert_eq!(app.calendar_date, app.now.date());
    }
    #[test]
    fn preview_filters_and_clock() {
        let (mut app, _) = App::new(true);
        let upcoming: Vec<_> = app.items.iter().filter(|i| app.matches(i, "")).collect();
        assert_eq!(upcoming.len(), 9);
        assert_eq!(remaining(upcoming[0], app.now), "Còn 2 giờ 30 phút");
        assert!(app.matches(upcoming[1], "co so du lieu"));
        let _ = app.update(Msg::Day(app.now.date()));
        assert_eq!(app.items.iter().filter(|i| app.in_scope(i, "")).count(), 2);
        let _ = app.update(Msg::Shift(1));
        assert_eq!(
            Some(first(app.calendar_date)),
            NaiveDate::from_ymd_opt(2027, 1, 1)
        );
        assert_eq!(app.day, None);
        let _ = app.update(Msg::Reset);
        assert_eq!(app.calendar_date, app.now.date());
    }
    #[test]
    fn default_theme_is_light_unless_dark_was_saved() {
        assert!(!theme_is_dark(None));
        assert!(!theme_is_dark(Some("")));
        assert!(!theme_is_dark(Some("light")));
        assert!(theme_is_dark(Some("dark")));
        assert!(theme_is_dark(Some("dark\n")));
        assert!(!App::new(true).0.dark);
    }
    #[test]
    fn text_scale_parses_saved_values_and_steps_within_bounds() {
        assert_eq!(TextScale::parse(None), TextScale::Normal);
        assert_eq!(TextScale::parse(Some("")), TextScale::Normal);
        assert_eq!(TextScale::parse(Some("invalid")), TextScale::Normal);
        assert_eq!(TextScale::parse(Some("small\n")), TextScale::Small);
        assert_eq!(TextScale::parse(Some(" large ")), TextScale::Large);
        assert_eq!(TextScale::parse(Some("xlarge")), TextScale::ExtraLarge);
        assert_eq!(TextScale::Small.factor(), 0.9);
        assert_eq!(TextScale::Normal.factor(), 1.0);
        assert_eq!(TextScale::Large.factor(), 1.1);
        assert_eq!(TextScale::ExtraLarge.factor(), 1.25);
        assert_eq!(TextScale::Small.step(-1), TextScale::Small);
        assert_eq!(TextScale::Small.step(1), TextScale::Normal);
        assert_eq!(TextScale::ExtraLarge.step(1), TextScale::ExtraLarge);
        assert_eq!(TextScale::ExtraLarge.step(-1), TextScale::Large);
    }
    #[test]
    fn small_window_temporarily_limits_zoom_without_changing_the_preference() {
        let (mut app, _) = App::new(true);
        let _ = app.update(Msg::TextScale(TextScale::ExtraLarge));
        for (w, h, scale) in [
            (640., 460., 0.9),
            (760., 540., 1.),
            (950., 675., 1.25),
            (1200., 540., 1.),
            (760., 900., 1.),
        ] {
            let _ = app.update(Msg::Resize(Size::new(
                w / app.display_scale,
                h / app.display_scale,
            )));
            assert_eq!(app.text_scale, TextScale::ExtraLarge);
            assert!((app.display_scale - scale).abs() < 0.001);
            assert!((app.width * app.display_scale - w).abs() < 0.01);
            assert!((app.height * app.display_scale - h).abs() < 0.01);
        }
        assert_eq!(TextScale::Small.fit(1600., 900.), 0.9);
    }
    #[test]
    fn zoom_shortcuts_and_scale_change_rescale_logical_dimensions() {
        let cmd = keyboard::Modifiers::COMMAND;
        let cmd_shift = cmd | keyboard::Modifiers::SHIFT;
        assert!(matches!(shortcut("=", cmd), Some(Msg::Zoom(1))));
        assert!(matches!(shortcut("+", cmd), Some(Msg::Zoom(1))));
        assert!(matches!(shortcut("+", cmd_shift), Some(Msg::Zoom(1))));
        assert!(matches!(shortcut("-", cmd), Some(Msg::Zoom(-1))));
        assert!(matches!(
            shortcut("0", cmd),
            Some(Msg::TextScale(TextScale::Normal))
        ));
        let (mut app, _) = App::new(true);
        assert_eq!(app.text_scale, TextScale::Normal);
        let orig_w = app.width;
        let orig_h = app.height;
        let _ = app.update(Msg::Zoom(1));
        assert_eq!(app.text_scale, TextScale::Large);
        assert!((app.width - orig_w / 1.1).abs() < 0.01);
        assert!((app.height - orig_h / 1.1).abs() < 0.01);
    }
}

#[test]
fn pinned_source_outlives_recent() {
    let saved = crate::preview::notices();
    let all = inbox_members(&saved[1..], &saved[..1]);
    assert!(all.contains(&saved[0]));
    assert_eq!(inbox_members(&saved, &saved[..1]).len(), saved.len());
}

fn inbox_members(recent: &[Notice], pinned: &[Notice]) -> Vec<Notice> {
    let mut all = recent.to_vec();
    all.extend(pinned.iter().filter(|n| !recent.contains(n)).cloned());
    all
}
impl App {
    fn card(&self, n: &Notice) -> Option<&reminders::grouping::Card> {
        self.notice_cards.iter().find(|c| c.members.contains(n))
    }
    fn members<'a>(&'a self, n: &'a Notice) -> &'a [Notice] {
        self.card(n)
            .map_or_else(|| std::slice::from_ref(n), |c| c.members.as_slice())
    }
    fn set_notices(&mut self, raw: Vec<Notice>) {
        use reminders::grouping::{Index, project};
        let index = Index::load(&platform::data_dir()).unwrap_or_default();
        let all = inbox_members(&raw, self.pins.list());
        self.notice_cards.clear();
        self.notices.clear();
        for (head, card) in project(&index, &all) {
            if !card.group.is_empty() {
                if card
                    .members
                    .iter()
                    .skip(1)
                    .any(|n| self.read.contains(&notice_key(n)))
                    && !matches!(
                        head.1.as_str(),
                        reminders::FORUM_EDIT | "Hạn nộp đã thay đổi" | "Sắp đến hạn"
                    )
                    && card.before.is_empty()
                {
                    self.read.insert(notice_key(&head));
                }
                self.notice_cards.push(card);
            }
            if raw.contains(&head) {
                self.notices.push(head);
            }
        }
        self.raw_notices = raw;
    }
}
