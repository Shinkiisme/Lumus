fn main() {
    println!("cargo:rerun-if-changed=assets/logo.ico");
    #[cfg(windows)]
    winresource::WindowsResource::new()
        .set("FileDescription", "Lumus")
        .set("ProductName", "Lumus")
        .set_icon("assets/logo.ico")
        .compile()
        .expect("Cannot embed Lumus icon");
}
