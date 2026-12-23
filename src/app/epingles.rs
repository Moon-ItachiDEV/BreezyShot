//! Captures épinglées à l'écran.

use super::*;
use crate::geo::pt;
use crate::vues::epingle::Epingle;

const MAX: usize = 12;
/// Décalage d'une épingle posée sur une autre, en unités logiques.
const CASCADE: f32 = 28.0;

impl App {
    /// Vrai, et le bandeau le dit, quand il n'y a plus de place.
    pub(super) fn epingles_pleines(&mut self) -> bool {
        let n = self
            .vues
            .keys()
            .filter(|f| matches!(f, Fen::Epingle(_)))
            .count();
        if n >= MAX {
            self.erreur(
                "Impossible d'épingler la capture",
                "Fermez une capture épinglée pour en ajouter une autre.",
                false,
            );
        }
        n >= MAX
    }

    pub(super) fn epingle(&mut self, s: Source, en: Option<(i32, i32)>) -> bool {
        if self.epingles_pleines() {
            return false;
        }
        match s.prets().cloned() {
            Some(i) => self.pose_epingle(i, en),
            None => self.effets.push(Effet::Fil(Box::new(move || {
                Ev::Relue(Relue::Epingler(en), s.pixels())
            }))),
        }
        true
    }

    /// Sans place voulue : au milieu de l'écran du pointeur, chacune un peu plus bas.
    pub(super) fn pose_epingle(&mut self, image: Image, en: Option<(i32, i32)>) {
        let e = en
            .map(|p| self.ecran_en(p))
            .unwrap_or_else(|| self.ecran_du_pointeur());
        let t = e.travail;
        let (l, h) = (image.l as f32, image.h as f32);
        let zoom = (t.l as f32 * 0.8 / l).min(t.h as f32 * 0.8 / h).min(1.0);
        let mut p = en.unwrap_or((
            t.x + ((t.l as f32 - l * zoom) / 2.0) as i32,
            t.y + ((t.h as f32 - h * zoom) / 2.0) as i32,
        ));
        let pas = (CASCADE * e.k) as i32;
        while self.vues.values().any(|v| match v {
            Vue::Epingle(v) => {
                let c = v.coin();
                (c.x - p.0 as f32).abs() < pas as f32 / 2.0
                    && (c.y - p.1 as f32).abs() < pas as f32 / 2.0
            }
            _ => false,
        }) {
            p = (p.0 + pas, p.1 + pas);
        }
        let mut v = Epingle::new(image, p, zoom);
        let r = v.fenetre(e.k, None);
        v.origine = (r.x, r.y);
        let f = Fen::Epingle(self.jeton());
        let pose = Pose {
            r,
            k: e.k,
            genre: Genre::Epingle,
            titre: "BreezyShot",
            min: None,
        };
        self.ouvre(f, Vue::Epingle(Box::new(v)), pose);
    }

    /// La fenêtre se cale sur l'image, sur l'écran où elle se trouve.
    pub(super) fn suit_epingle(&mut self, f: Fen) {
        let Some(Vue::Epingle(v)) = self.vues.get(&f) else {
            return;
        };
        let c = v.place().centre();
        let k = self.ecran_en((c.x as i32, c.y as i32)).k;
        let Some(Vue::Epingle(v)) = self.vues.get_mut(&f) else {
            return;
        };
        let r = v.fenetre(k, self.poses.get(&f).map(|p| p.r));
        v.origine = (r.x, r.y);
        let pose = Pose {
            r,
            k,
            genre: Genre::Epingle,
            titre: "BreezyShot",
            min: None,
        };
        self.place(f, pose);
        // Dans la même fenêtre, l'image a pu bouger.
        self.sales.insert(f);
    }

    /// Un écran est parti : ses épingles reviennent sur l'écran principal.
    pub(super) fn ramene_epingles(&mut self) {
        let l: Vec<Fen> = self.vues.keys().copied().collect();
        for f in l {
            let Some(Vue::Epingle(v)) = self.vues.get_mut(&f) else {
                continue;
            };
            let c = v.place().centre();
            let vue = |e: &Ecran| e.r.contient(c.x as i32, c.y as i32);
            if let Some(t) = self.ecrans.first().map(|e| e.travail) {
                if !self.ecrans.iter().any(vue) {
                    v.deplace(pt(t.x as f32 + 40.0, t.y as f32 + 40.0));
                }
                self.suit_epingle(f);
            }
        }
    }

    pub(super) fn bouge_epingle(&mut self, f: Fen, debut: bool) {
        let (Fen::Epingle(id), p) = (f, self.pointeur) else {
            return;
        };
        let Some(Vue::Epingle(v)) = self.vues.get_mut(&f) else {
            return;
        };
        if debut {
            self.prise = Some((id, p));
            return;
        }
        // Pas à pas : l'image peut aussi changer de taille entre deux.
        let Some((i, de)) = self.prise else { return };
        if i == id && p != de {
            let c = v.coin();
            v.deplace(pt(c.x + (p.0 - de.0) as f32, c.y + (p.1 - de.1) as f32));
            self.prise = Some((id, p));
            self.suit_epingle(f);
        }
    }

    pub(super) fn geste_epingle(&mut self, f: Fen, g: Geste) {
        let Fen::Epingle(id) = f else { return };
        let ms = self.maintenant();
        let Some(Vue::Epingle(v)) = self.vues.get(&f) else {
            return;
        };
        let s = Source::de(v.image.clone());
        match g {
            Geste::Copier => self
                .effets
                .push(Effet::Copie(Pour::Epingle(id), Contenu::Image(s))),
            Geste::Annoter => self.annote(s, ms),
            _ => {}
        }
    }
    pub(super) fn epingle_copiee(&mut self, id: u32) {
        let t = self.temps;
        if let Some(Vue::Epingle(v)) = self.vues.get_mut(&Fen::Epingle(id)) {
            v.copiee(t);
            self.sales.insert(Fen::Epingle(id));
        }
    }
}
