//! Codes QR présents dans une image.

use crate::geo::{rect_px, RectPx};
use crate::pixels::Pixels;

/// Contenu de chaque code et sa place, en pixels de l'image.
pub fn codes(p: &Pixels) -> Vec<(String, RectPx)> {
    // Un petit code se lit mieux agrandi ; une grande image, réduite.
    let cote = p.l.max(p.h) as f32;
    let mut essais = vec![1.0f32];
    if cote < 500.0 {
        essais.push((900.0 / cote).min(4.0));
    } else if cote > 1800.0 {
        essais.push(1200.0 / cote);
    }
    for k in essais {
        let q;
        let i = if k == 1.0 {
            p
        } else {
            q = p.taille(
                ((p.l as f32 * k) as u32).max(1),
                ((p.h as f32 * k) as u32).max(1),
            );
            &q
        };
        // Sur fond sombre, un code clair ne se lit qu'inversé.
        for inverse in [false, true] {
            let v = lit(i, inverse, k);
            if !v.is_empty() {
                return v;
            }
        }
    }
    Vec::new()
}

fn lit(p: &Pixels, inverse: bool, k: f32) -> Vec<(String, RectPx)> {
    let (l, h) = (p.l as usize, p.h as usize);
    if l < 21 || h < 21 {
        return Vec::new();
    }
    let gris = |x: usize, y: usize| {
        let c = &p.o[(y * l + x) * 4..][..4];
        let v = ((c[0] as u32 + 5 * c[1] as u32 + 2 * c[2] as u32) >> 3) as u8;
        if inverse {
            255 - v
        } else {
            v
        }
    };
    let mut i = rqrr::PreparedImage::prepare_from_greyscale(l, h, gris);
    let mut v: Vec<(String, RectPx)> = Vec::new();
    for g in i.detect_grids() {
        let Ok((_, texte)) = g.decode() else { continue };
        let xs = g.bounds.iter().map(|p| p.x);
        let ys = g.bounds.iter().map(|p| p.y);
        let (x0, x1) = (xs.clone().min().unwrap_or(0), xs.max().unwrap_or(0));
        let (y0, y1) = (ys.clone().min().unwrap_or(0), ys.max().unwrap_or(0));
        let r = |v: i32| (v as f32 / k).round() as i32;
        if !texte.trim().is_empty() && v.iter().all(|x| x.0 != texte) {
            v.push((texte, rect_px(r(x0), r(y0), r(x1 - x0), r(y1 - y0))));
        }
    }
    v
}
