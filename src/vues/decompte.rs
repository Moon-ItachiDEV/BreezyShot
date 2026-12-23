//! Décompte du retardateur et du départ d'un film : un disque, un anneau qui se vide.

use super::Presence;
use crate::anim::{borne, elan};
use crate::app::Msg;
use crate::chemin::Chemin;
use crate::dessin::Trait;
use crate::geo::{pt, rect, Affine, Rect};
use crate::icones::Icone;
use crate::texte::{Famille, Style};
use crate::ui::{id, Ui};
use std::f32::consts::{FRAC_PI_2, TAU};

pub const TAILLE: (f32, f32) = (200.0, 220.0);
const RAYON: f32 = 44.0;

pub struct Decompte {
    pub total: f32,
    pub debut: Option<f64>,
    pub presence: Presence,
    fini: bool,
}

impl Decompte {
    pub fn new(total: f32) -> Decompte {
        Decompte {
            total,
            debut: None,
            presence: Presence::default(),
            fini: false,
        }
    }

    pub fn peindre(&mut self, ui: &mut Ui) {
        let t = ui.e.temps;
        let age = (t - *self.debut.get_or_insert(t)) as f32;
        let p = self.presence.joue(ui);
        let th = ui.th.clone();
        let reste = (self.total - age).max(0.0);
        if reste <= 0.0 && !self.fini {
            self.fini = true;
            ui.dire(Msg::Termine);
        }
        let c = pt(ui.l / 2.0, 90.0);
        ui.t.groupe(p.clamp(0.0, 1.0), rect(0.0, 0.0, ui.l, ui.h));
        ui.t.pousse(Affine::autour(c, 0.8 + 0.2 * p, 0.0));
        ui.panneau(
            Rect::autour(c, 2.0 * RAYON, 2.0 * RAYON),
            RAYON,
            crate::composants::Fond::Plein,
        );
        ui.t.cercle(c, RAYON - 7.0, 3.5, th.texte.alpha(0.10));
        let part = borne(reste / self.total);
        if part > 0.002 {
            ui.t.tracer(
                Chemin::arc(c, RAYON - 7.0, -FRAC_PI_2, TAU * part.min(0.9999)),
                Trait::de(3.5),
                th.accent,
            );
        }
        let n = reste.ceil().max(1.0);
        let depuis = 1.0 - (reste - (n - 1.0)).clamp(0.0, 1.0);
        let k = if th.anime {
            0.72 + 0.28 * elan(depuis / 0.32)
        } else {
            1.0
        };
        let a = if th.anime { borne(depuis / 0.12) } else { 1.0 };
        ui.t.pousse(Affine::autour(c, k, 0.0));
        let st = Style::de(38.0, 600).famille(Famille::Chiffres).centre();
        ui.texte(
            Rect::autour(c, 80.0, 50.0),
            &format!("{n}"),
            st,
            th.texte.alpha(a),
        );
        ui.t.retire();

        // La croix, sous le disque.
        let f = Rect::autour(pt(c.x, c.y + RAYON + 26.0), 30.0, 30.0);
        ui.solide(f);
        let rep = ui.zone(id("annuler"), f);
        let s = ui.oui(id("s"), rep.survol, crate::anim::Ressort::SOUPLE);
        ui.t.ombre(f, 15.0, 9.0, 3.0, th.noir_ombre(0.25));
        ui.t.arrondi(f.gonfle(ui.px()), 15.0 + ui.px(), th.verre_bord);
        ui.t.arrondi(f, 15.0, th.verre_plein);
        ui.t.arrondi(f, 15.0, th.survol.alpha(s));
        ui.t.pousse(Affine::autour(f.centre(), 1.0, FRAC_PI_2 * s));
        ui.t.icone(Icone::Fermer, f.centre(), 14.0, th.texte);
        ui.t.retire();
        if rep.clic && !self.fini {
            self.fini = true;
            ui.dire(Msg::Annule);
        }
        ui.t.retire();
        ui.t.fin_groupe();
        if !self.fini {
            if th.anime {
                ui.anime = true;
            } else {
                ui.reveille_dans(reste - (n - 1.0) + 0.005);
            }
        }
    }
}
