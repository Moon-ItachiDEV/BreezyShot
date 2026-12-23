//! Touches de Windows, raccourcis partout dans le système, écoute brute quand il le faut.

use super::{interne, Interne};
use crate::app::Ev;
use crate::modele::action::Action;
use crate::modele::raccourci::Combi;
use crate::ui::{Frappe, Mods, Touche};
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn touche(v: VIRTUAL_KEY) -> Touche {
    match v {
        VK_RETURN => Touche::Entree,
        VK_ESCAPE => Touche::Echap,
        VK_TAB => Touche::Tab,
        VK_BACK => Touche::Retour,
        VK_DELETE => Touche::Suppr,
        VK_INSERT => Touche::Inser,
        VK_LEFT => Touche::Gauche,
        VK_RIGHT => Touche::Droite,
        VK_UP => Touche::Haut,
        VK_DOWN => Touche::Bas,
        VK_HOME => Touche::Debut,
        VK_END => Touche::Fin,
        VK_PRIOR => Touche::PageHaut,
        VK_NEXT => Touche::PageBas,
        VK_SPACE => Touche::Espace,
        VK_SNAPSHOT => Touche::ImprEcran,
        VIRTUAL_KEY(c @ (0x30..=0x39 | 0x41..=0x5A)) => Touche::Car(c as u8 as char),
        VIRTUAL_KEY(c @ 0x60..=0x69) => Touche::Car((b'0' + (c - 0x60) as u8) as char),
        VIRTUAL_KEY(c @ 0x70..=0x87) => Touche::F((c - 0x6F) as u8),
        VIRTUAL_KEY(c) => Touche::Autre(c as u32),
    }
}

fn code(t: Touche) -> Option<VIRTUAL_KEY> {
    Some(match t {
        Touche::Entree => VK_RETURN,
        Touche::Echap => VK_ESCAPE,
        Touche::Tab => VK_TAB,
        Touche::Retour => VK_BACK,
        Touche::Suppr => VK_DELETE,
        Touche::Inser => VK_INSERT,
        Touche::Gauche => VK_LEFT,
        Touche::Droite => VK_RIGHT,
        Touche::Haut => VK_UP,
        Touche::Bas => VK_DOWN,
        Touche::Debut => VK_HOME,
        Touche::Fin => VK_END,
        Touche::PageHaut => VK_PRIOR,
        Touche::PageBas => VK_NEXT,
        Touche::Espace => VK_SPACE,
        Touche::ImprEcran => VK_SNAPSHOT,
        Touche::Car(c) => VIRTUAL_KEY(c as u16),
        Touche::F(n) => VIRTUAL_KEY(0x6F + n as u16),
        Touche::Autre(_) => return None,
    })
}

pub fn tenue(v: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(v.0 as i32) < 0 }
}
pub fn mods() -> Mods {
    // AltGr s'annonce comme Ctrl+Alt : sur un clavier français, il sert à écrire.
    let altgr = tenue(VK_RMENU) && tenue(VK_LCONTROL) && !tenue(VK_RCONTROL);
    Mods {
        ctrl: tenue(VK_CONTROL) && !altgr,
        maj: tenue(VK_SHIFT),
        alt: tenue(VK_MENU) && !altgr,
        win: tenue(VK_LWIN) || tenue(VK_RWIN),
    }
}

pub const ID_ECHAP: i32 = 100;
pub const ID_IMPR: i32 = 101;

fn mods_win(m: Mods) -> HOT_KEY_MODIFIERS {
    let mut r = MOD_NOREPEAT;
    for (v, f) in [
        (m.ctrl, MOD_CONTROL),
        (m.maj, MOD_SHIFT),
        (m.alt, MOD_ALT),
        (m.win, MOD_WIN),
    ] {
        if v {
            r |= f;
        }
    }
    r
}

/// Remplace tous les raccourcis ; rend les actions que Windows a refusées.
pub fn inscrit(h: HWND, l: &[(Action, Combi)]) -> Vec<Action> {
    let mut refus = Vec::new();
    let ids = Action::AVEC_RACCOURCI;
    for i in 0..ids.len() as i32 {
        unsafe {
            let _ = UnregisterHotKey(Some(h), i + 1);
        }
    }
    for (a, c) in l {
        let Some(i) = ids.iter().position(|x| x == a) else {
            continue;
        };
        let ok = code(c.touche).is_some_and(|v| {
            unsafe { RegisterHotKey(Some(h), i as i32 + 1, mods_win(c.mods), v.0 as u32) }.is_ok()
        });
        if !ok {
            refus.push(*a);
        }
    }
    refus
}
pub fn action(id: i32) -> Option<Action> {
    Action::AVEC_RACCOURCI.get((id - 1) as usize).copied()
}

pub fn echap(h: HWND, oui: bool) {
    unsafe {
        let _ = UnregisterHotKey(Some(h), ID_ECHAP);
        if oui {
            let _ = RegisterHotKey(Some(h), ID_ECHAP, MOD_NOREPEAT, VK_ESCAPE.0 as u32);
        }
    }
}
pub fn impr_ecran(h: HWND, oui: bool) -> bool {
    unsafe {
        let _ = UnregisterHotKey(Some(h), ID_IMPR);
        !oui || RegisterHotKey(Some(h), ID_IMPR, MOD_NOREPEAT, VK_SNAPSHOT.0 as u32).is_ok()
    }
}

// ---------------------------------------------------------------- écoute brute

/// Win + Maj + S est à nous (action par son rang), ou une saisie de raccourci est en cours.
static WIN_MAJ_S: AtomicU8 = AtomicU8::new(0);
static SAISIE: AtomicBool = AtomicBool::new(false);

thread_local! {
    static CROCHET: Cell<Option<HHOOK>> = const { Cell::new(None) };
    /// La touche S avalée à l'appui l'est aussi au relâchement.
    static AVALEE: Cell<bool> = const { Cell::new(false) };
}

const LISTE: [Action; 11] = [
    Action::Zone,
    Action::PleinEcran,
    Action::Fenetre,
    Action::DerniereZone,
    Action::Pipette,
    Action::Defilante,
    Action::Texte,
    Action::Video,
    Action::Gif,
    Action::Historique,
    Action::Barre,
];

pub fn win_maj_s(a: Option<Action>) -> bool {
    let i = a
        .and_then(|a| LISTE.iter().position(|x| *x == a))
        .map(|i| i as u8 + 1)
        .unwrap_or(0);
    WIN_MAJ_S.store(i, Ordering::Relaxed);
    ajuste()
}
pub fn saisie(oui: bool) -> bool {
    SAISIE.store(oui, Ordering::Relaxed);
    ajuste()
}

/// Le crochet n'existe que tant qu'il sert.
fn ajuste() -> bool {
    let voulu = WIN_MAJ_S.load(Ordering::Relaxed) != 0 || SAISIE.load(Ordering::Relaxed);
    CROCHET.with(|c| unsafe {
        match (voulu, c.get()) {
            (true, None) => match SetWindowsHookExW(WH_KEYBOARD_LL, Some(crochet), None, 0) {
                Ok(h) => {
                    c.set(Some(h));
                    true
                }
                Err(_) => false,
            },
            (false, Some(h)) => {
                c.set(None);
                UnhookWindowsHookEx(h).is_ok()
            }
            _ => true,
        }
    })
}

unsafe extern "system" fn crochet(n: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    let suite = || unsafe { CallNextHookEx(None, n, w, l) };
    if n < 0 {
        return suite();
    }
    let k = unsafe { &*(l.0 as *const KBDLLHOOKSTRUCT) };
    let bas = w.0 as u32 == WM_KEYDOWN || w.0 as u32 == WM_SYSKEYDOWN;
    let vk = VIRTUAL_KEY(k.vkCode as u16);
    // Dans ce rappel, seul l'état asynchrone dit vrai.
    let t = |v: VIRTUAL_KEY| unsafe { GetAsyncKeyState(v.0 as i32) } < 0;
    let win = t(VK_LWIN) || t(VK_RWIN);
    if SAISIE.load(Ordering::Relaxed) {
        let modif = matches!(
            vk,
            VK_LCONTROL
                | VK_RCONTROL
                | VK_LSHIFT
                | VK_RSHIFT
                | VK_LMENU
                | VK_RMENU
                | VK_LWIN
                | VK_RWIN
        );
        if bas {
            let altgr = t(VK_RMENU) && t(VK_LCONTROL) && !t(VK_RCONTROL);
            let mods = Mods {
                ctrl: t(VK_CONTROL) && !altgr,
                maj: t(VK_SHIFT),
                alt: t(VK_MENU) && !altgr,
                win,
            };
            let touche = if modif { Touche::Autre(0) } else { touche(vk) };
            interne(Interne::Ev(Ev::Saisie(Frappe {
                touche,
                mods,
                repete: false,
            })));
        }
        // Les touches de contrôle passent : Windows doit savoir qu'elles se relèvent.
        return if modif && !matches!(vk, VK_LWIN | VK_RWIN) {
            suite()
        } else {
            LRESULT(1)
        };
    }
    let i = WIN_MAJ_S.load(Ordering::Relaxed);
    if i != 0 && vk.0 == b'S' as u16 {
        let avalee = AVALEE.get();
        if !bas {
            AVALEE.set(false);
            return if avalee { LRESULT(1) } else { suite() };
        }
        if avalee {
            return LRESULT(1);
        }
        if win && t(VK_SHIFT) && !t(VK_CONTROL) && !t(VK_MENU) {
            AVALEE.set(true);
            // Une touche neutre : sans elle, relâcher Win ouvrirait le menu Démarrer.
            let mut e = INPUT {
                r#type: INPUT_KEYBOARD,
                ..Default::default()
            };
            e.Anonymous.ki = KEYBDINPUT {
                wVk: VIRTUAL_KEY(0xE8),
                ..Default::default()
            };
            let mut r = e;
            r.Anonymous.ki.dwFlags = KEYEVENTF_KEYUP;
            unsafe { SendInput(&[e, r], size_of::<INPUT>() as i32) };
            if let Some(a) = LISTE.get(i as usize - 1) {
                interne(Interne::Ev(Ev::Action(*a)));
            }
            return LRESULT(1);
        }
    }
    suite()
}
