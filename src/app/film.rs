//! Vidéo, GIF et capture défilante : ce qui dure, et ce que l'écran en montre.

use super::*;
use crate::geo::{pt, rect, Rect};
use crate::vues::film::Phase;
use crate::vues::vignettes::{self, Carte};

pub struct Film {
    demande: DemandeFilm,
}

pub struct Defile {
    ecran: Ecran,
}

/// Décompte d'un film quand le retardateur est sur « Aucun ».
const DECOMPTE: u32 = 3;
const ECART: f32 = 14.0;
/// Côté le plus court d'une zone filmée ou défilée, en unités logiques.
const COTE_MIN: f32 = 120.0;

/// Un côté trop court s'allonge autour de son centre, sans sortir de l'écran.
fn assez_grande(e: &Ecran, r: RectPx) -> RectPx {
    let min = (COTE_MIN * e.k).round() as i32;
    let etend = |debut: i32, l: i32, fin: i32| {
        let n = l.max(min.min(fin));
        ((debut + (l - n) / 2).clamp(0, fin - n), n)
    };
    let (x, l) = etend(r.x, r.l, e.r.l);
    let (y, h) = etend(r.y, r.h, e.r.h);
    rect_px(x, y, l, h)
}

/// Où poser une fenêtre dont `vue` est la partie visible : la première place qui tient.
fn pose_pres(e: &Ecran, taille: (f32, f32), vue: Rect, places: &[(f32, f32)]) -> Pose {
    let t = e.travail_logique();
    let (x, y) = places
        .iter()
        .copied()
        .find(|(x, y)| {
            *x >= t.x + 4.0
                && *y >= t.y + 4.0
                && x + vue.l <= t.droite() - 4.0
                && y + vue.h <= t.bas() - 4.0
        })
        .or(places.last().copied())
        .unwrap_or_default();
    let r = rect(x, y, vue.l, vue.h).garde_dans(&t.reduit(6.0));
    let f = rect(r.x - vue.x, r.y - vue.y, taille.0, taille.1);
    Pose {
        r: e.px(f),
        k: e.k,
        genre: Genre::Flottant,
        titre: "BreezyShot",
        min: None,
    }
}

fn sous(z: Rect, v: Rect) -> [(f32, f32); 3] {
    let x = z.centre().x - v.l / 2.0;
    [
        (x, z.bas() + ECART),
        (x, z.y - ECART - v.h),
        (x, z.bas() - ECART - v.h),
    ]
}

impl App {
    fn zone_logique(e: &Ecran, r: RectPx) -> Rect {
        r.en_rect().echelle(1.0 / e.k)
    }

    fn ouvre_contour(&mut self, e: &Ecran, r: RectPx) {
        if r.l >= e.r.l && r.h >= e.r.h {
            return;
        }
        let v = Contour::new(App::zone_logique(e, r));
        let pose = Pose {
            r: e.r,
            k: e.k,
            genre: Genre::Fantome,
            titre: "BreezyShot",
            min: None,
        };
        self.ouvre(Fen::Contour, Vue::Contour(v), pose);
    }
    fn ferme_contour(&mut self) {
        let t = self.temps;
        for f in [Fen::Contour, Fen::Film, Fen::Defilante, Fen::Mot] {
            match self.vues.get_mut(&f) {
                Some(Vue::Contour(v)) => v.presence.sort(t),
                Some(Vue::Film(v)) => v.presence.sort(t),
                Some(Vue::Defilante(v)) => v.presence.sort(t),
                Some(Vue::Mot(v)) => v.presence.sort(t),
                _ => continue,
            }
            self.sales.insert(f);
        }
    }

    // ------------------------------------------------------------ film

    /// Zone choisie, en pixels de l'écran.
    pub(super) fn commence_film(&mut self, e: Ecran, r: RectPx, gif: bool) {
        // Le codeur veut des côtés pairs.
        let r = assez_grande(&e, r);
        let r = rect_px(r.x, r.y, r.l & !1, r.h & !1);
        let g = &self.reglages;
        let demande = DemandeFilm {
            gif,
            zone: r.decale(e.r.x, e.r.y),
            ecran: e,
            cadence: match (gif, g.film_60) {
                (true, _) => 15,
                (_, true) => 60,
                _ => 30,
            },
            son: !gif && g.film_son,
            clics: g.film_clics,
            pointeur: true,
            icones: g.masquer_icones,
        };
        let secondes = if g.retard > 0 { g.retard } else { DECOMPTE };
        self.film = Some(Film { demande });
        self.effets.push(Effet::Film(OrdreFilm::Prepare(demande)));
        self.ouvre_contour(&e, r);
        let z = App::zone_logique(&e, r);
        let (taille, vue) = Pilule::taille(!gif);
        let pose = pose_pres(&e, taille, vue, &sous(z, vue));
        self.ouvre(Fen::Film, Vue::Film(Pilule::new(!gif)), pose);
        // Le décompte au milieu de ce qui sera filmé.
        let (l, h) = decompte::TAILLE;
        let c = pt(z.centre().x, z.centre().y);
        let d = rect(c.x - l / 2.0, c.y - h / 2.0, l, h).garde_dans(&e.travail_logique());
        let pose = Pose {
            r: e.px(d),
            k: e.k,
            genre: Genre::Flottant,
            titre: "BreezyShot",
            min: None,
        };
        self.ouvre(
            Fen::Decompte,
            Vue::Decompte(Decompte::new(secondes as f32)),
            pose,
        );
    }

    /// Un film ou une page qui défile : l'écran est pris.
    pub(super) fn occupee(&self) -> bool {
        self.film.is_some() || self.defile.is_some()
    }
    /// Le décompte d'un film court.
    pub(super) fn film_arme(&self) -> bool {
        self.film.is_some()
            && matches!(self.vues.get(&Fen::Film), Some(Vue::Film(p)) if p.phase == Phase::Arme)
    }
    /// L'écran a changé ou la session se verrouille : ce qui dure s'arrête là, et se garde.
    pub(super) fn interrompt(&mut self) {
        if self.film.is_some() {
            self.arrete(Fen::Film);
        }
        if self.defile.is_some() {
            self.arrete(Fen::Defilante);
        }
    }

    fn pilule(&mut self) -> Option<&mut Pilule> {
        match self.vues.get_mut(&Fen::Film) {
            Some(Vue::Film(v)) => {
                self.sales.insert(Fen::Film);
                Some(v)
            }
            _ => None,
        }
    }

    /// Le décompte est fini : on tourne.
    pub(super) fn part_film(&mut self) -> bool {
        if !self.film_arme() {
            return false;
        }
        self.ferme(Fen::Decompte);
        self.effets.push(Effet::Film(OrdreFilm::Part));
        true
    }

    pub(super) fn pause(&mut self) {
        let t = self.temps;
        let Some(p) = self.pilule() else { return };
        let (phase, en_pause) = match p.phase {
            x @ Phase::Tourne { .. } => (Phase::Pause { avant: x.duree(t) }, true),
            Phase::Pause { avant } => (Phase::Tourne { depuis: t, avant }, false),
            _ => return,
        };
        p.phase = phase;
        self.effets.push(Effet::Film(OrdreFilm::Pause(en_pause)));
    }
    pub(super) fn micro(&mut self) {
        let Some(p) = self.pilule() else { return };
        let Some(m) = &mut p.micro else { return };
        // La pilule répond tout de suite ; si le micro refuse, elle revient.
        *m = !*m;
        let m = *m;
        self.effets.push(Effet::Film(OrdreFilm::Micro(m)));
    }

    pub(super) fn arrete(&mut self, f: Fen) {
        let t = self.temps;
        if f == Fen::Defilante {
            if let Some(Vue::Defilante(v)) = self.vues.get_mut(&f) {
                if !std::mem::replace(&mut v.finit, true) {
                    self.sales.insert(f);
                    self.effets.push(Effet::Defile(OrdreDefile::Termine));
                }
            }
            return;
        }
        let Some(p) = self.pilule() else { return };
        match p.phase {
            Phase::Arme => self.jette_film(),
            Phase::Finit { .. } => {}
            x => {
                p.phase = Phase::Finit { avant: x.duree(t) };
                self.effets.push(Effet::Film(OrdreFilm::Arrete));
            }
        }
    }
    pub(super) fn jette_film(&mut self) {
        if self.film.take().is_some() {
            self.effets.push(Effet::Film(OrdreFilm::Jette));
            self.ferme(Fen::Decompte);
            self.ferme_contour();
        }
    }

    /// Échap, capté partout : un décompte, ou une page qui défile.
    pub(super) fn echap(&mut self) {
        if self.defile.take().is_some() {
            self.effets.push(Effet::Defile(OrdreDefile::Jette));
            self.ferme_contour();
        } else if self.film_arme() {
            self.jette_film();
        } else {
            self.annule();
        }
    }

    pub(super) fn film_dit(&mut self, e: EvFilm) {
        let t = self.temps;
        let Some(f) = &self.film else { return };
        let (gif, ecran) = (f.demande.gif, f.demande.ecran);
        let nom = if gif {
            "Impossible d'enregistrer le GIF"
        } else {
            "Impossible d'enregistrer la vidéo"
        };
        match e {
            EvFilm::Parti => {
                if let Some(p) = self.pilule() {
                    p.phase = Phase::Tourne {
                        depuis: t,
                        avant: 0.0,
                    };
                }
            }
            EvFilm::Micro(oui) => {
                if let Some(p) = self.pilule() {
                    p.micro = Some(oui);
                }
                if !oui {
                    let ton = Ton::Info;
                    self.annonce(Annonce {
                        texte: "Micro indisponible".into(),
                        ton,
                        couleur: None,
                        suite: None,
                    });
                }
            }
            EvFilm::Rate(cause) => {
                self.film_ferme();
                self.erreur(nom, cause, false);
            }
            EvFilm::Fini(Err(cause)) => {
                self.film_ferme();
                self.erreur(nom, cause, false);
            }
            EvFilm::Fini(Ok(b)) => {
                self.film_ferme();
                if let Some(c) = &b.coupe {
                    self.erreur("L'enregistrement s'est arrêté", c.clone(), false);
                }
                let id = self.jeton();
                self.prises
                    .insert(id, Prise::film(b.chemin, self.maintenant()));
                if self.reglages.vignette {
                    let reduite = vignettes::reduite(&b.image, ecran.k, false).partage();
                    let c = Carte::new(id, reduite, self.reglages.vignette_duree, false);
                    self.montre_carte(&ecran, c.film(temps::duree(b.duree)));
                } else if b.coupe.is_none() {
                    self.reussite("Enregistrement terminé");
                }
            }
        }
    }
    fn film_ferme(&mut self) {
        self.film = None;
        self.ferme(Fen::Decompte);
        self.ferme_contour();
    }

    // ------------------------------------------------------------ défilante

    pub(super) fn commence_defile(&mut self, e: Ecran, r: RectPx, hwnd: Option<isize>) {
        let r = assez_grande(&e, r);
        self.defile = Some(Defile { ecran: e });
        self.ouvre_contour(&e, r);
        let z = App::zone_logique(&e, r);
        let (taille, vue) = Defilante::taille();
        let y = z.bas() - vue.h;
        let places = [
            (z.droite() + ECART, y),
            (z.x - ECART - vue.l, y),
            (z.droite() - ECART - vue.l, y - ECART),
        ];
        let pose = pose_pres(&e, taille, vue, &places);
        self.ouvre(Fen::Defilante, Vue::Defilante(Defilante::new()), pose);
        self.effets.push(Effet::Defile(OrdreDefile::Part {
            zone: r.decale(e.r.x, e.r.y),
            hwnd,
        }));
    }

    pub(super) fn defile_dit(&mut self, ev: EvDefile) {
        let Some(e) = self.defile.as_ref().map(|d| d.ecran) else {
            return;
        };
        let t = self.temps;
        match ev {
            EvDefile::Apercu { image, hauteur } => {
                if let Some(Vue::Defilante(v)) = self.vues.get_mut(&Fen::Defilante) {
                    v.apercu = Some(image);
                    v.hauteur = hauteur;
                    self.sales.insert(Fen::Defilante);
                }
            }
            EvDefile::TropVite(oui) => {
                if oui && !self.vues.contains_key(&Fen::Mot) {
                    let v = VueMot {
                        texte: "Trop vite. Remontez un peu.".into(),
                        presence: Default::default(),
                    };
                    let pose = App::pose_haut(
                        &e,
                        (VueMot::LARGEUR, VueMot::HAUTEUR),
                        40.0,
                        Genre::Fantome,
                    );
                    self.ouvre(Fen::Mot, Vue::Mot(v), pose);
                } else if let Some(Vue::Mot(v)) = self.vues.get_mut(&Fen::Mot) {
                    if oui {
                        v.presence.revient();
                    } else {
                        v.presence.sort(t);
                    }
                    self.sales.insert(Fen::Mot);
                }
            }
            EvDefile::Change => {
                let texte = "La page a changé. L'image s'arrête ici.".into();
                self.annonce(Annonce {
                    texte,
                    ton: Ton::Info,
                    couleur: None,
                    suite: None,
                });
            }
            EvDefile::Bout => {}
            EvDefile::Fini(i) => {
                self.defile = None;
                self.ferme_contour();
                match i {
                    Some(i) => self.prise(i, e, None),
                    None => self.erreur(
                        "Impossible de lancer la capture défilante",
                        "Windows n'a pas rendu l'image de la zone.",
                        false,
                    ),
                }
            }
        }
    }
}
