fn main() {
    println!("cargo:rerun-if-changed=assets/musico.ico");
    #[cfg(windows)]
    {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("assets/musico.ico").set("ProductName", "Musi-Co").set("FileDescription", "Musi-Co");
        r.compile().expect("the icon could not be added");
    }
}
