#[path = "../../desktop/src/command/e5/verify.rs"]
mod verify;
fn main() {
    let gradle = "../app/build.gradle.kts";
    println!("cargo::rerun-if-changed={gradle}");
    let build = std::fs::read_to_string(gradle).unwrap();
    let version = build
        .lines()
        .find_map(|line| {
            line.trim()
                .strip_prefix("versionName = \"")?
                .strip_suffix('"')
        })
        .expect("Android versionName");
    // Shared HTTP clients use the package version in their User-Agent.
    println!("cargo::rustc-env=CARGO_PKG_VERSION={version}");
    verify::check("../../desktop/src/command/e5/data");
    // The shared desktop modules skip their calls into the desktop UI under this cfg.
    println!("cargo::rustc-check-cfg=cfg(lumus_mobile)");
    println!("cargo::rustc-cfg=lumus_mobile");
}
