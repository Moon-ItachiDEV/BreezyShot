#![windows_subsystem = "windows"]

fn main() {
    #[cfg(windows)]
    breezyshot::windows::lance();
    #[cfg(not(windows))]
    eprintln!("BreezyShot tourne sous Windows.");
}
