use iced::{
    Color, Element, Length, Point, Rectangle, Size,
    advanced::{
        Layout, Widget, layout, mouse, renderer,
        svg::{Handle, Renderer as _, Svg},
        widget::Tree,
    },
};
use std::{
    collections::HashMap,
    sync::{
        LazyLock, Mutex,
        atomic::{AtomicU32, Ordering::Relaxed},
    },
};

pub fn icon(name: &str, size: u32, color: Color) -> Drawing {
    rotated_icon(name, size, color, 0.)
}

fn spec(name: &str) -> (&'static str, &'static str) {
    match name {
        // The "settings" gear from Lucide (ISC).
        "gear" => (
            "gear",
            "M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2zM15 12a3 3 0 1 1-6 0 3 3 0 1 1 6 0",
        ),
        // Faculties.
        "sigma" => ("sigma", "M18 7V4H6l7 8-7 8h12v-3"),
        "atom" => (
            "atom",
            "M13 12a1 1 0 1 1-2 0 1 1 0 1 1 2 0M20.2 20.2c2-2 0-7.4-4.5-11.9S5.8 1.8 3.8 3.8s0 7.4 4.5 11.9 9.9 6.5 11.9 4.5M15.7 15.7c4.5-4.5 6.5-9.9 4.5-11.9s-7.4 0-11.9 4.5-6.5 9.9-4.5 11.9 7.4 0 11.9-4.5",
        ),
        "signal" => (
            "signal",
            "M13 12a1 1 0 1 1-2 0 1 1 0 1 1 2 0M8.5 8.5a5 5 0 0 0 0 7m7-7a5 5 0 0 1 0 7M5.6 5.6a9 9 0 0 0 0 12.8M18.4 5.6a9 9 0 0 1 0 12.8",
        ),
        "layers" => ("layers", "m12 3 9 5-9 5-9-5ZM3 12.5l9 5 9-5M3 17l9 5 9-5"),
        "flask" => (
            "flask",
            "M9 3h6M10 3v6L4 19a1.4 1.4 0 0 0 1.2 2h13.6a1.4 1.4 0 0 0 1.2-2L14 9V3M7 15h10",
        ),
        "dna" => (
            "dna",
            "M6 3c0 9 12 9 12 18M18 3c0 9-12 9-12 18M8 6h8M8 18h8",
        ),
        "mountain" => ("mountain", "m8 4 4 8 3-3 7 11H2Z"),
        "leaf" => (
            "leaf",
            "M6 18C4 9 10 4 20 4c0 11-6 16-14 14M4 21c2-5 5-8 10-11",
        ),
        "circles" => (
            "circles",
            "M15 12a6 6 0 1 1-12 0 6 6 0 1 1 12 0M21 12a6 6 0 1 1-12 0 6 6 0 1 1 12 0",
        ),
        // Programmes.
        "cap" => (
            "cap",
            "m2 9 10-5 10 5-10 5ZM6 11.5V16c3 3 9 3 12 0v-4.5M22 9v6",
        ),
        "globe" => (
            "globe",
            "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M3 12h18M12 3c3.5 3 3.5 15 0 18-3.5-3-3.5-15 0-18",
        ),
        "trend" => ("trend", "m3 17 6-6 4 4 8-8m-6 0h6v6"),
        "more" => (
            "more",
            "M6 12a1 1 0 1 1-2 0 1 1 0 1 1 2 0M13 12a1 1 0 1 1-2 0 1 1 0 1 1 2 0M20 12a1 1 0 1 1-2 0 1 1 0 1 1 2 0",
        ),
        "filter" => ("filter", "M3 6h18M7 12h10M10 18h4"),
        "today" => (
            "today",
            "M4 5h16v16H4zM4 10h16M8 3v4m8-4v4M10.5 15.5a1.5 1.5 0 1 0 3 0 1.5 1.5 0 1 0-3 0",
        ),
        "star" => (
            "star",
            "m12 3 2.8 5.7 6.2.9-4.5 4.4 1 6.2-5.5-2.9-5.5 2.9 1-6.2L3 9.6l6.2-.9Z",
        ),
        "medal" => (
            "medal",
            "M18 9a6 6 0 1 1-12 0 6 6 0 1 1 12 0M8.5 14 7 22l5-3 5 3-1.5-8",
        ),
        "shield" => (
            "shield",
            "M12 3 4 6v5c0 5 4 8 8 10 4-2 8-5 8-10V6ZM9 12l2 2 4-5",
        ),
        "forum" => ("forum", "M4 4h16v13H9l-5 4V4Zm4 5h8m-8 4h5"),
        "pin" => (
            "pin",
            "M12 17v5M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z",
        ),
        "bell" => ("bell", "M6 9a6 6 0 0 1 12 0c0 6 3 8 3 8H3s3-2 3-8M10 21h4"),
        "refresh" => (
            "refresh",
            "M3 11a9 9 0 0 1 15-5l3 3m0-6v6h-6M21 13a9 9 0 0 1-15 5l-3-3m0 6v-6h6",
        ),
        "search" => (
            "search",
            "M21 21l-4.3-4.3M19 11a8 8 0 1 1-16 0 8 8 0 1 1 16 0",
        ),
        "mic" => (
            "mic",
            "M12 3a3 3 0 0 1 3 3v5a3 3 0 0 1-6 0V6a3 3 0 0 1 3-3ZM5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21M9 21h6",
        ),
        "dom" => (
            "dom",
            "M12 7.5c-3.6 0-5.6 3-5.6 6.3 0 3.6 2.4 5.4 5.6 5.4s5.6-1.8 5.6-5.4c0-3.3-2-6.3-5.6-6.3M10 7.8 8.2 4.4M14 7.8l1.8-3.4M9.8 13.4v.01M14.2 13.6v.01",
        ),
        "moon" => ("moon", "M21 14A9.5 9.5 0 0 1 10 3a9.5 9.5 0 1 0 11 11Z"),
        "undo" => ("undo", "M9 4L3 10l6 6M4 10h11a5 5 0 0 1 0 10h-3"),
        "assistant" => (
            "assistant",
            "M12 5.9a7.55 7.55 0 0 1 0 15.1H6.2a1.75 1.75 0 0 1-1.75-1.75v-5.8A7.55 7.55 0 0 1 12 5.9ZM9.7 6.2Q9.3 3.6 7.2 2.7M14.3 6.2Q14.7 3.6 16.8 2.7M9.3 12.4v1M14.7 12.4v1M11 16.3h2",
        ),
        "scan" => (
            "scan",
            "M3 8V5a2 2 0 0 1 2-2h3m8 0h3a2 2 0 0 1 2 2v3m0 8v3a2 2 0 0 1-2 2h-3m-8 0H5a2 2 0 0 1-2-2v-3M3 12h18",
        ),
        "message" => (
            "message",
            "M3 20V6q0-3 3-3h12q3 0 3 3v8q0 3-3 3H8zM8 8h8M8 12h5",
        ),
        "done" => ("done", "M21 12a9 9 0 1 1-9-9q3 0 5 1M8 11l4 4 10-10"),
        "bookmark" => (
            "bookmark",
            "M6 4a1 1 0 0 1 1-1h10a1 1 0 0 1 1 1v17l-6-4-6 4z",
        ),
        "minus" => ("minus", "M4 12a8 8 0 1 1 16 0a8 8 0 1 1-16 0M8 12h8"),
        "plus" => ("plus", "M11.7 5h.6v6.7H19v.6h-6.7V19h-.6v-6.7H5v-.6h6.7z"),
        "copy" => (
            "copy",
            "M8 10a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2h-9a2 2 0 0 1-2-2zM5 16a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2",
        ),
        "tick" => ("tick", "M5 12.5 10 17.5 19 7"),
        "command" => (
            "command",
            "M3 5h18v14H3zM6 9h1m3 0h1m3 0h1m2 0h1M6 12h1m3 0h1m3 0h1m2 0h1M8 15h8",
        ),
        "help" => (
            "help",
            "M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0M9 9a3 3 0 1 1 4 2.83Q12 12.3 12 14M12 17v.1",
        ),
        "left" => ("left", "m15 6-6 6 6 6"),
        "right" => ("right", "m9 6 6 6-6 6"),
        "open" => ("open", "M6 18 18 6M6 6h12v12"),
        // "maximize-2" from Lucide (ISC).
        "expand" => ("expand", "M15 3h6v6M9 21H3v-6M21 3l-7 7M3 21l7-7"),
        "code" => ("code", "m7 7-5 5 5 5m10-10 5 5-5 5M14 4l-4 16"),
        "db" => (
            "db",
            "M4 6a8 3 0 1 0 16 0 8 3 0 1 0-16 0v12a8 3 0 0 0 16 0V6M4 12a8 3 0 0 0 16 0",
        ),
        "draft" => (
            "draft",
            "M14 5l5 5M4 20l5-1L21 7a2 2 0 0 0 0-3l-1-1a2 2 0 0 0-3 0L5 15Z",
        ),
        "clock" => ("clock", "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 7v5l3 2"),
        "alert" => (
            "alert",
            "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 7v6m0 3v.1",
        ),
        "trash" => ("trash", "M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13"),
        "close" => ("close", "M6 6l12 12M18 6 6 18"),
        "eye" => (
            "eye",
            "M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0M15 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0",
        ),
        // Lucide shapes (ISC), some simplified.
        "hourglass" => (
            "hourglass",
            "M5 22h14M5 2h14M17 22v-4.172a2 2 0 0 0-.586-1.414L12 12l-4.414 4.414A2 2 0 0 0 7 17.828V22M7 2v4.172a2 2 0 0 0 .586 1.414L12 12l4.414-4.414A2 2 0 0 0 17 6.172V2",
        ),
        "exam" => (
            "exam",
            "M9 3h6v3H9zM9 4.5H6a1 1 0 0 0-1 1V21a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1V5.5a1 1 0 0 0-1-1h-3M9 11h6M9 15h6M9 19h3",
        ),
        "news" => (
            "news",
            "M4 22h16a2 2 0 0 0 2-2V4a2 2 0 0 0-2-2H8a2 2 0 0 0-2 2v16a2 2 0 0 1-2 2Zm0 0a2 2 0 0 1-2-2v-9c0-1.1.9-2 2-2h2M18 14h-8M15 18h-5M10 6h8v4h-8V6Z",
        ),
        "plug" => (
            "plug",
            "M12 22v-5M9 8V2M15 8V2M18 8v5a4 4 0 0 1-4 4h-4a4 4 0 0 1-4-4V8Z",
        ),
        "user" => (
            "user",
            "M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2M16 7a4 4 0 1 1-8 0 4 4 0 1 1 8 0",
        ),
        "logout" => (
            "logout",
            "M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4M16 17l5-5-5-5M21 12H9",
        ),
        "book" => (
            "book",
            "M12 7v14M3 18a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h5a4 4 0 0 1 4 4 4 4 0 0 1 4-4h5a1 1 0 0 1 1 1v13a1 1 0 0 1-1 1h-6a3 3 0 0 0-3 3 3 3 0 0 0-3-3z",
        ),
        "wallet" => (
            "wallet",
            "M19 7V5a1 1 0 0 0-1-1H5a2 2 0 0 0 0 4h15a1 1 0 0 1 1 1v4h-3a2 2 0 0 0 0 4h3a1 1 0 0 0 1-1v-2a1 1 0 0 0-1-1M3 6v12a2 2 0 0 0 2 2h15a1 1 0 0 0 1-1v-4",
        ),
        "file" => (
            "file",
            "M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7ZM14 2v4a2 2 0 0 0 2 2h4M8 13h8M8 17h8M8 9h2",
        ),
        "ticket" => (
            "ticket",
            "M2 9a3 3 0 0 1 0 6v2a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-2a3 3 0 0 1 0-6V7a2 2 0 0 0-2-2H4a2 2 0 0 0-2 2ZM13 5v2m0 4v2m0 4v2",
        ),
        "briefcase" => (
            "briefcase",
            "M16 20V4a2 2 0 0 0-2-2h-4a2 2 0 0 0-2 2v16M4 6h16a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2Z",
        ),
        "type" => ("type", "M4 7V4h16v3M9 20h6M12 4v16"),
        _ => unreachable!(),
    }
}

fn build_handle(path: &str, width: f32, degrees: f32) -> Handle {
    let xml = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="{width}" stroke-linecap="round" stroke-linejoin="round"><path transform="rotate({degrees} 12 12)" d="{path}"/></svg>"#
    );
    Handle::from_memory(xml.into_bytes())
}

// Icon name, thin stroke for small sizes, whole degrees of rotation.
type Key = (&'static str, bool, i16);
static CACHE: LazyLock<Mutex<HashMap<Key, Handle>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

// Physical pixels per logical one, as f32 bits.
static SCALE: AtomicU32 = AtomicU32::new(0x3f80_0000);

pub fn set_scale(scale: f32) {
    SCALE.store(scale.to_bits(), Relaxed);
}

// Where a drawing goes so that it covers whole physical pixels: the nearest ones, and half a pixel
// goes up, like the backgrounds iced draws. The renderer copies pictures without smoothing and
// rounds both edges on its own, so one that starts on half a pixel (18 at 125% is 22.5) or is
// 21.25 wide would lose a row or a column, and thin strokes break there.
pub fn on_pixels(bounds: Rectangle) -> Rectangle {
    land(bounds, f32::from_bits(SCALE.load(Relaxed)), *CPU)
}

// What may show of a picture on whole pixels: one more at its sides than `view`, as rounding can
// push a picture at the end of the page half a pixel past it.
pub fn shown(place: Rectangle, view: &Rectangle) -> Option<Rectangle> {
    place.expand(1.).intersection(&Rectangle {
        x: view.x - 1.,
        width: view.width + 2.,
        ..*view
    })
}

// The size of a picture drawn on `w` × `h`, in the pixels it gets. Given any other size, the
// renderer rounds it and stretches the picture by its longer side, past the edges of its place.
pub fn canvas(w: f32, h: f32) -> String {
    sized(w, h, f32::from_bits(SCALE.load(Relaxed)))
}

fn sized(w: f32, h: f32, scale: f32) -> String {
    let long = |v: f32| (v * scale).round().max(1.);
    format!(
        r#"width="{}" height="{}" viewBox="0 0 {w} {h}" preserveAspectRatio="none""#,
        long(w),
        long(h)
    )
}

fn land(bounds: Rectangle, scale: f32, cpu: bool) -> Rectangle {
    // The graphics card rounds, and a size a hair too big asks for one more pixel. The start is
    // further off than the size is short, so a page scrolled by half a pixel rounds both edges
    // the same way. Drawing on the CPU cuts positions and sizes down instead.
    let (start, side) = if cpu { (0.5, 0.01) } else { (0.02, -0.01) };
    let at = |v: f32| ((v * scale + 0.501).floor() + start) / scale;
    let long = |v: f32| ((v * scale).round().max(1.) + side) / scale;
    Rectangle::new(
        Point::new(at(bounds.x), at(bounds.y)),
        Size::new(long(bounds.width), long(bounds.height)),
    )
}

static CPU: LazyLock<bool> =
    LazyLock::new(|| std::env::var_os("ICED_BACKEND").is_some_and(|v| v == "tiny-skia"));

// A square drawing that always lands on whole pixels.
pub struct Drawing {
    handle: Handle,
    side: f32,
    color: Option<Color>,
    awake: Option<Handle>,
}

thread_local! {
    /// Whether the row or button being drawn is under the pointer, for the drawings inside it.
    pub static POINTED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub fn drawing(handle: Handle, side: f32, color: Option<Color>) -> Drawing {
    Drawing {
        handle,
        side,
        color,
        awake: None,
    }
}
impl Drawing {
    /// What to show instead while its row or button is under the pointer.
    pub fn awake(mut self, handle: Handle) -> Self {
        self.awake = Some(handle);
        self
    }
}

impl<M, Theme> Widget<M, Theme, iced::Renderer> for Drawing {
    fn size(&self) -> Size<Length> {
        Size::new(self.side.into(), self.side.into())
    }
    fn layout(&mut self, _: &mut Tree, _: &iced::Renderer, _: &layout::Limits) -> layout::Node {
        layout::Node::new(Size::new(self.side, self.side))
    }
    fn draw(
        &self,
        _: &Tree,
        renderer: &mut iced::Renderer,
        _: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
        let bounds = on_pixels(layout.bounds());
        let awake = self.awake.as_ref().filter(|_| POINTED.get());
        let mut svg = Svg::new(awake.unwrap_or(&self.handle).clone());
        if let Some(color) = self.color {
            svg = svg.color(Color { a: 1., ..color }).opacity(color.a);
        }
        // A pixel to spare: the layer around it already cuts what must not show.
        renderer.draw_svg(svg, bounds, bounds.expand(1.));
    }
}

impl<'a, M: 'a, Theme: 'a> From<Drawing> for Element<'a, M, Theme, iced::Renderer> {
    fn from(drawing: Drawing) -> Self {
        Element::new(drawing)
    }
}

// An icon in the exact middle of a square: an odd number of pixels left over would push it to one
// side, so the icon grows by one.
pub fn centered_icon<'a, M: 'a>(
    name: &str,
    size: u32,
    color: Color,
    side: f32,
) -> iced::widget::Container<'a, M> {
    let scale = f32::from_bits(SCALE.load(Relaxed));
    let mut drawn = icon(name, size, color);
    drawn.side = even_gap(pixels(drawn.side), pixels(side)) / scale;
    iced::widget::container(drawn).center(side)
}

fn even_gap(icon: f32, side: f32) -> f32 {
    icon + (side - icon) % 2.
}

// How many physical pixels a side covers.
pub fn pixels(side: f32) -> f32 {
    (side * f32::from_bits(SCALE.load(Relaxed))).round().max(1.)
}

const SMALL: u32 = 14;
// The line an icon is drawn with and how wide it is, out of 24.
pub fn strokes(name: &str, size: u32) -> (&'static str, f32) {
    let (key, path) = spec(name);
    // Short diagonals look ragged at 1.8 on a scaled screen, and small icons thin out below 1px.
    let width = if matches!(key, "left" | "right") {
        2.2
    } else if size <= SMALL {
        2.1
    } else {
        1.8
    };
    (path, width)
}

// Rotate inside the SVG so software rendering repaints the same bounds each frame.
pub fn rotated_icon(name: &str, size: u32, color: Color, degrees: f32) -> Drawing {
    let (key, path) = spec(name);
    let small = size <= SMALL;
    let width = strokes(name, size).1;
    // Callers rotate by whole degrees, so a spinner reuses a dozen handles instead of new ones.
    let degrees = degrees.round();
    let handle = CACHE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .entry((key, small, degrees as i16))
        .or_insert_with(|| build_handle(path, width, degrees))
        .clone();
    drawing(handle, size as f32, Some(color))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_centered_icon_leaves_the_same_room_on_both_sides() {
        for (icon, side) in [(19., 36.), (18., 34.), (24., 45.), (20., 40.)] {
            assert_eq!((side - super::even_gap(icon, side)) % 2., 0.);
        }
    }
    // How the graphics card places a picture: both edges to the nearest pixel, ties to even.
    #[test]
    fn a_drawing_keeps_every_row_at_every_scale_and_place() {
        use iced::{Point, Rectangle, Size};
        for scale in [
            1., 1.1, 1.15, 1.25, 1.35, 1.4375, 1.5, 1.6, 1.75, 2., 2.25, 2.4, 3.,
        ] {
            for side in 11..60 {
                let full = (side as f32 * scale).round();
                for step in 0..400 {
                    let at = step as f32 * 0.5;
                    let square =
                        Rectangle::new(Point::new(at, at), Size::new(1., 1.) * side as f32);
                    let b = super::land(square, scale, false);
                    assert_eq!((b.width * scale).ceil(), full, "{side} at {scale}");
                    for scrolled in [0., 1., 2., 37., 60.] {
                        let from = (b.y - scrolled) * scale;
                        let rows =
                            (from + b.height * scale).round_ties_even() - from.round_ties_even();
                        assert_eq!(rows, full, "{side} at {at} - {scrolled}, {scale}");
                    }
                    let b = super::land(square, scale, true);
                    assert_eq!((b.height * scale).floor(), full);
                    assert_eq!((b.y * scale).floor(), (at * scale + 0.501).floor());
                }
            }
        }
    }
    // Switches lost their right end and their bottom at 125%, where 42 × 24 is 52.5 × 30.
    #[test]
    fn a_picture_reaches_all_four_edges_at_every_scale() {
        use iced::advanced::{
            renderer::{Headless, Renderer as _},
            svg::{Handle, Renderer as _, Svg},
        };
        use iced::futures::FutureExt;
        use iced::{Color, Font, Pixels, Rectangle, Size};
        let mut r = iced::Renderer::new(Font::DEFAULT, Pixels(16.), Some("tiny-skia"))
            .now_or_never()
            .flatten()
            .unwrap();
        for scale in [1., 1.1, 1.25, 1.35, 1.5, 1.75, 2.] {
            for (w, h) in [
                (42., 24.),
                (36., 36.),
                (64., 190.),
                (117., 31.),
                (20., 45.5),
            ] {
                let svg = format!(
                    r##"<svg xmlns="http://www.w3.org/2000/svg" {}><rect width="{w}" height="{h}" fill="#0f0"/><rect x=".5" y=".5" width="{}" height="{}" fill="none" stroke="#00f"/></svg>"##,
                    super::sized(w, h, scale),
                    w - 1.,
                    h - 1.,
                );
                let place = super::land(Rectangle::with_size(Size::new(w, h)), scale, true);
                let (wide, tall) = ((w * scale).round() as u32, (h * scale).round() as u32);
                let whole = Rectangle::with_size(Size::new(w, h)).expand(9.);
                r.reset(whole);
                r.draw_svg(
                    Svg::new(Handle::from_memory(svg.into_bytes())),
                    place,
                    whole,
                );
                let seen = r.screenshot(Size::new(wide, tall), scale, Color::WHITE);
                let blue = |x: u32, y: u32| {
                    let at = ((y * wide + x) * 4) as usize;
                    seen[at] < 40 && seen[at + 1] < 40 && seen[at + 2] > 215
                };
                let (x, y) = (wide / 2, tall / 2);
                let edges = [(x, 0), (x, tall - 1), (0, y), (wide - 1, y)];
                assert!(
                    edges.iter().all(|&(x, y)| blue(x, y)),
                    "{w} × {h} at {scale}: {:?}",
                    edges.map(|(x, y)| blue(x, y))
                );
            }
        }
    }
}
