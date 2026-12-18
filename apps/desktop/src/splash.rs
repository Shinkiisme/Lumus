use super::*;
use iced::widget::column;

pub(super) const INTRO_MS: f32 = 1150.;
pub(super) const COLD_ASSEMBLY_MS: f32 = 560.;
pub(super) const COLD_HOLD_MS: f32 = 80.;
pub(super) const COLD_FADE_MS: f32 = 200.;
pub(super) const COLD_TOTAL_MS: f32 = COLD_ASSEMBLY_MS + COLD_HOLD_MS + COLD_FADE_MS;

const SPRITE: u32 = 192;
const VIEW_UNITS: f32 = 96.;

static SETTLED_LIGHT_HALO: LazyLock<image::Handle> =
    LazyLock::new(|| rasterize(1., false, true, false));
static SETTLED_DARK_HALO: LazyLock<image::Handle> =
    LazyLock::new(|| rasterize(1., true, true, false));
static SETTLED_LIGHT_PLAIN: LazyLock<image::Handle> =
    LazyLock::new(|| rasterize(1., false, false, false));
static SETTLED_DARK_PLAIN: LazyLock<image::Handle> =
    LazyLock::new(|| rasterize(1., true, false, false));

#[derive(Clone, Copy, Debug)]
pub(super) struct Stage {
    pub badge_scale: f32,
    pub badge_alpha: f32,
    pub halo_alpha: f32,
    pub left: f32,
    pub center: f32,
    pub right: f32,
    pub base: f32,
    pub sheen: f32,
    pub wordmark_alpha: f32,
    pub wordmark_shift: f32,
}

fn ease_out_cubic(raw: f32) -> f32 {
    let x = raw.clamp(0., 1.);
    let inv = 1. - x;
    1. - inv * inv * inv
}

fn window(t: f32, start: f32, end: f32) -> f32 {
    ease_out_cubic((t - start) / (end - start))
}

pub(super) fn stage_for(progress: f32, cold_start: bool) -> Stage {
    let t = progress.clamp(0., 1.);
    let badge = window(t, 0.00, 0.24);
    let halo_rise = window(t, 0.12, 0.55);
    let halo_settle = ease_out_cubic(((t - 0.55) / 0.45).clamp(0., 1.));
    let halo_alpha = halo_rise * (1. - 0.35 * halo_settle);
    let sheen = ((t - 0.54) / 0.36).clamp(0., 1.);
    let wordmark = window(t, 0.42, 0.72);
    Stage {
        badge_scale: if cold_start {
            0.92 + 0.08 * badge
        } else {
            0.86 + 0.14 * badge
        },
        badge_alpha: if cold_start { 1. } else { badge },
        halo_alpha,
        left: window(t, 0.08, 0.36),
        center: window(t, 0.15, 0.44),
        right: window(t, 0.22, 0.52),
        base: window(t, 0.34, 0.58),
        sheen,
        wordmark_alpha: wordmark,
        wordmark_shift: 1. - wordmark,
    }
}

pub(super) fn stage(progress: f32) -> Stage {
    stage_for(progress, false)
}

pub(super) fn cold_overlay_alpha(elapsed_ms: f32) -> f32 {
    let fade_start = COLD_ASSEMBLY_MS + COLD_HOLD_MS;
    if elapsed_ms <= fade_start {
        return 1.;
    }
    let x = ((elapsed_ms - fade_start) / COLD_FADE_MS).clamp(0., 1.);
    1. - ease_out_cubic(x)
}

pub(super) fn cold_overlay_scale(elapsed_ms: f32) -> f32 {
    let fade_start = COLD_ASSEMBLY_MS + COLD_HOLD_MS;
    if elapsed_ms <= fade_start {
        return 1.;
    }
    let x = ((elapsed_ms - fade_start) / COLD_FADE_MS).clamp(0., 1.);
    1. + 0.04 * ease_out_cubic(x)
}

fn hex(rgb: u32) -> [f32; 3] {
    [
        ((rgb >> 16) & 0xFF) as f32 / 255.,
        ((rgb >> 8) & 0xFF) as f32 / 255.,
        (rgb & 0xFF) as f32 / 255.,
    ]
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let k = t.clamp(0., 1.);
    [
        a[0] + (b[0] - a[0]) * k,
        a[1] + (b[1] - a[1]) * k,
        a[2] + (b[2] - a[2]) * k,
    ]
}

fn blend(dst: &mut [f32; 4], src: [f32; 3], src_a: f32) {
    let a = src_a.clamp(0., 1.);
    if a <= 0. {
        return;
    }
    let out_a = a + dst[3] * (1. - a);
    if out_a <= 1e-6 {
        return;
    }
    let inv = 1. - a;
    for i in 0..3 {
        dst[i] = (src[i] * a + dst[i] * dst[3] * inv) / out_a;
    }
    dst[3] = out_a;
}

// Positive inside the rounded rectangle, negative outside (in badge units).
fn rounded_rect_inward(px: f32, py: f32, size: f32, radius: f32) -> f32 {
    let half = size * 0.5;
    let qx = (px - half).abs() - (half - radius);
    let qy = (py - half).abs() - (half - radius);
    let outside = qx.max(0.).hypot(qy.max(0.)) + qx.max(qy).min(0.) - radius;
    -outside
}

// All four logo polygons share clockwise orientation in screen space (x right, y down),
// so (ex * (py - ay) - ey * (px - ax)) / len is positive inside and negative outside.
fn convex_quad_inward(px: f32, py: f32, pts: [(f32, f32); 4], dx: f32, dy: f32) -> f32 {
    let mut min_dist = f32::INFINITY;
    for i in 0..4 {
        let (ax, ay) = (pts[i].0 + dx, pts[i].1 + dy);
        let (bx, by) = (pts[(i + 1) % 4].0 + dx, pts[(i + 1) % 4].1 + dy);
        let (ex, ey) = (bx - ax, by - ay);
        let len = ex.hypot(ey).max(1e-5);
        let dist = (ex * (py - ay) - ey * (px - ax)) / len;
        if dist < min_dist {
            min_dist = dist;
        }
    }
    min_dist
}

fn rasterize(progress: f32, dark: bool, show_halo: bool, cold_start: bool) -> image::Handle {
    let st = stage_for(progress, cold_start);
    let size = SPRITE as usize;
    let px_per_unit = SPRITE as f32 / VIEW_UNITS;
    let badge_top = hex(0x09278A);
    let badge_bottom = hex(0x205DEA);
    let slant_cyan = hex(0x89E3FF);
    let slant_white = [1., 1., 1.];
    let base_blue = hex(0x43A4FF);
    let halo_rgb = if dark { hex(0x3E7BFF) } else { hex(0x205DEA) };
    let halo_peak = if dark { 0.28 } else { 0.18 };

    // Linear gradient direction (0,0) -> (25.6, 64).
    let (gx, gy) = (25.6_f32, 64.0_f32);
    let g_len2 = gx * gx + gy * gy;

    let left_poly = [(10., 43.), (21., 17.), (32., 12.), (21., 38.)];
    let center_poly = [(21., 45.), (32., 19.), (43., 14.), (32., 40.)];
    let right_poly = [(32., 47.), (43., 21.), (54., 16.), (43., 42.)];
    let base_poly = [(32., 47.), (43., 42.), (53., 47.), (42., 52.)];

    let sheen_active = st.sheen > 0. && st.sheen < 1.;
    let sheen_band_x = -26. + 116. * st.sheen;
    let sheen_env = (st.sheen * std::f32::consts::PI).sin();

    let mut rgba = vec![0u8; size * size * 4];
    for y in 0..size {
        let vy = (y as f32 + 0.5) / px_per_unit;
        for x in 0..size {
            let vx = (x as f32 + 0.5) / px_per_unit;
            let mut out = [0f32; 4];

            if show_halo && st.halo_alpha > 0.001 {
                let d = (vx - VIEW_UNITS * 0.5).hypot(vy - VIEW_UNITS * 0.5);
                let norm = (1. - d / 47.).clamp(0., 1.);
                let halo_a = halo_peak * st.halo_alpha * norm * norm;
                blend(&mut out, halo_rgb, halo_a);
            }

            if st.badge_alpha > 0.001 {
                // Transform into unscaled badge [0..64] coordinates around sprite center.
                let bx = (vx - VIEW_UNITS * 0.5) / st.badge_scale + 32.;
                let by = (vy - VIEW_UNITS * 0.5) / st.badge_scale + 32.;
                let badge_dist_px =
                    rounded_rect_inward(bx, by, 64., 15.) * px_per_unit * st.badge_scale;
                let badge_cov = (badge_dist_px + 0.5).clamp(0., 1.);

                if badge_cov > 0. {
                    let grad_t = (bx * gx + by * gy) / g_len2;
                    let mut inside = lerp3(badge_top, badge_bottom, grad_t);
                    let mut inside_a = 1f32;

                    // Helper to composite a logo piece clipped inside the badge.
                    let pieces = [
                        (left_poly, st.left, slant_cyan, -5.5, 13.),
                        (center_poly, st.center, slant_white, -5.5, 13.),
                        (right_poly, st.right, slant_cyan, -5.5, 13.),
                        (base_poly, st.base, base_blue, 0., 6.5),
                    ];
                    let mut layer = [inside[0], inside[1], inside[2], inside_a];
                    for (poly, k, color, ox, oy) in pieces {
                        if k <= 0.001 {
                            continue;
                        }
                        let m = 1. - k;
                        let dist_px = convex_quad_inward(bx, by, poly, ox * m, oy * m)
                            * px_per_unit
                            * st.badge_scale;
                        let cov = (dist_px + 0.5).clamp(0., 1.);
                        if cov > 0. {
                            blend(&mut layer, color, cov * k);
                        }
                    }

                    if sheen_active {
                        let u = bx - (64. - by) * (27. / 64.) - sheen_band_x;
                        let dist = ((u - 14.) / 14.).abs();
                        if dist < 1. {
                            blend(&mut layer, [1., 1., 1.], 0.28 * sheen_env * (1. - dist));
                        }
                    }

                    // Thin inner rim highlight at ~0.5..1.5 units from badge edge.
                    let edge_units = rounded_rect_inward(bx, by, 64., 15.);
                    let rim = (1. - ((edge_units - 0.7).abs() / 0.7)).clamp(0., 1.);
                    if rim > 0. {
                        blend(&mut layer, [1., 1., 1.], 0.16 * rim);
                    }

                    inside = [layer[0], layer[1], layer[2]];
                    inside_a = layer[3];
                    blend(&mut out, inside, inside_a * badge_cov * st.badge_alpha);
                }
            }

            let idx = (y * size + x) * 4;
            rgba[idx] = (out[0].clamp(0., 1.) * 255.).round() as u8;
            rgba[idx + 1] = (out[1].clamp(0., 1.) * 255.).round() as u8;
            rgba[idx + 2] = (out[2].clamp(0., 1.) * 255.).round() as u8;
            rgba[idx + 3] = (out[3].clamp(0., 1.) * 255.).round() as u8;
        }
    }
    image::Handle::from_rgba(SPRITE, SPRITE, rgba)
}

pub(super) fn settled_logo(dark: bool, show_halo: bool) -> image::Handle {
    match (dark, show_halo) {
        (false, true) => SETTLED_LIGHT_HALO.clone(),
        (true, true) => SETTLED_DARK_HALO.clone(),
        (false, false) => SETTLED_LIGHT_PLAIN.clone(),
        (true, false) => SETTLED_DARK_PLAIN.clone(),
    }
}

pub(super) fn render_logo(
    progress: f32,
    dark: bool,
    show_halo: bool,
    cold_start: bool,
) -> image::Handle {
    if progress >= 0.999 {
        settled_logo(dark, show_halo)
    } else {
        rasterize(progress, dark, show_halo, cold_start)
    }
}

pub(super) struct ColdSplash {
    started: Instant,
    elapsed_ms: f32,
    dark: bool,
    frame: image::Handle,
}

impl ColdSplash {
    pub(super) fn new(at: Instant, dark: bool) -> Self {
        Self {
            started: at,
            elapsed_ms: 0.,
            dark,
            frame: render_logo(0., dark, true, true),
        }
    }

    pub(super) fn is_opaque(&self) -> bool {
        cold_overlay_alpha(self.elapsed_ms) >= 0.999
    }

    pub(super) fn tick(&mut self, at: Instant, dark: bool) -> bool {
        self.elapsed_ms = at.saturating_duration_since(self.started).as_secs_f32() * 1000.;
        if self.elapsed_ms >= COLD_TOTAL_MS {
            return false;
        }
        let progress = (self.elapsed_ms / COLD_ASSEMBLY_MS).clamp(0., 1.);
        if progress < 0.999 || self.dark != dark {
            self.dark = dark;
            self.frame = render_logo(progress, dark, true, true);
        }
        true
    }

    pub(super) fn view(&self, p: Colors) -> El<'static> {
        let alpha = cold_overlay_alpha(self.elapsed_ms);
        let scale = cold_overlay_scale(self.elapsed_ms);
        let logo_progress = (self.elapsed_ms / COLD_ASSEMBLY_MS).clamp(0., 1.);
        let st = stage_for(logo_progress, true);
        let logo_size = 114. * scale;
        let mark = image(self.frame.clone())
            .width(logo_size)
            .height(logo_size)
            .filter_method(image::FilterMethod::Linear)
            .opacity(alpha);
        let wordmark =
            container(label("Lumus", 24, p.ink.scale_alpha(st.wordmark_alpha * alpha)).font(BOLD))
                .padding(padding::top(6. + st.wordmark_shift * 8.));
        let body = column![mark, wordmark].align_x(Center);
        let backdrop = container(body)
            .center(Fill)
            .style(move |_| panel(p.paper.scale_alpha(alpha), 0));
        opaque(mouse_area(backdrop).on_press(Msg::DismissSplash))
    }
}

pub(super) struct IntroLogo {
    started: Instant,
    done: bool,
    dark: bool,
    frame: image::Handle,
}

impl IntroLogo {
    pub(super) fn new(at: Instant, dark: bool) -> Self {
        let done = !motion_allowed();
        let frame = if done {
            settled_logo(dark, true)
        } else {
            render_logo(0., dark, true, false)
        };
        Self {
            started: at,
            done,
            dark,
            frame,
        }
    }

    pub(super) fn animating(&self, at: Instant) -> bool {
        !self.done && at.saturating_duration_since(self.started).as_secs_f32() * 1000. < INTRO_MS
    }

    pub(super) fn tick(&mut self, at: Instant, dark: bool) {
        let elapsed_ms = at.saturating_duration_since(self.started).as_secs_f32() * 1000.;
        if self.done || elapsed_ms >= INTRO_MS {
            if !self.done || self.dark != dark {
                self.done = true;
                self.dark = dark;
                self.frame = settled_logo(dark, true);
            }
            return;
        }
        let progress = (elapsed_ms / INTRO_MS).clamp(0., 1.);
        self.dark = dark;
        self.frame = render_logo(progress, dark, true, false);
    }

    pub(super) fn handle(&self, dark: bool) -> image::Handle {
        if self.done && self.dark != dark {
            settled_logo(dark, true)
        } else {
            self.frame.clone()
        }
    }

    pub(super) fn stage(&self, at: Instant) -> Stage {
        if self.done {
            return stage(1.);
        }
        let elapsed_ms = at.saturating_duration_since(self.started).as_secs_f32() * 1000.;
        stage((elapsed_ms / INTRO_MS).clamp(0., 1.))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stage_progresses_in_order_and_settles() {
        let start = stage(0.);
        assert_eq!(start.badge_alpha, 0.);
        assert_eq!(start.left, 0.);
        assert_eq!(start.sheen, 0.);
        let mid = stage(0.30);
        assert!(mid.left > mid.center && mid.center > mid.right && mid.right > mid.base);
        let sweeping = stage(0.70);
        assert_eq!(sweeping.base, 1.);
        assert!(sweeping.sheen > 0.1 && sweeping.sheen < 0.9);
        let end = stage(1.);
        assert_eq!(
            (end.badge_scale, end.badge_alpha, end.wordmark_alpha),
            (1., 1., 1.)
        );
    }

    #[test]
    fn cold_overlay_holds_then_fades_and_scales() {
        let fade_start = COLD_ASSEMBLY_MS + COLD_HOLD_MS;
        assert_eq!(cold_overlay_alpha(0.), 1.);
        assert_eq!(cold_overlay_alpha(fade_start), 1.);
        assert_eq!(cold_overlay_scale(fade_start), 1.);
        let mid = cold_overlay_alpha(fade_start + COLD_FADE_MS * 0.5);
        assert!(mid > 0.05 && mid < 0.5);
        assert_eq!(cold_overlay_alpha(COLD_TOTAL_MS), 0.);
        assert!((cold_overlay_scale(COLD_TOTAL_MS) - 1.04).abs() < 1e-4);
    }

    #[test]
    fn rendered_logo_has_expected_size_center_color_and_stable_cache() {
        let handle = render_logo(1., false, true, false);
        let image::Handle::Rgba {
            width,
            height,
            pixels,
            ..
        } = &handle
        else {
            panic!("expected rgba handle");
        };
        assert_eq!((*width, *height), (SPRITE, SPRITE));
        let center_idx = ((SPRITE / 2) * SPRITE + (SPRITE / 2)) as usize * 4;
        // Center pixel sits on the white middle bar.
        assert!(
            pixels[center_idx] > 230
                && pixels[center_idx + 1] > 230
                && pixels[center_idx + 2] > 230
        );
        assert_eq!(pixels[center_idx + 3], 255);
        let a = settled_logo(false, true);
        let b = settled_logo(false, true);
        assert_eq!(a.id(), b.id());
    }

    #[test]
    fn cold_start_shows_badge_immediately() {
        let cold = stage_for(0., true);
        assert_eq!(cold.badge_alpha, 1.);
        assert!((cold.badge_scale - 0.92).abs() < 1e-4);
        assert_eq!(cold.left, 0.);
    }
}
