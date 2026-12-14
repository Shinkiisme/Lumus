// A theme change spreading from its button like ink: a picture of the old theme lies over
// the new one, and a ragged blot eats it away until nothing is left.
use iced::{widget::image::Handle, window::Screenshot};
use std::time::Instant;

const MILLIS: f32 = 900.;
// Width of the soft rim, and the spacing of the points the blot's shape is computed on.
const RIM: f32 = 30.;
const STEP: usize = 4;

pub struct Reveal {
    pixels: Vec<u8>,
    width: u32,
    height: u32,
    // For each pixel, how large the blot has to be to reach it.
    reach: Vec<u16>,
    far: f32,
    at: Instant,
    pub picture: Handle,
}

impl Reveal {
    // `center` is in logical pixels, the screenshot in physical ones.
    pub fn new(shot: Screenshot, center: (f32, f32), at: Instant) -> Self {
        let (width, height) = (shot.size.width, shot.size.height);
        let pixels = shot.rgba.to_vec();
        let picture = Handle::from_rgba(width, height, pixels.clone());
        let center = (center.0 * shot.scale_factor, center.1 * shot.scale_factor);
        let reach = shape(width as usize, height as usize, center);
        let far = f32::from(reach.iter().copied().max().unwrap_or(0));
        Self {
            pixels,
            width,
            height,
            reach,
            far,
            at,
            picture,
        }
    }

    // Spreads the blot for this frame; false once it covers the whole picture.
    pub fn grow(&mut self, now: Instant) -> bool {
        let t = (now.saturating_duration_since(self.at).as_secs_f32() * 1000. / MILLIS).min(1.);
        // Ink rushes out, then creeps to a stop.
        let radius = (self.far + RIM) * (1. - (1. - t).powf(1.8)) - RIM * (1. - t);
        soak(&mut self.pixels, &self.reach, radius);
        self.picture = Handle::from_rgba(self.width, self.height, self.pixels.clone());
        t < 1.
    }
}

fn soak(pixels: &mut [u8], reach: &[u16], radius: f32) {
    for (pixel, &reach) in pixels.as_chunks_mut::<4>().0.iter_mut().zip(reach) {
        let left = (f32::from(reach) - radius) * (255. / RIM);
        pixel[3] = left.clamp(0., 255.) as u8;
    }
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
