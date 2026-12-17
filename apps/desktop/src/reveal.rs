// A theme change spreading from its button: a picture of the old theme lies over the new
// one, and a growing circle eats it away until nothing is left.
use iced::{widget::image::Handle, window::Screenshot};
use std::time::Instant;

const MILLIS: f32 = 360.;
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
        // Start at the button immediately, then soften the final sweep.
        let eased = t * (1. + t * (1. - t));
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

// The window shrunk and blurred, to lie behind a detail dialog. Stretched back to full
// size the small picture is smoothed once more, at no cost.
const SHRINK: usize = 6;
const SPREAD: usize = 3;

pub fn frost(shot: &Screenshot) -> Handle {
    let (width, height) = (shot.size.width as usize, shot.size.height as usize);
    if width == 0 || height == 0 || shot.rgba.len() < width * height * 4 {
        return Handle::from_rgba(1, 1, vec![0, 0, 0, 0]);
    }
    let (w, h) = ((width / SHRINK).max(1), (height / SHRINK).max(1));
    let mut small = vec![255u8; w * h * 4];
    let samples = (SHRINK * SHRINK) as u32;
    for y in 0..h {
        for x in 0..w {
            let (mut r, mut g, mut b) = (0u32, 0u32, 0u32);
            for dy in 0..SHRINK {
                let row = (y * SHRINK + dy).min(height - 1) * width;
                for dx in 0..SHRINK {
                    let col = (x * SHRINK + dx).min(width - 1);
                    let idx = (row + col) * 4;
                    r += u32::from(shot.rgba[idx]);
                    g += u32::from(shot.rgba[idx + 1]);
                    b += u32::from(shot.rgba[idx + 2]);
                }
            }
            let dst = (y * w + x) * 4;
            small[dst] = (r / samples) as u8;
            small[dst + 1] = (g / samples) as u8;
            small[dst + 2] = (b / samples) as u8;
        }
    }
    let mut scratch = vec![255u8; small.len()];
    // Two box passes each way come close enough to a soft focus.
    for _ in 0..2 {
        smear(&mut small, &mut scratch, w, h, 1, w);
        smear(&mut small, &mut scratch, h, w, w, 1);
    }
    Handle::from_rgba(w as u32, h as u32, small)
}

// One box pass along `count` lines of `len` pixels spaced by `step` (`stride` between line starts).
fn smear(
    pixels: &mut [u8],
    source: &mut [u8],
    len: usize,
    count: usize,
    step: usize,
    stride: usize,
) {
    if len <= 1 {
        return;
    }
    source.copy_from_slice(pixels);
    let denom = (2 * SPREAD + 1) as u32;
    for line in 0..count {
        let base = line * stride;
        for at in 0..len {
            let (mut r, mut g, mut b) = (0u32, 0u32, 0u32);
            for k in 0..=2 * SPREAD {
                let near = (at + k).saturating_sub(SPREAD).min(len - 1);
                let idx = (base + near * step) * 4;
                r += u32::from(source[idx]);
                g += u32::from(source[idx + 1]);
                b += u32::from(source[idx + 2]);
            }
            let dst = (base + at * step) * 4;
            pixels[dst] = (r / denom) as u8;
            pixels[dst + 1] = (g / denom) as u8;
            pixels[dst + 2] = (b / denom) as u8;
        }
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

    #[test]
    fn frost_handles_zero_size_screenshots_without_panicking() {
        let empty = Screenshot::new(vec![], iced::Size::new(0, 0), 1.);
        let Handle::Rgba { width, height, .. } = frost(&empty) else {
            panic!("expected placeholder handle");
        };
        assert_eq!((width, height), (1, 1));
    }
}
