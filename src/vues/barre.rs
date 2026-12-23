//! Barre de capture « Galet » : des pictogrammes, le nom au survol, le retardateur dans la carte.

use super::{Glisse, Presence};
use crate::anim::Ressort;
use crate::app::Msg;
use crate::composants::T_CORPS;
use crate::geo::{pt, rect, Affine, Pt, Rect};
use crate::icones::Icone;
use crate::modele::action::Action;
use crate::modele::reglages::RETARDS;
use crate::pixels::Image;
use crate::texte::Style;
use crate::ui::{id, Curseur, Touche, Ui};

const MARGE: f32 = 56.0;
pub const HAUT: f32 = 14.0;
const BOUTON: f32 = 44.0;
const PAS: f32 = 46.0;
const FILET: f32 = 17.0;
const BORD: f32 = 7.0;
const HAUTEUR: f32 = 58.0;
const ETAGE: f32 = 47.0;

#[derive(Clone, Copy, PartialEq)]
enum Bouton {
    Fait(Action),
    Retard,
}
use Bouton::*;

const GROUPES: [&[Bouton]; 3] = [
    &[
        Fait(Action::Zone),
        Fait(Action::PleinEcran),
        Fait(Action::Fenetre),
        Fait(Action::Pipette),
        Retard,
    ],
    &[
        Fait(Action::Defilante),
        Fait(Action::Video),
        Fait(Action::Gif),
    ],
    &[Fait(Action::Reglages)],
];

fn largeur() -> f32 {
    let n: usize = GROUPES.iter().map(|g| g.len()).sum();
    2.0 * BORD + n as f32 * PAS - 2.0 + (GROUPES.len() - 1) as f32 * FILET
}

/// Taille de la fenêtre, ombre et étiquette comprises.
pub fn taille() -> (f32, f32) {
    (largeur() + 2.0 * MARGE, HAUT + HAUTEUR + ETAGE + 90.0)
}

#[derive(Default)]
pub struct Barre {
    pub pro: bool,
    pub retard: u32,
    pub fond: Option<Image>,
    pub presence: Presence,
    etage: bool,
    plie_a: Option<f64>,
    survol: Glisse,
    nom: Option<(&'static str, f32)>,
    choisi: bool,
}

impl Barre {
    pub fn new(pro: bool, retard: u32) -> Barre {
        Barre {
            pro,
            retard,
            ..Barre::default()
        }
    }

    pub fn peindre(&mut self, ui: &mut Ui) {
        let t = ui.e.temps;
        let p = self.presence.joue(ui);
        // Un clic de cette passe peut la faire partir : ce qui s'ouvre ici se ferme en bas.
        let inerte = self.presence.part();
        if inerte {
            ui.inerte_debut();
        }
        if ui.touche(Touche::Echap) {
            if self.etage {
                self.etage = false;
            } else {
                self.presence.sort(t);
            }
        }
        if self.plie_a.is_some_and(|p| t >= p) {
            self.etage = false;
            self.plie_a = None;
        } else if let Some(p) = self.plie_a {
            ui.reveille_dans((p - t) as f32);
        }
        // Les flèches vont d'un bouton à l'autre comme Tab.
        for (touche, maj) in [(Touche::Droite, false), (Touche::Gauche, true)] {
            if !self.etage && ui.touche(touche) {
                ui.focus_suivant(maj);
            }
        }

        let th = ui.th.clone();
        let e = ui.oui(id("etage"), self.etage, Ressort::de(0.26, 0.08));
        let c = rect(MARGE, HAUT, largeur(), HAUTEUR + ETAGE * e.max(0.0));
        let a = p.clamp(0.0, 1.0);
        ui.t.groupe(a, rect(0.0, 0.0, ui.l, ui.h));
        ui.t.pousse(
            Affine::autour(pt(c.centre().x, c.y), 0.94 + 0.06 * p, 0.0)
                .puis(Affine::deplace(0.0, -16.0 * (1.0 - p))),
        );
        let vf = ui.oui(id("fond"), self.fond.is_some(), Ressort::de(0.25, 0.0));
        ui.panneau_fondu(c, 20.0, &self.fond, vf);
        ui.solide(c);

        let mut x = c.x + BORD;
        let mut survole: Option<(Rect, &'static str)> = None;
        let mut rects = Vec::new();
        for (g, groupe) in GROUPES.iter().enumerate() {
            if g > 0 {
                ui.filet_v(x + FILET / 2.0 - 1.0, c.y + 17.0, HAUTEUR - 34.0);
                x += FILET;
            }
            for b in groupe.iter() {
                rects.push((*b, rect(x, c.y + BORD, BOUTON, BOUTON)));
                x += PAS;
            }
        }
        let mut reps = Vec::new();
        for (b, r) in &rects {
            let nom = match b {
                Fait(a) => a.nom(),
                Retard => "Retardateur",
            };
            let rep = ui.zone_clavier(
                id(("b", nom)),
                rect(r.x - 1.0, r.y - BORD, PAS, HAUTEUR),
                Curseur::Fleche,
            );
            if rep.survol || (rep.focus && ui.m.focus_visible) {
                survole = Some((*r, nom));
            }
            reps.push(rep);
        }
        let (rs, as_) = self.survol.suit(ui, id("survol"), survole.map(|s| s.0));
        ui.t.arrondi(rs, 13.0, th.survol.alpha(as_ * 1.15));

        let mut puce = None;
        for (i, ((b, r), rep)) in rects.iter().zip(&reps).enumerate() {
            let zi = id(("k", i));
            let verrou = matches!(b, Fait(a) if a.pro()) && !self.pro;
            let age = ui.age(id("naissance"));
            let v = super::etape(age, 0.02 + i as f32 * 0.012, 0.22);
            let v = if th.anime { v } else { 1.0 };
            if v < 1.0 {
                ui.anime = true;
            }
            let k = ui.anim(
                zi,
                if rep.tenu && rep.survol { 0.86 } else { 1.0 },
                Ressort::TOUCHE,
            );
            let mut m = r.centre();
            m.y += 5.0 * (1.0 - v);
            let coul = th.texte.alpha(v * if verrou { 0.36 } else { 1.0 });
            ui.t.pousse(Affine::autour(m, k * (0.86 + 0.14 * v), 0.0));
            match b {
                Fait(a) => ui.t.icone(a.icone(), m, 22.0, coul),
                Retard if self.retard > 0 => self.cadran(ui, m, v),
                Retard => ui.t.icone(Icone::Retardateur, m, 22.0, coul),
            }
            ui.t.retire();
            ui.anneau(rep, *r, 13.0);
            if verrou && *b == Fait(Action::Video) {
                puce = Some(*r);
            }
            if rep.clic && !self.choisi {
                match b {
                    Retard => self.etage = !self.etage,
                    Fait(_) if verrou => {
                        self.choisi = true;
                        self.presence.sort(t);
                        ui.dire(Msg::OuvreLicence);
                    }
                    Fait(a) => {
                        self.choisi = true;
                        self.presence.sort(t);
                        ui.dire(Msg::Lance(*a));
                    }
                }
            }
        }
        if let Some(r) = puce {
            ui.couche_debut();
            let st = Style::de(10.0, 700);
            let l = ui.largeur("Pro", st) + 12.0;
            let b = rect(r.centre().x - l / 2.0, c.y - 7.0, l, 16.0);
            ui.t.ombre(b, 8.0, 5.0, 1.5, th.noir_ombre(0.20));
            ui.t.arrondi(
                b,
                8.0,
                crate::couleur::Pinceau::vertical(b.y, b.bas(), th.accent_haut, th.accent_bas),
            );
            ui.texte(b, "Pro", st.centre(), th.sur_accent);
            ui.couche_fin();
        }

        // Étage du retardateur.
        if e > 0.01 {
            ui.coupe(c, 20.0);
            let y = c.y + HAUTEUR - 4.0 - (1.0 - e.min(1.0)) * 10.0;
            ui.t.groupe(((e - 0.3) / 0.7).clamp(0.0, 1.0), c);
            let seg = rect(c.x + 9.0, y, c.l - 18.0, 38.0);
            let i = RETARDS.iter().position(|r| *r == self.retard).unwrap_or(0);
            if !self.etage {
                ui.inerte_debut();
            }
            if let Some(n) = ui.segments(id("retard"), seg, &["Aucun", "3 s", "5 s", "10 s"], i) {
                self.retard = RETARDS[n];
                self.plie_a = Some(t + 0.28);
                ui.reveille_dans(0.28);
                ui.dire(Msg::Retard(self.retard));
            }
            if !self.etage {
                ui.inerte_fin();
            }
            ui.t.fin_groupe();
            ui.fin_coupe();
        }

        // Étiquette : elle suit la surbrillance, son texte se fond dans le suivant.
        let nom = survole
            .map(|s| s.1)
            .filter(|n| !(self.etage && *n == "Retardateur"));
        let ae = ui.oui(id("etiq"), nom.is_some(), Ressort::VIF);
        if let Some(n) = nom {
            let l = ui.largeur(n, T_CORPS) + 24.0;
            self.nom = Some((n, l));
        }
        if let (Some((n, l)), true) = (self.nom, ae > 0.01) {
            let l = ui.anim(id("etiq-l"), l, Ressort::de(0.22, 0.0));
            let r = Rect::autour(pt(rs.centre().x, c.bas() + 25.0), l, 30.0);
            let r = rect(ui.net(r.x), r.y - 4.0 * (1.0 - ae), r.l, r.h);
            ui.t.groupe(ae, r.gonfle(20.0));
            ui.t.ombre(r, 10.0, 16.0, 5.0, th.noir_ombre(0.22));
            ui.t.arrondi(r.gonfle(ui.px()), 10.0 + ui.px(), th.verre_bord);
            ui.t.arrondi(r, 10.0, th.verre_plein);
            ui.coupe(r, 10.0);
            let vu = ui.anim_de(id(("etiq", n)), 0.0, 1.0, Ressort::de(0.18, 0.0));
            ui.texte(r, n, T_CORPS.centre(), th.texte.alpha(vu));
            ui.fin_coupe();
            ui.t.fin_groupe();
        }
        ui.t.retire();
        ui.t.fin_groupe();
        if inerte {
            ui.inerte_fin();
        }
    }

    /// Le retardateur armé : le délai remplace les aiguilles.
    fn cadran(&self, ui: &mut Ui, c: Pt, a: f32) {
        let k = 22.0 / 20.0;
        let coul = ui.th.accent_texte.alpha(a);
        let m = pt(c.x, c.y + 0.9 * k);
        ui.t.disque(m, 7.6 * k, ui.th.accent.alpha(0.14 * a));
        ui.t.cercle(m, 7.6 * k, 1.5 * k, coul);
        ui.t.segment(
            pt(c.x - 1.9 * k, c.y - 8.9 * k),
            pt(c.x + 1.9 * k, c.y - 8.9 * k),
            1.5 * k,
            coul,
        );
        let st = Style::de(if self.retard >= 10 { 9.5 } else { 11.0 }, 700).centre();
        ui.texte(
            Rect::autour(m, 20.0, 16.0),
            &self.retard.to_string(),
            st,
            coul,
        );
    }
}
