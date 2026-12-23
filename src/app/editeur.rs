//! L'éditeur vu de l'app : une capture ou un `.breezy` à ouvrir, puis ses sorties.

use super::*;
use crate::editeur::document::Document;
use crate::modele::breezy;
use crate::modele::fichiers;
use crate::modele::reglages::FormatImage;
use crate::pixels::Image;
use crate::vues::editeur::{self, Bouton, Editeur};
use std::path::{Path, PathBuf};

/// Ce qui attend que l'éditeur ouvert se ferme.
pub struct AOuvrir {
    image: Image,
    doc: Option<Document>,
    ms: i64,
    /// Le `.breezy` d'où elle vient.
    fichier: Option<PathBuf>,
}

const ICI: Pour = Pour::Editeur { ferme: false };

impl App {
    pub(super) fn editeur(&mut self) -> Option<&mut Editeur> {
        self.sales.insert(Fen::Editeur);
        match self.vues.get_mut(&Fen::Editeur) {
            Some(Vue::Editeur(v)) => Some(v),
            _ => None,
        }
    }

    pub(super) fn annote(&mut self, s: Source, ms: i64) {
        match s.prets() {
            Some(i) => self.ouvre_capture(i.clone(), ms),
            None => self.effets.push(Effet::Fil(Box::new(move || {
                Ev::Relue(Relue::Annoter(ms), s.pixels())
            }))),
        }
    }

    pub(super) fn ouvre_capture(&mut self, image: Image, ms: i64) {
        self.ouvre_editeur(AOuvrir {
            image,
            doc: None,
            ms,
            fichier: None,
        });
    }

    fn ouvre_editeur(&mut self, a: AOuvrir) {
        // Ce fichier est déjà là, avec des notes à garder : ce qu'on vient d'en lire est plus vieux.
        if let Some(Vue::Editeur(v)) = self.vues.get(&Fen::Editeur) {
            if a.fichier.is_some() && v.fichier == a.fichier && v.a_perdre() {
                return self.effets.push(Effet::Devant(Fen::Editeur));
            }
        }
        // Un seul éditeur : la capture suivante attend que celle-ci soit rangée.
        if self.vues.contains_key(&Fen::Editeur) {
            self.a_ouvrir.push_back(a);
            let n = self.a_ouvrir.len();
            self.ferme_editeur();
            if self.a_ouvrir.len() == n {
                self.effets.push(Effet::Devant(Fen::Editeur));
            }
            return;
        }
        let AOuvrir {
            image,
            doc,
            ms,
            fichier,
        } = a;
        let e = self.ecran_du_pointeur();
        let (dx, dy) = editeur::AUTOUR;
        let l = (image.l as f32 / e.k + dx)
            .max(900.0)
            .min(e.travail.l as f32 / e.k * 0.92);
        let h = (image.h as f32 / e.k + dy)
            .max(580.0)
            .min(e.travail.h as f32 / e.k * 0.92);
        let pose = self.pose_cadre("Annoter la capture", (l, h), Some(editeur::MINIMUM));
        let mut v = Editeur::new(image, doc, ms, self.outils.clone(), self.pro());
        v.fichier = fichier;
        self.ouvre(Fen::Editeur, Vue::Editeur(Box::new(v)), pose);
    }

    /// Demande de fermeture, par la croix, par Windows ou par la capture suivante.
    pub(super) fn ferme_editeur(&mut self) {
        let Some(v) = self.editeur() else { return };
        // On ne lit pas le texte d'une image que l'on ferme.
        v.oublie_lecture();
        if v.occupe() {
            // Ce qui est en train de sortir aboutit d'abord.
            v.ferme_apres = true;
        } else if v.demande_fermer() {
            self.ferme(Fen::Editeur);
        }
    }
    /// L'éditeur vient de partir : ses outils servent au suivant.
    pub(super) fn editeur_ferme(&mut self, v: Editeur) {
        self.outils = v.main;
        self.jeton_lecture = None;
        if std::mem::take(&mut self.quitte_apres) {
            return self.quitte();
        }
        if let Some(a) = self.a_ouvrir.pop_front() {
            self.ouvre_editeur(a);
        }
    }

    // ------------------------------------------------------------ sorties

    pub(super) fn sortie_editeur(&mut self, s: Sortie) {
        let Some(v) = self.editeur() else { return };
        let ms = v.ms;
        match s {
            Sortie::Copier { ferme } => self.rend(Export::Copier { ferme }),
            Sortie::Enregistrer => self.rend(Export::Enregistrer),
            Sortie::Epingler => self.rend(Export::Epingler),
            Sortie::Glisser => self.rend(Export::Glisser),
            Sortie::EnregistrerSous | Sortie::Breezy => {
                // Un `.breezy` se range à côté de lui-même, sous son nom.
                let place = v.fichier.as_ref().and_then(|c| {
                    let nom = c.file_stem()?.to_string_lossy().into_owned();
                    Some((c.parent()?.to_path_buf(), nom))
                });
                let (dossier, nom) =
                    place.unwrap_or_else(|| (self.dossier_images(), self.nom_fichier(ms)));
                self.effets.push(Effet::EnregistreSous {
                    dossier,
                    nom,
                    format: (s != Sortie::Breezy).then_some(self.reglages.format),
                });
            }
            Sortie::Texte => {
                let jeton = self.jeton();
                let t = self.temps;
                self.jeton_lecture = Some(jeton);
                let Some(v) = self.editeur() else { return };
                v.lecture = editeur::Lecture::commence(t);
                self.rend(Export::Lire(jeton));
            }
            Sortie::CopierTexte => {
                let t = std::mem::take(&mut v.texte_copie);
                self.effets
                    .push(Effet::Copie(Pour::EditeurTexte, Contenu::Texte(t)));
            }
            Sortie::Fermer => self.ferme(Fen::Editeur),
        }
    }

    /// Fait l'image telle qu'on la voit. Sans annotation, c'est la capture elle-même.
    fn rend(&mut self, e: Export) {
        let Some(v) = self.editeur() else { return };
        match v.rendue.take() {
            Some((cmds, l, h)) if !v.h.doc.vierge() => {
                self.effets.push(Effet::Rendu(e, cmds, l, h));
            }
            // Jamais la capture nue à la place des annotations.
            None if !v.h.doc.vierge() && !matches!(e, Export::Lire(_)) => self.rendue(e, None),
            _ => {
                let i = v.base.clone();
                self.rendue(e, Some(i));
            }
        }
    }

    /// L'extension choisie fait le format.
    pub(super) fn sous(&mut self, c: Option<PathBuf>) {
        let Some(c) = c else {
            return self.fini(Bouton::Enregistrer, false);
        };
        if !est_breezy(&c) {
            return self.rend(Export::Sous(c));
        }
        if !self.pro() {
            self.fini(Bouton::Enregistrer, false);
            return self.ouvre_reglages(true);
        }
        let Some(v) = self.editeur() else { return };
        let (base, notes) = (v.base.clone(), v.h.doc.json());
        self.effets.push(Effet::Fil(Box::new(move || {
            let d = c.parent().unwrap_or(Path::new(""));
            let r = breezy::ecrire(&base, &notes)
                .and_then(|o| fichiers::remplace(&c, &o).map_err(|e| fichiers::cause(&e, d)));
            Ev::Enregistre(ICI, r.map(|_| c))
        })));
    }

    fn fini(&mut self, b: Bouton, ok: bool) {
        let t = self.temps;
        let Some(v) = self.editeur() else { return };
        v.sortie_faite(b, ok, t);
        // On a demandé à fermer entre-temps.
        if std::mem::take(&mut v.ferme_apres) {
            self.ferme_editeur();
        }
    }

    pub(super) fn rendue(&mut self, e: Export, i: Option<Image>) {
        let Some(ms) = self.editeur().map(|v| v.ms) else {
            return;
        };
        let Some(i) = i else {
            if let Export::Lire(jeton) = e {
                return self.lu(jeton, Err("L'image n'a pas pu être rendue.".into()));
            }
            let (b, texte) = match e {
                Export::Copier { .. } => (Bouton::Copier, "Impossible de copier"),
                Export::Epingler => (Bouton::Epingler, "Impossible d'épingler la capture"),
                Export::Glisser => (Bouton::Glisser, "Impossible de glisser la capture"),
                _ => (Bouton::Enregistrer, "Impossible d'enregistrer"),
            };
            self.fini(b, false);
            self.erreur(texte, "L'image n'a pas pu être rendue.", false);
            return;
        };
        if let Export::Lire(jeton) = e {
            return self.effets.push(Effet::Lit(jeton, i));
        }
        let s = Source::de(i);
        match e {
            Export::Lire(_) => {}
            Export::Copier { ferme } => self
                .effets
                .push(Effet::Copie(Pour::Editeur { ferme }, Contenu::Image(s))),
            Export::Enregistrer => self.enregistre(ICI, s, ms),
            Export::Sous(c) => self.effets.push(Effet::Fil(Box::new(move || {
                Ev::Enregistre(ICI, ecrit_a(&s, &c))
            }))),
            Export::Epingler => {
                let ok = self.epingle(s, None);
                self.fini(Bouton::Epingler, ok);
            }
            Export::Glisser => {
                let (temp, nom) = (self.dossiers.temp.clone(), self.nom_fichier(ms));
                self.effets.push(Effet::Fil(Box::new(move || {
                    Ev::Pret(
                        Fen::Editeur,
                        ICI,
                        fichiers::ecrit_libre(&temp, &nom, "png", s.png()).ok(),
                    )
                })));
            }
        }
    }

    /// La copie, l'enregistrement ou le glisser sont faits.
    pub(super) fn editeur_copie(&mut self, ferme: bool, ok: bool) {
        if ok && ferme {
            if let Some(v) = self.editeur() {
                v.ferme_apres = true;
            }
        }
        self.fini(Bouton::Copier, ok);
        if ok && ferme {
            self.reussite("Copié dans le presse-papiers");
        }
    }
    pub(super) fn editeur_enregistre(&mut self, c: Option<&PathBuf>) {
        if let (Some(c), Some(v)) = (c.filter(|c| est_breezy(c)), self.editeur()) {
            v.fichier = Some(c.clone());
        }
        self.fini(Bouton::Enregistrer, c.is_some());
    }
    pub(super) fn editeur_pret(&mut self, c: Option<PathBuf>) {
        match c {
            Some(c) => {
                let i = self.editeur().map(|v| v.base.clone());
                self.effets.push(Effet::Glisse(ICI, vec![c], i));
            }
            None => self.fini(Bouton::Glisser, false),
        }
    }
    pub(super) fn editeur_glisse(&mut self, ok: bool) {
        self.fini(Bouton::Glisser, ok);
    }

    /// Le texte lu, pour l'éditeur. Faux si cette lecture n'est pas la sienne.
    pub(super) fn editeur_lu(
        &mut self,
        jeton: u32,
        r: &mut Option<Result<Lecture, String>>,
    ) -> bool {
        if self.jeton_lecture != Some(jeton) {
            return false;
        }
        self.jeton_lecture = None;
        let Some(v) = self.editeur() else { return true };
        match r.take() {
            Some(Ok(l)) if !l.lignes.is_empty() => {
                v.lecture.recoit(l);
            }
            Some(Ok(_)) => {
                v.lecture = Default::default();
                self.annonce(Annonce {
                    texte: "Aucun texte trouvé".into(),
                    ton: Ton::Info,
                    couleur: None,
                    suite: None,
                });
            }
            r => {
                v.lecture = Default::default();
                let cause = r.and_then(|r| r.err()).unwrap_or_default();
                self.erreur("Impossible de lire le texte", cause, false);
            }
        }
        true
    }

    // ------------------------------------------------------------ fichiers .breezy

    pub(super) fn ouvre_fichier(&mut self, c: PathBuf) {
        self.effets.push(Effet::Fil(Box::new(move || {
            let r = lit_breezy(&c);
            Ev::Breezy(c, r)
        })));
    }
    pub(super) fn breezy_lu(
        &mut self,
        c: PathBuf,
        r: Result<Box<(Image, serde_json::Value)>, &'static str>,
    ) {
        if !self.pro() {
            return self.ouvre_reglages(true);
        }
        match r {
            Ok(b) => {
                let (image, notes) = *b;
                self.ouvre_editeur(AOuvrir {
                    doc: Some(Document::lire(&notes, image.l, image.h)),
                    image,
                    ms: self.maintenant(),
                    fichier: Some(c),
                });
            }
            Err(e) => self.erreur("Impossible d'ouvrir ce fichier .breezy", e, false),
        }
    }
}

fn est_breezy(c: &Path) -> bool {
    c.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("breezy"))
}

fn lit_breezy(c: &Path) -> Result<Box<(Image, serde_json::Value)>, &'static str> {
    const ILLISIBLE: &str = "Le fichier ne se lit pas.";
    let taille = std::fs::metadata(c).map_err(|_| ILLISIBLE)?.len();
    if taille > breezy::FICHIER_MAX {
        return Err(breezy::Refus::TropGros.texte());
    }
    let o = std::fs::read(c).map_err(|_| ILLISIBLE)?;
    let (p, v) = breezy::lire(&o).map_err(|r| r.texte())?;
    Ok(Box::new((p.partage(), v)))
}

/// Écrit au chemin choisi ; l'extension fait le format.
fn ecrit_a(s: &Source, c: &Path) -> Result<PathBuf, String> {
    let ext = c
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let f = match ext.as_str() {
        "jpg" | "jpeg" => FormatImage::Jpg,
        "webp" => FormatImage::Webp,
        _ => FormatImage::Png,
    };
    let o = if f == FormatImage::Png {
        s.png().to_vec()
    } else {
        crate::modele::formats::encode(&*s.pixels().ok_or("L'image n'a pas pu être relue.")?, f)?
    };
    let d = c.parent().unwrap_or(Path::new(""));
    fichiers::remplace(c, &o).map_err(|e| fichiers::cause(&e, d))?;
    Ok(c.to_path_buf())
}
