//! Les fenêtres : création, messages de Windows traduits en événements. La procédure ne
//! décide de rien, elle range ce qui arrive ; `hote` le traite quand il est libre.

use super::gpu::{Gpu, Surface};
use super::{clavier, essai, hote, large, Res};
use crate::app::{Fen, Genre, Pose};
use crate::geo::{pt, Pt, Rect, RectPx};
use crate::ui::{Curseur, Frappe};
use std::cell::RefCell;
use std::collections::HashMap;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::{
    CombineRgn, CreateRectRgn, DeleteObject, SetWindowRgn, HBRUSH, RGN_OR,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::AdjustWindowRectExForDpi;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Ce que Windows dit d'une fenêtre.
pub enum Arrivee {
    Souris {
        en: Option<Pt>,
        appui: bool,
        relache: bool,
        double: bool,
        droit: bool,
    },
    /// Le bouton du milieu, enfoncé ou relâché.
    Milieu(Pt, bool),
    Molette(Pt),
    Frappe(Frappe),
    Saisie(String),
    Focus(bool),
    Place(RectPx, f32),
    Ferme,
    Redessine,
}

thread_local! {
    static FENS: RefCell<HashMap<isize, (Fen, bool)>> = RefCell::default();
    static HAUT: RefCell<Option<u16>> = const { RefCell::new(None) };
}

pub fn de_hwnd(h: HWND) -> Option<(Fen, bool)> {
    FENS.with(|f| f.borrow().get(&(h.0 as isize)).copied())
}

pub struct Fenetre {
    pub hwnd: HWND,
    /// Fenêtre invisible qui prend la souris là où il y a quelque chose, et seulement là.
    aide: Option<HWND>,
    pub pose: Pose,
    pub surface: Surface,
    pub visible: bool,
    pub anime: bool,
    pub reveil: Option<f64>,
    pub souris: Option<Pt>,
    pub bouton: bool,
    pub milieu: bool,
    pub curseur: Curseur,
    solides: Vec<RectPx>,
    pub rendu: f64,
}

const CLASSE: PCWSTR = w!("BreezyShot");
const CLASSE_AIDE: PCWSTR = w!("BreezyShotSouris");

pub fn inscrit() -> Res<()> {
    unsafe {
        let m = GetModuleHandleW(None)?;
        let icone =
            LoadIconW(Some(m.into()), PCWSTR(std::ptr::without_provenance(1))).unwrap_or_default();
        for (nom, style) in [
            (CLASSE, CS_DBLCLKS | CS_HREDRAW | CS_VREDRAW),
            (CLASSE_AIDE, CS_DBLCLKS),
        ] {
            let c = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                style,
                lpfnWndProc: Some(procedure),
                hInstance: m.into(),
                hIcon: icone,
                hbrBackground: HBRUSH::default(),
                lpszClassName: nom,
                ..Default::default()
            };
            if RegisterClassExW(&c) == 0 {
                return Err(windows::core::Error::from_thread());
            }
        }
    }
    Ok(())
}

fn styles(g: Genre) -> (WINDOW_STYLE, WINDOW_EX_STYLE) {
    let base = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
    let traverse = WS_EX_LAYERED | WS_EX_TRANSPARENT;
    match g {
        Genre::Voile => (WS_POPUP, base),
        Genre::Popup => (WS_POPUP, base | traverse),
        Genre::Flottant | Genre::Epingle | Genre::Fantome => {
            (WS_POPUP, base | traverse | WS_EX_NOACTIVATE)
        }
        Genre::Cadre => (
            WS_OVERLAPPEDWINDOW,
            WS_EX_NOREDIRECTIONBITMAP | WS_EX_APPWINDOW,
        ),
    }
}

/// Place de la fenêtre entière pour que son contenu occupe `r`.
fn entiere(r: &RectPx, k: f32, g: Genre) -> RECT {
    let mut q = RECT {
        left: r.x,
        top: r.y,
        right: r.droite(),
        bottom: r.bas(),
    };
    if g == Genre::Cadre {
        let (s, x) = styles(g);
        unsafe {
            let _ = AdjustWindowRectExForDpi(&mut q, s, false, x, (k * 96.0).round() as u32);
        }
        q.top = r.y;
    }
    q
}

impl Fenetre {
    pub fn new(g: &Gpu, f: Fen, pose: Pose, parent: Option<HWND>) -> Res<Fenetre> {
        unsafe {
            let m = GetModuleHandleW(None)?;
            let (mut style, ex) = styles(pose.genre);
            if pose.genre == Genre::Cadre && pose.min.is_none() {
                style &= !WS_MAXIMIZEBOX;
            }
            let q = entiere(&pose.r, pose.k, pose.genre);
            let titre = large(pose.titre);
            let hwnd = CreateWindowExW(
                ex,
                CLASSE,
                PCWSTR(titre.as_ptr()),
                style,
                q.left,
                q.top,
                q.right - q.left,
                q.bottom - q.top,
                parent,
                None,
                Some(m.into()),
                None,
            )?;
            FENS.with(|x| x.borrow_mut().insert(hwnd.0 as isize, (f, false)));
            let mut aide = None;
            if ex.contains(WS_EX_TRANSPARENT) {
                SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA)?;
                if pose.genre != Genre::Fantome {
                    let a = CreateWindowExW(
                        WS_EX_NOREDIRECTIONBITMAP
                            | WS_EX_TOOLWINDOW
                            | WS_EX_TOPMOST
                            | WS_EX_NOACTIVATE,
                        CLASSE_AIDE,
                        None,
                        WS_POPUP,
                        q.left,
                        q.top,
                        q.right - q.left,
                        q.bottom - q.top,
                        Some(hwnd),
                        None,
                        Some(m.into()),
                        None,
                    )?;
                    SetWindowRgn(a, Some(CreateRectRgn(0, 0, 0, 0)), false);
                    FENS.with(|x| x.borrow_mut().insert(a.0 as isize, (f, true)));
                    aide = Some(a);
                }
            }
            if pose.genre != Genre::Cadre {
                let non = BOOL_VRAI;
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_TRANSITIONS_FORCEDISABLED,
                    (&non as *const i32).cast(),
                    4,
                );
                if pose.genre != Genre::Epingle && !essai() {
                    let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
                    if let Some(a) = aide {
                        let _ = SetWindowDisplayAffinity(a, WDA_EXCLUDEFROMCAPTURE);
                    }
                }
            } else {
                // Recalcule le cadre : la barre de titre est la nôtre.
                SetWindowPos(
                    hwnd,
                    None,
                    0,
                    0,
                    0,
                    0,
                    SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                )?;
            }
            let surface = Surface::new(g, hwnd, pose.r.l as u32, pose.r.h as u32)?;
            Ok(Fenetre {
                hwnd,
                aide,
                pose,
                surface,
                visible: false,
                anime: false,
                reveil: None,
                souris: None,
                bouton: false,
                milieu: false,
                curseur: Curseur::Fleche,
                solides: Vec::new(),
                rendu: 0.0,
            })
        }
    }

    pub fn place(&mut self, pose: Pose) {
        let q = entiere(&pose.r, pose.k, pose.genre);
        self.pose = pose;
        unsafe {
            let f = SWP_NOZORDER | SWP_NOACTIVATE;
            let _ = SetWindowPos(
                self.hwnd,
                None,
                q.left,
                q.top,
                q.right - q.left,
                q.bottom - q.top,
                f,
            );
            if let Some(a) = self.aide {
                let _ = SetWindowPos(
                    a,
                    None,
                    q.left,
                    q.top,
                    q.right - q.left,
                    q.bottom - q.top,
                    f,
                );
            }
        }
        self.solides.clear();
    }

    /// Montre la fenêtre, dessinée d'avance. `prend` : elle reçoit le clavier.
    pub fn montre(&mut self, prend: bool) {
        self.visible = true;
        unsafe {
            if self.pose.genre == Genre::Cadre {
                let _ = ShowWindow(self.hwnd, SW_SHOWNORMAL);
            } else {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                if let Some(a) = self.aide {
                    let _ = ShowWindow(a, SW_SHOWNOACTIVATE);
                    let _ = SetWindowPos(
                        a,
                        Some(HWND_TOPMOST),
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                }
            }
        }
        if prend {
            self.devant();
        }
    }

    pub fn devant(&self) {
        unsafe {
            if IsIconic(self.hwnd).as_bool() {
                let _ = ShowWindow(self.hwnd, SW_RESTORE);
            }
            if !SetForegroundWindow(self.hwnd).as_bool() {
                // Windows réserve le premier plan à l'app en main : on s'y accroche un instant.
                let d = GetForegroundWindow();
                let autre = GetWindowThreadProcessId(d, None);
                let moi = windows::Win32::System::Threading::GetCurrentThreadId();
                // Accrochés à une app figée, nous serions figés avec elle, écran couvert.
                let repond = SendMessageTimeoutW(
                    d,
                    WM_NULL,
                    WPARAM(0),
                    LPARAM(0),
                    SMTO_ABORTIFHUNG,
                    50,
                    None,
                );
                if autre != 0 && autre != moi && repond.0 != 0 {
                    let _ = windows::Win32::System::Threading::AttachThreadInput(moi, autre, true);
                    let _ = SetForegroundWindow(self.hwnd);
                    let _ = windows::Win32::System::Threading::AttachThreadInput(moi, autre, false);
                }
            }
            let _ = SetFocus(Some(self.hwnd));
        }
    }

    pub fn opacite(&self, a: f32) {
        unsafe {
            let _ = SetLayeredWindowAttributes(
                self.hwnd,
                COLORREF(0),
                (a * 255.0).round() as u8,
                LWA_ALPHA,
            );
        }
    }

    /// Les zones qui arrêtent la souris ; ailleurs, les clics vont dessous.
    pub fn solides(&mut self, r: &[Rect]) {
        let Some(a) = self.aide else { return };
        let k = self.pose.k;
        let v: Vec<RectPx> = r
            .iter()
            .map(|r| RectPx::de_rect(&r.echelle(k)))
            .filter(|r| !r.vide())
            .collect();
        if v == self.solides {
            return;
        }
        unsafe {
            let z = CreateRectRgn(0, 0, 0, 0);
            for r in &v {
                let u = CreateRectRgn(r.x, r.y, r.droite(), r.bas());
                CombineRgn(Some(z), Some(z), Some(u), RGN_OR);
                let _ = DeleteObject(u.into());
            }
            // La région appartient à Windows dès cet appel.
            SetWindowRgn(a, Some(z), false);
        }
        self.solides = v;
    }

    pub fn est(&self, h: HWND) -> bool {
        self.hwnd == h || self.aide == Some(h)
    }
}

const BOOL_VRAI: i32 = 1;

impl Drop for Fenetre {
    fn drop(&mut self) {
        FENS.with(|f| {
            let mut f = f.borrow_mut();
            f.remove(&(self.hwnd.0 as isize));
            if let Some(a) = self.aide {
                f.remove(&(a.0 as isize));
            }
        });
        unsafe {
            if let Some(a) = self.aide {
                let _ = DestroyWindow(a);
            }
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

fn curseur(c: Curseur) -> Option<PCWSTR> {
    Some(match c {
        Curseur::Fleche => IDC_ARROW,
        Curseur::Main => IDC_HAND,
        Curseur::Texte => IDC_IBEAM,
        Curseur::Croix => IDC_CROSS,
        Curseur::Deplacer => IDC_SIZEALL,
        Curseur::Prendre | Curseur::Tenir => IDC_HAND,
        Curseur::NordSud => IDC_SIZENS,
        Curseur::EstOuest => IDC_SIZEWE,
        Curseur::NoSe => IDC_SIZENWSE,
        Curseur::NeSo => IDC_SIZENESW,
        Curseur::Interdit => IDC_NO,
        Curseur::Cache => return None,
    })
}

pub fn pose_curseur(c: Curseur) {
    unsafe {
        let h = curseur(c).and_then(|c| LoadCursorW(None, c).ok());
        SetCursor(h);
    }
}

fn echelle(h: HWND) -> f32 {
    unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(h) }.max(96) as f32 / 96.0
}

/// Contenu de la fenêtre, en pixels du bureau.
fn contenu(h: HWND) -> RectPx {
    unsafe {
        let mut c = RECT::default();
        let mut p = POINT::default();
        let _ = GetClientRect(h, &mut c);
        let _ = windows::Win32::Graphics::Gdi::ClientToScreen(h, &mut p);
        crate::geo::rect_px(p.x, p.y, c.right, c.bottom)
    }
}

unsafe extern "system" fn procedure(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let Some((f, aide)) = de_hwnd(h) else {
        // Avant l'inscription : seule la mesure du cadre compte.
        if m == WM_NCCALCSIZE && w.0 != 0 {
            if let Some(r) = cadre(h, l) {
                return r;
            }
        }
        return unsafe { DefWindowProcW(h, m, w, l) };
    };
    let dit = |a: Arrivee| hote::arrive(f, a);
    let en = || {
        let k = hote::echelle_de(f);
        pt(
            ((l.0 & 0xFFFF) as i16) as f32 / k,
            (((l.0 >> 16) & 0xFFFF) as i16) as f32 / k,
        )
    };
    let souris = |appui, relache, double, droit| Arrivee::Souris {
        en: Some(en()),
        appui,
        relache,
        double,
        droit,
    };
    match m {
        WM_MOUSEMOVE => {
            let mut t = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: h,
                dwHoverTime: 0,
            };
            unsafe {
                let _ = TrackMouseEvent(&mut t);
            }
            dit(souris(false, false, false, false));
        }
        WM_MOUSELEAVE => {
            if unsafe { GetCapture() } != h {
                dit(Arrivee::Souris {
                    en: None,
                    appui: false,
                    relache: false,
                    double: false,
                    droit: false,
                });
            }
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            unsafe { SetCapture(h) };
            dit(souris(true, false, m == WM_LBUTTONDBLCLK, false));
        }
        WM_LBUTTONUP => {
            dit(souris(false, true, false, false));
            unsafe {
                let _ = ReleaseCapture();
            }
        }
        WM_RBUTTONUP => dit(souris(false, false, false, true)),
        WM_MBUTTONDOWN | WM_MBUTTONDBLCLK => {
            unsafe { SetCapture(h) };
            dit(Arrivee::Milieu(en(), true));
        }
        WM_MBUTTONUP => {
            dit(Arrivee::Milieu(en(), false));
            unsafe {
                let _ = ReleaseCapture();
            }
        }
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
            let d = ((w.0 >> 16) & 0xFFFF) as i16 as f32 / 120.0 * 96.0;
            dit(Arrivee::Molette(if m == WM_MOUSEWHEEL {
                pt(0.0, d)
            } else {
                pt(-d, 0.0)
            }));
        }
        WM_MOUSEACTIVATE if aide => {
            // Le clic ne vole le clavier à personne.
            if hote::prend_clavier(f) {
                hote::devant(f);
            }
            return LRESULT(MA_NOACTIVATE as isize);
        }
        WM_SETCURSOR if (l.0 & 0xFFFF) as u32 == HTCLIENT => {
            pose_curseur(hote::curseur_de(f));
            return LRESULT(1);
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let vk = VIRTUAL_KEY(w.0 as u16);
            let mods = clavier::mods();
            let r = Frappe {
                touche: clavier::tapee(vk, mods),
                mods,
                repete: l.0 & (1 << 30) != 0,
            };
            // Alt+F4 et Alt+Espace restent à Windows.
            let systeme = m == WM_SYSKEYDOWN && matches!(vk, VK_F4 | VK_SPACE | VK_MENU);
            if !systeme {
                dit(Arrivee::Frappe(r));
                if m == WM_KEYDOWN || vk == VK_F10 {
                    return LRESULT(0);
                }
            }
        }
        WM_CHAR => {
            if let Some(t) = lettre(w.0 as u16) {
                dit(Arrivee::Saisie(t));
            }
            return LRESULT(0);
        }
        WM_ACTIVATE => dit(Arrivee::Focus(w.0 & 0xFFFF != 0)),
        WM_CLOSE => {
            dit(Arrivee::Ferme);
            return LRESULT(0);
        }
        WM_NCCALCSIZE if w.0 != 0 => {
            if let Some(r) = cadre(h, l) {
                return r;
            }
        }
        WM_NCHITTEST if !aide && est_cadre(h) => return LRESULT(touche_cadre(h, f, l) as isize),
        WM_GETMINMAXINFO if est_cadre(h) => {
            if let Some((ml, mh)) = hote::mini_de(f) {
                let k = echelle(h);
                let r = crate::geo::rect_px(0, 0, (ml * k) as i32, (mh * k) as i32);
                let q = entiere(&r, k, Genre::Cadre);
                let i = unsafe { &mut *(l.0 as *mut MINMAXINFO) };
                i.ptMinTrackSize = POINT {
                    x: q.right - q.left,
                    y: q.bottom - q.top,
                };
            }
        }
        WM_DPICHANGED if est_cadre(h) => {
            let r = unsafe { &*(l.0 as *const RECT) };
            unsafe {
                let _ = SetWindowPos(
                    h,
                    None,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            return LRESULT(0);
        }
        WM_WINDOWPOSCHANGED if est_cadre(h) => {
            if !unsafe { IsIconic(h) }.as_bool() {
                dit(Arrivee::Place(contenu(h), echelle(h)));
            }
        }
        WM_PAINT => {
            unsafe {
                let _ = windows::Win32::Graphics::Gdi::ValidateRect(Some(h), None);
            }
            dit(Arrivee::Redessine);
            return LRESULT(0);
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_TIMER => {
            // Pendant un déplacement de la fenêtre, Windows garde la main : on dessine d'ici.
            hote::tourne();
            return LRESULT(0);
        }
        WM_ENTERSIZEMOVE => unsafe {
            SetTimer(Some(h), 1, 15, None);
        },
        WM_EXITSIZEMOVE => unsafe {
            let _ = KillTimer(Some(h), 1);
        },
        _ => {}
    }
    unsafe { DefWindowProcW(h, m, w, l) }
}

/// Assemble les moitiés d'un caractère hors du plan de base.
fn lettre(c: u16) -> Option<String> {
    HAUT.with(|h| {
        let mut h = h.borrow_mut();
        match c {
            0xD800..=0xDBFF => {
                *h = Some(c);
                None
            }
            0xDC00..=0xDFFF => String::from_utf16(&[h.take()?, c]).ok(),
            c => char::from_u32(c as u32)
                .filter(|c| !c.is_control())
                .map(String::from),
        }
    })
}

fn est_cadre(h: HWND) -> bool {
    unsafe { GetWindowLongW(h, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0 }
}

/// Garde les bords invisibles de Windows (ils servent à étirer), retire la barre de titre.
fn cadre(h: HWND, l: LPARAM) -> Option<LRESULT> {
    if !est_cadre(h) {
        return None;
    }
    unsafe {
        let p = &mut *(l.0 as *mut NCCALCSIZE_PARAMS);
        let haut = p.rgrc[0].top;
        let r = DefWindowProcW(h, WM_NCCALCSIZE, WPARAM(1), l);
        p.rgrc[0].top = haut;
        if IsZoomed(h).as_bool() {
            let dpi = windows::Win32::UI::HiDpi::GetDpiForWindow(h);
            let e = windows::Win32::UI::HiDpi::GetSystemMetricsForDpi(SM_CYFRAME, dpi)
                + windows::Win32::UI::HiDpi::GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi);
            p.rgrc[0].top += e;
        }
        Some(r)
    }
}

fn touche_cadre(h: HWND, f: Fen, l: LPARAM) -> u32 {
    unsafe {
        let d = DefWindowProcW(h, WM_NCHITTEST, WPARAM(0), l).0 as u32;
        if d != HTCLIENT {
            // Une fenêtre sans taille minimale garde la sienne.
            return if hote::mini_de(f).is_some() {
                d
            } else {
                HTBORDER
            };
        }
    }
    let r = contenu(h);
    let k = echelle(h);
    let (x, y) = (
        ((l.0 & 0xFFFF) as i16) as i32 - r.x,
        (((l.0 >> 16) & 0xFFFF) as i16) as i32 - r.y,
    );
    if hote::mini_de(f).is_some()
        && !unsafe { IsZoomed(h) }.as_bool()
        && unsafe { GetWindowLongW(h, GWL_STYLE) } as u32 & WS_THICKFRAME.0 != 0
    {
        let b = (6.0 * k) as i32;
        if y < b {
            return if x < 2 * b {
                HTTOPLEFT
            } else if x > r.l - 2 * b {
                HTTOPRIGHT
            } else {
                HTTOP
            };
        }
    }
    if hote::poignee(f, pt(x as f32 / k, y as f32 / k)) {
        HTCAPTION
    } else {
        HTCLIENT
    }
}
