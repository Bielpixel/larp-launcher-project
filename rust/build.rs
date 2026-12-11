fn main() {
    println!("cargo:rerun-if-changed=assets/launcher.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("assets/launcher.ico")
            .set("ProductName", "Larp Launcher Project")
            .set("FileDescription", "Larp Launcher Project")
            .compile()
            .expect("Windows icon resource");
    }
}
