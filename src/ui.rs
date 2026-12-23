//! Interface en mode immédiat : chaque passe décrit la fenêtre, réagit aux entrées et
//! dessine. Ce qui doit durer (survols, ressorts, textes en cours) vit dans `Memoire`.

use crate::anim::{Canal, Ressort};
use crate::app::Msg;
use crate::couleur::Couleur;
use crate::dessin::Toile;
use crate::geo::{pt, rect, Pt, Rect};
use crate::texte::{Mise, Polices, Style};
use crate::theme::Theme;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

pub type Id = u64;

pub fn id(x: impl Hash) -> Id {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    x.hash(&mut h);
    h.finish()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Touche {
    Entree,
    Echap,
    Tab,
    Retour,
    Suppr,
    Inser,
    Gauche,
    Droite,
    Haut,
    Bas,
    Debut,
    Fin,
    PageHaut,
    PageBas,
    Espace,
    ImprEcran,
    /// Lettre majuscule ou chiffre, d'après la touche et non le caractère produit.
    Car(char),
    F(u8),
    Autre(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Mods {
    pub ctrl: bool,
    pub maj: bool,
    pub alt: bool,
    pub win: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frappe {
    pub touche: Touche,
    pub mods: Mods,
    pub repete: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Curseur {
    #[default]
    Fleche,
    Main,
    Texte,
    Croix,
    Deplacer,
    Prendre,
    Tenir,
    NordSud,
    EstOuest,
    NoSe,
    NeSo,
    Interdit,
    Cache,
}

/// Ce qui vient d'arriver à la fenêtre. Une passe par événement, puis une par image.
#[derive(Clone, Debug, Default)]
pub struct Entrees {
    pub souris: Option<Pt>,
    pub bouton: bool,
    pub appui: bool,
    pub relache: bool,
    /// Ce relâché a été vu trop tard : la souris est déjà ailleurs.
    pub perdu: bool,
    pub double: bool,
    pub droit: bool,
    /// Bouton du milieu tenu.
    pub milieu: bool,
    pub molette: Pt,
    pub frappes: Vec<Frappe>,
    pub saisie: String,
    pub colle: Option<String>,
    pub mods: Mods,
    /// Barre d'espace tenue.
    pub espace: bool,
    pub actif: bool,
    /// Fenêtre agrandie à tout l'écran.
    pub agrandie: bool,
    /// Secondes, horloge continue.
    pub temps: f64,
}

#[derive(Clone, Copy, Debug)]
struct Zone {
    id: Id,
    r: Rect,
    couche: u16,
}

#[derive(Default)]
pub struct EtatChamp {
    pub curseur: usize,
    pub ancre: usize,
    pub decalage: f32,
    pub mouvement: f64,
    pub avant: Vec<String>,
}

#[derive(Default)]
struct EtatDefil {
    cible: f32,
    vu: f64,
    saisie: Option<f32>,
}

#[derive(Default)]
pub struct Memoire {
    canaux: HashMap<Id, (Canal, u64)>,
    dates: HashMap<Id, (f64, u64)>,
    zones: Vec<Zone>,
    survole: Option<Id>,
    pub actif: Option<Id>,
    pub depart: Pt,
    pub glisse: bool,
    pub focus: Option<Id>,
    pub focus_visible: bool,
    pub focusables: Vec<Id>,
    pub champs: HashMap<Id, EtatChamp>,
    defils: HashMap<Id, EtatDefil>,
    passe: u64,
    dernier: f64,
    bulle: Option<(Id, f64)>,
}

impl Memoire {
    pub fn new() -> Memoire {
        Memoire::default()
    }
    /// Où était cette zone à la dernière passe.
    #[cfg(test)]
    pub fn place(&self, i: Id) -> Option<Rect> {
        self.zones.iter().find(|z| z.id == i).map(|z| z.r)
    }
}

/// Réponse d'une zone sensible.
#[derive(Clone, Copy, Debug, Default)]
pub struct Rep {
    pub survol: bool,
    /// Bouton enfoncé, tenu depuis cette zone.
    pub tenu: bool,
    pub debut: bool,
    pub clic: bool,
    pub double: bool,
    pub droit: bool,
    /// Déplacement depuis l'appui, dès que la souris a vraiment bougé.
    pub tire: Option<Pt>,
    pub fin: bool,
    pub focus: bool,
}

/// Une passe terminée.
pub struct Passe {
    pub toile: Toile,
    pub curseur: Curseur,
    /// Une autre image est attendue tout de suite.
    pub anime: bool,
    /// Sinon, moment où redessiner.
    pub reveil: Option<f64>,
    pub msgs: Vec<Msg>,
    /// Zones qui arrêtent la souris ; le reste laisse passer les clics (fenêtres à ombre).
    pub solides: Vec<Rect>,
    /// Où placer la fenêtre de composition du clavier.
    pub saisie_en: Option<Rect>,
    pub copie: Option<String>,
    /// Zones qui déplacent la fenêtre, et ce qui, dedans, se clique.
    pub poignees: Vec<Rect>,
    pub actives: Vec<Rect>,
}

pub struct Ui<'a> {
    pub t: Toile,
    pub e: Entrees,
    pub m: &'a mut Memoire,
    pub th: &'a Theme,
    pub f: &'a dyn Polices,
    pub l: f32,
    pub h: f32,
    pub dt: f32,
    pub anime: bool,
    pub reveil: Option<f64>,
    pub curseur: Curseur,
    pub msgs: Vec<Msg>,
    pub solides: Vec<Rect>,
    pub saisie_en: Option<Rect>,
    pub copie: Option<String>,
    poignees: Vec<Rect>,
    couche: u16,
    coupes: Vec<Rect>,
    decalages: Vec<Pt>,
    zones: Vec<Zone>,
    focusables: Vec<Id>,
    inerte: u32,
}

impl<'a> Ui<'a> {
    pub fn new(
        e: Entrees,
        m: &'a mut Memoire,
        th: &'a Theme,
        f: &'a dyn Polices,
        (l, h): (f32, f32),
        echelle: f32,
    ) -> Ui<'a> {
        let dt = if m.passe == 0 {
            0.0
        } else {
            (e.temps - m.dernier).clamp(0.0, 0.1) as f32
        };
        m.passe += 1;
        m.dernier = e.temps;
        if e.appui {
            m.focus_visible = false;
            m.depart = e.souris.unwrap_or_default();
            m.glisse = false;
        }
        if e.bouton && !m.glisse {
            if let Some(s) = e.souris {
                m.glisse = (s - m.depart).norme() > 4.0;
            }
        }
        m.survole = e.souris.and_then(|s| {
            m.zones
                .iter()
                .enumerate()
                .filter(|(_, z)| z.r.contient(s))
                .max_by_key(|(i, z)| (z.couche, *i))
                .map(|(_, z)| z.id)
        });
        let mut ui = Ui {
            t: Toile::new(echelle),
            m,
            th,
            f,
            l,
            h,
            dt,
            anime: false,
            reveil: None,
            curseur: Curseur::Fleche,
            msgs: Vec::new(),
            solides: Vec::new(),
            saisie_en: None,
            copie: None,
            poignees: Vec::new(),
            couche: 0,
            coupes: Vec::new(),
            decalages: vec![pt(0.0, 0.0)],
            zones: Vec::new(),
            focusables: Vec::new(),
            inerte: 0,
            e,
        };
        ui.tabulation();
        ui
    }

    fn tabulation(&mut self) {
        if self.m.focusables.is_empty() {
            return;
        }
        let Some(f) = self
            .e
            .frappes
            .iter()
            .find(|f| f.touche == Touche::Tab && !f.mods.ctrl && !f.mods.alt)
        else {
            return;
        };
        let maj = f.mods.maj;
        self.e.frappes.retain(|f| f.touche != Touche::Tab);
        self.focus_suivant(maj);
    }

    /// Passe au bouton suivant, ou au précédent.
    pub fn focus_suivant(&mut self, avant: bool) {
        let n = self.m.focusables.len();
        if n == 0 {
            return;
        }
        let ici = self
            .m
            .focus
            .and_then(|f| self.m.focusables.iter().position(|x| *x == f));
        let i = match (ici, avant) {
            (None, false) => 0,
            (None, true) => n - 1,
            (Some(i), false) => (i + 1) % n,
            (Some(i), true) => (i + n - 1) % n,
        };
        self.m.focus = Some(self.m.focusables[i]);
        self.m.focus_visible = true;
    }

    pub fn finir(self) -> Passe {
        let m = self.m;
        let p = m.passe;
        let actives = if self.poignees.is_empty() {
            Vec::new()
        } else {
            self.zones.iter().map(|z| z.r).collect()
        };
        // Deux zones du même nom répondraient au même clic.
        if cfg!(debug_assertions) {
            for (i, z) in self.zones.iter().enumerate() {
                let double = self.zones[..i].iter().find(|x| x.id == z.id);
                debug_assert!(double.is_none(), "zones jumelles : {double:?} et {z:?}");
            }
        }
        m.zones = self.zones;
        m.focusables = self.focusables;
        m.canaux.retain(|_, c| c.1 == p);
        m.dates.retain(|_, c| c.1 == p);
        if self.e.relache {
            m.actif = None;
        }
        if let Some((_, t)) = m.bulle {
            if self.e.temps - t > 3600.0 {
                m.bulle = None;
            }
        }
        Passe {
            toile: self.t,
            curseur: self.curseur,
            anime: self.anime,
            reveil: self.reveil,
            msgs: self.msgs,
            solides: self.solides,
            saisie_en: self.saisie_en,
            copie: self.copie,
            poignees: self.poignees,
            actives,
        }
    }

    /// Partie de la fenêtre qui la déplace quand on la tire.
    pub fn poignee(&mut self, r: Rect) {
        self.poignees.push(r);
    }

    pub fn dire(&mut self, m: Msg) {
        self.msgs.push(m);
    }

    // ------------------------------------------------------------ zones sensibles

    /// Couche de dessus (menus, volets) : elle prend la souris avant ce qu'elle couvre.
    pub fn couche_debut(&mut self) {
        self.couche += 1;
    }
    pub fn couche_fin(&mut self) {
        self.couche -= 1;
    }
    /// Pendant une sortie animée, les zones ne répondent plus.
    pub fn inerte_debut(&mut self) {
        self.inerte += 1;
    }
    pub fn inerte_fin(&mut self) {
        self.inerte -= 1;
    }

    /// Décale ce qui suit, dessin et souris ensemble.
    pub fn decale(&mut self, dx: f32, dy: f32) {
        let d = *self.decalages.last().unwrap_or(&pt(0.0, 0.0));
        self.decalages.push(d + pt(dx, dy));
        self.t.pousse(crate::geo::Affine::deplace(dx, dy));
    }
    pub fn fin_decale(&mut self) {
        self.decalages.pop();
        self.t.retire();
    }
    /// Un rectangle du repère courant, dans celui de la fenêtre.
    pub fn en_fenetre(&self, r: Rect) -> Rect {
        self.vers_fenetre(r)
    }
    fn vers_fenetre(&self, r: Rect) -> Rect {
        let d = *self.decalages.last().unwrap_or(&pt(0.0, 0.0));
        r.decale(d.x, d.y)
    }

    pub fn coupe(&mut self, r: Rect, rayon: f32) {
        let f = self.vers_fenetre(r);
        let f = self.coupes.last().map(|c| c.inter(&f)).unwrap_or(f);
        self.coupes.push(f);
        if rayon > 0.0 {
            self.t.clip(crate::dessin::Forme::Arrondi(r, rayon));
        } else {
            self.t.clip(r);
        }
    }
    pub fn fin_coupe(&mut self) {
        self.coupes.pop();
        self.t.fin_clip();
    }

    /// Souris dans le repère courant.
    pub fn souris(&self) -> Option<Pt> {
        let d = *self.decalages.last().unwrap_or(&pt(0.0, 0.0));
        self.e.souris.map(|s| s - d)
    }

    pub fn zone(&mut self, id: Id, r: Rect) -> Rep {
        self.zone_curseur(id, r, Curseur::Fleche)
    }

    pub fn zone_curseur(&mut self, id: Id, r: Rect, c: Curseur) -> Rep {
        let f = self.vers_fenetre(r);
        let f = self.coupes.last().map(|k| k.inter(&f)).unwrap_or(f);
        if self.inerte > 0 {
            return Rep::default();
        }
        if !f.vide() {
            self.zones.push(Zone {
                id,
                r: f,
                couche: self.couche,
            });
        }
        let libre = self.m.actif.is_none() || self.m.actif == Some(id);
        let survol = self.m.survole == Some(id) && libre;
        let mut rep = Rep {
            survol,
            focus: self.m.focus == Some(id),
            ..Rep::default()
        };
        if survol && self.e.appui {
            self.m.actif = Some(id);
            self.m.focus = Some(id);
            rep.debut = true;
            rep.double = self.e.double;
        }
        if survol && self.e.droit {
            rep.droit = true;
        }
        if self.m.actif == Some(id) {
            // Au relâché aussi : le dernier bout du geste arrive parfois avec lui.
            rep.tenu = self.e.bouton || self.e.relache && !self.e.perdu;
            if self.m.glisse {
                rep.tire = self.e.souris.map(|s| s - self.m.depart);
            }
            if self.e.relache {
                rep.fin = true;
                rep.clic = self.e.souris.is_some_and(|s| f.contient(s));
            }
        }
        if (survol || rep.tenu) && c != Curseur::Fleche {
            self.curseur = c;
        }
        rep
    }

    /// Zone qui prend aussi le clavier : Tab y passe, Entrée et Espace la cliquent.
    pub fn zone_clavier(&mut self, id: Id, r: Rect, c: Curseur) -> Rep {
        let mut rep = self.zone_curseur(id, r, c);
        if self.inerte > 0 {
            return rep;
        }
        self.focusables.push(id);
        if rep.focus && self.m.focus_visible {
            let n = self.e.frappes.len();
            self.e.frappes.retain(|f| {
                !(matches!(f.touche, Touche::Entree | Touche::Espace) && !f.repete && !f.mods.ctrl)
            });
            if self.e.frappes.len() != n {
                rep.clic = true;
            }
        }
        rep
    }

    /// Partie de la fenêtre qui arrête les clics (les ombres les laissent passer).
    pub fn solide(&mut self, r: Rect) {
        let f = self.vers_fenetre(r);
        self.solides.push(f);
    }

    pub fn prendre_frappe(&mut self, f: impl Fn(&Frappe) -> bool) -> Option<Frappe> {
        let i = self.e.frappes.iter().position(f)?;
        Some(self.e.frappes.remove(i))
    }
    pub fn touche(&mut self, t: Touche) -> bool {
        self.prendre_frappe(|f| f.touche == t && !f.mods.ctrl && !f.mods.alt)
            .is_some()
    }
    /// Une touche tenue ne répète que ce qui s'y prête : ni copie, ni enregistrement en rafale.
    pub fn raccourci(&mut self, c: char, maj: bool) -> bool {
        self.prendre_frappe(|f| {
            f.touche == Touche::Car(c) && f.mods.ctrl && f.mods.maj == maj && !f.mods.alt
        })
        .is_some_and(|f| !f.repete || matches!(c, 'Z' | 'Y' | '+' | '-'))
    }

    // ------------------------------------------------------------ mouvement

    /// Valeur qui rejoint sa cible par ressort ; posée d'emblée la première fois.
    pub fn anim(&mut self, id: Id, cible: f32, r: Ressort) -> f32 {
        self.anim_de(id, cible, cible, r)
    }

    /// Pareil, mais part de `depart` quand l'élément apparaît.
    pub fn anim_de(&mut self, id: Id, depart: f32, cible: f32, r: Ressort) -> f32 {
        let p = self.m.passe;
        let e = self.m.canaux.entry(id).or_insert((Canal::pose(depart), p));
        e.1 = p;
        if !self.th.anime {
            e.0 = Canal::pose(cible);
        } else if e.0.avance(cible, r, self.dt) {
            self.anime = true;
        }
        e.0.v
    }

    pub fn anim_rect(&mut self, i: Id, cible: Rect, r: Ressort) -> Rect {
        rect(
            self.anim(id((i, 0u8)), cible.x, r),
            self.anim(id((i, 1u8)), cible.y, r),
            self.anim(id((i, 2u8)), cible.l, r),
            self.anim(id((i, 3u8)), cible.h, r),
        )
    }

    pub fn oui(&mut self, i: Id, vrai: bool, r: Ressort) -> f32 {
        self.anim(i, if vrai { 1.0 } else { 0.0 }, r)
    }

    /// Pousse un ressort sans changer sa cible (secousse, rebond).
    pub fn elan(&mut self, id: Id, vitesse: f32) {
        if self.th.anime {
            if let Some(c) = self.m.canaux.get_mut(&id) {
                c.0.vitesse += vitesse;
                self.anime = true;
            }
        }
    }

    /// Secondes depuis que cet élément est à l'écran.
    pub fn age(&mut self, id: Id) -> f32 {
        let p = self.m.passe;
        let t = self.e.temps;
        let e = self.m.dates.entry(id).or_insert((t, p));
        e.1 = p;
        (t - e.0) as f32
    }
    pub fn rajeunit(&mut self, id: Id) {
        let p = self.m.passe;
        self.m.dates.insert(id, (self.e.temps, p));
    }

    pub fn reveille_dans(&mut self, s: f32) {
        debug_assert!(s > 0.0, "un réveil déjà passé redessine sans fin");
        let t = self.e.temps + s.max(0.01) as f64;
        self.reveil = Some(self.reveil.map_or(t, |r| r.min(t)));
    }

    // ------------------------------------------------------------ texte

    pub fn mise(&self, texte: &str, st: Style, largeur: Option<f32>) -> Rc<Mise> {
        self.f.mettre(texte, &st, largeur)
    }

    /// Une ligne centrée en hauteur dans `r`, coupée si elle dépasse.
    pub fn texte(&mut self, r: Rect, texte: &str, st: Style, c: Couleur) -> f32 {
        let m = self.f.mettre(texte, &st.coupe(), Some(r.l.max(1.0)));
        let y = r.y + (r.h - m.h) / 2.0;
        self.t.texte(&m, r.x, self.net(y), c);
        m.l
    }

    /// Texte sur plusieurs lignes, en haut de `r` ; rend la hauteur prise.
    pub fn paragraphe(&mut self, r: Rect, texte: &str, st: Style, c: Couleur) -> f32 {
        let m = self.f.mettre(texte, &st, Some(r.l.max(1.0)));
        self.t.texte(&m, r.x, self.net(r.y), c);
        m.h
    }

    pub fn largeur(&self, texte: &str, st: Style) -> f32 {
        self.f.mettre(texte, &st, None).l
    }

    /// Pose une coordonnée sur la grille des pixels.
    pub fn net(&self, v: f32) -> f32 {
        (v * self.t.echelle).round() / self.t.echelle
    }
    /// Un pixel réel, en unités logiques.
    pub fn px(&self) -> f32 {
        1.0 / self.t.echelle
    }

    // ------------------------------------------------------------ défilement

    /// Ouvre une zone qui défile ; rend le décalage. À fermer par `fin_defile`.
    pub fn defile(&mut self, i: Id, cadre: Rect, contenu: f32) -> f32 {
        let max = (contenu - cadre.h).max(0.0);
        let f = self.vers_fenetre(cadre);
        let dedans = self.e.souris.is_some_and(|s| f.contient(s));
        let temps = self.e.temps;
        let page = cadre.h * 0.86;
        let mut saut = 0.0;
        if self.m.focus.is_none() || !self.m.champs.contains_key(&self.m.focus.unwrap_or(0)) {
            for (t, d) in [
                (Touche::PageBas, page),
                (Touche::PageHaut, -page),
                (Touche::Debut, -1e9),
                (Touche::Fin, 1e9),
            ] {
                if max > 0.0 && self.touche(t) {
                    saut += d;
                }
            }
        }
        let molette = if dedans {
            -std::mem::take(&mut self.e.molette).y
        } else {
            0.0
        };
        let d = self.m.defils.entry(i).or_default();
        if molette != 0.0 || saut != 0.0 {
            d.cible += molette + saut;
            d.vu = temps;
        }
        d.cible = d.cible.clamp(0.0, max);
        let cible = d.cible;
        let y = self
            .anim(id((i, "y")), cible, Ressort::de(0.22, 0.0))
            .clamp(0.0, max);
        let y = self.net(y);
        self.coupe(cadre, 0.0);
        self.decale(0.0, -y);
        y
    }

    pub fn defil(&self, i: Id) -> f32 {
        self.m.defils.get(&i).map(|d| d.cible).unwrap_or(0.0)
    }
    pub fn defile_vers(&mut self, i: Id, y: f32) {
        self.m.defils.entry(i).or_default().cible = y;
        self.anime = true;
    }

    /// Fait défiler juste ce qu'il faut pour montrer `haut..bas` (repère du contenu).
    pub fn defile_montre(&mut self, i: Id, haut: f32, bas: f32, vue: f32) {
        let d = self.m.defils.entry(i).or_default();
        if haut < d.cible {
            d.cible = haut;
        } else if bas > d.cible + vue {
            d.cible = bas - vue;
        }
        self.anime = true;
    }

    pub fn fin_defile(&mut self, i: Id, cadre: Rect, contenu: f32) {
        self.fin_decale();
        self.fin_coupe();
        let max = contenu - cadre.h;
        if max <= 0.5 {
            return;
        }
        let y = self
            .m
            .canaux
            .get(&id((i, "y")))
            .map(|c| c.0.v)
            .unwrap_or(0.0)
            .clamp(0.0, max);
        let l = (cadre.h * cadre.h / contenu).max(28.0);
        let piste = rect(cadre.droite() - 12.0, cadre.y + 3.0, 12.0, cadre.h - 6.0);
        let py = piste.y + (piste.h - l) * (y / max);
        let zid = id((i, "barre"));
        self.couche_debut();
        let r = self.zone(zid, rect(piste.x, py, piste.l, l));
        self.couche_fin();
        let temps = self.e.temps;
        let d = self.m.defils.entry(i).or_default();
        if r.debut {
            d.saisie = Some(d.cible);
        }
        if let (Some(s), Some(t)) = (d.saisie, r.tire) {
            d.cible = (s + t.y * max / (piste.h - l).max(1.0)).clamp(0.0, max);
            d.vu = temps;
        }
        if r.fin {
            d.saisie = None;
        }
        let recent = temps - d.vu < 0.9;
        let montre = r.survol || r.tenu || recent;
        if recent {
            self.reveille_dans(0.95);
        }
        let a = self.oui(id((i, "vue")), montre, Ressort::de(0.28, 0.0));
        let g = self.oui(id((i, "gros")), r.survol || r.tenu, Ressort::VIF);
        let e = 3.0 + 3.0 * g;
        let c = self.th.texte.alpha(0.18 + 0.24 * a + 0.1 * g);
        self.t
            .arrondi(rect(piste.droite() - 3.5 - e, py, e, l), e / 2.0, c);
    }

    // ------------------------------------------------------------ bulles d'aide

    /// Nom d'un bouton sans texte, après un court survol.
    pub fn bulle(&mut self, i: Id, survol: bool, r: Rect, texte: &str, dessus: bool) {
        const ATTENTE: f64 = 0.45;
        let t = self.e.temps;
        if !survol {
            if self.m.bulle.is_some_and(|b| b.0 == i) {
                self.m.bulle = None;
            }
            return;
        }
        if self.m.bulle.is_none_or(|b| b.0 != i) {
            self.m.bulle = Some((i, t));
        }
        let depuis = t - self.m.bulle.map(|b| b.1).unwrap_or(t);
        if depuis < ATTENTE {
            self.reveille_dans((ATTENTE - depuis) as f32 + 0.001);
            return;
        }
        let a = self.anim_de(id((i, "bulle")), 0.0, 1.0, Ressort::de(0.2, 0.0));
        let st = crate::composants::T_PETIT;
        let m = self.mise(texte, st, None);
        let (l, h) = (m.l + 18.0, 26.0);
        let y = if dessus { r.y - h - 7.0 } else { r.bas() + 7.0 };
        let x = (r.centre().x - l / 2.0).clamp(6.0, (self.l - l - 6.0).max(6.0));
        let b = rect(self.net(x), self.net(y), l, h);
        let fond = self.th.verre_plein;
        self.t.groupe(a, b.gonfle(16.0));
        self.t.ombre(b, 7.0, 14.0, 4.0, self.th.noir_ombre(0.20));
        self.t.arrondi(b, 7.0, fond);
        self.t.bord(b, 7.0, self.px(), self.th.verre_bord);
        self.t
            .texte(&m, b.x + 9.0, b.y + (h - m.h) / 2.0, self.th.texte);
        self.t.fin_groupe();
    }
}
