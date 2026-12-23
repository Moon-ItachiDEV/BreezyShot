//! Tracés vectoriels, et lecture des tracés SVG des pictogrammes.

use crate::geo::{pt, rect, Affine, Pt, Rect};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pas {
    M(Pt),
    L(Pt),
    Q(Pt, Pt),
    C(Pt, Pt, Pt),
    Z,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chemin {
    pub pas: Vec<Pas>,
}

/// Facteur des arcs de cercle en courbes de Bézier cubiques.
const KAPPA: f32 = 0.552_284_8;

impl Chemin {
    pub fn new() -> Chemin {
        Chemin::default()
    }
    pub fn va(&mut self, x: f32, y: f32) -> &mut Self {
        self.pas.push(Pas::M(pt(x, y)));
        self
    }
    pub fn ligne(&mut self, x: f32, y: f32) -> &mut Self {
        self.pas.push(Pas::L(pt(x, y)));
        self
    }
    pub fn quad(&mut self, c: Pt, p: Pt) -> &mut Self {
        self.pas.push(Pas::Q(c, p));
        self
    }
    pub fn cubique(&mut self, a: Pt, b: Pt, p: Pt) -> &mut Self {
        self.pas.push(Pas::C(a, b, p));
        self
    }
    pub fn ferme(&mut self) -> &mut Self {
        self.pas.push(Pas::Z);
        self
    }
    pub fn vide(&self) -> bool {
        self.pas.is_empty()
    }

    /// Le même contour vu dans un miroir : une forme symétrique, parcourue à l'envers. Ajoutée
    /// à une autre, elle y fait un trou.
    pub fn retourne(&self) -> Chemin {
        let c = self.cadre().centre();
        self.transforme(&Affine {
            a: -1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            e: 2.0 * c.x,
            f: 0.0,
        })
    }

    pub fn polyligne(points: &[Pt], ferme: bool) -> Chemin {
        let mut c = Chemin::new();
        for (i, p) in points.iter().enumerate() {
            if i == 0 {
                c.va(p.x, p.y);
            } else {
                c.ligne(p.x, p.y);
            }
        }
        if ferme && !points.is_empty() {
            c.ferme();
        }
        c
    }

    pub fn ellipse(r: Rect) -> Chemin {
        let (c, rx, ry) = (r.centre(), r.l / 2.0, r.h / 2.0);
        let (kx, ky) = (rx * KAPPA, ry * KAPPA);
        let mut s = Chemin::new();
        s.va(c.x + rx, c.y);
        s.cubique(
            pt(c.x + rx, c.y + ky),
            pt(c.x + kx, c.y + ry),
            pt(c.x, c.y + ry),
        );
        s.cubique(
            pt(c.x - kx, c.y + ry),
            pt(c.x - rx, c.y + ky),
            pt(c.x - rx, c.y),
        );
        s.cubique(
            pt(c.x - rx, c.y - ky),
            pt(c.x - kx, c.y - ry),
            pt(c.x, c.y - ry),
        );
        s.cubique(
            pt(c.x + kx, c.y - ry),
            pt(c.x + rx, c.y - ky),
            pt(c.x + rx, c.y),
        );
        s.ferme();
        s
    }

    pub fn cercle(c: Pt, r: f32) -> Chemin {
        Chemin::ellipse(Rect::autour(c, 2.0 * r, 2.0 * r))
    }

    /// Rectangle arrondi ; `r` : haut gauche, haut droite, bas droite, bas gauche.
    pub fn arrondi(q: Rect, r: [f32; 4]) -> Chemin {
        let m = (q.l.min(q.h) / 2.0).max(0.0);
        let [hg, hd, bd, bg] = r.map(|v| v.clamp(0.0, m));
        let k = 1.0 - KAPPA;
        let (x0, y0, x1, y1) = (q.x, q.y, q.droite(), q.bas());
        let mut s = Chemin::new();
        s.va(x0 + hg, y0);
        s.ligne(x1 - hd, y0);
        if hd > 0.0 {
            s.cubique(pt(x1 - hd * k, y0), pt(x1, y0 + hd * k), pt(x1, y0 + hd));
        }
        s.ligne(x1, y1 - bd);
        if bd > 0.0 {
            s.cubique(pt(x1, y1 - bd * k), pt(x1 - bd * k, y1), pt(x1 - bd, y1));
        }
        s.ligne(x0 + bg, y1);
        if bg > 0.0 {
            s.cubique(pt(x0 + bg * k, y1), pt(x0, y1 - bg * k), pt(x0, y1 - bg));
        }
        s.ligne(x0, y0 + hg);
        if hg > 0.0 {
            s.cubique(pt(x0, y0 + hg * k), pt(x0 + hg * k, y0), pt(x0 + hg, y0));
        }
        s.ferme();
        s
    }

    /// Arc de cercle, angles en radians, sens horaire à l'écran.
    pub fn arc(c: Pt, r: f32, de: f32, etendue: f32) -> Chemin {
        let mut s = Chemin::new();
        s.va(c.x + r * de.cos(), c.y + r * de.sin());
        s.suite_arc(c, r, r, 0.0, de, etendue);
        s
    }

    fn suite_arc(&mut self, c: Pt, rx: f32, ry: f32, phi: f32, de: f32, etendue: f32) {
        let n = (etendue.abs() / FRAC_PI_2).ceil().max(1.0) as usize;
        let d = etendue / n as f32;
        let t = 4.0 / 3.0 * (d / 4.0).tan();
        let (sp, cp) = phi.sin_cos();
        let pos = |a: f32, dx: f32, dy: f32| {
            let (x, y) = (rx * (a.cos() + dx), ry * (a.sin() + dy));
            pt(c.x + x * cp - y * sp, c.y + x * sp + y * cp)
        };
        let mut a = de;
        for _ in 0..n {
            let b = a + d;
            let p1 = pos(a, -t * a.sin(), t * a.cos());
            let p2 = pos(b, t * b.sin(), -t * b.cos());
            self.pas.push(Pas::C(p1, p2, pos(b, 0.0, 0.0)));
            a = b;
        }
    }

    pub fn transforme(&self, m: &Affine) -> Chemin {
        let t = |p: Pt| m.applique(p);
        Chemin {
            pas: self
                .pas
                .iter()
                .map(|p| match *p {
                    Pas::M(a) => Pas::M(t(a)),
                    Pas::L(a) => Pas::L(t(a)),
                    Pas::Q(a, b) => Pas::Q(t(a), t(b)),
                    Pas::C(a, b, c) => Pas::C(t(a), t(b), t(c)),
                    Pas::Z => Pas::Z,
                })
                .collect(),
        }
    }

    pub fn ajoute(&mut self, autre: &Chemin) {
        self.pas.extend_from_slice(&autre.pas);
    }

    /// Le tracé en segments, une liste de points par sous-tracé.
    pub fn aplatir(&self, tolerance: f32) -> Vec<(Vec<Pt>, bool)> {
        let mut sorties = Vec::new();
        let mut ligne: Vec<Pt> = Vec::new();
        let mut debut = pt(0.0, 0.0);
        let mut ici = debut;
        let pas_de = |longueur: f32| {
            ((longueur / tolerance.max(0.01)).sqrt() * 1.2)
                .ceil()
                .clamp(2.0, 96.0) as usize
        };
        for p in &self.pas {
            match *p {
                Pas::M(a) => {
                    if ligne.len() > 1 {
                        sorties.push((std::mem::take(&mut ligne), false));
                    }
                    ligne.clear();
                    ligne.push(a);
                    debut = a;
                    ici = a;
                }
                Pas::L(a) => {
                    if ligne.is_empty() {
                        ligne.push(ici);
                    }
                    ligne.push(a);
                    ici = a;
                }
                Pas::Q(c, a) => {
                    if ligne.is_empty() {
                        ligne.push(ici);
                    }
                    let n = pas_de((c - ici).norme() + (a - c).norme() - (a - ici).norme());
                    for i in 1..=n {
                        let t = i as f32 / n as f32;
                        ligne.push(ici.vers(c, t).vers(c.vers(a, t), t));
                    }
                    ici = a;
                }
                Pas::C(c, d, a) => {
                    if ligne.is_empty() {
                        ligne.push(ici);
                    }
                    let n = pas_de(
                        (c - ici).norme() + (d - c).norme() + (a - d).norme() - (a - ici).norme(),
                    );
                    for i in 1..=n {
                        ligne.push(cubique_en(ici, c, d, a, i as f32 / n as f32));
                    }
                    ici = a;
                }
                Pas::Z => {
                    if ligne.len() > 1 {
                        sorties.push((std::mem::take(&mut ligne), true));
                    }
                    ligne.clear();
                    ici = debut;
                }
            }
        }
        if ligne.len() > 1 {
            sorties.push((ligne, false));
        }
        sorties
    }

    pub fn longueur(&self) -> f32 {
        self.aplatir(0.2)
            .iter()
            .map(|(l, f)| {
                let mut n: f32 = l.windows(2).map(|w| (w[1] - w[0]).norme()).sum();
                if *f {
                    n += (l[0] - l[l.len() - 1]).norme();
                }
                n
            })
            .sum()
    }

    /// Le début du tracé, jusqu'à la fraction `t` de sa longueur (traits qui se dessinent).
    pub fn jusqu_a(&self, t: f32) -> Chemin {
        if t >= 1.0 {
            return self.clone();
        }
        let mut reste = self.longueur() * t.max(0.0);
        let mut s = Chemin::new();
        for (mut l, f) in self.aplatir(0.2) {
            if f {
                l.push(l[0]);
            }
            if reste <= 0.0 {
                break;
            }
            s.va(l[0].x, l[0].y);
            for w in l.windows(2) {
                let n = (w[1] - w[0]).norme();
                if n >= reste {
                    let p = w[0].vers(w[1], if n > 0.0 { reste / n } else { 0.0 });
                    s.ligne(p.x, p.y);
                    reste = 0.0;
                    break;
                }
                reste -= n;
                s.ligne(w[1].x, w[1].y);
            }
        }
        s
    }

    pub fn cadre(&self) -> Rect {
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for (l, _) in self.aplatir(0.5) {
            for p in l {
                x0 = x0.min(p.x);
                y0 = y0.min(p.y);
                x1 = x1.max(p.x);
                y1 = y1.max(p.y);
            }
        }
        if x1 < x0 {
            return Rect::default();
        }
        rect(x0, y0, x1 - x0, y1 - y0)
    }

    /// Lit l'attribut `d` d'un tracé SVG (toutes les commandes).
    pub fn svg(d: &str) -> Chemin {
        let mut s = Chemin::new();
        let o = d.as_bytes();
        let mut i = 0;
        let mut cmd = b'M';
        let mut ici = pt(0.0, 0.0);
        let mut debut = ici;
        let mut poignee: Option<(u8, Pt)> = None;
        fn saute(o: &[u8], i: &mut usize) {
            while *i < o.len() && (o[*i].is_ascii_whitespace() || o[*i] == b',') {
                *i += 1;
            }
        }
        fn nombre(o: &[u8], i: &mut usize) -> f32 {
            saute(o, i);
            let d = *i;
            let mut point = false;
            if *i < o.len() && (o[*i] == b'-' || o[*i] == b'+') {
                *i += 1;
            }
            while *i < o.len() {
                match o[*i] {
                    b'0'..=b'9' => {}
                    b'.' if !point => point = true,
                    b'e' | b'E' => {
                        if *i + 1 < o.len() && (o[*i + 1] == b'-' || o[*i + 1] == b'+') {
                            *i += 1;
                        }
                    }
                    _ => break,
                }
                *i += 1;
            }
            std::str::from_utf8(&o[d..*i])
                .ok()
                .and_then(|t| t.parse().ok())
                .unwrap_or(0.0)
        }
        fn drapeau(o: &[u8], i: &mut usize) -> bool {
            saute(o, i);
            let v = *i < o.len() && o[*i] == b'1';
            *i += 1;
            v
        }
        loop {
            saute(o, &mut i);
            if i >= o.len() {
                break;
            }
            if o[i].is_ascii_alphabetic() {
                cmd = o[i];
                i += 1;
            } else if cmd == b'M' {
                cmd = b'L';
            } else if cmd == b'm' {
                cmd = b'l';
            }
            let rel = cmd.is_ascii_lowercase();
            let base = if rel { ici } else { pt(0.0, 0.0) };
            let avant = poignee.take();
            match cmd.to_ascii_uppercase() {
                b'M' => {
                    ici = base + pt(nombre(o, &mut i), nombre(o, &mut i));
                    debut = ici;
                    s.pas.push(Pas::M(ici));
                }
                b'L' => {
                    ici = base + pt(nombre(o, &mut i), nombre(o, &mut i));
                    s.pas.push(Pas::L(ici));
                }
                b'H' => {
                    ici.x = nombre(o, &mut i) + if rel { ici.x } else { 0.0 };
                    s.pas.push(Pas::L(ici));
                }
                b'V' => {
                    ici.y = nombre(o, &mut i) + if rel { ici.y } else { 0.0 };
                    s.pas.push(Pas::L(ici));
                }
                b'C' => {
                    let a = base + pt(nombre(o, &mut i), nombre(o, &mut i));
                    let b = base + pt(nombre(o, &mut i), nombre(o, &mut i));
                    ici = base + pt(nombre(o, &mut i), nombre(o, &mut i));
                    s.pas.push(Pas::C(a, b, ici));
                    poignee = Some((b'C', b));
                }
                b'S' => {
                    let a = match avant {
                        Some((b'C', p)) => ici * 2.0 - p,
                        _ => ici,
                    };
                    let b = base + pt(nombre(o, &mut i), nombre(o, &mut i));
                    ici = base + pt(nombre(o, &mut i), nombre(o, &mut i));
                    s.pas.push(Pas::C(a, b, ici));
                    poignee = Some((b'C', b));
                }
                b'Q' => {
                    let a = base + pt(nombre(o, &mut i), nombre(o, &mut i));
                    ici = base + pt(nombre(o, &mut i), nombre(o, &mut i));
                    s.pas.push(Pas::Q(a, ici));
                    poignee = Some((b'Q', a));
                }
                b'T' => {
                    let a = match avant {
                        Some((b'Q', p)) => ici * 2.0 - p,
                        _ => ici,
                    };
                    ici = base + pt(nombre(o, &mut i), nombre(o, &mut i));
                    s.pas.push(Pas::Q(a, ici));
                    poignee = Some((b'Q', a));
                }
                b'A' => {
                    let rx = nombre(o, &mut i);
                    let ry = nombre(o, &mut i);
                    let phi = nombre(o, &mut i).to_radians();
                    let grand = drapeau(o, &mut i);
                    let sens = drapeau(o, &mut i);
                    let fin = base + pt(nombre(o, &mut i), nombre(o, &mut i));
                    s.arc_svg(ici, fin, rx, ry, phi, grand, sens);
                    ici = fin;
                }
                b'Z' => {
                    s.pas.push(Pas::Z);
                    ici = debut;
                }
                _ => break,
            }
        }
        s
    }

    #[allow(clippy::too_many_arguments)]
    fn arc_svg(&mut self, a: Pt, b: Pt, rx: f32, ry: f32, phi: f32, grand: bool, sens: bool) {
        let (mut rx, mut ry) = (rx.abs(), ry.abs());
        if rx < 1e-6 || ry < 1e-6 || (b - a).norme() < 1e-6 {
            self.pas.push(Pas::L(b));
            return;
        }
        let (sp, cp) = phi.sin_cos();
        let d = (a - b) * 0.5;
        let p = pt(cp * d.x + sp * d.y, -sp * d.x + cp * d.y);
        let l = (p.x / rx).powi(2) + (p.y / ry).powi(2);
        if l > 1.0 {
            rx *= l.sqrt();
            ry *= l.sqrt();
        }
        let den = (rx * p.y).powi(2) + (ry * p.x).powi(2);
        let k = (((rx * ry).powi(2) - den).max(0.0) / den).sqrt()
            * if grand == sens { -1.0 } else { 1.0 };
        let cc = pt(k * rx * p.y / ry, -k * ry * p.x / rx);
        let m = a.vers(b, 0.5);
        let c = pt(cp * cc.x - sp * cc.y + m.x, sp * cc.x + cp * cc.y + m.y);
        let de = ((p.y - cc.y) / ry).atan2((p.x - cc.x) / rx);
        let fin = ((-p.y - cc.y) / ry).atan2((-p.x - cc.x) / rx);
        let mut e = fin - de;
        if sens && e < 0.0 {
            e += TAU;
        } else if !sens && e > 0.0 {
            e -= TAU;
        }
        self.suite_arc(c, rx, ry, phi, de, e);
    }
}

pub fn cubique_en(p0: Pt, p1: Pt, p2: Pt, p3: Pt, t: f32) -> Pt {
    let u = 1.0 - t;
    let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
    pt(
        a * p0.x + b * p1.x + c * p2.x + d * p3.x,
        a * p0.y + b * p1.y + c * p2.y + d * p3.y,
    )
}

pub fn quad_en(p0: Pt, c: Pt, p1: Pt, t: f32) -> Pt {
    p0.vers(c, t).vers(c.vers(p1, t), t)
}

pub const DEMI_TOUR: f32 = PI;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lit_un_picto() {
        let c = Chemin::svg("M3 7V4.5A1.5 1.5 0 0 1 4.5 3H7M13 3h2.5A1.5 1.5 0 0 1 17 4.5V7");
        let r = c.cadre();
        assert!((r.x - 3.0).abs() < 0.01 && (r.y - 3.0).abs() < 0.01);
        assert!((r.droite() - 17.0).abs() < 0.01 && (r.bas() - 7.0).abs() < 0.01);
    }

    #[test]
    fn l_arc_garde_son_rayon() {
        let c = Chemin::arc(pt(10.0, 10.0), 5.0, 0.0, TAU);
        for (l, _) in c.aplatir(0.01) {
            for p in l {
                assert!(((p - pt(10.0, 10.0)).norme() - 5.0).abs() < 0.01);
            }
        }
    }

    #[test]
    fn la_moitie_du_trace() {
        let mut c = Chemin::new();
        c.va(0.0, 0.0).ligne(10.0, 0.0).ligne(10.0, 10.0);
        assert!((c.longueur() - 20.0).abs() < 1e-3);
        let m = c.jusqu_a(0.25).cadre();
        assert!((m.l - 5.0).abs() < 1e-3 && m.h == 0.0);
    }
}
