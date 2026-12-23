//! Installer, mettre à jour, retirer : une copie dans les programmes de l'utilisateur, un
//! raccourci, la clé de désinstallation et les fichiers `.breezy`. Rien d'autre n'est écrit,
//! et le retrait n'efface que cela.

use super::registre::{self, UTILISATEUR};
use super::{connu, dossier_essai, hote, interne, large, systeme, Interne, Res};
use crate::app::{Ev, EvInstallation};
use crate::modele::fichiers::{cause, version};
use crate::modele::temps;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows::core::{Interface, PCWSTR};
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;

pub const EXE: &str = "breezyshot.exe";
const PROGID: &str = "BreezyShot.Fichier";
const ARRET: Duration = Duration::from_secs(10);
const RESISTE: Duration = Duration::from_secs(6);

pub struct Places {
    dossier: PathBuf,
    pub exe: PathBuf,
    lien: PathBuf,
    temp: PathBuf,
    /// Si le dossier temporaire est sur un autre disque, l'exe retiré va ici.
    secours: PathBuf,
    cle: String,
    classes: String,
}

pub fn places() -> Places {
    let (programmes, menu, temp) = match dossier_essai() {
        Some(d) => (d.join("programmes"), d.join("menu"), d.join("temp")),
        None => {
            let local = connu(&FOLDERID_LocalAppData).unwrap_or_default();
            (
                connu(&FOLDERID_UserProgramFiles).unwrap_or_else(|| local.join("Programs")),
                connu(&FOLDERID_Programs).unwrap_or_default(),
                std::env::temp_dir(),
            )
        }
    };
    let dossier = programmes.join("BreezyShot");
    Places {
        exe: dossier.join(EXE),
        lien: menu.join("BreezyShot.lnk"),
        temp,
        secours: programmes.parent().unwrap_or(&programmes).to_path_buf(),
        cle: registre::a_nous(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\BreezyShot"),
        classes: registre::a_nous(r"Software\Classes"),
        dossier,
    }
}

/// Un exe d'un autre nom est l'installateur.
pub fn est_l_app() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|e| e.file_name().map(|n| n.eq_ignore_ascii_case(EXE)))
        .unwrap_or(false)
}

fn dit(e: EvInstallation) {
    interne(Interne::Ev(Ev::Installation(e)));
}

pub fn lance(retire: bool) {
    std::thread::spawn(move || {
        let debut = Instant::now();
        let r = std::panic::catch_unwind(|| if retire { ote() } else { pose() })
            .unwrap_or_else(|_| Err("Une erreur inattendue est survenue.".into()));
        crate::journal::note(&format!(
            "{} {} en {} ms",
            if retire { "retrait" } else { "installation" },
            if r.is_ok() { "faite" } else { "ratee" },
            debut.elapsed().as_millis()
        ));
        dit(match r {
            Ok(()) => EvInstallation::Finie,
            Err(c) => EvInstallation::Ratee(c),
        });
    });
}

// ---------------------------------------------------------------- outils

/// Recommence tant qu'un antivirus ou l'app qui se ferme tient le fichier.
pub fn insiste<T>(mut f: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    let debut = Instant::now();
    loop {
        match f() {
            Err(e)
                if matches!(e.raw_os_error(), Some(5 | 32 | 33)) && debut.elapsed() < RESISTE =>
            {
                std::thread::sleep(Duration::from_millis(100));
            }
            r => return r,
        }
    }
}

fn en_cours(exe: &Path) -> bool {
    std::fs::OpenOptions::new()
        .write(true)
        .open(exe)
        .is_err_and(|e| matches!(e.raw_os_error(), Some(5 | 32)))
}

/// Demande à l'app installée de se fermer, quelle que soit sa version.
fn arrete(exe: &Path) -> Result<(), String> {
    if !en_cours(exe) {
        return Ok(());
    }
    let debut = Instant::now();
    if let Ok(mut c) = std::process::Command::new(exe).arg("--quitter").spawn() {
        while c.try_wait().is_ok_and(|s| s.is_none()) && debut.elapsed() < ARRET {
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    while en_cours(exe) {
        if debut.elapsed() > ARRET {
            return Err("BreezyShot est encore ouvert. Fermez-le, puis réessayez.".into());
        }
        std::thread::sleep(Duration::from_millis(80));
    }
    Ok(())
}

pub fn libre(d: &Path) -> Option<u64> {
    let d = d.ancestors().find(|d| d.is_dir())?;
    let t = large(&d.to_string_lossy());
    let mut n = 0u64;
    unsafe { GetDiskFreeSpaceExW(PCWSTR(t.as_ptr()), Some(&mut n), None, None) }
        .ok()
        .map(|()| n)
}

struct Com(bool);
impl Com {
    fn new() -> Com {
        Com(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok())
    }
}
impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

fn raccourci(lien: &Path, exe: &Path) -> Res<()> {
    let _com = Com::new();
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let t = |p: &Path| large(&p.to_string_lossy());
        l.SetPath(PCWSTR(t(exe).as_ptr()))?;
        if let Some(d) = exe.parent() {
            l.SetWorkingDirectory(PCWSTR(t(d).as_ptr()))?;
        }
        l.SetDescription(PCWSTR(large("BreezyShot").as_ptr()))?;
        l.cast::<IPersistFile>()?
            .Save(PCWSTR(t(lien).as_ptr()), true)
    }
}
fn cible_du_raccourci(lien: &Path) -> Option<PathBuf> {
    let _com = Com::new();
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let t = large(&lien.to_string_lossy());
        l.cast::<IPersistFile>()
            .ok()?
            .Load(PCWSTR(t.as_ptr()), STGM_READ)
            .ok()?;
        let mut o = [0u16; 1024];
        l.GetPath(&mut o, std::ptr::null_mut(), 0).ok()?;
        let n = o.iter().position(|c| *c == 0).unwrap_or(o.len());
        Some(PathBuf::from(String::from_utf16_lossy(&o[..n])))
    }
}

fn meme(a: &str, b: &str) -> bool {
    let n = |t: &str| t.replace('/', "\\").to_lowercase();
    n(a) == n(b)
}
/// Un même fichier peut s'écrire de deux façons (`RUNNER~1`, un dossier déplacé).
fn meme_fichier(a: &Path, b: &Path) -> bool {
    let vrai = |p: &Path| std::fs::canonicalize(p).ok();
    meme(&a.to_string_lossy(), &b.to_string_lossy()) || vrai(a).is_some() && vrai(a) == vrai(b)
}
fn ouvre_avec(exe: &Path) -> String {
    format!("\"{}\" \"%1\"", exe.display())
}
fn types_changes() {
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}

// ---------------------------------------------------------------- poser

fn pose() -> Result<(), String> {
    let p = places();
    let posee = registre::lit_texte(UTILISATEUR, &p.cle, "DisplayVersion");
    let posee = posee.filter(|_| p.exe.exists());
    if let Some(v) = posee.filter(|v| version(v) > version(env!("CARGO_PKG_VERSION"))) {
        return Err(format!("La version {v}, plus récente, est déjà installée."));
    }
    let source = std::env::current_exe().map_err(|e| cause(&e, &p.dossier))?;
    let octets = std::fs::read(&source).map_err(|e| cause(&e, &p.dossier))?;
    let total = octets.len() as u64;
    dit(EvInstallation::Avance { fait: 0, total });
    let voulu = total + (32 << 20);
    if let Some(n) = libre(&p.dossier).filter(|n| *n < voulu) {
        let mo = (voulu - n).div_ceil(1 << 20);
        return Err(format!("Il manque {mo} Mo sur le disque."));
    }
    let erreur = |e: io::Error| cause(&e, &p.dossier);
    std::fs::create_dir_all(&p.dossier).map_err(erreur)?;
    // La copie est relue avant de prendre la place de l'ancienne.
    let neuf = p.dossier.join("breezyshot.exe.nouveau");
    let copie = || -> Result<(), String> {
        let mut f = std::fs::File::create(&neuf).map_err(erreur)?;
        let mut fait = 0;
        for b in octets.chunks(256 << 10) {
            f.write_all(b).map_err(erreur)?;
            fait += b.len() as u64;
            dit(EvInstallation::Avance { fait, total });
        }
        f.sync_all().map_err(erreur)?;
        drop(f);
        if insiste(|| std::fs::read(&neuf)).map_err(erreur)? != octets {
            return Err("La copie est abîmée. Réessayez.".into());
        }
        arrete(&p.exe)?;
        insiste(|| std::fs::rename(&neuf, &p.exe)).map_err(erreur)
    };
    if let Err(e) = copie() {
        let _ = std::fs::remove_file(&neuf);
        let _ = std::fs::remove_dir(&p.dossier);
        return Err(e);
    }
    if let Some(d) = p.lien.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    if let Err(e) = raccourci(&p.lien, &p.exe) {
        crate::journal::note(&format!("raccourci {:08x}", e.code().0));
    }
    inscrit(&p, total);
    ancien_cache();
    anciens_retraits(&p);
    Ok(())
}

fn inscrit(p: &Places, taille: u64) {
    let exe = p.exe.display();
    let retire = format!("\"{exe}\" --desinstaller");
    let d = temps::Date::ici(temps::maintenant());
    let textes = [
        ("DisplayName", "BreezyShot".to_string()),
        ("DisplayVersion", env!("CARGO_PKG_VERSION").to_string()),
        ("Publisher", "BreezyShot".to_string()),
        ("DisplayIcon", format!("\"{exe}\",0")),
        ("InstallLocation", p.dossier.display().to_string()),
        ("UninstallString", retire.clone()),
        ("QuietUninstallString", retire),
        (
            "InstallDate",
            format!("{:04}{:02}{:02}", d.an, d.mois, d.jour),
        ),
    ];
    for (n, v) in textes {
        registre::ecrit_texte(&p.cle, n, &v);
    }
    registre::ecrit_nombre(&p.cle, "NoModify", 1);
    registre::ecrit_nombre(&p.cle, "NoRepair", 1);
    registre::ecrit_nombre(&p.cle, "EstimatedSize", taille.div_ceil(1024) as u32);
    let c = &p.classes;
    for (cle, v) in [
        (format!(r"{c}\.breezy"), PROGID.to_string()),
        (format!(r"{c}\{PROGID}"), "Fichier BreezyShot".to_string()),
        (format!(r"{c}\{PROGID}\DefaultIcon"), format!("\"{exe}\",0")),
        (
            format!(r"{c}\{PROGID}\shell\open\command"),
            ouvre_avec(&p.exe),
        ),
    ] {
        registre::ecrit_texte(&cle, "", &v);
    }
    types_changes();
}

/// Les versions d'avant gardaient un navigateur entier en réserve : il ne sert plus.
fn ancien_cache() {
    if dossier_essai().is_some() {
        return;
    }
    if let Some(d) = connu(&FOLDERID_LocalAppData).map(|l| l.join("dev.breezyshot.desktop")) {
        let _ = std::fs::remove_dir_all(d.join("EBWebView"));
        let _ = std::fs::remove_dir(d);
    }
}

// ---------------------------------------------------------------- retirer

/// Un exe ne peut pas s'effacer lui-même : retiré, il attend dans le dossier temporaire.
const RETIRE: &str = "BreezyShot-desinstalle-";

fn anciens_retraits(p: &Places) {
    for d in [&p.temp, &p.secours] {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if n.starts_with(RETIRE) && n.ends_with(".exe") {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

fn ote() -> Result<(), String> {
    let p = places();
    // Tant que l'exe est là, on sait si le raccourci mène bien à lui.
    let lien_a_nous = cible_du_raccourci(&p.lien).is_some_and(|c| meme_fichier(&c, &p.exe));
    hote::ferme_l_app(ARRET)?;
    // L'exe part d'abord : s'il résiste, rien d'autre n'a bougé.
    if p.exe.exists() {
        let nom = format!("{RETIRE}{}.exe", std::process::id());
        let _ = std::fs::create_dir_all(&p.temp);
        insiste(|| {
            std::fs::rename(&p.exe, p.temp.join(&nom))
                .or_else(|_| std::fs::rename(&p.exe, p.secours.join(&nom)))
        })
        .map_err(|e| cause(&e, &p.dossier))?;
    }
    if lien_a_nous {
        let _ = std::fs::remove_file(&p.lien);
    }
    registre::efface_cle(&p.cle);
    let (c, ext) = (&p.classes, format!(r"{}\.breezy", p.classes));
    let ouvre = registre::lit_texte(
        UTILISATEUR,
        &format!(r"{c}\{PROGID}\shell\open\command"),
        "",
    );
    if ouvre.is_some_and(|o| meme(&o, &ouvre_avec(&p.exe))) {
        registre::efface_cle(&format!(r"{c}\{PROGID}"));
        if registre::lit_texte(UTILISATEUR, &ext, "").as_deref() == Some(PROGID) {
            registre::efface_cle(&ext);
        }
        types_changes();
    }
    systeme::oublie_demarrage(&p.exe);
    systeme::rend_impr_ecran();
    // Jamais un dossier qui contient autre chose.
    let _ = std::fs::remove_file(p.dossier.join("breezyshot.exe.nouveau"));
    let _ = std::fs::remove_dir(&p.dossier);
    Ok(())
}

/// Ouvre l'app installée : discrètement, ou sur une première capture.
pub fn ouvre(capture: bool) {
    use windows::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY};
    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
    }
    let p = places();
    let mut c = std::process::Command::new(&p.exe);
    // Sinon l'app tient le dossier de l'installateur (Téléchargements, clé USB) toute sa vie.
    c.current_dir(&p.dossier);
    if capture {
        c.args(["--capturer", "zone"]);
    } else {
        c.arg("--discret");
    }
    if let Err(e) = c.spawn() {
        crate::journal::note(&format!("lancement {}", e.raw_os_error().unwrap_or(0)));
    }
}
