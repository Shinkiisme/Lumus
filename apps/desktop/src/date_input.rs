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
    widget::text_input::{State, TextInput, Value, cursor},
};
use std::{cell::RefCell, rc::Rc};

type InputState = State<<iced::Renderer as iced::advanced::text::Renderer>::Paragraph>;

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
    Element::new(DateInput {
        input: input.into(),
        value: value.to_owned(),
        live,
    })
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
