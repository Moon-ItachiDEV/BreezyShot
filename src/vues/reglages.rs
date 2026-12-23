//! Réglages « Volet » : les rubriques à gauche, leurs cartes à droite. Tout s'applique aussitôt.

use super::cadre;
use super::etape;
use super::volet::{Ancre, Issue, Ligne, Volet};
use crate::anim::Ressort;
use crate::app::{Msg, Reglage};
use crate::composants::{Genre, T_CORPS, T_FORT, T_PETIT, T_SOUS_TITRE, T_TITRE};
use crate::couleur::{Pinceau, BLANC};
use crate::geo::{pt, rect, Rect};
use crate::icones::Icone;
use crate::modele::action::Action;
use crate::modele::fichiers;
use crate::modele::reglages::{self as modele, Allure, Coin, FormatImage, DUREES, GARDES, RETARDS};
use crate::modele::temps::{self, Date};
use crate::ui::{id, Curseur, Id, Touche, Ui};

pub const TAILLE: (f32, f32) = (820.0, 580.0);
pub const MINIMUM: (f32, f32) = (760.0, 440.0);
const PANNEAU: f32 = 216.0;
const MARGE: f32 = 30.0;
const RANG: f32 = 54.0;
const HAUT: f32 = 100.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Rubrique {
    Capture,
    Apres,
    Enregistrement,
    Historique,
    Raccourcis,
    General,
}

impl Rubrique {
    pub const TOUTES: [Rubrique; 6] = [
        Rubrique::Capture,
        Rubrique::Apres,
        Rubrique::Enregistrement,
        Rubrique::Historique,
        Rubrique::Raccourcis,
        Rubrique::General,
    ];
    fn nom(self) -> &'static str {
        match self {
            Rubrique::Capture => "Capture",
            Rubrique::Apres => "Après la capture",
            Rubrique::Enregistrement => "Enregistrement",
            Rubrique::Historique => "Historique",
            Rubrique::Raccourcis => "Raccourcis",
            Rubrique::General => "Général",
        }
    }
    fn icone(self) -> Icone {
        match self {
            Rubrique::Capture => Icone::Appareil,
            Rubrique::Apres => Icone::Apres,
            Rubrique::Enregistrement => Icone::Video,
            Rubrique::Historique => Icone::Historique,
            Rubrique::Raccourcis => Icone::Clavier,
            Rubrique::General => Icone::Reglages,
        }
    }
    fn pro(self) -> bool {
        matches!(self, Rubrique::Enregistrement | Rubrique::Historique)
    }
}

/// Une ligne, pour savoir où montrer un refus.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Cle {
    Retard,
    Pointeur,
    Son,
    Icones,
    Copier,
    Enregistrer,
    Nom,
    Dossier,
    Format,
    Editeur,
    Vignette,
    Duree,
    Coin,
    Fluidite,
    FilmSon,
    FilmClics,
    FilmDossier,
    Gardes,
    Vider,
    ImprEcran,
    WinMajS,
    Raccourci(Action),
    Theme,
    Demarrage,
    Licence,
}

/// Ce que montrent les Réglages ; l'app le remplace à chaque changement.
#[derive(Clone)]
pub struct Etat {
    pub r: modele::Reglages,
    pub pro: bool,
    pub dossier: String,
    /// Rien : les films vont avec les images.
    pub film_dossier: Option<String>,
    /// Ce qu'ouvre Impr. écran ; rien : l'Outil Capture de Windows.
    pub impr_ecran: Option<Action>,
    pub demarrage: bool,
    /// Raccourcis que Windows n'a pas donnés.
    pub pris: Vec<Action>,
}

enum Controle {
    Inter(bool, fn(bool) -> Reglage),
    Segments(Vec<&'static str>, usize, fn(usize) -> Reglage),
    Dossier {
        film: bool,
        nom: String,
        defaut: bool,
    },
    Nom,
    Coins(Coin),
    Vider,
    Liste(Option<Action>),
    Touches(Action),
    Licence,
}

struct Rangee {
    cle: Cle,
    nom: &'static str,
    icone: Option<Icone>,
    /// Dépend de la ligne d'avant : se replie avec elle.
    visible: bool,
    controle: Controle,
}

fn rangee(cle: Cle, nom: &'static str, controle: Controle) -> Rangee {
    Rangee {
        cle,
        nom,
        icone: None,
        visible: true,
        controle,
    }
}

enum Ouvert {
    /// Et le champ où écrire.
    Inserer(Id),
    Impr,
    WinMajS,
}

pub struct Reglages {
    pub etat: Etat,
    pub rubrique: Rubrique,
    pub refus: Option<(Cle, String)>,
    /// La ligne dont on tape le nouveau raccourci.
    pub saisie: Option<Action>,
    nom: String,
    licence: String,
    ouvert: Option<(Ouvert, Volet, Rect)>,
    confirme: Option<f64>,
    hauteur: f32,
    veut_licence: bool,
    /// Le Moulinet fait un tour quand le Pro s'active.
    tour: Option<f64>,
}

impl Reglages {
    pub fn new(etat: Etat, rubrique: Rubrique) -> Reglages {
        Reglages {
            nom: etat.r.nom.clone(),
            etat,
            rubrique,
            refus: None,
            saisie: None,
            licence: String::new(),
            ouvert: None,
            confirme: None,
            hauteur: 0.0,
            veut_licence: false,
            tour: None,
        }
    }
    pub fn change(&mut self, e: Etat, temps: f64) {
        if e.pro && !self.etat.pro {
            self.tour = Some(temps);
            self.licence.clear();
        }
        if e.r.nom != self.etat.r.nom {
            self.nom = e.r.nom.clone();
        }
        self.etat = e;
        if !self.etat.pro && self.rubrique.pro() {
            self.rubrique = Rubrique::Capture;
        }
    }
    pub fn montre_licence(&mut self) {
        self.rubrique = Rubrique::General;
        self.veut_licence = true;
    }
    fn va(&mut self, ui: &mut Ui, r: Rubrique) {
        if self.rubrique != r {
            self.rubrique = r;
            self.refus = None;
            self.confirme = None;
            ui.defile_vers(id(("page", r)), 0.0);
        }
    }
    fn finit_saisie(&mut self, ui: &mut Ui) {
        if self.saisie.take().is_some() {
            ui.dire(Msg::Regle(Reglage::Saisie(false)));
        }
    }

    pub fn peindre(&mut self, ui: &mut Ui) {
        let th = ui.th.clone();
        ui.t.remplir(rect(0.0, 0.0, ui.l, ui.h), th.contenu);
        let libre = cadre::titre(ui, "", true);
        self.panneau(ui);
        let _ = libre;

        let x = PANNEAU + MARGE;
        let l = (ui.l - x - MARGE).min(660.0);
        let page = id(("page", self.rubrique));
        let a = if th.anime {
            etape(ui.age(page), 0.0, 0.18)
        } else {
            1.0
        };
        ui.anime |= a < 1.0;
        ui.t.groupe(a, rect(PANNEAU, 0.0, ui.l - PANNEAU, ui.h));
        ui.decale(0.0, 9.0 * (1.0 - a));
        ui.texte(
            rect(x, 46.0, l, 40.0),
            self.rubrique.nom(),
            T_TITRE,
            th.texte,
        );
        let cadre_ = rect(PANNEAU, HAUT, ui.l - PANNEAU, ui.h - HAUT);
        let h = self.hauteur;
        let defil = ui.defile(page, cadre_, h);
        let mut y = HAUT + 2.0;
        for (n, carte) in self.cartes().into_iter().enumerate() {
            y = self.carte(ui, carte, id((page, n)), x, y, l) + 16.0;
        }
        self.hauteur = y + 14.0 - HAUT;
        ui.fin_defile(page, cadre_, h);
        if defil > 0.5 {
            let c = th.contenu;
            let f = (defil / 12.0).min(1.0);
            ui.t.remplir(
                rect(PANNEAU, HAUT, ui.l - PANNEAU - 13.0, 16.0),
                Pinceau::vertical(HAUT, HAUT + 16.0, c.alpha(f), c.alpha(0.0)),
            );
        }
        ui.fin_decale();
        ui.t.fin_groupe();
        self.listes(ui);
        if ui.touche(Touche::Echap) {
            ui.dire(Msg::Ferme);
        }
    }

    // ------------------------------------------------------------ rubriques

    fn panneau(&mut self, ui: &mut Ui) {
        let th = ui.th.clone();
        let r = rect(0.0, 0.0, PANNEAU, ui.h);
        ui.t.remplir(r, Pinceau::vertical(0.0, ui.h, th.fond_haut, th.fond));
        ui.filet_v(PANNEAU - ui.px(), 0.0, ui.h);
        let mut angle = 0.0;
        if let Some(t) = self.tour {
            let p = ((ui.e.temps - t) as f32 / 1.1).clamp(0.0, 1.0);
            angle = crate::anim::elan(p) * std::f32::consts::TAU;
            ui.anime |= p < 1.0 && th.anime;
        }
        ui.t.moulinet(pt(35.0, 39.0), 30.0, angle);
        let l = ui.texte(
            rect(60.0, 24.0, 110.0, 30.0),
            "BreezyShot",
            T_SOUS_TITRE,
            th.texte,
        );
        if self.etat.pro {
            let e = ui.anim_de(id("pro"), 0.0, 1.0, Ressort::BRISE);
            ui.t.pousse(crate::geo::Affine::autour(
                pt(60.0 + l + 24.0, 39.0),
                e,
                0.0,
            ));
            ui.pastille_pro(60.0 + l + 9.0, 39.0);
            ui.t.retire();
        }
        let pro = self.etat.pro;
        let l: Vec<Rubrique> = Rubrique::TOUTES
            .into_iter()
            .filter(|r| pro || !r.pro())
            .collect();
        let place = |i: usize| rect(10.0, 80.0 + i as f32 * 41.0, PANNEAU - 20.0, 38.0);
        let ici = l.iter().position(|r| *r == self.rubrique).unwrap_or(0);
        let p = ui.anim_rect(id("rubrique"), place(ici), Ressort::de(0.30, 0.12));
        ui.t.ombre(p, 9.0, 4.0, 1.0, th.noir_ombre(0.08));
        ui.t.arrondi(p, 9.0, th.leve);
        ui.t.bord(p, 9.0, ui.px(), th.leve_bord);
        // La marque s'étire pendant qu'elle glisse.
        let vite = (place(ici).y - p.y).abs().min(26.0) * 0.5;
        ui.t.arrondi(
            rect(p.x, p.centre().y - 8.0 - vite / 2.0, 3.0, 16.0 + vite),
            1.5,
            th.accent,
        );
        if let Some(d) = ui.zone_groupe(id("rubriques"), place(ici)) {
            let n = (ici as i32 + d).rem_euclid(l.len() as i32) as usize;
            self.finit_saisie(ui);
            self.va(ui, l[n]);
        }
        for (i, rub) in l.into_iter().enumerate() {
            let r = place(i);
            let k = id(("rub", rub));
            let rep = ui.zone(k, r);
            let s = ui.oui(id((k, "s")), rep.survol && i != ici, Ressort::VIF);
            let a = ui.oui(id((k, "a")), i == ici, Ressort::VIF);
            ui.t.arrondi(r, 9.0, th.survol.alpha(s));
            ui.t.icone(
                rub.icone(),
                pt(r.x + 23.0, r.centre().y),
                18.0,
                th.texte2.vers(th.accent_texte, a),
            );
            ui.texte(
                rect(r.x + 42.0, r.y, r.l - 50.0, r.h),
                rub.nom(),
                if i == ici { T_FORT } else { T_CORPS },
                th.texte2.vers(th.texte, a.max(s)),
            );
            if rep.debut {
                self.finit_saisie(ui);
                self.va(ui, rub);
            }
        }
        ui.texte(
            rect(24.0, ui.h - 38.0, 120.0, 20.0),
            env!("CARGO_PKG_VERSION"),
            T_PETIT,
            th.texte3,
        );
    }

    fn cartes(&self) -> Vec<Vec<Rangee>> {
        let r = &self.etat.r;
        let rang = |l: &[u32], v: u32| l.iter().position(|x| *x == v).unwrap_or(usize::MAX);
        match self.rubrique {
            Rubrique::Capture => vec![vec![
                rangee(
                    Cle::Retard,
                    "Retardateur",
                    Controle::Segments(
                        vec!["Aucun", "3 s", "5 s", "10 s"],
                        rang(&RETARDS, r.retard),
                        |i| Reglage::Retard(RETARDS[i]),
                    ),
                ),
                rangee(
                    Cle::Pointeur,
                    "Inclure le pointeur",
                    Controle::Inter(r.pointeur, Reglage::Pointeur),
                ),
                rangee(
                    Cle::Son,
                    "Son de la capture",
                    Controle::Inter(r.son, Reglage::Son),
                ),
                rangee(
                    Cle::Icones,
                    "Masquer les icônes du bureau",
                    Controle::Inter(r.masquer_icones, Reglage::Icones),
                ),
            ]],
            Rubrique::Apres => vec![
                vec![
                    rangee(
                        Cle::Copier,
                        "Copier automatiquement",
                        Controle::Inter(r.copier, Reglage::Copier),
                    ),
                    rangee(
                        Cle::Enregistrer,
                        "Enregistrer automatiquement",
                        Controle::Inter(r.enregistrer, Reglage::Enregistrer),
                    ),
                    Rangee {
                        visible: r.enregistrer,
                        ..rangee(Cle::Nom, "Nom des fichiers", Controle::Nom)
                    },
                    rangee(
                        Cle::Dossier,
                        "Dossier",
                        Controle::Dossier {
                            film: false,
                            nom: self.etat.dossier.clone(),
                            defaut: true,
                        },
                    ),
                    rangee(
                        Cle::Format,
                        "Format",
                        Controle::Segments(
                            FormatImage::TOUS.iter().map(|f| f.nom()).collect(),
                            FormatImage::TOUS
                                .iter()
                                .position(|f| *f == r.format)
                                .unwrap_or(0),
                            |i| Reglage::Format(FormatImage::TOUS[i]),
                        ),
                    ),
                ],
                vec![
                    rangee(
                        Cle::Editeur,
                        "Ouvrir dans l'éditeur",
                        Controle::Inter(r.editeur, Reglage::Editeur),
                    ),
                    rangee(
                        Cle::Vignette,
                        "Vignette",
                        Controle::Inter(r.vignette, Reglage::Vignette),
                    ),
                    Rangee {
                        visible: r.vignette,
                        ..rangee(
                            Cle::Duree,
                            "Durée",
                            Controle::Segments(
                                vec!["3 s", "6 s", "10 s", "20 s", "Toujours"],
                                rang(&DUREES, r.vignette_duree),
                                |i| Reglage::Duree(DUREES[i]),
                            ),
                        )
                    },
                    Rangee {
                        visible: r.vignette,
                        ..rangee(Cle::Coin, "Coin", Controle::Coins(r.coin))
                    },
                ],
            ],
            Rubrique::Enregistrement => vec![vec![
                rangee(
                    Cle::Fluidite,
                    "Fluidité",
                    Controle::Segments(vec!["30 i/s", "60 i/s"], r.film_60 as usize, |i| {
                        Reglage::Film60(i == 1)
                    }),
                ),
                rangee(
                    Cle::FilmSon,
                    "Son de l'ordinateur",
                    Controle::Inter(r.film_son, Reglage::FilmSon),
                ),
                rangee(
                    Cle::FilmClics,
                    "Clics visibles",
                    Controle::Inter(r.film_clics, Reglage::FilmClics),
                ),
                rangee(
                    Cle::FilmDossier,
                    "Dossier des films",
                    Controle::Dossier {
                        film: true,
                        nom: self
                            .etat
                            .film_dossier
                            .clone()
                            .unwrap_or("Comme les images".into()),
                        defaut: self.etat.film_dossier.is_none(),
                    },
                ),
            ]],
            Rubrique::Historique => vec![vec![
                rangee(
                    Cle::Gardes,
                    "Captures gardées",
                    Controle::Segments(
                        vec!["Aucune", "25", "50", "100", "200"],
                        rang(&GARDES, r.gardes),
                        |i| Reglage::Gardes(GARDES[i]),
                    ),
                ),
                rangee(Cle::Vider, "Vider l'historique", Controle::Vider),
            ]],
            Rubrique::Raccourcis => vec![
                vec![
                    rangee(
                        Cle::ImprEcran,
                        "Touche Impr. écran",
                        Controle::Liste(self.etat.impr_ecran),
                    ),
                    rangee(
                        Cle::WinMajS,
                        "Raccourci Win + Maj + S",
                        Controle::Liste(r.win_maj_s),
                    ),
                ],
                Action::AVEC_RACCOURCI
                    .into_iter()
                    .filter(|a| self.etat.pro || !a.pro())
                    .map(|a| Rangee {
                        icone: Some(a.icone()),
                        ..rangee(Cle::Raccourci(a), a.nom(), Controle::Touches(a))
                    })
                    .collect(),
            ],
            Rubrique::General => vec![
                vec![
                    rangee(
                        Cle::Theme,
                        "Thème",
                        Controle::Segments(
                            vec!["Système", "Clair", "Sombre"],
                            r.allure as usize,
                            |i| {
                                Reglage::Allure([Allure::Systeme, Allure::Clair, Allure::Sombre][i])
                            },
                        ),
                    ),
                    rangee(
                        Cle::Demarrage,
                        "Lancer au démarrage",
                        Controle::Inter(self.etat.demarrage, Reglage::Demarrage),
                    ),
                ],
                vec![rangee(Cle::Licence, "Licence", Controle::Licence)],
            ],
        }
    }

    /// Une carte et ses lignes ; rend le bas de la carte.
    fn carte(&mut self, ui: &mut Ui, lignes: Vec<Rangee>, cle: Id, x: f32, y: f32, l: f32) -> f32 {
        let mut hauteurs = Vec::with_capacity(lignes.len());
        for r in &lignes {
            let k = id((cle, r.cle));
            let vue = ui
                .oui(id((k, "vue")), r.visible, Ressort::de(0.28, 0.0))
                .clamp(0.0, 1.0);
            let plein = if matches!(r.controle, Controle::Nom) {
                78.0
            } else {
                RANG
            };
            hauteurs.push((plein, plein * vue, vue));
        }
        let h: f32 = hauteurs.iter().map(|h| h.1).sum();
        let c = rect(x, y, l, h);
        ui.carte(c, 12.0);
        ui.coupe(c, 12.0);
        let mut yy = y;
        for (n, (r, (plein, h, vue))) in lignes.into_iter().zip(hauteurs).enumerate() {
            if h < 0.5 {
                continue;
            }
            ui.coupe(rect(x, yy, l, h), 0.0);
            ui.t.groupe(vue, rect(x, yy, l, h));
            if n > 0 {
                ui.filet(x + 18.0, yy, l - 36.0);
            }
            if vue < 0.9 {
                ui.inerte_debut();
            }
            self.rang(ui, &r, id((cle, r.cle)), rect(x, yy + h - plein, l, plein));
            if vue < 0.9 {
                ui.inerte_fin();
            }
            ui.t.fin_groupe();
            ui.fin_coupe();
            yy += h;
        }
        ui.fin_coupe();
        y + h
    }

    fn rang(&mut self, ui: &mut Ui, r: &Rangee, k: Id, b: Rect) {
        let th = ui.th.clone();
        let refus = self
            .refus
            .as_ref()
            .filter(|x| x.0 == r.cle)
            .map(|x| x.1.clone());
        let pris = match r.controle {
            Controle::Touches(a) if self.etat.pris.contains(&a) => {
                Some("Pris par une autre application".to_string())
            }
            _ => None,
        };
        let refus = refus.or(pris);
        let mut x = b.x + 18.0;
        if let Some(i) = r.icone {
            ui.t.icone(i, pt(x + 9.0, b.centre().y), 18.0, th.texte2);
            x += 32.0;
        }
        let droite = b.droite() - 18.0;
        let monte = ui.oui(id((k, "refus")), refus.is_some(), Ressort::SOUPLE);
        let haut = b.y + (RANG - 20.0) / 2.0 - 9.0 * monte;
        let large = (b.l * 0.52).min(330.0);
        ui.texte(rect(x, haut, large, 20.0), r.nom, T_CORPS, th.texte);
        if let Some(t) = &refus {
            ui.texte(
                rect(x, haut + 19.0, large, 18.0),
                t,
                T_PETIT,
                th.danger.alpha(monte.clamp(0.0, 1.0)),
            );
        }
        let cy = b.y + RANG / 2.0;
        match &r.controle {
            Controle::Inter(v, f) => {
                if ui.interrupteur(k, droite, cy, *v) {
                    self.refus = None;
                    ui.dire(Msg::Regle(f(!v)));
                }
            }
            Controle::Segments(noms, n, f) => {
                let l: f32 = noms
                    .iter()
                    .map(|t| ui.largeur(t, T_FORT) + 24.0)
                    .sum::<f32>()
                    + 6.0;
                if let Some(i) = ui.segments(k, rect(droite - l, cy - 16.0, l, 32.0), noms, *n) {
                    self.refus = None;
                    ui.dire(Msg::Regle(f(i)));
                }
            }
            Controle::Dossier { film, nom, defaut } => {
                let l = ui.largeur_bouton("Parcourir…", false);
                let q = rect(droite - l, cy - 16.0, l, 32.0);
                let film = *film;
                if ui.bouton(k, q, "Parcourir…", None, Genre::Leve).clic {
                    self.refus = None;
                    ui.dire(Msg::Regle(if film {
                        Reglage::FilmDossier
                    } else {
                        Reglage::Dossier
                    }));
                }
                let mut d = q.x - 14.0;
                if !defaut {
                    let q = rect(d - 30.0 + 6.0, cy - 15.0, 30.0, 30.0);
                    d = q.x - 8.0;
                    let i = id((k, "defaut"));
                    let rep = ui.bouton_icone_si(i, q, Icone::Annuler, 16.0, Genre::Discret, true);
                    if rep.clic {
                        ui.dire(Msg::Regle(Reglage::FilmDossierDefaut));
                    }
                    ui.bulle(i, rep.survol, q, "Comme les images", true);
                }
                let g = b.x + 18.0 + ui.largeur(r.nom, T_CORPS) + 18.0;
                ui.texte(
                    rect(g, b.y, (d - g).max(10.0), RANG),
                    nom,
                    T_CORPS.droite(),
                    th.texte2,
                );
            }
            Controle::Nom => {
                let l = (droite - x - ui.largeur(r.nom, T_CORPS) - 22.0).clamp(120.0, 300.0);
                let q = rect(droite - l, b.y + 12.0, l, 32.0);
                let champ = rect(q.x, q.y, q.l - 38.0, q.h);
                let mut v = std::mem::take(&mut self.nom);
                let (change, _) = ui.champ(k, champ, &mut v, "", false);
                self.nom = v;
                if change {
                    self.refus = None;
                    ui.dire(Msg::Regle(Reglage::Nom(self.nom.clone())));
                }
                let plus = rect(q.droite() - 32.0, q.y, 32.0, 32.0);
                let i = id((k, "inserer"));
                let rep = ui.bouton_icone_si(i, plus, Icone::Plus, 16.0, Genre::Discret, true);
                if rep.clic {
                    let o = Ouvert::Inserer(k);
                    self.ouvert = Some((o, Volet::default(), ui.en_fenetre(plus)));
                }
                ui.bulle(i, rep.survol, plus, "Insérer", true);
                let apercu = format!(
                    "{}.{}",
                    fichiers::nom(&self.nom, &Date::ici(temps::maintenant())),
                    self.etat.r.format.extension()
                );
                ui.texte(
                    rect(q.x + 11.0, q.bas() + 5.0, q.l - 12.0, 18.0),
                    &apercu,
                    T_PETIT,
                    th.texte3,
                );
            }
            Controle::Coins(c) => {
                if let Some(n) = coins(ui, k, rect(droite - 62.0, cy - 19.0, 62.0, 38.0), *c) {
                    ui.dire(Msg::Regle(Reglage::Coin(n)));
                }
            }
            Controle::Vider => {
                let t = ui.e.temps;
                if self.confirme.is_some_and(|c| t - c > 4.0) {
                    self.confirme = None;
                }
                let sur = self.confirme.is_some();
                if let Some(c) = self.confirme {
                    ui.reveille_dans((4.05 - (t - c)) as f32);
                }
                let l = ui.largeur_bouton("Confirmer", false);
                let q = rect(droite - l, cy - 16.0, l, 32.0);
                if ui
                    .bouton(
                        k,
                        q,
                        if sur { "Confirmer" } else { "Vider" },
                        None,
                        if sur { Genre::Danger } else { Genre::Leve },
                    )
                    .clic
                {
                    if sur {
                        self.confirme = None;
                        ui.dire(Msg::Regle(Reglage::Vider));
                    } else {
                        self.confirme = Some(t);
                    }
                }
            }
            Controle::Liste(a) => {
                let nom = a.map(|a| a.nom()).unwrap_or("Outil Capture de Windows");
                let l = ui.largeur(nom, T_CORPS) + 50.0;
                let q = rect(droite - l, cy - 16.0, l, 32.0);
                let rep = ui.bouton_si(k, q, "", None, Genre::Leve, true);
                ui.texte(rect(q.x + 14.0, q.y, l - 40.0, q.h), nom, T_CORPS, th.texte);
                ui.t.icone(
                    Icone::ChevronBas,
                    pt(q.droite() - 17.0, cy + 0.5),
                    14.0,
                    th.texte2,
                );
                if rep.clic {
                    let o = if r.cle == Cle::ImprEcran {
                        Ouvert::Impr
                    } else {
                        Ouvert::WinMajS
                    };
                    self.ouvert = Some((o, Volet::default(), ui.en_fenetre(q)));
                }
            }
            Controle::Touches(a) => self.touches(ui, *a, k, droite, cy),
            Controle::Licence => self.licence(ui, k, x + ui.largeur(r.nom, T_CORPS), droite, cy),
        }
    }

    // ------------------------------------------------------------ raccourcis

    fn touches(&mut self, ui: &mut Ui, a: Action, k: Id, droite: f32, cy: f32) {
        let th = ui.th.clone();
        let saisie = self.saisie == Some(a);
        let voulu = self.etat.r.voulus(a).into_iter().next();
        let morceaux: Vec<String> = if saisie {
            let m = ui.e.mods;
            [
                (m.win, "Win"),
                (m.ctrl, "Ctrl"),
                (m.alt, "Alt"),
                (m.maj, "Maj"),
            ]
            .into_iter()
            .filter(|x| x.0)
            .map(|x| x.1.into())
            .collect()
        } else {
            voulu.map(|c| c.touches()).unwrap_or_default()
        };
        let texte = if saisie && morceaux.is_empty() {
            Some("Tapez le raccourci")
        } else if morceaux.is_empty() {
            Some("Aucun")
        } else {
            None
        };
        let l: f32 = match texte {
            Some(t) => ui.largeur(t, T_CORPS) + 24.0,
            None => {
                morceaux
                    .iter()
                    .map(|t| {
                        (ui.largeur(t, crate::composants::T_PETIT_FORT) + 13.0).max(24.0) + 5.0
                    })
                    .sum::<f32>()
                    + 11.0
            }
        };
        let l = ui.anim(id((k, "l")), l, Ressort::de(0.22, 0.0)).max(40.0);
        let q = rect(droite - l + 8.0, cy - 18.0, l, 36.0);
        let rep = ui.zone_clavier(k, q, Curseur::Fleche);
        let s = ui.oui(id((k, "s")), rep.survol, Ressort::VIF);
        let e = ui.oui(id((k, "e")), saisie, Ressort::VIF);
        ui.anneau(&rep, q, 10.0);
        ui.t.arrondi(q, 10.0, th.survol.alpha(s * (1.0 - e)));
        if e > 0.01 {
            let souffle = if th.anime {
                0.75 + 0.25 * (ui.e.temps as f32 * 4.0).sin()
            } else {
                1.0
            };
            ui.t.arrondi(q, 10.0, th.accent.alpha(0.10 * e));
            ui.t.bord(q, 10.0, 1.6, th.accent.alpha(e * souffle));
            ui.anime |= th.anime;
        }
        match texte {
            Some(t) => {
                ui.texte(
                    q,
                    t,
                    T_CORPS.centre(),
                    if saisie { th.accent_texte } else { th.texte3 },
                );
            }
            None => {
                let mut x = q.x + 8.0;
                for t in &morceaux {
                    x += ui.touche_clavier(x, cy, t) + 5.0;
                }
            }
        }
        if rep.clic && !saisie {
            self.refus = None;
            self.saisie = Some(a);
            ui.dire(Msg::Regle(Reglage::Saisie(true)));
        } else if saisie && (ui.e.appui && !rep.debut || rep.clic || !ui.e.actif) {
            self.finit_saisie(ui);
        }
        let defaut = crate::modele::raccourci::Combi::lire(modele::raccourci_defaut(a));
        if voulu != defaut && !saisie {
            let q = rect(q.x - 34.0, cy - 15.0, 30.0, 30.0);
            let i = id((k, "retablir"));
            let rep = ui.bouton_icone_si(i, q, Icone::Annuler, 16.0, Genre::Discret, true);
            if rep.clic {
                self.refus = None;
                ui.dire(Msg::Regle(Reglage::Retablir(a)));
            }
            ui.bulle(i, rep.survol, q, "Rétablir", true);
        }
    }

    // ------------------------------------------------------------ licence

    fn licence(&mut self, ui: &mut Ui, k: Id, gauche: f32, droite: f32, cy: f32) {
        let th = ui.th.clone();
        if self.etat.pro {
            self.veut_licence = false;
            let l = ui.largeur_bouton("Retirer", false);
            let q = rect(droite - l, cy - 16.0, l, 32.0);
            if ui
                .bouton(id((k, "retirer")), q, "Retirer", None, Genre::Leve)
                .clic
            {
                ui.dire(Msg::Regle(Reglage::Retirer));
            }
            let l = ui.largeur("Pro activé", T_FORT);
            let x = q.x - 16.0 - l;
            ui.texte(
                rect(x, cy - 12.0, l + 2.0, 24.0),
                "Pro activé",
                T_FORT,
                th.succes,
            );
            ui.t.icone(Icone::Coche, pt(x - 13.0, cy), 17.0, th.succes);
            return;
        }
        let l = ui.largeur_bouton("Activer", false);
        let q = rect(droite - l, cy - 16.0, l, 32.0);
        let l = (q.x - gauche - 32.0).clamp(100.0, 260.0);
        let champ = rect(q.x - 10.0 - l, q.y, l, 32.0);
        let i = id((k, "champ"));
        if std::mem::take(&mut self.veut_licence) {
            ui.m.focus = Some(i);
        }
        let mut v = std::mem::take(&mut self.licence);
        let (change, valide) = ui.champ(i, champ, &mut v, "Coller la licence", true);
        self.licence = v;
        if change {
            self.refus = None;
        }
        let pret = !self.licence.trim().is_empty();
        let g = if pret { Genre::Principal } else { Genre::Leve };
        if (ui
            .bouton_si(id((k, "activer")), q, "Activer", None, g, pret)
            .clic
            || valide)
            && pret
        {
            ui.dire(Msg::Regle(Reglage::Activer(
                self.licence.trim().to_string(),
            )));
        }
    }

    // ------------------------------------------------------------ listes

    fn listes(&mut self, ui: &mut Ui) {
        let Some((quoi, mut v, r)) = self.ouvert.take() else {
            return;
        };
        let cle = id("liste des réglages");
        match quoi {
            Ouvert::Inserer(champ) => {
                let l = [
                    Ligne {
                        texte: "Date".into(),
                        ..Ligne::default()
                    },
                    Ligne {
                        texte: "Heure".into(),
                        ..Ligne::default()
                    },
                ];
                match v.peindre(ui, cle, Ancre::Droite(r), &l) {
                    Some(Issue::Choisi(n)) => {
                        // Là où est le curseur, à la place de ce qui est choisi.
                        let mot = ["{date}", "{heure}"][n];
                        let e = ui.m.champs.entry(champ).or_default();
                        let (a, b) = (e.curseur.min(e.ancre), e.curseur.max(e.ancre));
                        if self.nom.get(a..b).is_some() {
                            self.nom.replace_range(a..b, mot);
                            e.curseur = a + mot.len();
                            e.ancre = e.curseur;
                        }
                        self.refus = None;
                        ui.dire(Msg::Regle(Reglage::Nom(self.nom.clone())));
                    }
                    Some(Issue::Ferme) => {}
                    None => self.ouvert = Some((quoi, v, r)),
                }
            }
            _ => {
                let actuel = if matches!(quoi, Ouvert::Impr) {
                    self.etat.impr_ecran
                } else {
                    self.etat.r.win_maj_s
                };
                let pro = self.etat.pro;
                let choix: Vec<Option<Action>> = [None, Some(Action::Barre)]
                    .into_iter()
                    .chain(
                        Action::AVEC_RACCOURCI
                            .into_iter()
                            .filter(|a| pro || !a.pro())
                            .map(Some),
                    )
                    .collect();
                let l: Vec<Ligne> = choix
                    .iter()
                    .map(|a| Ligne {
                        icone: Some(a.map(|a| a.icone()).unwrap_or(Icone::Systeme)),
                        texte: a
                            .map(|a| a.nom())
                            .unwrap_or("Outil Capture de Windows")
                            .into(),
                        coche: *a == actuel,
                        filet: *a == Some(Action::Barre),
                        ..Ligne::default()
                    })
                    .collect();
                match v.peindre(ui, cle, Ancre::Droite(r), &l) {
                    Some(Issue::Choisi(n)) => {
                        self.refus = None;
                        let impr = matches!(quoi, Ouvert::Impr);
                        ui.dire(Msg::Regle(if impr {
                            Reglage::ImprEcran(choix[n])
                        } else {
                            Reglage::WinMajS(choix[n])
                        }));
                    }
                    Some(Issue::Ferme) => {}
                    None => self.ouvert = Some((quoi, v, r)),
                }
            }
        }
    }
}

/// Un petit écran dont on choisit le coin.
fn coins(ui: &mut Ui, k: Id, r: Rect, actuel: Coin) -> Option<Coin> {
    let th = ui.th.clone();
    let tous = [
        Coin::HautGauche,
        Coin::HautDroite,
        Coin::BasGauche,
        Coin::BasDroite,
    ];
    let place = |c: Coin| crate::app::types::au_coin(r, c, 21.0, 13.0, 5.0);
    ui.t.arrondi(
        r,
        8.0,
        Pinceau::Lineaire {
            de: r.origine(),
            a: pt(r.droite(), r.bas()),
            arrets: vec![(0.0, th.accent.alpha(0.20)), (1.0, th.accent.alpha(0.08))],
        },
    );
    ui.t.bord(r, 8.0, 1.5, th.texte.alpha(0.24));
    let mut rendu = None;
    if let Some(d) = ui.zone_groupe(k, r) {
        let i = tous.iter().position(|c| *c == actuel).unwrap_or(0) as i32;
        rendu = Some(tous[(i + d).rem_euclid(4) as usize]);
    }
    for (i, c) in tous.into_iter().enumerate() {
        let q = rect(
            r.x + (i % 2) as f32 * r.l / 2.0,
            r.y + (i / 2) as f32 * r.h / 2.0,
            r.l / 2.0,
            r.h / 2.0,
        );
        let rep = ui.zone(id((k, i)), q);
        let s = ui.oui(id((k, i, "s")), rep.survol && c != actuel, Ressort::VIF);
        ui.t.arrondi(place(c), 3.5, th.texte.alpha(0.10 + 0.14 * s));
        if rep.debut && c != actuel {
            rendu = Some(c);
        }
    }
    let p = ui.anim_rect(id((k, "coin")), place(actuel), Ressort::SOUPLE);
    ui.t.ombre(p, 3.5, 4.0, 1.0, th.noir_ombre(0.2));
    ui.t.arrondi(p, 3.5, th.accent);
    ui.t.bord(p, 3.5, ui.px(), BLANC.alpha(0.35));
    rendu
}
