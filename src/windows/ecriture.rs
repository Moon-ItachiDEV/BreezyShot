//! Texte par DirectWrite : mise en page, mesures, position du curseur.

use super::Res;
use crate::texte::{Aligne, Famille, Ligne, Mise, Polices, Style};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use windows::core::{w, PCWSTR};
use windows::Win32::Graphics::DirectWrite::*;

pub struct MiseNative(pub IDWriteTextLayout);

type Cle = (
    String,
    (Famille, u32, u16, bool, Aligne, u32, bool),
    Option<u32>,
);

/// Famille, corps, graisse, italique, alignement, interligne, une ligne.
type Format = (Famille, u32, u16, bool, Aligne, u32, bool);

pub struct Ecriture {
    usine: IDWriteFactory,
    points: RefCell<HashMap<u32, IDWriteInlineObject>>,
    formats: RefCell<HashMap<Format, IDWriteTextFormat>>,
    garde: RefCell<HashMap<Cle, Rc<Mise>>>,
    /// La police variable de Windows 11 est là.
    variable: bool,
    cascadia: bool,
}

impl Ecriture {
    pub fn new() -> Res<Ecriture> {
        unsafe {
            let usine: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let mut c = None;
            usine.GetSystemFontCollection(&mut c, false)?;
            let existe = |nom: PCWSTR| {
                c.as_ref().is_some_and(|c| {
                    let (mut i, mut oui) = (0, Default::default());
                    c.FindFamilyName(nom, &mut i, &mut oui).is_ok() && oui.as_bool()
                })
            };
            Ok(Ecriture {
                variable: existe(w!("Segoe UI Variable Text")),
                cascadia: existe(w!("Cascadia Mono")),
                usine,
                points: RefCell::default(),
                formats: RefCell::default(),
                garde: RefCell::default(),
            })
        }
    }

    fn famille(&self, s: &Style) -> PCWSTR {
        match s.famille {
            Famille::Interface | Famille::Chiffres if self.variable => {
                if s.corps < 12.5 {
                    w!("Segoe UI Variable Small")
                } else if s.corps < 21.0 {
                    w!("Segoe UI Variable Text")
                } else {
                    w!("Segoe UI Variable Display")
                }
            }
            Famille::Interface | Famille::Chiffres => w!("Segoe UI"),
            Famille::Mono if self.cascadia => w!("Cascadia Mono"),
            Famille::Mono => w!("Consolas"),
            Famille::Serif => w!("Georgia"),
            Famille::Main => w!("Segoe Print"),
        }
    }

    fn format(&self, s: &Style) -> Res<IDWriteTextFormat> {
        if let Some(f) = self.formats.borrow().get(&s.cle()) {
            return Ok(f.clone());
        }
        unsafe {
            let f = self.usine.CreateTextFormat(
                self.famille(s),
                None,
                DWRITE_FONT_WEIGHT(s.graisse as i32),
                if s.italique {
                    DWRITE_FONT_STYLE_ITALIC
                } else {
                    DWRITE_FONT_STYLE_NORMAL
                },
                DWRITE_FONT_STRETCH_NORMAL,
                s.corps,
                w!("fr-FR"),
            )?;
            // Hauteurs fixes : un caractère d'une autre police ne décale pas la ligne.
            let naturelle = s.corps * 1.33;
            let h = if s.ligne > 0.0 { s.ligne } else { naturelle };
            f.SetLineSpacing(
                DWRITE_LINE_SPACING_METHOD_UNIFORM,
                h,
                (h - naturelle) / 2.0 + s.corps * 1.079,
            )?;
            f.SetTextAlignment(match s.aligne {
                Aligne::Gauche => DWRITE_TEXT_ALIGNMENT_LEADING,
                Aligne::Centre => DWRITE_TEXT_ALIGNMENT_CENTER,
                Aligne::Droite => DWRITE_TEXT_ALIGNMENT_TRAILING,
            })?;
            if s.coupe {
                f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            }
            self.formats.borrow_mut().insert(s.cle(), f.clone());
            Ok(f)
        }
    }

    fn compose(&self, texte: &str, s: &Style, largeur: Option<f32>) -> Res<Mise> {
        unsafe {
            let f = self.format(s)?;
            let t: Vec<u16> = texte.encode_utf16().collect();
            const TRES_LARGE: f32 = 60_000.0;
            let boite = largeur.unwrap_or(TRES_LARGE);
            let c = self.usine.CreateTextLayout(&t, &f, boite, TRES_LARGE)?;
            if largeur.is_none() {
                c.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            }
            if s.famille == Famille::Chiffres {
                let y = self.usine.CreateTypography()?;
                y.AddFontFeature(DWRITE_FONT_FEATURE {
                    nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES,
                    parameter: 1,
                })?;
                c.SetTypography(
                    &y,
                    DWRITE_TEXT_RANGE {
                        startPosition: 0,
                        length: t.len() as u32,
                    },
                )?;
            }
            if s.coupe {
                let cle = (s.corps * 64.0) as u32 ^ ((s.graisse as u32) << 16);
                let deja = self.points.borrow().get(&cle).cloned();
                let p = match deja {
                    Some(p) => p,
                    None => {
                        let p = self.usine.CreateEllipsisTrimmingSign(&f)?;
                        self.points.borrow_mut().insert(cle, p.clone());
                        p
                    }
                };
                let r = DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    delimiter: 0,
                    delimiterCount: 0,
                };
                c.SetTrimming(&r, &p)?;
            }
            let mut m = DWRITE_TEXT_METRICS::default();
            c.GetMetrics(&mut m)?;
            let large = m.width;
            if largeur.is_none() && s.aligne != Aligne::Gauche {
                c.SetMaxWidth(large.max(0.01))?;
            }
            let boite = largeur.unwrap_or(large);

            // Passage des unités UTF-16 de Windows aux octets du texte.
            let mut octets = Vec::with_capacity(t.len() + 1);
            for (o, ch) in texte.char_indices() {
                for _ in 0..ch.len_utf16() {
                    octets.push(o);
                }
            }
            octets.push(texte.len());
            let octet = |i: usize| octets[i.min(octets.len() - 1)];

            let mut n = 0;
            let _ = c.GetLineMetrics(None, &mut n);
            let mut lm = vec![DWRITE_LINE_METRICS::default(); n as usize];
            c.GetLineMetrics(Some(&mut lm), &mut n)?;
            let mut n = 0;
            let _ = c.GetClusterMetrics(None, &mut n);
            let mut cm = vec![DWRITE_CLUSTER_METRICS::default(); n as usize];
            if n > 0 {
                c.GetClusterMetrics(Some(&mut cm), &mut n)?;
            }
            let (mut u, mut g, mut y) = (0usize, 0usize, 0.0f32);
            let mut lignes = Vec::with_capacity(lm.len());
            for l in &lm {
                let fin = u + l.length as usize;
                let visible = fin - l.newlineLength as usize;
                let sans_blanc = fin - l.trailingWhitespaceLength as usize;
                let (mut x, mut l_nette) = (0.0f32, 0.0f32);
                let mut bornes = Vec::new();
                let mut k = u;
                while g < cm.len() && k < fin {
                    if k < visible {
                        bornes.push((octet(k), x));
                        x += cm[g].width;
                    }
                    k += cm[g].length as usize;
                    if k <= sans_blanc {
                        l_nette = x;
                    }
                    g += 1;
                }
                bornes.push((octet(visible), x));
                let x0 = match s.aligne {
                    Aligne::Gauche => 0.0,
                    Aligne::Centre => (boite - l_nette) / 2.0,
                    Aligne::Droite => boite - l_nette,
                };
                for b in &mut bornes {
                    b.1 += x0;
                }
                lignes.push(Ligne {
                    debut: octet(u),
                    fin: octet(fin),
                    x: x0,
                    y,
                    l: l_nette,
                    h: l.height,
                    base: l.baseline,
                    bornes,
                });
                y += l.height;
                u = fin;
            }
            Ok(Mise {
                texte: texte.into(),
                style: *s,
                l: large,
                h: m.height,
                lignes,
                natif: Box::new(MiseNative(c)),
            })
        }
    }
}

impl Polices for Ecriture {
    fn mettre(&self, texte: &str, s: &Style, largeur: Option<f32>) -> Rc<Mise> {
        let cle = (
            texte.to_string(),
            s.cle(),
            largeur.map(|l| (l * 16.0) as u32),
        );
        if let Some(m) = self.garde.borrow().get(&cle) {
            return m.clone();
        }
        let m = Rc::new(
            self.compose(texte, s, largeur.map(|l| (l * 16.0).floor() / 16.0))
                .unwrap_or_else(|_| Mise {
                    texte: texte.into(),
                    style: *s,
                    l: 0.0,
                    h: s.corps * 1.33,
                    lignes: Vec::new(),
                    natif: Box::new(()),
                }),
        );
        let mut g = self.garde.borrow_mut();
        if g.len() > 3000 {
            g.clear();
        }
        g.insert(cle, m.clone());
        m
    }
}
