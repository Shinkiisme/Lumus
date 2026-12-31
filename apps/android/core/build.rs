#[path = "../../desktop/src/command/e5/verify.rs"]
mod verify;
fn main() {
    verify::check("../../desktop/src/command/e5/data");
    // The shared desktop modules skip their calls into the desktop UI under this cfg.
    println!("cargo::rustc-check-cfg=cfg(lumus_mobile)");
    println!("cargo::rustc-cfg=lumus_mobile");
}
