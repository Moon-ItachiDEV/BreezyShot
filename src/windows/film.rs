//! Filmer une zone. L'écran arrive de la carte graphique, seule la zone descend en mémoire,
//! et seulement quand elle a changé. Tout vit sur un fil à lui ; l'app lui parle par ordres.

use super::ecoute::{en_sons, heure, Ecoute};
use super::gel::{self, de_rect};
use super::mp4::{self, Mp4};
use super::{interne, systeme, Interne, Res};
use crate::app::{BilanFilm, DemandeFilm, Ev, EvFilm, OrdreFilm};
use crate::geo::{rect_px, RectPx};
use crate::gif_ecrit::FilmGif;
use crate::modele::fichiers::{cause, cree_libre};
use crate::pixels::{Image, Pixels};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows::core::Interface;
use windows::Win32::Foundation::{CloseHandle, HANDLE, HMODULE, POINT, RECT};
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
use windows::Win32::UI::WindowsAndMessaging::*;

const SECONDE: i64 = 10_000_000;
/// Un paquet de son arrive un peu après avoir été joué.
const RETARD_SON: i64 = SECONDE / 8;
/// Au-delà, l'enregistrement s'arrête de lui-même.
const GIF_MAX: i64 = 60 * SECONDE;
const VIDEO_LONGUE: i64 = 60 * GIF_MAX;
/// Le codeur H.264 ne va pas plus loin.
const VIDEO_MAX: (u32, u32) = (4096, 2304);
const GIF_COTE_MAX: u32 = 1920;
const PLACE_MIN: u64 = 96 << 20;
/// Le film en cours : jamais un nom que l'on prendrait pour un fichier fini.
const PARTIEL: &str = ".partiel";

pub struct Film {
    ordres: Sender<OrdreFilm>,
    fil: Option<JoinHandle<()>>,
}

enum Fin {
    Jete,
    /// Rien n'a pu commencer.
    Rate(String),
    Perdu(String),
    Fait(BilanFilm),
}

fn dit(e: EvFilm) {
    interne(Interne::Ev(Ev::Film(e)));
}

impl Film {
    pub fn prepare(d: DemandeFilm, dossier: PathBuf, nom: String) -> Film {
        let (ordres, recus) = channel();
        let fil = std::thread::spawn(move || {
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                tourne(&d, &dossier, &nom, &recus)
            }));
            match r {
                Ok(Fin::Jete) => {}
                Ok(Fin::Rate(c)) => dit(EvFilm::Rate(c)),
                Ok(Fin::Perdu(c)) => dit(EvFilm::Fini(Err(c))),
                Ok(Fin::Fait(b)) => dit(EvFilm::Fini(Ok(b))),
                Err(_) => dit(EvFilm::Fini(Err(
                    "Une erreur inattendue est survenue.".into()
                ))),
            }
        });
        Film {
            ordres,
            fil: Some(fil),
        }
    }
    pub fn dit(&self, o: OrdreFilm) {
        let _ = self.ordres.send(o);
    }
}

impl Drop for Film {
    /// L'app se ferme : ce qui a été filmé est gardé.
    fn drop(&mut self) {
        let _ = self.ordres.send(OrdreFilm::Arrete);
        if let Some(f) = self.fil.take() {
            let _ = f.join();
        }
    }
}

/// Un film coupé par un arrêt brutal ne se lit pas : il est retiré au lancement suivant.
pub fn menage(dossier: &Path) {
    let Ok(l) = std::fs::read_dir(dossier) else {
        return;
    };
    for e in l.flatten() {
        let n = e.file_name().to_string_lossy().to_lowercase();
        if n.ends_with(".mp4.partiel") || n.ends_with(".gif.partiel") {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

// ---------------------------------------------------------------- le film

enum Sortie {
    Mp4(Box<Mp4>, mp4::Moteur),
    Gif(FilmGif<std::io::BufWriter<std::fs::File>>),
}

struct Taille {
    zone: (u32, u32),
    sortie: (u32, u32),
}

impl Taille {
    fn new(d: &DemandeFilm) -> Taille {
        let (l, h) = (d.zone.l as u32, d.zone.h as u32);
        let max = if d.gif {
            (GIF_COTE_MAX, GIF_COTE_MAX)
        } else {
            VIDEO_MAX
        };
        let k = (max.0 as f32 / l as f32)
            .min(max.1 as f32 / h as f32)
            .min(1.0);
        let pair = |v: u32| (((v as f32 * k) as u32) & !1).max(2);
        Taille {
            zone: (l, h),
            sortie: (pair(l), pair(h)),
        }
    }
    /// L'image à la taille du fichier.
    fn donne<T>(&self, p: &Pixels, f: impl FnOnce(&Pixels) -> T) -> T {
        if self.zone == self.sortie {
            f(p)
        } else {
            f(&p.taille(self.sortie.0, self.sortie.1))
        }
    }
}

impl Sortie {
    fn ouvre(d: &DemandeFilm, t: &Taille, chemin: &Path, dossier: &Path) -> Result<Sortie, String> {
        let (l, h) = t.sortie;
        std::fs::create_dir_all(dossier).map_err(|e| cause(&e, dossier))?;
        if d.gif {
            let f = std::fs::File::create(chemin).map_err(|e| cause(&e, dossier))?;
            return FilmGif::new(std::io::BufWriter::with_capacity(1 << 18, f), l, h)
                .map(Sortie::Gif);
        }
        let m = mp4::Moteur::new()
            .ok_or("Windows N : installez le Pack de fonctionnalités multimédias.")?;
        match Mp4::new(chemin, l, h, d.cadence) {
            Ok(f) => Ok(Sortie::Mp4(Box::new(f), m)),
            Err(e) => Err(mp4::cause(&e)),
        }
    }

    /// `neuve` : l'image a changé depuis la précédente.
    fn image(&mut self, t: i64, taille: &Taille, p: &Pixels, neuve: bool) -> Result<(), String> {
        match self {
            Sortie::Mp4(m, _) => {
                if neuve {
                    taille.donne(p, |p| m.image(t, &p.o))
                } else {
                    m.meme(t)
                }
            }
            .map_err(|e| mp4::cause(&e)),
            Sortie::Gif(g) => {
                if g.rate() {
                    return Err("Le disque a refusé l'écriture.".into());
                }
                if neuve {
                    let centiemes = (t / (SECONDE / 100)) as u32;
                    taille.donne(p, |p| g.image(centiemes, p.clone()));
                }
                Ok(())
            }
        }
    }

    fn finit(self, fin: i64) -> Result<(), String> {
        match self {
            Sortie::Mp4(m, _moteur) => m.finit(fin).map_err(|e| mp4::cause(&e)),
            Sortie::Gif(g) => {
                use std::io::Write;
                let mut w = g.finit((fin / (SECONDE / 100)) as u32)?;
                w.flush().map_err(|e| cause(&e, Path::new("")))
            }
        }
    }
    fn jette(self) {
        match self {
            Sortie::Mp4(m, _moteur) => m.jette(),
            Sortie::Gif(g) => drop(g.finit(0)),
        }
    }
}

fn tourne(d: &DemandeFilm, dossier: &Path, nom: &str, ordres: &Receiver<OrdreFilm>) -> Fin {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL);
        use windows::Win32::System::Power::*;
        SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED);
    }
    let _sans_icones = d.icones.then(systeme::sans_icones).flatten();
    let ext = if d.gif { "gif" } else { "mp4" };
    let partiel = dossier.join(format!("{nom}.{ext}{PARTIEL}"));
    let taille = Taille::new(d);
    let efface = || {
        for _ in 0..40 {
            if std::fs::remove_file(&partiel).is_ok() || !partiel.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    };
    let mut vue = Vue::new(d.zone, d.ecran.r);
    let mut sortie = match Sortie::ouvre(d, &taille, &partiel, dossier) {
        Ok(s) => s,
        Err(c) => {
            efface();
            return Fin::Rate(c);
        }
    };
    let ecoute = (!d.gif).then(|| Ecoute::new(d.son, || dit(EvFilm::Micro(false))));
    let micro = |oui| {
        if let Some(e) = &ecoute {
            e.micro(oui);
        }
    };
    // Le décompte court ; tout est prêt.
    loop {
        match ordres.recv() {
            Ok(OrdreFilm::Part) => break,
            Ok(OrdreFilm::Micro(oui)) => micro(oui),
            Ok(OrdreFilm::Jette | OrdreFilm::Arrete) | Err(_) => {
                sortie.jette();
                efface();
                return Fin::Jete;
            }
            Ok(_) => {}
        }
    }
    // Le disque du décompte vient de se fermer : l'écran se recompose d'abord sans lui.
    for _ in 0..2 {
        let _ = unsafe { DwmFlush() };
    }
    if !vue.premiere() {
        sortie.jette();
        efface();
        return Fin::Rate("Windows n'a pas rendu l'image de la zone.".into());
    }

    let cadence = d.cadence.clamp(5, 60) as i64;
    let instant = |n: i64| n * SECONDE / cadence;
    let montre = Montre::new();
    let mut dessus = Dessus::new(d);
    let mut base = heure();
    let mut n = 0;
    let mut premiere: Option<Image> = None;
    let mut coupe = None;
    let mut sons: Vec<[f32; 2]> = Vec::new();
    let mut surveille = Instant::now();
    let (mut faites, mut passees) = (0u32, 0i64);

    // Écrit le son joué jusqu'à `t`, en temps du film.
    let mut son = |sortie: &mut Sortie, base: i64, t: i64| -> Result<(), String> {
        let (Sortie::Mp4(m, _), Some(e)) = (sortie, &ecoute) else {
            return Ok(());
        };
        let a = en_sons(t.max(0));
        if a <= m.sons {
            return Ok(());
        }
        sons.clear();
        sons.resize((a - m.sons) as usize, [0.0; 2]);
        e.melange(en_sons(base) + m.sons, &mut sons);
        m.son(&sons).map_err(|e| mp4::cause(&e))
    };
    let attend_le_son = || std::thread::sleep(Duration::from_millis(RETARD_SON as u64 / 10_000));

    let r: Result<Option<i64>, String> = 'film: loop {
        loop {
            match ordres.try_recv() {
                Ok(OrdreFilm::Micro(oui)) => micro(oui),
                Ok(OrdreFilm::Pause(true)) => {
                    let t = heure() - base;
                    attend_le_son();
                    if let Err(e) = son(&mut sortie, base, t) {
                        break 'film Err(e);
                    }
                    let limite = Instant::now() + Duration::from_secs(30 * 60);
                    loop {
                        let reste = limite.saturating_duration_since(Instant::now());
                        match ordres.recv_timeout(reste) {
                            Ok(OrdreFilm::Pause(false)) => break,
                            Ok(OrdreFilm::Micro(oui)) => micro(oui),
                            Ok(OrdreFilm::Jette) => break 'film Ok(None),
                            Err(RecvTimeoutError::Timeout) => {
                                coupe = Some("La pause a duré trente minutes.".to_string());
                                break 'film Ok(Some(t));
                            }
                            Ok(OrdreFilm::Arrete) | Err(_) => break 'film Ok(Some(t)),
                            Ok(_) => {}
                        }
                    }
                    // Le film reprend où il s'était arrêté.
                    base = heure() - t;
                    dessus.oublie();
                }
                Ok(OrdreFilm::Arrete) | Err(TryRecvError::Disconnected) => {
                    break 'film Ok(Some(heure() - base))
                }
                Ok(OrdreFilm::Jette) => break 'film Ok(None),
                Ok(_) => {}
                Err(TryRecvError::Empty) => break,
            }
        }
        montre.jusqu_a(base + instant(n));
        let t = heure() - base;
        if t - instant(n) > 5 * SECONDE {
            coupe = Some("L'ordinateur s'est mis en veille.".to_string());
            break Ok(Some(instant(n)));
        }
        // En retard : les images manquées sont passées, la précédente dure plus longtemps.
        let du = (t * cadence / SECONDE).max(n);
        passees += du - n;
        n = du;
        let change = vue.releve();
        let neuve = dessus.regarde(&vue.zone) || change || premiere.is_none();
        let gardes = if neuve {
            dessus.pose(&mut vue.fond)
        } else {
            Vec::new()
        };
        if let Err(e) = sortie.image(instant(n), &taille, &vue.fond, neuve) {
            break Err(e);
        }
        if premiere.is_none() {
            let k = (720.0 / taille.zone.0.max(taille.zone.1) as f32).min(1.0);
            let r = |v: u32| ((v as f32 * k) as u32).max(1);
            let p = vue.fond.taille(r(taille.zone.0), r(taille.zone.1));
            premiere = Some(p.partage());
            dit(EvFilm::Parti);
        }
        for (p, x, y) in gardes.into_iter().rev() {
            vue.fond.colle(&p, x, y);
        }
        if let Err(e) = son(&mut sortie, base, t - RETARD_SON) {
            break Err(e);
        }
        faites += 1;
        n += 1;
        let fin = if d.gif { GIF_MAX } else { VIDEO_LONGUE };
        if instant(n) >= fin {
            break Ok(Some(fin));
        }
        if surveille.elapsed() > Duration::from_secs(1) {
            surveille = Instant::now();
            if super::installe::libre(dossier).is_some_and(|n| n < PLACE_MIN) {
                coupe = Some("Le disque est plein.".to_string());
                break Ok(Some(heure() - base));
            }
            if !gel::ecrans().iter().any(|e| e.r == d.ecran.r) {
                coupe = Some("L'écran filmé a changé.".to_string());
                break Ok(Some(heure() - base));
            }
        }
    };

    let fin = match r {
        Ok(Some(t)) => t,
        // Une écriture refusée ne coûte que la suite : ce qui est écrit se garde.
        Err(c) if faites > 0 => {
            coupe = Some(c);
            instant(n)
        }
        r => {
            sortie.jette();
            efface();
            return match r {
                Err(c) => Fin::Perdu(c),
                _ => Fin::Jete,
            };
        }
    };
    attend_le_son();
    let queue = son(&mut sortie, base, fin);
    let r = match coupe {
        Some(_) => sortie.finit(fin),
        None => queue.and_then(|()| sortie.finit(fin)),
    };
    drop(vue);
    crate::journal::note(&format!(
        "film {ext} {}x{} {} images, {passees} passees, {} ms",
        taille.sortie.0,
        taille.sortie.1,
        faites,
        fin / 10_000
    ));
    if let Err(c) = r {
        efface();
        return Fin::Perdu(c);
    }
    // Le nom définitif, une fois le fichier entier.
    let pose = cree_libre(dossier, nom, ext).and_then(|(f, chemin)| {
        drop(f);
        super::installe::insiste(|| std::fs::rename(&partiel, &chemin))
            .or_else(|_| std::fs::copy(&partiel, &chemin).map(|_| ()))
            .map_err(|e| {
                let _ = std::fs::remove_file(&chemin);
                cause(&e, dossier)
            })?;
        Ok(chemin)
    });
    match pose {
        Ok(chemin) => Fin::Fait(BilanFilm {
            chemin,
            duree: fin as f64 / SECONDE as f64,
            image: premiere.unwrap_or_else(|| Pixels::new(1, 1).partage()),
            coupe,
        }),
        Err(c) => Fin::Perdu(c),
    }
}

// ---------------------------------------------------------------- l'heure juste

/// Attend un instant précis, au dixième de milliseconde.
struct Montre(Option<HANDLE>);

impl Montre {
    fn new() -> Montre {
        let h = unsafe {
            CreateWaitableTimerExW(
                None,
                None,
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_ALL_ACCESS.0,
            )
        };
        Montre(h.ok())
    }
    fn jusqu_a(&self, t: i64) {
        let reste = t - heure();
        if reste <= 0 {
            return;
        }
        let dort = || std::thread::sleep(Duration::from_nanos(reste as u64 * 100));
        let Some(h) = self.0 else { return dort() };
        unsafe {
            if SetWaitableTimer(h, &-reste, 0, None, None, false).is_err() {
                return dort();
            }
            WaitForSingleObject(h, (reste / 10_000) as u32 + 30);
        }
    }
}
impl Drop for Montre {
    fn drop(&mut self) {
        if let Some(h) = self.0 {
            unsafe {
                let _ = CloseHandle(h);
            }
        }
    }
}

// ---------------------------------------------------------------- ce que montre l'écran

pub struct Vue {
    pub zone: RectPx,
    ecran: RectPx,
    carte: Option<Carte>,
    essai: Instant,
    /// La zone, sans pointeur.
    pub fond: Pixels,
}

impl Vue {
    pub fn new(zone: RectPx, ecran: RectPx) -> Vue {
        let carte = Carte::new(&zone, &ecran);
        if let Err(e) = &carte {
            crate::journal::note(&format!("film sans la carte {:08x}", e.code().0));
        }
        Vue {
            fond: Pixels::new(zone.l as u32, zone.h as u32),
            zone,
            ecran,
            carte: carte.ok(),
            essai: Instant::now(),
        }
    }

    /// Attend la première image. La carte n'en rend une que si l'écran a changé depuis
    /// qu'on la regarde ; Windows, toujours.
    pub fn premiere(&mut self) -> bool {
        let debut = Instant::now();
        while self.carte.is_some() && debut.elapsed() < Duration::from_millis(300) {
            if self.releve() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(3));
        }
        match gel::par_windows(&self.zone) {
            Some(p) => {
                self.fond = p;
                true
            }
            None => false,
        }
    }

    /// Vrai si la zone a changé.
    pub fn releve(&mut self) -> bool {
        if self.carte.is_none() && self.essai.elapsed() > Duration::from_millis(400) {
            // Perdue pendant un plein écran ou une demande de Windows : elle revient.
            self.essai = Instant::now();
            self.carte = Carte::new(&self.zone, &self.ecran).ok();
        }
        if let Some(c) = &mut self.carte {
            match c.releve(&mut self.fond) {
                Ok(neuf) => return neuf,
                Err(e) => {
                    crate::journal::note(&format!("image de la carte perdue {:08x}", e.code().0));
                    self.carte = None;
                    self.essai = Instant::now();
                }
            }
        }
        match gel::par_windows(&self.zone) {
            Some(p) if p.o != self.fond.o => {
                self.fond = p;
                true
            }
            _ => false,
        }
    }
}

/// La zone d'un écran, suivie par la carte qui l'affiche.
struct Carte {
    ctx: ID3D11DeviceContext,
    dup: IDXGIOutputDuplication,
    relais: ID3D11Texture2D,
    /// Dans l'écran.
    zone: RectPx,
    neuve: u32,
}

impl Carte {
    fn new(zone: &RectPx, ecran: &RectPx) -> Res<Carte> {
        unsafe {
            let f: IDXGIFactory1 = CreateDXGIFactory1()?;
            for i in 0.. {
                let a = f.EnumAdapters1(i)?;
                for j in 0.. {
                    let Ok(o) = a.EnumOutputs(j) else { break };
                    if de_rect(&o.GetDesc()?.DesktopCoordinates) != *ecran {
                        continue;
                    }
                    let o = gel::telle_quelle(&o).ok_or_else(windows::core::Error::empty)?;
                    return Carte::sur(&a, &o, zone.decale(-ecran.x, -ecran.y));
                }
            }
        }
        Err(windows::core::Error::empty())
    }

    fn sur(a: &IDXGIAdapter1, o: &IDXGIOutput1, zone: RectPx) -> Res<Carte> {
        let (mut d, mut c) = (None, None);
        unsafe {
            D3D11CreateDevice(
                a,
                D3D_DRIVER_TYPE_UNKNOWN,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut d),
                None,
                Some(&mut c),
            )?;
            let vide = windows::core::Error::empty;
            let (d, ctx) = (d.ok_or_else(vide)?, c.ok_or_else(vide)?);
            let desc = D3D11_TEXTURE2D_DESC {
                Width: zone.l as u32,
                Height: zone.h as u32,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                Usage: D3D11_USAGE_STAGING,
                CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                ..Default::default()
            };
            let mut relais = None;
            d.CreateTexture2D(&desc, None, Some(&mut relais))?;
            Ok(Carte {
                ctx,
                dup: o.DuplicateOutput(&d)?,
                relais: relais.ok_or_else(vide)?,
                zone,
                neuve: 0,
            })
        }
    }

    fn releve(&mut self, fond: &mut Pixels) -> Res<bool> {
        unsafe {
            let mut i = DXGI_OUTDUPL_FRAME_INFO::default();
            let mut r = None;
            match self.dup.AcquireNextFrame(0, &mut i, &mut r) {
                Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => return Ok(false),
                x => x?,
            }
            let image = i.LastPresentTime != 0 || i.AccumulatedFrames != 0;
            let neuf = match self.neuve {
                // La toute première peut n'annoncer que le pointeur.
                0..4 => image || self.neuve == 3,
                _ => image && self.touche(&i),
            };
            self.neuve = if self.neuve < 4 && neuf {
                4
            } else {
                (self.neuve + 1).min(if self.neuve < 4 { 3 } else { 4 })
            };
            if neuf {
                let t: ID3D11Texture2D = r.ok_or_else(windows::core::Error::empty)?.cast()?;
                let z = &self.zone;
                let b = D3D11_BOX {
                    left: z.x as u32,
                    top: z.y as u32,
                    front: 0,
                    right: z.droite() as u32,
                    bottom: z.bas() as u32,
                    back: 1,
                };
                self.ctx
                    .CopySubresourceRegion(&self.relais, 0, 0, 0, 0, &t, 0, Some(&b));
            }
            self.dup.ReleaseFrame()?;
            if !neuf {
                return Ok(false);
            }
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            self.ctx
                .Map(&self.relais, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
            gel::recopie(m.pData as *const u8, m.RowPitch as usize, fond);
            self.ctx.Unmap(&self.relais, 0);
            Ok(true)
        }
    }

    /// Ce qui a changé touche-t-il la zone ? Dans le doute, oui.
    fn touche(&self, i: &DXGI_OUTDUPL_FRAME_INFO) -> bool {
        if i.TotalMetadataBufferSize == 0 {
            return true;
        }
        let dedans = |r: &RECT| !de_rect(r).inter(&self.zone).vide();
        unsafe {
            let octets = i.TotalMetadataBufferSize;
            let mut n = 0;
            let un = size_of::<DXGI_OUTDUPL_MOVE_RECT>();
            let mut m = vec![DXGI_OUTDUPL_MOVE_RECT::default(); octets as usize / un + 1];
            if self
                .dup
                .GetFrameMoveRects((m.len() * un) as u32, m.as_mut_ptr(), &mut n)
                .is_err()
            {
                return true;
            }
            if m[..n as usize / un]
                .iter()
                .any(|m| dedans(&m.DestinationRect))
            {
                return true;
            }
            let un = size_of::<RECT>();
            let mut m = vec![RECT::default(); octets as usize / un + 1];
            if self
                .dup
                .GetFrameDirtyRects((m.len() * un) as u32, m.as_mut_ptr(), &mut n)
                .is_err()
            {
                return true;
            }
            m[..n as usize / un].iter().any(dedans)
        }
    }
}

// ---------------------------------------------------------------- pointeur et clics

const ONDE: i64 = SECONDE * 45 / 100;

/// Le pointeur, et un rond qui s'ouvre à chaque clic.
struct Dessus {
    pointeur: bool,
    clics: bool,
    k: f32,
    images: HashMap<isize, Option<(Pixels, i32, i32)>>,
    place: Option<(isize, i32, i32)>,
    bas: bool,
    ondes: Vec<(i64, i32, i32)>,
    origine: (i32, i32),
}

type Garde = (Pixels, i32, i32);

impl Dessus {
    fn new(d: &DemandeFilm) -> Dessus {
        Dessus {
            pointeur: d.pointeur,
            clics: d.clics,
            k: d.ecran.k,
            images: HashMap::new(),
            place: None,
            bas: false,
            ondes: Vec::new(),
            origine: (d.zone.x, d.zone.y),
        }
    }

    /// Vrai si quelque chose a bougé au-dessus de l'image.
    fn regarde(&mut self, zone: &RectPx) -> bool {
        let mut c = CURSORINFO {
            cbSize: size_of::<CURSORINFO>() as u32,
            ..Default::default()
        };
        let vu = unsafe { GetCursorInfo(&mut c) }.is_ok();
        let p = c.ptScreenPos;
        let place = (vu && self.pointeur && c.flags == CURSOR_SHOWING)
            .then_some((c.hCursor.0 as isize, p.x, p.y))
            .filter(|_| {
                rect_px(zone.x - 64, zone.y - 64, zone.l + 128, zone.h + 128).contient(p.x, p.y)
            });
        let bouge = place != self.place;
        self.place = place;
        let avant = self.ondes.len();
        if self.clics {
            // Le bit de poids faible dit un clic déjà fini depuis le dernier regard.
            let touche = |v: i32| {
                let e = unsafe { GetAsyncKeyState(v) };
                (e < 0, e & 1 != 0)
            };
            let (g, d) = (touche(VK_LBUTTON.0 as i32), touche(VK_RBUTTON.0 as i32));
            let bas = g.0 || d.0;
            if (bas || g.1 || d.1) && !self.bas && vu && zone.contient(p.x, p.y) && !a_nous(p) {
                self.ondes.push((heure(), p.x, p.y));
            }
            self.bas = bas;
        }
        let t = heure();
        self.ondes.retain(|o| t - o.0 < ONDE);
        bouge || avant > 0 || !self.ondes.is_empty()
    }

    fn oublie(&mut self) {
        self.ondes.clear();
        self.bas = false;
        for v in [VK_LBUTTON, VK_RBUTTON] {
            unsafe {
                GetAsyncKeyState(v.0 as i32);
            }
        }
    }

    /// Dessine par-dessus l'image ; rend ce qu'il y avait dessous.
    fn pose(&mut self, fond: &mut Pixels) -> Vec<Garde> {
        let mut gardes = Vec::new();
        let garde = |fond: &Pixels, r: RectPx, g: &mut Vec<Garde>| {
            let r = r.inter(&fond.cadre());
            if !r.vide() {
                g.push((fond.recadre(r), r.x, r.y));
            }
        };
        let t = heure();
        for (de, x, y) in &self.ondes {
            let (x, y) = (x - self.origine.0, y - self.origine.1);
            let a = ((t - de) as f32 / ONDE as f32).clamp(0.0, 1.0);
            let r = (30.0 * self.k).ceil() as i32;
            garde(
                fond,
                rect_px(x - r, y - r, 2 * r + 1, 2 * r + 1),
                &mut gardes,
            );
            onde(fond, x, y, a, self.k);
        }
        if let Some((h, x, y)) = self.place {
            let i = self
                .images
                .entry(h)
                .or_insert_with(|| gel::image_pointeur(HCURSOR(h as *mut _)));
            if let Some((p, dx, dy)) = i {
                let (x, y) = (x - self.origine.0 - *dx, y - self.origine.1 - *dy);
                garde(fond, rect_px(x, y, p.l as i32, p.h as i32), &mut gardes);
                fond.pose(p, x, y);
            }
            if self.images.len() > 40 {
                self.images.clear();
            }
        }
        gardes
    }
}

/// Nos fenêtres (la pilule) ne sont pas dans le film : leurs clics non plus.
fn a_nous(p: POINT) -> bool {
    let mut n = 0;
    unsafe {
        GetWindowThreadProcessId(WindowFromPoint(p), Some(&mut n));
    }
    n == std::process::id()
}

fn onde(p: &mut Pixels, cx: i32, cy: i32, a: f32, k: f32) {
    let ouvre = 1.0 - (1.0 - a).powi(3);
    let (rayon, trait_) = ((9.0 + 15.0 * ouvre) * k, 2.4 * k);
    let force = 1.0 - a * a;
    let r = (rayon + 4.0 * k).ceil() as i32;
    let (l, h) = (p.l as i32, p.h as i32);
    for y in (cy - r).max(0)..(cy + r + 1).min(h) {
        for x in (cx - r).max(0)..(cx + r + 1).min(l) {
            let d = (((x - cx) as f32).powi(2) + ((y - cy) as f32).powi(2)).sqrt();
            let bord = (d - rayon).abs();
            let blanc = (trait_ / 2.0 + 0.5 - bord).clamp(0.0, 1.0) * force;
            let sombre = (1.0 - bord / (3.5 * k)).clamp(0.0, 1.0) * 0.34 * force;
            let dedans = if d < rayon { 0.16 * force } else { 0.0 };
            if blanc + sombre + dedans <= 0.0 {
                continue;
            }
            let i = ((y * l + x) * 4) as usize;
            for c in &mut p.o[i..i + 3] {
                let v = *c as f32 * (1.0 - sombre);
                let v = v + (255.0 - v) * dedans;
                *c = (v + (255.0 - v) * blanc) as u8;
            }
        }
    }
}
