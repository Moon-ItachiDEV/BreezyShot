//! Une capture prise : ses sorties (copie, fichier, historique) et sa vignette.

use super::*;
use crate::modele::fichiers;
use crate::modele::reglages::FormatImage;
use crate::pixels::Image;
use crate::vues::vignettes::{self, Carte, Etat};
use crate::vues::voile::Envol;
use std::path::PathBuf;

/// D'où part l'image, sur l'écran figé.
pub struct Depart {
    pub fen: Fen,
    pub de: RectPx,
    pub rayon: f32,
}

#[derive(Clone)]
pub enum Corps {
    Image(Source),
    Film(PathBuf),
}

/// Une capture encore à portée de main.
pub struct Prise {
    pub corps: Corps,
    pub ms: i64,
    pub fichier: Option<PathBuf>,
    pub recent: Option<String>,
    /// Copie déposée dans le dossier temporaire pour un glisser.
    glisser: Option<PathBuf>,
    /// Sorties automatiques encore attendues, et ce qu'elles ont donné.
    attend_copie: bool,
    attend_fichier: bool,
}

impl Prise {
    pub fn film(chemin: PathBuf, ms: i64) -> Prise {
        Prise {
            corps: Corps::Film(chemin),
            ms,
            fichier: None,
            recent: None,
            glisser: None,
            attend_copie: false,
            attend_fichier: false,
        }
    }
}

/// Hauteur de la colonne de vignettes.
const COLONNE_H: f32 = 880.0;

impl App {
    pub(super) fn pose_vignettes(&self, e: &Ecran) -> Pose {
        let h = COLONNE_H.min(e.travail.h as f32 / e.k);
        let r = au_coin(
            e.travail_logique(),
            self.reglages.coin,
            vignettes::COLONNE,
            h,
            0.0,
        );
        Pose {
            r: e.px(r),
            k: e.k,
            genre: Genre::Flottant,
            titre: "BreezyShot",
            min: None,
        }
    }

    /// L'image est découpée : tout part d'ici.
    pub(super) fn prise(&mut self, image: Image, e: Ecran, d: Option<Depart>) {
        let id = self.jeton();
        let t = self.temps;
        if self.reglages.son {
            self.effets.push(Effet::Son);
        }
        let reduite = vignettes::reduite(&image, e.k, d.is_some()).partage();
        let montre = self.reglages.vignette;
        let vers = (montre && d.is_some()).then(|| {
            let p = self.pose_vignettes(&e);
            let taille = (p.r.l as f32 / e.k, p.r.h as f32 / e.k);
            let o = e.vers_logique(p.r.x, p.r.y);
            Vignettes::cible(self.reglages.coin, taille, image.l, image.h).decale(o.x, o.y)
        });
        let source = Source::de(image.clone());
        if let Some(d) = &d {
            if let Some(Vue::Voile(o)) = self.vues.get_mut(&d.fen) {
                o.vole(
                    Envol {
                        image,
                        reduite: reduite.clone(),
                        de: d.de,
                        rayon: d.rayon,
                        vers,
                    },
                    t,
                );
                self.sales.insert(d.fen);
            }
        }
        let ms = self.maintenant();
        self.prises.insert(
            id,
            Prise {
                corps: Corps::Image(source.clone()),
                ms,
                fichier: None,
                recent: None,
                glisser: None,
                attend_copie: self.reglages.copier,
                attend_fichier: self.reglages.enregistrer,
            },
        );
        if montre {
            let mut c = Carte::new(id, reduite, self.reglages.vignette_duree, d.is_some());
            if let Some(d) = &d {
                c.attend(true);
                // Une seule capture s'envole à la fois : la précédente est arrivée.
                if let Some((f, _)) = self.vol {
                    self.vol_fini(f);
                }
                self.vol = Some((d.fen, id));
            }
            self.montre_carte(&e, c);
        }
        if self.reglages.copier {
            self.effets.push(Effet::Copie(
                Pour::Carte(id),
                Contenu::Image(source.clone()),
            ));
        }
        self.range(id, source.clone(), ms);
        if self.reglages.editeur {
            self.annote(source, ms);
        }
    }

    pub(super) fn montre_carte(&mut self, e: &Ecran, c: Carte) {
        let t = self.temps;
        let pose = self.pose_vignettes(e);
        let colonne = pose.r.h as f32 / pose.k;
        let coin = self.reglages.coin;
        match self.vues.get_mut(&Fen::Vignettes) {
            Some(Vue::Vignettes(v)) => {
                v.coin = coin;
                v.ajoute(c, colonne, t);
                self.sales.insert(Fen::Vignettes);
                self.place(Fen::Vignettes, pose);
            }
            _ => {
                let mut v = Vignettes::new(coin);
                v.ajoute(c, colonne, t);
                self.ouvre(Fen::Vignettes, Vue::Vignettes(v), pose);
            }
        }
    }

    pub(super) fn vol_fini(&mut self, f: Fen) {
        if let Some((_, id)) = self.vol.take_if(|v| v.0 == f) {
            self.avec_carte(id, |c, _| c.attend(false));
        }
    }

    pub(super) fn avec_carte(&mut self, id: u32, f: impl FnOnce(&mut Carte, f64)) -> bool {
        let t = self.temps;
        let Some(Vue::Vignettes(v)) = self.vues.get_mut(&Fen::Vignettes) else {
            return false;
        };
        let Some(c) = v.carte(id) else { return false };
        f(c, t);
        self.sales.insert(Fen::Vignettes);
        true
    }

    /// Historique et dossier d'images, sur un autre fil : le PNG n'est fait qu'une fois.
    fn range(&mut self, id: u32, source: Source, ms: i64) {
        let gardes = self.pro().then_some(self.reglages.gardes as usize);
        let d = self.dossiers.clone();
        let fichier = self.reglages.enregistrer.then(|| {
            (
                self.dossier_images(),
                self.nom_fichier(ms),
                self.reglages.format,
            )
        });
        self.effets.push(Effet::Fil(Box::new(move || {
            let png = source.png();
            if gardes == Some(0) {
                fichiers::taille_recents(&d, 0);
            }
            let recent = gardes.filter(|n| *n > 0).map(|n| {
                fichiers::garde(&d, png, n).map(|c| {
                    c.file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned()
                })
            });
            let fichier = fichier.map(|(d, nom, f)| ecrit(&source, &d, &nom, f));
            Ev::Range(id, Rangement { recent, fichier })
        })));
    }

    pub(super) fn rangee(&mut self, id: u32, r: Rangement) {
        let Some(p) = self.prises.get_mut(&id) else {
            // La capture a été supprimée pendant l'écriture : ses fichiers partent aussi.
            if self.jetees.remove(&id) {
                if let Some(Ok(n)) = r.recent {
                    let _ = fichiers::efface_recent(&self.dossiers, &n);
                }
                if let Some(Ok(c)) = r.fichier {
                    let _ = std::fs::remove_file(c);
                }
            }
            return;
        };
        if let Corps::Image(s) = &mut p.corps {
            s.allege();
        }
        match r.recent {
            Some(Ok(n)) => p.recent = Some(n),
            Some(Err(e)) => crate::journal::note(&format!("historique : {e}")),
            None => {}
        }
        p.attend_fichier = false;
        match r.fichier {
            Some(Ok(c)) => {
                p.fichier = Some(c);
                self.bilan(id);
            }
            Some(Err(e)) => self.erreur("Impossible d'enregistrer", e, true),
            None => {}
        }
        self.historique_change();
        self.oublie_prises();
    }

    /// Un travail s'est arrêté en route : plus rien n'attend sa réponse.
    pub(super) fn interrompu(&mut self) {
        self.gardes_en_main.clear();
        for p in self.prises.values_mut() {
            (p.attend_copie, p.attend_fichier) = (false, false);
        }
        if let Some(v) = self.editeur() {
            v.libere();
            if std::mem::take(&mut v.ferme_apres) {
                self.ferme_editeur();
            }
        }
        self.erreur("L'action n'a pas abouti", "Une erreur est survenue.", false);
    }

    pub(super) fn copie_faite(&mut self, p: Pour, r: Result<(), String>) {
        if let Pour::Editeur { ferme } = p {
            self.editeur_copie(ferme, r.is_ok());
        }
        if let Err(e) = r {
            if let Pour::Carte(id) = p {
                if let Some(p) = self.prises.get_mut(&id) {
                    p.attend_copie = false;
                }
            }
            if let Pour::Garde(n) = p {
                self.garde_perdue(n);
            }
            self.erreur("Impossible de copier", e, false);
            return;
        }
        match p {
            Pour::Carte(id) => {
                let auto = self
                    .prises
                    .get_mut(&id)
                    .is_some_and(|p| std::mem::take(&mut p.attend_copie));
                if auto {
                    self.bilan(id);
                } else {
                    self.avec_carte(id, |c, t| c.dit(Etat::Copiee, t));
                }
            }
            Pour::Couleur(c) => {
                let texte = format!("{} copié", self.couleur_copiee);
                self.annonce(Annonce {
                    texte,
                    ton: Ton::Succes,
                    couleur: Some(c),
                    suite: None,
                });
            }
            Pour::Texte(t) => self.reussite(t),
            Pour::EditeurTexte => self.reussite("Texte copié"),
            Pour::Garde(n) => self.garde_dit(n, Etat::Copiee),
            Pour::Epingle(id) => self.epingle_copiee(id),
            Pour::Rien | Pour::Editeur { .. } => {}
        }
    }

    /// Sans vignette, le bandeau dit où est allée la capture ; une seule fois.
    fn bilan(&mut self, id: u32) {
        let Some(p) = self.prises.get(&id) else {
            return;
        };
        if p.attend_copie || p.attend_fichier || self.reglages.vignette || self.reglages.editeur {
            return;
        }
        let texte = match (self.reglages.copier, p.fichier.is_some()) {
            (true, true) => "Copié et enregistré",
            (true, false) => "Copié dans le presse-papiers",
            _ => "Enregistré",
        };
        self.reussite(texte);
    }

    // ------------------------------------------------------------ gestes d'une vignette

    pub(super) fn geste_carte(&mut self, id: u32, g: Geste) {
        let Some(p) = self.prises.get_mut(&id) else {
            return;
        };
        match (g, p.corps.clone()) {
            (Geste::Copier, Corps::Image(s)) => {
                self.effets
                    .push(Effet::Copie(Pour::Carte(id), Contenu::Image(s)));
            }
            (Geste::Copier, Corps::Film(c)) => {
                self.effets
                    .push(Effet::Copie(Pour::Carte(id), Contenu::Fichiers(vec![c])));
            }
            (Geste::Enregistrer, Corps::Image(s)) => {
                if p.fichier.as_ref().is_some_and(|f| f.exists()) {
                    self.avec_carte(id, |c, t| c.dit(Etat::Enregistree, t));
                    return;
                }
                // Déjà en train de s'écrire.
                if std::mem::replace(&mut p.attend_fichier, true) {
                    return;
                }
                let ms = p.ms;
                self.enregistre(Pour::Carte(id), s, ms);
            }
            (Geste::Montrer | Geste::Enregistrer, Corps::Film(c)) => {
                self.effets.push(Effet::Montrer(c));
            }
            (Geste::Annoter, Corps::Image(s)) => {
                let ms = p.ms;
                self.annote(s, ms);
                self.avec_carte(id, |c, t| c.part(t));
            }
            (Geste::Epingler, Corps::Image(s)) => {
                if self.epingle(s, None) {
                    self.avec_carte(id, |c, t| c.part(t));
                }
            }
            (Geste::Supprimer, _) => {
                self.avec_carte(id, |c, t| c.supprime(t));
            }
            (Geste::Lire, Corps::Film(c)) => {
                self.effets
                    .push(Effet::Ouvrir(c.to_string_lossy().into_owned()));
            }
            (Geste::Glisser, corps) => {
                let nom = fichiers::nom(&self.reglages.nom, &Date::ici(p.ms));
                let temp = self.dossiers.temp.clone();
                let deja = p
                    .fichier
                    .clone()
                    .or(p.glisser.clone())
                    .filter(|c| c.exists());
                self.effets.push(Effet::Fil(Box::new(move || {
                    let c = match corps {
                        Corps::Film(c) => Some(c),
                        Corps::Image(s) => {
                            deja.or_else(|| fichiers::ecrit_libre(&temp, &nom, "png", s.png()).ok())
                        }
                    };
                    Ev::Pret(Fen::Vignettes, Pour::Carte(id), c)
                })));
            }
            _ => {}
        }
    }

    /// Enregistre dans le dossier d'images, au format choisi.
    pub(super) fn enregistre(&mut self, pour: Pour, s: Source, ms: i64) {
        let (d, nom, f) = (
            self.dossier_images(),
            self.nom_fichier(ms),
            self.reglages.format,
        );
        self.effets.push(Effet::Fil(Box::new(move || {
            Ev::Enregistre(pour, ecrit(&s, &d, &nom, f))
        })));
    }

    pub(super) fn enregistree(&mut self, pour: Pour, r: Result<PathBuf, String>) {
        if let Pour::Editeur { .. } = pour {
            self.editeur_enregistre(r.as_ref().ok());
            if r.is_ok() {
                return;
            }
        }
        match pour {
            Pour::Garde(n) if r.is_err() => self.garde_perdue(n),
            Pour::Carte(id) => {
                if let Some(p) = self.prises.get_mut(&id) {
                    p.attend_fichier = false;
                }
            }
            _ => {}
        }
        match (r, pour) {
            (Err(e), _) => self.erreur("Impossible d'enregistrer", e, true),
            // Supprimée pendant l'écriture : le fichier part aussi.
            (Ok(c), Pour::Carte(id)) if self.jetees.remove(&id) => {
                let _ = std::fs::remove_file(c);
            }
            (Ok(c), Pour::Carte(id)) => {
                if let Some(p) = self.prises.get_mut(&id) {
                    p.fichier = Some(c);
                }
                if !self.avec_carte(id, |c, t| c.dit(Etat::Enregistree, t)) {
                    self.reussite("Enregistré");
                }
            }
            (Ok(_), Pour::Garde(n)) => self.garde_dit(n, Etat::Enregistree),
            (Ok(_), _) => self.reussite("Enregistré"),
        }
    }

    pub(super) fn pret_a_glisser(&mut self, pour: Pour, c: Option<PathBuf>) {
        let Pour::Carte(id) = pour else { return };
        let Some(c) = c else {
            self.avec_carte(id, |c, _| c.glisse(false));
            return;
        };
        let image = match self.vues.get(&Fen::Vignettes) {
            Some(Vue::Vignettes(v)) => v.cartes.iter().find(|c| c.id == id).map(|c| c.image()),
            _ => None,
        };
        if let Some(p) = self.prises.get_mut(&id) {
            if c.starts_with(&self.dossiers.temp) {
                p.glisser = Some(c.clone());
            }
        }
        self.effets.push(Effet::Glisse(pour, vec![c], image));
    }

    pub(super) fn glissee(&mut self, pour: Pour, ok: bool) {
        if let Pour::Carte(id) = pour {
            self.avec_carte(id, |c, t| {
                c.glisse(false);
                if ok {
                    c.part(t);
                }
            });
        }
    }

    /// Le délai d'annulation est passé : la capture et ses fichiers partent.
    pub(super) fn carte_supprimee(&mut self, id: u32) {
        if let Some(t) = self.jette_prise(id) {
            self.effets.push(Effet::Fil(t));
        }
    }
    /// Oublie une capture ; reste à effacer ses fichiers.
    pub(super) fn jette_prise(&mut self, id: u32) -> Option<Travail> {
        let p = self.prises.remove(&id)?;
        if p.attend_fichier || (self.pro() && self.reglages.gardes > 0 && p.recent.is_none()) {
            self.jetees.insert(id);
        }
        let d = self.dossiers.clone();
        let film = match &p.corps {
            Corps::Film(c) => Some(c.clone()),
            _ => None,
        };
        Some(Box::new(move || {
            let mut ok = true;
            if let Some(n) = &p.recent {
                ok &= fichiers::efface_recent(&d, n).is_ok();
            }
            for c in [p.fichier, p.glisser, film].into_iter().flatten() {
                ok &= !c.exists() || std::fs::remove_file(c).is_ok();
            }
            Ev::Efface(ok)
        }))
    }

    /// Une capture que plus rien ne montre est oubliée.
    pub(super) fn oublie_prises(&mut self) {
        let vues: BTreeSet<u32> = match self.vues.get(&Fen::Vignettes) {
            Some(Vue::Vignettes(v)) => v.cartes.iter().map(|c| c.id).collect(),
            _ => BTreeSet::new(),
        };
        self.prises
            .retain(|id, p| vues.contains(id) || p.attend_copie || p.attend_fichier);
    }
}

/// Encode au format demandé et écrit sous un nom libre.
pub fn ecrit(
    s: &Source,
    d: &std::path::Path,
    nom: &str,
    f: FormatImage,
) -> Result<PathBuf, String> {
    if f == FormatImage::Png {
        return fichiers::ecrit_libre(d, nom, "png", s.png());
    }
    let p = s.pixels().ok_or("L'image n'a pas pu être relue.")?;
    let o = crate::modele::formats::encode(&p, f)?;
    fichiers::ecrit_libre(d, nom, f.extension(), &o)
}
