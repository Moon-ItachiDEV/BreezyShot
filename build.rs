fn main() {
    println!("cargo:rerun-if-changed=ressources");
    #[cfg(windows)]
    windows();
}

#[cfg(windows)]
fn windows() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut r = winresource::WindowsResource::new();
    r.set_icon("ressources/breezyshot.ico")
        .set("ProductName", "BreezyShot")
        .set("FileDescription", "BreezyShot")
        .set("CompanyName", "Moon-ItachiDEV")
        .set("LegalCopyright", "Moon-ItachiDEV")
        .set("OriginalFilename", "breezyshot.exe")
        .set_language(0x040C)
        .set_manifest(include_str!("ressources/breezyshot.manifest"));
    r.compile().expect("ressources Windows");
    println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
}
