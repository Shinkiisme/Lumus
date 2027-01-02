Crates built from here instead of crates.io. Each keeps its own licence.

- `tinyasr`: see its README.
- `softbuffer` 0.4.8 (MIT or Apache-2.0): one change in `src/backends/wayland/buffer.rs`, buffers keep their alpha so the week widget can have round corners while it is drawn on the CPU.
- `iced_wgpu` 0.14.0 (MIT): coloured SVGs are no longer multiplied by their alpha twice, which drew grey corners on the course cards. The SVGs of a new page are drawn on several threads, and those shown for a while stay in the atlas, so changing pages does not stall. In `src/image/vector.rs`, called from `src/image/cache.rs` and `src/lib.rs`. Its test: `cargo test -p iced_wgpu --lib`.
- `iced_tiny_skia` 0.14.1 (MIT): SVGs are read without loading the system fonts, as Lumus has no text in them; the same change is in `iced_wgpu`. In `src/vector.rs`.
- `winit` 0.30.13 (Apache-2.0): on macOS the Space, comma or full stop that ends a word typed with the Vietnamese input methods is no longer lost. In `src/platform_impl/macos/view.rs`. Seen on macOS 26 with Apple's Telex, Simple Telex and VNI.

They only lost their benches, lock files and dev-dependencies. The changed lines are marked `Lumus:`. To update, copy the new version from crates.io and repeat the changes, or drop the copy once the project has fixed it.
