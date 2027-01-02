// The window's frame: the bar across the top with the five places, and the search panel that
// also opens Hỏi Lumus.
use super::*;
use iced::widget::{column, row};

// The bar and the air around it; the page starts under it.
pub(super) const BAR: f32 = 76.;
// Below this window width pages keep one column and the detail is a dialog.
pub(super) const NARROW: f32 = 900.;
const EDGE: f32 = 8.;

impl App {
    pub(super) fn narrow(&self) -> bool {
        self.width < NARROW
    }
    // One of the five places in the pill.
    fn place(&self, p: Colors, section: Section, name: &'static str, n: usize) -> El<'static> {
        let on = self.page == Page::Agenda && self.section == section;
        let slim = self.width < 820.;
        let words = sized(
            name,
            if slim { 14.5 } else { 15. },
            if on { p.ink } else { p.muted },
        )
        .font(if on { BOLD } else { MEDIUM })
        .wrapping(text::Wrapping::None);
        let msg = Msg::Section(section);
        let item = button(container(words).center_y(36))
            .padding([0.0, self.place_padding()])
            .on_press(msg.clone())
            .style(move |_, status| button::Style {
                background: (!on
                    && matches!(status, button::Status::Hovered | button::Status::Pressed))
                .then(|| p.nang.scale_alpha(0.5).into()),
                text_color: p.ink,
                border: border::rounded(18),
                ..Default::default()
            });
        let key = format!(
            "{}{}",
            if cfg!(target_os = "macos") {
                "⌘"
            } else {
                "Ctrl+"
            },
            n + 1
        );
        hatch::focusable(p, p.tip(item, key), msg, 18.)
    }
    // Beside each name in the pill. Below 675 the usual room would push the gear off the window.
    fn place_padding(&self) -> f32 {
        if self.width < 675. {
            9.
        } else if self.width < 820. {
            13.
        } else {
            17.
        }
    }
    // A round icon button at the right of the bar.
    fn round(
        &self,
        p: Colors,
        symbol: &'static str,
        on: bool,
        dot: bool,
        msg: Msg,
        hint: &'static str,
    ) -> El<'static> {
        let face = button(controls::lively(symbol, 20, p.ink, 40., on, (0., 0.)))
            .padding(0)
            .on_press(msg.clone())
            .style(move |_, status| button::Style {
                background: (on
                    || matches!(status, button::Status::Hovered | button::Status::Pressed))
                .then(|| p.soft.into()),
                text_color: p.ink,
                border: border::rounded(20),
                ..Default::default()
            });
        let mut mark = stack![face];
        if dot {
            let dot = container(space()).width(12).height(12).style(move |_| {
                panel(p.blue, 6).border(border::rounded(6).width(2).color(p.paper))
            });
            mark = mark.push(container(dot).align_right(40).padding([7, 7]));
        }
        // What the button opens sits right below; a caption would cover it.
        let shown = if on { mark.into() } else { p.tip(mark, hint) };
        hatch::focusable(p, shown, msg, 20.)
    }

    // Opens and hides the chat; a bar with room says so.
    fn ask_button(&self, p: Colors) -> El<'static> {
        let msg = Msg::Insight(intelligence_ui::Action::Toggle);
        let on = self.insight.active() && self.chat_available();
        if self.width < 1180. {
            return self.round(p, "assistant", on, false, msg, "Hỏi Lumus");
        }
        let face = p
            .rounded_btn(
                row![
                    controls::lively("assistant", 20, p.blue, 20., on, (11., 50.)),
                    sized("Hỏi", 14.5, p.blue).font(BOLD)
                ]
                .spacing(6)
                .height(36)
                .align_y(Center),
                msg.clone(),
                if on { p.soft } else { p.tint },
                18,
            )
            .padding(padding::left(11).right(14));
        hatch::focusable(p, p.tip(face, "Hỏi Lumus"), msg, 18.)
    }

    pub(super) fn top_bar(&self, p: Colors) -> El<'_> {
        let slim = self.width < 820.;
        let live = self.preview || self.ready();
        let mut brand = row![logo(32.)].spacing(11).align_y(Center);
        if !slim {
            brand = brand.push(label("Lumus", 19, p.ink).font(BOLD));
        }
        let pill: Option<El<'_>> = live.then(|| {
            let mut places = Row::new();
            for (n, &(section, _, name)) in SECTIONS.iter().enumerate() {
                places = places.push(self.place(p, section, name, n));
            }
            let slide = controls::Slide {
                at: SECTIONS
                    .iter()
                    .position(|s| s.0 == self.section)
                    .filter(|_| self.page == Page::Agenda),
                fill: p.nang,
                edge: p.line,
                feelers: Some(if p.dark() {
                    color!(0x7fa2ff)
                } else {
                    color!(0x2f62e6)
                }),
            };
            let pill = container(controls::with(places, slide))
                .padding(4)
                .style(move |_| panel(p.soft, 22));
            if self.guide.step == 5 {
                let t = self.step_progress();
                container(pill)
                    .padding(2)
                    .style(move |_| {
                        panel(p.tint.scale_alpha(t), 24)
                            .border(border::rounded(24).width(2).color(p.blue.scale_alpha(t)))
                    })
                    .into()
            } else {
                pill.into()
            }
        });
        let unread = self
            .notices
            .iter()
            .any(|n| !self.read.contains(&notice_key(n)));
        let mut tools = row![].spacing(if slim { 2 } else { 6 }).align_y(Center);
        if live {
            if (self.page, self.section) == (Page::Agenda, NEWS) {
                let filter = self.round(
                    p,
                    "filter",
                    self.news.filters,
                    false,
                    Msg::News(news::Action::Filters),
                    "Lọc tin và làm mới",
                );
                if slim {
                    brand = row![filter]
                } else {
                    tools = tools.push(filter);
                }
            }
            tools = tools
                .push(self.ask_button(p))
                .push(self.round(
                    p,
                    "search",
                    self.search_open,
                    false,
                    Msg::Focus,
                    "Tìm hoặc hỏi (/)",
                ))
                .push(self.round(
                    p,
                    "bell",
                    self.page == Page::Inbox,
                    unread && self.page != Page::Inbox,
                    Msg::Inbox,
                    "Thông báo",
                ));
        }
        tools = tools.push(self.round(
            p,
            "gear",
            self.page == Page::Settings,
            self.update.version().is_some(),
            Msg::Settings,
            if self.update.version().is_some() {
                "Cài đặt, có bản cập nhật"
            } else {
                "Cài đặt"
            },
        ));
        let side = self.gutter();
        // The pill sits in the middle of the window; a narrow one has no room for that and
        // centres it between the logo and the buttons.
        let spot: El<'_> = Element::new(dom_view::Spot);
        let line = if self.width < 720. {
            row![brand, space().width(Fill), pill, spot, tools]
        } else {
            row![
                container(brand).width(Fill),
                pill,
                row![spot, tools].width(Fill).align_y(Center)
            ]
        };
        container(line.align_y(Center).height(44))
            .padding(iced::Padding {
                top: 16.,
                bottom: 16.,
                left: side,
                // The last button reaches a little into the margin, so its icon lines up.
                right: side - 10.,
            })
            .width(Fill)
            .into()
    }

    // Where the pill of places lies in the bar, so that the panel opens right under it.
    fn pill_width(&self) -> f32 {
        use iced::advanced::text::{Paragraph as _, Renderer, Text};
        let slim = self.width < 820.;
        let side = self.place_padding();
        let words = |&(section, _, name): &(Section, _, &'static str)| {
            let on = self.page == Page::Agenda && self.section == section;
            let text = Text {
                content: name,
                bounds: Size::INFINITE,
                size: iced::Pixels(if slim { 14.5 } else { 15. }),
                line_height: text::LineHeight::default(),
                font: if on { BOLD } else { MEDIUM },
                align_x: text::Alignment::Left,
                align_y: iced::alignment::Vertical::Top,
                shaping: text::Shaping::Advanced,
                wrapping: text::Wrapping::None,
            };
            let text = <iced::Renderer as Renderer>::Paragraph::with_text(text);
            text.min_bounds().width + 2. * side
        };
        SECTIONS.iter().map(words).sum::<f32>() + 8.
    }
    fn pill_centre(&self) -> f32 {
        // The bar's right margin is 10 narrower than its left one.
        let middle = self.width / 2. + 5.;
        if self.width < 720. {
            // Between the logo, or the filter of the news, and four buttons.
            let brand = if (self.page, self.section) == (Page::Agenda, NEWS) {
                40.
            } else {
                32.
            };
            return middle + (brand - 4. * 40. - 3. * 2.) / 2.;
        }
        middle
    }

    // The text field that searches the page and asks Lumus.
    pub(super) fn search_field(&self, p: Colors) -> El<'_> {
        let listening = self.voice.listening(voice_ui::Field::Search);
        let has_query = !self.query.is_empty() && !listening;
        let hint = if listening {
            "Đang nghe…"
        } else {
            "Tìm hoặc hỏi"
        };
        let input = text_input(hint, &self.query)
            .on_input(Msg::Search)
            .on_submit(Msg::SearchSubmit)
            .id("search")
            .size(14)
            .padding(iced::Padding {
                top: 8.,
                right: 38.,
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
            self.mic_button(p, voice_ui::Field::Search, 28.)
        };
        stack![
            controls::field(input, &self.query, 0., 0.),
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

    // The panel under the bar: the field, then suggestions for what is typed, ending with the
    // question for Lumus.
    pub(super) fn search_layer(&self, p: Colors) -> Option<El<'_>> {
        if self.suggestion.is_none() && !self.search_open {
            return None;
        }
        // Only the pages that list deadlines suggest them; elsewhere the page itself filters.
        let lists = matches!(self.section, TODAY | ASSIGNMENTS) && self.page == Page::Agenda;
        let pill = self.pill_width();
        let width = pill - 2. * EDGE;
        let mut layer = column![self.search_field(p)].spacing(4).width(width);
        if let Some(note) = self.voice_note(p, voice_ui::Field::Search) {
            layer = layer.push(note);
        }
        if let Some(index) = self.suggestion {
            let rows = if lists { self.suggestions() } else { vec![] };
            let selected = index.min(rows.len());
            let mut list = Column::new().spacing(4).width(Fill);
            if lists && rows.is_empty() {
                list =
                    list.push(container(label("Không có gợi ý phù hợp", 13, p.muted)).padding(8));
            }
            let count = rows.len();
            for (n, i) in rows.into_iter().enumerate() {
                let line = |s: &str, size: f32, color| {
                    fitted(s, size, 1.3, FONT, color).height(size * 1.3)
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
                    line(&i.title, 14., p.ink),
                    row![line(&i.course, 12., p.muted), label(right, 12, p.muted)].spacing(6)
                ]
                .spacing(2);
                list = list.push(
                    p.choice_row(content, Msg::Detail(i.key()), n == selected)
                        .padding([8, 12]),
                );
            }
            let ask =
                fitted(format!("Hỏi Lumus: {}", self.query), 14., 1.3, FONT, p.blue).height(18.2);
            list = list.push(
                p.choice_row(
                    ask,
                    Msg::Insight(intelligence_ui::Action::FromSearch),
                    selected == count,
                )
                .padding([8, 12]),
            );
            layer = layer.push(p.flow(list));
        }
        let panel_of = container(layer).padding(EDGE).style(move |_| {
            panel(p.bar, 18).border(border::rounded(18).width(1).color(p.rule.scale_alpha(0.5)))
        });
        let place = container(opaque(panel_of))
            // Đóm stands on the field, so there is room for it under the bar.
            .padding(padding::top(BAR + 12.).left((self.pill_centre() - pill / 2.).max(8.)));
        // A click beside the panel dismisses it; the bar stays clickable.
        let outside = container(opaque(
            mouse_area(space().width(Fill).height(Fill)).on_press(Msg::DismissSuggestions),
        ))
        .padding(padding::top(BAR));
        Some(stack![outside, place].into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_places_match_the_shortcuts() {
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
    fn the_gear_stays_inside_the_narrowest_window() {
        // The bar is measured in the app's own font, which no build machine has.
        for font in [
            &include_bytes!("../assets/LumusSans-Medium.ttf")[..],
            &include_bytes!("../assets/LumusSans-SemiBold.ttf")[..],
        ] {
            iced::advanced::graphics::text::font_system()
                .write()
                .unwrap()
                .load_font(font.into());
        }
        let (mut app, _) = App::new(true);
        app.width = 640.;
        let _ = app.update(Msg::Section(NEWS));
        // Gutter, filter, pill, dom's spot, four buttons and the right margin.
        let bar =
            app.gutter() + 40. + app.pill_width() + 1. + 4. * 40. + 3. * 2. + app.gutter() - 10.;
        assert!(bar <= app.width, "{bar}");
    }

    #[test]
    fn slash_opens_the_search_panel_at_any_width() {
        let (mut app, _) = App::new(true);
        for width in [640., 1080.] {
            app.width = width;
            let _ = app.update(Msg::Focus);
            assert!(app.search_open);
            let _ = app.update(Msg::DismissSuggestions);
            assert!(!app.search_open);
        }
        let _ = app.update(Msg::Settings);
        let _ = app.update(Msg::Focus);
        assert!(app.search_open && app.page == Page::Agenda);
        app.width = 899.;
        assert!(app.narrow());
        app.width = 900.;
        assert!(!app.narrow());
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
