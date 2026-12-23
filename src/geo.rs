//! Géométrie : points, rectangles et transformations, en unités logiques (f32) pour
//! l'interface et en pixels réels (i32) pour l'écran.

use std::ops::{Add, Mul, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pt {
    pub x: f32,
    pub y: f32,
}

pub const fn pt(x: f32, y: f32) -> Pt {
    Pt { x, y }
}

impl Pt {
    pub fn norme(self) -> f32 {
        self.x.hypot(self.y)
    }
    pub fn vers(self, b: Pt, t: f32) -> Pt {
        pt(self.x + (b.x - self.x) * t, self.y + (b.y - self.y) * t)
    }
    pub fn unite(self) -> Pt {
        let n = self.norme();
        if n < 1e-6 {
            pt(0.0, 0.0)
        } else {
            pt(self.x / n, self.y / n)
        }
    }
    /// Normale, quart de tour dans le sens des aiguilles d'une montre à l'écran.
    pub fn normale(self) -> Pt {
        pt(-self.y, self.x)
    }
    pub fn scalaire(self, b: Pt) -> f32 {
        self.x * b.x + self.y * b.y
    }
    pub fn angle(self) -> f32 {
        self.y.atan2(self.x)
    }
}
impl Add for Pt {
    type Output = Pt;
    fn add(self, b: Pt) -> Pt {
        pt(self.x + b.x, self.y + b.y)
    }
}
impl Sub for Pt {
    type Output = Pt;
    fn sub(self, b: Pt) -> Pt {
        pt(self.x - b.x, self.y - b.y)
    }
}
impl Mul<f32> for Pt {
    type Output = Pt;
    fn mul(self, k: f32) -> Pt {
        pt(self.x * k, self.y * k)
    }
}

/// Distance d'un point au segment [a, b].
pub fn distance_segment(p: Pt, a: Pt, b: Pt) -> f32 {
    let ab = b - a;
    let n2 = ab.scalaire(ab);
    if n2 < 1e-9 {
        return (p - a).norme();
    }
    let t = ((p - a).scalaire(ab) / n2).clamp(0.0, 1.0);
    (p - a.vers(b, t)).norme()
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub l: f32,
    pub h: f32,
}

pub const fn rect(x: f32, y: f32, l: f32, h: f32) -> Rect {
    Rect { x, y, l, h }
}

impl Rect {
    pub fn de_points(a: Pt, b: Pt) -> Rect {
        let (x0, x1) = if a.x <= b.x { (a.x, b.x) } else { (b.x, a.x) };
        let (y0, y1) = if a.y <= b.y { (a.y, b.y) } else { (b.y, a.y) };
        rect(x0, y0, x1 - x0, y1 - y0)
    }
    pub fn autour(c: Pt, l: f32, h: f32) -> Rect {
        rect(c.x - l / 2.0, c.y - h / 2.0, l, h)
    }
    pub fn droite(&self) -> f32 {
        self.x + self.l
    }
    pub fn bas(&self) -> f32 {
        self.y + self.h
    }
    pub fn centre(&self) -> Pt {
        pt(self.x + self.l / 2.0, self.y + self.h / 2.0)
    }
    pub fn origine(&self) -> Pt {
        pt(self.x, self.y)
    }
    pub fn vide(&self) -> bool {
        self.l <= 0.0 || self.h <= 0.0
    }
    pub fn contient(&self, p: Pt) -> bool {
        p.x >= self.x && p.y >= self.y && p.x < self.droite() && p.y < self.bas()
    }
    pub fn gonfle(&self, d: f32) -> Rect {
        rect(self.x - d, self.y - d, self.l + 2.0 * d, self.h + 2.0 * d)
    }
    pub fn reduit(&self, d: f32) -> Rect {
        self.gonfle(-d)
    }
    pub fn marges(&self, dx: f32, dy: f32) -> Rect {
        rect(
            self.x + dx,
            self.y + dy,
            self.l - 2.0 * dx,
            self.h - 2.0 * dy,
        )
    }
    pub fn decale(&self, dx: f32, dy: f32) -> Rect {
        rect(self.x + dx, self.y + dy, self.l, self.h)
    }
    pub fn echelle(&self, k: f32) -> Rect {
        rect(self.x * k, self.y * k, self.l * k, self.h * k)
    }
    /// Agrandi ou rétréci autour de son centre.
    pub fn zoom(&self, k: f32) -> Rect {
        Rect::autour(self.centre(), self.l * k, self.h * k)
    }
    pub fn inter(&self, b: &Rect) -> Rect {
        let x = self.x.max(b.x);
        let y = self.y.max(b.y);
        rect(
            x,
            y,
            (self.droite().min(b.droite()) - x).max(0.0),
            (self.bas().min(b.bas()) - y).max(0.0),
        )
    }
    pub fn union(&self, b: &Rect) -> Rect {
        if self.vide() {
            return *b;
        }
        if b.vide() {
            return *self;
        }
        let x = self.x.min(b.x);
        let y = self.y.min(b.y);
        rect(
            x,
            y,
            self.droite().max(b.droite()) - x,
            self.bas().max(b.bas()) - y,
        )
    }
    pub fn vers(&self, b: &Rect, t: f32) -> Rect {
        let v = |a: f32, b: f32| a + (b - a) * t;
        rect(
            v(self.x, b.x),
            v(self.y, b.y),
            v(self.l, b.l),
            v(self.h, b.h),
        )
    }
    /// Retire et rend une bande à gauche (de même pour les trois autres côtés).
    pub fn prend_gauche(&mut self, l: f32) -> Rect {
        let r = rect(self.x, self.y, l, self.h);
        self.x += l;
        self.l -= l;
        r
    }
    pub fn prend_droite(&mut self, l: f32) -> Rect {
        self.l -= l;
        rect(self.x + self.l, self.y, l, self.h)
    }
    pub fn prend_haut(&mut self, h: f32) -> Rect {
        let r = rect(self.x, self.y, self.l, h);
        self.y += h;
        self.h -= h;
        r
    }
    pub fn prend_bas(&mut self, h: f32) -> Rect {
        self.h -= h;
        rect(self.x, self.y + self.h, self.l, h)
    }
    /// Ajuste `l` × `h` dans ce rectangle, centré, sans déformer.
    pub fn ajuste(&self, l: f32, h: f32) -> Rect {
        if l <= 0.0 || h <= 0.0 {
            return *self;
        }
        let k = (self.l / l).min(self.h / h);
        Rect::autour(self.centre(), l * k, h * k)
    }
    /// Même centre, bornes posées sur la grille des pixels de l'échelle `k`.
    pub fn net(&self, k: f32) -> Rect {
        let a = |v: f32| (v * k).round() / k;
        let x = a(self.x);
        let y = a(self.y);
        rect(x, y, a(self.droite()) - x, a(self.bas()) - y)
    }
    pub fn garde_dans(&self, b: &Rect) -> Rect {
        let x = self.x.min(b.droite() - self.l).max(b.x);
        let y = self.y.min(b.bas() - self.h).max(b.y);
        rect(x, y, self.l, self.h)
    }
    pub fn coins(&self) -> [Pt; 4] {
        [
            pt(self.x, self.y),
            pt(self.droite(), self.y),
            pt(self.droite(), self.bas()),
            pt(self.x, self.bas()),
        ]
    }
}

/// x' = a·x + c·y + e ; y' = b·x + d·y + f
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine {
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub d: f32,
    pub e: f32,
    pub f: f32,
}

impl Default for Affine {
    fn default() -> Self {
        Affine::ID
    }
}

impl Affine {
    pub const ID: Affine = Affine {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        e: 0.0,
        f: 0.0,
    };
    pub fn deplace(x: f32, y: f32) -> Affine {
        Affine {
            e: x,
            f: y,
            ..Affine::ID
        }
    }
    pub fn echelle(k: f32) -> Affine {
        Affine {
            a: k,
            d: k,
            ..Affine::ID
        }
    }
    pub fn echelle_xy(x: f32, y: f32) -> Affine {
        Affine {
            a: x,
            d: y,
            ..Affine::ID
        }
    }
    pub fn tourne(rad: f32) -> Affine {
        let (s, c) = rad.sin_cos();
        Affine {
            a: c,
            b: s,
            c: -s,
            d: c,
            e: 0.0,
            f: 0.0,
        }
    }
    /// Agrandit et tourne autour d'un point.
    pub fn autour(c: Pt, k: f32, rad: f32) -> Affine {
        Affine::deplace(-c.x, -c.y)
            .puis(Affine::echelle(k))
            .puis(Affine::tourne(rad))
            .puis(Affine::deplace(c.x, c.y))
    }
    /// `self`, suivi de `m`.
    pub fn puis(self, m: Affine) -> Affine {
        Affine {
            a: self.a * m.a + self.b * m.c,
            b: self.a * m.b + self.b * m.d,
            c: self.c * m.a + self.d * m.c,
            d: self.c * m.b + self.d * m.d,
            e: self.e * m.a + self.f * m.c + m.e,
            f: self.e * m.b + self.f * m.d + m.f,
        }
    }
    pub fn applique(&self, p: Pt) -> Pt {
        pt(
            self.a * p.x + self.c * p.y + self.e,
            self.b * p.x + self.d * p.y + self.f,
        )
    }
    pub fn applique_rect(&self, r: &Rect) -> Rect {
        let c = r.coins().map(|p| self.applique(p));
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for p in c {
            x0 = x0.min(p.x);
            y0 = y0.min(p.y);
            x1 = x1.max(p.x);
            y1 = y1.max(p.y);
        }
        rect(x0, y0, x1 - x0, y1 - y0)
    }
    pub fn inverse(&self) -> Affine {
        let det = self.a * self.d - self.b * self.c;
        if det.abs() < 1e-12 {
            return Affine::ID;
        }
        let k = 1.0 / det;
        let (a, b, c, d) = (self.d * k, -self.b * k, -self.c * k, self.a * k);
        Affine {
            a,
            b,
            c,
            d,
            e: -(self.e * a + self.f * c),
            f: -(self.e * b + self.f * d),
        }
    }
    /// Facteur d'échelle moyen.
    pub fn facteur(&self) -> f32 {
        (self.a * self.d - self.b * self.c).abs().sqrt()
    }
}

/// Rectangle en pixels réels de l'écran (le bureau virtuel peut avoir des coordonnées négatives).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct RectPx {
    pub x: i32,
    pub y: i32,
    pub l: i32,
    pub h: i32,
}

pub const fn rect_px(x: i32, y: i32, l: i32, h: i32) -> RectPx {
    RectPx { x, y, l, h }
}

impl RectPx {
    pub fn droite(&self) -> i32 {
        self.x + self.l
    }
    pub fn bas(&self) -> i32 {
        self.y + self.h
    }
    pub fn vide(&self) -> bool {
        self.l <= 0 || self.h <= 0
    }
    pub fn contient(&self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.droite() && y < self.bas()
    }
    pub fn decale(&self, dx: i32, dy: i32) -> RectPx {
        rect_px(self.x + dx, self.y + dy, self.l, self.h)
    }
    pub fn gonfle(&self, d: i32) -> RectPx {
        rect_px(self.x - d, self.y - d, self.l + 2 * d, self.h + 2 * d)
    }
    pub fn inter(&self, b: &RectPx) -> RectPx {
        let x = self.x.max(b.x);
        let y = self.y.max(b.y);
        rect_px(
            x,
            y,
            (self.droite().min(b.droite()) - x).max(0),
            (self.bas().min(b.bas()) - y).max(0),
        )
    }
    pub fn union(&self, b: &RectPx) -> RectPx {
        if self.vide() {
            return *b;
        }
        if b.vide() {
            return *self;
        }
        let x = self.x.min(b.x);
        let y = self.y.min(b.y);
        rect_px(
            x,
            y,
            self.droite().max(b.droite()) - x,
            self.bas().max(b.bas()) - y,
        )
    }
    pub fn centre(&self) -> (i32, i32) {
        (self.x + self.l / 2, self.y + self.h / 2)
    }
    pub fn garde_dans(&self, b: &RectPx) -> RectPx {
        let x = self.x.min(b.droite() - self.l).max(b.x);
        let y = self.y.min(b.bas() - self.h).max(b.y);
        rect_px(x, y, self.l, self.h)
    }
    pub fn en_rect(&self) -> Rect {
        rect(self.x as f32, self.y as f32, self.l as f32, self.h as f32)
    }
    /// Bords arrondis au pixel ; une valeur démesurée (fichier abîmé) est ramenée à un milliard.
    pub fn de_rect(r: &Rect) -> RectPx {
        let px = |v: f32| (v.round() as i32).clamp(-1_000_000_000, 1_000_000_000);
        let (x, y) = (px(r.x), px(r.y));
        rect_px(x, y, px(r.droite()) - x, px(r.bas()) - y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn l_inverse_annule() {
        let m = Affine::autour(pt(3.0, 7.0), 1.7, 0.6).puis(Affine::deplace(5.0, -2.0));
        let p = m.inverse().applique(m.applique(pt(11.0, -4.0)));
        assert!((p.x - 11.0).abs() < 1e-3 && (p.y + 4.0).abs() < 1e-3);
    }

    #[test]
    fn les_bandes_se_decoupent() {
        let mut r = rect(0.0, 0.0, 100.0, 50.0);
        let g = r.prend_gauche(30.0);
        let b = r.prend_bas(10.0);
        assert_eq!(g, rect(0.0, 0.0, 30.0, 50.0));
        assert_eq!(b, rect(30.0, 40.0, 70.0, 10.0));
        assert_eq!(r, rect(30.0, 0.0, 70.0, 40.0));
    }

    #[test]
    fn un_rectangle_reste_dans_son_ecran() {
        let ecran = rect_px(-1920, 0, 1920, 1080);
        assert_eq!(
            rect_px(-100, 1000, 300, 200).garde_dans(&ecran),
            rect_px(-300, 880, 300, 200)
        );
    }
}
