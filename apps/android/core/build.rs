fn main() {
    // The shared desktop modules skip their calls into the desktop UI under this cfg.
    println!("cargo::rustc-check-cfg=cfg(lumus_mobile)");
    println!("cargo::rustc-cfg=lumus_mobile");
}
