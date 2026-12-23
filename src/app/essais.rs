//! L'app entière, jouée sans Windows : un faux système exécute les effets.

use super::*;
use crate::couleur::hex;
use crate::geo::{pt, Pt};
use crate::logiciel::PolicesLogicielles;
use crate::modele::fichiers;
use crate::pixels::{Image, Pixels};
use crate::ui::{Frappe, Mods, Touche};

pub struct Hote {
    pub app: App,
    pub t: f64,
    polices: PolicesLogicielles,
    pub ecran: Image,
    pub copies: Vec<Contenu>,
    pub ouvertes: BTreeSet<Fen>,
    pub ouverts: Vec<String>,
    pub sons: usize,
    pub glisses: Vec<Vec<std::path::PathBuf>>,
    pub films: Vec<OrdreFilm>,
    pub defiles: Vec<OrdreDefile>,
    /// Ce que la lecture du texte trouvera.
    pub lecture: Lecture,
    pub sous: Option<std::path::PathBuf>,
    pub lance: Option<bool>,
    pub echap: bool,
    pub entree: bool,
    /// Les images où du texte a été cherché.
    pub lues: Vec<Image>,
    pub quitte: bool,
    /// Les pixels de l'écran figé arrivent plus tard, comme sur une vraie carte.
    pub tarde: Option<(u32, u8)>,
    pub tardif: bool,
    /// Copies, rendus et écritures n'aboutissent qu'à `libere`.
    pub retient: bool,
    pub retenus: Vec<Effet>,
    /// Dossiers et noms proposés par « Enregistrer sous… ».
    pub proposes: Vec<(std::path::PathBuf, String)>,
}

pub fn ecran_essai() -> Pixels {
    let mut p = Pixels::uni(800, 600, hex(0x224466));
    p.colle(&Pixels::uni(300, 200, hex(0xFF8000)), 100, 100);
    p
}

impl Hote {
    pub fn new(nom: &str) -> Hote {
        let d = fichiers::essai(nom);
        let ecrans = vec![
            Ecran {
                num: 0,
                r: rect_px(0, 0, 800, 600),
                travail: rect_px(0, 0, 800, 560),
                k: 1.0,
            },
            Ecran {
                num: 1,
                r: rect_px(800, 0, 800, 600),
                travail: rect_px(800, 0, 800, 600),
                k: 1.25,
            },
        ];
        let s = Systeme {
            sombre: false,
            contraste: false,
            anime: true,
            transparence: true,
        };
        Hote {
            app: App::new(d, s, ecrans),
            t: 100.0,
            polices: PolicesLogicielles::new(),
            ecran: ecran_essai().partage(),
            copies: Vec::new(),
            ouvertes: BTreeSet::new(),
            ouverts: Vec::new(),
            sons: 0,
            glisses: Vec::new(),
            films: Vec::new(),
            defiles: Vec::new(),
            lecture: Lecture::default(),
            lues: Vec::new(),
            sous: None,
            lance: None,
            echap: false,
            entree: false,
            quitte: false,
            tarde: None,
            tardif: false,
            retient: false,
            retenus: Vec::new(),
            proposes: Vec::new(),
        }
    }

    pub fn pro(nom: &str) -> Hote {
        let mut h = Hote::new(nom);
        h.app.licence = Some(Licence {
            id: "E".into(),
            essai: true,
        });
        h
    }

    pub fn ev(&mut self, ev: Ev) {
        self.app.temps = self.t;
        self.app.recoit(ev);
        self.tourne();
    }
    pub fn action(&mut self, a: Action) {
        self.ev(Ev::Action(a));
    }

    pub fn tourne(&mut self) {
        for _ in 0..200 {
            let effets = std::mem::take(&mut self.app.effets);
            if effets.is_empty() {
                return;
            }
            for e in effets {
                self.effet(e);
            }
        }
        panic!("l'app ne se calme pas");
    }

    pub fn libere(&mut self) {
        self.retient = false;
        for e in std::mem::take(&mut self.retenus) {
            self.effet(e);
        }
        self.tourne();
    }

    fn effet(&mut self, e: Effet) {
        match e {
            Effet::Fil(_) | Effet::Copie(..) | Effet::Rendu(..) if self.retient => {
                self.retenus.push(e);
            }
            Effet::Ouvre(f, p) => {
                assert!(p.r.l > 0 && p.r.h > 0, "{f:?} sans taille");
                self.ouvertes.insert(f);
            }
            Effet::Ferme(f) => assert!(self.ouvertes.remove(&f), "{f:?} fermée deux fois"),
            Effet::Gele { jeton, seul, .. } => {
                for ecran in self.app.ecrans.clone() {
                    if seul.is_some_and(|s| s != ecran.num) {
                        continue;
                    }
                    let cibles = vec![Cible {
                        hwnd: 7,
                        r: rect_px(100, 100, 300, 200),
                        rayon: 8.0,
                    }];
                    let img = (&self.ecran).into();
                    let pixels = (!self.tardif).then(|| self.ecran.clone());
                    if self.tardif {
                        self.tarde = Some((jeton, ecran.num));
                    }
                    self.app.recoit(Ev::Gele(
                        jeton,
                        Gele {
                            ecran,
                            img,
                            pixels,
                            cibles,
                        },
                    ));
                }
            }
            Effet::Fil(f) => {
                let ev = f();
                self.app.recoit(ev);
            }
            Effet::Copie(p, c) => {
                if let Contenu::Image(s) = &c {
                    assert!(s.pixels().is_some());
                }
                self.copies.push(c);
                self.app.recoit(Ev::Copie(p, Ok(())));
            }
            Effet::Son => self.sons += 1,
            Effet::Globales { echap, entree } => (self.echap, self.entree) = (echap, entree),
            Effet::Quitte => self.quitte = true,
            Effet::Glisse(p, c, _) => {
                self.glisses.push(c);
                self.app.recoit(Ev::Glisse(p, true));
            }
            Effet::Ouvrir(t) => self.ouverts.push(t),
            Effet::Film(o) => self.films.push(o),
            Effet::Defile(o) => self.defiles.push(o),
            Effet::Lit(j, i) => {
                self.lues.push(i);
                let l = self.lecture.clone();
                self.app.recoit(Ev::Lu(j, Ok(l)));
            }
            Effet::Rendu(x, cmds, l, h) => {
                let i = crate::logiciel::Logiciel::new().peindre(&cmds, l, h, None);
                self.app.recoit(Ev::Rendu(x, Some(i.partage())));
            }
            Effet::EnregistreSous { dossier, nom, .. } => {
                self.proposes.push((dossier, nom));
                self.app.recoit(Ev::Sous(self.sous.clone()));
            }
            Effet::Raccourcis(_) => self.app.recoit(Ev::Raccourcis(Vec::new())),
            Effet::ImprEcran(v) => self.app.recoit(Ev::ImprEcran {
                a_nous: v,
                voulu: Some(v),
            }),
            Effet::Demarrage(v) => self.app.recoit(Ev::Demarrage {
                oui: v,
                voulu: Some(v),
            }),
            Effet::Lance { capture } => self.lance = Some(capture),
            _ => {}
        }
    }

    pub fn passe(&mut self, f: Fen, mut e: Entrees) -> Option<Passe> {
        if !self.ouvertes.contains(&f) {
            return None;
        }
        e.temps = self.t;
        e.actif = true;
        let p = self.app.peindre(f, e, &self.polices);
        self.tourne();
        Some(p)
    }

    /// Laisse passer du temps, à 60 images par seconde ou d'un réveil à l'autre.
    pub fn attend(&mut self, s: f64) {
        let fin = self.t + s;
        while self.t < fin {
            self.t += 1.0 / 60.0;
            for f in self.ouvertes.clone() {
                self.passe(f, Entrees::default());
            }
        }
    }

    /// Combien de fois cette fenêtre se redessine en `s` secondes, sans que rien n'arrive.
    pub fn redessins(&mut self, f: Fen, souris: Option<Pt>, s: f64) -> usize {
        let (fin, mut n) = (self.t + s, 0);
        let e = || Entrees {
            souris,
            ..Entrees::default()
        };
        while let Some(p) = self.passe(f, e()) {
            let suite = match p.reveil {
                _ if p.anime || self.app.sales.contains(&f) => self.t + 1.0 / 60.0,
                Some(r) => r,
                None => break,
            };
            if suite >= fin {
                break;
            }
            self.t = suite;
            n += 1;
        }
        self.t = fin;
        n
    }

    pub fn souris(&mut self, f: Fen, x: f32, y: f32, appui: bool, bouton: bool, relache: bool) {
        self.t += 1.0 / 120.0;
        self.passe(
            f,
            Entrees {
                souris: Some(pt(x, y)),
                appui,
                bouton,
                relache,
                ..Default::default()
            },
        );
    }
    pub fn clic(&mut self, f: Fen, x: f32, y: f32) {
        self.souris(f, x, y, false, false, false);
        self.souris(f, x, y, true, true, false);
        self.souris(f, x, y, false, false, true);
    }
    pub fn tire(&mut self, f: Fen, a: (f32, f32), b: (f32, f32)) {
        self.souris(f, a.0, a.1, false, false, false);
        self.souris(f, a.0, a.1, true, true, false);
        self.souris(f, (a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0, false, true, false);
        self.souris(f, b.0, b.1, false, true, false);
        self.souris(f, b.0, b.1, false, false, true);
    }
    pub fn touche(&mut self, f: Fen, touche: Touche, mods: Mods) {
        self.t += 1.0 / 120.0;
        let frappes = vec![Frappe {
            touche,
            mods,
            repete: false,
        }];
        self.passe(
            f,
            Entrees {
                frappes,
                mods,
                ..Default::default()
            },
        );
    }
    pub fn derniere_image(&self) -> Image {
        match self.copies.last() {
            Some(Contenu::Image(s)) => s.pixels().unwrap(),
            _ => panic!("aucune image copiée"),
        }
    }
    pub fn texte_copie(&self) -> &str {
        match self.copies.last() {
            Some(Contenu::Texte(t)) => t,
            _ => panic!("aucun texte copié"),
        }
    }
    /// Centre d'une vignette, dans sa fenêtre.
    fn carte(&self) -> (f32, f32) {
        let p = &self.app.poses[&Fen::Vignettes];
        (64.0 + 100.0, p.r.h as f32 / p.k - 20.0 - 60.0)
    }
}

impl Drop for Hote {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.app.dossiers.images.parent().unwrap());
    }
}

pub const V: Fen = Fen::Voile(0);
pub const RIEN: Mods = Mods {
    ctrl: false,
    maj: false,
    alt: false,
    win: false,
};

#[test]
fn une_zone_se_copie_et_se_pose_en_vignette() {
    let mut h = Hote::new("zone");
    h.action(Action::Zone);
    assert!(h.ouvertes.contains(&V) && h.ouvertes.contains(&Fen::Voile(1)));
    h.attend(0.1);
    h.tire(V, (100.0, 100.0), (199.0, 149.0));
    let i = h.derniere_image();
    assert_eq!((i.l, i.h), (100, 50), "les deux pixels extrêmes compris");
    assert_eq!(i.lire(0, 0).unwrap().texte_hex(), "#FF8000");
    assert_eq!(h.sons, 1);
    h.attend(1.0);
    assert_eq!(
        h.ouvertes,
        BTreeSet::from([Fen::Vignettes]),
        "l'envol fini, les voiles sont partis"
    );
    h.attend(7.0);
    assert!(h.ouvertes.is_empty(), "la vignette part seule");
    assert!(h.app.prises.is_empty(), "plus rien en mémoire");
}

#[test]
fn echap_et_le_clic_droit_annulent() {
    let mut h = Hote::new("annule");
    h.action(Action::Zone);
    h.touche(V, Touche::Echap, RIEN);
    h.attend(0.4);
    assert!(h.ouvertes.is_empty() && h.copies.is_empty());
    h.action(Action::Fenetre);
    h.t += 0.01;
    h.passe(
        V,
        Entrees {
            souris: Some(pt(5.0, 5.0)),
            droit: true,
            ..Default::default()
        },
    );
    h.attend(0.4);
    assert!(h.ouvertes.is_empty() && h.app.etape.libre());
}

#[test]
fn les_pixels_peuvent_arriver_apres_le_choix() {
    let mut h = Hote::new("tardif");
    h.tardif = true;
    h.action(Action::Zone);
    h.tire(Fen::Voile(1), (80.0, 80.0), (119.2, 119.2));
    assert!(h.copies.is_empty());
    let (j, n) = h.tarde.unwrap();
    let e = h.ecran.clone();
    h.ev(Ev::Pixels(j, n, e));
    let i = h.derniere_image();
    assert_eq!((i.l, i.h), (50, 50), "l'écran 1 est à 125 %");
}

#[test]
fn plein_ecran_fenetre_et_derniere_zone() {
    let mut h = Hote::new("modes");
    h.app.pointeur = (900, 50);
    h.action(Action::PleinEcran);
    let i = h.derniere_image();
    assert_eq!((i.l, i.h), (800, 600));
    assert!(!h.ouvertes.contains(&V), "seul l'écran du pointeur");
    h.attend(1.0);
    h.action(Action::Fenetre);
    h.clic(V, 200.0, 150.0);
    let i = h.derniere_image();
    assert_eq!((i.l, i.h), (300, 200));
    assert_eq!(i.o[3], 0, "coins arrondis transparents");
    h.attend(1.0);
    h.action(Action::Zone);
    h.tire(V, (10.0, 10.0), (29.0, 39.0));
    h.attend(1.0);
    h.app.pointeur = (900, 50);
    h.action(Action::DerniereZone);
    let i = h.derniere_image();
    assert_eq!((i.l, i.h), (20, 30));
}

#[test]
fn on_change_de_geste_sans_refiger() {
    let mut h = Hote::new("change");
    h.action(Action::Zone);
    let j = h.app.jeton;
    h.action(Action::Fenetre);
    assert_eq!(h.app.jeton, j);
    h.clic(V, 200.0, 150.0);
    assert_eq!(h.derniere_image().l, 300);
}

#[test]
fn le_retardateur_attend_puis_capture() {
    let mut h = Hote::new("retard");
    h.app.reglages.retard = 3;
    h.action(Action::PleinEcran);
    assert!(h.echap && h.ouvertes == BTreeSet::from([Fen::Decompte]));
    h.attend(2.8);
    assert!(h.copies.is_empty());
    h.attend(0.5);
    assert_eq!(h.copies.len(), 1);
    assert!(!h.echap);
    h.attend(1.0);
    h.action(Action::PleinEcran);
    h.ev(Ev::Echap);
    h.attend(4.0);
    assert_eq!(h.copies.len(), 1, "Échap arrête le décompte");
}

#[test]
fn la_pipette_copie_la_couleur_montree() {
    let mut h = Hote::new("pipette");
    h.action(Action::Pipette);
    h.souris(V, 100.0, 100.0, false, false, false);
    h.touche_ici(V, Touche::Tab);
    h.clic(V, 100.0, 100.0);
    assert_eq!(h.texte_copie(), "rgb(255, 128, 0)");
    assert!(h.ouvertes.contains(&Fen::Bandeau));
    h.attend(4.0);
    assert!(h.ouvertes.is_empty());
}

#[test]
fn enregistrer_supprimer_annuler() {
    let mut h = Hote::pro("sorties");
    h.app.reglages.enregistrer = true;
    h.app.reglages.vignette_duree = 0;
    h.action(Action::PleinEcran);
    h.attend(1.0);
    let images = h.app.dossiers.images.clone();
    let compte = |d: &std::path::Path| std::fs::read_dir(d).map(|x| x.count()).unwrap_or(0);
    assert_eq!((compte(&images), compte(&h.app.dossiers.recents())), (1, 1));
    let id = *h.app.prises.keys().next().unwrap();
    let c = h.carte();
    h.souris(Fen::Vignettes, c.0, c.1, false, false, false);
    h.ev(Ev::Rien);
    h.app.geste_carte(id, Geste::Supprimer);
    h.attend(1.0);
    assert_eq!(compte(&images), 1, "rien ne part avant le délai");
    h.attend(4.0);
    assert_eq!((compte(&images), compte(&h.app.dossiers.recents())), (0, 0));
    assert!(h.ouvertes.is_empty());
}

#[test]
fn sans_vignette_le_bandeau_dit_tout_une_fois() {
    let mut h = Hote::new("bandeau");
    h.app.reglages.vignette = false;
    h.app.reglages.enregistrer = true;
    h.action(Action::PleinEcran);
    let Some(Vue::Bandeau(b)) = h.app.vues.get(&Fen::Bandeau) else {
        panic!("pas de bandeau")
    };
    assert_eq!(b.texte(), "Copié et enregistré");
    h.attend(4.0);
    assert!(h.ouvertes.is_empty());
}

#[test]
fn sans_licence_rien_de_pro() {
    let mut h = Hote::new("gratuit");
    for a in [
        Action::Texte,
        Action::Video,
        Action::Gif,
        Action::Defilante,
        Action::Historique,
    ] {
        h.action(a);
        assert!(h.ouvertes.is_empty(), "{a:?}");
    }
    h.app.pointeur = (790, 590);
    h.app.ouvre_menu();
    let Some(Vue::Menu(m)) = h.app.vues.get(&Fen::Menu) else {
        panic!()
    };
    assert!(m.lignes.iter().flatten().all(|l| !l.0.pro()));
    let p = &h.app.poses[&Fen::Menu].r;
    assert!(p.bas() <= 600 + 40 && p.y >= -40, "le menu tient à l'écran");
}

impl Hote {
    fn touche_ici(&mut self, f: Fen, touche: Touche) {
        self.t += 0.01;
        let frappes = vec![Frappe {
            touche,
            mods: RIEN,
            repete: false,
        }];
        self.passe(
            f,
            Entrees {
                frappes,
                souris: Some(pt(100.0, 100.0)),
                ..Default::default()
            },
        );
    }
}
