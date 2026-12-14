fn main() {
    println!("cargo:rerun-if-changed=assets/logo.ico");
    #[cfg(windows)]
    winresource::WindowsResource::new()
        .set("FileDescription", "CourseFlow")
        .set("ProductName", "CourseFlow")
        .set_icon("assets/logo.ico")
        .compile()
        .expect("Cannot embed CourseFlow icon");
}
