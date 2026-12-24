//! Puts the gem icon and the program's name into the Windows program file,
//! for Explorer, the Start menu and the taskbar.

fn main() {
    println!("cargo:rerun-if-changed=../../installer/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    // Drivers translate shaders on the thread that asks for them, and large ones
    // need more than the 1 MB that programs on Windows usually have.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/STACK:16777216");
    }
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon("../../installer/icon.ico")
        .set("ProductName", "A Real Engine")
        .set("FileDescription", "A Real Engine player")
        .set("LegalCopyright", "MIT license");
    if let Err(error) = resource.compile() {
        // The program works without its icon, for example where no resource
        // compiler is installed.
        println!("cargo:warning=no icon in the program file: {error}");
    }
}
