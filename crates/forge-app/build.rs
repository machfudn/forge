fn main() {
    #[cfg(windows)]
    {
        if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
            let icon = "../../packaging/icons/icon.ico";
            println!("cargo:rerun-if-changed={icon}");
            let mut res = winresource::WindowsResource::new();
            res.set_icon(icon);
            res.set("ProductName", "Forge Desktop");
            res.set("FileDescription", "Forge Desktop");
            res.compile().expect("failed to compile Windows resources");
        }
    }
}
