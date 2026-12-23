//! Ce que Windows garde pour l'app : la touche Impr. écran, le lancement au démarrage, les
//! icônes du bureau et l'heure d'ici.

use super::{clavier, dossiers, registre, version};
use std::path::{Path, PathBuf};
use windows::core::{w, BOOL, PCWSTR};
use windows::Win32::Foundation::{FILETIME, HWND, LPARAM, SYSTEMTIME, WPARAM};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::System::Time::{
    FileTimeToSystemTime, SystemTimeToFileTime, SystemTimeToTzSpecificLocalTime,
};
use windows::Win32::UI::WindowsAndMessaging::*;

/// Millisecondes UTC vers l'heure d'ici, avec l'heure d'été de ce jour-là.
pub fn heure_d_ici(ms: i64) -> i64 {
    const ECART: i64 = 11_644_473_600_000;
    let t = ((ms + ECART).max(0) * 10_000) as u64;
    let f = FILETIME {
        dwLowDateTime: t as u32,
        dwHighDateTime: (t >> 32) as u32,
    };
    let (mut u, mut l, mut g) = (
        SYSTEMTIME::default(),
        SYSTEMTIME::default(),
        FILETIME::default(),
    );
    unsafe {
        let ok = FileTimeToSystemTime(&f, &mut u).is_ok()
            && SystemTimeToTzSpecificLocalTime(None, &u, &mut l).is_ok()
            && SystemTimeToFileTime(&l, &mut g).is_ok();
        if !ok {
            return ms;
        }
    }
    let t = (g.dwHighDateTime as u64) << 32 | g.dwLowDateTime as u64;
    (t / 10_000) as i64 - ECART
}

// ---------------------------------------------------------------- Impr. écran

const CLAVIER: &str = r"Control Panel\Keyboard";
const OUTIL_CAPTURE: &str = "PrintScreenKeyForSnippingEnabled";

/// La touche ouvre-t-elle l'outil de Windows ? Sans valeur, oui depuis Windows 11 23H2.
fn a_windows() -> bool {
    match registre::lit_nombre(
        registre::UTILISATEUR,
        &registre::a_nous(CLAVIER),
        OUTIL_CAPTURE,
    ) {
        Some(v) => v != 0,
        None => version() == 0 || version() >= 22631,
    }
}

/// Prend la touche, la rend, ou regarde seulement à qui elle est. Vrai si elle est à nous.
pub fn impr_ecran(centre: HWND, voulu: Option<bool>) -> bool {
    if let Some(oui) = voulu {
        registre::ecrit_nombre(&registre::a_nous(CLAVIER), OUTIL_CAPTURE, !oui as u32);
        previent();
    }
    let libre = !a_windows();
    clavier::impr_ecran(centre, libre) && libre
}

/// L'app s'en va : la touche retrouve l'outil de Windows.
pub fn rend_impr_ecran() {
    let c = registre::a_nous(CLAVIER);
    if registre::lit_nombre(registre::UTILISATEUR, &c, OUTIL_CAPTURE) == Some(0) {
        registre::ecrit_nombre(&c, OUTIL_CAPTURE, 1);
        previent();
    }
}

/// Le clavier a changé : Windows et ses fenêtres l'apprennent, comme depuis Paramètres. Dans un
/// fil à part, qu'une fenêtre bloquée ne retienne personne.
fn previent() {
    std::thread::spawn(|| unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            WPARAM(0),
            LPARAM(w!(r"Control Panel\Keyboard").as_ptr() as isize),
            SMTO_ABORTIFHUNG,
            1000,
            None,
        )
    });
}

// ---------------------------------------------------------------- démarrage

const LANCEMENT: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const PERMIS: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const NOM: &str = "BreezyShot";

fn commande(exe: &Path) -> String {
    format!("\"{}\" --discret", exe.display())
}

/// Vrai si l'app se lance avec Windows. Le gestionnaire des tâches peut l'en empêcher sans
/// retirer la valeur.
pub fn demarrage(voulu: Option<bool>) -> bool {
    let (run, permis) = (registre::a_nous(LANCEMENT), registre::a_nous(PERMIS));
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let c = commande(&exe);
    match voulu {
        Some(true) => {
            registre::efface_valeur(&permis, NOM);
            registre::ecrit_texte(&run, NOM, &c);
        }
        Some(false) => {
            registre::efface_valeur(&run, NOM);
            registre::efface_valeur(&permis, NOM);
        }
        None => {}
    }
    let Some(v) = registre::lit_texte(registre::UTILISATEUR, &run, NOM) else {
        return false;
    };
    // L'app a changé de place : la valeur suit.
    if v != c && voulu.is_none() {
        registre::ecrit_texte(&run, NOM, &c);
    }
    let bloque = registre::lit_octets(registre::UTILISATEUR, &permis, NOM)
        .and_then(|o| o.first().copied())
        .is_some_and(|b| b & 1 == 1);
    !bloque
}

/// Retire le lancement automatique s'il ouvre cet exe.
pub fn oublie_demarrage(exe: &Path) {
    let run = registre::a_nous(LANCEMENT);
    let v = registre::lit_texte(registre::UTILISATEUR, &run, NOM).unwrap_or_default();
    if v.to_lowercase()
        .contains(&exe.to_string_lossy().to_lowercase())
    {
        registre::efface_valeur(&run, NOM);
        registre::efface_valeur(&registre::a_nous(PERMIS), NOM);
    }
}

// ---------------------------------------------------------------- icônes du bureau

fn icones_du_bureau() -> Option<HWND> {
    unsafe extern "system" fn une(h: HWND, d: LPARAM) -> BOOL {
        let trouve = unsafe { &mut *(d.0 as *mut Option<HWND>) };
        *trouve = vue(h);
        trouve.is_none().into()
    }
    fn vue(h: HWND) -> Option<HWND> {
        unsafe { FindWindowExW(Some(h), None, w!("SHELLDLL_DefView"), None) }
            .ok()
            .filter(|h| !h.0.is_null())
    }
    let mut v = unsafe { FindWindowW(w!("Progman"), None) }
        .ok()
        .and_then(vue);
    if v.is_none() {
        unsafe {
            let _ = EnumWindows(Some(une), LPARAM(&mut v as *mut _ as isize));
        }
    }
    unsafe { FindWindowExW(Some(v?), None, w!("SysListView32"), PCWSTR::null()) }
        .ok()
        .filter(|h| !h.0.is_null())
}

/// Les icônes du bureau, cachées tant que ceci existe.
pub struct SansIcones(isize);

fn marque() -> PathBuf {
    dossiers().local.join("icones-cachees")
}

/// Rien à rendre si l'utilisateur cache déjà ses icônes.
pub fn sans_icones() -> Option<SansIcones> {
    let h = icones_du_bureau()?;
    unsafe {
        if !IsWindowVisible(h).as_bool() {
            return None;
        }
        // Si l'app s'arrêtait net, le lancement suivant rendrait les icônes.
        let m = marque();
        let _ = m.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(m, b"1");
        let _ = ShowWindow(h, SW_HIDE);
        // Le bureau sans icônes doit avoir été affiché.
        let _ = DwmFlush();
        let _ = DwmFlush();
    }
    Some(SansIcones(h.0 as isize))
}

impl Drop for SansIcones {
    fn drop(&mut self) {
        montre_icones(HWND(self.0 as *mut _));
    }
}
fn montre_icones(h: HWND) {
    unsafe {
        if IsWindow(Some(h)).as_bool() {
            let _ = ShowWindowAsync(h, SW_SHOWNOACTIVATE);
        }
    }
    let _ = std::fs::remove_file(marque());
}

/// Au lancement : des icônes cachées par un arrêt brutal reviennent.
pub fn rend_icones_oubliees() {
    if marque().exists() {
        match icones_du_bureau() {
            Some(h) => montre_icones(h),
            None => drop(std::fs::remove_file(marque())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn l_heure_d_ici_suit_le_fuseau() {
        // Un écart entier de quarts d'heure, à quatorze heures au plus.
        let ms = 1_790_000_000_123;
        let e = heure_d_ici(ms) - ms;
        assert!(e % 900_000 == 0 && e.abs() <= 14 * 3_600_000, "{e}");
    }

    #[test]
    fn demarrage_et_impr_ecran_dans_la_racine_d_essai() {
        if !super::super::essai() {
            return;
        }
        assert!(demarrage(Some(true)) && demarrage(None));
        // Le gestionnaire des tâches le bloque sans toucher à la valeur.
        let (run, permis) = (registre::a_nous(LANCEMENT), registre::a_nous(PERMIS));
        assert!(registre::ecrit_octets(&permis, NOM, &[3, 0, 0, 0]));
        assert!(!demarrage(None));
        assert!(demarrage(Some(true)));
        // Un ancien chemin est remis à jour.
        registre::ecrit_texte(&run, NOM, "\"C:\\ailleurs.exe\" --discret");
        assert!(demarrage(None));
        let v = registre::lit_texte(registre::UTILISATEUR, &run, NOM).unwrap();
        assert!(v.contains(&*std::env::current_exe().unwrap().to_string_lossy()));
        assert!(!demarrage(Some(false)) && !demarrage(None));

        let c = registre::a_nous(CLAVIER);
        registre::ecrit_nombre(&c, OUTIL_CAPTURE, 1);
        assert!(a_windows());
        registre::ecrit_nombre(&c, OUTIL_CAPTURE, 0);
        assert!(!a_windows());
        rend_impr_ecran();
        assert!(a_windows());
        registre::efface_cle(&registre::a_nous("Software"));
        registre::efface_cle(&c);
    }
}
