//! Fichier `.breezy` : l'image d'origine et ses annotations, dans une archive ZIP non compressée.

use super::formats;
use super::temps::{maintenant, Date};
use crate::pixels::Pixels;
use serde_json::Value;

pub const VERSION: u64 = 1;
pub const COTE_MAX: u32 = 16_384;
pub const PIXELS_MAX: u64 = 67_000_000;
pub const FICHIER_MAX: u64 = 256 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refus {
    Abime,
    PlusRecent,
    TropGros,
}

impl Refus {
    pub fn texte(self) -> &'static str {
        match self {
            Refus::Abime => "Le fichier est abîmé ou n'est pas une capture.",
            Refus::PlusRecent => "Fichier fait par une version plus récente de BreezyShot.",
            Refus::TropGros => "Ce fichier .breezy est trop grand.",
        }
    }
}

fn taille_bonne(l: u32, h: u32) -> bool {
    l > 0 && h > 0 && l <= COTE_MAX && h <= COTE_MAX && l as u64 * h as u64 <= PIXELS_MAX
}

pub fn ecrire(p: &Pixels, annotations: &Value) -> Result<Vec<u8>, String> {
    if !taille_bonne(p.l, p.h) {
        return Err("La capture est trop grande pour un fichier .breezy.".into());
    }
    let manifeste = serde_json::json!({
        "format": "breezy",
        "version": VERSION,
        "app": env!("CARGO_PKG_VERSION"),
        "largeur": p.l,
        "hauteur": p.h,
        "transparence": !p.opaque(),
        "cree": Date::de_ms(maintenant()).iso(),
    });
    Ok(archive(&[
        ("breezy.json", manifeste.to_string().as_bytes()),
        ("image.png", &formats::png(p, true)),
        ("annotations.json", annotations.to_string().as_bytes()),
    ]))
}

pub fn lire(o: &[u8]) -> Result<(Pixels, Value), Refus> {
    if o.len() as u64 > FICHIER_MAX {
        return Err(Refus::TropGros);
    }
    let e = desarchive(o).ok_or(Refus::Abime)?;
    let un = |nom: &str| {
        let mut i = e.iter().filter(|x| x.0 == nom);
        match (i.next(), i.next()) {
            (Some(x), None) => Ok(x.1),
            _ => Err(Refus::Abime),
        }
    };
    let m: Value = serde_json::from_slice(un("breezy.json")?).map_err(|_| Refus::Abime)?;
    if m["format"] != "breezy" {
        return Err(Refus::Abime);
    }
    match m["version"].as_u64() {
        Some(v) if v > VERSION => return Err(Refus::PlusRecent),
        Some(1..) => {}
        _ => return Err(Refus::Abime),
    }
    let image = un("image.png")?;
    if let Some(t) = image.get(16..24) {
        let n = |i: usize| u32::from_be_bytes([t[i], t[i + 1], t[i + 2], t[i + 3]]);
        if !taille_bonne(n(0), n(4)) {
            return Err(Refus::TropGros);
        }
    }
    let p = formats::lire_png(image).ok_or(Refus::Abime)?;
    let a: Value = serde_json::from_slice(un("annotations.json")?).map_err(|_| Refus::Abime)?;
    if !a.is_object() {
        return Err(Refus::Abime);
    }
    Ok((p, a))
}

// ------------------------------------------------------------ ZIP, entrées stockées

fn archive(entrees: &[(&str, &[u8])]) -> Vec<u8> {
    let mut o = Vec::with_capacity(entrees.iter().map(|e| e.1.len() + 200).sum());
    let mut c = Vec::new();
    for (nom, d) in entrees {
        let place = o.len() as u32;
        let mut commun = Vec::new();
        commun.extend_from_slice(&20u16.to_le_bytes());
        commun.extend_from_slice(&0x0800u16.to_le_bytes());
        commun.extend_from_slice(&0u16.to_le_bytes());
        commun.extend_from_slice(&0u16.to_le_bytes());
        commun.extend_from_slice(&0x0021u16.to_le_bytes());
        commun.extend_from_slice(&crc32fast::hash(d).to_le_bytes());
        commun.extend_from_slice(&(d.len() as u32).to_le_bytes());
        commun.extend_from_slice(&(d.len() as u32).to_le_bytes());
        commun.extend_from_slice(&(nom.len() as u16).to_le_bytes());
        commun.extend_from_slice(&0u16.to_le_bytes());
        o.extend_from_slice(b"PK\x03\x04");
        o.extend_from_slice(&commun);
        o.extend_from_slice(nom.as_bytes());
        o.extend_from_slice(d);
        c.extend_from_slice(b"PK\x01\x02");
        c.extend_from_slice(&20u16.to_le_bytes());
        c.extend_from_slice(&commun);
        c.extend_from_slice(&[0; 10]);
        c.extend_from_slice(&place.to_le_bytes());
        c.extend_from_slice(nom.as_bytes());
    }
    let (debut, taille, n) = (o.len() as u32, c.len() as u32, entrees.len() as u16);
    o.extend_from_slice(&c);
    o.extend_from_slice(b"PK\x05\x06\0\0\0\0");
    o.extend_from_slice(&n.to_le_bytes());
    o.extend_from_slice(&n.to_le_bytes());
    o.extend_from_slice(&taille.to_le_bytes());
    o.extend_from_slice(&debut.to_le_bytes());
    o.extend_from_slice(&[0, 0]);
    o
}

fn desarchive(o: &[u8]) -> Option<Vec<(String, &[u8])>> {
    let m16 =
        |i: usize| Some(u16::from_le_bytes(o.get(i..i.checked_add(2)?)?.try_into().ok()?) as usize);
    let m32 =
        |i: usize| Some(u32::from_le_bytes(o.get(i..i.checked_add(4)?)?.try_into().ok()?) as usize);
    let bas = o.len().checked_sub(22)?;
    let fin = (bas.saturating_sub(65_535)..=bas).rev().find(|&i| {
        o[i..].starts_with(b"PK\x05\x06") && m16(i + 20).is_some_and(|c| i + 22 + c == o.len())
    })?;
    let (n, mut p) = (m16(fin + 10)?, m32(fin + 16)?);
    if n > 64 {
        return None;
    }
    let mut v = Vec::new();
    for _ in 0..n {
        if o.get(p..p + 4)? != b"PK\x01\x02" {
            return None;
        }
        let (drapeaux, methode, crc, compresse, brut) = (
            m16(p + 8)?,
            m16(p + 10)?,
            m32(p + 16)?,
            m32(p + 20)?,
            m32(p + 24)?,
        );
        let (nom, extra, note, place) = (m16(p + 28)?, m16(p + 30)?, m16(p + 32)?, m32(p + 42)?);
        let titre = std::str::from_utf8(o.get(p + 46..p + 46 + nom)?)
            .ok()?
            .to_string();
        p += 46 + nom + extra + note;
        if o.get(place..place + 4)? != b"PK\x03\x04"
            || drapeaux & 1 != 0
            || methode != 0
            || compresse != brut
        {
            return None;
        }
        let debut = place + 30 + m16(place + 26)? + m16(place + 28)?;
        let d = o.get(debut..debut.checked_add(brut)?)?;
        if crc32fast::hash(d) as usize != crc {
            return None;
        }
        v.push((titre, d));
    }
    Some(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::couleur::hex;
    use serde_json::json;

    #[test]
    fn aller_retour() {
        let p = Pixels::uni(30, 20, hex(0x336699));
        let a = json!({"objets": [{"type": "numero"}]});
        let o = ecrire(&p, &a).unwrap();
        let (q, b) = lire(&o).unwrap();
        assert!(q.o == p.o && a == b);
        for i in (0..o.len()).step_by(7) {
            let mut x = o.clone();
            x[i] ^= 0x55;
            let _ = lire(&x);
            assert!(lire(&o[..i]).is_err());
        }
    }

    #[test]
    fn les_refus() {
        let p = formats::png(&Pixels::uni(3, 3, hex(0)), true);
        let f = |m: Value| {
            archive(&[
                ("breezy.json", m.to_string().as_bytes()),
                ("image.png", &p),
                ("annotations.json", b"{}"),
            ])
        };
        assert_eq!(
            lire(&f(json!({"format":"breezy","version":2}))).err(),
            Some(Refus::PlusRecent)
        );
        assert_eq!(
            lire(&f(json!({"format":"autre","version":1}))).err(),
            Some(Refus::Abime)
        );
        assert!(lire(&f(json!({"format":"breezy","version":1}))).is_ok());
        assert!(ecrire(&Pixels::new(1, COTE_MAX + 1), &json!({})).is_err());
        assert!(
            taille_bonne(3840, 16_383),
            "la plus longue page d'un écran 4K"
        );
        assert!(!taille_bonne(8192, 8192));
    }
}
