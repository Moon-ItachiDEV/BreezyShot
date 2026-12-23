//! Exécute la liste de dessin avec Direct2D. Images, tracés et traits préparés restent
//! d'une image à l'autre ; ce qui ne sert plus s'en va.

use super::ecriture::MiseNative;
use super::gpu::Gpu;
use super::Res;
use crate::chemin::{Chemin, Pas};
use crate::couleur::{Couleur, Pinceau};
use crate::dessin::{tranches, Cmd, Encre, Filtre, Forme, Img, Trait};
use crate::geo::{pt, rect, Affine, Pt, Rect};
use crate::pixels::Pixels;
use std::collections::HashMap;
use std::sync::Arc;
use windows::core::Interface;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Dxgi::IDXGISurface;
use windows_numerics::{Matrix3x2, Vector2};

type CleTrait = (bool, u32, Vec<u32>);

pub struct Peintre {
    pub dc: ID2D1DeviceContext,
    usine: ID2D1Factory1,
    encre: ID2D1SolidColorBrush,
    images: HashMap<u64, (ID2D1Bitmap1, u64)>,
    traces: HashMap<usize, (Arc<Chemin>, ID2D1PathGeometry1, u64)>,
    /// Le contour, et l'épaisseur du trait s'il reste à tracer.
    encres: HashMap<usize, (Arc<Encre>, ID2D1PathGeometry1, u64, f32)>,
    /// Déplacement de toute la toile, pour rendre une grande image par morceaux.
    decal: Affine,
    traits: HashMap<CleTrait, ID2D1StrokeStyle1>,
    tour: u64,
    cote_max: u32,
}

#[derive(Clone, Copy, PartialEq)]
enum Pile {
    Rect,
    Couche,
}

fn r2(r: &Rect) -> D2D_RECT_F {
    D2D_RECT_F {
        left: r.x,
        top: r.y,
        right: r.droite(),
        bottom: r.bas(),
    }
}
fn v2(p: Pt) -> Vector2 {
    Vector2 { X: p.x, Y: p.y }
}
fn c4(c: Couleur) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: c.r,
        g: c.v,
        b: c.b,
        a: c.a,
    }
}
fn m3(m: &Affine) -> Matrix3x2 {
    Matrix3x2 {
        M11: m.a,
        M12: m.b,
        M21: m.c,
        M22: m.d,
        M31: m.e,
        M32: m.f,
    }
}
fn arrondi(r: &Rect, k: f32) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT {
        rect: r2(r),
        radiusX: k,
        radiusY: k,
    }
}
fn ellipse(r: &Rect) -> D2D1_ELLIPSE {
    D2D1_ELLIPSE {
        point: v2(r.centre()),
        radiusX: r.l / 2.0,
        radiusY: r.h / 2.0,
    }
}

pub fn format_px() -> D2D1_PIXEL_FORMAT {
    D2D1_PIXEL_FORMAT {
        format: DXGI_FORMAT_B8G8R8A8_UNORM,
        alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
    }
}

impl Peintre {
    pub fn new(g: &Gpu) -> Res<Peintre> {
        unsafe {
            let dc = g
                .d2d
                .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            dc.SetDpi(96.0, 96.0);
            dc.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let encre = dc.CreateSolidColorBrush(&D2D1_COLOR_F::default(), None)?;
            let cote_max = dc.GetMaximumBitmapSize();
            Ok(Peintre {
                dc,
                usine: g.d2d_usine.clone(),
                encre,
                images: HashMap::new(),
                traces: HashMap::new(),
                encres: HashMap::new(),
                decal: Affine::ID,
                traits: HashMap::new(),
                tour: 0,
                cote_max,
            })
        }
    }

    /// Oublie ce qui n'a pas servi depuis `n` images.
    pub fn range(&mut self, n: u64) {
        let t = self.tour;
        self.images.retain(|_, v| v.1 + n >= t);
        self.traces.retain(|_, v| v.2 + n >= t);
        self.encres.retain(|_, v| v.2 + n >= t);
    }

    fn image(&mut self, i: &Img) -> Res<ID2D1Bitmap1> {
        let id = i.id();
        let t = self.tour;
        if let Some(b) = self.images.get_mut(&id) {
            b.1 = t;
            return Ok(b.0.clone());
        }
        let p = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: format_px(),
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        };
        let b = unsafe {
            match i {
                Img::Px(px) => {
                    let mut px: &Pixels = px;
                    let reduite;
                    if px.l.max(px.h) > self.cote_max {
                        let k = self.cote_max as f32 / px.l.max(px.h) as f32;
                        reduite = px.taille(
                            ((px.l as f32 * k) as u32).max(1),
                            ((px.h as f32 * k) as u32).max(1),
                        );
                        px = &reduite;
                    }
                    let s = D2D_SIZE_U {
                        width: px.l,
                        height: px.h,
                    };
                    self.dc
                        .CreateBitmap(s, Some(px.o.as_ptr().cast()), px.pas() as u32, &p)?
                }
                Img::Tex(t) => {
                    let tex = t
                        .objet
                        .downcast_ref::<super::gel::Ecran3d>()
                        .ok_or_else(windows::core::Error::empty)?;
                    let s: IDXGISurface = tex.0.cast::<ID3D11Texture2D>()?.cast()?;
                    // L'écran n'a pas de transparence : son quatrième octet ne veut rien dire.
                    let p = D2D1_BITMAP_PROPERTIES1 {
                        pixelFormat: D2D1_PIXEL_FORMAT {
                            format: DXGI_FORMAT_B8G8R8A8_UNORM,
                            alphaMode: D2D1_ALPHA_MODE_IGNORE,
                        },
                        ..p
                    };
                    self.dc.CreateBitmapFromDxgiSurface(&s, Some(&p))?
                }
            }
        };
        self.images.insert(id, (b.clone(), t));
        Ok(b)
    }

    fn construit(&self, c: &Chemin) -> Res<ID2D1PathGeometry1> {
        unsafe {
            let g = self.usine.CreatePathGeometry()?;
            let s = g.Open()?;
            s.SetFillMode(D2D1_FILL_MODE_WINDING);
            let mut ouvert = false;
            for p in &c.pas {
                match *p {
                    Pas::M(a) => {
                        if ouvert {
                            s.EndFigure(D2D1_FIGURE_END_OPEN);
                        }
                        s.BeginFigure(v2(a), D2D1_FIGURE_BEGIN_FILLED);
                        ouvert = true;
                    }
                    _ if !ouvert => {}
                    Pas::L(a) => s.AddLine(v2(a)),
                    Pas::Q(a, b) => s.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                        point1: v2(a),
                        point2: v2(b),
                    }),
                    Pas::C(a, b, d) => s.AddBezier(&D2D1_BEZIER_SEGMENT {
                        point1: v2(a),
                        point2: v2(b),
                        point3: v2(d),
                    }),
                    Pas::Z => {
                        s.EndFigure(D2D1_FIGURE_END_CLOSED);
                        ouvert = false;
                    }
                }
            }
            if ouvert {
                s.EndFigure(D2D1_FIGURE_END_OPEN);
            }
            s.Close()?;
            Ok(g)
        }
    }

    fn trace(&mut self, c: &Arc<Chemin>) -> Res<ID2D1PathGeometry1> {
        let cle = Arc::as_ptr(c) as usize;
        let t = self.tour;
        if let Some(g) = self.traces.get_mut(&cle) {
            g.2 = t;
            return Ok(g.1.clone());
        }
        let g = self.construit(c)?;
        // Un tracé que personne d'autre ne tient ne resservira pas.
        if Arc::strong_count(c) > 1 {
            self.traces.insert(cle, (c.clone(), g.clone(), t));
        }
        Ok(g)
    }

    /// Réunit des tracés (pleins ou au trait) en un seul contour.
    fn reunit(&mut self, l: &[(Chemin, f32)]) -> Res<Option<ID2D1PathGeometry1>> {
        const FINESSE: f32 = 0.05;
        let mut tout: Option<ID2D1PathGeometry1> = None;
        for (c, large) in l {
            let mut g = self.construit(c)?;
            unsafe {
                if *large > 0.0 {
                    let s = self
                        .trait_(&Trait::de(*large))?
                        .map(|s| s.cast::<ID2D1StrokeStyle>())
                        .transpose()?;
                    let e = self.usine.CreatePathGeometry()?;
                    let sink = e.Open()?;
                    g.Widen(*large, s.as_ref(), None, FINESSE, &sink)?;
                    sink.Close()?;
                    g = e;
                }
                tout = Some(match tout {
                    None => g,
                    Some(t) => self.combine(&t, &g, D2D1_COMBINE_MODE_UNION, FINESSE)?,
                });
            }
        }
        Ok(tout)
    }

    fn combine(
        &self,
        a: &ID2D1PathGeometry1,
        b: &ID2D1PathGeometry1,
        mode: D2D1_COMBINE_MODE,
        finesse: f32,
    ) -> Res<ID2D1PathGeometry1> {
        unsafe {
            let r = self.usine.CreatePathGeometry()?;
            let s = r.Open()?;
            a.CombineWithGeometry(b, mode, None, finesse, &s)?;
            s.Close()?;
            Ok(r)
        }
    }

    fn encre(&mut self, e: &Arc<Encre>) -> Res<(ID2D1PathGeometry1, f32)> {
        let cle = Arc::as_ptr(e) as usize;
        let t = self.tour;
        if let Some(g) = self.encres.get_mut(&cle) {
            g.2 = t;
            return Ok((g.1.clone(), g.3));
        }
        let (g, trait_) = match (&e.traces[..], &e.gommes[..]) {
            // Un seul tracé intact : la carte graphique l'épaissit elle-même.
            ([(c, large)], []) => (self.construit(c)?, *large),
            _ => {
                let mut g = self
                    .reunit(&e.traces)?
                    .ok_or_else(windows::core::Error::empty)?;
                if let Some(s) = self.reunit(&e.gommes)? {
                    g = self.combine(&g, &s, D2D1_COMBINE_MODE_EXCLUDE, 0.05)?;
                }
                (g, 0.0)
            }
        };
        if Arc::strong_count(e) > 1 {
            self.encres.insert(cle, (e.clone(), g.clone(), t, trait_));
        }
        Ok((g, trait_))
    }

    fn remplit_encre(&mut self, e: &Arc<Encre>, p: &Pinceau) -> Res<()> {
        let (g, trait_) = self.encre(e)?;
        let s: Option<ID2D1StrokeStyle> = match trait_ {
            0.0 => None,
            t => self.trait_(&Trait::de(t))?.map(|s| s.cast()).transpose()?,
        };
        let b = self.pinceau(p)?;
        unsafe {
            if trait_ > 0.0 {
                self.dc.DrawGeometry(&g, &b, trait_, s.as_ref());
            } else {
                self.dc.FillGeometry(&g, &b, None);
            }
        }
        Ok(())
    }

    fn geometrie(&mut self, f: &Forme) -> Res<ID2D1Geometry> {
        unsafe {
            Ok(match f {
                Forme::Rect(r) => self.usine.CreateRectangleGeometry(&r2(r))?.cast()?,
                Forme::Arrondi(r, k) => self
                    .usine
                    .CreateRoundedRectangleGeometry(&arrondi(r, *k))?
                    .cast()?,
                Forme::Ellipse(r) => self.usine.CreateEllipseGeometry(&ellipse(r))?.cast()?,
                Forme::Chemin(c) => self.trace(c)?.cast()?,
                Forme::Encre(e) => match self.encre(e)? {
                    (g, 0.0) => g.cast()?,
                    _ => self
                        .reunit(&e.traces)?
                        .ok_or_else(windows::core::Error::empty)?
                        .cast()?,
                },
            })
        }
    }

    fn pinceau(&self, p: &Pinceau) -> Res<ID2D1Brush> {
        let arrets = |s: &[(f32, Couleur)]| -> Res<ID2D1GradientStopCollection> {
            let s: Vec<_> = s
                .iter()
                .map(|(p, c)| D2D1_GRADIENT_STOP {
                    position: *p,
                    color: c4(*c),
                })
                .collect();
            unsafe {
                Ok(self
                    .dc
                    .cast::<ID2D1RenderTarget>()?
                    .CreateGradientStopCollection(&s, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?)
            }
        };
        unsafe {
            Ok(match p {
                Pinceau::Uni(c) => {
                    self.encre.SetColor(&c4(*c));
                    self.encre.cast()?
                }
                Pinceau::Lineaire { de, a, arrets: s } => {
                    let p = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                        startPoint: v2(*de),
                        endPoint: v2(*a),
                    };
                    self.dc
                        .CreateLinearGradientBrush(&p, None, &arrets(s)?)?
                        .cast()?
                }
                Pinceau::Radial { c, r, arrets: s } => {
                    let p = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                        center: v2(*c),
                        gradientOriginOffset: Vector2 { X: 0.0, Y: 0.0 },
                        radiusX: *r,
                        radiusY: *r,
                    };
                    self.dc
                        .CreateRadialGradientBrush(&p, None, &arrets(s)?)?
                        .cast()?
                }
            })
        }
    }

    fn trait_(&mut self, t: &Trait) -> Res<Option<ID2D1StrokeStyle1>> {
        if !t.rond && t.tirets.is_empty() {
            return Ok(None);
        }
        let ep = t.ep.max(0.01);
        let cle = (
            t.rond,
            t.phase.to_bits(),
            t.tirets
                .iter()
                .map(|v| (v / ep).to_bits())
                .collect::<Vec<_>>(),
        );
        if let Some(s) = self.traits.get(&cle) {
            return Ok(Some(s.clone()));
        }
        let (cap, join) = if t.rond {
            (D2D1_CAP_STYLE_ROUND, D2D1_LINE_JOIN_ROUND)
        } else {
            (D2D1_CAP_STYLE_FLAT, D2D1_LINE_JOIN_MITER)
        };
        let p = D2D1_STROKE_STYLE_PROPERTIES1 {
            startCap: cap,
            endCap: cap,
            dashCap: cap,
            lineJoin: join,
            miterLimit: 4.0,
            dashStyle: if t.tirets.is_empty() {
                D2D1_DASH_STYLE_SOLID
            } else {
                D2D1_DASH_STYLE_CUSTOM
            },
            dashOffset: t.phase / ep,
            transformType: D2D1_STROKE_TRANSFORM_TYPE_NORMAL,
        };
        let tirets: Vec<f32> = t.tirets.iter().map(|v| v / ep).collect();
        let s = unsafe {
            self.usine
                .CreateStrokeStyle(&p, (!tirets.is_empty()).then_some(&tirets[..]))?
        };
        if self.traits.len() > 200 {
            self.traits.clear();
        }
        self.traits.insert(cle, s.clone());
        Ok(Some(s))
    }

    fn couche(&self, opacite: f32, cadre: D2D_RECT_F, masque: Option<&ID2D1Geometry>) {
        let mut p = D2D1_LAYER_PARAMETERS1 {
            contentBounds: cadre,
            geometricMask: std::mem::ManuallyDrop::new(masque.cloned()),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: m3(&Affine::ID),
            opacity: opacite,
            opacityBrush: std::mem::ManuallyDrop::new(None),
            layerOptions: D2D1_LAYER_OPTIONS1_NONE,
        };
        unsafe {
            self.dc.PushLayer(&p, None);
            std::mem::ManuallyDrop::drop(&mut p.geometricMask);
        }
    }

    pub fn peindre(&mut self, cmds: &[Cmd]) -> Res<()> {
        self.tour += 1;
        let mut pile: Vec<Pile> = Vec::new();
        let mut m = self.decal;
        unsafe { self.dc.SetTransform(&m3(&m)) };
        let r = self.suite(cmds, &mut pile, &mut m);
        // Quoi qu'il arrive, ce qui a été ouvert se referme.
        while let Some(p) = pile.pop() {
            self.depile(p);
        }
        unsafe { self.dc.SetTransform(&m3(&Affine::ID)) };
        r
    }

    fn depile(&self, p: Pile) {
        unsafe {
            match p {
                Pile::Rect => self.dc.PopAxisAlignedClip(),
                Pile::Couche => self.dc.PopLayer(),
            }
        }
    }

    fn suite(&mut self, cmds: &[Cmd], pile: &mut Vec<Pile>, m: &mut Affine) -> Res<()> {
        let infini = D2D_RECT_F {
            left: -1e6,
            top: -1e6,
            right: 1e6,
            bottom: 1e6,
        };
        for c in cmds {
            unsafe {
                match c {
                    Cmd::Matrice(n) => {
                        *m = n.puis(self.decal);
                        self.dc.SetTransform(&m3(m));
                    }
                    Cmd::Surligner(f, c) => {
                        self.dc.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_MIN);
                        let r = match f {
                            Forme::Encre(e) => self.remplit_encre(e, &Pinceau::Uni(*c)),
                            f => self.geometrie(f).and_then(|g| {
                                let b = self.pinceau(&Pinceau::Uni(*c))?;
                                self.dc.FillGeometry(&g, &b, None);
                                Ok(())
                            }),
                        };
                        self.dc.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_SOURCE_OVER);
                        r?;
                    }
                    Cmd::Remplir(Forme::Encre(e), p) => self.remplit_encre(e, p)?,
                    Cmd::Remplir(f, p) => {
                        let b = self.pinceau(p)?;
                        match f {
                            Forme::Rect(r) => {
                                // Un rectangle posé sur les pixels n'a pas de bord à adoucir.
                                self.dc.FillRectangle(&r2(r), &b)
                            }
                            Forme::Arrondi(r, k) if *k < 0.01 => self.dc.FillRectangle(&r2(r), &b),
                            Forme::Arrondi(r, k) => {
                                self.dc.FillRoundedRectangle(&arrondi(r, *k), &b)
                            }
                            Forme::Ellipse(r) => self.dc.FillEllipse(&ellipse(r), &b),
                            Forme::Chemin(c) => {
                                let g = self.trace(c)?;
                                self.dc.FillGeometry(&g, &b, None)
                            }
                            Forme::Encre(_) => {}
                        }
                    }
                    Cmd::Tracer(f, t, p) => {
                        let s = self.trait_(t)?;
                        let b = self.pinceau(p)?;
                        let s: Option<ID2D1StrokeStyle> = s.map(|s| s.cast()).transpose()?;
                        match f {
                            Forme::Rect(r) => self.dc.DrawRectangle(&r2(r), &b, t.ep, s.as_ref()),
                            Forme::Arrondi(r, k) if *k < 0.01 => {
                                self.dc.DrawRectangle(&r2(r), &b, t.ep, s.as_ref())
                            }
                            Forme::Arrondi(r, k) => {
                                self.dc
                                    .DrawRoundedRectangle(&arrondi(r, *k), &b, t.ep, s.as_ref())
                            }
                            Forme::Ellipse(r) => {
                                self.dc.DrawEllipse(&ellipse(r), &b, t.ep, s.as_ref())
                            }
                            Forme::Chemin(c) => {
                                let g = self.trace(c)?;
                                self.dc.DrawGeometry(&g, &b, t.ep, s.as_ref())
                            }
                            Forme::Encre(_) => {}
                        }
                    }
                    Cmd::Image {
                        src,
                        de,
                        vers,
                        rayon,
                        opacite,
                        filtre,
                    } => {
                        let (l, h) = src.dims();
                        let i = self.image(src)?;
                        let s = i.GetSize();
                        let (kx, ky) = (s.width / l.max(1.0), s.height / h.max(1.0));
                        let de = de.map(|d| D2D_RECT_F {
                            left: d.x * kx,
                            top: d.y * ky,
                            right: d.droite() * kx,
                            bottom: d.bas() * ky,
                        });
                        let mode = match filtre {
                            Filtre::Net => D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                            Filtre::Lisse => D2D1_INTERPOLATION_MODE_LINEAR,
                            Filtre::Fin => {
                                let source = de.map(|d| d.right - d.left).unwrap_or(s.width);
                                if vers.l * m.facteur() < source * 0.75 {
                                    D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC
                                } else {
                                    D2D1_INTERPOLATION_MODE_LINEAR
                                }
                            }
                        };
                        let couche = *rayon > 0.01;
                        if couche {
                            let g = self.geometrie(&Forme::Arrondi(*vers, *rayon))?;
                            self.couche(1.0, r2(vers), Some(&g));
                        }
                        self.dc.DrawBitmap(
                            &i,
                            Some(&r2(vers)),
                            *opacite,
                            mode,
                            de.as_ref().map(|d| d as *const _),
                            None,
                        );
                        if couche {
                            self.dc.PopLayer();
                        }
                    }
                    Cmd::Neuf { src, bloc, vers, k } => {
                        let i = self.image(&Img::Px(src.clone()))?;
                        self.dc.SetAntialiasMode(D2D1_ANTIALIAS_MODE_ALIASED);
                        for (de, a) in tranches(src, *bloc, *vers, *k) {
                            self.dc.DrawBitmap(
                                &i,
                                Some(&r2(&a)),
                                1.0,
                                D2D1_INTERPOLATION_MODE_LINEAR,
                                Some(&r2(&de) as *const _),
                                None,
                            );
                        }
                        self.dc.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
                    }
                    Cmd::Texte { mise, en, pinceau } => {
                        let Some(n) = mise.natif.downcast_ref::<MiseNative>() else {
                            continue;
                        };
                        let b = self.pinceau(pinceau)?;
                        self.dc.DrawTextLayout(
                            v2(pt(en.x, en.y)),
                            &n.0,
                            &b,
                            D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
                        );
                    }
                    Cmd::Clip(f) => match f {
                        Forme::Rect(r) if m.b == 0.0 && m.c == 0.0 => {
                            self.dc
                                .PushAxisAlignedClip(&r2(r), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
                            pile.push(Pile::Rect);
                        }
                        f => {
                            let g = self.geometrie(f)?;
                            self.couche(1.0, r2(&f.cadre()), Some(&g));
                            pile.push(Pile::Couche);
                        }
                    },
                    Cmd::Groupe { opacite, cadre } => {
                        let c = if cadre.vide() { infini } else { r2(cadre) };
                        self.couche(*opacite, c, None);
                        pile.push(Pile::Couche);
                    }
                    Cmd::FinClip | Cmd::FinGroupe => {
                        if let Some(p) = pile.pop() {
                            self.depile(p);
                        }
                    }
                    Cmd::Verre { r, rayon, sigma } => {
                        if pile.is_empty() {
                            self.verre(r, *rayon, *sigma, m)?;
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// Reprend ce qui est déjà dessiné, le floute et le repose dans un rectangle arrondi.
    fn verre(&mut self, r: &Rect, rayon: f32, sigma: f32, m: &Affine) -> Res<()> {
        unsafe {
            let s = sigma * m.facteur();
            let marge = (s * 3.0).ceil();
            let t = self.dc.GetPixelSize();
            let z = m.applique_rect(r).gonfle(marge).inter(&rect(
                0.0,
                0.0,
                t.width as f32,
                t.height as f32,
            ));
            if z.l < 1.0 || z.h < 1.0 {
                return Ok(());
            }
            let z = rect(z.x.floor(), z.y.floor(), z.l.ceil(), z.h.ceil());
            let p = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: format_px(),
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            };
            let taille = D2D_SIZE_U {
                width: z.l as u32,
                height: z.h as u32,
            };
            let b = self.dc.CreateBitmap(taille, None, 0, &p)?;
            let src = D2D_RECT_U {
                left: z.x as u32,
                top: z.y as u32,
                right: (z.x as u32 + taille.width).min(t.width),
                bottom: (z.y as u32 + taille.height).min(t.height),
            };
            b.CopyFromRenderTarget(None, &self.dc, Some(&src))?;
            let flou = self.dc.CreateEffect(&CLSID_D2D1GaussianBlur)?;
            flou.SetInput(0, &b, true);
            flou.SetValue(
                D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32,
                D2D1_PROPERTY_TYPE_FLOAT,
                &s.to_ne_bytes(),
            )?;
            flou.SetValue(
                D2D1_GAUSSIANBLUR_PROP_BORDER_MODE.0 as u32,
                D2D1_PROPERTY_TYPE_ENUM,
                &D2D1_BORDER_MODE_HARD.0.to_ne_bytes(),
            )?;
            let g = self.geometrie(&Forme::Arrondi(*r, rayon))?;
            self.couche(1.0, r2(r), Some(&g));
            self.dc.SetTransform(&m3(&Affine::ID));
            let en = v2(pt(z.x, z.y));
            self.dc.DrawImage(
                &flou.GetOutput()?,
                Some(&en),
                None,
                D2D1_INTERPOLATION_MODE_LINEAR,
                D2D1_COMPOSITE_MODE_SOURCE_OVER,
            );
            self.dc.SetTransform(&m3(m));
            self.dc.PopLayer();
        }
        Ok(())
    }

    /// Une image hors écran : aperçus d'essai et preuves de rendu.
    pub fn en_pixels(
        &mut self,
        cmds: &[Cmd],
        l: u32,
        h: u32,
        fond: Option<&Pixels>,
    ) -> Res<Pixels> {
        let mut o = Pixels::new(l, h);
        // Par bandes : une image plus haute que ce que la carte accepte passe aussi.
        const BANDE: u32 = 4096;
        let (bl, bh) = (l.min(BANDE * 2), h.min(BANDE));
        let mut y = 0;
        while y < h {
            let mut x = 0;
            while x < l {
                self.decal = Affine::deplace(-(x as f32), -(y as f32));
                let r = self.morceau(cmds, (x, y), (bl.min(l - x), bh.min(h - y)), fond, &mut o);
                self.decal = Affine::ID;
                r?;
                x += bl;
            }
            y += bh;
        }
        Ok(o)
    }

    fn morceau(
        &mut self,
        cmds: &[Cmd],
        (x, y): (u32, u32),
        (l, h): (u32, u32),
        fond: Option<&Pixels>,
        o: &mut Pixels,
    ) -> Res<()> {
        unsafe {
            let p = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: format_px(),
                dpiX: 96.0,
                dpiY: 96.0,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET,
                ..Default::default()
            };
            let s = D2D_SIZE_U {
                width: l,
                height: h,
            };
            let cible = self.dc.CreateBitmap(s, None, 0, &p)?;
            self.dc.SetTarget(&cible);
            self.dc.BeginDraw();
            self.dc.Clear(Some(&D2D1_COLOR_F::default()));
            if let Some(f) = fond {
                let i = self.image(&Img::Px(f.clone().partage()))?;
                self.dc.SetTransform(&m3(&self.decal));
                self.dc.DrawBitmap(
                    &i,
                    None,
                    1.0,
                    D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                    None,
                    None,
                );
            }
            let r = self.peindre(cmds);
            let fin = self.dc.EndDraw(None, None);
            self.dc.SetTarget(None);
            r?;
            fin?;
            let q = D2D1_BITMAP_PROPERTIES1 {
                bitmapOptions: D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                ..p
            };
            let lu = self.dc.CreateBitmap(s, None, 0, &q)?;
            lu.CopyFromBitmap(None, &cible, None)?;
            let c = lu.Map(D2D1_MAP_OPTIONS_READ)?;
            let pas = o.l as usize * 4;
            for j in 0..h as usize {
                let src =
                    std::slice::from_raw_parts(c.bits.add(j * c.pitch as usize), l as usize * 4);
                o.o[(y as usize + j) * pas + x as usize * 4..][..l as usize * 4]
                    .copy_from_slice(src);
            }
            lu.Unmap()?;
            Ok(())
        }
    }
}
