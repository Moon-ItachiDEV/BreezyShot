//! Dessin du document : le même à l'écran, à toute échelle, et dans l'image rendue.

use super::document::*;
use super::masques;
use crate::couleur::{hex, hexa, Couleur, Pinceau, BLANC, NOIR};
use crate::dessin::{Cmd, Encre, Filtre, Forme, Toile};
use crate::geo::{pt, rect, Affine, Rect, RectPx};
use crate::pixels::Image;
use crate::texte::{Famille, Mise, Polices, Style};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

pub const VOILE_PROJECTEUR: Couleur = hexa(0x080A10, 0.55);
const RAYON_PROJECTEUR: f32 = 8.0;
/// Part de la couleur dans l'encre d'un surligneur ; le reste est du blanc.
const SURLIGNEUR: f32 = 0.50;

/// Ce qui se calcule une fois par état d'un objet.
enum Prepare {
    Encre {
        encre: Arc<Encre>,
        ombres: Vec<(Arc<Encre>, f32)>,
    },
    Masque {
        image: Image,
        zone: RectPx,
    },
    Rien,
}

#[derive(Default)]
pub struct Rendus {
    garde: HashMap<usize, (Arc<Objet>, Prepare, u64)>,
    tour: u64,
}

impl Rendus {
    fn prepare(&mut self, o: &Arc<Objet>, base: &Image) -> &Prepare {
        let t = self.tour;
        let e = self
            .garde
            .entry(Arc::as_ptr(o) as usize)
            .or_insert_with(|| (o.clone(), prepare(o, base), t));
        e.2 = t;
        &e.1
    }
    /// L'image de fond a changé : les masques sont à refaire.
    pub fn oublie(&mut self) {
        self.garde.clear();
    }
}

fn prepare(o: &Objet, base: &Image) -> Prepare {
    match &o.corps {
        Corps::Masque {
            r,
            cache,
            force,
            graine,
        } => {
            let zone = masques::zone(r, base.l, base.h);
            if zone.vide() {
                return Prepare::Rien;
            }
            Prepare::Masque {
                image: masques::cache(base, zone, *cache, *force, *graine).partage(),
                zone,
            }
        }
        _ => {
            let Some(e) = o.encre(0.0) else {
                return Prepare::Rien;
            };
            let ombres = if matches!(o.corps, Corps::Surligneur(_)) {
                Vec::new()
            } else {
                // Trois passes de plus en plus larges : le fondu d'une ombre courte.
                [(5.0, 0.05), (3.0, 0.07), (1.2, 0.10)]
                    .into_iter()
                    .filter_map(|(plus, a)| o.encre(plus).map(|e| (Arc::new(e), a)))
                    .collect()
            };
            Prepare::Encre {
                encre: Arc::new(e),
                ombres,
            }
        }
    }
}

pub fn style_texte(taille: f32, gras: bool) -> Style {
    Style::de(taille, if gras { 700 } else { 500 }).ligne((taille * 1.2).round())
}

/// Marges d'une étiquette autour de son texte.
pub fn marges_etiquette(taille: f32) -> (f32, f32) {
    (taille * 0.42, taille * 0.18)
}

/// Mesure un texte : sa mise en page et la place qu'il prend.
pub fn mesure(f: &dyn Polices, o: &Objet) -> Option<(Rc<Mise>, (f32, f32))> {
    let Corps::Texte {
        texte,
        taille,
        gras,
        style,
        ..
    } = &o.corps
    else {
        return None;
    };
    let m = f.mettre(
        if texte.is_empty() { " " } else { texte },
        &style_texte(*taille, *gras),
        None,
    );
    let (l, h) = (m.l.max(taille * 0.3), m.h);
    let b = if *style == StyleTexte::Etiquette {
        let (mx, my) = marges_etiquette(*taille);
        (l + 2.0 * mx, h + 2.0 * my)
    } else {
        (l, h)
    };
    Some((m, b))
}

/// Pose dans chaque texte la place qu'il prend.
pub fn mesure_tout(doc: &mut Document, f: &dyn Polices) {
    for o in &mut doc.objets {
        if let Some((_, b)) = mesure(f, o) {
            pose_boite(o, b);
        }
    }
}
pub fn pose_boite(o: &mut Arc<Objet>, b: (f32, f32)) {
    if matches!(&o.corps, Corps::Texte { boite, .. } if *boite != b) {
        if let Corps::Texte { boite, .. } = &mut Arc::make_mut(o).corps {
            *boite = b;
        }
    }
}

/// Encre lisible sur une couleur.
fn sur(c: Couleur) -> Couleur {
    if 0.299 * c.r + 0.587 * c.v + 0.114 * c.b > 0.62 {
        hex(0x1A1A1A)
    } else {
        BLANC
    }
}

fn texte(t: &mut Toile, f: &dyn Polices, o: &Objet) {
    let Corps::Texte {
        en, taille, style, ..
    } = &o.corps
    else {
        return;
    };
    let Some((m, b)) = mesure(f, o) else { return };
    let c = o.couleur;
    match style {
        StyleTexte::Etiquette => {
            let (mx, my) = marges_etiquette(*taille);
            let r = rect(en.x, en.y, b.0, b.1);
            t.ombre(r, taille * 0.32, 8.0, 2.0, NOIR.alpha(0.22));
            t.arrondi(r, taille * 0.32, c);
            t.texte(&m, en.x + mx, en.y + my, sur(c));
        }
        StyleTexte::Contour => {
            let bord = if sur(c) == BLANC {
                BLANC.alpha(0.96)
            } else {
                hex(0x141414)
            };
            let e = (taille * 0.085).max(1.2);
            for i in 0..16 {
                let (s, k) = (i as f32 * std::f32::consts::TAU / 16.0).sin_cos();
                t.texte(&m, en.x + k * e, en.y + s * e, bord);
            }
            t.texte(&m, en.x, en.y, c);
        }
        StyleTexte::Simple => {
            for (d, a) in [(0.5, 0.10), (1.0, 0.10), (1.8, 0.07)] {
                let d = d * (taille / 28.0).max(0.6);
                t.texte(&m, en.x, en.y + d, NOIR.alpha(a));
                t.texte(&m, en.x + d * 0.5, en.y + d * 0.6, NOIR.alpha(a * 0.5));
                t.texte(&m, en.x - d * 0.5, en.y + d * 0.6, NOIR.alpha(a * 0.5));
            }
            t.texte(&m, en.x, en.y, c);
        }
    }
}

fn numero(t: &mut Toile, f: &dyn Polices, o: &Objet, n: usize) {
    let Corps::Numero { c, rayon, .. } = &o.corps else {
        return;
    };
    let (c, r) = (*c, *rayon);
    let b = Rect::autour(c, 2.0 * r, 2.0 * r);
    t.ombre(b, r, 7.0, 1.8, NOIR.alpha(0.32));
    t.disque(c, r, o.couleur);
    let e = (r * 0.13).max(1.5);
    t.cercle(c, r - e / 2.0, e, BLANC);
    let st =
        Style::de((r * if n > 9 { 0.92 } else { 1.08 }).round(), 700).famille(Famille::Chiffres);
    let m = f.mettre(&n.to_string(), &st, None);
    t.texte(&m, c.x - m.l / 2.0, c.y - m.h / 2.0, sur(o.couleur));
}

/// Peint l'image, ses masques, le voile des projecteurs et les annotations, en pixels de
/// l'image.
pub fn peindre(t: &mut Toile, f: &dyn Polices, doc: &Document, base: &Image, rendus: &mut Rendus) {
    let tout = rect(0.0, 0.0, doc.l as f32, doc.h as f32);
    let net = t.matrice().facteur() >= 1.99;
    t.image_de(
        base,
        None,
        tout,
        0.0,
        1.0,
        if net { Filtre::Net } else { Filtre::Fin },
    );
    annotations(t, f, doc, base, rendus);
}

fn annotations(t: &mut Toile, f: &dyn Polices, doc: &Document, base: &Image, rendus: &mut Rendus) {
    let tout = rect(0.0, 0.0, doc.l as f32, doc.h as f32);
    rendus.tour += 1;
    for o in doc.objets.iter() {
        if let Prepare::Masque { image, zone } = rendus.prepare(o, base) {
            t.image_de(image, None, zone.en_rect(), 0.0, 1.0, Filtre::Net);
        }
    }
    // Sous les annotations : la flèche et le mot qui expliquent restent vifs.
    voile(t, doc, tout);
    for o in doc.objets.iter() {
        let opaque = o.opacite > 0.995;
        match &o.corps {
            Corps::Masque { .. } | Corps::Projecteur { .. } => {}
            Corps::Texte { .. } | Corps::Numero { .. } => {
                if !opaque {
                    t.groupe(o.opacite, o.cadre().gonfle(24.0));
                }
                texte(t, f, o);
                numero(t, f, o, doc.numero(o.id));
                if !opaque {
                    t.fin_groupe();
                }
            }
            corps => {
                let Prepare::Encre { encre, ombres } = rendus.prepare(o, base) else {
                    continue;
                };
                if matches!(corps, Corps::Surligneur(_)) {
                    t.surligner(encre.clone(), BLANC.vers(o.couleur, SURLIGNEUR));
                    continue;
                }
                t.pousse(Affine::deplace(0.0, 1.2));
                for (e, a) in ombres {
                    t.remplir(Forme::Encre(e.clone()), NOIR.alpha(a * o.opacite));
                }
                t.retire();
                t.remplir(Forme::Encre(encre.clone()), o.couleur.alpha(o.opacite));
            }
        }
    }
    let (n, garde) = (rendus.tour, &mut rendus.garde);
    garde.retain(|_, v| v.2 + 2 >= n);
}

/// Tout s'assombrit, sauf la réunion des projecteurs.
fn voile(t: &mut Toile, doc: &Document, tout: Rect) {
    let trous: Vec<_> = doc
        .objets
        .iter()
        .filter_map(|o| match &o.corps {
            Corps::Projecteur { r, ovale } => Some(if *ovale {
                crate::chemin::Chemin::ellipse(*r)
            } else {
                crate::chemin::Chemin::arrondi(
                    *r,
                    [RAYON_PROJECTEUR.min(r.l / 2.0).min(r.h / 2.0); 4],
                )
            }),
            _ => None,
        })
        .map(|c| (c, 0.0))
        .collect();
    if !trous.is_empty() {
        let e = Encre {
            traces: vec![(crate::chemin::Chemin::arrondi(tout, [0.0; 4]), 0.0)],
            gommes: trous,
        };
        t.remplir(Forme::Encre(Arc::new(e)), VOILE_PROJECTEUR);
    }
}

/// Dégradé d'un fond, en diagonale de `r`.
pub fn pinceau_fond(f: &Fond, r: Rect) -> Pinceau {
    if f.uni {
        return f.couleur.into();
    }
    let (_, a, b) = DEGRADES[f.degrade.min(5) as usize];
    let c = r.centre();
    let d = (r.l + r.h) / 4.0;
    Pinceau::Lineaire {
        de: pt(c.x - d, c.y - d),
        a: pt(c.x + d, c.y + d),
        arrets: vec![(0.0, hex(a)), (1.0, hex(b))],
    }
}

/// Le fond et l'ombre de l'image posée dessus. Rend l'arrondi à donner à l'image.
pub fn peindre_fond(t: &mut Toile, doc: &Document) -> f32 {
    let Some(f) = doc.fond else { return 0.0 };
    let (r, k) = (doc.sortie(), doc.cadre().en_rect());
    let rayon = ARRONDIS_FOND[f.arrondi.min(2) as usize];
    t.remplir(r, pinceau_fond(&f, r));
    if f.ombre {
        t.ombre(k, rayon, 44.0, 16.0, hexa(0x080C18, 0.30));
        t.ombre(k, rayon, 8.0, 2.0, hexa(0x080C18, 0.18));
    }
    rayon
}

/// Les commandes qui font l'image rendue, et sa taille.
pub fn sortie(doc: &Document, base: &Image, f: &dyn Polices) -> (Vec<Cmd>, u32, u32) {
    let s = doc.sortie();
    let k = doc.cadre().en_rect();
    let mut t = Toile::new(1.0);
    t.pousse(Affine::deplace(-s.x, -s.y));
    let rayon = peindre_fond(&mut t, doc);
    t.clip(if rayon > 0.0 {
        Forme::Arrondi(k, rayon)
    } else {
        Forme::Rect(k)
    });
    let tout = rect(0.0, 0.0, doc.l as f32, doc.h as f32);
    t.image_de(base, None, tout, 0.0, 1.0, Filtre::Net);
    annotations(&mut t, f, doc, base, &mut Rendus::default());
    t.fin_clip();
    t.retire();
    (t.cmds, s.l.round() as u32, s.h.round() as u32)
}
