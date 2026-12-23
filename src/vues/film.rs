//! Autour d'un enregistrement ou d'une capture défilante : le contour de la zone, que la souris
//! traverse, et la pilule de commandes. Rien de cela n'entre dans l'image.

use super::Presence;
use crate::anim::{borne, Ressort};
use crate::app::Msg;
use crate::composants::{Fond, Genre, T_CORPS, T_FORT};
use crate::couleur::{hex, hexa, BLANC, NOIR};
use crate::geo::{pt, rect, Affine, Rect};
use crate::icones::Icone;
use crate::modele::temps;
use crate::pixels::Image;
use crate::texte::{Famille, Style};
use crate::ui::{id, Touche, Ui};

// ---------------------------------------------------------------- contour

pub struct Contour {
    /// La zone, relative à la fenêtre qui couvre l'écran.
    pub zone: Rect,
    pub presence: Presence,
}

impl Contour {
    pub fn new(zone: Rect) -> Contour {
        Contour {
            zone,
            presence: Presence::default(),
        }
    }
    pub fn peindre(&mut self, ui: &mut Ui) {
        let a = borne(self.presence.joue(ui));
        let px = ui.px();
        let z = self.zone;
        let voile = NOIR.alpha(0.26 * a);
        for r in [
            rect(0.0, 0.0, ui.l, z.y),
            rect(0.0, z.bas(), ui.l, ui.h - z.bas()),
            rect(0.0, z.y, z.x, z.h),
            rect(z.droite(), z.y, ui.l - z.droite(), z.h),
        ] {
            if !r.vide() {
                ui.t.remplir(r, voile);
            }
        }
        // Tracé dehors : le dernier pixel de la zone reste intact.
        let e = 2.0;
        ui.t.bord(z.gonfle(e + px), 0.0, px, hexa(0, 0.45 * a));
        ui.t.bord(z.gonfle(e), 0.0, e, BLANC.alpha(0.96 * a));
    }
}

// ---------------------------------------------------------------- pilule d'un film

/// Place de l'ombre et des bulles autour de la pilule.
const AUTOUR: f32 = 44.0;
const HAUT: f32 = 44.0;
const DUREE_L: f32 = 74.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    /// Le décompte court.
    Arme,
    /// Commencé à cette date, avec ce qui était déjà filmé.
    Tourne {
        depuis: f64,
        avant: f64,
    },
    Pause {
        avant: f64,
    },
    Finit {
        avant: f64,
    },
}

impl Phase {
    pub fn duree(self, temps: f64) -> f64 {
        match self {
            Phase::Arme => 0.0,
            Phase::Tourne { depuis, avant } => avant + (temps - depuis).max(0.0),
            Phase::Pause { avant } | Phase::Finit { avant } => avant,
        }
    }
}

pub struct Pilule {
    pub phase: Phase,
    /// Le micro, pour une vidéo : ouvert ou coupé.
    pub micro: Option<bool>,
    pub presence: Presence,
}

impl Pilule {
    pub fn new(video: bool) -> Pilule {
        Pilule {
            phase: Phase::Arme,
            micro: video.then_some(false),
            presence: Presence::default(),
        }
    }
    fn largeur(video: bool) -> f32 {
        DUREE_L + 36.0 * if video { 3.0 } else { 2.0 } + 10.0
    }
    /// Taille de la fenêtre, et place de la pilule dedans.
    pub fn taille(video: bool) -> ((f32, f32), Rect) {
        let l = Self::largeur(video);
        (
            (l + 2.0 * AUTOUR, HAUT + 2.0 * AUTOUR),
            rect(AUTOUR, AUTOUR, l, HAUT),
        )
    }

    pub fn peindre(&mut self, ui: &mut Ui) {
        let th = ui.th.clone();
        let t = ui.e.temps;
        let a = self.presence.joue(ui);
        let p = Pilule::taille(self.micro.is_some()).1;
        ui.t.groupe(borne(a), p.gonfle(AUTOUR));
        ui.t.pousse(Affine::autour(p.centre(), 0.92 + 0.08 * a, 0.0));
        ui.zone(id("pilule"), p);
        ui.solide(p);
        ui.panneau(p, HAUT / 2.0, Fond::Plein);

        let tourne = matches!(self.phase, Phase::Tourne { .. });
        let finit = matches!(self.phase, Phase::Finit { .. });
        let v = ui
            .oui(id("tourne"), tourne, Ressort::SOUPLE)
            .clamp(0.0, 1.0);
        let souffle = if tourne && th.anime {
            ui.reveille_dans(1.0 / 20.0);
            0.78 + 0.22 * (t as f32 * 3.4).cos()
        } else {
            1.0
        };
        let c = pt(p.x + 21.0, p.centre().y);
        if finit {
            ui.attente(c, 6.5, th.texte2);
        } else {
            let rouge = hex(0xFF3B30);
            ui.t.disque(c, 8.5, rouge.alpha(0.22 * v * souffle));
            ui.t.disque(c, 4.6, th.texte3.vers(rouge, v).alpha(souffle));
        }
        let st = Style::de(14.0, 600).famille(Famille::Chiffres);
        let d = self.phase.duree(t);
        ui.texte(
            rect(p.x + 35.0, p.y, DUREE_L, p.h),
            &temps::duree(d),
            st,
            th.texte.vers(th.texte2, 1.0 - v),
        );
        if tourne {
            ui.reveille_dans((1.0 - d.fract()) as f32 + 0.004);
        }

        let mut x = p.droite() - 5.0 - 34.0;
        let mut bulles = Vec::new();
        let mut place = || {
            let r = rect(x, p.y + 5.0, 34.0, 34.0);
            x -= 36.0;
            r
        };
        let vif = tourne || matches!(self.phase, Phase::Pause { .. });

        // Arrêter : un carré rouge dans son rond.
        let r = place();
        let i = id("arreter");
        let rep = ui.zone(i, r);
        let s = ui.oui(id("arreter s"), rep.survol, Ressort::VIF);
        let e = ui.oui(id("arreter e"), rep.tenu, Ressort::VIF);
        ui.t.disque(
            r.centre(),
            17.0,
            hex(0xFF3B30).alpha(if finit { 0.10 } else { 0.16 + 0.12 * s }),
        );
        let q = Rect::autour(r.centre(), 11.5 - e, 11.5 - e);
        ui.t.arrondi(q, 3.0, hex(0xFF3B30).alpha(if finit { 0.4 } else { 1.0 }));
        if rep.clic && !finit {
            ui.dire(if vif { Msg::Termine } else { Msg::Annule });
        }
        bulles.push((i, rep.survol, r, if vif { "Arrêter" } else { "Annuler" }));

        let r = place();
        let i = id("pause");
        let en_pause = matches!(self.phase, Phase::Pause { .. });
        let icone = if en_pause {
            Icone::Lecture
        } else {
            Icone::Pause
        };
        let rep = ui.bouton_icone_si(i, r, icone, 17.0, Genre::Discret, vif);
        if rep.clic {
            ui.dire(Msg::Pause);
        }
        bulles.push((
            i,
            rep.survol && vif,
            r,
            if en_pause { "Reprendre" } else { "Pause" },
        ));

        if let Some(ouvert) = self.micro {
            let r = place();
            let i = id("micro");
            let on = ui.oui(id("micro oui"), ouvert, Ressort::VIF);
            ui.t.disque(r.centre(), 17.0, th.accent.alpha(0.16 * on));
            let icone = if ouvert {
                Icone::Micro
            } else {
                Icone::MicroCoupe
            };
            let rep = ui.bouton_icone_si(i, r, icone, 17.0, Genre::Discret, !finit);
            if on > 0.01 {
                ui.t.icone(icone, r.centre(), 17.0, th.accent_texte.alpha(on));
            }
            if rep.clic {
                ui.dire(Msg::Micro);
            }
            bulles.push((
                i,
                rep.survol && !finit,
                r,
                if ouvert {
                    "Couper le micro"
                } else {
                    "Activer le micro"
                },
            ));
        }
        ui.t.retire();
        ui.t.fin_groupe();
        for (i, survol, r, texte) in bulles {
            ui.bulle(i, survol, r, texte, true);
        }
    }
}

// ---------------------------------------------------------------- défilante

/// Aperçu de l'image qui s'assemble, et le bouton pour finir.
pub struct Defilante {
    pub apercu: Option<Image>,
    /// Hauteur assemblée, en pixels de l'écran.
    pub hauteur: u32,
    pub trop_vite: bool,
    pub change: bool,
    pub finit: bool,
    pub presence: Presence,
}

pub const APERCU_L: f32 = 84.0;
const APERCU_H: f32 = 232.0;
const BOUTON_L: f32 = 116.0;

impl Defilante {
    pub fn new() -> Defilante {
        Defilante {
            apercu: None,
            hauteur: 0,
            trop_vite: false,
            change: false,
            finit: false,
            presence: Presence::default(),
        }
    }
    /// Taille de la fenêtre, et place de ce qui se voit dedans.
    pub fn taille() -> ((f32, f32), Rect) {
        let (l, h) = (BOUTON_L + 12.0, APERCU_H + 10.0 + 36.0 + 12.0);
        (
            (l + 2.0 * AUTOUR, h + 2.0 * AUTOUR),
            rect(AUTOUR, AUTOUR, l, h),
        )
    }

    pub fn peindre(&mut self, ui: &mut Ui) {
        let th = ui.th.clone();
        let a = self.presence.joue(ui);
        let p = Defilante::taille().1;
        ui.t.groupe(borne(a), p.gonfle(AUTOUR));
        ui.t.pousse(Affine::autour(
            pt(p.centre().x, p.bas()),
            0.94 + 0.06 * a,
            0.0,
        ));

        // La carte grandit avec l'image, depuis le bas.
        let h = match &self.apercu {
            Some(i) => (APERCU_L * i.h as f32 / i.l.max(1) as f32).min(APERCU_H),
            None => 0.0,
        };
        let h = ui.anim(id("hauteur"), h, Ressort::de(0.30, 0.0)).max(0.0);
        let haut = 6.0 + 36.0 + 6.0 + if h > 1.0 { h + 8.0 } else { 0.0 };
        let c = rect(p.x, p.bas() - haut, p.l, haut);
        ui.zone(id("carte"), c);
        ui.solide(c);
        ui.panneau(c, 14.0, Fond::Plein);
        if let (Some(i), true) = (&self.apercu, h > 1.0) {
            let r = rect(c.centre().x - APERCU_L / 2.0, c.y + 8.0, APERCU_L, h);
            ui.coupe(r, 6.0);
            let hi = APERCU_L * i.h as f32 / i.l.max(1) as f32;
            ui.t.image(i, rect(r.x, r.bas() - hi, r.l, hi), 0.0, 1.0);
            ui.fin_coupe();
            ui.t.bord(r, 6.0, ui.px(), th.carte_bord);
        }
        let b = rect(c.x + 6.0, c.bas() - 6.0 - 36.0, c.l - 12.0, 36.0);
        if self.finit {
            ui.attente(b.centre(), 8.0, th.texte2);
        } else if ui
            .bouton(id("terminer"), b, "Terminer", None, Genre::Principal)
            .clic
        {
            ui.dire(Msg::Termine);
        }
        ui.t.retire();
        ui.t.fin_groupe();
        if ui.touche(Touche::Entree) {
            ui.dire(Msg::Termine);
        }
    }
}

impl Default for Defilante {
    fn default() -> Self {
        Defilante::new()
    }
}

/// Une phrase posée sur la zone, le temps qu'il faut.
pub struct Mot {
    pub texte: String,
    pub presence: Presence,
}

impl Mot {
    pub const HAUTEUR: f32 = 40.0 + 2.0 * 24.0;
    pub const LARGEUR: f32 = 420.0;

    pub fn peindre(&mut self, ui: &mut Ui) {
        let th = ui.th.clone();
        let a = self.presence.joue(ui);
        let l = ui.largeur(&self.texte, T_CORPS) + 36.0;
        let r = Rect::autour(pt(ui.l / 2.0, ui.h / 2.0), l, 40.0);
        ui.t.groupe(borne(a), r.gonfle(24.0));
        ui.t.pousse(Affine::autour(r.centre(), 0.94 + 0.06 * a, 0.0));
        ui.panneau(r, 13.0, Fond::Plein);
        ui.texte(r, &self.texte, T_FORT.centre(), th.texte);
        ui.t.retire();
        ui.t.fin_groupe();
    }
}
