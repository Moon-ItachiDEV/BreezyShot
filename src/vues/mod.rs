//! Les fenêtres de l'app, chacune une vue sans système : état, dessin, gestes.

pub mod bandeau;
pub mod barre;
pub mod cadre;
pub mod decompte;
pub mod editeur;
pub mod epingle;
pub mod film;
pub mod historique;
pub mod installateur;
pub mod menu;
pub mod reglages;
pub mod vignettes;
pub mod voile;
pub mod volet;

use crate::anim::{borne, entree, sortie, Ressort};
use crate::app::Msg;
use crate::geo::Rect;
use crate::ui::{id, Id, Ui};

/// Entrée au ressort, sortie rapide : le même souffle pour tout ce qui flotte.
#[derive(Clone, Copy, Debug, Default)]
pub struct Presence {
    sortie: Option<f64>,
}

impl Presence {
    pub fn sort(&mut self, temps: f64) {
        self.sortie.get_or_insert(temps);
    }
    pub fn revient(&mut self) {
        self.sortie = None;
    }
    pub fn part(&self) -> bool {
        self.sortie.is_some()
    }
    /// De 0 (absent) à 1 (posé). Dit `Msg::Finie` quand la sortie est jouée.
    pub fn joue(&mut self, ui: &mut Ui) -> f32 {
        const D: f32 = 0.13;
        let entree_ = ui.anim_de(id("presence"), 0.0, 1.0, Ressort::de(0.30, 0.18));
        let Some(t) = self.sortie else { return entree_ };
        if !ui.th.anime {
            ui.dire(Msg::Finie);
            return 0.0;
        }
        let p = borne(((ui.e.temps - t) as f32) / D);
        if p >= 1.0 {
            ui.dire(Msg::Finie);
        } else {
            ui.anime = true;
        }
        entree_ * (1.0 - entree(p))
    }
}

/// Surbrillance qui glisse d'un élément survolé à l'autre.
#[derive(Clone, Copy, Debug, Default)]
pub struct Glisse {
    tour: u32,
    dedans: bool,
    dernier: Option<Rect>,
}

impl Glisse {
    /// Rend la place et l'opacité de la surbrillance.
    pub fn suit(&mut self, ui: &mut Ui, i: Id, cible: Option<Rect>) -> (Rect, f32) {
        if cible.is_some() && !self.dedans {
            self.tour += 1;
        }
        self.dedans = cible.is_some();
        self.dernier = cible.or(self.dernier);
        let a = ui.oui(id((i, "a")), cible.is_some(), Ressort::VIF);
        let r = ui.anim_rect(
            id((i, self.tour)),
            self.dernier.unwrap_or_default(),
            Ressort::de(0.20, 0.10),
        );
        (r, a)
    }
}

/// Avancée d'une étape qui commence à `debut` et dure `duree`, adoucie à l'arrivée.
pub fn etape(t: f32, debut: f32, duree: f32) -> f32 {
    sortie(borne((t - debut) / duree))
}
