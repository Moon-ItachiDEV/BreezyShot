//! Le texte de l'image : la lumière balaie, puis les mots se choisissent comme dans une page.

use super::*;
use crate::anim::Ressort;
use crate::app::types::{Lecture as Lue, LigneLue};
use crate::couleur::Pinceau;
use crate::modele::lecture as sens;

#[derive(Default)]
pub enum Lecture {
    #[default]
    Non,
    /// En train de lire, depuis cet instant ; puis ce qui a été lu, montré après le balayage.
    Lit(f64, Option<Lue>),
    Choix {
        lignes: Vec<LigneLue>,
        /// Les mots à plat, en pixels de l'image.
        mots: Vec<Rect>,
        de: Option<usize>,
        a: usize,
    },
}

const BALAYAGE: f64 = 0.55;

impl Lecture {
    pub fn commence(temps: f64) -> Lecture {
        Lecture::Lit(temps, None)
    }
    pub fn active(&self) -> bool {
        !matches!(self, Lecture::Non)
    }
    pub fn lit(&self) -> bool {
        matches!(self, Lecture::Lit(..))
    }
    pub fn choisit(&self) -> bool {
        matches!(self, Lecture::Choix { .. })
    }
    /// Le texte est arrivé ; faux si la lecture a été abandonnée entre-temps.
    pub fn recoit(&mut self, l: Lue) -> bool {
        let Lecture::Lit(_, r) = self else {
            return false;
        };
        *r = Some(l);
        true
    }
    pub fn texte_choisi(&self) -> Option<String> {
        match self {
            Lecture::Choix {
                lignes,
                de: Some(de),
                a,
                ..
            } => Some(sens::choisi(lignes, *de, *a)),
            _ => None,
        }
    }
}

fn proche(mots: &[Rect], p: Pt) -> Option<usize> {
    // La ligne d'abord : un écart en hauteur compte bien plus qu'un écart en largeur.
    let d = |r: &Rect| {
        let dx = (r.x - p.x).max(p.x - r.droite()).max(0.0);
        let dy = (r.y - p.y).max(p.y - r.bas()).max(0.0);
        dx + dy * 8.0
    };
    mots.iter()
        .enumerate()
        .min_by(|a, b| d(a.1).total_cmp(&d(b.1)))
        .map(|x| x.0)
}

impl Editeur {
    pub(super) fn clavier_lecture(&mut self, ui: &mut Ui) {
        if ui.touche(Touche::Echap) {
            self.lecture = Lecture::default();
            return;
        }
        if let Lecture::Choix { mots, de, a, .. } = &mut self.lecture {
            if ui.raccourci('A', false) && !mots.is_empty() {
                *de = Some(0);
                *a = mots.len() - 1;
            }
        }
        if ui.raccourci('C', false) || ui.touche(Touche::Entree) {
            let tout = self.lecture.texte_choisi().is_none();
            self.copie_lecture(ui, tout);
        }
    }

    pub(super) fn copie_lecture(&mut self, ui: &mut Ui, tout: bool) {
        let t = match &self.lecture {
            Lecture::Choix { lignes, .. } if tout => Some(sens::assemble(lignes)),
            l => l.texte_choisi(),
        };
        if let Some(t) = t.filter(|t| !t.is_empty()) {
            self.texte_copie = t;
            self.lecture = Lecture::default();
            ui.dire(Msg::Editeur(Sortie::CopierTexte));
        }
    }

    pub(super) fn lecture_debut(&mut self, p: Pt, z: f32, maj: bool) {
        if let Lecture::Choix { mots, de, a, .. } = &mut self.lecture {
            let dessus = mots.iter().position(|r| r.gonfle(5.0 / z).contient(p));
            match (dessus.or_else(|| proche(mots, p)), maj, *de) {
                (Some(i), true, Some(_)) => *a = i,
                (Some(i), _, _) if dessus.is_some() => {
                    *de = Some(i);
                    *a = i;
                }
                _ => *de = None,
            }
        }
    }
    pub(super) fn lecture_suit(&mut self, p: Pt, tire: bool) {
        if let (Lecture::Choix { mots, de, a, .. }, true) = (&mut self.lecture, tire) {
            if let Some(i) = proche(mots, p) {
                de.get_or_insert(i);
                *a = i;
            }
        }
    }

    pub(super) fn peint_lecture(
        &mut self,
        ui: &mut Ui,
        vers: &dyn Fn(Pt) -> Pt,
        z: f32,
        image: Rect,
    ) {
        let th = ui.th.clone();
        let t = ui.e.temps;
        let cadre = self.h.doc.cadre();
        if let Lecture::Lit(debut, lue) = &mut self.lecture {
            let age = t - *debut;
            if lue.is_some() && (age >= BALAYAGE || !th.anime) {
                let mut lignes = lue.take().unwrap_or_default().lignes;
                // Ce qui a été coupé par le recadrage ne se lit pas.
                for l in &mut lignes {
                    l.mots
                        .retain(|m| cadre.contient(m.r.centre().0, m.r.centre().1));
                }
                lignes.retain(|l| !l.mots.is_empty());
                let mots = lignes
                    .iter()
                    .flat_map(|l| l.mots.iter().map(|m| m.r.en_rect()))
                    .collect();
                self.lecture = Lecture::Choix {
                    lignes,
                    mots,
                    de: None,
                    a: 0,
                };
            } else {
                ui.coupe(image, 0.0);
                ui.t.remplir(image, th.accent.alpha(0.07));
                if th.anime {
                    // Une bande de lumière descend, et repart tant que ça lit.
                    let p = ((age / BALAYAGE) % 1.0) as f32;
                    let h = (image.h * 0.34).clamp(60.0, 220.0);
                    let y = image.y - h + (image.h + h) * p;
                    let b = rect(image.x, y, image.l, h);
                    let c = th.accent;
                    ui.t.remplir(
                        b,
                        Pinceau::Lineaire {
                            de: pt(0.0, b.y),
                            a: pt(0.0, b.bas()),
                            arrets: vec![
                                (0.0, c.alpha(0.0)),
                                (0.92, c.alpha(0.30)),
                                (1.0, BLANC.alpha(0.75)),
                            ],
                        },
                    );
                    ui.anime = true;
                }
                ui.fin_coupe();
            }
        }
        let survol = ui.souris();
        if let Lecture::Choix { mots, de, a, .. } = &self.lecture {
            let k = ui.anim_de(id("mots"), 0.0, 1.0, Ressort::de(0.3, 0.0));
            let bord = (2.5 * z * ui.t.echelle).clamp(1.0, 3.0);
            let boite = |r: &Rect| {
                Rect::de_points(vers(r.origine()), vers(pt(r.droite(), r.bas()))).gonfle(bord)
            };
            // L'image se voile, les mots restent clairs.
            let trous = mots
                .iter()
                .map(|r| (crate::chemin::Chemin::arrondi(boite(r), [3.0; 4]), 0.0))
                .collect();
            let e = Encre {
                traces: vec![(crate::chemin::Chemin::arrondi(image, [0.0; 4]), 0.0)],
                gommes: trous,
            };
            if mots.len() < 1500 {
                ui.t.remplir(
                    Forme::Encre(Arc::new(e)),
                    crate::couleur::hexa(0x10141C, 0.40 * k),
                );
            }
            let choix = de.map(|d| (d.min(*a), d.max(*a)));
            for (i, r) in mots.iter().enumerate() {
                let b = boite(r);
                if choix.is_some_and(|(x, y)| (x..=y).contains(&i)) {
                    ui.t.arrondi(b, 3.0, th.accent.alpha(0.36));
                } else if survol.is_some_and(|s| b.contient(s)) {
                    ui.t.arrondi(b, 3.0, th.accent.alpha(0.18));
                }
            }
        }
    }
}
