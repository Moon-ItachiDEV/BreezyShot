//! Images en mémoire : BGRA 8 bits, alpha prémultiplié, sans marge de fin de ligne.

use crate::couleur::Couleur;
use crate::geo::{rect_px, RectPx};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

static SUIVANT: AtomicU64 = AtomicU64::new(1);

/// Numéro unique d'une image : la clé des caches de textures.
pub fn nouveau_numero() -> u64 {
    SUIVANT.fetch_add(1, Ordering::Relaxed)
}

pub struct Pixels {
    pub l: u32,
    pub h: u32,
    pub o: Vec<u8>,
    pub id: u64,
}

pub type Image = Arc<Pixels>;

impl std::fmt::Debug for Pixels {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Pixels({}×{}, n° {})", self.l, self.h, self.id)
    }
}

impl Clone for Pixels {
    fn clone(&self) -> Self {
        Pixels {
            l: self.l,
            h: self.h,
            o: self.o.clone(),
            id: nouveau_numero(),
        }
    }
}

impl Pixels {
    pub fn new(l: u32, h: u32) -> Pixels {
        Pixels::de_octets(l, h, vec![0; l as usize * h as usize * 4])
    }
    pub fn de_octets(l: u32, h: u32, o: Vec<u8>) -> Pixels {
        debug_assert_eq!(o.len(), l as usize * h as usize * 4);
        Pixels {
            l,
            h,
            o,
            id: nouveau_numero(),
        }
    }
    pub fn uni(l: u32, h: u32, c: Couleur) -> Pixels {
        let [r, v, b, a] = c.octets();
        let p = |x: u8| (x as u32 * a as u32 / 255) as u8;
        let un = [p(b), p(v), p(r), a];
        Pixels::de_octets(l, h, un.repeat(l as usize * h as usize))
    }
    /// Depuis du RGBA à alpha droit (décodeurs PNG et WebP).
    pub fn de_rgba(l: u32, h: u32, mut o: Vec<u8>) -> Pixels {
        for p in o.chunks_exact_mut(4) {
            let a = p[3] as u32;
            let m = |x: u8| ((x as u32 * a + 127) / 255) as u8;
            let (r, v, b) = (m(p[0]), m(p[1]), m(p[2]));
            p[0] = b;
            p[1] = v;
            p[2] = r;
        }
        Pixels::de_octets(l, h, o)
    }
    /// Vers du RGBA à alpha droit (encodeurs).
    pub fn rgba(&self) -> Vec<u8> {
        let mut o = self.o.clone();
        for p in o.chunks_exact_mut(4) {
            let a = p[3] as u32;
            let d = |x: u8| match a {
                0 => 0,
                255 => x,
                _ => ((x as u32 * 255 + a / 2) / a).min(255) as u8,
            };
            let (b, v, r) = (d(p[0]), d(p[1]), d(p[2]));
            p[0] = r;
            p[1] = v;
            p[2] = b;
        }
        o
    }
    pub fn partage(self) -> Image {
        Arc::new(self)
    }
    pub fn pas(&self) -> usize {
        self.l as usize * 4
    }
    pub fn cadre(&self) -> RectPx {
        rect_px(0, 0, self.l as i32, self.h as i32)
    }
    pub fn ligne(&self, y: u32) -> &[u8] {
        let p = self.pas();
        &self.o[y as usize * p..(y as usize + 1) * p]
    }
    pub fn opaque(&self) -> bool {
        self.o.chunks_exact(4).all(|p| p[3] == 255)
    }
    pub fn lire(&self, x: i32, y: i32) -> Option<Couleur> {
        if !self.cadre().contient(x, y) {
            return None;
        }
        let i = (y as usize * self.l as usize + x as usize) * 4;
        let p = &self.o[i..i + 4];
        Some(crate::couleur::hex(
            ((p[2] as u32) << 16) | ((p[1] as u32) << 8) | p[0] as u32,
        ))
    }

    pub fn recadre(&self, r: RectPx) -> Pixels {
        let r = r.inter(&self.cadre());
        let mut o = Vec::with_capacity(r.l as usize * r.h as usize * 4);
        for y in r.y..r.bas() {
            let l = self.ligne(y as u32);
            o.extend_from_slice(&l[r.x as usize * 4..r.droite() as usize * 4]);
        }
        Pixels::de_octets(r.l as u32, r.h as u32, o)
    }

    /// Recopie `src` à la position donnée, sans mélange.
    pub fn colle(&mut self, src: &Pixels, x: i32, y: i32) {
        let r = rect_px(x, y, src.l as i32, src.h as i32).inter(&self.cadre());
        let pas = self.pas();
        for yy in r.y..r.bas() {
            let s = src.ligne((yy - y) as u32);
            let d = yy as usize * pas;
            self.o[d + r.x as usize * 4..d + r.droite() as usize * 4]
                .copy_from_slice(&s[(r.x - x) as usize * 4..(r.droite() - x) as usize * 4]);
        }
    }

    /// Pose `src` par-dessus (alpha prémultiplié).
    pub fn pose(&mut self, src: &Pixels, x: i32, y: i32) {
        let r = rect_px(x, y, src.l as i32, src.h as i32).inter(&self.cadre());
        let pas = self.pas();
        for yy in r.y..r.bas() {
            let s = src.ligne((yy - y) as u32);
            for xx in r.x..r.droite() {
                let p = &s[(xx - x) as usize * 4..][..4];
                let a = 255 - p[3] as u32;
                let d = &mut self.o[yy as usize * pas + xx as usize * 4..][..4];
                for k in 0..4 {
                    d[k] = (p[k] as u32 + (d[k] as u32 * a + 127) / 255).min(255) as u8;
                }
            }
        }
    }

    /// Réduction par moyenne de surface, agrandissement bilinéaire. Séparable.
    pub fn taille(&self, l: u32, h: u32) -> Pixels {
        let (l, h) = (l.max(1), h.max(1));
        if (l, h) == (self.l, self.h) {
            return self.clone();
        }
        let hx = noyau(self.l, l);
        let hy = noyau(self.h, h);
        // Passe horizontale, une ligne source à la fois, en virgule fixe 16 bits.
        let mut milieu = vec![0u16; l as usize * self.h as usize * 4];
        en_parallele(&mut milieu, l as usize * 4, |y, sortie| {
            let s = self.ligne(y as u32);
            for (x, (debut, poids)) in hx.iter().enumerate() {
                let mut t = [0u32; 4];
                for (i, p) in poids.iter().enumerate() {
                    let q = &s[(debut + i) * 4..][..4];
                    for k in 0..4 {
                        t[k] += q[k] as u32 * p;
                    }
                }
                for k in 0..4 {
                    sortie[x * 4 + k] = (t[k] >> 8).min(65535) as u16;
                }
            }
        });
        let mut o = vec![0u8; l as usize * h as usize * 4];
        let pas = l as usize * 4;
        en_parallele(&mut o, pas, |y, sortie| {
            let (debut, poids) = &hy[y];
            let mut t = vec![0u32; pas];
            for (i, p) in poids.iter().enumerate() {
                let s = &milieu[(debut + i) * pas..][..pas];
                for (a, b) in t.iter_mut().zip(s) {
                    *a += (*b as u32 * p) >> 8;
                }
            }
            for (a, b) in sortie.iter_mut().zip(&t) {
                *a = ((*b + 32768) >> 16).min(255) as u8;
            }
        });
        Pixels::de_octets(l, h, o)
    }

    /// Réduit pour tenir dans `l` × `h`, jamais agrandi.
    pub fn vignette(&self, l: u32, h: u32) -> Pixels {
        let k = (l as f64 / self.l as f64)
            .min(h as f64 / self.h as f64)
            .min(1.0);
        self.taille(
            (self.l as f64 * k).round().max(1.0) as u32,
            (self.h as f64 * k).round().max(1.0) as u32,
        )
    }

    /// Réduit de même ; une page bien plus haute que la place se montre par son début.
    pub fn apercu(&self, l: u32, h: u32) -> Pixels {
        let place = (self.l as u64 * h as u64 / l as u64).max(1) as i32;
        if self.h as i64 > place as i64 * 3 {
            self.recadre(rect_px(0, 0, self.l as i32, place))
                .vignette(l, h)
        } else {
            self.vignette(l, h)
        }
    }

    /// Flou gaussien approché par trois moyennes glissantes.
    pub fn flou(&self, sigma: f32) -> Pixels {
        if sigma < 0.4 || self.l == 0 || self.h == 0 {
            return self.clone();
        }
        let r = ((sigma * sigma * 4.0 + 1.0).sqrt() / 2.0).round().max(1.0) as usize;
        let mut a = self.o.clone();
        let mut b = vec![0u8; a.len()];
        let (l, h) = (self.l as usize, self.h as usize);
        for _ in 0..3 {
            moyenne_lignes(&a, &mut b, l, h, r);
            moyenne_colonnes(&b, &mut a, l, h, r);
        }
        Pixels::de_octets(self.l, self.h, a)
    }

    /// Carreaux de couleur moyenne : l'information d'origine est détruite.
    pub fn mosaique(&self, carreau: u32) -> Pixels {
        let c = carreau.max(2) as usize;
        let (l, h) = (self.l as usize, self.h as usize);
        let mut o = self.o.clone();
        for y0 in (0..h).step_by(c) {
            let y1 = (y0 + c).min(h);
            for x0 in (0..l).step_by(c) {
                let x1 = (x0 + c).min(l);
                let mut t = [0u32; 4];
                for y in y0..y1 {
                    for p in self.o[(y * l + x0) * 4..(y * l + x1) * 4].chunks_exact(4) {
                        for k in 0..4 {
                            t[k] += p[k] as u32;
                        }
                    }
                }
                let n = ((y1 - y0) * (x1 - x0)) as u32;
                let m = t.map(|v| (v / n) as u8);
                for y in y0..y1 {
                    for p in o[(y * l + x0) * 4..(y * l + x1) * 4].chunks_exact_mut(4) {
                        p.copy_from_slice(&m);
                    }
                }
            }
        }
        Pixels::de_octets(self.l, self.h, o)
    }

    /// Couleur moyenne (teinte des fonds de verre).
    pub fn moyenne(&self) -> Couleur {
        let n = (self.o.len() / 4).max(1);
        let pas = (n / 4096).max(1);
        let mut t = [0u64; 4];
        let mut c = 0u64;
        for p in self.o.chunks_exact(4).step_by(pas) {
            for k in 0..4 {
                t[k] += p[k] as u64;
            }
            c += 1;
        }
        let c = c.max(1) as f32 * 255.0;
        Couleur {
            r: t[2] as f32 / c,
            v: t[1] as f32 / c,
            b: t[0] as f32 / c,
            a: 1.0,
        }
    }

    /// Arrondit des coins, bords adoucis (haut gauche, haut droite, bas droite, bas gauche).
    pub fn arrondit(&mut self, rayons: [f32; 4]) {
        let (l, h) = (self.l as f32, self.h as f32);
        let pas = self.pas();
        for (coin, r) in rayons.into_iter().enumerate() {
            let n = r.ceil() as i32;
            if n <= 0 || r * 2.0 > l.min(h) + 1.0 {
                continue;
            }
            let (cx, cy) = match coin {
                0 => (r, r),
                1 => (l - r, r),
                2 => (l - r, h - r),
                _ => (r, h - r),
            };
            for j in 0..n {
                for i in 0..n {
                    let x = if coin == 0 || coin == 3 {
                        i
                    } else {
                        self.l as i32 - 1 - i
                    };
                    let y = if coin < 2 { j } else { self.h as i32 - 1 - j };
                    let d = (x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy);
                    let c = (r - d + 0.5).clamp(0.0, 1.0);
                    if c < 1.0 {
                        for v in &mut self.o[y as usize * pas + x as usize * 4..][..4] {
                            *v = (*v as f32 * c + 0.5) as u8;
                        }
                    }
                }
            }
        }
    }

    pub fn sur_fond(&self, c: Couleur) -> Pixels {
        let [r, v, b, _] = c.octets();
        let fond = [b as u32, v as u32, r as u32];
        let mut o = self.o.clone();
        for p in o.chunks_exact_mut(4) {
            let a = 255 - p[3] as u32;
            if a > 0 {
                for k in 0..3 {
                    p[k] = (p[k] as u32 + (fond[k] * a + 127) / 255).min(255) as u8;
                }
                p[3] = 255;
            }
        }
        Pixels::de_octets(self.l, self.h, o)
    }
}

/// Pour chaque pixel de sortie : premier pixel source et poids (somme 65536).
fn noyau(de: u32, vers: u32) -> Vec<(usize, Vec<u32>)> {
    let k = de as f64 / vers as f64;
    let rayon = if k > 1.0 { k } else { 1.0 };
    (0..vers)
        .map(|i| {
            let c = (i as f64 + 0.5) * k;
            let (a, b) = if k > 1.0 {
                (c - k * 0.5 - 0.5, c + k * 0.5 + 0.5)
            } else {
                (c - rayon, c + rayon)
            };
            let a = a.floor().max(0.0) as usize;
            let b = (b.ceil() as usize).min(de as usize);
            let p: Vec<f64> = (a..b)
                .map(|j| {
                    let m = j as f64 + 0.5;
                    if k > 1.0 {
                        // Recouvrement, bords adoucis d'un demi-pixel.
                        ((c + k * 0.5 + 0.5).min(m + 0.5) - (c - k * 0.5 - 0.5).max(m - 0.5))
                            .clamp(0.0, 1.0)
                    } else {
                        (1.0 - (m - c).abs()).max(0.0)
                    }
                })
                .collect();
            let s: f64 = p.iter().sum();
            if s <= 0.0 {
                let j = (c as usize).min(de as usize - 1);
                return (j, vec![65536]);
            }
            // Arrondi du cumul : la somme des poids vaut exactement 65536.
            let (mut cumul, mut avant) = (0.0, 0u32);
            let q: Vec<u32> = p
                .iter()
                .map(|v| {
                    cumul += v / s;
                    let t = (cumul * 65536.0).round() as u32;
                    let d = t - avant;
                    avant = t;
                    d
                })
                .collect();
            (a, q)
        })
        .collect()
}

/// Partage les lignes d'un tampon entre les processeurs.
pub fn en_parallele<T: Send>(o: &mut [T], pas: usize, f: impl Fn(usize, &mut [T]) + Sync) {
    if pas == 0 || o.is_empty() {
        return;
    }
    let lignes = o.len() / pas;
    let fils = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .min(8)
        .min((o.len() / 262_144).max(1));
    if fils <= 1 {
        for (y, l) in o.chunks_exact_mut(pas).enumerate() {
            f(y, l);
        }
        return;
    }
    let part = lignes.div_ceil(fils);
    std::thread::scope(|s| {
        for (i, bloc) in o.chunks_mut(part * pas).enumerate() {
            let f = &f;
            s.spawn(move || {
                for (j, l) in bloc.chunks_exact_mut(pas).enumerate() {
                    f(i * part + j, l);
                }
            });
        }
    });
}

fn moyenne_lignes(a: &[u8], b: &mut [u8], l: usize, _h: usize, r: usize) {
    let n = (2 * r + 1) as u32;
    let m = ((1u64 << 24) / n as u64) as u32;
    en_parallele(b, l * 4, |y, sortie| {
        let s = &a[y * l * 4..(y + 1) * l * 4];
        for k in 0..4 {
            let v = |x: isize| s[x.clamp(0, l as isize - 1) as usize * 4 + k] as u32;
            let mut t: u32 = (-(r as isize)..=r as isize).map(v).sum();
            for x in 0..l {
                sortie[x * 4 + k] = ((t as u64 * m as u64 + (1 << 23)) >> 24) as u8;
                t = t + v((x + r + 1) as isize) - v(x as isize - r as isize);
            }
        }
    });
}

fn moyenne_colonnes(a: &[u8], b: &mut [u8], l: usize, h: usize, r: usize) {
    let pas = l * 4;
    let n = (2 * r + 1) as u32;
    let m = ((1u64 << 24) / n as u64) as u32;
    let fils = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .min(8)
        .min((b.len() / 262_144).max(1));
    let part = h.div_ceil(fils);
    std::thread::scope(|s| {
        for (i, bloc) in b.chunks_mut(part * pas).enumerate() {
            let mut tache = move || {
                let y0 = (i * part) as isize;
                let ligne = |y: isize| {
                    let y = y.clamp(0, h as isize - 1) as usize;
                    &a[y * pas..(y + 1) * pas]
                };
                let mut t = vec![0u32; pas];
                for d in -(r as isize)..=r as isize {
                    for (c, v) in t.iter_mut().zip(ligne(y0 + d)) {
                        *c += *v as u32;
                    }
                }
                for (j, sortie) in bloc.chunks_exact_mut(pas).enumerate() {
                    let y = y0 + j as isize;
                    for (c, v) in sortie.iter_mut().zip(&t) {
                        *c = ((*v as u64 * m as u64 + (1 << 23)) >> 24) as u8;
                    }
                    let (plus, moins) = (ligne(y + r as isize + 1), ligne(y - r as isize));
                    for ((c, p), q) in t.iter_mut().zip(plus).zip(moins) {
                        *c = *c + *p as u32 - *q as u32;
                    }
                }
            };
            if fils == 1 {
                tache();
            } else {
                s.spawn(tache);
            }
        }
    });
}

/// Masque d'ombre d'un rectangle arrondi plein, flouté : `l` × `h` entouré de `marge`.
pub fn masque_ombre(l: usize, h: usize, rayon: f32, sigma: f32, c: Couleur) -> (Pixels, usize) {
    let marge = (sigma * 3.0).ceil() as usize + 1;
    let (tl, th) = (l + 2 * marge, h + 2 * marge);
    let mut m = vec![0f32; tl * th];
    let r = rayon.min(l as f32 / 2.0).min(h as f32 / 2.0);
    for y in 0..h {
        for x in 0..l {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let dx = (r - px).max(px - (l as f32 - r)).max(0.0);
            let dy = (r - py).max(py - (h as f32 - r)).max(0.0);
            let v = if dx > 0.0 && dy > 0.0 {
                (r - dx.hypot(dy) + 0.5).clamp(0.0, 1.0)
            } else {
                1.0
            };
            m[(y + marge) * tl + x + marge] = v;
        }
    }
    let n = (sigma * 3.0).ceil() as isize;
    if n > 0 && sigma > 0.05 {
        let mut g: Vec<f32> = (-n..=n)
            .map(|i| (-(i * i) as f32 / (2.0 * sigma * sigma)).exp())
            .collect();
        let s: f32 = g.iter().sum();
        g.iter_mut().for_each(|v| *v /= s);
        let mut t = vec![0f32; tl * th];
        for y in 0..th {
            for x in 0..tl {
                let mut v = 0.0;
                for (i, p) in g.iter().enumerate() {
                    let xx = x as isize + i as isize - n;
                    if xx >= 0 && (xx as usize) < tl {
                        v += m[y * tl + xx as usize] * p;
                    }
                }
                t[y * tl + x] = v;
            }
        }
        for y in 0..th {
            let d = &mut m[y * tl..(y + 1) * tl];
            d.fill(0.0);
            for (i, p) in g.iter().enumerate() {
                let yy = y as isize + i as isize - n;
                if yy >= 0 && (yy as usize) < th {
                    for (a, b) in d.iter_mut().zip(&t[yy as usize * tl..]) {
                        *a += b * p;
                    }
                }
            }
        }
    }
    let mut o = Vec::with_capacity(tl * th * 4);
    // Tramage léger : une grande ombre douce ne fait pas de paliers visibles.
    let mut graine = 0x9E37u32;
    for v in m {
        graine = graine.wrapping_mul(1_103_515_245).wrapping_add(12345);
        let bruit = ((graine >> 16) & 0xff) as f32 / 255.0 - 0.5;
        let a = v * c.a;
        let q = |x: f32| (x * a * 255.0 + 0.5 + bruit * 0.8).clamp(0.0, 255.0) as u8;
        let aa = (a * 255.0 + 0.5 + bruit * 0.8).clamp(0.0, 255.0) as u8;
        o.extend_from_slice(&[q(c.b).min(aa), q(c.v).min(aa), q(c.r).min(aa), aa]);
    }
    (Pixels::de_octets(tl as u32, th as u32, o), marge)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::couleur::hex;

    fn damier(l: u32, h: u32) -> Pixels {
        let mut p = Pixels::new(l, h);
        for y in 0..h {
            for x in 0..l {
                let v = if (x + y) % 2 == 0 { 255 } else { 0 };
                let i = ((y * l + x) * 4) as usize;
                p.o[i..i + 4].copy_from_slice(&[v, v, v, 255]);
            }
        }
        p
    }

    #[test]
    fn reduire_garde_la_couleur() {
        let p = Pixels::uni(1000, 700, hex(0x3366CC));
        for (l, h) in [(333, 233), (1, 1), (999, 699), (1500, 900)] {
            let q = p.taille(l, h);
            assert_eq!((q.l, q.h), (l, h));
            for c in q.o.chunks_exact(4) {
                assert!(
                    (c[0] as i32 - 0xCC).abs() <= 1
                        && (c[2] as i32 - 0x33).abs() <= 1
                        && c[3] >= 254,
                    "{c:?}"
                );
            }
        }
        let m = damier(400, 400).taille(100, 100);
        assert!(m.o.chunks_exact(4).all(|c| (c[0] as i32 - 127).abs() < 24));
    }

    #[test]
    fn le_flou_garde_la_moyenne() {
        let mut p = Pixels::uni(120, 80, hex(0x000000));
        p.colle(&Pixels::uni(40, 40, hex(0xFFFFFF)), 40, 20);
        let q = p.flou(6.0);
        let s = |p: &Pixels| p.o.chunks_exact(4).map(|c| c[0] as u64).sum::<u64>() as f64;
        assert!((s(&q) / s(&p) - 1.0).abs() < 0.03);
        assert!(q.lire(60, 40).unwrap().r > 0.8 && q.lire(38, 40).unwrap().r > 0.2);
    }

    #[test]
    fn recadrer_puis_coller_rend_l_image() {
        let p = damier(31, 17);
        let r = rect_px(4, 3, 20, 10);
        let c = p.recadre(r);
        let mut q = p.clone();
        q.colle(&c, 4, 3);
        assert_eq!(p.o, q.o);
        assert_eq!((c.l, c.h), (20, 10));
        assert_eq!(
            p.recadre(rect_px(25, 10, 20, 20)).cadre(),
            rect_px(0, 0, 6, 7)
        );
    }

    #[test]
    fn rgba_aller_retour() {
        let p = Pixels::de_rgba(2, 1, vec![10, 20, 30, 255, 200, 100, 50, 128]);
        let r = p.rgba();
        assert_eq!(&r[..4], &[10, 20, 30, 255]);
        assert!((r[4] as i32 - 200).abs() <= 1 && r[7] == 128);
    }

    #[test]
    fn les_coins_sont_transparents() {
        let mut p = Pixels::uni(40, 40, hex(0xFFFFFF));
        p.arrondit([8.0, 0.0, 8.0, 0.0]);
        let a = |x: usize, y: usize| p.o[(y * 40 + x) * 4 + 3];
        assert_eq!((a(0, 0), a(39, 0), a(39, 39), a(0, 39)), (0, 255, 0, 255));
        assert_eq!(a(20, 0), 255);
    }
}
