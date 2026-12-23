//! Menu de l'icône de la zone de notification : une liste, les raccourcis à droite.

use super::{Glisse, Presence};
use crate::anim::Ressort;
use crate::app::Msg;
use crate::composants::{T_CORPS, T_PETIT};
use crate::geo::{pt, rect, Affine, Rect};
use crate::modele::action::Action;
use crate::pixels::Image;
use crate::ui::{id, Curseur, Touche, Ui};

pub const MARGE: f32 = 40.0;
const LIGNE: f32 = 34.0;
const FILET: f32 = 11.0;
const BORD: f32 = 6.0;
const LARGEUR: f32 = 316.0;

/// Une ligne, ou un filet entre deux groupes.
pub type Ligne = Option<(Action, String)>;

pub struct Menu {
    pub lignes: Vec<Ligne>,
    pub fond: Option<Image>,
    pub presence: Presence,
    /// Le menu pousse depuis ce coin : (droite, bas) vrais si l'icône est de ce côté.
    pub ancre: (bool, bool),
    survol: Glisse,
    clavier: Option<usize>,
    souris: Option<crate::geo::Pt>,
    choisi: bool,
}

pub fn taille(lignes: &[Ligne]) -> (f32, f32) {
    let h: f32 = lignes
        .iter()
        .map(|l| if l.is_some() { LIGNE } else { FILET })
        .sum();
    (LARGEUR + 2.0 * MARGE, h + 2.0 * BORD + 2.0 * MARGE)
}

impl Menu {
    pub fn new(lignes: Vec<Ligne>, ancre: (bool, bool)) -> Menu {
        Menu {
            lignes,
            fond: None,
            presence: Presence::default(),
            ancre,
            survol: Glisse::default(),
            clavier: None,
            souris: None,
            choisi: false,
        }
    }

    fn bouge(&mut self, d: i32) {
        let n = self.lignes.len() as i32;
        let mut i = match self.clavier {
            Some(i) => i as i32 + d,
            None if d > 0 => 0,
            None => n - 1,
        };
        for _ in 0..n {
            i = i.rem_euclid(n);
            if self.lignes[i as usize].is_some() {
                self.clavier = Some(i as usize);
                return;
            }
            i += d;
        }
    }

    pub fn peindre(&mut self, ui: &mut Ui) {
        let t = ui.e.temps;
        let p = self.presence.joue(ui);
        if ui.touche(Touche::Echap) {
            self.presence.sort(t);
        }
        if ui.touche(Touche::Bas) {
            self.bouge(1);
        }
        if ui.touche(Touche::Haut) {
            self.bouge(-1);
        }
        if ui.touche(Touche::Debut) {
            self.clavier = None;
            self.bouge(1);
        }
        if ui.touche(Touche::Fin) {
            self.clavier = None;
            self.bouge(-1);
        }
        if ui.e.souris != self.souris {
            self.souris = ui.e.souris;
            self.clavier = None;
        }
        let valide = ui.touche(Touche::Entree) || ui.touche(Touche::Espace);
        let th = ui.th.clone();
        let c = rect(MARGE, MARGE, ui.l - 2.0 * MARGE, ui.h - 2.0 * MARGE);
        let coin = pt(
            if self.ancre.0 { c.droite() } else { c.x },
            if self.ancre.1 { c.bas() } else { c.y },
        );
        ui.t.groupe(p.clamp(0.0, 1.0), rect(0.0, 0.0, ui.l, ui.h));
        ui.t.pousse(Affine::autour(coin, 0.94 + 0.06 * p, 0.0));
        let vf = ui.oui(id("fond"), self.fond.is_some(), Ressort::de(0.25, 0.0));
        ui.panneau_fondu(c, 14.0, &self.fond, vf);
        ui.solide(c);

        let mut y = c.y + BORD;
        let mut cible: Option<Rect> = None;
        let mut places = Vec::new();
        for (i, l) in self.lignes.iter().enumerate() {
            if l.is_none() {
                places.push(rect(c.x + 14.0, y, c.l - 28.0, FILET));
                y += FILET;
                continue;
            }
            let r = rect(c.x + BORD, y, c.l - 2.0 * BORD, LIGNE);
            places.push(r);
            y += LIGNE;
            let rep = ui.zone_curseur(id(("l", i)), r, Curseur::Fleche);
            if self.clavier == Some(i) || (rep.survol && self.clavier.is_none()) {
                cible = Some(r);
                if rep.clic || valide {
                    self.choisi = true;
                }
            }
        }
        let (rs, a) = self.survol.suit(ui, id("survol"), cible);
        ui.t.arrondi(rs, 8.0, th.survol.alpha(a * 1.15));
        for (i, (l, r)) in self.lignes.iter().zip(&places).enumerate() {
            let Some((action, raccourci)) = l else {
                ui.filet(r.x, r.centre().y, r.l);
                continue;
            };
            let sur = cible == Some(*r);
            let s = ui.oui(id(("s", i)), sur, Ressort::VIF);
            ui.t.icone(
                action.icone(),
                pt(r.x + 20.0, r.centre().y),
                18.0,
                th.texte2.vers(th.texte, 0.35 + 0.65 * s),
            );
            let texte = rect(r.x + 41.0, r.y, r.l - 130.0, r.h);
            ui.texte(texte, action.nom_menu(), T_CORPS, th.texte);
            if !raccourci.is_empty() {
                let l = ui.largeur(raccourci, T_PETIT);
                ui.texte(
                    rect(r.droite() - l - 11.0, r.y, l + 2.0, r.h),
                    raccourci,
                    T_PETIT,
                    th.texte3,
                );
            }
            if sur && self.choisi && !self.presence.part() {
                self.presence.sort(t);
                ui.dire(Msg::Lance(*action));
            }
        }
        ui.t.retire();
        ui.t.fin_groupe();
    }
}
