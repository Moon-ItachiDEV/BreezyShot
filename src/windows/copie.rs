//! Presse-papiers. Tout est préparé sur un autre fil ; la pose elle-même est instantanée.

use super::Res;
use crate::app::Contenu;
use crate::modele::formats;
use std::path::PathBuf;
use windows::core::w;
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;

const TEXTE: u32 = 13;
const DIB: u32 = 8;
const DIBV5: u32 = 17;
const FICHIERS: u32 = 15;

pub struct Prete(Vec<(u32, Vec<u8>)>);

fn format(nom: windows::core::PCWSTR) -> u32 {
    unsafe { RegisterClipboardFormatW(nom) }
}

pub fn prepare(c: &Contenu) -> Result<Prete, String> {
    let mut v = Vec::new();
    match c {
        Contenu::Image(s) => {
            let p = s.pixels().ok_or("L'image n'a pas pu être relue.")?;
            v.push((format(w!("PNG")), s.png().to_vec()));
            if !p.opaque() {
                v.push((DIBV5, formats::dibv5(&p)));
            }
            v.push((DIB, formats::dib(&p)));
        }
        Contenu::Texte(t) | Contenu::Secret(t) => {
            if matches!(c, Contenu::Secret(_)) {
                let non = || 0u32.to_le_bytes().to_vec();
                v.push((
                    format(w!("ExcludeClipboardContentFromMonitorProcessing")),
                    non(),
                ));
                v.push((format(w!("CanIncludeInClipboardHistory")), non()));
                v.push((format(w!("CanUploadToCloudClipboard")), non()));
            }
            let t = t.replace("\r\n", "\n").replace('\n', "\r\n");
            v.push((
                TEXTE,
                t.encode_utf16()
                    .chain([0])
                    .flat_map(u16::to_le_bytes)
                    .collect(),
            ));
        }
        Contenu::Fichiers(f) => {
            v.push((FICHIERS, depot(f)));
            v.push((
                format(w!("Preferred DropEffect")),
                1u32.to_le_bytes().to_vec(),
            ));
        }
    }
    Ok(Prete(v))
}

/// Liste de fichiers au format DROPFILES.
fn depot(f: &[PathBuf]) -> Vec<u8> {
    use std::os::windows::ffi::OsStrExt;
    let mut o = Vec::new();
    for n in [20u32, 0, 0, 0, 1] {
        o.extend(n.to_le_bytes());
    }
    for c in f {
        for u in c.as_os_str().encode_wide().chain([0]) {
            o.extend(u.to_le_bytes());
        }
    }
    o.extend([0, 0]);
    o
}

fn bloc(o: &[u8]) -> Res<HGLOBAL> {
    unsafe {
        let h = GlobalAlloc(GMEM_MOVEABLE, o.len().max(1))?;
        let p = GlobalLock(h);
        if p.is_null() {
            let _ = GlobalFree(Some(h));
            return Err(windows::core::Error::from_thread());
        }
        std::ptr::copy_nonoverlapping(o.as_ptr(), p as *mut u8, o.len());
        let _ = GlobalUnlock(h);
        Ok(h)
    }
}

/// Faux si une autre application tient le presse-papiers : on réessaie plus tard.
pub fn pose(h: HWND, p: &Prete) -> Result<bool, String> {
    unsafe {
        if OpenClipboard(Some(h)).is_err() {
            return Ok(false);
        }
        let r = (|| -> Res<()> {
            EmptyClipboard()?;
            for (f, o) in &p.0 {
                let b = bloc(o)?;
                if let Err(e) = SetClipboardData(*f, Some(HANDLE(b.0))) {
                    let _ = GlobalFree(Some(b));
                    return Err(e);
                }
            }
            Ok(())
        })();
        let _ = CloseClipboard();
        r.map(|()| true)
            .map_err(|_| "Windows a refusé la copie.".to_string())
    }
}

pub fn texte(h: HWND) -> Option<String> {
    unsafe {
        if IsClipboardFormatAvailable(TEXTE).is_err() || OpenClipboard(Some(h)).is_err() {
            return None;
        }
        let t = GetClipboardData(TEXTE).ok().and_then(|d| {
            let g = HGLOBAL(d.0);
            let p = GlobalLock(g) as *const u16;
            if p.is_null() {
                return None;
            }
            let max = GlobalSize(g) / 2;
            let s = std::slice::from_raw_parts(p, max);
            let n = s.iter().position(|c| *c == 0).unwrap_or(max).min(200_000);
            let t = String::from_utf16_lossy(&s[..n]);
            let _ = GlobalUnlock(g);
            Some(t)
        });
        let _ = CloseClipboard();
        t
    }
}
