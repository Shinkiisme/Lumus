use crate::{
    Result,
    agenda::{self, Cursor, Item, Status, normalize},
    icons::icon,
    preview,
    reminders::{self, Notice},
};
use chrono::{Datelike, Local, Months, NaiveDate, NaiveDateTime};
use iced::{
    Alignment::Center,
    Animation, Color, Element, Fill, Font, Size, Subscription, Task, Theme,
    animation::Easing,
    border, color, event, font, keyboard,
    widget::{
        self, Column, Row, button, column, container, mouse_area, opaque, row, scrollable, space,
        stack, svg, text, text_input,
    },
    window,
};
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
enum Msg {
    External(Option<String>),
    Reload,
    Loaded(Result<Vec<Item>>),
    Checked(Result<Vec<(u64, Status)>>),
    Shift(i32),
    Day(NaiveDate),
    Search(String),
    Focus,
    Escape,
    Reset,
    Detail(u64),
    Close,
    Toggle,
    Inbox,
    Open(String),
    Read(usize),
    Tick,
    Resize(Size),
    Frame(Instant),
    Scroll(Cursor, f32),
}
struct App {
    preview: bool,
    dark: bool,
    width: f32,
    now: NaiveDateTime,
    month: NaiveDate,
    day: Option<NaiveDate>,
    query: String,
    detail: Option<u64>,
    items: Vec<Item>,
    through: Option<Cursor>,
    height: f32,
    busy: bool,
    error: Option<&'static str>,
    synced: Option<NaiveDateTime>,
    notices: Vec<Notice>,
    inbox: bool,
    reading: Option<Notice>,
    // Entrance transitions of the main column and the detail dialog.
    enter: Animation<bool>,
    popup: Animation<bool>,
    frame: Instant,
}

fn theme_path() -> std::path::PathBuf {
    gio::glib::user_config_dir().join("courseflow/theme")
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

pub fn run(preview: bool, open: Option<String>) -> Result<()> {
    if !preview && !single_instance(open.as_deref()) {
        return Ok(());
    }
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
            let moving = app.enter.is_animating(app.frame) || app.popup.is_animating(app.frame);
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
                    iced::Event::Keyboard(keyboard::Event::KeyPressed { key, .. }) => {
                        match key.as_ref() {
                            keyboard::Key::Named(keyboard::key::Named::Escape) => Some(Msg::Escape),
                            keyboard::Key::Character("/") if status == event::Status::Ignored => {
                                Some(Msg::Focus)
                            }
                            _ => None,
                        }
                    }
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
fn appear(at: Instant, millis: u64, easing: Easing) -> Animation<bool> {
    if !motion_allowed() {
        return Animation::new(true);
    }
    Animation::new(false)
        .duration(Duration::from_millis(millis))
        .easing(easing)
        .go(true, at)
}
fn enter(at: Instant) -> Animation<bool> {
    appear(at, ENTER, Easing::Linear)
}
// Eased progress of one step inside the entrance, in milliseconds from its start.
fn stage(t: f32, delay: u64, duration: u64) -> f32 {
    let x = ((t * ENTER as f32 - delay as f32) / duration as f32).clamp(0., 1.);
    1. - (1. - x).powi(3)
}

fn worker<T: Send + 'static>(
    job: impl FnOnce() -> Result<T> + Send + 'static,
    msg: fn(Result<T>) -> Msg,
) -> Task<Msg> {
    Task::perform(
        async move {
            tokio::task::spawn_blocking(job)
                .await
                .unwrap_or(Err("Tác vụ đồng bộ bị gián đoạn."))
        },
        msg,
    )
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
        let mut app = Self {
            preview,
            dark: preview || fs::read_to_string(theme_path()).as_deref().ok() != Some("light"),
            width: 1256.,
            now,
            month: now.date().with_day(1).unwrap(),
            day: None,
            query: String::new(),
            detail: None,
            items: vec![],
            through: None,
            height: 820.,
            busy: false,
            error: None,
            synced: None,
            notices: if preview {
                preview::notices()
            } else {
                reminders::recent()
            },
            inbox: false,
            reading: None,
            enter: enter(Instant::now()),
            popup: Animation::new(false),
            frame: Instant::now(),
        };
        let task = if preview {
            app.items = preview::items();
            app.advance_clock(now);
            let _ = app.check_page();
            Task::none()
        } else {
            app.update(Msg::Reload)
        };
        (app, task)
    }
    fn show(&mut self, link: &str) {
        if !self.preview {
            self.notices = reminders::recent();
        }
        self.frame = Instant::now();
        self.enter = enter(self.frame);
        self.popup = appear(self.frame, 220, Easing::EaseOutCubic);
        self.inbox = true;
        self.detail = None;
        self.reading = self
            .notices
            .iter()
            .find(|n| !link.is_empty() && n.3 == link)
            .cloned();
    }
    fn update(&mut self, msg: Msg) -> Task<Msg> {
        if (self.detail.is_some() || self.reading.is_some())
            && matches!(msg, Msg::Focus | Msg::Search(_))
        {
            return Task::none();
        }
        match msg {
            Msg::Inbox | Msg::Day(_) | Msg::Reset => {
                self.frame = Instant::now();
                self.enter = enter(self.frame);
            }
            Msg::Detail(_) | Msg::Read(_) => {
                self.frame = Instant::now();
                self.popup = appear(self.frame, 220, Easing::EaseOutCubic);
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
                self.reading = self.notices.get(n).cloned();
                return Task::none();
            }
            Msg::Open(link) => {
                let context = None::<&gio::AppLaunchContext>;
                if gio::AppInfo::launch_default_for_uri(&link, context).is_err() {
                    self.error = Some("Không mở được trình duyệt.");
                }
                return Task::none();
            }
            Msg::Frame(at) => {
                self.frame = at;
                return Task::none();
            }
            Msg::Reload if !self.busy && !self.preview => {
                self.busy = true;
                self.error = None;
                return worker(agenda::load, Msg::Loaded);
            }
            Msg::Reload => return Task::none(),
            Msg::Loaded(Ok(items)) => {
                // Animate the first load only; a refresh must not flash the list.
                if self.items.is_empty() {
                    self.frame = Instant::now();
                    self.enter = enter(self.frame);
                }
                self.items = items;
                self.busy = false;
                self.advance_clock(Local::now().naive_local());
                self.synced = Some(self.now);
                self.detail = None;
            }
            Msg::Loaded(Err(e)) | Msg::Checked(Err(e)) => {
                self.error = Some(e);
                self.busy = false;
                return Task::none();
            }
            Msg::Checked(Ok(states)) => {
                self.busy = false;
                for (id, status) in states {
                    if let Some(item) = self.items.iter_mut().find(|i| i.id == id) {
                        item.status = status
                    }
                }
                return self.check_page();
            }
            Msg::Resize(size) => {
                self.width = size.width;
                self.height = size.height;
                return self.check_page();
            }
            Msg::Scroll(cursor, remaining) => {
                if remaining > 300. || self.through != Some(cursor) {
                    return Task::none();
                }
                self.extend_page();
                return self.check_page();
            }
            Msg::Tick => {
                if !self.preview {
                    self.advance_clock(Local::now().naive_local());
                    if self.inbox {
                        self.notices = reminders::recent();
                    }
                }
                return self.check_page();
            }
            Msg::Detail(id) => {
                self.detail = Some(id);
                return self.check_page();
            }
            Msg::Close => {
                self.reading = None;
                self.detail = None;
                return Task::none();
            }
            Msg::Escape if self.detail.is_some() || self.reading.is_some() => {
                return self.update(Msg::Close);
            }
            Msg::Escape => {
                return Task::batch([
                    self.update(Msg::Search(String::new())),
                    widget::operation::focus("unfocused"),
                ]);
            }
            Msg::Focus => return widget::operation::focus("search"),
            Msg::Toggle => {
                self.dark = !self.dark;
                if !self.preview {
                    let path = theme_path();
                    if fs::create_dir_all(path.parent().unwrap())
                        .and_then(|_| fs::write(path, if self.dark { "dark" } else { "light" }))
                        .is_err()
                    {
                        eprintln!("Không lưu được giao diện.")
                    }
                }
                return Task::none();
            }
            Msg::Inbox => {
                self.inbox = !self.inbox;
                self.notices = if self.preview {
                    preview::notices()
                } else {
                    reminders::recent()
                };
            }
            Msg::Reset => {
                self.inbox = false;
                self.query.clear();
                self.month = first(self.now.date());
                self.day = None;
            }
            Msg::Shift(n) => {
                let next = if n > 0 {
                    self.month.checked_add_months(Months::new(1))
                } else {
                    self.month.checked_sub_months(Months::new(1))
                };
                if let Some(m) = next.filter(|m| (1..=9999).contains(&m.year())) {
                    self.month = m;
                    self.day = None;
                }
            }
            Msg::Day(d) => {
                self.inbox = false;
                self.day = (self.day != Some(d)).then_some(d);
            }
            Msg::Search(q) => {
                self.inbox = false;
                self.query = q;
            }
        }
        self.through = None;
        Task::batch([
            self.check_page(),
            widget::operation::snap_to("book", widget::operation::RelativeOffset::START),
            widget::operation::snap_to("side", widget::operation::RelativeOffset::START),
        ])
    }
    fn advance_clock(&mut self, now: NaiveDateTime) {
        if self.day.is_none() && self.month == first(self.now.date()) {
            self.month = first(now.date());
        }
        self.now = now;
        self.items.retain(|i| i.due > now);
        self.detail = self
            .detail
            .filter(|id| self.items.iter().any(|i| i.id == *id));
    }
    fn in_scope(&self, item: &Item, query: &str) -> bool {
        self.day.is_none_or(|day| day == item.due.date()) && self.matches(item, query)
    }
    fn loaded(&self, item: &Item) -> bool {
        self.through.is_some_and(|cursor| item.cursor() <= cursor)
    }
    fn extend_page(&mut self) {
        let query = normalize(&self.query);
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
        let query = normalize(&self.query);
        // Fill tall windows and replace rows removed by status updates or expiry.
        let min_rows = PAGE_SIZE.max((self.height / 64.).ceil() as usize);
        let minimum = self
            .items
            .iter()
            .filter(|i| self.in_scope(i, &query))
            .take(min_rows)
            .last()
            .map(Item::cursor);
        self.through = self.through.max(minimum);
        if self.busy || self.error.is_some() || self.preview {
            return Task::none();
        }
        let mut pending: Vec<_> = self
            .items
            .iter()
            .take_while(|i| self.loaded(i))
            .filter(|i| i.status == Status::Pending && self.in_scope(i, &query))
            .collect();
        pending.sort_by_key(|i| Some(i.id) != self.detail);
        if pending.is_empty() {
            return Task::none();
        }
        let ids = pending.into_iter().take(4).map(|i| i.id).collect();
        self.busy = true;
        worker(move || agenda::statuses(ids), Msg::Checked)
    }
    fn matches(&self, i: &Item, q: &str) -> bool {
        i.status != Status::Submitted
            && (q.is_empty() || normalize(&i.title).contains(q) || normalize(&i.course).contains(q))
    }
}
fn first(date: NaiveDate) -> NaiveDate {
    date.with_day(1).unwrap()
}
fn weekday(day: NaiveDate) -> &'static str {
    [
        "Thứ Hai",
        "Thứ Ba",
        "Thứ Tư",
        "Thứ Năm",
        "Thứ Sáu",
        "Thứ Bảy",
        "Chủ nhật",
    ][day.weekday().num_days_from_monday() as usize]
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
    if i.due.date() != now.date() {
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
    tint: Color,
    next: Color,
    bar: Color,
}
const DARK: Colors = Colors {
    ink: color!(0xeceef4),
    paper: color!(0x1d1e24),
    sky: color!(0x272931),
    hover: color!(0x353741),
    line: color!(0x383a44),
    muted: color!(0xafb3c1),
    rule: color!(0x767a88),
    blue: color!(0xa7ccff),
    tint: color!(0x354257),
    next: color!(0x2b303c),
    bar: color!(0x202127),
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
                border: border::rounded(8),
                ..Default::default()
            })
    }
    fn square(self, name: &str, msg: Msg) -> El<'static> {
        self.btn(container(icon(name, 20, self.ink)).center(40), msg, CLEAR)
            .padding(0)
            .into()
    }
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
        .height(32)
        .style(move |_, _| svg::Style {
            color: Some(p.blue),
        });
        let brand = row![logo, label("CourseFlow", 21, p.ink).font(BOLD)]
            .spacing(9)
            .align_y(Center);
        let search = text_input("Tìm kiếm", &self.query)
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
            .width(if small { 150 } else { 190 })
            .style(move |_| panel(p.sky, 8).border(border::rounded(8).width(1).color(p.line)));
        let bar = row![
            brand,
            gap(),
            field,
            space().width(10),
            p.btn(
                container(icon("bell", 20, if self.inbox { p.blue } else { p.ink })).center(40),
                Msg::Inbox,
                if self.inbox { p.tint } else { CLEAR }
            )
            .padding(0),
            p.square(if self.dark { "sun" } else { "moon" }, Msg::Toggle)
        ]
        .align_y(Center);
        container(container(bar).max_width(1176))
            .padding([0, self.pad()])
            .center_x(Fill)
            .center_y(75)
            .style(move |_| panel(p.bar, 0))
            .into()
    }
    fn pad(&self) -> u16 {
        if self.width < 1024. { 16 } else { 40 }
    }
    fn view<'a>(&'a self) -> El<'a> {
        let p = if self.dark { DARK } else { LIGHT };
        let query = normalize(&self.query);
        let found: Vec<_> = self
            .items
            .iter()
            .filter(|i| self.matches(i, &query))
            .collect();
        let on_day = |i: &&Item| self.day.is_none_or(|d| i.due.date() == d);
        let rows: Vec<_> = found.iter().copied().filter(on_day).collect();
        let shown = rows.partition_point(|i| self.loaded(i));
        let title = match self.day {
            Some(d) => format!("Ngày {}", d.format("%d/%m")),
            None => "Sắp đến hạn".into(),
        };
        let t = self.enter.interpolate(0., 1., self.frame);
        let faded = p.fade(stage(t, 0, 250));
        let mut heading =
            row![label(title, if self.width < 850. { 23 } else { 28 }, faded.ink).font(BOLD)]
                .spacing(8)
                .align_y(Center);
        heading = heading.push(label(format!("{} bài", rows.len()), 14, faded.muted));
        if !query.is_empty() || self.day.is_some() || self.month != first(self.now.date()) {
            heading = heading.push(gap()).push(faded.btn(
                label("Đặt lại", 14, faded.blue),
                Msg::Reset,
                CLEAR,
            ))
        }
        let mut book = column![container(heading).center_y(48), space().height(26)].width(Fill);
        let mut side = Column::new().width(Fill);
        side = side.push(
            container(self.calendar(p, &found))
                .padding(if self.width < 940. { 10 } else { 20 })
                .style(move |_| panel(p.sky, 14)),
        );
        if self.inbox {
            book = self.recent(faded);
        } else {
            book = book.push(self.timeline(p, &rows, shown, t));
        }
        if rows.is_empty() && !self.inbox {
            let info = if let Some(e) = self.error {
                e
            } else if self.busy {
                "Đang đồng bộ với Courses…"
            } else if self.day.is_none() && query.is_empty() {
                "Không có bài sắp đến hạn"
            } else {
                "Không có bài phù hợp"
            };
            book = book.push(label(info, 16, faded.muted));
        }
        let compact = self.width < 940.;
        let status = if self.preview {
            "Dữ liệu mẫu · 18:30".into()
        } else if self.busy {
            "Đang đồng bộ…".into()
        } else if let Some(time) = self.synced {
            format!("Cập nhật lúc {}", time.format("%H:%M"))
        } else {
            "Chưa đồng bộ".into()
        };
        let source = column![
            label("Courses HCMUS", 14, p.ink).font(BOLD),
            label(status, 12, p.muted)
        ]
        .spacing(4)
        .width(Fill);
        let mut sync = row![source].align_y(Center).spacing(6);
        if !self.preview && !self.busy {
            let mut action = Row::new().align_y(Center).spacing(7);
            if !compact {
                action = action.push(icon("refresh", 15, p.blue))
            }
            action = action.push(label(
                if self.error.is_some() {
                    "Thử lại"
                } else {
                    "Làm mới"
                },
                13,
                p.blue,
            ));
            sync = sync.push(
                p.btn(action, Msg::Reload, p.next)
                    .padding([9, if compact { 8 } else { 12 }]),
            );
        }
        let mut note = column![sync].spacing(14);
        if let Some(message) = self.error {
            let amber = if self.dark {
                color!(0xeac28b)
            } else {
                color!(0x855219)
            };
            let notice = row![
                icon("check", 16, amber),
                label(message, 13, p.ink).width(Fill)
            ]
            .align_y(Center)
            .spacing(9);
            note = note.push(
                container(notice)
                    .padding([11, 12])
                    .style(move |_| panel(amber.scale_alpha(0.085), 9)),
            );
        }
        side = side.push(container(note).padding([20, if compact { 2 } else { 8 }]));
        let scroll = |content, id| {
            scrollable(
                container(content).padding(iced::Padding::new(0.).top(36).bottom(48).right(10)),
            )
            .id(id)
            .direction(scrollable::Direction::Vertical(
                scrollable::Scrollbar::new().width(4).scroller_width(4),
            ))
            .style(move |t, s| {
                let mut style = scrollable::default(t, s);
                style.vertical_rail.background = None;
                style.vertical_rail.scroller.background = p.rule.scale_alpha(0.34).into();
                style
            })
            .height(Fill)
        };
        let mut book_scroll = scroll(book, "book").width(Fill);
        if !self.inbox
            && shown < rows.len()
            && let Some(cursor) = self.through
        {
            book_scroll =
                book_scroll.on_scroll(move |v| Msg::Scroll(cursor, v.absolute_offset_reversed().y));
        }
        let layout = row![
            book_scroll,
            scroll(side, "side").width((self.width * 0.32).clamp(226., 362.))
        ]
        .spacing((self.width * 0.05 - 10.).clamp(14., 62.));
        let body = container(container(layout).max_width(1186))
            .center_x(Fill)
            .padding([0, self.pad().saturating_sub(5)]);
        let page = container(column![self.header(p), line(p.line), body])
            .width(Fill)
            .height(Fill)
            .style(move |_| panel(p.paper, 0));
        let t = self.popup.interpolate(0., 1., self.frame);
        let modal = |card: El<'a>| -> El<'a> {
            let card = container(opaque(card)).padding(iced::Padding::new(0.).top((1. - t) * 32.));
            let backdrop = container(card)
                .center(Fill)
                .style(move |_| panel(Color::from_rgba8(23, 24, 33, 0.65 * t), 0));
            opaque(mouse_area(backdrop).on_press(Msg::Close))
        };
        if let Some(notice) = &self.reading {
            stack![page, modal(self.reader(p.fade(t), notice))].into()
        } else if let Some(i) = self.items.iter().find(|i| Some(i.id) == self.detail) {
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
            stack![page, modal(self.dialog(p.fade(t), i, idx))].into()
        } else {
            page.into()
        }
    }
    fn recent(&self, p: Colors) -> Column<'_, Msg> {
        let size = if self.width < 850. { 23 } else { 28 };
        let title = label("Thông báo gần đây", size, p.ink).font(BOLD);
        let mut list = column![container(title).center_y(48), space().height(8)]
            .spacing(18)
            .width(Fill);
        if self.notices.is_empty() {
            list = list.push(label("Chưa có thông báo nào", 16, p.muted));
        }
        for (n, (at, kind, body, _, _)) in self.notices.iter().enumerate() {
            let time = chrono::DateTime::from_timestamp(*at, 0).map_or_else(String::new, |t| {
                t.with_timezone(&Local).format("%H:%M %d/%m").to_string()
            });
            let entry = column![
                row![
                    label(kind, 13, p.blue).font(BOLD).width(Fill),
                    label(time, 13, p.muted)
                ]
                .spacing(8),
                label(body, 15, p.ink)
            ]
            .spacing(6)
            .width(Fill);
            list = list
                .push(p.btn(entry, Msg::Read(n), CLEAR).width(Fill).padding(8))
                .push(line(p.line));
        }
        list
    }
    fn timeline<'a>(&self, colors: Colors, rows: &[&'a Item], shown: usize, t: f32) -> El<'a> {
        let mut list = Column::new().width(Fill);
        let narrow = self.width < 940.;
        for (idx, i) in rows.iter().take(shown).enumerate() {
            let p = colors.fade(stage(t, 160 + idx.min(8) as u64 * 55, 300));
            let day = i.due.date();
            let prev = idx > 0 && rows[idx - 1].due.date() == day;
            let next = rows.get(idx + 1).is_some_and(|i| i.due.date() == day);
            if !prev {
                if idx > 0 {
                    list = list.push(space().height(24))
                }
                let count = rows[idx..]
                    .iter()
                    .take_while(|i| i.due.date() == day)
                    .count();
                let date = day.format(if day.year() == self.now.year() {
                    "%d/%m"
                } else {
                    "%d/%m/%Y"
                });
                list = list
                    .push(
                        row![
                            label(day_name(day, self.now.date()), 15, p.ink).font(BOLD),
                            label(format!("{date} · {count} bài"), 13, p.muted),
                            line(p.line)
                        ]
                        .spacing(12)
                        .align_y(Center),
                    )
                    .push(space().height(10))
            }
            let active = idx == 0;
            let bg = if active { p.next } else { CLEAR };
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
            let dot = container(space()).width(10).height(10).style(move |_| {
                panel(if active { c } else { p.paper }, 5)
                    .border(border::rounded(5).color(c).width(2))
            });
            let rail = column![axis(prev), dot, axis(next)]
                .width(10)
                .height(Fill)
                .align_x(Center);
            let mut subtitle = i.course.clone();
            if !matches!(i.status, Status::Open | Status::Submitted) {
                subtitle.push_str("  ·  ");
                subtitle.push_str(i.status.label().1)
            }
            let mut info = column![
                label(&i.title, 16, p.ink).font(if active { BOLD } else { FONT }),
                label(subtitle, 13, p.muted)
            ]
            .spacing(6)
            .width(Fill);
            let remain = remaining(i, self.now);
            let inline = !remain.is_empty() && !narrow;
            if !remain.is_empty() && narrow {
                info = info.push(label(remain.clone(), 13, p.blue))
            }
            let mut content = row![
                label(
                    i.due.format("%H:%M").to_string(),
                    15,
                    if active { p.blue } else { p.ink }
                )
                .width(54)
                .align_x(iced::Right),
                rail,
                container(info).padding([15, 0])
            ]
            .spacing(if narrow { 9 } else { 18 })
            .align_y(Center)
            .height(iced::Length::Shrink);
            if inline {
                content = content.push(
                    container(label(remain, 13, if active { p.blue } else { p.muted }))
                        .padding([5, 9])
                        .style(move |_| panel(if active { p.tint } else { CLEAR }, 6)),
                )
            }
            list = list.push(
                p.btn(content, Msg::Detail(i.id), bg)
                    .width(Fill)
                    .padding([0, if narrow { 4 } else { 12 }]),
            )
        }
        list.into()
    }
    fn calendar<'a>(&self, p: Colors, items: &[&'a Item]) -> El<'a> {
        let m = self.month;
        let mut grid = column![
            row![
                label(
                    format!("Tháng {}, {}", m.month(), m.year()),
                    if self.width < 850. { 14 } else { 16 },
                    p.ink
                )
                .font(BOLD),
                gap(),
                p.square("left", Msg::Shift(-1)),
                p.square("right", Msg::Shift(1))
            ]
            .align_y(Center),
            space().height(6)
        ]
        .width(Fill);
        let mut names = Row::new();
        for s in ["T2", "T3", "T4", "T5", "T6", "T7", "CN"] {
            names = names.push(container(label(s, 12, p.muted)).center_x(Fill).center_y(32));
        }
        grid = grid.push(names);
        let offset = m.weekday().num_days_from_monday();
        let mut index = 0;
        let mut day = m;
        while day.month() == m.month() {
            let mut week = Row::new().width(Fill);
            for _ in 0..7 {
                if index < offset || day.month() != m.month() {
                    week = week.push(gap());
                    index += 1;
                    continue;
                }
                let events: Vec<_> = items.iter().filter(|i| i.due.date() == day).collect();
                let today = day == self.now.date();
                let selected = self.day == Some(day);
                let color = if today {
                    p.paper
                } else if events.is_empty() {
                    p.muted
                } else {
                    p.ink
                };
                let num =
                    label(day.day().to_string(), 14, color).font(if events.is_empty() && !today {
                        FONT
                    } else {
                        BOLD
                    });
                let content: El = {
                    let mut dots = Row::new().spacing(4).height(4);
                    for _ in events.iter().take(3) {
                        dots = dots.push(
                            container(space())
                                .width(4)
                                .height(4)
                                .style(move |_| panel(if today { p.paper } else { p.blue }, 2)),
                        )
                    }
                    let circle = container(
                        column![
                            space().height(if self.width < 930. { 0 } else { 4 }),
                            num,
                            dots
                        ]
                        .align_x(Center)
                        .spacing(2),
                    )
                    .center(if self.width < 930. { 29 } else { 41 })
                    .style(move |_| {
                        panel(
                            if today {
                                p.blue
                            } else if selected {
                                p.hover
                            } else {
                                CLEAR
                            },
                            22,
                        )
                    });
                    container(circle)
                        .center_x(Fill)
                        .center_y(if self.width < 930. { 34 } else { 43 })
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
                                border::rounded(20).color(p.blue).width(1)
                            } else {
                                border::rounded(20)
                            },
                            ..Default::default()
                        }
                    });
                week = week.push(cell);
                index += 1;
                day = day.succ_opt().unwrap()
            }
            grid = grid.push(week);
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
        let mut card = column![
            row![
                label(kind, 14, p.blue).font(BOLD).width(Fill),
                p.square("close", Msg::Close)
            ]
            .align_y(Center),
            label(title, 22, p.ink).font(BOLD),
            label(source, 14, p.muted),
            line(p.line),
            container(scrollable(
                container(label(text, 15, p.ink)).padding(iced::Padding::new(0.).right(14))
            ))
            .max_height((self.height - 330.).max(120.)),
        ]
        .spacing(16);
        if !link.is_empty() {
            card = card.push(p.btn(
                label("Mở trên Courses", 14, p.blue),
                Msg::Open(link.clone()),
                p.next,
            ));
        }
        container(card)
            .width(560)
            .padding(26)
            .style(move |_| {
                panel(p.sky.scale_alpha(p.ink.a), 18)
                    .border(border::rounded(18).color(p.line).width(1))
            })
            .into()
    }
    fn dialog<'a>(&self, p: Colors, i: &'a Item, idx: usize) -> El<'a> {
        let (symbol, state) = i.status.label();
        let content = column![
            row![
                icon(course_icon(idx), 18, p.blue),
                label(&i.course, 15, p.muted).width(Fill),
                p.square("close", Msg::Close)
            ]
            .align_y(Center)
            .spacing(10),
            label(&i.title, 24, p.ink).font(BOLD),
            line(p.line),
            row![
                column![
                    label(
                        format!("Hạn nộp · {}", day_name(i.due.date(), self.now.date())),
                        14,
                        p.muted
                    ),
                    label(i.due.format("%H:%M · %d/%m/%Y").to_string(), 18, p.ink).font(BOLD)
                ]
                .spacing(7),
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
                        "Courses HCMUS"
                    },
                    13,
                    p.muted
                )
            ]
            .align_y(Center)
            .spacing(9)
        ]
        .spacing(22);
        container(content)
            .width(496)
            .padding(26)
            .style(move |_| {
                panel(p.sky.scale_alpha(p.ink.a), 18)
                    .border(border::rounded(18).color(p.line).width(1))
            })
            .into()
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
        let _ = app.update(Msg::Checked(Ok(vec![(16, Status::Submitted)])));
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
        app.detail = Some(draft.id);
        app.advance_clock(draft.due - chrono::Duration::seconds(1));
        assert_eq!(app.detail, Some(draft.id));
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
    fn preview_filters_and_clock() {
        let (mut app, _) = App::new(true);
        let upcoming: Vec<_> = app.items.iter().filter(|i| app.matches(i, "")).collect();
        assert_eq!(upcoming.len(), 9);
        assert_eq!(remaining(upcoming[0], app.now), "Còn 2 giờ 30 phút");
        assert!(app.matches(upcoming[1], "co so du lieu"));
        let _ = app.update(Msg::Day(app.now.date()));
        assert_eq!(app.items.iter().filter(|i| app.in_scope(i, "")).count(), 2);
        let _ = app.update(Msg::Shift(1));
        assert_eq!(Some(app.month), NaiveDate::from_ymd_opt(2027, 1, 1));
        assert_eq!(app.day, None);
        let _ = app.update(Msg::Reset);
        assert_eq!(app.month, first(app.now.date()));
    }
}
