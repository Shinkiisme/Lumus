// A separate, local-only application. Never construct App or subscribe to its workers here.
use super::*;
use iced::{Point, mouse};
use std::{path::PathBuf, process::Command, time::SystemTime};

#[path = "week/calendar.rs"]
mod calendar;
#[path = "week/login.rs"]
pub(crate) mod login;
#[path = "week/view.rs"]
mod view;
pub(crate) use calendar::Target;
use calendar::Week;

const WIDTH: u32 = 484;
const HEIGHT: u32 = 222;
// The row of a name and the row of a date, when adding a deadline.
const EDITOR: u32 = 92;
#[cfg(target_os = "linux")]
const ID: &str = "io.lumus.Week";
const ERROR: &str = "Không mở được lịch trên màn hình nền.";

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
struct Placement {
    hidden: bool,
    x: i32,
    y: i32,
}
impl Placement {
    fn read() -> Self {
        read_optional(platform::config_dir().join("week.json"))
            .unwrap_or(Some(Self {
                hidden: true,
                x: 48,
                y: 64,
            }))
            .unwrap_or(Self {
                hidden: false,
                x: 48,
                y: 64,
            })
    }
    fn size(self, editor: bool) -> (u32, u32) {
        if self.hidden {
            (190, 96)
        } else {
            (WIDTH, HEIGHT + if editor { EDITOR } else { 0 })
        }
    }
    fn save(self) -> Result<()> {
        reminders::save(
            &platform::config_dir().join("week.json"),
            &serde_json::to_vec(&self).map_err(|_| ERROR)?,
        )
    }
    #[cfg(target_os = "linux")]
    fn margin(self) -> (i32, i32, i32, i32) {
        (self.y.max(0), 0, 0, self.x.max(0))
    }
}

#[cfg(target_os = "linux")]
fn layer_available() -> bool {
    use wayland_client::{
        Connection, Dispatch, QueueHandle,
        protocol::wl_registry::{self, WlRegistry},
    };
    struct Probe(bool);
    impl Dispatch<WlRegistry, ()> for Probe {
        fn event(
            state: &mut Self,
            _: &WlRegistry,
            event: wl_registry::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            if let wl_registry::Event::Global {
                interface, version, ..
            } = event
                && interface == "zwlr_layer_shell_v1"
                && version >= 4
            {
                state.0 = true;
            }
        }
    }
    let Ok(conn) = Connection::connect_to_env() else {
        return false;
    };
    let mut queue = conn.new_event_queue::<Probe>();
    let _registry = conn.display().get_registry(&queue.handle(), ());
    let mut probe = Probe(false);
    queue.roundtrip(&mut probe).is_ok() && probe.0
}

// The widget draws its own round corners; Windows cuts them itself.
const ROUND: bool = cfg!(target_os = "linux");

pub(crate) fn run(login: bool) -> Result<()> {
    #[cfg(target_os = "linux")]
    platform::ensure_private_dirs();
    for dir in [platform::config_dir(), platform::data_dir()] {
        fs::create_dir_all(dir).map_err(|_| ERROR)?;
    }
    // Capture before acquiring the lock so an immediate switch-off during boot is seen.
    let stop_stamp = modified(&login::stop_path());
    let lock = fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(platform::data_dir().join("widget.lock"))
        .map_err(|_| ERROR)?;
    if lock.try_lock().is_err() || (login && !login::enabled()) {
        return Ok(());
    }
    let place = Placement::read();
    let (width, height) = place.size(false);
    let fonts = [
        &include_bytes!("../assets/LumusSans-Regular.ttf")[..],
        &include_bytes!("../assets/LumusSans-Medium.ttf")[..],
        &include_bytes!("../assets/LumusSans-SemiBold.ttf")[..],
    ];
    #[cfg(target_os = "linux")]
    if layer_available() {
        use iced_layershell::{
            reexport::{Anchor, KeyboardInteractivity, Layer},
            settings::LayerShellSettings,
        };
        return iced_layershell::application(
            move || Desktop::new(place, true, stop_stamp),
            ID,
            Desktop::update,
            Desktop::view,
        )
        .layer_settings(LayerShellSettings {
            anchor: Anchor::Top | Anchor::Left,
            layer: Layer::Bottom,
            exclusive_zone: 0,
            size: Some((width, height)),
            margin: place.margin(),
            keyboard_interactivity: KeyboardInteractivity::None,
            ..Default::default()
        })
        .font(fonts[0])
        .font(fonts[1])
        .font(fonts[2])
        .default_font(FONT)
        .theme(Desktop::theme)
        .style(Desktop::style)
        .subscription(Desktop::subscription)
        .run()
        .map_err(|_| ERROR);
    }
    iced::application(
        move || Desktop::new(place, false, stop_stamp),
        Desktop::update,
        Desktop::view,
    )
    .title("Lumus · Lịch tuần")
    .window(window::Settings {
        size: Size::new(width as f32, height as f32),
        decorations: false,
        resizable: false,
        transparent: ROUND,
        position: window::Position::Specific(Point::new(place.x as f32, place.y as f32)),
        level: window::Level::AlwaysOnBottom,
        #[cfg(target_os = "linux")]
        platform_specific: window::settings::PlatformSpecific {
            application_id: ID.into(),
            ..Default::default()
        },
        #[cfg(windows)]
        platform_specific: window::settings::PlatformSpecific {
            skip_taskbar: true,
            ..Default::default()
        },
        ..Default::default()
    })
    .font(fonts[0])
    .font(fonts[1])
    .font(fonts[2])
    .default_font(FONT)
    .theme(Desktop::theme)
    .style(Desktop::style)
    .subscription(Desktop::subscription)
    .run()
    .map_err(|_| ERROR)
}

struct Draft {
    name: String,
    date: String,
    time: String,
    month: Option<NaiveDate>,
}
impl Draft {
    fn selected(&self) -> Option<NaiveDate> {
        date_input::selected(&self.date, exams::DATE)
    }

    fn track_month(&mut self, today: NaiveDate) {
        self.month = Some(date_input::picker_month(self.selected(), today));
    }
}
struct Desktop {
    place: Placement,
    layer: bool,
    stop_stamp: Option<SystemTime>,
    now: NaiveDateTime,
    /// The week after this one, once nothing is left in this one.
    ahead: bool,
    /// Whether the pointer is over the card.
    over: bool,
    studies: Studies,
    week: Option<Week>,
    draft: Option<Draft>,
    error: Option<&'static str>,
    colors: Colors,
    pointer: Point,
    drag: Option<Point>,
    dirty: bool,
}

mod actions {
    use super::{Point, Target};
    #[cfg_attr(target_os = "linux", iced_layershell::to_layer_message)]
    #[derive(Debug, Clone)]
    pub(super) enum Action {
        #[cfg(windows)]
        Opened(iced::window::Id),
        Reload,
        Quit,
        Over(bool),
        Eye,
        HoverAdd(bool),
        Add,
        Calendar(Option<chrono::NaiveDate>),
        Pick(chrono::NaiveDate),
        Escape,
        Cancel,
        Save,
        Name(String),
        Date(String),
        Time(String),
        Open(Option<Target>),
        Move(Point),
        Drag,
        Drop,
        Position(Point),
        Persist,
        Tab(bool),
    }
}
use actions::Action;

#[cfg(target_os = "linux")]
fn keyboard_mode(enabled: bool) -> Task<Action> {
    use iced_layershell::reexport::KeyboardInteractivity;
    Task::done(Action::KeyboardInteractivityChange(if enabled {
        KeyboardInteractivity::OnDemand
    } else {
        KeyboardInteractivity::None
    }))
}

fn modified(path: &PathBuf) -> Option<SystemTime> {
    fs::metadata(path).and_then(|m| m.modified()).ok()
}

#[cfg(unix)]
fn executable_id(path: &std::path::Path) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    let meta = fs::metadata(path).ok()?;
    (meta.is_file() && meta.mode() & 0o111 != 0).then(|| (meta.dev(), meta.ino()))
}

// shortcut: a metadata sweep also catches atomic replacements and resume on all three platforms.
// Switch to native directory watches if profiling shows significant idle wakeup cost.
fn changes(initial: &Option<SystemTime>) -> impl iced::futures::Stream<Item = Action> + use<> {
    let (mut tx, rx) = iced::futures::channel::mpsc::channel(4);
    let config = platform::config_dir();
    let data = platform::data_dir();
    let paths: Vec<_> = [
        "faculty",
        "major",
        "program",
        "off",
        "theme",
        "exam-choices.json",
    ]
    .map(|p| config.join(p))
    .into_iter()
    .chain(
        [
            "portal.json",
            "portal-apcs.json",
            "portal-tcta.json",
            "lesson-changes.json",
            "ended.json",
            "exams.json",
            "marks.json",
            "completed.json",
            reminders::SAVED_ITEMS,
            "classroom.json",
            "personal.json",
        ]
        .map(|p| data.join(p)),
    )
    .collect();
    let stop = login::stop_path();
    let original = *initial;
    // Remember the original pathname before Linux starts reporting it as deleted.
    #[cfg(unix)]
    let binary = std::env::current_exe()
        .ok()
        .and_then(|path| executable_id(&path).map(|id| (path, id)));
    std::thread::spawn(move || {
        let snapshot = || paths.iter().map(modified).collect::<Vec<_>>();
        let mut stamps = snapshot();
        let mut last = Local::now().naive_local();
        loop {
            std::thread::sleep(Duration::from_secs(1));
            if tx.is_closed() {
                break;
            }
            if modified(&stop) != original || !data.is_dir() {
                let _ = tx.try_send(Action::Quit);
                break;
            }
            #[cfg(unix)]
            if let Some((path, old)) = &binary
                && executable_id(path).is_some_and(|id| id != *old)
            {
                use std::os::unix::process::CommandExt;
                // exec keeps the desktop session and releases the close-on-exec lock.
                // If an installer is still writing the file, retry on the next sweep.
                let _ = Command::new(path).args(std::env::args_os().skip(1)).exec();
            }
            let now = Local::now().naive_local();
            let next = snapshot();
            if (next != stamps || now.date() != last.date() || (now - last).num_seconds().abs() > 3)
                && tx.try_send(Action::Reload).is_ok()
            {
                stamps = next;
            }
            last = now;
        }
    });
    rx
}

impl Desktop {
    fn new(place: Placement, layer: bool, stop_stamp: Option<SystemTime>) -> Self {
        let mut state = Self {
            place,
            layer,
            stop_stamp,
            now: Local::now().naive_local(),
            ahead: false,
            over: false,
            studies: Studies::saved(),
            week: None,
            draft: None,
            error: None,
            colors: LIGHT,
            pointer: Point::ORIGIN,
            drag: None,
            dirty: false,
        };
        state.reload();
        state
    }
    fn start(&self) -> NaiveDate {
        self.now.date().week(chrono::Weekday::Mon).first_day()
            + chrono::Duration::weeks(self.ahead.into())
    }
    fn reload(&mut self) {
        self.now = Local::now().naive_local();
        let studies = Studies::saved();
        if studies != self.studies {
            self.draft = None;
            self.studies = studies;
        }
        self.colors = if theme_is_dark(fs::read_to_string(theme_path()).ok().as_deref()) {
            DARK
        } else {
            LIGHT
        };
        self.week = if self.place.hidden {
            None
        } else {
            self.ahead = false;
            let week = Week::read(self.now, self.start(), self.studies).ok();
            self.ahead = week.as_ref().is_some_and(|w| w.over);
            if self.ahead {
                Week::read(self.now, self.start(), self.studies).ok()
            } else {
                week
            }
        };
    }
    fn theme(&self) -> Theme {
        if self.colors.dark() {
            Theme::Dark
        } else {
            Theme::Light
        }
    }
    fn style(&self, _: &Theme) -> iced::theme::Style {
        iced::theme::Style {
            background_color: if ROUND { CLEAR } else { self.colors.paper },
            text_color: self.colors.ink,
        }
    }
    fn subscription(&self) -> Subscription<Action> {
        let mut subs = vec![
            Subscription::run_with(self.stop_stamp, changes),
            event::listen_with(|e, _, _| match e {
                iced::Event::Window(window::Event::Moved(p)) => Some(Action::Position(p)),
                iced::Event::Window(window::Event::Unfocused) => Some(Action::Calendar(None)),
                iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                    Some(Action::Drop)
                }
                iced::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) => {
                    match key.as_ref() {
                        keyboard::Key::Named(keyboard::key::Named::Escape) => Some(Action::Escape),
                        keyboard::Key::Named(keyboard::key::Named::Tab) => {
                            Some(Action::Tab(modifiers.shift()))
                        }
                        _ => None,
                    }
                }
                _ => None,
            }),
        ];
        #[cfg(windows)]
        subs.push(window::open_events().map(Action::Opened));
        if self.dirty {
            subs.push(iced::time::every(Duration::from_millis(300)).map(|_| Action::Persist));
        }
        if let Some(week) = &self.week {
            let due = week.due.as_ref().map(|i| i.due);
            let minute = self.now.with_second(0).unwrap().with_nanosecond(0).unwrap()
                + chrono::Duration::minutes(1);
            if let Some(at) = due
                .into_iter()
                .chain(week.countdown.then_some(minute))
                .min()
            {
                let wait = (at - self.now)
                    .to_std()
                    .unwrap_or_default()
                    .max(Duration::from_millis(100));
                subs.push(iced::time::every(wait).map(|_| Action::Reload));
            }
        }
        Subscription::batch(subs)
    }
    fn update(&mut self, msg: Action) -> Task<Action> {
        let before = self.place.size(self.draft.is_some());
        match msg {
            #[cfg(windows)]
            Action::Opened(id) => return window::run(id, platform::round_week).discard(),
            Action::Quit => return iced::exit(),
            Action::Over(over) => self.over = over,
            Action::Reload => self.reload(),
            Action::Eye => {
                self.place.hidden = !self.place.hidden;
                self.draft = None;
                self.error = self.place.save().err();
                self.reload();
            }
            Action::HoverAdd(over) => {
                // On-demand focus is decided on pointer press, before the button fires.
                #[cfg(target_os = "linux")]
                if self.layer && self.draft.is_none() {
                    return keyboard_mode(over);
                }
                #[cfg(not(target_os = "linux"))]
                let _ = over;
            }
            Action::Add => {
                self.error = None;
                self.draft = Some(Draft {
                    name: String::new(),
                    date: Local::now().format("%d/%m/%Y").to_string(),
                    time: "23:59".into(),
                    month: None,
                });
            }
            Action::Calendar(month) => {
                if let Some(d) = &mut self.draft {
                    d.month = month;
                    if month.is_some() {
                        return widget::operation::focus("week-date");
                    }
                }
            }
            Action::Pick(day) => {
                if let Some(d) = &mut self.draft {
                    d.date = date_input::with_day(&d.date, exams::DATE, day);
                    d.month = None;
                    return widget::operation::focus("week-time");
                }
            }
            Action::Escape if self.draft.as_ref().is_some_and(|d| d.month.is_some()) => {
                return self.update(Action::Calendar(None));
            }
            Action::Escape | Action::Cancel => {
                self.error = None;
                self.draft = None;
            }
            Action::Name(s) => {
                if let Some(d) = &mut self.draft {
                    d.name = s
                }
            }
            Action::Date(s) => {
                if let Some(d) = &mut self.draft {
                    d.date = s;
                    if d.month.is_some() {
                        d.track_month(self.now.date());
                    }
                }
            }
            Action::Time(s) => {
                if let Some(d) = &mut self.draft {
                    d.time = s
                }
            }
            Action::Save => {
                if let Some(d) = &self.draft {
                    self.error =
                        personal::append(&d.name, &format!("{} {}", d.time, d.date), self.studies)
                            .err();
                    if self.error.is_none() {
                        self.draft = None;
                        self.reload();
                    }
                }
            }
            Action::Tab(back) => {
                return if back {
                    widget::operation::focus_previous()
                } else {
                    widget::operation::focus_next()
                };
            }
            Action::Open(target) => {
                if let Ok(exe) = std::env::current_exe() {
                    let mut cmd = Command::new(exe);
                    if let Some(t) = target {
                        cmd.args(["--week", &t.link()]);
                    }
                    // Reap the short-lived forwarder even if the main window is already open.
                    std::thread::spawn(move || {
                        let _ = cmd.status();
                    });
                }
            }
            Action::Drag => {
                if !self.layer {
                    return window::latest().and_then(window::drag);
                }
                self.drag = Some(self.pointer);
            }
            Action::Move(p) => {
                self.pointer = p;
                #[cfg(target_os = "linux")]
                if let Some(start) = self.drag {
                    self.place.x = (self.place.x + (p.x - start.x).round() as i32).max(0);
                    self.place.y = (self.place.y + (p.y - start.y).round() as i32).max(0);
                    self.dirty = true;
                    return Task::done(Action::MarginChange(self.place.margin()));
                }
            }
            Action::Position(p) => {
                self.place.x = p.x.round() as i32;
                self.place.y = p.y.round() as i32;
                self.dirty = true;
            }
            Action::Drop => self.drag = None,
            Action::Persist => {
                self.dirty = false;
                let _ = self.place.save();
            }
            #[cfg(target_os = "linux")]
            _ => {}
        }
        let (width, height) = self.place.size(self.draft.is_some());
        if before != (width, height) {
            let opened = self.draft.is_some();

            let focus = if opened {
                widget::operation::focus("week-name")
            } else {
                Task::none()
            };
            #[cfg(target_os = "linux")]
            if self.layer {
                return Task::batch([
                    Task::done(Action::SizeChange((width, height))),
                    keyboard_mode(opened),
                    focus,
                ]);
            }
            return Task::batch([
                window::latest()
                    .and_then(move |id| window::resize(id, Size::new(width as f32, height as f32))),
                focus,
            ]);
        }
        Task::none()
    }
}

#[cfg(all(test, unix))]
#[test]
fn only_an_executable_replacement_changes_identity() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("lumus-upgrade-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let program = dir.join("lumus");
    let staging = dir.join("staged");
    fs::write(&program, b"old").unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).unwrap();
    let id = executable_id(&program).unwrap();
    fs::write(&staging, b"new").unwrap();
    assert_eq!(executable_id(&staging), None);
    assert_eq!(executable_id(&program), Some(id));
    fs::set_permissions(&staging, fs::Permissions::from_mode(0o700)).unwrap();
    fs::rename(&staging, &program).unwrap();
    assert_ne!(executable_id(&program).unwrap(), id);
}

#[cfg(test)]
#[test]
fn the_picker_tracks_typed_dates_and_dismisses_before_the_draft() {
    let place = Placement {
        hidden: false,
        x: 0,
        y: 0,
    };
    let mut desktop = Desktop::new(place, false, None);
    let _ = desktop.update(Action::Add);
    let _ = desktop.update(Action::Name("Ôn thi".into()));
    let _ = desktop.update(Action::Calendar(Some(first(desktop.now.date()))));
    let _ = desktop.update(Action::Date("08/05/2027".into()));
    let day = NaiveDate::from_ymd_opt(2027, 5, 20).unwrap();
    assert_eq!(desktop.draft.as_ref().unwrap().month, Some(first(day)));
    let _ = desktop.update(Action::Escape);
    assert!(desktop.draft.as_ref().unwrap().month.is_none());
    let _ = desktop.update(Action::Calendar(Some(first(day))));
    let _ = desktop.update(Action::Pick(day));
    let draft = desktop.draft.as_ref().unwrap();
    assert!(draft.month.is_none());
    assert_eq!(draft.name, "Ôn thi");
    assert_eq!(draft.time, "23:59");
    assert_eq!(draft.date, "20/05/2027");
    let _ = desktop.update(Action::Escape);
    assert!(desktop.draft.is_none());
}
