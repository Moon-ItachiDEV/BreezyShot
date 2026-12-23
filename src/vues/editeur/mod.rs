//! Éditeur « Étages » : la capture au centre, les sorties en haut et, en bas, un socle de
//! verre qui porte les outils et, juste au-dessus d'eux, leurs réglages.

mod barres;
mod lecture;

use super::cadre;
use super::volet::{Issue, Ligne, Volet};
use crate::app::{Msg, Sortie};
use crate::composants::Fond as Verre;
use crate::couleur::{hex, Couleur, BLANC};
use crate::dessin::{Cmd, Encre, Forme, Trait};
use crate::editeur::document::{Fond, *};
use crate::editeur::rendu::{self, Rendus};
use crate::geo::{pt, rect, Affine, Pt, Rect};
use crate::icones::Icone;
use crate::pixels::Image;
use crate::ui::{id, Curseur, EtatChamp, Mods, Touche, Ui};
use barres::Nuancier;
pub use lecture::Lecture;
use std::collections::{BTreeSet, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;

/// Ce que la fenêtre ajoute à l'image, et sa taille minimale.
pub const AUTOUR: (f32, f32) = (72.0, 217.0);
pub const MINIMUM: (f32, f32) = (660.0, 440.0);
/// Place gardée en bas pour le socle.
const SOCLE: f32 = 132.0;
const RAYONS_GOMME: [f32; 3] = [7.0, 13.0, 23.0];
const ARRONDI: f32 = 6.0;
const ZOOM_MAX: f32 = 16.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Outil {
    Fleche,
    Formes,
    Texte,
    Numero,
    Stylo,
    Surligneur,
    Flou,
    Projecteur,
    Gomme,
    Fond,
}
use Outil::*;

impl Outil {
    pub const GROUPES: [&'static [Outil]; 4] = [
        &[Fleche, Formes, Outil::Texte, Numero],
        &[Stylo, Surligneur],
        &[Flou, Projecteur],
        &[Gomme, Outil::Fond],
    ];
    fn icone(self) -> Icone {
        match self {
            Fleche => Icone::Fleche,
            Formes => Icone::Formes,
            Outil::Texte => Icone::Lettre,
            Numero => Icone::Numero,
            Stylo => Icone::Stylo,
            Surligneur => Icone::Surligneur,
            Flou => Icone::Flou,
            Projecteur => Icone::Projecteur,
            Gomme => Icone::Gomme,
            Outil::Fond => Icone::Fond,
        }
    }
    fn nom(self) -> &'static str {
        match self {
            Fleche => "Flèche",
            Formes => "Formes",
            Outil::Texte => "Texte",
            Numero => "Numéro",
            Stylo => "Stylo",
            Surligneur => "Surligneur",
            Flou => "Flou",
            Projecteur => "Projecteur",
            Gomme => "Gomme",
            Outil::Fond => "Fond",
        }
    }
    /// Il dessine ou efface partout, même sur une annotation.
    fn main_levee(self) -> bool {
        matches!(self, Stylo | Surligneur | Gomme)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sorte {
    Rectangle,
    Ellipse,
    Ligne,
}

/// L'outil en main et ses réglages ; ils servent aussi à la capture suivante.
#[derive(Clone, Debug)]
pub struct Reglages {
    pub outil: Outil,
    sorte: Sorte,
    couleur: Couleur,
    /// Le surligneur a la sienne.
    encre: Couleur,
    tailles: [u8; 10],
    opacites: [f32; 10],
    double: bool,
    plein: bool,
    gras: bool,
    style: StyleTexte,
    cache: Cache,
    ovale: bool,
    fond: Fond,
}

impl Default for Reglages {
    fn default() -> Reglages {
        Reglages {
            outil: Fleche,
            sorte: Sorte::Rectangle,
            couleur: hex(COULEURS[0].0),
            encre: hex(COULEURS[1].0),
            tailles: [1; 10],
            opacites: [1.0; 10],
            double: false,
            plein: false,
            gras: true,
            style: StyleTexte::Simple,
            cache: Cache::Pixels,
            ovale: false,
            fond: Fond::default(),
        }
    }
}

/// Un réglage choisi : il va à l'objet choisi, et à l'outil pour les suivants.
#[derive(Clone, Copy, Debug)]
enum Choix {
    Sorte(Sorte),
    Cache(Cache),
    Ovale(bool),
    Style(StyleTexte),
    Taille(u8),
    Couleur(Couleur),
    Opacite(f32),
    Double(bool),
    Plein(bool),
    Gras(bool),
    Fond(Option<Fond>),
}

enum Geste {
    Rien,
    /// Un tracé qui n'est pas encore né : la souris a trop peu bougé.
    Appui {
        de: Pt,
    },
    /// Forme tirée d'un coin à l'autre.
    Trace {
        objet: u32,
        de: Pt,
    },
    /// À main levée. `droit` : redressé ou tenu droit ; `bouge` : dernier mouvement.
    Libre {
        objet: u32,
        points: Vec<Pt>,
        droit: bool,
        bouge: f64,
    },
    Deplace {
        avant: Vec<Arc<Objet>>,
        de: Pt,
        bouge: bool,
        deja: bool,
    },
    Tire {
        avant: Arc<Objet>,
        poignee: Poignee,
        ecart: Pt,
    },
    Gomme {
        touches: BTreeSet<u32>,
        de: Pt,
        dernier: Pt,
        bouge: bool,
    },
    Recadre {
        avant: Rect,
        de: Pt,
        bord: (i8, i8),
    },
    /// L'image suit la main.
    Panne {
        centre: Pt,
        de: Pt,
    },
    /// Sélection dans le texte en cours de frappe.
    Lettres,
    /// Cet appui a déjà servi.
    Avale,
}

/// Ce qui se trouve sous la souris.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Vise {
    Vide,
    Objet(u32),
    Poignee(Poignee),
    Bord((i8, i8)),
}

struct EnTexte {
    id: u32,
    champ: EtatChamp,
}

/// Où l'on regarde : agrandissement et centre, qui rejoignent leur but en douceur.
#[derive(Default)]
struct Vision {
    z: f32,
    c: Pt,
    /// Choisi à la molette ; sinon l'image tient dans la fenêtre.
    zoom: Option<f32>,
    centre: Pt,
    /// Point de la fenêtre et point de l'image qui restent l'un sous l'autre.
    ancre: Option<(Pt, Pt)>,
    posee: bool,
    change: f64,
}

#[derive(Default)]
enum Ouvert {
    #[default]
    Rien,
    Enregistrer(Volet),
    Fermer(Volet),
    Objet(Volet, Pt),
    Couleur(Nuancier),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Bouton {
    Copier,
    Enregistrer,
    Epingler,
    Glisser,
    Texte,
}

pub struct Editeur {
    pub h: Historique,
    pub base: Image,
    pub ms: i64,
    pub main: Reglages,
    pub pro: bool,
    rendus: Rendus,
    /// Les annotations choisies ; la dernière donne ses réglages au socle.
    choisis: Vec<u32>,
    geste: Geste,
    vision: Vision,
    texte: Option<EnTexte>,
    ouvert: Ouvert,
    /// Le document tel qu'il est sorti la dernière fois, et celui qui est en train de sortir.
    sorti: Document,
    part: Option<(Sortie, Document)>,
    /// Les sorties demandées pendant qu'une autre se faisait.
    suite: VecDeque<Sortie>,
    /// Se fermer dès que tout est sorti.
    pub ferme_apres: bool,
    /// Le `.breezy` ouvert ou enregistré.
    pub fichier: Option<PathBuf>,
    /// L'outil à reprendre en quittant le fond.
    avant_fond: Outil,
    /// Ce qui s'exporte, puis ce qui vient d'aboutir.
    occupe: Option<Bouton>,
    dit: Option<(Bouton, f64)>,
    pub lecture: Lecture,
    /// L'image rendue, prête à peindre : l'app la prend avec le message de sortie.
    pub rendue: Option<(Vec<Cmd>, u32, u32)>,
    pub texte_copie: String,
    pousse: Option<f64>,
    /// Pioche une couleur dans l'image.
    pioche: bool,
    ancre_couleur: Rect,
    ancre_menu: Rect,
}

impl Editeur {
    pub fn new(
        base: Image,
        doc: Option<Document>,
        ms: i64,
        mut main: Reglages,
        pro: bool,
    ) -> Editeur {
        let doc = doc.unwrap_or_else(|| Document::new(base.l, base.h));
        // Le fond est un réglage de la capture d'avant : on repart avec un outil.
        if main.outil == Outil::Fond {
            main.outil = Fleche;
        }
        Editeur {
            sorti: doc.clone(),
            part: None,
            suite: VecDeque::new(),
            ferme_apres: false,
            fichier: None,
            avant_fond: Fleche,
            h: Historique::new(doc),
            base,
            ms,
            main,
            pro,
            rendus: Rendus::default(),
            choisis: Vec::new(),
            geste: Geste::Rien,
            vision: Vision::default(),
            texte: None,
            ouvert: Ouvert::Rien,
            occupe: None,
            dit: None,
            lecture: Lecture::default(),
            rendue: None,
            texte_copie: String::new(),
            pousse: None,
            pioche: false,
            ancre_couleur: Rect::default(),
            ancre_menu: Rect::default(),
        }
    }

    /// Quelque chose serait perdu en fermant.
    pub fn a_perdre(&self) -> bool {
        !self.h.doc.pareil(&self.sorti)
    }
    pub fn demande_fermer(&mut self) -> bool {
        self.finit_texte();
        if !self.a_perdre() {
            return true;
        }
        self.ouvert = Ouvert::Fermer(Volet::default());
        false
    }
    pub fn demande_ouverte(&self) -> bool {
        matches!(self.ouvert, Ouvert::Fermer(_))
    }
    /// Une sortie se fait, ou attend son tour.
    pub fn occupe(&self) -> bool {
        self.occupe.is_some() || !self.suite.is_empty()
    }
    /// Une sortie a abouti, ou non.
    pub fn sortie_faite(&mut self, b: Bouton, ok: bool, temps: f64) {
        if self.occupe == Some(b) {
            self.occupe = None;
        }
        let part = self.part.take();
        if ok {
            self.dit = Some((b, temps));
        }
        // Une épingle disparaît avec l'app : l'image n'est encore gardée nulle part.
        if let (true, Some((_, d))) = (ok && b != Bouton::Epingler, part) {
            self.sorti = d;
        }
    }
    #[cfg(test)]
    pub fn sort(&mut self, s: Sortie) {
        self.suite.push_back(s);
    }
    pub fn oublie_lecture(&mut self) {
        self.suite.retain(|s| *s != Sortie::Texte);
    }
    /// Plus rien à attendre : la réponse ne viendra pas.
    pub fn libere(&mut self) {
        (self.occupe, self.part) = (None, None);
        self.suite.clear();
        if self.lecture.lit() {
            self.lecture = Lecture::default();
        }
    }

    // ------------------------------------------------------------ passe

    pub fn peindre(&mut self, ui: &mut Ui) {
        rendu::mesure_tout(&mut self.h.doc, ui.f);
        let th = ui.th.clone();
        ui.t.remplir(rect(0.0, 0.0, ui.l, ui.h), th.scene);
        self.clavier(ui);
        let vue = rect(0.0, cadre::HAUTEUR, ui.l, ui.h - cadre::HAUTEUR);
        let utile = rect(vue.x, vue.y, vue.l, (vue.h - SOCLE).max(60.0));
        self.scene(ui, vue, utile);
        if self.lecture.active() {
            self.barre_lecture(ui);
        } else {
            self.socle(ui);
        }
        self.haut(ui);
        self.volets(ui);
        // Un réglage tenu à la souris ne fait qu'un pas d'annulation.
        if matches!(self.geste, Geste::Rien)
            && self.texte.is_none()
            && self.pousse.is_none()
            && !ui.e.bouton
        {
            self.h.finit();
        }
        // Une demande par passe : la suivante effacerait l'image de celle-ci.
        if self.occupe.is_none() && !ui.msgs.iter().any(|m| matches!(m, Msg::Editeur(_))) {
            if let Some(s) = self.suite.pop_front() {
                self.demande(ui, s);
            }
        }
    }

    fn demande(&mut self, ui: &mut Ui, s: Sortie) {
        let b = match s {
            Sortie::CopierTexte | Sortie::Fermer => return ui.dire(Msg::Editeur(s)),
            Sortie::Copier { .. } => Some(Bouton::Copier),
            Sortie::Enregistrer | Sortie::EnregistrerSous | Sortie::Breezy => {
                Some(Bouton::Enregistrer)
            }
            Sortie::Epingler => Some(Bouton::Epingler),
            Sortie::Glisser => Some(Bouton::Glisser),
            Sortie::Texte => None,
        };
        self.finit_texte();
        // Une sortie à la fois, chacune à son tour ; deux fois la même ne compte qu'une fois.
        if self.occupe.is_some() {
            let deja = match (self.suite.back(), &self.part) {
                (Some(x), _) => *x == s,
                (None, Some((x, d))) => *x == s && d.pareil(&self.h.doc),
                _ => false,
            };
            if !deja && s != Sortie::Glisser {
                self.suite.push_back(s);
            }
            return;
        }
        rendu::mesure_tout(&mut self.h.doc, ui.f);
        self.rendue = match s {
            Sortie::Breezy => None,
            // Ce qui est masqué ne se lit pas. Sans fond ni recadrage, les mots restent à leur place.
            Sortie::Texte if self.h.doc.objets.is_empty() => None,
            Sortie::Texte => {
                let mut d = self.h.doc.clone();
                (d.fond, d.recadrage) = (None, None);
                Some(rendu::sortie(&d, &self.base, ui.f))
            }
            _ => Some(rendu::sortie(&self.h.doc, &self.base, ui.f)),
        };
        if b.is_some() {
            self.occupe = b;
            self.dit = None;
            self.part = Some((s, self.h.doc.clone()));
        }
        ui.dire(Msg::Editeur(s));
    }

    // ------------------------------------------------------------ clavier

    fn clavier(&mut self, ui: &mut Ui) {
        if !matches!(self.ouvert, Ouvert::Rien) {
            return;
        }
        if self.lecture.active() {
            self.clavier_lecture(ui);
            return;
        }
        if self.pousse.is_some_and(|t| ui.e.temps - t > 0.7) {
            self.pousse = None;
        }
        self.frappe_texte(ui);
        if self.texte.is_some() {
            if ui.raccourci('S', false) {
                self.demande(ui, Sortie::Enregistrer);
            }
            return;
        }
        let pris = !matches!(self.geste, Geste::Rien);
        if ui.touche(Touche::Echap) {
            if pris {
                self.h.abandonne();
                self.verifie_choix();
                self.geste = Geste::Avale;
            } else if self.pioche {
                self.pioche = false;
            } else if self.main.outil == Outil::Fond {
                self.prend(self.avant_fond);
            } else if self.choisis.is_empty() {
                ui.dire(Msg::Ferme);
            } else {
                self.choisis.clear();
            }
        }
        if ui.raccourci('C', false) {
            self.demande(ui, Sortie::Copier { ferme: false });
        }
        if ui.raccourci('S', false) {
            self.demande(ui, Sortie::Enregistrer);
        }
        if ui.raccourci('S', true) {
            self.demande(ui, Sortie::EnregistrerSous);
        }
        if ui.raccourci('0', false) {
            self.vision.zoom = None;
            self.vision.ancre = None;
            self.vision.change = ui.e.temps;
        }
        let reel = 1.0 / ui.t.echelle;
        for (c, voulu) in [
            ('1', reel),
            ('+', self.vision.zoom.unwrap_or(self.vision.z) * 1.25),
            ('-', self.vision.zoom.unwrap_or(self.vision.z) / 1.25),
        ] {
            // « + » se tape parfois avec Maj.
            if ui.raccourci(c, false) || c == '+' && ui.raccourci(c, true) {
                self.vision.ancre = None;
                self.vision.zoom = Some(voulu.clamp(0.05, ZOOM_MAX));
                self.vision.change = ui.e.temps;
            }
        }
        if pris {
            return;
        }
        if ui.raccourci('A', false) {
            if self.main.outil == Outil::Fond {
                self.prend(self.avant_fond);
            }
            self.choisis = self.h.doc.objets.iter().map(|o| o.id).collect();
        }
        if ui.raccourci('Z', false) {
            self.annule(ui.e.temps);
        }
        if ui.raccourci('Y', false) || ui.raccourci('Z', true) {
            self.retablit();
        }
        if !self.choisis.is_empty() {
            if ui.touche(Touche::Suppr) || ui.touche(Touche::Retour) {
                self.supprime();
            } else if ui.raccourci('D', false) {
                self.duplique();
            }
            for (t, d) in [
                (Touche::Gauche, pt(-1.0, 0.0)),
                (Touche::Droite, pt(1.0, 0.0)),
                (Touche::Haut, pt(0.0, -1.0)),
                (Touche::Bas, pt(0.0, 1.0)),
            ] {
                while let Some(f) =
                    ui.prendre_frappe(|f| f.touche == t && !f.mods.ctrl && !f.mods.alt)
                {
                    self.h.commence();
                    let k = if f.mods.maj { 10.0 } else { 1.0 };
                    let avant = self.objets_choisis();
                    self.deplace(&avant, d * k);
                    self.pousse = Some(ui.e.temps);
                    ui.reveille_dans(0.75);
                }
            }
        }
        for (c, o, s) in [
            ('A', Fleche, None),
            ('R', Formes, Some(Sorte::Rectangle)),
            ('E', Formes, Some(Sorte::Ellipse)),
            ('L', Formes, Some(Sorte::Ligne)),
            ('T', Outil::Texte, None),
            ('N', Numero, None),
            ('P', Stylo, None),
            ('H', Surligneur, None),
            ('B', Flou, None),
            ('G', Gomme, None),
            ('F', Outil::Fond, None),
        ] {
            let libre = |m: Mods| !m.ctrl && !m.alt && !m.win;
            if ui
                .prendre_frappe(|f| f.touche == Touche::Car(c) && libre(f.mods) && !f.repete)
                .is_some()
            {
                if let Some(s) = s {
                    self.main.sorte = s;
                }
                // La touche du fond le range aussi.
                self.prend(if o == Outil::Fond && self.main.outil == o {
                    self.avant_fond
                } else {
                    o
                });
            }
        }
    }

    fn prend(&mut self, o: Outil) {
        self.finit_texte();
        if self.main.outil != Outil::Fond {
            self.avant_fond = self.main.outil;
        }
        self.main.outil = o;
        self.choisis.clear();
        self.pioche = false;
    }

    // ------------------------------------------------------------ annotations choisies

    fn objets_choisis(&self) -> Vec<Arc<Objet>> {
        let l = self.h.doc.objets.iter();
        l.filter(|o| self.choisis.contains(&o.id))
            .cloned()
            .collect()
    }
    /// L'annotation choisie, s'il n'y en a qu'une : elle montre ses poignées.
    fn seule(&self) -> Option<&Arc<Objet>> {
        match self.choisis[..] {
            [i] => self.h.doc.objet(i),
            _ => None,
        }
    }
    /// Déplace depuis `avant`, sans que tout sorte de l'image : il en reste de quoi la reprendre.
    fn deplace(&mut self, avant: &[Arc<Objet>], d: Pt) {
        const RESTE: f32 = 16.0;
        let Some(b) = avant.iter().map(|o| o.cadre()).reduce(|a, b| a.union(&b)) else {
            return;
        };
        let k = self.h.doc.cadre().en_rect();
        let m = RESTE / self.vision.z.max(0.05);
        let axe = |d: f32, a: f32, b: f32, k0: f32, k1: f32| {
            let m = m.min(b - a).min(k1 - k0);
            // Déjà dehors, dans un ancien fichier : elle peut encore revenir.
            d.clamp((k0 + m - b).min(0.0), (k1 - m - a).max(0.0))
        };
        let d = pt(
            axe(d.x, b.x, b.droite(), k.x, k.droite()),
            axe(d.y, b.y, b.bas(), k.y, k.bas()),
        );
        for o in avant {
            let mut o = (**o).clone();
            o.deplace(d);
            self.h.doc.modifie(o.id, |x| *x = o);
        }
    }

    fn annule(&mut self, _t: f64) {
        self.pousse = None;
        self.h.annule();
        self.verifie_choix();
    }
    fn retablit(&mut self) {
        self.pousse = None;
        self.h.retablit();
        self.verifie_choix();
    }
    fn verifie_choix(&mut self) {
        let doc = &self.h.doc;
        self.choisis.retain(|i| doc.objet(*i).is_some());
    }
    fn supprime(&mut self) {
        self.pousse = None;
        self.h.finit();
        let l = std::mem::take(&mut self.choisis);
        self.h.fait(|d| l.iter().for_each(|i| d.retire(*i)));
    }
    fn duplique(&mut self) {
        self.pousse = None;
        self.h.finit();
        let l: Vec<u32> = self.objets_choisis().iter().map(|o| o.id).collect();
        self.choisis = self
            .h
            .fait(|d| l.iter().filter_map(|i| d.double(*i)).collect());
    }
    fn ordonne(&mut self, devant: bool) {
        let l = self.objets_choisis();
        self.h.fait(|d| {
            d.objets.retain(|o| !l.iter().any(|x| x.id == o.id));
            let n = if devant { d.objets.len() } else { 0 };
            d.objets.splice(n..n, l);
        });
    }

    // ------------------------------------------------------------ texte dans l'image

    fn edite(&mut self, i: u32, en: Option<Pt>, ui: &Ui) {
        self.h.commence();
        self.choisis = vec![i];
        let mut champ = EtatChamp {
            mouvement: ui.e.temps,
            ..EtatChamp::default()
        };
        if let Some(o) = self.h.doc.objet(i) {
            champ.curseur = en
                .and_then(|p| octet_sous(ui, o, p))
                .unwrap_or(match &o.corps {
                    Corps::Texte { texte, .. } => texte.len(),
                    _ => 0,
                });
            champ.ancre = champ.curseur;
        }
        self.texte = Some(EnTexte { id: i, champ });
    }

    /// La frappe est finie : un texte vide ne reste pas.
    fn finit_texte(&mut self) {
        let Some(e) = self.texte.take() else { return };
        let vide = match self.h.doc.objet(e.id).map(|o| &o.corps) {
            Some(Corps::Texte { texte, .. }) => texte.trim().is_empty(),
            _ => true,
        };
        if vide {
            self.h.fait(|d| d.retire(e.id));
            self.choisis.clear();
        }
        self.h.finit();
    }
    /// Échap : le texte redevient ce qu'il était.
    fn abandonne_texte(&mut self) {
        if self.texte.take().is_some() {
            self.h.abandonne();
            self.verifie_choix();
        }
    }

    fn frappe_texte(&mut self, ui: &mut Ui) {
        let Some(mut e) = self.texte.take() else {
            return;
        };
        if ui.touche(Touche::Echap) {
            self.texte = Some(e);
            self.abandonne_texte();
            return;
        }
        // Maj et Entrée vont à la ligne.
        let fini = ui
            .prendre_frappe(|f| f.touche == Touche::Entree && !f.mods.maj)
            .is_some();
        let Some(o) = self.h.doc.objet(e.id).cloned() else {
            return;
        };
        let Corps::Texte { texte, .. } = &o.corps else {
            return;
        };
        if fini {
            self.texte = Some(e);
            self.finit_texte();
            return;
        }
        // D'une ligne à l'autre, en gardant la colonne.
        for (t, sens) in [(Touche::Haut, -0.5), (Touche::Bas, 1.5)] {
            while let Some(f) = ui.prendre_frappe(|f| f.touche == t && !f.mods.alt) {
                if let Some((m, _)) = rendu::mesure(ui.f, &o) {
                    let (x, y, h) = m.curseur(e.champ.curseur);
                    let v = y + h * sens;
                    e.champ.curseur = if v < 0.0 {
                        0
                    } else if v > m.h {
                        texte.len()
                    } else {
                        m.octet_en(x, v)
                    };
                    if !f.mods.maj {
                        e.champ.ancre = e.champ.curseur;
                    }
                    e.champ.mouvement = ui.e.temps;
                }
            }
        }
        let mut v = texte.clone();
        ui.saisir(&mut v, &mut e.champ, true);
        if v != *texte {
            v.truncate(crate::composants::borne_car(&v, 5000));
            self.h.doc.modifie(e.id, |o| {
                if let Corps::Texte { texte, .. } = &mut o.corps {
                    *texte = v;
                }
            });
            rendu::mesure_tout(&mut self.h.doc, ui.f);
        }
        self.texte = Some(e);
    }

    // ------------------------------------------------------------ réglages

    /// L'outil dont on voit les réglages : celui de l'objet choisi, sinon celui en main.
    fn sujet(&self) -> Outil {
        let choisi = self.choisis.last().and_then(|i| self.h.doc.objet(*i));
        match choisi.map(|o| &o.corps) {
            None => self.main.outil,
            Some(Corps::Fleche { .. }) => Fleche,
            Some(Corps::Rectangle { .. } | Corps::Ellipse { .. } | Corps::Ligne { .. }) => Formes,
            Some(Corps::Stylo(_)) => Stylo,
            Some(Corps::Surligneur(_)) => Surligneur,
            Some(Corps::Texte { .. }) => Outil::Texte,
            Some(Corps::Numero { .. }) => Numero,
            Some(Corps::Masque { .. }) => Flou,
            Some(Corps::Projecteur { .. }) => Projecteur,
        }
    }

    fn regle(&mut self, c: Choix) {
        let s = self.sujet();
        let i = s as usize;
        match c {
            Choix::Sorte(v) => self.main.sorte = v,
            Choix::Cache(v) => self.main.cache = v,
            Choix::Ovale(v) => self.main.ovale = v,
            Choix::Style(v) => self.main.style = v,
            Choix::Taille(v) => self.main.tailles[i] = v,
            Choix::Couleur(v) if s == Surligneur => self.main.encre = v,
            Choix::Couleur(v) => self.main.couleur = v,
            Choix::Opacite(v) => self.main.opacites[i] = v,
            Choix::Double(v) => self.main.double = v,
            Choix::Plein(v) => self.main.plein = v,
            Choix::Gras(v) => self.main.gras = v,
            Choix::Fond(f) => {
                if let Some(f) = f {
                    self.main.fond = f;
                }
                self.h.commence();
                self.h.doc.fond = f;
                return;
            }
        }
        if self.choisis.is_empty() {
            return;
        }
        // Le pas se ferme quand la souris se lève, ou avec la frappe en cours.
        self.h.commence();
        for i in self.choisis.clone() {
            self.h.doc.modifie(i, |o| applique(o, c));
        }
    }

    fn neuf(&self, corps: Corps) -> Objet {
        let o = self.main.outil;
        let i = o as usize;
        let c = if o == Surligneur {
            self.main.encre
        } else {
            self.main.couleur
        };
        Objet::new(
            corps,
            c,
            self.main.tailles[i],
            if o == Surligneur {
                1.0
            } else {
                self.main.opacites[i]
            },
        )
    }

    // ------------------------------------------------------------ scène

    fn avance_vision(&mut self, ui: &mut Ui, utile: Rect) {
        let k = ui.t.echelle;
        let s = self.h.doc.sortie();
        let place = utile.reduit(26.0);
        // Une page défilante se lit en largeur, depuis le haut.
        let haute = s.h > s.l * 2.6 && s.h * (place.l / s.l).min(1.0 / k) > place.h * 2.2;
        let entier = (place.l / s.l).min(place.h / s.h).min(1.0 / k);
        let ajuste = if haute {
            (place.l / s.l).min(1.0 / k)
        } else {
            entier
        };
        let v = &mut self.vision;
        let zc = v.zoom.unwrap_or(ajuste).clamp(entier.min(0.1), ZOOM_MAX);
        let mid = utile.centre();
        if v.zoom.is_none() && !(haute && v.posee) {
            v.centre = if haute {
                pt(s.centre().x, s.y + place.h / 2.0 / zc)
            } else {
                s.centre()
            };
        }
        let borne = |c: Pt, z: f32| {
            let axe = |c: f32, a: f32, l: f32, vu: f32| {
                let demi = vu / 2.0 / z;
                if l <= 2.0 * demi {
                    a + l / 2.0
                } else {
                    c.clamp(a + demi, a + l - demi)
                }
            };
            pt(axe(c.x, s.x, s.l, place.l), axe(c.y, s.y, s.h, place.h))
        };
        if !v.posee || !ui.th.anime {
            v.z = zc;
            v.posee = true;
            if let Some((e, p)) = v.ancre.take() {
                v.centre = p - (e - mid) * (1.0 / zc);
            }
            v.centre = borne(v.centre, zc);
            v.c = v.centre;
        } else {
            let a = 1.0 - (-ui.dt * 17.0).exp();
            let reste = (zc / v.z).ln();
            v.z *= (reste * a).exp();
            let presque = (zc / v.z).ln().abs() < 0.0008;
            if presque {
                v.z = zc;
            }
            if let Some((e, p)) = v.ancre {
                v.centre = borne(p - (e - mid) * (1.0 / v.z), v.z);
                v.c = v.centre;
                if presque {
                    v.ancre = None;
                }
            } else {
                v.centre = borne(v.centre, zc);
                v.c = v.c.vers(v.centre, a);
                if (v.c - v.centre).norme() * v.z < 0.1 {
                    v.c = v.centre;
                }
            }
            if !presque || v.c != v.centre {
                ui.anime = true;
            }
        }
    }

    fn scene(&mut self, ui: &mut Ui, vue: Rect, utile: Rect) {
        let recadre = matches!(self.geste, Geste::Recadre { .. });
        if !recadre {
            self.avance_vision(ui, utile);
        }
        let z = self.vision.z;
        let mid = utile.centre();
        let brut = mid - self.vision.c * z;
        let o = pt(ui.net(brut.x), ui.net(brut.y));
        let vers = |p: Pt| o + p * z;
        let image = |s: Pt| (s - o) * (1.0 / z);

        let s = ui.souris();
        let p = s.map(image);
        let lit = self.lecture.active();
        let vise = p
            .filter(|_| !lit && !self.pioche)
            .map(|p| self.vise(p, z))
            .unwrap_or(Vise::Vide);
        let main_ = ui.e.espace && self.texte.is_none();
        let curseur = match (&self.geste, vise) {
            (Geste::Panne { .. }, _) => Curseur::Tenir,
            _ if main_ => Curseur::Prendre,
            _ if lit => Curseur::Texte,
            (Geste::Recadre { bord, .. }, _) => curseur_bord(*bord),
            (_, Vise::Bord(bord)) => curseur_bord(bord),
            (Geste::Lettres, _) => Curseur::Texte,
            _ if self.pioche => Curseur::Croix,
            (_, Vise::Poignee(_)) => Curseur::Main,
            (_, Vise::Objet(i)) if self.texte.as_ref().is_some_and(|t| t.id == i) => Curseur::Texte,
            (_, Vise::Objet(_)) if self.main.outil == Gomme => Curseur::Croix,
            (_, Vise::Objet(_)) => Curseur::Deplacer,
            _ if self.main.outil == Outil::Texte => Curseur::Texte,
            _ if self.main.outil == Outil::Fond => Curseur::Fleche,
            _ => Curseur::Croix,
        };
        let rep = ui.zone_curseur(id("scene"), vue, curseur);
        if rep.survol {
            self.molette(ui, image, utile);
        }
        // Le bouton du milieu déplace la vue, comme la barre d'espace.
        if ui.e.milieu {
            match (&self.geste, s) {
                (Geste::Rien, Some(s)) if rep.survol => {
                    self.geste = Geste::Panne {
                        centre: self.vision.c,
                        de: s,
                    }
                }
                (Geste::Panne { .. }, Some(s)) => self.suit(ui, Pt::default(), z, s),
                _ => {}
            }
        } else if matches!(self.geste, Geste::Panne { .. }) && !ui.e.bouton && !rep.fin {
            self.geste = Geste::Rien;
        }
        if let Some(p) = p {
            if rep.debut {
                if main_ {
                    self.finit_texte();
                    self.geste = Geste::Panne {
                        centre: self.vision.c,
                        de: s.unwrap_or_default(),
                    };
                } else if lit {
                    self.lecture_debut(p, z, ui.e.mods.maj);
                } else if self.pioche {
                    self.pioche_en(p);
                    self.geste = Geste::Avale;
                } else {
                    self.appuie(ui, p, vise, rep.double);
                }
            }
            if rep.tenu {
                if lit {
                    self.lecture_suit(p, rep.tire.is_some());
                }
                self.suit(ui, p, z, s.unwrap_or_default());
            }
            if rep.droit && !lit {
                self.finit_texte();
                if let Vise::Objet(i) = self.vise_tout(p, z) {
                    if !self.choisis.contains(&i) {
                        self.choisis = vec![i];
                    }
                    self.ouvert = Ouvert::Objet(Volet::default(), s.unwrap_or_default());
                }
            }
        }
        if rep.fin {
            self.lache(ui, p.unwrap_or_default(), z);
        }

        // ---- dessin
        let th = ui.th.clone();
        let doc = &self.h.doc;
        let cadre_image = doc.cadre().en_rect();
        let ecran = |r: Rect| Rect::de_points(vers(r.origine()), vers(pt(r.droite(), r.bas())));
        ui.coupe(vue, 0.0);
        let feuille = ecran(if recadre {
            doc.tout().en_rect()
        } else {
            doc.sortie()
        });
        ui.t.ombre(feuille, 3.0, 34.0, 12.0, th.noir_ombre(0.20));
        ui.t.ombre(feuille, 3.0, 6.0, 1.5, th.noir_ombre(0.13));
        ui.t.pousse(Affine::echelle(z).puis(Affine::deplace(o.x, o.y)));
        if recadre {
            ui.t.clip(doc.tout().en_rect());
        } else {
            let rayon = rendu::peindre_fond(&mut ui.t, doc);
            ui.t.clip(if rayon > 0.0 {
                Forme::Arrondi(cadre_image, rayon)
            } else {
                Forme::Rect(cadre_image)
            });
        }
        rendu::peindre(&mut ui.t, ui.f, doc, &self.base, &mut self.rendus);
        ui.t.fin_clip();
        if recadre {
            let dehors = Encre {
                traces: vec![(
                    crate::chemin::Chemin::arrondi(doc.tout().en_rect(), [0.0; 4]),
                    0.0,
                )],
                gommes: vec![(crate::chemin::Chemin::arrondi(cadre_image, [0.0; 4]), 0.0)],
            };
            ui.t.remplir(
                Forme::Encre(Arc::new(dehors)),
                crate::couleur::hexa(0x0B0D12, 0.62),
            );
        }
        ui.t.retire();
        if doc.fond.is_none() && !recadre {
            ui.t.bord(feuille, 0.0, ui.px(), th.texte.alpha(0.10));
        }
        if lit {
            self.peint_lecture(ui, &vers, z, ecran(cadre_image));
        } else {
            self.crochets(ui, ecran(cadre_image), vise);
            self.dessus(ui, vise, &vers, z, p);
        }
        self.etiquette_zoom(ui, utile, z);
        ui.fin_coupe();
    }

    fn molette(&mut self, ui: &mut Ui, image: impl Fn(Pt) -> Pt, utile: Rect) {
        let m = std::mem::take(&mut ui.e.molette);
        if m == Pt::default() || !matches!(self.geste, Geste::Rien) {
            return;
        }
        let z = self.vision.z;
        if ui.e.mods.ctrl {
            let s = ui.souris().unwrap_or(utile.centre());
            let voulu = self.vision.zoom.unwrap_or(z) * (m.y / 260.0).exp();
            let k = 1.0 / ui.t.echelle;
            // Un cran net à 100 %.
            let voulu = if (voulu / k - 1.0).abs() < 0.07 {
                k
            } else {
                voulu
            };
            let r = self.h.doc.sortie();
            let entier = ((utile.l - 52.0) / r.l).min((utile.h - 52.0) / r.h).min(k);
            self.vision.zoom = (voulu > entier * 1.02).then_some(voulu.min(ZOOM_MAX));
            self.vision.ancre = self.vision.zoom.map(|_| (s, image(s)));
            self.vision.change = ui.e.temps;
        } else {
            let d = if ui.e.mods.maj { pt(m.y + m.x, 0.0) } else { m };
            self.vision.ancre = None;
            self.vision.centre = self.vision.centre - d * (1.0 / z);
            // Hors zoom choisi, une page haute défile aussi.
            if self.vision.zoom.is_none() {
                self.vision.zoom = (self.h.doc.sortie().h * z > utile.h - 52.0 + 1.0).then_some(z);
            }
        }
        ui.anime = true;
    }

    fn etiquette_zoom(&mut self, ui: &mut Ui, utile: Rect, z: f32) {
        let depuis = ui.e.temps - self.vision.change;
        let montre = self.vision.change > 0.0 && depuis < 0.9;
        if montre {
            ui.reveille_dans((0.92 - depuis) as f32);
        }
        let a = ui.oui(id("zoom a"), montre, crate::anim::Ressort::de(0.2, 0.0));
        if a > 0.01 {
            let t = format!("{} %", (z * ui.t.echelle * 100.0).round());
            let l = ui.largeur(&t, crate::composants::T_PETIT_FORT) + 22.0;
            let r = Rect::autour(pt(utile.centre().x, utile.y + 28.0), l, 28.0);
            let th = ui.th.clone();
            ui.t.groupe(a, r.gonfle(20.0));
            ui.t.ombre(r, 14.0, 14.0, 4.0, th.noir_ombre(0.2));
            ui.t.arrondi(r, 14.0, th.verre_plein);
            ui.texte(r, &t, crate::composants::T_PETIT_FORT.centre(), th.texte);
            ui.t.fin_groupe();
        }
    }

    // ------------------------------------------------------------ ce que l'on touche

    fn vise(&self, p: Pt, z: f32) -> Vise {
        if self.texte.is_none() {
            if let Some(o) = self.seule() {
                let proche = o
                    .poignees()
                    .into_iter()
                    .map(|(q, h)| ((q - p).norme() * z, h))
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .filter(|x| x.0 < 10.0);
                if let Some((_, h)) = proche {
                    return Vise::Poignee(h);
                }
            }
        }
        if let Some(b) = self.bord(p, z) {
            return Vise::Bord(b);
        }
        match self.vise_tout(p, z) {
            Vise::Objet(i) if self.main.outil == Gomme => {
                let entier = self.h.doc.objet(i).is_some_and(|o| !o.est_encre());
                if entier {
                    Vise::Objet(i)
                } else {
                    Vise::Vide
                }
            }
            Vise::Objet(_) if self.main.outil.main_levee() => Vise::Vide,
            v => v,
        }
    }
    fn vise_tout(&self, p: Pt, z: f32) -> Vise {
        if !self.h.doc.cadre().en_rect().contient(p) {
            return Vise::Vide;
        }
        self.h
            .doc
            .sous(p, 6.0 / z)
            .map(|o| Vise::Objet(o.id))
            .unwrap_or(Vise::Vide)
    }

    /// Le bord de l'image, pris par l'extérieur : dedans, on annote.
    fn bord(&self, p: Pt, z: f32) -> Option<(i8, i8)> {
        let c = self.h.doc.cadre().en_rect();
        if c.contient(p) || !c.gonfle(18.0 / z).contient(p) {
            return None;
        }
        let coin = 22.0 / z;
        let axe = |v: f32, a: f32, b: f32| {
            if v < a + coin.min((b - a) / 3.0) {
                -1
            } else if v > b - coin.min((b - a) / 3.0) {
                1
            } else {
                0
            }
        };
        Some((axe(p.x, c.x, c.droite()), axe(p.y, c.y, c.bas())))
    }

    // ------------------------------------------------------------ gestes

    fn appuie(&mut self, ui: &mut Ui, p: Pt, vise: Vise, double: bool) {
        self.pousse = None;
        if let Some(t) = &mut self.texte {
            if matches!(vise, Vise::Objet(i) if i == t.id) {
                if let Some(o) = self.h.doc.objet(t.id).and_then(|o| octet_sous(ui, o, p)) {
                    t.champ.curseur = o;
                    if !ui.e.mods.maj {
                        t.champ.ancre = o;
                    }
                    if double {
                        t.champ.ancre = 0;
                        if let Some(Corps::Texte { texte, .. }) =
                            self.h.doc.objet(t.id).map(|o| &o.corps)
                        {
                            t.champ.curseur = texte.len();
                        }
                    }
                    t.champ.mouvement = ui.e.temps;
                }
                self.geste = Geste::Lettres;
                return;
            }
            self.finit_texte();
            self.choisis.clear();
            self.geste = Geste::Avale;
            return;
        }
        self.h.finit();
        match vise {
            Vise::Poignee(h) => {
                let Some(o) = self.seule().cloned() else {
                    return;
                };
                let place = o
                    .poignees()
                    .into_iter()
                    .find(|x| x.1 == h)
                    .map(|x| x.0)
                    .unwrap_or(p);
                self.h.commence();
                self.geste = Geste::Tire {
                    avant: o,
                    poignee: h,
                    ecart: place - p,
                };
            }
            Vise::Bord(bord) => {
                if double {
                    self.h.fait(|d| d.recadrage = None);
                    self.geste = Geste::Avale;
                    return;
                }
                self.choisis.clear();
                self.h.commence();
                self.geste = Geste::Recadre {
                    avant: self.h.doc.cadre().en_rect(),
                    de: p,
                    bord,
                };
            }
            Vise::Objet(i) if self.main.outil != Gomme => {
                let Some(o) = self.h.doc.objet(i).cloned() else {
                    return;
                };
                if double && matches!(o.corps, Corps::Texte { .. }) {
                    self.edite(i, Some(p), ui);
                    self.geste = Geste::Avale;
                    return;
                }
                let deja = self.choisis == [i];
                // Maj ajoute au choix, ou en retire.
                match self.choisis.iter().position(|x| *x == i) {
                    Some(n) if ui.e.mods.maj => {
                        self.choisis.remove(n);
                    }
                    None if ui.e.mods.maj => self.choisis.push(i),
                    None => self.choisis = vec![i],
                    Some(_) => {}
                }
                self.h.commence();
                self.geste = Geste::Deplace {
                    avant: self.objets_choisis(),
                    de: p,
                    bouge: false,
                    deja,
                };
            }
            _ => self.commence_trace(ui, p),
        }
    }

    fn commence_trace(&mut self, ui: &mut Ui, p: Pt) {
        self.choisis.clear();
        // Hors de l'image, rien ne se crée ; un geste commencé dedans peut finir dehors.
        if !self.h.doc.cadre().en_rect().contient(p) {
            self.geste = Geste::Avale;
            return;
        }
        match self.main.outil {
            Numero => {
                self.h.commence();
                let rayon = RAYONS_NUMERO[self.main.tailles[Numero as usize] as usize];
                let o = self.neuf(Corps::Numero {
                    c: p,
                    rayon,
                    ordre: 0.0,
                });
                let i = self.h.fait(|d| d.ajoute(o));
                self.geste = Geste::Trace { objet: i, de: p };
            }
            Stylo | Surligneur => {
                self.h.commence();
                let v = vec![p];
                let c = if self.main.outil == Stylo {
                    Corps::Stylo(v)
                } else {
                    Corps::Surligneur(v)
                };
                let o = self.neuf(c);
                let i = self.h.fait(|d| d.ajoute(o));
                self.geste = Geste::Libre {
                    objet: i,
                    points: vec![p],
                    droit: false,
                    bouge: ui.e.temps,
                };
            }
            Gomme => {
                self.h.commence();
                self.geste = Geste::Gomme {
                    touches: BTreeSet::new(),
                    de: p,
                    dernier: p,
                    bouge: false,
                };
            }
            Outil::Fond => self.geste = Geste::Avale,
            _ => self.geste = Geste::Appui { de: p },
        }
    }

    fn suit(&mut self, ui: &mut Ui, p: Pt, z: f32, s: Pt) {
        let maj = ui.e.mods.maj;
        let temps = ui.e.temps;
        match &mut self.geste {
            Geste::Rien | Geste::Avale => {}
            Geste::Appui { de } => {
                let de = *de;
                let boite_ = !matches!(self.main.outil, Fleche)
                    && !(self.main.outil == Formes && self.main.sorte == Sorte::Ligne);
                let d = (p - de) * z;
                let assez = if boite_ {
                    d.x.abs() > 6.0 && d.y.abs() > 6.0
                } else {
                    d.norme() > 8.0
                };
                if !assez || self.main.outil == Outil::Texte {
                    return;
                }
                self.h.commence();
                let r = Rect::de_points(de, p);
                let c = match self.main.outil {
                    Fleche => Corps::Fleche {
                        a: de,
                        b: p,
                        c: None,
                        double: self.main.double,
                    },
                    Flou => Corps::Masque {
                        r,
                        cache: self.main.cache,
                        force: self.main.tailles[Flou as usize],
                        graine: 0,
                    },
                    Projecteur => Corps::Projecteur {
                        r,
                        ovale: self.main.ovale,
                    },
                    _ => match self.main.sorte {
                        Sorte::Rectangle => Corps::Rectangle {
                            r,
                            plein: self.main.plein,
                            arrondi: ARRONDI,
                        },
                        Sorte::Ellipse => Corps::Ellipse {
                            r,
                            plein: self.main.plein,
                        },
                        Sorte::Ligne => Corps::Ligne { a: de, b: p },
                    },
                };
                let o = self.neuf(c);
                let i = self.h.fait(|d| d.ajoute(o));
                self.choisis = vec![i];
                self.geste = Geste::Trace { objet: i, de };
                self.suit(ui, p, z, s);
            }
            Geste::Trace { objet, de } => {
                let (i, de) = (*objet, *de);
                self.h.doc.modifie(i, |o| match &mut o.corps {
                    Corps::Fleche { b, .. } | Corps::Ligne { b, .. } => {
                        *b = if maj { cale(de, p) } else { p }
                    }
                    Corps::Rectangle { r, .. }
                    | Corps::Ellipse { r, .. }
                    | Corps::Masque { r, .. }
                    | Corps::Projecteur { r, .. } => {
                        *r = boite(de, p, maj);
                    }
                    Corps::Numero { c, .. } => *c = p,
                    _ => {}
                });
            }
            Geste::Libre {
                objet,
                points,
                droit,
                bouge,
            } => {
                let loin = points.last().is_none_or(|q| (*q - p).norme() * z > 1.4);
                if maj && points.len() > 1 {
                    *droit = true;
                }
                if *droit {
                    let a = points[0];
                    let b = if maj { cale(a, p) } else { p };
                    *points = vec![a, b];
                } else if loin {
                    points.push(p);
                    *bouge = temps;
                } else if temps - *bouge > 0.45 {
                    // La main s'est arrêtée : un trait presque droit le devient.
                    if let Some(v) = redresse(points) {
                        *points = v;
                        *droit = true;
                    }
                } else {
                    ui.reveille_dans((0.46 - (temps - *bouge)) as f32);
                }
                let (i, v) = (*objet, points.clone());
                self.h.doc.modifie(i, |o| {
                    if let Corps::Stylo(q) | Corps::Surligneur(q) = &mut o.corps {
                        if *q != v {
                            *q = v;
                        }
                    }
                });
            }
            Geste::Deplace {
                avant, de, bouge, ..
            } => {
                let mut d = p - *de;
                if !*bouge && d.norme() * z < 4.0 {
                    return;
                }
                *bouge = true;
                if maj {
                    d = if d.x.abs() > d.y.abs() {
                        pt(d.x, 0.0)
                    } else {
                        pt(0.0, d.y)
                    };
                }
                let avant = avant.clone();
                self.deplace(&avant, d);
            }
            Geste::Tire {
                avant,
                poignee,
                ecart,
            } => {
                let (q, h, v) = (avant.clone(), *poignee, p + *ecart);
                self.h.doc.modifie(q.id, |o| o.tire(&q, h, v, z, maj));
                rendu::mesure_tout(&mut self.h.doc, ui.f);
            }
            Geste::Gomme {
                touches,
                de,
                dernier,
                bouge,
            } => {
                if (p - *de).norme() * z > 3.0 {
                    *bouge = true;
                }
                if (p - *dernier).norme() * z < 0.7 && *bouge {
                    return;
                }
                let r = RAYONS_GOMME[self.main.tailles[Gomme as usize] as usize] / z;
                let a = *dernier;
                *dernier = p;
                if !*bouge {
                    return;
                }
                let doc = &mut self.h.doc;
                let ids: Vec<u32> = doc
                    .objets
                    .iter()
                    .filter(|o| touches.contains(&o.id) || o.gomme_touche(a, p, r))
                    .map(|o| o.id)
                    .collect();
                for i in ids {
                    let deja = !touches.insert(i);
                    doc.modifie(i, |o| match o.gommes.last_mut() {
                        Some(g) if deja => g.points.push(p),
                        _ => o.gommes.push(Passage {
                            largeur: 2.0 * r,
                            points: vec![a, p],
                        }),
                    });
                }
            }
            Geste::Recadre { avant, de, bord } => {
                let (d, a, b) = (p - *de, *avant, *bord);
                let t = self.h.doc.tout().en_rect();
                const MINI: f32 = 8.0;
                let (mut x0, mut y0, mut x1, mut y1) = (a.x, a.y, a.droite(), a.bas());
                match b.0 {
                    -1 => x0 = (x0 + d.x).clamp(t.x, (x1 - MINI).max(t.x)),
                    1 => x1 = (x1 + d.x).clamp((x0 + MINI).min(t.droite()), t.droite()),
                    _ => {}
                }
                match b.1 {
                    -1 => y0 = (y0 + d.y).clamp(t.y, (y1 - MINI).max(t.y)),
                    1 => y1 = (y1 + d.y).clamp((y0 + MINI).min(t.bas()), t.bas()),
                    _ => {}
                }
                self.h.doc.recadre(rect(x0, y0, x1 - x0, y1 - y0));
            }
            Geste::Panne { centre, de } => {
                let c = *centre - (s - *de) * (1.0 / z);
                self.vision.ancre = None;
                self.vision.zoom.get_or_insert(z);
                self.vision.centre = c;
                self.vision.c = c;
            }
            Geste::Lettres => {
                if let Some(t) = &mut self.texte {
                    if let Some(o) = self.h.doc.objet(t.id).and_then(|o| octet_sous(ui, o, p)) {
                        if (s - ui.m.depart).norme() > 3.0 && o != t.champ.curseur {
                            t.champ.curseur = o;
                            t.champ.mouvement = temps;
                        }
                    }
                }
            }
        }
    }

    fn lache(&mut self, ui: &mut Ui, p: Pt, z: f32) {
        match std::mem::replace(&mut self.geste, Geste::Rien) {
            Geste::Appui { de } if self.main.outil == Outil::Texte => {
                let i = Outil::Texte as usize;
                let taille = TAILLES_TEXTE[self.main.tailles[i] as usize];
                let o = self.neuf(Corps::Texte {
                    en: pt(de.x, de.y - taille * 0.6),
                    texte: String::new(),
                    taille,
                    gras: self.main.gras,
                    style: self.main.style,
                    boite: (0.0, 0.0),
                });
                self.h.commence();
                let i = self.h.fait(|d| d.ajoute(o));
                rendu::mesure_tout(&mut self.h.doc, ui.f);
                self.edite(i, None, ui);
            }
            Geste::Trace { objet, .. } => {
                if self.h.doc.objet(objet).is_some_and(|o| o.infime(z)) {
                    self.h.abandonne();
                    self.verifie_choix();
                }
                self.h.finit();
            }
            Geste::Libre {
                objet,
                points,
                droit,
                ..
            } => {
                if !droit && points.len() > 2 {
                    let v = lisse(&points);
                    self.h.doc.modifie(objet, |o| {
                        if let Corps::Stylo(q) | Corps::Surligneur(q) = &mut o.corps {
                            *q = v;
                        }
                    });
                }
                self.h.finit();
            }
            Geste::Deplace {
                avant, bouge, deja, ..
            } => {
                self.h.finit();
                // Un clic sur un texte déjà choisi, ou avec l'outil Texte, le rouvre.
                let [o] = &avant[..] else { return };
                let texte = matches!(o.corps, Corps::Texte { .. }) && !ui.e.mods.maj;
                if texte && !bouge && (deja || self.main.outil == Outil::Texte) {
                    self.edite(o.id, Some(p), ui);
                }
            }
            Geste::Gomme { bouge, .. } => {
                if !bouge {
                    // Un simple clic : l'objet entier dessous part, sinon un point de gomme.
                    if let Vise::Objet(i) = self.vise(p, z) {
                        self.h.doc.retire(i);
                    } else {
                        let r = RAYONS_GOMME[self.main.tailles[Gomme as usize] as usize] / z;
                        let ids: Vec<u32> = self
                            .h
                            .doc
                            .objets
                            .iter()
                            .filter(|o| o.gomme_touche(p, p, r))
                            .map(|o| o.id)
                            .collect();
                        for i in ids {
                            self.h.doc.modifie(i, |o| {
                                o.gommes.push(Passage {
                                    largeur: 2.0 * r,
                                    points: vec![p],
                                })
                            });
                        }
                    }
                }
                self.h.doc.objets.retain(|o| !o.effacee());
                self.h.finit();
                self.verifie_choix();
            }
            Geste::Tire { .. } | Geste::Recadre { .. } => self.h.finit(),
            _ => {}
        }
    }

    fn pioche_en(&mut self, p: Pt) {
        self.pioche = false;
        if let Some(c) = self.base.lire(p.x.floor() as i32, p.y.floor() as i32) {
            self.regle(Choix::Couleur(c.opaque()));
        }
    }

    // ------------------------------------------------------------ par-dessus l'image

    /// Les coins à tirer pour recadrer, posés autour de l'image.
    fn crochets(&mut self, ui: &mut Ui, r: Rect, vise: Vise) {
        let pris = match (&self.geste, vise) {
            (Geste::Recadre { bord, .. }, _) => Some(*bord),
            (Geste::Rien, Vise::Bord(b)) => Some(b),
            _ => None,
        };
        let th = ui.th.clone();
        let q = r.gonfle(4.5);
        let sur_fond = self.h.doc.fond.is_some() && !matches!(self.geste, Geste::Recadre { .. });
        let encre = if sur_fond { BLANC } else { th.texte };
        let trait_ = |ui: &mut Ui, cle: (i8, i8), c: crate::chemin::Chemin| {
            let vif = pris.is_some_and(|b| {
                b == cle
                    || (cle.0 != 0
                        && cle.1 != 0
                        && ((b.0 == 0 && b.1 == cle.1) || (b.1 == 0 && b.0 == cle.0)))
            });
            let s = ui.oui(id(("crochet", cle)), vif, crate::anim::Ressort::VIF);
            let repos = if cle.0 != 0 && cle.1 != 0 { 0.42 } else { 0.0 };
            let couleur = encre.alpha(repos).vers(th.accent, s);
            if couleur.a > 0.01 {
                if sur_fond {
                    ui.t.tracer(
                        c.clone(),
                        Trait::de(4.4 + s),
                        crate::couleur::NOIR.alpha(0.16 * couleur.a),
                    );
                }
                ui.t.tracer(c, Trait::de(2.6 + 0.8 * s), couleur);
            }
        };
        let l = 17.0f32.min(q.l / 3.0).min(q.h / 3.0);
        for (gx, gy, x, y) in [
            (-1, -1, q.x, q.y),
            (1, -1, q.droite(), q.y),
            (1, 1, q.droite(), q.bas()),
            (-1, 1, q.x, q.bas()),
        ] {
            let mut c = crate::chemin::Chemin::new();
            let (dx, dy) = (-(gx as f32) * l, -(gy as f32) * l);
            let a = 3.5;
            c.va(x + dx, y).ligne(x + dx.signum() * a, y);
            c.quad(pt(x, y), pt(x, y + dy.signum() * a))
                .ligne(x, y + dy);
            trait_(ui, (gx, gy), c);
        }
        let m = q.centre();
        for (b, a, z) in [
            ((0, -1), pt(m.x - 14.0, q.y), pt(m.x + 14.0, q.y)),
            ((0, 1), pt(m.x - 14.0, q.bas()), pt(m.x + 14.0, q.bas())),
            ((-1, 0), pt(q.x, m.y - 14.0), pt(q.x, m.y + 14.0)),
            (
                (1, 0),
                pt(q.droite(), m.y - 14.0),
                pt(q.droite(), m.y + 14.0),
            ),
        ] {
            trait_(ui, b, crate::chemin::Chemin::polyligne(&[a, z], false));
        }
    }

    /// Choix, poignées, trait d'insertion, rond de la gomme.
    fn dessus(&mut self, ui: &mut Ui, vise: Vise, vers: &dyn Fn(Pt) -> Pt, z: f32, p: Option<Pt>) {
        let th = ui.th.clone();
        let repos = matches!(self.geste, Geste::Rien);
        let ecran = |r: Rect| Rect::de_points(vers(r.origine()), vers(pt(r.droite(), r.bas())));
        if let (Vise::Objet(i), true) = (vise, repos && matches!(self.ouvert, Ouvert::Rien)) {
            if !self.choisis.contains(&i) {
                if let Some(o) = self.h.doc.objet(i) {
                    let gomme = self.main.outil == Gomme;
                    let c = if gomme { th.danger } else { th.accent };
                    let r = ecran(o.cadre()).gonfle(4.0);
                    if gomme {
                        ui.t.arrondi(r, 6.0, c.alpha(0.16));
                    }
                    ui.t.bord(r, 6.0, 1.5, c.alpha(if gomme { 0.9 } else { 0.6 }));
                }
            }
        }
        if let Some(t) = &self.texte {
            if let Some(o) = self.h.doc.objet(t.id).cloned() {
                self.dessine_frappe(ui, &o, vers, z);
            }
            return;
        }
        let seule = self.choisis.len() == 1;
        for o in self.objets_choisis() {
            let trait_seul = matches!(o.corps, Corps::Fleche { .. } | Corps::Ligne { .. });
            if !trait_seul || !seule {
                let r = ecran(o.cadre());
                let r = if matches!(o.corps, Corps::Texte { .. } | Corps::Numero { .. }) {
                    r.gonfle(4.0)
                } else {
                    r
                };
                ui.t.bord(r, 3.0, 3.2, BLANC.alpha(0.55));
                ui.t.bord(r, 3.0, 1.5, th.accent);
            }
            if seule && !matches!(self.geste, Geste::Deplace { bouge: true, .. }) {
                for (q, h) in o.poignees() {
                    let c = vers(q);
                    let vif = vise == Vise::Poignee(h)
                        || matches!(&self.geste, Geste::Tire { poignee, .. } if *poignee == h);
                    let s = ui.oui(id(("poignee", h)), vif, crate::anim::Ressort::TOUCHE);
                    let e = ui.anim_de(
                        id(("poignee n", o.id, h)),
                        0.0,
                        1.0,
                        crate::anim::Ressort::de(0.24, 0.3),
                    );
                    let courbe = h == Poignee::Courbe;
                    let r = (if courbe { 4.4 } else { 5.4 } + 1.4 * s) * e.max(0.0);
                    let b = Rect::autour(c, 2.0 * r, 2.0 * r);
                    ui.t.ombre(b, r, 5.0, 1.2, crate::couleur::NOIR.alpha(0.32));
                    ui.t.disque(c, r, if courbe { th.accent } else { BLANC });
                    ui.t.cercle(
                        c,
                        (r - 0.9).max(0.1),
                        1.8,
                        if courbe { BLANC } else { th.accent },
                    );
                }
            }
        }
        // Le rond de l'outil à main levée, à sa vraie taille.
        if let (Some(p), true) = (p, matches!(vise, Vise::Vide) || !repos) {
            let r = match self.main.outil {
                Gomme => RAYONS_GOMME[self.main.tailles[Gomme as usize] as usize],
                Surligneur => {
                    TRAITS_SURLIGNEUR[self.main.tailles[Surligneur as usize] as usize] / 2.0 * z
                }
                _ => return,
            };
            if repos || matches!(self.geste, Geste::Gomme { .. }) {
                let c = vers(p);
                ui.t.disque(
                    c,
                    r,
                    BLANC.alpha(if self.main.outil == Gomme { 0.25 } else { 0.0 }),
                );
                ui.t.cercle(c, r, 2.6, BLANC.alpha(0.75));
                ui.t.cercle(c, r, 1.1, crate::couleur::NOIR.alpha(0.6));
            }
        }
    }

    fn dessine_frappe(&self, ui: &mut Ui, o: &Objet, vers: &dyn Fn(Pt) -> Pt, z: f32) {
        let Some(t) = &self.texte else { return };
        let Corps::Texte {
            en, taille, style, ..
        } = &o.corps
        else {
            return;
        };
        let Some((m, b)) = rendu::mesure(ui.f, o) else {
            return;
        };
        let th = ui.th.clone();
        let (mx, my) = if *style == StyleTexte::Etiquette {
            rendu::marges_etiquette(*taille)
        } else {
            (0.0, 0.0)
        };
        let r = Rect::de_points(vers(*en), vers(pt(en.x + b.0, en.y + b.1))).gonfle(5.0);
        ui.t.bord(r, 5.0, 3.2, BLANC.alpha(0.45));
        ui.t.bord(r, 5.0, 1.4, th.accent.alpha(0.85));
        let debut = pt(en.x + mx, en.y + my);
        for (x, y, l, h) in m.bandes(
            t.champ.ancre.min(t.champ.curseur),
            t.champ.ancre.max(t.champ.curseur),
        ) {
            let c = Rect::de_points(
                vers(pt(debut.x + x, debut.y + y)),
                vers(pt(debut.x + x + l, debut.y + y + h)),
            );
            ui.t.arrondi(c, 2.0, th.accent.alpha(0.32));
        }
        let (x, y, h) = m.curseur(t.champ.curseur);
        let haut = vers(pt(debut.x + x, debut.y + y));
        ui.caret(rect(haut.x - 1.0, haut.y, 2.0, h * z), t.champ.mouvement);
    }

    // ------------------------------------------------------------ volets ouverts

    fn volets(&mut self, ui: &mut Ui) {
        match std::mem::take(&mut self.ouvert) {
            Ouvert::Rien => {}
            Ouvert::Enregistrer(mut v) => {
                let l = [
                    Ligne::de(Icone::Dossier, "Enregistrer sous…"),
                    Ligne::de(Icone::Editer, "Enregistrer en .breezy").pro(!self.pro),
                ];
                match v.peindre(
                    ui,
                    id("menu enregistrer"),
                    super::volet::Ancre::Droite(self.ancre_menu),
                    &l,
                ) {
                    Some(Issue::Choisi(0)) => self.demande(ui, Sortie::EnregistrerSous),
                    Some(Issue::Choisi(_)) if !self.pro => ui.dire(Msg::OuvreLicence),
                    Some(Issue::Choisi(_)) => self.demande(ui, Sortie::Breezy),
                    Some(Issue::Ferme) => {}
                    None => self.ouvert = Ouvert::Enregistrer(v),
                }
            }
            Ouvert::Fermer(mut v) => {
                let l = [
                    Ligne::de(Icone::Copier, "Copier et fermer"),
                    Ligne::de(Icone::Fermer, "Fermer sans copier").danger(),
                ];
                let a = rect(ui.l - 46.0, 0.0, 46.0, cadre::HAUTEUR - 4.0);
                match v.peindre(ui, id("menu fermer"), super::volet::Ancre::Droite(a), &l) {
                    Some(Issue::Choisi(0)) => self.demande(ui, Sortie::Copier { ferme: true }),
                    Some(Issue::Choisi(_)) => ui.dire(Msg::Editeur(Sortie::Fermer)),
                    Some(Issue::Ferme) => {}
                    None => self.ouvert = Ouvert::Fermer(v),
                }
            }
            Ouvert::Objet(mut v, p) => {
                let l = [
                    Ligne::de(Icone::Copier, "Dupliquer"),
                    Ligne::de(Icone::Devant, "Premier plan"),
                    Ligne::de(Icone::Derriere, "Arrière-plan"),
                    Ligne::de(Icone::Supprimer, "Supprimer").danger().filet(),
                ];
                match v.peindre(ui, id("menu objet"), super::volet::Ancre::Point(p), &l) {
                    Some(Issue::Choisi(0)) => self.duplique(),
                    Some(Issue::Choisi(3)) => self.supprime(),
                    Some(Issue::Choisi(k)) => self.ordonne(k == 1),
                    Some(Issue::Ferme) => {}
                    None => self.ouvert = Ouvert::Objet(v, p),
                }
            }
            Ouvert::Couleur(n) => self.nuancier(ui, n),
        }
    }
}

/// Un réglage du socle, posé sur une annotation qui le connaît.
fn applique(o: &mut Objet, c: Choix) {
    match (c, &mut o.corps) {
        (Choix::Sorte(v), Corps::Rectangle { r, plein, .. } | Corps::Ellipse { r, plein }) => {
            let (r, plein) = (*r, *plein);
            o.corps = match v {
                Sorte::Rectangle => Corps::Rectangle {
                    r,
                    plein,
                    arrondi: ARRONDI,
                },
                Sorte::Ellipse => Corps::Ellipse { r, plein },
                Sorte::Ligne => Corps::Ligne {
                    a: r.origine(),
                    b: pt(r.droite(), r.bas()),
                },
            };
        }
        (Choix::Sorte(v), Corps::Ligne { a, b }) if v != Sorte::Ligne => {
            let r = Rect::de_points(*a, *b);
            let r = rect(r.x, r.y, r.l.max(12.0), r.h.max(12.0));
            o.corps = match v {
                Sorte::Rectangle => Corps::Rectangle {
                    r,
                    plein: false,
                    arrondi: ARRONDI,
                },
                _ => Corps::Ellipse { r, plein: false },
            };
        }
        (Choix::Cache(v), Corps::Masque { cache, .. }) => *cache = v,
        (Choix::Ovale(v), Corps::Projecteur { ovale, .. }) => *ovale = v,
        (Choix::Style(v), Corps::Texte { style, .. }) => *style = v,
        (Choix::Taille(v), Corps::Texte { taille, .. }) => *taille = TAILLES_TEXTE[v as usize],
        (Choix::Taille(v), Corps::Numero { rayon, .. }) => *rayon = RAYONS_NUMERO[v as usize],
        (Choix::Taille(v), Corps::Masque { force, .. }) => *force = v,
        (Choix::Taille(v), _) => o.epaisseur = v,
        (Choix::Couleur(v), _) => o.couleur = v,
        (Choix::Opacite(v), _) => o.opacite = v,
        (Choix::Double(v), Corps::Fleche { double, .. }) => *double = v,
        (Choix::Plein(v), Corps::Rectangle { plein, .. } | Corps::Ellipse { plein, .. }) => {
            *plein = v
        }
        (Choix::Gras(v), Corps::Texte { gras, .. }) => *gras = v,
        _ => {}
    }
}

/// L'octet du texte sous un point de l'image.
fn octet_sous(ui: &Ui, o: &Objet, p: Pt) -> Option<usize> {
    let Corps::Texte {
        en, taille, style, ..
    } = &o.corps
    else {
        return None;
    };
    let (m, _) = rendu::mesure(ui.f, o)?;
    let (mx, my) = if *style == StyleTexte::Etiquette {
        rendu::marges_etiquette(*taille)
    } else {
        (0.0, 0.0)
    };
    Some(m.octet_en(p.x - en.x - mx, p.y - en.y - my))
}

fn curseur_bord(b: (i8, i8)) -> Curseur {
    match b {
        (0, _) => Curseur::NordSud,
        (_, 0) => Curseur::EstOuest,
        (-1, -1) | (1, 1) => Curseur::NoSe,
        _ => Curseur::NeSo,
    }
}
