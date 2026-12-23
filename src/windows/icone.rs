//! Icône de la zone de notification.

use super::ICONE;
use windows::core::PCWSTR;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

fn donnees(h: HWND) -> NOTIFYICONDATAW {
    let mut d = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: h,
        uID: 1,
        ..Default::default()
    };
    d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
    d.uCallbackMessage = ICONE;
    for (d, s) in d.szTip.iter_mut().zip("BreezyShot".encode_utf16()) {
        *d = s;
    }
    unsafe {
        if let Ok(m) = GetModuleHandleW(None) {
            let (l, h) = (GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON));
            let i = LoadImageW(
                Some(m.into()),
                PCWSTR(std::ptr::without_provenance(1)),
                IMAGE_ICON,
                l,
                h,
                LR_DEFAULTCOLOR,
            );
            d.hIcon = i.map(|i| HICON(i.0)).unwrap_or_default();
        }
    }
    d
}

pub fn pose(h: HWND) -> bool {
    let mut d = donnees(h);
    unsafe {
        let ok =
            Shell_NotifyIconW(NIM_ADD, &d).as_bool() || Shell_NotifyIconW(NIM_MODIFY, &d).as_bool();
        d.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        let _ = Shell_NotifyIconW(NIM_SETVERSION, &d);
        if !d.hIcon.is_invalid() {
            let _ = DestroyIcon(d.hIcon);
        }
        ok
    }
}

pub fn retire(h: HWND) {
    let d = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: h,
        uID: 1,
        ..Default::default()
    };
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &d);
    }
}
