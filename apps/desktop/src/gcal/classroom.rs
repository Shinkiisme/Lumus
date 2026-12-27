// Desktop OAuth and presentation. The shared Classroom module owns all course data.
use super::*;
use crate::{agenda::CLASSROOM, classroom as core};
use chrono::DateTime;
use iced::widget::column;

const SCOPES: &str = "openid email https://www.googleapis.com/auth/classroom.courses.readonly https://www.googleapis.com/auth/classroom.coursework.me.readonly";
const DENIED: &str = "Cần cho phép Lumus đọc lớp và bài tập của bạn trên Classroom.";
const EXPIRED: &str = "Phiên Classroom hết hạn. Hãy kết nối lại.";
const UNAVAILABLE: &str = "Bản Lumus này chưa được cấu hình đăng nhập Google.";

fn has_permissions(granted: &str) -> bool {
    // Google's actual consent response can use the student-submissions alias.
    let has = |name: &str| granted.split_whitespace().any(|scope| scope == name);
    has("https://www.googleapis.com/auth/classroom.courses.readonly")
        && (has("https://www.googleapis.com/auth/classroom.coursework.me.readonly")
            || has("https://www.googleapis.com/auth/classroom.student-submissions.me.readonly"))
}

fn grant(waiting: &AtomicBool, client: (&str, &str)) -> Result<(String, String)> {
    let value = desktop::authorize(waiting, SCOPES, client)?;
    let granted = value["scope"]
        .as_str()
        .ok_or(match value["error"].as_str() {
            Some("invalid_client") => "Google từ chối thông tin OAuth Client.",
            Some("invalid_grant") => "Mã đăng nhập Google không còn hợp lệ.",
            _ => "Google không trả về danh sách quyền đã cấp.",
        })?;
    if !has_permissions(granted) {
        return Err(DENIED);
    }
    Ok((
        value["access_token"].as_str().ok_or(DENIED)?.to_owned(),
        value["refresh_token"]
            .as_str()
            .ok_or("Google không cấp quyền làm mới phiên.")?
            .to_owned(),
    ))
}

fn connect(waiting: &AtomicBool) -> Result<()> {
    let (access, refresh) = grant(waiting, credentials().ok_or(UNAVAILABLE)?)?;
    // The web credential functions use only the OS vault, even on Linux with no
    // Secret Service. The site URL isolates the entry from Calendar and Courses.
    let mut saved = false;
    let mut previous = None;
    let result = core::sync_with(&access, || {
        previous = platform::read_web(CLASSROOM)?;
        platform::save_web(CLASSROOM, &refresh)?;
        saved = true;
        Ok(())
    });
    if result.is_err() && saved {
        match previous {
            Some(old) => platform::save_web(CLASSROOM, &old)?,
            None => platform::clear_web(CLASSROOM)?,
        }
    }
    result
}

fn refresh() -> Result<()> {
    core::renew_and_sync(|| {
        let (id, secret) = credentials().ok_or(UNAVAILABLE)?;
        let refresh = platform::read_web(CLASSROOM)?.ok_or(EXPIRED)?;
        renew(&crate::client()?, id, secret, &refresh, EXPIRED)
    })
}

fn due(at: i64, minutes: u32) -> bool {
    Local::now().timestamp().saturating_sub(at) >= i64::from(minutes) * 60
}

pub(crate) fn background() {
    if available()
        && let Ok(data) = core::data()
        && !data.email.is_empty()
        // Match the reminder scheduler's tolerance for slightly early timer runs.
        && due(data.at.saturating_sub(90), reminders::sync_minutes())
    {
        let _ = refresh();
    }
}

// The caller holds the reminder lock while clearing the pending notifications.
pub(crate) fn disconnect() -> Result<()> {
    let cleared = core::disconnect();
    platform::clear_web(CLASSROOM)?;
    cleared
}

#[derive(Debug, Clone)]
pub(in crate::ui) enum Action {
    Connect,
    Sync,
    Cancel,
    Ask(bool),
    Disconnect,
    Mode(String, &'static str),
    Manage,
    Older,
    Expand(String),
    Done(Arc<AtomicBool>, Result<()>),
}
fn msg(action: Action) -> Msg {
    Msg::Classroom(action)
}

#[derive(Default)]
pub(in crate::ui) struct Panel {
    data: core::Data,
    running: Option<Arc<AtomicBool>>,
    error: Option<&'static str>,
    last: Option<Instant>,
    confirm: bool,
    manage: bool,
    older: bool,
    expanded: Option<String>,
}

impl Panel {
    pub(in crate::ui) fn connected(&self) -> bool {
        !self.data.email.is_empty()
    }
    pub(in crate::ui) fn busy(&self) -> bool {
        self.running.is_some()
    }
    pub(in crate::ui) fn cancel(&self) {
        if let Some(waiting) = &self.running {
            waiting.store(false, Ordering::Relaxed);
        }
    }
    pub(in crate::ui) fn stale(&self) -> bool {
        self.connected() && (!available() || !self.data.error.is_empty() || self.error.is_some())
    }
    pub(in crate::ui) fn updated(&self) -> Option<NaiveDateTime> {
        if !self.connected() || self.data.at <= 0 {
            return None;
        }
        Some(
            DateTime::from_timestamp(self.data.at, 0)?
                .with_timezone(&Local)
                .naive_local(),
        )
    }
    // Change the visible deadlines and the subject list together. Tell the UI
    // when account-scoped notices and pins need to be read again.
    pub(in crate::ui) fn load(&mut self, items: &mut Vec<Item>) -> bool {
        match core::desktop_view() {
            Err(e) => {
                self.error = Some(e);
                false
            }
            Ok((data, rows)) => {
                if data.at > self.data.at && data.error.is_empty() {
                    self.error = None;
                }
                let switched = self.data.email != data.email;
                let reset = switched && self.connected();
                if switched {
                    self.expanded = None;
                    self.manage = false;
                    self.older = false;
                }
                if self.connected() || !data.email.is_empty() {
                    items.retain(|i| i.site != CLASSROOM);
                    items.extend(rows);
                    items.sort_by_key(Item::cursor);
                }
                self.data = data;
                reset
            }
        }
    }
    pub(in crate::ui) fn status(&self, i: &Item) -> Option<&str> {
        if i.site != CLASSROOM {
            return None;
        }
        self.data
            .classes
            .iter()
            .flat_map(|c| &c.work)
            .find(|w| w.id == i.id)
            .map(|w| w.status.as_str())
    }
    pub(in crate::ui) fn tick(&mut self, minutes: u32) -> Task<Msg> {
        if self.connected()
            && !self.confirm
            && due(self.data.at, minutes)
            && self
                .last
                .is_none_or(|t| t.elapsed() >= Duration::from_secs(u64::from(minutes) * 60))
        {
            return self.update(Action::Sync);
        }
        Task::none()
    }
    pub(in crate::ui) fn update(&mut self, action: Action) -> Task<Msg> {
        match action {
            Action::Done(job, result) => {
                if self.running.as_ref().is_some_and(|r| Arc::ptr_eq(&job, r)) {
                    self.running = None;
                    self.error = result.err();
                }
            }
            Action::Cancel => self.cancel(),
            Action::Expand(id) => {
                self.expanded = (self.expanded.as_ref() != Some(&id)).then_some(id);
            }
            Action::Manage => self.manage = !self.manage,
            Action::Older => self.older = !self.older,
            Action::Ask(v) => self.confirm = v,
            _ if self.busy() => {}
            Action::Sync if !self.connected() || !available() || self.confirm => {}
            Action::Disconnect if !self.confirm => {}
            op => {
                if matches!(op, Action::Sync | Action::Connect) {
                    self.last = Some(Instant::now());
                }
                self.confirm = false;
                self.error = None;
                let job = Arc::new(AtomicBool::new(matches!(op, Action::Connect)));
                self.running = Some(job.clone());
                let waiting = job.clone();
                return worker(
                    move || match op {
                        Action::Connect => connect(&waiting),
                        Action::Sync => refresh(),
                        Action::Disconnect => {
                            let _lock = reminders::lock()?;
                            disconnect()
                        }
                        Action::Mode(id, mode) => core::set_mode(&id, mode),
                        _ => unreachable!(),
                    },
                    move |r| msg(Action::Done(job.clone(), r)),
                );
            }
        }
        Task::none()
    }

    pub(in crate::ui) fn has_error(&self) -> bool {
        self.error.is_some() || !self.data.error.is_empty()
    }
    pub(in crate::ui) fn summary(&self) -> String {
        if self.busy() {
            "Đang cập nhật…".into()
        } else if self.stale() && !self.data.email.is_empty() {
            format!("Cần kiểm tra lại · {}", self.data.email)
        } else if self.connected() {
            let followed = self.data.classes.iter().filter(|c| c.follow).count();
            format!(
                "{} · {followed}/{} lớp",
                self.data.email,
                self.data.classes.len()
            )
        } else {
            "Đọc lớp, bài tập và trạng thái nộp".into()
        }
    }
    pub(in crate::ui) fn modal_body(&self, p: Colors) -> El<'static> {
        let mut body = Column::new().spacing(8);
        if self.connected() {
            body = body.push(label(self.data.email.clone(), 14, p.ink).font(BOLD));
            if let Some(at) = self.updated() {
                body = body.push(label(
                    format!(
                        "{} lớp · Cập nhật {}",
                        self.data.classes.len(),
                        at.format("%H:%M %d/%m/%Y")
                    ),
                    13,
                    p.muted,
                ));
            }
        } else {
            body = body.push(label(
                "Xem lớp và bài tập trong Môn học. Bài có hạn được nhắc cùng bài trên Courses.",
                13,
                p.muted,
            ));
        }
        if !available() {
            body = body.push(label(UNAVAILABLE, 13, p.muted));
        }
        if let Some(e) = self
            .error
            .or_else(|| (!self.data.error.is_empty()).then_some(self.data.error.as_str()))
        {
            body = body.push(label(e.to_owned(), 13, p.danger));
        }
        let button = |text: &'static str, a| {
            p.btn(label(text, 14, p.blue), msg(a), p.next)
                .padding([7, 10])
        };
        if let Some(waiting) = &self.running {
            body = body.push(if waiting.load(Ordering::Relaxed) {
                row![
                    label("Chờ đăng nhập Google…", 13, p.muted).width(Fill),
                    button("Huỷ", Action::Cancel)
                ]
                .align_y(Center)
            } else {
                row![label("Đang cập nhật Classroom…", 13, p.muted)]
            });
        } else if self.confirm {
            body = body
                .push(label(
                    "Ngắt kết nối sẽ xoá các lớp, lựa chọn và nhắc hạn Classroom trên máy này.",
                    14,
                    p.ink,
                ))
                .push(
                    row![
                        button("Huỷ", Action::Ask(false)),
                        p.btn(
                            label("Ngắt kết nối", 14, p.danger),
                            msg(Action::Disconnect),
                            CLEAR
                        )
                    ]
                    .spacing(8)
                    .wrap(),
                );
        } else if self.connected() {
            let mut actions = row![].spacing(6);
            if available() {
                actions = actions.push(button("Làm mới", Action::Sync));
                if self.error.is_some() || !self.data.error.is_empty() {
                    actions = actions.push(button("Kết nối lại", Action::Connect));
                }
            }
            body = body.push(
                actions
                    .push(button(
                        if self.manage {
                            "Thu gọn"
                        } else {
                            "Quản lý lớp"
                        },
                        Action::Manage,
                    ))
                    .push(p.btn(
                        label("Ngắt kết nối", 13, p.muted),
                        msg(Action::Ask(true)),
                        CLEAR,
                    ))
                    .wrap()
                    .vertical_spacing(6),
            );
            if self.manage {
                body = body.push(self.class_list(p));
            }
        } else if available() {
            body = body.push(button("Kết nối Google Classroom", Action::Connect));
        }
        p.settings_group(vec![container(body).padding(12).width(Fill).into()])
    }

    fn class_list(&self, p: Colors) -> Column<'static, Msg> {
        let mut body = Column::new().spacing(8);
        if self.data.classes.is_empty() {
            return body.push(label("Không tìm thấy lớp.", 13, p.muted));
        }
        for group in [
            "Đang học",
            "Có khả năng đang học",
            "Chưa xác định",
            "Có thể đã kết thúc",
            "Đã kết thúc",
        ] {
            let classes: Vec<_> = self
                .data
                .classes
                .iter()
                .filter(|c| c.group == group)
                .collect();
            if classes.is_empty() {
                continue;
            }
            if group == "Có thể đã kết thúc" {
                body = body.push(p.text_action(
                    label(
                        format!(
                            "{group} ({}) {}",
                            classes.len(),
                            if self.older { "▴" } else { "▾" }
                        ),
                        14,
                        p.blue,
                    ),
                    msg(Action::Older),
                ));
                if !self.older {
                    continue;
                }
            } else {
                body = body.push(label(group, 14, p.ink).font(BOLD));
            }
            for c in classes {
                body = body
                    .push(line(p.line))
                    .push(label(c.name.clone(), 14, p.ink).font(BOLD))
                    .push(label(c.reason.clone(), 13, p.muted));
                if group == "Đã kết thúc" {
                    continue;
                }
                let mut choices = row![].spacing(4);
                for (mode, title) in [("auto", "Tự động"), ("follow", "Theo dõi"), ("off", "Tắt")]
                {
                    choices = choices.push(filter_button(
                        p,
                        title.into(),
                        c.mode == mode,
                        msg(Action::Mode(c.id.clone(), mode)),
                    ));
                }
                body = body.push(choices.wrap().vertical_spacing(4));
            }
        }
        body
    }

    pub(in crate::ui) fn subjects(&self, p: Colors, query: &str) -> Option<El<'static>> {
        let mut rows = vec![];
        for c in self
            .data
            .classes
            .iter()
            .filter(|c| c.follow && normalize(&c.name).contains(query))
        {
            let open = self.expanded.as_ref() == Some(&c.id);
            let header = row![
                icon("book", 18, p.muted),
                column![
                    label(c.name.clone(), 15, p.ink).font(BOLD),
                    label(format!("Classroom · {} bài", c.work.len()), 13, p.muted)
                ]
                .spacing(4)
                .width(Fill),
                crate::icons::rotated_icon("right", 16, p.muted, if open { 90. } else { 0. })
            ]
            .spacing(12)
            .align_y(Center);
            let mut card = column![
                p.settings_btn(header, msg(Action::Expand(c.id.clone())))
                    .width(Fill)
                    .padding([12, 16])
            ]
            .spacing(4);
            if open {
                if c.work.is_empty() {
                    card = card
                        .push(container(label("Chưa có bài tập.", 14, p.muted)).padding([8, 16]));
                }
                for work in &c.work {
                    let date = work
                        .due
                        .and_then(|ts| DateTime::from_timestamp(ts, 0))
                        .map(|at| {
                            at.with_timezone(&Local)
                                .format("%H:%M %d/%m/%Y")
                                .to_string()
                        })
                        .unwrap_or_else(|| "Không có hạn".into());
                    let item = column![
                        label(work.title.clone(), 14, p.ink),
                        label(format!("{} · {date}", work.status), 13, p.muted)
                    ]
                    .width(Fill)
                    .spacing(4);
                    let el: El<'static> = if work.link.starts_with("https://classroom.google.com/")
                    {
                        p.settings_btn(
                            row![item, icon("open", 14, p.blue)]
                                .align_y(Center)
                                .spacing(8),
                            Msg::Open(work.link.clone()),
                        )
                        .width(Fill)
                        .padding([10, 16])
                        .into()
                    } else {
                        container(item).padding([10, 16]).into()
                    };
                    card = card.push(el);
                }
            }
            rows.push(card.into());
        }
        (!rows.is_empty()).then(|| p.settings_group(rows))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn classroom_accepts_google_returned_scope_but_requires_both_permissions() {
        assert_ne!(CLASSROOM.url, ACCOUNT.url);
        assert!(has_permissions(SCOPES));
        assert!(has_permissions(
            &SCOPES.replace("coursework.me", "student-submissions.me")
        ));
        for scope in SCOPES.split_whitespace() {
            assert!(!has_permissions(scope));
        }
        assert!(!has_permissions(
            &SCOPES.replace("coursework.me", "coursework.students")
        ));
    }
    #[test]
    fn classroom_subjects_keep_all_undated_work_and_respect_hidden_classes() {
        let mut panel = Panel::default();
        panel.data.classes.push(core::ClassView {
            name: "Lập trình".into(),
            id: "9".into(),
            follow: true,
            group: "Đang học".into(),
            mode: "auto".into(),
            work: (1..=4)
                .map(|id| core::WorkView {
                    id,
                    title: format!("Bài {id}"),
                    status: "Chưa nộp".into(),
                    link: format!("https://classroom.google.com/c/9/a/{id}"),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        });
        let _ = panel.update(Action::Expand("9".into()));
        assert!(panel.subjects(LIGHT, "lap trinh").is_some());
        assert!(panel.subjects(DARK, "khong khop").is_none());
        let _ = panel.class_list(LIGHT);
        panel.data.classes[0].follow = false;
        assert!(panel.subjects(LIGHT, "").is_none());
    }

    #[test]
    fn classroom_mode_does_not_postpone_refresh_or_hide_background_errors() {
        let mut panel = Panel::default();
        panel.data.email = "person@example.invalid".into();
        panel.data.at = 1;
        panel.data.error = OFFLINE.into();
        let _ = panel.update(Action::Mode("test".into(), "off"));
        assert!(panel.last.is_none());
        assert!(panel.stale());
        assert!(panel.updated().is_some());
    }

    #[test]
    fn classroom_stale_result_and_consent_cancel() {
        let job = Arc::new(AtomicBool::new(true));
        let mut panel = Panel {
            running: Some(job.clone()),
            ..Panel::default()
        };
        panel.cancel();
        assert!(!job.load(Ordering::Relaxed));
        let _ = panel.update(Action::Done(Arc::default(), Err(OFFLINE)));
        assert!(panel.busy() && panel.error.is_none());
        let _ = panel.update(Action::Done(job, Err(OFFLINE)));
        assert!(!panel.busy());
        assert_eq!(panel.error, Some(OFFLINE));
    }

    #[test]
    #[ignore = "Requires interactive consent and a local desktop OAuth test file"]
    fn classroom_live_read() -> Result<()> {
        #[derive(Deserialize)]
        struct Config {
            installed: ClientConfig,
        }
        #[derive(Deserialize)]
        struct ClientConfig {
            client_id: String,
            client_secret: String,
        }
        let path = std::env::var_os("LUMUS_CLASSROOM_TEST_FILE").ok_or("Thiếu tệp thử nghiệm.")?;
        let file = fs::File::open(path).map_err(|_| "Không đọc được tệp OAuth.")?;
        let config: Config =
            serde_json::from_reader(file.take(65536)).map_err(|_| "Tệp OAuth không hợp lệ.")?;
        let c = config.installed;
        let (token, refresh) = grant(&AtomicBool::new(true), (&c.client_id, &c.client_secret))?;
        println!("First read: {} assignments", core::probe(&token)?);
        let second = renew(
            &crate::client()?,
            &c.client_id,
            &c.client_secret,
            &refresh,
            EXPIRED,
        )?;
        println!("After refresh: {} assignments", core::probe(&second)?);
        Ok(())
    }
}
