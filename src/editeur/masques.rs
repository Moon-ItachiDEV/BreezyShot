//! Ce qui cache une zone : mosaïque, flou, bloc noir. Les pixels d'origine ne s'y relisent pas.

use super::document::Cache;
use crate::couleur::hex;
use crate::geo::{Rect, RectPx};
use crate::pixels::Pixels;
use std::hash::{BuildHasher, Hasher};

const BLOCS: [u32; 3] = [8, 13, 20];
const FLOUS: [f32; 3] = [7.0, 12.0, 20.0];
const GRAINS: [f32; 3] = [24.0, 18.0, 14.0];

/// Un nombre que rien dans l'image ne laisse deviner.
pub fn graine() -> u32 {
    std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish() as u32
}

/// La zone en pixels entiers, arrondie vers l'extérieur : aucun pixel n'est à moitié caché.
pub fn zone(r: &Rect, l: u32, h: u32) -> RectPx {
    let (x, y) = (r.x.floor() as i32, r.y.floor() as i32);
    let z = crate::geo::rect_px(
        x,
        y,
        r.droite().ceil() as i32 - x,
        r.bas().ceil() as i32 - y,
    );
    z.inter(&crate::geo::rect_px(0, 0, l as i32, h as i32))
}

/// Les pixels de la zone, cachés.
pub fn cache(base: &Pixels, z: RectPx, c: Cache, force: u8, graine: u32) -> Pixels {
    let f = force.min(2) as usize;
    match c {
        Cache::Bloc => Pixels::uni(z.l as u32, z.h as u32, hex(0x111214)),
        Cache::Pixels => mosaique(base.recadre(z), z, BLOCS[f], GRAINS[f], graine),
        Cache::Flou => {
            // Les voisins de la zone entrent dans le flou : son bord ne trahit rien.
            let s = FLOUS[f];
            let large = z.gonfle((s * 2.5) as i32).inter(&base.cadre());
            let mut p = base
                .recadre(large)
                .flou(s)
                .recadre(z.decale(-large.x, -large.y));
            for q in p.o.chunks_exact_mut(4) {
                for (v, blanc) in q.iter_mut().zip([246u32, 242, 240, 255]) {
                    *v = ((*v as u32 * 230 + blanc * 26) / 256) as u8;
                }
                q[3] = 255;
            }
            p
        }
    }
}

/// Coupes d'un axe sur la grille de l'image ; un reste de moins d'un demi-bloc rejoint son voisin.
fn coupes(debut: i32, taille: i32, bloc: i32) -> Vec<(i32, i32, i32)> {
    let fin = debut + taille;
    let mut c = vec![debut];
    let mut m = (debut.div_euclid(bloc) + 1) * bloc;
    while m < fin {
        c.push(m);
        m += bloc;
    }
    c.push(fin);
    if c.len() > 2 && c[1] - c[0] < bloc / 2 {
        c.remove(1);
    }
    let n = c.len();
    if n > 2 && c[n - 1] - c[n - 2] < bloc / 2 {
        c.remove(n - 2);
    }
    c.windows(2)
        .map(|s| (s[0], s[1], ((s[0] + s[1]) / 2).div_euclid(bloc)))
        .collect()
}

/// Écart de clarté propre à chaque bloc : comparer la mosaïque à des textes candidats ne
/// donne plus rien.
fn grain(graine: u32, i: i32, j: i32) -> f32 {
    let mut h = (graine ^ 0x9E37_79B9).wrapping_mul(0x85EB_CA6B);
    h = (h ^ (i as u32).wrapping_mul(0xC2B2_AE35) ^ (j as u32).wrapping_mul(0x27D4_EB2F))
        .wrapping_mul(0x1656_67B1);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    h as f32 / u32::MAX as f32 * 2.0 - 1.0
}

fn mosaique(mut p: Pixels, z: RectPx, bloc: u32, ampleur: f32, graine: u32) -> Pixels {
    let pas = p.pas();
    let colonnes = coupes(z.x, z.l, bloc as i32);
    for (ya, yb, j) in coupes(z.y, z.h, bloc as i32) {
        for &(xa, xb, i) in &colonnes {
            let (x0, x1) = ((xa - z.x) as usize * 4, (xb - z.x) as usize * 4);
            let (y0, y1) = ((ya - z.y) as usize, (yb - z.y) as usize);
            let mut s = [0u64; 3];
            for y in y0..y1 {
                for q in p.o[y * pas + x0..y * pas + x1].chunks_exact(4) {
                    for (s, v) in s.iter_mut().zip(q) {
                        *s += *v as u64;
                    }
                }
            }
            let n = ((x1 - x0) / 4 * (y1 - y0)).max(1) as f32;
            let k = if (i + j) & 1 == 1 { 0.86 } else { 0.82 };
            let e = ampleur * grain(graine, i, j);
            let mut c = [0u8, 0, 0, 255];
            for (c, (s, gris)) in c.iter_mut().zip(s.iter().zip([154.0, 140.0, 132.0])) {
                *c = (*s as f32 / n * k + gris * (1.0 - k) + e)
                    .round()
                    .clamp(0.0, 255.0) as u8;
            }
            for y in y0..y1 {
                for q in p.o[y * pas + x0..y * pas + x1].chunks_exact_mut(4) {
                    q.copy_from_slice(&c);
                }
            }
        }
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::{rect, rect_px};

    #[test]
    fn rien_de_l_origine_ne_reste() {
        let mut p = Pixels::uni(64, 64, hex(0xFFFFFF));
        for y in 0..64usize {
            for x in 0..64usize {
                if (x + y) % 2 == 0 {
                    p.o[(y * 64 + x) * 4..][..3].fill(0);
                }
            }
        }
        for c in [Cache::Pixels, Cache::Flou, Cache::Bloc] {
            let q = cache(&p, rect_px(10, 10, 40, 30), c, 1, 5);
            assert_eq!((q.l, q.h), (40, 30));
            assert!(q.opaque());
            let (mut min, mut max) = (255u8, 0u8);
            for o in q.o.chunks_exact(4) {
                min = min.min(o[1]);
                max = max.max(o[1]);
            }
            assert!(max - min < 60, "{c:?} {min} {max}");
        }
    }

    #[test]
    fn la_zone_deborde_vers_l_exterieur() {
        assert_eq!(
            zone(&rect(1.4, 2.6, 5.0, 5.0), 100, 100),
            rect_px(1, 2, 6, 6)
        );
        assert_eq!(
            zone(&rect(-4.0, -4.0, 9.0, 9.0), 100, 100),
            rect_px(0, 0, 5, 5)
        );
    }

    #[test]
    fn les_blocs_couvrent_tout() {
        for (d, t) in [(0, 64), (3, 50), (12, 5), (7, 13)] {
            let c = coupes(d, t, 13);
            assert_eq!(c[0].0, d);
            assert_eq!(c[c.len() - 1].1, d + t);
            assert!(c.windows(2).all(|s| s[0].1 == s[1].0));
        }
    }
}
