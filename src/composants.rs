//! Composants communs : boutons, interrupteur, segments, curseur, champ, listes, cartes.

use crate::anim::{sortie, Ressort};
use crate::couleur::{Couleur, Pinceau, BLANC};
use crate::dessin::{Forme, Trait};
use crate::geo::{pt, rect, Affine, Pt, Rect};
use crate::icones::{traces, Icone};
use crate::texte::{Famille, Style};
use crate::ui::{id, Curseur, EtatChamp, Frappe, Id, Rep, Touche, Ui};

pub const T_PETIT: Style = Style::de(12.0, 400);
pub const T_PETIT_FORT: Style = Style::de(12.0, 600);
pub const T_CORPS: Style = Style::de(13.5, 400);
/// La pastille « Pro ».
pub const T_PRO: Style = Style::de(10.5, 700);
pub const T_FORT: Style = Style::de(13.5, 600);
pub const T_SOUS_TITRE: Style = Style::de(16.0, 600);
pub const T_TITRE: Style = Style::de(25.0, 600);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Genre {
    /// Action principale : plein, accent.
    Principal,
    /// Bouton posé, fond clair levé.
    Leve,
    /// Rien au repos, un fond au survol.
    Discret,
    Danger,
    /// Sur une image : verre sombre.
    Voile,
}

impl Ui<'_> {
    /// Anneau de focus clavier.
    pub fn anneau(&mut self, rep: &Rep, r: Rect, rayon: f32) {
        if rep.focus && self.m.focus_visible {
            let c = self.th.accent;
            self.t.bord(r.gonfle(3.0), rayon + 3.0, 2.0, c);
        }
    }

    /// Fond d'un bouton et son enfoncement ; rend l'échelle appliquée au contenu.
    fn fond_bouton(&mut self, i: Id, r: Rect, rayon: f32, g: Genre, rep: &Rep, actif: bool) {
        let s = self.oui(id((i, "s")), rep.survol && actif, Ressort::VIF);
        let p = self.oui(id((i, "p")), rep.tenu && rep.survol && actif, Ressort::VIF);
        let th = self.th.clone();
        let px = self.px();
        match g {
            Genre::Principal | Genre::Danger => {
                let (haut, bas) = if g == Genre::Danger {
                    let d = th.danger;
                    (d.vers(BLANC, 0.10), d)
                } else {
                    (th.accent_haut, th.accent_bas)
                };
                if !th.contraste {
                    let o = bas.alpha(0.30 + 0.12 * s - 0.2 * p);
                    self.t
                        .ombre(r.marges(1.0, 0.0), rayon, 10.0 + 4.0 * s, 3.0 + s, o);
                }
                let e = 0.06 * s - 0.05 * p;
                let v = |c: Couleur| {
                    if e >= 0.0 {
                        c.vers(BLANC, e)
                    } else {
                        c.vers(crate::couleur::NOIR, -e)
                    }
                };
                self.t
                    .arrondi(r, rayon, Pinceau::vertical(r.y, r.bas(), v(haut), v(bas)));
                self.t.bord(
                    r,
                    rayon,
                    px,
                    Pinceau::vertical(r.y, r.bas(), BLANC.alpha(0.34), BLANC.alpha(0.04)),
                );
            }
            Genre::Leve => {
                self.t.ombre(r, rayon, 3.0, 1.0, th.noir_ombre(0.09));
                self.t.arrondi(r, rayon, th.leve);
                self.t.arrondi(r, rayon, th.survol.alpha(s * 0.8 + p * 0.8));
                self.t.bord(r, rayon, px, th.leve_bord);
            }
            Genre::Discret => {
                self.t
                    .arrondi(r, rayon, th.survol.alpha(s).vers(th.appui, p));
            }
            Genre::Voile => {
                self.t.arrondi(
                    r,
                    rayon,
                    crate::couleur::hexa(0x14171C, 0.52 + 0.20 * s + 0.1 * p),
                );
                self.t.bord(r, rayon, px, BLANC.alpha(0.20 + 0.1 * s));
            }
        }
    }

    fn encre_bouton(&self, g: Genre) -> Couleur {
        match g {
            Genre::Principal => self.th.sur_accent,
            Genre::Danger => {
                if self.th.sombre {
                    crate::couleur::hex(0x2A0508)
                } else {
                    BLANC
                }
            }
            Genre::Voile => BLANC,
            _ => self.th.texte,
        }
    }

    /// Enfoncement commun : le contenu se tasse et rebondit au relâché.
    pub fn presse_debut(&mut self, i: Id, r: Rect, rep: &Rep) {
        let k = self.anim(
            id((i, "k")),
            if rep.tenu && rep.survol { 0.955 } else { 1.0 },
            Ressort::TOUCHE,
        );
        self.t.pousse(Affine::autour(r.centre(), k, 0.0));
    }
    pub fn presse_fin(&mut self) {
        self.t.retire();
    }

    pub fn largeur_bouton(&self, texte: &str, icone: bool) -> f32 {
        self.largeur(texte, T_FORT) + if icone { 24.0 } else { 0.0 } + 28.0
    }

    pub fn bouton(&mut self, i: Id, r: Rect, texte: &str, icone: Option<Icone>, g: Genre) -> Rep {
        self.bouton_si(i, r, texte, icone, g, true)
    }

    pub fn bouton_si(
        &mut self,
        i: Id,
        r: Rect,
        texte: &str,
        icone: Option<Icone>,
        g: Genre,
        permis: bool,
    ) -> Rep {
        let rep = if permis {
            self.zone_clavier(i, r, Curseur::Fleche)
        } else {
            Rep::default()
        };
        let rayon = (r.h / 2.0).min(9.0);
        self.anneau(&rep, r, rayon);
        self.presse_debut(i, r, &rep);
        self.fond_bouton(i, r, rayon, g, &rep, permis);
        let c = self.encre_bouton(g).alpha(if permis { 1.0 } else { 0.4 });
        let st = if g == Genre::Discret { T_CORPS } else { T_FORT };
        let m = self.mise(texte, st, None);
        let li = if icone.is_some() {
            16.0 + if texte.is_empty() { 0.0 } else { 8.0 }
        } else {
            0.0
        };
        let x = r.centre().x - (m.l + li) / 2.0;
        if let Some(ic) = icone {
            self.t.icone(ic, pt(x + 8.0, r.centre().y), 17.0, c);
        }
        let y = self.net(r.centre().y - m.h / 2.0);
        self.t.texte(&m, self.net(x + li), y, c);
        self.presse_fin();
        rep
    }

    pub fn bouton_icone(&mut self, i: Id, r: Rect, icone: Icone, g: Genre) -> Rep {
        self.bouton_icone_si(i, r, icone, 18.0, g, true)
    }

    pub fn bouton_icone_si(
        &mut self,
        i: Id,
        r: Rect,
        icone: Icone,
        taille: f32,
        g: Genre,
        permis: bool,
    ) -> Rep {
        let rep = if permis {
            self.zone_clavier(i, r, Curseur::Fleche)
        } else {
            Rep::default()
        };
        let rayon = if g == Genre::Voile {
            r.h / 2.0
        } else {
            (r.h * 0.28).min(10.0)
        };
        self.anneau(&rep, r, rayon);
        self.presse_debut(i, r, &rep);
        self.fond_bouton(i, r, rayon, g, &rep, permis);
        let c = self.encre_bouton(g).alpha(if permis { 1.0 } else { 0.34 });
        self.t.icone(icone, r.centre(), taille, c);
        self.presse_fin();
        rep
    }

    /// Interrupteur « Glissière » : coche et croix dans la piste, le rond s'étire.
    pub fn interrupteur(&mut self, i: Id, droite: f32, cy: f32, v: bool) -> bool {
        let r = rect(droite - 46.0, cy - 13.0, 46.0, 26.0);
        let rep = self.zone_clavier(i, r, Curseur::Fleche);
        let v = if rep.clic { !v } else { v };
        let p = self.oui(id((i, "v")), v, Ressort::de(0.34, 0.22));
        let c = self.oui(id((i, "c")), v, Ressort::VIF);
        let s = self.oui(id((i, "s")), rep.survol, Ressort::VIF);
        let a = self.oui(id((i, "a")), rep.tenu && rep.survol, Ressort::TOUCHE);
        let th = self.th.clone();
        self.anneau(&rep, r, 13.0);
        let eteint = th
            .texte
            .alpha(if th.sombre { 0.20 } else { 0.17 } + 0.05 * s);
        let (haut, bas) = (
            th.accent_haut.vers(BLANC, 0.08 * s),
            th.accent_bas.vers(BLANC, 0.08 * s),
        );
        self.t.arrondi(
            r,
            13.0,
            Pinceau::vertical(r.y, r.bas(), eteint.vers(haut, c), eteint.vers(bas, c)),
        );
        self.t
            .bord(r, 13.0, self.px(), th.texte.alpha(0.09 * (1.0 - c)));
        // Coche à gauche une fois allumé, croix à droite éteint.
        let coche = &traces(Icone::Coche)[0].0;
        if c > 0.02 {
            self.t.pousse(
                Affine::deplace(-10.0, -10.0)
                    .puis(Affine::echelle(0.56))
                    .puis(Affine::deplace(r.x + 13.0, cy)),
            );
            self.t
                .tracer(coche.jusqu_a(c), Trait::de(3.0), th.sur_accent.alpha(c));
            self.t.retire();
        }
        if c < 0.98 {
            let d = 2.7;
            let o = pt(r.droite() - 13.0, cy);
            let k = th.texte.alpha(0.55 * (1.0 - c));
            self.t
                .segment(pt(o.x - d, cy - d), pt(o.x + d, cy + d), 1.5, k);
            self.t
                .segment(pt(o.x + d, cy - d), pt(o.x - d, cy + d), 1.5, k);
        }
        let etire = 5.0 * a + (1.0 - (2.0 * p - 1.0).abs().min(1.0)) * 5.0;
        let d = 20.0;
        let course = r.l - 6.0 - d;
        let x = r.x + 3.0 + course * p - etire * p.clamp(0.0, 1.0);
        let rond = rect(x, cy - d / 2.0, d + etire, d);
        self.t.ombre(
            rond,
            d / 2.0,
            5.0,
            1.5,
            crate::couleur::hexa(0x000000, 0.26),
        );
        self.t.arrondi(rond, d / 2.0, BLANC);
        rep.clic
    }

    /// Choix en segments ; la pastille glisse d'un choix à l'autre.
    pub fn segments(&mut self, i: Id, r: Rect, choix: &[&str], actuel: usize) -> Option<usize> {
        let mut rendu = None;
        let th = self.th.clone();
        let n = choix.len().max(1) as f32;
        let larg: Vec<f32> = choix
            .iter()
            .map(|c| self.largeur(c, T_FORT) + 22.0)
            .collect();
        let libre = (r.l - 6.0 - larg.iter().sum::<f32>()) / n;
        self.t.arrondi(r, 9.0, th.sillon);
        let mut x = r.x + 3.0;
        let cases: Vec<Rect> = larg
            .iter()
            .map(|l| {
                let c = rect(x, r.y + 3.0, l + libre, r.h - 6.0);
                x += l + libre;
                c
            })
            .collect();
        if let Some(c) = cases.get(actuel) {
            let p = self.anim_rect(id((i, "pastille")), *c, Ressort::SOUPLE);
            self.t.ombre(p, 7.0, 5.0, 1.5, th.noir_ombre(0.14));
            self.t.arrondi(p, 7.0, th.leve);
            self.t.bord(p, 7.0, self.px(), th.leve_bord);
        }
        let groupe = self.zone_groupe(i, r);
        if let Some(d) = groupe {
            let k = (actuel as i32 + d).clamp(0, choix.len().max(1) as i32 - 1) as usize;
            rendu = Some(k);
        }
        for (k, (c, nom)) in cases.iter().zip(choix).enumerate() {
            let zi = id((i, k));
            let rep = self.zone(zi, *c);
            if rep.debut && k != actuel {
                rendu = Some(k);
            }
            let a = self.oui(id((zi, "a")), k == actuel, Ressort::VIF);
            let s = self.oui(id((zi, "s")), rep.survol, Ressort::VIF);
            let coul = th.texte2.vers(th.texte, (a + s * 0.6).min(1.0));
            let st = if k == actuel { T_FORT } else { T_CORPS };
            self.texte(*c, nom, st.centre(), coul);
        }
        rendu
    }

    /// Un arrêt de tabulation pour un groupe : flèches pour changer.
    pub fn zone_groupe(&mut self, i: Id, r: Rect) -> Option<i32> {
        let rep = self.zone_clavier(id((i, "groupe")), rect(r.x, r.y, 0.0, 0.0), Curseur::Fleche);
        let rep = Rep {
            focus: rep.focus,
            ..Rep::default()
        };
        self.anneau(&rep, r, 9.0);
        if !(rep.focus && self.m.focus_visible) {
            return None;
        }
        if self.touche(Touche::Droite) || self.touche(Touche::Bas) {
            return Some(1);
        }
        if self.touche(Touche::Gauche) || self.touche(Touche::Haut) {
            return Some(-1);
        }
        None
    }

    /// Curseur continu de 0 à 1. Rend la nouvelle valeur pendant le geste.
    pub fn curseur_valeur(
        &mut self,
        i: Id,
        r: Rect,
        v: f32,
        teinte: Option<Pinceau>,
    ) -> Option<f32> {
        let rep = self.zone_clavier(i, r.gonfle(4.0), Curseur::Fleche);
        let mut n = None;
        let bord = 9.0;
        let course = r.l - 2.0 * bord;
        if rep.tenu {
            if let Some(s) = self.souris() {
                n = Some(((s.x - r.x - bord) / course).clamp(0.0, 1.0));
            }
        }
        if rep.focus && self.m.focus_visible {
            let mut d = 0.0;
            if self.touche(Touche::Droite) || self.touche(Touche::Haut) {
                d += 0.05;
            }
            if self.touche(Touche::Gauche) || self.touche(Touche::Bas) {
                d -= 0.05;
            }
            if d != 0.0 {
                n = Some((v + d).clamp(0.0, 1.0));
            }
        }
        let v = n.unwrap_or(v).clamp(0.0, 1.0);
        let th = self.th.clone();
        let cy = r.centre().y;
        let x = r.x + bord + course * v;
        let piste = rect(r.x + 2.0, cy - 2.5, r.l - 4.0, 5.0);
        match teinte {
            Some(p) => {
                self.t.arrondi(piste, 2.5, p);
                self.t.bord(piste, 2.5, self.px(), th.texte.alpha(0.12));
            }
            None => {
                self.t.arrondi(piste, 2.5, th.sillon.alpha(1.6));
                self.t.arrondi(
                    rect(piste.x, piste.y, (x - piste.x).max(5.0), 5.0),
                    2.5,
                    th.accent,
                );
            }
        }
        let g = self.oui(id((i, "g")), rep.survol || rep.tenu, Ressort::TOUCHE);
        let rond = 8.0 + 1.2 * g;
        let b = Rect::autour(pt(x, cy), rond * 2.0, rond * 2.0);
        self.t
            .ombre(b, rond, 6.0, 1.5, crate::couleur::hexa(0x000000, 0.28));
        self.t.disque(pt(x, cy), rond, BLANC);
        self.t.cercle(
            pt(x, cy),
            rond - self.px() / 2.0,
            self.px(),
            crate::couleur::hexa(0x000000, 0.14),
        );
        self.t.disque(pt(x, cy), 3.6 + 0.9 * g, th.accent);
        self.anneau(&rep, b, rond);
        n
    }

    /// Champ de texte sur une ligne. Vrai pour (changé, validé par Entrée).
    pub fn champ(
        &mut self,
        i: Id,
        r: Rect,
        v: &mut String,
        indice: &str,
        mono: bool,
    ) -> (bool, bool) {
        let rep = self.zone_clavier_champ(i, r);
        let th = self.th.clone();
        let st = if mono {
            T_PETIT.famille(Famille::Mono)
        } else {
            T_CORPS
        };
        let actif = self.m.focus == Some(i);
        let f = self.oui(id((i, "f")), actif, Ressort::VIF);
        let s = self.oui(id((i, "s")), rep.survol, Ressort::VIF);
        if f > 0.01 {
            self.t
                .bord(r.gonfle(2.5), 9.5, 2.5, th.accent.alpha(0.28 * f));
        }
        self.t.arrondi(r, 7.0, th.champ);
        self.t.bord(
            r,
            7.0,
            self.px().max(1.0),
            th.champ_bord.alpha(1.0 + 0.3 * s).vers(th.accent, f),
        );
        let dedans = r.marges(10.0, 0.0);
        let m = self.mise(v, st, None);
        let temps = self.e.temps;
        // La première fois, le curseur est après le texte.
        let mut e = self.m.champs.remove(&i).unwrap_or(EtatChamp {
            curseur: v.len(),
            ancre: v.len(),
            ..EtatChamp::default()
        });
        e.curseur = borne_car(v, e.curseur);
        e.ancre = borne_car(v, e.ancre);
        let y = self.net(r.centre().y - m.h / 2.0);
        if let Some(p) = self.souris() {
            let o = m.octet_en(p.x - dedans.x + e.decalage, 1.0);
            if rep.debut {
                e.curseur = o;
                if !self.e.mods.maj {
                    e.ancre = o;
                }
                if rep.double {
                    e.ancre = 0;
                    e.curseur = v.len();
                }
                e.mouvement = temps;
            } else if rep.tenu && rep.tire.is_some() {
                e.curseur = o;
                e.mouvement = temps;
            }
        }
        let (mut change, mut valide) = (false, false);
        if actif {
            if self.m.focus_visible && self.e.frappes.is_empty() && e.mouvement == 0.0 {
                e.ancre = 0;
                e.curseur = v.len();
                e.mouvement = temps;
            }
            let avant = v.clone();
            valide = self.saisir(v, &mut e, false);
            change = avant != *v;
        } else {
            e.mouvement = 0.0;
        }
        let m = if change { self.mise(v, st, None) } else { m };
        let (cx, _, _) = m.curseur(e.curseur);
        if cx - e.decalage > dedans.l - 2.0 {
            e.decalage = cx - dedans.l + 2.0;
        }
        if cx < e.decalage {
            e.decalage = cx;
        }
        e.decalage = e.decalage.min((m.l + 2.0 - dedans.l).max(0.0)).max(0.0);
        self.coupe(dedans.marges(-2.0, 1.0), 0.0);
        if v.is_empty() {
            self.texte(dedans, indice, st, th.texte3);
        }
        if actif && e.ancre != e.curseur {
            for (x, _, l, _) in m.bandes(e.ancre, e.curseur) {
                let b = rect(dedans.x - e.decalage + x, r.y + 6.0, l, r.h - 12.0);
                self.t.arrondi(b, 3.0, th.accent.alpha(0.30));
            }
        }
        self.t.texte(&m, dedans.x - e.decalage, y, th.texte);
        if actif && self.e.actif {
            self.caret(
                rect(dedans.x - e.decalage + cx, r.y + 7.0, 1.5, r.h - 14.0),
                e.mouvement,
            );
        }
        self.fin_coupe();
        self.m.champs.insert(i, e);
        (change, valide)
    }

    fn zone_clavier_champ(&mut self, i: Id, r: Rect) -> Rep {
        let garde = std::mem::take(&mut self.e.frappes);
        let rep = self.zone_clavier(i, r, Curseur::Texte);
        self.e.frappes = garde;
        rep
    }

    /// Trait d'insertion qui respire ; donne aussi sa place au clavier du système.
    pub fn caret(&mut self, r: Rect, mouvement: f64) {
        let t = (self.e.temps - mouvement) as f32;
        let phase = t.rem_euclid(1.06);
        let visible = t < 0.5 || !self.th.anime || phase < 0.53;
        self.reveille_dans(0.53 - phase.rem_euclid(0.53) + 0.005);
        let c = self.th.accent.alpha(if visible { 1.0 } else { 0.0 });
        self.t.arrondi(r, r.l / 2.0, c);
        self.saisie_en = Some(self.t.matrice().applique_rect(&r));
    }

    /// Frappes et presse-papiers d'un texte modifiable. Vrai si Entrée valide.
    pub fn saisir(&mut self, v: &mut String, e: &mut crate::ui::EtatChamp, lignes: bool) -> bool {
        let mut valide = false;
        let temps = self.e.temps;
        let remplace = |v: &mut String, e: &mut crate::ui::EtatChamp, t: &str| {
            let (a, b) = (e.curseur.min(e.ancre), e.curseur.max(e.ancre));
            if e.avant.last() != Some(v) {
                e.avant.push(v.clone());
                if e.avant.len() > 100 {
                    e.avant.remove(0);
                }
            }
            v.replace_range(a..b, t);
            e.curseur = a + t.len();
            e.ancre = e.curseur;
        };
        let frappes = std::mem::take(&mut self.e.frappes);
        let mut reste: Vec<Frappe> = Vec::new();
        for f in frappes {
            let c = f.mods.ctrl && !f.mods.alt;
            let avant =
                |v: &str, o: usize| v[..o].char_indices().next_back().map(|x| x.0).unwrap_or(0);
            let apres =
                |v: &str, o: usize| v[o..].chars().next().map(|x| o + x.len_utf8()).unwrap_or(o);
            let mot_avant = |v: &str, o: usize| {
                let t = v[..o].trim_end_matches(|c: char| !c.is_alphanumeric());
                t.rfind(|c: char| !c.is_alphanumeric())
                    .map(|i| apres(v, i))
                    .unwrap_or(0)
                    .min(t.len())
            };
            let mot_apres = |v: &str, o: usize| {
                let s = &v[o..];
                let d = s.find(|c: char| c.is_alphanumeric()).unwrap_or(s.len());
                s[d..]
                    .find(|c: char| !c.is_alphanumeric())
                    .map(|i| o + d + i)
                    .unwrap_or(v.len())
            };
            let bouge = |e: &mut crate::ui::EtatChamp, o: usize| {
                e.curseur = o;
                if !f.mods.maj {
                    e.ancre = o;
                }
            };
            match f.touche {
                Touche::Gauche => {
                    let o = if e.ancre != e.curseur && !f.mods.maj && !c {
                        e.ancre.min(e.curseur)
                    } else if c {
                        mot_avant(v, e.curseur)
                    } else {
                        avant(v, e.curseur)
                    };
                    bouge(e, o);
                }
                Touche::Droite => {
                    let o = if e.ancre != e.curseur && !f.mods.maj && !c {
                        e.ancre.max(e.curseur)
                    } else if c {
                        mot_apres(v, e.curseur)
                    } else {
                        apres(v, e.curseur)
                    };
                    bouge(e, o);
                }
                Touche::Debut => {
                    let o = if lignes && !c {
                        v[..e.curseur].rfind('\n').map(|i| i + 1).unwrap_or(0)
                    } else {
                        0
                    };
                    bouge(e, o);
                }
                Touche::Fin => {
                    let o = if lignes && !c {
                        v[e.curseur..]
                            .find('\n')
                            .map(|i| e.curseur + i)
                            .unwrap_or(v.len())
                    } else {
                        v.len()
                    };
                    bouge(e, o);
                }
                Touche::Retour => {
                    if e.ancre == e.curseur {
                        e.ancre = if c {
                            mot_avant(v, e.curseur)
                        } else {
                            avant(v, e.curseur)
                        };
                    }
                    if e.ancre != e.curseur {
                        remplace(v, e, "");
                    }
                }
                Touche::Suppr => {
                    if e.ancre == e.curseur {
                        e.ancre = if c {
                            mot_apres(v, e.curseur)
                        } else {
                            apres(v, e.curseur)
                        };
                    }
                    if e.ancre != e.curseur {
                        remplace(v, e, "");
                    }
                }
                Touche::Entree if !c => {
                    if lignes {
                        remplace(v, e, "\n");
                    } else {
                        valide = true;
                    }
                }
                Touche::Car('A') if c => {
                    e.ancre = 0;
                    e.curseur = v.len();
                }
                Touche::Car(k @ ('C' | 'X')) if c => {
                    let (a, b) = (e.curseur.min(e.ancre), e.curseur.max(e.ancre));
                    if a < b {
                        self.copie = Some(v[a..b].to_string());
                        if k == 'X' {
                            remplace(v, e, "");
                        }
                    }
                }
                Touche::Car('V') if c => {
                    if let Some(t) = self.e.colle.take() {
                        let t: String = if lignes {
                            t.replace("\r\n", "\n")
                        } else {
                            t.chars().filter(|c| !c.is_control()).collect()
                        };
                        remplace(v, e, &t);
                    }
                }
                Touche::Car('Z') if c => {
                    if let Some(a) = e.avant.pop() {
                        *v = a;
                        e.curseur = borne_car(v, e.curseur.min(v.len()));
                        e.ancre = e.curseur;
                    }
                }
                Touche::Espace | Touche::Car(_) if !c => {}
                _ => {
                    reste.push(f);
                    continue;
                }
            }
            e.mouvement = temps;
        }
        self.e.frappes = reste;
        let t = std::mem::take(&mut self.e.saisie);
        let t: String = t.chars().filter(|c| !c.is_control()).collect();
        if !t.is_empty() {
            remplace(v, e, &t);
            e.mouvement = temps;
        }
        valide
    }

    /// Carte de contenu : fond, bord fin, ombre légère.
    pub fn carte(&mut self, r: Rect, rayon: f32) {
        let th = self.th.clone();
        self.t.ombre(r, rayon, 6.0, 1.5, th.noir_ombre(0.045));
        self.t.arrondi(r, rayon, th.carte);
        self.t.bord(r, rayon, self.px(), th.carte_bord);
    }

    pub fn filet(&mut self, x: f32, y: f32, l: f32) {
        let h = self.px();
        let y = self.net(y);
        let c = self.th.carte_bord;
        self.t.remplir(rect(x, y, l, h), c);
    }
    pub fn filet_v(&mut self, x: f32, y: f32, h: f32) {
        let l = self.px();
        let x = self.net(x);
        let c = self.th.texte.alpha(0.13);
        self.t.remplir(rect(x, y, l, h), c);
    }

    /// Panneau de verre flottant. `fond` : le bureau flouté derrière la fenêtre ; sinon le
    /// verre dépolit ce qui est déjà dessiné dans la fenêtre.
    pub fn panneau(&mut self, r: Rect, rayon: f32, fond: Fond) {
        self.panneau_pose(r, rayon);
        let th = self.th.clone();
        match fond {
            Fond::Dedans if th.transparence => {
                self.t.verre(r, rayon, 20.0);
                self.t.arrondi(r, rayon, th.verre);
            }
            Fond::Bureau(i) if th.transparence => {
                self.t.arrondi(r, rayon, th.verre_plein);
                self.verre_bureau(r, rayon, &i, 1.0);
            }
            _ => self.t.arrondi(r, rayon, th.verre_plein),
        }
        self.reflet(r, rayon);
    }

    /// Panneau opaque dont le verre arrive en fondu, quand l'image du bureau est prête.
    pub fn panneau_fondu(
        &mut self,
        r: Rect,
        rayon: f32,
        fond: &Option<crate::pixels::Image>,
        a: f32,
    ) {
        self.panneau_pose(r, rayon);
        let c = self.th.verre_plein;
        self.t.arrondi(r, rayon, c);
        if let (Some(i), true) = (fond, self.th.transparence) {
            self.verre_bureau(r, rayon, i, a);
        }
        self.reflet(r, rayon);
    }

    fn panneau_pose(&mut self, r: Rect, rayon: f32) {
        let px = self.px();
        let th = self.th.clone();
        self.t.ombre(r, rayon, 46.0, 18.0, th.noir_ombre(0.20));
        self.t.ombre(r, rayon, 9.0, 2.5, th.noir_ombre(0.12));
        self.t.arrondi(r.gonfle(px), rayon + px, th.verre_bord);
    }

    fn verre_bureau(&mut self, r: Rect, rayon: f32, i: &crate::pixels::Image, a: f32) {
        if a <= 0.0 {
            return;
        }
        let vers = rect(0.0, 0.0, self.l, self.h);
        self.t.clip(Forme::Arrondi(r, rayon));
        self.t
            .image_de(i, None, vers, 0.0, a, crate::dessin::Filtre::Lisse);
        self.t.fin_clip();
        let v = self.th.verre;
        self.t.arrondi(r, rayon, v.alpha(a));
    }

    /// La lumière accroche l'arête du haut.
    fn reflet(&mut self, r: Rect, rayon: f32) {
        let (c, px) = (self.th.verre_reflet, self.px());
        self.t.bord(
            r,
            rayon,
            px,
            Pinceau::vertical(r.y, r.bas(), c, c.alpha(0.25)),
        );
    }

    /// Touche de clavier en relief.
    pub fn touche_clavier(&mut self, x: f32, cy: f32, nom: &str) -> f32 {
        let m = self.mise(nom, T_PETIT_FORT, None);
        let l = (m.l + 13.0).max(24.0);
        let r = rect(self.net(x), self.net(cy - 12.0), self.net(l), 23.0);
        let th = self.th.clone();
        self.t.arrondi(
            r.decale(0.0, 1.6),
            6.0,
            th.texte.alpha(if th.sombre { 0.30 } else { 0.17 }),
        );
        self.t.arrondi(r, 6.0, th.leve);
        self.t.bord(r, 6.0, self.px(), th.leve_bord.alpha(1.6));
        self.t.texte(
            &m,
            r.x + (r.l - m.l) / 2.0,
            r.y + (r.h - m.h) / 2.0,
            th.texte,
        );
        l
    }

    /// Pastille « Pro ».
    pub fn pastille_pro(&mut self, x: f32, cy: f32) -> f32 {
        let m = self.mise("Pro", T_PRO, None);
        let r = rect(x, cy - 8.5, m.l + 13.0, 17.0);
        let th = self.th.clone();
        self.t
            .arrondi(r, 8.5, th.accent.alpha(if th.sombre { 0.20 } else { 0.12 }));
        self.t
            .texte(&m, r.x + 6.5, r.centre().y - m.h / 2.0, th.accent_texte);
        r.l
    }

    /// Coche ronde qui se dessine, puis reste. `t` : secondes depuis le début.
    pub fn coche_dessinee(&mut self, c: Pt, r: f32, t: f32, fond: Couleur, encre: Couleur) {
        let k = if self.th.anime {
            crate::anim::elan(t / 0.32)
        } else {
            1.0
        };
        if t < 0.7 && self.th.anime {
            self.anime = true;
        }
        self.t.disque(c, r * k, fond);
        let p = if self.th.anime {
            sortie((t - 0.10) / 0.30)
        } else {
            1.0
        };
        if p > 0.0 {
            let e = r / 10.0;
            self.t.pousse(
                Affine::deplace(-10.0, -10.3)
                    .puis(Affine::echelle(0.98 * e))
                    .puis(Affine::deplace(c.x, c.y)),
            );
            let ch = traces(Icone::Coche)[0].0.jusqu_a(p);
            self.t.tracer(ch, Trait::de(1.9), encre);
            self.t.retire();
        }
    }

    /// Indicateur d'attente : un arc qui tourne et respire.
    pub fn attente(&mut self, c: Pt, r: f32, couleur: Couleur) {
        let t = self.e.temps as f32;
        self.anime = true;
        let e = 1.9 + 1.5 * (t * 2.6).sin();
        let ch = crate::chemin::Chemin::arc(c, r, t * 5.2 - e / 2.0, e);
        self.t.tracer(ch, Trait::de(2.0), couleur);
    }
}

pub enum Fond {
    /// Verre opaque.
    Plein,
    /// Dépolit ce que la fenêtre a déjà dessiné.
    Dedans,
    /// Image floutée du bureau, étendue à toute la fenêtre.
    Bureau(crate::pixels::Image),
}

impl Fond {
    pub fn de(i: &Option<crate::pixels::Image>) -> Fond {
        match i {
            Some(i) => Fond::Bureau(i.clone()),
            None => Fond::Plein,
        }
    }
}

pub fn borne_car(v: &str, o: usize) -> usize {
    let mut o = o.min(v.len());
    while !v.is_char_boundary(o) {
        o -= 1;
    }
    o
}
