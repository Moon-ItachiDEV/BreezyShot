//! Historique : les captures gardées, jour par jour, avec les gestes au survol.

use super::cadre;
use super::vignettes::{self, Etat};
use super::volet::{Ancre, Issue, Ligne, Volet};
use crate::anim::{borne, Ressort};
use crate::app::{Geste, Msg};
use crate::composants::{Fond, Genre, T_CORPS, T_FORT, T_PETIT, T_SOUS_TITRE};
use crate::geo::{pt, rect, Affine, Rect};
use crate::icones::Icone;
use crate::modele::fichiers::Recent;
use crate::modele::temps;
use crate::pixels::Image;
use crate::ui::{id, Curseur, Touche, Ui};

pub const TAILLE: (f32, f32) = (860.0, 600.0);
pub const MINIMUM: (f32, f32) = (500.0, 380.0);
/// Taille des aperçus gardés sur le disque.
pub const APERCU: (u32, u32) = (520, 340);
const MARGE: f32 = 28.0;
const ECART: f32 = 18.0;
const CARTE_MIN: f32 = 212.0;
const LEGENDE: f32 = 30.0;
const TITRE_JOUR: f32 = 38.0;
const ANNULER_S: f64 = 5.0;
const HAUT: f32 = cadre::HAUTEUR;

struct Element {
    r: Recent,
    /// L'image, et la même très floue qui remplit la carte autour d'elle.
    apercu: Option<(Image, Image)>,
    demande: bool,
    venue: f64,
    etat: Option<(Etat, f64)>,
}

#[derive(Default)]
pub struct Historique {
    elements: Vec<Element>,
    lue: bool,
    choisi: Option<String>,
    /// Supprimées, mais encore rattrapables.
    jetees: Vec<String>,
    depuis: f64,
    menu: Option<(Volet, Ancre)>,
    confirme: bool,
    hauteur: f32,
    colonnes: usize,
}

impl Historique {
    pub fn new() -> Historique {
        Historique::default()
    }

    /// La liste relue ; les aperçus déjà là restent.
    pub fn change(&mut self, l: Vec<Recent>) {
        self.lue = true;
        let mut avant: std::collections::HashMap<String, Element> =
            std::mem::take(&mut self.elements)
                .into_iter()
                .map(|e| (e.r.nom.clone(), e))
                .collect();
        self.elements = l
            .into_iter()
            .map(|r| {
                avant.remove(&r.nom).unwrap_or(Element {
                    r,
                    apercu: None,
                    demande: false,
                    venue: 0.0,
                    etat: None,
                })
            })
            .collect();
        self.jetees
            .retain(|n| self.elements.iter().any(|e| e.r.nom == *n));
    }

    pub fn apercu(&mut self, nom: &str, i: Option<Image>, temps: f64) {
        if let Some(e) = self.elements.iter_mut().find(|e| e.r.nom == nom) {
            match i {
                Some(i) => {
                    let fond = vignettes::floue(&i);
                    e.apercu = Some((i, fond));
                    e.venue = temps;
                }
                // Illisible : la carte reste vide, elle n'est pas redemandée.
                None => e.demande = true,
            }
        }
    }
    pub fn dit(&mut self, nom: &str, etat: Etat, temps: f64) {
        if let Some(e) = self.elements.iter_mut().find(|e| e.r.nom == nom) {
            e.etat = Some((etat, temps));
        }
    }
    #[cfg(test)]
    pub fn etat(&self, nom: &str) -> Option<Etat> {
        let e = self.elements.iter().find(|e| e.r.nom == nom)?;
        e.etat.map(|e| e.0)
    }
    pub fn image(&self, nom: &str) -> Option<Image> {
        self.elements
            .iter()
            .find(|e| e.r.nom == nom)?
            .apercu
            .as_ref()
            .map(|a| a.0.clone())
    }
    /// Ce qui attendait encore d'être rattrapé part pour de bon.
    pub fn vide_corbeille(&mut self) -> Vec<String> {
        let j = std::mem::take(&mut self.jetees);
        self.elements.retain(|e| !j.contains(&e.r.nom));
        j
    }

    fn jette(&mut self, ui: &Ui, nom: String) {
        // Le clavier continue sur la voisine.
        if self.choisi.as_ref() == Some(&nom) {
            let l: Vec<&str> = self.montrees().map(|e| e.r.nom.as_str()).collect();
            let i = l.iter().position(|n| *n == nom).unwrap_or(0);
            self.choisi = l
                .get(i + 1)
                .or(i.checked_sub(1).and_then(|i| l.get(i)))
                .map(|n| n.to_string());
        }
        self.jetees.push(nom);
        self.depuis = ui.e.temps;
    }
    fn montrees(&self) -> impl Iterator<Item = &Element> {
        self.elements
            .iter()
            .filter(|e| !self.jetees.contains(&e.r.nom))
    }

    pub fn peindre(&mut self, ui: &mut Ui) {
        let th = ui.th.clone();
        ui.t.remplir(rect(0.0, 0.0, ui.l, ui.h), th.contenu);
        let bas = rect(0.0, HAUT, ui.l, ui.h - HAUT);
        let inerte = self.confirme;
        if inerte {
            ui.inerte_debut();
        }
        if self.lue && self.montrees().next().is_none() {
            self.rien(ui, bas);
        } else {
            self.grille(ui, bas);
        }
        if inerte {
            ui.inerte_fin();
        }

        // La barre de titre passe au-dessus de ce qui défile.
        let i = id("historique");
        let defil = ui.defil(i);
        ui.t.remplir(rect(0.0, 0.0, ui.l, HAUT), th.contenu);
        let f = borne(defil / 14.0);
        if f > 0.0 {
            ui.t.remplir(
                rect(0.0, HAUT - ui.px(), ui.l, ui.px()),
                th.carte_bord.alpha(f),
            );
        }
        let libre = cadre::titre(ui, "Historique", true);
        if self.montrees().next().is_some() {
            let b = rect(libre.droite() - 42.0, 8.0, 32.0, 32.0);
            let k = id("plus d'actions");
            let rep = ui.bouton_icone_si(k, b, Icone::Points, 17.0, Genre::Discret, true);
            if rep.clic {
                self.menu = Some((Volet::default(), Ancre::Droite(b)));
            }
        }
        self.corbeille(ui);
        if let Some((mut v, a)) = self.menu.take() {
            let l = [Ligne::de(Icone::Supprimer, "Tout effacer").danger()];
            match v.peindre(ui, id("menu de l'historique"), a, &l) {
                Some(Issue::Choisi(_)) => self.confirme = true,
                Some(Issue::Ferme) => {}
                None => self.menu = Some((v, a)),
            }
        }
        self.question(ui);
        if ui.touche(Touche::Echap) {
            ui.dire(Msg::Ferme);
        }
    }

    fn rien(&self, ui: &mut Ui, r: Rect) {
        let th = ui.th.clone();
        let a = ui
            .anim_de(id("rien"), 0.0, 1.0, Ressort::BRISE)
            .clamp(0.0, 1.0);
        let c = pt(r.centre().x, r.centre().y - 26.0);
        ui.t.disque(c, 34.0, th.survol.alpha(a));
        ui.t.icone(Icone::Historique, c, 30.0, th.texte3.alpha(a));
        ui.texte(
            rect(r.x, c.y + 48.0, r.l, 28.0),
            "Aucune capture",
            T_SOUS_TITRE.centre(),
            th.texte2.alpha(a),
        );
    }

    // ------------------------------------------------------------ grille

    fn grille(&mut self, ui: &mut Ui, vue: Rect) {
        let th = ui.th.clone();
        let l = ui.l - 2.0 * MARGE;
        let n = (((l + ECART) / (CARTE_MIN + ECART)) as usize).clamp(1, 8);
        self.colonnes = n;
        let lc = (l - (n - 1) as f32 * ECART) / n as f32;
        let hc = (lc * 0.64).round();
        let ici = temps::maintenant();

        // La place de chacune, et les titres de jour.
        let mut places: Vec<(usize, Rect)> = Vec::new();
        let mut jours: Vec<(String, f32)> = Vec::new();
        let (mut y, mut col) = (HAUT + 6.0, 0usize);
        let mut jour = String::new();
        for (i, e) in self.elements.iter().enumerate() {
            if self.jetees.contains(&e.r.nom) {
                continue;
            }
            let j = temps::jour_dit(e.r.ms, ici);
            if j != jour {
                if col > 0 {
                    y += hc + LEGENDE;
                    col = 0;
                }
                if !jours.is_empty() {
                    y += 10.0;
                }
                jours.push((j.clone(), y));
                y += TITRE_JOUR;
                jour = j;
            }
            places.push((i, rect(MARGE + col as f32 * (lc + ECART), y, lc, hc)));
            col += 1;
            if col == n {
                col = 0;
                y += hc + LEGENDE;
            }
        }
        if col > 0 {
            y += hc + LEGENDE;
        }
        let contenu = y - HAUT + 18.0;
        self.hauteur = contenu;
        self.clavier(ui, &places, vue);

        let i = id("historique");
        let defil = ui.defile(i, vue, contenu);
        for (t, y) in &jours {
            if y + TITRE_JOUR > vue.y + defil && *y < vue.bas() + defil {
                ui.texte(
                    rect(MARGE, *y, l, TITRE_JOUR - 8.0),
                    t,
                    T_SOUS_TITRE,
                    th.texte,
                );
            }
        }
        let depuis = ui.age(id("ouverture"));
        for (rang, (n, r)) in places.iter().enumerate() {
            let montre = r.bas() + LEGENDE > vue.y + defil - 40.0 && r.y < vue.bas() + defil + 40.0;
            let pres =
                r.bas() > vue.y + defil - 1.5 * vue.h && r.y < vue.bas() + defil + 1.5 * vue.h;
            let e = &mut self.elements[*n];
            if !pres {
                // Loin de l'œil, l'image rend sa mémoire.
                e.apercu = None;
                e.demande = false;
                continue;
            }
            if e.apercu.is_none() && !e.demande {
                e.demande = true;
                ui.dire(Msg::Apercu(e.r.nom.clone()));
            }
            if montre {
                let retard = (rang as f32 * 0.022).min(0.30);
                let a = if th.anime {
                    super::etape(depuis, retard, 0.26)
                } else {
                    1.0
                };
                ui.anime |= a < 1.0;
                self.carte(ui, *n, *r, ici, a);
            }
        }
        ui.fin_defile(i, vue, contenu);
    }

    fn clavier(&mut self, ui: &mut Ui, places: &[(usize, Rect)], vue: Rect) {
        if self.menu.is_some() || self.confirme {
            return;
        }
        let nom = |i: usize| self.elements[places[i].0].r.nom.clone();
        let ici = self
            .choisi
            .as_ref()
            .and_then(|c| (0..places.len()).find(|i| nom(*i) == *c));
        let mut vers = None;
        for (t, d) in [
            (Touche::Gauche, -1i32),
            (Touche::Droite, 1),
            (Touche::Haut, 0),
            (Touche::Bas, 0),
        ] {
            if !ui.touche(t) {
                continue;
            }
            vers = Some(match (ici, d) {
                (None, _) => 0,
                (Some(i), 0) => {
                    // La plus proche de la rangée voisine.
                    let r = places[i].1;
                    let haut = t == Touche::Haut;
                    (0..places.len())
                        .filter(|j| {
                            if haut {
                                places[*j].1.y < r.y
                            } else {
                                places[*j].1.y > r.y
                            }
                        })
                        .min_by_key(|j| {
                            let q = places[*j].1;
                            (((q.y - r.y).abs() * 4.0) as i32, (q.x - r.x).abs() as i32)
                        })
                        .unwrap_or(i)
                }
                (Some(i), d) => (i as i32 + d).clamp(0, places.len() as i32 - 1) as usize,
            });
        }
        if ui.touche(Touche::Debut) {
            vers = Some(0);
        }
        if ui.touche(Touche::Fin) {
            vers = Some(places.len().saturating_sub(1));
        }
        if let Some(v) = vers.filter(|v| *v < places.len()) {
            self.choisi = Some(nom(v));
            let r = places[v].1;
            ui.defile_montre(
                id("historique"),
                r.y - vue.y - TITRE_JOUR,
                r.bas() - vue.y + LEGENDE,
                vue.h,
            );
        }
        let Some(c) = self
            .choisi
            .clone()
            .filter(|_| ici.is_some() || vers.is_some())
        else {
            return;
        };
        for (fait, g) in [
            (
                !ui.m.focus_visible && ui.touche(Touche::Entree),
                Geste::Annoter,
            ),
            (ui.raccourci('C', false), Geste::Copier),
            (ui.raccourci('S', false), Geste::Enregistrer),
            (
                ui.touche(Touche::Suppr) || ui.touche(Touche::Retour),
                Geste::Supprimer,
            ),
        ] {
            if fait {
                self.fait(ui, c.clone(), g);
            }
        }
    }

    fn fait(&mut self, ui: &mut Ui, nom: String, g: Geste) {
        if g == Geste::Supprimer {
            self.jette(ui, nom);
        } else {
            ui.dire(Msg::Garde(nom, g));
        }
    }

    fn carte(&mut self, ui: &mut Ui, n: usize, but: Rect, ici: i64, a: f32) {
        let th = ui.th.clone();
        let t = ui.e.temps;
        let e = &self.elements[n];
        let nom = e.r.nom.clone();
        let i = |x: &'static str| id((nom.as_str(), x));
        let r = ui.anim_rect(i("place"), but, Ressort::SOUPLE);
        let choisi = self.choisi.as_ref() == Some(&nom);
        ui.t.groupe(a, r.gonfle(40.0));
        ui.decale(0.0, 12.0 * (1.0 - a));
        let rep = ui.zone_curseur(i("carte"), r, Curseur::Fleche);
        let dedans =
            ui.souris().is_some_and(|s| r.contient(s)) && self.menu.is_none() && !self.confirme;
        let s = ui
            .oui(i("survol"), dedans, Ressort::de(0.22, 0.0))
            .clamp(0.0, 1.0);
        match &e.apercu {
            Some((image, fond)) => {
                let v = if th.anime {
                    borne((t - e.venue) as f32 / 0.16)
                } else {
                    1.0
                };
                ui.anime |= v < 1.0;
                if v < 1.0 {
                    ui.t.arrondi(r, 10.0, th.champ);
                }
                ui.t.groupe(v, r.gonfle(40.0));
                vignettes::dessine(ui, r, 10.0, 1.0 + 0.02 * s, 0.35 + 0.5 * s, image, fond);
                vignettes::arete(ui, r, 10.0, 0.8);
                ui.t.fin_groupe();
            }
            None => ui.t.arrondi(r, 10.0, th.champ),
        }
        let o = ui.oui(i("choisi"), choisi, Ressort::VIF);
        if o > 0.01 {
            ui.t.bord(r.gonfle(4.0), 14.0, 2.0, th.accent.alpha(o));
        }
        vignettes::mot(ui, i("mot"), r, e.etat);
        ui.texte(
            rect(r.x + 3.0, r.bas() + 5.0, r.l - 6.0, 20.0),
            &temps::moment(e.r.ms, ici),
            T_PETIT,
            th.texte2,
        );
        let mut fait = None;
        if s > 0.01 {
            fait = self.gestes(ui, &nom, r, s);
        }
        ui.fin_decale();
        ui.t.fin_groupe();

        if rep.debut {
            self.choisi = Some(nom.clone());
        }
        if rep.tire.is_some() {
            ui.m.actif = None;
            fait = Some(Geste::Glisser);
        }
        if rep.double {
            fait = Some(Geste::Annoter);
        }
        if let Some(g) = fait {
            self.fait(ui, nom, g);
        }
    }

    /// Pastille de gestes en bas de la carte.
    fn gestes(&self, ui: &mut Ui, nom: &str, r: Rect, s: f32) -> Option<Geste> {
        const G: [(Geste, Icone, &str); 5] = [
            (Geste::Copier, Icone::Copier, "Copier"),
            (Geste::Enregistrer, Icone::Enregistrer, "Enregistrer"),
            (Geste::Annoter, Icone::Annoter, "Annoter"),
            (Geste::Epingler, Icone::Epingler, "Épingler"),
            (Geste::Supprimer, Icone::Supprimer, "Supprimer"),
        ];
        let l = G.len() as f32 * 34.0 + 8.0;
        let p = rect(
            r.centre().x - l / 2.0,
            r.bas() - 42.0 - 10.0 + 8.0 * (1.0 - s),
            l,
            40.0,
        );
        ui.t.groupe(s, p.gonfle(30.0));
        if s < 0.5 {
            ui.inerte_debut();
        }
        ui.panneau(p, 13.0, Fond::Plein);
        let mut fait = None;
        let mut bulles = Vec::new();
        for (n, (g, icone, texte)) in G.iter().enumerate() {
            let b = rect(p.x + 4.0 + n as f32 * 34.0 + 1.0, p.y + 4.0, 32.0, 32.0);
            let k = id((nom, *texte));
            let rep = ui.bouton_icone_si(k, b, *icone, 17.0, Genre::Discret, true);
            bulles.push((k, rep.survol, b, *texte));
            if rep.clic {
                fait = Some(*g);
            }
        }
        if s < 0.5 {
            ui.inerte_fin();
        }
        ui.t.fin_groupe();
        for (k, survol, b, texte) in bulles {
            ui.bulle(k, survol, b, texte, true);
        }
        fait
    }

    // ------------------------------------------------------------ suppression

    fn corbeille(&mut self, ui: &mut Ui) {
        let th = ui.th.clone();
        let la = !self.jetees.is_empty();
        let a = ui.oui(id("corbeille"), la, Ressort::BRISE);
        if a < 0.01 {
            return;
        }
        let t = ui.e.temps;
        let n = self.jetees.len();
        let texte = if n > 1 {
            format!("{n} captures supprimées")
        } else {
            "Capture supprimée".into()
        };
        let lt = ui.largeur(&texte, T_CORPS);
        let lb = ui.largeur("Annuler", T_FORT) + 22.0;
        let l = lt + lb + 30.0;
        let p = rect(
            (ui.l - l) / 2.0,
            ui.h - 24.0 - 44.0 + 30.0 * (1.0 - a),
            l,
            44.0,
        );
        ui.t.groupe(borne(a), p.gonfle(40.0));
        ui.couche_debut();
        ui.zone(id("corbeille fond"), p);
        ui.panneau(p, 14.0, Fond::Plein);
        ui.texte(
            rect(p.x + 16.0, p.y, lt + 4.0, p.h),
            &texte,
            T_CORPS,
            th.texte,
        );
        let b = rect(p.droite() - lb - 7.0, p.y + 7.0, lb, 30.0);
        let annule = ui
            .bouton(id("rattraper"), b, "Annuler", None, Genre::Discret)
            .clic;
        if la {
            let reste = 1.0 - borne(((t - self.depuis) / ANNULER_S) as f32);
            ui.coupe(p, 14.0);
            ui.t.remplir(
                rect(p.x, p.bas() - 2.5, p.l * reste, 2.5),
                th.accent.alpha(0.9),
            );
            ui.fin_coupe();
            if annule || ui.raccourci('Z', false) {
                self.jetees.clear();
            } else if t - self.depuis >= ANNULER_S {
                for n in self.vide_corbeille() {
                    ui.dire(Msg::Garde(n, Geste::Supprimer));
                }
            } else {
                ui.reveille_dans(if th.anime {
                    1.0 / 30.0
                } else {
                    (ANNULER_S - (t - self.depuis)) as f32
                });
            }
        }
        ui.couche_fin();
        ui.t.fin_groupe();
    }

    fn question(&mut self, ui: &mut Ui) {
        let a = ui.oui(id("question"), self.confirme, Ressort::de(0.26, 0.10));
        if a < 0.01 {
            return;
        }
        let th = ui.th.clone();
        ui.couche_debut();
        let tout = rect(0.0, 0.0, ui.l, ui.h);
        let dehors = ui.zone(id("question fond"), tout).debut;
        ui.t.remplir(tout, crate::couleur::NOIR.alpha(0.28 * borne(a)));
        let p = Rect::autour(tout.centre(), 344.0, 148.0);
        ui.t.groupe(borne(a), p.gonfle(60.0));
        ui.t.pousse(Affine::autour(p.centre(), 0.94 + 0.06 * a, 0.0));
        ui.zone(id("question carte"), p);
        ui.panneau(p, 16.0, Fond::Plein);
        let n = self.montrees().count();
        let texte = if n > 1 {
            format!("Effacer les {n} captures ?")
        } else {
            "Effacer la capture ?".into()
        };
        ui.texte(
            rect(p.x, p.y + 30.0, p.l, 28.0),
            &texte,
            T_SOUS_TITRE.centre(),
            th.texte,
        );
        let l = (p.l - 40.0 - 10.0) / 2.0;
        let y = p.bas() - 20.0 - 36.0;
        let non = ui
            .bouton(
                id("question non"),
                rect(p.x + 20.0, y, l, 36.0),
                "Annuler",
                None,
                Genre::Leve,
            )
            .clic;
        let oui = ui
            .bouton(
                id("question oui"),
                rect(p.x + 30.0 + l, y, l, 36.0),
                "Tout effacer",
                None,
                Genre::Danger,
            )
            .clic;
        ui.t.retire();
        ui.t.fin_groupe();
        if self.confirme {
            if oui {
                self.confirme = false;
                self.jetees.clear();
                self.elements.clear();
                ui.dire(Msg::ToutEffacer);
            } else if non || dehors || ui.touche(Touche::Echap) {
                self.confirme = false;
            }
        }
        ui.couche_fin();
    }
}
