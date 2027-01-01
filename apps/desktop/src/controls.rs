//! The small tricks of the controls: the chosen pill slides, switches have a face, blue buttons
//! sprout wings. Each is a `Trick` put around a piece of the page by `with`.
use super::*;
use iced::advanced::{
    Clipboard, Layout, Renderer as _, Shell, Widget, layout, mouse, overlay,
    renderer::{self, Quad},
    svg::{Handle, Renderer as _, Svg},
    widget::{
        Id, Operation, Tree,
        operation::{Focusable, Scrollable as Target},
        tree,
    },
};
use iced::{Event, Point, Rectangle, Vector};
use std::{cell::Cell, fmt::Write, sync::atomic::Ordering::Relaxed};

/// Đóm's ink, also on a white face.
const NIGHT: &str = "#1b2238";
/// Quick, with a little overshoot.
const LIVELY: (f32, f32) = (420., 26.);

/// One step of a spring towards `to`, with the wanted stiffness and brake.
pub(super) fn spring((at, speed): (f32, f32), to: f32, (k, c): (f32, f32), dt: f32) -> (f32, f32) {
    let speed = speed + (k * (to - at) - c * speed) * dt;
    let at = at + speed * dt;
    if (to - at).abs() < 0.002 && speed.abs() < 0.02 {
        (to, 0.)
    } else {
        (at, speed)
    }
}

/// What a trick sees of one frame.
pub(super) struct Frame<'a> {
    dt: f32,
    moves: bool,
    over: bool,
    layout: Layout<'a>,
    cursor: mouse::Cursor,
}

pub(super) trait Trick {
    type State: Default + 'static;
    /// One frame. True while something still moves.
    fn step(&self, state: &mut Self::State, frame: &Frame<'_>) -> bool;
    /// Where it listens for the pointer.
    fn reach(&self, bounds: Rectangle) -> Rectangle {
        bounds
    }
    /// What it makes of the pointer, apart from being over it: a change asks for a frame.
    fn notices(&self, _: Rectangle, _: mouse::Cursor) -> i32 {
        0
    }
    fn shift(&self, _: &Self::State) -> Vector {
        Vector::ZERO
    }
    /// Whether the rows inside leave their ground to it.
    fn flows(&self) -> bool {
        false
    }
    fn below(&self, _: &Self::State, _: &mut iced::Renderer, _: Layout<'_>, _: &Rectangle) {}
    fn above(&self, _: &Self::State, _: &mut iced::Renderer, _: Layout<'_>, _: &Rectangle) {}
    /// Tells an operation going through the page where Đóm is needed.
    fn report(&self, _: &Tree, _: Layout<'_>, _: &mut dyn Operation) {}
    /// Looks through what it is put around, when the pointer moved there.
    fn search(&self, _: &mut Self::State, _: &mut dyn FnMut(&mut dyn Operation)) {}
}

pub(super) fn with<'a, T: Trick + 'a>(content: impl Into<El<'a>>, trick: T) -> El<'a> {
    Element::new(With {
        content: content.into(),
        trick,
    })
}
/// A trick that draws everything itself.
fn alone<'a, T: Trick + 'a>(width: f32, height: f32, trick: T) -> El<'a> {
    with(space().width(width).height(height), trick)
}

struct With<'a, T> {
    content: El<'a>,
    trick: T,
}
#[derive(Default)]
struct Kept<S> {
    own: S,
    last: Option<Instant>,
    noticed: (bool, i32),
}

thread_local! {
    /// The rows being drawn have one ground between them, which follows the pointer.
    static FLOWS: Cell<bool> = const { Cell::new(false) };
}
pub(super) fn flowing() -> bool {
    FLOWS.get()
}

impl<T: Trick> Widget<Msg, Theme, iced::Renderer> for With<'_, T> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Kept<T::State>>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(Kept::<T::State>::default())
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
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
        self.trick.report(&tree.children[0], layout, operation);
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
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
        let kept = tree.state.downcast_mut::<Kept<T::State>>();
        let bounds = layout.bounds();
        // Only the part of it that is on screen.
        let over = cursor.is_over(self.trick.reach(bounds)) && cursor.is_over(*viewport);
        match event {
            Event::Window(window::Event::RedrawRequested(now)) => {
                if over && self.trick.flows() {
                    let (content, inside) = (&mut self.content, &mut tree.children[0]);
                    self.trick.search(&mut kept.own, &mut |operation| {
                        content
                            .as_widget_mut()
                            .operate(inside, layout, renderer, operation);
                    });
                }
                let frame = Frame {
                    dt: kept
                        .last
                        .map_or(0.016, |t| now.saturating_duration_since(t).as_secs_f32())
                        .clamp(0.001, 0.033),
                    moves: scroll::MOVES.load(Relaxed),
                    over,
                    layout,
                    cursor,
                };
                let again = self.trick.step(&mut kept.own, &frame) && frame.moves;
                kept.last = again.then_some(*now);
                if again {
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { .. } | mouse::Event::CursorLeft) => {
                let noticed = (over, self.trick.notices(bounds, cursor));
                if std::mem::replace(&mut kept.noticed, noticed) != noticed {
                    shell.request_redraw();
                }
            }
            _ => {}
        }
    }
    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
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
        let state = &tree.state.downcast_ref::<Kept<T::State>>().own;
        self.trick.below(state, renderer, layout, viewport);
        let before = FLOWS.replace(self.trick.flows() || FLOWS.get());
        let shift = self.trick.shift(state);
        let content = |renderer: &mut iced::Renderer| {
            self.content.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                layout,
                cursor,
                viewport,
            );
        };
        if shift == Vector::ZERO {
            content(renderer);
        } else {
            renderer.with_translation(shift, content);
        }
        FLOWS.set(before);
        self.trick.above(state, renderer, layout, viewport);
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
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

fn number(on: bool) -> f32 {
    f32::from(u8::from(on))
}
/// Draws `inside`, made for a picture as large as `place`, over everything so far.
fn paint(r: &mut iced::Renderer, place: Rectangle, view: &Rectangle, alpha: f32, inside: &str) {
    let (w, h) = (place.width, place.height);
    let place = crate::icons::on_pixels(place);
    let Some(area) = crate::icons::shown(place, view) else {
        return;
    };
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" {}>{inside}</svg>"#,
        crate::icons::canvas(w, h),
    );
    r.with_layer(area, |r| {
        let svg = Svg::new(Handle::from_memory(svg.into_bytes())).opacity(alpha);
        r.draw_svg(svg, place, place.expand(1.));
    });
}
/// The way from the middle of `bounds` to the pointer, as steps of a compass and how near it is,
/// so a pointer moving far away does not ask for frames all the time.
fn compass(bounds: Rectangle, cursor: mouse::Cursor) -> i32 {
    let Some(at) = cursor.land().position() else {
        return -1;
    };
    let way = at - bounds.center();
    let turn = (way.y.atan2(way.x) / std::f32::consts::TAU * 16.).round() as i32;
    turn.rem_euclid(16) * 4 + (way.x.hypot(way.y) / 20.).min(3.) as i32
}
/// Where eyes in the middle of `bounds` look, up to 1 each way.
fn look(bounds: Rectangle, cursor: mouse::Cursor) -> (f32, f32) {
    let seen = compass(bounds, cursor);
    if seen < 0 {
        return (0., 0.);
    }
    let (sin, cos) = ((seen / 4) as f32 / 16. * std::f32::consts::TAU).sin_cos();
    let near = ((seen % 4) as f32 / 2.).min(1.);
    (cos * near, sin * near)
}

// --- the chosen one of a row ---

/// A raised pill behind the chosen one of a row, which slides to the next one.
pub(super) struct Slide {
    pub at: Option<usize>,
    pub fill: Color,
    pub edge: Color,
    /// Two feelers on top of the pill, only for the places at the top.
    pub feelers: Option<Color>,
}
#[derive(Default)]
pub(super) struct Slid {
    shown: bool,
    x: (f32, f32),
    wide: (f32, f32),
    sway: (f32, f32),
}
impl Trick for Slide {
    type State = Slid;
    fn step(&self, s: &mut Slid, f: &Frame<'_>) -> bool {
        let chosen = self.at.and_then(|n| f.layout.children().nth(n));
        let Some(cell) = chosen.map(|c| c.bounds()) else {
            s.shown = false;
            return false;
        };
        let (bounds, before) = (f.layout.bounds(), s.x);
        let to = cell.x - bounds.x;
        // It appears where it is wanted instead of sliding in from nowhere.
        if !std::mem::replace(&mut s.shown, true) || !f.moves {
            (s.x, s.wide, s.sway) = ((to, 0.), (cell.width, 0.), (0., 0.));
        }
        s.x = spring(s.x, to, (300., 27.), f.dt);
        s.wide = spring(s.wide, cell.width, (300., 30.), f.dt);
        if self.feelers.is_none() {
            return s.x != (to, 0.) || s.wide != (cell.width, 0.);
        }
        // They lag behind the pill and lean to the pointer.
        let lean = f
            .cursor
            .land()
            .position()
            .filter(|p| (p.y - bounds.y).abs() < 160. && f.moves)
            .map_or(0., |p| {
                ((p.x - cell.center_x()) / 200.).clamp(-1., 1.) * 4.5
            });
        s.sway.1 -= (s.x.1 - before.1) * 0.05;
        s.sway = spring(s.sway, lean, (230., 11.), f.dt);
        s.x != (to, 0.) || s.wide != (cell.width, 0.) || s.sway != (lean, 0.)
    }
    fn notices(&self, bounds: Rectangle, cursor: mouse::Cursor) -> i32 {
        cursor
            .land()
            .position()
            .filter(|p| self.feelers.is_some() && (p.y - bounds.y).abs() < 160.)
            .map_or(0, |p| (p.x / 12.) as i32 + 1)
    }
    fn below(&self, s: &Slid, r: &mut iced::Renderer, layout: Layout<'_>, _: &Rectangle) {
        if self.at.is_none() || !s.shown {
            return;
        }
        let pill = self.pill(s, layout.bounds());
        r.fill_quad(
            Quad {
                bounds: pill,
                border: border::rounded(pill.height / 2.).width(1).color(self.edge),
                ..Default::default()
            },
            self.fill,
        );
    }
    fn above(&self, s: &Slid, r: &mut iced::Renderer, layout: Layout<'_>, _: &Rectangle) {
        const TALL: f32 = 18.;
        let (Some(color), Some(_), true) = (self.feelers, self.at, s.shown) else {
            return;
        };
        let pill = self.pill(s, layout.bounds());
        let place = Rectangle::new(
            Point::new(pill.center_x() - 30., pill.y - TALL + 1.),
            Size::new(60., TALL),
        );
        let (ink, lean) = (hatch::hex(color), s.sway.0.clamp(-13., 13.));
        let low = (lean.abs() * 0.25).min(3.);
        let mut inside = String::new();
        for side in [-1f32, 1.] {
            let (foot, tip) = (30. + side * 5., 30. + side * 11. + lean);
            let y = 4.4 + low + side * lean * 0.12;
            let _ = write!(
                inside,
                r#"<path d="M{foot} {TALL}Q{:.2} {:.2} {tip:.2} {y:.2}" fill="none" stroke="{ink}" stroke-width="2.3" stroke-linecap="round"/><circle cx="{tip:.2}" cy="{y:.2}" r="2.9" fill="{ink}"/>"#,
                foot + side * 1.2,
                8.5,
            );
        }
        // They reach out of the row, so its own clip does not count.
        paint(r, place, &place.expand(2.), color.a, &inside);
    }
}
impl Slide {
    fn pill(&self, s: &Slid, bounds: Rectangle) -> Rectangle {
        let long = (s.x.1.abs() * 0.022).min(18.);
        let flat = long * 0.14;
        Rectangle {
            x: bounds.x + s.x.0 - long / 2.,
            y: bounds.y + flat / 2.,
            width: s.wide.0 + long,
            height: bounds.height - flat,
        }
    }
}

// --- switches ---

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Knob {
    Plain,
    /// Day and night.
    Sun,
    /// Đóm's own head.
    Dom,
}
struct Switch {
    p: Colors,
    knob: Knob,
    on: f32,
}
#[derive(Default)]
struct Switched {
    at: Option<(f32, f32)>,
    look: (f32, f32),
}
pub(super) fn switch(p: Colors, on: f32, knob: Knob) -> El<'static> {
    alone(42., 24., Switch { p, knob, on })
}
impl Trick for Switch {
    type State = Switched;
    fn step(&self, s: &mut Switched, f: &Frame<'_>) -> bool {
        let to = if f.moves && self.knob != Knob::Sun && self.on > 0.5 {
            look(f.layout.bounds(), f.cursor)
        } else {
            (0., 0.)
        };
        let at = s.at.filter(|_| f.moves).unwrap_or((self.on, 0.));
        let at = spring(at, self.on, LIVELY, f.dt);
        s.at = Some(at);
        let k = (14. * f.dt).min(1.);
        s.look.0 += (to.0 - s.look.0) * k;
        s.look.1 += (to.1 - s.look.1) * k;
        if (s.look.0 - to.0).abs() + (s.look.1 - to.1).abs() < 0.04 {
            s.look = to;
        }
        at != (self.on, 0.) || s.look != to
    }
    fn notices(&self, bounds: Rectangle, cursor: mouse::Cursor) -> i32 {
        // Asleep, or without eyes.
        if self.on < 0.5 || self.knob == Knob::Sun {
            return 0;
        }
        compass(bounds, cursor)
    }
    fn above(&self, s: &Switched, r: &mut iced::Renderer, layout: Layout<'_>, view: &Rectangle) {
        let at = s.at.map_or(self.on, |a| a.0);
        let inside = knob(self.p, self.knob, at, s.look);
        paint(r, layout.bounds(), view, self.p.ink.a, &inside);
    }
}
/// A switch on 42 × 24, `at` going from 0 (off) to 1 (on) and a little past both.
fn knob(p: Colors, knob: Knob, at: f32, look: (f32, f32)) -> String {
    let k = at.clamp(0., 1.);
    // The picture fades as a whole.
    let whole = |c: Color| Color { a: 1., ..c };
    let (rule, muted, line) = (whole(p.rule), whole(p.muted), whole(p.line));
    let hex = |a: Color, b: Color| hatch::hex(mix(a, b, k));
    let (off, edge) = if p.dark() {
        (mix(p.sky, rule, 0.35), rule)
    } else {
        (mix(line, rule, 0.55), mix(rule, muted, 0.45))
    };
    let (on, lit) = match knob {
        Knob::Sun => (color!(0x33427a), color!(0x5466a8)),
        _ => (whole(p.blue), whole(p.blue)),
    };
    let (off, edge) = if knob == Knob::Sun {
        (color!(0xbfe0ff), color!(0x86b4e0))
    } else {
        (off, edge)
    };
    // It is a little longer on its way.
    let long = (k * (1. - k)) * 5.;
    let x = 12. + 18. * at.clamp(-0.08, 1.08);
    let mut s = format!(
        r#"<rect x=".5" y=".5" width="41" height="23" rx="11.5" fill="{}" stroke="{}"/>"#,
        hex(off, on),
        hex(edge, lit),
    );
    let (wide, tall) = (9. + long / 2., 9. - long * 0.15);
    let body = |fill: &str| {
        format!(
            r#"<rect x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" rx="{tall:.2}" fill="{fill}"/>"#,
            x - wide,
            12. - tall,
            wide * 2.,
            tall * 2.
        )
    };
    match knob {
        Knob::Sun => {
            // Stars, as the night comes.
            for (sx, sy) in [(9., 7.), (15., 16.), (20., 7.5)] {
                let _ = write!(
                    s,
                    r##"<circle cx="{sx}" cy="{sy}" r="1.3" fill="#fff" opacity="{k:.3}"/>"##
                );
            }
            let _ = write!(
                s,
                r#"<circle cx="{x:.2}" cy="12" r="11" fill="{}" opacity="{:.3}"/>"#,
                hex(color!(0xffc93c), color!(0xeef1f9)),
                0.35 - 0.17 * k,
            );
            s += &body(&hex(color!(0xffc93c), color!(0xeef1f9)));
            let _ = write!(
                s,
                r##"<g fill="#c3cbe0" opacity="{k:.3}"><circle cx="{:.2}" cy="9" r="2.3"/><circle cx="{:.2}" cy="15" r="1.8"/></g>"##,
                x + 2.6,
                x - 2.6,
            );
            return s;
        }
        Knob::Plain => s += &body("#ffffff"),
        Knob::Dom => {
            s += &body(&hex(color!(0xe9edf3), color!(0xffcf3f)));
            // The same outline cut by the edge of the cap.
            let _ = write!(
                s,
                r#"<path d="M{:.2} 9.4A{wide:.2} {tall:.2} 0 0 1 {:.2} 9.4Q{x:.2} 7.4 {:.2} 9.4Z" fill="{}"/>"#,
                x - wide + 0.4,
                x + wide - 0.4,
                x - wide + 0.4,
                hex(color!(0xaab4c4), color!(0x1b46b8)),
            );
        }
    }
    let low = if knob == Knob::Dom { 14. } else { 12. };
    eyes(
        &mut s,
        (x + look.0 * 2., low + look.1 * 1.6),
        (3.4, 1.7),
        k,
        &hex(color!(0x6b7686), color!(0x1b2238)),
    );
    s
}
/// Two eyes around `at`, closed at 0 and open at 1.
fn eyes(s: &mut String, at: (f32, f32), (apart, size): (f32, f32), open: f32, ink: &str) {
    let (rx, ry) = (
        size + 0.5 * (1. - open),
        (size * 1.45 * open).max(size * 0.5),
    );
    for side in [-1., 1.] {
        let _ = write!(
            s,
            r#"<ellipse cx="{:.2}" cy="{:.2}" rx="{rx:.2}" ry="{ry:.2}" fill="{ink}"/>"#,
            at.0 + side * apart,
            at.1 + (1. - open) * size * 0.6,
        );
    }
}

// --- blue buttons ---

/// Lifts a blue button under the pointer and opens two small wings beside it.
pub(super) struct Wings {
    pub live: bool,
    pub alpha: f32,
}
#[derive(Default)]
pub(super) struct Lifted {
    up: (f32, f32),
    /// Seconds it has been up, while the wings still beat.
    beat: f32,
}
/// How long the wings beat before they only stay open.
const BEATS: f32 = 1.4;
impl Trick for Wings {
    type State = Lifted;
    fn step(&self, s: &mut Lifted, f: &Frame<'_>) -> bool {
        let up = self.live && f.over && f.moves;
        let to = number(up);
        s.up = if f.moves {
            spring(s.up, to, (430., 24.), f.dt)
        } else {
            (to, 0.)
        };
        s.beat = if up { s.beat + f.dt } else { 0. };
        s.up != (to, 0.) || up && s.beat < BEATS
    }
    fn shift(&self, s: &Lifted) -> Vector {
        Vector::new(0., -3. * s.up.0)
    }
    fn above(&self, s: &Lifted, r: &mut iced::Renderer, layout: Layout<'_>, view: &Rectangle) {
        let out = s.up.0.clamp(0., 1.15);
        if out < 0.02 {
            return;
        }
        let b = layout.bounds() + self.shift(s);
        let calm = (1. - s.beat / BEATS).clamp(0., 1.).min(0.25) * 4.;
        let turn = 8. + (s.beat * 34.).sin() * 17. * calm;
        for side in [-1f32, 1.] {
            let root = if side < 0. {
                b.x + 2.
            } else {
                b.x + b.width - 2.
            };
            let place = Rectangle::new(
                Point::new(
                    if side < 0. { root - 24. } else { root },
                    b.center_y() - 19.,
                ),
                Size::new(24., 26.),
            );
            let foot = if side < 0. { 24. } else { 0. };
            let inside = format!(
                r##"<g transform="translate({foot} 17) scale({:.3} {out:.3}) rotate({:.2})"><path d="M0 1C3 -9 13 -13 19 -8C22 -3 14 4 0 3Z" fill="#dbe6ff" stroke="#7ea3ef" stroke-width="1.5" stroke-linejoin="round"/></g>"##,
                side * out,
                turn - 8.,
            );
            // Past the edge of a list, but never over what is above or below it.
            let wide = Rectangle {
                x: view.x - 24.,
                width: view.width + 48.,
                ..*view
            };
            paint(r, place, &wide, self.alpha, &inside);
        }
    }
}

// --- icons ---

/// An icon that answers the pointer in its own way.
struct Lively {
    name: &'static str,
    size: f32,
    color: Color,
    /// What the icon opened is open.
    on: bool,
    /// How far its button reaches past it, left and right.
    around: (f32, f32),
}
#[derive(Default)]
struct Life {
    up: (f32, f32),
    swing: f32,
    was: bool,
}
pub(super) fn lively(
    name: &'static str,
    size: u32,
    color: Color,
    side: f32,
    on: bool,
    around: (f32, f32),
) -> El<'static> {
    let trick = Lively {
        name,
        size: size as f32,
        color,
        on,
        around,
    };
    alone(side, side, trick)
}
impl Trick for Lively {
    type State = Life;
    fn reach(&self, b: Rectangle) -> Rectangle {
        Rectangle {
            x: b.x - self.around.0,
            width: b.width + self.around.0 + self.around.1,
            ..b
        }
    }
    fn step(&self, s: &mut Life, f: &Frame<'_>) -> bool {
        let to = number(f.over && f.moves || self.on && self.name == "gear");
        if !f.moves {
            *s = Life {
                up: (to, 0.),
                ..Life::default()
            };
            return false;
        }
        if f.over && !s.was {
            s.swing = 1.;
        }
        s.was = f.over;
        s.up = spring(s.up, to, (260., 17.), f.dt);
        s.swing = (s.swing - f.dt / 0.9).max(0.);
        s.up != (to, 0.) || s.swing > 0.
    }
    fn above(&self, s: &Life, r: &mut iced::Renderer, layout: Layout<'_>, view: &Rectangle) {
        let (k, t) = (s.up.0, s.swing);
        // A swing that dies out, from the moment the pointer came.
        let wave = (t * 21.).sin() * t * t;
        let how = match self.name {
            "bell" => format!("rotate({:.2} 12 3)", wave * 26.),
            "gear" => format!("rotate({:.2} 12 12)", k * 60.),
            "plus" => format!("rotate({:.2} 12 12)", k * 90.),
            "search" => format!(
                "translate({:.2} {:.2}) translate(12 12) scale({:.3}) translate(-12 -12)",
                -1.3 * k,
                -1.3 * k,
                1. + 0.12 * k
            ),
            "left" => format!("translate({:.2} 0)", -2.6 * k),
            "right" => format!("translate({:.2} 0)", 2.6 * k),
            "filter" => format!(
                "translate(12 12) scale({:.3} {:.3}) translate(-12 -12)",
                1. - 0.16 * k,
                1. + 0.06 * k
            ),
            // Squashed and up again.
            _ => format!(
                "translate(12 20) scale({:.3} {:.3}) translate(-12 -20)",
                1. + wave * 0.2,
                1. - wave * 0.2
            ),
        };
        let (b, scale) = (layout.bounds(), self.size / 24.);
        let (path, width) = crate::icons::strokes(self.name, self.size as u32);
        let inside = format!(
            r#"<g transform="translate({} {}) scale({scale})"><path transform="{how}" d="{path}" fill="none" stroke="{}" stroke-width="{width}" stroke-linecap="round" stroke-linejoin="round"/></g>"#,
            (b.width - self.size) / 2.,
            (b.height - self.size) / 2.,
            hatch::hex(self.color),
        );
        paint(r, b, view, self.color.a, &inside);
    }
}

/// The week as seven columns, the month as a grid of dots, which drop in when chosen.
struct Pieces {
    month: bool,
    on: bool,
    color: Color,
}
#[derive(Default)]
struct Dropped {
    was: Option<bool>,
    time: f32,
}
impl Dropped {
    /// Time goes from 0 to 1 each time it is chosen, not when it first shows.
    fn start(&mut self, on: bool, f: &Frame<'_>, rate: f32) -> bool {
        self.time = match self.was.replace(on) {
            Some(was) if on && f.moves => {
                if was {
                    (self.time + f.dt * rate).min(1.)
                } else {
                    0.
                }
            }
            _ => 1.,
        };
        self.time < 1.
    }
}
pub(super) fn pieces(month: bool, on: bool, color: Color) -> El<'static> {
    alone(17., 14., Pieces { month, on, color })
}
impl Trick for Pieces {
    type State = Dropped;
    fn step(&self, s: &mut Dropped, f: &Frame<'_>) -> bool {
        s.start(self.on, f, 1.)
    }
    fn above(&self, s: &Dropped, r: &mut iced::Renderer, layout: Layout<'_>, view: &Rectangle) {
        let mut inside = format!(r#"<g fill="{}">"#, hatch::hex(self.color));
        for n in 0..if self.month { 15 } else { 7 } {
            let t = ((s.time - n as f32 * 0.03) / 0.3).clamp(0., 1.);
            // Past its place and back.
            let fall = (1. - t).powi(2) * (1. - 2.7 * t) * -9.;
            let (x, y, w, h) = if self.month {
                ((n % 5) as f32 * 3.5, (n / 5) as f32 * 4.8 + 0.8, 2.6, 2.6)
            } else {
                (n as f32 * 2.45, 1., 1.6, 12.)
            };
            let _ = write!(
                inside,
                r#"<rect x="{x:.2}" y="{:.2}" width="{w}" height="{h}" rx="{}" opacity="{:.2}"/>"#,
                y + fall,
                w / 2.,
                (t * 3.).min(1.),
            );
        }
        inside.push_str("</g>");
        paint(r, layout.bounds(), view, self.color.a, &inside);
    }
}

/// How long before: a clock with that much of it filled, which rings when chosen.
struct Clock {
    p: Colors,
    hours: i64,
    on: bool,
}
pub(super) fn clock(p: Colors, minutes: i64, on: bool) -> El<'static> {
    let hours = minutes / 60;
    alone(18., 18., Clock { p, hours, on })
}
impl Trick for Clock {
    type State = Dropped;
    fn step(&self, s: &mut Dropped, f: &Frame<'_>) -> bool {
        s.start(self.on, f, 1.8)
    }
    fn above(&self, s: &Dropped, r: &mut iced::Renderer, layout: Layout<'_>, view: &Rectangle) {
        let left = if self.on { 1. - s.time } else { 0. };
        let turn = (left * 22.).sin() * left * 20.;
        let p = self.p;
        let ring = hatch::hex(if self.on { p.blue } else { p.ink3 });
        let quiet = hatch::hex(mix(p.ink3, p.paper, 0.45));
        let (full, night) = if self.on {
            ("#ffbe2e", if p.dark() { "#7d8fd0" } else { "#33427a" })
        } else {
            (quiet.as_str(), ring.as_str())
        };
        let face = |x: f32, y: f32, r: f32| {
            format!(
                r#"<circle cx="{x}" cy="{y}" r="{r}" fill="none" stroke="{ring}" stroke-width="1.6"/>"#
            )
        };
        let mut inside = format!(r#"<g transform="rotate({turn:.2} 9 9)">"#);
        let few = match self.hours {
            0 => {
                let _ = write!(
                    inside,
                    r#"{}<path d="M9 9V3.6A5.4 5.4 0 0 1 14.4 9Z" fill="{full}"/>"#,
                    face(9., 9., 7.6)
                );
                0
            }
            1 => 1,
            2 => 2,
            3..12 => 3,
            // A day is half light and half night.
            12..48 => {
                let _ = write!(
                    inside,
                    r#"{}<path d="M9 3.4A5.6 5.6 0 0 1 9 14.6Z" fill="{full}"/><path d="M9 3.4A5.6 5.6 0 0 0 9 14.6Z" fill="{night}"/>"#,
                    face(9., 9., 7.6)
                );
                0
            }
            // Several days: a page of a calendar with more light for more days.
            _ => {
                let _ = write!(
                    inside,
                    r#"<rect x="1.6" y="2.6" width="14.8" height="13.8" rx="3.6" fill="none" stroke="{ring}" stroke-width="1.6"/>"#
                );
                let days = (self.hours / 24).min(7);
                for n in 0..days {
                    let (row, n) = (n / 4, n % 4);
                    let in_row = if row == 0 { days.min(4) } else { days - 4 };
                    let _ = write!(
                        inside,
                        r#"<circle cx="{:.2}" cy="{}" r="1.4" fill="{full}"/>"#,
                        9. + (n as f32 - (in_row - 1) as f32 / 2.) * 3.2,
                        if days > 4 { 7.6 + row as f32 * 4. } else { 9.6 },
                    );
                }
                0
            }
        };
        let places: &[(f32, f32, f32)] = match few {
            0 => &[],
            1 => &[(9., 9., 7.6)],
            2 => &[(5., 9., 4.), (13., 9., 4.)],
            _ => &[(5., 12., 4.), (13., 12., 4.), (9., 5., 4.)],
        };
        for &(x, y, r) in places {
            let _ = write!(
                inside,
                r#"<circle cx="{x}" cy="{y}" r="{:.1}" fill="{full}"/>{}"#,
                r - 2.,
                face(x, y, r)
            );
        }
        inside.push_str("</g>");
        paint(r, layout.bounds(), view, p.ink.a, &inside);
    }
}

/// The circles of the work a filter would keep, which spread under the pointer.
struct Fan {
    circles: Vec<(Color, Color)>,
    around: f32,
}
const CIRCLE: f32 = 13.;
pub(super) fn fan(circles: Vec<(Color, Color)>, around: f32) -> El<'static> {
    let wide = CIRCLE + 9. * circles.len().saturating_sub(1) as f32;
    alone(wide + 12., 18., Fan { circles, around })
}
impl Trick for Fan {
    type State = (f32, f32);
    fn reach(&self, b: Rectangle) -> Rectangle {
        Rectangle {
            x: b.x - self.around,
            width: b.width + self.around,
            ..b.expand(8.)
        }
    }
    fn step(&self, s: &mut (f32, f32), f: &Frame<'_>) -> bool {
        let to = number(f.over && f.moves);
        *s = if f.moves {
            spring(*s, to, (380., 19.), f.dt)
        } else {
            (to, 0.)
        };
        *s != (to, 0.)
    }
    fn above(&self, s: &(f32, f32), r: &mut iced::Renderer, layout: Layout<'_>, _: &Rectangle) {
        let b = layout.bounds();
        let count = self.circles.len();
        for (n, &(fill, edge)) in self.circles.iter().enumerate() {
            let back = (count - 1 - n) as f32;
            let side = CIRCLE * (1. + 0.08 * s.0);
            let x = b.x + b.width - CIRCLE - back * (9. + 2.4 * s.0);
            r.fill_quad(
                Quad {
                    bounds: Rectangle::new(
                        Point::new(x, b.center_y() - side / 2.),
                        Size::new(side, side),
                    ),
                    border: border::rounded(side / 2.).width(1.8).color(edge),
                    ..Default::default()
                },
                fill,
            );
        }
    }
}

// --- circles to tick ---

/// A circle shivers under the pointer and opens its eyes: it knows what comes.
pub(super) struct Scared {
    pub ink: Color,
    pub done: bool,
}
#[derive(Default)]
pub(super) struct Fear {
    open: (f32, f32),
    time: f32,
}
impl Trick for Scared {
    type State = Fear;
    fn step(&self, s: &mut Fear, f: &Frame<'_>) -> bool {
        let awake = f.over && !self.done;
        let to = number(awake);
        if !f.moves {
            (s.open, s.time) = ((to, 0.), 1.);
            return false;
        }
        s.time = if awake { (s.time + f.dt).min(1.) } else { 0. };
        s.open = spring(s.open, to, LIVELY, f.dt);
        s.open != (to, 0.) || awake && s.time < 0.6
    }
    fn shift(&self, s: &Fear) -> Vector {
        let left = (1. - s.time / 0.5).max(0.);
        if s.time == 0. || left == 0. {
            return Vector::ZERO;
        }
        Vector::new((s.time * 70.).sin() * 1.7 * left, 0.)
    }
    fn above(&self, s: &Fear, r: &mut iced::Renderer, layout: Layout<'_>, view: &Rectangle) {
        let open = s.open.0.clamp(0., 1.);
        if self.done || open < 0.05 {
            return;
        }
        let b = layout.bounds() + self.shift(s);
        let mut inside = String::new();
        let middle = (b.width / 2., b.height / 2.);
        eyes(
            &mut inside,
            middle,
            (3.9, 1.75),
            open,
            &hatch::hex(self.ink),
        );
        paint(r, b, view, self.ink.a * open, &inside);
    }
}

// --- rows ---

/// One ground for a list of rows, which flows to the one under the pointer.
pub(super) struct Flow {
    pub color: Color,
    pub radius: f32,
}
#[derive(Default)]
pub(super) struct Flowed {
    found: Option<Rectangle>,
    rows: Vec<(Rectangle, bool)>,
    y: (f32, f32),
    tall: (f32, f32),
    x: (f32, f32),
    wide: (f32, f32),
    seen: f32,
}
/// Marks a row that is no tab stop or not half as wide as its list; `Flow` finds the others by
/// themselves.
pub(super) fn row_of_flow<'a>(content: impl Into<El<'a>>) -> El<'a> {
    container(content).id(ROW.clone()).into()
}
static ROW: LazyLock<Id> = LazyLock::new(|| Id::new("flow-row"));

struct Rows<'a>(&'a mut Vec<(Rectangle, bool)>);
impl Operation for Rows<'_> {
    fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
        visit(self);
    }
    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if id == Some(&*ROW) {
            self.0.push((bounds, true));
        }
    }
    fn focusable(&mut self, _: Option<&Id>, bounds: Rectangle, _: &mut dyn Focusable) {
        self.0.push((bounds, false));
    }
    fn scrollable(
        &mut self,
        _: Option<&Id>,
        _: Rectangle,
        _: Rectangle,
        _: Vector,
        _: &mut dyn Target,
    ) {
    }
}
impl Trick for Flow {
    type State = Flowed;
    fn flows(&self) -> bool {
        true
    }
    fn notices(&self, _: Rectangle, cursor: mouse::Cursor) -> i32 {
        cursor
            .position()
            .map_or(0, |p| (p.y / 4.) as i32 * 1000 + (p.x / 8.) as i32)
    }
    fn search(&self, s: &mut Flowed, look: &mut dyn FnMut(&mut dyn Operation)) {
        s.rows.clear();
        look(&mut Rows(&mut s.rows));
    }
    fn step(&self, s: &mut Flowed, f: &Frame<'_>) -> bool {
        let bounds = f.layout.bounds();
        // The circle or the switch in a row is not the row, nor is a button beside it: that one has
        // its own ground.
        let under = f.cursor.position().filter(|_| f.over).and_then(|at| {
            s.rows
                .iter()
                .find(|(r, marked)| {
                    let least = if *marked { 120. } else { bounds.width / 2. };
                    r.contains(at) && r.width > least
                })
                .map(|r| r.0)
        });
        let to = number(under.is_some());
        if let Some(row) = under {
            let (y, x) = (row.y - bounds.y, row.x - bounds.x);
            if s.seen < 0.02 || !f.moves {
                (s.y, s.tall) = ((y, 0.), (row.height, 0.));
                (s.x, s.wide) = ((x, 0.), (row.width, 0.));
            }
            s.found = Some(Rectangle { x, y, ..row });
        }
        let Some(row) = s.found else {
            return false;
        };
        if !f.moves {
            s.seen = to;
            return false;
        }
        let mut rests = true;
        for (at, to) in [
            (&mut s.x, row.x),
            (&mut s.y, row.y),
            (&mut s.wide, row.width),
            (&mut s.tall, row.height),
        ] {
            *at = spring(*at, to, (520., 38.), f.dt);
            rests &= *at == (to, 0.);
        }
        s.seen += (to - s.seen) * (16. * f.dt).min(1.);
        if (to - s.seen).abs() < 0.02 {
            s.seen = to;
        }
        s.seen != to || !rests
    }
    fn below(&self, s: &Flowed, r: &mut iced::Renderer, layout: Layout<'_>, _: &Rectangle) {
        if s.seen < 0.02 {
            return;
        }
        let b = layout.bounds();
        r.fill_quad(
            Quad {
                bounds: Rectangle::new(
                    Point::new(b.x + s.x.0, b.y + s.y.0),
                    Size::new(s.wide.0, s.tall.0),
                ),
                border: border::rounded(self.radius),
                ..Default::default()
            },
            self.color.scale_alpha(s.seen),
        );
    }
}

// --- days ---

/// Behind the days of a month: a warm band from today to the chosen one, and the chosen one's
/// mark, which hops over. Days count from the first cell; the grid has a row for each week.
pub(super) struct Days {
    pub band: Option<(usize, usize)>,
    pub chosen: Option<usize>,
    /// Has a dot under it, unless it is the chosen one.
    pub today: Option<usize>,
    pub warm: Color,
    pub mark: Color,
    /// Rows above the first week.
    pub above: usize,
}
#[derive(Default)]
pub(super) struct Hopped {
    at: Option<(f32, f32)>,
    from: (f32, f32),
    time: f32,
    to: Option<usize>,
}
impl Days {
    fn cell(&self, layout: Layout<'_>, n: usize) -> Option<Rectangle> {
        layout
            .children()
            .nth(self.above + n / 7)?
            .children()
            .nth(n % 7)
            .map(|c| c.bounds())
    }
}
impl Trick for Days {
    type State = Hopped;
    fn step(&self, s: &mut Hopped, f: &Frame<'_>) -> bool {
        let place = self.chosen.and_then(|n| self.cell(f.layout, n));
        let Some(cell) = place else {
            *s = Hopped::default();
            return false;
        };
        let bounds = f.layout.bounds();
        let to = (cell.center_x() - bounds.x, cell.center_y() - bounds.y);
        if s.to != self.chosen {
            s.from = s.at.unwrap_or(to);
            s.time = if s.at.is_some() { 0. } else { 1. };
            s.to = self.chosen;
        }
        s.time = if f.moves {
            (s.time + f.dt / 0.34).min(1.)
        } else {
            1.
        };
        let (t, far) = (s.time, (to.0 - s.from.0).hypot(to.1 - s.from.1));
        let e = t * t * (3. - 2. * t);
        s.at = Some((
            s.from.0 + (to.0 - s.from.0) * e,
            s.from.1 + (to.1 - s.from.1) * e
                - (std::f32::consts::PI * t).sin() * (far * 0.3).min(22.),
        ));
        t < 1.
    }
    fn below(&self, s: &Hopped, r: &mut iced::Renderer, layout: Layout<'_>, _: &Rectangle) {
        for (from, to) in self.band.into_iter().flat_map(weeks) {
            let (Some(a), Some(b)) = (self.cell(layout, from), self.cell(layout, to)) else {
                continue;
            };
            let side = a.height.min(28.);
            r.fill_quad(
                Quad {
                    bounds: Rectangle::new(
                        Point::new(a.center_x() - side / 2., a.center_y() - side / 2.),
                        Size::new(b.center_x() - a.center_x() + side, side),
                    ),
                    border: border::rounded(side / 2.),
                    ..Default::default()
                },
                self.warm,
            );
        }
        if let Some(cell) = self.today.and_then(|n| self.cell(layout, n)) {
            r.fill_quad(
                Quad {
                    bounds: Rectangle::new(
                        Point::new(cell.center_x() - 2., cell.y + cell.height - 4.),
                        Size::new(4., 4.),
                    ),
                    border: border::rounded(2),
                    ..Default::default()
                },
                color!(0xf0a800).scale_alpha(self.mark.a),
            );
        }
        if let (Some((x, y)), Some(cell)) = (s.at, self.chosen.and_then(|n| self.cell(layout, n))) {
            let side = cell.height.min(28.);
            let b = layout.bounds();
            r.fill_quad(
                Quad {
                    bounds: Rectangle::new(
                        Point::new(b.x + x - side / 2., b.y + y - side / 2.),
                        Size::new(side, side),
                    ),
                    border: border::rounded(side / 2.),
                    ..Default::default()
                },
                self.mark,
            );
        }
    }
}
/// The days from `a` to `b` cut into weeks.
fn weeks((a, b): (usize, usize)) -> impl Iterator<Item = (usize, usize)> {
    (a / 7..=b / 7).map(move |w| (a.max(w * 7), b.min(w * 7 + 6)))
}

// --- places for Đóm ---

/// A text field Đóm comes to and stands on while it is typed in.
struct Field {
    value: String,
    /// How far above the text its edge is, and how much of the edge has a name over it.
    edge: f32,
    name: f32,
}
pub(super) fn field<'a>(input: impl Into<El<'a>>, value: &str, edge: f32, name: f32) -> El<'a> {
    let value = value.to_owned();
    with(input, Field { value, edge, name })
}
fn text_state(tree: &Tree) -> Option<&date_input::InputState> {
    if tree.tag == tree::Tag::of::<date_input::InputState>() {
        return Some(tree.state.downcast_ref());
    }
    tree.children.first().and_then(text_state)
}
impl Trick for Field {
    type State = ();
    fn step(&self, (): &mut (), _: &Frame<'_>) -> bool {
        false
    }
    fn report(&self, tree: &Tree, layout: Layout<'_>, operation: &mut dyn Operation) {
        use iced::advanced::text::{self, Paragraph as _};
        use iced::widget::text_input::{Value, cursor};
        let Some(state) = text_state(tree).filter(|s| s.is_focused()) else {
            return;
        };
        let at = match state.cursor().state(&Value::new(&self.value)) {
            cursor::State::Index(at) => at,
            cursor::State::Selection { end, .. } => end,
        };
        // The text is the first thing inside the field.
        let b = layout.bounds();
        let inside = layout.children().next().map_or(b, |l| l.bounds());
        let before: String = self.value.chars().take(at).collect();
        let text = <iced::Renderer as text::Renderer>::Paragraph::with_text(text::Text {
            content: before.as_str(),
            bounds: Size::INFINITE,
            size: iced::Pixels(inside.height / 1.3),
            line_height: text::LineHeight::default(),
            font: FONT,
            align_x: text::Alignment::Left,
            align_y: iced::alignment::Vertical::Top,
            shaping: text::Shaping::Advanced,
            wrapping: text::Wrapping::None,
        });
        let first = b.x + self.name.min(b.width - 20.).max(14.);
        let last = (b.x + b.width - 20.).max(first);
        let x = (inside.x + text.min_bounds().width).clamp(first, last);
        let mut place = dom_view::Place::Field(x.round(), b.y - self.edge);
        operation.custom(None, b, &mut place);
    }
}

/// Something that is loading: Đóm flies around it.
pub(super) struct Loading(pub bool);
impl Trick for Loading {
    type State = ();
    fn step(&self, (): &mut (), _: &Frame<'_>) -> bool {
        false
    }
    fn report(&self, _: &Tree, layout: Layout<'_>, operation: &mut dyn Operation) {
        if self.0 {
            let b = layout.bounds();
            operation.custom(None, b, &mut dom_view::Place::Loading(b));
        }
    }
}

// --- what Đóm just ate ---

/// Đóm's belly with the circle it ate, getting smaller until it can no longer be given back.
struct Belly {
    food: (Color, Color),
    /// What is left of the time to take it back, 1 to 0, and how much goes in a second.
    left: f32,
    rate: f32,
}
pub(super) fn belly(food: (Color, Color), left: f32, rate: f32) -> El<'static> {
    alone(30., 28., Belly { food, left, rate })
}
impl Trick for Belly {
    type State = Option<(f32, f32)>;
    fn step(&self, s: &mut Self::State, f: &Frame<'_>) -> bool {
        // The page only says how much is left when it is rebuilt; time goes on in between.
        let (said, left) = s.unwrap_or((self.left, self.left));
        let left = if said == self.left && f.moves {
            left - self.rate * f.dt
        } else {
            self.left
        };
        *s = Some((self.left, left.max(0.)));
        left > 0.
    }
    fn above(&self, s: &Self::State, r: &mut iced::Renderer, layout: Layout<'_>, view: &Rectangle) {
        let left = s.map_or(self.left, |s| s.1);
        let fill = if self.food.0.a > 0. {
            hatch::hex(self.food.0)
        } else {
            "#ffffff".into()
        };
        let inside = format!(
            r##"<rect x="1" y="1" width="28" height="26" rx="13" fill="#ffcf3f"/><path d="M1.6 9.8A13.4 12 0 0 1 28.4 9.8Q15 6.4 1.6 9.8Z" fill="#2f62e6"/><circle cx="10.6" cy="12.2" r="1.5" fill="{NIGHT}"/><circle cx="19.4" cy="12.2" r="1.5" fill="{NIGHT}"/><circle cx="15" cy="20" r="{:.2}" fill="{fill}" stroke="{}" stroke-width="1.5"/>"##,
            1.2 + 3.8 * left.clamp(0., 1.),
            hatch::hex(self.food.1),
        );
        paint(r, layout.bounds(), view, 1., &inside);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_band_of_days_is_cut_into_weeks() {
        let cut = |a, b| weeks((a, b)).collect::<Vec<_>>();
        assert_eq!(cut(3, 5), [(3, 5)]);
        assert_eq!(cut(3, 15), [(3, 6), (7, 13), (14, 15)]);
        assert_eq!(cut(6, 7), [(6, 6), (7, 7)]);
    }

    #[test]
    fn every_switch_is_a_whole_picture_at_every_moment() {
        for p in [LIGHT, DARK, LIGHT.fade(0.3)] {
            for face in [Knob::Plain, Knob::Sun, Knob::Dom] {
                for at in [-0.05, 0., 0.5, 1., 1.05] {
                    let s = knob(p, face, at, (1., -1.));
                    assert!(!s.contains("NaN") && s.starts_with("<rect"), "{s}");
                }
            }
            // On and off never look alike.
            assert_ne!(
                knob(p, Knob::Plain, 0., (0., 0.)),
                knob(p, Knob::Plain, 1., (0., 0.))
            );
        }
    }

    #[test]
    fn eyes_follow_the_pointer_in_steps() {
        let b = Rectangle::new(Point::ORIGIN, Size::new(40., 24.));
        let at = |x, y| mouse::Cursor::Available(Point::new(x, y));
        let right = look(b, at(300., 12.));
        assert!(right.0 > 0.9 && right.1.abs() < 0.1, "{right:?}");
        assert_eq!(compass(b, at(300., 12.)), compass(b, at(420., 14.)));
        assert_ne!(compass(b, at(300., 12.)), compass(b, at(20., 300.)));
        assert_eq!(look(b, mouse::Cursor::Unavailable), (0., 0.));
    }
}
