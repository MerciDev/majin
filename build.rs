fn main() {
    println!("cargo:rerun-if-changed=icono/majin.ico");
    winresource::WindowsResource::new()
        .set_icon("icono/majin.ico")
        .set("ProductName", "Majin")
        .set("FileDescription", "Majin")
        .compile()
        .expect("icono");
}
