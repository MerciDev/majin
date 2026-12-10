fn main() {
    println!("cargo:rerun-if-changed=icono/majin.ico");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("icono/majin.ico")
            .set("ProductName", "Majin")
            .set("FileDescription", "Majin")
            .compile()
            .expect("icono");
    }
}
