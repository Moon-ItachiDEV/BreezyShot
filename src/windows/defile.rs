//! La capture défilante : fait avancer la page d'une autre app, un cran à la fois, et
//! assemble ce qui apparaît. Un coup de molette de l'utilisateur, et c'est lui qui conduit.

use super::film::Vue;
use super::{gel, interne, Interne, Res};
use crate::app::{Ev, EvDefile, OrdreDefile};
use crate::defilement::{Assembleur, Suite};
use crate::geo::RectPx;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows::core::Interface;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::{
    GetCurrentThread, GetCurrentThreadId, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL,
};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Nos propres crans de molette portent cette marque : ils ne sont pas à l'utilisateur.
const MARQUE: usize = 0x4252_5A31;
/// Une page est posée quand rien n'a bougé pendant ce temps.
const CALME: Duration = Duration::from_millis(48);
/// Une vidéo ou une bannière ne se pose jamais : on n'attend pas plus.
const BOUGE_MAX: Duration = Duration::from_millis(700);
const REPOND: Duration = Duration::from_millis(380);

pub struct Defile {
    ordres: Sender<OrdreDefile>,
    fil: Option<JoinHandle<()>>,
}

fn dit(e: EvDefile) {
    interne(Interne::Ev(Ev::Defile(e)));
}

impl Defile {
    pub fn new(zone: RectPx, hwnd: Option<isize>) -> Defile {
        let (ordres, recus) = channel();
        let fil = std::thread::spawn(move || {
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                tourne(zone, hwnd, &recus)
            }));
            match r {
                Ok(Some(p)) => dit(EvDefile::Fini(p)),
                Ok(None) => {}
                Err(_) => dit(EvDefile::Fini(None)),
            }
        });
        Defile {
            ordres,
            fil: Some(fil),
        }
    }
    pub fn dit(&self, o: OrdreDefile) {
        let _ = self.ordres.send(o);
    }
}

impl Drop for Defile {
    fn drop(&mut self) {
        let _ = self.ordres.send(OrdreDefile::Jette);
        if let Some(f) = self.fil.take() {
            let _ = f.join();
        }
    }
}

// ---------------------------------------------------------------- la molette de l'utilisateur

static MAIN: AtomicBool = AtomicBool::new(false);

/// Écoute la molette tant que ceci existe, sur un fil qui ne fait que cela : le crochet
/// répond toujours aussitôt.
struct Molette {
    fil: u32,
    attend: Option<JoinHandle<()>>,
}

unsafe extern "system" fn crochet(n: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if n >= 0 && w.0 as u32 == WM_MOUSEWHEEL {
        let m = unsafe { &*(l.0 as *const MSLLHOOKSTRUCT) };
        if m.dwExtraInfo != MARQUE {
            MAIN.store(true, Ordering::Release);
        }
    }
    unsafe { CallNextHookEx(None, n, w, l) }
}

impl Molette {
    fn new() -> Molette {
        MAIN.store(false, Ordering::Release);
        let (pret, id) = channel();
        let attend = std::thread::spawn(move || unsafe {
            // En retard, Windows retire le crochet sans prévenir.
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
            let h = SetWindowsHookExW(WH_MOUSE_LL, Some(crochet), None, 0);
            let mut m = MSG::default();
            // La file de messages existe avant que l'on nous parle.
            let _ = PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE);
            let _ = pret.send(GetCurrentThreadId());
            while GetMessageW(&mut m, None, 0, 0).0 > 0 {}
            if let Ok(h) = h {
                let _ = UnhookWindowsHookEx(h);
            }
        });
        Molette {
            fil: id.recv().unwrap_or(0),
            attend: Some(attend),
        }
    }
}
impl Drop for Molette {
    fn drop(&mut self) {
        unsafe {
            let _ = PostThreadMessageW(self.fil, WM_QUIT, WPARAM(0), LPARAM(0));
        }
        if let Some(a) = self.attend.take() {
            let _ = a.join();
        }
    }
}

// ---------------------------------------------------------------- faire défiler

#[derive(Clone, Copy, Debug, PartialEq)]
enum Moyen {
    /// Un message à la fenêtre : la souris reste libre.
    Message,
    /// L'accessibilité de Windows, pour les apps qui n'écoutent pas ce message.
    Acces,
    /// Une vraie molette, la souris posée sur la page.
    Souris,
}

struct Page {
    zone: RectPx,
    centre: POINT,
    /// La fenêtre sous le centre de la zone, et l'app à qui elle est.
    h: HWND,
    app: u32,
    acces: Option<IUIAutomationScrollPattern>,
    cherchee: bool,
}

fn app_de(h: HWND) -> u32 {
    let mut p = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut p)) };
    p
}
fn sous(p: POINT) -> HWND {
    unsafe { WindowFromPoint(p) }
}

impl Page {
    fn new(zone: RectPx, hwnd: Option<isize>) -> Page {
        // La fenêtre choisie d'un clic revient devant : c'est elle que l'on veut.
        if let Some(v) = hwnd.map(|v| HWND(v as *mut _)) {
            unsafe {
                if IsWindow(Some(v)).as_bool() {
                    let _ = SetForegroundWindow(v);
                }
            }
        }
        // Nos fenêtres se ferment : la page est la première qui n'est pas à nous.
        let c = zone.centre();
        let centre = POINT { x: c.0, y: c.1 };
        let debut = Instant::now();
        let (h, app) = loop {
            let h = sous(centre);
            let app = app_de(h);
            let a_nous = h.is_invalid() || app == std::process::id();
            if !a_nous || debut.elapsed() > Duration::from_millis(1500) {
                break (h, app);
            }
            std::thread::sleep(Duration::from_millis(15));
        };
        Page {
            zone,
            centre,
            h,
            app,
            acces: None,
            cherchee: false,
        }
    }

    /// Une autre fenêtre est venue devant la page.
    fn couverte(&self) -> bool {
        let app = app_de(sous(self.centre));
        app != self.app && app != std::process::id()
    }

    fn avance(&mut self, m: Moyen, crans: i32) -> bool {
        match m {
            Moyen::Message => unsafe {
                let w = WPARAM(((-120 * crans) as i16 as u16 as usize) << 16);
                let (x, y) = (self.centre.x as i16 as u16, self.centre.y as i16 as u16);
                let l = LPARAM(((y as u32) << 16 | x as u32) as isize);
                PostMessageW(Some(self.h), WM_MOUSEWHEEL, w, l).is_ok()
            },
            Moyen::Acces => {
                if !std::mem::replace(&mut self.cherchee, true) {
                    self.acces = acces(self.centre).ok();
                }
                let Some(a) = &self.acces else { return false };
                let pas = if crans > 0 {
                    ScrollAmount_SmallIncrement
                } else {
                    ScrollAmount_SmallDecrement
                };
                (0..crans.abs()).all(|_| unsafe { a.Scroll(ScrollAmount_NoAmount, pas) }.is_ok())
            }
            Moyen::Souris => unsafe {
                let mut p = POINT::default();
                let _ = GetCursorPos(&mut p);
                if !self.zone.contient(p.x, p.y) || app_de(sous(p)) != self.app {
                    let _ = SetCursorPos(self.centre.x, self.centre.y);
                }
                let i = INPUT {
                    r#type: INPUT_MOUSE,
                    Anonymous: INPUT_0 {
                        mi: MOUSEINPUT {
                            mouseData: (-120 * crans) as u32,
                            dwFlags: MOUSEEVENTF_WHEEL,
                            dwExtraInfo: MARQUE,
                            ..Default::default()
                        },
                    },
                };
                SendInput(&[i], size_of::<INPUT>() as i32) == 1
            },
        }
    }
}

/// L'élément sous ce point qui sait défiler de haut en bas, ou l'un de ses parents.
fn acces(p: POINT) -> Res<IUIAutomationScrollPattern> {
    unsafe {
        let a: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)
            .or_else(|_| CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER))?;
        if let Ok(a) = a.cast::<IUIAutomation2>() {
            // Une app qui ne répond pas ne nous retient pas, et la page garde son focus.
            let _ = a.SetAutoSetFocus(false);
            let _ = a.SetConnectionTimeout(900);
            let _ = a.SetTransactionTimeout(900);
        }
        let marche = a.ControlViewWalker()?;
        let mut e = a.ElementFromPoint(p)?;
        for _ in 0..24 {
            if let Ok(s) = e.GetCurrentPatternAs::<IUIAutomationScrollPattern>(UIA_ScrollPatternId)
            {
                if s.CurrentVerticallyScrollable().is_ok_and(|b| b.as_bool()) {
                    return Ok(s);
                }
            }
            e = marche.GetParentElement(&e)?;
        }
    }
    Err(windows::core::Error::empty())
}

// ---------------------------------------------------------------- le déroulé

enum Ordre {
    Continue,
    Termine,
    Jette,
}

fn ordre(o: &Receiver<OrdreDefile>) -> Ordre {
    match o.try_recv() {
        Ok(OrdreDefile::Termine) => Ordre::Termine,
        Ok(OrdreDefile::Jette) | Err(TryRecvError::Disconnected) => Ordre::Jette,
        _ => Ordre::Continue,
    }
}

/// Attend que la page se pose. Rend vrai si elle a bougé.
fn attend(vue: &mut Vue, o: &Receiver<OrdreDefile>, repond: Duration) -> Result<bool, Ordre> {
    let debut = Instant::now();
    let mut dernier: Option<Instant> = None;
    loop {
        match ordre(o) {
            Ordre::Continue => {}
            x => return Err(x),
        }
        if vue.releve() {
            dernier = Some(Instant::now());
        }
        match dernier {
            Some(d) if d.elapsed() >= CALME || debut.elapsed() >= BOUGE_MAX => return Ok(true),
            None if debut.elapsed() >= repond => return Ok(false),
            _ => std::thread::sleep(Duration::from_millis(6)),
        }
    }
}

fn montre(a: &Assembleur, k: f32) {
    let l = (crate::vues::film::APERCU_L * k).round().max(1.0) as u32;
    let h = (240.0 * k) as u32;
    dit(EvDefile::Apercu {
        image: a.apercu(l, h).partage(),
        hauteur: a.hauteur() as u32,
    });
}

/// `None` : abandonnée. `Some(None)` : rien n'a pu être capturé.
fn tourne(
    zone: RectPx,
    hwnd: Option<isize>,
    ordres: &Receiver<OrdreDefile>,
) -> Option<Option<crate::pixels::Image>> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let ecrans = gel::ecrans();
    let e = ecrans.iter().find(|e| !e.r.inter(&zone).vide())?;
    let mut page = Page::new(zone, hwnd);
    let _molette = Molette::new();
    // Le temps que Windows la redessine sans rien devant.
    std::thread::sleep(Duration::from_millis(120));
    let mut vue = Vue::new(zone, e.r);
    if !vue.premiere() {
        return Some(None);
    }
    let mut a = Assembleur::new(vue.fond.clone());
    montre(&a, e.k);
    crate::journal::note(&format!(
        "defile {}x{} classe {}",
        zone.l,
        zone.h,
        gel::classe(page.h).split('[').next().unwrap_or("")
    ));

    let fini = match conduit(&mut page, &mut vue, &mut a, ordres, zone.h, e.k) {
        Ordre::Jette => return None,
        _ => a.finit(),
    };
    crate::journal::note(&format!("defile fini {} lignes", fini.h));
    Some(Some(fini.partage()))
}

fn conduit(
    page: &mut Page,
    vue: &mut Vue,
    a: &mut Assembleur,
    ordres: &Receiver<OrdreDefile>,
    h: i32,
    k: f32,
) -> Ordre {
    let mut moyens = vec![Moyen::Souris, Moyen::Acces, Moyen::Message];
    let mut moyen = moyens.pop();
    let mut crans = 1;
    let mut a_bouge = false;
    let mut arrets = 0;
    // Sans progrès depuis tant de vues perdues, la page irait et viendrait sans fin.
    let mut pertes = 0;
    while let Some(m) = moyen {
        if MAIN.load(Ordering::Acquire) {
            break;
        }
        if page.couverte() {
            dit(EvDefile::Change);
            return Ordre::Termine;
        }
        let parti = page.avance(m, crans);
        // Le bas d'une page se charge parfois un peu après.
        let repond = if arrets > 0 { 3 * REPOND / 2 } else { REPOND };
        let bouge = match parti {
            true => match attend(vue, ordres, repond) {
                Ok(b) => b,
                Err(o) => return o,
            },
            false => false,
        };
        // Ce qui vient de passer devant n'entre pas dans l'image.
        if page.couverte() {
            dit(EvDefile::Change);
            return Ordre::Termine;
        }
        let s = if bouge {
            a.ajoute(vue.fond.clone())
        } else {
            Suite::Immobile
        };
        match s {
            Suite::Avance(d) if d > 0 => {
                a_bouge = true;
                arrets = 0;
                pertes = 0;
                montre(a, k);
                if a.pleine() {
                    dit(EvDefile::Bout);
                    return Ordre::Termine;
                }
                // Un peu moins d'une demi-vue à la fois.
                let un = (d / crans).max(1);
                crans = (h * 45 / 100 / un).clamp(1, 12);
                a.prevoit(un * crans);
            }
            Suite::Avance(_) | Suite::Immobile => {
                arrets += 1;
                if a_bouge && arrets >= 2 {
                    dit(EvDefile::Bout);
                    return Ordre::Termine;
                }
                if !a_bouge && (arrets >= 2 || !parti) {
                    // Cette app n'écoute pas : autrement.
                    arrets = 0;
                    moyen = moyens.pop();
                }
            }
            Suite::Perdue => match retrouve(page, vue, a, ordres, m, crans) {
                Ok(true) if pertes >= 6 => {
                    dit(EvDefile::Change);
                    return Ordre::Termine;
                }
                Ok(true) => {
                    pertes += 1;
                    a_bouge = true;
                    crans = (crans / 2).max(1);
                    montre(a, k);
                }
                Ok(false) => {
                    dit(EvDefile::Change);
                    return Ordre::Termine;
                }
                Err(o) => return o,
            },
        }
    }
    main_libre(page, vue, a, ordres, k)
}

/// Le pas était trop grand, ou la page se chargeait : attendre, puis revenir un peu.
fn retrouve(
    page: &mut Page,
    vue: &mut Vue,
    a: &mut Assembleur,
    ordres: &Receiver<OrdreDefile>,
    m: Moyen,
    crans: i32,
) -> Result<bool, Ordre> {
    for essai in 0..3 {
        if essai > 0 && !MAIN.load(Ordering::Acquire) {
            page.avance(m, -(crans / 2).max(1));
        }
        attend(vue, ordres, Duration::from_millis(260))?;
        if page.couverte() {
            return Ok(false);
        }
        if a.ajoute(vue.fond.clone()) != Suite::Perdue {
            return Ok(true);
        }
    }
    Ok(false)
}

/// L'utilisateur conduit : on suit la page où il l'emmène.
fn main_libre(
    page: &Page,
    vue: &mut Vue,
    a: &mut Assembleur,
    ordres: &Receiver<OrdreDefile>,
    k: f32,
) -> Ordre {
    let mut trop_vite = false;
    let mut attendue: Option<(Instant, Instant)> = None;
    loop {
        match ordre(ordres) {
            Ordre::Continue => {}
            x => return x,
        }
        if page.couverte() {
            dit(EvDefile::Change);
            return Ordre::Termine;
        }
        if vue.releve() {
            let t = Instant::now();
            attendue = Some((attendue.map_or(t, |a| a.0), t));
        }
        // Une vue posée est nette ; sans pause, on en prend une de temps en temps.
        let prete = attendue.is_some_and(|(de, d)| {
            d.elapsed() >= Duration::from_millis(32) || de.elapsed() >= Duration::from_millis(110)
        });
        if !prete {
            std::thread::sleep(Duration::from_millis(5));
            continue;
        }
        attendue = None;
        let s = a.ajoute(vue.fond.clone());
        let perdue = s == Suite::Perdue;
        if perdue != trop_vite {
            trop_vite = perdue;
            dit(EvDefile::TropVite(perdue));
        }
        if matches!(s, Suite::Avance(_)) {
            montre(a, k);
        }
        if a.pleine() {
            dit(EvDefile::Bout);
            return Ordre::Termine;
        }
    }
}
