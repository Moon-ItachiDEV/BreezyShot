//! Encodage et décodage d'images : PNG en parallèle, JPG, WebP, et le format du presse-papiers.

use super::reglages::FormatImage;
use crate::couleur::BLANC;
use crate::pixels::Pixels;
use miniz_oxide::deflate::core::{
    compress, create_comp_flags_from_zip_params, CompressorOxide, TDEFLFlush, TDEFLStatus,
};

pub const PIXELS_MAX: u64 = 134_000_000;

pub fn encode(p: &Pixels, f: FormatImage) -> Result<Vec<u8>, String> {
    let impossible = |_| "L'image est trop grande pour ce format.".to_string();
    match f {
        FormatImage::Png => Ok(png(p, false)),
        FormatImage::Jpg => jpg(p, 92).ok_or(()).map_err(impossible),
        FormatImage::Webp => webp(p).ok_or(()).map_err(impossible),
    }
}

/// PNG découpé en bandes, une par processeur. Sans transparence, en RVB (sauf `rgba` forcé,
/// ce que les anciennes versions attendent dans l'historique).
pub fn png(p: &Pixels, rgba: bool) -> Vec<u8> {
    let alpha = rgba || !p.opaque();
    let n = if alpha { 4 } else { 3 };
    let fils = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .clamp(1, 16);
    let mini = (1 << 20) / (p.l as usize * n).max(1) + 1;
    let hauteur = (p.h as usize).div_ceil(fils).max(mini);
    let bandes: Vec<(usize, usize)> = (0..(p.h as usize).div_ceil(hauteur))
        .map(|i| (i * hauteur, ((i + 1) * hauteur).min(p.h as usize)))
        .collect();
    let der = bandes.len().saturating_sub(1);
    let mut faites: Vec<(Vec<u8>, u32, usize)> = Vec::new();
    std::thread::scope(|s| {
        let t: Vec<_> = bandes
            .iter()
            .enumerate()
            .map(|(i, &(a, b))| s.spawn(move || bande(p, a, b, n, i == der)))
            .collect();
        faites = t
            .into_iter()
            .map(|t| t.join().unwrap_or_default())
            .collect();
    });
    let mut z = vec![0x78, 0x5E];
    let mut somme = 1u32;
    for (o, a, l) in &faites {
        z.extend_from_slice(o);
        somme = adler_suite(somme, *a, *l);
    }
    z.extend_from_slice(&somme.to_be_bytes());

    let mut o = Vec::with_capacity(z.len() + 80);
    o.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    let mut e = Vec::with_capacity(13);
    e.extend_from_slice(&p.l.to_be_bytes());
    e.extend_from_slice(&p.h.to_be_bytes());
    e.extend_from_slice(&[8, if alpha { 6 } else { 2 }, 0, 0, 0]);
    morceau(&mut o, b"IHDR", &e);
    morceau(&mut o, b"sRGB", &[0]);
    morceau(&mut o, b"IDAT", &z);
    morceau(&mut o, b"IEND", &[]);
    o
}

fn morceau(o: &mut Vec<u8>, nom: &[u8; 4], d: &[u8]) {
    o.extend_from_slice(&(d.len() as u32).to_be_bytes());
    let debut = o.len();
    o.extend_from_slice(nom);
    o.extend_from_slice(d);
    let c = crc32fast::hash(&o[debut..]);
    o.extend_from_slice(&c.to_be_bytes());
}

fn convertit(src: &[u8], n: usize, d: &mut [u8]) {
    if n == 3 {
        for (s, d) in src.chunks_exact(4).zip(d.chunks_exact_mut(3)) {
            d[0] = s[2];
            d[1] = s[1];
            d[2] = s[0];
        }
        return;
    }
    for (s, d) in src.chunks_exact(4).zip(d.chunks_exact_mut(4)) {
        let a = s[3] as u32;
        let droit = |x: u8| match a {
            255 => x,
            0 => 0,
            _ => ((x as u32 * 255 + a / 2) / a).min(255) as u8,
        };
        d.copy_from_slice(&[droit(s[2]), droit(s[1]), droit(s[0]), s[3]]);
    }
}

fn bande(p: &Pixels, y0: usize, y1: usize, n: usize, fin: bool) -> (Vec<u8>, u32, usize) {
    let pas = p.l as usize * n;
    let mut brut = Vec::with_capacity((pas + 1) * (y1 - y0));
    let mut avant = vec![0u8; pas];
    let mut ici = vec![0u8; pas];
    if y0 > 0 {
        convertit(p.ligne(y0 as u32 - 1), n, &mut avant);
    }
    let (mut gauche, mut haut) = (vec![0u8; pas], vec![0u8; pas]);
    let cout = |l: &[u8]| {
        l.iter()
            .map(|b| (*b as i8).unsigned_abs() as u64)
            .sum::<u64>()
    };
    for y in y0..y1 {
        convertit(p.ligne(y as u32), n, &mut ici);
        for ((d, a), b) in haut.iter_mut().zip(&ici).zip(&avant) {
            *d = a.wrapping_sub(*b);
        }
        let ch = cout(&haut);
        // Ligne identique à celle du dessus : rien à comparer.
        let (filtre, choix) = if ch == 0 {
            (2, &haut)
        } else {
            gauche[..n].copy_from_slice(&ici[..n]);
            for ((d, a), b) in gauche[n..].iter_mut().zip(&ici[n..]).zip(&ici) {
                *d = a.wrapping_sub(*b);
            }
            if cout(&gauche) < ch {
                (1, &gauche)
            } else {
                (2, &haut)
            }
        };
        brut.push(filtre);
        brut.extend_from_slice(choix);
        std::mem::swap(&mut avant, &mut ici);
    }
    let mut c = CompressorOxide::new(create_comp_flags_from_zip_params(4, 0, 0));
    let mut o = vec![0u8; brut.len() / 4 + 4096];
    let (mut lu, mut ecrit) = (0, 0);
    let fond = if fin {
        TDEFLFlush::Finish
    } else {
        TDEFLFlush::Sync
    };
    loop {
        let (etat, a, b) = compress(&mut c, &brut[lu..], &mut o[ecrit..], fond);
        lu += a;
        ecrit += b;
        let plein = ecrit == o.len();
        if etat == TDEFLStatus::Done || (!fin && lu == brut.len() && !plein) {
            break;
        }
        if plein {
            o.resize(o.len() * 2, 0);
        } else if a == 0 && b == 0 {
            break;
        }
    }
    o.truncate(ecrit);
    (o, adler(&brut), brut.len())
}

const MOD: u32 = 65_521;

fn adler(o: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for c in o.chunks(5552) {
        for v in c {
            a += *v as u32;
            b += a;
        }
        a %= MOD;
        b %= MOD;
    }
    (b << 16) | a
}

/// Somme de deux morceaux mis bout à bout.
fn adler_suite(un: u32, deux: u32, longueur: usize) -> u32 {
    let l = (longueur as u64 % MOD as u64) as u32;
    let (a1, b1, a2, b2) = (un & 0xFFFF, un >> 16, deux & 0xFFFF, deux >> 16);
    let a = (a1 + a2 + MOD - 1) % MOD;
    let b = ((b1 as u64 + b2 as u64 + l as u64 * a1 as u64 + MOD as u64 * MOD as u64 - l as u64)
        % MOD as u64) as u32;
    (b << 16) | a
}

/// Taille d'un PNG d'après son en-tête, sans le décoder.
pub fn taille_png(t: &[u8]) -> Option<(u32, u32)> {
    if t.len() < 24 || !t.starts_with(b"\x89PNG\r\n\x1a\n") || &t[12..16] != b"IHDR" {
        return None;
    }
    let m = |i: usize| u32::from_be_bytes([t[i], t[i + 1], t[i + 2], t[i + 3]]);
    (m(16) > 0 && m(20) > 0).then(|| (m(16), m(20)))
}

pub fn lire_png(o: &[u8]) -> Option<Pixels> {
    let limites = png::Limits {
        bytes: PIXELS_MAX as usize * 4,
    };
    let mut d = png::Decoder::new_with_limits(std::io::Cursor::new(o), limites);
    d.set_transformations(
        png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
    );
    let mut r = d.read_info().ok()?;
    let (l, h) = (r.info().width, r.info().height);
    if l == 0 || h == 0 || l as u64 * h as u64 > PIXELS_MAX {
        return None;
    }
    let mut b = vec![0; r.output_buffer_size()?];
    let i = r.next_frame(&mut b).ok()?;
    b.truncate(i.buffer_size());
    match i.color_type {
        png::ColorType::Rgba => Some(Pixels::de_rgba(l, h, b)),
        png::ColorType::GrayscaleAlpha => Some(Pixels::de_rgba(
            l,
            h,
            b.chunks_exact(2)
                .flat_map(|p| [p[0], p[0], p[0], p[1]])
                .collect(),
        )),
        _ => None,
    }
}

fn en_rvb(p: &Pixels) -> Vec<u8> {
    let plein;
    let p = if p.opaque() {
        p
    } else {
        plein = p.sur_fond(BLANC);
        &plein
    };
    p.o.chunks_exact(4)
        .flat_map(|p| [p[2], p[1], p[0]])
        .collect()
}

pub fn jpg(p: &Pixels, qualite: u8) -> Option<Vec<u8>> {
    let (l, h) = (u16::try_from(p.l).ok()?, u16::try_from(p.h).ok()?);
    let mut o = Vec::new();
    let mut e = jpeg_encoder::Encoder::new(&mut o, qualite);
    // Couleurs en pleine définition : le texte coloré reste net.
    e.set_sampling_factor(jpeg_encoder::SamplingFactor::F_1_1);
    e.encode(&en_rvb(p), l, h, jpeg_encoder::ColorType::Rgb)
        .ok()?;
    Some(o)
}

pub fn webp(p: &Pixels) -> Option<Vec<u8>> {
    if p.l > 16_383 || p.h > 16_383 {
        return None;
    }
    let mut o = Vec::new();
    let e = image_webp::WebPEncoder::new(&mut o);
    if p.opaque() {
        e.encode(&en_rvb(p), p.l, p.h, image_webp::ColorType::Rgb8)
            .ok()?;
    } else {
        e.encode(&p.rgba(), p.l, p.h, image_webp::ColorType::Rgba8)
            .ok()?;
    }
    Some(o)
}

/// CF_DIB : 32 bits, de bas en haut, posé sur du blanc.
pub fn dib(p: &Pixels) -> Vec<u8> {
    let taille = p.l as usize * p.h as usize * 4;
    let mut o = Vec::with_capacity(40 + taille);
    entete(&mut o, 40, p, 0);
    let plein;
    let p = if p.opaque() {
        p
    } else {
        plein = p.sur_fond(BLANC);
        &plein
    };
    for y in (0..p.h).rev() {
        o.extend_from_slice(p.ligne(y));
    }
    o
}

/// CF_DIBV5 : 32 bits avec transparence, alpha droit.
pub fn dibv5(p: &Pixels) -> Vec<u8> {
    let taille = p.l as usize * p.h as usize * 4;
    let mut o = Vec::with_capacity(124 + taille);
    entete(&mut o, 124, p, 3);
    for m in [0x00FF_0000u32, 0x0000_FF00, 0x0000_00FF, 0xFF00_0000] {
        o.extend_from_slice(&m.to_le_bytes());
    }
    o.extend_from_slice(&0x7352_4742u32.to_le_bytes()); // sRGB
    o.extend_from_slice(&[0; 48]);
    o.extend_from_slice(&4u32.to_le_bytes()); // rendu : images
    o.extend_from_slice(&[0; 12]);
    let mut ligne = vec![0u8; p.pas()];
    for y in (0..p.h).rev() {
        convertit(p.ligne(y), 4, &mut ligne);
        for q in ligne.chunks_exact_mut(4) {
            q.swap(0, 2);
        }
        o.extend_from_slice(&ligne);
    }
    o
}

fn entete(o: &mut Vec<u8>, taille: u32, p: &Pixels, compression: u32) {
    o.extend_from_slice(&taille.to_le_bytes());
    o.extend_from_slice(&(p.l as i32).to_le_bytes());
    o.extend_from_slice(&(p.h as i32).to_le_bytes());
    o.extend_from_slice(&1u16.to_le_bytes());
    o.extend_from_slice(&32u16.to_le_bytes());
    o.extend_from_slice(&compression.to_le_bytes());
    o.extend_from_slice(&(p.l * p.h * 4).to_le_bytes());
    o.extend_from_slice(&[0; 16]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::couleur::{hex, hexa};

    fn motif(l: u32, h: u32, alpha: bool) -> Pixels {
        let mut o = Vec::new();
        for y in 0..h {
            for x in 0..l {
                let a = if alpha && x < 3 { 0 } else { 255 };
                o.extend_from_slice(&[
                    (x * 7 + y) as u8,
                    (y * 3) as u8,
                    ((x / 8 + y / 8) % 2 * 200) as u8,
                    a,
                ]);
            }
        }
        Pixels::de_rgba(l, h, o)
    }

    #[test]
    fn png_aller_retour() {
        for (l, h, a) in [
            (1, 1, false),
            (640, 1700, false),
            (1000, 1300, true),
            (3, 5000, true),
        ] {
            let p = motif(l, h, a);
            for rgba in [false, true] {
                let o = png(&p, rgba);
                let q = lire_png(&o).expect("relu");
                assert!((q.l, q.h) == (l, h) && q.o == p.o, "{l}×{h}");
            }
        }
        assert!(lire_png(b"pas une image").is_none());
        let o = png(&motif(300, 300, false), false);
        assert!(lire_png(&o[..o.len() / 2]).is_none());
    }

    #[test]
    fn les_autres_formats() {
        let p = motif(320, 200, false);
        assert!(jpg(&p, 92).unwrap().starts_with(&[0xFF, 0xD8]));
        let w = webp(&p).unwrap();
        let mut d = image_webp::WebPDecoder::new(std::io::Cursor::new(&w)).unwrap();
        let mut b = vec![0; d.output_buffer_size().unwrap()];
        d.read_image(&mut b).unwrap();
        assert_eq!(b, en_rvb(&p));
        assert!(webp(&Pixels::new(16_384, 1)).is_none());
        assert!(jpg(&Pixels::new(65_536, 1), 92).is_none());
    }

    #[test]
    fn le_presse_papiers_est_a_l_envers() {
        let mut p = Pixels::uni(2, 2, hex(0xFF0000));
        p.colle(&Pixels::uni(2, 1, hexa(0x00FF00, 0.5)), 0, 0);
        let d = dib(&p);
        assert_eq!((d.len(), &d[40..44]), (56, &[0, 0, 255, 255][..]));
        assert_eq!(d[48 + 1], 255, "posé sur du blanc");
        let v = dibv5(&p);
        assert_eq!(v.len(), 124 + 16);
        assert_eq!(v[124 + 11], 128);
        assert!(v[124 + 9] >= 253);
    }
}
