//! Vignettes des dernières captures, empilées dans un coin. Les gestes viennent au survol.

use super::Presence;
use crate::anim::{borne, entree, Ressort};
use crate::app::{au_coin, Geste, Msg};
use crate::composants::{Genre, T_FORT, T_PETIT_FORT};
use crate::couleur::{hexa, BLANC};
use crate::geo::{pt, rect, Affine, Rect};
use crate::icones::Icone;
use crate::modele::reglages::Coin;
use crate::pixels::{Image, Pixels};
use crate::texte::{Famille, Style};
use crate::ui::{id, Curseur, Ui};

pub const LARGEUR: f32 = 244.0;
const MARGE: f32 = 20.0;
const ECART: f32 = 12.0;
pub const MAX: usize = 4;
pub const RAYON: f32 = 12.0;
const ANNULER_S: f64 = 4.0;
/// Colonne assez large pour l'ombre et l'arrivée par le côté.
pub const COLONNE: f32 = LARGEUR + 2.0 * 64.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Etat {
    Copiee,
    Enregistree,
}

pub struct Carte {
    pub id: u32,
    /// Image réduite, puis la même très floue pour remplir les bandes.
    image: Image,
    fond: Image,
    /// L'image dépolie, sous les boutons ; faite au premier survol.
    depolie: Option<Image>,
    /// Film : sa durée en clair.
    pub film: Option<String>,
    /// Tient encore l'écran jusqu'à cette date, une fois la souris partie.
    reste: f32,
    duree: f32,
    dernier: f64,
    etat: Option<(Etat, f64)>,
    sortie: Option<f64>,
    supprimee: Option<f64>,
    /// L'envol du voile finit ici : la carte apparaît posée, sans arriver par le côté.
    posee: bool,
    attend: bool,
    glisse: bool,
}

/// Hauteur d'une carte d'après la forme de l'image.
pub fn hauteur(l: u32, h: u32) -> f32 {
    (LARGEUR * h as f32 / l.max(1) as f32).clamp(104.0, 178.0)
}

/// Copie réduite pour la carte, à la définition de l'écran. Une image qui s'envole du bureau
/// reste entière ; une longue page se montre par son début.
pub fn reduite(p: &Pixels, k: f32, vole: bool) -> Pixels {
    let (l, h) = ((LARGEUR * k).ceil() as u32, (178.0 * k).ceil() as u32);
    if vole {
        p.vignette(l, h)
    } else {
        p.apercu(l, h)
    }
}

impl Carte {
    pub fn new(id: u32, reduite: Image, duree: u32, posee: bool) -> Carte {
        let fond = floue(&reduite);
        Carte {
            id,
            image: reduite,
            fond,
            depolie: None,
            film: None,
            reste: duree as f32,
            duree: duree as f32,
            dernier: 0.0,
            etat: None,
            sortie: None,
            supprimee: None,
            posee,
            attend: false,
            glisse: false,
        }
    }
    pub fn film(mut self, duree: String) -> Carte {
        self.film = Some(duree);
        self
    }
    pub fn image(&self) -> Image {
        self.image.clone()
    }
    fn hauteur_vue(&self) -> f32 {
        if self.supprimee.is_some() {
            44.0
        } else {
            hauteur(self.image.l, self.image.h)
        }
    }
    pub fn dit(&mut self, e: Etat, temps: f64) {
        self.etat = Some((e, temps));
    }
    pub fn part(&mut self, temps: f64) {
        self.sortie.get_or_insert(temps);
    }
    pub fn supprime(&mut self, temps: f64) {
        self.supprimee = Some(temps);
    }
    pub fn revient(&mut self) {
        self.supprimee = None;
        self.reste = self.duree.max(3.0);
    }
    pub fn partie(&self) -> bool {
        self.sortie.is_some()
    }
    /// Pendant l'envol, la place est tenue mais rien n'est montré.
    pub fn attend(&mut self, oui: bool) {
        self.attend = oui;
    }
    pub fn attendue(&self) -> bool {
        self.attend
    }
    /// Un glisser vers une autre application est en cours : la carte ne s'en va pas.
    pub fn glisse(&mut self, oui: bool) {
        self.glisse = oui;
    }
}

pub struct Vignettes {
    pub cartes: Vec<Carte>,
    pub coin: Coin,
    pub presence: Presence,
}

/// Place de la carte de rang `n` (0 : au coin), dans la fenêtre.
fn place(coin: Coin, (l, h): (f32, f32), hauteurs: impl Iterator<Item = f32>, moi: f32) -> Rect {
    let mut r = au_coin(
        rect(64.0 - MARGE, 0.0, l - 2.0 * (64.0 - MARGE), h),
        coin,
        LARGEUR,
        moi,
        MARGE,
    );
    for x in hauteurs {
        r.y += match coin {
            Coin::BasGauche | Coin::BasDroite => -(x + ECART),
            _ => x + ECART,
        };
    }
    r
}

impl Vignettes {
    pub fn new(coin: Coin) -> Vignettes {
        Vignettes {
            cartes: Vec::new(),
            coin,
            presence: Presence::default(),
        }
    }

    /// Celles dont la suppression peut encore s'annuler.
    pub fn supprimees(&self) -> Vec<u32> {
        let l = self.cartes.iter().filter(|c| c.supprimee.is_some());
        l.map(|c| c.id).collect()
    }

    pub fn carte(&mut self, id: u32) -> Option<&mut Carte> {
        self.cartes.iter_mut().find(|c| c.id == id)
    }

    /// Ajoute une carte au coin ; les plus anciennes s'en vont si elles sont trop nombreuses,
    /// ou trop hautes pour la colonne.
    pub fn ajoute(&mut self, c: Carte, colonne: f32, temps: f64) {
        self.cartes.insert(0, c);
        let (mut n, mut haut) = (0, MARGE);
        for c in self.cartes.iter_mut().filter(|c| !c.partie()) {
            n += 1;
            haut += c.hauteur_vue() + ECART;
            if n > MAX || n > 1 && haut > colonne {
                c.part(temps);
            }
        }
    }

    /// Où l'envol doit poser une image de cette forme, relatif à la fenêtre des vignettes.
    pub fn cible(coin: Coin, fenetre: (f32, f32), l: u32, h: u32) -> Rect {
        place(coin, fenetre, std::iter::empty(), hauteur(l, h))
    }

    pub fn peindre(&mut self, ui: &mut Ui) {
        let t = ui.e.temps;
        let taille = (ui.l, ui.h);
        let coin = self.coin;
        let gauche = matches!(coin, Coin::BasGauche | Coin::HautGauche);
        let mut avant: Vec<f32> = Vec::new();
        for c in &mut self.cartes {
            let but = c.hauteur_vue();
            let h = ui.anim(id((c.id, "h")), but, Ressort::SOUPLE);
            let r = place(coin, taille, avant.iter().copied(), h);
            let y = ui.anim(id((c.id, "y")), r.y, Ressort::SOUPLE);
            // Pendant le premier passage, le dernier point est posé : aucune avance.
            if !c.partie() {
                avant.push(h);
            }
            if c.attend {
                continue;
            }
            c.peindre(ui, rect(r.x, y, r.l, h), t, gauche);
        }
        for c in self.cartes.iter().filter(|c| c.finie(t)) {
            if c.supprimee.is_some() {
                ui.dire(Msg::CarteFinie(c.id));
            }
        }
        self.cartes.retain(|c| !c.finie(t));
        if self.cartes.is_empty() {
            ui.dire(Msg::Finie);
        }
    }
}

impl Carte {
    const SORTIE: f32 = 0.18;

    fn finie(&self, t: f64) -> bool {
        self.sortie.is_some_and(|s| (t - s) as f32 >= Self::SORTIE)
    }

    fn peindre(&mut self, ui: &mut Ui, r: Rect, t: f64, gauche: bool) {
        let i = |n: &'static str| id((self.id, n));
        let th = ui.th.clone();
        let anime = th.anime;
        let sens = if gauche { -1.0 } else { 1.0 };
        let entre = if self.posee {
            1.0
        } else {
            ui.anim_de(i("entre"), 0.0, 1.0, Ressort::BRISE)
        };
        let sort = self
            .sortie
            .map(|s| borne((t - s) as f32 / Self::SORTIE))
            .unwrap_or(0.0);
        if self.sortie.is_some() {
            ui.anime = true;
        }
        let s = if anime { entree(sort) } else { sort };
        let dx = sens * ((1.0 - entre) * (r.l + 60.0) + s * 44.0);
        let opacite = 1.0 - s;
        let inerte = self.partie();
        if inerte {
            ui.inerte_debut();
        }
        ui.t.groupe(opacite, r.gonfle(60.0));
        ui.decale(dx, 0.0);
        ui.solide(r);
        let rep = ui.zone_curseur(i("carte"), r, Curseur::Fleche);
        let dedans = ui.souris().is_some_and(|s| r.contient(s)) && !self.partie();

        if self.supprimee.is_some() {
            self.peindre_supprimee(ui, r, t);
        } else {
            self.peindre_image(ui, r, dedans);
            if rep.tire.is_some() && !self.glisse {
                self.glisse = true;
                ui.m.actif = None;
                ui.dire(Msg::Carte(self.id, Geste::Glisser));
            }
            if rep.double {
                ui.dire(Msg::Carte(
                    self.id,
                    if self.film.is_some() {
                        Geste::Lire
                    } else {
                        Geste::Annoter
                    },
                ));
            }
        }
        ui.fin_decale();
        ui.t.fin_groupe();
        if inerte {
            ui.inerte_fin();
        }

        // Le temps ne s'écoule que si la souris est ailleurs.
        let dt = if self.dernier > 0.0 {
            (t - self.dernier) as f32
        } else {
            0.0
        };
        self.dernier = t;
        if self.partie() || self.supprimee.is_some() {
            return;
        }
        if dedans || self.glisse {
            self.reste = self.reste.max(1.5_f32.min(self.duree));
        } else if self.duree > 0.0 {
            self.reste -= dt;
            if self.reste <= 0.0 {
                self.part(t);
                ui.anime = true;
            } else if anime {
                ui.reveille_dans(1.0 / 30.0);
            } else {
                ui.reveille_dans(self.reste);
            }
        }
    }

    fn peindre_image(&mut self, ui: &mut Ui, r: Rect, dedans: bool) {
        let i = |n: &'static str| id((self.id, n));
        let th = ui.th.clone();
        let s = ui
            .oui(i("survol"), dedans, Ressort::de(0.22, 0.0))
            .clamp(0.0, 1.0);
        // Au survol, l'image s'approche d'un rien.
        dessine(ui, r, RAYON, 1.0 + 0.025 * s, 1.0, &self.image, &self.fond);
        ui.coupe(r, RAYON);
        if s > 0.01 {
            let sigma = 5.0 * ui.t.echelle;
            let floue = self
                .depolie
                .get_or_insert_with(|| self.image.flou(sigma).partage());
            ui.t.groupe(s, r);
            ui.t.image_couvre(&self.fond, r, 0.0, 1.0, false);
            ui.t.image(
                &*floue,
                r.ajuste(self.image.l as f32, self.image.h as f32),
                0.0,
                1.0,
            );
            ui.t.remplir(r, hexa(0x0B0E14, 0.40));
            ui.t.fin_groupe();
        }
        if let Some(d) = self.film.clone() {
            self.peindre_film(ui, r, s, &d);
        }

        mot(ui, i("mot"), r, self.etat);
        if s > 0.01 {
            self.gestes(ui, r, s);
        }
        // Temps qui reste.
        if self.duree > 0.0 && ui.th.anime {
            let p = borne(self.reste / self.duree);
            let y = r.bas() - 2.5;
            ui.t.remplir(
                rect(r.x, y, r.l * p, 2.5),
                th.accent.alpha(0.95 * (1.0 - s)),
            );
        }
        ui.fin_coupe();
        arete(ui, r, RAYON, 1.0);
    }

    fn peindre_film(&self, ui: &mut Ui, r: Rect, s: f32, duree: &str) {
        let c = r.centre();
        let a = 1.0 - s;
        ui.t.disque(c, 19.0, hexa(0x14171C, 0.62 * a));
        ui.t.cercle(c, 18.5, 1.0, BLANC.alpha(0.3 * a));
        ui.t.icone(Icone::Lecture, pt(c.x + 1.0, c.y), 19.0, BLANC.alpha(a));
        let st = Style::de(11.0, 600).famille(Famille::Chiffres);
        let l = ui.largeur(duree, st) + 14.0;
        let b = rect(r.x + 9.0, r.y + 9.0, l, 20.0);
        ui.t.arrondi(b, 10.0, hexa(0x14171C, 0.66));
        ui.texte(b, duree, st.centre(), BLANC);
    }

    fn gestes(&mut self, ui: &mut Ui, r: Rect, s: f32) {
        let i = |n: &'static str| id((self.id, n));
        let c = r.centre();
        ui.t.groupe(s, r);
        if s < 0.5 {
            ui.inerte_debut();
        }
        let film = self.film.is_some();
        // Un film est déjà rangé dans son dossier : on propose de l'y retrouver.
        let (nom, icone, geste) = if film {
            ("Dossier", Icone::Dossier, Geste::Montrer)
        } else {
            ("Enregistrer", Icone::Enregistrer, Geste::Enregistrer)
        };
        let (l1, l2) = (
            ui.largeur_bouton("Copier", true) - 4.0,
            ui.largeur_bouton(nom, true) - 6.0,
        );
        let total = l1 + l2 + 8.0;
        let y = r.bas() - 34.0 - 14.0 + (1.0 - s) * 6.0;
        let mut x = c.x - total / 2.0;
        let mut fait = None;
        if ui
            .bouton(
                i("copier"),
                rect(x, y, l1, 32.0),
                "Copier",
                Some(Icone::Copier),
                Genre::Principal,
            )
            .clic
        {
            fait = Some(Geste::Copier);
        }
        x += l1 + 8.0;
        if ui
            .bouton(
                i("enregistrer"),
                rect(x, y, l2, 32.0),
                nom,
                Some(icone),
                Genre::Leve,
            )
            .clic
        {
            fait = Some(geste);
        }
        let ronds: &[(Geste, Icone, &str)] = if film {
            &[
                (Geste::Fermer, Icone::Fermer, "Fermer"),
                (Geste::Supprimer, Icone::Supprimer, "Supprimer"),
                (Geste::Lire, Icone::Lecture, "Lire"),
            ]
        } else {
            &[
                (Geste::Fermer, Icone::Fermer, "Fermer"),
                (Geste::Supprimer, Icone::Supprimer, "Supprimer"),
                (Geste::Epingler, Icone::Epingler, "Épingler"),
                (Geste::Annoter, Icone::Annoter, "Annoter"),
            ]
        };
        let mut bulles = Vec::new();
        for (n, (g, ic, nom)) in ronds.iter().enumerate() {
            let b = rect(
                r.droite() - 10.0 - 30.0 - n as f32 * 36.0,
                r.y + 10.0 - (1.0 - s) * 6.0,
                30.0,
                30.0,
            );
            let zi = id((self.id, *nom));
            let rep = ui.bouton_icone_si(zi, b, *ic, 16.0, Genre::Voile, true);
            bulles.push((zi, rep.survol, b, *nom));
            if rep.clic {
                fait = Some(*g);
            }
        }
        for (zi, survol, b, nom) in bulles {
            ui.bulle(zi, survol, b, nom, false);
        }
        if s < 0.5 {
            ui.inerte_fin();
        }
        ui.t.fin_groupe();
        if let Some(g) = fait {
            if g == Geste::Fermer {
                let t = ui.e.temps;
                self.part(t);
            }
            ui.dire(Msg::Carte(self.id, g));
        }
    }

    fn peindre_supprimee(&mut self, ui: &mut Ui, r: Rect, t: f64) {
        let i = |n: &'static str| id((self.id, n));
        let depuis = t - self.supprimee.unwrap_or(t);
        let a = ui
            .anim_de(i("supprimee"), 0.0, 1.0, Ressort::VIF)
            .clamp(0.0, 1.0);
        ui.panneau(r, RAYON, crate::composants::Fond::Plein);
        let th = ui.th.clone();
        ui.coupe(r, RAYON);
        let texte = if self.film.is_some() {
            "Film supprimé"
        } else {
            "Capture supprimée"
        };
        ui.texte(
            rect(r.x + 14.0, r.y, r.l, r.h),
            texte,
            crate::composants::T_CORPS,
            th.texte.alpha(a),
        );
        let l = ui.largeur("Annuler", T_FORT) + 22.0;
        let b = rect(r.droite() - l - 7.0, r.centre().y - 15.0, l, 30.0);
        if ui
            .bouton(i("annuler"), b, "Annuler", None, Genre::Discret)
            .clic
        {
            self.revient();
            ui.dire(Msg::Carte(self.id, Geste::Annuler));
        }
        let p = 1.0 - borne((depuis / ANNULER_S) as f32);
        ui.t.remplir(rect(r.x, r.bas() - 2.5, r.l * p, 2.5), th.accent.alpha(0.9));
        ui.fin_coupe();
        if depuis >= ANNULER_S {
            self.part(t);
            ui.anime = true;
        } else if th.anime {
            ui.reveille_dans(1.0 / 30.0);
        } else {
            ui.reveille_dans((ANNULER_S - depuis) as f32);
        }
    }
}

/// Mot bref sur une carte : copiée, enregistrée.
pub fn mot(ui: &mut Ui, i: crate::ui::Id, r: Rect, etat: Option<(Etat, f64)>) {
    const DUREE: f64 = 1.8;
    let t = ui.e.temps;
    let dit = etat.filter(|e| t - e.1 < DUREE);
    if let Some((_, depuis)) = dit {
        ui.reveille_dans((DUREE - (t - depuis)) as f32 + 0.01);
    }
    let a = ui.oui(i, dit.is_some(), Ressort::VIF).clamp(0.0, 1.0);
    if a < 0.01 {
        return;
    }
    let (e, depuis) = etat.unwrap_or((Etat::Copiee, t));
    let nom = if e == Etat::Copiee {
        "Copié"
    } else {
        "Enregistré"
    };
    let l = ui.largeur(nom, T_PETIT_FORT) + 42.0;
    let b = rect(r.x + 9.0, r.bas() - 9.0 - 28.0, l, 28.0);
    ui.t.groupe(a, b.gonfle(14.0));
    ui.t.pousse(Affine::autour(b.centre(), 0.9 + 0.1 * a, 0.0));
    ui.t.arrondi(b, 14.0, hexa(0x14171C, 0.78));
    ui.t.bord(b, 14.0, ui.px(), BLANC.alpha(0.20));
    let encre = crate::couleur::hex(0x06210F);
    ui.coche_dessinee(
        pt(b.x + 15.0, b.centre().y),
        7.5,
        (t - depuis) as f32,
        crate::couleur::hex(0x6BDD8F),
        encre,
    );
    ui.texte(rect(b.x + 28.0, b.y, l, b.h), nom, T_PETIT_FORT, BLANC);
    ui.t.retire();
    ui.t.fin_groupe();
}

/// Une image posée en carte : son ombre, elle-même en entier, et dessous la même très floue
/// qui remplit ce qu'elle ne couvre pas. `pose` : de 0 (à plat) à 1 (en l'air).
pub fn dessine(
    ui: &mut Ui,
    r: Rect,
    rayon: f32,
    zoom: f32,
    pose: f32,
    image: &Image,
    fond: &Image,
) {
    let th = ui.th.clone();
    ui.t.ombre(r, rayon, 34.0, 13.0, th.noir_ombre(0.28 * pose));
    ui.t.ombre(r, rayon, 6.0, 2.0, th.noir_ombre(0.16 * pose));
    ui.t.clip(crate::dessin::Forme::Arrondi(r, rayon));
    let place = r.ajuste(image.l as f32, image.h as f32);
    if place.l < r.l - 0.6 || place.h < r.h - 0.6 {
        ui.t.remplir(r, th.verre_plein);
        ui.t.image_couvre(fond, r, 0.0, 1.0, false);
        ui.t.remplir(r, th.verre_plein.alpha(0.35));
    }
    ui.t.pousse(Affine::autour(r.centre(), zoom, 0.0));
    ui.t.image(image, place, 0.0, 1.0);
    ui.t.retire();
    ui.t.fin_clip();
}

/// Le bord fin de la carte.
pub fn arete(ui: &mut Ui, r: Rect, rayon: f32, a: f32) {
    let px = ui.px();
    let clair = BLANC.alpha(if ui.th.sombre { 0.16 } else { 0.42 } * a);
    let bord = ui.th.verre_bord.alpha(a);
    ui.t.bord(r, rayon, px, clair);
    ui.t.bord(r.gonfle(px), rayon + px, px, bord);
}

/// La même image, minuscule et floue.
pub fn floue(reduite: &Pixels) -> Image {
    reduite.vignette(40, 40).flou(4.0).partage()
}
