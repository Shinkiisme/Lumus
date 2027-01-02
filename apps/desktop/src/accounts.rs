use super::*;
use iced::widget::column;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Choice {
    Site(Site),
    All,
    Clear,
}
impl Choice {
    fn name(self) -> String {
        match self {
            Self::Site(s) => format!("Đăng xuất {}", s.name),
            Self::All => "Đăng xuất tất cả".into(),
            Self::Clear => "Đăng xuất và xoá dữ liệu trên máy".into(),
        }
    }
    fn includes(self, site: Site) -> bool {
        self == Self::Site(site) || !matches!(self, Self::Site(_))
    }
}
#[derive(Clone, Debug)]
pub(super) enum Action {
    Open,
    Loaded(Result<Vec<(Site, String)>>),
    Ask(Choice),
    Cancel,
    Confirm,
    Finished(Result<()>),
    Close,
}

#[derive(Default)]
pub(super) struct Panel {
    labels: Option<Vec<(Site, String)>>,
    choice: Option<Choice>,
    running: bool,
    error: Option<&'static str>,
}
impl Panel {
    pub(super) fn confirming(&self) -> bool {
        self.choice.is_some()
    }
}
fn msg(a: Action) -> Msg {
    Msg::Accounts(a)
}
fn masked(info: &serde_json::Value) -> String {
    for field in ["idnumber", "username", "userid"] {
        let id = info[field]
            .as_str()
            .map(str::to_owned)
            .or_else(|| info[field].as_u64().map(|n| n.to_string()))
            .unwrap_or_default();
        let id = id.split('@').next().unwrap_or_default();
        if id.len() >= 6 && id.bytes().all(|b| b.is_ascii_digit()) {
            return format!("••••{}", &id[id.len() - 3..]);
        }
    }
    "Đã kết nối".into()
}

fn labels(active: Vec<Site>) -> Result<Vec<(Site, String)>> {
    let rows = crate::across_sites(&SITES, |site| {
        let name = match platform::saved(site) {
            Ok(None) => return None,
            Err(_) => "Chưa đọc được đăng nhập".into(),
            Ok(Some(_)) if !active.contains(&site) => "Đã tắt đồng bộ".into(),
            Ok(Some(token)) => crate::client_with_timeout(Duration::from_secs(5))
                .and_then(|c| crate::site_data(site, &c, &token, false))
                .and_then(|v| {
                    crate::check(&v)?;
                    Ok(masked(&v))
                })
                .unwrap_or_else(|_| "Chưa xác minh".into()),
        };
        Some((site, name))
    });
    Ok(rows.into_iter().flatten().collect())
}

fn purge(choice: Choice) -> Result<()> {
    let _lock = reminders::lock()?;
    exams::stop_saves();
    next_save();
    let result = purge_inner(choice);
    if result.is_err() {
        exams::resume_saves();
    }
    result
}

fn purge_inner(choice: Choice) -> Result<()> {
    let data = platform::data_dir();
    let config = platform::config_dir();
    let mut failed = false;
    for site in SITES.into_iter().filter(|s| choice.includes(*s)) {
        failed |= platform::logout(site).is_err();
        failed |= subjects::merge::prune_site(site.key).is_err();
        if choice != Choice::Clear {
            failed |= reminders::grouping::prune_owner(site.key).is_err();
        }
        if choice == Choice::Clear {
            failed |= subjects::clear(site).is_err();
        }
        match fs::remove_dir_all(data.join("courses-webview").join(site.key)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                failed = true;
            }
            _ => {}
        }
    }
    const ERROR: &str = "Chưa xoá hết dữ liệu. Kiểm tra quyền ghi và thử lại.";
    let clear = |path: std::path::PathBuf| -> Result<()> {
        match fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err(ERROR),
        }
    };
    // The exam snapshot combines courses from multiple sites.
    for file in [
        "items.json",
        "exams.json",
        "exam-check.json",
        "exam-alerts.json",
        "last-check",
    ] {
        clear(data.join(file))?;
    }
    if !matches!(choice, Choice::Site(_)) {
        // The calendar on Google stays; only this computer forgets the sign-in.
        failed |= gcal::forget().is_err();
        failed |= gcal::classroom::disconnect().is_err();
        clear(config.join("exam-choices.json"))?;
        crate::mcp::Permissions::default().save()?;
        clear(data.join("fitnhom-groups.json"))?;
        clear(data.join("portal.json"))?;
        clear(data.join("portal-tcta.json"))?;
        clear(data.join("portal-apcs.json"))?;
        for file in crate::shared::errlog::FILES {
            clear(data.join(file))?;
        }
        // The Portal and Courses WebView profiles, with their sign-ins.
        for dir in ["portal-webview", "courses-webview"] {
            match fs::remove_dir_all(data.join(dir)) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(ERROR),
                _ => {}
            }
        }
    }
    for file in ["notices.json", "pinned.json"] {
        let path = data.join(file);
        if choice == Choice::Clear {
            clear(path)?;
            continue;
        }
        if !path.try_exists().map_err(|_| ERROR)? {
            continue;
        }
        let mut notes: Vec<Notice> =
            serde_json::from_slice(&fs::read(&path).map_err(|_| ERROR)?).map_err(|_| ERROR)?;
        notes.retain(|n| !belongs(n, choice));
        reminders::save(&path, &serde_json::to_vec(&notes).map_err(|_| ERROR)?)?;
    }
    if choice == Choice::Clear {
        for name in [
            "notice-groups.json",
            "personal.json",
            "personal-alerts.json",
            "news.json",
            "intelligence-decisions.json",
            "news-ocr.json",
            "news-front.json",
            "news-alerts.json",
            "news-saved.json",
            "news-ignored.json",
            "ended.json",
            "subject-merges.json",
            "lesson-changes.json",
            "intake.json",
            "lesson-proposals.json",
            "vie.traineddata",
            "completed.json",
            "marks.json",
            "mark-alerts.json",
        ] {
            clear(data.join(name))?;
        }
        for name in ["school", "removed-tasks"] {
            match fs::remove_dir_all(data.join(name)) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(ERROR),
                _ => {}
            }
        }
        for name in [
            "read.json",
            "faculty",
            "major",
            "program",
            "alerts.json",
            "first-run",
            "off",
            "sync-minutes",
        ] {
            clear(config.join(name))?;
        }
        for entry in fs::read_dir(&data).map_err(|_| ERROR)? {
            let entry = entry.map_err(|_| ERROR)?;
            if history_file(&entry.file_name().to_string_lossy()) {
                clear(entry.path())?;
            }
        }
    }
    if failed {
        return Err(
            "Chưa xoá hết được đăng nhập khỏi kho mật khẩu của máy. Kiểm tra kho mật khẩu rồi bấm “Thử lại”.",
        );
    }
    Ok(())
}

fn belongs(n: &Notice, choice: Choice) -> bool {
    source(n) == "Lịch thi"
        || SITES.iter().any(|s| {
            choice.includes(*s)
                && (n.3.starts_with(&format!("{}/", s.url))
                    || n.2.starts_with(&format!("{} · ", s.name)))
        })
}
fn history_file(name: &str) -> bool {
    let Some(stem) = name.strip_suffix(".json") else {
        return false;
    };
    let Some((prefix, id)) = stem.rsplit_once('-') else {
        return false;
    };
    id.parse::<u64>().is_ok()
        && [
            "reminders",
            "assigns",
            "forums",
            "materials",
            "materials-seen",
        ]
        .iter()
        .any(|k| prefix == *k || prefix == format!("{k}-ctda") || prefix == format!("{k}-hcmus"))
}
impl App {
    pub(super) fn account_action(&mut self, a: Action) -> Task<Msg> {
        use Action::*;
        if matches!(a, Open) && self.page == Page::Settings && self.accounts.is_none() {
            self.accounts = Some(Panel::default());
            if self.preview {
                return self.account_action(Loaded(Ok(vec![(SITES[0], "••••123".into())])));
            }
            let active = crate::synced_sites(&self.studies, &self.off);
            return Task::batch([
                self.load_subjects(false),
                worker(move || labels(active), |r| msg(Loaded(r))),
            ]);
        }
        let busy = self.any_worker_busy();
        let Some(panel) = &mut self.accounts else {
            return Task::none();
        };
        match a {
            Finished(Ok(())) if panel.running => return quit(),
            Finished(Err(e)) if panel.running => {
                panel.running = false;
                panel.error = Some(e);
            }
            Close if panel.error.is_some() => {
                self.accounts = None;
                return self.subject_action(subjects::Action::Cancel);
            }
            _ if panel.running => {}
            Loaded(result) => panel.labels = Some(result.unwrap_or_default()),
            Ask(c) => {
                panel.error = None;
                panel.choice = Some(c);
            }
            Cancel => {
                panel.error = None;
                panel.choice = None;
            }
            Close => {
                self.accounts = None;
                return self.subject_action(subjects::Action::Cancel);
            }
            Confirm
                if !busy
                    && !self.preview
                    && let Some(choice) = panel.choice =>
            {
                self.cancel_background_waits();
                let panel = self.accounts.as_mut().unwrap();
                panel.error = None;
                panel.running = true;
                return worker(move || purge(choice), |r| msg(Finished(r)));
            }
            Confirm if self.preview => self.accounts = None,
            _ => {}
        }
        Task::none()
    }
}
impl Panel {
    pub(super) fn locked(&self) -> bool {
        self.running
    }
    pub(super) fn view(&self, p: Colors, busy: bool, materials: &subjects::State) -> El<'static> {
        use Action::*;
        let mut body = column![
            row![
                (!self.running).then(|| p.tip(
                    p.square(
                        "left",
                        msg(if self.choice.is_some() && self.error.is_none() {
                            Cancel
                        } else {
                            Close
                        })
                    ),
                    "Quay lại (Esc)"
                )),
                label("Tài khoản và dữ liệu", 22, p.ink).font(BOLD)
            ]
            .spacing(8)
            .align_y(Center)
        ]
        .spacing(16);
        if let Some(e) = self.error {
            body = body.push(label(e, 15, p.danger)).push(
                row![
                    p.text_action(label("Huỷ", 14, p.muted), msg(Cancel)),
                    gap(),
                    p.btn(label("Thoát", 14, p.ink), msg(Close), p.next),
                    self.choice.map(|_| {
                        submission_ui::primary(p, "Thử lại", msg(Confirm))
                            .on_press_maybe((!busy).then_some(msg(Confirm)))
                    })
                ]
                .spacing(10)
                .align_y(Center),
            );
        } else if self.running {
            body = body.push(label("Đang đăng xuất…", 15, p.muted));
        } else if let Some(c) = self.choice {
            let detail = match c {
                Choice::Clear => {
                    "Xoá tất cả phiên Courses, phiên Portal, liên kết Google Calendar và Classroom, tài liệu đã tải, việc cá nhân, dữ liệu học tập, thông báo, tin đã lưu, quyền AI và tuỳ chỉnh đồng bộ trên máy. Không gỡ ứng dụng. Không thể hoàn tác."
                }
                Choice::All => {
                    "Xoá mọi phiên Courses, phiên Portal, liên kết Google Calendar và Classroom, dữ liệu bài tập, lịch thi, lựa chọn ca thi và thông báo liên quan. Tắt kết nối AI. Giữ tài liệu đã tải, việc cá nhân và tin trường."
                }
                Choice::Site(_) => {
                    "Xoá phiên đã chọn và thông báo liên quan. Dữ liệu bài tập và lịch thi dùng chung sẽ được tải lại từ các trang còn kết nối khi bạn mở lại Lumus."
                }
            };
            let confirm_btn = if c == Choice::Clear {
                p.danger_btn(
                    label(
                        if busy {
                            "Đang đồng bộ…"
                        } else {
                            "Xác nhận và đóng"
                        },
                        14,
                        if busy { p.muted } else { p.danger },
                    ),
                    msg(Confirm),
                )
                .on_press_maybe((!busy).then_some(msg(Confirm)))
            } else {
                p.btn(
                    label(
                        if busy {
                            "Đang đồng bộ…"
                        } else {
                            "Xác nhận và đóng"
                        },
                        14,
                        if busy { p.muted } else { p.blue },
                    ),
                    msg(Confirm),
                    p.next,
                )
                .on_press_maybe((!busy).then_some(msg(Confirm)))
            };
            body = body
                .push(label(c.name(), 16, p.ink).font(BOLD))
                .push(label(detail, 15, p.ink))
                .push(label(
                    "Lumus sẽ đóng. Phiên trình duyệt và bài trên Courses vẫn còn.",
                    14,
                    p.muted,
                ))
                .push(row![
                    p.text_action(label("Huỷ", 14, p.ink), msg(Cancel)),
                    gap(),
                    confirm_btn
                ]);
        } else {
            body = body.push(label("Trang Courses đã kết nối", 16, p.ink).font(BOLD));
            if let Some(rows) = &self.labels {
                if rows.is_empty() {
                    body = body.push(label(
                        "Chưa kết nối trang nào. Chọn Kết nối trong Cài đặt để đăng nhập.",
                        14,
                        p.muted,
                    ));
                } else {
                    let connections = rows
                        .iter()
                        .map(|(s, id)| {
                            let content = row![
                                icon("user", 16, p.muted),
                                label(s.name, 15, p.ink).font(BOLD),
                                label(id.clone(), 14, p.muted),
                                gap(),
                                label("Đăng xuất", 14, p.blue)
                            ]
                            .align_y(Center)
                            .spacing(10);
                            p.settings_btn(content, msg(Ask(Choice::Site(*s))))
                                .padding([14, 16])
                                .width(Fill)
                                .into()
                        })
                        .collect();
                    body = body.push(p.rows(connections));
                }
            } else {
                body = body.push(label("Đang kiểm tra tài khoản…", 14, p.muted));
            }
            let actions = [
                (Choice::All, "logout", "Giữ việc cá nhân và tin đã lưu."),
                (
                    Choice::Clear,
                    "trash",
                    "Xoá cả việc cá nhân và tin đã lưu. Giữ lại ứng dụng.",
                ),
            ]
            .into_iter()
            .map(|(c, symbol, detail)| {
                let color = if c == Choice::Clear { p.danger } else { p.ink };
                let content = row![
                    icon(symbol, 17, color),
                    column![
                        label(c.name(), 14, color).font(BOLD),
                        label(detail, 13, p.muted)
                    ]
                    .width(Fill)
                    .spacing(4),
                    icon("right", 16, p.muted)
                ]
                .spacing(10)
                .align_y(Center);
                p.settings_btn(content, msg(Ask(c)))
                    .padding([12, 16])
                    .width(Fill)
                    .into()
            })
            .collect();
            body = body
                .push(materials.storage(p))
                .push(label("Trên máy này", 16, p.ink).font(BOLD))
                .push(p.rows(actions));
        }
        task_page(p, body)
    }
}

#[test]
fn account_actions_are_scoped_and_preview_never_logs_out() {
    assert_eq!(
        masked(&serde_json::json!({"username":"24123456@example.org"})),
        "••••456"
    );
    assert!(history_file("reminders-hcmus-123.json"));
    assert!(!history_file("personal-123.json"));
    let n = (
        0,
        "Lab".into(),
        String::new(),
        format!("{}/mod/assign/", SITES[0].url),
        String::new().into(),
    );
    assert!(belongs(&n, Choice::Site(SITES[0])));
    assert!(!belongs(&n, Choice::Site(SITES[1])));
    let mut app = App::new(true).0;
    app.page = Page::Settings;
    for a in [Action::Open, Action::Ask(Choice::Clear), Action::Confirm] {
        let _ = app.update(msg(a));
    }
    assert!(app.accounts.is_none());
}

// A child process, so the real profile and keyring stay out of reach.
#[cfg(target_os = "linux")]
#[test]
fn only_a_full_wipe_forgets_completed_work() {
    const CHILD: &str = "LUMUS_TEST_WIPE_DIR";
    if let Some(root) = std::env::var_os(CHILD) {
        let root = std::path::PathBuf::from(root);
        assert!(platform::config_dir().starts_with(&root));
        let file = platform::data_dir().join("completed.json");
        assert!(file.starts_with(&root));
        agenda::set_completed("d:fit:7".into(), true).unwrap();
        // The missing keyring makes both report an error after the files are handled.
        let _ = purge_inner(Choice::All);
        assert!(file.exists());
        let _ = purge_inner(Choice::Clear);
        assert!(!file.exists());
        fs::write(root.join("verified"), b"ok").unwrap();
        return;
    }
    let root = std::env::temp_dir().join(format!("lumus-wipe-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "ui::accounts::only_a_full_wipe_forgets_completed_work",
        ])
        .env(CHILD, &root)
        .env("HOME", &root)
        .env("XDG_CONFIG_HOME", root.join("config"))
        .env("XDG_DATA_HOME", root.join("data"))
        .env("XDG_RUNTIME_DIR", &root)
        .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent")
        .status()
        .unwrap();
    let verified = root.join("verified").exists();
    fs::remove_dir_all(root).unwrap();
    assert!(status.success() && verified);
}

#[test]
fn purge_failure_unlocks_panel_and_allows_retry_or_close() {
    let mut app = App::new(true).0;
    app.page = Page::Settings;
    let _ = app.account_action(Action::Open);
    let _ = app.account_action(Action::Ask(Choice::Clear));
    app.accounts.as_mut().unwrap().running = true;
    let _ = app.account_action(Action::Finished(Err("Lỗi thử")));
    let panel = app.accounts.as_ref().unwrap();
    assert!(!panel.locked());
    assert_eq!(panel.error, Some("Lỗi thử"));
    app.preview = false;
    app.busy = false;
    // Drop the unpolled worker task: retrying starts running again cleanly.
    let _ = app.account_action(Action::Confirm);
    let panel = app.accounts.as_ref().unwrap();
    assert!(panel.locked());
    assert!(panel.error.is_none());
    let _ = app.account_action(Action::Finished(Err("Lỗi lần hai")));
    assert!(!app.accounts.as_ref().unwrap().locked());
    let _ = app.account_action(Action::Close);
    assert!(app.accounts.is_none());
}
