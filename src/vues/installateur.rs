//! Installer, puis désinstaller. Une seule fenêtre, un seul bouton à la fois.

use super::{cadre, etape};
use crate::anim::{borne, elan, entree_sortie, mele, Ressort};
use crate::app::Msg;
use crate::composants::{Genre, T_CORPS, T_PETIT, T_TITRE};
use crate::couleur::{Pinceau, BLANC};
use crate::geo::{pt, rect, Pt, Rect};
use crate::icones::Icone;
use crate::texte::{Famille, Style};
use crate::ui::{id, Touche, Ui};

pub const TAILLE: (f32, f32) = (720.0, 480.0);

#[derive(Clone, Debug, PartialEq)]
pub enum Etat {
    Accueil,
    Marche { fait: u64, total: u64 },
    Fini,
    Echec(String),
}

pub struct Installateur {
    pub etat: Etat,
    pub retire: bool,
    /// Ce qui est vraiment à l'écran : la barre se remplit avant que la suite vienne.
    montre: u8,
    depuis: f64,
    ouverte: Option<f64>,
    total: u64,
    angle: f32,
}

impl Installateur {
    pub fn new(retire: bool) -> Installateur {
        Installateur {
            etat: Etat::Accueil,
            retire,
            montre: 0,
            depuis: 0.0,
            ouverte: None,
            total: 0,
            angle: 0.0,
        }
    }
    /// Où est le logo, dans la fenêtre.
    pub fn logo() -> (Pt, f32) {
        (pt(TAILLE.0 / 2.0, 188.0), 116.0)
    }

    pub fn peindre(&mut self, ui: &mut Ui) {
        let th = ui.th.clone();
        let t = ui.e.temps;
        let ouverte = *self.ouverte.get_or_insert(t);
        let tout = rect(0.0, 0.0, ui.l, ui.h);
        ui.t.remplir(tout, Pinceau::vertical(0.0, ui.h, th.contenu, th.fond));
        cadre::titre(
            ui,
            if self.retire {
                "Désinstaller BreezyShot"
            } else {
                "Installer BreezyShot"
            },
            false,
        );

        // La barre finit sa course avant de laisser la place.
        let part = match self.etat {
            Etat::Marche { fait, total } => fait as f32 / total.max(1) as f32,
            Etat::Fini => 1.0,
            _ => 0.0,
        };
        let vue = ui
            .anim(id("part"), part, Ressort::de(0.55, 0.0))
            .clamp(0.0, 1.0);
        let voulu = match &self.etat {
            Etat::Accueil => 0,
            Etat::Marche { .. } => 1,
            Etat::Fini
                if self.montre < 2
                    && !self.retire
                    && (vue < 0.995 || self.montre == 1 && t - self.depuis < 0.7) =>
            {
                1
            }
            Etat::Fini => 2,
            Etat::Echec(_) => 3,
        };
        if matches!(self.etat, Etat::Fini) && voulu == 1 {
            ui.anime = true;
        }
        if voulu != self.montre {
            self.montre = voulu;
            self.depuis = t;
        }

        let (c, l) = Installateur::logo();
        let c = pt(ui.l / 2.0, c.y);
        // Le Moulinet arrive en tournant, tourne tant que ça travaille, et se pose.
        let v = if th.anime {
            elan(borne((t - ouverte) as f32 / 1.0))
        } else {
            1.0
        };
        ui.anime |= v < 1.0 && th.anime && t - ouverte < 1.0;
        let marche = ui.oui(id("marche"), self.montre == 1, Ressort::LENT);
        if marche > 0.01 && th.anime {
            ui.anime = true;
        }
        let tour = std::f32::consts::TAU;
        if self.montre == 1 {
            self.angle = (self.angle + ui.dt * 0.55 * tour * marche) % tour;
        } else {
            // Il finit son tour au ressort.
            let reste = if self.angle > 0.0 {
                tour - self.angle
            } else {
                0.0
            };
            self.angle = if reste < 0.004 || !th.anime {
                0.0
            } else {
                self.angle + reste * (ui.dt * 7.0).min(1.0)
            };
            ui.anime |= self.angle > 0.0;
        }
        let angle = (v - 1.0) * tour * 0.5 + self.angle;
        let e = ui.anim_de(id("logo"), 0.6, 1.0, Ressort::BRISE);
        ui.t.ombre(
            Rect::autour(pt(c.x, c.y + 6.0), l * 0.86 * e, l * 0.86 * e),
            l * 0.24,
            46.0,
            14.0,
            th.noir_ombre(0.20),
        );
        ui.t.moulinet(c, l * e, angle);
        // Une coche se pose sur le logo quand c'est fait.
        if self.montre == 2 {
            let age = (t - self.depuis) as f32;
            let e = ui.anim_de(id("coche"), 0.0, 1.0, Ressort::BRISE);
            let q = pt(c.x + l * 0.42, c.y + l * 0.42);
            ui.t.disque(q, 21.0 * e, th.contenu);
            ui.coche_dessinee(q, 17.0 * e, (age - 0.08).max(0.0), th.succes, BLANC);
        }
        if self.montre == 3 {
            let e = ui.anim_de(id("alerte"), 0.0, 1.0, Ressort::BRISE);
            let q = pt(c.x + l * 0.42, c.y + l * 0.42);
            ui.t.disque(q, 21.0 * e, th.contenu);
            ui.t.disque(q, 17.0 * e, th.danger);
            ui.t.icone(Icone::Fermer, q, 18.0 * e, BLANC);
        }

        let age = (t - self.depuis) as f32;
        let a = if th.anime {
            etape(age, 0.04, 0.24)
        } else {
            1.0
        };
        ui.anime |= a < 1.0;
        ui.t.groupe(a, rect(0.0, 240.0, ui.l, ui.h - 240.0));
        ui.decale(0.0, 10.0 * (1.0 - a));
        let y = 286.0;
        let titre = |ui: &mut Ui, t: &str, c| {
            ui.texte(rect(0.0, y, ui.l, 40.0), t, T_TITRE.centre(), c);
        };
        let milieu = ui.l / 2.0;
        // Entrée vaut le bouton principal, sauf si le clavier est posé sur un autre.
        let entree = !ui.m.focus_visible && ui.touche(Touche::Entree);
        let bouton = |ui: &mut Ui, nom: &str, texte: &str, x: f32, l: f32, g: Genre| {
            let rep = ui.bouton(id(nom), rect(x, 378.0, l, 42.0), texte, None, g);
            rep.clic || entree && g == Genre::Principal
        };
        if self.montre != 1 && ui.touche(Touche::Echap) {
            ui.dire(Msg::Ferme);
        }
        match (self.montre, self.retire) {
            (0, false) => {
                titre(ui, "BreezyShot", th.texte);
                if bouton(
                    ui,
                    "installer",
                    "Installer",
                    milieu - 84.0,
                    168.0,
                    Genre::Principal,
                ) {
                    ui.dire(Msg::Installe);
                }
            }
            (0, true) => {
                titre(ui, "BreezyShot", th.texte);
                if bouton(ui, "annuler", "Annuler", milieu - 161.0, 156.0, Genre::Leve) {
                    ui.dire(Msg::Ferme);
                }
                if bouton(
                    ui,
                    "retirer",
                    "Désinstaller",
                    milieu + 5.0,
                    156.0,
                    Genre::Danger,
                ) {
                    ui.dire(Msg::Installe);
                }
            }
            (1, true) => titre(ui, "Désinstallation…", th.texte),
            (1, false) => {
                let l = 336.0;
                let b = rect(milieu - l / 2.0, y + 18.0, l, 6.0);
                ui.t.arrondi(b, 3.0, th.sillon);
                let plein = rect(b.x, b.y, (l * vue).max(6.0), b.h);
                ui.t.arrondi(
                    plein,
                    3.0,
                    Pinceau::Lineaire {
                        de: b.origine(),
                        a: pt(b.droite(), b.y),
                        arrets: vec![(0.0, th.accent_haut), (1.0, th.accent)],
                    },
                );
                if let Etat::Marche { total, .. } = self.etat {
                    self.total = total;
                }
                let total = self.total;
                let st = Style {
                    famille: Famille::Chiffres,
                    ..T_PETIT
                };
                let mo = |o: f32| format!("{:.1}", o / 1_048_576.0).replace('.', ",");
                let texte = format!("{} Mo sur {} Mo", mo(total as f32 * vue), mo(total as f32));
                ui.texte(rect(b.x, b.bas() + 9.0, l, 20.0), &texte, st, th.texte2);
                ui.texte(
                    rect(b.x, b.bas() + 9.0, l, 20.0),
                    &format!("{} %", (vue * 100.0).round()),
                    st.droite(),
                    th.texte2,
                );
            }
            (2, false) => {
                titre(ui, "BreezyShot est prêt", th.texte);
                if bouton(
                    ui,
                    "essayer",
                    "Essayer une capture",
                    milieu - 191.0,
                    210.0,
                    Genre::Leve,
                ) {
                    ui.dire(Msg::Essaye);
                }
                if bouton(
                    ui,
                    "terminer",
                    "Terminer",
                    milieu + 29.0,
                    162.0,
                    Genre::Principal,
                ) {
                    ui.dire(Msg::Termine);
                }
            }
            (2, true) => {
                titre(ui, "BreezyShot est désinstallé", th.texte);
                if bouton(
                    ui,
                    "fermer",
                    "Fermer",
                    milieu - 78.0,
                    156.0,
                    Genre::Principal,
                ) {
                    ui.dire(Msg::Ferme);
                }
            }
            _ => {
                let t = if self.retire {
                    "Impossible de désinstaller BreezyShot"
                } else {
                    "Impossible d'installer BreezyShot"
                };
                titre(ui, t, th.texte);
                if let Etat::Echec(cause) = &self.etat {
                    ui.texte(
                        rect(0.0, y + 38.0, ui.l, 24.0),
                        cause,
                        T_CORPS.centre(),
                        th.danger,
                    );
                }
                if bouton(
                    ui,
                    "réessayer",
                    "Réessayer",
                    milieu - 78.0,
                    156.0,
                    Genre::Principal,
                ) {
                    ui.dire(Msg::Installe);
                }
            }
        }
        ui.fin_decale();
        ui.t.fin_groupe();
    }
}

// ---------------------------------------------------------------- envol

/// Le logo quitte la fenêtre et rejoint la zone de notification, où vit maintenant l'app.
pub struct Envol {
    pub de: Pt,
    pub vers: Pt,
    depuis: Option<f64>,
}

impl Envol {
    const DUREE: f32 = 0.62;

    pub fn new(de: Pt, vers: Pt) -> Envol {
        Envol {
            de,
            vers,
            depuis: None,
        }
    }
    pub fn peindre(&mut self, ui: &mut Ui) {
        let t = ui.e.temps;
        let p = borne((t - *self.depuis.get_or_insert(t)) as f32 / Self::DUREE);
        if p >= 1.0 || !ui.th.anime {
            ui.dire(Msg::Finie);
            return;
        }
        ui.anime = true;
        let u = entree_sortie(p);
        // Une courbe qui monte d'abord, puis plonge.
        let haut = pt(
            mele(self.de.x, self.vers.x, 0.45),
            self.de.y.min(self.vers.y) - 130.0,
        );
        let a = self.de.vers(haut, u);
        let b = haut.vers(self.vers, u);
        let c = a.vers(b, u);
        let l = mele(Installateur::logo().1, 18.0, u);
        let v = 1.0 - borne((p - 0.86) / 0.14);
        ui.t.groupe(v, Rect::autour(c, l * 2.0, l * 2.0));
        ui.t.moulinet(c, l, u * std::f32::consts::TAU);
        ui.t.fin_groupe();
    }
}
