// A date or time field where every digit has its own place: typing replaces the digit after the
// caret, and deleting leaves a "_" to fill, so the digits behind it never shift.
use super::{
    exams::{BLANK, Layout, lay_out},
    *,
};
use iced::{
    advanced::{
        Clipboard, Shell, Widget, layout, renderer,
        widget::{Tree, tree},
    },
    widget::{
        column,
        text_input::{State, TextInput, Value, cursor},
    },
};
use std::{cell::RefCell, rc::Rc};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DateField {
    Edit,
    Personal,
    Scan,
    Exam,
    Notice,
    Google(usize),
}

pub(super) fn selected(value: &str, layout: Layout) -> Option<NaiveDate> {
    let date = if layout == exams::TIME_DATE {
        value.split_once(' ')?.1
    } else {
        value.split(' ').next()?
    };
    NaiveDate::parse_from_str(date, "%d/%m/%Y")
        .ok()
        .filter(|_| date.len() == 10)
}

pub(super) fn picker_month(chosen: Option<NaiveDate>, today: NaiveDate) -> NaiveDate {
    first(chosen.unwrap_or(today))
}

pub(super) fn with_day(value: &str, layout: Layout, day: NaiveDate) -> String {
    let date = day.format("%d/%m/%Y");
    if layout == exams::TIME_DATE {
        let time = value.split(' ').next().unwrap_or_default();
        let mut slots: String = time.chars().filter(is_slot).take(4).collect();
        while slots.len() < 4 {
            slots.push(BLANK);
        }
        lay_out(&format!("{slots}{date}"), layout)
    } else if layout == exams::DATE_TIME
        && let Some((_, time)) = value.split_once(' ')
    {
        format!("{date} {time}")
    } else {
        date.to_string()
    }
}

pub(super) fn calendar_button(p: Colors, pick: Option<Msg>) -> El<'static> {
    p.tip(
        control(centered_icon("today", 18, p.muted, 28.))
            .padding(0)
            .on_press_maybe(pick)
            .style(|_, _| button::Style::default()),
        "Chọn ngày",
    )
}

impl App {
    // Keep the grid below the whole row, even when the date shares it with a time or action.
    pub(super) fn date_picker(
        &self,
        p: Colors,
        field: DateField,
        value: &str,
        layout: Layout,
        pick: impl Fn(NaiveDate) -> Msg,
    ) -> (El<'static>, Option<El<'static>>) {
        let chosen = selected(value, layout);
        let month = self.date_picker.filter(|(id, _)| *id == field);
        let toggle = Msg::DatePicker(
            month
                .is_none()
                .then(|| (field, picker_month(chosen, self.now.date()))),
        );
        let grid = month
            .map(|(_, month)| Self::month_grid(self.now.date(), p, month, chosen, field, &pick));
        (calendar_button(p, Some(toggle)), grid)
    }

    // Follow edits to the active field and dismiss the grid before leaving its form.
    pub(super) fn track_picker(&mut self, msg: &Msg) -> bool {
        let Some((field, month)) = &mut self.date_picker else {
            return false;
        };
        use edit_ui::Action as Edit;
        use gcal::Action as Google;
        use intelligence_ui::Action as Scan;
        use personal::Action as Personal;
        let (target, value, layout) = match msg {
            Msg::Escape | Msg::Unfocus => {
                self.date_picker = None;
                return true;
            }
            Msg::Personal(Personal::Date(v)) => (DateField::Personal, v, exams::DATE),
            Msg::Edit(Edit::Type(edit_ui::Field::Date, v)) => (DateField::Edit, v, exams::DATE),
            Msg::Insight(Scan::Date(v)) => (DateField::Scan, v, exams::DATE),
            Msg::Exam(exams::Action::Input(v)) => (DateField::Exam, v, exams::TIME_DATE),
            Msg::NoticeDue(v) => (DateField::Notice, v, exams::TIME_DATE),
            Msg::Google(Google::Field(n, v)) => (DateField::Google(*n), v, exams::DATE_TIME),
            Msg::Close
            | Msg::Read(_)
            | Msg::Section(_)
            | Msg::Inbox
            | Msg::Settings
            | Msg::Back
            | Msg::ExamList(_)
            | Msg::NoticeDecision(..)
            | Msg::Exam(
                exams::Action::Edit(_)
                | exams::Action::Choose(..)
                | exams::Action::Save
                | exams::Action::Reset(_),
            )
            | Msg::Personal(
                Personal::New(_)
                | Personal::Edit(_)
                | Personal::Cancel
                | Personal::Discard
                | Personal::Delete
                | Personal::Save
                | Personal::Select(_),
            )
            | Msg::Google(Google::Edit(_) | Google::Save | Google::Close | Google::Delete)
            | Msg::Insight(Scan::Mode(_) | Scan::Toggle | Scan::Scan | Scan::Draft(_))
            | Msg::Edit(Edit::Open(_) | Edit::Save | Edit::Discard | Edit::School) => {
                self.date_picker = None;
                return false;
            }
            _ => return false,
        };
        if *field == target {
            *month = picker_month(selected(value, layout), self.now.date());
        }
        false
    }

    pub(super) fn month_grid(
        today: NaiveDate,
        p: Colors,
        month: NaiveDate,
        chosen: Option<NaiveDate>,
        field: DateField,
        pick: impl Fn(NaiveDate) -> Msg,
    ) -> El<'static> {
        let shift = |step| Msg::DatePicker(Some((field, shift_month(month, step))));
        let mut grid = column![
            row![
                p.small_square("left", shift(-1)),
                label(
                    format!("Tháng {}, {}", month.month(), month.year()),
                    14,
                    p.ink
                )
                .font(BOLD)
                .width(Fill)
                .align_x(Center),
                p.small_square("right", shift(1)),
            ]
            .align_y(Center)
        ]
        .spacing(2);
        let mut names = Row::new();
        for name in ["T2", "T3", "T4", "T5", "T6", "T7", "CN"] {
            names = names.push(label(name, 12, p.muted).width(Fill).align_x(Center));
        }
        grid = grid.push(names);
        let start = month - chrono::Days::new(month.weekday().num_days_from_monday().into());
        let mut days = start.iter_days();
        let last = shift_month(month, 1) - chrono::Days::new(1);
        let weeks = (last - start).num_days() as usize / 7 + 1;
        // Where a day is in the grid, when it is there.
        let cell = |day: NaiveDate| {
            usize::try_from((day - start).num_days())
                .ok()
                .filter(|n| *n < weeks * 7)
        };
        let band = chosen.filter(|day| *day > today).and_then(|day| {
            let end = start + chrono::Days::new(weeks as u64 * 7 - 1);
            cell(today.max(start)).zip(cell(day.min(end)))
        });
        let warm = color!(0xffcf3f);
        let behind = controls::Days {
            band: band.filter(|(from, to)| from <= to),
            chosen: chosen.and_then(cell),
            today: cell(today).filter(|_| chosen != Some(today)),
            warm: mix(p.paper, warm, if p.dark() { 0.3 } else { 0.42 }).scale_alpha(p.ink.a),
            mark: p.blue,
            above: 2,
        };
        while let Some(monday) = days.next() {
            if monday >= shift_month(month, 1) {
                break;
            }
            let mut week = Row::new();
            for day in std::iter::once(monday).chain(days.by_ref().take(6)) {
                let on = chosen == Some(day);
                let color = if on {
                    p.on_blue
                } else if day.month() != month.month() {
                    p.muted
                } else {
                    p.ink
                };
                let mut cell = p
                    .btn(
                        label(day.day().to_string(), 13, color)
                            .font(if on || day == today { BOLD } else { FONT })
                            .width(Fill)
                            .align_x(Center),
                        pick(day),
                        CLEAR,
                    )
                    .padding([4, 0])
                    .width(Fill);
                if on {
                    // Its blue ground lies below, and a hover ground would cover it.
                    cell = cell.style(|_, _| button::Style::default());
                }
                week = week.push(cell);
            }
            grid = grid.push(week);
        }
        let left = chosen.map(|day| {
            let words = match (day - today).num_days() {
                0 => "Hôm nay".to_owned(),
                1 => "Ngày mai".to_owned(),
                n if n < 0 => "Ngày đã qua".to_owned(),
                n => format!("Còn {n} ngày"),
            };
            container(label(words, 13, p.muted)).center_x(Fill)
        });
        container(column![controls::with(grid, behind), left].spacing(4))
            .id("date-grid")
            .padding(8)
            .width(Fill)
            .style(move |_| panel(p.soft.scale_alpha(0.6), 14))
            .into()
    }
}

fn shift_month(month: NaiveDate, step: i32) -> NaiveDate {
    let months = Months::new(step.unsigned_abs());
    if step < 0 {
        month - months
    } else {
        month + months
    }
}

pub(super) type InputState = State<<iced::Renderer as iced::advanced::text::Renderer>::Paragraph>;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Caret {
    start: usize,
    end: usize,
    // The Delete key removes what is after the caret, every other deletion what is before it.
    forward: bool,
}

fn is_slot(c: &char) -> bool {
    c.is_ascii_digit() || *c == BLANK
}

/// Turns the plain edit `old` -> `new`, made at `at`, into its replacing form and the new caret.
fn edit(old: &str, new: &str, at: Caret, layout: Layout) -> (String, usize) {
    let (before, after): (Vec<char>, Vec<char>) = (old.chars().collect(), new.chars().collect());
    let (mut start, mut end) = (at.start.min(before.len()), at.end.min(before.len()));
    if start == end && after.len() < before.len() {
        let gone = before.len() - after.len();
        if at.forward {
            end = (end + gone).min(before.len());
        } else {
            start = start.saturating_sub(gone);
        }
    }
    let tail = before.len() - end;
    if after.len() < start + tail
        || after[..start] != before[..start]
        || after[after.len() - tail..] != before[end..]
    {
        let text = lay_out(new, layout);
        let caret = text.len();
        return (text, caret);
    }
    let typed = &after[start..after.len() - tail];
    let digits: Vec<char> = typed.iter().copied().filter(char::is_ascii_digit).collect();
    if !typed.is_empty() && digits.is_empty() {
        return (old.to_owned(), end);
    }
    let count = |chars: &[char]| chars.iter().filter(|c| is_slot(c)).count();
    let (mut first, mut last) = (count(&before[..start]), count(&before[..end]));
    let mut slots: Vec<char> = before.iter().copied().filter(is_slot).collect();
    // Only a separator went away: take the digit beside it, on the side being deleted.
    if typed.is_empty() && first == last {
        if at.forward {
            last = (last + 1).min(slots.len());
        } else {
            first = first.saturating_sub(1);
        }
    }
    slots[first..last].fill(BLANK);
    for digit in digits {
        if first == layout.0 {
            break;
        }
        if first == slots.len() {
            slots.push(digit);
        } else {
            slots[first] = digit;
        }
        first += 1;
    }
    let text = lay_out(&slots.iter().collect::<String>(), layout);
    let head: String = slots[..first].iter().collect();
    // A filled "_" keeps the head as long as its slots, even when all of them are blank.
    let caret = head.len() + layout.1.iter().filter(|(n, _)| *n <= first).count();
    let caret = caret.min(text.len());
    (text, caret)
}

#[derive(Default)]
struct Live {
    // The caret when this view was built, before any event it handles.
    at: Option<Caret>,
    moved: Option<usize>,
}

/// Wraps `input`, which must show `value`; `on_input` receives the text already laid out.
pub(super) fn date_input<'a>(
    input: TextInput<'a, Msg>,
    value: &str,
    layout: Layout,
    on_input: impl Fn(String) -> Msg + 'a,
) -> El<'a> {
    let live = Rc::new(RefCell::new(Live::default()));
    let (shared, old) = (live.clone(), value.to_owned());
    let input = input.on_input(move |new| {
        let mut live = shared.borrow_mut();
        let (text, caret) = edit(&old, &new, live.at.unwrap_or_default(), layout);
        live.moved = Some(caret);
        on_input(text)
    });
    let input = Element::new(DateInput {
        input: input.into(),
        value: value.to_owned(),
        live,
    });
    controls::field(input, value, 0., 112.)
}

struct DateInput<'a> {
    input: El<'a>,
    value: String,
    live: Rc<RefCell<Live>>,
}

// Where the caret belongs once the view shows the edited text.
#[derive(Default)]
struct Pending(Option<usize>);

impl Widget<Msg, Theme, iced::Renderer> for DateInput<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Pending>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(Pending::default())
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.input)]
    }
    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.input));
        if let Some(caret) = tree.state.downcast_mut::<Pending>().0.take() {
            tree.children[0]
                .state
                .downcast_mut::<InputState>()
                .move_cursor_to(caret);
        }
    }
    fn size(&self) -> Size<iced::Length> {
        self.input.as_widget().size()
    }
    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.input
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: iced::advanced::Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn iced::advanced::widget::Operation,
    ) {
        self.input
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &iced::Event,
        layout: iced::advanced::Layout<'_>,
        cursor: iced::mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Msg>,
        viewport: &iced::Rectangle,
    ) {
        // Events handled before the next view all build on the same `value`, so once one of them
        // has edited the text, the caret it started from is kept.
        if self.live.borrow().moved.is_none() {
            let state = tree.children[0].state.downcast_ref::<InputState>();
            let (start, end) = match state.cursor().state(&Value::new(&self.value)) {
                cursor::State::Index(i) => (i, i),
                cursor::State::Selection { start, end } => (start.min(end), start.max(end)),
            };
            let forward = matches!(
                event,
                iced::Event::Keyboard(keyboard::Event::KeyPressed {
                    key: keyboard::Key::Named(keyboard::key::Named::Delete),
                    ..
                })
            );
            self.live.borrow_mut().at = Some(Caret {
                start,
                end,
                forward,
            });
        }
        self.input.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
        if let Some(caret) = self.live.borrow().moved {
            tree.state.downcast_mut::<Pending>().0 = Some(caret);
        }
    }
    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: iced::advanced::Layout<'_>,
        cursor: iced::mouse::Cursor,
        viewport: &iced::Rectangle,
    ) {
        self.input.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }
    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: iced::advanced::Layout<'_>,
        cursor: iced::mouse::Cursor,
        viewport: &iced::Rectangle,
        renderer: &iced::Renderer,
    ) -> iced::mouse::Interaction {
        self.input.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{super::exams::*, *};

    fn at(start: usize, end: usize) -> Caret {
        Caret {
            start,
            end,
            forward: false,
        }
    }

    #[test]
    fn picking_preserves_time_slots_in_either_order() {
        let day = NaiveDate::from_ymd_opt(2028, 2, 29).unwrap();
        assert_eq!(
            with_day("09:45 01/01/2026", TIME_DATE, day),
            "09:45 29/02/2028"
        );
        assert_eq!(with_day("12:3", TIME_DATE, day), "12:3_ 29/02/2028");
        assert_eq!(with_day("", TIME_DATE, day), "__:__ 29/02/2028");
        assert_eq!(
            with_day("01/01/2026 12:_5", DATE_TIME, day),
            "29/02/2028 12:_5"
        );
        assert_eq!(with_day("", DATE_TIME, day), "29/02/2028");
    }

    #[test]
    fn calendar_tracks_the_typed_date_and_escape_leaves_the_form_open() {
        let (mut app, _) = App::new(true);
        let _ = app.update(Msg::Personal(personal::Action::New(false)));
        let field = DateField::Personal;
        let month = picker_month(selected("", DATE), app.now.date());
        assert_eq!(month, first(app.now.date()));
        let _ = app.update(Msg::DatePicker(Some((field, month))));
        let type_day = |v: &str| Msg::Personal(personal::Action::Date(v.into()));
        let _ = app.update(type_day("29/02/2028"));
        assert_eq!(
            app.date_picker,
            Some((field, NaiveDate::from_ymd_opt(2028, 2, 1).unwrap()))
        );
        for v in ["31/02/2028", ""] {
            let _ = app.update(type_day(v));
            assert_eq!(app.date_picker, Some((field, first(app.now.date()))));
        }
        // Picking a day leaves the grid open: it shows how long is left.
        let _ = app.update(type_day("29/02/2028"));
        assert!(app.date_picker.is_some());
        let _ = app.update(Msg::Escape);
        assert!(app.date_picker.is_none() && app.editor.is_some());
    }

    #[test]
    fn a_digit_is_replaced_in_place() {
        let day = "30/12/2026";
        let go = |old: &str, new: &str, c| edit(old, new, c, DATE);
        // Typing right after the 3 replaces the 0 and steps over the separator.
        assert_eq!(go(day, "310/12/2026", at(1, 1)), ("31/12/2026".into(), 3));
        // Equal digits: the caret decides which one is meant.
        assert_eq!(
            go("11/02/2026", "111/02/2026", at(2, 2)),
            ("11/12/2026".into(), 4)
        );
        // Backspace leaves a gap that the next digit fills.
        assert_eq!(go(day, "3/12/2026", at(2, 2)), ("3_/12/2026".into(), 1));
        assert_eq!(
            go("3_/12/2026", "31_/12/2026", at(1, 1)),
            ("31/12/2026".into(), 3)
        );
        // Over a separator it takes the digit in front; Delete takes the one behind.
        assert_eq!(go(day, "3012/2026", at(3, 3)), ("3_/12/2026".into(), 1));
        let delete = Caret {
            forward: true,
            ..at(2, 2)
        };
        assert_eq!(go(day, "3012/2026", delete), ("30/_2/2026".into(), 3));
        // A selection is cleared or typed over without moving the rest.
        assert_eq!(go(day, "30/2026", at(3, 6)), ("30/__/2026".into(), 3));
        assert_eq!(go(day, "30/02026", at(3, 6)), ("30/0_/2026".into(), 4));
        assert_eq!(go(day, "", at(0, 10)), (String::new(), 0));
        assert_eq!(go(day, "5", at(0, 10)), ("5".into(), 1));
        // Full, or not a digit: nothing changes.
        assert_eq!(go(day, "30/12/20267", at(10, 10)), (day.into(), 10));
        assert_eq!(go(day, "3a0/12/2026", at(1, 1)), (day.into(), 1));
        // Two keys before the view is rebuilt.
        assert_eq!(go(day, "1530/12/2026", at(0, 0)), ("15/12/2026".into(), 3));
    }

    #[test]
    fn typing_from_empty_and_pasting_still_add_the_separators() {
        let mut text = String::new();
        let mut caret = 0;
        for key in "073014122026".chars() {
            let mut new = text.clone();
            new.insert(caret, key);
            (text, caret) = edit(&text, &new, at(caret, caret), TIME_DATE);
        }
        assert_eq!((text.as_str(), caret), ("07:30 14/12/2026", 16));
        assert_eq!(
            edit(&text, "09:00 01/01/2020", at(0, 16), TIME_DATE),
            ("09:00 01/01/2020".into(), 16)
        );
        assert_eq!(edit("03:", "03", at(3, 3), TIME), ("0".into(), 1));
        assert_eq!(
            edit("30/12/2026 07:30", "30/12/2026 ", at(11, 16), DATE_TIME),
            ("30/12/2026 ".into(), 11)
        );
    }
}
