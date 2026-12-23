//! Joue l'app sur un vrai Windows : vraies touches, vraie souris, vraies captures.
//! `essai_windows <exe> <dossier des résultats> [scénario…]`
//! `essai_windows --mesure <nom> <exe>` : lancement, mémoire et vitesse, pour comparer.

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    essai::main();
}

#[cfg(windows)]
mod essai {
    use breezyshot::couleur::hex;
    use breezyshot::editeur::document::{Corps, Document, Objet};
    use breezyshot::geo::{rect, rect_px, RectPx};
    use breezyshot::modele::reglages::Coin;
    use breezyshot::modele::{breezy, formats};
    use breezyshot::pixels::Pixels;
    use breezyshot::vues::vignettes::Vignettes;
    use breezyshot::windows::{gel, registre};
    use std::path::{Path, PathBuf};
    use std::process::{Child, Command};
    use std::time::{Duration, Instant};
    use windows::core::{w, BOOL, PCWSTR};
    use windows::Win32::Foundation::*;
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::System::DataExchange::*;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Memory::*;
    use windows::Win32::System::ProcessStatus::*;
    use windows::Win32::System::Threading::*;
    use windows::Win32::UI::HiDpi::*;
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    use windows::Win32::UI::Shell::NIN_SELECT;
    use windows::Win32::UI::WindowsAndMessaging::*;

    pub struct Banc {
        exe: PathBuf,
        dossier: PathBuf,
        essai: PathBuf,
        app: Option<Child>,
        n: usize,
        rapport: Vec<String>,
        echecs: usize,
        ecran: RectPx,
        /// Échelle de l'écran : 1 à 100 %.
        k: f32,
        /// Les fenêtres de l'app hors des captures, comme chez l'utilisateur.
        exclues: bool,
        /// Sans dossier d'essai : l'app écrit aux vraies places du compte Windows.
        vrai: bool,
    }

    /// Attend sans figer les fenêtres de l'essai : Windows remplace une fenêtre qui ne répond
    /// plus, et l'image changerait sous l'app.
    fn dors(ms: u64) {
        let (t, voulu) = (Instant::now(), Duration::from_millis(ms));
        loop {
            pompe();
            let reste = voulu.saturating_sub(t.elapsed());
            if reste.is_zero() {
                return;
            }
            std::thread::sleep(reste.min(Duration::from_millis(10)));
        }
    }

    pub fn main() {
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        }
        let a: Vec<String> = std::env::args().skip(1).collect();
        let mesure = a[0] == "--mesure";
        let exe = std::fs::canonicalize(&a[if mesure { 2 } else { 0 }]).expect("exe");
        let dossier = PathBuf::from(if mesure { "." } else { &a[1] });
        let _ = std::fs::create_dir_all(&dossier);
        let mut b = Banc {
            exe,
            dossier,
            essai: PathBuf::new(),
            app: None,
            n: 0,
            rapport: vec![],
            echecs: 0,
            ecran: gel::ecrans()
                .first()
                .map(|e| e.r)
                .unwrap_or(rect_px(0, 0, 1024, 768)),
            k: 1.0,
            exclues: false,
            vrai: false,
        };
        if mesure {
            b.mesure(&a[1]);
            return;
        }
        for e in gel::ecrans() {
            b.dit(format!("écran {e:?}"));
        }
        type Scenario = (&'static str, fn(&mut Banc));
        const TOUS: &[Scenario] = &[
            ("base", Banc::base),
            ("touches", Banc::touches_de_windows),
            ("editeur", Banc::editeur),
            ("fenetres", Banc::fenetres_ordinaires),
            ("texte", Banc::texte),
            ("video", Banc::video),
            ("gif", Banc::gif),
            ("exclues", Banc::exclues),
            ("defilante", Banc::defilante),
            ("navigateur", Banc::navigateur),
            ("installe", Banc::installe),
            ("migration", Banc::migration),
            ("vrai", Banc::vrai),
            ("epingle", Banc::epingle),
            ("breezy", Banc::breezy),
            ("pause", Banc::pause),
            ("molette", Banc::molette),
            ("sombre", Banc::sombre),
            ("echelle", Banc::echelle),
            ("ecrans", Banc::ecrans),
            ("debranche", Banc::debranche),
        ];
        for (nom, f) in TOUS {
            if a.len() > 2 && !a[2..].iter().any(|x| x == nom) {
                continue;
            }
            b.dit(format!("--- {nom}"));
            b.prepare(nom);
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&mut b)));
            if r.is_err() {
                b.verifie(nom, false, "arrêté net");
            }
            b.arrete();
            let journal = std::fs::read_to_string(b.essai.join("local/Journal/breezyshot.log"))
                .unwrap_or_default();
            b.dit(journal);
            dors(300);
            let _ = std::fs::remove_dir_all(&b.essai);
            registre::efface_cle(&b.registre(""));
        }
        let _ = std::fs::write(b.dossier.join("rapport.txt"), b.rapport.join("\n"));
        println!("{} échec(s)", b.echecs);
        std::process::exit(if b.echecs > 0 { 1 } else { 0 });
    }

    impl Banc {
        fn dit(&mut self, t: impl Into<String>) {
            let t = t.into();
            println!("{t}");
            self.rapport.push(t);
        }
        fn verifie(&mut self, nom: &str, ok: bool, detail: impl std::fmt::Display) {
            if !ok {
                self.echecs += 1;
            }
            self.dit(format!(
                "{} {nom} : {detail}",
                if ok { "OK   " } else { "ÉCHEC" }
            ));
        }
        /// L'écran à cet instant, en plein mouvement s'il le faut.
        fn instant(&mut self, nom: &str) {
            self.n += 1;
            let r = self.ecran;
            if let Some(p) = gel::par_windows(&r) {
                self.garde(nom, &p);
            }
        }
        /// L'écran une fois posé : deux images de suite sont les mêmes.
        fn photo(&mut self, nom: &str) {
            self.n += 1;
            let (r, t) = (self.ecran, Instant::now());
            let mut p = gel::par_windows(&r);
            while t.elapsed().as_millis() < 1200 {
                dors(70);
                let q = gel::par_windows(&r);
                let pose = p.as_ref().map(|p| &p.o) == q.as_ref().map(|q| &q.o);
                p = q;
                if pose {
                    break;
                }
            }
            if let Some(p) = p {
                self.garde(nom, &p);
            }
        }
        fn garde(&mut self, nom: &str, p: &Pixels) {
            if let Some(o) = formats::jpg(p, 88) {
                let _ = std::fs::write(self.dossier.join(format!("{:02}-{nom}.jpg", self.n)), o);
            }
        }
        /// Un dossier neuf : réglages connus, licence d'essai.
        fn prepare(&mut self, nom: &str) {
            self.essai = std::env::temp_dir().join(format!("breezy-{nom}-{}", std::process::id()));
            let d = self.essai.join("reglages");
            let _ = std::fs::create_dir_all(&d);
            // Un serveur coupe les animations : ici on veut les voir.
            let _ = std::fs::write(
                d.join("reglages.json"),
                r#"{"version":9,"animations":"normales"}"#,
            );
            let _ = std::fs::write(
                d.join("licence.txt"),
                include_str!("../essais/licence-essai.txt"),
            );
        }
        /// Là où l'app d'essai range ce qu'elle écrit au registre.
        fn registre(&self, cle: &str) -> String {
            let nom = self.essai.file_name().unwrap_or_default();
            let racine = format!(r"Software\BreezyShot-essais\{}", nom.to_string_lossy());
            format!(r"{racine}\{cle}").trim_end_matches('\\').into()
        }
        fn regle(&self, json: &str) {
            let _ = std::fs::write(self.essai.join("reglages/reglages.json"), json);
        }
        fn fait(&self, action: &str) {
            let _ = self.commande(&["--capturer", action]).status();
        }
        /// Trace une zone, d'un coin à l'autre.
        fn zone(&self, r: RectPx) {
            dors(450);
            souris(r.x, r.y);
            dors(60);
            bouton(true);
            for i in 1..=8 {
                dors(14);
                souris(r.x + (r.l - 1) * i / 8, r.y + (r.h - 1) * i / 8);
            }
            dors(60);
            bouton(false);
        }
        fn fichiers(&self, ext: &str) -> Vec<PathBuf> {
            std::fs::read_dir(self.essai.join("images"))
                .map(|l| {
                    l.flatten()
                        .map(|e| e.path())
                        .filter(|p| p.extension().is_some_and(|e| e == ext))
                        .collect()
                })
                .unwrap_or_default()
        }
        fn commande(&self, args: &[&str]) -> Command {
            let mut c = Command::new(&self.exe);
            c.args(args);
            if !self.vrai {
                c.env("BREEZYSHOT_DOSSIER_ESSAI", &self.essai);
            }
            if self.exclues {
                c.env("BREEZYSHOT_ESSAI_EXCLUES", "1");
            }
            c
        }
        fn lance(&mut self) -> f64 {
            let t = Instant::now();
            self.app = self.commande(&["--discret"]).spawn().ok();
            let ok = attend(8000, || centre().is_some());
            let ms = t.elapsed().as_secs_f64() * 1000.0;
            self.verifie("démarrage", ok, format!("{ms:.0} ms"));
            // Les raccourcis se posent juste après.
            dors(300);
            ms
        }
        fn arrete(&mut self) {
            if self.app.is_some() {
                let _ = self.commande(&["--quitter"]).status();
                if let Some(mut a) = self.app.take() {
                    let ok = attend(4000, || matches!(a.try_wait(), Ok(Some(_))));
                    self.verifie("--quitter arrête l'app", ok, "");
                    let _ = a.kill();
                }
            }
        }
        fn memoire(&self) -> (f64, f64) {
            let Some(a) = &self.app else {
                return (0.0, 0.0);
            };
            unsafe {
                let Ok(h) = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, false, a.id())
                else {
                    return (0.0, 0.0);
                };
                let mut c = PROCESS_MEMORY_COUNTERS_EX::default();
                let n = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
                let _ =
                    GetProcessMemoryInfo(h, (&mut c as *mut PROCESS_MEMORY_COUNTERS_EX).cast(), n);
                let _ = CloseHandle(h);
                (
                    c.PrivateUsage as f64 / 1048576.0,
                    c.WorkingSetSize as f64 / 1048576.0,
                )
            }
        }
        fn fenetres(&self) -> Vec<RectPx> {
            self.app
                .as_ref()
                .map(|a| visibles(a.id()))
                .unwrap_or_default()
        }

        fn base(&mut self) {
            // Rien à installer à côté de l'exe : tout ce qu'il charge vient avec Windows.
            let exe = std::fs::read(&self.exe).unwrap_or_default();
            let ailleurs: Vec<&str> = ["VCRUNTIME140", "MSVCP140", "WebView2Loader"]
                .into_iter()
                .filter(|d| {
                    exe.windows(d.len())
                        .any(|o| o.eq_ignore_ascii_case(d.as_bytes()))
                })
                .collect();
            self.verifie(
                "l'exe se suffit à lui-même",
                ailleurs.is_empty(),
                format!("{ailleurs:?}"),
            );

            let mire = Mire::new();
            dors(300);
            self.lance();
            dors(1500);
            let (p, w) = self.memoire();
            self.dit(format!(
                "mémoire au repos : {p:.1} Mo privés, {w:.1} Mo résidents"
            ));
            self.photo("bureau");

            // Zone
            souris(300, 300);
            let t = Instant::now();
            touches(&[VK_CONTROL, VK_SHIFT, VIRTUAL_KEY(b'1' as u16)]);
            let grand = self.ecran;
            let ok = attend(3000, || self.fenetres().contains(&grand));
            self.verifie(
                "Ctrl+Maj+1 fige l'écran",
                ok,
                format!("{} ms", t.elapsed().as_millis()),
            );
            dors(250);
            self.photo("voile");
            bouton(true);
            dors(30);
            for i in 1..=10 {
                souris(300 + i * 25, 300 + i * 12);
                dors(12);
            }
            dors(80);
            self.photo("zone");
            let t = Instant::now();
            bouton(false);
            for (nom, a) in [("envol-1", 90u64), ("envol-2", 200), ("envol-3", 420)] {
                let ici = t.elapsed().as_millis() as u64;
                dors(a.saturating_sub(ici));
                self.instant(nom);
            }
            let ok = attend(2000, || presse_papiers("PNG").is_some());
            let i = presse_papiers("PNG").and_then(|o| formats::lire_png(&o));
            self.verifie(
                "l'image est copiée",
                ok,
                format!("{:?}", i.as_ref().map(|i| (i.l, i.h))),
            );
            self.verifie(
                "taille de la zone",
                i.as_ref().is_some_and(|i| (i.l, i.h) == (251, 121)),
                "251 x 121",
            );
            if let Some(i) = i {
                self.n += 1;
                self.garde("zone-copiee", &i);
            }
            dors(400);
            let ok = attend(1500, || !self.fenetres().contains(&grand));
            self.verifie(
                "le voile s'est refermé",
                ok,
                format!("{:?}", self.fenetres()),
            );
            self.photo("vignette");
            if let Some(v) = self.fenetres().iter().max_by_key(|r| r.h).copied() {
                souris(v.x + 64 + 120, v.bas() - 20 - 60);
                dors(500);
                self.photo("vignette-survol");
            }
            souris(600, 200);

            // Barre
            let _ = self.commande(&[]).status();
            dors(700);
            self.photo("barre");
            let b = self.fenetres();
            self.verifie(
                "un second lancement ouvre la barre",
                b.len() >= 2,
                format!("{b:?}"),
            );
            souris(self.ecran.l / 2 - 100, 45);
            dors(800);
            self.photo("barre-survol");
            touches(&[VK_ESCAPE]);
            dors(500);

            // Fenêtre
            touches(&[VK_CONTROL, VK_SHIFT, VIRTUAL_KEY(b'3' as u16)]);
            dors(500);
            souris(mire.r.x + 100, mire.r.y + 200);
            dors(500);
            self.photo("fenetre");
            let avant = sequence();
            clic();
            attend(2000, || {
                sequence() != avant && presse_papiers("PNG").is_some()
            });
            let i = presse_papiers("PNG").and_then(|o| formats::lire_png(&o));
            self.verifie(
                "fenêtre copiée",
                i.is_some(),
                format!("{:?} pour {:?}", i.as_ref().map(|i| (i.l, i.h)), mire.r),
            );
            if let Some(i) = i {
                self.n += 1;
                self.garde("fenetre-copiee", &i);
            }
            dors(900);

            // Pipette
            touches(&[VK_CONTROL, VK_SHIFT, VIRTUAL_KEY(b'C' as u16)]);
            dors(500);
            souris(mire.r.x + 60, mire.r.y + 120);
            dors(400);
            self.photo("pipette");
            clic();
            dors(500);
            self.photo("couleur-copiee");
            let t = texte();
            self.verifie("pipette", t.as_deref() == Some("#FF8000"), format!("{t:?}"));

            // Plein écran
            let avant = sequence();
            touches(&[VK_CONTROL, VK_SHIFT, VIRTUAL_KEY(b'2' as u16)]);
            attend(2000, || {
                sequence() != avant && presse_papiers("PNG").is_some()
            });
            let i = presse_papiers("PNG").and_then(|o| formats::lire_png(&o));
            let d = i.as_ref().map(|i| (i.l as i32, i.h as i32));
            self.verifie(
                "plein écran",
                d == Some((grand.l, grand.h)),
                format!("{d:?}"),
            );
            dors(900);
            self.photo("plein-ecran");

            // Échap
            touches(&[VK_CONTROL, VK_SHIFT, VIRTUAL_KEY(b'1' as u16)]);
            dors(500);
            touches(&[VK_ESCAPE]);
            let ok = attend(1000, || !self.fenetres().contains(&grand));
            self.verifie("Échap referme le voile", ok, "");
            dors(8000);
            let f = self.fenetres();
            self.verifie("tout se referme seul", f.is_empty(), format!("{f:?}"));
            dors(1500);
            let (p, w) = self.memoire();
            self.dit(format!(
                "mémoire après usage : {p:.1} Mo privés, {w:.1} Mo résidents"
            ));
            drop(mire);
        }

        // -------------------------------------------------------- Impr. écran, Win + Maj + S

        fn touches_de_windows(&mut self) {
            self.regle(
                r#"{"version":9,"animations":"normales","impr_ecran_ouvre":"zone","win_maj_s_ouvre":"barre"}"#,
            );
            // Ce qu'écrit le réglage « Touche Impr. écran » : Windows ne la garde pas.
            registre::ecrit_nombre(
                &self.registre(r"Control Panel\Keyboard"),
                "PrintScreenKeyForSnippingEnabled",
                0,
            );
            // Sur la machine de GitHub, qui ne sert qu'une fois, le vrai réglage aussi.
            if std::env::var_os("GITHUB_ACTIONS").is_some() {
                rend_impr_ecran();
            }
            let libre = attend(5000, impr_ecran_libre);
            let mire = Mire::new();
            self.lance();
            let grand = self.ecran;
            if libre {
                touches(&[VK_SNAPSHOT]);
                let ok = attend(3000, || self.fenetres().contains(&grand));
                self.verifie(
                    "Impr. écran fige l'écran",
                    ok,
                    format!("{:?}", self.fenetres()),
                );
                dors(300);
                touches(&[VK_ESCAPE]);
                attend(2000, || self.fenetres().is_empty());
            } else {
                self.dit("Impr. écran non jouée : Windows garde la touche");
            }
            touches(&[VK_LWIN, VK_SHIFT, VIRTUAL_KEY(b'S' as u16)]);
            let ok = attend(3000, || !self.fenetres().is_empty());
            dors(1200);
            self.photo("win-maj-s");
            let f = self.fenetres();
            let barre = f.len() == 1 && !f.contains(&grand);
            self.verifie(
                "Win + Maj + S ouvre la barre",
                ok && barre,
                format!("{f:?}"),
            );
            touches(&[VK_ESCAPE]);
            drop(mire);
        }

        // -------------------------------------------------------- éditeur

        fn editeur(&mut self) {
            self.regle(r#"{"version":9,"animations":"normales","editeur_apres_capture":true,"enregistrer_apres_capture":true}"#);
            let mire = Mire::new();
            self.lance();
            let vierge = gel::par_windows(&mire.r);
            touches(&[VK_CONTROL, VK_SHIFT, VIRTUAL_KEY(b'2' as u16)]);
            let ok = attend(4000, || grande(&self.fenetres()).is_some());
            self.verifie("l'éditeur s'ouvre", ok, format!("{:?}", self.fenetres()));
            dors(700);
            self.photo("editeur");
            let Some(r) = grande(&self.fenetres()) else {
                return;
            };
            let c = r.centre();
            // Une flèche, un rectangle, un texte, un flou.
            let trace = |de: (i32, i32), a: (i32, i32)| {
                souris(c.0 + de.0, c.1 + de.1);
                dors(40);
                bouton(true);
                for i in 1..=8 {
                    dors(12);
                    souris(
                        c.0 + de.0 + (a.0 - de.0) * i / 8,
                        c.1 + de.1 + (a.1 - de.1) * i / 8,
                    );
                }
                dors(40);
                bouton(false);
                dors(120);
            };
            frappe('A');
            trace((-200, -60), (-60, 40));
            frappe('R');
            trace((20, -80), (170, 10));
            frappe('B');
            trace((-160, 60), (40, 100));
            frappe('T');
            souris(c.0 + 60, c.1 + 60);
            clic();
            dors(200);
            ecrit("Voilà l'été !");
            touches(&[VK_SHIFT, VK_RETURN]);
            ecrit("Ça marche.");
            dors(500);
            self.photo("editeur-annote");
            touches(&[VK_RETURN]);
            dors(200);
            let avant = sequence();
            touches(&[VK_CONTROL, VIRTUAL_KEY(b'C' as u16)]);
            let ok = attend(4000, || {
                sequence() != avant && presse_papiers("PNG").is_some()
            });
            let i = presse_papiers("PNG").and_then(|o| formats::lire_png(&o));
            self.verifie(
                "Ctrl+C copie l'image annotée",
                ok && i
                    .as_ref()
                    .is_some_and(|i| (i.l as i32, i.h as i32) == (self.ecran.l, self.ecran.h)),
                format!("{:?}", i.as_ref().map(|i| (i.l, i.h))),
            );
            if let Some(i) = i {
                self.n += 1;
                self.garde("editeur-copie", &i);
            }
            dors(900);
            self.photo("editeur-apres-copie");
            // Tout choisir, tout effacer : l'image d'origine. Puis tout revient.
            touches(&[VK_CONTROL, VIRTUAL_KEY(b'A' as u16)]);
            dors(300);
            self.photo("editeur-tout-choisi");
            touches(&[VK_DELETE]);
            dors(200);
            let s = sequence();
            touches(&[VK_CONTROL, VIRTUAL_KEY(b'C' as u16)]);
            let i = self.image_copiee(s).map(|i| i.recadre(mire.r));
            self.verifie(
                "Ctrl+A puis Suppr rendent l'image d'origine",
                i.is_some() && i.map(|i| i.o) == vierge.map(|i| i.o),
                "",
            );
            touches(&[VK_CONTROL, VIRTUAL_KEY(b'Z' as u16)]);
            dors(300);
            let n = self.fichiers("png").len();
            touches(&[VK_CONTROL, VIRTUAL_KEY(b'S' as u16)]);
            let ok = attend(4000, || self.fichiers("png").len() > n);
            self.verifie(
                "Ctrl+S enregistre",
                ok,
                format!("{:?}", self.fichiers("png")),
            );
            dors(800);
            self.photo("editeur-enregistre");
            if let Some(r) = grande(&self.fenetres()) {
                // Le bouton Fermer, en haut à droite.
                souris(r.droite() - 30, r.y + 22);
                dors(150);
                clic();
            }
            dors(900);
            self.photo("editeur-ferme");
            drop(mire);
        }

        // -------------------------------------------------------- réglages, menu, historique

        fn fenetres_ordinaires(&mut self) {
            let mire = Mire::new();
            self.lance();
            for i in 0..3 {
                touches(&[VK_CONTROL, VK_SHIFT, VIRTUAL_KEY(b'1' as u16)]);
                self.zone(rect_px(240 + 60 * i, 230, 260 + 40 * i, 150 + 30 * i));
                dors(900);
            }
            // Le menu de l'icône, au pointeur : un clic l'ouvre, un autre le ferme.
            let icone = |e: u32| unsafe {
                let p = WPARAM(((700usize) << 16) | 960);
                if let Some(h) = centre() {
                    let _ = AllowSetForegroundWindow(ASFW_ANY);
                    let _ = PostMessageW(Some(h), WM_APP + 3, p, LPARAM(e as isize));
                }
            };
            // Les vignettes, elles, sont contre le bord gauche.
            let pid = self.app.as_ref().map(|a| a.id()).unwrap_or(0);
            let ouvert = || visibles(pid).iter().any(|r| r.x > 300);
            icone(NIN_SELECT);
            let ok = attend(2000, ouvert);
            dors(700);
            self.photo("menu");
            icone(NIN_SELECT);
            let ferme = attend(2000, || !ouvert());
            self.verifie(
                "un clic sur l'icône ouvre le menu, un autre le ferme",
                ok && ferme,
                format!("{ok} puis {ferme}"),
            );
            dors(600);
            icone(WM_CONTEXTMENU);
            let ok = attend(2000, ouvert);
            dors(400);
            touches(&[VK_ESCAPE]);
            let ferme = attend(2000, || !ouvert());
            self.verifie(
                "clic droit, puis Échap",
                ok && ferme,
                format!("{ok} puis {ferme}"),
            );
            dors(500);

            self.fait("reglages");
            let ok = attend(3000, || grande(&self.fenetres()).is_some());
            self.verifie(
                "les réglages s'ouvrent",
                ok,
                format!("{:?}", self.fenetres()),
            );
            dors(700);
            self.photo("reglages");
            if let Some(r) = grande(&self.fenetres()) {
                for (i, nom) in [
                    "apres",
                    "enregistrement",
                    "historique",
                    "raccourcis",
                    "general",
                ]
                .iter()
                .enumerate()
                {
                    souris(r.x + 90, r.y + 80 + 38 * (i as i32 + 1));
                    dors(80);
                    clic();
                    dors(450);
                    self.photo(&format!("reglages-{nom}"));
                }
                // Tirer la fenêtre par un vide de sa barre de titre.
                souris(r.x + r.l / 2, r.y + 14);
                dors(50);
                bouton(true);
                for i in 1..=6 {
                    dors(20);
                    souris(r.x + r.l / 2 - 10 * i, r.y + 14 + 6 * i);
                }
                bouton(false);
                dors(300);
                let q = grande(&self.fenetres());
                self.verifie(
                    "la barre de titre déplace la fenêtre",
                    q.is_some_and(|q| q.x != r.x && q.l == r.l && q.h == r.h),
                    format!("{r:?} puis {q:?}"),
                );
                self.photo("reglages-deplaces");
            }
            touches(&[VK_ESCAPE]);
            dors(700);

            self.fait("historique");
            let ok = attend(3000, || grande(&self.fenetres()).is_some());
            self.verifie("l'historique s'ouvre", ok, "");
            dors(900);
            self.photo("historique");
            if let Some(r) = grande(&self.fenetres()) {
                souris(r.x + 120, r.y + 160);
                dors(600);
                self.photo("historique-survol");
            }
            touches(&[VK_ESCAPE]);
            dors(700);
            let f = self.fenetres();
            self.verifie("Échap ferme tout", grande(&f).is_none(), format!("{f:?}"));
            drop(mire);
        }

        // -------------------------------------------------------- texte

        fn texte(&mut self) {
            let mire = Mire::new();
            self.lance();
            self.fait("texte");
            let avant = sequence();
            dors(200);
            self.zone(rect_px(mire.r.x + 25, mire.r.y + 205, 420, 110));
            dors(450);
            self.photo("texte-lu");
            let ok = attend(8000, || sequence() != avant && texte().is_some());
            let t = texte().unwrap_or_default();
            self.verifie(
                "le texte est lu",
                ok && t.contains("12 480") && t.contains("vendredi"),
                format!("{t:?}"),
            );
            dors(500);
            self.photo("texte-copie");
            drop(mire);
        }

        // -------------------------------------------------------- films

        fn film(&mut self, action: &str, ext: &str, touche_: u8) -> Option<PathBuf> {
            let page = Page::new(rect_px(200, 160, 560, 460), 3000);
            self.lance();
            self.fait(action);
            self.zone(rect_px(220, 230, 401, 301));
            dors(900);
            self.instant(&format!("{action}-decompte"));
            anime(&page, 3200);
            self.instant(&format!("{action}-tourne"));
            let (avant, t) = (self.temps_processeur(), Instant::now());
            anime(&page, 2500);
            let usage = (self.temps_processeur() - avant) / t.elapsed().as_secs_f64() * 100.0;
            self.dit(format!(
                "processeur pendant le film : {usage:.0} % d'un cœur"
            ));
            touches(&[VK_CONTROL, VK_SHIFT, VIRTUAL_KEY(touche_ as u16)]);
            let ok = attend(9000, || !self.fichiers(ext).is_empty());
            self.verifie(
                "le film est enregistré",
                ok,
                format!("{:?}", self.fichiers(ext)),
            );
            dors(900);
            self.photo(&format!("{action}-vignette"));
            let reste = self.fichiers("partiel");
            self.verifie(
                "rien d'inachevé ne reste",
                reste.is_empty(),
                format!("{reste:?}"),
            );
            self.fichiers(ext).first().cloned()
        }

        fn video(&mut self) {
            let Some(p) = self.film("video", "mp4", b'6') else {
                return;
            };
            let octets = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
            match relit(&p) {
                Ok((duree, images, _, milieu, son)) => {
                    self.verifie(
                        "la vidéo se relit",
                        (2.0..8.0).contains(&duree) && images as f64 >= duree * 20.0,
                        format!("{duree:.2} s, {images} images, {} Ko, {son}", octets / 1024),
                    );
                    self.verifie(
                        "taille paire de la zone",
                        (milieu.l, milieu.h) == (400, 300),
                        format!("{} x {}", milieu.l, milieu.h),
                    );
                    self.n += 1;
                    self.garde("video-relue", &milieu);
                }
                Err(e) => self.verifie("la vidéo se relit", false, e),
            }
        }

        /// Ce que l'app montre n'entre pas dans ce qu'elle capture.
        fn exclues(&mut self) {
            let dessous = Mire::en(20, 330);
            let mire = Mire::en(380, 20);
            // Le disque du décompte tombe sur le carré bleu.
            let z = rect_px(mire.r.x + 75, mire.r.y + 41, 420, 200);
            let ecarte = || {
                souris(1000, 5);
                dors(300);
            };
            for exclues in [false, true] {
                self.exclues = exclues;
                let mode = if exclues { "exclues" } else { "visibles" };
                ecarte();
                let nu = gel::par_windows(&self.ecran);
                self.lance();
                self.fait("video");
                self.zone(z);
                dors(5200);
                touches(&[VK_CONTROL, VK_SHIFT, VIRTUAL_KEY(b'6' as u16)]);
                attend(9000, || !self.fichiers("mp4").is_empty());
                dors(900);
                let film = self.fichiers("mp4").first().map(|p| relit(p));
                let (Some(Ok((_, _, premiere, _, _))), Some(nu)) = (film, nu) else {
                    self.verifie("le film se relit", false, mode);
                    continue;
                };
                let c = rect_px(z.l / 2 - 40, z.h / 2 - 50, 80, 80);
                let ecart = ecart(
                    &premiere.recadre(c),
                    &nu.recadre(c.decale(z.x - self.ecran.x, z.y - self.ecran.y)),
                );
                self.n += 1;
                self.garde(&format!("{mode}-premiere-image"), &premiere);
                self.verifie(
                    "le décompte n'est pas dans le film",
                    ecart < 12.0,
                    format!("fenêtres {mode}, écart {ecart:.1}"),
                );
                if exclues {
                    // La vignette du film est là, et personne ne la photographie.
                    let v = self.carte(z.l, z.h);
                    let attendue = nu.recadre(v.decale(-self.ecran.x, -self.ecran.y));
                    let vue = gel::par_windows(&v);
                    self.verifie(
                        "la vignette n'est pas dans l'image de Windows",
                        !self.fenetres().is_empty() && vue.is_some_and(|p| p.o == attendue.o),
                        format!("{v:?}"),
                    );
                    let avant = sequence();
                    touches(&[VK_CONTROL, VK_SHIFT, VIRTUAL_KEY(b'1' as u16)]);
                    self.zone(v);
                    let i = self.image_copiee(avant);
                    self.verifie(
                        "ni dans une capture",
                        i.as_ref().is_some_and(|i| i.o == attendue.o),
                        format!("{:?}", i.as_ref().map(|i| (i.l, i.h))),
                    );
                    if let Some(i) = i {
                        self.n += 1;
                        self.garde("exclues-capture", &i);
                    }
                }
                self.arrete();
                let _ = std::fs::remove_dir_all(self.essai.join("images"));
            }
            self.exclues = false;
            drop((dessous, mire));
        }

        fn gif(&mut self) {
            let Some(p) = self.film("gif", "gif", b'7') else {
                return;
            };
            let o = std::fs::read(&p).unwrap_or_default();
            let mut d = gif::DecodeOptions::new();
            d.set_color_output(gif::ColorOutput::RGBA);
            let Ok(mut d) = d.read_info(&o[..]) else {
                return self.verifie("le GIF se relit", false, "illisible");
            };
            let (l, h) = (d.width() as u32, d.height() as u32);
            let mut toile = vec![0u8; (l * h * 4) as usize];
            let (mut n, mut centiemes) = (0, 0u32);
            while let Ok(Some(f)) = d.read_next_frame() {
                n += 1;
                centiemes += f.delay as u32;
                for (i, c) in f.buffer.chunks(4).enumerate().filter(|c| c.1[3] == 255) {
                    let x = f.left as usize + i % f.width as usize;
                    let y = f.top as usize + i / f.width as usize;
                    let o = (y * l as usize + x) * 4;
                    toile[o..o + 4].copy_from_slice(c);
                }
            }
            let duree = centiemes as f64 / 100.0;
            self.verifie(
                "le GIF se relit",
                (l, h) == (400, 300) && (2.0..8.0).contains(&duree) && n as f64 > duree * 8.0,
                format!("{l} x {h}, {duree:.2} s, {n} images, {} Ko", o.len() / 1024),
            );
            self.n += 1;
            self.garde("gif-relu", &Pixels::de_rgba(l, h, toile));
        }

        // -------------------------------------------------------- défilante

        fn defilante(&mut self) {
            const H: i32 = 2600;
            let page = Page::new(rect_px(180, 140, 560, 500), H);
            self.lance();
            self.fait("defilante");
            let z = page.contenu();
            self.zone(rect_px(z.x, z.y, z.l, z.h));
            dors(900);
            self.photo("defilante");
            let avant = sequence();
            let ok = attend(30_000, || {
                sequence() != avant && presse_papiers("PNG").is_some()
            });
            let i = presse_papiers("PNG").and_then(|o| formats::lire_png(&o));
            self.verifie(
                "la page entière est assemblée",
                ok && i.as_ref().is_some_and(|i| i.h as i32 == H),
                format!("{:?} pour {} x {H}", i.as_ref().map(|i| (i.l, i.h)), z.l),
            );
            if let Some(i) = i {
                // Chaque bande porte son rang, en noir et blanc.
                let faux = (0..i.h as i32 / BANDE)
                    .filter(|b| rang(&i, b * BANDE + BANDE / 2) != Some(*b))
                    .count();
                self.verifie(
                    "aucune ligne perdue ni répétée",
                    faux == 0,
                    format!("{faux}"),
                );
                self.n += 1;
                self.garde("defilante-image", &i.taille(i.l / 2, i.h / 2));
            }
            dors(800);
            self.photo("defilante-vignette");
        }

        /// Une vraie page, dans un vrai navigateur.
        fn navigateur(&mut self) {
            let html = self.essai.join("page.html");
            let mut t = String::from(
                "<!doctype html><meta charset=utf-8><title>Page</title><style>body{margin:0;\
                 font:16px/1.5 'Segoe UI'}header{position:sticky;top:0;background:#fff;\
                 border-bottom:1px solid #ddd;padding:12px 24px;font-weight:600}\
                 nav{position:fixed;left:0;top:50px;width:150px;padding:16px 24px;color:#666}\
                 main{padding:8px 24px 40px 210px}</style><header>En-tête qui reste</header>\
                 <nav>Accueil<br>Tarifs<br>Aide</nav><main>",
            );
            for i in 1..=60 {
                t += &format!(
                    "<h3>Partie {i}</h3><p>Le paragraphe {i} parle de {} choses et en oublie {}.</p>",
                    i * 37 % 101,
                    i * 53 % 89
                );
            }
            let _ = std::fs::write(&html, t);
            let edge = [
                r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
                r"C:\Program Files\Google\Chrome\Application\chrome.exe",
            ]
            .into_iter()
            .find(|p| Path::new(p).exists());
            let Some(edge) = edge else {
                return self.dit("pas de navigateur ici");
            };
            let mut nav = Command::new(edge)
                .arg(format!("--app=file:///{}", html.display()).replace('\\', "/"))
                .arg(format!(
                    "--user-data-dir={}",
                    self.essai.join("navigateur").display()
                ))
                .args([
                    "--no-first-run",
                    "--no-default-browser-check",
                    "--window-position=60,40",
                    "--window-size=800,640",
                ])
                .spawn()
                .ok();
            let ok = attend(20_000, || titre_visible("Page").is_some());
            dors(2500);
            self.lance();
            if !ok {
                self.photo("navigateur-absent");
                self.dit("le navigateur ne s'est pas ouvert");
            } else {
                self.fait("defilante");
                self.zone(rect_px(70, 90, 760, 560));
                dors(1200);
                self.photo("navigateur");
                let avant = sequence();
                let ok = attend(45_000, || {
                    sequence() != avant && presse_papiers("PNG").is_some()
                });
                let i = presse_papiers("PNG").and_then(|o| formats::lire_png(&o));
                self.verifie(
                    "page du navigateur assemblée",
                    ok && i.as_ref().is_some_and(|i| i.h > 4000),
                    format!("{:?}", i.as_ref().map(|i| (i.l, i.h))),
                );
                if let Some(i) = i {
                    self.n += 1;
                    let k = (2600.0 / i.h as f32).min(1.0);
                    let p = i.taille((i.l as f32 * k) as u32, (i.h as f32 * k) as u32);
                    self.garde("navigateur-image", &p);
                    let haut = i.recadre(rect_px(0, 0, i.l as i32, 1300.min(i.h as i32)));
                    self.garde("navigateur-haut", &haut);
                }
            }
            if let Some(n) = &mut nav {
                let _ = n.kill();
            }
            if let Some(h) = titre_visible("Page") {
                unsafe {
                    let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
                }
            }
            dors(800);
        }

        // -------------------------------------------------------- installation

        fn installe(&mut self) {
            let d = self.essai.join("telechargement");
            let _ = std::fs::create_dir_all(&d);
            let programme = d.join("BreezyShot-essai.exe");
            if std::fs::copy(&self.exe, &programme).is_err() {
                return self.verifie("copie de l'installateur", false, "");
            }
            let app = std::mem::replace(&mut self.exe, programme);
            let mut i = self.commande(&[]).spawn().expect("installateur");
            let pid = i.id();
            let ok = attend(6000, || !visibles(pid).is_empty());
            self.verifie("l'installateur s'ouvre", ok, format!("{:?}", visibles(pid)));
            dors(1300);
            self.photo("installateur");
            if let Some(r) = visibles(pid).first() {
                // Le premier clic donne aussi le clavier à la fenêtre.
                souris(r.x + r.l / 2, r.y + 405);
                dors(150);
                clic();
                souris(r.x + r.l / 2, r.y + 200);
            }
            dors(350);
            self.instant("installateur-marche");
            let pose = self.essai.join("programmes/BreezyShot/breezyshot.exe");
            let ok = attend(8000, || pose.exists());
            self.verifie("l'app est posée", ok, format!("{pose:?}"));
            dors(1800);
            self.photo("installateur-fini");
            let lien = self.essai.join("menu/BreezyShot.lnk");
            self.verifie("raccourci du menu Démarrer", lien.exists(), "");
            touches(&[VK_RETURN]);
            dors(350);
            self.instant("installateur-envol");
            let ok = attend(8000, || {
                matches!(i.try_wait(), Ok(Some(_))) && centre().is_some()
            });
            self.verifie("l'app installée prend le relais", ok, "");
            let _ = i.kill();
            dors(900);

            // Par-dessus, app ouverte : elle se ferme, la nouvelle la remplace.
            let mut i = self.commande(&[]).spawn().expect("installateur");
            let pid = i.id();
            attend(6000, || !visibles(pid).is_empty());
            dors(900);
            let avant = std::fs::metadata(&pose).and_then(|m| m.modified()).ok();
            if let Some(r) = visibles(pid).iter().find(|r| r.l > 600) {
                souris(r.x + r.l / 2, r.y + 200);
                dors(50);
                clic();
            }
            touches(&[VK_RETURN]);
            let ok = attend(15_000, || {
                std::fs::metadata(&pose).and_then(|m| m.modified()).ok() != avant
            });
            dors(1500);
            self.photo("mise-a-jour");
            self.verifie("mise à jour, app ouverte", ok, "");
            touches(&[VK_RETURN]);
            attend(8000, || matches!(i.try_wait(), Ok(Some(_))));
            let _ = i.kill();
            dors(900);

            self.exe = pose.clone();
            let lancee = self.commande(&["--desinstaller"]).spawn();
            let Ok(mut i) = lancee else {
                self.exe = app;
                return self.verifie("désinstallation", false, "pas d'exe");
            };
            let pid = i.id();
            attend(6000, || !visibles(pid).is_empty());
            dors(1200);
            self.photo("desinstallation");
            if let Some(r) = visibles(pid).iter().find(|r| r.l > 600) {
                souris(r.x + r.l / 2 + 80, r.y + 405);
                dors(150);
                clic();
            }
            let ok = attend(15_000, || !pose.exists());
            dors(1300);
            self.photo("desinstallation-finie");
            let dossier = self.essai.join("programmes/BreezyShot");
            let reste: Vec<_> = [&lien, &dossier, &pose]
                .into_iter()
                .filter(|p| p.exists())
                .collect();
            self.verifie(
                "tout est retiré",
                ok && reste.is_empty(),
                format!("{reste:?}"),
            );
            self.verifie(
                "les réglages restent",
                self.essai.join("reglages/reglages.json").exists(),
                "",
            );
            touches(&[VK_RETURN]);
            attend(5000, || matches!(i.try_wait(), Ok(Some(_))));
            let _ = i.kill();
            self.exe = app;
        }

        /// Par-dessus la 0.8.5 qui tourne, comme chez quelqu'un qui l'a déjà.
        fn migration(&mut self) {
            let Ok(ancienne) = std::env::var("BREEZYSHOT_ANCIENNE") else {
                return self.dit("aucune ancienne version à remplacer");
            };
            let pose = self.essai.join("programmes/BreezyShot/breezyshot.exe");
            let programme = self.essai.join("telechargement/BreezyShot-essai.exe");
            for (de, vers) in [
                (PathBuf::from(ancienne), &pose),
                (self.exe.clone(), &programme),
            ] {
                let _ = std::fs::create_dir_all(vers.parent().unwrap_or(vers));
                if let Err(e) = std::fs::copy(de, vers) {
                    return self.verifie("les deux versions en place", false, e);
                }
            }
            let taille = |p: &Path| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
            let neuve = std::mem::replace(&mut self.exe, pose.clone());
            let mut vieille = self.commande(&["--discret"]).spawn().expect("0.8.5");
            let pid = vieille.id();
            let mire = Mire::new();
            let ok = attend(30_000, || {
                touches(&[VK_CONTROL, VK_SHIFT, VIRTUAL_KEY(b'1' as u16)]);
                attend(400, || plein_ecran(pid, &self.ecran))
            });
            self.verifie("la 0.8.5 tourne", ok, "");
            // Son écran figé couvrirait l'installateur, et sa page met un moment à écouter.
            let ok = attend(8000, || {
                dors(400);
                touches(&[VK_ESCAPE]);
                attend(400, || !plein_ecran(pid, &self.ecran))
            });
            self.verifie("elle est au repos", ok, "");
            dors(1000);

            self.exe = programme;
            let mut i = self.commande(&[]).spawn().expect("installateur");
            let pid = i.id();
            attend(6000, || !visibles(pid).is_empty());
            dors(1300);
            self.photo("migration");
            if let Some(r) = visibles(pid).first() {
                souris(r.x + r.l / 2, r.y + 405);
                dors(150);
                clic();
                souris(r.x + r.l / 2, r.y + 200);
            }
            let ok = attend(20_000, || taille(&pose) == taille(&neuve));
            self.verifie(
                "la nouvelle a pris sa place",
                ok,
                format!("{}", taille(&pose)),
            );
            let ok = attend(3000, || matches!(vieille.try_wait(), Ok(Some(_))));
            self.verifie("la 0.8.5 s'est fermée", ok, "");
            let _ = vieille.kill();
            dors(1800);
            self.photo("migration-finie");
            touches(&[VK_RETURN]);
            let ok = attend(8000, || {
                matches!(i.try_wait(), Ok(Some(_))) && centre().is_some()
            });
            self.verifie("la nouvelle prend le relais", ok, "");
            let _ = i.kill();
            dors(900);
            touches(&[VK_CONTROL, VK_SHIFT, VIRTUAL_KEY(b'1' as u16)]);
            dors(700);
            self.photo("migration-zone");
            touches(&[VK_ESCAPE]);
            dors(400);
            drop(mire);
            self.exe = pose;
            let _ = self.commande(&["--quitter"]).status();
            let ok = attend(4000, || centre().is_none());
            self.verifie("--quitter arrête l'app installée", ok, "");
            self.exe = neuve;
        }

        /// Aux vraies places, comme chez quelqu'un qui a la 0.8.5, sa licence, ses réglages et une
        /// capture : l'installateur, l'app, puis le retrait.
        fn vrai(&mut self) {
            if std::env::var_os("CI").is_none() {
                return self.dit("aux vraies places : seulement sur une machine jetable");
            }
            let Ok(ancienne) = std::env::var("BREEZYSHOT_ANCIENNE") else {
                return self.dit("aucune ancienne version à remplacer");
            };
            let place = |v: &str, reste: &str| {
                PathBuf::from(std::env::var_os(v).unwrap_or_default()).join(reste)
            };
            let pose = place("LOCALAPPDATA", r"Programs\BreezyShot\breezyshot.exe");
            let programme = place("USERPROFILE", r"Downloads\BreezyShot-essai.exe");
            let reglages = place("APPDATA", r"BreezyShot\reglages.json");
            let licence = place("APPDATA", r"BreezyShot\licence.txt");
            let lien = place(
                "APPDATA",
                r"Microsoft\Windows\Start Menu\Programs\BreezyShot.lnk",
            );
            let navigateur = place("LOCALAPPDATA", "dev.breezyshot.desktop");
            for (de, vers) in [
                (PathBuf::from(ancienne), &pose),
                (self.exe.clone(), &programme),
            ] {
                let _ = std::fs::create_dir_all(vers.parent().unwrap_or(vers));
                if let Err(e) = std::fs::copy(de, vers) {
                    return self.verifie("les deux versions en place", false, e);
                }
            }
            let _ = std::fs::create_dir_all(reglages.parent().unwrap_or(&reglages));
            let _ = std::fs::write(
                &reglages,
                r#"{"version":9,"animations":"normales","demarrer_avec_systeme":true,
                "vignette":{"afficher":true,"coin":"bas_droite","duree_s":20},
                "historique":{"gardes":200}}"#,
            );
            let _ = std::fs::write(&licence, include_str!("../essais/licence-essai.txt"));
            // La 0.8.5 inscrit son démarrage quand on l'allume dans les réglages.
            registre::ecrit_texte(
                r"Software\Microsoft\Windows\CurrentVersion\Run",
                "BreezyShot",
                &format!("\"{}\" --discret", pose.display()),
            );
            let taille = |p: &Path| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
            let lit = |cle: &str, nom: &str| {
                registre::lit_texte(
                    registre::UTILISATEUR,
                    &format!(r"Software\Microsoft\Windows\CurrentVersion\{cle}"),
                    nom,
                )
                .unwrap_or_default()
            };

            // La 0.8.5 prend une capture.
            self.vrai = true;
            let neuve = std::mem::replace(&mut self.exe, pose.clone());
            let mut vieille = self.commande(&["--discret"]).spawn().expect("0.8.5");
            let pid = vieille.id();
            let mire = Mire::new();
            let z = rect_px(mire.r.x + 40, mire.r.y + 60, 300, 180);
            let ok = attend(30_000, || {
                touches(&[VK_CONTROL, VK_SHIFT, VIRTUAL_KEY(b'1' as u16)]);
                attend(400, || plein_ecran(pid, &self.ecran))
            });
            self.verifie("la 0.8.5 tourne aux vraies places", ok, "");
            dors(1500);
            let avant = sequence();
            self.zone(z);
            let i = self.image_copiee(avant).map(|i| (i.l, i.h));
            self.verifie("elle capture", i.is_some(), format!("{i:?}"));
            dors(2500);

            // L'installateur neuf, depuis les téléchargements.
            self.exe = programme.clone();
            let mut i = self.commande(&[]).spawn().expect("installateur");
            let pid = i.id();
            attend(6000, || !visibles(pid).is_empty());
            dors(1300);
            if let Some(r) = visibles(pid).first() {
                souris(r.x + r.l / 2, r.y + 405);
                dors(150);
                clic();
                souris(r.x + r.l / 2, r.y + 200);
            }
            let ok = attend(20_000, || taille(&pose) == taille(&neuve));
            self.verifie(
                "la neuve prend la place de la 0.8.5",
                ok,
                format!("{}", taille(&pose)),
            );
            let ok = attend(4000, || matches!(vieille.try_wait(), Ok(Some(_))));
            self.verifie("la 0.8.5 s'est fermée", ok, "");
            let _ = vieille.kill();
            dors(1800);
            touches(&[VK_RETURN]);
            let ok = attend(8000, || {
                matches!(i.try_wait(), Ok(Some(_))) && centre().is_some()
            });
            self.verifie("elle démarre", ok, "");
            let _ = i.kill();
            self.exe = pose.clone();
            dors(900);
            touches(&[VK_ESCAPE]);
            dors(700);
            let (version, retrait) = (
                lit(r"Uninstall\BreezyShot", "DisplayVersion"),
                lit(r"Uninstall\BreezyShot", "UninstallString"),
            );
            self.verifie(
                "Windows la connaît",
                version == env!("CARGO_PKG_VERSION") && retrait.contains("breezyshot.exe"),
                format!("{version}, {retrait}"),
            );
            self.verifie("raccourci du menu Démarrer", lien.exists(), "");
            self.verifie(
                "le navigateur de la 0.8.5 est parti",
                !navigateur.exists(),
                format!("{navigateur:?}"),
            );
            self.verifie(
                "elle démarre toujours avec Windows",
                lit("Run", "BreezyShot").contains("--discret"),
                lit("Run", "BreezyShot"),
            );

            // L'app installée, avec ce que la 0.8.5 a laissé.
            souris(5, 5);
            dors(300);
            let modele = gel::par_windows(&z);
            let avant = sequence();
            touches(&[VK_CONTROL, VK_SHIFT, VIRTUAL_KEY(b'1' as u16)]);
            self.zone(z);
            let i = self.image_copiee(avant);
            self.verifie(
                "la zone est copiée au pixel près",
                i.is_some() && i.map(|i| i.o) == modele.map(|i| i.o),
                "",
            );
            dors(1000);
            let mut pid = 0;
            if let Some(h) = centre() {
                unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
            }
            let v = visibles(pid);
            self.verifie(
                "la vignette garde son coin",
                v.iter().any(|r| r.x > self.ecran.l / 2),
                format!("{v:?}"),
            );
            for (f, dit) in [
                ("historique", "la licence ouvre l'historique"),
                ("reglages", "les réglages s'ouvrent"),
            ] {
                self.fait(f);
                let ok = attend(4000, || grande(&visibles(pid)).is_some());
                self.verifie(dit, ok, "");
                dors(1200);
                self.photo(&format!("vrai-{f}"));
                touches(&[VK_ESCAPE]);
                dors(700);
            }

            // Le retrait garde ce qui est à l'utilisateur.
            let mut i = self.commande(&["--desinstaller"]).spawn().expect("retrait");
            let pid = i.id();
            attend(6000, || !visibles(pid).is_empty());
            dors(1200);
            if let Some(r) = visibles(pid).iter().find(|r| r.l > 600) {
                souris(r.x + r.l / 2 + 80, r.y + 405);
                dors(150);
                clic();
            }
            let ok = attend(15_000, || !pose.exists());
            dors(1300);
            let reste = [
                lien.exists(),
                pose.parent().is_some_and(|d| d.exists()),
                !lit(r"Uninstall\BreezyShot", "DisplayVersion").is_empty(),
                !lit("Run", "BreezyShot").is_empty(),
            ];
            self.verifie(
                "tout est retiré",
                ok && !reste.contains(&true),
                format!("{reste:?}"),
            );
            self.verifie(
                "les réglages et la licence restent",
                reglages.exists() && licence.exists(),
                "",
            );
            touches(&[VK_RETURN]);
            attend(5000, || matches!(i.try_wait(), Ok(Some(_))));
            let _ = i.kill();
            drop(mire);
            let journal = place("LOCALAPPDATA", r"BreezyShot\Journal\breezyshot.log");
            self.dit(std::fs::read_to_string(journal).unwrap_or_default());
            self.exe = neuve;
            self.vrai = false;
        }

        // -------------------------------------------------------- mesures

        fn temps_processeur(&self) -> f64 {
            self.app.as_ref().map(|a| processeur(a.id())).unwrap_or(0.0)
        }

        // -------------------------------------------------------- épingles, .breezy, thème, échelle

        /// Où est la vignette d'une capture de `l` × `h`.
        fn carte(&self, l: i32, h: i32) -> RectPx {
            let v = self.fenetres().into_iter().max_by_key(|r| r.h);
            let (v, k) = (v.unwrap_or(self.ecran), self.k);
            let taille = (v.l as f32 / k, v.h as f32 / k);
            let r = Vignettes::cible(Coin::BasGauche, taille, l as u32, h as u32);
            let px = |x: f32| (x * k).round() as i32;
            rect_px(v.x + px(r.x), v.y + px(r.y), px(r.l), px(r.h))
        }
        /// Un des boutons ronds de la vignette, compté depuis la droite.
        fn rond(&self, c: RectPx, n: i32) {
            souris(c.x + c.l / 2, c.y + c.h / 2);
            dors(350);
            let px = |x: i32| (x as f32 * self.k) as i32;
            souris(c.droite() - px(25 + 36 * n), c.y + px(25));
            dors(250);
        }
        fn image_copiee(&self, avant: u32) -> Option<Pixels> {
            attend(5000, || {
                sequence() != avant && presse_papiers("PNG").is_some()
            });
            (sequence() != avant)
                .then(|| presse_papiers("PNG"))
                .flatten()
                .and_then(|o| formats::lire_png(&o))
        }

        fn epingle(&mut self) {
            let mire = Mire::new();
            self.lance();
            let z = rect_px(mire.r.x + 20, mire.r.y + 80, 300, 200);
            touches(&[VK_CONTROL, VK_SHIFT, VIRTUAL_KEY(b'1' as u16)]);
            self.zone(z);
            dors(1100);
            let c = self.carte(z.l, z.h);
            self.rond(c, 2);
            self.photo("epingle-bouton");
            let avant = self.fenetres();
            clic();
            let neuve = || self.fenetres().into_iter().find(|r| !avant.contains(r));
            let ok = attend(3000, || neuve().is_some());
            let Some(e) = neuve() else {
                return self.verifie("la capture s'épingle", ok, format!("{avant:?}"));
            };
            self.verifie("la capture s'épingle", ok, format!("{e:?}"));
            let (x, y) = e.centre();
            souris(x, y);
            dors(500);
            self.photo("epingle");
            clic();
            for _ in 0..4 {
                roule(1);
                dors(60);
            }
            // En plein mouvement comme après, la fenêtre contient toute l'image.
            let ici = |b: &Banc| b.fenetres().into_iter().find(|r| !avant.contains(r));
            let pendant = ici(self);
            dors(500);
            self.photo("epingle-agrandie");
            let l = [pendant, ici(self)];
            self.verifie(
                "une épingle agrandie se voit en entier",
                l.iter()
                    .flatten()
                    .filter(|r| r.l >= 439 && r.h >= 292)
                    .count()
                    == 2,
                format!("{l:?}"),
            );
            touche(VK_MENU, true);
            for _ in 0..5 {
                roule(-1);
                dors(60);
            }
            touche(VK_MENU, false);
            dors(500);
            self.photo("epingle-transparente");
            let s = sequence();
            touches(&[VK_CONTROL, VIRTUAL_KEY(b'C' as u16)]);
            let i = self.image_copiee(s).map(|i| (i.l as i32, i.h as i32));
            self.verifie(
                "Ctrl+C copie l'épingle entière",
                i == Some((z.l, z.h)),
                format!("{i:?}"),
            );
            dors(400);
            let n = self.fenetres().len();
            touches(&[VK_ESCAPE]);
            let ok = attend(2000, || self.fenetres().len() < n);
            self.verifie(
                "Échap ferme l'épingle",
                ok,
                format!("{:?}", self.fenetres()),
            );
            drop(mire);
        }

        fn breezy(&mut self) {
            let mut p = Pixels::uni(640, 400, hex(0xEAF2FB));
            p.colle(&Pixels::uni(300, 180, hex(0x3C7DD9)), 280, 160);
            let mut d = Document::new(640, 400);
            d.ajoute(Objet::new(
                Corps::Rectangle {
                    r: rect(60.0, 60.0, 220.0, 120.0),
                    plein: true,
                    arrondi: 0.0,
                },
                hex(0xE5484D),
                1,
                1.0,
            ));
            let f = self.essai.join("croquis.breezy");
            let o = breezy::ecrire(&p, &d.json()).expect("fichier .breezy");
            let _ = std::fs::write(&f, o);
            // L'app est fermée : le fichier la lance.
            self.app = self.commande(&[&f.to_string_lossy()]).spawn().ok();
            let ok = attend(8000, || grande(&self.fenetres()).is_some());
            self.verifie(
                "un .breezy ouvre l'éditeur",
                ok,
                format!("{:?}", self.fenetres()),
            );
            dors(900);
            self.photo("breezy");
            let s = sequence();
            touches(&[VK_CONTROL, VIRTUAL_KEY(b'C' as u16)]);
            let i = self.image_copiee(s);
            let c = i.as_ref().map(|i| (i.l, i.h, i.lire(100, 100)));
            self.verifie(
                "l'annotation est revenue",
                c == Some((640, 400, Some(hex(0xE5484D)))),
                format!("{c:?}"),
            );
            touches(&[VK_ESCAPE]);
            dors(800);
            let f = self.essai.join("abime.breezy");
            let _ = std::fs::write(&f, b"PK\x03\x04 pas une archive");
            let _ = self.commande(&[&f.to_string_lossy()]).status();
            dors(900);
            self.photo("breezy-abime");
        }

        fn pause(&mut self) {
            let page = Page::new(rect_px(200, 160, 560, 460), 3000);
            self.lance();
            self.fait("video");
            self.zone(rect_px(220, 230, 400, 300));
            anime(&page, 4600);
            let Some(p) = self.fenetres().into_iter().find(|r| r.h == 132) else {
                return self.verifie("la pilule est là", false, format!("{:?}", self.fenetres()));
            };
            let avant = self.fenetres();
            touches(&[VK_CONTROL, VK_SHIFT, VIRTUAL_KEY(b'1' as u16)]);
            anime(&page, 600);
            let f = self.fenetres();
            self.verifie(
                "pendant un film, les autres captures attendent",
                f.len() == avant.len(),
                format!("{f:?}"),
            );
            // De droite à gauche : arrêter, pause, micro.
            let (x, y) = (p.droite() - 66, p.y + 66);
            souris(x - 36, y);
            dors(300);
            clic();
            anime(&page, 2500);
            self.instant("pause");
            clic();
            anime(&page, 1200);
            souris(x, y);
            dors(200);
            clic();
            attend(9000, || !self.fichiers("mp4").is_empty());
            let relu = self.fichiers("mp4").first().map(|p| relit(p));
            match relu {
                Some(Ok((duree, images, _, _, son))) => self.verifie(
                    "la pause ne se voit pas dans le film",
                    (1.8..5.6).contains(&duree),
                    format!("{duree:.2} s, {images} images, {son}"),
                ),
                e => self.verifie(
                    "le film en pause se relit",
                    false,
                    format!("{:?}", e.map(|e| e.err())),
                ),
            }
            // Un film annulé avant son départ ne laisse rien.
            self.fait("video");
            self.zone(rect_px(220, 230, 400, 300));
            dors(1200);
            touches(&[VK_ESCAPE]);
            dors(1500);
            let n = self.fichiers("mp4").len();
            self.verifie(
                "annulé pendant le décompte, rien ne reste",
                n == 1,
                format!("{n}"),
            );
        }

        fn molette(&mut self) {
            const H: i32 = 1800;
            let page = Page::new(rect_px(180, 140, 560, 500), H);
            self.lance();
            self.fait("defilante");
            let z = page.contenu();
            self.zone(rect_px(z.x, z.y, z.l, z.h));
            dors(700);
            let avant = sequence();
            // Un pas en arrière, puis jusqu'en bas, à la main.
            for n in 0..60 {
                roule(if n == 3 { 1 } else { -1 });
                dors(110);
                if sequence() != avant {
                    break;
                }
            }
            dors(300);
            self.photo("molette");
            touches(&[VK_RETURN]);
            let i = self.image_copiee(avant);
            let d = i.as_ref().map(|i| (i.l, i.h));
            self.verifie(
                "la page se recolle à la molette",
                d.is_some_and(|d| d.1 as i32 == H),
                format!("{d:?} pour {} x {H}", z.l),
            );
            if let Some(i) = i {
                let faux = (0..i.h as i32 / BANDE)
                    .filter(|b| rang(&i, b * BANDE + BANDE / 2) != Some(*b))
                    .count();
                self.verifie(
                    "aucune ligne perdue ni répétée",
                    faux == 0,
                    format!("{faux}"),
                );
            }
        }

        /// Chaque fenêtre, telle qu'elle est.
        fn tour(&mut self, nom: &str) {
            let e = self.ecran;
            let mire = Mire::en(e.x + 220, e.y + 180);
            let ecarte = || {
                souris(e.x + 5, e.y + 5);
                dors(200);
            };
            ecarte();
            self.lance();
            let _ = self.commande(&[]).status();
            dors(900);
            self.photo(&format!("{nom}-barre"));
            touches(&[VK_ESCAPE]);
            dors(400);
            let z = rect_px(mire.r.x + 21, mire.r.y + 53, 377, 211);
            ecarte();
            let modele = gel::par_windows(&z);
            let avant = sequence();
            touches(&[VK_CONTROL, VK_SHIFT, VIRTUAL_KEY(b'1' as u16)]);
            self.zone(z);
            let i = self.image_copiee(avant);
            self.verifie(
                "la zone est copiée au pixel près",
                i.is_some() && i.as_ref().map(|i| &i.o) == modele.as_ref().map(|i| &i.o),
                format!("{:?}", i.as_ref().map(|i| (i.l, i.h))),
            );
            dors(1000);
            let c = self.carte(z.l, z.h);
            self.rond(c, 3);
            self.photo(&format!("{nom}-vignette"));
            clic();
            let ok = attend(4000, || grande(&self.fenetres()).is_some());
            self.verifie("Annoter ouvre l'éditeur", ok, "");
            dors(900);
            self.photo(&format!("{nom}-editeur"));
            touches(&[VK_ESCAPE]);
            dors(700);
            for f in ["reglages", "historique"] {
                self.fait(f);
                attend(3000, || grande(&self.fenetres()).is_some());
                dors(900);
                self.photo(&format!("{nom}-{f}"));
                touches(&[VK_ESCAPE]);
                dors(600);
            }
            // Le contour d'un film reste dehors : les quatre bords de la zone sont intacts, hors
            // du disque du décompte.
            let z = rect_px(mire.r.x + 21, mire.r.y + 320, 420, 60);
            ecarte();
            let vierge = gel::par_windows(&z);
            self.fait("video");
            self.zone(z);
            dors(1300);
            self.instant(&format!("{nom}-film"));
            let bord = gel::par_windows(&z).zip(vierge).map(|(p, v)| {
                let (l, h) = (p.l as i32, p.h as i32);
                (0..l)
                    .flat_map(|x| (0..h).map(move |y| (x, y)))
                    .filter(|(x, y)| *x == 0 || *y == 0 || *x == l - 1 || *y == h - 1)
                    .filter(|(x, _)| *x < 40 || *x >= l - 40)
                    .all(|(x, y)| p.lire(x, y) == v.lire(x, y))
            });
            self.verifie(
                "le contour reste hors du film",
                bord == Some(true),
                format!("{bord:?}"),
            );
            touches(&[VK_ESCAPE]);
            dors(800);
            self.arrete();
            drop(mire);
        }
        fn sombre(&mut self) {
            self.regle(r#"{"version":9,"animations":"normales","theme":"sombre"}"#);
            self.tour("sombre");
        }
        fn echelle(&mut self) {
            if !taille_ecran(1920, 1080) {
                self.dit("l'écran reste à sa taille");
            }
            for p in [125, 150] {
                if !echelle(0, p) {
                    self.dit(format!("Windows refuse l'échelle {p} %"));
                    continue;
                }
                dors(2500);
                let Some(e) = gel::ecrans().into_iter().next() else {
                    continue;
                };
                let ok = (e.k * 100.0 - p as f32).abs() < 1.0;
                self.verifie("Windows applique l'échelle", ok, format!("{p} % : {e:?}"));
                (self.ecran, self.k) = (e.r, e.k);
                self.tour(&format!("echelle-{p}"));
            }
            echelle(0, 100);
        }

        /// Les autres écrans, s'il y en a : chacun à sa place et à son échelle.
        fn ecrans(&mut self) {
            let n = gel::ecrans().len();
            if n < 2 {
                return self.dit("un seul écran");
            }
            for n in 1..n {
                echelle(n, [125, 150][(n - 1) % 2]);
            }
            dors(2500);
            let tous = gel::ecrans();
            self.dit(format!("{tous:?}"));
            for e in &tous[1..] {
                (self.ecran, self.k) = (e.r, e.k);
                self.tour(&format!("ecran-{}", e.num));
            }

            // Une zone sur un écran, le plein écran sur l'autre, sans relancer l'app.
            let (a, b) = (tous[0].r, tous[1].r);
            let mires = [a, b].map(|r| Mire::en(r.x + 220, r.y + 180));
            (self.ecran, self.k) = (a, tous[0].k);
            self.lance();
            souris(b.x + 5, b.y + 5);
            dors(200);
            let modele = gel::par_windows(&b);
            let avant = sequence();
            touches(&[VK_CONTROL, VK_SHIFT, VIRTUAL_KEY(b'2' as u16)]);
            let i = self.image_copiee(avant);
            let memes = i.as_ref().zip(modele.as_ref()).map(|(i, m)| {
                let ecarts = i.o.chunks(4).zip(m.o.chunks(4)).filter(|c| c.0 != c.1);
                (i.l == m.l && i.h == m.h).then(|| ecarts.count())
            });
            self.verifie(
                "le plein écran suit le pointeur",
                matches!(memes, Some(Some(n)) if n < 4000),
                format!("{memes:?} pixels d'écart"),
            );
            dors(1200);
            touches(&[VK_CONTROL, VK_SHIFT, VIRTUAL_KEY(b'1' as u16)]);
            let voiles = |b: &Banc| {
                let l = b.fenetres();
                tous.iter().filter(|e| l.contains(&e.r)).count()
            };
            let ok = attend(3000, || voiles(self) == tous.len());
            let n = voiles(self);
            self.verifie("un voile sur chaque écran", ok, n);
            dors(600);
            self.photo("ecrans-voile-1");
            self.ecran = b;
            self.photo("ecrans-voile-2");
            touches(&[VK_ESCAPE]);
            attend(3000, || voiles(self) == 0);

            // Une épingle passe d'un écran à l'autre.
            (self.ecran, self.k) = (b, tous[1].k);
            if let Some(e) = self.epingle_dans(&mires[1]) {
                let (de, vers) = (e.centre(), a.centre());
                souris(de.0, de.1);
                dors(200);
                bouton(true);
                for i in 1..=24 {
                    let part = |a: i32, b: i32| a + (b - a) * i / 24;
                    souris(part(de.0, vers.0), part(de.1, vers.1));
                    dors(16);
                }
                bouton(false);
                dors(700);
            }
            let f = self.fenetres();
            let ok = f.iter().any(|r| {
                let c = r.centre();
                r.h < 500 && (c.0 - a.centre().0).abs() < 40 && (c.1 - a.centre().1).abs() < 40
            });
            self.verifie("une épingle change d'écran", ok, format!("{f:?}"));
            self.ecran = a;
            self.photo("ecrans-epingle");
            self.arrete();
            drop(mires);
        }

        /// Capture un morceau de la mire et l'épingle depuis sa vignette.
        fn epingle_dans(&mut self, m: &Mire) -> Option<RectPx> {
            let z = rect_px(m.r.x + 20, m.r.y + 80, 300, 200);
            touches(&[VK_CONTROL, VK_SHIFT, VIRTUAL_KEY(b'1' as u16)]);
            self.zone(z);
            dors(1100);
            let c = self.carte(z.l, z.h);
            self.rond(c, 2);
            let avant = self.fenetres();
            clic();
            let neuve = || self.fenetres().into_iter().find(|r| !avant.contains(r));
            attend(3000, || neuve().is_some());
            dors(500);
            neuve()
        }

        /// Un écran s'en va, une épingle posée dessus et le choix d'une zone en cours.
        /// `BREEZYSHOT_DEBRANCHE` : l'outil qui retire un écran virtuel.
        fn debranche(&mut self) {
            let (tous, outil) = (gel::ecrans(), std::env::var("BREEZYSHOT_DEBRANCHE"));
            let (Some(e), Ok(outil), true) = (tous.last(), outil, tous.len() > 1) else {
                return self.dit("aucun écran à débrancher");
            };
            (self.ecran, self.k) = (e.r, e.k);
            let mire = Mire::en(e.r.x + 220, e.r.y + 180);
            self.lance();
            let posee = self.epingle_dans(&mire);
            self.verifie(
                "la capture s'épingle",
                posee.is_some(),
                format!("{posee:?}"),
            );
            touches(&[VK_CONTROL, VK_SHIFT, VIRTUAL_KEY(b'1' as u16)]);
            attend(3000, || self.fenetres().contains(&e.r));
            let _ = Command::new(outil).args(["enableidd", "0"]).status();
            let ok = attend(8000, || gel::ecrans().len() < tous.len());
            dors(2500);
            let restent = gel::ecrans();
            self.verifie("Windows retire l'écran", ok, format!("{restent:?}"));
            let f = self.fenetres();
            let vue = |r: &RectPx| {
                let c = r.centre();
                restent.iter().any(|e| e.r.contient(c.0, c.1))
            };
            let ok = !f.is_empty() && f.iter().all(vue);
            self.verifie(
                "tout revient sur les écrans qui restent",
                ok,
                format!("{f:?}"),
            );
            let e = restent[0];
            (self.ecran, self.k) = (e.r, e.k);
            self.photo("ecran-debranche");
            souris(e.r.x + 5, e.r.y + 5);
            dors(200);
            let avant = sequence();
            touches(&[VK_CONTROL, VK_SHIFT, VIRTUAL_KEY(b'2' as u16)]);
            let i = self.image_copiee(avant).map(|i| (i.l as i32, i.h as i32));
            let ok = i == Some((e.r.l, e.r.h));
            self.verifie("une capture marche encore", ok, format!("{i:?}"));
            self.arrete();
            drop(mire);
        }

        /// La même épreuve pour deux versions de l'app : lancement, mémoire de tous ses
        /// processus, temps entre la touche et l'écran figé.
        fn mesure(&mut self, nom: &str) {
            self.prepare("mesure");
            // Chacune part de ses propres réglages d'origine.
            let _ = std::fs::remove_file(self.essai.join("reglages/reglages.json"));
            let taille = std::fs::metadata(&self.exe).map(|m| m.len()).unwrap_or(0);
            let t = Instant::now();
            let app = self.commande(&["--discret"]).spawn().expect("app");
            let pid = app.id();
            let _mire = Mire::new();
            attend(20_000, || {
                touches(&[VK_CONTROL, VK_SHIFT, VIRTUAL_KEY(b'1' as u16)]);
                attend(400, || plein_ecran(pid, &self.ecran))
            });
            let pret = t.elapsed().as_millis();
            touches(&[VK_ESCAPE]);
            dors(4000);
            let (mut prives, mut residents, mut n) = (0.0, 0.0, 0);
            for p in famille(pid) {
                let (a, b) = memoire_de(p);
                prives += a;
                residents += b;
                n += 1;
            }
            let mut l = Vec::new();
            // Trois après un vrai repos, les autres à la suite.
            for n in 0..12 {
                if n < 3 {
                    dors(4000);
                }
                let t = Instant::now();
                touches_vite(&[VK_CONTROL, VK_SHIFT, VIRTUAL_KEY(b'1' as u16)]);
                if attend(3000, || plein_ecran(pid, &self.ecran)) {
                    l.push(t.elapsed().as_secs_f64() * 1000.0);
                }
                relache(&[VK_CONTROL, VK_SHIFT, VIRTUAL_KEY(b'1' as u16)]);
                dors(350);
                touches(&[VK_ESCAPE]);
                attend(3000, || !plein_ecran(pid, &self.ecran));
                dors(450);
            }
            println!("MESURE {nom} : {l:.0?} ms");
            l.sort_by(f64::total_cmp);
            let (avant, t) = (
                famille(pid).iter().map(|p| processeur(*p)).sum::<f64>(),
                Instant::now(),
            );
            dors(5000);
            let repos = (famille(pid).iter().map(|p| processeur(*p)).sum::<f64>() - avant)
                / t.elapsed().as_secs_f64()
                * 100.0;
            println!(
                "MESURE {nom} : exe {:.1} Mo, prêt en {pret} ms, {n} processus, {prives:.1} Mo privés, \
                 {residents:.1} Mo résidents, processeur au repos {repos:.2} %, touche vers écran figé : \
                 médiane {:.0} ms, pire {:.0} ms ({} essais)",
                taille as f64 / 1048576.0,
                l.get(l.len() / 2).copied().unwrap_or(f64::NAN),
                l.last().copied().unwrap_or(f64::NAN),
                l.len()
            );
            let _ = self.commande(&["--quitter"]).status();
            dors(1500);
            let mut app = app;
            let _ = app.kill();
            dors(500);
            if let Ok(j) = std::fs::read_to_string(self.essai.join("local/Journal/breezyshot.log"))
            {
                println!("{j}");
            }
            let _ = std::fs::remove_dir_all(&self.essai);
        }
    }

    /// Le plus grand cadre ouvert, s'il a la taille d'une vraie fenêtre.
    fn grande(l: &[RectPx]) -> Option<RectPx> {
        l.iter()
            .copied()
            .filter(|r| r.l >= 480 && r.h >= 360)
            .max_by_key(|r| r.l * r.h)
    }
    fn frappe(c: char) {
        touches(&[VIRTUAL_KEY(c as u16)]);
        dors(120);
    }
    /// Du texte, lettre par lettre, accents compris.
    fn ecrit(t: &str) {
        for c in t.encode_utf16() {
            for f in [KEYEVENTF_UNICODE, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP] {
                let mut e = INPUT {
                    r#type: INPUT_KEYBOARD,
                    ..Default::default()
                };
                e.Anonymous.ki = KEYBDINPUT {
                    wScan: c,
                    dwFlags: f,
                    ..Default::default()
                };
                unsafe {
                    SendInput(&[e], size_of::<INPUT>() as i32);
                }
            }
            dors(12);
        }
    }
    fn touches_vite(t: &[VIRTUAL_KEY]) {
        for v in t {
            touche(*v, true);
        }
    }
    fn relache(t: &[VIRTUAL_KEY]) {
        for v in t.iter().rev() {
            touche(*v, false);
        }
    }

    fn memoire_de(pid: u32) -> (f64, f64) {
        unsafe {
            let Ok(h) = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, false, pid) else {
                return (0.0, 0.0);
            };
            let mut c = PROCESS_MEMORY_COUNTERS_EX::default();
            let n = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
            let _ = GetProcessMemoryInfo(h, (&mut c as *mut PROCESS_MEMORY_COUNTERS_EX).cast(), n);
            let _ = CloseHandle(h);
            (
                c.PrivateUsage as f64 / 1048576.0,
                c.WorkingSetSize as f64 / 1048576.0,
            )
        }
    }
    /// Secondes de processeur prises par ce processus.
    fn processeur(pid: u32) -> f64 {
        unsafe {
            let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
                return 0.0;
            };
            let mut t = [FILETIME::default(); 4];
            let [a, b, c, d] = &mut t;
            let _ = GetProcessTimes(h, a, b, c, d);
            let _ = CloseHandle(h);
            let s =
                |f: &FILETIME| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) as f64;
            (s(&t[2]) + s(&t[3])) / 1e7
        }
    }
    /// Un processus et tous ceux qu'il a lancés.
    fn famille(pid: u32) -> Vec<u32> {
        use windows::Win32::System::Diagnostics::ToolHelp::*;
        let mut l = vec![pid];
        unsafe {
            let Ok(h) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
                return l;
            };
            let mut tous = Vec::new();
            let mut e = PROCESSENTRY32W {
                dwSize: size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            let mut ok = Process32FirstW(h, &mut e).is_ok();
            while ok {
                tous.push((e.th32ProcessID, e.th32ParentProcessID));
                ok = Process32NextW(h, &mut e).is_ok();
            }
            let _ = CloseHandle(h);
            let mut i = 0;
            while i < l.len() {
                for (p, parent) in &tous {
                    if *parent == l[i] && !l.contains(p) {
                        l.push(*p);
                    }
                }
                i += 1;
            }
        }
        l
    }
    /// Une fenêtre de cette app couvre l'écran.
    fn plein_ecran(pid: u32, e: &RectPx) -> bool {
        struct C(Vec<u32>, RectPx, bool);
        unsafe extern "system" fn une(h: HWND, d: LPARAM) -> BOOL {
            let c = unsafe { &mut *(d.0 as *mut C) };
            let mut p = 0;
            unsafe {
                GetWindowThreadProcessId(h, Some(&mut p));
                if c.0.contains(&p) && IsWindowVisible(h).as_bool() {
                    let mut r = RECT::default();
                    let _ = GetWindowRect(h, &mut r);
                    let r = gel::de_rect(&r);
                    let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
                    c.2 |= r.inter(&c.1) == c.1 && ex & WS_EX_TRANSPARENT.0 == 0;
                }
            }
            true.into()
        }
        let mut c = C(vec![pid], *e, false);
        unsafe {
            let _ = EnumWindows(Some(une), LPARAM(&mut c as *mut C as isize));
        }
        c.2
    }
    fn titre_visible(debut: &str) -> Option<HWND> {
        struct C(String, Option<HWND>);
        unsafe extern "system" fn une(h: HWND, d: LPARAM) -> BOOL {
            let c = unsafe { &mut *(d.0 as *mut C) };
            let mut t = [0u16; 200];
            unsafe {
                let n = GetWindowTextW(h, &mut t) as usize;
                if IsWindowVisible(h).as_bool()
                    && String::from_utf16_lossy(&t[..n]).starts_with(&c.0)
                {
                    c.1 = Some(h);
                }
            }
            true.into()
        }
        let mut c = C(debut.into(), None);
        unsafe {
            let _ = EnumWindows(Some(une), LPARAM(&mut c as *mut C as isize));
        }
        c.1
    }

    /// Durée, nombre d'images, image du milieu et présence du son.
    /// Écart moyen entre deux images de même taille, de 0 à 255.
    fn ecart(a: &Pixels, b: &Pixels) -> f64 {
        if (a.l, a.h) != (b.l, b.h) {
            return 255.0;
        }
        let somme: u64 =
            a.o.iter()
                .zip(&b.o)
                .map(|(a, b)| a.abs_diff(*b) as u64)
                .sum();
        somme as f64 / a.o.len().max(1) as f64
    }

    /// Durée, nombre d'images, la première, celle du milieu, le son.
    type Relu = (f64, usize, Pixels, Pixels, String);
    fn relit(p: &Path) -> Result<Relu, String> {
        use windows::Win32::Media::MediaFoundation::*;
        use windows::Win32::System::Com::*;
        let f = || -> windows::core::Result<Relu> {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                MFStartup(MF_VERSION, MFSTARTUP_LITE)?;
                let mut a = None;
                MFCreateAttributes(&mut a, 1)?;
                let a = a.unwrap();
                a.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)?;
                let t = breezyshot::windows::large(&p.to_string_lossy());
                let r = MFCreateSourceReaderFromURL(PCWSTR(t.as_ptr()), &a)?;
                let v = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
                let s = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
                let son = match r.GetNativeMediaType(s, 0) {
                    Ok(t) => format!(
                        "son {} Hz {} voies",
                        t.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND)?,
                        t.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS)?
                    ),
                    Err(_) => "sans son".into(),
                };
                let t = MFCreateMediaType()?;
                t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
                t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
                r.SetCurrentMediaType(v, None, &t)?;
                let mut n = 0;
                let mut fin = 0i64;
                let mut images: Vec<Pixels> = Vec::new();
                loop {
                    let (mut etat, mut e) = (0u32, None);
                    r.ReadSample(v, 0, None, Some(&mut etat), None, Some(&mut e))?;
                    if etat & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                        break;
                    }
                    let Some(e) = e else { continue };
                    n += 1;
                    fin = e.GetSampleTime()? + e.GetSampleDuration().unwrap_or(0);
                    if n != 1 && n % 10 != 5 {
                        continue;
                    }
                    let t = r.GetCurrentMediaType(v)?;
                    let d = t.GetUINT64(&MF_MT_FRAME_SIZE)?;
                    let (l, h) = ((d >> 32) as u32, d as u32);
                    let pas = t.GetUINT32(&MF_MT_DEFAULT_STRIDE).unwrap_or(l * 4) as i32;
                    let b = e.ConvertToContiguousBuffer()?;
                    let (mut q, mut lu) = (std::ptr::null_mut(), 0);
                    b.Lock(&mut q, None, Some(&mut lu))?;
                    let o = std::slice::from_raw_parts(q, lu as usize);
                    let mut i = Pixels::new(l, h);
                    let ligne = pas.unsigned_abs() as usize;
                    for y in 0..h as usize {
                        let de = if pas < 0 { h as usize - 1 - y } else { y } * ligne;
                        let vers = y * l as usize * 4;
                        i.o[vers..vers + l as usize * 4]
                            .copy_from_slice(&o[de..de + l as usize * 4]);
                    }
                    i.o.chunks_exact_mut(4).for_each(|c| c[3] = 255);
                    b.Unlock()?;
                    // La zone d'affichage peut être plus petite que le tampon.
                    let mut z = [0u8; size_of::<MFVideoArea>()];
                    if t.GetBlob(&MF_MT_MINIMUM_DISPLAY_APERTURE, &mut z, None)
                        .is_ok()
                    {
                        let z: MFVideoArea = std::ptr::read_unaligned(z.as_ptr().cast());
                        i = i.recadre(rect_px(0, 0, z.Area.cx, z.Area.cy));
                    }
                    images.push(i);
                }
                let vide = windows::core::Error::empty;
                let premiere = images.first().cloned().ok_or_else(vide)?;
                let milieu = images.swap_remove(images.len() / 2);
                Ok((fin as f64 / 1e7, n, premiere, milieu, son))
            }
        };
        f().map_err(|e| format!("{:08x} {}", e.code().0, e.message()))
    }

    // ------------------------------------------------------------ une page qui défile

    /// Chaque bande de la page porte son rang en binaire.
    const BANDE: i32 = 20;

    struct Page {
        h: HWND,
    }
    thread_local! {
        static HAUT: std::cell::Cell<(i32, i32)> = const { std::cell::Cell::new((0, 0)) };
    }
    unsafe extern "system" fn page(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        unsafe {
            match m {
                WM_MOUSEWHEEL => {
                    let d = ((w.0 >> 16) & 0xFFFF) as i16 as i32;
                    let mut r = RECT::default();
                    let _ = GetClientRect(h, &mut r);
                    let (y, max) = HAUT.get();
                    let y = (y - d * 57 / 120).clamp(0, (max - r.bottom).max(0));
                    HAUT.set((y, max));
                    let _ = InvalidateRect(Some(h), None, false);
                    LRESULT(0)
                }
                WM_ERASEBKGND => LRESULT(1),
                WM_PAINT => {
                    let mut p = PAINTSTRUCT::default();
                    let ecran = BeginPaint(h, &mut p);
                    let mut c = RECT::default();
                    let _ = GetClientRect(h, &mut c);
                    let dc = CreateCompatibleDC(Some(ecran));
                    let bm = CreateCompatibleBitmap(ecran, c.right, c.bottom);
                    let avant = SelectObject(dc, bm.into());
                    let (blanc, noir) = (
                        CreateSolidBrush(COLORREF(0xFFFFFF)),
                        CreateSolidBrush(COLORREF(0x201810)),
                    );
                    FillRect(dc, &c, blanc);
                    let (haut, _) = HAUT.get();
                    let mut b = haut / BANDE;
                    while b * BANDE - haut < c.bottom {
                        let y = b * BANDE - haut;
                        for i in (0..12).filter(|i| b >> i & 1 == 1) {
                            let r = RECT {
                                left: 20 + i * 14,
                                top: y + 4,
                                right: 30 + i * 14,
                                bottom: y + 16,
                            };
                            FillRect(dc, &r, noir);
                        }
                        let t: Vec<u16> = format!("Ligne {b} de la page").encode_utf16().collect();
                        let _ = TextOutW(dc, 220, y + 1, &t);
                        b += 1;
                    }
                    let _ = BitBlt(ecran, 0, 0, c.right, c.bottom, Some(dc), 0, 0, SRCCOPY);
                    SelectObject(dc, avant);
                    for o in [bm.into(), HGDIOBJ::from(blanc), noir.into()] {
                        let _ = DeleteObject(o);
                    }
                    let _ = DeleteDC(dc);
                    let _ = EndPaint(h, &p);
                    LRESULT(0)
                }
                _ => DefWindowProcW(h, m, w, l),
            }
        }
    }
    /// Le rang écrit dans la bande qui passe à cette hauteur.
    fn rang(p: &Pixels, y: i32) -> Option<i32> {
        let mut n = 0;
        for i in 0..12 {
            if p.lire(25 + i * 14, y)?.r < 0.5 {
                n |= 1 << i;
            }
        }
        Some(n)
    }
    impl Page {
        fn new(r: RectPx, hauteur: i32) -> Page {
            HAUT.set((0, hauteur));
            unsafe {
                let m = GetModuleHandleW(None).unwrap();
                let c = WNDCLASSW {
                    lpfnWndProc: Some(page),
                    hInstance: m.into(),
                    lpszClassName: w!("PageEssai"),
                    hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                    ..Default::default()
                };
                RegisterClassW(&c);
                let h = CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    w!("PageEssai"),
                    w!("Une longue page"),
                    WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                    r.x,
                    r.y,
                    r.l,
                    r.h,
                    None,
                    None,
                    Some(m.into()),
                    None,
                )
                .unwrap();
                let _ = SetForegroundWindow(h);
                pompe();
                Page { h }
            }
        }
        fn contenu(&self) -> RectPx {
            unsafe {
                let (mut r, mut p) = (RECT::default(), POINT::default());
                let _ = GetClientRect(self.h, &mut r);
                let _ = ClientToScreen(self.h, &mut p);
                rect_px(p.x, p.y, r.right, r.bottom)
            }
        }
    }
    impl Drop for Page {
        fn drop(&mut self) {
            unsafe {
                let _ = DestroyWindow(self.h);
            }
        }
    }
    /// La page avance toute seule pendant ce temps.
    fn anime(p: &Page, ms: u64) {
        let t = Instant::now();
        while (t.elapsed().as_millis() as u64) < ms {
            let (y, max) = HAUT.get();
            HAUT.set(((y + 3) % (max / 2), max));
            unsafe {
                let _ = InvalidateRect(Some(p.h), None, false);
            }
            pompe();
            dors(15);
        }
    }

    pub fn attend(ms: u64, mut f: impl FnMut() -> bool) -> bool {
        let t = Instant::now();
        loop {
            pompe();
            if f() {
                return true;
            }
            if t.elapsed().as_millis() as u64 > ms {
                return false;
            }
            std::thread::sleep(Duration::from_millis(4));
        }
    }

    fn pompe() {
        let mut m = MSG::default();
        unsafe {
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&m);
            }
        }
    }

    fn centre() -> Option<HWND> {
        unsafe { FindWindowW(w!("BreezyShotCentre"), None).ok() }
    }

    pub fn visibles(pid: u32) -> Vec<RectPx> {
        struct C(u32, Vec<RectPx>);
        unsafe extern "system" fn une(h: HWND, d: LPARAM) -> BOOL {
            let c = unsafe { &mut *(d.0 as *mut C) };
            let mut p = 0;
            unsafe {
                GetWindowThreadProcessId(h, Some(&mut p));
                if p == c.0 && IsWindowVisible(h).as_bool() && gel::classe(h) == "BreezyShot" {
                    let mut r = RECT::default();
                    let _ = GetWindowRect(h, &mut r);
                    c.1.push(gel::de_rect(&r));
                }
            }
            true.into()
        }
        let mut c = C(pid, Vec::new());
        unsafe {
            let _ = EnumWindows(Some(une), LPARAM(&mut c as *mut C as isize));
        }
        c.1
    }

    pub fn souris(x: i32, y: i32) {
        unsafe {
            let (l, h) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
            let mut e = INPUT {
                r#type: INPUT_MOUSE,
                ..Default::default()
            };
            e.Anonymous.mi = MOUSEINPUT {
                dx: (x * 65536 + 32768) / l,
                dy: (y * 65536 + 32768) / h,
                dwFlags: MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE,
                ..Default::default()
            };
            SendInput(&[e], size_of::<INPUT>() as i32);
        }
    }
    /// Un cran de molette, vers le haut ou vers le bas.
    fn roule(n: i32) {
        unsafe {
            let mut e = INPUT {
                r#type: INPUT_MOUSE,
                ..Default::default()
            };
            e.Anonymous.mi.dwFlags = MOUSEEVENTF_WHEEL;
            e.Anonymous.mi.mouseData = (n * 120) as u32;
            SendInput(&[e], size_of::<INPUT>() as i32);
        }
    }

    /// Le même geste que dans Paramètres › Clavier : l'Outil Capture lâche la touche.
    fn rend_impr_ecran() {
        registre::ecrit_nombre(
            r"Control Panel\Keyboard",
            "PrintScreenKeyForSnippingEnabled",
            0,
        );
        unsafe {
            let _ = SendMessageTimeoutW(
                HWND_BROADCAST,
                WM_SETTINGCHANGE,
                WPARAM(0),
                LPARAM(w!("Control Panel\\Keyboard").as_ptr() as isize),
                SMTO_ABORTIFHUNG,
                500,
                None,
            );
        }
    }
    fn impr_ecran_libre() -> bool {
        unsafe {
            let ok = RegisterHotKey(None, 77, HOT_KEY_MODIFIERS(0), VK_SNAPSHOT.0 as u32).is_ok();
            let _ = UnregisterHotKey(None, 77);
            ok
        }
    }

    fn taille_ecran(l: u32, h: u32) -> bool {
        let m = DEVMODEW {
            dmSize: size_of::<DEVMODEW>() as u16,
            dmPelsWidth: l,
            dmPelsHeight: h,
            dmFields: DM_PELSWIDTH | DM_PELSHEIGHT,
            ..Default::default()
        };
        unsafe { ChangeDisplaySettingsW(Some(&m), CDS_TYPE(0)) == DISP_CHANGE_SUCCESSFUL }
    }

    #[link(name = "user32")]
    extern "system" {
        fn GetDisplayConfigBufferSizes(quoi: u32, chemins: *mut u32, modes: *mut u32) -> i32;
        fn QueryDisplayConfig(
            quoi: u32,
            n: *mut u32,
            chemins: *mut u64,
            m: *mut u32,
            modes: *mut u64,
            sujet: *mut u32,
        ) -> i32;
        fn DisplayConfigGetDeviceInfo(p: *mut i32) -> i32;
        fn DisplayConfigSetDeviceInfo(p: *mut i32) -> i32;
    }

    /// L'échelle de l'écran, comme dans Paramètres › Affichage. Windows ne documente pas ces deux
    /// demandes (-3 et -4) : si elles échouent, l'essai le dit et passe.
    fn echelle(rang: usize, pour_cent: i32) -> bool {
        const PAS: [i32; 12] = [100, 125, 150, 175, 200, 225, 250, 300, 350, 400, 450, 500];
        const ACTIFS: u32 = 2;
        unsafe {
            let (mut n, mut m) = (0u32, 0u32);
            GetDisplayConfigBufferSizes(ACTIFS, &mut n, &mut m);
            // 72 octets par chemin, 64 par mode.
            let mut chemins = vec![0u64; n as usize * 9 + 9];
            let mut modes = vec![0u64; m as usize * 8 + 8];
            QueryDisplayConfig(
                ACTIFS,
                &mut n,
                chemins.as_mut_ptr(),
                &mut m,
                modes.as_mut_ptr(),
                std::ptr::null_mut(),
            );
            if rang >= n as usize {
                return false;
            }
            // La carte et l'écran sont en tête de chaque chemin.
            let p = &chemins[rang * 9..];
            let (a, b, c) = (p[0] as i32, (p[0] >> 32) as i32, p[1] as i32);
            let mut lu = [-3, 32, a, b, c, 0, 0, 0];
            if DisplayConfigGetDeviceInfo(lu.as_mut_ptr()) != 0 {
                return false;
            }
            // L'échelle se compte depuis celle que Windows conseille.
            let conseillee = -lu[5];
            let Some(voulue) = PAS.iter().position(|p| *p == pour_cent) else {
                return false;
            };
            let mut mis = [-4, 24, a, b, c, voulue as i32 - conseillee];
            DisplayConfigSetDeviceInfo(mis.as_mut_ptr()) == 0
        }
    }

    pub fn bouton(bas: bool) {
        unsafe {
            let mut e = INPUT {
                r#type: INPUT_MOUSE,
                ..Default::default()
            };
            e.Anonymous.mi.dwFlags = if bas {
                MOUSEEVENTF_LEFTDOWN
            } else {
                MOUSEEVENTF_LEFTUP
            };
            SendInput(&[e], size_of::<INPUT>() as i32);
        }
    }
    pub fn clic() {
        bouton(true);
        dors(30);
        bouton(false);
    }
    fn touche(v: VIRTUAL_KEY, bas: bool) {
        unsafe {
            let mut e = INPUT {
                r#type: INPUT_KEYBOARD,
                ..Default::default()
            };
            e.Anonymous.ki = KEYBDINPUT {
                wVk: v,
                wScan: MapVirtualKeyW(v.0 as u32, MAPVK_VK_TO_VSC) as u16,
                dwFlags: if bas {
                    KEYBD_EVENT_FLAGS(0)
                } else {
                    KEYEVENTF_KEYUP
                },
                ..Default::default()
            };
            SendInput(&[e], size_of::<INPUT>() as i32);
        }
    }
    pub fn touches(t: &[VIRTUAL_KEY]) {
        for v in t {
            touche(*v, true);
        }
        dors(20);
        for v in t.iter().rev() {
            touche(*v, false);
        }
    }

    fn sequence() -> u32 {
        unsafe { GetClipboardSequenceNumber() }
    }
    fn lit_format(f: u32) -> Option<Vec<u8>> {
        unsafe {
            if IsClipboardFormatAvailable(f).is_err() || OpenClipboard(None).is_err() {
                return None;
            }
            let r = GetClipboardData(f).ok().map(|h| {
                let g = HGLOBAL(h.0);
                let o =
                    std::slice::from_raw_parts(GlobalLock(g) as *const u8, GlobalSize(g)).to_vec();
                let _ = GlobalUnlock(g);
                o
            });
            let _ = CloseClipboard();
            r
        }
    }
    fn presse_papiers(nom: &str) -> Option<Vec<u8>> {
        let n = breezyshot::windows::large(nom);
        lit_format(unsafe { RegisterClipboardFormatW(PCWSTR(n.as_ptr())) })
    }
    fn texte() -> Option<String> {
        let o = lit_format(13)?;
        let t: Vec<u16> = o
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .take_while(|c| *c != 0)
            .collect();
        Some(String::from_utf16_lossy(&t))
    }

    /// Une fenêtre ordinaire, aux couleurs connues.
    struct Mire {
        h: HWND,
        r: RectPx,
    }
    unsafe extern "system" fn mire(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        unsafe {
            if m == WM_PAINT {
                let mut p = PAINTSTRUCT::default();
                let dc = BeginPaint(h, &mut p);
                for (r, c) in [
                    (
                        RECT {
                            left: 0,
                            top: 0,
                            right: 4000,
                            bottom: 4000,
                        },
                        0x00F4F1EE,
                    ),
                    (
                        RECT {
                            left: 30,
                            top: 60,
                            right: 180,
                            bottom: 160,
                        },
                        0x000080FF,
                    ),
                    (
                        RECT {
                            left: 210,
                            top: 60,
                            right: 360,
                            bottom: 160,
                        },
                        0x00C06700,
                    ),
                    (
                        RECT {
                            left: 390,
                            top: 60,
                            right: 540,
                            bottom: 160,
                        },
                        0x0060A050,
                    ),
                ] {
                    let b = CreateSolidBrush(COLORREF(c));
                    FillRect(dc, &r, b);
                    let _ = DeleteObject(b.into());
                }
                let mut y = 190;
                for t in [
                    "Compte rendu du 23 décembre",
                    "Marc envoie les photos avant vendredi.",
                    "Budget restant : 12 480 euros.",
                ] {
                    let t: Vec<u16> = t.encode_utf16().collect();
                    let _ = TextOutW(dc, 30, y, &t);
                    y += 26;
                }
                let _ = EndPaint(h, &p);
                return LRESULT(0);
            }
            DefWindowProcW(h, m, w, l)
        }
    }
    impl Mire {
        fn new() -> Mire {
            Mire::en(220, 180)
        }
        fn en(x: i32, y: i32) -> Mire {
            unsafe {
                let m = GetModuleHandleW(None).unwrap();
                let c = WNDCLASSW {
                    lpfnWndProc: Some(mire),
                    hInstance: m.into(),
                    lpszClassName: w!("Mire"),
                    hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                    ..Default::default()
                };
                RegisterClassW(&c);
                let h = CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    w!("Mire"),
                    w!("Compte rendu"),
                    WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                    x,
                    y,
                    640,
                    420,
                    None,
                    None,
                    Some(m.into()),
                    None,
                )
                .unwrap();
                let _ = SetForegroundWindow(h);
                pompe();
                let r = gel::cadre_reel(h).unwrap_or(rect_px(x, y, 640, 420));
                Mire { h, r }
            }
        }
    }
    impl Drop for Mire {
        fn drop(&mut self) {
            unsafe {
                let _ = DestroyWindow(self.h);
            }
        }
    }
}
