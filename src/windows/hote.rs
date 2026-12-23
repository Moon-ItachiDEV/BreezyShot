//! La boucle : range ce qui arrive de Windows, le donne à l'app, exécute ce qu'elle demande,
//! et dessine les fenêtres qui ont changé, au rythme de l'écran.

use super::clavier::{self, ID_ECHAP, ID_ENTREE, ID_IMPR};
use super::defile::Defile;
use super::ecriture::Ecriture;
use super::fenetre::{self, Arrivee, Fenetre};
use super::film::{self, Film};
use super::gpu::Gpu;
use super::peintre::Peintre;
use super::*;
use crate::app::{
    App, Effet, Ev, EvDefile, EvFilm, Fen, Genre, OrdreDefile, OrdreFilm, Pour, Systeme,
};
use crate::geo::{pt, Pt, Rect};
use crate::ui::{Curseur, Entrees, Touche};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, AtomicUsize};
use std::sync::Arc;
use std::time::Instant;
use windows::core::BOOL;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::SetProcessWorkingSetSizeEx;
use windows::Win32::System::Ole::OleInitialize;
use windows::Win32::System::RemoteDesktop::{
    WTSRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION,
};
use windows::Win32::System::Threading::{CreateMutexW, GetCurrentProcess};
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_LBUTTON, VK_MBUTTON, VK_SPACE};
use windows::Win32::UI::WindowsAndMessaging::*;

/// Ce que la procédure des fenêtres lit sans déranger l'app.
#[derive(Clone, Default)]
struct Etat {
    k: f32,
    curseur: Curseur,
    mini: Option<(f32, f32)>,
    prend: bool,
    poignees: Vec<Rect>,
    actives: Vec<Rect>,
}

type Modale = Box<dyn FnOnce()>;

thread_local! {
    static HOTE: RefCell<Option<Hote>> = const { RefCell::new(None) };
    static ARRIVEES: RefCell<VecDeque<(Fen, Arrivee)>> = const { RefCell::new(VecDeque::new()) };
    static ETATS: RefCell<HashMap<Fen, Etat>> = RefCell::default();
    static BARRE_DES_TACHES: Cell<u32> = const { Cell::new(0) };
}

fn etat<T>(f: Fen, d: T, g: impl FnOnce(&Etat) -> T) -> T {
    ETATS.with(|e| e.borrow().get(&f).map(g).unwrap_or(d))
}
pub fn echelle_de(f: Fen) -> f32 {
    etat(f, 1.0, |e| e.k)
}
pub fn curseur_de(f: Fen) -> Curseur {
    etat(f, Curseur::Fleche, |e| e.curseur)
}
pub fn mini_de(f: Fen) -> Option<(f32, f32)> {
    etat(f, None, |e| e.mini)
}
pub fn prend_clavier(f: Fen) -> bool {
    etat(f, false, |e| e.prend)
}
/// Cet endroit déplace la fenêtre : un vide de sa barre de titre.
pub fn poignee(f: Fen, p: Pt) -> bool {
    etat(f, false, |e| {
        e.poignees.iter().any(|r| r.contient(p)) && !e.actives.iter().any(|r| r.contient(p))
    })
}
pub fn devant(f: Fen) {
    HOTE.with(|h| {
        if let Ok(h) = h.try_borrow() {
            if let Some(w) = h.as_ref().and_then(|h| h.fenetres.get(&f)) {
                w.devant();
            }
        }
    });
}

pub fn arrive(f: Fen, a: Arrivee) {
    ARRIVEES.with(|q| q.borrow_mut().push_back((f, a)));
    tourne();
}

/// Traite tout ce qui attend. Sans effet si l'app est déjà en train de le faire.
pub fn tourne() {
    loop {
        let m = HOTE.with(|h| match h.try_borrow_mut() {
            Ok(mut h) => h.as_mut().and_then(|h| h.vide()),
            Err(_) => None,
        });
        match m {
            Some(m) => m(),
            None => return,
        }
    }
}

// ---------------------------------------------------------------- une seule app

const CLASSE: PCWSTR = w!("BreezyShotCentre");

fn nom_unique(role: Role) -> String {
    let nom = match dossier_essai() {
        Some(d) => format!("BreezyShot-essai-{:x}", crate::ui::id(d)),
        None => "BreezyShot-1".into(),
    };
    match role {
        Role::App => nom,
        _ => format!("{nom}-installateur"),
    }
}

/// Envoie une demande à une autre fenêtre de l'app.
unsafe fn envoie(h: HWND, d: &Demande) {
    let mut p = 0;
    unsafe {
        GetWindowThreadProcessId(h, Some(&mut p));
        let _ = AllowSetForegroundWindow(p);
        let t: Vec<u16> = d.ecrit().encode_utf16().collect();
        let c = COPYDATASTRUCT {
            dwData: DEMANDE,
            cbData: (t.len() * 2) as u32,
            lpData: t.as_ptr() as *mut _,
        };
        let mut r = 0;
        let c = LPARAM(&c as *const _ as isize);
        SendMessageTimeoutW(
            h,
            WM_COPYDATA,
            WPARAM(0),
            c,
            SMTO_ABORTIFHUNG,
            3000,
            Some(&mut r),
        );
    }
}

/// Demande à l'app ouverte de se fermer, et attend qu'elle le soit.
pub fn ferme_l_app(max: std::time::Duration) -> Result<(), String> {
    let nom = large(&nom_unique(Role::App));
    let debut = Instant::now();
    let mut dit = false;
    while let Ok(h) = unsafe { FindWindowW(CLASSE, PCWSTR(nom.as_ptr())) } {
        if !std::mem::replace(&mut dit, true) {
            unsafe { envoie(h, &Demande::Quitte) };
        }
        if debut.elapsed() > max {
            return Err("BreezyShot est encore ouvert. Fermez-le, puis réessayez.".into());
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    Ok(())
}

/// Donne la demande à l'app déjà lancée. Vrai si elle l'a prise.
pub fn confie(role: Role, d: &Demande) -> bool {
    unsafe {
        let nom = large(&nom_unique(role));
        let premier = match CreateMutexW(None, false, PCWSTR(nom.as_ptr())) {
            // Jamais refermé : Windows le rend à la fin du processus.
            Ok(_) => GetLastError() != ERROR_ALREADY_EXISTS,
            Err(_) => false,
        };
        if premier {
            return false;
        }
        let debut = Instant::now();
        loop {
            if let Ok(h) = FindWindowW(CLASSE, PCWSTR(nom.as_ptr())) {
                envoie(h, d);
                return true;
            }
            if debut.elapsed().as_secs() >= 4 {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
    }
}

// ---------------------------------------------------------------- l'hôte

struct Hote {
    role: Role,
    app: App,
    gpu: Gpu,
    peintre: Peintre,
    ecriture: Ecriture,
    centre: HWND,
    fenetres: BTreeMap<Fen, Fenetre>,
    modales: VecDeque<Modale>,
    /// La fenêtre à qui rendre le clavier après un choix sur l'écran figé.
    avant: Option<HWND>,
    debut: Instant,
    recue: Instant,
    cadence: Arc<Cadence>,
    film: Option<Film>,
    defile: Option<Defile>,
    /// Impr. écran demandée à Windows, réponse attendue.
    impr_ecran: Option<bool>,
}

/// Ce qui se copie ou s'écrit en ce moment.
static TRAVAUX: AtomicUsize = AtomicUsize::new(0);

/// Hors de l'interface ; la réponse revient toujours, même si le travail s'arrête net.
fn travaille(f: impl FnOnce() -> Interne + Send + 'static) {
    TRAVAUX.fetch_add(1, Ordering::AcqRel);
    std::thread::spawn(move || {
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
        interne(r.unwrap_or(Interne::Ev(Ev::Interrompu)));
        TRAVAUX.fetch_sub(1, Ordering::AcqRel);
    });
}
fn plus_tard(ms: u64, i: Interne) {
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(ms));
        interne(i);
    });
}

/// Un fil attend chaque image affichée par Windows, seulement quand quelque chose bouge.
#[derive(Default)]
struct Cadence {
    marche: AtomicBool,
    en_vol: AtomicBool,
}

impl Cadence {
    fn lance(h: HWND) -> (Arc<Cadence>, std::thread::Thread) {
        let c = Arc::new(Cadence::default());
        let (d, h) = (c.clone(), h.0 as isize);
        let t = std::thread::spawn(move || loop {
            if !d.marche.load(Ordering::Acquire) {
                std::thread::park();
                continue;
            }
            let t = Instant::now();
            let ok = unsafe { DwmFlush() }.is_ok();
            // Sans composition (session distante), l'attente ne dure rien.
            if !ok || t.elapsed().as_micros() < 500 {
                std::thread::sleep(std::time::Duration::from_millis(8));
            }
            if !d.en_vol.swap(true, Ordering::AcqRel) {
                unsafe {
                    let _ = PostMessageW(Some(HWND(h as *mut _)), IMAGE, WPARAM(0), LPARAM(0));
                }
            }
        });
        (c, t.thread().clone())
    }
}

thread_local! {
    static FIL_CADENCE: RefCell<Option<std::thread::Thread>> = const { RefCell::new(None) };
}

pub fn systeme() -> Systeme {
    const PERSO: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    let lit = |n| registre::lit_nombre(registre::UTILISATEUR, PERSO, n);
    let mut anime = BOOL(1);
    let mut c = HIGHCONTRASTW {
        cbSize: size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    unsafe {
        let z = SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0);
        let _ = SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&mut anime as *mut BOOL).cast()),
            z,
        );
        let _ = SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            c.cbSize,
            Some((&mut c as *mut HIGHCONTRASTW).cast()),
            z,
        );
    }
    Systeme {
        sombre: lit("AppsUseLightTheme") == Some(0),
        transparence: lit("EnableTransparency") != Some(0),
        anime: anime.as_bool(),
        contraste: c.dwFlags.contains(HCF_HIGHCONTRASTON),
    }
}

pub fn vit(role: Role, demande: Demande) -> Res<()> {
    let depart = Instant::now();
    unsafe {
        let _ = OleInitialize(None);
        let m = GetModuleHandleW(None)?;
        fenetre::inscrit()?;
        let c = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(procedure),
            hInstance: m.into(),
            lpszClassName: CLASSE,
            ..Default::default()
        };
        RegisterClassExW(&c);
        let nom = large(&nom_unique(role));
        let titre = PCWSTR(nom.as_ptr());
        let centre = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            CLASSE,
            titre,
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(m.into()),
            None,
        )?;
        CENTRE.store(centre.0 as isize, Ordering::Release);
        BARRE_DES_TACHES.set(RegisterWindowMessageW(w!("TaskbarCreated")));

        let _ = crate::modele::temps::ICI.set(systeme::heure_d_ici);
        let d = dossiers();
        crate::journal::ouvre(&d.journal());
        std::panic::set_hook(Box::new(|p| {
            let l = p.location().map(|l| format!("{}:{}", l.file(), l.line()));
            crate::journal::note(&format!("panique {}", l.unwrap_or_default()));
        }));
        let gpu = Gpu::new()?;
        let peintre = Peintre::new(&gpu)?;
        let app = App::new(d, systeme(), gel::ecrans());
        let (cadence, fil) = Cadence::lance(centre);
        FIL_CADENCE.with(|f| *f.borrow_mut() = Some(fil));
        crate::journal::note(&format!(
            "demarre {} windows {} rendu {} en {} ms",
            env!("CARGO_PKG_VERSION"),
            version(),
            if gpu.logiciel { "logiciel" } else { "carte" },
            depart.elapsed().as_millis()
        ));
        let mut h = Hote {
            role,
            app,
            gpu,
            peintre,
            ecriture: Ecriture::new()?,
            centre,
            fenetres: BTreeMap::new(),
            modales: VecDeque::new(),
            avant: None,
            debut: Instant::now(),
            recue: Instant::now(),
            cadence,
            film: None,
            defile: None,
            impr_ecran: None,
        };
        h.app.temps = h.temps();
        if role == Role::App {
            h.app.demarre();
            let films = h.app.dossier_films();
            std::thread::spawn(move || {
                systeme::rend_icones_oubliees();
                film::menage(&films);
            });
        } else {
            h.app.ouvre_installateur(role == Role::Retire);
        }
        HOTE.with(|x| *x.borrow_mut() = Some(h));
        if role == Role::App {
            interne(Interne::Icone(0));
            // Un film s'arrête quand la session se verrouille.
            let _ = WTSRegisterSessionNotification(centre, NOTIFY_FOR_THIS_SESSION);
            interne(Interne::Demande(demande));
        }
        tourne();
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
            tourne();
        }
        icone::retire(centre);
        let fini = HOTE.with(|x| x.borrow_mut().take());
        drop(fini);
        // Un fichier qui s'écrit encore va jusqu'au bout.
        let t = Instant::now();
        while TRAVAUX.load(Ordering::Acquire) > 0 && t.elapsed().as_secs() < 3 {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
    Ok(())
}

unsafe extern "system" fn procedure(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        REVEIL => tourne(),
        IMAGE => {
            HOTE.with(|x| {
                if let Ok(mut x) = x.try_borrow_mut() {
                    if let Some(x) = x.as_mut() {
                        x.cadence.en_vol.store(false, Ordering::Release);
                        x.image();
                    }
                }
            });
            tourne();
        }
        WM_TIMER => {
            unsafe {
                let _ = KillTimer(Some(h), w.0);
            }
            HOTE.with(|x| {
                if let Ok(mut x) = x.try_borrow_mut() {
                    if let Some(x) = x.as_mut() {
                        x.image();
                    }
                }
            });
            tourne();
        }
        WM_HOTKEY => {
            let i = w.0 as i32;
            match i {
                ID_ECHAP => interne(Interne::Ev(Ev::Echap)),
                ID_ENTREE => interne(Interne::Ev(Ev::Entree)),
                ID_IMPR => interne(Interne::Ev(Ev::ToucheImpr)),
                i => {
                    if let Some(a) = clavier::action(i) {
                        interne(Interne::Ev(Ev::Action(a)));
                    }
                }
            }
            tourne();
        }
        ICONE => {
            let e = (l.0 & 0xFFFF) as u32;
            let (x, y) = (
                ((w.0 & 0xFFFF) as i16) as i32,
                (((w.0 >> 16) & 0xFFFF) as i16) as i32,
            );
            // Clic gauche ou clavier : 0x400 et 0x401 ; clic droit : menu contextuel.
            if e == 0x400 || e == 0x401 || e == WM_CONTEXTMENU {
                interne(Interne::Ev(Ev::Icone { x, y }));
                tourne();
            }
        }
        WM_COPYDATA => {
            let c = unsafe { &*(l.0 as *const COPYDATASTRUCT) };
            if c.dwData == DEMANDE && c.cbData < 70_000 && !c.lpData.is_null() {
                let t = unsafe {
                    std::slice::from_raw_parts(c.lpData as *const u16, c.cbData as usize / 2)
                };
                if let Some(d) = Demande::relit(&String::from_utf16_lossy(t)) {
                    interne(Interne::Demande(d));
                }
            }
            return LRESULT(1);
        }
        WM_WTSSESSION_CHANGE if w.0 as u32 == WTS_SESSION_LOCK => {
            interne(Interne::Ev(Ev::Verrouillee));
            tourne();
        }
        WM_DISPLAYCHANGE | WM_DPICHANGED => {
            interne(Interne::Ev(Ev::Ecrans(gel::ecrans())));
        }
        WM_SETTINGCHANGE | WM_DWMCOLORIZATIONCOLORCHANGED => {
            interne(Interne::Ev(Ev::Systeme(systeme())));
            interne(Interne::Ev(Ev::Ecrans(gel::ecrans())));
        }
        WM_QUERYENDSESSION => return LRESULT(1),
        m if m == WM_ENDSESSION && w.0 != 0
            || m == WM_POWERBROADCAST && w.0 == PBT_APMSUSPEND as usize =>
        {
            // La session se ferme : un film en cours est d'abord terminé.
            let f = HOTE.with(|x| {
                let mut x = x.try_borrow_mut().ok()?;
                let x = x.as_mut()?;
                if m == WM_ENDSESSION {
                    x.app.solde();
                } else {
                    // Un décompte en cours ne doit pas survivre à son film.
                    x.app.recoit(Ev::Verrouillee);
                }
                x.film.take()
            });
            drop(f);
        }
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        m if m != 0 && m == BARRE_DES_TACHES.get() => {
            interne(Interne::Icone(0));
            tourne();
        }
        _ => return unsafe { DefWindowProcW(h, m, w, l) },
    }
    LRESULT(0)
}

impl Hote {
    fn temps(&self) -> f64 {
        self.debut.elapsed().as_secs_f64()
    }

    /// Une étape à la fois jusqu'au calme ; rend ce qui doit tourner hors de l'app.
    fn vide(&mut self) -> Option<Modale> {
        for _ in 0..10_000 {
            if let Some(m) = self.modales.pop_front() {
                return Some(m);
            }
            self.app.temps = self.temps();
            let effets = std::mem::take(&mut self.app.effets);
            if !effets.is_empty() {
                for e in effets {
                    self.effet(e);
                }
                continue;
            }
            let i = FILE.lock().ok().and_then(|mut f| f.pop_front());
            if let Some(i) = i {
                self.interne(i);
                continue;
            }
            let a = ARRIVEES.with(|q| q.borrow_mut().pop_front());
            if let Some((f, a)) = a {
                self.arrivee(f, a);
                continue;
            }
            if !self.dessine() {
                break;
            }
        }
        self.regle_cadence();
        None
    }

    fn interne(&mut self, i: Interne) {
        match i {
            Interne::Ev(ev) => {
                if matches!(ev, Ev::Action(_) | Ev::ToucheImpr) {
                    self.recue = Instant::now();
                    self.app.pointeur = gel::pointeur();
                }
                // Le moteur a fini : son fil s'arrête.
                if matches!(ev, Ev::Film(EvFilm::Fini(_) | EvFilm::Rate(_))) {
                    self.film = None;
                }
                if matches!(ev, Ev::Defile(EvDefile::Fini(_))) {
                    self.defile = None;
                }
                self.app.recoit(ev);
            }
            Interne::Copie(pour, prete, essais) => match copie::pose(self.centre, &prete) {
                Ok(true) => self.app.recoit(Ev::Copie(pour, Ok(()))),
                Ok(false) if essais < 25 => {
                    plus_tard(40, Interne::Copie(pour, prete, essais + 1));
                }
                Ok(false) => self
                    .app
                    .recoit(Ev::Copie(pour, Err("Le presse-papiers est occupé.".into()))),
                Err(e) => self.app.recoit(Ev::Copie(pour, Err(e))),
            },
            Interne::Icone(essais) => {
                // À l'ouverture de la session, la barre des tâches n'est pas toujours prête.
                if !icone::pose(self.centre) && essais < 20 {
                    plus_tard(3000, Interne::Icone(essais + 1));
                }
            }
            Interne::ImprEcran(essais) if self.impr_ecran == Some(true) => {
                self.reprend_impr_ecran(essais);
            }
            Interne::ImprEcran(_) => {}
            Interne::Demande(_) if self.role != Role::App => {
                self.effet(Effet::Devant(Fen::Installateur));
            }
            Interne::Demande(d) => {
                self.recue = Instant::now();
                self.app.pointeur = gel::pointeur();
                match d {
                    Demande::Ouvre => self.app.recoit(Ev::Relance),
                    Demande::Capture(a) => self.app.recoit(Ev::Action(a)),
                    Demande::Fichier(p) => self.app.recoit(Ev::Ouvre(p)),
                    // L'installateur attend : pas de question.
                    Demande::Quitte => self.app.quitte(),
                    Demande::Discret | Demande::Desinstalle => {}
                }
            }
        }
    }

    // ------------------------------------------------------------ entrées

    fn entrees(&self, f: Fen) -> Entrees {
        let w = self.fenetres.get(&f);
        Entrees {
            souris: w.and_then(|w| w.souris),
            bouton: w.is_some_and(|w| w.bouton),
            milieu: w.is_some_and(|w| w.milieu) && clavier::tenue(VK_MBUTTON),
            mods: clavier::mods(),
            espace: clavier::tenue(VK_SPACE),
            actif: w.is_some_and(|w| unsafe { GetForegroundWindow() } == w.hwnd),
            agrandie: w.is_some_and(|w| unsafe { IsZoomed(w.hwnd) }.as_bool()),
            temps: self.temps(),
            ..Entrees::default()
        }
    }

    /// Une passe pour un événement : l'app réagit, l'image viendra ensuite.
    fn passe(&mut self, f: Fen, e: Entrees) {
        if !self.fenetres.contains_key(&f) {
            return;
        }
        let p = self.app.peindre(f, e, &self.ecriture);
        if let Some(t) = p.copie {
            self.effet(Effet::Copie(Pour::Rien, crate::app::Contenu::Texte(t)));
        }
        self.app.sales.insert(f);
    }

    fn arrivee(&mut self, f: Fen, a: Arrivee) {
        let Some(w) = self.fenetres.get_mut(&f) else {
            return;
        };
        if let Arrivee::Souris { appui, relache, .. } = a {
            // Pris ou lâché en plein mouvement : c'est là où était la souris qui compte.
            self.app.pointeur = if appui || relache {
                gel::pointeur_du_message()
            } else {
                gel::pointeur()
            };
        }
        match a {
            Arrivee::Souris {
                en,
                appui,
                relache,
                double,
                droit,
            } => {
                w.souris = en;
                if appui {
                    w.bouton = true;
                } else if w.bouton && !relache && !clavier::tenue(VK_LBUTTON) {
                    // Le relâchement nous a échappé (fenêtre d'une autre app par-dessus).
                    w.bouton = false;
                    let e = Entrees {
                        relache: true,
                        perdu: true,
                        bouton: false,
                        ..self.entrees(f)
                    };
                    self.passe(f, e);
                    return;
                }
                if !appui && !relache && !droit {
                    let trace = w.bouton || w.milieu;
                    self.app.sales.insert(f);
                    if trace {
                        let e = self.entrees(f);
                        self.passe(f, e);
                    }
                    return;
                }
                if relache {
                    w.bouton = false;
                }
                let e = Entrees {
                    appui,
                    relache,
                    double,
                    droit,
                    ..self.entrees(f)
                };
                self.passe(f, e);
            }
            Arrivee::Milieu(en, tenu) => {
                (w.souris, w.milieu) = (Some(en), tenu);
                let e = self.entrees(f);
                self.passe(f, e);
            }
            Arrivee::Molette(m) => {
                let e = Entrees {
                    molette: m,
                    ..self.entrees(f)
                };
                self.passe(f, e);
            }
            Arrivee::Frappe(x) => {
                let colle = (x.touche == Touche::Car('V') && x.mods.ctrl && !x.mods.alt
                    || x.touche == Touche::Inser && x.mods.maj)
                    .then(|| copie::texte(self.centre))
                    .flatten();
                let e = Entrees {
                    frappes: vec![x],
                    colle,
                    ..self.entrees(f)
                };
                self.passe(f, e);
            }
            Arrivee::Saisie(t) => {
                let e = Entrees {
                    saisie: t,
                    ..self.entrees(f)
                };
                self.passe(f, e);
            }
            Arrivee::Focus(oui) => {
                self.app.sales.insert(f);
                if !oui {
                    let d = unsafe { GetForegroundWindow() };
                    let voile = |f: &Fen| matches!(f, Fen::Voile(_));
                    // D'un écran figé à l'autre, le choix continue.
                    if voile(&f) && self.fenetres.iter().any(|(g, w)| voile(g) && w.est(d)) {
                        return;
                    }
                    self.app.recoit(Ev::FocusPerdu(f));
                }
            }
            Arrivee::Place(r, k) => {
                if r.vide() || (w.pose.r == r && w.pose.k == k) {
                    return;
                }
                w.pose.r = r;
                w.pose.k = k;
                let _ = w.surface.taille(r.l as u32, r.h as u32);
                w.rendu = 0.0;
                ETATS.with(|e| {
                    if let Some(e) = e.borrow_mut().get_mut(&f) {
                        e.k = k;
                    }
                });
                self.app.recoit(Ev::Deplacee(f, r, k));
            }
            Arrivee::Ferme => self.app.recoit(Ev::FermeDemande(f)),
            Arrivee::Redessine => {
                self.app.sales.insert(f);
            }
        }
    }

    // ------------------------------------------------------------ dessin

    /// Dessine les fenêtres qui ont changé, au plus une fois par image affichée. Vrai si
    /// quelque chose a été dessiné : l'app a pu demander une suite.
    fn dessine(&mut self) -> bool {
        const IMAGE_S: f64 = 1.0 / 250.0;
        let t = self.temps();
        let l: Vec<Fen> = self
            .fenetres
            .iter()
            .filter(|(f, w)| {
                let du = self.app.sales.contains(f) || w.reveil.is_some_and(|r| r <= t);
                du && (!w.visible || t - w.rendu >= IMAGE_S)
            })
            .map(|(f, _)| *f)
            .collect();
        for f in &l {
            self.rend(*f);
        }
        !l.is_empty()
    }

    /// L'écran vient d'afficher : tout ce qui bouge avance d'une image.
    fn image(&mut self) {
        let l: Vec<Fen> = self
            .fenetres
            .iter()
            .filter(|(_, w)| w.anime)
            .map(|(f, _)| *f)
            .collect();
        for f in l {
            self.app.sales.insert(f);
            if let Some(w) = self.fenetres.get_mut(&f) {
                w.rendu = 0.0;
            }
        }
        for f in self.app.sales.clone() {
            if let Some(w) = self.fenetres.get_mut(&f) {
                w.rendu = 0.0;
            }
        }
    }

    fn rend(&mut self, f: Fen) {
        let e = self.entrees(f);
        let dedans = e.souris.is_some();
        let p = self.app.peindre(f, e, &self.ecriture);
        if let Some(t) = p.copie {
            self.effet(Effet::Copie(Pour::Rien, crate::app::Contenu::Texte(t)));
        }
        let Some(w) = self.fenetres.get_mut(&f) else {
            return;
        };
        let r = {
            let peintre = &mut self.peintre;
            let dc = peintre.dc.clone();
            w.surface.dessine(&dc, || peintre.peindre(&p.toile.cmds))
        };
        // L'heure de la fin : un dessin plus long qu'une image ne doit pas en rappeler un autre
        // avant que Windows ait eu la parole.
        w.rendu = self.debut.elapsed().as_secs_f64();
        w.anime = p.anime;
        w.reveil = p.reveil;
        w.solides(&p.solides);
        if w.curseur != p.curseur && dedans {
            fenetre::pose_curseur(p.curseur);
        }
        w.curseur = p.curseur;
        ETATS.with(|e| {
            if let Some(e) = e.borrow_mut().get_mut(&f) {
                e.curseur = p.curseur;
                e.poignees = p.poignees;
                e.actives = p.actives;
            }
        });
        if !w.visible {
            let prend = matches!(w.pose.genre, Genre::Voile | Genre::Popup | Genre::Cadre);
            w.montre(prend);
            if matches!(f, Fen::Voile(_)) {
                crate::journal::note(&format!(
                    "voile montre {} ms",
                    self.recue.elapsed().as_millis()
                ));
            }
        }
        if let Err(e) = r {
            crate::journal::note(&format!("dessin {f:?} {:08x}", e.code().0));
            if self.gpu.perdue() {
                self.refait_carte();
                // Les écrans figés étaient sur l'ancienne carte.
                self.app.annule();
            }
        }
        self.peintre.range(240);
    }

    /// La carte graphique a disparu (pilote mis à jour, écran distant) : tout est refait.
    fn refait_carte(&mut self) {
        let Ok(g) = Gpu::new() else { return };
        let Ok(p) = Peintre::new(&g) else { return };
        self.gpu = g;
        self.peintre = p;
        for (f, w) in &mut self.fenetres {
            let (l, h) = (w.pose.r.l as u32, w.pose.r.h as u32);
            if w.surface.refait(&self.gpu, w.hwnd, l, h).is_ok() {
                w.rendu = 0.0;
                self.app.sales.insert(*f);
            }
        }
    }

    fn regle_cadence(&mut self) {
        let t = self.temps();
        let bouge = self
            .fenetres
            .iter()
            .any(|(f, w)| w.anime || self.app.sales.contains(f));
        let avant = self.cadence.marche.swap(bouge, Ordering::AcqRel);
        if bouge && !avant {
            FIL_CADENCE.with(|f| {
                if let Some(f) = f.borrow().as_ref() {
                    f.unpark();
                }
            });
        }
        if !bouge {
            let prochain = self
                .fenetres
                .values()
                .filter_map(|w| w.reveil)
                .fold(f64::INFINITY, f64::min);
            if prochain.is_finite() {
                let ms = ((prochain - t) * 1000.0).ceil().clamp(1.0, 3.6e6) as u32;
                unsafe {
                    SetTimer(Some(self.centre), 1, ms, None);
                }
            }
        }
    }

    // ------------------------------------------------------------ effets

    fn effet(&mut self, e: Effet) {
        match e {
            Effet::Ouvre(f, pose) => {
                let prend = matches!(pose.genre, Genre::Voile | Genre::Popup);
                if prend {
                    let d = unsafe { GetForegroundWindow() };
                    if !self.fenetres.values().any(|w| w.est(d)) {
                        self.avant = Some(d);
                    }
                }
                // Encore là (barre ouverte sur un autre écran, voile qui s'envole) : elle resert.
                if let Some(w) = self.fenetres.get_mut(&f) {
                    let _ = w.surface.taille(pose.r.l as u32, pose.r.h as u32);
                    ETATS.with(|e| {
                        if let Some(e) = e.borrow_mut().get_mut(&f) {
                            e.k = pose.k;
                        }
                    });
                    w.place(pose);
                    w.rendu = 0.0;
                    if prend {
                        w.devant();
                    }
                    self.app.sales.insert(f);
                    return;
                }
                let e = Etat {
                    k: pose.k,
                    mini: pose.min,
                    prend: matches!(pose.genre, Genre::Popup | Genre::Epingle),
                    ..Etat::default()
                };
                ETATS.with(|x| x.borrow_mut().insert(f, e));
                if self.gpu.perdue() {
                    self.refait_carte();
                }
                match Fenetre::new(&self.gpu, f, pose, None) {
                    Ok(w) => {
                        self.fenetres.insert(f, w);
                        self.app.sales.insert(f);
                    }
                    Err(e) => {
                        crate::journal::note(&format!("fenetre {f:?} {:08x}", e.code().0));
                        self.app.recoit(Ev::FermeDemande(f));
                    }
                }
            }
            Effet::Place(f, pose) => {
                if let Some(w) = self.fenetres.get_mut(&f) {
                    if pose.genre == Genre::Epingle {
                        let (de, vers) = (&w.pose, &pose);
                        let (dx, dy) = ((de.r.x - vers.r.x) as f32, (de.r.y - vers.r.y) as f32);
                        // La souris reste au même point du bureau.
                        w.souris = w
                            .souris
                            .map(|s| pt((s.x * de.k + dx) / vers.k, (s.y * de.k + dy) / vers.k));
                        if (de.r.l, de.r.h) != (vers.r.l, vers.r.h) {
                            // Juste après une image de Windows : la nouvelle place et le nouveau
                            // dessin tombent dans la suivante.
                            let _ = unsafe { DwmFlush() };
                        }
                    }
                    let _ = w.surface.taille(pose.r.l as u32, pose.r.h as u32);
                    ETATS.with(|e| {
                        if let Some(e) = e.borrow_mut().get_mut(&f) {
                            e.k = pose.k;
                        }
                    });
                    w.place(pose);
                    w.rendu = 0.0;
                }
            }
            Effet::Ferme(f) => {
                let etait_devant = self
                    .fenetres
                    .get(&f)
                    .is_some_and(|w| w.est(unsafe { GetForegroundWindow() }));
                self.fenetres.remove(&f);
                ETATS.with(|x| x.borrow_mut().remove(&f));
                if etait_devant && matches!(f, Fen::Barre | Fen::Menu | Fen::Voile(_)) {
                    self.rend_clavier();
                }
                if self.fenetres.is_empty() {
                    self.repose();
                }
            }
            Effet::Devant(f) => {
                if let Some(w) = self.fenetres.get(&f) {
                    w.devant();
                }
            }
            Effet::Reduit(f) => {
                if let Some(w) = self.fenetres.get(&f) {
                    unsafe {
                        let _ = ShowWindow(w.hwnd, SW_MINIMIZE);
                    }
                }
            }
            Effet::Agrandit(f) => {
                if let Some(w) = self.fenetres.get(&f) {
                    unsafe {
                        let c = if IsZoomed(w.hwnd).as_bool() {
                            SW_RESTORE
                        } else {
                            SW_MAXIMIZE
                        };
                        let _ = ShowWindow(w.hwnd, c);
                    }
                }
            }
            Effet::Gele {
                jeton,
                seul,
                pointeur,
                icones,
            } => {
                if !self.gpu.a_jour() {
                    self.refait_carte();
                }
                let ecrans = self
                    .app
                    .ecrans
                    .iter()
                    .filter(|e| seul.is_none_or(|s| s == e.num))
                    .copied()
                    .collect();
                gel::fige(
                    &self.gpu,
                    gel::Demande {
                        jeton,
                        ecrans,
                        pointeur,
                        icones,
                        recue: self.recue,
                    },
                );
            }
            Effet::Rend => self.rend_clavier(),
            Effet::Fond(f) => {
                let Some(w) = self.fenetres.get(&f) else {
                    return;
                };
                let (r, k) = (w.pose.r, w.pose.k);
                std::thread::spawn(move || {
                    if let Some(p) = gel::par_windows(&r) {
                        let (l, h) = ((p.l / 6).max(1), (p.h / 6).max(1));
                        let q = p.taille(l, h).flou(20.0 * k / 6.0);
                        interne(Interne::Ev(Ev::Fond(f, q.partage())));
                    }
                });
            }
            Effet::Globales { echap, entree } => clavier::globales(self.centre, echap, entree),
            Effet::Son => son::goutte(),
            Effet::Copie(pour, c) => travaille(move || match copie::prepare(&c) {
                Ok(p) => Interne::Copie(pour, p, 0),
                Err(e) => Interne::Ev(Ev::Copie(pour, Err(e))),
            }),
            Effet::Fil(t) => travaille(move || Interne::Ev(t())),
            Effet::Glisse(pour, c, image) => {
                let h = self
                    .fenetres
                    .values()
                    .next()
                    .map(|w| w.hwnd)
                    .unwrap_or(self.centre);
                self.modales.push_back(Box::new(move || {
                    let ok = glisser::glisse(h, &c, image.as_deref());
                    interne(Interne::Ev(Ev::Glisse(pour, ok)));
                }));
            }
            Effet::Raccourcis(l) => {
                let refus = clavier::inscrit(self.centre, &l);
                self.app.recoit(Ev::Raccourcis(refus));
            }
            Effet::Saisie(oui) => {
                clavier::saisie(oui);
            }
            Effet::WinMajS(a) => {
                let ok = clavier::win_maj_s(a);
                self.app.recoit(Ev::WinMajS(ok));
            }
            Effet::Ouvrir(t) => ouvre(&t),
            Effet::Montrer(p) => montre(&p),
            Effet::Rendu(e, cmds, l, h) => {
                let i = self.peintre.en_pixels(&cmds, l, h, None);
                if let Err(e) = &i {
                    crate::journal::note(&format!("rendu {l}x{h} {:08x}", e.code().0));
                }
                self.app.recoit(Ev::Rendu(e, i.ok().map(|p| p.partage())));
            }
            Effet::ChoisitDossier { film, depart } => {
                let h = self.devant();
                self.modales.push_back(Box::new(move || {
                    let d = dialogues::dossier(h, &depart);
                    interne(Interne::Ev(Ev::Dossier(film, d)));
                }));
            }
            Effet::EnregistreSous {
                dossier,
                nom,
                format,
            } => {
                let h = self.devant();
                self.modales.push_back(Box::new(move || {
                    let c = dialogues::sous(h, &dossier, &nom, format);
                    interne(Interne::Ev(Ev::Sous(c)));
                }));
            }
            Effet::Constate => {
                self.impr_ecran(None);
                self.demarrage(None);
            }
            Effet::ImprEcran(oui) => self.impr_ecran(Some(oui)),
            Effet::Demarrage(oui) => self.demarrage(Some(oui)),
            Effet::Lit(jeton, i) => {
                std::thread::spawn(move || {
                    let r = std::panic::catch_unwind(|| lecture::lit(&i))
                        .unwrap_or_else(|_| Err("La lecture s'est arrêtée.".into()));
                    interne(Interne::Ev(Ev::Lu(jeton, r)));
                });
            }
            Effet::Film(OrdreFilm::Prepare(d)) => {
                let nom = self.app.nom_fichier(crate::modele::temps::maintenant());
                self.film = Some(Film::prepare(d, self.app.dossier_films(), nom));
            }
            Effet::Film(OrdreFilm::Jette) => {
                if let Some(f) = self.film.take() {
                    f.dit(OrdreFilm::Jette);
                    std::thread::spawn(move || drop(f));
                }
            }
            Effet::Film(o) => {
                if let Some(f) = &self.film {
                    f.dit(o);
                }
            }
            Effet::Defile(OrdreDefile::Part { zone, hwnd }) => {
                self.defile = Some(Defile::new(zone, hwnd));
            }
            Effet::Defile(OrdreDefile::Termine) => {
                if let Some(d) = &self.defile {
                    d.dit(OrdreDefile::Termine);
                }
            }
            Effet::Defile(OrdreDefile::Jette) => {
                if let Some(d) = self.defile.take() {
                    std::thread::spawn(move || drop(d));
                }
            }
            Effet::Installe { retire } => installe::lance(retire),
            Effet::Lance { capture } => installe::ouvre(capture),
            Effet::Quitte => unsafe { PostQuitMessage(0) },
        }
    }

    fn impr_ecran(&mut self, voulu: Option<bool>) {
        self.impr_ecran = voulu;
        let a_nous = systeme::impr_ecran(self.centre, voulu);
        if voulu == Some(true) && !a_nous {
            return plus_tard(120, Interne::ImprEcran(1));
        }
        self.app.recoit(Ev::ImprEcran { a_nous, voulu });
    }
    /// Windows met un instant à lâcher la touche.
    fn reprend_impr_ecran(&mut self, essais: u32) {
        let a_nous = systeme::impr_ecran(self.centre, None);
        if !a_nous && essais < 10 {
            return plus_tard(120, Interne::ImprEcran(essais + 1));
        }
        let voulu = self.impr_ecran.take();
        self.app.recoit(Ev::ImprEcran { a_nous, voulu });
    }
    fn demarrage(&mut self, voulu: Option<bool>) {
        let oui = systeme::demarrage(voulu);
        self.app.recoit(Ev::Demarrage { oui, voulu });
    }

    /// Notre fenêtre en main : les dialogues de Windows s'ouvrent au-dessus d'elle.
    fn devant(&self) -> Option<HWND> {
        let d = unsafe { GetForegroundWindow() };
        self.fenetres
            .values()
            .find(|w| w.est(d) && w.pose.genre == Genre::Cadre)
            .map(|w| w.hwnd)
    }

    fn rend_clavier(&mut self) {
        let Some(h) = self.avant.take() else { return };
        unsafe {
            if IsWindow(Some(h)).as_bool()
                && self.fenetres.values().any(|w| w.est(GetForegroundWindow()))
            {
                let _ = SetForegroundWindow(h);
            }
        }
    }

    /// Plus rien à l'écran : la mémoire retourne à Windows.
    fn repose(&mut self) {
        self.peintre.range(0);
        self.gpu.repose();
        unsafe {
            let _ = SetProcessWorkingSetSizeEx(
                GetCurrentProcess(),
                usize::MAX,
                usize::MAX,
                Default::default(),
            );
        }
    }
}

/// Ouvre un fichier ou un lien dans son application, sans retenir l'interface.
fn ouvre(t: &str) {
    use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW};
    let t = large(t);
    std::thread::spawn(move || unsafe {
        let _ = OleInitialize(None);
        let mut i = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            // Ce fil s'arrête juste après : Windows doit avoir fini avant.
            fMask: SEE_MASK_NOASYNC,
            lpVerb: w!("open"),
            lpFile: PCWSTR(t.as_ptr()),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        let _ = ShellExecuteExW(&mut i);
    });
}

/// Montre un fichier choisi dans son dossier.
fn montre(p: &std::path::Path) {
    use windows::Win32::UI::Shell::*;
    let t = large(&p.to_string_lossy());
    std::thread::spawn(move || unsafe {
        let _ = OleInitialize(None);
        let i = ILCreateFromPathW(PCWSTR(t.as_ptr()));
        if !i.is_null() {
            let _ = SHOpenFolderAndSelectItems(i, None, 0);
            ILFree(Some(i));
        }
    });
}
