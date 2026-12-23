//! Couleurs sRVB à alpha droit, et pinceaux.

use crate::geo::{Affine, Pt};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Couleur {
    pub r: f32,
    pub v: f32,
    pub b: f32,
    pub a: f32,
}

pub const fn hex(c: u32) -> Couleur {
    Couleur {
        r: ((c >> 16) & 0xff) as f32 / 255.0,
        v: ((c >> 8) & 0xff) as f32 / 255.0,
        b: (c & 0xff) as f32 / 255.0,
        a: 1.0,
    }
}
pub const fn hexa(c: u32, a: f32) -> Couleur {
    let c = hex(c);
    Couleur { a, ..c }
}
pub const BLANC: Couleur = hex(0xFFFFFF);
pub const NOIR: Couleur = hex(0x000000);
pub const RIEN: Couleur = hexa(0x000000, 0.0);

impl Couleur {
    pub fn alpha(self, a: f32) -> Couleur {
        Couleur {
            a: self.a * a,
            ..self
        }
    }
    pub fn opaque(self) -> Couleur {
        Couleur { a: 1.0, ..self }
    }
    pub fn vers(self, c: Couleur, t: f32) -> Couleur {
        let t = t.clamp(0.0, 1.0);
        // Mélange prémultiplié : une couleur transparente ne salit pas la teinte.
        let a = self.a + (c.a - self.a) * t;
        if a <= 0.0 {
            return Couleur { a: 0.0, ..c };
        }
        let m = |x: f32, y: f32| (x * self.a * (1.0 - t) + y * c.a * t) / a;
        Couleur {
            r: m(self.r, c.r),
            v: m(self.v, c.v),
            b: m(self.b, c.b),
            a,
        }
    }
    /// `self` posé sur un fond opaque.
    pub fn sur(self, fond: Couleur) -> Couleur {
        let m = |x: f32, y: f32| y + (x - y) * self.a;
        Couleur {
            r: m(self.r, fond.r),
            v: m(self.v, fond.v),
            b: m(self.b, fond.b),
            a: 1.0,
        }
    }
    pub fn clarte(self) -> f32 {
        let l = |c: f32| {
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * l(self.r) + 0.7152 * l(self.v) + 0.0722 * l(self.b)
    }
    pub fn contraste(self, autre: Couleur) -> f32 {
        let (a, b) = (self.clarte(), autre.clarte());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
    /// Noir ou blanc, ce qui se lit le mieux par-dessus.
    pub fn encre(self) -> Couleur {
        if self.clarte() > 0.42 {
            hex(0x15171C)
        } else {
            BLANC
        }
    }
    pub fn octets(self) -> [u8; 4] {
        let o = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
        [o(self.r), o(self.v), o(self.b), o(self.a)]
    }
    pub fn code(self) -> u32 {
        let [r, v, b, _] = self.octets();
        ((r as u32) << 16) | ((v as u32) << 8) | b as u32
    }
    pub fn texte_hex(self) -> String {
        format!("#{:06X}", self.code())
    }
    pub fn lire_hex(t: &str) -> Option<Couleur> {
        let t = t.trim().trim_start_matches('#');
        if !t.is_ascii() {
            return None;
        }
        let long = match t.len() {
            3 => t.chars().flat_map(|c| [c, c]).collect::<String>(),
            6 => t.to_string(),
            _ => return None,
        };
        u32::from_str_radix(&long, 16).ok().map(hex)
    }
    pub fn tsl(self) -> (f32, f32, f32) {
        let (r, v, b) = (self.r, self.v, self.b);
        let max = r.max(v).max(b);
        let min = r.min(v).min(b);
        let l = (max + min) / 2.0;
        let d = max - min;
        if d < 1e-6 {
            return (0.0, 0.0, l);
        }
        let s = d / (1.0 - (2.0 * l - 1.0).abs()).max(1e-6);
        let t = if max == r {
            ((v - b) / d).rem_euclid(6.0)
        } else if max == v {
            (b - r) / d + 2.0
        } else {
            (r - v) / d + 4.0
        };
        (t * 60.0, s.min(1.0), l)
    }
    pub fn de_tsv(t: f32, s: f32, val: f32) -> Couleur {
        let c = val * s;
        let h = t.rem_euclid(360.0) / 60.0;
        let x = c * (1.0 - (h.rem_euclid(2.0) - 1.0).abs());
        let (r, v, b) = match h as u32 {
            0 => (c, x, 0.0),
            1 => (x, c, 0.0),
            2 => (0.0, c, x),
            3 => (0.0, x, c),
            4 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        let m = val - c;
        Couleur {
            r: r + m,
            v: v + m,
            b: b + m,
            a: 1.0,
        }
    }
    pub fn tsv(self) -> (f32, f32, f32) {
        let max = self.r.max(self.v).max(self.b);
        let min = self.r.min(self.v).min(self.b);
        let (t, _, _) = self.tsl();
        (t, if max > 0.0 { (max - min) / max } else { 0.0 }, max)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Pinceau {
    Uni(Couleur),
    /// Dégradé le long d'un segment, en unités de la toile.
    Lineaire {
        de: Pt,
        a: Pt,
        arrets: Vec<(f32, Couleur)>,
    },
    Radial {
        c: Pt,
        r: f32,
        arrets: Vec<(f32, Couleur)>,
    },
}

impl From<Couleur> for Pinceau {
    fn from(c: Couleur) -> Self {
        Pinceau::Uni(c)
    }
}

impl Pinceau {
    pub fn vertical(y0: f32, y1: f32, haut: Couleur, bas: Couleur) -> Pinceau {
        Pinceau::Lineaire {
            de: Pt { x: 0.0, y: y0 },
            a: Pt { x: 0.0, y: y1 },
            arrets: vec![(0.0, haut), (1.0, bas)],
        }
    }
    pub fn alpha(self, k: f32) -> Pinceau {
        let f = |a: Vec<(f32, Couleur)>| a.into_iter().map(|(p, c)| (p, c.alpha(k))).collect();
        match self {
            Pinceau::Uni(c) => Pinceau::Uni(c.alpha(k)),
            Pinceau::Lineaire { de, a, arrets } => Pinceau::Lineaire {
                de,
                a,
                arrets: f(arrets),
            },
            Pinceau::Radial { c, r, arrets } => Pinceau::Radial {
                c,
                r,
                arrets: f(arrets),
            },
        }
    }
    pub fn transforme(self, m: &Affine) -> Pinceau {
        match self {
            Pinceau::Uni(c) => Pinceau::Uni(c),
            Pinceau::Lineaire { de, a, arrets } => Pinceau::Lineaire {
                de: m.applique(de),
                a: m.applique(a),
                arrets,
            },
            Pinceau::Radial { c, r, arrets } => Pinceau::Radial {
                c: m.applique(c),
                r: r * m.facteur(),
                arrets,
            },
        }
    }
    pub fn invisible(&self) -> bool {
        match self {
            Pinceau::Uni(c) => c.a <= 0.001,
            Pinceau::Lineaire { arrets, .. } | Pinceau::Radial { arrets, .. } => {
                arrets.iter().all(|(_, c)| c.a <= 0.001)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_code_se_relit() {
        let c = Couleur::lire_hex("#0A9fE0").unwrap();
        assert_eq!(c.texte_hex(), "#0A9FE0");
        assert_eq!(Couleur::lire_hex("fff").unwrap().code(), 0xFFFFFF);
        assert!(Couleur::lire_hex("12").is_none());
        assert!(Couleur::lire_hex("éééééé").is_none());
    }

    #[test]
    fn teinte_aller_retour() {
        for c in [0xFF7E6B, 0x0067C0, 0x112233, 0x00FF00] {
            let (t, s, v) = hex(c).tsv();
            assert_eq!(Couleur::de_tsv(t, s, v).code(), c, "{c:06X}");
        }
    }
}
