// A theme change spreading from its button like ink: a picture of the old theme lies over
// the new one, and a ragged blot eats it away until nothing is left.
use iced::{widget::image::Handle, window::Screenshot};
use std::time::Instant;

const MILLIS: f32 = 900.;
// Width of the soft rim, and the spacing of the points the blot's shape is computed on.
const RIM: f32 = 30.;
const STEP: usize = 4;
// The GPU renderer uploads a picture within the frame only below 2 MB; larger ones arrive
// frames later, so the old theme is cut into strips of half that.
const STRIP: usize = 1 << 20;

pub struct Reveal {
    pixels: Vec<u8>,
    width: u32,
    // For each pixel, how large the blot has to be to reach it.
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

    // Spreads the blot for this frame; false once it covers the whole picture.
    pub fn grow(&mut self, now: Instant) -> bool {
        let t = (now.saturating_duration_since(self.at).as_secs_f32() * 1000. / MILLIS).min(1.);
        // Ink rushes out, then creeps to a stop.
        let radius = (self.far + RIM) * (1. - (1. - t).powf(1.8)) - RIM * (1. - t);
        let bytes = strip_bytes(self.width);
        let strips = self
            .pixels
            .chunks_mut(bytes)
            .zip(self.reach.chunks(bytes / 4))
            .zip(&mut self.strips);
        for ((pixels, reach), strip) in strips {
            // A strip the ink has not reached, or has finished with, is not uploaded again.
            if soak(pixels, reach, radius) {
                *strip = picture(self.width, pixels, self.scale);
            }
        }
        t < 1.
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

// The blot's shape, computed on a coarse grid and interpolated between its points.
fn shape(width: usize, height: usize, (cx, cy): (f32, f32)) -> Vec<u16> {
    let columns = width / STEP + 2;
    // Drops land ahead of the front, swell, then get swallowed by it. The theme button is
    // at the top right, so they are thrown down and to the left.
    let drops: Vec<_> = (0..28)
        .map(|i| {
            let angle = std::f32::consts::PI * (0.46 + 0.56 * hash(i, 1));
            let (sin, cos) = angle.sin_cos();
            let far = 140. + hash(i, 2) * 1900.;
            (cos * far, sin * far, far)
        })
        .collect();
    let grid: Vec<f32> = (0..height / STEP + 2)
        .flat_map(|row| (0..columns).map(move |column| (column * STEP, row * STEP)))
        .map(|(x, y)| reach_at(x as f32 - cx, y as f32 - cy, &drops))
        .collect();
    let mut reach = Vec::with_capacity(width * height);
    for y in 0..height {
        let (row, fy) = (y / STEP, (y % STEP) as f32 / STEP as f32);
        for x in 0..width {
            let (column, fx) = (x / STEP, (x % STEP) as f32 / STEP as f32);
            let at = row * columns + column;
            let top = grid[at] + (grid[at + 1] - grid[at]) * fx;
            let bottom = grid[at + columns] + (grid[at + columns + 1] - grid[at + columns]) * fx;
            reach.push((top + (bottom - top) * fy).clamp(0., f32::from(u16::MAX)) as u16);
        }
    }
    reach
}

fn reach_at(dx: f32, dy: f32, drops: &[(f32, f32, f32)]) -> f32 {
    let grow = (dx.hypot(dy) / 220.).min(1.);
    // Bending the plane turns the circle into rounded lobes, as a liquid would spread.
    let wx = fbm(dx / 230. + 3., dy / 230. + 11.) - 0.5;
    let wy = fbm(dx / 230. + 41., dy / 230. + 7.) - 0.5;
    let body = (dx + 330. * wx * grow).hypot(dy + 330. * wy * grow);
    // Fine noise makes the rim bleed along fibres.
    let fibres = (noise(dx / 13., dy / 13.) - 0.5) * 24. + (fbm(dx / 46., dy / 46.) - 0.5) * 60.;
    let drop = drops.iter().fold(f32::MAX, |least, &(x, y, far)| {
        least.min(0.8 * far + 5. * (dx - x).hypot(dy - y))
    });
    body.min(drop) + fibres * grow
}

fn fbm(x: f32, y: f32) -> f32 {
    noise(x, y) * 0.6 + noise(x * 2.3, y * 2.3) * 0.28 + noise(x * 5.1, y * 5.1) * 0.12
}

// Smooth value noise in 0..1.
fn noise(x: f32, y: f32) -> f32 {
    let (left, top) = (x.floor(), y.floor());
    let ease = |t: f32| t * t * (3. - 2. * t);
    let (fx, fy) = (ease(x - left), ease(y - top));
    let (left, top) = (left as i32, top as i32);
    let a = hash(left, top) + (hash(left + 1, top) - hash(left, top)) * fx;
    let b = hash(left, top + 1) + (hash(left + 1, top + 1) - hash(left, top + 1)) * fx;
    a + (b - a) * fy
}

fn hash(x: i32, y: i32) -> f32 {
    let h = (x as u32).wrapping_mul(0x27d4_eb2d) ^ (y as u32).wrapping_mul(0x1656_67b1);
    let h = (h ^ (h >> 15)).wrapping_mul(0x85eb_ca6b);
    ((h ^ (h >> 13)) & 0xffff) as f32 / 65535.
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_strips_the_ink_touches_are_uploaded_again() {
        let size = iced::Size::new(800, 1400);
        let shot = Screenshot::new(vec![255; 800 * 1400 * 4], size, 2.);
        let mut reveal = Reveal::new(shot, (400., 0.), Instant::now());
        assert!(reveal.strips.len() > 1);
        let tall: f32 = reveal.strips.iter().map(|strip| strip.1).sum();
        assert_eq!(tall, 700.);
        let before: Vec<_> = reveal.strips.iter().map(|strip| strip.0.id()).collect();
        // Early on the ink is still near the top.
        assert!(reveal.grow(reveal.at + std::time::Duration::from_millis(30)));
        assert_ne!(reveal.strips[0].0.id(), before[0]);
        let last = before.len() - 1;
        assert_eq!(reveal.strips[last].0.id(), before[last]);
    }

    #[test]
    fn ink_starts_at_the_button_and_ends_covering_everything() {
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
