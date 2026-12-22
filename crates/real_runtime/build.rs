//! Puts the gem icon and the program's name into the Windows program file,
//! for Explorer, the Start menu and the taskbar.

fn main() {
    println!("cargo:rerun-if-changed=../../installer/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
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
