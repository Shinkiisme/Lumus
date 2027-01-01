// Iced's Button has no keyboard target. Give each enabled button the same
// activation message and focus outline as the course tiles and top bar.
use super::*;
use iced::advanced::widget::{
    Id, Operation, operate,
    operation::{self, Focusable, Outcome, Scrollable, scrollable::AbsoluteOffset},
};

pub(super) struct Control<'a>(widget::Button<'a, Msg>, Option<Msg>);

pub(super) fn control<'a>(content: impl Into<El<'a>>) -> Control<'a> {
    Control(button(content), None)
}
impl<'a> Control<'a> {
    pub(super) fn on_press(self, msg: Msg) -> Self {
        self.on_press_maybe(Some(msg))
    }
    pub(super) fn on_press_maybe(self, msg: Option<Msg>) -> Self {
        Self(self.0, msg)
    }
    pub(super) fn padding(self, padding: impl Into<iced::Padding>) -> Self {
        Self(self.0.padding(padding), self.1)
    }
    pub(super) fn width(self, width: impl Into<iced::Length>) -> Self {
        Self(self.0.width(width), self.1)
    }
    pub(super) fn height(self, height: impl Into<iced::Length>) -> Self {
        Self(self.0.height(height), self.1)
    }
    pub(super) fn clip(self, clip: bool) -> Self {
        Self(self.0.clip(clip), self.1)
    }
    pub(super) fn style(
        self,
        style: impl Fn(&Theme, button::Status) -> button::Style + 'a,
    ) -> Self {
        Self(self.0.style(style), self.1)
    }
}
impl<'a> From<Control<'a>> for El<'a> {
    fn from(Control(button, msg): Control<'a>) -> Self {
        match msg {
            Some(msg) => hatch::focusable(LIGHT, button.on_press(msg.clone()), msg, 10.),
            None => button.into(),
        }
    }
}

pub(super) fn advance(reverse: bool) -> Task<Msg> {
    operate(Tab {
        reverse,
        ..Tab::default()
    })
}

// Bring an expanded control into view without taking focus away from its text input.
pub(super) fn reveal(id: &'static str) -> Task<Msg> {
    operate(Tab {
        reveal: Some(Id::new(id)),
        ..Tab::default()
    })
}

#[derive(Default)]
struct Tab {
    reveal: Option<Id>,
    reverse: bool,
    behind: bool,
    index: usize,
    focused: Option<usize>,
    target: Option<usize>,
    pending: Option<(Id, iced::Rectangle, f32)>,
    pane: Option<(Id, iced::Rectangle, f32)>,
    scroll: Option<(Id, f32)>,
}

impl Tab {
    fn show(&mut self, bounds: iced::Rectangle) {
        if let Some((id, pane, y)) = &self.pane {
            let top = bounds.y - pane.y;
            let low = top + bounds.height + 20. - pane.height;
            let high = (top - 20.).max(0.);
            let wanted = y.max(low).min(high);
            if (wanted - y).abs() > 0.5 {
                self.scroll = Some((id.clone(), wanted));
            }
        }
    }

    fn next(&self) -> Option<usize> {
        let n = self.index;
        if n == 0 {
            return None;
        }
        Some(if self.reverse {
            (self.focused.unwrap_or(0) + n - 1) % n
        } else {
            self.focused.map_or(0, |i| (i + 1) % n)
        })
    }
}
impl Operation<Msg> for Tab {
    fn container(&mut self, id: Option<&Id>, bounds: iced::Rectangle) {
        if self.reveal.is_some() && id == self.reveal.as_ref() {
            self.show(bounds);
        }
        self.behind = id == Some(&Id::new("behind-panel"));
    }
    fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation<Msg>)) {
        if std::mem::take(&mut self.behind) {
            if self.reveal.is_none() {
                visit(&mut operation::focusable::unfocus());
            }
        } else if let Some(next) = self.pending.take() {
            let pane = self.pane.replace(next);
            visit(self);
            self.pane = pane;
        } else {
            visit(self);
        }
    }
    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: iced::Rectangle,
        _: iced::Rectangle,
        translation: iced::Vector,
        _: &mut dyn Scrollable,
    ) {
        self.pending = id.map(|id| (id.clone(), bounds, translation.y));
    }
    fn focusable(&mut self, _: Option<&Id>, bounds: iced::Rectangle, state: &mut dyn Focusable) {
        if self.reveal.is_some() {
            return;
        }
        let i = self.index;
        self.index += 1;
        if let Some(target) = self.target {
            if target == i {
                state.focus();
                self.show(bounds);
            } else if state.is_focused() {
                state.unfocus();
            }
        } else if state.is_focused() {
            self.focused = Some(i);
        }
    }
    fn finish(&self) -> Outcome<Msg> {
        if self.target.is_none()
            && let Some(next) = self.next()
        {
            return Outcome::Chain(Box::new(Tab {
                target: Some(next),
                ..Tab::default()
            }));
        }
        if let Some((id, y)) = &self.scroll {
            return Outcome::Chain(Box::new(operation::scrollable::scroll_to(
                id.clone(),
                AbsoluteOffset {
                    x: None,
                    y: Some(*y),
                },
            )));
        }
        Outcome::None
    }
}

#[test]
fn tab_wraps_and_shift_tab_starts_at_the_last_control() {
    let mut tab = Tab::default();
    assert_eq!(tab.next(), None);
    tab.index = 3;
    assert_eq!(tab.next(), Some(0));
    tab.focused = Some(2);
    assert_eq!(tab.next(), Some(0));
    tab.reverse = true;
    tab.focused = None;
    assert_eq!(tab.next(), Some(2));
    tab.focused = Some(0);
    assert_eq!(tab.next(), Some(2));
}
