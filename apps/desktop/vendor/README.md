Crates built from here instead of crates.io. Each keeps its own licence.

- `tinyasr`: see its README.
- `softbuffer` 0.4.8 (MIT or Apache-2.0): one change in `src/backends/wayland/buffer.rs`, buffers keep their alpha so the week widget can have round corners while it is drawn on the CPU.
- `iced_wgpu` 0.14.0 (MIT): one change in `src/image/vector.rs`, coloured SVGs are no longer multiplied by their alpha twice, which drew grey corners on the course cards.

Both only lost their benches, lock files and dev-dependencies. The changed lines are marked `Lumus:`. To update, copy the new version from crates.io and repeat the change, or drop the copy once the project has fixed it.
