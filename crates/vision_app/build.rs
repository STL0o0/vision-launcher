//! What Windows shows of `vision.exe`: its icon, its name and its version.
fn main() {
    println!("cargo:rerun-if-changed=assets/vision.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut about = winresource::WindowsResource::new();
    about
        .set_icon("assets/vision.ico")
        .set("CompanyName", "Vision")
        .set("ProductName", "Vision")
        .set("FileDescription", "Vision Launcher")
        .set("OriginalFilename", "vision.exe")
        .set("InternalName", "vision")
        .set("LegalCopyright", "GPL-3.0. Source: github.com/STL0o0/vision-launcher");
    about.compile().expect("the icon and version of vision.exe");
}
