//! Voile : l'écran figé sur lequel on choisit une zone, une fenêtre, un texte ou une couleur.
//! Après le choix, il joue l'envol de l'image vers sa vignette, au-dessus du bureau vivant.

use super::vignettes;
use crate::anim::{borne, entree_sortie, mele, sortie, sortie_forte, Ressort};
use crate::app::{Cible, Ecran, Msg};
use crate::couleur::{hexa, Couleur, Pinceau, BLANC, NOIR};
use crate::dessin::{Filtre, Forme, Img};
use crate::geo::{pt, rect, rect_px, Affine, Pt, Rect, RectPx};
use crate::pixels::Image;
use crate::texte::{Famille, Style};
use crate::ui::{id, Curseur, Touche, Ui};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Zone,
    Fenetre,
    Texte,
    Defilante,
    Film,
    Pipette,
}

impl Mode {
    /// En dessous, ce n'est pas une zone : le geste s'efface et on continue.
    fn mini(self) -> i32 {
        match self {
            // Agrandies ensuite s'il le faut.
            Mode::Defilante | Mode::Film => 16,
            _ => 4,
        }
    }
    fn trace(self) -> bool {
        !matches!(self, Mode::Fenetre | Mode::Pipette)
    }
    fn cibles(self) -> bool {
        matches!(self, Mode::Fenetre | Mode::Defilante)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Format {
    #[default]
    Hex,
    Rvb,
    Tsl,
}

impl Format {
    pub fn suivant(self, d: i32) -> Format {
        use Format::*;
        let l = [Hex, Rvb, Tsl];
        let i = l.iter().position(|f| *f == self).unwrap_or(0) as i32;
        l[(i + d).rem_euclid(3) as usize]
    }
    pub fn ecrit(self, c: Couleur) -> String {
        let [r, v, b, _] = c.octets();
        match self {
            Format::Hex => c.texte_hex(),
            Format::Rvb => format!("rgb({r}, {v}, {b})"),
            Format::Tsl => {
                let (t, s, l) = c.tsl();
                let t = (t.round() as i32).rem_euclid(360);
                format!(
                    "hsl({t}, {}%, {}%)",
                    (s * 100.0).round(),
                    (l * 100.0).round()
                )
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Trace {
    depart: (i32, i32),
    courant: (i32, i32),
    souris: (i32, i32),
}

/// L'image qui part vers sa vignette.
#[derive(Clone)]
pub struct Envol {
    pub image: Image,
    pub reduite: Image,
    /// Départ, en pixels de l'écran, et rayon de ses coins.
    pub de: RectPx,
    pub rayon: f32,
    /// Arrivée, en unités logiques de l'écran. `None` : l'image reste sur place et s'efface.
    pub vers: Option<Rect>,
}

#[derive(Clone)]
enum Phase {
    Vise,
    /// La zone est choisie ; la suite (film, défilante) arrive par-dessus.
    Tient(RectPx),
    /// Lecture du texte, puis ses lignes surlignées.
    Lit(RectPx, f64, Option<(Vec<RectPx>, f64)>),
    Vole(Envol, Image, f64, bool),
    Sort(f64, Option<RectPx>),
}

pub struct Voile {
    pub ecran: Ecran,
    pub img: Img,
    pub pixels: Option<Image>,
    pub mode: Mode,
    pub cibles: Vec<Cible>,
    pub format: Format,
    phase: Phase,
    trace: Option<Trace>,
    espace: bool,
    vise: Option<(i32, i32)>,
    souris: Option<Pt>,
    survol: super::Glisse,
}

const VOILE: f32 = 0.42;
const VOL: f32 = 0.42;

impl Voile {
    pub fn new(ecran: Ecran, img: Img, mode: Mode) -> Voile {
        Voile {
            ecran,
            img,
            pixels: None,
            mode,
            cibles: Vec::new(),
            format: Format::Hex,
            phase: Phase::Vise,
            trace: None,
            espace: false,
            vise: None,
            souris: None,
            survol: super::Glisse::default(),
        }
    }

    pub fn vise(&self) -> bool {
        matches!(self.phase, Phase::Vise)
    }
    /// Arrête les clics : tant qu'on choisit ou qu'on lit.
    pub fn retient(&self) -> bool {
        matches!(self.phase, Phase::Vise | Phase::Tient(_) | Phase::Lit(..))
    }
    pub fn tient(&mut self, r: RectPx) {
        self.phase = Phase::Tient(r);
    }
    pub fn lit(&mut self, r: RectPx, temps: f64) {
        self.phase = Phase::Lit(r, temps, None);
    }
    /// Les lignes lues, relatives à l'écran : elles se surlignent puis tout s'efface.
    pub fn surligne(&mut self, lignes: Vec<RectPx>, temps: f64) {
        if let Phase::Lit(_, _, l) = &mut self.phase {
            *l = Some((lignes, temps));
        }
    }
    pub fn vole(&mut self, e: Envol, temps: f64) {
        let fond = vignettes::floue(&e.reduite);
        self.phase = Phase::Vole(e, fond, temps, false);
    }
    /// S'efface sans rien envoyer. `clair` : la zone qui reste claire pendant ce temps.
    pub fn sort(&mut self, temps: f64) {
        let clair = match &self.phase {
            Phase::Tient(r) | Phase::Lit(r, ..) => Some(*r),
            Phase::Sort(..) => return,
            _ => None,
        };
        self.phase = Phase::Sort(temps, clair);
    }

    fn cadre_px(&self) -> RectPx {
        rect_px(0, 0, self.ecran.r.l, self.ecran.r.h)
    }

    /// La zone tracée : les deux pixels extrêmes compris, carrée avec Maj.
    fn zone(&self, maj: bool) -> Option<RectPx> {
        let t = self.trace?;
        let (mut dx, mut dy) = (t.courant.0 - t.depart.0, t.courant.1 - t.depart.1);
        let c = self.cadre_px();
        if maj {
            let place = |d: i32, p: i32, max: i32| if d < 0 { p } else { max - 1 - p };
            let n = dx
                .abs()
                .max(dy.abs())
                .min(place(dx, t.depart.0, c.l))
                .min(place(dy, t.depart.1, c.h));
            dx = if dx < 0 { -n } else { n };
            dy = if dy < 0 { -n } else { n };
        }
        let (x, y) = (
            t.depart.0.min(t.depart.0 + dx),
            t.depart.1.min(t.depart.1 + dy),
        );
        Some(rect_px(x, y, dx.abs() + 1, dy.abs() + 1))
    }

    fn cible(&self, p: (i32, i32)) -> Option<Cible> {
        let c = self.cadre_px();
        self.cibles
            .iter()
            .find(|f| f.r.contient(p.0, p.1))
            .copied()
            .filter(|f| {
                let v = f.r.inter(&c);
                v.l >= self.mode.mini() && v.h >= self.mode.mini()
            })
    }

    pub fn peindre(&mut self, ui: &mut Ui) {
        let tout = rect(0.0, 0.0, ui.l, ui.h);
        if matches!(self.phase, Phase::Vise | Phase::Lit(..)) {
            ui.t.image_de(self.img.clone(), None, tout, 0.0, 1.0, Filtre::Net);
        }
        if self.retient() {
            ui.solide(tout);
        }
        let phase = self.phase.clone();
        match phase {
            Phase::Vise if self.mode == Mode::Pipette => self.pipette(ui),
            Phase::Vise => self.choix(ui),
            Phase::Tient(r) => {
                let r = self.logique(r);
                self.assombrit(ui, Some((r, 0.0)), VOILE);
                self.lisere(ui, r);
                // Les pixels n'arrivent pas : on peut toujours sortir.
                if ui.touche(Touche::Echap) || ui.e.droit {
                    ui.dire(Msg::Annule);
                }
            }
            Phase::Lit(r, debut, lignes) => self.lecture(ui, r, debut, lignes),
            Phase::Vole(e, fond, debut, fini) => self.envol(ui, e, fond, debut, fini),
            Phase::Sort(debut, clair) => {
                let p = borne((ui.e.temps - debut) as f32 / 0.12);
                if p >= 1.0 || !ui.th.anime {
                    ui.dire(Msg::Finie);
                } else {
                    ui.anime = true;
                    if self.mode != Mode::Pipette {
                        let clair = clair.map(|r| (self.logique(r), 0.0));
                        self.assombrit(ui, clair, VOILE * (1.0 - sortie(p)));
                    }
                }
            }
        }
    }

    fn logique(&self, r: RectPx) -> Rect {
        r.en_rect().echelle(1.0 / self.ecran.k)
    }
    fn px(&self, p: Pt) -> (i32, i32) {
        let c = self.cadre_px();
        (
            ((p.x * self.ecran.k).floor() as i32).clamp(0, (c.l - 1).max(0)),
            ((p.y * self.ecran.k).floor() as i32).clamp(0, (c.h - 1).max(0)),
        )
    }

    /// Le voile sombre, percé d'un trou.
    fn assombrit(&self, ui: &mut Ui, trou: Option<(Rect, f32)>, a: f32) {
        let c = hexa(0x05070B, a);
        let tout = rect(0.0, 0.0, ui.l, ui.h);
        let Some((r, rayon)) = trou else {
            ui.t.remplir(tout, c);
            return;
        };
        if rayon > 0.5 {
            let mut ch = crate::chemin::Chemin::arrondi(tout, [0.0; 4]);
            ch.pas
                .extend(crate::chemin::Chemin::arrondi(r, [rayon; 4]).retourne().pas);
            ui.t.remplir(Forme::from(ch), c);
            return;
        }
        for q in [
            rect(0.0, 0.0, tout.l, r.y),
            rect(0.0, r.bas(), tout.l, tout.h - r.bas()),
            rect(0.0, r.y, r.x, r.h),
            rect(r.droite(), r.y, tout.l - r.droite(), r.h),
        ] {
            if !q.vide() {
                ui.t.remplir(q, c);
            }
        }
    }

    /// Un trait clair doublé d'un trait sombre : visible sur tout.
    fn lisere(&self, ui: &mut Ui, r: Rect) {
        let e = (1.0 * self.ecran.k).round().max(1.0) / self.ecran.k;
        ui.t.bord(r.gonfle(2.0 * e), 0.0, e, NOIR.alpha(0.34));
        ui.t.bord(r.gonfle(e), 0.0, e, BLANC);
    }

    fn choix(&mut self, ui: &mut Ui) {
        let tout = rect(0.0, 0.0, ui.l, ui.h);
        let rep = ui.zone_curseur(
            id("voile"),
            tout,
            if self.mode == Mode::Fenetre {
                Curseur::Fleche
            } else {
                Curseur::Croix
            },
        );
        if ui.touche(Touche::Echap) || rep.droit || ui.e.droit {
            ui.dire(Msg::Annule);
            return;
        }
        self.espace = ui.e.espace && ui.e.bouton;
        ui.e.frappes.clear();
        let entree = ui
            .anim_de(id("entree"), 0.0, 1.0, Ressort::de(0.10, 0.0))
            .clamp(0.0, 1.0);
        let maj = ui.e.mods.maj;
        let ici = ui.e.souris.map(|s| self.px(s));

        if self.mode.trace() {
            if let (true, Some(p)) = (rep.debut, ici) {
                self.trace = Some(Trace {
                    depart: p,
                    courant: p,
                    souris: p,
                });
            }
            if let (Some(p), Some(mut t)) = (ici, self.trace) {
                let c = self.cadre_px();
                if self.espace {
                    // Espace tenue : la zone suit la souris sans changer de taille.
                    let borne =
                        |d: i32, a: i32, b: i32, max: i32| d.clamp(-a.min(b), max - 1 - a.max(b));
                    let dx = borne(p.0 - t.souris.0, t.depart.0, t.courant.0, c.l);
                    let dy = borne(p.1 - t.souris.1, t.depart.1, t.courant.1, c.h);
                    t.depart = (t.depart.0 + dx, t.depart.1 + dy);
                    t.courant = (t.courant.0 + dx, t.courant.1 + dy);
                } else {
                    t.courant = (
                        (t.courant.0 + p.0 - t.souris.0).clamp(0, c.l - 1),
                        (t.courant.1 + p.1 - t.souris.1).clamp(0, c.h - 1),
                    );
                    // Après un bornage, la souris reprend la main dès qu'elle repasse.
                    if (t.courant.0 - p.0).abs() <= 1 || p.0 == 0 || p.0 == c.l - 1 {
                        t.courant.0 = p.0;
                    }
                    if (t.courant.1 - p.1).abs() <= 1 || p.1 == 0 || p.1 == c.h - 1 {
                        t.courant.1 = p.1;
                    }
                }
                t.souris = p;
                self.trace = Some(t);
            }
        }
        let zone = self.zone(maj);
        let mini = self.mode.mini();
        // Tant que la souris n'a pas vraiment bougé, un clic sur une page reste un clic.
        let trace =
            zone.filter(|z| !self.mode.cibles() || z.l.max(z.h) as f32 > 4.0 * self.ecran.k);

        let cible = if trace.is_some() || !self.mode.cibles() {
            None
        } else {
            ici.and_then(|p| self.cible(p))
        };
        if rep.fin && self.trace.is_none() || rep.clic && trace.is_none() {
            if let (true, Some(c)) = (rep.clic, cible) {
                ui.dire(Msg::Cible(c));
                self.trace = None;
                return;
            }
        }
        if rep.fin {
            self.trace = None;
            if let Some(z) = trace.filter(|z| z.l >= mini && z.h >= mini) {
                ui.dire(Msg::Zone(z));
                self.phase = Phase::Tient(z);
                ui.anime = true;
                let r = self.logique(z);
                self.assombrit(ui, Some((r, 0.0)), VOILE);
                self.lisere(ui, r);
                return;
            }
        }

        let a = VOILE * entree;
        if let Some(z) = trace.filter(|_| ui.e.bouton) {
            let r = self.logique(z);
            self.assombrit(ui, Some((r, 0.0)), a);
            self.lisere(ui, r);
            return;
        }
        if self.mode.cibles() {
            let vise = cible.map(|c| {
                (
                    self.logique(c.r.inter(&self.cadre_px())),
                    c.rayon / self.ecran.k,
                )
            });
            let (r, v) = self.survol.suit(ui, id("cible"), vise.map(|v| v.0));
            let rayon = ui
                .anim(id("rayon"), vise.map(|v| v.1).unwrap_or(8.0), Ressort::VIF)
                .max(0.0);
            if v > 0.01 && !r.vide() {
                self.assombrit(ui, Some((r, rayon)), a);
                ui.t.arrondi(r, rayon, hexa(0x05070B, a * (1.0 - v)));
                let accent = crate::couleur::hex(0x2F9BFF).alpha(v);
                ui.t.arrondi(r, rayon, accent.alpha(0.10));
                ui.t.bord(
                    r.gonfle(3.0),
                    rayon + if rayon > 0.5 { 3.0 } else { 0.0 },
                    3.0,
                    accent,
                );
                ui.t.bord(
                    r.gonfle(4.0),
                    rayon + if rayon > 0.5 { 4.0 } else { 0.0 },
                    1.0,
                    BLANC.alpha(0.5 * v),
                );
                return;
            }
        }
        self.assombrit(ui, None, a);
    }

    fn lecture(&mut self, ui: &mut Ui, r: RectPx, debut: f64, lignes: Option<(Vec<RectPx>, f64)>) {
        let t = ui.e.temps;
        let c = self.logique(r);
        let accent = crate::couleur::hex(0x2F9BFF);
        let mut fin = 1.0;
        let mut dessus = Vec::new();
        if let Some((l, depuis)) = &lignes {
            const TRACE: f32 = 0.20;
            const TENUE: f32 = 0.26;
            const SORTIE: f32 = 0.14;
            let pas = (0.32 / l.len().max(1) as f32).min(0.045);
            let age = (t - depuis) as f32;
            let total = pas * l.len().saturating_sub(1) as f32 + TRACE + TENUE;
            for (i, q) in l.iter().enumerate() {
                let p = if ui.th.anime {
                    sortie_forte(borne((age - i as f32 * pas) / TRACE))
                } else {
                    1.0
                };
                let mut b = self.logique(*q).marges(-2.0, -1.5).inter(&c);
                b.l *= p;
                dessus.push(b);
            }
            fin = 1.0 - borne((age - total) / SORTIE);
            if fin <= 0.0 {
                self.phase = Phase::Sort(t, Some(r));
                ui.dire(Msg::VolFini);
            }
            ui.anime = true;
        }
        self.assombrit(ui, Some((c, 0.0)), VOILE * fin);
        ui.t.remplir(c, accent.alpha(0.10 * fin));
        if lignes.is_none() {
            // Une lueur traverse la zone pendant la lecture.
            let age = (t - debut) as f32;
            if ui.th.anime {
                ui.anime = true;
                let l = (c.l * 0.35).clamp(60.0, 260.0);
                let x = c.x - l + (c.l + l) * entree_sortie((age / 0.9).fract());
                let arrets = vec![
                    (0.0, BLANC.alpha(0.0)),
                    (0.5, BLANC.alpha(0.34)),
                    (1.0, BLANC.alpha(0.0)),
                ];
                let g = Pinceau::Lineaire {
                    de: pt(x, 0.0),
                    a: pt(x + l, l * 0.25),
                    arrets,
                };
                ui.t.clip(c);
                ui.t.remplir(rect(x, c.y, l, c.h), g);
                ui.t.fin_clip();
            }
        }
        for b in dessus {
            ui.t.arrondi(b, 3.0, accent.alpha(0.34 * fin));
        }
        ui.t.bord(c.gonfle(1.0), 0.0, 1.0, accent.alpha(fin));
        if ui.touche(Touche::Echap) {
            ui.dire(Msg::Annule);
        }
    }

    fn envol(&mut self, ui: &mut Ui, e: Envol, fond: Image, debut: f64, fini: bool) {
        let t = (ui.e.temps - debut) as f32;
        let de = self.logique(e.de);
        let r0 = e.rayon / self.ecran.k;
        // Le voile se lève, le bureau vivant revient dessous.
        let leve = VOILE * (1.0 - sortie(borne(t / 0.20)));
        if leve > 0.003 {
            self.assombrit(ui, Some((de, r0)), leve);
        }
        let duree = if ui.th.anime { VOL } else { 0.0 };
        let p = if duree > 0.0 { borne(t / duree) } else { 1.0 };
        match e.vers {
            Some(vers) => {
                // L'horizontale part un peu avant la verticale : une courbe, pas une droite.
                let a = courbe(p);
                let b = courbe(borne((p - 0.06) / 0.94));
                let s = courbe(borne(p / 0.92));
                let (l, h) = (mele(de.l, vers.l, s), mele(de.h, vers.h, s));
                let c = pt(
                    mele(de.centre().x, vers.centre().x, a),
                    mele(de.centre().y, vers.centre().y, b),
                );
                let r = Rect::autour(c, l, h);
                let rayon = mele(r0, vignettes::RAYON, s);
                let pres = r.l * ui.t.echelle < e.reduite.l as f32 * 1.6;
                let img = if pres { &e.reduite } else { &e.image };
                vignettes::dessine(ui, r, rayon, 1.0, borne(p * 4.0), img, &fond);
                vignettes::arete(ui, r, rayon, borne(p * 3.0));
            }
            None if ui.th.anime => {
                let k = 1.0 - 0.02 * sortie(borne(t / 0.2));
                ui.t.groupe(1.0 - borne((t - 0.10) / 0.12), de);
                ui.t.pousse(Affine::autour(de.centre(), k, 0.0));
                ui.t.image(&e.image, de, r0, 1.0);
                ui.t.retire();
                ui.t.fin_groupe();
            }
            None => {}
        }
        // L'éclair : bref, et seulement sur l'image.
        let eclair = 0.42 * (1.0 - borne(t / 0.17)).powi(2);
        if eclair > 0.004 && ui.th.anime {
            ui.t.arrondi(de, r0, BLANC.alpha(eclair));
        }
        let but = if e.vers.is_some() {
            duree
        } else {
            0.22 * f32::from(ui.th.anime as u8)
        };
        if t >= but && !fini {
            self.phase = Phase::Vole(e, fond, debut, true);
            ui.dire(Msg::VolFini);
            ui.anime = true;
        } else if t >= but + 0.06 {
            // Deux images de recouvrement avec la vraie vignette, puis plus rien.
            ui.dire(Msg::Finie);
        } else {
            ui.anime = true;
        }
    }

    fn pipette(&mut self, ui: &mut Ui) {
        let tout = rect(0.0, 0.0, ui.l, ui.h);
        let rep = ui.zone_curseur(id("voile"), tout, Curseur::Croix);
        if ui.touche(Touche::Echap) || rep.droit || ui.e.droit {
            ui.dire(Msg::Annule);
            return;
        }
        if ui.e.souris != self.souris {
            self.souris = ui.e.souris;
            self.vise = ui.e.souris.map(|s| self.px(s));
        }
        let mut d = 0;
        if ui.touche(Touche::Tab) || ui.touche(Touche::Car('C')) || ui.touche(Touche::Car('F')) {
            d = 1;
        }
        if ui.e.molette.y != 0.0 {
            d = if ui.e.molette.y > 0.0 { -1 } else { 1 };
        }
        if d != 0 && self.vise.is_some() {
            self.format = self.format.suivant(d);
        }
        let c = self.cadre_px();
        let pas = if ui.e.mods.maj { 10 } else { 1 };
        for (k, dx, dy) in [
            (Touche::Gauche, -1, 0),
            (Touche::Droite, 1, 0),
            (Touche::Haut, 0, -1),
            (Touche::Bas, 0, 1),
        ] {
            if ui.touche(k) {
                if let Some(v) = &mut self.vise {
                    *v = (
                        (v.0 + dx * pas).clamp(0, c.l - 1),
                        (v.1 + dy * pas).clamp(0, c.h - 1),
                    );
                }
            }
        }
        let valide = rep.debut || ui.touche(Touche::Entree) || ui.touche(Touche::Espace);
        ui.e.frappes.clear();
        let Some((x, y)) = self.vise else { return };
        let couleur = self.pixels.as_ref().and_then(|p| p.lire(x, y));

        // Loupe : 15 × 15 pixels agrandis, la couleur et son code dessous.
        const N: i32 = 15;
        const CASE: f32 = 9.0;
        let cote = N as f32 * CASE;
        let (l, h) = (cote + 12.0, cote + 12.0 + 40.0);
        let p = pt(
            (x as f32 + 0.5) / self.ecran.k,
            (y as f32 + 0.5) / self.ecran.k,
        );
        let bx = if p.x + 24.0 + l > ui.l - 8.0 {
            p.x - 24.0 - l
        } else {
            p.x + 24.0
        };
        let by = if p.y + 24.0 + h > ui.h - 8.0 {
            p.y - 24.0 - h
        } else {
            p.y + 24.0
        };
        let entree = ui.anim_de(id("loupe"), 0.0, 1.0, Ressort::de(0.22, 0.12));
        let b = rect(ui.net(bx), ui.net(by), l, h);
        ui.t.groupe(entree.clamp(0.0, 1.0), b.gonfle(60.0));
        ui.t.pousse(Affine::autour(p, 0.85 + 0.15 * entree, 0.0));
        ui.panneau(b, 18.0, crate::composants::Fond::Plein);
        let v = rect(b.x + 6.0, b.y + 6.0, cote, cote);
        ui.t.clip(Forme::Arrondi(v, 12.0));
        ui.t.remplir(v, hexa(0x808080, 1.0));
        let de = rect((x - N / 2) as f32, (y - N / 2) as f32, N as f32, N as f32);
        let vu = de.inter(&c.en_rect());
        let vers = rect(
            v.x + (vu.x - de.x) * CASE,
            v.y + (vu.y - de.y) * CASE,
            vu.l * CASE,
            vu.h * CASE,
        );
        ui.t.image_de(self.img.clone(), Some(vu), vers, 0.0, 1.0, Filtre::Net);
        let grille = NOIR.alpha(0.07);
        for i in 1..N {
            let e = ui.px();
            ui.t.remplir(rect(v.x + i as f32 * CASE, v.y, e, cote), grille);
            ui.t.remplir(rect(v.x, v.y + i as f32 * CASE, cote, e), grille);
        }
        ui.t.fin_clip();
        let m = rect(
            v.x + (N / 2) as f32 * CASE,
            v.y + (N / 2) as f32 * CASE,
            CASE,
            CASE,
        );
        ui.t.bord(m.gonfle(2.5), 3.5, 1.0, NOIR.alpha(0.55));
        ui.t.bord(m.gonfle(1.5), 2.5, 1.5, BLANC);
        let th = ui.th.clone();
        if let Some(co) = couleur {
            let y = v.bas() + 3.0;
            let q = rect(b.x + 11.0, y + 8.0, 18.0, 18.0);
            ui.t.arrondi(q, 5.0, co);
            ui.t.bord(q, 5.0, ui.px(), th.texte.alpha(0.25));
            let texte = self.format.ecrit(co);
            let mut st = Style::de(12.0, 500).famille(Famille::Mono);
            let place = b.droite() - q.droite() - 16.0;
            while ui.largeur(&texte, st) > place && st.corps > 8.5 {
                st.corps -= 0.5;
            }
            ui.texte(
                rect(q.droite() + 8.0, y, place + 4.0, 34.0),
                &texte,
                st,
                th.texte,
            );
            if valide {
                ui.dire(Msg::Couleur(texte, co));
            }
        }
        ui.t.retire();
        ui.t.fin_groupe();
    }
}

/// Départ franc, arrivée longue et posée, un rien de dépassement avalé par la fin.
fn courbe(p: f32) -> f32 {
    let q = 1.0 - borne(p);
    1.0 - q * q * q * (1.0 + 0.6 * borne(p))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::couleur::hex;

    #[test]
    fn les_formats_de_couleur() {
        let c = hex(0xFF8000);
        assert_eq!(Format::Hex.ecrit(c), "#FF8000");
        assert_eq!(Format::Rvb.ecrit(c), "rgb(255, 128, 0)");
        assert_eq!(Format::Tsl.ecrit(c), "hsl(30, 100%, 50%)");
        assert_eq!(Format::Hex.suivant(-1), Format::Tsl);
        assert_eq!(Format::Tsl.suivant(1), Format::Hex);
    }

    #[test]
    fn la_courbe_va_de_0_a_1() {
        assert!(courbe(0.0).abs() < 1e-6 && (courbe(1.0) - 1.0).abs() < 1e-6);
        assert!((0..50).all(|i| courbe((i + 1) as f32 / 50.0) >= courbe(i as f32 / 50.0) - 1e-4));
    }
}
