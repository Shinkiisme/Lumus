// A theme change: a picture of the old theme lies over the new one and fades out. The picture
// goes to the graphics card once; redrawing it on every frame made the change stutter.
use iced::{widget::image::Handle, window::Screenshot};
use iced_runtime::image::Allocation;
use std::time::{Duration, Instant};

const FADE: f32 = 0.2;
// The first frame redraws every icon in the new colours; if slow, it must not skip the fade.
const STEP: Duration = Duration::from_millis(70);

pub struct Reveal {
    at: Instant,
    // How much of the old theme still shows, from 1 to 0.
    pub left: f32,
    pub picture: Handle,
    // Keeps the picture on the graphics card.
    _memory: Option<Allocation>,
}

impl Reveal {
    pub fn new(picture: Handle, memory: Option<Allocation>, at: Instant) -> Self {
        Self {
            at,
            left: 1.,
            picture,
            _memory: memory,
        }
    }

    // One frame further; false once the old theme is gone.
    pub fn fade(&mut self, now: Instant) -> bool {
        let step = now.saturating_duration_since(self.at).min(STEP);
        self.at = now;
        self.left = (self.left - step.as_secs_f32() / FADE).max(0.);
        self.left > 0.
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_slow_first_frame_does_not_skip_the_fade() {
        let start = Instant::now();
        let picture = Handle::from_rgba(1, 1, vec![255; 4]);
        let mut reveal = Reveal::new(picture, None, start);
        assert!(reveal.fade(start + Duration::from_millis(500)));
        assert!(reveal.left > 0.6);
        let frames = (1..100u64)
            .take_while(|n| reveal.fade(start + Duration::from_millis(500 + 16 * n)))
            .count();
        assert!((6..10).contains(&frames), "{frames}");
        assert_eq!(reveal.left, 0.);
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
    fn frost_handles_zero_size_screenshots_without_panicking() {
        let empty = Screenshot::new(vec![], iced::Size::new(0, 0), 1.);
        let Handle::Rgba { width, height, .. } = frost(&empty) else {
            panic!("expected placeholder handle");
        };
        assert_eq!((width, height), (1, 1));
    }
}
