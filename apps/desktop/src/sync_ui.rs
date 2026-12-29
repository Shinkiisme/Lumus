// Connected-first sync card and single floating hub modal for Settings.
use super::*;
use iced::widget::column;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Source {
    Courses,
    Classroom,
    GoogleCalendar,
    Portal,
}

impl Source {
    fn title(self, studies: &Studies) -> &'static str {
        match self {
            Self::Courses => "Courses HCMUS",
            Self::Classroom => "Google Classroom",
            Self::GoogleCalendar => "Google Calendar",
            Self::Portal if studies.is_fit_ctda() => "Portal CTĐA · CNTT",
            Self::Portal => "Portal HCMUS",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Modal {
    Catalog,
    Source(Source),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    Open(Modal),
    Close,
}

pub(super) struct SourceSummary {
    pub source: Source,
    pub title: &'static str,
    pub description: &'static str,
    pub summary: String,
    pub icon: &'static str,
    pub connected: bool,
    pub visible_in_card: bool,
    pub alert: bool,
    pub available: bool,
}

impl App {
    pub(super) fn sync_summaries(&self) -> Vec<SourceSummary> {
        let sites = self.sites();
        let active_enabled = sites.iter().any(|&s| !self.off.contains(&s));
        let expired_any = sites
            .iter()
            .any(|&s| self.uses(s) && self.expired.contains(&s));
        let signed_in_sites: Vec<Site> = sites
            .iter()
            .copied()
            .filter(|&s| self.uses(s) && !self.disconnected.contains(&s))
            .collect();
        let has_data = self.preview
            || self.synced.is_some()
            || self.items.iter().any(|i| SITES.contains(&i.site));
        let courses_connected =
            self.preview || (active_enabled && has_data && !signed_in_sites.is_empty());
        let courses_alert = expired_any || self.error.is_some();
        let courses_visible = courses_connected || self.connecting.is_some() || courses_alert;
        let courses_summary = if let Some(site) = self.connecting {
            format!("Đang chờ đăng nhập {}…", site.name)
        } else if expired_any {
            "Phiên hết hạn — cần đăng nhập lại".into()
        } else if self.error.is_some() {
            "Chưa đồng bộ được".into()
        } else if self.preview {
            "FIT, HCMUS · Dữ liệu mẫu".into()
        } else if courses_connected {
            let names = signed_in_sites
                .iter()
                .map(|s| s.name)
                .collect::<Vec<_>>()
                .join(", ");
            let count = self
                .items
                .iter()
                .filter(|i| signed_in_sites.contains(&i.site) && today::keep(i, self.now))
                .count();
            format!("{names} · {count} bài")
        } else {
            "Chưa kết nối trang Courses nào".into()
        };

        let class_available = !self.preview && self.ready();
        let class_connected = class_available && self.classroom.connected();
        let class_alert = class_available && (self.classroom.stale() || self.classroom.has_error());
        let class_visible = class_available
            && (class_connected || self.classroom.busy() || self.classroom.has_error());

        let gcal_available = self.preview || (self.ready() && gcal::available());
        let gcal_connected = gcal_available && (self.preview || self.google.is_some());
        let gcal_alert = gcal_available
            && (self.google_error.is_some()
                || self.google.as_ref().is_some_and(|s| s.error.is_some()));
        let gcal_visible = gcal_available
            && (gcal_connected
                || self.google_busy
                || self.google_waiting.is_some()
                || self.google_error.is_some());
        let gcal_summary = if self.google_waiting.is_some() {
            "Đang chờ đăng nhập Google…".into()
        } else if self.google_busy {
            "Đang đồng bộ…".into()
        } else if gcal_alert {
            "Cần kiểm tra lại".into()
        } else if self.preview {
            "42 sự kiện · Dữ liệu mẫu".into()
        } else if let Some(s) = &self.google {
            format!("Đã đồng bộ {} sự kiện", s.events)
        } else {
            "Chưa kết nối".into()
        };

        let portal_available = self.preview || self.ready();
        let has_pdf = !self.preview
            && self.studies.is_fit_ctda()
            && self.school_status(school::Kind::Timetable) == "Mở PDF";
        let portal_connected = portal_available && (self.preview || !self.portal.terms.is_empty());
        let portal_alert = portal_available && self.portal_error.is_some();
        let portal_visible =
            portal_available && (portal_connected || self.portal_busy || portal_alert || has_pdf);
        let portal_summary = if self.portal_busy {
            "Đang lấy từ Portal…".into()
        } else if self.portal_error.is_some() {
            "Chưa lấy được từ Portal".into()
        } else if !self.portal.terms.is_empty() {
            format!(
                "HK {}: {} buổi học, {} ca thi",
                self.portal.terms.join(", "),
                self.portal.classes.len(),
                self.portal.exams.len()
            )
        } else if has_pdf {
            "Đã tải TKB CTĐA (PDF)".into()
        } else {
            "Mỗi học kỳ lấy một lần".into()
        };

        vec![
            SourceSummary {
                source: Source::Courses,
                title: Source::Courses.title(&self.studies),
                description: "Bài tập, môn học, tài liệu và tin diễn đàn",
                summary: courses_summary,
                icon: "book",
                connected: courses_connected,
                visible_in_card: courses_visible,
                alert: courses_alert,
                available: true,
            },
            SourceSummary {
                source: Source::Classroom,
                title: Source::Classroom.title(&self.studies),
                description: "Lớp học, bài tập (kể cả không hạn) và trạng thái nộp",
                summary: self.classroom.summary(),
                icon: "layers",
                connected: class_connected,
                visible_in_card: class_visible,
                alert: class_alert,
                available: class_available,
            },
            SourceSummary {
                source: Source::GoogleCalendar,
                title: Source::GoogleCalendar.title(&self.studies),
                description: "Đồng bộ hai chiều lịch học, lịch thi, hạn nộp và việc riêng",
                summary: gcal_summary,
                icon: "today",
                connected: gcal_connected,
                visible_in_card: gcal_visible,
                alert: gcal_alert,
                available: gcal_available,
            },
            SourceSummary {
                source: Source::Portal,
                title: Source::Portal.title(&self.studies),
                description: "Thời khoá biểu chính thức và lịch thi theo kỳ",
                summary: portal_summary,
                icon: "clock",
                connected: portal_connected,
                visible_in_card: portal_visible,
                alert: portal_alert,
                available: portal_available,
            },
        ]
    }

    pub(super) fn sync_card(&self, p: Colors) -> El<'static> {
        let short = self.short_settings();
        let row_pad = [self.settings_pad().min(12), 14];
        let summaries = self.sync_summaries();
        let status = if self.preview {
            Some("Dữ liệu mẫu, 18:30".into())
        } else if self.busy || self.classroom.busy() || self.google_busy {
            Some("Đang đồng bộ…".into())
        } else {
            self.synced
                .or_else(|| self.classroom.updated())
                .map(|t| self.updated(t))
        };
        let mut head = row![label("Đồng bộ", 16, p.ink).font(BOLD), gap()]
            .padding([0, 14])
            .align_y(Center);
        if let Some(text) = status {
            head = head.push(label(text, 12, p.muted));
        }

        let mut rows: Vec<El<'static>> = summaries
            .iter()
            .filter(|s| s.visible_in_card)
            .map(|s| {
                let dot_color = if s.alert { p.danger } else { p.blue };
                let dot = container(space())
                    .width(7)
                    .height(7)
                    .style(move |_| panel(dot_color, 4));
                p.settings_btn(
                    row![
                        icon(s.icon, 16, if s.alert { p.danger } else { p.muted }),
                        column![
                            label(s.title, 14, p.ink),
                            label(
                                s.summary.clone(),
                                12,
                                if s.alert { p.danger } else { p.muted }
                            )
                        ]
                        .spacing(2)
                        .width(Fill),
                        dot,
                        icon("right", 16, p.muted),
                    ]
                    .spacing(10)
                    .align_y(Center),
                    Msg::SyncHub(Action::Open(Modal::Source(s.source))),
                )
                .padding(row_pad)
                .width(Fill)
                .into()
            })
            .collect();

        if rows.is_empty() {
            rows.push(
                container(label(
                    "Chưa kết nối nguồn nào. Bấm “Thêm nguồn” để bắt đầu.",
                    13,
                    p.muted,
                ))
                .padding([12, 14])
                .width(Fill)
                .into(),
            );
        }

        if self.preview || self.ready() {
            let unconnected = summaries
                .iter()
                .filter(|s| s.available && !s.connected)
                .count();
            let add_label = if unconnected > 0 {
                format!("Thêm nguồn ({unconnected})")
            } else {
                "Thêm nguồn".into()
            };
            rows.push(
                container(
                    row![
                        label(
                            format!("Tự làm mới mỗi {} phút", self.sync_minutes),
                            12,
                            p.muted,
                        ),
                        gap(),
                        p.btn(
                            row![
                                icon("plus", 14, p.blue),
                                label(add_label, 13, p.blue).font(BOLD)
                            ]
                            .spacing(6)
                            .align_y(Center),
                            Msg::SyncHub(Action::Open(Modal::Catalog)),
                            p.tint,
                        )
                        .padding([6, 10]),
                    ]
                    .spacing(8)
                    .align_y(Center),
                )
                .padding([row_pad[0].min(10), 14])
                .width(Fill)
                .into(),
            );
        }

        column![head, p.settings_group(rows)]
            .spacing(if short { 6 } else { 10 })
            .into()
    }

    pub(super) fn sync_modal_view(&self, p: Colors, modal: Modal) -> El<'_> {
        let summaries = self.sync_summaries();
        let header: El<'static> = match modal {
            Modal::Catalog => row![
                label("Thêm nguồn đồng bộ", 18, p.ink).font(BOLD),
                gap(),
                p.tip(
                    p.small_square("close", Msg::SyncHub(Action::Close)),
                    "Đóng (Esc)"
                )
            ]
            .spacing(8)
            .align_y(Center)
            .into(),
            Modal::Source(source) => {
                let mut bar = Row::new().spacing(8).align_y(Center);
                if self.guide.step == 0 {
                    bar = bar.push(p.tip(
                        p.small_square("left", Msg::SyncHub(Action::Open(Modal::Catalog))),
                        "Tất cả nguồn",
                    ));
                }
                bar = bar.push(label(source.title(&self.studies), 18, p.ink).font(BOLD));
                bar = bar.push(gap());
                if self.guide.step == 0 {
                    bar = bar.push(p.tip(
                        p.small_square("close", Msg::SyncHub(Action::Close)),
                        "Đóng (Esc)",
                    ));
                }
                bar.into()
            }
        };

        let body: El<'_> = match modal {
            Modal::Catalog => {
                let group = |heading: &'static str, targets: &[Source]| -> Option<El<'static>> {
                    let items: Vec<El<'static>> = summaries
                        .iter()
                        .filter(|s| s.available && targets.contains(&s.source))
                        .map(|s| {
                            let trailing: El<'static> = if s.connected {
                                row![label("Đã kết nối", 12, p.muted), icon("right", 16, p.muted)]
                                    .spacing(6)
                                    .align_y(Center)
                                    .into()
                            } else {
                                row![
                                    label("Kết nối", 13, p.blue).font(BOLD),
                                    icon("right", 16, p.blue)
                                ]
                                .spacing(4)
                                .align_y(Center)
                                .into()
                            };
                            p.settings_btn(
                                row![
                                    icon(s.icon, 18, if s.alert { p.danger } else { p.muted }),
                                    column![
                                        label(s.title, 14, p.ink).font(BOLD),
                                        label(s.description, 12, p.muted)
                                    ]
                                    .spacing(2)
                                    .width(Fill),
                                    trailing
                                ]
                                .spacing(10)
                                .align_y(Center),
                                Msg::SyncHub(Action::Open(Modal::Source(s.source))),
                            )
                            .padding([12, 14])
                            .width(Fill)
                            .into()
                        })
                        .collect();
                    (!items.is_empty()).then(|| {
                        column![
                            label(heading, 13, p.muted).font(BOLD),
                            p.settings_group(items)
                        ]
                        .spacing(6)
                        .into()
                    })
                };
                column![
                    group("Học tập", &[Source::Courses, Source::Classroom]),
                    group("Lịch & Trường", &[Source::GoogleCalendar, Source::Portal]),
                ]
                .spacing(14)
                .into()
            }
            Modal::Source(Source::Courses) => self.courses_sync_content(p).into(),
            Modal::Source(Source::Classroom) => self.classroom.modal_body(p),
            Modal::Source(Source::GoogleCalendar) => self.google_section(p, 12),
            Modal::Source(Source::Portal) => self.portal_section(p, 12),
        };

        let scroll = vertical_scroll(p, container(body).padding(padding::right(6)).width(Fill))
            .height(iced::Length::Shrink);
        let mut sheet = column![
            header,
            container(scroll).max_height((self.height - 150.).clamp(240., 540.))
        ]
        .spacing(14)
        .width(Fill);
        if (2..=4).contains(&self.guide.step) {
            sheet = sheet.push(line(p.line)).push(self.setup_hint(p));
        }
        container(sheet)
            .padding(18)
            .width(Fill)
            .style(move |_| panel(p.paper, 16).border(border::rounded(16).width(1).color(p.line)))
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sync_summaries_hide_unconnected_but_keep_alerts_and_busy_sources() {
        let (mut app, _) = App::new(true);
        app.preview = false;
        app.studies.faculty = Some(FACULTIES[1]);
        app.off = SITES.to_vec();
        app.items.clear();
        app.synced = None;
        app.portal = portal::Data::default();
        app.google = None;

        let initial = app.sync_summaries();
        assert!(initial.iter().all(|s| !s.visible_in_card));
        assert!(
            initial
                .iter()
                .filter(|s| s.available && !s.connected)
                .count()
                >= 3
        );

        let site = app.sites()[0];
        app.expired.push(site);
        app.off.clear();
        let after = app.sync_summaries();
        let courses = after.iter().find(|s| s.source == Source::Courses).unwrap();
        assert!(courses.visible_in_card);
        assert!(courses.alert);

        app.portal_busy = true;
        let busy = app.sync_summaries();
        let portal = busy.iter().find(|s| s.source == Source::Portal).unwrap();
        assert!(portal.visible_in_card);
        assert!(!portal.connected);
    }

    #[test]
    fn escape_closes_sync_modal_without_leaving_settings() {
        let (mut app, _) = App::new(true);
        app.page = Page::Settings;
        app.under = Page::Agenda;
        app.sync_modal = Some(Modal::Catalog);

        let _ = app.update(Msg::Escape);
        assert_eq!(app.page, Page::Settings);
        assert!(!app.popup.value());

        app.sync_modal = Some(Modal::Source(Source::Courses));
        let _ = app.update(Msg::Close);
        assert_eq!(app.page, Page::Settings);
    }

    #[test]
    fn guide_steps_open_matching_sync_modal_and_close_when_leaving() {
        let (mut app, _) = App::new(true);
        app.guide.step = 2;
        app.setup_page();
        assert_eq!(app.sync_modal, Some(Modal::Source(Source::Courses)));

        app.guide.step = 3;
        app.setup_page();
        assert_eq!(app.sync_modal, Some(Modal::Source(Source::Portal)));

        app.guide.step = 4;
        app.setup_page();
        assert_eq!(app.sync_modal, Some(Modal::Source(Source::GoogleCalendar)));

        app.guide.step = 5;
        app.setup_page();
        assert_eq!(app.sync_modal, None);
    }

    #[test]
    fn open_sync_modal_reaches_full_opacity_switches_in_place_and_closes_on_escape() {
        let (mut app, _) = App::new(true);
        app.page = Page::Settings;
        app.under = Page::Agenda;

        let _ = app.update(Msg::SyncHub(Action::Open(Modal::Catalog)));
        assert_eq!(app.sync_modal, Some(Modal::Catalog));

        let _ = app.update(Msg::Frame(app.frame + Duration::from_millis(FADE)));
        assert_eq!(app.popup.interpolate(0., 1., app.frame), 1.);

        let _ = app.update(Msg::SyncHub(Action::Open(Modal::Source(Source::Courses))));
        assert_eq!(app.sync_modal, Some(Modal::Source(Source::Courses)));

        let _ = app.update(Msg::Escape);
        let _ = app.update(Msg::Frame(app.frame + Duration::from_millis(FADE)));
        assert_eq!(app.sync_modal, None);
        assert_eq!(app.page, Page::Settings);
    }
}
