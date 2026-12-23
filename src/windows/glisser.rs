//! Glisser un fichier vers une autre application.

use super::{large, Res};
use crate::pixels::Pixels;
use std::path::PathBuf;
use windows::core::{Interface, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, POINT, SIZE};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::{CoCreateInstance, IDataObject, CLSCTX_INPROC_SERVER};
use windows::Win32::System::Ole::{DROPEFFECT_COPY, DROPEFFECT_NONE};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_SWAPBUTTON};

/// Bloque jusqu'au dépôt ; vrai si une application a pris le fichier.
pub fn glisse(h: HWND, f: &[PathBuf], image: Option<&Pixels>) -> bool {
    essaie(h, f, image).unwrap_or(false)
}

fn essaie(h: HWND, f: &[PathBuf], image: Option<&Pixels>) -> Res<bool> {
    let Some(c) = f.first() else { return Ok(false) };
    unsafe {
        let c = large(&c.to_string_lossy());
        let i: IShellItem = SHCreateItemFromParsingName(PCWSTR(c.as_ptr()), None)?;
        let d: IDataObject = i.BindToHandler(None, &BHID_DataObject)?;
        if let Some(p) = image {
            let _ = pose_image(&d, p);
        }
        // Déjà relâché, le fichier tomberait sur ce qui est là.
        let b = match GetSystemMetrics(SM_SWAPBUTTON) {
            0 => VK_LBUTTON,
            _ => VK_RBUTTON,
        };
        if GetAsyncKeyState(b.0 as i32) >= 0 {
            return Ok(false);
        }
        let e = SHDoDragDrop(Some(h), &d, None, DROPEFFECT_COPY)?;
        Ok(e != DROPEFFECT_NONE)
    }
}

fn pose_image(d: &IDataObject, p: &Pixels) -> Res<()> {
    unsafe {
        let (l, h) = (p.l as i32, p.h as i32);
        let i = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: l,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let b = CreateDIBSection(None, &i, DIB_RGB_COLORS, &mut bits, None, 0)?;
        std::ptr::copy_nonoverlapping(p.o.as_ptr(), bits as *mut u8, p.o.len());
        let a: IDragSourceHelper =
            CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER)?;
        if let Ok(a) = a.cast::<IDragSourceHelper2>() {
            let _ = a.SetFlags(1);
        }
        let s = SHDRAGIMAGE {
            sizeDragImage: SIZE { cx: l, cy: h },
            ptOffset: POINT { x: l / 2, y: h / 2 },
            hbmpDragImage: b,
            crColorKey: COLORREF(0xFFFF_FFFF),
        };
        let r = a.InitializeFromBitmap(&s, d);
        if r.is_err() {
            let _ = DeleteObject(b.into());
        }
        r
    }
}
