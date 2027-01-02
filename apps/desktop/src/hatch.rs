// The three shared pieces of the pages: the course block, the tick circle and the time marker.
// A pale hatched block is a course; a circle is work to hand in.
use super::*;
use iced::advanced::{Renderer as _, svg::Renderer as _, widget::Tree};
use std::{cell::RefCell, collections::HashMap};

// Paper and ink of the ten courses, by palette index.
pub(super) const COURSES: [(Color, Color); 10] = [
    (color!(0xcfeee0), color!(0x0a4535)),
    (color!(0xd3e6fb), color!(0x0c3a70)),
    (color!(0xfbe3b4), color!(0x5e3b00)),
    (color!(0xfbd8c4), color!(0x6f2a0c)),
    (color!(0xe2dafa), color!(0x3b2580)),
    (color!(0xdcefc4), color!(0x2f4d0c)),
    (color!(0xfad5e2), color!(0x6d1440)),
    (color!(0xc9ecf2), color!(0x07454f)),
    (color!(0xefcff3), color!(0x5a1a66)),
    (color!(0xe6d8bf), color!(0x4d350f)),
];
// Secondary text inside a block: its own colour, a little quieter. Never grey.
pub(super) const QUIET: f32 = 0.86;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Kind {
    Normal,
    // The next or running class: the only one with a shadow.
    Next,
    Exam,
    Finished,
}

#[derive(Clone, Copy)]
pub(super) struct Paint {
    g1: Color,
    g2: Color,
    pub(super) text: Color,
    // Opacity of the hatch and of the inner ring; 0 draws none.
    hatch: f32,
    ring: f32,
    shadow: Option<Color>,
}

impl Paint {
    // The edge of a block that can be pressed: its own ink under the mouse, blue while open.
    pub(super) fn edge(
        &self,
        p: Colors,
        radius: f32,
        open: bool,
        status: button::Status,
    ) -> iced::Border {
        let (color, width) = match status {
            _ if open => (p.blue, 2.),
            button::Status::Pressed => (self.text, 2.),
            button::Status::Hovered => (self.text.scale_alpha(0.5), 2.),
            _ => (CLEAR, 0.),
        };
        border::rounded(radius).color(color).width(width)
    }
    // The page's colours for what sits on a block: its words in the block's own ink, and a light
    // wash of that ink under the mouse. The page's grey there would swallow the words.
    pub(super) fn on(&self, p: Colors) -> Colors {
        Colors {
            ink: self.text,
            muted: self.text.scale_alpha(QUIET),
            blue: self.text,
            hover: self.text.scale_alpha(0.06),
            ..p
        }
    }
}

pub(super) fn paint(course: usize, kind: Kind, dark: bool) -> Paint {
    let (paper, ink) = COURSES[course % COURSES.len()];
    let (mut g1, mut g2, mut text) = if dark {
        (
            mix(color!(0x141923), ink, 0.38),
            mix(color!(0x181e29), ink, 0.62),
            paper,
        )
    } else {
        (mix(Color::WHITE, paper, 0.5), paper, ink)
    };
    let mut hatch: f32 = if dark { 0.21 } else { 0.27 };
    let mut ring = 0.07;
    let mut shadow = None;
    match kind {
        Kind::Normal => {}
        Kind::Next => {
            ring = 0.09;
            shadow = Some(if dark {
                Color::BLACK.scale_alpha(0.6)
            } else {
                ink.scale_alpha(0.30)
            });
        }
        Kind::Exam => {
            (g1, text) = if dark { (paper, ink) } else { (ink, paper) };
            g2 = g1;
            // A touch lighter than on paper, or the strokes cost the text its contrast.
            hatch = hatch.min(0.21);
        }
        Kind::Finished => {
            let sheet = if dark { DARK.paper } else { LIGHT.paper };
            g1 = mix(sheet, g2, 0.62);
            g2 = g1;
            text = mix(sheet, if dark { paper } else { ink }, 0.86);
            hatch = 0.;
            ring = 0.;
        }
    }
    Paint {
        g1,
        g2,
        text,
        hatch,
        ring,
        shadow,
    }
}

// Where the hatch starts and how it grows differs from one use to the next.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Shape {
    pub(super) radius: f32,
    pub(super) dau: f32,
    pub(super) ngang: f32,
    pub(super) cach: f32,
    pub(super) day: f32,
}

pub(super) const fn shape(radius: f32, dau: f32, ngang: f32) -> Shape {
    Shape {
        radius,
        dau,
        ngang,
        cach: 5.8,
        day: 1.75,
    }
}

// Tapered filled strokes at 62 degrees: nothing where the text is, thickest at the bottom right.
// A port of the design's generator.
fn net(w: f32, h: f32, s: Shape) -> String {
    use std::fmt::Write;
    let a = 62f32.to_radians();
    let (dx, dy) = (a.cos(), -a.sin());
    let (nx, ny) = (-dy, dx);
    let corners = [0., w].map(|x| [0., h].map(|y| nx * x + ny * y));
    let low = corners.iter().flatten().fold(f32::MAX, |m, &c| m.min(c));
    let high = corners.iter().flatten().fold(f32::MIN, |m, &c| m.max(c));
    let sorted = |a: f32, b: f32| (a.min(b), a.max(b));
    let mut path = String::new();
    let mut line = low - s.cach;
    while line < high + s.cach {
        let across = sorted((0. - nx * line) / dx, (w - nx * line) / dx);
        let down = sorted((0. - ny * line) / dy, (h - ny * line) / dy);
        let from = across.0.max(down.0) - 4.;
        let to = across.1.min(down.1) + 4.;
        if to > from {
            let n = (((to - from) / 16.) as usize).max(4);
            let (mut top, mut bottom) = (vec![], vec![]);
            let mut widest = 0f32;
            for i in 0..=n {
                let t = from + (to - from) * i as f32 / n as f32;
                let (x, y) = (nx * line + dx * t, ny * line + dy * t);
                let u = ((x / w * s.ngang + y / h * (1. - s.ngang) - s.dau) / (1. - s.dau))
                    .clamp(0., 1.);
                let k = s.day * u.powf(1.3) / 2.;
                widest = widest.max(2. * k);
                top.push((x + nx * k, y + ny * k));
                bottom.push((x - nx * k, y - ny * k));
            }
            if widest > 0.14 {
                for (i, (x, y)) in top.iter().chain(bottom.iter().rev()).enumerate() {
                    let _ = write!(path, "{}{x:.1} {y:.1}", if i == 0 { 'M' } else { 'L' });
                }
                path.push('Z');
            }
        }
        line += s.cach;
    }
    path
}

pub(super) fn hex(c: Color) -> String {
    let [r, g, b, _] = c.into_rgba8();
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn picture(w: f32, h: f32, p: Paint, s: Shape) -> svg::Handle {
    // Everything the drawing depends on.
    type Key = ([u32; 11], [[u8; 4]; 3]);
    // Each picture with the draw it was last used in.
    type Kept = (u64, HashMap<Key, (u64, svg::Handle)>);
    thread_local! {
        static CACHE: RefCell<Kept> = RefCell::default();
    }
    let (wide, tall) = (crate::icons::pixels(w), crate::icons::pixels(h));
    let key = (
        [
            w, h, wide, tall, p.hatch, p.ring, s.radius, s.dau, s.ngang, s.cach, s.day,
        ]
        .map(f32::to_bits),
        [p.g1, p.g2, p.text].map(Color::into_rgba8),
    );
    CACHE.with_borrow_mut(|(clock, cache)| {
        // A window being resized makes a new size on every frame.
        if cache.len() > 128 {
            drop_oldest(cache);
        }
        *clock += 1;
        let (used, handle) = cache
            .entry(key)
            .or_insert_with(|| {
                // CSS angle 150deg: along (0.5, 0.866), centred, ending at 82%.
                let (ux, uy) = (0.5, 0.866);
                let half = (ux * w + uy * h) / 2.;
                let (cx, cy) = (w / 2., h / 2.);
                let r = s.radius.min(w / 2.).min(h / 2.);
                let text = hex(p.text);
                let hatch = if p.hatch > 0. {
                    format!(
                        r#"<path fill="{text}" fill-opacity="{}" d="{}"/>"#,
                        p.hatch,
                        net(w, h, s)
                    )
                } else {
                    String::new()
                };
                let svg = format!(
                    r##"<svg xmlns="http://www.w3.org/2000/svg" {}><linearGradient id="g" gradientUnits="userSpaceOnUse" x1="{}" y1="{}" x2="{}" y2="{}"><stop offset="0" stop-color="{}"/><stop offset="0.82" stop-color="{}"/></linearGradient><clipPath id="c"><rect width="{w}" height="{h}" rx="{r}"/></clipPath><g clip-path="url(#c)"><rect width="{w}" height="{h}" fill="url(#g)"/>{hatch}</g><rect x="0.5" y="0.5" width="{}" height="{}" rx="{}" fill="none" stroke="{text}" stroke-opacity="{}"/></svg>"##,
                    crate::icons::canvas(w, h),
                    cx - ux * half,
                    cy - uy * half,
                    cx + ux * half,
                    cy + uy * half,
                    hex(p.g1),
                    hex(p.g2),
                    (w - 1.).max(0.),
                    (h - 1.).max(0.),
                    (r - 0.5).max(0.),
                    p.ring,
                );
                (0, svg::Handle::from_memory(svg.into_bytes()))
            });
        *used = *clock;
        handle.clone()
    })
}

// Drops the half that was used longest ago, so the pictures on screen stay.
fn drop_oldest<K, V>(cache: &mut HashMap<K, (u64, V)>) {
    let mut used: Vec<u64> = cache.values().map(|v| v.0).collect();
    let half = used.len() / 2;
    let cut = *used.select_nth_unstable(half).1;
    cache.retain(|_, v| v.0 >= cut);
}

// The decorative timetable uses the same inks and hatch as the live courses.
pub(super) fn welcome_wall(dark: bool) -> svg::Handle {
    static WALL: [LazyLock<svg::Handle>; 2] =
        [LazyLock::new(|| wall(false)), LazyLock::new(|| wall(true))];
    WALL[dark as usize].clone()
}
fn wall(dark: bool) -> svg::Handle {
    use std::fmt::Write;
    // The SVG renderer only knows system fonts. Shape the labels in the app font once.
    use iced::advanced::graphics::text::{
        self as graphics,
        cosmic_text::{Buffer, Command, Metrics, Shaping, SwashCache},
    };
    let mut fonts = graphics::font_system()
        .write()
        .unwrap_or_else(|e| e.into_inner());
    let fonts = fonts.raw();
    let mut cache = SwashCache::new();
    let mut outline = |label: &str, size: f32| {
        let mut line = Buffer::new(fonts, Metrics::new(size, size * 1.3));
        line.set_text(
            fonts,
            label,
            &graphics::to_attributes(BOLD),
            Shaping::Advanced,
            None,
        );
        let mut d = String::new();
        for run in line.layout_runs() {
            for glyph in run.glyphs {
                let key = glyph.physical((0., 0.), 1.).cache_key;
                let Some(commands) = cache.get_outline_commands(fonts, key) else {
                    continue;
                };
                let x = glyph.x + glyph.x_offset * size;
                for command in commands {
                    let _ = match command {
                        Command::MoveTo(a) => write!(d, "M{:.2} {:.2}", x + a.x, -a.y),
                        Command::LineTo(a) => write!(d, "L{:.2} {:.2}", x + a.x, -a.y),
                        Command::QuadTo(a, b) => {
                            write!(d, "Q{:.2} {:.2} {:.2} {:.2}", x + a.x, -a.y, x + b.x, -b.y)
                        }
                        Command::CurveTo(a, b, c) => write!(
                            d,
                            "C{:.2} {:.2} {:.2} {:.2} {:.2} {:.2}",
                            x + a.x,
                            -a.y,
                            x + b.x,
                            -b.y,
                            x + c.x,
                            -c.y
                        ),
                        Command::Close => write!(d, "Z"),
                    };
                }
            }
        }
        d
    };
    let sample = [
        (2, "Mạng máy tính", "B11"),
        (0, "Kỹ năng mềm", "E202"),
        (6, "Trí tuệ nhân tạo", "E301"),
        (1, "Cơ sở dữ liệu", "C23"),
        (4, "Lập trình nâng cao", "D104"),
        (5, "Cấu trúc dữ liệu", "C32"),
        (3, "Hệ điều hành", "C31"),
        (7, "Toán rời rạc", "F204"),
    ];
    // On paper of its own: the graphics card darkens half-transparent edges of coloured drawings.
    let paper = hex(if dark { DARK.paper } else { LIGHT.paper });
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="540" height="680"><rect width="540" height="680" fill="{paper}"/><g transform="translate(54 -20) rotate(-9)" >"#,
    );
    let mut j = 0;
    for col in 0..3 {
        let x = col * 208;
        let mut y = -(col * 67 % 110);
        for i in 0..6 {
            let h = if [[1, 3], [0, 4], [2, 5]][col as usize % 3].contains(&i) {
                102
            } else {
                150
            };
            let (index, title, room) = sample[j % 8];
            let title = outline(title, 17.);
            let room = outline(room, 26.);
            let tone = paint(index, Kind::Normal, dark);
            let ink = hex(tone.text);
            let _ = write!(
                svg,
                r##"<g transform="translate({x} {y})"><linearGradient id="g{j}" x2="50%" y2="90%"><stop stop-color="{}"/><stop offset="1" stop-color="{}"/></linearGradient><clipPath id="c{j}"><rect width="196" height="{h}" rx="18"/></clipPath><g clip-path="url(#c{j})"><rect width="196" height="{h}" fill="url(#g{j})"/><path d="{}" fill="{ink}" fill-opacity="{}"/></g><path transform="translate(15 29)" d="{title}" fill="{ink}"/><path transform="translate(15 {})" d="{room}" fill="{ink}"/></g>"##,
                hex(tone.g1),
                hex(tone.g2),
                net(196., h as f32, shape(18., 0.5, 0.72)),
                tone.hatch,
                h - 15
            );
            j += 3;
            y += h + 12;
        }
        j += 2;
    }
    let _ = write!(
        svg,
        r##"</g><linearGradient id="fade"><stop stop-color="{paper}"/><stop offset="1" stop-color="{paper}" stop-opacity="0"/></linearGradient><rect width="70" height="680" fill="url(#fade)"/></svg>"##
    );
    svg::Handle::from_memory(svg.into_bytes())
}
struct Cell {
    perch: bool,
    paint: Paint,
    shape: Shape,
}

impl iced::advanced::Widget<Msg, Theme, iced::Renderer> for Cell {
    fn size(&self) -> Size<iced::Length> {
        Size::new(Fill, Fill)
    }
    fn layout(
        &mut self,
        _: &mut Tree,
        _: &iced::Renderer,
        limits: &iced::advanced::layout::Limits,
    ) -> iced::advanced::layout::Node {
        iced::advanced::layout::Node::new(limits.max())
    }
    fn draw(
        &self,
        _: &Tree,
        renderer: &mut iced::Renderer,
        _: &Theme,
        _: &iced::advanced::renderer::Style,
        layout: iced::advanced::Layout<'_>,
        cursor: iced::mouse::Cursor,
        viewport: &iced::Rectangle,
    ) {
        let bounds = layout.bounds();
        if bounds.width < 1. || bounds.height < 1. {
            return;
        }
        let bounds = crate::icons::on_pixels(bounds);
        if let Some(color) = self.paint.shadow {
            // Tiny Skia's blurred quad paints outside partial redraws and accumulates
            // over the block. Nested translucent contours respect the damage clip.
            for n in 0..16 {
                let inset = n as f32 - 6.;
                let mut shadow = bounds.expand(6.).shrink(n as f32);
                shadow.y += 11.;
                renderer.fill_quad(
                    iced::advanced::renderer::Quad {
                        bounds: shadow,
                        border: border::rounded(self.shape.radius - inset),
                        ..Default::default()
                    },
                    color.scale_alpha((n as f32 + 1.) / 136.),
                );
            }
        }
        let Some(clip) = bounds.intersection(viewport) else {
            return;
        };
        if self.perch {
            dom_view::perch(bounds, viewport, shell::BAR);
        }
        // Under the pointer the paper darkens very slightly.
        let mut paint = self.paint;
        if cursor.is_over(clip) {
            paint.g1 = mix(paint.g1, paint.text, 0.03);
            paint.g2 = mix(paint.g2, paint.text, 0.03);
        }
        let clip = crate::icons::shown(bounds, viewport).unwrap_or(clip);
        renderer.with_layer(clip, |renderer| {
            renderer.draw_svg(
                iced::advanced::svg::Svg::new(picture(
                    bounds.width,
                    bounds.height,
                    paint,
                    self.shape,
                )),
                bounds,
                clip,
            );
        });
    }
}

// `content` on a course block; the content decides the size.
pub(super) fn block<'a>(content: impl Into<El<'a>>, paint: Paint, shape: Shape) -> El<'a> {
    stack![content.into()]
        .push_under(Element::new(Cell {
            paint,
            shape,
            perch: true,
        }))
        .into()
}

pub(super) fn still(content: El<'static>, paint: Paint, shape: Shape) -> El<'static> {
    stack![content]
        .push_under(Element::new(Cell {
            paint,
            shape,
            perch: false,
        }))
        .into()
}

// Every circle on every page. A circle not yet ticked wears its course's colour; a task of
// the student's own without a course is a grey outline. The target is 40 across.
pub(super) fn tick(
    p: Colors,
    course: Option<usize>,
    done: bool,
    msg: Msg,
    hint: &'static str,
) -> El<'static> {
    let (fill, edge) = tick_colors(p, course);
    let alpha = p.ink.a;
    let target = button(space())
        .width(40)
        .height(40)
        .padding(0)
        .on_press(msg.clone())
        .style(|_, _| button::Style::default());
    let circle = widget::hover(
        circle_mark(p, fill, edge, done, alpha),
        circle_mark(p, fill, if done { edge } else { p.blue }, done, alpha),
    );
    let scared = controls::Scared {
        ink: mix(edge, p.ink, if p.dark() { 0.35 } else { 0.45 }),
        done,
    };
    let mark = controls::with(stack![circle, target], scared);
    focusable(p, p.tip(mark, hint), msg, 20.)
}

pub(super) fn tick_colors(p: Colors, course: Option<usize>) -> (Color, Color) {
    let dark = p.dark();
    match course {
        Some(n) => {
            let (paper, ink) = COURSES[n % COURSES.len()];
            if dark {
                (paint(n, Kind::Normal, true).g1, mix(ink, paper, 0.30))
            } else {
                (paint(n, Kind::Normal, false).g1, mix(paper, ink, 0.54))
            }
        }
        None => (CLEAR, p.ink3),
    }
}

fn circle_mark(p: Colors, fill: Color, edge: Color, done: bool, alpha: f32) -> El<'static> {
    let inner: El<'static> = if done {
        icon("tick", 15, p.on_blue.scale_alpha(alpha)).into()
    } else {
        space().into()
    };
    let (fill, edge) = if done { (p.blue, p.blue) } else { (fill, edge) };
    let mark = container(inner).center_x(24).center_y(24).style(move |_| {
        panel(fill.scale_alpha(alpha), 12)
            .border(border::rounded(12).width(2).color(edge.scale_alpha(alpha)))
    });
    container(mark).center(40).into()
}

// The one time marker: a dot, the words, and a line to the end of the block it belongs to.
// `progress` (0 to 1) is how far the wait or the class has gone, for whoever stands on the
// line.
pub(super) fn marker(p: Colors, words: String, progress: f32, width: f32) -> El<'static> {
    let bar = |w: iced::Length, h: f32, r: u32| {
        container(space())
            .width(w)
            .height(h)
            .style(move |_| panel(p.blue, r))
    };
    iced::widget::row![
        bar(10.into(), 10., 5),
        label(words, 17, p.blue)
            .font(BOLD)
            .wrapping(text::Wrapping::None),
        container(Element::new(Marker {
            progress,
            color: p.blue
        }))
        .padding(padding::left(4)),
    ]
    .spacing(8)
    .align_y(Center)
    .width(width)
    .height(24)
    .into()
}

struct Marker {
    progress: f32,
    color: Color,
}

impl iced::advanced::Widget<Msg, Theme, iced::Renderer> for Marker {
    fn size(&self) -> Size<iced::Length> {
        Size::new(Fill, 2.into())
    }
    fn layout(
        &mut self,
        _: &mut Tree,
        _: &iced::Renderer,
        limits: &iced::advanced::layout::Limits,
    ) -> iced::advanced::layout::Node {
        iced::advanced::layout::Node::new(Size::new(limits.max().width, 2.))
    }
    fn draw(
        &self,
        _: &Tree,
        renderer: &mut iced::Renderer,
        _: &Theme,
        _: &iced::advanced::renderer::Style,
        layout: iced::advanced::Layout<'_>,
        _: iced::mouse::Cursor,
        viewport: &iced::Rectangle,
    ) {
        let bounds = layout.bounds();
        let (bend, at) = dom_view::marker(bounds, viewport, shell::BAR, self.progress);
        if bend.abs() < 0.1 || bounds.width < 1. {
            renderer.fill_quad(
                iced::advanced::renderer::Quad {
                    bounds,
                    border: border::rounded(1),
                    ..Default::default()
                },
                self.color,
            );
            return;
        }
        // The stretched part must be painted over the adjacent course.
        dom_view::bend(bounds, viewport, shell::BAR, self.color, bend, at);
    }
}

// Buttons cannot take keyboard focus by themselves. This lets Tab stop on one, rings it, and
// presses it with Enter or Space.
pub(super) fn focusable<'a>(
    p: Colors,
    content: impl Into<El<'a>>,
    msg: Msg,
    radius: f32,
) -> El<'a> {
    Element::new(Focus {
        content: content.into(),
        ring: p.blue,
        msg,
        radius,
        row_menu: false,
    })
}
pub(super) fn row_menu(p: Colors, msg: Msg) -> El<'static> {
    Element::new(Focus {
        content: p.small_square("more", msg.clone()),
        ring: p.blue,
        msg,
        radius: 15.,
        row_menu: true,
    })
}

struct Focus<'a> {
    content: El<'a>,
    ring: Color,
    row_menu: bool,
    msg: Msg,
    radius: f32,
}

#[derive(Default)]
struct Focused(bool);

impl iced::advanced::widget::operation::Focusable for Focused {
    fn is_focused(&self) -> bool {
        self.0
    }
    fn focus(&mut self) {
        self.0 = true;
    }
    fn unfocus(&mut self) {
        self.0 = false;
    }
}

impl<'a> iced::advanced::Widget<Msg, Theme, iced::Renderer> for Focus<'a> {
    fn tag(&self) -> iced::advanced::widget::tree::Tag {
        iced::advanced::widget::tree::Tag::of::<Focused>()
    }
    fn state(&self) -> iced::advanced::widget::tree::State {
        iced::advanced::widget::tree::State::new(Focused::default())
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
        limits: &iced::advanced::layout::Limits,
    ) -> iced::advanced::layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: iced::advanced::Layout<'_>,
        _: &iced::Renderer,
        operation: &mut dyn iced::advanced::widget::Operation,
    ) {
        // A decorated button and its inner hit area are one tab stop.
        operation.focusable(None, layout.bounds(), tree.state.downcast_mut::<Focused>());
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &iced::Event,
        layout: iced::advanced::Layout<'_>,
        cursor: iced::mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn iced::advanced::Clipboard,
        shell: &mut iced::advanced::Shell<'_, Msg>,
        viewport: &iced::Rectangle,
    ) {
        let state = tree.state.downcast_mut::<Focused>();
        match event {
            iced::Event::Mouse(iced::mouse::Event::ButtonPressed(_)) => state.0 = false,
            iced::Event::Keyboard(keyboard::Event::KeyPressed {
                key,
                repeat: false,
                modifiers,
                ..
            }) if state.0
                && modifiers.is_empty()
                && !shell.is_event_captured()
                && matches!(
                    key.as_ref(),
                    keyboard::Key::Named(keyboard::key::Named::Enter | keyboard::key::Named::Space)
                ) =>
            {
                shell.publish(self.msg.clone());
                shell.capture_event();
                return;
            }
            _ => {}
        }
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
    }
    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        style: &iced::advanced::renderer::Style,
        layout: iced::advanced::Layout<'_>,
        cursor: iced::mouse::Cursor,
        viewport: &iced::Rectangle,
    ) {
        if self.row_menu && !tree.state.downcast_ref::<Focused>().0 {
            let b = layout.bounds();
            let row = iced::Rectangle {
                x: viewport.x,
                y: b.y - 8.,
                width: b.x + b.width - viewport.x,
                height: 68.,
            };
            if !cursor.is_over(row) {
                return;
            }
        }
        crate::icons::POINTED.set(cursor.is_over(layout.bounds()));
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
        crate::icons::POINTED.set(false);
        if tree.state.downcast_ref::<Focused>().0 {
            let ring = if matches!(theme, Theme::Dark) {
                DARK.blue
            } else {
                self.ring
            };
            let radius = self.radius;
            renderer.with_layer(*viewport, |renderer| {
                // Keep the outline visible on filled actions of the same blue.
                let paper = if matches!(theme, Theme::Dark) {
                    DARK.paper
                } else {
                    LIGHT.paper
                };
                for (outset, color) in [(1., paper), (3., ring)] {
                    renderer.fill_quad(
                        iced::advanced::renderer::Quad {
                            bounds: layout.bounds().expand(outset),
                            border: border::rounded(radius + outset).width(2).color(color),
                            ..Default::default()
                        },
                        CLEAR,
                    );
                }
            });
        }
    }
    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: iced::advanced::Layout<'_>,
        cursor: iced::mouse::Cursor,
        viewport: &iced::Rectangle,
        renderer: &iced::Renderer,
    ) -> iced::mouse::Interaction {
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: iced::advanced::Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &iced::Rectangle,
        translation: iced::Vector,
    ) -> Option<iced::advanced::overlay::Element<'b, Msg, Theme, iced::Renderer>> {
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

    fn luminance(c: Color) -> f32 {
        let channel = |v: f32| {
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(c.r) + 0.7152 * channel(c.g) + 0.0722 * channel(c.b)
    }
    fn contrast(a: Color, b: Color) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn block_text_stays_readable_over_the_hatch() {
        for dark in [false, true] {
            for kind in [Kind::Normal, Kind::Next, Kind::Exam, Kind::Finished] {
                for n in 0..10 {
                    let p = paint(n, kind, dark);
                    for ground in [p.g1, p.g2] {
                        // The darkest or lightest thing behind a glyph is a stroke over the fill.
                        for behind in [ground, mix(ground, p.text, p.hatch)] {
                            let quiet = mix(behind, p.text, QUIET);
                            // A finished block has no quieter second line.
                            let second = if kind == Kind::Finished {
                                p.text
                            } else {
                                quiet
                            };
                            let main = contrast(p.text, behind);
                            let second = contrast(second, behind);
                            assert!(main >= 4.5, "{n} {kind:?} {dark}: {main}");
                            // Strokes are zero thick where the second line sits.
                            if behind == ground {
                                assert!(second >= 4.5, "{n} {kind:?} {dark}: {second}");
                            }
                        }
                    }
                }
            }
        }
    }

    fn over(ground: Color, wash: Color) -> Color {
        mix(ground, Color { a: 1., ..wash }, wash.a)
    }

    #[test]
    fn words_stay_readable_under_the_mouse_and_while_pressed() {
        for page in [LIGHT, DARK] {
            // Plain buttons and the filled ones, with every ink used on them.
            for ground in [CLEAR, page.paper, page.sky, page.soft, page.tint] {
                let (hovered, pressed) = page.under_mouse(ground);
                for behind in [ground, hovered, pressed] {
                    let behind = over(page.paper, behind);
                    for ink in [page.ink, page.muted, page.blue, page.danger] {
                        let seen = contrast(ink, behind);
                        assert!(seen >= 4.5, "{} {ground:?} {ink:?}: {seen}", page.dark());
                    }
                }
            }
            let (hovered, pressed) = page.under_mouse(page.blue);
            for behind in [page.blue, hovered, pressed] {
                assert!(contrast(page.on_blue, behind) >= 4.5);
            }
            for kind in [Kind::Normal, Kind::Next, Kind::Exam, Kind::Finished] {
                for n in 0..COURSES.len() {
                    let paint = paint(n, kind, page.dark());
                    // A block is seen as a block, also once it is over.
                    assert!(contrast(paint.g2, page.paper) >= 1.12, "{n} {kind:?}");
                    let (hovered, pressed) = paint.on(page).under_mouse(CLEAR);
                    for wash in [hovered, pressed] {
                        for ground in [paint.g1, paint.g2] {
                            let seen = contrast(paint.text, over(ground, wash));
                            assert!(seen >= 4.5, "{n} {kind:?} {}: {seen}", page.dark());
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_circle_edge_stands_out_from_the_page() {
        for (p, dark) in [(LIGHT, false), (DARK, true)] {
            for (paper, ink) in COURSES {
                let edge = if dark {
                    mix(ink, paper, 0.30)
                } else {
                    mix(paper, ink, 0.54)
                };
                assert!(contrast(edge, p.paper) >= 3., "{dark}");
            }
        }
    }

    #[test]
    fn a_full_cache_keeps_what_was_used_last() {
        let mut cache: HashMap<u64, (u64, ())> = (0..10).map(|n| (n, (n, ()))).collect();
        drop_oldest(&mut cache);
        let mut kept: Vec<_> = cache.into_keys().collect();
        kept.sort();
        assert_eq!(kept, [5, 6, 7, 8, 9]);
    }

    #[test]
    fn the_hatch_is_empty_near_the_text_and_fills_the_far_corner() {
        let path = net(498., 160., shape(16., 0.47, 0.74));
        assert!(!path.is_empty());
        // No stroke starts in the top left quarter, where the name stands.
        for part in path.split('M').skip(1) {
            let mut xy = part.split(['L', 'Z']).next().unwrap().split(' ');
            let x: f32 = xy.next().unwrap().parse().unwrap();
            let y: f32 = xy.next().unwrap().parse().unwrap();
            assert!(x > 100. || y > 60., "{x} {y}");
        }
    }
}
