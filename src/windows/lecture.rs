//! Lire le texte d'une image avec Windows, et ses codes QR. Rien ne quitte le PC.

use super::Res;
use crate::app::{Lecture, LigneLue, Mot};
use crate::geo::{rect_px, RectPx};
use crate::pixels::Pixels;
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

/// Deux bandes voisines d'une image trop haute se recouvrent d'autant.
const RECOUVRE: i32 = 160;

pub fn lit(p: &Pixels) -> Result<Lecture, String> {
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }
    let codes = crate::qr::codes(p);
    match texte(p) {
        Ok(lignes) => Ok(Lecture { lignes, codes }),
        Err(_) if !codes.is_empty() => Ok(Lecture {
            lignes: Vec::new(),
            codes,
        }),
        Err(e) => {
            crate::journal::note(&format!("lecture {:08x}", e.code().0));
            Err("Windows n'a pas de langue de lecture installée.".into())
        }
    }
}

fn texte(p: &Pixels) -> Res<Vec<LigneLue>> {
    let moteur = OcrEngine::TryCreateFromUserProfileLanguages()?;
    let max = (OcrEngine::MaxImageDimension()? as f32).clamp(256.0, 10_000.0);
    // Le texte d'un écran est petit pour ce moteur : agrandi deux fois, il se lit mieux.
    let k = (max / p.l as f32).min(if p.l <= 1400 { 2.0 } else { 1.5 });
    let bande = ((max / k) as i32 - 1).max(RECOUVRE * 2);
    let h = p.h as i32;
    let mut lignes = Vec::new();
    let mut y = 0;
    loop {
        let bas = (y + bande).min(h);
        let r = rect_px(0, y, p.l as i32, bas - y);
        let morceau;
        let source = if r == p.cadre() {
            p
        } else {
            morceau = p.recadre(r);
            &morceau
        };
        let (haut_sur, bas_sur) = (
            if y == 0 { i32::MIN } else { y + RECOUVRE / 2 },
            if bas == h {
                i32::MAX
            } else {
                bas - RECOUVRE / 2
            },
        );
        for l in une(&moteur, source, k)? {
            let l = LigneLue {
                mots: l
                    .mots
                    .into_iter()
                    .map(|m| Mot {
                        r: m.r.decale(0, y),
                        ..m
                    })
                    .collect(),
            };
            let milieu = l
                .mots
                .iter()
                .map(|m| m.r)
                .reduce(|a, b| a.union(&b))
                .map(|r| r.y + r.h / 2)
                .unwrap_or(0);
            if (haut_sur..bas_sur).contains(&milieu) {
                lignes.push(l);
            }
        }
        if bas == h {
            return Ok(lignes);
        }
        y = bas - RECOUVRE;
    }
}

fn une(moteur: &OcrEngine, p: &Pixels, k: f32) -> Res<Vec<LigneLue>> {
    let (l, h) = (
        ((p.l as f32 * k) as u32).max(1),
        ((p.h as f32 * k) as u32).max(1),
    );
    // Sous quarante pixels de haut, le moteur ne cherche rien : du blanc autour l'aide.
    let grand = p.taille(l, h);
    let (kx, ky) = (l as f32 / p.l as f32, h as f32 / p.h as f32);
    let w = DataWriter::new()?;
    w.WriteBytes(&grand.o)?;
    let b = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
        &w.DetachBuffer()?,
        BitmapPixelFormat::Bgra8,
        l as i32,
        h as i32,
        BitmapAlphaMode::Premultiplied,
    )?;
    let r = moteur.RecognizeAsync(&b)?.join()?;
    let _ = b.Close();
    let mut v = Vec::new();
    for ligne in r.Lines()? {
        let mut mots = Vec::new();
        for m in ligne.Words()? {
            let c = m.BoundingRect()?;
            let (x, y) = (c.X / kx, c.Y / ky);
            mots.push(Mot {
                texte: m.Text()?.to_string_lossy(),
                r: RectPx {
                    x: x.floor() as i32,
                    y: y.floor() as i32,
                    l: (c.Width / kx).ceil() as i32,
                    h: (c.Height / ky).ceil() as i32,
                },
            });
        }
        v.push(LigneLue { mots });
    }
    Ok(v)
}
