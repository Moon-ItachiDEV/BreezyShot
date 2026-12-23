//! Figer les écrans. L'image reste sur la carte graphique et se montre aussitôt ; ses pixels
//! descendent en mémoire juste après, sur un autre fil. Quand la carte ne peut pas répondre
//! (écran tourné, HDR, autre carte), Windows recopie l'écran à l'ancienne.

use super::gpu::Gpu;
use super::{interne, Interne, Res};
use crate::app::{Cible, Ecran, Ev, Gele};
use crate::dessin::Texture;
use crate::geo::{rect_px, RectPx};
use crate::pixels::{en_parallele, nouveau_numero, Pixels};
use std::sync::Arc;
use std::time::Instant;
use windows::core::{s, w, Interface, BOOL};
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::*;

/// Texture d'un écran figé, partagée entre les fils.
pub struct Ecran3d(pub ID3D11Texture2D);
// L'appareil est protégé pour plusieurs fils ; une texture n'a pas d'état propre à un fil.
unsafe impl Send for Ecran3d {}
unsafe impl Sync for Ecran3d {}

// ---------------------------------------------------------------- écrans

pub fn ecrans() -> Vec<Ecran> {
    unsafe extern "system" fn un(m: HMONITOR, _: HDC, _: *mut RECT, d: LPARAM) -> BOOL {
        let v = unsafe { &mut *(d.0 as *mut Vec<(bool, Ecran)>) };
        let mut i = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        unsafe {
            if GetMonitorInfoW(m, &mut i).as_bool() {
                let (mut x, mut y) = (96, 96);
                let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
                let e = Ecran {
                    num: 0,
                    r: de_rect(&i.rcMonitor),
                    travail: de_rect(&i.rcWork),
                    k: x as f32 / 96.0,
                };
                v.push((i.dwFlags & 1 != 0, e));
            }
        }
        true.into()
    }
    let mut v: Vec<(bool, Ecran)> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(un), LPARAM(&mut v as *mut _ as isize));
    }
    v.sort_by_key(|e| (!e.0, e.1.r.x, e.1.r.y));
    v.into_iter()
        .enumerate()
        .map(|(n, (_, e))| Ecran { num: n as u8, ..e })
        .collect()
}

pub fn de_rect(r: &RECT) -> RectPx {
    rect_px(r.left, r.top, r.right - r.left, r.bottom - r.top)
}

pub fn pointeur() -> (i32, i32) {
    let mut p = Default::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    (p.x, p.y)
}

pub fn pointeur_du_message() -> (i32, i32) {
    let p = unsafe { GetMessagePos() };
    (p as i16 as i32, (p >> 16) as i16 as i32)
}

// ---------------------------------------------------------------- fenêtres des autres

fn attribut<T: Default>(h: HWND, a: DWMWINDOWATTRIBUTE) -> Option<T> {
    let mut v = T::default();
    unsafe { DwmGetWindowAttribute(h, a, (&mut v as *mut T).cast(), size_of::<T>() as u32) }
        .ok()
        .map(|()| v)
}

pub fn cadre_reel(h: HWND) -> Option<RectPx> {
    let r = attribut::<RECT>(h, DWMWA_EXTENDED_FRAME_BOUNDS).or_else(|| {
        let mut r = RECT::default();
        unsafe { GetWindowRect(h, &mut r) }.ok().map(|()| r)
    })?;
    Some(de_rect(&r)).filter(|r| !r.vide())
}

pub fn classe(h: HWND) -> String {
    let mut t = [0u16; 128];
    let n = unsafe { GetClassNameW(h, &mut t) };
    String::from_utf16_lossy(&t[..n.max(0) as usize])
}

/// Rayon des coins, en pixels logiques : Windows 11 ne le dit pas, on le déduit.
fn rayon(h: HWND, style: u32) -> f32 {
    if super::version() < 22000 {
        return 0.0;
    }
    type Ancree = unsafe extern "system" fn(HWND) -> BOOL;
    static ANCREE: std::sync::OnceLock<Option<Ancree>> = std::sync::OnceLock::new();
    let ancree = ANCREE.get_or_init(|| unsafe {
        let m = GetModuleHandleW(w!("user32.dll")).ok()?;
        GetProcAddress(m, s!("IsWindowArranged")).map(|f| std::mem::transmute::<_, Ancree>(f))
    });
    if unsafe { IsZoomed(h) }.as_bool() || ancree.is_some_and(|f| unsafe { f(h) }.as_bool()) {
        return 0.0;
    }
    match attribut::<i32>(h, DWMWA_WINDOW_CORNER_PREFERENCE) {
        Some(1) => 0.0,
        Some(2) => 8.0,
        Some(3) => 4.0,
        _ if style & WS_CAPTION.0 == WS_CAPTION.0 || style & WS_THICKFRAME.0 != 0 => 8.0,
        _ => 0.0,
    }
}

/// Fenêtres visibles des autres applications, de la plus haute à la plus basse :
/// (fenêtre, cadre en pixels du bureau, rayon logique).
pub fn fenetres() -> Vec<(isize, RectPx, f32)> {
    unsafe extern "system" fn une(h: HWND, d: LPARAM) -> BOOL {
        let v = unsafe { &mut *(d.0 as *mut Vec<(isize, RectPx, f32)>) };
        if let Some(f) = decrit(h) {
            v.push(f);
        }
        true.into()
    }
    fn decrit(h: HWND) -> Option<(isize, RectPx, f32)> {
        unsafe {
            if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() {
                return None;
            }
            let mut p = 0;
            GetWindowThreadProcessId(h, Some(&mut p));
            let style = GetWindowLongW(h, GWL_STYLE) as u32;
            // De nos fenêtres, seules les ordinaires (éditeur, réglages) se capturent.
            if p == std::process::id() && style & WS_CAPTION.0 != WS_CAPTION.0 {
                return None;
            }
            let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
            let traversee = WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0;
            if ex & traversee == traversee
                || attribut::<u32>(h, DWMWA_CLOAKED).is_some_and(|c| c != 0)
            {
                return None;
            }
            if matches!(classe(h).as_str(), "Progman" | "WorkerW") {
                return None;
            }
            Some((h.0 as isize, cadre_reel(h)?, rayon(h, style)))
        }
    }
    let mut v = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(une), LPARAM(&mut v as *mut _ as isize));
    }
    v
}

fn cibles(e: &Ecran, f: &[(isize, RectPx, f32)]) -> Vec<Cible> {
    f.iter()
        .filter(|x| !x.1.inter(&e.r).vide())
        .map(|x| Cible {
            hwnd: x.0,
            r: x.1.decale(-e.r.x, -e.r.y),
            rayon: x.2 * e.k,
        })
        .collect()
}

// ---------------------------------------------------------------- image d'un écran

/// La sortie de la carte qui affiche cet écran, si elle peut le rendre tel quel.
pub fn sortie(g: &Gpu, r: &RectPx) -> Option<IDXGIOutput1> {
    for i in 0.. {
        let s = unsafe { g.adaptateur.EnumOutputs(i) }.ok()?;
        let d = unsafe { s.GetDesc() }.ok()?;
        if de_rect(&d.DesktopCoordinates) != *r {
            continue;
        }
        return telle_quelle(&s);
    }
    None
}

/// Un écran tourné ou HDR n'arrive pas tel qu'on le voit : Windows s'en charge alors.
pub fn telle_quelle(s: &IDXGIOutput) -> Option<IDXGIOutput1> {
    let d = unsafe { s.GetDesc() }.ok()?;
    if d.Rotation != DXGI_MODE_ROTATION_IDENTITY && d.Rotation != DXGI_MODE_ROTATION_UNSPECIFIED {
        return None;
    }
    if let Ok(s6) = s.cast::<IDXGIOutput6>() {
        let d = unsafe { s6.GetDesc1() }.ok()?;
        if d.ColorSpace == DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020 {
            return None;
        }
    }
    s.cast().ok()
}

/// Une copie à nous de ce que l'écran montre à cet instant.
fn par_la_carte(g: &Gpu, r: &RectPx) -> Res<ID3D11Texture2D> {
    let echec = windows::core::Error::empty;
    let s = sortie(g, r).ok_or_else(echec)?;
    unsafe {
        let d = s.DuplicateOutput(&g.d3d)?;
        let mut essais = 0;
        loop {
            let mut i = DXGI_OUTDUPL_FRAME_INFO::default();
            let mut res = None;
            d.AcquireNextFrame(120, &mut i, &mut res)?;
            // La première image peut n'annoncer que le pointeur : l'écran vient après.
            essais += 1;
            if i.LastPresentTime == 0 && i.AccumulatedFrames == 0 && essais < 4 {
                d.ReleaseFrame()?;
                continue;
            }
            let t: ID3D11Texture2D = res.ok_or_else(echec)?.cast()?;
            let copie = texture(g, r.l as u32, r.h as u32, None, D3D11_USAGE_DEFAULT)?;
            g.ctx.CopyResource(&copie, &t);
            let _ = d.ReleaseFrame();
            return Ok(copie);
        }
    }
}

pub fn texture(
    g: &Gpu,
    l: u32,
    h: u32,
    donnees: Option<&Pixels>,
    usage: D3D11_USAGE,
) -> Res<ID3D11Texture2D> {
    let lecture = usage == D3D11_USAGE_STAGING;
    let d = D3D11_TEXTURE2D_DESC {
        Width: l,
        Height: h,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Usage: usage,
        BindFlags: if lecture {
            0
        } else {
            D3D11_BIND_SHADER_RESOURCE.0 as u32
        },
        CPUAccessFlags: if lecture {
            D3D11_CPU_ACCESS_READ.0 as u32
        } else {
            0
        },
        MiscFlags: 0,
    };
    let init = donnees.map(|p| D3D11_SUBRESOURCE_DATA {
        pSysMem: p.o.as_ptr().cast(),
        SysMemPitch: p.pas() as u32,
        SysMemSlicePitch: 0,
    });
    let mut t = None;
    unsafe {
        g.d3d
            .CreateTexture2D(&d, init.as_ref().map(|i| i as *const _), Some(&mut t))?
    };
    t.ok_or_else(windows::core::Error::empty)
}

/// Descend une texture en mémoire, rendue opaque.
pub fn lit(g: &Gpu, t: &ID3D11Texture2D, l: u32, h: u32) -> Res<Pixels> {
    unsafe {
        let s = texture(g, l, h, None, D3D11_USAGE_STAGING)?;
        g.ctx.CopyResource(&s, t);
        let mut m = D3D11_MAPPED_SUBRESOURCE::default();
        g.ctx.Map(&s, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
        let mut p = Pixels::new(l, h);
        recopie(m.pData as *const u8, m.RowPitch as usize, &mut p);
        g.ctx.Unmap(&s, 0);
        Ok(p)
    }
}

/// Les lignes d'une texture projetée, espacées de `ecart` octets, rendues opaques.
pub fn recopie(src: *const u8, ecart: usize, p: &mut Pixels) {
    let pas = p.pas();
    let src = src as usize;
    en_parallele(&mut p.o, pas, |y0, o| {
        for (n, d) in o.chunks_exact_mut(pas).enumerate() {
            // Chaque ligne de la texture fait au moins `pas` octets.
            let s =
                unsafe { std::slice::from_raw_parts((src + (y0 + n) * ecart) as *const u8, pas) };
            opaque(s, d);
        }
    });
}

fn opaque(s: &[u8], d: &mut [u8]) {
    for (a, b) in s.chunks_exact(4).zip(d.chunks_exact_mut(4)) {
        let v = u32::from_ne_bytes([a[0], a[1], a[2], a[3]]) | 0xFF00_0000;
        b.copy_from_slice(&v.to_ne_bytes());
    }
}

/// Recopie par Windows : lente mais toujours possible.
pub fn par_windows(r: &RectPx) -> Option<Pixels> {
    unsafe {
        let ecran = GetDC(None);
        let dc = CreateCompatibleDC(Some(ecran));
        let mut bits = std::ptr::null_mut();
        let i = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: r.l,
                biHeight: -r.h,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let b = CreateDIBSection(Some(dc), &i, DIB_RGB_COLORS, &mut bits, None, 0);
        let mut p = None;
        if let Ok(b) = b {
            let avant = SelectObject(dc, b.into());
            let ok = BitBlt(
                dc,
                0,
                0,
                r.l,
                r.h,
                Some(ecran),
                r.x,
                r.y,
                ROP_CODE(SRCCOPY.0 | CAPTUREBLT.0),
            )
            .is_ok();
            let _ = GdiFlush();
            if ok && !bits.is_null() {
                let mut q = Pixels::new(r.l as u32, r.h as u32);
                let n = q.o.len();
                opaque(std::slice::from_raw_parts(bits as *const u8, n), &mut q.o);
                p = Some(q);
            }
            SelectObject(dc, avant);
            let _ = DeleteObject(b.into());
        }
        let _ = DeleteDC(dc);
        ReleaseDC(None, ecran);
        p
    }
}

/// Le pointeur de la souris, dessiné à sa place sur une image de l'écran.
pub fn dessine_pointeur(p: &mut Pixels, r: &RectPx) {
    unsafe {
        let mut c = CURSORINFO {
            cbSize: size_of::<CURSORINFO>() as u32,
            ..Default::default()
        };
        if GetCursorInfo(&mut c).is_err()
            || c.flags != CURSOR_SHOWING
            || !r.contient(c.ptScreenPos.x, c.ptScreenPos.y)
        {
            return;
        }
        if let Some((img, dx, dy)) = image_pointeur(c.hCursor) {
            p.pose(&img, c.ptScreenPos.x - r.x - dx, c.ptScreenPos.y - r.y - dy);
        }
    }
}

/// Image d'un pointeur et son point actif. Dessiné sur noir puis sur blanc : la différence
/// donne sa transparence, quel que soit son format.
pub fn image_pointeur(h: HCURSOR) -> Option<(Pixels, i32, i32)> {
    unsafe {
        let mut i = ICONINFO::default();
        GetIconInfo(h.into(), &mut i).ok()?;
        let (dx, dy) = (i.xHotspot as i32, i.yHotspot as i32);
        let mut b = BITMAP::default();
        let source = if i.hbmColor.is_invalid() {
            i.hbmMask
        } else {
            i.hbmColor
        };
        GetObjectW(
            source.into(),
            size_of::<BITMAP>() as i32,
            Some((&mut b as *mut BITMAP).cast()),
        );
        let l = b.bmWidth.clamp(1, 256);
        let hh = (if i.hbmColor.is_invalid() {
            b.bmHeight / 2
        } else {
            b.bmHeight
        })
        .clamp(1, 256);
        let _ = DeleteObject(i.hbmMask.into());
        if !i.hbmColor.is_invalid() {
            let _ = DeleteObject(i.hbmColor.into());
        }
        let n = (l * hh * 4) as usize;
        let ecran = GetDC(None);
        let dc = CreateCompatibleDC(Some(ecran));
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: l,
                biHeight: -hh,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut vues = Vec::new();
        for fond in [0u8, 255] {
            let mut bits = std::ptr::null_mut();
            let Ok(bm) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0)
            else {
                break;
            };
            std::slice::from_raw_parts_mut(bits as *mut u8, n).fill(fond);
            let avant = SelectObject(dc, bm.into());
            let _ = DrawIconEx(dc, 0, 0, h.into(), l, hh, 0, None, DI_NORMAL);
            let _ = GdiFlush();
            vues.push(std::slice::from_raw_parts(bits as *const u8, n).to_vec());
            SelectObject(dc, avant);
            let _ = DeleteObject(bm.into());
        }
        let _ = DeleteDC(dc);
        ReleaseDC(None, ecran);
        let [noir, blanc] = <[Vec<u8>; 2]>::try_from(vues).ok()?;
        let mut p = Pixels::new(l as u32, hh as u32);
        let mut inverse = false;
        for ((n, b), d) in noir
            .chunks_exact(4)
            .zip(blanc.chunks_exact(4))
            .zip(p.o.chunks_exact_mut(4))
        {
            // Clair sur noir, sombre sur blanc : ce pixel inverse l'écran (la barre de texte).
            if n[0] > b[0] {
                d.copy_from_slice(&[0, 0, 0, 255]);
                inverse = true;
                continue;
            }
            let ecart = (0..3).map(|c| b[c].saturating_sub(n[c])).max().unwrap_or(0);
            let a = 255 - ecart;
            for c in 0..3 {
                d[c] = n[c].min(a);
            }
            d[3] = a;
        }
        if inverse {
            // Un liseré blanc : il se voit aussi sur un fond sombre.
            let q = p.clone();
            let plein = |x: i32, y: i32| {
                (0..l).contains(&x)
                    && (0..hh).contains(&y)
                    && q.o[((y * l + x) * 4 + 3) as usize] > 0
            };
            for y in 0..hh {
                for x in 0..l {
                    let pres =
                        plein(x - 1, y) || plein(x + 1, y) || plein(x, y - 1) || plein(x, y + 1);
                    if !plein(x, y) && pres {
                        p.o[((y * l + x) * 4) as usize..][..4].fill(255);
                    }
                }
            }
        }
        Some((p, dx, dy))
    }
}

// ---------------------------------------------------------------- le geste entier

pub struct Demande {
    pub jeton: u32,
    pub ecrans: Vec<Ecran>,
    pub pointeur: bool,
    /// Cacher les icônes du bureau le temps de l'image.
    pub icones: bool,
    pub recue: Instant,
}

/// Fige chaque écran sur son propre fil. L'image part dès qu'elle est sur la carte, ses
/// pixels suivent.
pub fn fige(g: &Gpu, d: Demande) {
    if !d.icones {
        drop(ecran_par_ecran(g, d));
        return;
    }
    let g = g.clone();
    std::thread::spawn(move || {
        let caches = super::systeme::sans_icones();
        for f in ecran_par_ecran(&g, d) {
            let _ = f.join();
        }
        drop(caches);
    });
}

fn ecran_par_ecran(g: &Gpu, d: Demande) -> Vec<std::thread::JoinHandle<()>> {
    let f = Arc::new(fenetres());
    let n = d.ecrans.len();
    let mut fils = Vec::new();
    let rates = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    for e in d.ecrans {
        let rates = rates.clone();
        let (g, f) = (g.clone(), f.clone());
        let (jeton, avec, recue) = (d.jeton, d.pointeur, d.recue);
        fils.push(std::thread::spawn(move || {
            let ok = un(&g, jeton, e, cibles(&e, &f), avec, recue);
            if !ok && rates.fetch_add(1, std::sync::atomic::Ordering::AcqRel) + 1 == n {
                interne(Interne::Ev(Ev::GelRate(jeton)));
            }
        }));
    }
    fils
}

fn un(g: &Gpu, jeton: u32, e: Ecran, cibles: Vec<Cible>, pointeur: bool, recue: Instant) -> bool {
    let (l, h) = (e.r.l as u32, e.r.h as u32);
    let note = |m: &str| {
        crate::journal::note(&format!(
            "gel ecran {} {l}x{h} {m} {} ms",
            e.num,
            recue.elapsed().as_millis()
        ))
    };
    match par_la_carte(g, &e.r) {
        Ok(t) if !pointeur => {
            let img = Arc::new(Texture {
                id: nouveau_numero(),
                l,
                h,
                objet: Box::new(Ecran3d(t.clone())),
            })
            .into();
            interne(Interne::Ev(Ev::Gele(
                jeton,
                Gele {
                    ecran: e,
                    img,
                    pixels: None,
                    cibles: cibles.clone(),
                },
            )));
            note("carte");
            match lit(g, &t, l, h) {
                Ok(p) => {
                    let vide = p.o.chunks_exact(4 * 97).all(|c| c[0] | c[1] | c[2] == 0);
                    if !vide {
                        interne(Interne::Ev(Ev::Pixels(jeton, e.num, p.partage())));
                        note("pixels");
                        return true;
                    }
                    note("image noire");
                }
                Err(e) => note(&format!("lecture impossible {:08x}", e.code().0)),
            }
        }
        Ok(t) => {
            if let Ok(mut p) = lit(g, &t, l, h) {
                dessine_pointeur(&mut p, &e.r);
                let p = p.partage();
                interne(Interne::Ev(Ev::Gele(
                    jeton,
                    Gele {
                        ecran: e,
                        img: (&p).into(),
                        pixels: Some(p),
                        cibles,
                    },
                )));
                note("carte et pointeur");
                return true;
            }
        }
        Err(x) => note(&format!("carte impossible {:08x}", x.code().0)),
    }
    let Some(mut p) = par_windows(&e.r) else {
        note("echec");
        return false;
    };
    if pointeur {
        dessine_pointeur(&mut p, &e.r);
    }
    let p = p.partage();
    interne(Interne::Ev(Ev::Gele(
        jeton,
        Gele {
            ecran: e,
            img: (&p).into(),
            pixels: Some(p),
            cibles,
        },
    )));
    note("windows");
    true
}
