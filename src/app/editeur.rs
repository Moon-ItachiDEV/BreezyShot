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
}

const ICI: Pour = Pour::Editeur { ferme: false };

impl App {
    fn editeur(&mut self) -> Option<&mut Editeur> {
        self.sales.insert(Fen::Editeur);
        match self.vues.get_mut(&Fen::Editeur) {
            Some(Vue::Editeur(v)) => Some(v),
            _ => None,
        }
    }

    pub(super) fn annote(&mut self, s: Source, ms: i64) {
        match s.prets() {
            Some(i) => self.ouvre_editeur(i.clone(), None, ms),
            None => self.effets.push(Effet::Fil(Box::new(move || {
                Ev::Relue(Relue::Annoter(ms), s.pixels())
            }))),
        }
    }

    pub(super) fn ouvre_editeur(&mut self, image: Image, doc: Option<Document>, ms: i64) {
        if let Some(v) = self.editeur() {
            // Un seul éditeur : la capture suivante attend que celle-ci soit rangée.
            if !v.demande_fermer() {
                self.a_ouvrir.push_back(AOuvrir { image, doc, ms });
                self.effets.push(Effet::Devant(Fen::Editeur));
                return;
            }
            self.ferme(Fen::Editeur);
        }
        let e = self.ecran_du_pointeur();
        let (dx, dy) = editeur::AUTOUR;
        let l = (image.l as f32 / e.k + dx)
            .max(900.0)
            .min(e.travail.l as f32 / e.k * 0.92);
        let h = (image.h as f32 / e.k + dy)
            .max(580.0)
            .min(e.travail.h as f32 / e.k * 0.92);
        let pose = self.pose_cadre("Annoter la capture", (l, h), Some(editeur::MINIMUM));
        let v = Editeur::new(image, doc, ms, self.outils.clone(), self.pro());
        self.ouvre(Fen::Editeur, Vue::Editeur(Box::new(v)), pose);
    }

    /// Demande de fermeture, par la croix ou par Windows.
    pub(super) fn ferme_editeur(&mut self) {
        if self.editeur().is_some_and(|v| v.demande_fermer()) {
            self.ferme(Fen::Editeur);
        }
    }
    /// L'éditeur vient de partir : ses outils servent au suivant.
    pub(super) fn editeur_ferme(&mut self, v: Editeur) {
        self.outils = v.main;
        self.jeton_lecture = None;
        if let Some(a) = self.a_ouvrir.pop_front() {
            self.ouvre_editeur(a.image, a.doc, a.ms);
        }
    }

    // ------------------------------------------------------------ sorties

    pub(super) fn sortie_editeur(&mut self, s: Sortie) {
        let Some(v) = self.editeur() else { return };
        let ms = v.ms;
        match s {
            Sortie::Copier { ferme } => {
                v.commence_sortie(Bouton::Copier);
                self.rend(Export::Copier { ferme });
            }
            Sortie::Enregistrer => {
                v.commence_sortie(Bouton::Enregistrer);
                self.rend(Export::Enregistrer);
            }
            Sortie::Epingler => {
                v.commence_sortie(Bouton::Epingler);
                self.rend(Export::Epingler);
            }
            Sortie::Glisser => {
                v.commence_sortie(Bouton::Glisser);
                self.rend(Export::Glisser);
            }
            Sortie::EnregistrerSous | Sortie::Breezy => {
                v.commence_sortie(Bouton::Enregistrer);
                let (dossier, nom) = (self.dossier_images(), self.nom_fichier(ms));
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
        if !c
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("breezy"))
        {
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
        if let Some(v) = self.editeur() {
            v.sortie_faite(b, ok, t);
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
        self.fini(Bouton::Copier, ok);
        if ok && ferme {
            self.ferme(Fen::Editeur);
            self.reussite("Copié dans le presse-papiers");
        }
    }
    pub(super) fn editeur_enregistre(&mut self, ok: bool) {
        self.fini(Bouton::Enregistrer, ok);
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
        self.effets
            .push(Effet::Fil(Box::new(move || Ev::Breezy(lit_breezy(&c)))));
    }
    pub(super) fn breezy_lu(&mut self, r: Result<Box<(Image, serde_json::Value)>, &'static str>) {
        match r {
            Ok(b) => {
                let (i, notes) = *b;
                let doc = Document::lire(&notes, i.l, i.h);
                let ms = self.maintenant();
                self.ouvre_editeur(i, Some(doc), ms);
            }
            Err(e) => self.erreur("Impossible d'ouvrir ce fichier .breezy", e, false),
        }
    }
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
