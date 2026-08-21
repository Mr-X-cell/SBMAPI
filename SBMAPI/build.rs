fn main() {
    if cfg!(target_os = "windows") {
        let mut res = winres::WindowsResource::new();
        res.set_icon("icon.ico");
        res.set("ProductName", "Slayblades Mod Loader");
        res.set("FileDescription", "Setup & Patcher for SBMAPI");
        res.set("LegalCopyright", "Copyright © 2026");

        if let Err(e) = res.compile() {
            eprintln!("Error compiling Windows resources: {}", e);
        }
    }
}