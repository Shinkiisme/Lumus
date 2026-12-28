// The window's frame: the left sidebar with the five places, and the search field that also
// opens Hỏi Lumus.
use super::*;
use iced::widget::{column, row, tooltip};

pub(super) const SIDE: f32 = 200.;
pub(super) const SIDE_NARROW: f32 = 64.;
// Below this window width the sidebar keeps only its icons.
pub(super) const NARROW: f32 = 940.;
const MENU: f32 = 320.;

impl App {
    pub(super) fn narrow(&self) -> bool {
        self.width < NARROW
    }
    pub(super) fn side_width(&self) -> f32 {
        if self.narrow() { SIDE_NARROW } else { SIDE }
    }
    // Deadlines and personal tasks still waiting, as the Deadline list counts them.
    fn pending_count(&self) -> usize {
        self.items
            .iter()
            .filter(|i| self.visible(i) && self.display_status(i) != Status::Submitted)
            .count()
    }
    #[allow(clippy::too_many_arguments)]
    fn nav_item(
        &self,
        p: Colors,
        symbol: &'static str,
        name: &'static str,
        count: usize,
        dot: bool,
        on: bool,
        msg: Msg,
        hint: String,
    ) -> El<'static> {
        let narrow = self.narrow();
        let ink = if on { p.ink } else { p.muted };
        let mark = || {
            container(container(space()).width(8).height(8).style(move |_| {
                panel(p.blue, 4).border(border::rounded(4).width(1.5).color(p.side))
            }))
        };
        let content: El<'static> = if narrow {
            let mut inner = stack![container(icon(symbol, 20, ink)).center(36)];
            if dot || count > 0 {
                inner = inner.push(mark().align_right(36).padding([5, 5]));
            }
            inner.into()
        } else {
            row![
                stack![container(icon(symbol, 18, ink)).center_y(36)]
                    .extend(dot.then(|| mark().padding(padding::left(12).top(6)).into())),
                label(name, 14, ink)
                    .font(if on { BOLD } else { FONT })
                    .width(Fill),
                (count > 0).then(|| label(count.to_string(), 13, p.muted)),
            ]
            .spacing(10)
            .align_y(Center)
            .into()
        };
        let item = button(content)
            .width(if narrow {
                iced::Length::Fixed(40.)
            } else {
                Fill
            })
            .padding(if narrow { [0, 2] } else { [0, 10] })
            .on_press(msg)
            .style(move |_, status| button::Style {
                background: (on
                    || matches!(status, button::Status::Hovered | button::Status::Pressed))
                .then(|| {
                    if on {
                        p.hover
                    } else {
                        p.hover.scale_alpha(0.6)
                    }
                    .into()
                }),
                text_color: ink,
                border: border::rounded(8),
                ..Default::default()
            });
        if narrow || !hint.is_empty() {
            let caption = container(label(
                if narrow {
                    if hint.is_empty() {
                        name.to_owned()
                    } else {
                        format!("{name} ({hint})")
                    }
                } else {
                    hint
                },
                12,
                p.ink,
            ))
            .padding([4, 8])
            .style(move |_| panel(p.paper, 8).border(border::rounded(8).width(1).color(p.line)));
            tooltip(item, caption, tooltip::Position::Right)
                .gap(6)
                .into()
        } else {
            item.into()
        }
    }

    // The text field that searches the page and asks Lumus.
    pub(super) fn search_field(&self, p: Colors) -> El<'_> {
        let has_query = !self.query.is_empty();
        let input = text_input("Tìm hoặc hỏi", &self.query)
            .on_input(Msg::Search)
            .on_submit(Msg::SearchSubmit)
            .id("search")
            .size(14)
            .padding(iced::Padding {
                top: 8.,
                right: 28.,
                bottom: 8.,
                left: 32.,
            })
            .style(p.input_style(false));
        let trailing: El<'_> = if has_query {
            p.tip(
                p.btn(
                    icon("close", 12, p.muted),
                    Msg::Search(String::new()),
                    CLEAR,
                )
                .padding([4, 5]),
                "Xoá tìm kiếm (Esc)",
            )
        } else {
            container(label("/", 13, p.muted))
                .padding(padding::right(6))
                .into()
        };
        stack![
            input,
            container(icon("search", 15, p.muted))
                .padding(padding::left(10))
                .center_y(Fill),
            container(trailing)
                .padding(padding::right(5))
                .center_y(Fill)
                .align_right(Fill),
        ]
        .into()
    }

    pub(super) fn sidebar(&self, p: Colors) -> El<'_> {
        let narrow = self.narrow();
        let live = self.preview || self.ready();
        let agenda = self.page == Page::Agenda;
        let logo = svg(LOGO.clone()).width(26).height(26);
        let brand: El<'_> = if narrow {
            container(logo).center_x(40).center_y(32).into()
        } else {
            container(
                row![logo, label("Lumus", 16, p.ink).font(BOLD)]
                    .spacing(10)
                    .align_y(Center),
            )
            .padding([0, 8])
            .center_y(32)
            .into()
        };
        let mut top = column![brand, space().height(12)].spacing(2);
        if live {
            top = top
                .push(if narrow {
                    self.nav_item(
                        p,
                        "search",
                        "Tìm hoặc hỏi",
                        0,
                        false,
                        self.search_open,
                        Msg::Focus,
                        "/".into(),
                    )
                } else {
                    self.search_field(p)
                })
                .push(space().height(10));
        }
        let mut places = column![].spacing(2);
        if live {
            for (n, &(section, symbol, name)) in SECTIONS.iter().enumerate() {
                let count = if section == ASSIGNMENTS {
                    self.pending_count()
                } else {
                    0
                };
                let key = format!(
                    "{}{}",
                    if cfg!(target_os = "macos") {
                        "⌘"
                    } else {
                        "Ctrl+"
                    },
                    n + 1
                );
                places = places.push(self.nav_item(
                    p,
                    symbol,
                    name,
                    // Icons alone have no room for a number.
                    if narrow { 0 } else { count },
                    false,
                    agenda && self.section == section,
                    Msg::Section(section),
                    if narrow { key } else { String::new() },
                ));
            }
        }
        let places: El<'_> = if self.guide.step == 5 {
            let t = self.step_progress();
            container(places)
                .padding(4)
                .style(move |_| {
                    panel(p.tint.scale_alpha(t), 12)
                        .border(border::rounded(12).width(2).color(p.blue.scale_alpha(t)))
                })
                .into()
        } else {
            places.into()
        };
        let unread = self
            .notices
            .iter()
            .filter(|n| !self.read.contains(&notice_key(n)))
            .count();
        let bottom = column![
            self.nav_item(
                p,
                "bell",
                "Thông báo",
                unread,
                false,
                self.page == Page::Inbox,
                Msg::Inbox,
                String::new(),
            ),
            self.nav_item(
                p,
                "gear",
                "Cài đặt",
                0,
                self.update.version().is_some(),
                self.page == Page::Settings,
                Msg::Settings,
                if narrow {
                    cmd!(",").into()
                } else {
                    String::new()
                },
            ),
        ]
        .spacing(2);
        let content = column![top, places, space().height(Fill), bottom].padding([16, 12]);
        container(content)
            .width(self.side_width())
            .height(Fill)
            .style(move |_| panel(p.side, 0))
            .into()
    }

    // Suggestions for what is typed, ending with the question for Lumus. With the icons-only
    // sidebar the field itself floats here too.
    pub(super) fn search_layer(&self, p: Colors) -> Option<El<'_>> {
        let narrow = self.narrow();
        if self.suggestion.is_none() && !(narrow && self.search_open) {
            return None;
        }
        // Only the pages that list deadlines suggest them; elsewhere the page itself filters.
        let lists = matches!(self.section, TODAY | ASSIGNMENTS) && self.page == Page::Agenda;
        let width = if lists || narrow { MENU } else { SIDE - 24. };
        let mut layer = column![].spacing(4).width(width);
        if narrow {
            layer = layer.push(self.search_field(p));
        }
        if let Some(index) = self.suggestion {
            let rows = if lists { self.suggestions() } else { vec![] };
            let selected = index.min(rows.len());
            let mut list = Column::new().spacing(2).width(Fill);
            if lists && rows.is_empty() {
                list =
                    list.push(container(label("Không có gợi ý phù hợp", 13, p.muted)).padding(8));
            }
            let count = rows.len();
            for (n, i) in rows.into_iter().enumerate() {
                let line = |s, size, color| {
                    container(label(s, size, color).wrapping(text::Wrapping::None))
                        .width(Fill)
                        .clip(true)
                };
                let due = if i.due.date() == self.now.date() {
                    i.due.format("Hôm nay %H:%M").to_string()
                } else {
                    i.due.format("%d/%m").to_string()
                };
                let right = match i.status {
                    Status::Submitted => format!("Đã nộp, {due}"),
                    Status::Draft => format!("Bản nháp, {due}"),
                    _ => due,
                };
                let content = column![
                    line(&i.title, 14, p.ink),
                    row![line(&i.course, 12, p.muted), label(right, 12, p.muted)].spacing(6)
                ]
                .spacing(2);
                list = list.push(
                    p.btn(
                        content,
                        Msg::Detail(i.key()),
                        if n == selected { p.tint } else { CLEAR },
                    )
                    .padding(8)
                    .width(Fill),
                );
            }
            let ask = label(format!("Hỏi Lumus: {}", self.query), 14, p.blue)
                .wrapping(text::Wrapping::None);
            list = list.push(
                p.btn(
                    container(ask).width(Fill).clip(true),
                    Msg::Insight(intelligence_ui::Action::FromSearch),
                    if selected == count { p.tint } else { CLEAR },
                )
                .padding(8)
                .width(Fill),
            );
            layer = layer.push(opaque(container(list).padding(6).style(move |_| {
                panel(p.paper, 12).border(border::rounded(12).width(1).color(p.line))
            })));
        }
        let (left, top) = if narrow {
            (SIDE_NARROW + 8., 58.)
        } else {
            (12., 100.)
        };
        let place = container(layer).padding(padding::left(left).top(top));
        // A click beside the menu dismisses it; the sidebar stays clickable.
        let outside = container(opaque(
            mouse_area(space().width(Fill).height(Fill)).on_press(Msg::DismissSuggestions),
        ))
        .padding(padding::left(self.side_width()));
        Some(stack![outside, place].into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sidebar_order_matches_the_shortcuts() {
        let names: Vec<_> = SECTIONS.iter().map(|s| s.2).collect();
        assert_eq!(
            names,
            ["Hôm nay", "Deadline", "Lịch", "Môn học", "Tin trường"]
        );
        // "Lịch" is the exam page, so links and the saved last tab keep working.
        assert_eq!(SECTIONS[2].0, EXAMS);
        assert_eq!(preferences("exams", "").0, EXAMS);
    }

    #[test]
    fn narrow_windows_keep_only_the_icons_and_slash_opens_the_field() {
        let (mut app, _) = App::new(true);
        app.width = 1000.;
        assert_eq!(app.side_width(), SIDE);
        app.width = 939.;
        assert_eq!(app.side_width(), SIDE_NARROW);
        let _ = app.update(Msg::Focus);
        assert!(app.search_open);
        let _ = app.update(Msg::DismissSuggestions);
        assert!(!app.search_open);
    }

    #[test]
    fn the_last_suggestion_asks_lumus() {
        let (mut app, _) = App::new(true);
        let _ = app.update(Msg::Section(ASSIGNMENTS));
        let _ = app.update(Msg::Search("Lab".into()));
        for _ in 0..9 {
            let _ = app.update(Msg::MoveSuggestion(1));
        }
        assert_eq!(app.suggestion, Some(app.suggestions().len()));
        let _ = app.update(Msg::ChooseSuggestion);
        assert!(app.insight.active() && app.detail.is_none());
    }
}
