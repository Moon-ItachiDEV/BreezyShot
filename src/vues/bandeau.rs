//! Bandeau : une pilule en haut de l'écran. Un succès passe, une erreur reste avec sa cause.

use super::{etape, Presence};
use crate::anim::Ressort;
use crate::app::{Msg, Suivant};
use crate::composants::{Genre, T_FORT, T_PETIT};
use crate::couleur::{Couleur, BLANC};
use crate::geo::{pt, rect, Affine, Rect};
use crate::icones::Icone;
use crate::pixels::Image;
use crate::ui::{id, Ui};

const MARGE: f32 = 56.0;
pub const LARGEUR: f32 = 580.0 + 2.0 * MARGE;
pub const HAUTEUR: f32 = 96.0 + 2.0 * MARGE;
/// Place de la fenêtre pour que la pilule soit à 64 px du haut.
pub const HAUT: f32 = 64.0 - MARGE;

#[derive(Clone, Debug, PartialEq)]
pub enum Ton {
    Succes,
    Info,
    Erreur { cause: String, dossier: bool },
}

#[derive(Clone, Debug)]
pub struct Annonce {
    pub texte: String,
    pub ton: Ton,
    /// La couleur copiée par la pipette.
    pub couleur: Option<Couleur>,
    /// Un bouton à droite : ouvrir le lien lu, réessayer.
    pub suite: Option<(&'static str, Suivant)>,
}

pub struct Bandeau {
    annonce: Annonce,
    pub fond: Option<Image>,
    pub presence: Presence,
    debut: Option<f64>,
    tour: u32,
}

impl Bandeau {
    pub fn new(annonce: Annonce) -> Bandeau {
        Bandeau {
            annonce,
            fond: None,
            presence: Presence::default(),
            debut: None,
            tour: 0,
        }
    }

    /// Une nouvelle annonce prend la place de l'ancienne sans refermer la pilule.
    pub fn remplace(&mut self, a: Annonce) {
        self.annonce = a;
        self.debut = None;
        self.tour += 1;
        self.presence.revient();
    }

    pub fn texte(&self) -> &str {
        &self.annonce.texte
    }
    pub fn erreur(&self) -> bool {
        matches!(self.annonce.ton, Ton::Erreur { .. })
    }

    pub fn peindre(&mut self, ui: &mut Ui) {
        let t = ui.e.temps;
        let age = (t - *self.debut.get_or_insert(t)) as f32;
        let th = ui.th.clone();
        let p = self.presence.joue(ui);
        let a = self.annonce.clone();
        let erreur = matches!(a.ton, Ton::Erreur { .. });

        let l_texte = ui.largeur(&a.texte, T_FORT);
        let (cible, cause) = match &a.ton {
            Ton::Erreur { cause, dossier } => {
                let bouton = if *dossier {
                    ui.largeur_bouton("Choisir un dossier", false) + 14.0
                } else {
                    0.0
                };
                let place = LARGEUR - 2.0 * MARGE - 45.0 - 46.0 - bouton;
                let l_cause = ui.largeur(cause, T_PETIT).min(place) + 2.0;
                let h_cause = ui.mise(cause, T_PETIT, Some(l_cause)).h;
                let l = 45.0 + l_texte.max(l_cause) + 46.0 + bouton;
                (
                    rect(0.0, 0.0, l, 43.0 + h_cause),
                    Some((cause.clone(), *dossier, bouton)),
                )
            }
            _ => {
                let bouton = a
                    .suite
                    .as_ref()
                    .map(|s| ui.largeur_bouton(s.0, false) + 6.0)
                    .unwrap_or(0.0);
                (rect(0.0, 0.0, l_texte + 60.0 + bouton, 44.0), None)
            }
        };
        let l = ui.anim(id("l"), cible.l, Ressort::SOUPLE);
        let h = ui.anim(id("h"), cible.h, Ressort::SOUPLE);
        let r = rect(ui.l / 2.0 - l / 2.0, MARGE, l, h);
        let rayon = (h / 2.0).min(22.0);
        ui.t.groupe(p.clamp(0.0, 1.0), rect(0.0, 0.0, ui.l, ui.h));
        ui.t.pousse(
            Affine::autour(r.centre(), 0.90 + 0.10 * p, 0.0)
                .puis(Affine::deplace(0.0, -14.0 * (1.0 - p))),
        );
        let vf = ui.oui(id("fond"), self.fond.is_some(), Ressort::de(0.25, 0.0));
        ui.panneau_fondu(r, rayon, &self.fond, vf);
        ui.solide(r);
        let rep = ui.zone(id("pilule"), r);
        ui.coupe(r, rayon);
        let centre = pt(
            r.x + 25.0,
            if cause.is_some() {
                r.y + 21.5
            } else {
                r.centre().y
            },
        );
        let i_marque = id(("marque", self.tour));
        let depuis = ui.age(i_marque);
        match (&a.ton, a.couleur) {
            (Ton::Succes, Some(c)) => {
                let k = if th.anime {
                    crate::anim::elan(depuis / 0.35)
                } else {
                    1.0
                };
                ui.anime |= depuis < 0.4 && th.anime;
                ui.t.disque(centre, 10.0 * k, c);
                ui.t.cercle(centre, 10.0 * k - 0.5, 1.0, th.texte.alpha(0.22));
            }
            (Ton::Succes, None) => {
                let encre = if th.sombre {
                    crate::couleur::hex(0x06210F)
                } else {
                    BLANC
                };
                ui.coche_dessinee(centre, 10.0, depuis, th.succes, encre)
            }
            (Ton::Info, _) => ui.t.icone(Icone::Info, centre, 21.0, th.accent_texte),
            (Ton::Erreur { .. }, _) => ui.t.icone(Icone::Alerte, centre, 21.0, th.danger),
        }
        let v = if th.anime {
            etape(depuis, 0.04, 0.2)
        } else {
            1.0
        };
        ui.anime |= v < 1.0;
        let x = r.x + 45.0 + 6.0 * (1.0 - v);
        match cause {
            None => {
                ui.texte(
                    rect(x, r.y, l_texte + 4.0, r.h),
                    &a.texte,
                    T_FORT,
                    th.texte.alpha(v),
                );
                if let Some((nom, suite)) = &a.suite {
                    let l = ui.largeur_bouton(nom, false) - 6.0;
                    let b = rect(r.droite() - l - 7.0, r.centre().y - 15.0, l, 30.0);
                    let rep = ui.bouton(id("suite"), b, nom, None, Genre::Principal);
                    if rep.clic {
                        self.presence.sort(t);
                        ui.dire(Msg::Suite(suite.clone()));
                    }
                }
            }
            Some((cause, dossier, bouton)) => {
                let droite = r.droite() - 44.0 - bouton;
                ui.texte(
                    rect(x, r.y + 11.0, droite - x, 20.0),
                    &a.texte,
                    T_FORT,
                    th.texte.alpha(v),
                );
                ui.paragraphe(
                    rect(x, r.y + 31.0, droite - r.x - 45.0, 60.0),
                    &cause,
                    T_PETIT,
                    th.texte2.alpha(v),
                );
                if dossier {
                    let b = rect(droite + 8.0, r.centre().y - 16.0, bouton - 14.0, 32.0);
                    if ui
                        .bouton(
                            id("dossier"),
                            b,
                            "Choisir un dossier",
                            None,
                            Genre::Principal,
                        )
                        .clic
                    {
                        self.presence.sort(t);
                        ui.dire(Msg::ChoisitDossier);
                    }
                }
                let f = Rect::autour(pt(r.droite() - 23.0, r.centre().y), 28.0, 28.0);
                if ui
                    .bouton_icone_si(id("fermer"), f, Icone::Fermer, 14.0, Genre::Discret, true)
                    .clic
                {
                    self.presence.sort(t);
                }
            }
        }
        ui.fin_coupe();
        ui.t.retire();
        ui.t.fin_groupe();
        if !erreur && !self.presence.part() {
            let duree: f32 = if a.suite.is_some() { 6.0 } else { 2.5 };
            if ui.e.souris.is_some_and(|s| r.contient(s)) {
                self.debut = Some(t - (duree - 1.0).min(age) as f64);
            } else if age >= duree || rep.clic {
                self.presence.sort(t);
                ui.anime = true;
            } else {
                ui.reveille_dans(duree - age);
            }
        }
    }
}
