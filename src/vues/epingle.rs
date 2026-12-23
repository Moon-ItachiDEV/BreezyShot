//! Capture épinglée, au-dessus de tout. La molette change sa taille, Alt et la molette sa
//! transparence, un double-clic la ferme.

use super::Presence;
use crate::anim::{borne, Ressort};
use crate::app::{Geste, Msg};
use crate::composants::{Genre, T_PETIT_FORT};
use crate::couleur::{hexa, BLANC};
use crate::geo::{pt, rect, Affine, Pt, Rect, RectPx};
use crate::icones::Icone;
use crate::pixels::Image;
use crate::ui::{id, Curseur, Touche, Ui};

/// Place de l'ombre autour de l'image, en unités logiques.
const MARGE: f32 = 30.0;
const RAYON: f32 = 8.0;
const ZOOM: (f32, f32) = (0.1, 4.0);
const OPACITE_MIN: f32 = 0.25;
/// Agrandie, l'image ne dépasse pas cette taille, en pixels.
const COTE_MAX: f32 = 6000.0;
/// Direct3D ne dessine pas de fenêtre plus grande ; les vieilles cartes s'arrêtent avant.
const FENETRE_MAX: f32 = 16_384.0;
const FENETRE_SURE: f32 = 8192.0;

pub struct Epingle {
    pub image: Image,
    /// Coin de la fenêtre, en pixels du bureau : l'app le tient à jour.
    pub origine: (i32, i32),
    /// Un point du bureau, et l'endroit de l'image qui s'y trouve (de 0 à 1).
    ancre: Pt,
    part: Pt,
    /// Le zoom à l'ouverture : réduire y ramène toujours.
    depart: f32,
    zoom: f32,
    /// Le zoom à l'écran, en route vers `zoom`.
    vu: f32,
    opacite: f32,
    mot: Option<(String, f64)>,
    presence: Presence,
    large: bool,
}

impl Epingle {
    /// Image posée à cet endroit du bureau, en pixels réels.
    pub fn new(image: Image, en: (i32, i32), zoom: f32) -> Epingle {
        Epingle {
            image,
            origine: (0, 0),
            ancre: pt(en.0 as f32, en.1 as f32),
            part: pt(0.0, 0.0),
            depart: zoom,
            zoom,
            vu: zoom,
            opacite: 1.0,
            mot: None,
            presence: Presence::default(),
            large: false,
        }
    }

    fn a(&self, z: f32) -> Rect {
        let (l, h) = (self.image.l as f32 * z, self.image.h as f32 * z);
        rect(
            self.ancre.x - self.part.x * l,
            self.ancre.y - self.part.y * h,
            l,
            h,
        )
    }
    /// L'image sur le bureau, une fois le zoom fini.
    pub fn place(&self) -> Rect {
        self.a(self.zoom)
    }
    pub fn deplace(&mut self, vers: Pt) {
        let r = self.a(self.vu);
        self.ancre = pt(self.ancre.x + vers.x - r.x, self.ancre.y + vers.y - r.y);
    }
    pub fn coin(&self) -> Pt {
        self.a(self.vu).origine()
    }

    /// La fenêtre qu'il faut : l'image là où elle est et là où elle va, et son ombre. Pendant
    /// un zoom elle prend de l'avance, et celle d'`avant` sert tant que tout y tient.
    pub fn fenetre(&self, k: f32, avant: Option<RectPx>) -> RectPx {
        let r = self.a(self.vu).union(&self.a(self.zoom)).gonfle(MARGE * k);
        let juste = RectPx::de_rect(&r);
        if !self.large {
            return juste;
        }
        if let Some(a) = avant.filter(|a| a.union(&juste) == *a) {
            return a;
        }
        let avance = |cote: f32| {
            let max = if cote + 2.0 < FENETRE_SURE {
                FENETRE_SURE
            } else {
                FENETRE_MAX
            };
            (cote * 0.22).min((max - 2.0 - cote) / 2.0).max(0.0)
        };
        RectPx::de_rect(&r.marges(-avance(r.l), -avance(r.h)))
    }

    pub fn copiee(&mut self, temps: f64) {
        self.mot = Some(("Copié".into(), temps));
    }
    pub fn sort(&mut self, temps: f64) {
        self.presence.sort(temps);
    }

    fn zoome(&mut self, vers: f32, sous: Option<Pt>, temps: f64) {
        let cote = self.image.l.max(self.image.h) as f32;
        let mini = (56.0 / self.image.l.min(self.image.h).max(1) as f32).clamp(ZOOM.0, 1.0);
        // Une longue bande s'ouvre plus petite que cela.
        let mini = mini.min(self.depart);
        let maxi = ZOOM.1.min(COTE_MAX / cote).max(1.0);
        // La fenêtre porte aussi l'ombre, à toutes les échelles.
        let maxi = maxi.min((FENETRE_MAX - 10.0 * MARGE) / cote).max(mini);
        let z = vers.clamp(mini, maxi);
        let r = self.a(self.vu);
        if let Some(p) = sous {
            // Ce qui est sous le pointeur y reste.
            self.part = pt((p.x - r.x) / r.l, (p.y - r.y) / r.h);
            self.ancre = p;
        }
        self.zoom = z;
        self.large = true;
        self.mot = Some((format!("{} %", (z * 100.0).round()), temps));
    }

    pub fn peindre(&mut self, ui: &mut Ui) {
        let th = ui.th.clone();
        let t = ui.e.temps;
        let k = ui.t.echelle;
        let o = pt(self.origine.0 as f32, self.origine.1 as f32);
        let ici = |r: Rect| r.decale(-o.x, -o.y).echelle(1.0 / k);
        let vise = ui.anim(id("zoom"), self.zoom, Ressort::de(0.20, 0.0));
        self.vu = if th.anime { vise } else { self.zoom };
        if (self.vu - self.zoom).abs() < 0.0008 {
            self.vu = self.zoom;
        }
        let mut r = ici(self.a(self.vu));
        if self.vu == self.zoom {
            // Posée, elle tombe sur la grille des pixels : à 100 %, elle est nette.
            let p = |v: f32| (v * k).round() / k;
            r = rect(p(r.x), p(r.y), p(r.l), p(r.h));
        }

        let a = self.presence.joue(ui);
        let part = self.presence.part();
        ui.t.groupe(borne(a), r.gonfle(MARGE));
        ui.t.pousse(Affine::autour(r.centre(), 0.95 + 0.05 * a, 0.0));
        // À travers une image transparente, son ombre se verrait : elle s'efface plus vite.
        let ombre = self.opacite.powi(5);
        ui.t.ombre(r, RAYON, 26.0, 9.0, th.noir_ombre(0.34 * ombre));
        ui.t.ombre(r, RAYON, 5.0, 1.5, th.noir_ombre(0.20 * ombre));
        ui.t.image(&self.image, r, RAYON, self.opacite);
        ui.t.bord(r, RAYON, ui.px(), BLANC.alpha(0.30 * self.opacite));
        ui.t.bord(
            r.gonfle(ui.px()),
            RAYON + ui.px(),
            ui.px(),
            hexa(0, 0.28 * self.opacite),
        );

        ui.solide(r);
        let rep = ui.zone_curseur(id("image"), r, Curseur::Deplacer);
        let dedans = ui.souris().is_some_and(|s| r.contient(s)) && !part;
        self.outils(ui, r, dedans);

        // Mot bref : la taille, la transparence, la copie.
        let dit = self.mot.as_ref().filter(|m| t - m.1 < 1.1).is_some();
        if let Some((mot, depuis)) = &self.mot {
            let a = ui.oui(id("mot"), dit, Ressort::VIF).clamp(0.0, 1.0);
            if a > 0.01 {
                let l = ui.largeur(mot, T_PETIT_FORT) + 22.0;
                let b = rect(r.centre().x - l / 2.0, r.bas() - 12.0 - 26.0, l, 26.0);
                ui.t.arrondi(b, 13.0, hexa(0x14171C, 0.78 * a));
                ui.t.bord(b, 13.0, ui.px(), BLANC.alpha(0.20 * a));
                ui.texte(b, mot, T_PETIT_FORT.centre(), BLANC.alpha(a));
            }
            if dit {
                ui.reveille_dans((1.1 - (t - depuis)) as f32 + 0.01);
            }
        }
        ui.t.retire();
        ui.t.fin_groupe();
        if part {
            return;
        }

        // Gestes.
        let bureau = |p: Pt| pt(p.x * k + o.x, p.y * k + o.y);
        if rep.debut {
            ui.dire(Msg::Bouge(true));
        } else if rep.tenu && rep.tire.is_some() {
            ui.dire(Msg::Bouge(false));
        }
        let molette = std::mem::take(&mut ui.e.molette).y;
        if molette != 0.0 && dedans {
            let crans = molette / 96.0;
            if ui.e.mods.alt {
                self.opacite = (self.opacite + 0.08 * crans).clamp(OPACITE_MIN, 1.0);
                self.mot = Some((format!("{} %", (self.opacite * 100.0).round()), t));
            } else {
                let p = ui.e.souris.map(bureau);
                self.zoome(self.zoom * 1.1f32.powf(crans), p, t);
                ui.dire(Msg::Taille);
            }
            ui.anime = true;
        }
        for (c, f) in [('+', 1.1), ('-', 1.0 / 1.1)] {
            if ui.e.saisie.contains(c) {
                self.zoome(self.zoom * f, Some(bureau(r.centre())), t);
                ui.dire(Msg::Taille);
                ui.anime = true;
            }
        }
        if ui.touche(Touche::Car('0')) || ui.raccourci('0', false) {
            self.opacite = 1.0;
            self.zoome(1.0, Some(bureau(r.centre())), t);
            ui.dire(Msg::Taille);
            ui.anime = true;
        }
        let pas = if ui.e.mods.maj { 10.0 } else { 1.0 };
        for (c, dx, dy) in [
            (Touche::Gauche, -pas, 0.0),
            (Touche::Droite, pas, 0.0),
            (Touche::Haut, 0.0, -pas),
            (Touche::Bas, 0.0, pas),
        ] {
            if ui.prendre_frappe(|f| f.touche == c).is_some() {
                self.ancre = pt(self.ancre.x + dx, self.ancre.y + dy);
                ui.dire(Msg::Taille);
            }
        }
        if ui.raccourci('C', false) {
            ui.dire(Msg::Epingle(Geste::Copier));
        }
        if rep.double || ui.touche(Touche::Echap) {
            self.sort(t);
            ui.anime = true;
        }
        // Le zoom est posé : la fenêtre se resserre sur l'image.
        if self.large && self.vu == self.zoom {
            if dit {
                ui.reveille_dans(0.4);
            } else {
                self.large = false;
                ui.dire(Msg::Taille);
            }
        }
    }

    fn outils(&mut self, ui: &mut Ui, r: Rect, dedans: bool) {
        let s = ui
            .oui(id("survol"), dedans, Ressort::de(0.20, 0.0))
            .clamp(0.0, 1.0);
        if s < 0.01 || r.l < 44.0 || r.h < 40.0 {
            return;
        }
        let tous = [
            (Geste::Fermer, Icone::Fermer, "Fermer"),
            (Geste::Copier, Icone::Copier, "Copier"),
            (Geste::Annoter, Icone::Annoter, "Annoter"),
        ];
        let n = if r.l < 124.0 { 1 } else { tous.len() };
        ui.t.groupe(s, r);
        if s < 0.5 {
            ui.inerte_debut();
        }
        let mut fait = None;
        for (i, (g, icone, nom)) in tous.into_iter().take(n).enumerate() {
            let b = rect(
                r.droite() - 8.0 - 28.0 - i as f32 * 33.0,
                r.y + 8.0,
                28.0,
                28.0,
            );
            let k = id(nom);
            let rep = ui.bouton_icone_si(k, b, icone, 15.0, Genre::Voile, true);
            if rep.clic {
                fait = Some(g);
            }
        }
        if s < 0.5 {
            ui.inerte_fin();
        }
        ui.t.fin_groupe();
        match fait {
            Some(Geste::Fermer) => {
                self.sort(ui.e.temps);
                ui.anime = true;
            }
            Some(g) => ui.dire(Msg::Epingle(g)),
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pixels::Pixels;

    #[test]
    fn reduire_n_agrandit_jamais_et_ramene_au_depart() {
        for (l, h, zoom) in [(4000, 60, 0.384), (20, 20, 1.0), (9000, 4000, 0.17)] {
            let i = Pixels::new(l, h).partage();
            let mut e = Epingle::new(i, (0, 0), zoom);
            for _ in 0..2 {
                for _ in 0..30 {
                    let avant = e.zoom;
                    e.zoome(avant / 1.1, None, 0.0);
                    assert!(e.zoom <= avant, "{l} x {h}");
                }
                assert!(e.zoom <= zoom, "{l} x {h}");
                e.zoome(1.0, None, 0.0);
                assert_eq!(e.zoom, 1.0);
            }
        }
    }
}
