//! Le son de la capture.

use windows::core::{s, w, BOOL, PCWSTR};
use windows::Win32::Foundation::HMODULE;
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32,
};

static GOUTTE: &[u8] = include_bytes!("../../ressources/goutte.wav");

type Joue = unsafe extern "system" fn(PCWSTR, HMODULE, u32) -> BOOL;
const MEMOIRE_ASYNC_SANS_REPLI: u32 = 0x4 | 0x1 | 0x2;

pub fn goutte() {
    std::thread::spawn(|| {
        static J: std::sync::OnceLock<Option<Joue>> = std::sync::OnceLock::new();
        // Chargée au premier besoin, et seulement depuis le dossier de Windows.
        let j = J.get_or_init(|| unsafe {
            let m = LoadLibraryExW(w!("winmm.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            GetProcAddress(m, s!("PlaySoundW")).map(|f| std::mem::transmute::<_, Joue>(f))
        });
        if let Some(j) = j {
            unsafe {
                let _ = j(
                    PCWSTR(GOUTTE.as_ptr().cast()),
                    HMODULE::default(),
                    MEMOIRE_ASYNC_SANS_REPLI,
                );
            }
        }
    });
}
