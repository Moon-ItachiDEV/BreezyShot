//! Rendu logiciel de la toile (tiny-skia) et mise en page du texte (rustybuzz).
//! Sert aux aperçus et aux essais hors de Windows ; Windows dessine avec Direct2D.

use crate::chemin::{Chemin, Pas};
use crate::couleur::{Couleur, Pinceau};
use crate::dessin::{tranches, Cmd, Encre, Filtre, Forme, Img, Trait};
use crate::geo::{rect, Affine, Rect, RectPx};
use crate::pixels::Pixels;
use crate::texte::{Aligne, Famille, Ligne, Mise, Polices, Style};
use rustybuzz::{Face, UnicodeBuffer};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use tiny_skia as sk;

fn chemin_sk(c: &Chemin) -> Option<sk::Path> {
    let mut b = sk::PathBuilder::new();
    for p in &c.pas {
        match *p {
            Pas::M(a) => b.move_to(a.x, a.y),
            Pas::L(a) => b.line_to(a.x, a.y),
            Pas::Q(a, c) => b.quad_to(a.x, a.y, c.x, c.y),
            Pas::C(a, c, d) => b.cubic_to(a.x, a.y, c.x, c.y, d.x, d.y),
            Pas::Z => b.close(),
        }
    }
    b.finish()
}

fn mat(m: &Affine) -> sk::Transform {
    sk::Transform::from_row(m.a, m.b, m.c, m.d, m.e, m.f)
}

// Les pixels gardent notre ordre BGRA : on échange donc rouge et bleu dans les couleurs.
fn coul(c: Couleur) -> sk::Color {
    let b = |v: f32| v.clamp(0.0, 1.0);
    sk::Color::from_rgba(b(c.b), b(c.v), b(c.r), b(c.a)).unwrap_or(sk::Color::TRANSPARENT)
}

fn arrets(a: &[(f32, Couleur)]) -> Vec<sk::GradientStop> {
    a.iter()
        .map(|(p, c)| sk::GradientStop::new(*p, coul(*c)))
        .collect()
}

fn peinture(p: &Pinceau) -> sk::Paint<'static> {
    let mut q = sk::Paint {
        anti_alias: true,
        ..Default::default()
    };
    match p {
        Pinceau::Uni(c) => q.set_color(coul(*c)),
        Pinceau::Lineaire { de, a, arrets: s } => {
            q.shader = sk::LinearGradient::new(
                sk::Point::from_xy(de.x, de.y),
                sk::Point::from_xy(a.x, a.y),
                arrets(s),
                sk::SpreadMode::Pad,
                sk::Transform::identity(),
            )
            .unwrap_or_else(|| {
                sk::Shader::SolidColor(coul(s.last().map(|x| x.1).unwrap_or_default()))
            });
        }
        Pinceau::Radial { c, r, arrets: s } => {
            let o = sk::Point::from_xy(c.x, c.y);
            q.shader = sk::RadialGradient::new(
                o,
                0.0,
                o,
                r.max(0.01),
                arrets(s),
                sk::SpreadMode::Pad,
                sk::Transform::identity(),
            )
            .unwrap_or_else(|| {
                sk::Shader::SolidColor(coul(s.last().map(|x| x.1).unwrap_or_default()))
            });
        }
    }
    q
}

/// L'encre en masque : ses tracés réunis, moins la gomme, dans la découpe en cours.
fn masque_encre(e: &Encre, l: u32, h: u32, m: &Affine, dans: Option<&sk::Mask>) -> sk::Mask {
    let couvre = |v: &[(Chemin, f32)]| {
        let mut px = sk::Pixmap::new(l, h).expect("taille");
        let p = sk::Paint {
            anti_alias: true,
            ..Default::default()
        };
        for (c, large) in v {
            let Some(ch) = chemin_sk(c) else { continue };
            if *large > 0.0 {
                px.stroke_path(&ch, &p, &trait_sk(&Trait::de(*large)), mat(m), None);
            } else {
                px.fill_path(&ch, &p, sk::FillRule::Winding, mat(m), None);
            }
        }
        px
    };
    let mut k = sk::Mask::new(l, h).expect("masque");
    for (o, p) in k
        .data_mut()
        .iter_mut()
        .zip(couvre(&e.traces).data().chunks_exact(4))
    {
        *o = p[3];
    }
    if !e.gommes.is_empty() {
        for (o, p) in k
            .data_mut()
            .iter_mut()
            .zip(couvre(&e.gommes).data().chunks_exact(4))
        {
            *o = (*o as u32 * (255 - p[3] as u32) / 255) as u8;
        }
    }
    if let Some(d) = dans {
        for (o, p) in k.data_mut().iter_mut().zip(d.data()) {
            *o = (*o as u32 * *p as u32 / 255) as u8;
        }
    }
    k
}

struct Couche {
    px: sk::Pixmap,
    opacite: f32,
}

pub struct Logiciel {
    images: RefCell<HashMap<u64, Rc<sk::Pixmap>>>,
}

impl Default for Logiciel {
    fn default() -> Self {
        Self::new()
    }
}

impl Logiciel {
    pub fn new() -> Logiciel {
        Logiciel {
            images: RefCell::default(),
        }
    }

    fn image(&self, i: &Img) -> Option<Rc<sk::Pixmap>> {
        let Img::Px(p) = i else { return None };
        if let Some(r) = self.images.borrow().get(&p.id) {
            return Some(r.clone());
        }
        let r = Rc::new(sk::Pixmap::from_vec(
            p.o.clone(),
            sk::IntSize::from_wh(p.l, p.h)?,
        )?);
        self.images.borrow_mut().insert(p.id, r.clone());
        Some(r)
    }

    /// Exécute la liste sur un fond donné (transparent par défaut).
    pub fn peindre(&self, cmds: &[Cmd], l: u32, h: u32, fond: Option<&Pixels>) -> Pixels {
        let mut base = sk::Pixmap::new(l.max(1), h.max(1)).expect("taille");
        if let Some(f) = fond {
            let mut o = Pixels::new(l, h);
            o.colle(f, 0, 0);
            base.data_mut().copy_from_slice(&o.o);
        }
        let mut couches = vec![Couche {
            px: base,
            opacite: 1.0,
        }];
        let mut masques: Vec<Option<sk::Mask>> = vec![None];
        let mut m = Affine::ID;
        for c in cmds {
            let masque = masques.last().and_then(|m| m.as_ref());
            match c {
                Cmd::Matrice(n) => m = *n,
                Cmd::Remplir(Forme::Encre(e), p) => {
                    let k = masque_encre(e, l.max(1), h.max(1), &m, masque);
                    let mut q = peinture(p);
                    q.shader.transform(mat(&m));
                    let px = &mut couches.last_mut().expect("couche").px;
                    let tout = sk::Rect::from_xywh(0.0, 0.0, l.max(1) as f32, h.max(1) as f32)
                        .expect("rectangle");
                    px.fill_rect(tout, &q, sk::Transform::identity(), Some(&k));
                }
                Cmd::Surligner(f, c) => {
                    let e = match f {
                        Forme::Encre(e) => (**e).clone(),
                        f => Encre {
                            traces: vec![(f.en_chemin(), 0.0)],
                            gommes: vec![],
                        },
                    };
                    let k = masque_encre(&e, l.max(1), h.max(1), &m, masque);
                    let mut q = peinture(&Pinceau::Uni(*c));
                    q.blend_mode = sk::BlendMode::Darken;
                    let px = &mut couches.last_mut().expect("couche").px;
                    let tout = sk::Rect::from_xywh(0.0, 0.0, l.max(1) as f32, h.max(1) as f32)
                        .expect("rectangle");
                    px.fill_rect(tout, &q, sk::Transform::identity(), Some(&k));
                }
                Cmd::Remplir(f, p) => {
                    if let Some(ch) = chemin_sk(&f.en_chemin()) {
                        let px = &mut couches.last_mut().expect("couche").px;
                        px.fill_path(&ch, &peinture(p), sk::FillRule::Winding, mat(&m), masque);
                    }
                }
                Cmd::Tracer(f, t, p) => {
                    if let Some(ch) = chemin_sk(&f.en_chemin()) {
                        let px = &mut couches.last_mut().expect("couche").px;
                        px.stroke_path(&ch, &peinture(p), &trait_sk(t), mat(&m), masque);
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
                    let Some(i) = self.image(src) else { continue };
                    let de = de.unwrap_or(rect(0.0, 0.0, i.width() as f32, i.height() as f32));
                    let px = &mut couches.last_mut().expect("couche").px;
                    dessine_image(
                        px, &i, src, de, *vers, *rayon, *opacite, *filtre, &m, masque, true,
                    );
                }
                Cmd::Neuf { src, bloc, vers, k } => {
                    let img = Img::Px(src.clone());
                    let Some(i) = self.image(&img) else { continue };
                    let px = &mut couches.last_mut().expect("couche").px;
                    for (de, a) in tranches(src, *bloc, *vers, *k) {
                        dessine_image(
                            px,
                            &i,
                            &img,
                            de,
                            a,
                            0.0,
                            1.0,
                            Filtre::Lisse,
                            &m,
                            masque,
                            false,
                        );
                    }
                }
                Cmd::Texte { mise, en, pinceau } => {
                    let Some(n) = mise.natif.downcast_ref::<Glyphes>() else {
                        continue;
                    };
                    let p = peinture(&pinceau.clone().transforme(&Affine::deplace(-en.x, -en.y)));
                    let mm = Affine::deplace(en.x, en.y).puis(m);
                    let px = &mut couches.last_mut().expect("couche").px;
                    for (g, x, y) in &n.places {
                        let k = n.k;
                        let t = Affine {
                            a: k,
                            b: 0.0,
                            c: 0.0,
                            d: -k,
                            e: *x,
                            f: *y,
                        }
                        .puis(mm);
                        // Le dégradé est en unités de la toile, le glyphe en unités de police.
                        let mut q = p.clone();
                        q.shader.transform(mat(&Affine {
                            a: k,
                            b: 0.0,
                            c: 0.0,
                            d: -k,
                            e: *x,
                            f: *y,
                        }
                        .inverse()));
                        px.fill_path(g, &q, sk::FillRule::Winding, mat(&t), masque);
                    }
                }
                Cmd::Clip(f) => {
                    let mut n = masque.cloned();
                    if let Some(ch) = chemin_sk(&f.en_chemin()) {
                        match &mut n {
                            Some(k) => k.intersect_path(&ch, sk::FillRule::Winding, true, mat(&m)),
                            None => {
                                let mut k = sk::Mask::new(l.max(1), h.max(1)).expect("masque");
                                k.fill_path(&ch, sk::FillRule::Winding, true, mat(&m));
                                n = Some(k);
                            }
                        }
                    }
                    masques.push(n);
                }
                Cmd::FinClip => {
                    if masques.len() > 1 {
                        masques.pop();
                    }
                }
                Cmd::Groupe { opacite, .. } => couches.push(Couche {
                    px: sk::Pixmap::new(l.max(1), h.max(1)).expect("taille"),
                    opacite: *opacite,
                }),
                Cmd::FinGroupe => {
                    if couches.len() > 1 {
                        let c = couches.pop().expect("couche");
                        let p = sk::PixmapPaint {
                            opacity: c.opacite,
                            ..Default::default()
                        };
                        let px = &mut couches.last_mut().expect("couche").px;
                        px.draw_pixmap(0, 0, c.px.as_ref(), &p, sk::Transform::identity(), None);
                    }
                }
                Cmd::Verre { r, rayon, sigma } => {
                    let s = sigma * m.facteur();
                    let marge = (s * 2.0).ceil() as i32;
                    let zone = RectPx::de_rect(&m.applique_rect(r)).gonfle(marge);
                    let px = &mut couches.last_mut().expect("couche").px;
                    let tout = Pixels::de_octets(px.width(), px.height(), px.data().to_vec());
                    let zone = zone.inter(&tout.cadre());
                    if zone.vide() {
                        continue;
                    }
                    let f = tout.recadre(zone).flou(s).partage();
                    let img = Img::Px(f);
                    let Some(i) = self.image(&img) else { continue };
                    let vers = m.inverse().applique_rect(&zone.en_rect());
                    let mut k = sk::Mask::new(px.width(), px.height()).expect("masque");
                    let ch = chemin_sk(&Chemin::arrondi(*r, [*rayon; 4])).expect("tracé");
                    k.fill_path(&ch, sk::FillRule::Winding, true, mat(&m));
                    let de = rect(0.0, 0.0, i.width() as f32, i.height() as f32);
                    dessine_image(
                        px,
                        &i,
                        &img,
                        de,
                        vers,
                        0.0,
                        1.0,
                        Filtre::Lisse,
                        &m,
                        Some(&k),
                        true,
                    );
                    self.images.borrow_mut().remove(&img.id());
                }
            }
        }
        while couches.len() > 1 {
            let c = couches.pop().expect("couche");
            let px = &mut couches.last_mut().expect("couche").px;
            px.draw_pixmap(
                0,
                0,
                c.px.as_ref(),
                &Default::default(),
                sk::Transform::identity(),
                None,
            );
        }
        let px = couches.pop().expect("couche").px;
        Pixels::de_octets(l.max(1), h.max(1), px.take())
    }
}

fn trait_sk(t: &Trait) -> sk::Stroke {
    let (cap, join) = if t.rond {
        (sk::LineCap::Round, sk::LineJoin::Round)
    } else {
        (sk::LineCap::Butt, sk::LineJoin::Miter)
    };
    sk::Stroke {
        width: t.ep,
        line_cap: cap,
        line_join: join,
        miter_limit: 4.0,
        dash: if t.tirets.is_empty() {
            None
        } else {
            sk::StrokeDash::new(t.tirets.clone(), t.phase)
        },
    }
}

#[allow(clippy::too_many_arguments)]
fn dessine_image(
    px: &mut sk::Pixmap,
    i: &sk::Pixmap,
    src: &Img,
    de: Rect,
    vers: Rect,
    rayon: f32,
    opacite: f32,
    filtre: Filtre,
    m: &Affine,
    masque: Option<&sk::Mask>,
    lisse: bool,
) {
    let (kx, ky) = (vers.l / de.l, vers.h / de.h);
    let ech = kx * m.facteur();
    let mut reduite = None;
    let mut de = de;
    // Forte réduction : moyenne de surface d'abord, comme le filtre fin de Direct2D.
    if filtre == Filtre::Fin && ech < 0.75 {
        if let Img::Px(p) = src {
            let r = RectPx::de_rect(&de);
            let l = ((de.l * ech).round().max(1.0)) as u32;
            let h = ((de.h * ky * m.facteur()).round().max(1.0)) as u32;
            let q = p.recadre(r).taille(l, h);
            de = rect(0.0, 0.0, l as f32, h as f32);
            reduite = sk::Pixmap::from_vec(q.o, sk::IntSize::from_wh(l, h).expect("taille"));
        }
    }
    let i = reduite.as_ref().unwrap_or(i);
    let (kx, ky) = (vers.l / de.l, vers.h / de.h);
    let t = Affine {
        a: kx,
        b: 0.0,
        c: 0.0,
        d: ky,
        e: vers.x - de.x * kx,
        f: vers.y - de.y * ky,
    };
    let qualite = match filtre {
        Filtre::Net => sk::FilterQuality::Nearest,
        _ => sk::FilterQuality::Bilinear,
    };
    let p = sk::Paint {
        shader: sk::Pattern::new(i.as_ref(), sk::SpreadMode::Pad, qualite, opacite, mat(&t)),
        anti_alias: lisse,
        ..Default::default()
    };
    if let Some(ch) = chemin_sk(&Forme::Arrondi(vers, rayon).en_chemin()) {
        px.fill_path(&ch, &p, sk::FillRule::Winding, mat(m), masque);
    }
}

// ---------------------------------------------------------------- texte

struct Glyphes {
    places: Vec<(Rc<sk::Path>, f32, f32)>,
    k: f32,
}

struct Police {
    donnees: Vec<u8>,
    traces: RefCell<HashMap<u16, Option<Rc<sk::Path>>>>,
}

pub struct PolicesLogicielles {
    polices: RefCell<HashMap<String, Option<Rc<Police>>>>,
    #[allow(clippy::type_complexity)]
    garde: RefCell<
        HashMap<
            (
                String,
                (Famille, u32, u16, bool, Aligne, u32, bool),
                Option<u32>,
            ),
            Rc<Mise>,
        >,
    >,
}

impl Default for PolicesLogicielles {
    fn default() -> Self {
        Self::new()
    }
}

struct Traceur(sk::PathBuilder);
impl ttf_parser::OutlineBuilder for Traceur {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(x, y)
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(x, y)
    }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        self.0.quad_to(a, b, x, y)
    }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        self.0.cubic_to(a, b, c, d, x, y)
    }
    fn close(&mut self) {
        self.0.close()
    }
}

/// Un glyphe mis en forme : octet du texte, numéro, avance, décalages.
#[derive(Clone, Copy)]
struct Pose {
    octet: usize,
    g: u16,
    avance: f32,
    dx: f32,
    dy: f32,
}

impl PolicesLogicielles {
    pub fn new() -> Self {
        PolicesLogicielles {
            polices: RefCell::default(),
            garde: RefCell::default(),
        }
    }

    fn police(&self, st: &Style) -> Option<Rc<Police>> {
        let poids = match st.graisse {
            0..=350 => "Light",
            351..=450 => "Regular",
            451..=550 => "Medium",
            551..=650 => "SemiBold",
            _ => "Bold",
        };
        let it = if st.italique || st.famille == Famille::Main {
            "Italic"
        } else {
            ""
        };
        let inter = |f: &str| {
            let nom = match (poids, it) {
                ("Regular", "Italic") => "Italic".to_string(),
                _ => format!("{poids}{it}"),
            };
            format!("/usr/share/fonts/opentype/inter/{f}-{nom}.otf")
        };
        let gras = st.graisse > 550;
        let secours = if gras {
            "DejaVuSans-Bold"
        } else {
            "DejaVuSans"
        };
        let liste = match st.famille {
            Famille::Interface | Famille::Chiffres | Famille::Main => vec![
                if st.corps > 21.0 {
                    inter("InterDisplay")
                } else {
                    inter("Inter")
                },
                inter("Inter"),
                format!("/usr/share/fonts/truetype/dejavu/{secours}.ttf"),
            ],
            Famille::Mono => vec![
                format!("/usr/share/fonts/truetype/jetbrains-mono/JetBrainsMono-{poids}.ttf"),
                "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf".into(),
            ],
            Famille::Serif => vec![
                format!(
                    "/usr/share/fonts/truetype/liberation/LiberationSerif-{}.ttf",
                    if gras { "Bold" } else { "Regular" }
                ),
                "/usr/share/fonts/truetype/dejavu/DejaVuSerif.ttf".into(),
            ],
        };
        for f in liste {
            let p = self
                .polices
                .borrow_mut()
                .entry(f.clone())
                .or_insert_with(|| {
                    let donnees = std::fs::read(&f).ok()?;
                    Face::from_slice(&donnees, 0)?;
                    Some(Rc::new(Police {
                        donnees,
                        traces: RefCell::default(),
                    }))
                })
                .clone();
            if p.is_some() {
                return p;
            }
        }
        None
    }

    fn forme(&self, face: &Face, texte: &str, st: &Style, k: f32) -> Vec<Pose> {
        let mut b = UnicodeBuffer::new();
        b.push_str(texte);
        b.guess_segment_properties();
        let mut traits = vec![];
        if st.famille == Famille::Chiffres {
            traits.push(rustybuzz::Feature::new(
                ttf_parser::Tag::from_bytes(b"tnum"),
                1,
                ..,
            ));
        }
        let g = rustybuzz::shape(face, &traits, b);
        g.glyph_infos()
            .iter()
            .zip(g.glyph_positions())
            .map(|(i, p)| Pose {
                octet: i.cluster as usize,
                g: i.glyph_id as u16,
                avance: p.x_advance as f32 * k,
                dx: p.x_offset as f32 * k,
                dy: p.y_offset as f32 * k,
            })
            .collect()
    }
}

impl Polices for PolicesLogicielles {
    fn mettre(&self, texte: &str, st: &Style, largeur: Option<f32>) -> Rc<Mise> {
        let cle = (
            texte.to_string(),
            st.cle(),
            largeur.map(|l| (l * 16.0) as u32),
        );
        if let Some(m) = self.garde.borrow().get(&cle) {
            return m.clone();
        }
        let vide = || {
            Rc::new(Mise {
                texte: texte.into(),
                style: *st,
                l: 0.0,
                h: st.corps * 1.33,
                lignes: vec![],
                natif: Box::new(Glyphes {
                    places: vec![],
                    k: 1.0,
                }),
            })
        };
        let Some(police) = self.police(st) else {
            return vide();
        };
        let Some(face) = Face::from_slice(&police.donnees, 0) else {
            return vide();
        };
        let k = st.corps / face.units_per_em() as f32;
        // Métriques de Segoe UI : les hauteurs des aperçus sont celles de Windows.
        let naturelle = st.corps * 1.33;
        let hl = if st.ligne > 0.0 { st.ligne } else { naturelle };
        let base = (hl - naturelle) / 2.0 + st.corps * 1.079;
        let mut brutes: Vec<(usize, usize, Vec<Pose>)> = Vec::new();
        let mut debut = 0;
        for para in texte.split_inclusive('\n') {
            let net = para.trim_end_matches(['\n', '\r']);
            let fin = debut + para.len();
            let mut poses = self.forme(&face, net, st, k);
            for p in &mut poses {
                p.octet += debut;
            }
            match largeur {
                Some(lm) if st.coupe => {
                    let total: f32 = poses.iter().map(|p| p.avance).sum();
                    if total > lm + 0.5 {
                        let points = self.forme(&face, "…", st, k);
                        let lp: f32 = points.iter().map(|p| p.avance).sum();
                        let mut x = 0.0;
                        let n = poses
                            .iter()
                            .take_while(|p| {
                                x += p.avance;
                                x + lp <= lm
                            })
                            .count();
                        let o = poses.get(n).map(|p| p.octet).unwrap_or(fin);
                        poses.truncate(n);
                        poses.extend(points.into_iter().map(|p| Pose { octet: o, ..p }));
                    }
                    brutes.push((debut, fin, poses));
                }
                Some(lm) => {
                    let octets = texte.as_bytes();
                    let (mut d, mut x, mut coupe) = (0usize, 0.0f32, None::<usize>);
                    let mut i = 0;
                    while i < poses.len() {
                        let esp = octets.get(poses[i].octet) == Some(&b' ');
                        if x + poses[i].avance > lm + 0.5 && !esp && i > d {
                            let c = coupe.filter(|c| *c > d).unwrap_or(i);
                            brutes.push((poses[d].octet, poses[c].octet, poses[d..c].to_vec()));
                            d = c;
                            i = c;
                            x = 0.0;
                            coupe = None;
                            continue;
                        }
                        x += poses[i].avance;
                        if esp {
                            coupe = Some(i + 1);
                        }
                        i += 1;
                    }
                    let o = poses.get(d).map(|p| p.octet).unwrap_or(debut);
                    brutes.push((o, fin, poses[d..].to_vec()));
                }
                None => brutes.push((debut, fin, poses)),
            }
            debut = fin;
        }
        if texte.is_empty() || texte.ends_with('\n') {
            brutes.push((texte.len(), texte.len(), vec![]));
        }
        let larg = |p: &[Pose]| {
            let mut n = p.len();
            while n > 0 && texte.as_bytes().get(p[n - 1].octet) == Some(&b' ') {
                n -= 1;
            }
            p[..n].iter().map(|p| p.avance).sum::<f32>()
        };
        let max = brutes.iter().map(|b| larg(&b.2)).fold(0.0, f32::max);
        let boite = largeur.unwrap_or(max);
        let mut lignes = Vec::new();
        let mut places = Vec::new();
        for (n, (d, f, poses)) in brutes.iter().enumerate() {
            let l = larg(poses);
            let x0 = match st.aligne {
                Aligne::Gauche => 0.0,
                Aligne::Centre => (boite - l) / 2.0,
                Aligne::Droite => boite - l,
            };
            let y = n as f32 * hl;
            let mut x = x0;
            let mut bornes = Vec::new();
            for p in poses {
                if bornes.last().map(|b: &(usize, f32)| b.0) != Some(p.octet) {
                    bornes.push((p.octet, x));
                }
                let trace = police
                    .traces
                    .borrow_mut()
                    .entry(p.g)
                    .or_insert_with(|| {
                        let mut t = Traceur(sk::PathBuilder::new());
                        face.outline_glyph(ttf_parser::GlyphId(p.g), &mut t)?;
                        t.0.finish().map(Rc::new)
                    })
                    .clone();
                if let Some(t) = trace {
                    places.push((t, x + p.dx, y + base - p.dy));
                }
                x += p.avance;
            }
            let bout = f - texte[*d..*f].len() + texte[*d..*f].trim_end_matches(['\n', '\r']).len();
            bornes.push((bout, x));
            lignes.push(Ligne {
                debut: *d,
                fin: *f,
                x: x0,
                y,
                l,
                h: hl,
                base,
                bornes,
            });
        }
        let m = Rc::new(Mise {
            texte: texte.into(),
            style: *st,
            l: max,
            h: hl * brutes.len() as f32,
            lignes,
            natif: Box::new(Glyphes { places, k }),
        });
        let mut g = self.garde.borrow_mut();
        if g.len() > 4000 {
            g.clear();
        }
        g.insert(cle, m.clone());
        m
    }
}

/// Couleur RVB d'un pixel d'un rendu, pour les essais.
pub fn pixel(p: &Pixels, x: i32, y: i32) -> u32 {
    p.lire(x, y).map(|c| c.code()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::couleur::hex;
    use crate::dessin::Toile;

    #[test]
    fn un_carre_au_bon_endroit() {
        let mut t = Toile::new(2.0);
        t.remplir(rect(10.0, 10.0, 20.0, 20.0), hex(0x0067C0));
        let p = Logiciel::new().peindre(&t.cmds, 100, 100, None);
        assert_eq!(pixel(&p, 30, 30), 0x0067C0);
        assert_eq!(p.o[(10 * 100 + 10) * 4 + 3], 0);
    }

    #[test]
    fn le_texte_se_coupe_aux_mots() {
        let f = PolicesLogicielles::new();
        let st = Style::de(14.0, 400);
        let un = f.mettre("Copier automatiquement", &st, None);
        assert_eq!(un.lignes.len(), 1);
        let deux = f.mettre("Copier automatiquement", &st, Some(un.l * 0.8));
        assert_eq!(deux.lignes.len(), 2);
        assert_eq!(
            &deux.texte[deux.lignes[1].debut..deux.lignes[1].fin],
            "automatiquement"
        );
        let court = f.mettre("Copier automatiquement", &st.coupe(), Some(60.0));
        assert!(court.l <= 60.5 && court.lignes.len() == 1);
    }

    #[test]
    fn le_curseur_suit_le_texte() {
        let f = PolicesLogicielles::new();
        let m = f.mettre("été\nab", &Style::de(20.0, 400), None);
        assert_eq!(m.lignes.len(), 2);
        assert_eq!(m.curseur(0).0, 0.0);
        let (x, y, _) = m.curseur(m.texte.len());
        assert!(x > 10.0 && y > 10.0);
        assert_eq!(m.octet_en(x, y + 5.0), m.texte.len());
        assert_eq!(m.octet_en(1000.0, 5.0), "été".len());
    }
}

/// Écrit une image pour la regarder.
pub fn png(p: &Pixels, chemin: &str) {
    if let Some(d) = std::path::Path::new(chemin).parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let f = std::fs::File::create(chemin).expect("fichier");
    let mut e = png::Encoder::new(std::io::BufWriter::new(f), p.l, p.h);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.set_compression(png::Compression::Fast);
    e.write_header()
        .and_then(|mut w| w.write_image_data(&p.rgba()))
        .expect("png");
}
