//! Mouvement : ressorts et courbes. Tout avance avec le temps reçu, jamais l'horloge.

/// Ressort décrit par sa durée de réponse et son rebond (0 : aucun, 1 : sans fin).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ressort {
    pub reponse: f32,
    pub rebond: f32,
}

impl Ressort {
    pub const fn de(reponse: f32, rebond: f32) -> Ressort {
        Ressort { reponse, rebond }
    }
    /// Survols, couleurs.
    pub const VIF: Ressort = Ressort::de(0.18, 0.0);
    /// Repères qui glissent, volets.
    pub const SOUPLE: Ressort = Ressort::de(0.32, 0.12);
    /// Entrées de fenêtres et de cartes.
    pub const BRISE: Ressort = Ressort::de(0.42, 0.28);
    /// Appuis de boutons.
    pub const TOUCHE: Ressort = Ressort::de(0.22, 0.38);
    pub const LENT: Ressort = Ressort::de(0.6, 0.0);
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Canal {
    pub v: f32,
    pub vitesse: f32,
}

impl Canal {
    pub fn pose(v: f32) -> Canal {
        Canal { v, vitesse: 0.0 }
    }
    /// Avance vers la cible (solution exacte) ; vrai tant que ça bouge.
    pub fn avance(&mut self, cible: f32, r: Ressort, dt: f32) -> bool {
        let dt = dt.clamp(0.0, 0.1);
        if dt == 0.0 {
            return self.v != cible || self.vitesse != 0.0;
        }
        let w = std::f32::consts::TAU / r.reponse.max(0.01);
        let z = (1.0 - r.rebond).clamp(0.05, 1.0);
        let x = self.v - cible;
        let (nx, nv) = if z >= 0.999 {
            let e = (-w * dt).exp();
            let b = self.vitesse + w * x;
            ((x + b * dt) * e, (self.vitesse - w * b * dt) * e)
        } else {
            let wd = w * (1.0 - z * z).sqrt();
            let e = (-z * w * dt).exp();
            let (s, c) = (wd * dt).sin_cos();
            let b = (self.vitesse + z * w * x) / wd;
            (
                e * (x * c + b * s),
                e * ((b * wd - z * w * x) * c - (x * wd + z * w * b) * s),
            )
        };
        let seuil = 0.0006 * cible.abs().max(1.0);
        if nx.abs() < seuil && nv.abs() < seuil * 30.0 {
            *self = Canal::pose(cible);
            return false;
        }
        self.v = cible + nx;
        self.vitesse = nv;
        true
    }
}

pub fn borne(t: f32) -> f32 {
    t.clamp(0.0, 1.0)
}
/// Fraction écoulée d'un intervalle, bornée.
pub fn part(t: f32, debut: f32, duree: f32) -> f32 {
    borne((t - debut) / duree.max(1e-4))
}
pub fn sortie(t: f32) -> f32 {
    1.0 - (1.0 - borne(t)).powi(3)
}
pub fn sortie_forte(t: f32) -> f32 {
    1.0 - (1.0 - borne(t)).powi(5)
}
pub fn entree(t: f32) -> f32 {
    borne(t).powi(3)
}
pub fn entree_sortie(t: f32) -> f32 {
    let t = borne(t);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}
/// Dépasse un peu puis revient.
pub fn elan(t: f32) -> f32 {
    let t = borne(t) - 1.0;
    let s = 1.4;
    t * t * ((s + 1.0) * t + s) + 1.0
}
pub fn mele(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_ressort_arrive_et_s_arrete() {
        for r in [
            Ressort::VIF,
            Ressort::SOUPLE,
            Ressort::BRISE,
            Ressort::TOUCHE,
        ] {
            let mut c = Canal::pose(0.0);
            let mut n = 0;
            while c.avance(1.0, r, 1.0 / 60.0) {
                n += 1;
                assert!(n < 240, "{r:?} ne s'arrête pas");
                assert!(c.v < 1.5 && c.v > -0.5);
            }
            assert_eq!(c.v, 1.0);
        }
    }

    #[test]
    fn la_cadence_ne_change_pas_le_trajet() {
        let suit = |pas: u32| {
            let mut c = Canal::pose(0.0);
            for _ in 0..pas {
                c.avance(100.0, Ressort::BRISE, 0.2 / pas as f32);
            }
            c.v
        };
        assert!((suit(10) - suit(29)).abs() < 0.05);
    }
}
