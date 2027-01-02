fn main() {
    // Set by the Android core, which compiles the shared modules without the desktop UI.
    println!("cargo::rustc-check-cfg=cfg(lumus_mobile)");
    println!("cargo:rerun-if-changed=assets/logo.ico");
    #[cfg(windows)]
    winresource::WindowsResource::new()
        .set("FileDescription", "Lumus")
        .set("ProductName", "Lumus")
        .set_icon("assets/logo.ico")
        .compile()
        .expect("Cannot embed Lumus icon");
}
