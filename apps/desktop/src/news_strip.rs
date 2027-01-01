//! The topics of the school news: a row of small drawn things on a thread. The light hangs under
//! the chosen one and can be dragged to another.
use super::*;
use iced::advanced::{
    Clipboard, Layout, Renderer as _, Shell, Widget, layout, mouse, overlay, renderer,
    svg::{Handle, Renderer as _, Svg},
    widget::{Operation, Tree, tree},
};
use iced::{Event, Point, Rectangle, Vector};
use std::{cell::RefCell, collections::HashMap, sync::atomic::Ordering::Relaxed};

/// Room for the thread and its light under the names.
const BELOW: f32 = 26.;

/// A topic's drawn thing, `side` big, with a light on it while the post is new.
pub(super) fn picture(topic: &str, side: f32, awake: bool, new: bool) -> El<'static> {
    type Key = (String, bool, bool);
    thread_local! {
        static DRAWN: RefCell<HashMap<Key, Handle>> = RefCell::default();
    }
    let handle = |awake| {
        DRAWN.with_borrow_mut(|drawn| {
            drawn
                .entry((topic.to_owned(), awake, new))
                .or_insert_with(|| {
                    Handle::from_memory(read::object(topic, awake, new).into_bytes())
                })
                .clone()
        })
    };
    let (still, face) = (handle(awake), handle(true));
    // The drawing is 48 of its 60 units wide.
    crate::icons::drawing(still, side * 1.25, None)
        .awake(face)
        .into()
}

pub(super) fn strip<'a>(
    content: impl Into<El<'a>>,
    topics: Vec<&'static str>,
    chosen: Option<&'static str>,
    dark: bool,
) -> El<'a> {
    Element::new(Strip {
        content: content.into(),
        at: chosen.and_then(|t| topics.iter().position(|o| *o == t)),
        topics,
        dark,
    })
}

struct Strip<'a> {
    content: El<'a>,
    topics: Vec<&'static str>,
    at: Option<usize>,
    dark: bool,
}

/// The light: where it is, counted in topics, and how far it has come down.
#[derive(Default)]
struct Light {
    place: (f32, f32),
    down: (f32, f32),
    drag: Option<f32>,
    last: Option<Instant>,
}
/// One step of a spring towards `to`, with the wanted stiffness and brake.
fn spring((at, speed): (f32, f32), to: f32, (k, c): (f32, f32), dt: f32) -> (f32, f32) {
    let speed = speed + (k * (to - at) - c * speed) * dt;
    let at = at + speed * dt;
    if (to - at).abs() < 0.002 && speed.abs() < 0.02 {
        (to, 0.)
    } else {
        (at, speed)
    }
}
impl Light {
    /// One frame. True while something still moves.
    fn step(&mut self, now: Instant, chosen: Option<usize>, moves: bool) -> bool {
        let dt = self
            .last
            .map_or(0.016, |t| now.saturating_duration_since(t).as_secs_f32())
            .clamp(0.001, 0.033);
        self.last = Some(now);
        let on = f32::from(u8::from(self.drag.is_some() || chosen.is_some()));
        let to = self
            .drag
            .or(chosen.map(|i| i as f32))
            .unwrap_or(self.place.0);
        // It comes down where it is wanted instead of flying in from the last place.
        if self.down.0 <= 0.01 && on > 0. || !moves {
            self.place = (to, 0.);
        }
        if !moves {
            self.down = (on, 0.);
            return false;
        }
        self.place = spring(self.place, to, (230., 20.), dt);
        self.down = spring(self.down, on, (260., 21.), dt);
        self.place != (to, 0.) || self.down != (on, 0.)
    }
}

impl Strip<'_> {
    fn cell(&self, bounds: Rectangle) -> f32 {
        bounds.width / self.topics.len().max(1) as f32
    }
    fn under(&self, bounds: Rectangle, x: f32) -> f32 {
        ((x - bounds.x) / self.cell(bounds) - 0.5).clamp(0., self.topics.len() as f32 - 1.)
    }
}

impl Widget<Msg, Theme, iced::Renderer> for Strip<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Light>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(Light::default())
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }
    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }
    fn size(&self) -> Size<iced::Length> {
        self.content.as_widget().size()
    }
    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let inner = self
            .content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits);
        let size = inner.size();
        layout::Node::with_children(Size::new(size.width, size.height + BELOW), vec![inner])
    }
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content.as_widget_mut().operate(
            &mut tree.children[0],
            layout.children().next().unwrap(),
            renderer,
            operation,
        );
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Msg>,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let light = tree.state.downcast_mut::<Light>();
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(p) = cursor.position_over(Rectangle {
                    y: bounds.y + bounds.height - BELOW,
                    height: BELOW,
                    ..bounds
                }) {
                    light.drag = Some(self.under(bounds, p.x));
                    shell.capture_event();
                    shell.request_redraw();
                    return;
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) if light.drag.is_some() => {
                if let Some(p) = cursor.land().position() {
                    light.drag = Some(self.under(bounds, p.x));
                    shell.capture_event();
                    shell.request_redraw();
                }
                return;
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if let Some(x) = light.drag.take() {
                    let topic = self.topics[x.round() as usize];
                    shell.publish(Msg::News(Action::Topic(Some(topic))));
                    shell.capture_event();
                    shell.request_redraw();
                    return;
                }
            }
            Event::Window(iced::window::Event::RedrawRequested(now))
                if light.step(*now, self.at, scroll::MOVES.load(Relaxed)) =>
            {
                shell.request_redraw();
            }
            _ => {}
        }
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout.children().next().unwrap(),
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }
    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        let bounds = layout.bounds();
        if tree.state.downcast_ref::<Light>().drag.is_some() {
            return mouse::Interaction::Grabbing;
        }
        if cursor
            .position_over(bounds)
            .is_some_and(|p| p.y > bounds.y + bounds.height - BELOW)
        {
            return mouse::Interaction::Grab;
        }
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout.children().next().unwrap(),
            cursor,
            viewport,
            renderer,
        )
    }
    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout.children().next().unwrap(),
            cursor,
            viewport,
        );
        let b = layout.bounds();
        let place = crate::icons::on_pixels(Rectangle::new(
            Point::new(b.x, b.y + b.height - BELOW),
            Size::new(b.width, BELOW),
        ));
        let Some(area) = place.intersection(viewport) else {
            return;
        };
        let light = tree.state.downcast_ref::<Light>();
        let drawn = thread(
            (light.place.0 + 0.5) * self.cell(b),
            place.width,
            light,
            self.dark,
        );
        renderer.with_layer(area, |r| {
            let svg = Svg::new(Handle::from_memory(drawn.into_bytes()));
            r.draw_svg(svg, place, place.expand(1.));
        });
    }
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Msg, Theme, iced::Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout.children().next().unwrap(),
            renderer,
            viewport,
            translation,
        )
    }
}

fn thread(x: f32, w: f32, light: &Light, dark: bool) -> String {
    use std::fmt::Write;
    const Y: f32 = 5.;
    let (rope, lit, glow) = if dark {
        ("#3b4454", "#ffd45c", 1.)
    } else {
        ("#c6ccd6", "#ffbe2e", 0.55)
    };
    let down = light.down.0.max(0.);
    let low = Y + if light.drag.is_some() { 12. } else { 8. } * down;
    let (left, right) = ((x - 32.).max(3.), (x + 32.).min(w - 3.));
    let mut s = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{BELOW}" viewBox="0 0 {w} {BELOW}"><defs><radialGradient id="g"><stop stop-color="#f6ec55" stop-opacity=".85"/><stop offset=".5" stop-color="#f6ec55" stop-opacity=".3"/><stop offset="1" stop-color="#f6ec55" stop-opacity="0"/></radialGradient></defs><path d="M3 {Y}H{left:.2}C{:.2} {Y} {:.2} {low:.2} {x:.2} {low:.2}S{:.2} {Y} {right:.2} {Y}H{}" fill="none" stroke="{rope}" stroke-width="1.6" stroke-linecap="round"/>"##,
        x - 15.,
        x - 13.,
        x + 15.,
        w - 3.,
    );
    if down > 0.02 {
        let a = down.min(1.);
        let tail = (light.place.1 * 8.).clamp(-46., 46.);
        let y = low - (1. - a) * 10.;
        if tail.abs() > 2. {
            let _ = write!(
                s,
                r#"<path d="M{:.2} {y:.2}H{x:.2}" stroke="{lit}" stroke-opacity=".45" stroke-width="4" stroke-linecap="round"/>"#,
                x - tail,
            );
        }
        let _ = write!(
            s,
            r##"<g opacity="{a:.3}" transform="translate({x:.2} {y:.2})"><circle r="12" fill="url(#g)" opacity="{glow}"/><circle r="5.6" fill="{lit}"/><path d="M-5.3 -1.9A5.6 5.6 0 0 1 5.3 -1.9Q0 -3.4 -5.3 -1.9Z" fill="#3f73f0"/></g>"##
        );
    }
    s.push_str("</svg>");
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_light_comes_down_where_it_is_wanted_and_rests() {
        let (mut light, mut now) = (Light::default(), Instant::now());
        let run = |light: &mut Light, now: &mut Instant, at: Option<usize>| {
            for n in 0..400 {
                *now += Duration::from_millis(16);
                if !light.step(*now, at, true) {
                    return n;
                }
            }
            panic!("it never rests: {:?} {:?}", light.place, light.down)
        };
        assert_eq!(run(&mut light, &mut now, None), 0);
        light.step(now, Some(4), true);
        assert_eq!(light.place.0, 4.);
        run(&mut light, &mut now, Some(4));
        assert_eq!((light.place.0, light.down.0), (4., 1.));
        // To another one it slides, and then goes up again.
        light.step(now + Duration::from_millis(16), Some(1), true);
        assert!(light.place.0 > 3.);
        run(&mut light, &mut now, Some(1));
        assert!(thread(50., 400., &light, false).contains("#3f73f0"));
        run(&mut light, &mut now, None);
        assert!(!thread(50., 400., &light, false).contains("#3f73f0"));
        light.step(now, Some(3), false);
        assert_eq!((light.place.0, light.down.0), (3., 1.));
    }
}
