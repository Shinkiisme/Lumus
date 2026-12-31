TinyASR, speech recognition for one device, by dkaraush and Telegram. Apache License 2.0 (LICENSE).

- Source: https://github.com/dkaraush/tinyasr at commit c2e03f26442ab2e4b9e14c3919a85eede2f86d84, `src/` unchanged; `Cargo.toml` only gains the `[lints.rust]` part.
- Copied here because the repository carries over a gigabyte of models and the 0.1.0 release on crates.io predates the change from GPL-3.0 to Apache-2.0 (commit ded454f, 2026-12-29).
- To update, replace `src/`, `LICENSE` and `Cargo.toml` from a newer commit and change the commit above. The model files and their hashes are in `apps/desktop/src/voice.rs`.
