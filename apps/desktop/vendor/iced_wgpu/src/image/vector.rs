use crate::core::svg;
use crate::core::{Color, Size};
use crate::image::atlas::{self, Atlas};

use resvg::tiny_skia;
use resvg::usvg;
use rustc_hash::{FxHashMap, FxHashSet};
use std::fs;
use std::panic;
use std::sync::Arc;

/// Entry in cache corresponding to an svg handle
pub enum Svg {
    /// Parsed svg
    Loaded(usvg::Tree),
    /// Svg not found or failed to parse
    NotFound,
}

impl Svg {
    /// Viewport width and height
    pub fn viewport_dimensions(&self) -> Size<u32> {
        match self {
            Svg::Loaded(tree) => {
                let size = tree.size();

                Size::new(size.width() as u32, size.height() as u32)
            }
            Svg::NotFound => Size::new(1, 1),
        }
    }
}

/// Caches svg vector and raster data
#[derive(Debug, Default)]
pub struct Cache {
    svgs: FxHashMap<u64, Svg>,
    rasterized: FxHashMap<Key, Kept>,
    // Lumus: drawn ahead on other threads, waiting for their upload.
    ready: FxHashMap<Key, Vec<u8>>,
    clock: u64,
    svg_hits: FxHashSet<u64>,
    rasterized_hits: FxHashSet<Key>,
    should_trim: bool,
    fontdb: Option<Arc<usvg::fontdb::Database>>,
}

type ColorFilter = Option<[u8; 4]>;
type Key = (u64, u32, u32, ColorFilter);

/// Lumus: a picture in the atlas, how often it was shown, and when last.
#[derive(Debug)]
struct Kept {
    entry: atlas::Entry,
    shown: u32,
    last: u64,
}

/// Lumus: pictures shown this often stay in the atlas while they are off the screen, so coming
/// back to a page does not draw all of its pictures again. Moving drawings are new every frame.
const STEADY: u32 = 3;
/// Lumus: how many pixels such pictures may take, about one and a half layers of the atlas.
const SPARE: u64 = 6 << 20;

impl Cache {
    /// Load svg
    pub fn load(&mut self, handle: &svg::Handle) -> &Svg {
        if self.svgs.contains_key(&handle.id()) {
            return self.svgs.get(&handle.id()).unwrap();
        }

        let svg = parse(handle, &self.fonts());

        self.should_trim = true;

        let _ = self.svgs.insert(handle.id(), svg);
        self.svgs.get(&handle.id()).unwrap()
    }

    fn fonts(&mut self) -> Arc<usvg::fontdb::Database> {
        // Lumus: its SVGs hold no text, and reading every system font stalls the drawing thread.
        self.fontdb
            .get_or_insert_with(|| Arc::new(usvg::fontdb::Database::new()))
            .clone()
    }

    /// Lumus: draws the pictures of a frame that are not in the atlas on several threads. A page
    /// full of new ones took many frames when they were drawn one after the other.
    pub fn warm<'a>(
        &mut self,
        pictures: impl Iterator<Item = (&'a svg::Handle, Option<Color>, Size)>,
        scale: f32,
    ) {
        use std::sync::atomic::{AtomicUsize, Ordering};

        let mut new: Vec<(Key, &svg::Handle)> = vec![];
        for (handle, color, size) in pictures {
            let key = key(handle, color, size, scale);
            if !self.rasterized.contains_key(&key)
                && !new.iter().any(|(k, _)| *k == key)
            {
                new.push((key, handle));
            }
        }
        if new.len() < 2 {
            return;
        }
        let fonts = self.fonts();
        let (svgs, new, next) = (&self.svgs, &new, &AtomicUsize::new(0));
        let threads = std::thread::available_parallelism()
            .map_or(1, |n| n.get())
            .min(new.len())
            .min(8);
        let work = || {
            let mut done = vec![];
            while let Some((key, handle)) =
                new.get(next.fetch_add(1, Ordering::Relaxed))
            {
                let fresh = (!svgs.contains_key(&key.0))
                    .then(|| parse(handle, &fonts));
                let svg = fresh.as_ref().or_else(|| svgs.get(&key.0));
                let pixels = match svg {
                    Some(Svg::Loaded(tree)) => draw(tree, *key),
                    _ => None,
                };
                done.push((*key, fresh, pixels));
            }
            done
        };
        let done: Vec<_> = std::thread::scope(|scope| {
            let others: Vec<_> =
                (1..threads).map(|_| scope.spawn(work)).collect();
            let mut done = work();
            // What a thread could not do is drawn later, as it is needed.
            done.extend(
                others.into_iter().filter_map(|t| t.join().ok()).flatten(),
            );
            done
        });
        for (key, svg, pixels) in done {
            if let Some(svg) = svg {
                let _ = self.svgs.insert(key.0, svg);
            }
            if let Some(pixels) = pixels {
                let _ = self.ready.insert(key, pixels);
            }
        }
        self.should_trim = true;
    }

    /// Load svg and upload raster data
    pub fn upload(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        belt: &mut wgpu::util::StagingBelt,
        handle: &svg::Handle,
        color: Option<Color>,
        size: Size,
        scale: f32,
        atlas: &mut Atlas,
    ) -> Option<&atlas::Entry> {
        let key = key(handle, color, size, scale);
        let (id, width, height, _) = key;

        // TODO: Optimize!
        // We currently rerasterize the SVG when its size changes. This is slow
        // as heck. A GPU rasterizer like `pathfinder` may perform better.
        // It would be cool to be able to smooth resize the `svg` example.
        if let Some(kept) = self.rasterized.get_mut(&key) {
            kept.shown += 1;
            let _ = self.svg_hits.insert(id);
            let _ = self.rasterized_hits.insert(key);

            return self.rasterized.get(&key).map(|kept| &kept.entry);
        }

        let rgba = match self.ready.remove(&key) {
            Some(rgba) => rgba,
            None => match self.load(handle) {
                Svg::Loaded(tree) => draw(tree, key)?,
                Svg::NotFound => return None,
            },
        };

        let entry =
            atlas.upload(device, encoder, belt, width, height, &rgba)?;

        log::debug!("allocating {id} {width}x{height}");

        let _ = self.svg_hits.insert(id);
        let _ = self.rasterized_hits.insert(key);
        let _ = self.rasterized.insert(
            key,
            Kept {
                entry,
                shown: 1,
                last: self.clock,
            },
        );
        self.should_trim = true;

        self.rasterized.get(&key).map(|kept| &kept.entry)
    }

    /// Load svg and upload raster data
    pub fn trim(&mut self, atlas: &mut Atlas) {
        if !self.should_trim {
            return;
        }

        let svg_hits = &self.svg_hits;
        let rasterized_hits = &self.rasterized_hits;

        self.clock += 1;
        self.ready.clear();
        self.svgs.retain(|k, _| svg_hits.contains(k));
        let mut away = vec![];
        for (key, kept) in &mut self.rasterized {
            if rasterized_hits.contains(key) {
                kept.last = self.clock;
            } else {
                away.push((kept.shown < STEADY, kept.last, *key));
            }
        }
        for key in surplus(away) {
            if let Some(kept) = self.rasterized.remove(&key) {
                atlas.remove(&kept.entry);
            }
        }
        self.svg_hits.clear();
        self.rasterized_hits.clear();
        self.should_trim = false;
    }
}

fn key(
    handle: &svg::Handle,
    color: Option<Color>,
    size: Size,
    scale: f32,
) -> Key {
    (
        handle.id(),
        (scale * size.width).ceil() as u32,
        (scale * size.height).ceil() as u32,
        color.map(Color::into_rgba8),
    )
}

/// Which pictures off the screen to drop: those shown only briefly, then the ones away longest
/// until the rest fits. Each comes as (brief, last shown, key).
fn surplus(mut away: Vec<(bool, u64, Key)>) -> Vec<Key> {
    away.sort_by_key(|(brief, last, _)| (*brief, std::cmp::Reverse(*last)));
    let mut used = 0;
    away.into_iter()
        .filter(|(brief, _, (_, width, height, _))| {
            used += u64::from(*width) * u64::from(*height);
            *brief || used > SPARE
        })
        .map(|(_, _, key)| key)
        .collect()
}

fn parse(handle: &svg::Handle, fonts: &Arc<usvg::fontdb::Database>) -> Svg {
    let options = usvg::Options {
        fontdb: fonts.clone(),
        ..usvg::Options::default()
    };
    let tree = match handle.data() {
        svg::Data::Path(path) => fs::read_to_string(path)
            .ok()
            .and_then(|text| usvg::Tree::from_str(&text, &options).ok()),
        svg::Data::Bytes(bytes) => usvg::Tree::from_data(bytes, &options).ok(),
    };
    tree.map_or(Svg::NotFound, Svg::Loaded)
}

fn draw(
    tree: &usvg::Tree,
    (id, width, height, color): Key,
) -> Option<Vec<u8>> {
    if width == 0 || height == 0 {
        return None;
    }

    let mut img = tiny_skia::Pixmap::new(width, height)?;

    let tree_size = tree.size().to_int_size();

    let target_size = if width > height {
        tree_size.scale_to_width(width)
    } else {
        tree_size.scale_to_height(height)
    };

    let transform = if let Some(target_size) = target_size {
        let tree_size = tree_size.to_size();
        let target_size = target_size.to_size();

        tiny_skia::Transform::from_scale(
            target_size.width() / tree_size.width(),
            target_size.height() / tree_size.height(),
        )
    } else {
        tiny_skia::Transform::default()
    };

    // SVG rendering can panic on malformed or complex vectors.
    // We catch panics to prevent crashes and continue gracefully.
    let render = panic::catch_unwind(panic::AssertUnwindSafe(|| {
        resvg::render(tree, transform, &mut img.as_mut());
    }));

    if let Err(error) = render {
        log::warn!("SVG rendering for {id} panicked: {error:?}");
    }

    let mut rgba = img.take();

    if let Some(color) = color {
        rgba.chunks_exact_mut(4).for_each(|rgba| {
            if rgba[3] > 0 {
                rgba[0] = color[0];
                rgba[1] = color[1];
                rgba[2] = color[2];
            }
        });
    } else {
        // Lumus: the pipeline multiplies by the alpha itself. Doing it twice
        // turned the soft edges of coloured drawings grey.
        rgba.chunks_exact_mut(4).for_each(|rgba| {
            let alpha = u16::from(rgba[3]);
            if alpha > 0 && alpha < 255 {
                for c in &mut rgba[..3] {
                    *c = ((u16::from(*c) * 255 + alpha / 2) / alpha).min(255)
                        as u8;
                }
            }
        });
    }

    Some(rgba)
}

impl std::fmt::Debug for Svg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Svg::Loaded(_) => write!(f, "Svg::Loaded"),
            Svg::NotFound => write!(f, "Svg::NotFound"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_no_system_fonts() {
        assert!(Cache::default().fonts().is_empty());
    }

    #[test]
    fn keeps_what_was_steady_and_fits() {
        let big = |id| (id, 2048, 1536, None);
        let small = |id| (id, 10, 10, None);
        let away = vec![
            (false, 1, big(1)),
            (false, 3, big(2)),
            (false, 2, big(3)),
            (true, 9, small(4)),
        ];
        // Two big ones are all the room there is: the one away longest goes.
        assert_eq!(surplus(away), [big(1), small(4)]);
        assert!(surplus(vec![(false, 0, small(1))]).is_empty());
    }
}
