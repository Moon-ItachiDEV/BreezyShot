//! Du raccourci à l'image : figer les écrans, choisir, découper, faire partir l'image.

use super::cartes::Depart;
use super::*;
use crate::vues::voile::Mode;

/// Où en est la capture. Une seule à la fois.
#[derive(Default)]
pub enum Etape {
    #[default]
    Libre,
    /// Le retardateur court.
    Attend(Action),
    /// Écrans figés, choix en cours.
    Vise(Visee),
    /// Le texte de la zone est en train d'être lu.
    Lit { jeton: u32, fen: Fen, zone: RectPx },
}

pub struct Visee {
    pub jeton: u32,
    pub action: Action,
    geles: Vec<Gele>,
    /// Choisi avant que les pixels de l'écran soient lus : la suite les attend.
    choix: Option<(u8, RectPx, f32)>,
}

impl Etape {
    pub fn libre(&self) -> bool {
        matches!(self, Etape::Libre)
    }
}

fn mode(a: Action) -> Mode {
    match a {
        Action::Fenetre => Mode::Fenetre,
        Action::Pipette => Mode::Pipette,
        Action::Texte => Mode::Texte,
        Action::Defilante => Mode::Defilante,
        Action::Video | Action::Gif => Mode::Film,
        _ => Mode::Zone,
    }
}

/// Sans rien à choisir : l'image part dès que les pixels sont là.
fn directe(a: Action) -> bool {
    matches!(a, Action::PleinEcran | Action::DerniereZone)
}

impl App {
    pub(super) fn capture(&mut self, a: Action) {
        let a = match a {
            Action::DerniereZone if self.zone_a_refaire().is_none() => Action::Zone,
            a => a,
        };
        match &mut self.etape {
            Etape::Libre => {}
            Etape::Vise(v) if v.choix.is_none() && !directe(v.action) => {
                if v.action == a {
                    return;
                }
                if !directe(a) {
                    // Les écrans sont déjà figés : on change seulement de geste.
                    v.action = a;
                    let m = mode(a);
                    for (f, vue) in &mut self.vues {
                        if let Vue::Voile(o) = vue {
                            o.mode = m;
                            self.sales.insert(*f);
                        }
                    }
                    return;
                }
                self.annule();
            }
            _ => return,
        }
        self.ferme(Fen::Barre);
        self.ferme(Fen::Menu);
        self.ferme(Fen::Bandeau);
        if a.retardable() && self.reglages.retard > 0 {
            self.etape = Etape::Attend(a);
            let e = self.ecran_du_pointeur();
            self.ouvre_decompte(&e, self.reglages.retard as f32);
        } else {
            self.fige(a);
        }
    }

    pub(super) fn termine(&mut self) {
        if self.part_film() {
            return;
        }
        if let Etape::Attend(a) = self.etape {
            self.effets.push(Effet::Echap(false));
            self.ferme(Fen::Decompte);
            self.fige(a);
        }
    }

    fn fige(&mut self, a: Action) {
        let jeton = self.jeton();
        let seul = match a {
            Action::PleinEcran => Some(self.ecran_du_pointeur().num),
            Action::DerniereZone => self.zone_a_refaire().map(|z| z.0.num),
            _ => None,
        };
        self.effets.push(Effet::Gele {
            jeton,
            seul,
            pointeur: self.reglages.pointeur && !matches!(a, Action::Pipette | Action::Texte),
            icones: self.reglages.masquer_icones && a == Action::PleinEcran,
        });
        self.etape = Etape::Vise(Visee {
            jeton,
            action: a,
            geles: Vec::new(),
            choix: None,
        });
    }

    /// La dernière zone, si son écran est toujours là, à la même place.
    fn zone_a_refaire(&self) -> Option<(Ecran, RectPx)> {
        let (e, r) = self.derniere_zone?;
        let ici = self.ecrans.iter().find(|x| x.r == e.r)?;
        Some((*ici, r))
    }

    pub(super) fn gele(&mut self, jeton: u32, g: Gele) {
        let Etape::Vise(v) = &mut self.etape else {
            return;
        };
        if v.jeton != jeton {
            return;
        }
        let (num, action) = (g.ecran.num, v.action);
        v.geles.retain(|x| x.ecran.num != num);
        v.geles.push(g.clone());
        if directe(action) {
            if g.pixels.is_some() {
                self.directe(num, action);
            }
            return;
        }
        let mut o = Voile::new(g.ecran, g.img, mode(action));
        o.cibles = g.cibles;
        o.pixels = g.pixels;
        o.format = self.format_couleur;
        let pose = Pose {
            r: g.ecran.r,
            k: g.ecran.k,
            genre: Genre::Voile,
            titre: "BreezyShot",
            min: None,
        };
        self.ouvre(Fen::Voile(num), Vue::Voile(Box::new(o)), pose);
    }

    pub(super) fn pixels(&mut self, jeton: u32, num: u8, p: crate::pixels::Image) {
        let Etape::Vise(v) = &mut self.etape else {
            return;
        };
        if v.jeton != jeton {
            return;
        }
        let Some(g) = v.geles.iter_mut().find(|g| g.ecran.num == num) else {
            return;
        };
        g.pixels = Some(p.clone());
        let (action, choix) = (v.action, v.choix.take());
        if let Some(Vue::Voile(o)) = self.vues.get_mut(&Fen::Voile(num)) {
            o.pixels = Some(p);
            self.sales.insert(Fen::Voile(num));
        }
        if directe(action) {
            self.directe(num, action);
        } else if let Some((n, r, rayon)) = choix {
            self.zone_choisie(Fen::Voile(n), r, rayon);
        }
    }

    pub(super) fn gel_rate(&mut self, jeton: u32) {
        if matches!(&self.etape, Etape::Vise(v) if v.jeton == jeton) {
            self.annule();
            self.erreur(
                "Impossible de capturer",
                "Windows n'a pas rendu l'image de l'écran.",
                false,
            );
        }
    }

    fn directe(&mut self, num: u8, a: Action) {
        let Some(e) = self.gele_de(num).map(|g| g.ecran) else {
            return;
        };
        let tout = rect_px(0, 0, e.r.l, e.r.h);
        let r = if a == Action::DerniereZone {
            self.zone_a_refaire()
                .map(|z| z.1.inter(&tout))
                .filter(|r| !r.vide())
                .unwrap_or(tout)
        } else {
            tout
        };
        self.zone_choisie(Fen::Voile(num), r, 0.0);
    }

    fn gele_de(&self, num: u8) -> Option<&Gele> {
        match &self.etape {
            Etape::Vise(v) => v.geles.iter().find(|g| g.ecran.num == num),
            _ => None,
        }
    }

    pub(super) fn cible_choisie(&mut self, f: Fen, c: Cible) {
        let Fen::Voile(num) = f else { return };
        let Some(g) = self.gele_de(num) else { return };
        let r = c.r.inter(&rect_px(0, 0, g.ecran.r.l, g.ecran.r.h));
        // Une fenêtre qui dépasse de l'écran n'a pas ses coins : on ne les arrondit pas.
        let rayon = if r == c.r { c.rayon } else { 0.0 };
        self.cible = Some(c.hwnd);
        self.zone_choisie(f, r, rayon);
    }

    /// Zone choisie sur un écran, en pixels de cet écran.
    pub(super) fn zone_choisie(&mut self, f: Fen, r: RectPx, rayon: f32) {
        let Fen::Voile(num) = f else { return };
        let Etape::Vise(v) = &mut self.etape else {
            return;
        };
        let action = v.action;
        let Some(g) = v.geles.iter().find(|g| g.ecran.num == num).cloned() else {
            return;
        };
        let cible = self.cible.take();
        if matches!(action, Action::Video | Action::Gif | Action::Defilante) {
            // Ce qui dure se prend sur l'écran vivant, pas sur l'image figée.
            self.ferme_voiles();
            self.etape = Etape::Libre;
            self.effets.push(Effet::Rend);
            return match action {
                Action::Defilante => self.commence_defile(g.ecran, r, cible),
                a => self.commence_film(g.ecran, r, a == Action::Gif),
            };
        }
        let Some(pixels) = g.pixels.clone() else {
            v.choix = Some((num, r, rayon));
            return;
        };
        let jeton = v.jeton;
        let ecran = g.ecran;
        // Les autres écrans se libèrent tout de suite.
        let t = self.temps;
        for (x, vue) in &mut self.vues {
            if let Vue::Voile(o) = vue {
                if *x != f {
                    o.sort(t);
                    self.sales.insert(*x);
                }
            }
        }
        let decoupe = || {
            if r == pixels.cadre() {
                pixels.clone()
            } else {
                pixels.recadre(r).partage()
            }
        };
        match action {
            Action::Texte => {
                if let Some(Vue::Voile(o)) = self.vues.get_mut(&f) {
                    o.lit(r, t);
                    self.sales.insert(f);
                }
                self.effets.push(Effet::Lit(jeton, decoupe()));
                self.etape = Etape::Lit {
                    jeton,
                    fen: f,
                    zone: r,
                };
            }
            _ => {
                if action == Action::Zone {
                    self.derniere_zone = Some((ecran, r));
                }
                let image = if rayon > 0.5 {
                    let mut i = pixels.recadre(r);
                    i.arrondit([rayon; 4]);
                    i.partage()
                } else {
                    decoupe()
                };
                self.etape = Etape::Libre;
                if directe(action) {
                    // Pas de voile encore : il ne s'ouvre que pour l'envol.
                    let o = Voile::new(ecran, g.img, Mode::Zone);
                    let pose = Pose {
                        r: ecran.r,
                        k: ecran.k,
                        genre: Genre::Flottant,
                        titre: "BreezyShot",
                        min: None,
                    };
                    self.ouvre(f, Vue::Voile(Box::new(o)), pose);
                } else {
                    self.effets.push(Effet::Rend);
                }
                self.prise(
                    image,
                    ecran,
                    Some(Depart {
                        fen: f,
                        de: r,
                        rayon,
                    }),
                );
            }
        }
    }

    pub(super) fn couleur_choisie(&mut self, f: Fen, texte: String, c: crate::couleur::Couleur) {
        if let Some(Vue::Voile(o)) = self.vues.get(&f) {
            self.format_couleur = o.format;
        }
        self.effets.push(Effet::Copie(
            Pour::Couleur(c),
            Contenu::Texte(texte.clone()),
        ));
        self.couleur_copiee = texte;
        self.ferme_voiles();
        self.etape = Etape::Libre;
        self.effets.push(Effet::Rend);
    }

    fn ferme_voiles(&mut self) {
        let t = self.temps;
        for (f, vue) in &mut self.vues {
            if let Vue::Voile(o) = vue {
                if o.retient() {
                    o.sort(t);
                    self.sales.insert(*f);
                }
            }
        }
    }

    /// Échap, clic droit, écran débranché : tout s'arrête, rien n'est gardé.
    pub fn annule(&mut self) {
        match std::mem::take(&mut self.etape) {
            Etape::Libre => return,
            Etape::Attend(_) => self.ferme_decompte(),
            Etape::Vise(_) | Etape::Lit { .. } => {
                self.ferme_voiles();
                self.effets.push(Effet::Rend);
            }
        }
    }

    pub(super) fn voile_ferme(&mut self) {}
}
