#[path = "exams.rs"]
mod exams;
use crate::{
    FACULTIES, Faculty, INVALID_TOKEN, Major, PROGRAMS, Program, Result, SITES, Site, Studies,
    agenda::{self, Cursor, Item, Status, night_note, normalize, weekday},
    icons::icon,
    preview,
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
        self, Column, Row, button, column, container, image, mouse_area, opaque, row, scrollable,
        space, stack, svg, text, text_input,
    },
    window,
};
use std::sync::LazyLock;
use std::{
    fs,
    io::{Read, Write},
    os::unix::net::{UnixListener, UnixStream},
    process::Command,
    sync::OnceLock,
    time::{Duration, Instant},
};

const PAGE_SIZE: usize = 16;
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
}
#[derive(Clone, Debug)]
enum Msg {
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
    Exit,
    Sync(Site, bool),
    Connected(Site, Result<()>),
    Loaded(Result<[Result<Option<Vec<Item>>>; SITES.len()]>),
    Checked(Site, Result<Vec<(u64, Status)>>),
    Shift(i32),
    ToggleMonth,
    Day(NaiveDate),
    Section(Section),
    SectionShortcut(Section),
    Group(Group),
    Exam(exams::Action),
    Search(String),
    MoveSuggestion(isize),
    ChooseSuggestion,
    DismissSuggestions,
    Focus,
    Escape,
    Reset,
    Detail((Site, u64)),
    Close,
    Toggle,
    Snapshot(window::Screenshot),
    Frost(Overlay, Option<window::Screenshot>),
    Inbox,
    Open(String),
    Read(usize),
    Tick,
    Resize(Size),
    Frame(Instant),
    Scroll(Cursor, f32),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Group {
    Date,
    Course,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Section(&'static str);
const ASSIGNMENTS: Section = Section("assignments");
const EXAMS: Section = Section("exams");
const HEADER: f32 = 76.;
const NO_MAJOR: &str = "Không chọn ngành";
const SECTIONS: &[(Section, &str, &str)] = &[
    (ASSIGNMENTS, "draft", "Deadline"),
    (EXAMS, "clock", "Lịch thi"),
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
    at: NaiveDateTime,
    title: &'a str,
    subtitle: String,
    remain: String,
    action: Msg,
    active: bool,
    prev: bool,
    next: bool,
}
struct App {
    picker: Option<Picker>,
    uninstall: Option<Uninstall>,
    preview: bool,
    dark: bool,
    section: Section,
    group: Group,
    exams: exams::State,
    width: f32,
    now: NaiveDateTime,
    calendar_date: NaiveDate,
    show_month: bool,
    day: Option<NaiveDate>,
    query: String,
    suggestion: Option<usize>,
    detail: Option<(Site, u64)>,
    items: Vec<Item>,
    through: Option<Cursor>,
    // Rows showing a status from the previous sync, still to be checked again.
    stale: Vec<(Site, u64)>,
    height: f32,
    busy: bool,
    connecting: Option<Site>,
    studies: Studies,
    off: Vec<Site>,
    // The choice of sites changed during a sync, so that result is out of date.
    again: bool,
    error: Option<String>,
    disconnected: Vec<Site>,
    expired: Vec<Site>,
    synced: Option<NaiveDateTime>,
    notices: Vec<Notice>,
    page: Page,
    // Return here when Settings closes via Escape or the gear.
    under: Page,
    frost: Option<image::Handle>,
    reading: Option<Notice>,
    // Entrance transitions of the main column and the detail dialog.
    enter: Animation<bool>,
    // One switch per site, and the rows of a site that has just arrived.
    switches: [Animation<bool>; SITES.len()],
    fresh: Vec<Site>,
    arriving: Animation<bool>,
    popup: Animation<bool>,
    reveal: Option<Reveal>,
    frame: Instant,
}

fn theme_path() -> std::path::PathBuf {
    gio::glib::user_config_dir().join("courseflow/theme")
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
        .unwrap_or(ASSIGNMENTS);
    let group = if group == "course" {
        Group::Course
    } else {
        Group::Date
    };
    (section, group)
}
fn cache_path() -> std::path::PathBuf {
    reminders::data_dir().join("items.json")
}
// The running window listens here, so a second launch hands over to it.
static LISTENER: OnceLock<UnixListener> = OnceLock::new();

// Some(link) shows that notification, or the list when the link is empty.
fn single_instance(open: Option<&str>) -> bool {
    let path = gio::glib::user_runtime_dir().join("courseflow.sock");
    if let Ok(mut running) = UnixStream::connect(&path) {
        let message = open.map(|link| format!("open {link}")).unwrap_or_default();
        if running.write_all(message.as_bytes()).is_ok() {
            focus_window();
            return false;
        }
    }
    let _ = fs::remove_file(&path);
    if let Ok(listener) = UnixListener::bind(&path) {
        let _ = LISTENER.set(listener);
    }
    true
}

// Wayland does not let a window raise itself, so ask the compositor.
// shortcut: niri only; elsewhere the open window updates without coming forward.
fn focus_window() {
    let Ok(out) = Command::new("niri")
        .args(["msg", "--json", "windows"])
        .output()
    else {
        return;
    };
    let windows: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap_or_default();
    let id = windows
        .as_array()
        .into_iter()
        .flatten()
        .find(|w| w["app_id"] == "io.courseflow.Desktop")
        .and_then(|w| w["id"].as_u64());
    if let Some(id) = id {
        let _ = Command::new("niri")
            .args(["msg", "action", "focus-window", "--id", &id.to_string()])
            .status();
    }
}

fn requests() -> impl iced::futures::Stream<Item = Msg> {
    iced::stream::channel(
        4,
        async |mut sender: iced::futures::channel::mpsc::Sender<Msg>| {
            std::thread::spawn(move || {
                let Some(listener) = LISTENER.get() else {
                    return;
                };
                for mut stream in listener.incoming().flatten() {
                    let mut text = String::new();
                    if stream.read_to_string(&mut text).is_ok() {
                        let link = text.strip_prefix("open ").map(str::to_string);
                        let _ = sender.try_send(Msg::External(link));
                    }
                }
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

pub fn run(preview: bool, open: Option<String>) -> Result<()> {
    if !preview && !single_instance(open.as_deref()) {
        return Ok(());
    }
    avoid_software_gpu();
    let boot = move || {
        let (mut app, task) = App::new(preview);
        if let Some(link) = &open {
            app.show(link);
        }
        (app, task)
    };
    iced::application(boot, App::update, App::view)
        .title(if preview {
            "CourseFlow · Dữ liệu mẫu"
        } else {
            "CourseFlow"
        })
        .font(&include_bytes!("../assets/Geist-Regular.ttf")[..])
        .font(&include_bytes!("../assets/Geist-SemiBold.ttf")[..])
        .default_font(FONT)
        .theme(|app: &App| if app.dark { Theme::Dark } else { Theme::Light })
        .window(window::Settings {
            size: Size::new(1256., 820.),
            min_size: Some(Size::new(640., 460.)),
            platform_specific: window::settings::PlatformSpecific {
                application_id: "io.courseflow.Desktop".into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .subscription(|app| {
            let minute = Duration::from_secs(60);
            let interval = app
                .items
                .first()
                .and_then(|i| (i.due - app.now).to_std().ok())
                .unwrap_or(minute)
                .clamp(Duration::from_millis(100), minute);
            let moving = app.reveal.is_some()
                || app.enter.is_animating(app.frame)
                || app.arriving.is_animating(app.frame)
                || app.switches.iter().any(|s| s.is_animating(app.frame))
                || app.popup.is_animating(app.frame);
            Subscription::batch([
                Subscription::run(requests),
                if moving {
                    window::frames().map(Msg::Frame)
                } else {
                    Subscription::none()
                },
                iced::time::every(interval).map(|_| Msg::Tick),
                event::listen_with(|e, status, _| match e {
                    iced::Event::Window(
                        window::Event::Opened { size, .. } | window::Event::Resized(size),
                    ) => Some(Msg::Resize(size)),
                    iced::Event::Keyboard(keyboard::Event::KeyPressed {
                        key,
                        modifiers,
                        repeat,
                        ..
                    }) => match key.as_ref() {
                        keyboard::Key::Named(keyboard::key::Named::ArrowDown) => {
                            Some(Msg::MoveSuggestion(1))
                        }
                        keyboard::Key::Named(keyboard::key::Named::ArrowUp) => {
                            Some(Msg::MoveSuggestion(-1))
                        }
                        keyboard::Key::Named(keyboard::key::Named::Enter) => {
                            Some(Msg::ChooseSuggestion)
                        }
                        keyboard::Key::Named(keyboard::key::Named::Escape) => Some(Msg::Escape),
                        keyboard::Key::Character("/") if status == event::Status::Ignored => {
                            Some(Msg::Focus)
                        }
                        keyboard::Key::Character(key) if !repeat => shortcut(key, modifiers),
                        _ => None,
                    },
                    _ => None,
                }),
            ])
        })
        .run()
        .map_err(|_| "Không mở được cửa sổ CourseFlow.")
}

const ENTER: u64 = 900;

// Follow the desktop's "enable animations" setting where it exists.
fn motion_allowed() -> bool {
    const SCHEMA: &str = "org.gnome.desktop.interface";
    gio::SettingsSchemaSource::default()
        .and_then(|source| source.lookup(SCHEMA, true))
        .is_none_or(|_| {
            gio::prelude::SettingsExt::boolean(&gio::Settings::new(SCHEMA), "enable-animations")
        })
}
fn shortcut(key: &str, modifiers: keyboard::Modifiers) -> Option<Msg> {
    if modifiers != keyboard::Modifiers::CTRL {
        return None;
    }
    match key {
        "1" => Some(Msg::SectionShortcut(ASSIGNMENTS)),
        "2" => Some(Msg::SectionShortcut(EXAMS)),
        "," => Some(Msg::Settings),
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
// Moves a switch, at once when the desktop has animations off.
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
    LazyLock::new(|| std::array::from_fn(|n| shadow_picture(SUGGEST, suggest_height(n))));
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
fn soft_shadow<'a>(card: impl Into<El<'a>>, shadow: &image::Handle, strength: f32) -> El<'a> {
    // Less room above than below, which drops the picture under the card.
    let room = padding::top(BLUR - DROP)
        .right(BLUR)
        .bottom(BLUR + DROP)
        .left(BLUR);
    let picture = image(shadow.clone())
        .width(Fill)
        .height(Fill)
        .content_fit(iced::ContentFit::Fill)
        .filter_method(image::FilterMethod::Nearest)
        .opacity(strength);
    stack![container(card).padding(room)]
        .push_under(picture)
        .into()
}
fn mix(a: Color, b: Color, k: f32) -> Color {
    let at = |x: f32, y: f32| x + (y - x) * k;
    Color::from_rgba(at(a.r, b.r), at(a.g, b.g), at(a.b, b.b), at(a.a, b.a))
}
fn switch(on: bool) -> Animation<bool> {
    Animation::new(on)
        .duration(Duration::from_millis(180))
        .easing(Easing::EaseInOutCubic)
}
fn enter(at: Instant) -> Animation<bool> {
    appear(at, ENTER, Easing::Linear)
}
// Eased progress of one step inside the entrance, in milliseconds from its start.
fn stage(t: f32, delay: u64, duration: u64) -> f32 {
    let x = ((t * ENTER as f32 - delay as f32) / duration as f32).clamp(0., 1.);
    1. - (1. - x).powi(3)
}

fn glide<'a>(content: impl Into<El<'a>>, progress: f32) -> El<'a> {
    container(content)
        .padding(iced::Padding::new(0.).left((1. - progress) * 24.))
        .into()
}

async fn background<T: Send + 'static>(
    job: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    // A plain thread: closing the window must not wait for a job, such as a 3-minute login.
    let (done, result) = iced::futures::channel::oneshot::channel();
    std::thread::spawn(move || done.send(job()));
    result.await.unwrap_or(Err("Tác vụ đồng bộ bị gián đoạn."))
}

fn worker<T: Send + 'static>(
    job: impl FnOnce() -> Result<T> + Send + 'static,
    msg: impl Fn(Result<T>) -> Msg + Send + 'static,
) -> Task<Msg> {
    Task::perform(background(job), msg)
}
impl App {
    fn new(preview: bool) -> (Self, Task<Msg>) {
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
                fs::read_to_string(super::config_dir().join(name)).unwrap_or_default()
            }
        };
        let (section, group) = preferences(&read("section"), &read("group"));
        let mut app = Self {
            preview,
            dark: preview || fs::read_to_string(theme_path()).as_deref().ok() != Some("light"),
            section,
            group,
            exams: if preview {
                exams::State::preview()
            } else {
                exams::State::default()
            },
            width: 1256.,
            now,
            calendar_date: now.date(),
            show_month: false,
            day: None,
            query: String::new(),
            suggestion: None,
            detail: None,
            items: vec![],
            through: None,
            stale: vec![],
            height: 820.,
            busy: false,
            connecting: None,
            studies: if preview {
                Studies::default()
            } else {
                Studies::saved()
            },
            off: if preview { vec![] } else { crate::saved_off() },
            again: false,
            error: None,
            disconnected: vec![],
            expired: vec![],
            synced: None,
            notices: if preview {
                preview::notices()
            } else {
                reminders::recent()
            },
            picker: None,
            uninstall: None,
            page: Page::Agenda,
            under: Page::Agenda,
            frost: None,
            reading: None,
            enter: enter(Instant::now()),
            switches: SITES.map(|_| switch(true)),
            fresh: vec![],
            arriving: Animation::new(true),
            popup: Animation::new(false),
            reveal: None,
            frame: Instant::now(),
        };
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
                app.advance_clock(now);
            }
            let reload = app.update(Msg::Reload);
            Task::batch([reload, app.check_page(), app.start_exams(true)])
        };
        (app, task)
    }
    fn show(&mut self, link: &str) {
        self.suggestion = None;
        if !self.preview {
            self.notices = reminders::recent();
        }
        self.frame = Instant::now();
        self.enter = enter(self.frame);
        self.popup = appear(self.frame, 220, Easing::EaseOutCubic);
        self.frost = None;
        self.picker = None;
        self.page = Page::Inbox;
        self.detail = None;
        self.reading = self
            .notices
            .iter()
            .find(|n| !link.is_empty() && n.3 == link)
            .cloned();
    }
    fn site_error(&mut self, site: Site, error: &str) {
        if error == INVALID_TOKEN {
            self.expired.push(site);
        }
        let message = self.error.get_or_insert_with(String::new);
        if !message.is_empty() {
            message.push('\n');
        }
        message.push_str(&format!("{}: {error}", site.name));
    }
    fn save_setting(&self, path: std::path::PathBuf, value: &str) {
        if !self.preview
            && fs::create_dir_all(path.parent().unwrap())
                .and_then(|_| fs::write(path, value))
                .is_err()
        {
            eprintln!("Không lưu được cài đặt.")
        }
    }
    fn save_cache(&self) {
        if let Some(synced) = self.synced.filter(|_| !self.preview)
            && fs::create_dir_all(reminders::data_dir())
                .map_err(|_| ())
                .and_then(|_| {
                    let bytes = agenda::pack(synced, &self.items);
                    reminders::save(&cache_path(), &bytes).map_err(|_| ())
                })
                .is_err()
        {
            eprintln!("Không lưu được danh sách bài.")
        }
    }
    // Applies a new choice of sites; hidden rows go at once, missing ones after the sync.
    fn switch_theme(&mut self) {
        self.dark = !self.dark;
        self.save_setting(theme_path(), if self.dark { "dark" } else { "light" });
    }
    fn resync(&mut self) -> Task<Msg> {
        self.detail = None;
        self.through = None;
        let reload = self.update(Msg::Reload);
        Task::batch([reload, self.check_page()])
    }
    fn update(&mut self, msg: Msg) -> Task<Msg> {
        if matches!(msg, Msg::SectionShortcut(_) | Msg::Settings)
            && (self.detail.is_some() || self.reading.is_some())
        {
            return Task::none();
        }
        if self.uninstall.is_some() && matches!(msg, Msg::Close | Msg::Escape) {
            if !matches!(self.uninstall, Some(Uninstall::Running)) {
                self.uninstall = None;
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
        if self.again && matches!(msg, Msg::Loaded(_) | Msg::Checked(..)) {
            self.busy = false;
            return self.update(Msg::Reload);
        }
        if (self.detail.is_some() || self.reading.is_some())
            && matches!(msg, Msg::Focus | Msg::Search(_))
        {
            return Task::none();
        }
        match msg {
            Msg::Faculty(_) | Msg::Program(_) if self.page == Page::Settings => {}
            Msg::Settings
            | Msg::Inbox
            | Msg::Day(_)
            | Msg::Section(_)
            | Msg::Group(_)
            | Msg::Reset
            | Msg::Faculty(_)
            | Msg::Program(_)
            | Msg::Back => {
                self.frame = Instant::now();
                self.enter = enter(self.frame);
                self.fresh.clear();
            }
            _ => {}
        }
        match msg {
            Msg::External(link) => {
                if let Some(link) = link {
                    self.show(&link);
                }
                return window::latest().and_then(window::gain_focus);
            }
            Msg::Read(n) => {
                if let Some(notice) = self.notices.get(n) {
                    return self.capture(Overlay::Reader(notice.clone()));
                }
                return Task::none();
            }
            Msg::Open(link) => {
                let context = crate::launch_context();
                let opened = agenda::browser_url(&link).is_some_and(|url| {
                    gio::AppInfo::launch_default_for_uri(&url, Some(&context)).is_ok()
                });
                if !opened {
                    self.error = Some("Không mở được trình duyệt.".into());
                }
                return Task::none();
            }
            Msg::Frame(at) => {
                self.frame = at;
                if self.reveal.as_mut().is_some_and(|r| !r.grow(at)) {
                    self.reveal = None;
                }
                return Task::none();
            }
            Msg::Connect(site) if !self.busy && !self.preview && self.ready() => {
                self.busy = true;
                self.connecting = Some(site);
                // Each login gets its own GIO application and D-Bus registration.
                return worker(
                    move || {
                        let exe =
                            std::env::current_exe().map_err(|_| "Không tìm thấy CourseFlow.")?;
                        if Command::new(exe)
                            .args(["--login", site.key])
                            .status()
                            .is_ok_and(|s| s.success())
                        {
                            Ok(())
                        } else {
                            Err("Không đăng nhập được. Vui lòng thử lại.")
                        }
                    },
                    move |result| Msg::Connected(site, result),
                );
            }
            Msg::Connect(_) => return Task::none(),
            // Only the first run goes back: nothing has synced yet.
            Msg::Back => {
                self.studies = Studies::default();
                return top();
            }
            Msg::Faculty(_) | Msg::Major(_) | Msg::Program(_) => {
                self.picker = None;
                let before = self.sites();
                let profile = (self.studies.faculty, self.studies.program);
                let dir = super::config_dir();
                match msg {
                    Msg::Faculty(f) if self.studies.faculty != Some(f) => {
                        self.studies = Studies {
                            faculty: Some(f),
                            ..Studies::default()
                        };
                        self.save_setting(dir.join("program"), "");
                        self.save_setting(dir.join("major"), "");
                        self.save_setting(dir.join("faculty"), f.key);
                    }
                    Msg::Major(major) => {
                        self.studies.major = major;
                        self.save_setting(dir.join("major"), major.map_or("", |m| m.0));
                        if let (Some(f), Some(p)) = (self.studies.faculty, self.studies.program)
                            && !f.offers(major, p)
                        {
                            self.studies.program = None;
                            self.save_setting(dir.join("program"), "");
                        }
                    }
                    Msg::Program(program) => {
                        self.studies.program = Some(program);
                        self.save_setting(dir.join("program"), program.key);
                    }
                    _ => {}
                }
                let reload = if self.sites() == before {
                    Task::none()
                } else {
                    self.resync()
                };
                let reload = if profile != (self.studies.faculty, self.studies.program) {
                    Task::batch([reload, self.start_exams(false)])
                } else {
                    reload
                };
                return if self.page == Page::Settings {
                    reload
                } else {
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
                return Task::batch([self.resync(), self.start_exams(false)]);
            }
            Msg::Connected(site, result) => {
                self.busy = false;
                self.connecting = None;
                if let Err(e) = result {
                    self.error = Some(format!("{}: {e}", site.name));
                    return Task::none();
                }
                return Task::batch([self.update(Msg::Reload), self.start_exams(false)]);
            }
            Msg::Reload if !self.busy && !self.preview && self.ready() => {
                self.busy = true;
                self.again = false;
                self.error = None;
                let used = SITES.map(|site| self.uses(site));
                return worker(
                    move || {
                        Ok(std::array::from_fn(|n| {
                            if used[n] {
                                agenda::load(SITES[n])
                            } else {
                                Ok(None)
                            }
                        }))
                    },
                    Msg::Loaded,
                );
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
                        matches!(result, Ok(Some(items)) if items.iter().any(|i| i.due > now))
                            && !self.items.iter().any(|i| i.site == *site)
                    })
                    .map(|(site, _)| site)
                    .collect();
                if self.page == Page::Agenda && !arrived.is_empty() {
                    self.frame = Instant::now();
                    // Rows already on screen stay put; only the new site's rows slide in.
                    if self.items.is_empty() {
                        self.enter = enter(self.frame);
                        self.fresh.clear();
                    } else {
                        self.arriving = appear(self.frame, 350, Easing::EaseOutCubic);
                        self.fresh = arrived;
                    }
                }
                let old = std::mem::take(&mut self.items);
                self.stale.clear();
                self.disconnected.clear();
                self.expired.clear();
                for (site, result) in SITES.into_iter().zip(results) {
                    match result {
                        Ok(Some(mut items)) => {
                            // Keep the known status on screen; a submitted row must not come back.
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
                self.items.sort_by_key(Item::cursor);
                self.check_exam_login();
                self.busy = false;
                self.advance_clock(Local::now().naive_local());
                self.save_cache();
                // The list may be in use already, so keep its place and any open dialog.
                return self.check_page();
            }
            Msg::Loaded(Err(e)) => {
                self.error = Some(e.into());
                self.busy = false;
                return Task::none();
            }
            Msg::Checked(site, Err(e)) => {
                self.busy = false;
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
                for (id, status) in states {
                    self.stale.retain(|key| *key != (site, id));
                    if let Some(item) = self.items.iter_mut().find(|i| i.key() == (site, id)) {
                        item.status = status
                    }
                }
                self.save_cache();
                return self.check_page();
            }
            Msg::Resize(size) => {
                self.width = size.width;
                self.height = size.height;
                return self.check_page();
            }
            Msg::Scroll(cursor, remaining) => {
                if self.section != ASSIGNMENTS || remaining > 300. || self.through != Some(cursor) {
                    return Task::none();
                }
                self.extend_page();
                return self.check_page();
            }
            Msg::Tick => {
                if !self.preview {
                    self.advance_clock(Local::now().naive_local());
                    if self.page == Page::Inbox {
                        self.notices = reminders::recent();
                    }
                }
                if !self.preview && self.ready() && self.exams.due() {
                    return Task::batch([
                        self.check_page(),
                        self.exam_action(exams::Action::Retry),
                    ]);
                }
                return self.check_page();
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
            Msg::DismissSuggestions => {
                self.suggestion = None;
                return Task::none();
            }
            Msg::Detail(id) => return self.capture(Overlay::Detail(id)),
            Msg::Uninstall => {
                if self.page == Page::Settings {
                    self.uninstall = Some(Uninstall::Confirm);
                }
                return Task::none();
            }
            Msg::ConfirmUninstall => {
                if matches!(self.uninstall, Some(Uninstall::Confirm)) && self.connecting.is_none() {
                    if self.preview {
                        self.uninstall = None;
                    } else {
                        self.uninstall = Some(Uninstall::Running);
                        return worker(
                            || {
                                exams::stop_saves();
                                Ok(crate::login::uninstall())
                            },
                            Msg::Uninstalled,
                        );
                    }
                }
                return Task::none();
            }
            Msg::Uninstalled(result) => {
                let errors = result.unwrap_or_else(|e| vec![e.into()]);
                if errors.is_empty() {
                    return iced::exit();
                }
                self.uninstall = Some(Uninstall::Failed(errors.join("\n")));
                return Task::none();
            }
            Msg::Exit => return iced::exit(),
            Msg::Pick(picker) => {
                self.picker = Some(picker);
                return Task::none();
            }
            Msg::Close | Msg::Escape if self.picker.is_some() => {
                self.picker = None;
                return Task::none();
            }
            Msg::Close if self.page == Page::Settings => return self.update(Msg::Settings),
            Msg::Close => {
                self.frost = None;
                self.reading = None;
                self.detail = None;
                return Task::none();
            }
            Msg::Escape if self.detail.is_some() || self.reading.is_some() => {
                return self.update(Msg::Close);
            }
            Msg::Escape if self.page == Page::Settings => return self.update(Msg::Settings),
            Msg::Escape if self.suggestion.take().is_some() => {
                // TextInput unfocuses itself on Escape.
                return self.update(Msg::Focus);
            }
            Msg::Escape => {
                return Task::batch([
                    self.update(Msg::Search(String::new())),
                    widget::operation::focus("unfocused"),
                ]);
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
            Msg::Toggle if motion_allowed() => {
                return window::latest()
                    .and_then(window::screenshot)
                    .map(Msg::Snapshot);
            }
            Msg::Toggle => {
                self.switch_theme();
                return Task::none();
            }
            Msg::Snapshot(shot) => {
                // The theme button sits one button in from the right end of the centred header bar.
                let bar = (self.width - 2. * f32::from(self.pad())).min(1176.);
                let button = ((self.width + bar) / 2. - 70., 37.5);
                self.switch_theme();
                self.frame = Instant::now();
                self.reveal = Some(Reveal::new(shot, button, self.frame));
                return Task::none();
            }
            Msg::Frost(overlay, shot) => {
                if self.page == Page::Settings || self.detail.is_some() || self.reading.is_some() {
                    return Task::none();
                }
                self.suggestion = None;
                self.frame = Instant::now();
                self.popup = appear(self.frame, 220, Easing::EaseOutCubic);
                self.frost = shot.as_ref().map(reveal::frost);
                match overlay {
                    Overlay::Detail(id) => {
                        self.detail = Some(id);
                        return self.check_page();
                    }
                    Overlay::Reader(notice) => self.reading = Some(notice),
                }
                return Task::none();
            }
            Msg::Settings => {
                self.suggestion = None;
                if self.page == Page::Settings {
                    self.page = self.under;
                } else {
                    self.under = self.page;
                    self.page = Page::Settings;
                }
            }
            Msg::Inbox => {
                self.suggestion = None;
                self.page = if self.page == Page::Inbox {
                    Page::Agenda
                } else {
                    Page::Inbox
                };
                self.notices = if self.preview {
                    preview::notices()
                } else {
                    reminders::recent()
                };
            }
            Msg::Reset => {
                self.page = Page::Agenda;
                self.query.clear();
                self.suggestion = None;
                self.calendar_date = self.now.date();
                self.day = None;
            }
            Msg::ToggleMonth => self.show_month = !self.show_month,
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
                }
            }
            Msg::Exam(action) => return self.exam_action(action),
            Msg::SectionShortcut(section) => {
                if self.page != Page::Settings && !self.preview && !self.ready() {
                    return Task::none();
                }
                return self.update(Msg::Section(section));
            }
            Msg::Section(section) => {
                self.page = Page::Agenda;
                self.suggestion = None;
                if section != self.section {
                    self.query.clear();
                }
                self.section = section;
                self.save_setting(super::config_dir().join("section"), section.0);
            }
            Msg::Group(group) => {
                self.group = group;
                self.save_setting(
                    super::config_dir().join("group"),
                    match group {
                        Group::Course => "course",
                        Group::Date => "date",
                    },
                );
            }
            Msg::Day(d) => {
                self.page = Page::Agenda;
                self.day = (self.day != Some(d)).then_some(d);
                self.calendar_date = d;
                self.show_month = false;
            }
            Msg::Search(q) => {
                self.page = Page::Agenda;
                self.suggestion =
                    (self.section == ASSIGNMENTS && !q.trim().is_empty()).then_some(0);
                self.query = q;
            }
        }
        if self.page != Page::Settings {
            self.picker = None;
            self.uninstall = None;
        }
        if self.detail.is_none() && self.reading.is_none() {
            self.frost = None;
        }
        self.through = None;
        let refresh = if self.section == EXAMS && self.page == Page::Agenda && self.exams.due() {
            self.exam_action(exams::Action::Retry)
        } else {
            Task::none()
        };
        Task::batch([
            refresh,
            self.check_page(),
            widget::operation::snap_to("book", widget::operation::RelativeOffset::START),
            widget::operation::snap_to("side", widget::operation::RelativeOffset::START),
        ])
    }
    fn capture(&mut self, overlay: Overlay) -> Task<Msg> {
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
    fn advance_clock(&mut self, now: NaiveDateTime) {
        if self.day.is_none() && self.calendar_date == self.now.date() {
            self.calendar_date = now.date();
        }
        self.now = now;
        self.items.retain(|i| i.due > now);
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
    fn in_scope(&self, item: &Item, query: &str) -> bool {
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
        let min_rows = if self.section == ASSIGNMENTS && self.group == Group::Course {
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
        if self.busy || self.preview {
            return Task::none();
        }
        let mut pending: Vec<_> = self
            .items
            .iter()
            .filter(|i| {
                i.status == Status::Pending && self.loaded(i) && self.in_scope(i, &query)
                    || self.stale.contains(&i.key()) && self.uses(i.site)
            })
            .collect();
        // Unchecked rows come first; the rest already show their last known status.
        pending.sort_by_key(|i| (Some(i.key()) != self.detail, i.status != Status::Pending));
        if pending.is_empty() {
            return Task::none();
        }
        let site = pending[0].site;
        let ids = pending
            .into_iter()
            .filter(|i| i.site == site)
            .take(4)
            .map(|i| i.id)
            .collect();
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
        self.sites().contains(&site) && !self.off.contains(&site)
    }
    fn visible(&self, i: &Item) -> bool {
        self.uses(i.site) && i.status != Status::Submitted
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
    let tonight = i.due.hour() < 5 && (i.due - now).num_hours() < 24;
    if i.due.date() != now.date() && !tonight {
        return String::new();
    }
    let mins = ((i.due - now).num_seconds() + 59) / 60;
    if mins < 60 {
        format!("Còn {mins} phút")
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
    bar: Color,
}
const DARK: Colors = Colors {
    ink: color!(0xf3f4f8),
    paper: color!(0x141519),
    sky: color!(0x22242b),
    hover: color!(0x30333c),
    line: color!(0x30333c),
    muted: color!(0xb9bdc9),
    rule: color!(0x767a88),
    blue: color!(0xa7ccff),
    danger: color!(0xff9999),
    tint: color!(0x2c3a50),
    next: color!(0x262b36),
    bar: color!(0x18191e),
};
const LIGHT: Colors = Colors {
    ink: color!(0x161719),
    paper: Color::WHITE,
    sky: color!(0xf7f8f9),
    hover: color!(0xeff0f2),
    line: color!(0xe6e7ea),
    muted: color!(0x64676e),
    rule: color!(0xc9cbd0),
    blue: color!(0x1d5fbf),
    danger: color!(0xb42328),
    tint: color!(0xeaf3ff),
    next: color!(0xeaf3ff),
    bar: Color::WHITE,
};
fn label<'a>(s: impl Into<std::borrow::Cow<'a, str>>, size: u32, c: Color) -> widget::Text<'a> {
    text(s.into())
        .size(size)
        .color(c)
        .wrapping(text::Wrapping::WordOrGlyph)
}
fn panel(bg: Color, r: u32) -> container::Style {
    container::Style::default()
        .background(bg)
        .border(border::rounded(r))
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
            &mut self.hover,
        ] {
            *c = c.scale_alpha(t);
        }
        self
    }
    fn btn<'a>(self, content: impl Into<El<'a>>, msg: Msg, bg: Color) -> widget::Button<'a, Msg> {
        self.rounded_btn(content, msg, bg, 8)
    }
    fn rounded_btn<'a>(
        self,
        content: impl Into<El<'a>>,
        msg: Msg,
        bg: Color,
        radius: u32,
    ) -> widget::Button<'a, Msg> {
        button(content)
            .on_press(msg)
            .padding([8, 12])
            .style(move |_, s| button::Style {
                background: Some(
                    if matches!(s, button::Status::Hovered | button::Status::Pressed) {
                        self.hover
                    } else {
                        bg
                    }
                    .into(),
                ),
                text_color: self.ink,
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
        let compact = height < 64 || selected.is_some();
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
                .style(move |_| panel(if on { self.tint } else { self.hover }, 12)),
            words,
        ]
        .spacing(if compact { 6 } else { 12 })
        .align_y(Center);
        match selected {
            None => content = content.push(icon("right", 16, self.muted)),
            Some(true) => content = content.push(icon("tick", 16, self.blue)),
            Some(false) => {}
        }
        button(container(content).center_y(Fill))
            .on_press(msg)
            .width(Fill)
            .height(height)
            .padding([0, if compact { 8 } else { 12 }])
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
    fn settings_group(self, rows: Vec<El<'static>>) -> El<'static> {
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
            self.square("close", Msg::Close)
        ]
        .align_y(Center)
        .into()
    }
    fn tip(self, content: impl Into<El<'static>>, hint: &'static str) -> El<'static> {
        let caption = container(label(hint, 12, self.ink))
            .padding([4, 8])
            .style(move |_| self.surface(8));
        widget::tooltip(content, caption, widget::tooltip::Position::Bottom)
            .padding(0)
            .gap(4)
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
        "clc" => "medal",
        "vietphap" => "globe",
        _ => "cap",
    }
}
// Scrolls with the wheel or touchpad; no bar is drawn.
fn quiet_scroll<'a>(content: impl Into<El<'a>>) -> widget::Scrollable<'a, Msg> {
    let hidden = scrollable::Scrollbar::hidden();
    scrollable(content).direction(scrollable::Direction::Vertical(hidden))
}
// Every step of a choice starts at the top.
fn top() -> Task<Msg> {
    widget::operation::snap_to("book", widget::operation::RelativeOffset::START)
}
fn course_icon(n: usize) -> &'static str {
    ["code", "db", "net", "chart", "cpu"][n % 5]
}
impl App {
    fn header(&self, p: Colors) -> El<'_> {
        let small = self.width < 850.;
        let logo = svg(svg::Handle::from_memory(
            &include_bytes!("../assets/logo.svg")[..],
        ))
        .width(32)
        .height(32);
        // A narrow header gives the name's room to the section tabs.
        let mut brand = row![logo].spacing(9).align_y(Center);
        if !small {
            brand = brand.push(label("CourseFlow", 22, p.ink).font(BOLD));
        }
        // Say what it looks through: the narrow field has room for less.
        let hint = if self.section == EXAMS {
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
        let search = text_input(hint, &self.query)
            .on_input(Msg::Search)
            .id("search")
            .size(14)
            .padding([8, 0])
            .style(move |_, s| text_input::Style {
                background: CLEAR.into(),
                border: border::rounded(0),
                icon: p.muted,
                placeholder: if matches!(s, text_input::Status::Focused { .. }) {
                    p.blue
                } else {
                    p.muted
                },
                value: p.ink,
                selection: p.tint,
            });
        let mut field = row![icon("search", 16, p.muted), search]
            .align_y(Center)
            .spacing(8);
        if !small && self.query.is_empty() {
            field = field.push(
                container(label("/", 12, p.muted))
                    .center(19)
                    .style(move |_| {
                        panel(CLEAR, 4).border(border::rounded(4).width(1).color(p.rule))
                    }),
            )
        }
        let field = container(field)
            .padding([1, 10])
            .width(self.field_width())
            .style(move |_| panel(p.sky, 8).border(border::rounded(8).width(1).color(p.line)));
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
            for &(section, symbol, name) in SECTIONS {
                let tip = if section == ASSIGNMENTS {
                    "Ctrl+1"
                } else {
                    "Ctrl+2"
                };
                // Centred outside the tooltip, so it opens under the tab and not under the header.
                let tab = p.tip(self.tab(p, section, symbol, name), tip);
                tabs = tabs.push(container(tab).center_y(Fill));
            }
        }
        let bar = row![
            brand,
            space().width(if small { 4 } else { 24 }),
            tabs,
            gap(),
            (self.preview || self.ready()).then(|| mouse_area(field).on_press(Msg::Focus)),
            p.tip(
                page_button("bell", Msg::Inbox, self.page == Page::Inbox),
                "Thông báo gần đây"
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
                page_button("gear", Msg::Settings, self.page == Page::Settings),
                "Cài đặt · Ctrl+,"
            ),
        ]
        .spacing(10)
        .height(Fill)
        .align_y(Center);
        let ground = container(column![space().height(Fill), line(p.line)])
            .width(Fill)
            .height(HEADER)
            .style(move |_| panel(p.bar, 0));
        let bar = container(container(bar).max_width(1176))
            .padding([0, self.pad()])
            .center_x(Fill)
            .center_y(HEADER);
        stack![ground, bar].into()
    }
    fn tab(&self, p: Colors, section: Section, symbol: &str, name: &'static str) -> El<'static> {
        let selected = self.page == Page::Agenda && self.section == section;
        // The name takes the button's colour, which is how hovering shows.
        let words = widget::text(name)
            .size(14)
            .font(if selected { BOLD } else { FONT });
        // An invisible bold copy keeps the width, so choosing a tab moves nothing.
        let room = widget::text(name).size(14).font(BOLD).color(CLEAR);
        let content = row![
            icon(symbol, 16, if selected { p.blue } else { p.muted }),
            stack![room, words]
        ]
        .spacing(8)
        .align_y(Center);
        let press = button(container(content).center_y(Fill))
            .padding([0, 12])
            .height(32)
            .on_press_maybe((!selected).then_some(Msg::Section(section)))
            .style(move |_, status| {
                let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                button::Style {
                    background: (selected || hovered).then(|| {
                        if selected {
                            p.hover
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
        press.into()
    }
    fn pad(&self) -> u16 {
        if self.width < 1024. { 16 } else { 40 }
    }
    fn field_width(&self) -> f32 {
        if self.width < 850. { 150. } else { 230. }
    }
    fn field_left(&self) -> f32 {
        let bar = (self.width - 2. * f32::from(self.pad())).min(1176.);
        (self.width + bar) / 2. - self.field_width() - 3. * (40. + 10.)
    }
    fn search_menu(&self, p: Colors, index: usize) -> El<'_> {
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
            let content = column![
                line(&i.title, 14, ink),
                row![
                    line(&i.course, 12, p.muted),
                    label(i.due.format("%d/%m").to_string(), 12, p.muted)
                ]
                .spacing(4)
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
        let card = container(list)
            .padding(8)
            .width(SUGGEST)
            .style(move |_| panel(p.bar, 12).border(border::rounded(12).width(1).color(p.line)));
        let strength = if self.dark { 0.55 } else { 0.2 };
        // Ends where the field ends.
        let left = self.field_left() + self.field_width() - SUGGEST;
        let place = container(soft_shadow(opaque(card), shadow, strength))
            .padding(padding::left(left - BLUR).top(62. - (BLUR - DROP)));
        // Leave the input accessible for cursor placement and text selection.
        let outside = || {
            opaque(mouse_area(space().width(Fill).height(Fill)).on_press(Msg::DismissSuggestions))
        };
        let backdrop = column![
            container(outside()).height(18),
            row![
                container(outside()).width(self.field_left()),
                space().width(self.field_width()),
                outside()
            ]
            .height(39),
            outside()
        ];
        stack![backdrop, place].into()
    }
    fn view<'a>(&'a self) -> El<'a> {
        let Some(reveal) = &self.reveal else {
            return self.screen();
        };
        let old = Column::with_children(reveal.strips.iter().map(|(strip, height)| {
            image(strip.clone())
                .width(Fill)
                .height(*height)
                .content_fit(iced::ContentFit::Fill)
                .filter_method(image::FilterMethod::Nearest)
                .into()
        }));
        stack![self.screen(), old].into()
    }
    fn screen<'a>(&'a self) -> El<'a> {
        let p = if self.dark { DARK } else { LIGHT };
        let query = self.assignment_query();
        let found: Vec<_> = self
            .items
            .iter()
            .filter(|i| self.matches(i, &query))
            .collect();
        let on_day = |i: &&Item| self.day.is_none_or(|d| i.due.date() == d);
        let mut rows: Vec<_> = found.iter().copied().filter(on_day).collect();
        let shown = rows.partition_point(|i| self.loaded(i));
        let exams = self.section == EXAMS;
        let upcoming = self.upcoming();
        let title = match self.day {
            None if exams => "Lịch thi".into(),
            Some(d) => format!("Ngày {}", d.format("%d/%m")),
            None => "Sắp đến hạn".into(),
        };
        let t = self.enter.interpolate(0., 1., self.frame);
        let alpha = stage(t, 0, 250);
        let faded = p.fade(alpha);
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
            (rows.len(), "bài")
        };
        if count > 0 {
            heading = heading.push(label(format!("{count} {unit}"), 14, faded.muted));
        }
        let away = if self.week_mode() {
            self.calendar_date.iso_week() != self.now.date().iso_week()
        } else {
            first(self.calendar_date) != first(self.now.date())
        };
        if !self.query.trim().is_empty() || self.day.is_some() || away {
            heading = heading.push(
                faded
                    .btn(label("Đặt lại", 14, faded.blue), Msg::Reset, CLEAR)
                    .padding([8, 4]),
            )
        }
        let compact = self.width < 940.;
        let choosing = self.page == Page::Agenda && !self.preview && !self.ready();
        let agenda = self.page == Page::Agenda && !choosing;
        let assignments = agenda && self.section == ASSIGNMENTS;
        let connect_here = assignments
            && rows.is_empty()
            && !self.preview
            && self.synced.is_none()
            && (self.error.is_none() || self.busy)
            && SITES.iter().any(|&site| self.waiting(site));
        let settings = self.page == Page::Settings;
        let short = (settings || choosing) && self.height < 560.;
        let calendar = || {
            container(self.calendar(p, &found, &upcoming))
                .padding(if compact { 6 } else { 16 })
                .style(move |_| panel(p.sky, 12))
        };
        let sync = || {
            if exams {
                self.exam_sync(p)
            } else {
                self.assignment_sync(p)
            }
        };
        let agenda_head = |heading| {
            let mut top = column![container(heading).center_y(48)].width(Fill);
            if compact {
                top = top.push(space().height(6)).push(calendar()).push(sync());
            }
            top.push(space().height(if compact { 8 } else { 20 }))
        };
        let book = if let Some(state) = &self.uninstall {
            column![self.uninstall_dialog(faded, state)].max_width(520)
        } else if let Some(picker) = self.picker {
            self.picker_list(faded, picker).max_width(640)
        } else if settings {
            self.settings(faded)
        } else if self.page == Page::Inbox {
            self.recent(p, t).max_width(720)
        } else if choosing {
            column![self.questions(p, t).max_width(760)]
                .width(Fill)
                .align_x(Center)
        } else if exams {
            agenda_head(heading).push(self.exam_list(p, t))
        } else {
            if self.group == Group::Course {
                group_courses(&mut rows);
            }
            // Same look as the header tabs: a grey surface and bold name, not a blue block.
            let segment = |name: &'static str, group| {
                let selected = self.group == group;
                let words = label(name, 14, if selected { faded.ink } else { faded.muted })
                    .font(if selected { BOLD } else { FONT });
                // An invisible bold copy keeps the width, so switching moves nothing.
                let room = label(name, 14, CLEAR).font(BOLD);
                let msg = Msg::Group(group);
                // Fainter than the chosen half, so hovering never looks like two are chosen.
                let mut c = faded;
                c.hover = c.hover.scale_alpha(0.5);
                c.rounded_btn(
                    stack![room, words],
                    msg.clone(),
                    if selected { faded.hover } else { CLEAR },
                    8,
                )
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
                panel(p.sky.scale_alpha(alpha), 12)
                    .border(border::rounded(12).width(1).color(faded.line))
            });
            let mut book = agenda_head(heading.push(gap()).push(track));
            if !connect_here && SITES.into_iter().any(|site| self.waiting(site)) {
                book = book
                    .push(Row::with_children(self.connect_buttons(faded)).spacing(8))
                    .push(space().height(12));
            }
            if rows.is_empty() {
                book.push(self.assignment_state(faded, connect_here, !query.is_empty()))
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
            quiet_scroll(
                container(content).center_x(Fill).padding(
                    iced::Padding::new(0.)
                        .top(if short || compact { 12 } else { 28 })
                        .bottom(if settings { 0 } else { 48 })
                        .right(if agenda && !compact { 8 } else { 0 }),
                ),
            )
            .id(id)
            .height(Fill)
        };
        let mut book_scroll = scroll(book, "book").width(Fill);
        if assignments
            && shown < rows.len()
            && let Some(cursor) = self.through
        {
            book_scroll =
                book_scroll.on_scroll(move |v| Msg::Scroll(cursor, v.absolute_offset_reversed().y));
        }
        let mut layout = row![book_scroll].spacing(if compact { 16 } else { 32 });
        if agenda && !compact {
            let side = column![calendar(), sync()].spacing(8).width(Fill);
            layout = layout.push(scroll(side, "side").width((self.width * 0.30).clamp(208., 364.)));
        }
        let body = container(container(layout).max_width(1184))
            .center_x(Fill)
            .padding([0, self.pad().saturating_sub(4)]);
        // Keep the input in the same widget tree when suggestions appear.
        let page = stack![
            container(column![self.header(p), body])
                .width(Fill)
                .height(Fill)
                .style(move |_| panel(p.paper, 0))
        ];
        let t = self.popup.interpolate(0., 1., self.frame);
        let faded = p.fade(t);
        let content = if let Some(notice) = &self.reading {
            self.reader(faded, notice)
        } else if let Some(i) = self.items.iter().find(|i| Some(i.key()) == self.detail) {
            let mut courses: Vec<&String> = vec![];
            for i in &self.items {
                if !courses.contains(&&i.course) {
                    courses.push(&i.course)
                }
            }
            if self.preview {
                courses.sort_by_key(|c| preview::COURSES.iter().position(|name| name == c))
            } else {
                courses.sort_by_key(|c| !found.iter().any(|i| &i.course == *c));
            }
            let idx = courses.iter().position(|c| *c == &i.course).unwrap_or(0);
            self.dialog(faded, i, idx)
        } else if let Some(index) = self.suggestion {
            return page.push(self.search_menu(p, index)).into();
        } else {
            return page.into();
        };
        page.push(self.layer(content, t)).into()
    }
    // The first run's questions: the faculty, then the programme for those who are asked.
    fn questions(&self, p: Colors, t: f32) -> Column<'static, Msg> {
        let faded = p.fade(stage(t, 0, 250));
        let title = match self.studies.faculty {
            None => "Bạn học khoa nào?",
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
                    let c = p.fade(stage(t, 60 + n as u64 / 2 * 40, 300));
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
                    let c = p.fade(stage(t, 60 + n as u64 / 2 * 40, 300));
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
                label(faculty.name, 14, faded.muted)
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
        let mut cards = cards.into_iter().peekable();
        let mut n = 0;
        while cards.peek().is_some() {
            let mut line = Row::new().spacing(if short { 6 } else { 12 });
            for _ in 0..2 {
                line = line.push(cards.next().unwrap_or_else(|| gap().into()));
            }
            list = list.push(glide(line, stage(t, 60 + n * 40, 300)));
            n += 1;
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
    // Colours mix in linear light, so the dark theme needs far less amber for the same tint.
    fn amber_wash(&self) -> Color {
        self.amber()
            .scale_alpha(if self.dark { 0.03 } else { 0.085 })
    }
    fn notice<'a>(&self, p: Colors, message: &'a str) -> El<'a> {
        let amber = self.amber();
        let wash = self.amber_wash();
        let notice = row![
            icon("check", 16, amber),
            label(message, 14, p.ink).width(Fill)
        ]
        .align_y(Center)
        .spacing(8);
        container(notice)
            .padding(12)
            .style(move |_| panel(wash, 12))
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
        let (ink, bg) = if symbol == "check" {
            (self.amber(), self.amber_wash())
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
                "CourseFlow mở trình duyệt để bạn đăng nhập từng trang"
            };
            self.state_block(
                p,
                "refresh",
                "Đăng nhập Courses để lấy deadline",
                Some(description.into()),
                Some(Row::with_children(self.connect_buttons(p))),
            )
        } else if !self.preview && !SITES.iter().any(|s| self.uses(*s)) {
            self.state_block(
                p,
                "refresh",
                "Bạn đang tắt đồng bộ mọi trang",
                Some("Bật nguồn Courses trong Cài đặt để xem bài tập.".into()),
                action("Mở Cài đặt", Msg::Settings),
            )
        } else if let Some(message) = &self.error {
            self.state_block(p, "check", "Chưa đồng bộ được", Some(message.clone()), None)
        } else if self.busy {
            self.skeleton(p)
        } else if searching {
            self.state_block(
                p,
                "search",
                "Không có bài phù hợp",
                Some(format!("Không tìm thấy “{}”", self.query)),
                action("Xoá tìm kiếm", Msg::Reset),
            )
        } else if let Some(day) = self.day {
            self.state_block(
                p,
                "clock",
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
                let color = if self.busy { p.muted } else { p.blue };
                p.btn(
                    label(format!("{action} {}", site.name), 14, color).font(BOLD),
                    msg.clone(),
                    p.next,
                )
                .on_press_maybe((!self.busy).then_some(msg))
                .into()
            })
    }
    fn assignment_sync(&self, p: Colors) -> El<'static> {
        let enabled = self.sites().iter().any(|s| !self.off.contains(s));
        let status = if self.preview {
            "Dữ liệu mẫu · 18:30".into()
        } else if let Some(site) = self.connecting {
            format!("Đang chờ bạn đăng nhập {} trên trình duyệt…", site.name)
        } else if self.busy {
            "Đang đồng bộ…".into()
        } else if self.ready() && !enabled {
            "Đã tắt đồng bộ".into()
        } else if let Some(time) = self.synced {
            self.updated(time)
        } else {
            "Chưa đồng bộ".into()
        };
        let reload = (!self.preview && !self.busy && enabled).then_some(Msg::Reload);
        self.sync_bar(p, status, reload, self.error.is_some())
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
        }
        container(sync).center_y(34).into()
    }
    fn sync_panel(&self, p: Colors) -> Column<'_, Msg> {
        let mut switches = Vec::new();
        if !self.preview && self.ready() {
            for &site in self.sites() {
                let n = SITES.iter().position(|s| *s == site).unwrap_or(0);
                let k = self.switches[n].interpolate(0., 1., self.frame);
                let on = !self.off.contains(&site);
                let knob = container(space())
                    .width(16)
                    .height(16)
                    .style(move |_| panel(mix(p.muted, p.paper, k), 8));
                let track = container(knob)
                    .width(36)
                    .height(20)
                    .padding(padding::left(2. + 16. * k).top(2))
                    .style(move |_| panel(mix(p.hover, p.blue, k), 10));
                let name = label(site.name, 14, p.ink);
                let content = row![name, gap(), track].spacing(8).align_y(Center);
                let msg = Msg::Sync(site, !on);
                let control = p
                    .btn(content, msg, CLEAR)
                    .padding([if self.height < 560. { 6 } else { 12 }, 14]);
                switches.push(control.width(Fill).into());
            }
        }
        let mut note = column![self.assignment_sync(p)].spacing(6);
        if !switches.is_empty() {
            note = note.push(p.settings_group(switches));
        }
        if SITES.into_iter().any(|site| self.waiting(site)) {
            note = note.push(Row::with_children(self.connect_buttons(p)).spacing(8));
        }
        note
    }
    fn settings(&self, c: Colors) -> Column<'_, Msg> {
        let short = self.height < 560.;
        let head = label("Cài đặt", if self.width < 850. { 22 } else { 28 }, c.ink).font(BOLD);
        let choice = |name: &'static str, value: &'static str, picker| {
            let content = row![
                label(name, 14, c.ink),
                label(value, 14, c.muted).width(Fill).align_x(iced::Right),
                icon("right", 16, c.muted)
            ]
            .spacing(10)
            .align_y(Center);
            c.btn(content, Msg::Pick(picker), CLEAR)
                .padding([if short { 7 } else { 13 }, 14])
                .width(Fill)
                .into()
        };
        let faculty = self.studies.faculty;
        let mut choices = vec![choice(
            "Khoa",
            faculty.map_or("Chọn khoa", |f| f.name),
            Picker::Faculty,
        )];
        if faculty.is_some() {
            choices.push(choice(
                "Ngành",
                self.studies.major.map_or(NO_MAJOR, |m| m.0),
                Picker::Major,
            ));
            choices.push(choice(
                "Chương trình",
                self.studies.program.map_or("Chọn chương trình", |p| p.name),
                Picker::Program,
            ));
        }
        let studies = column![
            label("Thông tin học tập", 16, c.ink).font(BOLD),
            c.settings_group(choices)
        ]
        .spacing(if short { 6 } else { 10 });
        let remove = row![
            icon("trash", 14, c.danger),
            label("Gỡ CourseFlow…", 14, c.danger)
        ]
        .spacing(8)
        .align_y(Center);
        let uninstall = c.btn(remove, Msg::Uninstall, CLEAR);
        column![
            head,
            self.error.as_deref().map(|message| self.notice(c, message)),
            studies,
            self.sync_panel(c),
            uninstall.padding([8, 10])
        ]
        .spacing(if !short {
            20
        } else if self.error.is_some() || SITES.into_iter().any(|site| self.waiting(site)) {
            5
        } else {
            10
        })
        .max_width(680)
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
            p.square("left", Msg::Close),
            label(title, if self.width < 850. { 22 } else { 28 }, p.ink).font(BOLD)
        ]
        .align_y(Center)
        .spacing(8);
        let grid = widget::Grid::with_children(cards)
            .columns(2)
            .spacing(8)
            .height(iced::Length::Shrink);
        column![head, grid].spacing(12)
    }
    fn layer<'a>(&self, content: El<'a>, t: f32) -> El<'a> {
        let content = container(content).max_width(520);
        let pad = if self.height < 560. { 12 } else { 32 };
        let body = quiet_scroll(container(opaque(content)).padding([pad, 24]).center_x(Fill));
        let shade = if self.dark {
            Color::from_rgb8(8, 9, 13)
        } else {
            Color::from_rgb8(214, 218, 228)
        };
        // Without a picture there is nothing to show through, so the veil is nearly solid.
        let veil = if self.frost.is_some() { 0.74 } else { 0.97 };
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
        let content = container(body)
            .center(Fill)
            .padding(padding::top((1. - t) * 32.));
        let layer = layer.push(veil).push(content);
        opaque(mouse_area(layer).on_press(Msg::Close))
    }
    fn uninstall_dialog<'a>(&self, p: Colors, state: &'a Uninstall) -> El<'a> {
        let mut view = column![].spacing(16);
        let bg = p.paper.scale_alpha(p.ink.a);
        match state {
            Uninstall::Confirm => {
                let mut card = column![
                    label("Các mục sau sẽ bị xoá khỏi máy này", 16, p.ink),
                    label("•  Ứng dụng và mục trong menu\n•  Tác vụ nhắc hạn\n•  Đăng nhập Courses\n•  Cài đặt và dữ liệu đã lưu", 16, p.ink)
                ].spacing(16);
                if self.preview {
                    card = card.push(label("Chế độ xem trước sẽ không xoá gì.", 14, p.muted));
                } else if self.connecting.is_some() {
                    card = card.push(label("Vui lòng chờ đăng nhập kết thúc.", 14, p.muted));
                }
                view = view
                    .push(p.heading(label("Gỡ CourseFlow?", 22, p.ink).font(BOLD)))
                    .push(p.body(card))
                    .push(
                        row![
                            gap(),
                            p.btn(label("Huỷ", 14, p.ink), Msg::Close, bg),
                            p.btn(
                                label("Gỡ CourseFlow", 14, p.danger).font(BOLD),
                                Msg::ConfirmUninstall,
                                bg
                            )
                            .on_press_maybe(
                                self.connecting.is_none().then_some(Msg::ConfirmUninstall)
                            )
                        ]
                        .spacing(12),
                    );
            }
            Uninstall::Running => view = view.push(p.body(label("Đang gỡ CourseFlow…", 16, p.ink))),
            Uninstall::Failed(errors) => {
                view = view
                    .push(p.heading(label("Chưa gỡ xong CourseFlow", 22, p.danger).font(BOLD)))
                    .push(
                        p.body(
                            container(quiet_scroll(label(errors.as_str(), 16, p.ink)))
                                .max_height((self.height - HEADER - 240.).max(120.)),
                        ),
                    )
                    .push(row![gap(), p.btn(label("Thoát", 14, p.ink), Msg::Exit, bg)]);
            }
        }
        view.into()
    }
    fn recent(&self, colors: Colors, t: f32) -> Column<'_, Msg> {
        let p = colors.fade(stage(t, 0, 250));
        let size = if self.width < 850. { 22 } else { 28 };
        let title = label("Thông báo gần đây", size, p.ink).font(BOLD);
        if self.notices.is_empty() {
            return column![
                container(title).center_y(48),
                space().height(20),
                self.state_block(
                    p,
                    "bell",
                    "Chưa có thông báo nào",
                    Some("Nhắc hạn và bài mới sẽ hiện ở đây".into()),
                    None
                )
            ]
            .width(Fill);
        }
        let mut list = column![container(title).center_y(48)].width(Fill);
        let mut last = None;
        for (n, (at, kind, body, _, _)) in self.notices.iter().enumerate() {
            let stamp = chrono::DateTime::from_timestamp(*at, 0).map(|t| t.with_timezone(&Local));
            let date = stamp.map(|t| t.date_naive());
            if let Some(day) = date.filter(|_| date != last) {
                let name = match (self.now.date() - day).num_days() {
                    0 => "Hôm nay".into(),
                    1 => "Hôm qua".into(),
                    _ => day.format("%d/%m/%Y").to_string(),
                };
                list = list
                    .push(space().height(20))
                    .push(
                        row![label(name, 16, p.ink).font(BOLD), line(p.line)]
                            .align_y(Center)
                            .spacing(12),
                    )
                    .push(space().height(6));
            }
            last = date;
            let time = stamp.map_or_else(String::new, |t| t.format("%H:%M").to_string());
            let s = stage(t, 80 + n.min(8) as u64 * 70, 300);
            let p = colors.fade(s);
            let (title, source) = body.split_once('\n').unwrap_or((body, ""));
            let mut entry = column![
                row![
                    label(kind, 12, p.muted).font(BOLD).width(Fill),
                    label(time, 12, p.muted)
                ]
                .spacing(8),
                label(title, 16, p.ink).font(BOLD)
            ]
            .spacing(5)
            .width(Fill);
            if !source.is_empty() {
                entry = entry.push(label(source, 14, p.muted));
            }
            let button = p
                .rounded_btn(entry, Msg::Read(n), CLEAR, 12)
                .width(Fill)
                .padding(12);
            list = list.push(glide(button, s));
        }
        list
    }
    fn timeline<'a>(&self, colors: Colors, rows: &[&'a Item], shown: usize, t: f32) -> El<'a> {
        let mut list = Column::new().width(Fill);
        for (idx, i) in rows.iter().take(shown).enumerate() {
            let p = colors.fade(stage(t, 160 + idx.min(8) as u64 * 55, 300));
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
                let header = if self.group == Group::Course {
                    row![
                        label(&i.course, 16, p.ink).font(BOLD).width(Fill),
                        label(format!("{count} bài"), 12, p.muted)
                    ]
                } else {
                    row![
                        label(day_name(day, self.now.date()), 16, p.ink).font(BOLD),
                        label(format!("{date} · {count} bài"), 12, p.muted),
                        line(p.line)
                    ]
                };
                list = list
                    .push(header.spacing(12).align_y(Center))
                    .push(space().height(12))
            }
            let mut subtitle = match (self.preview, self.group == Group::Course) {
                (true, true) => String::new(),
                (true, false) => i.course.clone(),
                (false, true) => i.site.name.to_owned(),
                (false, false) => format!("{} · {}", i.site.name, i.course),
            };
            if !matches!(i.status, Status::Open | Status::Submitted) {
                if !subtitle.is_empty() {
                    subtitle.push_str("  ·  ");
                }
                subtitle.push_str(i.status.label().1)
            }
            let row = self.timeline_row(
                p,
                TimelineRow {
                    at: i.due,
                    title: &i.title,
                    subtitle,
                    remain: remaining(i, self.now),
                    action: Msg::Detail(i.key()),
                    active: idx == 0,
                    prev,
                    next,
                },
            );
            let shown = if self.fresh.contains(&i.site) {
                self.arriving.interpolate(0., 1., self.frame)
            } else {
                stage(t, 160 + idx.min(8) as u64 * 55, 300)
            };
            list = list.push(glide(row, shown))
        }
        list.into()
    }
    fn rail(p: Colors, active: bool, prev: bool, next: bool) -> El<'static> {
        let c = if active { p.blue } else { p.rule };
        let axis = |visible| {
            container(space()).width(1).height(Fill).style(move |_| {
                panel(
                    if visible {
                        p.rule.scale_alpha(0.55)
                    } else {
                        CLEAR
                    },
                    0,
                )
            })
        };
        let dot = container(space()).width(12).height(12).style(move |_| {
            panel(if active { c } else { p.paper }, 6).border(border::rounded(6).color(c).width(2))
        });
        column![axis(prev), dot, axis(next)]
            .width(12)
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
                .style(move |_| panel(p.hover, 4))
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
                row![time, Self::rail(p, false, i > 0, i < 2), info]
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
            at,
            title,
            subtitle,
            remain,
            action,
            active,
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
        let rail = Self::rail(p, active, prev, next);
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
            Some(
                container(label(remain, 14, if active { p.blue } else { p.muted }))
                    .padding([4, 8])
                    .style(move |_| panel(if active { p.tint } else { CLEAR }, 8)),
            )
        };
        let time = label(
            at.format("%H:%M").to_string(),
            16,
            if active { p.blue } else { p.ink },
        );
        let time_width = if exam {
            48
        } else if self.group == Group::Course {
            80
        } else {
            52
        };
        let inset = if narrow { 4 } else { 12 };
        let spacing = if narrow { 8 } else { 16 };
        let when: El<'a> = if exam || self.group == Group::Course {
            column![label(date.to_string(), 12, p.muted), time]
                .width(time_width)
                .align_x(iced::Right)
                .spacing(4)
                .into()
        } else {
            time.width(time_width).align_x(iced::Right).into()
        };
        let mut content = row![
            when,
            rail,
            container(info).padding([if narrow { 10 } else { 16 }, 0])
        ]
        .spacing(spacing)
        .align_y(Center)
        .height(iced::Length::Shrink);
        if let Some(meta) = meta {
            content = content.push(meta);
        }
        if exam {
            let chevron: El<'static> = icon("right", 16, p.muted).into();
            content = content.push(chevron);
        }
        let entry = p
            .rounded_btn(content, action, bg, 12)
            .width(Fill)
            .padding([0, inset]);
        if !next {
            return entry.into();
        }
        // Continue the timeline across the gap between hover backgrounds.
        let connector = container(space())
            .width(1)
            .height(4)
            .style(move |_| panel(p.rule.scale_alpha(0.55), 0));
        column![
            entry,
            container(container(connector).center_x(12))
                .padding(padding::left(u32::from(inset) + time_width + spacing))
        ]
        .into()
    }
    fn week_mode(&self) -> bool {
        self.width < 940. && !self.show_month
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
        let cell_height = if narrow { 32 } else { 40 };
        let mut grid = Column::new().width(Fill);
        if !weekly {
            let header = row![
                label(format!("Tháng {}, {}", m.month(), m.year()), 16, p.ink).font(BOLD),
                gap(),
                narrow.then(|| p.btn(label("Xem tuần", 14, p.blue), Msg::ToggleMonth, CLEAR)),
                p.tip(p.square("left", Msg::Shift(-1)), "Tháng trước"),
                p.tip(p.square("right", Msg::Shift(1)), "Tháng sau")
            ]
            .align_y(Center);
            grid = grid.push(header).push(space().height(6));
        }
        let mut names = Row::new();
        for s in ["T2", "T3", "T4", "T5", "T6", "T7", "CN"] {
            names = names.push(
                container(label(s, 12, p.muted))
                    .center_x(Fill)
                    .center_y(if weekly { 18 } else { 32 }),
            );
        }
        grid = grid.push(names);
        let offset = if weekly {
            0
        } else {
            m.weekday().num_days_from_monday()
        };
        let mut index = 0;
        let marker = |width, color| {
            container(space())
                .width(width)
                .height(4)
                .style(move |_| panel(color, 2))
        };
        let mut has_exam = false;
        let mut day = m;
        while day.month() == m.month() {
            let mut week = Row::new().width(Fill);
            for _ in 0..7 {
                if index < offset || (!weekly && day.month() != m.month()) {
                    week = week.push(gap());
                    index += 1;
                    continue;
                }
                let events: Vec<_> = items.iter().filter(|i| i.due.date() == day).collect();
                let today = day == self.now.date();
                let selected = self.day == Some(day);
                let exam = upcoming.iter().any(|at| at.date() == day);
                let empty = events.is_empty() && !exam;
                let color = if today {
                    p.paper
                } else if empty {
                    p.muted
                } else {
                    p.ink
                };
                let num = label(day.day().to_string(), 14, color).font(if empty && !today {
                    FONT
                } else {
                    BOLD
                });
                let content: El = {
                    let mut dots = Row::new().spacing(4).height(4);
                    if exam {
                        has_exam = true;
                        dots = dots.push(marker(8, if today { p.paper } else { p.ink }));
                    }
                    for _ in events.iter().take(if exam { 2 } else { 3 }) {
                        dots = dots.push(marker(4, if today { p.paper } else { p.blue }));
                    }
                    // The dots lie over the circle's foot, so the number stays in the middle.
                    let size = cell_height - 4;
                    let circle = container(stack![
                        // Digits sit a little high in their line box.
                        container(num).center(Fill).padding(padding::top(2)),
                        container(dots)
                            .center_x(Fill)
                            .align_bottom(Fill)
                            .padding(padding::bottom(if narrow { 2 } else { 4 })),
                    ])
                    .width(size)
                    .height(size)
                    .style(move |_| {
                        panel(
                            if today {
                                p.blue
                            } else if selected {
                                p.hover
                            } else {
                                CLEAR
                            },
                            size / 2,
                        )
                    });
                    container(circle)
                        .center_x(Fill)
                        .center_y(cell_height)
                        .into()
                };
                let cell = button(content)
                    .width(Fill)
                    .padding(0)
                    .on_press(Msg::Day(day))
                    .style(move |_, s| {
                        let bg = if s == button::Status::Hovered {
                            p.hover
                        } else {
                            CLEAR
                        };
                        button::Style {
                            background: Some(bg.into()),
                            border: if selected {
                                border::rounded(cell_height / 2).color(p.blue).width(1)
                            } else {
                                border::rounded(cell_height / 2)
                            },
                            ..Default::default()
                        }
                    });
                week = week.push(cell);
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
                    format!("{} / {}", month, self.calendar_date.year())
                } else {
                    month
                };
                let toggle = column![
                    label(month, 14, p.ink).font(BOLD),
                    label("Mở lịch tháng", 12, p.blue)
                ]
                .spacing(2);
                let strip = row![
                    p.btn(toggle, Msg::ToggleMonth, CLEAR),
                    p.tip(p.square("left", Msg::Shift(-1)), "Tuần trước"),
                    grid,
                    p.tip(p.square("right", Msg::Shift(1)), "Tuần sau")
                ]
                .align_y(Center)
                .width(Fill);
                grid = column![strip];
                break;
            }
        }
        if has_exam {
            let legend = row![
                marker(4, p.blue),
                label("Deadline", 12, p.muted),
                space().width(8),
                marker(8, p.ink),
                label("Ca thi", 12, p.muted)
            ]
            .spacing(6)
            .align_y(Center);
            grid = grid.push(container(legend).padding(padding::top(8)).center_x(Fill));
        }
        grid.into()
    }
    fn reader<'a>(&self, p: Colors, notice: &'a Notice) -> El<'a> {
        let (_, kind, body, link, content) = notice;
        let (title, source) = body.split_once('\n').unwrap_or((body, ""));
        let text = if content.is_empty() {
            "Không có nội dung."
        } else {
            content
        };
        let header = p.heading(
            column![label(kind, 14, p.muted), label(title, 22, p.ink).font(BOLD)].spacing(4),
        );
        let body = column![
            label(source, 14, p.muted),
            line(p.line),
            container(quiet_scroll(label(text, 16, p.ink)))
                .max_height((self.height - 328.).max(120.)),
        ]
        .spacing(16);
        self.article(p, header, p.body(body), link)
    }
    fn article<'a>(&self, p: Colors, header: El<'a>, body: El<'a>, link: &str) -> El<'a> {
        let mut view = column![header, body].spacing(16);
        if !link.is_empty() {
            view = view.push(
                p.btn(
                    label("Mở trên Courses", 14, p.blue).width(Fill).center(),
                    Msg::Open(link.to_owned()),
                    p.next,
                )
                .width(Fill),
            );
        }
        view.into()
    }
    fn dialog<'a>(&self, p: Colors, i: &'a Item, idx: usize) -> El<'a> {
        let (symbol, state) = i.status.label();
        let course = row![
            icon(course_icon(idx), 16, p.muted),
            label(&i.course, 14, p.muted)
        ]
        .spacing(8)
        .align_y(Center);
        let header = p.heading(column![course, label(&i.title, 22, p.ink).font(BOLD)].spacing(4));
        let mut body = column![
            row![
                column![
                    label(
                        format!("Hạn nộp · {}", day_name(i.due.date(), self.now.date())),
                        14,
                        p.muted
                    ),
                    label(i.due.format("%H:%M · %d/%m/%Y").to_string(), 16, p.ink).font(BOLD)
                ]
                .extend(night_note(i.due).map(|note| label(note, 14, p.muted).into()))
                .spacing(8),
                gap(),
                label(remaining(i, self.now), 14, p.blue)
            ]
            .align_y(Center),
            line(p.line),
            row![
                icon(symbol, 18, p.muted),
                label(state, 14, p.ink),
                gap(),
                label(
                    if self.preview {
                        "Dữ liệu mẫu"
                    } else {
                        i.site.name
                    },
                    12,
                    p.muted
                )
            ]
            .align_y(Center)
            .spacing(8),
            line(p.line),
        ]
        .spacing(16);
        // Above the description, which can be long enough to hide them.
        if !i.links.is_empty() {
            body = body.push(label("Tệp và liên kết", 14, p.muted).font(BOLD));
            for (name, url) in &i.links {
                // Others write these names, so say where each one really goes.
                let host = reqwest::Url::parse(url)
                    .ok()
                    .and_then(|u| u.host_str().map(String::from))
                    .unwrap_or_default();
                let link = column![label(name, 14, p.blue), label(host, 12, p.muted)].spacing(4);
                body = body.push(p.btn(link, Msg::Open(url.clone()), p.next).width(Fill));
            }
        }
        let text = if i.description.is_empty() {
            "Không có mô tả."
        } else {
            &i.description
        };
        body = body.push(label(text, 16, p.ink));
        let body = container(quiet_scroll(body)).max_height((self.height - 240.).clamp(120., 440.));
        self.article(p, header, p.body(body), &i.page)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn many_items() -> App {
        let (mut app, _) = App::new(true);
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
    fn page_shortcuts() {
        use keyboard::Modifiers;
        let ctrl = Modifiers::CTRL;
        assert!(matches!(
            shortcut("1", ctrl),
            Some(Msg::SectionShortcut(ASSIGNMENTS))
        ));
        assert!(matches!(
            shortcut("2", ctrl),
            Some(Msg::SectionShortcut(EXAMS))
        ));
        assert!(matches!(shortcut(",", ctrl), Some(Msg::Settings)));
        assert!(shortcut("1", Modifiers::empty()).is_none());
        assert!(shortcut("2", ctrl | Modifiers::SHIFT).is_none());
        assert!(shortcut("3", ctrl).is_none());
        let mut app = many_items();
        app.detail = Some(app.items[0].key());
        let _ = app.update(shortcut("2", ctrl).unwrap());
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
        let _ = app.update(shortcut("2", ctrl).unwrap());
        assert_eq!(app.section, EXAMS);
        assert!(app.picker.is_none());
        assert_eq!(app.page, Page::Agenda);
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
                .all(|i| i.status != Status::Submitted)
        );
        for step in [1, 1, -1] {
            let _ = app.update(Msg::MoveSuggestion(step));
        }
        let _ = app.update(Msg::ChooseSuggestion);
        assert_eq!(app.detail, Some(app.items[2].key()));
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
            Ok(Some(app.items.clone())),
            Ok(Some(vec![other])),
            Ok(None),
        ])));
        assert_eq!(app.fresh, [SITES[1]]);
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
    fn preview_detail_opens_without_a_screenshot() {
        let mut app = many_items();
        let id = app.items[0].key();
        let _ = app.update(Msg::Detail(id));
        assert_eq!(app.detail, Some(id));
        assert!(app.frost.is_none());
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
        assert!(app.uninstall.is_none());
        assert_eq!(app.page, Page::Settings);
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
            Ok(Some(vec![item.clone()])),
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
        for faculty in FACULTIES {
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
            program: Some(crate::CLC),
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
    fn same_id_on_both_sites_has_independent_status() {
        let mut app = many_items();
        let mut fit = app.items[0].clone();
        fit.due = Local::now().naive_local() + chrono::Duration::days(2);
        let other = Item {
            site: SITES[1],
            ..fit.clone()
        };
        let _ = app.update(Msg::Loaded(Ok([
            Ok(Some(vec![fit.clone()])),
            Ok(Some(vec![other.clone()])),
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
            Ok(Some(vec![other.clone()])),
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
        let _ = app.update(Msg::Scroll(first, 0.));
        let _ = app.update(Msg::Group(Group::Course));
        assert!(app.items.iter().all(|i| app.loaded(i)));
        let _ = app.update(Msg::Group(Group::Date));
        assert_eq!(app.through, Some(first));
        assert!(!app.loaded(app.items.last().unwrap()));
        let _ = app.update(Msg::Scroll(first, 0.));
        assert_eq!(app.through.unwrap().1, 32);
    }

    #[test]
    fn cursor_breaks_deadline_ties_and_ignores_duplicate_scrolls() {
        let mut app = many_items();
        let first = app.through.unwrap();
        assert_eq!(first.1, 16);
        let _ = app.update(Msg::Scroll(first, 301.));
        assert_eq!(app.through, Some(first));
        for _ in 0..3 {
            let _ = app.update(Msg::Scroll(first, 150.));
        }
        assert_eq!(app.through.unwrap().1, 32);
        let _ = app.update(Msg::Scroll(app.through.unwrap(), 0.));
        assert_eq!(app.through.unwrap().1, 39);
        let _ = app.update(Msg::Search("lab 39".into()));
        assert_eq!(app.through.unwrap().1, 39);
        let _ = app.update(Msg::Search(String::new()));
        assert_eq!(app.through, Some(first));
        assert!(!app.loaded(app.items.last().unwrap()));
    }
    #[test]
    fn submitted_cursor_is_replaced_without_skipping_the_next_row() {
        let mut app = many_items();
        let _ = app.update(Msg::Checked(SITES[0], Ok(vec![(16, Status::Submitted)])));
        assert_eq!(app.through.unwrap().1, 17);
        let _ = app.update(Msg::Scroll(app.through.unwrap(), 50.));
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
    fn expiration_closes_details_and_removes_drafts() {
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
        assert_eq!(app.detail, None);
        assert!(!app.items.iter().any(|i| app.matches(i, "truy van sql")));
        assert_eq!(app.items.len(), 7);
    }
    #[test]
    fn entrance_stages() {
        assert_eq!((stage(0., 100, 200), stage(1., 600, 300)), (0., 1.));
    }
    #[test]
    fn transitions_finish() {
        let (mut app, _) = App::new(true);
        let _ = app.update(Msg::Inbox);
        assert!(app.enter.is_animating(app.frame));
        let _ = app.update(Msg::Frame(app.frame + Duration::from_secs(1)));
        assert!(!app.enter.is_animating(app.frame));
        assert_eq!(app.enter.interpolate(0., 1., app.frame), 1.);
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
}
