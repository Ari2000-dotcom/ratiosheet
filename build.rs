//! Puts the icon (assets/icon.ico, made by assets/icon.py) and the name into the exe.
fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut r = winresource::WindowsResource::new();
        // Number 1 is the one the window takes for itself.
        r.set_icon_with_id("assets/icon.ico", "1");
        r.set("ProductName", "Ratio").set("FileDescription", "Ratio");
        if let Err(e) = r.compile() {
            println!("cargo:warning=The icon could not be added: {e}");
        }
    }
}
