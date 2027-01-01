// Đóm on the desktop: a layer over the page that draws the firefly and hands it the mouse. The
// pages say where their blocks and the time marker are while they draw, so it moves with them.
use super::*;
use crate::dom::{self, Dom, Mood, Perch, Pose, Wish};
use iced::advanced::{
    Clipboard, Layout, Renderer as _, Shell, Widget, layout, overlay, renderer,
    svg::{Renderer as _, Svg},
    text::{self as glyphs, Paragraph as _, Renderer as _},
    widget::{Id, Operation, Tree, operation::Scrollable, tree},
};
use iced::{Event, Point, Rectangle, Vector, mouse, touch};
use std::{
    cell::{Cell, RefCell},
    sync::atomic::Ordering::Relaxed,
};

// The square it is drawn on: room for it at its fattest, holding its breath.
const SIDE: f32 = 240.;
// The least free width in the bar it can stand in, and how much height it needs over a marker.
const ROOM: f32 = 66.;
const TALL: f32 = 56.;

#[derive(Default)]
struct Scene {
    // The marker's line and how far along it the time is.
    line: Option<(Perch, f32)>,
    // Free space in the top bar.
    spot: Option<Rectangle>,
    perches: Vec<Perch>,
    curve: Option<(Rectangle, svg::Handle)>,
    // The handle of the first scrolling part of the page.
    thread: Option<(f32, f32)>,
}
thread_local! {
    // What the page drew in this frame, in window coordinates.
    static SCENE: RefCell<Scene> = RefCell::default();
    // How far the marker's line hangs down, and where along it.
    static BEND: Cell<(f32, f32)> = const { Cell::new((0., 0.)) };
    // On the thread of the page: where that is, where it looks and whether it blinks.
    static RIDER: Cell<Option<Rider>> = const { Cell::new(None) };
    // The last press anywhere: a ticked circle is right under it.
    static PRESS: Cell<Option<(f32, f32)>> = const { Cell::new(None) };
    // Where the last circle it ate was.
    static EATEN: Cell<Option<(f32, f32)>> = const { Cell::new(None) };
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Rider {
    pub(super) at: (f32, f32),
    pub(super) look: (f32, f32),
    pub(super) blinks: bool,
}
pub(super) fn rider() -> Option<Rider> {
    RIDER.get()
}
// The handle of a scrolling part, a place for it to go when it has nothing to do. What a panel over
// the page draws comes after the page took its scene, and is not meant for it.
pub(super) fn thread(x: f32, y: f32) {
    SCENE.with_borrow_mut(|s| {
        if s.spot.is_some() {
            s.thread.get_or_insert((x, y));
        }
    });
}

// Where something inside a page is on screen. Pages scroll below the bar, so what they are shown
// of (`viewport`) starts at the bar's lower edge plus the distance scrolled.
fn on_screen(bounds: Rectangle, viewport: &Rectangle, top: f32) -> Rectangle {
    Rectangle {
        y: bounds.y - viewport.y + top,
        ..bounds
    }
}
// A block drawn on a page: something to land on.
pub(super) fn perch(bounds: Rectangle, viewport: &Rectangle, top: f32) {
    let b = on_screen(bounds, viewport, top);
    if b.y > top && b.width > 40. {
        SCENE.with_borrow_mut(|s| {
            s.perches.push(Perch {
                left: b.x,
                right: b.x + b.width,
                top: b.y,
            });
        });
    }
}
// The time marker's line being drawn. Returns how far it hangs down and where along it.
pub(super) fn marker(
    bounds: Rectangle,
    viewport: &Rectangle,
    top: f32,
    progress: f32,
) -> (f32, f32) {
    let b = on_screen(bounds, viewport, top);
    if b.y > top + TALL && b.width > ROOM {
        SCENE.with_borrow_mut(|s| {
            s.line = Some((
                Perch {
                    left: b.x,
                    right: b.x + b.width,
                    top: b.center_y(),
                },
                progress,
            ));
        });
        return BEND.get();
    }
    (0., 0.)
}
// Same quadratic as Dom::sag. The control point is twice the displacement.
pub(super) fn bend(
    bounds: Rectangle,
    viewport: &Rectangle,
    top: f32,
    color: Color,
    bend: f32,
    at: f32,
) {
    let mut area = on_screen(bounds, viewport, top);
    area.y += bend.min(0.);
    area.height = bend.abs() + 2.;
    let (w, h) = (area.width, area.height);
    let y = 1. - bend.min(0.);
    let path = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><path d="M0 {y} Q{} {} {w} {y}" stroke="{}" stroke-width="2" fill="none"/></svg>"#,
        w * at,
        y + bend * 2.,
        hatch::hex(color)
    );
    SCENE.with_borrow_mut(|s| s.curve = Some((area, svg::Handle::from_memory(path.into_bytes()))));
}

// Free space in the bar, where it waits on pages without a marker.
pub(super) struct Spot;
impl<M> Widget<M, Theme, iced::Renderer> for Spot {
    fn size(&self) -> Size<iced::Length> {
        Size::new(Fill, Fill)
    }
    fn layout(
        &mut self,
        _: &mut Tree,
        _: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        // Without any width iced would not draw it, and the scene starts with it.
        let Size { width, height } = limits.max();
        layout::Node::new(Size::new(width.max(1.), height))
    }
    fn draw(
        &self,
        _: &Tree,
        _: &mut iced::Renderer,
        _: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
        SCENE.set(Scene {
            spot: Some(layout.bounds()),
            ..Scene::default()
        });
    }
}

pub(super) fn clock(at: Instant) -> f64 {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    let start = START.get_or_init(Instant::now);
    at.saturating_duration_since(*start).as_secs_f64() + 1.
}

// A circle was ticked, or its tick taken back, somewhere on the page.
pub(super) fn fed(dom: &RefCell<Dom>, eaten: bool, last: bool) {
    let (now, at) = (clock(Instant::now()), PRESS.take());
    let mut dom = dom.borrow_mut();
    if eaten {
        EATEN.set(at);
        dom.eat(now, at, last);
    } else {
        dom.spit(now, at);
    }
}

// The next circle given back goes to where it was eaten, not under the mouse.
pub(super) fn back_to_row() {
    PRESS.set(EATEN.take());
}

pub(super) struct Layer<'a> {
    pub(super) dom: &'a RefCell<Dom>,
    pub(super) page: u64,
    pub(super) mood: Mood,
    pub(super) dark: bool,
    pub(super) still: bool,
    #[cfg(debug_assertions)]
    eating: bool,
    // Fill and edge of the circle it is eating.
    pub(super) food: (Color, Color),
    pub(super) theme: Msg,
    pub(super) refresh: Msg,
}

#[derive(Default)]
struct State {
    // The page was rebuilt or moved: one more frame tells whether that set it moving.
    fresh: bool,
    held: Held,
    picture: Picture,
}
#[derive(Default, Clone, Copy, PartialEq)]
enum Held {
    #[default]
    Nothing,
    Dom,
    // The line, from this height.
    Line(f32),
}

impl Widget<Msg, Theme, iced::Renderer> for Layer<'_> {
    fn size(&self) -> Size<iced::Length> {
        Size::new(Fill, Fill)
    }
    fn layout(
        &mut self,
        _: &mut Tree,
        _: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(limits.max())
    }
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State {
            fresh: true,
            ..State::default()
        })
    }
    fn diff(&self, tree: &mut Tree) {
        tree.state.downcast_mut::<State>().fresh = true;
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        _: Layout<'_>,
        cursor: mouse::Cursor,
        _: &iced::Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, Msg>,
        _: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        let mut dom = self.dom.borrow_mut();
        let now = clock(Instant::now());
        if !dom.on() {
            state.held = Held::Nothing;
            BEND.set((0., 0.));
            RIDER.set(None);
            return;
        }
        match event {
            Event::Window(window::Event::RedrawRequested(at)) => {
                dom.set_still(self.still);
                dom.set_dark(self.dark);
                let wait = dom.step(clock(*at));
                BEND.set(dom.line());
                // On the first frame of another page it is still where it was.
                RIDER.set(dom.rides(self.page * 2 + 1).map(|(look, blinks)| Rider {
                    at: (dom.pose().x, dom.pose().y - dom::MIDDLE),
                    look,
                    blinks,
                }));
                if std::mem::take(&mut state.fresh) || wait == Some(0.) {
                    shell.request_redraw();
                } else if let Some(wait) = wait {
                    shell.request_redraw_at(*at + Duration::from_secs_f32(wait));
                }
            }
            Event::Window(window::Event::Resized(_))
            | Event::Mouse(mouse::Event::WheelScrolled { .. }) => {
                state.fresh = true;
                shell.request_redraw();
            }
            // A circle ticked from the keyboard is not under the mouse.
            Event::Keyboard(keyboard::Event::KeyPressed { .. }) => PRESS.set(None),
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerPressed { .. }) => {
                let Some(Point { x, y }) = cursor.position() else {
                    return;
                };
                PRESS.set(Some((x, y)));
                dom.touched(now);
                if dom.hit(x, y, 0.) {
                    dom.press(now, x, y);
                    state.held = Held::Dom;
                } else if dom.on_line(x, y) {
                    dom.pull(now, x, 0.);
                    state.held = Held::Line(y);
                } else {
                    return;
                }
                shell.capture_event();
                shell.request_redraw();
            }
            Event::Mouse(mouse::Event::CursorMoved {
                position: Point { x, y },
            })
            | Event::Touch(touch::Event::FingerMoved {
                position: Point { x, y },
                ..
            }) => {
                match state.held {
                    Held::Dom => dom.drag(now, *x, *y),
                    Held::Line(from) => dom.pull(now, *x, *y - from),
                    Held::Nothing => {
                        dom.watch(Some((*x, *y)));
                        if dom.wait() == Some(0.) {
                            shell.request_redraw();
                        }
                        return;
                    }
                }
                shell.capture_event();
                shell.request_redraw();
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                dom.watch(None);
                shell.request_redraw();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerLifted { .. } | touch::Event::FingerLost { .. }) => {
                match std::mem::take(&mut state.held) {
                    Held::Nothing => {
                        if let Some(p) = cursor.position() {
                            PRESS.set(Some((p.x, p.y)));
                        }
                        return;
                    }
                    Held::Dom => {
                        if dom.release(now) == Some(Wish::Theme) {
                            shell.publish(self.theme.clone());
                        }
                    }
                    Held::Line(_) => {
                        if dom.let_go(now) {
                            shell.publish(self.refresh.clone());
                        }
                    }
                }
                shell.capture_event();
                shell.request_redraw();
            }
            Event::Window(window::Event::Unfocused)
                if std::mem::take(&mut state.held) != Held::Nothing =>
            {
                dom.cancel(now);
                dom.let_go(now);
                shell.request_redraw();
            }
            _ => {}
        }
    }
    // None everywhere else, so the page below keeps the mouse.
    fn mouse_interaction(
        &self,
        tree: &Tree,
        _: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Rectangle,
        _: &iced::Renderer,
    ) -> mouse::Interaction {
        let dom = self.dom.borrow();
        if !dom.on() {
            return mouse::Interaction::None;
        }
        if tree.state.downcast_ref::<State>().held != Held::Nothing {
            mouse::Interaction::Grabbing
        } else if cursor
            .position()
            .is_some_and(|p| dom.hit(p.x, p.y, 0.) || dom.on_line(p.x, p.y))
        {
            mouse::Interaction::Grab
        } else {
            mouse::Interaction::None
        }
    }
    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        _: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
        let area = layout.bounds();
        let Scene {
            line,
            spot,
            perches,
            curve,
            thread,
        } = SCENE.take();
        let home = line
            .map(|(l, at)| {
                let x = l.left + (l.right - l.left) * at;
                (x.clamp(l.left + 30., l.right - 30.), l.top)
            })
            .or(thread.map(|(x, y)| (x, y + dom::MIDDLE)))
            .or_else(|| {
                spot.filter(|s| s.width >= ROOM)
                    .map(|s| (s.center_x(), s.y + s.height))
            });
        let mut dom = self.dom.borrow_mut();
        if !dom.on() {
            return;
        }
        dom.set_still(self.still);
        dom.on_thread(line.is_none() && thread.is_some());
        dom.scene(
            0.,
            self.page * 2 + u64::from(line.is_some()) + 1,
            (area.width, area.height),
            home,
            line.map(|l| l.0),
            self.mood,
            perches,
        );
        if !dom.visible() {
            return;
        }
        if let Some((bounds, handle)) = curve {
            renderer.draw_svg(Svg::new(handle), bounds, area);
        }
        let pose = dom.pose();
        #[cfg(debug_assertions)]
        let pose = if self.eating {
            // Freeze the real motion at the first bite for the 1080 × 680 regression scene.
            let mut sample = Dom::new(1, true);
            sample.scene(
                1.,
                1,
                (area.width, area.height),
                home,
                line.map(|l| l.0),
                self.mood,
                vec![],
            );
            sample.eat(1., Some((60., 442.)), false);
            for frame in 1..=80 {
                sample.step(1. + f64::from(frame) / 60.);
                if sample.pose().snack.is_some() {
                    break;
                }
            }
            sample.pose()
        } else {
            pose
        };
        if let Some((x, y, scale)) = pose.snack {
            let size = 24. * scale;
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle::new(
                        Point::new(x - size / 2., y - size / 2.),
                        Size::new(size, size),
                    ),
                    border: border::rounded(size / 2.)
                        .width(2. * scale)
                        .color(self.food.1),
                    ..Default::default()
                },
                self.food.0,
            );
        }
        // Above everything while it is busy; see `Watch`.
        if !dom.away() {
            let picture = &tree.state.downcast_ref::<State>().picture;
            let rides = dom.rides(self.page * 2 + 1).is_some();
            firefly(renderer, &dom, pose, picture, self.dark, area, rides);
        }
    }
}

// Draws it with what it says. `rides`: the page already drew it, as the handle of its thread.
fn firefly(
    renderer: &mut iced::Renderer,
    dom: &Dom,
    pose: Pose,
    picture: &Picture,
    dark: bool,
    area: Rectangle,
    rides: bool,
) {
    let (x, y) = (pose.x - SIDE / 2., pose.y - SIDE * 0.75);
    let bounds = crate::icons::on_pixels(Rectangle::new(Point::new(x, y), Size::new(SIDE, SIDE)));
    let mut picture = picture.borrow_mut();
    if !matches!(&*picture, Some((p, was, _)) if *p == pose && *was == dark) {
        let drawn = pose.svg(SIDE, dark, (x - bounds.x, y - bounds.y));
        let handle = svg::Handle::from_memory(drawn.into_bytes());
        *picture = Some((pose, dark, handle));
    }
    // On a thread the page draws it, as the handle.
    if let (Some((_, _, handle)), false) = (&*picture, rides) {
        // Not `area`: on the graphics card iced 0.14 can merge a layer as large as the window
        // into an empty one below it, which cuts this off at the edge of the page.
        renderer.with_layer(bounds, |r| {
            r.draw_svg(Svg::new(handle.clone()), bounds, area);
        });
    }
    let words = pose.says.or(pose.asleep.then_some("z z"));
    let Some(words) = words else {
        return;
    };
    let bubble = pose.says.is_some();
    let text = glyphs::Text {
        content: words,
        bounds: Size::new(area.width, 40.),
        size: iced::Pixels(if bubble { 15. } else { 14. }),
        line_height: glyphs::LineHeight::Relative(1.45),
        font: BOLD,
        align_x: glyphs::Alignment::Left,
        align_y: iced::alignment::Vertical::Top,
        shaping: glyphs::Shaping::Advanced,
        wrapping: glyphs::Wrapping::None,
    };
    let size = <iced::Renderer as glyphs::Renderer>::Paragraph::with_text(text).min_bounds();
    let p = if dark { DARK } else { LIGHT };
    renderer.with_layer(area, |r| {
        if !bubble {
            let at = Point::new(pose.x + 18., pose.y - 64.);
            return r.fill_text(text.with_content(words.to_owned()), at, p.muted, area);
        }
        let (w, h) = (size.width + 24., size.height + 9.);
        let (x, y, left) = dom.bubble(w, h);
        let mut corners = border::radius(14.);
        if y > pose.y {
            corners = corners.top_left(4.);
        } else if left {
            corners = corners.bottom_right(4.);
        } else {
            corners = corners.bottom_left(4.);
        }
        let (paper, ink) = if dark {
            (color!(0x40361a), color!(0xffe9a6))
        } else {
            (color!(0xfff0bd), color!(0x4a3600))
        };
        r.fill_quad(
            renderer::Quad {
                bounds: Rectangle::new(Point::new(x, y), Size::new(w, h)),
                border: border::rounded(corners),
                ..Default::default()
            },
            paper,
        );
        r.fill_text(
            text.with_content(words.to_owned()),
            Point::new(x + 12., y + 4.),
            ink,
            area,
        );
    });
}
type Picture = RefCell<Option<(Pose, bool, svg::Handle)>>;

// Around the page with everything on top of it: finds the field being typed in, or what is
// loading, sends Đóm there and draws it over the panel it is in.
pub(super) struct Watch<'a> {
    pub(super) content: El<'a>,
    pub(super) dom: &'a RefCell<Dom>,
    pub(super) dark: bool,
}

// A place for Đóm, which the controls report in their own coordinates.
#[derive(Clone, Copy, Debug)]
pub(super) enum Place {
    // The caret and the top edge of the field around it.
    Field(f32, f32),
    Loading(Rectangle),
}
#[derive(Default)]
struct Places {
    // How far the lists around what is looked at are scrolled, and what can be seen of them.
    moved: Vector,
    seen: Option<Rectangle>,
    next: Option<(Vector, Rectangle)>,
    found: Option<dom::Errand>,
}
impl Operation for Places {
    fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
        let before = (self.moved, self.seen);
        if let Some((moved, seen)) = self.next.take() {
            (self.moved, self.seen) = (moved, Some(seen));
        }
        visit(self);
        (self.moved, self.seen) = before;
    }
    fn scrollable(
        &mut self,
        _: Option<&Id>,
        bounds: Rectangle,
        _: Rectangle,
        translation: Vector,
        _: &mut dyn Scrollable,
    ) {
        self.next = Some((self.moved + translation, bounds - self.moved));
    }
    fn custom(&mut self, _: Option<&Id>, _: Rectangle, state: &mut dyn std::any::Any) {
        let Some(place) = state.downcast_ref::<Place>() else {
            return;
        };
        let shown = |at: Point| {
            let at = at - self.moved;
            self.seen
                .is_none_or(|s| s.expand(6.).contains(at))
                .then_some(at)
        };
        self.found = match *place {
            Place::Field(x, y) => shown(Point::new(x, y)).map(|p| dom::Errand::Stand(p.x, p.y)),
            // Being typed in comes first.
            Place::Loading(_) if self.found.is_some() => return,
            Place::Loading(b) => shown(b.center()).map(|p| {
                let far = (b.width / 2. + 8., b.height / 2. + 4.);
                dom::Errand::Circle(p.x, p.y, far)
            }),
        }
        .or(self.found);
    }
}

impl Widget<Msg, Theme, iced::Renderer> for Watch<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Picture>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(Picture::default())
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
        if let Event::Window(window::Event::RedrawRequested(at)) = event
            && self.dom.borrow().on()
        {
            let mut places = Places::default();
            if scroll::MOVES.load(Relaxed) {
                self.operate(tree, layout, renderer, &mut places);
            }
            let mut dom = self.dom.borrow_mut();
            dom.errand(clock(*at), places.found);
            if dom.wait() == Some(0.) {
                shell.request_redraw();
            }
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
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
        let dom = self.dom.borrow();
        if dom.away() {
            let picture = tree.state.downcast_ref::<Picture>();
            let area = layout.bounds();
            firefly(renderer, &dom, dom.pose(), picture, self.dark, area, false);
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

// What the day looks like to it: the lessons of today as (start, end), and whether work due today
// is still open.
pub(super) fn mood(
    now: NaiveDateTime,
    lessons: &[(NaiveDateTime, NaiveDateTime)],
    open: bool,
) -> Mood {
    let soon = |at: NaiveDateTime| {
        let left = at - now;
        left > chrono::Duration::zero() && left <= chrono::Duration::minutes(2)
    };
    if lessons.iter().any(|l| l.0 <= now && now < l.1) {
        Mood::Class
    } else if lessons.iter().any(|l| soon(l.0)) {
        Mood::Hurry
    } else if open && now.time() >= chrono::NaiveTime::from_hms_opt(22, 0, 0).unwrap() {
        Mood::Late
    } else if !lessons.is_empty() && lessons.iter().all(|l| l.1 <= now) {
        Mood::Over
    } else {
        Mood::Day
    }
}

impl App {
    fn work_left(&self) -> bool {
        !today::plan(self.open_work(), self.now).today.is_empty()
    }

    pub(super) fn feed_dom(&mut self, key: (Site, u64), done: bool) {
        let Some(i) = self.items.iter().find(|i| i.key() == key) else {
            return;
        };
        self.food = hatch::tick_colors(if self.dark { DARK } else { LIGHT }, self.circle_course(i));
        let undo = if i.site == agenda::PERSONAL {
            Msg::FinishTask(i.id, false)
        } else {
            Msg::Complete(i.completion_key(), false)
        };
        self.just_done = done.then(|| JustDone {
            name: i.title.clone(),
            undo,
            at: Instant::now(),
        });
        fed(&self.dom, done, !self.work_left());
    }

    pub(super) fn firefly(&self, p: Colors) -> El<'_> {
        let day = self.now.date();
        let lessons: Vec<_> = self
            .lessons_on(day)
            .into_iter()
            .filter(|l| !l.off)
            .map(|l| (day.and_time(l.start), day.and_time(l.end)))
            .collect();
        let page = match self.page {
            Page::Settings => 6,
            Page::Inbox => 7,
            Page::Agenda => SECTIONS
                .iter()
                .position(|(s, _, _)| *s == self.section)
                .unwrap_or(0) as u64,
        };
        let still = !motion_allowed();
        #[cfg(debug_assertions)]
        let still = still || self.shots.is_some();
        scroll::MOVES.store(!still, Relaxed);
        scroll::AWAKE.store(self.dom.borrow().on(), Relaxed);
        Element::new(Layer {
            dom: &self.dom,
            page,
            mood: mood(self.now, &lessons, self.work_left()),
            dark: p.dark(),
            still,
            #[cfg(debug_assertions)]
            eating: self.shots.as_ref().is_some_and(|r| r.eating()),
            food: self.food,
            theme: Msg::Toggle,
            refresh: Msg::Reload,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(debug_assertions)]
    #[test]
    fn only_a_changed_completion_feeds_it() {
        let (mut app, _) = App::new(true);
        let _ = app.scene("today");
        let item = app.items[0].key();
        let key = app.items[0].completion_key();
        let _ = app.update(Msg::HandIn(item));
        assert!(app.completed.contains(&key));
        assert_eq!(
            app.food,
            hatch::tick_colors(LIGHT, app.circle_course(&app.items[0]))
        );
        app.food = (CLEAR, CLEAR);
        let _ = app.update(Msg::HandIn(item));
        assert_eq!(app.food, (CLEAR, CLEAR));
        let _ = app.update(Msg::Complete(key.clone(), false));
        assert!(!app.completed.contains(&key));
        assert_ne!(app.food, (CLEAR, CLEAR));
        assert_eq!(app.dom.borrow().pose().says, Some("ợ"));
        let _ = app.update(Msg::ToggleDom);
        assert!(!app.dom.borrow().on());
    }

    #[test]
    fn the_day_sets_its_mood() {
        let day = NaiveDate::from_ymd_opt(2026, 12, 14).unwrap();
        let at = |h, m| day.and_hms_opt(h, m, 0).unwrap();
        let lessons = [(at(7, 30), at(10, 0)), (at(12, 40), at(15, 10))];
        for (now, open, expected) in [
            (at(6, 0), true, Mood::Day),
            (at(7, 28), true, Mood::Hurry),
            (at(7, 30), true, Mood::Class),
            (at(10, 0), true, Mood::Day),
            (at(12, 39), true, Mood::Hurry),
            (at(15, 10), true, Mood::Over),
            (at(22, 0), true, Mood::Late),
            (at(22, 0), false, Mood::Over),
        ] {
            assert_eq!(mood(now, &lessons, open), expected, "{now}");
        }
        assert_eq!(mood(at(12, 0), &[], true), Mood::Day);
    }

    #[test]
    fn a_scrolled_block_is_placed_where_it_is_seen() {
        let block = Rectangle::new(Point::new(48., 180.), Size::new(300., 160.));
        let seen = |scrolled: f32| {
            let viewport = Rectangle::new(Point::new(0., 76. + scrolled), Size::new(900., 500.));
            on_screen(block, &viewport, 76.).y
        };
        assert_eq!((seen(0.), seen(50.)), (180., 130.));
    }
}
