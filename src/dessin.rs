//! La toile : une liste de commandes de dessin, indépendante du système. Direct2D
//! l'exécute sous Windows, le rendu logiciel l'exécute pour les aperçus et les essais.

use crate::chemin::Chemin;
use crate::couleur::{Couleur, Pinceau};
use crate::geo::{pt, rect, Affine, Pt, Rect};
use crate::pixels::{masque_ombre, Image, Pixels};
use crate::texte::Mise;
use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

/// Texture qui vit déjà sur la carte graphique (écran figé) : aucun octet ne passe par ici.
pub struct Texture {
    pub id: u64,
    pub l: u32,
    pub h: u32,
    pub objet: Box<dyn Any + Send + Sync>,
}

#[derive(Clone)]
pub enum Img {
    Px(Image),
    Tex(Arc<Texture>),
}
impl From<Image> for Img {
    fn from(p: Image) -> Img {
        Img::Px(p)
    }
}
impl From<&Image> for Img {
    fn from(p: &Image) -> Img {
        Img::Px(p.clone())
    }
}
impl From<Arc<Texture>> for Img {
    fn from(t: Arc<Texture>) -> Img {
        Img::Tex(t)
    }
}
impl Img {
    pub fn dims(&self) -> (f32, f32) {
        match self {
            Img::Px(p) => (p.l as f32, p.h as f32),
            Img::Tex(t) => (t.l as f32, t.h as f32),
        }
    }
    pub fn id(&self) -> u64 {
        match self {
            Img::Px(p) => p.id,
            Img::Tex(t) => t.id,
        }
    }
}

/// Encre d'une annotation : la réunion de ses tracés, moins les passages de la gomme.
/// Largeur 0 : tracé plein ; sinon, un trait rond de cette largeur.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Encre {
    pub traces: Vec<(Chemin, f32)>,
    pub gommes: Vec<(Chemin, f32)>,
}

#[derive(Clone, Debug)]
pub enum Forme {
    Rect(Rect),
    Arrondi(Rect, f32),
    Ellipse(Rect),
    Chemin(Arc<Chemin>),
    Encre(Arc<Encre>),
}
impl From<Arc<Encre>> for Forme {
    fn from(e: Arc<Encre>) -> Forme {
        Forme::Encre(e)
    }
}
impl From<Rect> for Forme {
    fn from(r: Rect) -> Forme {
        Forme::Rect(r)
    }
}
impl From<Chemin> for Forme {
    fn from(c: Chemin) -> Forme {
        Forme::Chemin(Arc::new(c))
    }
}
impl From<Arc<Chemin>> for Forme {
    fn from(c: Arc<Chemin>) -> Forme {
        Forme::Chemin(c)
    }
}
impl Forme {
    pub fn cadre(&self) -> Rect {
        match self {
            Forme::Rect(r) | Forme::Arrondi(r, _) | Forme::Ellipse(r) => *r,
            Forme::Chemin(c) => c.cadre(),
            Forme::Encre(e) => e
                .traces
                .iter()
                .map(|(c, l)| c.cadre().gonfle(l / 2.0 + 0.01))
                .fold(Rect::default(), |a, b| a.union(&b)),
        }
    }
    pub fn en_chemin(&self) -> Chemin {
        match self {
            Forme::Rect(r) => Chemin::arrondi(*r, [0.0; 4]),
            Forme::Arrondi(r, k) => Chemin::arrondi(*r, [*k; 4]),
            Forme::Ellipse(r) => Chemin::ellipse(*r),
            Forme::Chemin(c) => (**c).clone(),
            Forme::Encre(e) => {
                let mut c = Chemin::new();
                e.traces.iter().for_each(|t| c.ajoute(&t.0));
                c
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Filtre {
    /// Au plus proche : agrandissements au pixel près.
    Net,
    Lisse,
    /// Réduction soignée (grande image dans une petite place).
    Fin,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Trait {
    pub ep: f32,
    pub rond: bool,
    /// Longueurs plein, vide… en unités de la toile.
    pub tirets: Vec<f32>,
    pub phase: f32,
}
impl Trait {
    pub fn de(ep: f32) -> Trait {
        Trait {
            ep,
            rond: true,
            tirets: Vec::new(),
            phase: 0.0,
        }
    }
    pub fn plat(ep: f32) -> Trait {
        Trait {
            rond: false,
            ..Trait::de(ep)
        }
    }
    pub fn pointille(ep: f32, plein: f32, vide: f32, phase: f32) -> Trait {
        Trait {
            tirets: vec![plein, vide],
            phase,
            ..Trait::de(ep)
        }
    }
}

#[derive(Clone)]
pub enum Cmd {
    /// Transformation absolue, de la toile vers les pixels.
    Matrice(Affine),
    Remplir(Forme, Pinceau),
    Tracer(Forme, Trait, Pinceau),
    /// Encre de surligneur : ce qui est dessous n'est jamais éclairci, le noir reste noir.
    Surligner(Forme, Couleur),
    Image {
        src: Img,
        de: Option<Rect>,
        vers: Rect,
        rayon: f32,
        opacite: f32,
        filtre: Filtre,
    },
    /// Neuf tranches : `bloc` pixels de bord gardés tels quels, le milieu étiré.
    Neuf {
        src: Image,
        bloc: f32,
        vers: Rect,
        k: f32,
    },
    Texte {
        mise: Rc<Mise>,
        en: Pt,
        pinceau: Pinceau,
    },
    Clip(Forme),
    FinClip,
    Groupe {
        opacite: f32,
        cadre: Rect,
    },
    FinGroupe,
    /// Verre dépoli : ce qui est déjà dessiné dessous, flouté.
    Verre {
        r: Rect,
        rayon: f32,
        sigma: f32,
    },
}

pub struct Toile {
    pub cmds: Vec<Cmd>,
    pub echelle: f32,
    m: Affine,
    pile: Vec<Affine>,
}

impl Toile {
    pub fn new(echelle: f32) -> Toile {
        let m = Affine::echelle(echelle);
        Toile {
            cmds: vec![Cmd::Matrice(m)],
            echelle,
            m,
            pile: Vec::new(),
        }
    }

    pub fn matrice(&self) -> Affine {
        self.m
    }

    pub fn pousse(&mut self, m: Affine) {
        self.pile.push(self.m);
        self.m = m.puis(self.m);
        self.cmds.push(Cmd::Matrice(self.m));
    }
    pub fn retire(&mut self) {
        if let Some(m) = self.pile.pop() {
            self.m = m;
            self.cmds.push(Cmd::Matrice(m));
        }
    }

    pub fn remplir(&mut self, f: impl Into<Forme>, p: impl Into<Pinceau>) {
        let p = p.into();
        if !p.invisible() {
            self.cmds.push(Cmd::Remplir(f.into(), p));
        }
    }
    pub fn surligner(&mut self, f: impl Into<Forme>, c: Couleur) {
        self.cmds.push(Cmd::Surligner(f.into(), c.opaque()));
    }
    pub fn arrondi(&mut self, r: Rect, rayon: f32, p: impl Into<Pinceau>) {
        let rayon = rayon.min(r.l / 2.0).min(r.h / 2.0).max(0.0);
        if !r.vide() {
            self.remplir(Forme::Arrondi(r, rayon), p);
        }
    }
    pub fn disque(&mut self, c: Pt, r: f32, p: impl Into<Pinceau>) {
        self.remplir(Forme::Ellipse(Rect::autour(c, 2.0 * r, 2.0 * r)), p);
    }
    /// Bord intérieur : le trait reste dans le rectangle.
    pub fn bord(&mut self, r: Rect, rayon: f32, ep: f32, p: impl Into<Pinceau>) {
        let p = p.into();
        if p.invisible() || r.vide() {
            return;
        }
        let i = r.reduit(ep / 2.0);
        let rayon = (rayon - ep / 2.0).min(i.l / 2.0).min(i.h / 2.0).max(0.0);
        self.cmds
            .push(Cmd::Tracer(Forme::Arrondi(i, rayon), Trait::plat(ep), p));
    }
    pub fn cercle(&mut self, c: Pt, r: f32, ep: f32, p: impl Into<Pinceau>) {
        self.tracer(
            Forme::Ellipse(Rect::autour(c, 2.0 * r, 2.0 * r)),
            Trait::de(ep),
            p,
        );
    }
    pub fn tracer(&mut self, f: impl Into<Forme>, t: Trait, p: impl Into<Pinceau>) {
        let p = p.into();
        if !p.invisible() && t.ep > 0.0 {
            self.cmds.push(Cmd::Tracer(f.into(), t, p));
        }
    }
    pub fn segment(&mut self, a: Pt, b: Pt, ep: f32, p: impl Into<Pinceau>) {
        self.tracer(Chemin::polyligne(&[a, b], false), Trait::de(ep), p);
    }

    pub fn image(&mut self, src: impl Into<Img>, vers: Rect, rayon: f32, opacite: f32) {
        self.image_de(src, None, vers, rayon, opacite, Filtre::Fin);
    }
    pub fn image_de(
        &mut self,
        src: impl Into<Img>,
        de: Option<Rect>,
        vers: Rect,
        rayon: f32,
        opacite: f32,
        filtre: Filtre,
    ) {
        if opacite > 0.001 && !vers.vide() {
            let rayon = rayon.min(vers.l / 2.0).min(vers.h / 2.0).max(0.0);
            self.cmds.push(Cmd::Image {
                src: src.into(),
                de,
                vers,
                rayon,
                opacite,
                filtre,
            });
        }
    }
    /// Remplit la place en gardant les proportions, le surplus coupé (`haut` : garde le haut).
    pub fn image_couvre(
        &mut self,
        src: impl Into<Img>,
        vers: Rect,
        rayon: f32,
        opacite: f32,
        haut: bool,
    ) {
        let src = src.into();
        let (l, h) = src.dims();
        if l <= 0.0 || h <= 0.0 || vers.vide() {
            return;
        }
        let k = (vers.l / l).max(vers.h / h);
        let (sl, sh) = (vers.l / k, vers.h / k);
        let y = if haut { 0.0 } else { (h - sh) / 2.0 };
        self.image_de(
            src,
            Some(rect((l - sl) / 2.0, y, sl, sh)),
            vers,
            rayon,
            opacite,
            Filtre::Fin,
        );
    }

    pub fn texte(&mut self, mise: &Rc<Mise>, x: f32, y: f32, p: impl Into<Pinceau>) {
        let p = p.into();
        if !p.invisible() && !mise.texte.is_empty() {
            self.cmds.push(Cmd::Texte {
                mise: mise.clone(),
                en: pt(x, y),
                pinceau: p,
            });
        }
    }

    pub fn clip(&mut self, f: impl Into<Forme>) {
        self.cmds.push(Cmd::Clip(f.into()));
    }
    pub fn fin_clip(&mut self) {
        self.cmds.push(Cmd::FinClip);
    }
    pub fn groupe(&mut self, opacite: f32, cadre: Rect) {
        self.cmds.push(Cmd::Groupe {
            opacite: opacite.clamp(0.0, 1.0),
            cadre,
        });
    }
    pub fn fin_groupe(&mut self) {
        self.cmds.push(Cmd::FinGroupe);
    }
    pub fn verre(&mut self, r: Rect, rayon: f32, sigma: f32) {
        self.cmds.push(Cmd::Verre { r, rayon, sigma });
    }

    /// Ombre portée d'un rectangle arrondi. `flou` : même sens que le CSS (deux sigmas).
    pub fn ombre(&mut self, r: Rect, rayon: f32, flou: f32, dy: f32, c: Couleur) {
        if c.a <= 0.002 || r.vide() {
            return;
        }
        let k = self.echelle;
        let sigma = (flou / 2.0 * k).max(0.3);
        let rayon = rayon.min(r.l / 2.0).min(r.h / 2.0);
        let rp = (rayon * k).round();
        // Place gardée de chaque côté : le coin et le fondu du flou vers l'intérieur.
        let bord = (rp + sigma * 3.0).ceil() + 1.0;
        let (lp, hp) = ((r.l * k).round().max(1.0), (r.h * k).round().max(1.0));
        let l = lp.min(bord * 2.0 + 1.0);
        let h = hp.min(bord * 2.0 + 1.0);
        let (img, marge) = ombre_gardee(l as usize, h as usize, rp, sigma, c);
        let m = marge as f32 / k;
        let vers = rect(r.x - m, r.y + dy - m, r.l + 2.0 * m, r.h + 2.0 * m);
        if l == lp && h == hp {
            self.cmds.push(Cmd::Image {
                src: Img::Px(img),
                de: None,
                vers,
                rayon: 0.0,
                opacite: 1.0,
                filtre: Filtre::Lisse,
            });
        } else {
            self.cmds.push(Cmd::Neuf {
                src: img,
                bloc: marge as f32 + bord,
                vers,
                k,
            });
        }
    }
}

type CleOmbre = (usize, usize, u32, u32, u32, u32);
/// L'image, sa marge et son dernier usage.
type Ombres = HashMap<CleOmbre, (Image, usize, u64)>;

thread_local! {
    static OMBRES: RefCell<(u64, Ombres)> = RefCell::default();
}

fn ombre_gardee(l: usize, h: usize, rayon: f32, sigma: f32, c: Couleur) -> (Image, usize) {
    let cle = (
        l,
        h,
        (rayon * 4.0) as u32,
        (sigma * 8.0) as u32,
        c.code(),
        (c.a * 255.0) as u32,
    );
    OMBRES.with(|o| {
        let mut o = o.borrow_mut();
        o.0 += 1;
        let t = o.0;
        if let Some((i, m, u)) = o.1.get_mut(&cle) {
            *u = t;
            return (i.clone(), *m);
        }
        if o.1.len() > 160 {
            // Les moins utilisées partent : une animation d'ombre n'emplit pas la mémoire.
            let mut ages: Vec<u64> = o.1.values().map(|v| v.2).collect();
            ages.sort_unstable();
            let seuil = ages[ages.len() / 2];
            o.1.retain(|_, v| v.2 > seuil);
        }
        let (p, m): (Pixels, usize) = masque_ombre(l, h, rayon, sigma, c);
        let i = p.partage();
        o.1.insert(cle, (i.clone(), m, t));
        (i, m)
    })
}

/// Les neuf couples (source, destination) d'une image à tranches.
pub fn tranches(src: &Pixels, bloc: f32, vers: Rect, k: f32) -> Vec<(Rect, Rect)> {
    let (l, h) = (src.l as f32, src.h as f32);
    let bx = bloc.min((l - 1.0) / 2.0).floor();
    let by = bloc.min((h - 1.0) / 2.0).floor();
    let xs = [0.0, bx, l - bx, l];
    let ys = [0.0, by, h - by, h];
    let dx = [
        vers.x,
        vers.x + bx / k,
        vers.droite() - bx / k,
        vers.droite(),
    ];
    let dy = [vers.y, vers.y + by / k, vers.bas() - by / k, vers.bas()];
    let mut s = Vec::with_capacity(9);
    for j in 0..3 {
        for i in 0..3 {
            let de = rect(xs[i], ys[j], xs[i + 1] - xs[i], ys[j + 1] - ys[j]);
            let a = rect(dx[i], dy[j], dx[i + 1] - dx[i], dy[j + 1] - dy[j]);
            if !de.vide() && !a.vide() {
                s.push((de, a));
            }
        }
    }
    s
}
