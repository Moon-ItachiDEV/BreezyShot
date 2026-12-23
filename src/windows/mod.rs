//! Tout ce qui parle à Windows. Le reste de l'app n'en sait rien.

mod clavier;
pub mod copie;
mod defile;
mod dialogues;
mod ecoute;
mod ecriture;
mod fenetre;
mod film;
pub mod gel;
mod glisser;
mod gpu;
mod hote;
mod icone;
mod installe;
mod lecture;
mod mp4;
mod peintre;
pub mod registre;
mod son;
mod systeme;

use crate::app::Ev;
use crate::modele::action::Action;
use crate::modele::fichiers::Dossiers;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Mutex, OnceLock};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, PostMessageW, MB_ICONERROR, WM_APP};

pub type Res<T> = windows::core::Result<T>;

/// Réveille la boucle : quelque chose attend dans la file.
pub const REVEIL: u32 = WM_APP + 1;
/// Une image vient d'être affichée : c'est le moment d'en préparer une autre.
pub const IMAGE: u32 = WM_APP + 2;
pub const ICONE: u32 = WM_APP + 3;
/// Un second lancement confie sa demande au premier.
pub const DEMANDE: usize = 0x4252_5A59;

/// Ce qui arrive au système depuis un autre fil, ou depuis lui-même.
pub enum Interne {
    Ev(Ev),
    /// Presse-papiers prêt à être rempli, par le fil qui tient la fenêtre.
    Copie(crate::app::Pour, copie::Prete, u32),
    Demande(Demande),
    /// L'icône de la zone de notification, à poser ; combien de fois elle a été refusée.
    Icone(u32),
    /// Impr. écran, que Windows n'a pas encore lâchée.
    ImprEcran(u32),
}

static FILE: Mutex<VecDeque<Interne>> = Mutex::new(VecDeque::new());
static CENTRE: AtomicIsize = AtomicIsize::new(0);

pub fn interne(i: Interne) {
    if let Ok(mut f) = FILE.lock() {
        f.push_back(i);
    }
    let h = CENTRE.load(Ordering::Acquire);
    if h != 0 {
        unsafe {
            let _ = PostMessageW(Some(HWND(h as *mut _)), REVEIL, WPARAM(0), LPARAM(0));
        }
    }
}

/// Dossier d'essai : tout est écrit dessous, les fenêtres restent capturables.
pub fn dossier_essai() -> Option<PathBuf> {
    static D: OnceLock<Option<PathBuf>> = OnceLock::new();
    D.get_or_init(|| {
        std::env::var_os("BREEZYSHOT_DOSSIER_ESSAI")
            .filter(|d| !d.is_empty())
            .map(PathBuf::from)
    })
    .clone()
}
pub fn essai() -> bool {
    dossier_essai().is_some()
}
/// Les fenêtres de l'app n'entrent pas dans les captures, sauf dans un essai qui les
/// photographie.
pub fn fenetres_exclues() -> bool {
    !essai() || std::env::var_os("BREEZYSHOT_ESSAI_EXCLUES").is_some()
}

/// Numéro de version de Windows (22000 : Windows 11).
pub fn version() -> u32 {
    static V: OnceLock<u32> = OnceLock::new();
    *V.get_or_init(|| {
        registre::lit_texte(
            registre::MACHINE,
            r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
            "CurrentBuildNumber",
        )
        .and_then(|t| t.parse().ok())
        .unwrap_or(0)
    })
}

pub fn large(t: &str) -> HSTRING {
    HSTRING::from(t)
}

/// Dossier connu de Windows.
pub fn connu(id: &windows::core::GUID) -> Option<PathBuf> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{SHGetKnownFolderPath, KNOWN_FOLDER_FLAG};
    unsafe {
        let p = SHGetKnownFolderPath(id, KNOWN_FOLDER_FLAG(0), None).ok()?;
        let t = p.to_string().ok();
        CoTaskMemFree(Some(p.0.cast()));
        t.map(PathBuf::from)
    }
}

pub fn dossiers() -> Dossiers {
    use windows::Win32::UI::Shell::*;
    if let Some(d) = dossier_essai() {
        return Dossiers {
            reglages: d.join("reglages"),
            local: d.join("local"),
            images: d.join("images"),
            temp: d.join("temp"),
        };
    }
    let profil = PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default());
    let prend = |id, repli: &str| connu(id).unwrap_or_else(|| profil.join(repli));
    Dossiers {
        reglages: prend(&FOLDERID_RoamingAppData, r"AppData\Roaming").join("BreezyShot"),
        local: prend(&FOLDERID_LocalAppData, r"AppData\Local").join("BreezyShot"),
        images: prend(&FOLDERID_Pictures, "Pictures").join("BreezyShot"),
        temp: std::env::temp_dir().join("BreezyShot"),
    }
}

/// Ce que demande la ligne de commande.
#[derive(Clone, Debug, PartialEq)]
pub enum Demande {
    /// Lancement à la main : la barre s'ouvre.
    Ouvre,
    /// Lancement automatique : rien ne se montre.
    Discret,
    Capture(Action),
    Fichier(PathBuf),
    Quitte,
    Desinstalle,
}

impl Demande {
    pub fn lit(args: &[String]) -> Demande {
        let mut a = args.iter();
        while let Some(t) = a.next() {
            match t.as_str() {
                "--discret" => return Demande::Discret,
                "--quitter" => return Demande::Quitte,
                "--desinstaller" => return Demande::Desinstalle,
                "--capturer" => {
                    if let Some(a) = a.next().and_then(|c| Action::de_cle(c)) {
                        return Demande::Capture(a);
                    }
                }
                t if t.to_lowercase().ends_with(".breezy") => {
                    let p = PathBuf::from(t);
                    let p = if p.is_absolute() {
                        p
                    } else {
                        std::env::current_dir().unwrap_or_default().join(p)
                    };
                    return Demande::Fichier(p);
                }
                _ => {}
            }
        }
        Demande::Ouvre
    }

    /// Aller-retour entre deux processus de l'app.
    pub fn ecrit(&self) -> String {
        match self {
            Demande::Ouvre => "ouvre".into(),
            Demande::Discret => "discret".into(),
            Demande::Capture(a) => format!("capture {}", a.cle()),
            Demande::Fichier(p) => format!("fichier {}", p.display()),
            Demande::Quitte => "quitte".into(),
            Demande::Desinstalle => "desinstalle".into(),
        }
    }
    pub fn relit(t: &str) -> Option<Demande> {
        let (c, r) = t.split_once(' ').unwrap_or((t, ""));
        Some(match c {
            "ouvre" => Demande::Ouvre,
            "discret" => Demande::Discret,
            "capture" => Demande::Capture(Action::de_cle(r)?),
            "fichier" => Demande::Fichier(PathBuf::from(r)),
            "quitte" => Demande::Quitte,
            "desinstalle" => Demande::Desinstalle,
            _ => return None,
        })
    }
}

/// Ce que fait ce processus : l'app, ou la fenêtre qui l'installe ou la retire.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    App,
    Installe,
    Retire,
}

pub fn lance() {
    use windows::Win32::UI::HiDpi::{
        SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    };
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let demande = Demande::lit(&args);
    let role = match demande {
        Demande::Desinstalle => Role::Retire,
        _ if installe::est_l_app() => Role::App,
        _ => Role::Installe,
    };
    if hote::confie(role, &demande) || demande == Demande::Quitte {
        return;
    }
    if let Err(e) = hote::vit(role, demande) {
        crate::journal::note(&format!("arret : {e}"));
        boite(&format!("BreezyShot n'a pas pu démarrer.\n{}", e.message()));
    }
}

fn boite(t: &str) {
    let t = large(t);
    unsafe {
        MessageBoxW(None, PCWSTR(t.as_ptr()), w!("BreezyShot"), MB_ICONERROR);
    }
}
