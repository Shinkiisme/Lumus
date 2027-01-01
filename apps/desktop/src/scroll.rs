//! Scrolling areas with Đóm as the handle, sliding along a thin thread.
//!
//! When Đóm has nothing else to do it comes and is the handle itself; the other threads hold a
//! light, which wakes up under the pointer.
//!
//! iced cannot change the shape of its own bar, so that one stays hidden and this draws around it.
use super::{dom_view::Rider, *};
use iced::advanced::{
    Clipboard, Layout, Renderer as _, Shell, Widget, layout, mouse, overlay,
    renderer::{self, Quad},
    svg::{Handle, Renderer as _, Svg},
    widget::{
        Id, Operation, Tree,
        operation::scrollable::{AbsoluteOffset, Scrollable as Target},
        tree,
    },
};
use iced::{Event, Point, Rectangle, Vector, touch};
use std::{
    sync::atomic::{AtomicBool, Ordering::Relaxed},
    time::Duration,
};

/// Whether the light may turn into Đóm. Someone who put Đóm away keeps only the light.
pub(super) static AWAKE: AtomicBool = AtomicBool::new(true);
/// Whether the system allows motion, kept here because asking on every frame is slow.
pub(super) static MOVES: LazyLock<AtomicBool> = LazyLock::new(|| AtomicBool::new(motion_allowed()));

/// From the ends of the thread to the furthest places of the handle.
const END: f32 = 16.;
/// How far from the thread the pointer still takes hold of it.
const REACH: f32 = 10.;
/// The picture of the handle, tall enough for the trail on either side.
const PICTURE: (f32, f32) = (64., 190.);
const TRAIL: f32 = 70.;
const LEFT: f32 = 26.;
const RIGHT: f32 = 8.;

pub(super) struct Scroll<'a> {
    inner: widget::Scrollable<'a, Msg>,
    dark: bool,
    beside: f32,
    slack: f32,
    parts: Vec<Id>,
}
pub(super) fn scroller<'a>(dark: bool, content: impl Into<El<'a>>) -> Scroll<'a> {
    Scroll {
        inner: widget::scrollable(content).id(Id::unique()).direction(
            widget::scrollable::Direction::Vertical(widget::scrollable::Scrollbar::hidden()),
        ),
        dark,
        beside: 12.,
        slack: 1.,
        parts: vec![],
    }
}
impl<'a> Scroll<'a> {
    /// Where the thread hangs, counted from the right edge: outside it, or inside when negative.
    pub fn thread(mut self, beside: f32) -> Self {
        self.beside = beside;
        self
    }
    /// No thread while less than this is out of sight, such as only the margins.
    pub fn slack(mut self, slack: f32) -> Self {
        self.slack = slack;
        self
    }
    /// Containers inside that the thread marks with a knot, such as the headings of a long post.
    pub fn parts(mut self, parts: Vec<Id>) -> Self {
        self.parts = parts;
        self
    }
    pub fn id(mut self, id: impl Into<Id>) -> Self {
        self.inner = self.inner.id(id);
        self
    }
    pub fn width(mut self, width: impl Into<iced::Length>) -> Self {
        self.inner = self.inner.width(width);
        self
    }
    pub fn height(mut self, height: impl Into<iced::Length>) -> Self {
        self.inner = self.inner.height(height);
        self
    }
    pub fn on_scroll(mut self, f: impl Fn(widget::scrollable::Viewport) -> Msg + 'a) -> Self {
        self.inner = self.inner.on_scroll(f);
        self
    }
}
impl<'a> From<Scroll<'a>> for El<'a> {
    fn from(s: Scroll<'a>) -> Self {
        Element::new(Thread {
            content: s.inner.into(),
            dark: s.dark,
            beside: s.beside,
            slack: s.slack,
            parts: s.parts,
        })
    }
}

struct Thread<'a> {
    content: El<'a>,
    dark: bool,
    beside: f32,
    slack: f32,
    parts: Vec<Id>,
}

/// Finds how far down the area each of these parts starts.
struct Parts<'a> {
    wanted: &'a [Id],
    top: f32,
    found: Vec<f32>,
}
impl Operation for Parts<'_> {
    fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
        visit(self);
    }
    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if id.is_some_and(|id| self.wanted.contains(id)) {
            self.found.push(bounds.y - self.top);
        }
    }
    fn scrollable(
        &mut self,
        _: Option<&Id>,
        _: Rectangle,
        content: Rectangle,
        _: Vector,
        _: &mut dyn Target,
    ) {
        self.top = content.y;
    }
}

/// Reads how far the area is scrolled, and moves it when told to. It does not look inside.
#[derive(Default)]
struct Reach {
    to: Option<f32>,
    offset: f32,
    room: f32,
}
impl Operation for Reach {
    fn traverse(&mut self, _: &mut dyn FnMut(&mut dyn Operation)) {}
    fn scrollable(
        &mut self,
        _: Option<&Id>,
        bounds: Rectangle,
        content: Rectangle,
        translation: Vector,
        state: &mut dyn Target,
    ) {
        self.room = (content.height - bounds.height).max(0.);
        self.offset = translation.y;
        if let Some(y) = self.to {
            self.offset = y.clamp(0., self.room);
            state.scroll_to(AbsoluteOffset {
                x: None,
                y: Some(self.offset),
            });
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Face {
    Open,
    Closed,
    Big,
    Crossed,
}

/// What the handle is doing. Lengths are in pixels, `mouse` is relative to the top of the thread.
#[derive(Debug)]
struct Bob {
    /// Scrolled part of the page, 0 to 1. None when it all fits.
    at: Option<f32>,
    offset: f32,
    mouse: (f32, f32),
    over: bool,
    /// Where on the handle the pointer holds it.
    grab: Option<f32>,
    last: Option<Instant>,
    /// The last time a hand moved the page, not the app.
    hand: Option<Instant>,
    speed: f32,
    awake: f32,
    bend: (f32, f32),
    tall: (f32, f32),
    dizzy: Option<Instant>,
    flap: f32,
    /// Đóm itself sits here.
    home: bool,
    /// Where the parts of the page start on the thread, 0 to 1, and for how long a page that is.
    knots: Vec<f32>,
    room: f32,
}
impl Default for Bob {
    fn default() -> Self {
        Self {
            at: None,
            offset: 0.,
            mouse: (0., 0.),
            over: false,
            grab: None,
            last: None,
            hand: None,
            speed: 0.,
            awake: 0.,
            bend: (0., 0.),
            tall: (1., 0.),
            dizzy: None,
            flap: 0.,
            home: false,
            knots: vec![],
            room: 0.,
        }
    }
}
fn track(height: f32) -> f32 {
    (height - 2. * END).max(1.)
}
impl Bob {
    fn y(&self, height: f32) -> Option<f32> {
        self.at.map(|at| END + track(height) * at)
    }
    /// Đóm sits down on the thread, which gives way a little, or leaves it.
    fn seat(&mut self, home: bool) {
        if home && !self.home {
            self.bend.1 = -190.;
        }
        self.home = home;
    }
    fn face(&self, rider: Option<Rider>) -> Face {
        if self.dizzy.is_some() {
            Face::Crossed
        } else if self.grab.is_some() {
            Face::Big
        } else if rider.is_some_and(|r| r.blinks) {
            Face::Closed
        } else {
            Face::Open
        }
    }
    /// One frame. True while something still moves.
    fn step(
        &mut self,
        now: Instant,
        (offset, room): (f32, f32),
        height: f32,
        moves: bool,
        dom: bool,
    ) -> bool {
        let dt = self
            .last
            .map_or(0.016, |t| now.saturating_duration_since(t).as_secs_f32())
            .clamp(0.001, 0.033);
        self.last = Some(now);
        let before = self.at;
        let moved = offset - self.offset;
        self.offset = offset;
        if room < 1. {
            *self = Self {
                mouse: self.mouse,
                home: self.home,
                ..Self::default()
            };
            return before.is_some();
        }
        let at = (offset / room).clamp(0., 1.);
        self.at = Some(at);
        if self.dizzy.is_some_and(|t| now >= t) {
            self.dizzy = None;
        }
        let wake = dom && (self.over || self.grab.is_some() || self.dizzy.is_some());
        let wake = f32::from(u8::from(wake));
        if !moves {
            self.speed = 0.;
            self.awake = wake;
            self.bend = (0., 0.);
            self.tall = (1., 0.);
            self.dizzy = None;
            return false;
        }
        // The app itself moves the page too, such as back to the top: then nothing flies.
        let by_hand = self.grab.is_some()
            || self
                .hand
                .is_some_and(|t| now.saturating_duration_since(t) < Duration::from_millis(400));
        let speed = if by_hand && before.is_some() {
            moved / room * track(height) / dt
        } else {
            0.
        };
        self.speed += (speed - self.speed) * (16. * dt).min(1.);
        let arrived = before.is_some_and(|b| (at == 0. && b > 0.) || (at == 1. && b < 1.));
        if arrived && self.speed.abs() > 90. {
            self.tall.1 = -7.;
            if dom {
                self.dizzy = Some(now + Duration::from_millis(900));
            }
        }
        self.awake += (wake - self.awake) * (12. * dt).min(1.);
        if (wake - self.awake).abs() < 0.004 {
            self.awake = wake;
        }
        if self.grab.is_some() {
            let to = (self.mouse.0 * 0.55).clamp(-LEFT, RIGHT);
            self.bend = (self.bend.0 + (to - self.bend.0) * (22. * dt).min(1.), 0.);
        } else {
            self.bend.1 += (-900. * self.bend.0 - 9. * self.bend.1) * dt;
            self.bend.0 += self.bend.1 * dt;
            if self.bend.0.abs() < 0.15 && self.bend.1.abs() < 4. {
                self.bend = (0., 0.);
            }
        }
        self.tall.1 += (420. * (1. - self.tall.0) - 16. * self.tall.1) * dt;
        self.tall.0 = (self.tall.0 + self.tall.1 * dt).clamp(0.5, 1.5);
        if (1. - self.tall.0).abs() < 0.004 && self.tall.1.abs() < 0.05 {
            self.tall = (1., 0.);
        }
        if self.speed.abs() < 2. {
            self.speed = 0.;
        }
        let flying = self.grab.is_some() || self.speed.abs() > 40.;
        self.flap = if flying { self.flap + dt * 45. } else { 0. };
        flying
            || self.speed != 0.
            || self.awake != wake
            || self.bend != (0., 0.)
            || self.tall != (1., 0.)
            || self.dizzy.is_some()
    }
    /// The handle as SVG with its middle at `x`, `y` of the picture.
    fn svg(&self, dark: bool, height: f32, (x, y): (f32, f32), rider: Option<Rider>) -> String {
        use std::fmt::Write;
        const NIGHT: &str = "#1b2238";
        const BLUE: &str = "#2f62e6";
        let (w, h) = PICTURE;
        let light = if dark { "#ffd45c" } else { "#ffbe2e" };
        let a = if rider.is_some() { 1. } else { self.awake };
        let speed = self.speed.abs();
        let tall = self.tall.0 * (1. + (speed / 2200.).min(0.4) * (1. - a));
        let wide = 1. / tall.sqrt();
        let mut s = String::with_capacity(3000);
        let _ = write!(
            s,
            r##"<svg xmlns="http://www.w3.org/2000/svg" {}><defs><radialGradient id="g"><stop stop-color="#f6ec55" stop-opacity=".85"/><stop offset=".5" stop-color="#f6ec55" stop-opacity=".3"/><stop offset="1" stop-color="#f6ec55" stop-opacity="0"/></radialGradient><linearGradient id="b" x2="0" y2="1"><stop offset=".36" stop-color="#ffcb47"/><stop offset="1" stop-color="#fdf07a"/></linearGradient><linearGradient id="t" x1="0" x2="0" y1="{}" y2="{}"><stop stop-color="{light}"/><stop offset="1" stop-color="{light}" stop-opacity="0"/></linearGradient></defs>"##,
            crate::icons::canvas(w, h),
            u8::from(self.speed > 0.),
            u8::from(self.speed <= 0.),
        );
        // Behind it, and never past the end of the thread.
        let behind = self.y(height).unwrap_or(0.);
        let behind = if self.speed > 0. {
            behind
        } else {
            height - behind
        };
        let trail = (speed * 0.11).min(TRAIL).min(behind);
        if trail > 2. {
            let top = if self.speed > 0. { y - trail } else { y };
            let _ = write!(
                s,
                r#"<rect x="{:.2}" y="{top:.2}" width="3.6" height="{trail:.2}" rx="1.8" fill="url(#t)"/>"#,
                x - 1.8
            );
        }
        let _ = write!(
            s,
            r#"<circle cx="{x:.2}" cy="{y:.2}" r="{:.2}" fill="url(#g)" opacity="{}"/>"#,
            11. + 8. * a,
            if dark { 1. } else { 0.55 },
        );
        if a < 1. {
            let _ = write!(
                s,
                r##"<g opacity="{:.3}" transform="translate({x:.2} {y:.2}) scale({wide:.4} {tall:.4})"><circle r="5.4" fill="{light}"/><path d="M-5.1 -1.8A5.4 5.4 0 0 1 5.1 -1.8Q0 -3.2 -5.1 -1.8Z" fill="#3f73f0"/></g>"##,
                1. - a
            );
        }
        if a > 0. {
            let size = 0.24 * (0.35 + 0.65 * a);
            let tilt = self.bend.0 * 0.55 + (self.speed * 0.01).clamp(-10., 10.);
            let flap = self.flap.sin() * 22.;
            let _ = write!(
                s,
                r##"<g opacity="{:.3}" transform="translate({x:.2} {y:.2}) rotate({tilt:.2}) scale({:.4} {:.4}) translate(-60 -66)"><g fill="#dbe6ff" stroke="#9fbaf6" stroke-width="3"><ellipse cx="10" cy="66" rx="13" ry="9" transform="rotate({:.2} 22 66)"/><ellipse cx="110" cy="66" rx="13" ry="9" transform="rotate({:.2} 98 66)"/></g><path d="M50 27q-3 -13 -12 -13M70 27q3 -13 12 -13M48 104v8M72 104v8" fill="none" stroke="{BLUE}" stroke-width="5" stroke-linecap="round"/><circle cx="38" cy="14" r="5" fill="{BLUE}"/><circle cx="82" cy="14" r="5" fill="{BLUE}"/><path d="{}" fill="url(#b)"/><path d="{}" fill="#3f73f0"/>"##,
                (a * 1.6).min(1.),
                size * wide,
                size * tall,
                14. + flap,
                -14. - flap,
                crate::dom::OUTLINE,
                crate::dom::CAP,
            );
            // Bigger than Đóm's own, or they would be lost at this size.
            let _ = match self.face(rider) {
                Face::Open => {
                    let (dx, dy) = (
                        self.mouse.0 - self.bend.0,
                        self.mouse.1 - self.y(height).unwrap_or(0.),
                    );
                    let far = dx.hypot(dy).max(1.);
                    let near = (far / 20.).min(1.);
                    let (dx, dy) = match rider {
                        Some(r) if !self.over => r.look,
                        _ => (dx / far * 7. * near, dy / far * 6. * near),
                    };
                    write!(
                        s,
                        r#"<g transform="translate({:.2} {:.2})" fill="{NIGHT}"><circle cx="40" cy="63" r="5"/><circle cx="80" cy="64" r="5"/></g><path d="M55 74h10" stroke="{NIGHT}" stroke-width="4" stroke-linecap="round"/>"#,
                        dx, dy,
                    )
                }
                Face::Closed => write!(
                    s,
                    r#"<g fill="none" stroke="{NIGHT}" stroke-width="4" stroke-linecap="round"><path d="M34 64q6 4 12 0M74 65q6 4 12 0M55 74h10"/></g>"#
                ),
                Face::Big => write!(
                    s,
                    r##"<g fill="{NIGHT}"><circle cx="40" cy="62" r="7.4"/><circle cx="80" cy="63" r="7.4"/><ellipse cx="60" cy="77" rx="5" ry="6"/></g><circle cx="42.4" cy="59.6" r="2.4" fill="#fff"/><circle cx="82.4" cy="60.6" r="2.4" fill="#fff"/>"##
                ),
                Face::Crossed => write!(
                    s,
                    r#"<g fill="none" stroke="{NIGHT}" stroke-width="4" stroke-linecap="round"><path d="M34 57l12 12M46 57l-12 12M74 58l12 12M86 58l-12 12"/><path d="M50 77q3.3 -5 6.6 0t6.6 0t6.6 0"/></g>"#
                ),
            };
            s.push_str("</g>");
        }
        s.push_str("</svg>");
        s
    }
}

impl Thread<'_> {
    fn x(&self, bounds: Rectangle) -> f32 {
        // The middle of a pixel, as a dividing line of one pixel has it.
        (bounds.x + bounds.width + self.beside).floor() + 0.5
    }
    fn reach(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        to: Option<f32>,
    ) -> Reach {
        let mut reach = Reach {
            to,
            ..Reach::default()
        };
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, &mut reach);
        reach
    }
    /// Đóm, when it sits on this thread.
    fn rider(&self, bounds: Rectangle) -> Option<Rider> {
        dom_view::rider().filter(|r| {
            (r.at.0 - self.x(bounds)).abs() < 1.
                && r.at.1 >= bounds.y
                && r.at.1 <= bounds.y + bounds.height
        })
    }
    /// The pointer on the thread, relative to its top.
    fn over(&self, bounds: Rectangle, cursor: mouse::Cursor) -> Option<(f32, f32)> {
        let x = self.x(bounds);
        let zone = Rectangle {
            x: x - REACH,
            width: 2. * REACH,
            ..bounds
        };
        cursor
            .position_over(zone)
            .map(|p| (p.x - x, p.y - bounds.y))
    }
}

impl Widget<Msg, Theme, iced::Renderer> for Thread<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Bob>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(Bob::default())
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
        let over = self.over(bounds, cursor);
        let x = self.x(bounds);
        let bob = tree.state.downcast_mut::<Bob>();
        let height = bounds.height;
        let over = over.filter(|_| bob.at.is_some());
        if over.is_some() != bob.over {
            bob.over = over.is_some();
            shell.request_redraw();
        }
        if matches!(
            event,
            Event::Mouse(mouse::Event::CursorMoved { .. })
                | Event::Touch(touch::Event::FingerMoved { .. })
        ) && let Some(p) = cursor.land().position()
        {
            bob.mouse = (p.x - x, p.y - bounds.y);
            if bob.over || bob.grab.is_some() {
                shell.request_redraw();
            }
        }
        let mut drag = false;
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerPressed { .. }) => {
                if let (Some(at), Some(y)) = (over, bob.y(height)) {
                    bob.mouse = at;
                    // A press on the thread itself brings the handle there.
                    let off = at.1 - y;
                    bob.grab = Some(if off.abs() < END { off } else { 0. });
                    drag = true;
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { .. })
            | Event::Touch(touch::Event::FingerMoved { .. }) => drag = bob.grab.is_some(),
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerLifted { .. } | touch::Event::FingerLost { .. }) => {
                if bob.grab.take().is_some() {
                    shell.capture_event();
                    shell.request_redraw();
                    return;
                }
                if matches!(event, Event::Touch(_)) {
                    bob.hand = Some(Instant::now());
                }
            }
            Event::Mouse(mouse::Event::WheelScrolled { .. }) => bob.hand = Some(Instant::now()),
            _ => {}
        }
        if matches!(event, Event::Touch(touch::Event::FingerMoved { .. })) {
            bob.hand = Some(Instant::now());
        }
        if drag && let Some(grab) = bob.grab {
            let share = ((bob.mouse.1 - grab - END) / track(height)).clamp(0., 1.);
            let room = self.reach(tree, layout, renderer, None).room;
            self.reach(tree, layout, renderer, Some(share * room));
            shell.capture_event();
            shell.request_redraw();
            return;
        }
        // The thread hangs outside the area, and the wheel has to work there as well.
        let inner = match (over, event) {
            (Some(_), Event::Mouse(mouse::Event::WheelScrolled { .. })) => {
                let y = cursor.position().map_or(bounds.y, |p| p.y);
                let right = bounds.x + bounds.width - 1.;
                mouse::Cursor::Available(Point::new((x - REACH).min(right), y))
            }
            (Some(_), _) => cursor.levitate(),
            _ => cursor,
        };
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            inner,
            renderer,
            clipboard,
            shell,
            viewport,
        );
        let mut now = self.reach(tree, layout, renderer, None);
        if now.room < self.slack {
            now.room = 0.;
        }
        let rider = self.rider(bounds).is_some();
        let motion = MOVES.load(Relaxed);
        let bob = tree.state.downcast_mut::<Bob>();
        if let Event::Window(iced::window::Event::RedrawRequested(at)) = event {
            let place = (now.offset, now.room);
            if bob.room != now.room || self.parts.is_empty() != bob.knots.is_empty() {
                let mut parts = Parts {
                    wanted: &self.parts,
                    top: 0.,
                    found: vec![],
                };
                if now.room >= 1. && !self.parts.is_empty() {
                    self.content.as_widget_mut().operate(
                        &mut tree.children[0],
                        layout,
                        renderer,
                        &mut parts,
                    );
                }
                let found = parts.found.iter().map(|y| (y / now.room).min(1.));
                (bob.knots, bob.room) = (found.collect(), now.room);
                shell.request_redraw();
            }
            bob.seat(rider && motion);
            if bob.step(*at, place, height, motion, AWAKE.load(Relaxed)) {
                shell.request_redraw();
            }
        } else if now.offset != bob.offset || (now.room < 1.) == bob.at.is_some() {
            shell.request_redraw();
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
        let bob = tree.state.downcast_ref::<Bob>();
        if bob.grab.is_some() {
            mouse::Interaction::Grabbing
        } else if bob.at.is_some() && self.over(layout.bounds(), cursor).is_some() {
            mouse::Interaction::Grab
        } else {
            self.content.as_widget().mouse_interaction(
                &tree.children[0],
                layout,
                cursor,
                viewport,
                renderer,
            )
        }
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
        let bounds = layout.bounds();
        // What lies under the thread is not under the pointer.
        let inner = match self.over(bounds, cursor) {
            Some(_) => cursor.levitate(),
            None => cursor,
        };
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            inner,
            viewport,
        );
        let bob = tree.state.downcast_ref::<Bob>();
        let Some(y) = bob.y(bounds.height) else {
            return;
        };
        let (x, top, height) = (self.x(bounds), bounds.y, bounds.height);
        let color = if self.dark {
            color!(0x3b4454)
        } else {
            color!(0xc6ccd6)
        };
        let (w, h) = PICTURE;
        let whole = Rectangle::new(Point::new(x - w / 2., top), Size::new(w, height.ceil()));
        if let Some(area) = whole.intersection(viewport) {
            renderer.with_layer(area, |r| {
                if bob.bend.0.abs() < 0.2 {
                    r.fill_quad(
                        Quad {
                            bounds: Rectangle::new(
                                Point::new(x - 0.75, top),
                                Size::new(1.5, height),
                            ),
                            ..Default::default()
                        },
                        color,
                    );
                    return;
                }
                let whole = crate::icons::on_pixels(whole);
                let (mid, at) = (x - whole.x, x - whole.x + bob.bend.0);
                let near = mid + bob.bend.0 * 0.18;
                let path = format!(
                    r##"<svg xmlns="http://www.w3.org/2000/svg" {}><path d="M{mid:.2} 0Q{near:.2} {:.2} {at:.2} {y:.2}Q{near:.2} {:.2} {mid:.2} {height}" fill="none" stroke="{}" stroke-width="1.6"/></svg>"##,
                    crate::icons::canvas(w, whole.height),
                    y * 0.55,
                    y + (height - y) * 0.45,
                    hatch::hex(color),
                    height = whole.height,
                );
                r.draw_svg(Svg::new(Handle::from_memory(path.into_bytes())), whole, area);
            });
        }
        for at in &bob.knots {
            let knot = END + track(height) * at;
            let spot = Rectangle::new(Point::new(x - 4., top + knot - 4.), Size::new(8., 8.));
            if (knot - y).abs() < 13. || !viewport.contains(spot.center()) {
                continue;
            }
            // Those behind the handle are lit.
            let color = match (knot < y, self.dark) {
                (true, true) => color!(0xffd45c),
                (true, false) => color!(0xffbe2e),
                (false, true) => color!(0x6b7588),
                (false, false) => color!(0x8c95a3),
            };
            renderer.with_layer(*viewport, |r| {
                r.fill_quad(
                    Quad {
                        bounds: spot,
                        border: border::rounded(4),
                        ..Default::default()
                    },
                    color,
                );
            });
        }
        // Only on the page itself: inside another scrolling part this is not where it shows.
        if (viewport.x, viewport.y) == (0., 0.) {
            dom_view::thread(x, top + y);
        }
        let middle = Point::new(x + bob.bend.0, top + y);
        let place = crate::icons::on_pixels(Rectangle::new(
            Point::new(middle.x - w / 2., middle.y - h / 2.),
            Size::new(w, h),
        ));
        if let Some(area) = place.intersection(viewport) {
            let drawn = bob.svg(
                self.dark,
                bounds.height,
                (middle.x - place.x, middle.y - place.y),
                self.rider(bounds),
            );
            renderer.with_layer(area, |r| {
                r.draw_svg(
                    Svg::new(Handle::from_memory(drawn.into_bytes())),
                    place,
                    area,
                );
            });
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs frames until it rests and says how many it took.
    fn rest(bob: &mut Bob, now: &mut Instant, place: (f32, f32)) -> usize {
        for n in 0..600 {
            *now += Duration::from_millis(16);
            if !bob.step(*now, place, 400., true, true) {
                return n;
            }
        }
        panic!("it never rests: {bob:?}");
    }

    #[test]
    fn it_follows_the_page_and_then_stops_asking_for_frames() {
        let (mut bob, mut now) = (Bob::default(), Instant::now());
        rest(&mut bob, &mut now, (0., 1000.));
        assert_eq!(bob.y(400.), Some(END));
        bob.hand = Some(now);
        now += Duration::from_millis(16);
        assert!(bob.step(now, (300., 1000.), 400., true, true));
        assert!(bob.speed > 40. && bob.svg(false, 400., (32., 95.), None).contains("<rect"));
        assert!(rest(&mut bob, &mut now, (300., 1000.)) > 3);
        assert_eq!((bob.at, bob.speed, bob.awake), (Some(0.3), 0., 0.));
    }

    #[test]
    fn a_hard_landing_makes_it_dizzy_but_the_app_moving_the_page_does_not() {
        let (mut bob, mut now) = (Bob::default(), Instant::now());
        rest(&mut bob, &mut now, (500., 1000.));
        now += Duration::from_millis(16);
        bob.step(now, (0., 1000.), 400., true, true);
        assert_eq!((bob.dizzy, bob.speed), (None, 0.));
        rest(&mut bob, &mut now, (500., 1000.));
        now += Duration::from_secs(1);
        bob.hand = Some(now);
        bob.step(now, (1000., 1000.), 400., true, true);
        assert_eq!(bob.face(None), Face::Crossed);
        rest(&mut bob, &mut now, (1000., 1000.));
        assert_eq!((bob.face(None), bob.awake), (Face::Open, 0.));
    }

    #[test]
    fn let_go_the_thread_swings_back_and_rests() {
        let (mut bob, mut now) = (Bob::default(), Instant::now());
        rest(&mut bob, &mut now, (500., 1000.));
        (bob.grab, bob.mouse) = (Some(0.), (-80., 200.));
        for _ in 0..30 {
            now += Duration::from_millis(16);
            assert!(bob.step(now, (500., 1000.), 400., true, true));
        }
        assert!(bob.bend.0 < -LEFT + 1. && bob.face(None) == Face::Big && bob.awake > 0.9);
        bob.grab = None;
        rest(&mut bob, &mut now, (500., 1000.));
        assert_eq!((bob.bend, bob.awake), ((0., 0.), 0.));
    }

    #[test]
    fn with_dom_on_it_the_handle_is_always_dom() {
        let (mut bob, mut now) = (Bob::default(), Instant::now());
        rest(&mut bob, &mut now, (500., 1000.));
        let rider = Rider {
            at: (0., 0.),
            look: (3., -2.),
            blinks: false,
        };
        let drawn = |bob: &Bob, rider| bob.svg(false, 400., (32., 95.), rider);
        assert!(!drawn(&bob, None).contains(crate::dom::OUTLINE));
        let svg = drawn(&bob, Some(rider));
        assert!(svg.contains(crate::dom::OUTLINE) && svg.contains("translate(3.00 -2.00)"));
        // The thread gives way once when it lands.
        bob.seat(true);
        assert!(rest(&mut bob, &mut now, (500., 1000.)) > 10);
        bob.seat(true);
        assert_eq!(rest(&mut bob, &mut now, (500., 1000.)), 0);
    }

    #[test]
    fn without_motion_or_without_dom_it_is_only_a_light() {
        let now = Instant::now();
        let mut bob = Bob {
            hand: Some(now),
            over: true,
            ..Bob::default()
        };
        assert!(!bob.step(now, (0., 1000.), 400., false, true));
        assert!(!bob.step(now, (1000., 1000.), 400., false, true));
        assert_eq!((bob.speed, bob.awake, bob.dizzy), (0., 1., None));
        bob.step(now, (1000., 1000.), 400., false, false);
        assert_eq!(bob.awake, 0.);
        // All of the page fits: no thread.
        bob.step(now, (0., 0.), 400., true, true);
        assert_eq!(bob.y(400.), None);
    }
}
