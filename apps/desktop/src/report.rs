// Session-only drafts. A snapshot belongs to one result, even if a sync changes the page.
use super::*;
use crate::ai_feedback::{self, Place, Report};
use iced::widget::column;
use std::collections::HashMap;

#[derive(Clone)]
pub(super) struct ResultInfo {
    place: Place,
    key: String,
    how: String,
    content: String,
    link: String,
}
impl ResultInfo {
    pub(super) fn new(
        place: Place,
        id: impl std::fmt::Display,
        how: &str,
        content: String,
    ) -> Self {
        debug_assert!(Place::ALL.contains(&place));
        Self {
            place,
            key: format!("{}/{id}", place.code()),
            how: how.into(),
            content,
            link: String::new(),
        }
    }
    pub(super) fn public(mut self, link: &str) -> Self {
        if news::is_school_link(link)
            && let Ok(mut url) = reqwest::Url::parse(link)
        {
            url.set_query(None);
            url.set_fragment(None);
            self.link = url.into();
        }
        self
    }
    pub(super) fn change(a: &adjust::Adjust) -> Self {
        let place = if a.kind == adjust::Kind::Due {
            Place::Deadline
        } else {
            Place::Schedule
        };
        Self::new(
            place,
            &a.id,
            if a.auto { "tự thêm" } else { "đề xuất" },
            format!("{} {}\n{}", a.name, a.summary(), a.quote),
        )
        .public(&a.link)
    }
    pub(super) fn card(n: &Notice, c: &reminders::grouping::Card, group: bool) -> Self {
        let how = if group {
            "gộp tin"
        } else if c.actions.iter().any(|a| a.0 == "undo") {
            "tự thêm"
        } else {
            "đề xuất"
        };
        let place = if group { Place::Group } else { Place::Deadline };
        let content = if group {
            format!(
                "{}\n{}",
                n.2,
                c.sources
                    .iter()
                    .map(|s| s.0.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        } else {
            format!("{}\nHạn {}\n{}", n.2, c.due, c.quote)
        };
        Self::new(place, &c.group, how, content).public(&n.3)
    }
}
#[derive(Clone)]
pub(super) enum Action {
    Open(Box<ResultInfo>),
    Choose(&'static str),
    Note(String),
    Attach(bool),
    Cancel,
    Send,
    Done(Result<()>),
}
impl std::fmt::Debug for Action {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Report")
    }
}
#[derive(Default)]
pub(super) struct Reports {
    drafts: HashMap<String, Draft>,
    pub(super) after: Option<(Page, Section, ResultInfo)>,
}
struct Draft {
    result: ResultInfo,
    choice: &'static str,
    note: String,
    attach: bool,
    status: Status,
}
#[derive(Clone, Copy, PartialEq)]
enum Status {
    Editing,
    Sending,
    Failed,
    Sent,
}
impl Draft {
    fn body(&self) -> Option<String> {
        ai_feedback::text(
            self.result.place,
            self.choice,
            &Report {
                how: &self.result.how,
                public_link: &self.result.link,
                note: if self.choice == "other" {
                    &self.note
                } else {
                    ""
                },
                content: if self.attach {
                    &self.result.content
                } else {
                    ""
                },
            },
        )
    }
}
impl Reports {
    pub(super) fn open(&mut self, info: ResultInfo) {
        self.drafts.entry(info.key.clone()).or_insert(Draft {
            result: info,
            choice: "",
            note: String::new(),
            attach: false,
            status: Status::Editing,
        });
    }
    // A send is the only transition which returns a body to the worker.
    fn edit(&mut self, key: &str, action: Action) -> Option<String> {
        if let Action::Open(info) = action {
            self.open(*info);
            return None;
        }
        let d = self.drafts.get_mut(key)?;
        if d.status == Status::Sending {
            if let Action::Done(sent) = action {
                d.status = if sent.is_ok() {
                    d.note.clear();
                    d.result.content.clear();
                    Status::Sent
                } else {
                    Status::Failed
                };
            }
            return None;
        }
        if d.status == Status::Sent {
            return None;
        }
        match action {
            Action::Choose(code) => {
                d.choice = code;
                d.status = Status::Editing;
            }
            Action::Note(note) => d.note = note.chars().take(300).collect(),
            Action::Attach(on) => d.attach = on,
            Action::Cancel => {
                self.drafts.remove(key);
            }
            Action::Send => {
                let body = d.body()?;
                d.status = Status::Sending;
                return Some(body);
            }
            _ => {}
        }
        None
    }
    pub(super) fn visible(&self, result: &ResultInfo) -> bool {
        self.drafts.contains_key(&result.key)
    }
    pub(super) fn view(&self, p: Colors, info: ResultInfo) -> El<'static> {
        let key = info.key.clone();
        let msg = |action| Msg::Report(key.clone(), action);
        let action = |label: &'static str, action, ink, bg, r: u32| {
            let m = msg(action);
            hatch::focusable(
                p,
                p.rounded_btn(
                    container(sized(label, 14., ink).font(MEDIUM)).center_y(34),
                    m.clone(),
                    bg,
                    r,
                )
                .padding([0, if bg == CLEAR { 2 } else { 12 }]),
                m,
                r as f32,
            )
        };
        let Some(d) = self.drafts.get(&key) else {
            let label = if info.place == Place::Missed {
                "Lumus bỏ sót điều gì?"
            } else {
                "Chưa đúng"
            };
            return action(label, Action::Open(Box::new(info)), p.muted, CLEAR, 8);
        };
        match d.status {
            Status::Sent => return label("Đã gửi. Cảm ơn bạn!", 14, p.muted).into(),
            Status::Sending => return label("Đang gửi…", 14, p.muted).into(),
            _ => {}
        }
        let mut choices = Row::new().spacing(6);
        for reason in info.place.reasons() {
            let selected = d.choice == reason.code;
            choices = choices.push(action(
                reason.label,
                Action::Choose(reason.code),
                if selected { p.on_blue } else { p.ink },
                if selected { p.blue } else { p.soft },
                17,
            ));
        }
        let mut body = column![
            label(info.place.question(), 15, p.ink).font(BOLD),
            choices.wrap().vertical_spacing(6)
        ]
        .width(Fill)
        .spacing(8)
        .padding([6, 0]);
        if d.choice == "other" {
            let id = key.clone();
            body = body.push(
                text_input("Bạn muốn nói thêm gì?", &d.note)
                    .on_input(move |note| Msg::Report(id.clone(), Action::Note(note)))
                    .padding(8)
                    .size(14)
                    .style(p.input_style(false)),
            );
        }
        let mut buttons = Row::new().spacing(12).align_y(Center);
        if !d.choice.is_empty() {
            let toggle = msg(Action::Attach(!d.attach));
            let id = key.clone();
            let check = checkbox(d.attach)
                .label("Gửi kèm nội dung này")
                .size(18)
                .text_size(14)
                .style(p.checkbox_style())
                .on_toggle(move |v| Msg::Report(id.clone(), Action::Attach(v)));
            body = body.push(hatch::focusable(p, check, toggle, 4.));
            if d.attach
                && let Some(content) = d.body()
            {
                body = body.push(label(content, 14, p.ink));
            }
            if d.status == Status::Failed {
                body = body.push(label(
                    "Không gửi được. Kiểm tra kết nối rồi thử lại.",
                    14,
                    p.danger,
                ));
            }
            buttons = buttons.push(action(
                if d.status == Status::Failed {
                    "Thử lại"
                } else {
                    "Gửi"
                },
                Action::Send,
                p.on_blue,
                p.blue,
                17,
            ));
        }
        body.push(buttons.push(action("Thôi", Action::Cancel, p.muted, CLEAR, 8)))
            .into()
    }
}
impl App {
    pub(super) fn after_report(&self, p: Colors) -> Option<El<'static>> {
        let (page, section, info) = self.reports.after.as_ref()?;
        if self.page != *page || self.section != *section {
            return None;
        }
        let title = info.content.lines().next().unwrap_or_default();
        Some(
            column![
                label(today::shorten(title, 72), 14, p.muted),
                self.reports.view(p, info.clone())
            ]
            .into(),
        )
    }
    pub(super) fn report_action(&mut self, key: String, action: Action) -> Task<Msg> {
        let Some(body) = self.reports.edit(&key, action) else {
            return Task::none();
        };
        if self.preview || cfg!(test) {
            self.reports.edit(&key, Action::Done(Err("Dữ liệu mẫu")));
            return Task::none();
        }
        worker(
            move || feedback::submit(feedback::Kind::Bug, &body, ""),
            move |result| Msg::Report(key.clone(), Action::Done(result)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_send_delivers_a_report_and_failures_preserve_the_choice() {
        let mut sent = Vec::new();
        let mut reports = Reports::default();
        let info = ResultInfo::new(Place::Deadline, 42, "đề xuất", "Hạn riêng".into());
        let key = info.key.clone();
        for a in [
            Action::Open(Box::new(info)),
            Action::Choose("time"),
            Action::Attach(true),
            Action::Attach(false),
        ] {
            assert!(reports.edit(&key, a).is_none());
        }
        let mut fake = |body: String| {
            sent.push(body);
            Err("offline")
        };
        let result = fake(reports.edit(&key, Action::Send).unwrap());
        assert!(reports.edit(&key, Action::Send).is_none());
        reports.edit(&key, Action::Done(result));
        assert_eq!(reports.drafts[&key].choice, "time");
        assert!(!sent[0].contains("Hạn riêng"));
        reports.edit(&key, Action::Attach(true));
        assert!(
            reports
                .edit(&key, Action::Send)
                .unwrap()
                .contains("Hạn riêng")
        );
        reports.edit(&key, Action::Done(Ok(())));
        assert!(reports.edit(&key, Action::Send).is_none());
    }
    #[test]
    fn only_public_post_links_without_credentials_are_sent() {
        let post = |url| {
            ResultInfo::new(Place::Missed, "a", "", String::new())
                .public(url)
                .link
        };
        for private in [
            "https://courses.fit.hcmus.edu.vn/a",
            "https://classroom.google.com/c/a",
            "https://portal.hcmus.edu.vn/a",
            "https://user@hcmus.edu.vn/a",
            "https://drive.google.com/file/x",
            "https://hcmus.edu.vn.invalid/a",
        ] {
            assert!(post(private).is_empty());
        }
        assert_eq!(
            post("https://www.fit.hcmus.edu.vn/tin/123?token=test#x"),
            "https://www.fit.hcmus.edu.vn/tin/123"
        );
    }
}
