// The look of a lesson in a timetable: a pale cell pencil-shaded with thin diagonal lines in the
// subject's colour. Only lessons are hatched.
use super::*;
use iced::advanced::{Renderer as _, svg::Renderer as _, widget::Tree};
use std::{cell::RefCell, collections::HashMap};

// Perpendicular distance between lines.
const PERIOD: f32 = 8.;
const RADIUS: f32 = 8.;

#[derive(Clone, Copy)]
pub(super) struct Tone {
    pub(super) fill: Color,
    // The line colour with its opacity in the alpha channel.
    pub(super) line: Color,
    pub(super) name: Color,
}

pub(super) fn tone(subject: Color, dark: bool) -> Tone {
    if dark {
        Tone {
            fill: mix(color!(0x141519), subject, 0.20),
            line: mix(subject, Color::WHITE, 0.55).scale_alpha(0.17),
            name: mix(Color::WHITE, subject, 0.45),
        }
    } else {
        Tone {
            fill: mix(Color::WHITE, subject, 0.09),
            line: subject.scale_alpha(0.18),
            name: mix(Color::BLACK, subject, 0.72),
        }
    }
}

// A rounded cell of `width` by `height` with lines rising to the right.
fn picture(width: f32, height: f32, fill: Color, line: Color) -> svg::Handle {
    // Size, fill and line.
    type Key = (u32, u32, [u8; 4], [u8; 4]);
    thread_local! {
        static CACHE: RefCell<HashMap<Key, svg::Handle>> = RefCell::default();
    }
    let key = (
        width.to_bits(),
        height.to_bits(),
        fill.into_rgba8(),
        line.into_rgba8(),
    );
    CACHE.with_borrow_mut(|cache| {
        if cache.len() > 128 {
            cache.clear();
        }
        cache
            .entry(key)
            .or_insert_with(|| {
                let hex = |c: [u8; 4]| format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]);
                let step = PERIOD * std::f32::consts::SQRT_2;
                let mut path = String::new();
                let mut x = -height;
                while x < width {
                    path.push_str(&format!("M{x:.2} {height}l{height} -{height}"));
                    x += step;
                }
                let svg = format!(
                    r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}"><clipPath id="c"><rect width="{width}" height="{height}" rx="{RADIUS}"/></clipPath><g clip-path="url(#c)"><rect width="{width}" height="{height}" fill="{}"/><path d="{path}" stroke="{}" stroke-opacity="{:.3}" stroke-width="1" fill="none"/></g></svg>"#,
                    hex(key.2),
                    hex(key.3),
                    line.a,
                );
                svg::Handle::from_memory(svg.into_bytes())
            })
            .clone()
    })
}

struct Cell {
    tone: Tone,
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
        let Some(clip) = bounds.intersection(viewport) else {
            return;
        };
        if bounds.width < 1. || bounds.height < 1. {
            return;
        }
        // Under the pointer the shading is pressed a little harder.
        let fill = if cursor.is_over(clip) {
            mix(self.tone.fill, self.tone.name, 0.07)
        } else {
            self.tone.fill
        };
        renderer.with_layer(clip, |renderer| {
            renderer.draw_svg(
                iced::advanced::svg::Svg::new(picture(
                    bounds.width,
                    bounds.height,
                    fill,
                    self.tone.line,
                )),
                bounds,
                clip,
            );
        });
    }
}

// `content` on a hatched cell; the content decides the size.
pub(super) fn hatched<'a>(content: impl Into<El<'a>>, tone: Tone) -> El<'a> {
    stack![content.into()]
        .push_under(Element::new(Cell { tone }))
        .into()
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
    fn lesson_text_stays_readable_on_the_lines() {
        for (p, dark) in [(LIGHT, false), (DARK, true)] {
            for n in 0..10 {
                let palette = std::collections::BTreeMap::from([("m".to_owned(), n)]);
                let subject = planner::subject_accent(LIGHT, &palette, "m");
                let t = tone(subject, dark);
                // The darkest or lightest thing behind a glyph is a line over the fill.
                let line = mix(t.fill, Color { a: 1., ..t.line }, t.line.a);
                for ground in [t.fill, line] {
                    assert!(contrast(t.name, ground) >= 4.5, "name {n} {dark}");
                    assert!(contrast(p.muted, ground) >= 4.5, "detail {n} {dark}");
                }
            }
        }
    }
}
