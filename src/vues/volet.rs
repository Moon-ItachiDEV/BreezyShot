//! Petit menu ouvert dans une fenêtre : la surbrillance glisse, le clavier suit.

use super::Glisse;
use crate::anim::Ressort;
use crate::composants::T_CORPS;
use crate::geo::{pt, rect, Affine, Pt, Rect};
use crate::icones::Icone;
use crate::ui::{id, Id, Touche, Ui};

const LIGNE: f32 = 34.0;
const FILET: f32 = 9.0;
const BORD: f32 = 5.0;

#[derive(Clone, Default)]
pub struct Ligne {
    pub icone: Option<Icone>,
    pub texte: String,
    /// Le choix en cours.
    pub coche: bool,
    pub danger: bool,
    /// Un filet au-dessus.
    pub filet: bool,
    /// Fermé sans licence : la ligne y mène.
    pub pro: bool,
}
impl Ligne {
    pub fn de(icone: Icone, texte: &str) -> Ligne {
        Ligne {
            icone: Some(icone),
            texte: texte.into(),
            ..Ligne::default()
        }
    }
    pub fn danger(self) -> Ligne {
        Ligne {
            danger: true,
            ..self
        }
    }
    pub fn filet(self) -> Ligne {
        Ligne {
            filet: true,
            ..self
        }
    }
    pub fn pro(self, pro: bool) -> Ligne {
        Ligne { pro, ..self }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Issue {
    Choisi(usize),
    Ferme,
}

/// Où s'accroche le menu.
#[derive(Clone, Copy, Debug)]
pub enum Ancre {
    /// Sous ce bouton, aligné à sa droite ; au-dessus si la place manque.
    Droite(Rect),
    Gauche(Rect),
    Point(Pt),
}

#[derive(Default)]
pub struct Volet {
    survol: Glisse,
    clavier: Option<usize>,
    souris: Option<Pt>,
}

impl Volet {
    pub fn peindre(
        &mut self,
        ui: &mut Ui,
        cle: Id,
        ancre: Ancre,
        lignes: &[Ligne],
    ) -> Option<Issue> {
        let mut issue = None;
        let icones = lignes.iter().any(|l| l.icone.is_some());
        let coches = lignes.iter().any(|l| l.coche || l.pro);
        let large = lignes
            .iter()
            .map(|l| ui.largeur(&l.texte, T_CORPS))
            .fold(0.0, f32::max);
        let l = large
            + if icones { 42.0 } else { 14.0 }
            + if coches { 36.0 } else { 16.0 }
            + 2.0 * BORD;
        let l = match ancre {
            Ancre::Gauche(r) | Ancre::Droite(r) => l.max(r.l),
            Ancre::Point(_) => l.max(170.0),
        };
        let h = lignes
            .iter()
            .map(|l| LIGNE + if l.filet { FILET } else { 0.0 })
            .sum::<f32>()
            + 2.0 * BORD;
        let (x, haut, bas) = match ancre {
            Ancre::Droite(r) => (r.droite() - l, r.y, r.bas()),
            Ancre::Gauche(r) => (r.x, r.y, r.bas()),
            Ancre::Point(p) => (p.x, p.y, p.y),
        };
        let dessous = bas + 5.0 + h <= ui.h - 8.0 || haut - 5.0 - h < 8.0;
        let y = if dessous { bas + 5.0 } else { haut - 5.0 - h };
        let hv = h.min(ui.h - 16.0);
        let c =
            rect(ui.net(x), ui.net(y), l, hv).garde_dans(&rect(8.0, 8.0, ui.l - 16.0, ui.h - 16.0));

        ui.couche_debut();
        let dehors = ui.zone(id((cle, "dehors")), rect(0.0, 0.0, ui.l, ui.h));
        if dehors.debut || dehors.droit || ui.touche(Touche::Echap) {
            issue = Some(Issue::Ferme);
        }
        ui.couche_debut();
        ui.zone(id((cle, "panneau")), c);
        let n = lignes.len();
        if n > 0 {
            let ici = self.clavier.or(lignes.iter().position(|l| l.coche));
            if ui.touche(Touche::Bas) {
                self.clavier = Some(ici.map_or(0, |i| (i + 1) % n));
            }
            if ui.touche(Touche::Haut) {
                self.clavier = Some(ici.map_or(n - 1, |i| (i + n - 1) % n));
            }
        }
        if ui.e.souris != self.souris {
            self.souris = ui.e.souris;
            self.clavier = None;
        }
        let valide = ui.touche(Touche::Entree) || ui.touche(Touche::Espace);
        let p = ui.anim_de(id((cle, "p")), 0.0, 1.0, Ressort::de(0.22, 0.12));
        let th = ui.th.clone();
        let coin = pt(
            if matches!(ancre, Ancre::Droite(_)) {
                c.droite()
            } else {
                c.x
            },
            if dessous { c.y } else { c.bas() },
        );
        ui.t.groupe(p.clamp(0.0, 1.0), c.gonfle(60.0));
        ui.t.pousse(Affine::autour(coin, 0.95 + 0.05 * p, 0.0));
        ui.panneau(c, 12.0, crate::composants::Fond::Plein);
        ui.defile(id((cle, "liste")), c, h);
        let mut y = c.y + BORD;
        let mut cible = None;
        let mut places = Vec::with_capacity(n);
        for (i, ligne) in lignes.iter().enumerate() {
            if ligne.filet {
                ui.filet(c.x + 12.0, y + FILET / 2.0, c.l - 24.0);
                y += FILET;
            }
            let r = rect(c.x + BORD, y, c.l - 2.0 * BORD, LIGNE);
            y += LIGNE;
            places.push(r);
            let rep = ui.zone(id((cle, i)), r);
            if self.clavier == Some(i) || (rep.survol && self.clavier.is_none()) {
                cible = Some((i, r));
                // Le bouton qui a ouvert le menu peut être relâché sur une ligne.
                if rep.clic || valide {
                    issue = Some(Issue::Choisi(i));
                }
            }
        }
        let (rs, a) = self
            .survol
            .suit(ui, id((cle, "survol")), cible.map(|c| c.1));
        let danger = cible.is_some_and(|c| lignes[c.0].danger);
        let teinte = if danger {
            th.danger.alpha(0.12)
        } else {
            th.survol.alpha(1.15)
        };
        ui.t.arrondi(rs, 8.0, teinte.alpha(a));
        for (ligne, r) in lignes.iter().zip(&places) {
            let encre = match ligne {
                Ligne { danger: true, .. } => th.danger,
                Ligne { pro: true, .. } => th.texte2,
                _ => th.texte,
            };
            let mut x = r.x + 11.0;
            if let Some(ic) = ligne.icone {
                ui.t.icone(
                    ic,
                    pt(r.x + 19.0, r.centre().y),
                    17.0,
                    if ligne.danger { encre } else { th.texte2 },
                );
                x = r.x + 38.0;
            }
            ui.texte(
                rect(x, r.y, r.droite() - x, r.h),
                &ligne.texte,
                T_CORPS,
                encre,
            );
            if ligne.pro {
                let l = ui.largeur("Pro", crate::composants::T_PRO) + 13.0;
                ui.pastille_pro(r.droite() - 8.0 - l, r.centre().y);
            }
            if ligne.coche {
                ui.t.icone(
                    Icone::Coche,
                    pt(r.droite() - 17.0, r.centre().y),
                    16.0,
                    th.accent_texte,
                );
            }
        }
        ui.fin_defile(id((cle, "liste")), c, h);
        ui.t.retire();
        ui.t.fin_groupe();
        ui.couche_fin();
        ui.couche_fin();
        issue
    }
}
