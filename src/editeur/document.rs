//! Document de l'éditeur : annotations, recadrage, fond et historique, en pixels de l'image.
//! Le JSON est celui des fichiers `.breezy` ; il vient du disque, donc rien n'y est cru.

use crate::chemin::Chemin;
use crate::couleur::{hex, Couleur};
use crate::dessin::Encre;
use crate::geo::{distance_segment, pt, rect, rect_px, Pt, Rect, RectPx};
use serde_json::{json, Map, Value};
use std::sync::Arc;

pub const TRAITS: [f32; 3] = [3.0, 5.0, 8.0];
pub const TRAITS_SURLIGNEUR: [f32; 3] = [16.0, 24.0, 34.0];
pub const TAILLES_TEXTE: [f32; 3] = [20.0, 28.0, 40.0];
pub const RAYONS_NUMERO: [f32; 3] = [12.0, 16.0, 21.0];
pub const MARGES_FOND: [f32; 3] = [32.0, 56.0, 88.0];
pub const ARRONDIS_FOND: [f32; 3] = [0.0, 12.0, 20.0];
pub const COULEURS: [(u32, &str); 6] = [
    (0xE5484D, "Rouge"),
    (0xFFD43B, "Jaune"),
    (0x30A46C, "Vert"),
    (0x0090FF, "Bleu"),
    (0x1A1A1A, "Noir"),
    (0xFFFFFF, "Blanc"),
];
/// Les dégradés du fond, en diagonale.
pub const DEGRADES: [(&str, u32, u32); 6] = [
    ("Aurore", 0x6366F1, 0xEC4899),
    ("Océan", 0x0EA5E9, 0x2563EB),
    ("Crépuscule", 0xF97316, 0xDB2777),
    ("Menthe", 0x10B981, 0x06B6D4),
    ("Ardoise", 0x334155, 0x0F172A),
    ("Sable", 0xFDE68A, 0xF59E0B),
];
const PAS_MAX: usize = 200;
const PAS_ANGLE: f32 = std::f32::consts::PI / 12.0;
const DECALAGE_COPIE: f32 = 16.0;
/// Creux à l'arrière d'une pointe de flèche, en part de sa longueur.
const ENCOCHE: f32 = 0.72;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StyleTexte {
    Simple,
    Contour,
    Etiquette,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cache {
    Pixels,
    Flou,
    Bloc,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Corps {
    Fleche {
        a: Pt,
        b: Pt,
        c: Option<Pt>,
        double: bool,
    },
    Rectangle {
        r: Rect,
        plein: bool,
        arrondi: f32,
    },
    Ellipse {
        r: Rect,
        plein: bool,
    },
    Ligne {
        a: Pt,
        b: Pt,
    },
    Stylo(Vec<Pt>),
    Surligneur(Vec<Pt>),
    /// `boite` : la place du texte, mesurée par la vue.
    Texte {
        en: Pt,
        texte: String,
        taille: f32,
        gras: bool,
        style: StyleTexte,
        boite: (f32, f32),
    },
    Numero {
        c: Pt,
        rayon: f32,
        ordre: f64,
    },
    Masque {
        r: Rect,
        cache: Cache,
        force: u8,
        graine: u32,
    },
    Projecteur {
        r: Rect,
        ovale: bool,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Passage {
    pub largeur: f32,
    pub points: Vec<Pt>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Objet {
    pub id: u32,
    pub corps: Corps,
    pub couleur: Couleur,
    pub epaisseur: u8,
    pub opacite: f32,
    pub gommes: Vec<Passage>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Poignee {
    A,
    B,
    /// Milieu d'une flèche.
    Courbe,
    /// Coins : haut gauche, haut droite, bas droite, bas gauche.
    Coin(u8),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fond {
    pub uni: bool,
    pub degrade: u8,
    pub couleur: Couleur,
    pub marge: u8,
    pub arrondi: u8,
    pub ombre: bool,
}

impl Default for Fond {
    fn default() -> Fond {
        Fond {
            uni: false,
            degrade: 0,
            couleur: hex(0xE8ECF2),
            marge: 1,
            arrondi: 1,
            ombre: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Document {
    pub l: u32,
    pub h: u32,
    pub objets: Vec<Arc<Objet>>,
    pub recadrage: Option<RectPx>,
    pub fond: Option<Fond>,
    suivant: u32,
}

// ---------------------------------------------------------------- géométrie

fn cadre_de(p: &[Pt], marge: f32) -> Rect {
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for q in p {
        x0 = x0.min(q.x);
        y0 = y0.min(q.y);
        x1 = x1.max(q.x);
        y1 = y1.max(q.y);
    }
    if p.is_empty() {
        return Rect::default();
    }
    rect(
        x0 - marge,
        y0 - marge,
        x1 - x0 + 2.0 * marge,
        y1 - y0 + 2.0 * marge,
    )
}

fn distance_ligne(p: Pt, l: &[Pt]) -> f32 {
    if l.len() == 1 {
        return (p - l[0]).norme();
    }
    l.windows(2)
        .map(|s| distance_segment(p, s[0], s[1]))
        .fold(f32::MAX, f32::min)
}

/// Point et direction d'une flèche, droite ou courbe, à `t` de son départ.
fn sur_fleche(a: Pt, b: Pt, c: Option<Pt>, t: f32) -> (Pt, Pt) {
    let c = c.unwrap_or(a.vers(b, 0.5));
    let (p, q) = (a.vers(c, t), c.vers(b, t));
    let d = (q - p).unite();
    (
        p.vers(q, t),
        if d.norme() < 0.5 { (b - a).unite() } else { d },
    )
}

fn points_fleche(a: Pt, b: Pt, c: Option<Pt>, n: usize) -> Vec<Pt> {
    if c.is_none() {
        return vec![a, b];
    }
    (0..=n)
        .map(|i| sur_fleche(a, b, c, i as f32 / n as f32).0)
        .collect()
}

/// Où le corps entre dans la pointe, longue de `h`, et le sens de celle-ci : dans l'axe du
/// corps, même quand la flèche est courbe.
fn entree_pointe(a: Pt, b: Pt, c: Option<Pt>, h: f32, au_bout: bool) -> (f32, Pt) {
    let bout = if au_bout { b } else { a };
    let en = |k: f32| if au_bout { 1.0 - k } else { k };
    let (mut pres, mut loin) = (0.0, 0.5);
    for _ in 0..16 {
        let k = (pres + loin) / 2.0;
        if (sur_fleche(a, b, c, en(k)).0 - bout).norme() < h * ENCOCHE {
            pres = k;
        } else {
            loin = k;
        }
    }
    let t = en(loin);
    (t, (bout - sur_fleche(a, b, c, t).0).unite())
}

fn longueur(l: &[Pt]) -> f32 {
    l.windows(2).map(|s| (s[1] - s[0]).norme()).sum()
}

fn ellipse_points(r: &Rect) -> Vec<Pt> {
    let c = r.centre();
    (0..=48)
        .map(|i| {
            let (s, k) = (i as f32 / 48.0 * std::f32::consts::TAU).sin_cos();
            pt(c.x + k * r.l / 2.0, c.y + s * r.h / 2.0)
        })
        .collect()
}

/// Ligne lissée passant près de chaque point.
pub fn ligne_lisse(p: &[Pt]) -> Chemin {
    let mut c = Chemin::new();
    let Some(d) = p.first() else { return c };
    c.va(d.x, d.y);
    if p.len() < 3 {
        let f = p[p.len() - 1];
        c.ligne(if p.len() == 1 { f.x + 0.01 } else { f.x }, f.y);
        return c;
    }
    for i in 1..p.len() - 1 {
        c.quad(p[i], p[i].vers(p[i + 1], 0.5));
    }
    let f = p[p.len() - 1];
    c.ligne(f.x, f.y);
    c
}

/// Lissage d'un trait à main levée, à la fin du geste (Chaikin, deux fois).
pub fn lisse(p: &[Pt]) -> Vec<Pt> {
    fn une(p: &[Pt]) -> Vec<Pt> {
        if p.len() < 3 {
            return p.to_vec();
        }
        let mut r = vec![p[0]];
        for s in p.windows(2) {
            r.push(s[0].vers(s[1], 0.25));
            r.push(s[0].vers(s[1], 0.75));
        }
        r.push(p[p.len() - 1]);
        r
    }
    une(&une(p))
}

/// Presque droit : le trait à main levée devient une droite, calée sur un axe tout proche.
pub fn redresse(p: &[Pt]) -> Option<Vec<Pt>> {
    let (a, b) = (*p.first()?, *p.last()?);
    let l = (b - a).norme();
    if l < 24.0 || p.iter().any(|q| distance_segment(*q, a, b) > l * 0.08) {
        return None;
    }
    let d = b - a;
    let b = if (d.y / l).abs() < 0.07 {
        pt(b.x, a.y)
    } else if (d.x / l).abs() < 0.07 {
        pt(a.x, b.y)
    } else {
        b
    };
    Some(vec![a, b])
}

/// Maj : la direction se cale tous les 15°.
pub fn cale(a: Pt, b: Pt) -> Pt {
    let d = b - a;
    let (s, c) = ((d.angle() / PAS_ANGLE).round() * PAS_ANGLE).sin_cos();
    a + pt(c, s) * d.norme()
}

/// Rectangle entre deux points ; `carre` : mêmes côtés.
pub fn boite(a: Pt, b: Pt, carre: bool) -> Rect {
    let mut d = b - a;
    if carre {
        let c = d.x.abs().max(d.y.abs());
        d = pt(c.copysign(d.x), c.copysign(d.y));
    }
    Rect::de_points(a, a + d)
}

impl Objet {
    pub fn new(corps: Corps, couleur: Couleur, epaisseur: u8, opacite: f32) -> Objet {
        Objet {
            id: 0,
            corps,
            couleur,
            epaisseur,
            opacite,
            gommes: Vec::new(),
        }
    }

    pub fn trait_(&self) -> f32 {
        let i = self.epaisseur.min(2) as usize;
        if matches!(self.corps, Corps::Surligneur(_)) {
            TRAITS_SURLIGNEUR[i]
        } else {
            TRAITS[i]
        }
    }

    /// Trop petit pour se voir : un tracé revenu à son point de départ.
    pub fn infime(&self, z: f32) -> bool {
        let mini = (4.0 / z).max(0.8);
        match &self.corps {
            Corps::Fleche { a, b, .. } | Corps::Ligne { a, b } => (*b - *a).norme() < mini,
            Corps::Rectangle { r, plein, .. } | Corps::Ellipse { r, plein } => {
                r.l.max(r.h) < mini || (*plein && r.l.min(r.h) < 1.0)
            }
            // Ceux-là ne couvrent rien s'ils sont plats ; fins, ils cachent encore une ligne.
            Corps::Masque { r, .. } | Corps::Projecteur { r, .. } => {
                r.l.max(r.h) < mini || r.l.min(r.h) < 1.0
            }
            _ => false,
        }
    }

    /// La gomme l'entame là où elle passe ; les autres objets sont entiers.
    pub fn est_encre(&self) -> bool {
        !matches!(
            self.corps,
            Corps::Texte { .. }
                | Corps::Numero { .. }
                | Corps::Masque { .. }
                | Corps::Projecteur { .. }
        )
    }

    /// Longueur de la pointe d'une flèche.
    fn pointe(&self) -> f32 {
        match &self.corps {
            Corps::Fleche { a, b, c, double } => {
                let l = longueur(&points_fleche(*a, *b, *c, 32));
                let part = if *double { 0.4 } else { 0.55 };
                (l * part).min(self.trait_() * 3.4 + 14.0)
            }
            _ => 0.0,
        }
    }

    /// Boîte de la forme : contour de choix et poignées.
    pub fn cadre(&self) -> Rect {
        match &self.corps {
            Corps::Fleche { a, b, c, .. } => {
                cadre_de(&points_fleche(*a, *b, *c, 16), self.pointe() * 0.6)
            }
            Corps::Ligne { a, b } => cadre_de(&[*a, *b], self.trait_()),
            Corps::Rectangle { r, .. } | Corps::Ellipse { r, .. } => *r,
            Corps::Masque { r, .. } | Corps::Projecteur { r, .. } => *r,
            Corps::Stylo(p) | Corps::Surligneur(p) => cadre_de(p, self.trait_() / 2.0),
            Corps::Texte { en, boite, .. } => rect(en.x, en.y, boite.0, boite.1),
            Corps::Numero { c, rayon, .. } => Rect::autour(*c, 2.0 * rayon, 2.0 * rayon),
        }
    }

    pub fn poignees(&self) -> Vec<(Pt, Poignee)> {
        match &self.corps {
            Corps::Fleche { a, b, c, .. } => {
                vec![
                    (*a, Poignee::A),
                    (*b, Poignee::B),
                    (sur_fleche(*a, *b, *c, 0.5).0, Poignee::Courbe),
                ]
            }
            Corps::Ligne { a, b } => vec![(*a, Poignee::A), (*b, Poignee::B)],
            _ => (0..4)
                .zip(self.cadre().coins())
                .map(|(i, p)| (p, Poignee::Coin(i)))
                .collect(),
        }
    }

    /// Lignes d'encre et demi-largeur autour, pour la prise et la gomme.
    fn lignes(&self) -> Vec<(Vec<Pt>, f32)> {
        let d = self.trait_() / 2.0;
        match &self.corps {
            Corps::Stylo(p) | Corps::Surligneur(p) => vec![(p.clone(), d)],
            Corps::Ligne { a, b } => vec![(vec![*a, *b], d)],
            Corps::Rectangle { r, .. } => {
                let c = r.coins();
                vec![(vec![c[0], c[1], c[2], c[3], c[0]], d)]
            }
            Corps::Ellipse { r, .. } => vec![(ellipse_points(r), d)],
            Corps::Fleche { a, b, c, double } => {
                let mut v = vec![(points_fleche(*a, *b, *c, 20), d * 1.2)];
                let h = self.pointe();
                let mut tete = |p: Pt, u: Pt| {
                    let m = p - u * (h * 0.5);
                    v.push((vec![p, m], h * 0.26));
                    v.push((vec![m, p - u * h], h * 0.52));
                };
                tete(*b, entree_pointe(*a, *b, *c, h, true).1);
                if *double {
                    tete(*a, entree_pointe(*a, *b, *c, h, false).1);
                }
                v
            }
            _ => Vec::new(),
        }
    }

    fn plein_contient(&self, p: Pt) -> bool {
        match &self.corps {
            Corps::Rectangle { r, plein: true, .. } => r.contient(p),
            Corps::Ellipse { r, plein: true } => dans_ellipse(r, p) <= 1.0,
            _ => false,
        }
    }

    fn gomme_en(&self, p: Pt) -> bool {
        self.gommes
            .iter()
            .any(|g| distance_ligne(p, &g.points) <= g.largeur / 2.0)
    }

    /// Le point est-il sur l'objet, à `tol` près ?
    pub fn touche(&self, p: Pt, tol: f32) -> bool {
        let t = self.trait_();
        match &self.corps {
            Corps::Projecteur { r, ovale } => {
                // Seul le bord se prend : ce qu'il éclaire reste à portée.
                let m = tol + 7.0;
                if *ovale {
                    (dans_ellipse(r, p) - 1.0).abs() * r.l.min(r.h) / 2.0 < m
                } else {
                    r.gonfle(m).contient(p)
                        && !(r.l > 2.0 * m && r.h > 2.0 * m && r.reduit(m).contient(p))
                }
            }
            Corps::Texte { .. } | Corps::Numero { .. } | Corps::Masque { .. } => {
                self.cadre().gonfle(tol).contient(p)
            }
            _ => {
                if self.plein_contient(p) {
                    return !self.gomme_en(p);
                }
                let marge = if matches!(self.corps, Corps::Surligneur(_)) {
                    2.0
                } else {
                    t.max(tol)
                };
                let pres = self
                    .lignes()
                    .iter()
                    .any(|(l, d)| distance_ligne(p, l) < d + marge);
                pres && (self.gommes.is_empty() || self.reste_pres(p, tol.max(t)))
            }
        }
    }

    /// Reste-t-il de l'encre près de ce point ?
    fn reste_pres(&self, p: Pt, d: f32) -> bool {
        self.echantillons(&mut |q| (q - p).norme() < d.max(1.0) * 1.5 && !self.gomme_en(q))
    }

    /// Parcourt l'encre par points serrés, bords compris ; s'arrête au premier « vrai ».
    fn echantillons(&self, f: &mut dyn FnMut(Pt) -> bool) -> bool {
        for (l, d) in self.lignes() {
            for s in l.windows(2) {
                let (v, long) = (s[1] - s[0], (s[1] - s[0]).norme());
                let n = v.unite().normale();
                let pas = ((long / (d / 2.0).max(1.0)).ceil() as usize).max(1);
                for i in 0..=pas {
                    let q = s[0].vers(s[1], i as f32 / pas as f32);
                    for k in [0.0, -0.5, 0.5, -0.92, 0.92] {
                        if f(q + n * (d * k)) {
                            return true;
                        }
                    }
                }
            }
            if l.len() == 1 && f(l[0]) {
                return true;
            }
        }
        if let Corps::Rectangle { r, plein: true, .. } | Corps::Ellipse { r, plein: true } =
            &self.corps
        {
            for j in 1..24 {
                for i in 1..24 {
                    let q = pt(r.x + r.l * i as f32 / 24.0, r.y + r.h * j as f32 / 24.0);
                    if self.plein_contient(q) && f(q) {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// La gomme de rayon `r`, passée de `a` à `b`, atteint-elle cette encre ?
    pub fn gomme_touche(&self, a: Pt, b: Pt, r: f32) -> bool {
        if !self.est_encre() {
            return false;
        }
        let zone = Rect::de_points(a, b).gonfle(r + 1.0);
        if zone.inter(&self.cadre().gonfle(self.trait_() * 2.0)).vide() {
            return false;
        }
        self.plein_contient(a)
            || self.plein_contient(b)
            || self.lignes().iter().any(|(l, d)| {
                l.windows(2).any(|s| {
                    let n = ((s[1] - s[0]).norme() / r.max(1.0)).ceil().max(1.0) as usize;
                    (0..=n).any(|i| {
                        distance_segment(s[0].vers(s[1], i as f32 / n as f32), a, b) <= r + d
                    })
                }) || (l.len() == 1 && distance_segment(l[0], a, b) <= r + d)
            })
    }

    /// Plus rien ne se voit après la gomme.
    pub fn effacee(&self) -> bool {
        !self.gommes.is_empty() && !self.echantillons(&mut |q| !self.gomme_en(q))
    }

    fn chaque_point(&mut self, f: &dyn Fn(Pt) -> Pt) {
        match &mut self.corps {
            Corps::Fleche { a, b, c, .. } => {
                *a = f(*a);
                *b = f(*b);
                *c = c.map(f);
            }
            Corps::Ligne { a, b } => {
                *a = f(*a);
                *b = f(*b);
            }
            Corps::Rectangle { r, .. }
            | Corps::Ellipse { r, .. }
            | Corps::Masque { r, .. }
            | Corps::Projecteur { r, .. } => {
                *r = Rect::de_points(f(r.origine()), f(pt(r.droite(), r.bas())));
            }
            Corps::Stylo(p) | Corps::Surligneur(p) => p.iter_mut().for_each(|q| *q = f(*q)),
            Corps::Texte { en, .. } => *en = f(*en),
            Corps::Numero { c, .. } => *c = f(*c),
        }
        for g in &mut self.gommes {
            g.points.iter_mut().for_each(|q| *q = f(*q));
        }
    }

    pub fn deplace(&mut self, d: Pt) {
        self.chaque_point(&|p| p + d);
    }

    /// Tire une poignée jusqu'à `p`. `z` : pixels d'écran par pixel d'image. `garde` (Maj) :
    /// angles de 15°, proportions gardées.
    pub fn tire(&mut self, q: &Objet, poignee: Poignee, p: Pt, z: f32, garde: bool) {
        *self = q.clone();
        match (poignee, &mut self.corps) {
            (Poignee::A | Poignee::B, Corps::Fleche { a, b, .. } | Corps::Ligne { a, b }) => {
                let (fixe, libre) = if poignee == Poignee::A {
                    (*b, *a)
                } else {
                    (*a, *b)
                };
                let mut n = if garde { cale(fixe, p) } else { p };
                let mini = (12.0 / z).max(1.0);
                if (n - fixe).norme() < mini {
                    let u = (n - fixe).unite();
                    n = fixe
                        + if u.norme() > 0.5 {
                            u
                        } else {
                            (libre - fixe).unite()
                        } * mini;
                }
                // La similitude qui porte l'ancien segment sur le nouveau : la courbe et les
                // passages de gomme suivent l'encre.
                let (u, v) = (libre - fixe, n - fixe);
                let d = u.scalaire(u).max(1e-6);
                let (re, im) = (v.scalaire(u) / d, (v.y * u.x - v.x * u.y) / d);
                self.chaque_point(&|w| {
                    let e = w - fixe;
                    fixe + pt(re * e.x - im * e.y, im * e.x + re * e.y)
                });
                let k = re.hypot(im);
                self.gommes.iter_mut().for_each(|g| g.largeur *= k);
            }
            (Poignee::Courbe, Corps::Fleche { a, b, c, .. }) => {
                let (m, u) = (a.vers(*b, 0.5), (*b - *a).unite());
                let l = (*b - *a).norme();
                let e = p - m;
                let long = if garde {
                    0.0
                } else {
                    e.scalaire(u).clamp(-l / 4.0, l / 4.0)
                };
                let ecart = e.scalaire(u.normale());
                // Ramenée près de la corde, la flèche redevient droite.
                *c = (ecart.abs() >= 6.0 / z).then(|| m + (u * long + u.normale() * ecart) * 2.0);
            }
            (Poignee::Coin(i), _) => self.tire_coin(q, i, p, z, garde),
            _ => {}
        }
    }

    fn tire_coin(&mut self, q: &Objet, i: u8, p: Pt, z: f32, garde: bool) {
        let o = q.cadre();
        let fixe = o.coins()[((i + 2) % 4) as usize];
        let (gauche, haut) = (i == 0 || i == 3, i < 2);
        let (mut kx, mut ky) = (
            (p.x - fixe.x).abs() / o.l.max(1.0),
            (p.y - fixe.y).abs() / o.h.max(1.0),
        );
        match &mut self.corps {
            Corps::Texte {
                en, taille, boite, ..
            } => {
                let n = (*taille * kx.max(ky)).clamp(10.0, 240.0).round();
                let k = n / *taille;
                *taille = n;
                *boite = (boite.0 * k, boite.1 * k);
                en.x = if gauche { fixe.x - boite.0 } else { fixe.x };
                en.y = if haut { fixe.y - boite.1 } else { fixe.y };
            }
            Corps::Numero { c, rayon, .. } => {
                *rayon = (*rayon * kx.max(ky)).clamp(8.0, 400.0);
                c.x = if gauche {
                    fixe.x - *rayon
                } else {
                    fixe.x + *rayon
                };
                c.y = if haut {
                    fixe.y - *rayon
                } else {
                    fixe.y + *rayon
                };
            }
            _ => {
                let mini = 10.0 / z;
                if garde {
                    kx = kx.max(ky);
                    ky = kx;
                }
                let (mut l, mut h) = (o.l * kx, o.h * ky);
                if !garde {
                    // Une forme plate se rouvre aussi.
                    (l, h) = ((p.x - fixe.x).abs(), (p.y - fixe.y).abs());
                }
                let (l, h) = (l.max(mini), h.max(mini));
                // Le tracé reste du côté de la pointe, calé sur le coin opposé.
                let n = rect(
                    if p.x < fixe.x { fixe.x - l } else { fixe.x },
                    if p.y < fixe.y { fixe.y - h } else { fixe.y },
                    l,
                    h,
                );
                let (sx, sy) = (n.l / o.l.max(1.0), n.h / o.h.max(1.0));
                self.chaque_point(&|w| pt(n.x + (w.x - o.x) * sx, n.y + (w.y - o.y) * sy));
                if let Corps::Rectangle { r, .. }
                | Corps::Ellipse { r, .. }
                | Corps::Masque { r, .. }
                | Corps::Projecteur { r, .. } = &mut self.corps
                {
                    *r = n;
                }
                let k = (sx * sy).sqrt();
                self.gommes.iter_mut().for_each(|g| g.largeur *= k);
            }
        }
    }

    /// Le tracé plein de l'encre, moins ce que la gomme a pris. `plus` : épaissi, pour l'ombre.
    pub fn encre(&self, plus: f32) -> Option<Encre> {
        let e = self.trait_();
        let mut t: Vec<(Chemin, f32)> = Vec::new();
        match &self.corps {
            Corps::Fleche { a, b, c, double } => {
                if (*b - *a).norme() < 0.5 {
                    return None;
                }
                let h = self.pointe();
                let ech = (h / (e * 3.4 + 14.0)).max(0.5);
                let w = e * ech;
                // Le corps s'élargit du départ jusqu'à l'entrée de la pointe.
                let (t0, t1) = (w * if *double { 0.6 } else { 0.2 }, w * 0.6);
                let (fin, vers_b) = entree_pointe(*a, *b, *c, h, true);
                let (debut, vers_a) = if *double {
                    entree_pointe(*a, *b, *c, h, false)
                } else {
                    (0.0, vers_b)
                };
                let n = if c.is_some() { 28 } else { 1 };
                let (mut g, mut d) = (Vec::new(), Vec::new());
                for i in 0..=n {
                    let k = i as f32 / n as f32;
                    let (p, u) = sur_fleche(*a, *b, *c, debut + (fin - debut) * k);
                    let demi = t0 + (t1 - t0) * k;
                    g.push(p + u.normale() * demi);
                    d.push(p - u.normale() * demi);
                }
                d.reverse();
                g.extend(d);
                t.push((Chemin::polyligne(&g, true), 0.0));
                if plus > 0.0 {
                    t.push((Chemin::polyligne(&g, true), plus));
                }
                if !*double {
                    t.push((Chemin::cercle(*a, t0 + plus / 2.0), 0.0));
                }
                let mut tete = |p: Pt, u: Pt| {
                    let (n, base) = (u.normale() * (h * 0.52), p - u * h);
                    let q =
                        Chemin::polyligne(&[p, base + n, p - u * (h * ENCOCHE), base - n], true);
                    t.push((q.clone(), 0.0));
                    t.push((q, (e * 0.25).max(1.0) + plus));
                };
                tete(*b, vers_b);
                if *double {
                    tete(*a, vers_a);
                }
            }
            Corps::Rectangle { r, plein, arrondi } => {
                let ch = Chemin::arrondi(*r, [arrondi.min(r.l / 2.0).min(r.h / 2.0); 4]);
                if *plein {
                    t.push((ch.clone(), 0.0));
                }
                if !*plein || plus > 0.0 {
                    t.push((ch, if *plein { plus } else { e + plus }));
                }
            }
            Corps::Ellipse { r, plein } => {
                let ch = Chemin::ellipse(*r);
                if *plein {
                    t.push((ch.clone(), 0.0));
                }
                if !*plein || plus > 0.0 {
                    t.push((ch, if *plein { plus } else { e + plus }));
                }
            }
            Corps::Ligne { a, b } => t.push((Chemin::polyligne(&[*a, *b], false), e + plus)),
            Corps::Stylo(p) | Corps::Surligneur(p) => t.push((ligne_lisse(p), e + plus)),
            _ => return None,
        }
        let gommes = self
            .gommes
            .iter()
            .map(|g| (trace_gomme(&g.points), g.largeur))
            .collect();
        Some(Encre { traces: t, gommes })
    }
}

/// Le passage exact du geste, sans lissage.
pub fn trace_gomme(p: &[Pt]) -> Chemin {
    match p {
        [q] => Chemin::polyligne(&[*q, pt(q.x + 0.01, q.y)], false),
        p => Chemin::polyligne(p, false),
    }
}

/// 1 sur le bord, moins à l'intérieur.
fn dans_ellipse(r: &Rect, p: Pt) -> f32 {
    let c = r.centre();
    ((p.x - c.x) / (r.l / 2.0).max(0.5)).hypot((p.y - c.y) / (r.h / 2.0).max(0.5))
}

// ---------------------------------------------------------------- document

impl Document {
    pub fn new(l: u32, h: u32) -> Document {
        Document {
            l,
            h,
            objets: Vec::new(),
            recadrage: None,
            fond: None,
            suivant: 1,
        }
    }
    /// Le même dessin ; combien d'annotations ont existé ne compte pas.
    pub fn pareil(&self, b: &Document) -> bool {
        (&self.objets, self.recadrage, self.fond) == (&b.objets, b.recadrage, b.fond)
    }
    pub fn vierge(&self) -> bool {
        self.objets.is_empty() && self.recadrage.is_none() && self.fond.is_none()
    }
    pub fn tout(&self) -> RectPx {
        rect_px(0, 0, self.l as i32, self.h as i32)
    }
    /// Ce qui reste de l'image après recadrage.
    pub fn cadre(&self) -> RectPx {
        self.recadrage
            .map(|r| r.inter(&self.tout()))
            .filter(|r| !r.vide())
            .unwrap_or(self.tout())
    }
    pub fn marge(&self) -> f32 {
        self.fond
            .map(|f| MARGES_FOND[f.marge.min(2) as usize])
            .unwrap_or(0.0)
    }
    /// L'image rendue : le cadre, élargi de la marge du fond.
    pub fn sortie(&self) -> Rect {
        self.cadre().en_rect().gonfle(self.marge())
    }

    pub fn recadre(&mut self, r: Rect) {
        let r = RectPx::de_rect(&r).inter(&self.tout());
        self.recadrage = (!r.vide() && r != self.tout()).then_some(r);
    }

    pub fn objet(&self, id: u32) -> Option<&Arc<Objet>> {
        self.objets.iter().find(|o| o.id == id)
    }
    pub fn modifie(&mut self, id: u32, f: impl FnOnce(&mut Objet)) {
        if let Some(o) = self.objets.iter_mut().find(|o| o.id == id) {
            f(Arc::make_mut(o));
        }
    }
    pub fn ajoute(&mut self, mut o: Objet) -> u32 {
        o.id = self.suivant;
        self.suivant += 1;
        if let Corps::Numero { ordre, .. } = &mut o.corps {
            *ordre = 1.0 + self.ordres().map(|x| x.1).fold(0.0, f64::max);
        }
        if let Corps::Masque { graine, .. } = &mut o.corps {
            *graine = super::masques::graine();
        }
        let id = o.id;
        self.objets.push(Arc::new(o));
        id
    }
    pub fn retire(&mut self, id: u32) {
        self.objets.retain(|o| o.id != id);
    }
    pub fn double(&mut self, id: u32) -> Option<u32> {
        let mut o = (**self.objet(id)?).clone();
        o.deplace(pt(DECALAGE_COPIE, DECALAGE_COPIE));
        Some(self.ajoute(o))
    }

    fn ordres(&self) -> impl Iterator<Item = (u32, f64)> + '_ {
        self.objets.iter().filter_map(|o| match &o.corps {
            Corps::Numero { ordre, .. } => Some((o.id, *ordre)),
            _ => None,
        })
    }
    /// Le chiffre affiché : son rang parmi les numéros, sans trou après une suppression.
    pub fn numero(&self, id: u32) -> usize {
        let Some(moi) = self.ordres().find(|x| x.0 == id) else {
            return 1;
        };
        1 + self
            .ordres()
            .filter(|x| x.1 < moi.1 || (x.1 == moi.1 && x.0 < moi.0))
            .count()
    }

    /// L'objet du dessus sous un point : annotations, puis projecteurs, puis masques.
    pub fn sous(&self, p: Pt, tol: f32) -> Option<&Arc<Objet>> {
        let rang = |o: &Objet| match o.corps {
            Corps::Masque { .. } => 2,
            Corps::Projecteur { .. } => 1,
            _ => 0,
        };
        (0..3).find_map(|r| {
            self.objets
                .iter()
                .rev()
                .find(|o| rang(o) == r && o.touche(p, tol))
        })
    }
}

// ---------------------------------------------------------------- historique

/// Chaque pas garde le document d'avant ; les objets inchangés sont partagés.
pub struct Historique {
    pub doc: Document,
    passe: Vec<Document>,
    futur: Vec<Document>,
    /// Le document tel qu'il était au début du geste en cours.
    geste: Option<Document>,
}

impl Historique {
    pub fn new(doc: Document) -> Historique {
        Historique {
            doc,
            passe: Vec::new(),
            futur: Vec::new(),
            geste: None,
        }
    }
    fn garde(&mut self, avant: Document) {
        if avant.pareil(&self.doc) {
            return;
        }
        self.passe.push(avant);
        if self.passe.len() > PAS_MAX {
            self.passe.remove(0);
        }
        self.futur.clear();
    }
    /// Un pas d'annulation, si quelque chose a changé.
    pub fn fait<T>(&mut self, f: impl FnOnce(&mut Document) -> T) -> T {
        if self.geste.is_some() {
            return f(&mut self.doc);
        }
        let avant = self.doc.clone();
        let r = f(&mut self.doc);
        self.garde(avant);
        r
    }
    /// Tout ce qui suit, jusqu'à `finit`, ne fera qu'un pas.
    pub fn commence(&mut self) {
        if self.geste.is_none() {
            self.geste = Some(self.doc.clone());
        }
    }
    pub fn finit(&mut self) {
        if let Some(a) = self.geste.take() {
            self.garde(a);
        }
    }
    pub fn abandonne(&mut self) {
        if let Some(a) = self.geste.take() {
            self.doc = a;
        }
    }
    pub fn en_geste(&self) -> bool {
        self.geste.is_some()
    }
    pub fn annule(&mut self) -> bool {
        self.finit();
        let Some(a) = self.passe.pop() else {
            return false;
        };
        self.futur.push(std::mem::replace(&mut self.doc, a));
        true
    }
    pub fn retablit(&mut self) -> bool {
        self.finit();
        let Some(a) = self.futur.pop() else {
            return false;
        };
        self.passe.push(std::mem::replace(&mut self.doc, a));
        true
    }
    pub fn peut_annuler(&self) -> bool {
        !self.passe.is_empty()
    }
    pub fn peut_retablir(&self) -> bool {
        !self.futur.is_empty()
    }
}

// ---------------------------------------------------------------- JSON

const OBJETS_MAX: usize = 2000;
const POINTS_MAX: usize = 20_000;
const POINTS_TOTAL: usize = 400_000;
const GOMMES_MAX: usize = 500;
const TEXTE_MAX: usize = 5000;

fn n(v: f32) -> Value {
    json!((v as f64 * 100.0).round() / 100.0)
}
fn points(p: &[Pt]) -> Value {
    Value::Array(p.iter().map(|q| json!([n(q.x), n(q.y)])).collect())
}

impl Document {
    pub fn json(&self) -> Value {
        let px = |r: RectPx| json!({"x": r.x, "y": r.y, "largeur": r.l, "hauteur": r.h});
        json!({
            "largeur": self.l,
            "hauteur": self.h,
            "objets": self.objets.iter().map(|o| o.json()).collect::<Vec<_>>(),
            "recadrage": self.recadrage.map(px),
            "fond": self.fond.map(|f| json!({
                "actif": true,
                "style": if f.uni { "uni" } else { "degrade" },
                "degrade": f.degrade,
                "couleur": f.couleur.texte_hex(),
                "marge": f.marge,
                "arrondi": f.arrondi,
                "ombre": f.ombre,
            })),
            "suivant": self.suivant,
        })
    }

    /// Relit des annotations ; ce qui est inconnu ou démesuré est laissé de côté.
    pub fn lire(v: &Value, l: u32, h: u32) -> Document {
        let mut d = Document::new(l, h);
        let mut reste = POINTS_TOTAL;
        for o in v["objets"]
            .as_array()
            .into_iter()
            .flatten()
            .take(OBJETS_MAX)
        {
            if let Some(o) = o
                .as_object()
                .and_then(|m| Objet::lire(m, l.max(h) as f32, &mut reste))
            {
                d.suivant = d.suivant.max(o.id.saturating_add(1));
                if d.objets.iter().all(|x| x.id != o.id) {
                    d.objets.push(Arc::new(o));
                }
            }
        }
        let r = &v["recadrage"];
        if let [Some(x), Some(y), Some(a), Some(b)] =
            ["x", "y", "largeur", "hauteur"].map(|k| r[k].as_f64())
        {
            d.recadre(rect(x as f32, y as f32, a as f32, b as f32));
        }
        let f = &v["fond"];
        if f["actif"] == true {
            let k = Fond::default();
            let rang = |c: &str, max: u64, d: u8| {
                f[c].as_f64()
                    .map(|v| v.round().clamp(0.0, max as f64) as u8)
                    .unwrap_or(d)
            };
            d.fond = Some(Fond {
                uni: f["style"] == "uni",
                degrade: rang("degrade", 5, k.degrade),
                couleur: f["couleur"]
                    .as_str()
                    .and_then(Couleur::lire_hex)
                    .unwrap_or(k.couleur),
                marge: rang("marge", 2, k.marge),
                arrondi: rang("arrondi", 2, k.arrondi),
                ombre: f["ombre"].as_bool().unwrap_or(k.ombre),
            });
        }
        d
    }
}

impl Objet {
    fn json(&self) -> Value {
        let mut m = Map::new();
        m.insert("id".into(), json!(self.id));
        let mut p = |k: &str, v: Value| {
            m.insert(k.into(), v);
        };
        let bouts = |p: &mut dyn FnMut(&str, Value), a: Pt, b: Pt| {
            p("x1", n(a.x));
            p("y1", n(a.y));
            p("x2", n(b.x));
            p("y2", n(b.y));
        };
        let coins = |p: &mut dyn FnMut(&str, Value), r: &Rect| {
            bouts(p, r.origine(), pt(r.droite(), r.bas()))
        };
        let (mut encre, mut opacite) = (true, true);
        match &self.corps {
            Corps::Fleche { a, b, c, double } => {
                p("type", json!("fleche"));
                bouts(&mut p, *a, *b);
                if let Some(c) = c {
                    p("cx", n(c.x));
                    p("cy", n(c.y));
                }
                p("double", json!(double));
            }
            Corps::Rectangle { r, plein, arrondi } => {
                p("type", json!("rectangle"));
                coins(&mut p, r);
                p("plein", json!(plein));
                p("arrondi", n(*arrondi));
            }
            Corps::Ellipse { r, plein } => {
                p("type", json!("ellipse"));
                coins(&mut p, r);
                p("plein", json!(plein));
            }
            Corps::Ligne { a, b } => {
                p("type", json!("ligne"));
                bouts(&mut p, *a, *b);
            }
            Corps::Stylo(l) => {
                p("type", json!("crayon"));
                p("points", points(l));
            }
            Corps::Surligneur(l) => {
                p("type", json!("surligneur"));
                p("points", points(l));
                opacite = false;
            }
            Corps::Texte {
                en,
                texte,
                taille,
                gras,
                style,
                ..
            } => {
                p("type", json!("texte"));
                p("x", n(en.x));
                p("y", n(en.y));
                p("texte", json!(texte));
                p("taille", n(*taille));
                p("gras", json!(gras));
                let s = match style {
                    StyleTexte::Simple => "simple",
                    StyleTexte::Contour => "contour",
                    StyleTexte::Etiquette => "etiquette",
                };
                p("style", json!(s));
                encre = false;
            }
            Corps::Numero { c, rayon, ordre } => {
                p("type", json!("numero"));
                p("x", n(c.x));
                p("y", n(c.y));
                p("rayon", n(*rayon));
                p("ordre", json!(ordre));
                encre = false;
            }
            Corps::Masque {
                r,
                cache,
                force,
                graine,
            } => {
                p("type", json!("masque"));
                coins(&mut p, r);
                let s = match cache {
                    Cache::Pixels => "pixeliser",
                    Cache::Flou => "flouter",
                    Cache::Bloc => "bloc",
                };
                p("sorte", json!(s));
                p("intensite", json!(force));
                p("graine", json!(graine));
                return Value::Object(m);
            }
            Corps::Projecteur { r, ovale } => {
                p("type", json!("projecteur"));
                coins(&mut p, r);
                p("forme", json!(if *ovale { "ovale" } else { "rectangle" }));
                return Value::Object(m);
            }
        }
        p("couleur", json!(self.couleur.texte_hex()));
        if encre {
            p("epaisseur", json!(self.epaisseur));
        }
        if opacite {
            p("opacite", n(self.opacite));
        }
        if !self.gommes.is_empty() {
            let g: Vec<_> = self
                .gommes
                .iter()
                .map(|g| json!({"largeur": n(g.largeur), "points": points(&g.points)}))
                .collect();
            p("gommes", json!(g));
        }
        Value::Object(m)
    }

    fn lire(m: &Map<String, Value>, cote: f32, reste: &mut usize) -> Option<Objet> {
        let loin = cote * 4.0 + 1000.0;
        let nombre = |k: &str| {
            m.get(k)
                .and_then(Value::as_f64)
                .filter(|v| v.is_finite())
                .map(|v| (v as f32).clamp(-loin, loin))
        };
        let oui = |k: &str| m.get(k).and_then(Value::as_bool).unwrap_or(false);
        let texte = |k: &str| m.get(k).and_then(Value::as_str).unwrap_or("");
        let rang = |k: &str| {
            m.get(k)
                .and_then(Value::as_f64)
                .map(|v| v.round().clamp(0.0, 2.0) as u8)
                .unwrap_or(1)
        };
        let en = |x: &str, y: &str| Some(pt(nombre(x)?, nombre(y)?));
        let mut suite = |v: Option<&Value>| -> Option<Vec<Pt>> {
            let l: Vec<Pt> = v?
                .as_array()?
                .iter()
                .take(POINTS_MAX.min(*reste))
                .filter_map(|q| {
                    let c = |i: usize| {
                        q.get(i)?
                            .as_f64()
                            .filter(|v| v.is_finite())
                            .map(|v| (v as f32).clamp(-loin, loin))
                    };
                    Some(pt(c(0)?, c(1)?))
                })
                .collect();
            *reste -= l.len();
            (!l.is_empty()).then_some(l)
        };
        let bouts = || Some((en("x1", "y1")?, en("x2", "y2")?));
        let boite = || bouts().map(|(a, b)| Rect::de_points(a, b));
        // Une forme plate se voit encore, son trait a une épaisseur.
        let forme = || boite().filter(|r| r.l.max(r.h) > 0.0);
        let coins = || boite().filter(|r| r.l.min(r.h) > 0.0);
        let corps = match texte("type") {
            "fleche" => {
                let (a, b) = bouts()?;
                Corps::Fleche {
                    a,
                    b,
                    c: en("cx", "cy"),
                    double: oui("double"),
                }
            }
            "rectangle" => Corps::Rectangle {
                r: forme()?,
                plein: oui("plein"),
                arrondi: nombre("arrondi").unwrap_or(0.0).clamp(0.0, 400.0),
            },
            "ellipse" => Corps::Ellipse {
                r: forme()?,
                plein: oui("plein"),
            },
            "ligne" => {
                let (a, b) = bouts()?;
                Corps::Ligne { a, b }
            }
            "crayon" => Corps::Stylo(suite(m.get("points"))?),
            "surligneur" => Corps::Surligneur(suite(m.get("points"))?),
            "texte" => Corps::Texte {
                en: en("x", "y")?,
                texte: Some(texte("texte"))
                    .filter(|t| !t.trim().is_empty())?
                    .chars()
                    .filter(|c| *c == '\n' || !c.is_control())
                    .take(TEXTE_MAX)
                    .collect(),
                taille: nombre("taille").unwrap_or(28.0).clamp(8.0, 400.0),
                gras: oui("gras"),
                style: match texte("style") {
                    "contour" => StyleTexte::Contour,
                    "etiquette" => StyleTexte::Etiquette,
                    _ => StyleTexte::Simple,
                },
                boite: (0.0, 0.0),
            },
            "numero" => Corps::Numero {
                c: en("x", "y")?,
                rayon: nombre("rayon").unwrap_or(16.0).clamp(4.0, 400.0),
                ordre: m
                    .get("ordre")
                    .and_then(Value::as_f64)
                    .filter(|v| v.is_finite())
                    .unwrap_or(1.0),
            },
            "masque" => Corps::Masque {
                r: coins()?,
                cache: match texte("sorte") {
                    "flouter" => Cache::Flou,
                    "bloc" => Cache::Bloc,
                    _ => Cache::Pixels,
                },
                force: rang("intensite"),
                graine: m.get("graine").and_then(Value::as_u64).unwrap_or(1) as u32,
            },
            "projecteur" => Corps::Projecteur {
                r: coins()?,
                ovale: texte("forme") == "ovale",
            },
            _ => return None,
        };
        let id = m
            .get("id")
            .and_then(Value::as_u64)
            .filter(|i| (1..u32::MAX as u64).contains(i))? as u32;
        let opacite = nombre("opacite")
            .map(|v| if v > 1.0 { v / 100.0 } else { v })
            .unwrap_or(1.0)
            .clamp(0.0, 1.0);
        let mut o = Objet {
            id,
            corps,
            couleur: Couleur::lire_hex(texte("couleur")).unwrap_or(hex(COULEURS[0].0)),
            epaisseur: rang("epaisseur"),
            opacite,
            gommes: Vec::new(),
        };
        if o.est_encre() {
            for g in m
                .get("gommes")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .take(GOMMES_MAX)
            {
                let largeur = g["largeur"]
                    .as_f64()
                    .filter(|v| v.is_finite() && *v > 0.0)
                    .map(|v| (v as f32).min(1000.0));
                if let (Some(largeur), Some(points)) = (largeur, suite(g.get("points"))) {
                    o.gommes.push(Passage { largeur, points });
                }
            }
        }
        Some(o)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fleche(a: Pt, b: Pt) -> Objet {
        Objet::new(
            Corps::Fleche {
                a,
                b,
                c: None,
                double: false,
            },
            hex(0xE5484D),
            1,
            1.0,
        )
    }

    #[test]
    fn une_fleche_reduite_se_voit_encore() {
        let o = fleche(pt(10.0, 20.0), pt(300.0, 200.0));
        for z in [0.5, 1.0, 8.0, 16.0] {
            let mut p = o.clone();
            p.tire(&o, Poignee::B, pt(10.0, 20.0), z, false);
            assert!(p.encre(0.0).is_some() && !p.infime(z), "à {z}");
        }
    }

    #[test]
    fn aller_retour_json() {
        let mut d = Document::new(800, 600);
        d.ajoute(fleche(pt(10.0, 20.0), pt(300.0, 200.0)));
        let mut c = fleche(pt(10.0, 20.0), pt(300.0, 200.0));
        c.corps = Corps::Fleche {
            a: pt(1.0, 2.0),
            b: pt(90.0, 80.0),
            c: Some(pt(50.0, 0.0)),
            double: true,
        };
        c.gommes.push(Passage {
            largeur: 10.0,
            points: vec![pt(4.0, 5.0), pt(9.5, 5.25)],
        });
        d.ajoute(c);
        let r = rect(40.0, 50.0, 200.0, 100.0);
        for k in [
            Corps::Rectangle {
                r,
                plein: true,
                arrondi: 6.0,
            },
            Corps::Ellipse { r, plein: false },
            Corps::Ligne {
                a: pt(0.0, 0.0),
                b: pt(5.0, 9.0),
            },
            Corps::Stylo(vec![pt(1.0, 1.0), pt(2.0, 3.5)]),
            Corps::Surligneur(vec![pt(1.0, 1.0), pt(2.0, 3.5)]),
            Corps::Texte {
                en: pt(3.0, 4.0),
                texte: "Été\nà deux".into(),
                taille: 28.0,
                gras: true,
                style: StyleTexte::Etiquette,
                boite: (0.0, 0.0),
            },
            Corps::Numero {
                c: pt(50.0, 50.0),
                rayon: 16.0,
                ordre: 1.0,
            },
            Corps::Masque {
                r,
                cache: Cache::Flou,
                force: 2,
                graine: 77,
            },
            Corps::Projecteur { r, ovale: true },
        ] {
            d.ajoute(Objet::new(k, hex(0x0090FF), 2, 0.5));
        }
        d.recadre(rect(10.0, 10.0, 500.0, 400.0));
        d.fond = Some(Fond {
            uni: true,
            marge: 2,
            ..Fond::default()
        });
        let v = d.json();
        let e = Document::lire(&serde_json::from_str(&v.to_string()).unwrap(), 800, 600);
        assert_eq!(e.json(), v);
        assert_eq!(e.objets.len(), 11);
    }

    #[test]
    fn un_fichier_faux_ne_fait_rien_de_mal() {
        let v = json!({"objets": [
            {"id": 1, "type": "fleche", "x1": 1e300, "y1": 0, "x2": "a", "y2": 0},
            {"id": 2, "type": "crayon", "points": []},
            {"id": 3, "type": "inconnu"},
            {"id": -4, "type": "ligne", "x1": 0, "y1": 0, "x2": 5, "y2": 5},
            {"id": 5, "type": "ligne", "x1": 0, "y1": 0, "x2": 1e30, "y2": 5},
            {"id": 5, "type": "ligne", "x1": 0, "y1": 0, "x2": 5, "y2": 5},
            7, null
        ], "recadrage": {"x": -50, "y": 0, "largeur": 1e12, "hauteur": 3}, "fond": {"actif": true, "degrade": 99}});
        let d = Document::lire(&v, 100, 80);
        assert_eq!(d.objets.len(), 1);
        assert_eq!(d.cadre(), rect_px(0, 0, 100, 3));
        assert_eq!(d.fond.unwrap().degrade, 5);
    }

    #[test]
    fn annuler_et_retablir() {
        let mut h = Historique::new(Document::new(100, 100));
        let a = h.fait(|d| d.ajoute(fleche(pt(0.0, 0.0), pt(50.0, 50.0))));
        h.commence();
        for i in 0..5 {
            h.fait(|d| d.modifie(a, |o| o.deplace(pt(i as f32, 0.0))));
        }
        h.finit();
        assert!(h.annule());
        assert_eq!(
            h.doc.objet(a).unwrap().cadre().x,
            fleche(pt(0.0, 0.0), pt(50.0, 50.0)).cadre().x
        );
        assert!(h.annule() && !h.annule() && h.doc.vierge());
        assert!(h.retablit() && h.retablit() && !h.retablit());
        h.fait(|_| ());
        assert_eq!(h.passe.len(), 2);
    }

    #[test]
    fn les_numeros_se_suivent() {
        let mut d = Document::new(100, 100);
        let num = || {
            Objet::new(
                Corps::Numero {
                    c: pt(9.0, 9.0),
                    rayon: 16.0,
                    ordre: 0.0,
                },
                hex(0),
                1,
                1.0,
            )
        };
        let i: Vec<u32> = (0..3).map(|_| d.ajoute(num())).collect();
        d.retire(i[1]);
        assert_eq!((d.numero(i[0]), d.numero(i[2])), (1, 2));
        let j = d.ajoute(num());
        assert_eq!(d.numero(j), 3);
    }

    #[test]
    fn la_gomme_entame_puis_efface() {
        let mut o = Objet::new(
            Corps::Ligne {
                a: pt(0.0, 0.0),
                b: pt(100.0, 0.0),
            },
            hex(0),
            1,
            1.0,
        );
        assert!(o.gomme_touche(pt(50.0, -20.0), pt(50.0, 20.0), 8.0));
        assert!(!o.gomme_touche(pt(50.0, 30.0), pt(90.0, 30.0), 8.0));
        o.gommes.push(Passage {
            largeur: 16.0,
            points: vec![pt(50.0, -20.0), pt(50.0, 20.0)],
        });
        assert!(!o.effacee() && o.touche(pt(10.0, 0.0), 2.0) && !o.touche(pt(50.0, 0.0), 2.0));
        o.gommes.push(Passage {
            largeur: 16.0,
            points: vec![pt(-10.0, 0.0), pt(110.0, 0.0)],
        });
        assert!(o.effacee());
    }

    #[test]
    fn les_poignees_tirent() {
        let q = fleche(pt(0.0, 0.0), pt(100.0, 0.0));
        let mut o = q.clone();
        o.tire(&q, Poignee::Courbe, pt(50.0, 30.0), 1.0, false);
        assert!(matches!(o.corps, Corps::Fleche { c: Some(c), .. } if (c.y - 60.0).abs() < 0.1));
        o.tire(&o.clone(), Poignee::Courbe, pt(50.0, 2.0), 1.0, false);
        assert!(matches!(o.corps, Corps::Fleche { c: None, .. }));
        let q = Objet::new(
            Corps::Rectangle {
                r: rect(10.0, 10.0, 50.0, 40.0),
                plein: false,
                arrondi: 6.0,
            },
            hex(0),
            1,
            1.0,
        );
        let mut o = q.clone();
        o.tire(&q, Poignee::Coin(2), pt(110.0, 90.0), 1.0, false);
        assert_eq!(o.cadre(), rect(10.0, 10.0, 100.0, 80.0));
        o.tire(&q, Poignee::Coin(0), pt(80.0, 70.0), 1.0, false);
        assert_eq!(o.cadre(), rect(60.0, 50.0, 20.0, 20.0));
    }
}
