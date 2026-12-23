//! Texte mis en page. Le moteur (DirectWrite, ou rustybuzz hors de Windows) mesure et
//! coupe ; l'interface ne manipule que le résultat.

use std::any::Any;
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Famille {
    /// Segoe UI Variable, taille optique choisie selon le corps.
    Interface,
    Chiffres,
    Mono,
    Serif,
    Main,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Aligne {
    Gauche,
    Centre,
    Droite,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub famille: Famille,
    pub corps: f32,
    pub graisse: u16,
    pub italique: bool,
    pub aligne: Aligne,
    /// Hauteur de ligne ; 0 : celle de la police.
    pub ligne: f32,
    /// Une seule ligne, coupée par « … » si elle dépasse.
    pub coupe: bool,
}

impl Style {
    pub const fn de(corps: f32, graisse: u16) -> Style {
        Style {
            famille: Famille::Interface,
            corps,
            graisse,
            italique: false,
            aligne: Aligne::Gauche,
            ligne: 0.0,
            coupe: false,
        }
    }
    pub const fn centre(self) -> Style {
        Style {
            aligne: Aligne::Centre,
            ..self
        }
    }
    pub const fn droite(self) -> Style {
        Style {
            aligne: Aligne::Droite,
            ..self
        }
    }
    pub const fn gras(self, graisse: u16) -> Style {
        Style { graisse, ..self }
    }
    pub const fn coupe(self) -> Style {
        Style {
            coupe: true,
            ..self
        }
    }
    pub const fn famille(self, famille: Famille) -> Style {
        Style { famille, ..self }
    }
    pub const fn ligne(self, ligne: f32) -> Style {
        Style { ligne, ..self }
    }
    pub fn cle(&self) -> (Famille, u32, u16, bool, Aligne, u32, bool) {
        (
            self.famille,
            (self.corps * 64.0) as u32,
            self.graisse,
            self.italique,
            self.aligne,
            (self.ligne * 64.0) as u32,
            self.coupe,
        )
    }
}

#[derive(Clone, Debug, Default)]
pub struct Ligne {
    /// Octets du texte couverts par la ligne (saut de ligne compris dans `fin`).
    pub debut: usize,
    pub fin: usize,
    pub x: f32,
    pub y: f32,
    pub l: f32,
    pub h: f32,
    pub base: f32,
    /// Limites entre caractères : (octet, abscisse), la dernière en fin de ligne.
    pub bornes: Vec<(usize, f32)>,
}

pub struct Mise {
    pub texte: Rc<str>,
    pub style: Style,
    pub l: f32,
    pub h: f32,
    pub lignes: Vec<Ligne>,
    pub natif: Box<dyn Any>,
}

impl Mise {
    /// Position du curseur pour un octet : x, haut, hauteur.
    pub fn curseur(&self, octet: usize) -> (f32, f32, f32) {
        let mut vu = None;
        for (i, li) in self.lignes.iter().enumerate() {
            let derniere = i + 1 == self.lignes.len();
            if octet < li.debut || (octet >= li.fin && !derniere) {
                continue;
            }
            let x = li
                .bornes
                .iter()
                .rev()
                .find(|(o, _)| *o <= octet)
                .map(|b| b.1)
                .unwrap_or(li.x);
            vu = Some((x, li.y, li.h));
            break;
        }
        vu.unwrap_or((0.0, 0.0, self.style.corps * 1.35))
    }

    /// L'octet le plus proche d'un point.
    pub fn octet_en(&self, x: f32, y: f32) -> usize {
        let Some(li) = self
            .lignes
            .iter()
            .find(|l| y < l.y + l.h)
            .or(self.lignes.last())
        else {
            return 0;
        };
        li.bornes
            .iter()
            .min_by(|a, b| (a.1 - x).abs().total_cmp(&(b.1 - x).abs()))
            .map(|b| b.0)
            .unwrap_or(li.debut)
    }

    /// Rectangles couvrant une sélection : (x, y, l, h).
    pub fn bandes(&self, a: usize, b: usize) -> Vec<(f32, f32, f32, f32)> {
        let (a, b) = (a.min(b), a.max(b));
        self.lignes
            .iter()
            .filter(|l| a < l.fin.max(l.debut + 1) && b > l.debut)
            .map(|l| {
                let x = |o: usize| {
                    l.bornes
                        .iter()
                        .rev()
                        .find(|(p, _)| *p <= o)
                        .map(|v| v.1)
                        .unwrap_or(l.x)
                };
                let x0 = x(a.max(l.debut));
                let x1 = x(b.min(l.fin));
                (x0, l.y, (x1 - x0).max(3.0), l.h)
            })
            .collect()
    }
}

pub trait Polices {
    /// Met en page ; `largeur` : coupe aux mots. Le résultat est gardé d'une image à l'autre.
    fn mettre(&self, texte: &str, style: &Style, largeur: Option<f32>) -> Rc<Mise>;
}
