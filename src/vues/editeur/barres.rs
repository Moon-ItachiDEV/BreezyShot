//! Le haut (les sorties), le socle (réglages au-dessus des outils) et le nuancier.

use super::*;
use crate::anim::Ressort;
use crate::composants::{Genre, T_FORT};
use crate::couleur::{Pinceau, NOIR};
use crate::texte::Style;
use crate::vues::etape;

const RANG: f32 = 54.0;
const ETAGE: f32 = 47.0;
const PAS: f32 = 42.0;
const COTE: f32 = 40.0;
const FILET: f32 = 15.0;

/// Un morceau de l'étage des réglages.
enum Piece {
    /// Pictogrammes dont un seul est choisi.
    Choix(Vec<(Signe, &'static str, Choix, bool)>),
    Bascule(Signe, &'static str, Choix, bool),
    Couleurs(Couleur),
    Opacite(f32, Couleur),
    Degrades(Option<Fond>),
    Dupliquer,
    Supprimer,
    Filet,
}

#[derive(Clone, Copy, PartialEq)]
enum Signe {
    Icone(Icone),
    /// Trait droit de cette épaisseur.
    Trait(f32),
    Bande(f32),
    Disque(f32),
    Rond(f32),
    Lettre(f32),
    Gras,
    Style(StyleTexte),
    Marge(f32),
    Coin(f32),
}

impl Piece {
    fn largeur(&self) -> f32 {
        match self {
            Piece::Choix(v) => v.len() as f32 * 34.0 + 4.0,
            Piece::Bascule(..) | Piece::Dupliquer | Piece::Supprimer => 34.0,
            Piece::Couleurs(_) => 7.0 * 28.0,
            Piece::Opacite(..) => 96.0,
            Piece::Degrades(_) => 8.0 * 32.0,
            Piece::Filet => FILET,
        }
    }
}

impl Editeur {
    // ------------------------------------------------------------ sorties

    pub(super) fn haut(&mut self, ui: &mut Ui) {
        let th = ui.th.clone();
        let r = rect(0.0, 0.0, ui.l, cadre::HAUTEUR);
        ui.t.remplir(r, Pinceau::vertical(0.0, r.bas(), th.fond_haut, th.fond));
        ui.filet(0.0, cadre::HAUTEUR - ui.px(), ui.l);
        let mut libre = cadre::titre(
            ui,
            if ui.l >= 760.0 {
                "Annoter la capture"
            } else {
                ""
            },
            true,
        );
        libre.prend_droite(10.0);
        let h = 32.0;
        let y = (cadre::HAUTEUR - h) / 2.0;
        let temps = ui.e.temps;
        const MERCI: f64 = 1.5;
        let dit = self.dit.filter(|d| temps - d.1 < MERCI).map(|d| d.0);
        if let Some(d) = self.dit {
            ui.reveille_dans((MERCI + 0.01 - (temps - d.1)) as f32);
        }
        let occupe = self.occupe;
        let place = |l: &mut Rect, large: f32| {
            let r = l.prend_droite(large);
            rect(r.x, y, r.l, h)
        };

        let l = ui
            .largeur_bouton("Copier", true)
            .max(ui.largeur_bouton("Copié", true));
        let r = place(&mut libre, l);
        let fait = dit == Some(Bouton::Copier);
        let (nom, ic) = if fait {
            ("Copié", Icone::Coche)
        } else {
            ("Copier", Icone::Copier)
        };
        if ui
            .bouton_si(
                id("copier"),
                r,
                nom,
                Some(ic),
                Genre::Principal,
                occupe.is_none(),
            )
            .clic
        {
            self.demande(ui, Sortie::Copier { ferme: true });
        }
        if occupe == Some(Bouton::Copier) {
            ui.attente(pt(r.x + 22.0, r.centre().y), 7.0, th.sur_accent);
        }
        libre.prend_droite(8.0);

        // « Enregistrer » et sa flèche, dans le même bouton.
        let l = ui.largeur_bouton("Enregistré", true);
        let r = place(&mut libre, l + 28.0);
        let fait = dit == Some(Bouton::Enregistrer);
        let (nom, ic) = if fait {
            ("Enregistré", Icone::Coche)
        } else {
            ("Enregistrer", Icone::Enregistrer)
        };
        let l = ui.largeur_bouton("Enregistrer", true);
        let corps = rect(r.x + r.l - 28.0 - l, r.y, l, r.h);
        let fleche = rect(corps.droite(), r.y, 28.0, r.h);
        self.ancre_menu = corps.union(&fleche);
        let tout = self.ancre_menu;
        ui.t.ombre(tout, 9.0, 3.0, 1.0, th.noir_ombre(0.09));
        ui.t.arrondi(tout, 9.0, th.leve);
        for (cle, r, clic) in [("enregistrer", corps, 0), ("sous", fleche, 1)] {
            let rep = if occupe.is_none() {
                ui.zone_clavier(id(cle), r, Curseur::Fleche)
            } else {
                Default::default()
            };
            let s = ui.oui(id((cle, "s")), rep.survol, Ressort::VIF);
            let p = ui.oui(id((cle, "p")), rep.tenu && rep.survol, Ressort::VIF);
            ui.coupe(r, 0.0);
            ui.t.arrondi(tout, 9.0, th.survol.alpha(s * 0.9 + p * 0.9));
            ui.fin_coupe();
            ui.anneau(&rep, r, 8.0);
            if rep.clic && clic == 0 {
                self.demande(ui, Sortie::Enregistrer);
            }
            if rep.debut && clic == 1 || rep.clic && clic == 1 && ui.m.focus_visible {
                self.ouvert = Ouvert::Enregistrer(Volet::default());
            }
        }
        ui.t.bord(tout, 9.0, ui.px(), th.leve_bord);
        ui.filet_v(fleche.x, r.y + 8.0, r.h - 16.0);
        ui.t.icone(ic, pt(corps.x + 22.0, r.centre().y), 17.0, th.texte);
        ui.texte(
            rect(corps.x + 38.0, r.y, corps.l - 40.0, r.h),
            nom,
            T_FORT,
            th.texte,
        );
        ui.t.icone(
            Icone::ChevronBas,
            pt(fleche.centre().x - 1.0, r.centre().y + 0.5),
            14.0,
            th.texte2,
        );
        libre.prend_droite(8.0);

        let mut petits: Vec<(Bouton, Icone, &str)> = vec![
            (Bouton::Glisser, Icone::Glisser, "Glisser"),
            (Bouton::Epingler, Icone::Epingler, "Épingler"),
        ];
        if self.pro {
            petits.push((Bouton::Texte, Icone::Texte, "Copier le texte"));
        }
        for (b, ic, nom) in petits {
            let r = place(&mut libre, 36.0);
            libre.prend_droite(2.0);
            let i = id(("sortie", b));
            let fait = dit == Some(b);
            let attend = occupe == Some(b) || (b == Bouton::Texte && self.lecture.lit());
            let ic = if fait { Icone::Coche } else { ic };
            let actif = b == Bouton::Texte && self.lecture.active();
            if actif {
                ui.t.arrondi(r, 9.0, th.accent.alpha(0.14));
            }
            let rep = ui.bouton_icone_si(
                i,
                r,
                if attend { Icone::Rien } else { ic },
                18.0,
                Genre::Discret,
                occupe.is_none(),
            );
            if attend {
                ui.attente(r.centre(), 7.0, th.accent_texte);
            }
            if b == Bouton::Glisser {
                if rep.survol {
                    ui.curseur = Curseur::Prendre;
                }
                if rep.tire.is_some() && occupe.is_none() {
                    self.demande(ui, Sortie::Glisser);
                }
            } else if rep.clic {
                match b {
                    Bouton::Epingler => self.demande(ui, Sortie::Epingler),
                    _ if self.lecture.active() => self.lecture = Lecture::default(),
                    _ => self.demande(ui, Sortie::Texte),
                }
            }
            ui.bulle(i, rep.survol && !rep.tenu, r, nom, false);
        }
    }

    // ------------------------------------------------------------ socle

    pub(super) fn socle(&mut self, ui: &mut Ui) {
        let th = ui.th.clone();
        let sujet = self.sujet();
        let pieces = self.pieces(sujet);
        // Dans une petite fenêtre, ce sont les séparations qui se serrent.
        let plein: f32 = pieces.iter().map(Piece::largeur).sum::<f32>() + 20.0;
        let filets = pieces.iter().filter(|p| matches!(p, Piece::Filet)).count();
        let trop = (plein - (ui.l - 16.0)).max(0.0);
        let filet = (FILET - trop / filets.max(1) as f32).max(4.0);
        let etage = plein - (FILET - filet) * filets as f32;
        let outils: usize = Outil::GROUPES.iter().map(|g| g.len()).sum();
        let rangee = (outils + 2) as f32 * PAS - 2.0 + 4.0 * FILET;
        let large = ui
            .anim(
                id("socle"),
                etage.max(rangee + 16.0),
                Ressort::de(0.30, 0.10),
            )
            .min(ui.l - 16.0);
        let h = if pieces.is_empty() {
            RANG
        } else {
            RANG + ETAGE
        };
        let c = rect(
            ui.net((ui.l - large) / 2.0),
            ui.net(ui.h - 16.0 - h),
            large,
            h,
        );
        ui.couche_debut();
        ui.zone(id("fond du socle"), c);
        ui.panneau(c, 18.0, Verre::Dedans);

        // ---- réglages
        if !pieces.is_empty() {
            let y = c.y;
            let cle = id(("etage", sujet, !self.choisis.is_empty()));
            let a = if th.anime {
                etape(ui.age(cle), 0.0, 0.16)
            } else {
                1.0
            };
            if a < 1.0 {
                ui.anime = true;
            }
            ui.filet(c.x + 14.0, y + ETAGE, c.l - 28.0);
            ui.t.groupe(a, rect(c.x, y - 60.0, c.l, ETAGE + 60.0));
            ui.decale(0.0, 5.0 * (1.0 - a));
            let mut x = c.centre().x - (etage - 20.0) / 2.0;
            for (n, p) in pieces.iter().enumerate() {
                let l = if matches!(p, Piece::Filet) {
                    filet
                } else {
                    p.largeur()
                };
                let r = rect(x, y, l, ETAGE);
                x += l;
                self.piece(ui, p, r, id((cle, n)));
            }
            ui.fin_decale();
            ui.t.fin_groupe();
        }

        // ---- outils
        let y = c.bas() - RANG;
        let cy = y + RANG / 2.0;
        let mut x = c.centre().x - rangee / 2.0;
        let case = |x: f32| rect(x, cy - COTE / 2.0, COTE, COTE);
        for (nom, ic, avant) in [
            ("Annuler", Icone::Annuler, true),
            ("Rétablir", Icone::Retablir, false),
        ] {
            let r = case(x);
            x += PAS;
            let permis = if avant {
                self.h.peut_annuler()
            } else {
                self.h.peut_retablir()
            } && self.texte.is_none();
            let i = id(nom);
            let rep = ui.bouton_icone_si(i, r, ic, 19.0, Genre::Discret, permis);
            if rep.clic {
                if avant {
                    self.annule(ui.e.temps);
                } else {
                    self.retablit();
                }
            }
            ui.bulle(i, rep.survol, r, nom, true);
        }
        let mut places = Vec::with_capacity(outils);
        for g in Outil::GROUPES {
            ui.filet_v(x + FILET / 2.0 - 1.0, cy - 11.0, 22.0);
            x += FILET;
            for o in g {
                places.push((*o, case(x)));
                x += PAS;
            }
        }
        // La pastille de l'outil en main glisse de l'un à l'autre.
        if let Some((_, r)) = places.iter().find(|p| p.0 == self.main.outil) {
            let r = r.decale(-c.centre().x, -c.y);
            let r = ui
                .anim_rect(id("pastille outil"), r, Ressort::de(0.30, 0.16))
                .decale(c.centre().x, c.y);
            ui.t.ombre(r, 11.0, 10.0, 3.0, th.accent_bas.alpha(0.34));
            ui.t.arrondi(
                r,
                11.0,
                Pinceau::vertical(r.y, r.bas(), th.accent_haut, th.accent_bas),
            );
            ui.t.bord(
                r,
                11.0,
                ui.px(),
                Pinceau::vertical(r.y, r.bas(), BLANC.alpha(0.34), BLANC.alpha(0.04)),
            );
        }
        for (o, r) in places {
            let i = id(("outil", o));
            let rep = ui.zone_clavier(i, r, Curseur::Fleche);
            let en_main = o == self.main.outil;
            let s = ui.oui(id((i, "s")), rep.survol && !en_main, Ressort::VIF);
            let e = ui.oui(id((i, "e")), en_main, Ressort::VIF);
            ui.t.arrondi(r, 11.0, th.survol.alpha(s * 1.2));
            ui.anneau(&rep, r, 11.0);
            ui.presse_debut(i, r, &rep);
            ui.t.icone(o.icone(), r.centre(), 20.0, th.texte.vers(th.sur_accent, e));
            ui.presse_fin();
            if (rep.debut || rep.clic) && (self.main.outil != o || !self.choisis.is_empty()) {
                self.prend(o);
            }
            ui.bulle(i, rep.survol, r, o.nom(), true);
        }
        ui.couche_fin();
    }

    fn pieces(&self, s: Outil) -> Vec<Piece> {
        let o = self.choisis.last().and_then(|i| self.h.doc.objet(*i));
        let m = &self.main;
        let i = s as usize;
        let choix = |v: Vec<(Signe, &'static str, Choix)>, n: usize| {
            Piece::Choix(
                v.into_iter()
                    .enumerate()
                    .map(|(k, (a, b, c))| (a, b, c, k == n))
                    .collect(),
            )
        };
        // La valeur de l'objet choisi, sinon celle de l'outil.
        let taille = match o.map(|o| (&o.corps, o.epaisseur)) {
            Some((Corps::Texte { taille, .. }, _)) => rang(&TAILLES_TEXTE, *taille),
            Some((Corps::Numero { rayon, .. }, _)) => rang(&RAYONS_NUMERO, *rayon),
            Some((Corps::Masque { force, .. }, _)) => *force as usize,
            Some((_, e)) => e as usize,
            None => m.tailles[i] as usize,
        };
        let couleur =
            o.map(|o| o.couleur)
                .unwrap_or(if s == Surligneur { m.encre } else { m.couleur });
        let opacite = o.map(|o| o.opacite).unwrap_or(m.opacites[i]);
        let tailles = |f: fn(usize) -> Signe, noms: [&'static str; 3]| {
            choix(
                (0..3)
                    .map(|k| (f(k), noms[k], Choix::Taille(k as u8)))
                    .collect(),
                taille,
            )
        };
        const EPAISSEURS: [&str; 3] = ["Fin", "Moyen", "Épais"];
        const GRANDEURS: [&str; 3] = ["Petit", "Moyen", "Grand"];
        let trait_ = |k: usize| Signe::Trait([1.7, 3.2, 5.4][k]);
        let mut v = Vec::new();
        match s {
            Fleche => {
                let double = match o.map(|o| &o.corps) {
                    Some(Corps::Fleche { double, .. }) => *double,
                    _ => m.double,
                };
                v.push(choix(
                    vec![
                        (
                            Signe::Icone(Icone::Fleche),
                            "Une pointe",
                            Choix::Double(false),
                        ),
                        (
                            Signe::Icone(Icone::FlecheDouble),
                            "Deux pointes",
                            Choix::Double(true),
                        ),
                    ],
                    double as usize,
                ));
                v.push(Piece::Filet);
                v.push(tailles(trait_, EPAISSEURS));
            }
            Formes => {
                let (sorte, plein) = match o.map(|o| &o.corps) {
                    Some(Corps::Rectangle { plein, .. }) => (Sorte::Rectangle, *plein),
                    Some(Corps::Ellipse { plein, .. }) => (Sorte::Ellipse, *plein),
                    Some(Corps::Ligne { .. }) => (Sorte::Ligne, false),
                    _ => (m.sorte, m.plein),
                };
                v.push(choix(
                    vec![
                        (
                            Signe::Icone(Icone::Rectangle),
                            "Rectangle",
                            Choix::Sorte(Sorte::Rectangle),
                        ),
                        (
                            Signe::Icone(Icone::Ellipse),
                            "Ellipse",
                            Choix::Sorte(Sorte::Ellipse),
                        ),
                        (
                            Signe::Icone(Icone::Ligne),
                            "Ligne",
                            Choix::Sorte(Sorte::Ligne),
                        ),
                    ],
                    sorte as usize,
                ));
                v.push(Piece::Filet);
                v.push(tailles(trait_, EPAISSEURS));
                if sorte != Sorte::Ligne {
                    v.push(Piece::Bascule(
                        Signe::Icone(Icone::Plein),
                        "Plein",
                        Choix::Plein(!plein),
                        plein,
                    ));
                }
            }
            Outil::Texte => {
                let (style, gras) = match o.map(|o| &o.corps) {
                    Some(Corps::Texte { style, gras, .. }) => (*style, *gras),
                    _ => (m.style, m.gras),
                };
                let l = [
                    (StyleTexte::Simple, "Simple"),
                    (StyleTexte::Contour, "Contour"),
                    (StyleTexte::Etiquette, "Étiquette"),
                ];
                v.push(choix(
                    l.iter()
                        .map(|(s, n)| (Signe::Style(*s), *n, Choix::Style(*s)))
                        .collect(),
                    style as usize,
                ));
                v.push(Piece::Filet);
                v.push(tailles(|k| Signe::Lettre([12.0, 15.5, 20.0][k]), GRANDEURS));
                v.push(Piece::Bascule(
                    Signe::Gras,
                    "Gras",
                    Choix::Gras(!gras),
                    gras,
                ));
            }
            Numero => v.push(tailles(|k| Signe::Disque([4.0, 6.0, 8.0][k]), GRANDEURS)),
            Stylo => v.push(tailles(trait_, EPAISSEURS)),
            Surligneur => v.push(tailles(|k| Signe::Bande([5.0, 8.0, 11.5][k]), EPAISSEURS)),
            Flou => {
                let cache = match o.map(|o| &o.corps) {
                    Some(Corps::Masque { cache, .. }) => *cache,
                    _ => m.cache,
                };
                v.push(choix(
                    vec![
                        (
                            Signe::Icone(Icone::Mosaique),
                            "Pixeliser",
                            Choix::Cache(Cache::Pixels),
                        ),
                        (
                            Signe::Icone(Icone::Goutte),
                            "Flouter",
                            Choix::Cache(Cache::Flou),
                        ),
                        (
                            Signe::Icone(Icone::Bande),
                            "Bloc noir",
                            Choix::Cache(Cache::Bloc),
                        ),
                    ],
                    cache as usize,
                ));
                if cache != Cache::Bloc {
                    v.push(Piece::Filet);
                    v.push(tailles(
                        |k| Signe::Disque([2.6, 4.4, 6.4][k]),
                        ["Léger", "Moyen", "Fort"],
                    ));
                }
            }
            Projecteur => {
                let ovale = match o.map(|o| &o.corps) {
                    Some(Corps::Projecteur { ovale, .. }) => *ovale,
                    _ => m.ovale,
                };
                v.push(choix(
                    vec![
                        (
                            Signe::Icone(Icone::LumiereRect),
                            "Rectangle",
                            Choix::Ovale(false),
                        ),
                        (
                            Signe::Icone(Icone::LumiereOvale),
                            "Ovale",
                            Choix::Ovale(true),
                        ),
                    ],
                    ovale as usize,
                ));
            }
            Gomme => v.push(tailles(
                |k| Signe::Rond([3.2, 5.4, 8.0][k]),
                ["Petite", "Moyenne", "Grande"],
            )),
            Outil::Fond => {
                let f = self.h.doc.fond;
                v.push(Piece::Degrades(f));
                let q = f.unwrap_or(m.fond);
                let avec = |f: Fond| Choix::Fond(Some(f));
                v.push(Piece::Filet);
                let l = ["Marge fine", "Marge moyenne", "Grande marge"];
                v.push(choix(
                    (0..3)
                        .map(|k| {
                            (
                                Signe::Marge([2.4, 4.2, 6.0][k]),
                                l[k],
                                avec(Fond {
                                    marge: k as u8,
                                    ..q
                                }),
                            )
                        })
                        .collect(),
                    f.map_or(9, |f| f.marge as usize),
                ));
                v.push(Piece::Filet);
                let l = ["Coins droits", "Coins doux", "Coins ronds"];
                v.push(choix(
                    (0..3)
                        .map(|k| {
                            (
                                Signe::Coin([0.0, 5.0, 10.0][k]),
                                l[k],
                                avec(Fond {
                                    arrondi: k as u8,
                                    ..q
                                }),
                            )
                        })
                        .collect(),
                    f.map_or(9, |f| f.arrondi as usize),
                ));
                let ombre = f.is_some_and(|f| f.ombre);
                v.push(Piece::Bascule(
                    Signe::Icone(Icone::Ombre),
                    "Ombre",
                    avec(Fond { ombre: !ombre, ..q }),
                    ombre,
                ));
            }
        }
        if !matches!(s, Flou | Projecteur | Gomme | Outil::Fond) {
            v.push(Piece::Filet);
            v.push(Piece::Couleurs(couleur));
            if s != Surligneur {
                v.push(Piece::Filet);
                v.push(Piece::Opacite(opacite, couleur));
            }
        }
        if o.is_some() && self.texte.is_none() {
            v.push(Piece::Filet);
            v.push(Piece::Dupliquer);
            v.push(Piece::Supprimer);
        }
        v
    }

    fn piece(&mut self, ui: &mut Ui, p: &Piece, r: Rect, cle: crate::ui::Id) {
        let th = ui.th.clone();
        let cy = r.centre().y;
        let carre = |x: f32| rect(x, cy - 16.0, 32.0, 32.0);
        match p {
            Piece::Filet => ui.filet_v(r.centre().x, cy - 10.0, 20.0),
            Piece::Choix(v) => {
                let place = |k: usize| rect(r.x + 3.0 + k as f32 * 34.0, cy - 15.0, 32.0, 30.0);
                if let Some(n) = v.iter().position(|c| c.3) {
                    let q = ui.anim_rect(id((cle, "pastille")), place(n), Ressort::de(0.26, 0.12));
                    ui.t.arrondi(q, 9.0, th.accent.alpha(if th.sombre { 0.24 } else { 0.13 }));
                }
                for (k, (signe, nom, choix, actif)) in v.iter().enumerate() {
                    let q = place(k);
                    let i = id((cle, k));
                    let rep = ui.zone_clavier(i, q, Curseur::Fleche);
                    let s = ui.oui(id((i, "s")), rep.survol && !actif, Ressort::VIF);
                    ui.t.arrondi(q, 9.0, th.survol.alpha(s));
                    ui.anneau(&rep, q, 9.0);
                    let c = if *actif {
                        th.accent_texte
                    } else {
                        th.texte.alpha(0.82 + 0.18 * s)
                    };
                    dessine_signe(ui, *signe, q.centre(), c);
                    if (rep.debut || rep.clic) && !actif {
                        self.regle(*choix);
                    }
                    ui.bulle(i, rep.survol, q, nom, true);
                }
            }
            Piece::Bascule(signe, nom, choix, actif) => {
                let q = carre(r.x + 1.0).reduit(1.0);
                let rep = ui.zone_clavier(cle, q, Curseur::Fleche);
                let s = ui.oui(id((cle, "s")), rep.survol, Ressort::VIF);
                let a = ui.oui(id((cle, "a")), *actif, Ressort::VIF);
                ui.t.arrondi(q, 9.0, th.survol.alpha(s * (1.0 - a)));
                ui.t.arrondi(
                    q,
                    9.0,
                    th.accent.alpha(a * if th.sombre { 0.24 } else { 0.13 }),
                );
                ui.anneau(&rep, q, 9.0);
                dessine_signe(
                    ui,
                    *signe,
                    q.centre(),
                    th.texte.alpha(0.86).vers(th.accent_texte, a),
                );
                if rep.clic {
                    self.regle(*choix);
                }
                ui.bulle(cle, rep.survol, q, nom, true);
            }
            Piece::Couleurs(actuelle) => {
                let mut connue = false;
                for (k, (c, nom)) in COULEURS.iter().enumerate() {
                    let c = hex(*c);
                    let choisie = c.code() == actuelle.code();
                    connue |= choisie;
                    let centre = pt(r.x + 14.0 + k as f32 * 28.0, cy);
                    let i = id((cle, k));
                    if pastille(ui, i, centre, c, choisie, nom) && !choisie {
                        self.regle(Choix::Couleur(c));
                    }
                }
                let centre = pt(r.x + 14.0 + 6.0 * 28.0, cy);
                let i = id((cle, "autre"));
                let q = Rect::autour(centre, 28.0, 30.0);
                let rep = ui.zone_clavier(i, q, Curseur::Fleche);
                let ouvert = matches!(self.ouvert, Ouvert::Couleur(_));
                let s = ui.oui(id((i, "s")), rep.survol || ouvert, Ressort::TOUCHE);
                arc_en_ciel(ui, centre, 9.2 + 0.9 * s, 3.2);
                if !connue {
                    ui.t.disque(centre, 5.4 + 0.5 * s, actuelle.opaque());
                }
                ui.anneau(&rep, q, 9.0);
                self.ancre_couleur = q;
                if rep.debut || rep.clic && ui.m.focus_visible {
                    self.ouvert = Ouvert::Couleur(Nuancier::de(*actuelle, false));
                }
                ui.bulle(i, rep.survol, q, "Autre couleur", true);
            }
            Piece::Opacite(v, c) => {
                let q = rect(r.x + 4.0, cy - 10.0, r.l - 8.0, 20.0);
                let clair = if th.sombre {
                    th.texte.alpha(0.12)
                } else {
                    th.texte.alpha(0.09)
                };
                let p = Pinceau::Lineaire {
                    de: pt(q.x, cy),
                    a: pt(q.droite(), cy),
                    arrets: vec![(0.0, clair), (1.0, c.opaque())],
                };
                // Jamais tout à fait invisible.
                if let Some(n) = ui.curseur_valeur(cle, q, (v - 0.1) / 0.9, Some(p)) {
                    self.regle(Choix::Opacite(
                        (((n * 0.9 + 0.1) * 20.0).round() / 20.0).clamp(0.1, 1.0),
                    ));
                }
                let dessus = ui.souris().is_some_and(|s| q.gonfle(4.0).contient(s));
                ui.bulle(
                    cle,
                    dessus,
                    q,
                    &format!("Opacité {} %", (v * 100.0).round()),
                    true,
                );
            }
            Piece::Degrades(f) => {
                let base = f.unwrap_or(self.main.fond);
                let rond = |k: usize| pt(r.x + 16.0 + k as f32 * 32.0, cy);
                // Sans fond : un rond vide, barré.
                let i = id((cle, "aucun"));
                let q = Rect::autour(rond(0), 30.0, 32.0);
                let rep = ui.zone_clavier(i, q, Curseur::Fleche);
                let s = ui.oui(id((i, "s")), rep.survol, Ressort::TOUCHE);
                let rr = 10.5 + s;
                ui.t.cercle(rond(0), rr, 1.5, th.texte.alpha(0.42 + 0.3 * s));
                let d = rr * 0.70;
                ui.t.segment(
                    rond(0) + pt(-d, d),
                    rond(0) + pt(d, -d),
                    1.5,
                    th.texte.alpha(0.42 + 0.3 * s),
                );
                if f.is_none() {
                    ui.t.cercle(rond(0), rr + 3.4, 2.0, th.accent);
                }
                ui.anneau(&rep, q, 9.0);
                if (rep.debut || rep.clic) && f.is_some() {
                    self.regle(Choix::Fond(None));
                }
                ui.bulle(i, rep.survol, q, "Aucun fond", true);
                for (k, (nom, a, b)) in DEGRADES.iter().enumerate() {
                    let choisi = f.is_some_and(|f| !f.uni && f.degrade as usize == k);
                    let c = rond(k + 1);
                    let p = Pinceau::Lineaire {
                        de: c + pt(-9.0, -9.0),
                        a: c + pt(9.0, 9.0),
                        arrets: vec![(0.0, hex(*a)), (1.0, hex(*b))],
                    };
                    let i = id((cle, "degrade", k));
                    let q = Rect::autour(c, 30.0, 32.0);
                    let rep = ui.zone_clavier(i, q, Curseur::Fleche);
                    rond_choix(ui, i, c, p, choisi, &rep);
                    if (rep.debut || rep.clic) && !choisi {
                        self.regle(Choix::Fond(Some(Fond {
                            uni: false,
                            degrade: k as u8,
                            ..base
                        })));
                    }
                    ui.bulle(i, rep.survol, q, nom, true);
                }
                let c = rond(7);
                let q = Rect::autour(c, 30.0, 32.0);
                let i = id((cle, "uni"));
                let rep = ui.zone_clavier(i, q, Curseur::Fleche);
                let uni = f.is_some_and(|f| f.uni);
                let s = ui.oui(id((i, "s")), rep.survol, Ressort::TOUCHE);
                arc_en_ciel(ui, c, 9.6 + s, 3.2);
                ui.t.disque(c, 5.6 + 0.4 * s, base.couleur);
                if uni {
                    ui.t.cercle(c, 10.5 + s + 3.4, 2.0, th.accent);
                }
                self.ancre_couleur = q;
                if rep.debut || rep.clic && ui.m.focus_visible {
                    self.regle(Choix::Fond(Some(Fond { uni: true, ..base })));
                    self.ouvert = Ouvert::Couleur(Nuancier::de(base.couleur, true));
                }
                ui.bulle(i, rep.survol, q, "Couleur unie", true);
            }
            Piece::Dupliquer | Piece::Supprimer => {
                let double = matches!(p, Piece::Dupliquer);
                let q = carre(r.x + 1.0);
                let (ic, nom) = if double {
                    (Icone::Copier, "Dupliquer")
                } else {
                    (Icone::Supprimer, "Supprimer")
                };
                let rep = ui.bouton_icone_si(cle, q, ic, 17.0, Genre::Discret, true);
                if rep.clic && double {
                    self.duplique();
                } else if rep.clic {
                    self.supprime();
                }
                ui.bulle(cle, rep.survol, q, nom, true);
            }
        }
    }

    // ------------------------------------------------------------ nuancier

    pub(super) fn nuancier(&mut self, ui: &mut Ui, mut n: Nuancier) {
        const L: f32 = 236.0;
        const H: f32 = 238.0;
        let th = ui.th.clone();
        let a = self.ancre_couleur;
        let c = rect(ui.net(a.centre().x - L / 2.0), ui.net(a.y - H - 10.0), L, H)
            .garde_dans(&rect(8.0, 8.0, ui.l - 16.0, ui.h - 16.0));
        ui.couche_debut();
        ui.couche_debut();
        let dehors = ui.zone(id("nuancier dehors"), rect(0.0, 0.0, ui.l, ui.h));
        ui.couche_debut();
        ui.zone(id("nuancier"), c);
        let mut fini = dehors.debut || dehors.droit;
        if ui.touche(Touche::Echap) {
            fini = true;
        }
        let p = ui.anim_de(id("nuancier p"), 0.0, 1.0, Ressort::de(0.24, 0.12));
        ui.t.groupe(p.clamp(0.0, 1.0), c.gonfle(60.0));
        ui.t.pousse(Affine::autour(
            pt(c.centre().x, c.bas()),
            0.95 + 0.05 * p,
            0.0,
        ));
        ui.panneau(c, 14.0, Verre::Plein);
        let mut change = false;

        let q = rect(c.x + 12.0, c.y + 12.0, L - 24.0, 134.0);
        ui.t.arrondi(q, 9.0, Couleur::de_tsv(n.t, 1.0, 1.0));
        let h = |c0: Couleur, c1: Couleur| Pinceau::Lineaire {
            de: pt(q.x, q.y),
            a: pt(q.droite(), q.y),
            arrets: vec![(0.0, c0), (1.0, c1)],
        };
        ui.t.arrondi(q, 9.0, h(BLANC, BLANC.alpha(0.0)));
        ui.t.arrondi(
            q,
            9.0,
            Pinceau::vertical(q.y, q.bas(), NOIR.alpha(0.0), NOIR),
        );
        ui.t.bord(q, 9.0, ui.px(), th.texte.alpha(0.12));
        let rep = ui.zone_curseur(id("nuancier sv"), q.gonfle(5.0), Curseur::Croix);
        if let (true, Some(s)) = (rep.tenu, ui.souris()) {
            n.s = ((s.x - q.x) / q.l).clamp(0.0, 1.0);
            n.v = 1.0 - ((s.y - q.y) / q.h).clamp(0.0, 1.0);
            change = true;
        }
        let couleur = n.couleur();
        let m = pt(q.x + q.l * n.s, q.y + q.h * (1.0 - n.v));
        ui.t.ombre(Rect::autour(m, 16.0, 16.0), 8.0, 6.0, 1.0, NOIR.alpha(0.4));
        ui.t.disque(m, 8.0, BLANC);
        ui.t.disque(m, 5.8, couleur);

        let t = rect(q.x, q.bas() + 12.0, q.l, 18.0);
        let arrets = (0..=6)
            .map(|i| (i as f32 / 6.0, Couleur::de_tsv(i as f32 * 60.0, 1.0, 1.0)))
            .collect();
        let arc = Pinceau::Lineaire {
            de: pt(t.x + 9.0, t.y),
            a: pt(t.droite() - 9.0, t.y),
            arrets,
        };
        if let Some(v) = ui.curseur_valeur(id("nuancier t"), t, n.t / 360.0, Some(arc)) {
            n.t = (v * 360.0).min(359.99);
            change = true;
        }

        let y = t.bas() + 12.0;
        let rang = rect(q.x, y, q.l, 32.0);
        ui.t.arrondi(rect(rang.x, y, 32.0, 32.0), 9.0, couleur);
        ui.t.bord(
            rect(rang.x, y, 32.0, 32.0),
            9.0,
            ui.px(),
            th.texte.alpha(0.16),
        );
        let champ = rect(
            rang.x + 42.0,
            y,
            rang.l - 42.0 - if n.fond { 0.0 } else { 40.0 },
            32.0,
        );
        let (tape, valide) = ui.champ(id("nuancier hex"), champ, &mut n.hex, "#RRVVBB", true);
        if tape {
            let brut = n.hex.trim();
            let avec = if brut.starts_with('#') {
                brut.to_string()
            } else {
                format!("#{brut}")
            };
            if let Some(c) = Couleur::lire_hex(&avec) {
                let (t, s, v) = c.tsv();
                (n.t, n.s, n.v) = (if s > 0.0 { t } else { n.t }, s, v);
                self.pose_couleur(&n);
            }
        }
        if valide {
            fini = true;
        }
        if !n.fond {
            let r = rect(rang.droite() - 32.0, y, 32.0, 32.0);
            let i = id("nuancier pioche");
            let rep = ui.bouton_icone(i, r, Icone::Pipette, Genre::Discret);
            if rep.clic {
                self.pioche = true;
                fini = true;
            }
            ui.bulle(i, rep.survol, r, "Prendre dans l'image", true);
        }
        ui.t.retire();
        ui.t.fin_groupe();
        ui.couche_fin();
        ui.couche_fin();
        ui.couche_fin();
        if change {
            n.hex = n.couleur().texte_hex();
            self.pose_couleur(&n);
        }
        if !fini {
            self.ouvert = Ouvert::Couleur(n);
        }
    }

    fn pose_couleur(&mut self, n: &Nuancier) {
        if n.fond {
            let f = Fond {
                uni: true,
                couleur: n.couleur(),
                ..self.h.doc.fond.unwrap_or(self.main.fond)
            };
            self.regle(Choix::Fond(Some(f)));
        } else {
            self.regle(Choix::Couleur(n.couleur()));
        }
    }

    // ------------------------------------------------------------ texte lu

    pub(super) fn barre_lecture(&mut self, ui: &mut Ui) {
        if !self.lecture.choisit() {
            return;
        }
        let (lc, lt) = (
            ui.largeur_bouton("Copier", true),
            ui.largeur_bouton("Tout copier", false),
        );
        let l = lc + lt + 32.0 + 6.0 * 2.0 + 20.0;
        let a = ui.anim_de(id("barre lecture"), 0.0, 1.0, Ressort::BRISE);
        let c = rect(
            ui.net((ui.l - l) / 2.0),
            ui.net(ui.h - 16.0 - 54.0 + 26.0 * (1.0 - a)),
            l,
            54.0,
        );
        ui.couche_debut();
        ui.zone(id("fond lecture"), c);
        ui.panneau(c, 18.0, Verre::Dedans);
        let mut d = c.reduit(10.0);
        let choix = self.lecture.texte_choisi();
        if ui
            .bouton_si(
                id("lecture copier"),
                d.prend_gauche(lc),
                "Copier",
                Some(Icone::Copier),
                Genre::Principal,
                choix.is_some(),
            )
            .clic
        {
            self.copie_lecture(ui, false);
        }
        d.prend_gauche(6.0);
        if ui
            .bouton(
                id("lecture tout"),
                d.prend_gauche(lt),
                "Tout copier",
                None,
                Genre::Discret,
            )
            .clic
        {
            self.copie_lecture(ui, true);
        }
        d.prend_gauche(6.0);
        if ui
            .bouton_icone(
                id("lecture fermer"),
                d.prend_gauche(32.0).net(ui.t.echelle),
                Icone::Fermer,
                Genre::Discret,
            )
            .clic
        {
            self.lecture = Lecture::default();
        }
        ui.couche_fin();
    }
}

fn rang(l: &[f32; 3], v: f32) -> usize {
    l.iter().position(|x| (x - v).abs() < 0.6).unwrap_or(9)
}

/// Couleur en cours de choix : teinte en degrés, saturation, valeur.
pub(super) struct Nuancier {
    t: f32,
    s: f32,
    v: f32,
    hex: String,
    fond: bool,
}
impl Nuancier {
    fn de(c: Couleur, fond: bool) -> Nuancier {
        let (t, s, v) = c.tsv();
        Nuancier {
            t,
            s,
            v,
            hex: c.texte_hex(),
            fond,
        }
    }
    fn couleur(&self) -> Couleur {
        Couleur::de_tsv(self.t, self.s, self.v)
    }
}

/// Pastille de couleur ; vrai si on vient de la choisir.
fn pastille(
    ui: &mut Ui,
    i: crate::ui::Id,
    c: Pt,
    couleur: Couleur,
    choisie: bool,
    nom: &str,
) -> bool {
    let q = Rect::autour(c, 28.0, 30.0);
    let rep = ui.zone_clavier(i, q, Curseur::Fleche);
    rond_choix(ui, i, c, couleur.into(), choisie, &rep);
    ui.bulle(i, rep.survol, q, nom, true);
    rep.debut || rep.clic
}

fn rond_choix(
    ui: &mut Ui,
    i: crate::ui::Id,
    c: Pt,
    p: Pinceau,
    choisie: bool,
    rep: &crate::ui::Rep,
) {
    let th = ui.th.clone();
    let s = ui.oui(id((i, "s")), rep.survol, Ressort::TOUCHE);
    let k = ui.oui(id((i, "k")), choisie, Ressort::de(0.24, 0.25));
    let r = 9.2 + 1.0 * s - 0.6 * k;
    ui.t.disque(c, r, p);
    ui.t.cercle(c, r - ui.px() / 2.0, ui.px(), th.texte.alpha(0.20));
    if k > 0.01 {
        ui.t.cercle(c, r + 3.2 * k, 2.0, th.accent.alpha(k.min(1.0)));
    }
    ui.anneau(rep, Rect::autour(c, 24.0, 24.0), 12.0);
}

/// Anneau de toutes les teintes.
fn arc_en_ciel(ui: &mut Ui, c: Pt, r: f32, ep: f32) {
    const N: usize = 18;
    let pas = std::f32::consts::TAU / N as f32;
    for i in 0..N {
        let a = crate::chemin::Chemin::arc(c, r - ep / 2.0, i as f32 * pas - 0.03, pas + 0.06);
        ui.t.tracer(
            a,
            Trait::plat(ep),
            Couleur::de_tsv(i as f32 * 360.0 / N as f32, 0.78, 0.98),
        );
    }
}

fn dessine_signe(ui: &mut Ui, s: Signe, c: Pt, couleur: Couleur) {
    match s {
        Signe::Icone(i) => ui.t.icone(i, c, 18.0, couleur),
        Signe::Trait(e) => {
            ui.t.segment(c + pt(-7.0, 4.0), c + pt(7.0, -4.0), e, couleur)
        }
        Signe::Bande(e) => {
            ui.t.segment(c + pt(-6.0, 0.0), c + pt(6.0, 0.0), e, couleur.alpha(0.75))
        }
        Signe::Disque(r) => ui.t.disque(c, r, couleur),
        Signe::Rond(r) => ui.t.cercle(c, r, 1.5, couleur),
        Signe::Lettre(t) => {
            let m = ui.mise("A", Style::de(t, 600), None);
            ui.t.texte(&m, c.x - m.l / 2.0, c.y - m.h / 2.0, couleur);
        }
        Signe::Gras => {
            let m = ui.mise("G", Style::de(16.0, 700), None);
            ui.t.texte(&m, c.x - m.l / 2.0, c.y - m.h / 2.0, couleur);
        }
        Signe::Style(s) => {
            let m = ui.mise("A", Style::de(15.0, 700), None);
            let (x, y) = (c.x - m.l / 2.0, c.y - m.h / 2.0);
            match s {
                StyleTexte::Simple => ui.t.texte(&m, x, y, couleur),
                StyleTexte::Contour => {
                    for k in 0..10 {
                        let (s, o) = (k as f32 * std::f32::consts::TAU / 10.0).sin_cos();
                        ui.t.texte(&m, x + o * 1.9, y + s * 1.9, couleur);
                    }
                    let creux = ui.th.verre_plein;
                    ui.t.texte(&m, x, y, creux);
                }
                StyleTexte::Etiquette => {
                    ui.t.arrondi(Rect::autour(c, 21.0, 19.0), 5.5, couleur);
                    let creux = ui.th.verre_plein;
                    ui.t.texte(&m, x, y, creux);
                }
            }
        }
        Signe::Marge(m) => {
            let r = Rect::autour(c, 19.0, 17.0);
            ui.t.bord(r, 3.5, 1.5, couleur);
            ui.t.arrondi(r.reduit(m), 1.5, couleur.alpha(0.55));
        }
        Signe::Coin(r) => {
            let mut k = crate::chemin::Chemin::new();
            let (x, y) = (c.x - 6.0, c.y - 6.0);
            k.va(x, y + 13.0).ligne(x, y + r);
            if r > 0.0 {
                k.cubique(pt(x, y + r * 0.45), pt(x + r * 0.45, y), pt(x + r, y));
            }
            k.ligne(x + 13.0, y);
            ui.t.tracer(k, Trait::de(1.9), couleur);
        }
    }
}
