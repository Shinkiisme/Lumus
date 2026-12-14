// A theme change spreading from its button: a picture of the old theme lies over the new
// one, and a growing circle eats it away until nothing is left.
use iced::{widget::image::Handle, window::Screenshot};
use std::time::Instant;

const MILLIS: f32 = 550.;
// A rim just wide enough for the circle's edge not to look jagged.
const RIM: f32 = 2.;
// The GPU renderer uploads a picture within the frame only below 2 MB; larger ones arrive
// frames later, so the old theme is cut into strips of half that.
const STRIP: usize = 1 << 20;

pub struct Reveal {
    pixels: Vec<u8>,
    width: u32,
    // For each pixel, how large the circle has to be to reach it.
    reach: Vec<u16>,
    far: f32,
    at: Instant,
    scale: f32,
    // Each strip's picture and its height in logical pixels, from the top down.
    pub strips: Vec<(Handle, f32)>,
}

impl Reveal {
    // `center` is in logical pixels, the screenshot in physical ones.
    pub fn new(shot: Screenshot, center: (f32, f32), at: Instant) -> Self {
        let (width, height) = (shot.size.width, shot.size.height);
        let pixels = shot.rgba.to_vec();
        let strips = pixels
            .chunks(strip_bytes(width))
            .map(|strip| picture(width, strip, shot.scale_factor))
            .collect();
        let center = (center.0 * shot.scale_factor, center.1 * shot.scale_factor);
        let reach = shape(width as usize, height as usize, center);
        let far = f32::from(reach.iter().copied().max().unwrap_or(0));
        Self {
            pixels,
            width,
            reach,
            far,
            at,
            scale: shot.scale_factor,
            strips,
        }
    }

    // Grows the circle for this frame; false once it covers the whole picture.
    pub fn grow(&mut self, now: Instant) -> bool {
        let t = (now.saturating_duration_since(self.at).as_secs_f32() * 1000. / MILLIS).min(1.);
        // Eases in and out.
        let eased = if t < 0.5 {
            4. * t * t * t
        } else {
            1. - 4. * (1. - t).powi(3)
        };
        let radius = (self.far + RIM) * eased - RIM * (1. - t);
        let bytes = strip_bytes(self.width);
        let strips = self
            .pixels
            .chunks_mut(bytes)
            .zip(self.reach.chunks(bytes / 4))
            .zip(&mut self.strips);
        for ((pixels, reach), strip) in strips {
            // A strip the circle has not reached, or has finished with, is not uploaded again.
            if soak(pixels, reach, radius) {
                *strip = picture(self.width, pixels, self.scale);
            }
        }
        t < 1.
    }
}

// The window shrunk and blurred, to lie behind the settings layer. Stretched back to full
// size the small picture is smoothed once more, at no cost.
const SHRINK: usize = 6;
const SPREAD: usize = 2;

pub fn frost(shot: &Screenshot) -> Handle {
    let (width, height) = (shot.size.width as usize, shot.size.height as usize);
    let (w, h) = ((width / SHRINK).max(1), (height / SHRINK).max(1));
    let mut small: Vec<u8> = (0..w * h * 4)
        .map(|i| {
            let (x, y) = (i / 4 % w, i / 4 / w);
            let block = (0..SHRINK * SHRINK).map(|k| {
                let column = (x * SHRINK + k % SHRINK).min(width - 1);
                let row = (y * SHRINK + k / SHRINK).min(height - 1);
                u32::from(shot.rgba[(row * width + column) * 4 + i % 4])
            });
            (block.sum::<u32>() / (SHRINK * SHRINK) as u32) as u8
        })
        .collect();
    // Two box passes each way come close enough to a soft focus.
    for _ in 0..2 {
        smear(&mut small, w, 1);
        smear(&mut small, h, w);
    }
    Handle::from_rgba(w as u32, h as u32, small)
}

// One box pass along lines of `len` pixels that are `step` pixels apart: rows or columns.
fn smear(pixels: &mut [u8], len: usize, step: usize) {
    let source = pixels.to_vec();
    for (i, byte) in pixels.iter_mut().enumerate() {
        let at = i / 4 / step % len;
        let first = i / 4 - at * step;
        let sum: u32 = (0..=2 * SPREAD)
            .map(|k| {
                let near = (at + k).saturating_sub(SPREAD).min(len - 1);
                u32::from(source[(first + near * step) * 4 + i % 4])
            })
            .sum();
        *byte = (sum / (2 * SPREAD as u32 + 1)) as u8;
    }
}

// Whole rows that fit in one strip.
fn strip_bytes(width: u32) -> usize {
    let row = width.max(1) as usize * 4;
    (STRIP / row).max(1) * row
}

fn picture(width: u32, pixels: &[u8], scale: f32) -> (Handle, f32) {
    let rows = (pixels.len() / (width.max(1) as usize * 4)) as u32;
    let handle = Handle::from_rgba(width, rows, pixels.to_vec());
    (handle, rows as f32 / scale)
}

// Sets how much of each pixel is left; true if any of them changed.
fn soak(pixels: &mut [u8], reach: &[u16], radius: f32) -> bool {
    let mut changed = false;
    for (pixel, &reach) in pixels.as_chunks_mut::<4>().0.iter_mut().zip(reach) {
        let left = (f32::from(reach) - radius) * (255. / RIM);
        let alpha = left.clamp(0., 255.) as u8;
        changed |= pixel[3] != alpha;
        pixel[3] = alpha;
    }
    changed
}

// Each pixel's distance from the button.
fn shape(width: usize, height: usize, (cx, cy): (f32, f32)) -> Vec<u16> {
    (0..height)
        .flat_map(|y| (0..width).map(move |x| (x as f32 - cx).hypot(y as f32 - cy) as u16))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_strips_the_circle_touches_are_uploaded_again() {
        let size = iced::Size::new(800, 1400);
        let shot = Screenshot::new(vec![255; 800 * 1400 * 4], size, 2.);
        let mut reveal = Reveal::new(shot, (400., 0.), Instant::now());
        assert!(reveal.strips.len() > 1);
        let tall: f32 = reveal.strips.iter().map(|strip| strip.1).sum();
        assert_eq!(tall, 700.);
        let before: Vec<_> = reveal.strips.iter().map(|strip| strip.0.id()).collect();
        // Early on the circle is still near the top.
        assert!(reveal.grow(reveal.at + std::time::Duration::from_millis(30)));
        assert_ne!(reveal.strips[0].0.id(), before[0]);
        let last = before.len() - 1;
        assert_eq!(reveal.strips[last].0.id(), before[last]);
    }

    #[test]
    fn a_hard_edge_comes_out_soft_and_smaller() {
        // Black on the left, white on the right.
        let shot: Vec<u8> = (0..120 * 60)
            .flat_map(|i| [if i % 120 < 60 { 0 } else { 255 }; 4])
            .collect();
        let shot = Screenshot::new(shot, iced::Size::new(120, 60), 1.);
        let Handle::Rgba {
            width,
            height,
            pixels,
            ..
        } = frost(&shot)
        else {
            panic!("expected pixels");
        };
        assert_eq!((width, height), (20, 10));
        let row: Vec<u8> = (0..20).map(|x| pixels[x * 4]).collect();
        assert!(row.windows(2).all(|pair| pair[0] <= pair[1]), "{row:?}");
        assert_eq!((row[0], row[19]), (0, 255));
        assert!(row[9] > 0 && row[10] < 255, "{row:?}");
    }

    #[test]
    fn the_circle_starts_at_the_button_and_ends_covering_everything() {
        let (width, height) = (200, 120);
        let reach = shape(width, height, (200., 0.));
        assert_eq!(reach.len(), width * height);
        let mut pixels = vec![255; width * height * 4];
        soak(&mut pixels, &reach, 20.);
        assert_eq!(pixels[(width - 1) * 4 + 3], 0);
        assert_eq!(pixels[(height - 1) * width * 4 + 3], 255);
        soak(&mut pixels, &reach, f32::from(*reach.iter().max().unwrap()));
        assert!(pixels.as_chunks::<4>().0.iter().all(|pixel| pixel[3] == 0));
    }
}
