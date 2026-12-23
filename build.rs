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
    // Les éditions N de Windows n'ont pas ces deux-là : elles ne se chargent qu'au premier film.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        for d in ["mfplat.dll", "mfreadwrite.dll"] {
            println!("cargo:rustc-link-arg-bins=/DELAYLOAD:{d}");
        }
        println!("cargo:rustc-link-arg-bins=delayimp.lib");
    }
}
