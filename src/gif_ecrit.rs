//! GIF animé : seuls les pixels qui changent s'écrivent, avec la palette qui leur va.

use crate::geo::RectPx;
use crate::pixels::Pixels;
use std::borrow::Cow;
use std::collections::HashMap;
use std::io::Write;

/// Indice réservé aux pixels qui ne changent pas.
const VIDE: u8 = 255;
const COULEURS: usize = 255;

pub struct EcritGif<W: Write> {
    sortie: gif::Encoder<W>,
    vue: Option<Pixels>,
    attente: Option<gif::Frame<'static>>,
    /// Centièmes de seconde écoulés depuis l'image en attente.
    duree: u32,
}

impl<W: Write> EcritGif<W> {
    pub fn new(w: W, l: u32, h: u32) -> Result<EcritGif<W>, String> {
        let mut sortie =
            gif::Encoder::new(w, l.min(65_535) as u16, h.min(65_535) as u16, &[]).map_err(dit)?;
        sortie.set_repeat(gif::Repeat::Infinite).map_err(dit)?;
        Ok(EcritGif {
            sortie,
            vue: None,
            attente: None,
            duree: 0,
        })
    }

    /// Le temps passe sur l'image en place.
    pub fn attend(&mut self, centiemes: u32) {
        self.duree += centiemes;
    }

    pub fn image(&mut self, p: Pixels) -> Result<(), String> {
        let r = match &self.vue {
            Some(v) => match change(v, &p) {
                Some(r) => r,
                None => return Ok(()),
            },
            None => p.cadre(),
        };
        self.pose_attente()?;
        let mut f = trame(self.vue.as_ref(), &p, r);
        f.make_lzw_pre_encoded();
        self.attente = Some(f);
        self.vue = Some(p);
        Ok(())
    }

    fn pose_attente(&mut self) -> Result<(), String> {
        let Some(mut f) = self.attente.take() else {
            return Ok(());
        };
        // Sous deux centièmes, les navigateurs ralentissent tout.
        let mut d = std::mem::take(&mut self.duree).max(2);
        f.delay = d.min(65_535) as u16;
        self.sortie.write_lzw_pre_encoded_frame(&f).map_err(dit)?;
        while d > 65_535 {
            d -= 65_535;
            let mut g = gif::Frame {
                width: 1,
                height: 1,
                buffer: Cow::Owned(vec![0]),
                transparent: Some(0),
                palette: Some(vec![0; 6]),
                delay: d.min(65_535) as u16,
                ..Default::default()
            };
            g.make_lzw_pre_encoded();
            self.sortie.write_lzw_pre_encoded_frame(&g).map_err(dit)?;
        }
        Ok(())
    }

    pub fn finit(mut self) -> Result<W, String> {
        self.pose_attente()?;
        self.sortie.into_inner().map_err(dit)
    }
}

fn dit(e: gif::EncodingError) -> String {
    match e {
        gif::EncodingError::Io(e) => crate::modele::fichiers::cause(&e, std::path::Path::new("")),
        e => e.to_string(),
    }
}

/// Le plus petit rectangle qui a changé.
fn change(a: &Pixels, b: &Pixels) -> Option<RectPx> {
    let h = b.h.min(a.h);
    let y0 = (0..h).find(|y| a.ligne(*y) != b.ligne(*y))?;
    let y1 = (y0..h).rev().find(|y| a.ligne(*y) != b.ligne(*y))?;
    let (mut x0, mut x1) = (b.l as usize, 0usize);
    for y in y0..=y1 {
        let (p, q) = (a.ligne(y), b.ligne(y));
        if let Some(x) = p
            .chunks_exact(4)
            .zip(q.chunks_exact(4))
            .position(|(p, q)| p != q)
        {
            x0 = x0.min(x);
            let x = p
                .chunks_exact(4)
                .zip(q.chunks_exact(4))
                .rposition(|(p, q)| p != q)
                .unwrap_or(x);
            x1 = x1.max(x);
        }
    }
    Some(crate::geo::rect_px(
        x0 as i32,
        y0 as i32,
        (x1 - x0 + 1) as i32,
        (y1 - y0 + 1) as i32,
    ))
}

fn trame(avant: Option<&Pixels>, p: &Pixels, r: RectPx) -> gif::Frame<'static> {
    let (l, h) = (r.l as usize, r.h as usize);
    let mut indices = vec![VIDE; l * h];
    // Couleurs des pixels qui changent, en 24 bits.
    let mut lues: Vec<u32> = Vec::with_capacity(l * h);
    const MEME: u32 = u32::MAX;
    for y in 0..h {
        let o = (r.x as usize) * 4;
        let q = &p.ligne((r.y as usize + y) as u32)[o..o + l * 4];
        let a = avant.map(|a| &a.ligne((r.y as usize + y) as u32)[o..o + l * 4]);
        for x in 0..l {
            let c = &q[x * 4..x * 4 + 4];
            let meme = a.is_some_and(|a| &a[x * 4..x * 4 + 4] == c);
            lues.push(if meme {
                MEME
            } else {
                (c[2] as u32) << 16 | (c[1] as u32) << 8 | c[0] as u32
            });
        }
    }
    let mut exactes: HashMap<u32, u8> = HashMap::new();
    let mut palette: Vec<u8> = Vec::with_capacity(768);
    let mut tient = true;
    let mut dernier = (MEME, VIDE);
    for (i, c) in indices.iter_mut().zip(&lues) {
        if *c == MEME {
            continue;
        }
        if *c != dernier.0 {
            let n = exactes.len();
            let k = match exactes.get(c) {
                Some(k) => *k,
                None if n < COULEURS => {
                    exactes.insert(*c, n as u8);
                    palette.extend([(c >> 16) as u8, (c >> 8) as u8, *c as u8]);
                    n as u8
                }
                None => {
                    tient = false;
                    break;
                }
            };
            dernier = (*c, k);
        }
        *i = dernier.1;
    }
    if !tient {
        palette = reduit(&lues, &mut indices, l, MEME);
    }
    palette.resize(768, 0);
    gif::Frame {
        left: r.x as u16,
        top: r.y as u16,
        width: l as u16,
        height: h as u16,
        dispose: gif::DisposalMethod::Keep,
        transparent: Some(VIDE),
        palette: Some(palette),
        buffer: Cow::Owned(indices),
        ..Default::default()
    }
}

/// Trop de couleurs : les 255 qui trompent le mieux l'œil, et une trame légère qui fond les
/// dégradés.
fn reduit(lues: &[u32], indices: &mut [u8], l: usize, meme: u32) -> Vec<u8> {
    // Cases de 5 bits par couleur : somme et nombre.
    let mut n = vec![0u32; 32_768];
    let mut sommes = vec![[0u32; 3]; 32_768];
    let case = |r: u32, g: u32, b: u32| ((r >> 3) << 10 | (g >> 3) << 5 | b >> 3) as usize;
    let pas = (lues.len() / 600_000).max(1);
    for c in lues.iter().step_by(pas).filter(|c| **c != meme) {
        let (r, g, b) = (c >> 16, c >> 8 & 255, c & 255);
        let i = case(r, g, b);
        n[i] += 1;
        for (s, v) in sommes[i].iter_mut().zip([r, g, b]) {
            *s += v;
        }
    }
    struct Boite {
        cases: Vec<u16>,
        poids: f32,
        axe: usize,
    }
    let moyenne = |i: u16| -> [f32; 3] {
        let k = n[i as usize].max(1) as f32;
        sommes[i as usize].map(|v| v as f32 / k)
    };
    // L'œil voit mieux le vert.
    const OEIL: [f32; 3] = [0.55, 1.0, 0.42];
    let boite = |cases: Vec<u16>| -> Boite {
        let total: f32 = cases.iter().map(|i| n[*i as usize] as f32).sum();
        let mut m = [0f32; 3];
        for i in &cases {
            for (a, v) in m.iter_mut().zip(moyenne(*i)) {
                *a += v * n[*i as usize] as f32 / total.max(1.0);
            }
        }
        let mut var = [0f32; 3];
        for i in &cases {
            for k in 0..3 {
                let d = (moyenne(*i)[k] - m[k]) * OEIL[k];
                var[k] += d * d * (n[*i as usize] as f32).powf(0.72);
            }
        }
        let axe = (0..3)
            .max_by(|a, b| var[*a].total_cmp(&var[*b]))
            .unwrap_or(1);
        Boite {
            cases,
            poids: var[axe],
            axe,
        }
    };
    let mut l_: Vec<Boite> = vec![boite(
        (0..32_768u32)
            .filter(|i| n[*i as usize] > 0)
            .map(|i| i as u16)
            .collect(),
    )];
    while l_.len() < COULEURS {
        let Some((i, _)) = l_
            .iter()
            .enumerate()
            .filter(|b| b.1.cases.len() > 1)
            .max_by(|a, b| a.1.poids.total_cmp(&b.1.poids))
        else {
            break;
        };
        let Boite { mut cases, axe, .. } = l_.swap_remove(i);
        cases.sort_by(|a, b| moyenne(*a)[axe].total_cmp(&moyenne(*b)[axe]));
        // Couper à la moyenne, pas au milieu : les couleurs rares gardent leur place.
        let total: f32 = cases.iter().map(|i| n[*i as usize] as f32).sum();
        let m: f32 = cases
            .iter()
            .map(|i| moyenne(*i)[axe] * n[*i as usize] as f32)
            .sum::<f32>()
            / total.max(1.0);
        let k = cases
            .iter()
            .position(|i| moyenne(*i)[axe] > m)
            .unwrap_or(cases.len() / 2)
            .clamp(1, cases.len() - 1);
        let droite = cases.split_off(k);
        l_.push(boite(cases));
        l_.push(boite(droite));
    }
    let mut palette = Vec::with_capacity(768);
    let mut centres: Vec<[i32; 3]> = Vec::with_capacity(COULEURS);
    for b in &l_ {
        let total: f32 = b.cases.iter().map(|i| n[*i as usize] as f32).sum();
        let mut m = [0f32; 3];
        for i in &b.cases {
            for (a, v) in m.iter_mut().zip(moyenne(*i)) {
                *a += v * n[*i as usize] as f32 / total.max(1.0);
            }
        }
        let c = m.map(|v| v.round().clamp(0.0, 255.0) as i32);
        centres.push(c);
        palette.extend(c.map(|v| v as u8));
    }
    // La plus proche, retenue par case de 6 bits.
    let mut table = vec![VIDE; 262_144];
    const TRAME: [i32; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
    for (i, c) in lues.iter().enumerate() {
        if *c == meme {
            indices[i] = VIDE;
            continue;
        }
        let d = (TRAME[(i / l % 4) * 4 + i % l % 4] * 2 - 15) / 3;
        let q = |v: u32| (v as i32 + d).clamp(0, 255);
        let (r, g, b) = (q(c >> 16), q(c >> 8 & 255), q(c & 255));
        let k = ((r >> 2) << 12 | (g >> 2) << 6 | b >> 2) as usize;
        if table[k] == VIDE {
            let e = |c: &[i32; 3]| {
                let (x, y, z) = (c[0] - r, c[1] - g, c[2] - b);
                x * x * 5 + y * y * 9 + z * z * 3
            };
            table[k] = (0..centres.len())
                .min_by_key(|i| e(&centres[*i]))
                .unwrap_or(0) as u8;
        }
        indices[i] = table[k];
    }
    palette
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::couleur::hex;

    fn relit(o: &[u8]) -> Vec<(u16, Pixels)> {
        let mut d = gif::DecodeOptions::new();
        d.set_color_output(gif::ColorOutput::RGBA);
        let mut d = d.read_info(o).unwrap();
        let mut toile = Pixels::uni(d.width() as u32, d.height() as u32, hex(0xFF00FF));
        let mut v = Vec::new();
        while let Some(f) = d.read_next_frame().unwrap() {
            for (i, c) in f.buffer.chunks(4).enumerate() {
                if c[3] == 255 {
                    let (x, y) = (
                        f.left as usize + i % f.width as usize,
                        f.top as usize + i / f.width as usize,
                    );
                    let o = (y * toile.l as usize + x) * 4;
                    toile.o[o..o + 4].copy_from_slice(&[c[2], c[1], c[0], 255]);
                }
            }
            v.push((f.delay, toile.clone()));
        }
        v
    }

    #[test]
    fn peu_de_couleurs_rien_n_est_perdu() {
        let a = Pixels::uni(120, 80, hex(0x336699));
        let mut b = a.clone();
        b.colle(&Pixels::uni(20, 10, hex(0xFFCC00)), 30, 40);
        let mut e = EcritGif::new(Vec::new(), 120, 80).unwrap();
        e.image(a.clone()).unwrap();
        e.attend(7);
        e.image(a.clone()).unwrap();
        e.attend(7);
        e.image(b.clone()).unwrap();
        e.attend(20);
        let v = relit(&e.finit().unwrap());
        assert_eq!(v.iter().map(|x| x.0).collect::<Vec<_>>(), [14, 20]);
        assert!(v[0].1.o == a.o && v[1].1.o == b.o);
    }

    #[test]
    fn un_degrade_reste_proche() {
        let mut p = Pixels::new(256, 200);
        for (i, c) in p.o.chunks_exact_mut(4).enumerate() {
            let (x, y) = (i % 256, i / 256);
            c.copy_from_slice(&[x as u8, (y * 255 / 200) as u8, (255 - x) as u8, 255]);
        }
        let mut e = EcritGif::new(Vec::new(), 256, 200).unwrap();
        e.image(p.clone()).unwrap();
        e.attend(5);
        let v = relit(&e.finit().unwrap());
        let ecart: u64 = v[0]
            .1
            .o
            .iter()
            .zip(&p.o)
            .map(|(a, b)| a.abs_diff(*b) as u64)
            .sum();
        let moyen = ecart as f32 / (256.0 * 200.0 * 3.0);
        assert!(moyen < 9.0, "{moyen}");
    }
}
