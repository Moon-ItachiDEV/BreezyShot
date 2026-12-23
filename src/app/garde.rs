//! L'historique vu de l'app : la liste, les aperçus, les gestes sur une capture gardée.

use super::*;
use crate::modele::{fichiers, formats};
use crate::vues::historique as vue;
use crate::vues::vignettes::Etat;

/// Une capture gardée en route, et si c'est vers un fichier.
pub struct EnMain {
    nom: String,
    ecrit: bool,
}

impl App {
    pub(super) fn ouvre_historique(&mut self) {
        if self.vues.contains_key(&Fen::Historique) {
            self.effets.push(Effet::Devant(Fen::Historique));
            return;
        }
        let pose = self.pose_cadre("Historique", vue::TAILLE, Some(vue::MINIMUM));
        self.ouvre(Fen::Historique, Vue::Historique(Historique::new()), pose);
        self.historique_change();
    }

    fn vue_historique(&mut self) -> Option<&mut Historique> {
        match self.vues.get_mut(&Fen::Historique) {
            Some(Vue::Historique(v)) => {
                self.sales.insert(Fen::Historique);
                Some(v)
            }
            _ => None,
        }
    }

    /// Une capture est arrivée ou partie : la liste se relit, si elle se voit.
    pub(super) fn historique_change(&mut self) {
        if self.vues.contains_key(&Fen::Historique) {
            let d = self.dossiers.clone();
            self.effets.push(Effet::Fil(Box::new(move || {
                Ev::Historique(fichiers::recents(&d))
            })));
        }
    }
    pub(super) fn historique_lu(&mut self, l: Vec<fichiers::Recent>) {
        if let Some(v) = self.vue_historique() {
            v.change(l);
        }
    }

    /// L'aperçu vient du disque ; la première fois, il se fait depuis la capture.
    pub(super) fn demande_apercu(&mut self, nom: String) {
        let d = self.dossiers.clone();
        self.effets.push(Effet::Fil(Box::new(move || {
            let petit = d.apercus().join(&nom);
            let fait = std::fs::read(&petit)
                .ok()
                .and_then(|o| formats::lire_png(&o));
            let i = fait.or_else(|| {
                let p = formats::lire_png(&std::fs::read(d.recents().join(&nom)).ok()?)?;
                let q = p.apercu(vue::APERCU.0, vue::APERCU.1);
                let _ = std::fs::create_dir_all(d.apercus());
                let _ = std::fs::write(&petit, formats::png(&q, true));
                Some(q)
            });
            Ev::Apercu(nom, i.map(|i| i.partage()))
        })));
    }
    pub(super) fn apercu_lu(&mut self, nom: String, i: Option<Image>) {
        let t = self.temps;
        if let Some(v) = self.vue_historique() {
            v.apercu(&nom, i, t);
        }
    }

    pub(super) fn geste_garde(&mut self, nom: String, g: Geste) {
        let chemin = self.dossiers.recents().join(&nom);
        let ms = Date::lire_recent(nom.get(..19).unwrap_or(""))
            .map(|d| d.en_ms())
            .unwrap_or_else(temps::maintenant);
        let lit = move || std::fs::read(&chemin).ok().and_then(Source::de_png);
        const PARTIE: &str = "La capture n'est plus dans l'historique.";
        match g {
            Geste::Copier => {
                let pour = self.prend_garde(nom, false);
                self.effets.push(Effet::Fil(Box::new(move || match lit() {
                    Some(s) => Ev::ACopier(pour, s),
                    None => Ev::Copie(pour, Err(PARTIE.into())),
                })));
            }
            Geste::Enregistrer => {
                // Un double clic n'écrit pas deux fichiers.
                if self
                    .gardes_en_main
                    .values()
                    .any(|m| m.ecrit && m.nom == nom)
                {
                    return;
                }
                let pour = self.prend_garde(nom, true);
                let (d, n, f) = (
                    self.dossier_images(),
                    self.nom_fichier(ms),
                    self.reglages.format,
                );
                self.effets.push(Effet::Fil(Box::new(move || {
                    let r = lit()
                        .ok_or(PARTIE.to_string())
                        .and_then(|s| cartes::ecrit(&s, &d, &n, f));
                    Ev::Enregistre(pour, r)
                })));
            }
            Geste::Annoter => {
                self.effets.push(Effet::Fil(Box::new(move || {
                    Ev::Relue(Relue::Annoter(ms), lit().and_then(|s| s.pixels()))
                })));
            }
            Geste::Epingler => {
                if self.epingles_pleines() {
                    return;
                }
                self.effets.push(Effet::Fil(Box::new(move || {
                    Ev::Relue(Relue::Epingler(None), lit().and_then(|s| s.pixels()))
                })));
            }
            Geste::Glisser => {
                let pour = self.prend_garde(nom, false);
                let (temp, n) = (self.dossiers.temp.clone(), self.nom_fichier(ms));
                self.effets.push(Effet::Fil(Box::new(move || {
                    let c =
                        lit().and_then(|s| fichiers::ecrit_libre(&temp, &n, "png", s.png()).ok());
                    Ev::Pret(Fen::Historique, pour, c)
                })));
            }
            Geste::Supprimer => {
                let d = self.dossiers.clone();
                self.effets.push(Effet::Fil(Box::new(move || {
                    Ev::Efface(fichiers::efface_recent(&d, &nom).is_ok())
                })));
            }
            _ => {}
        }
    }

    /// Chaque capture en route a son numéro : la réponse retrouve la bonne carte.
    fn prend_garde(&mut self, nom: String, ecrit: bool) -> Pour {
        let n = self.jeton();
        self.gardes_en_main.insert(n, EnMain { nom, ecrit });
        Pour::Garde(n)
    }
    pub(super) fn garde_perdue(&mut self, n: u32) {
        self.gardes_en_main.remove(&n);
    }

    /// Une capture gardée a été copiée ou enregistrée : sa carte le dit.
    pub(super) fn garde_dit(&mut self, n: u32, e: Etat) {
        let (t, Some(m)) = (self.temps, self.gardes_en_main.remove(&n)) else {
            return;
        };
        if let Some(v) = self.vue_historique() {
            v.dit(&m.nom, e, t);
        }
    }
    pub(super) fn garde_prete(&mut self, n: u32, c: Option<std::path::PathBuf>) {
        let (Some(m), Some(c)) = (self.gardes_en_main.remove(&n), c) else {
            return;
        };
        let image = self.vue_historique().and_then(|v| v.image(&m.nom));
        self.effets
            .push(Effet::Glisse(Pour::Garde(n), vec![c], image));
    }

    pub(super) fn vide_historique(&mut self) {
        let d = self.dossiers.clone();
        self.effets.push(Effet::Fil(Box::new(move || {
            fichiers::taille_recents(&d, 0);
            Ev::Efface(fichiers::recents(&d).is_empty())
        })));
    }

    /// La fenêtre se ferme : les suppressions en attente se font.
    pub(super) fn historique_ferme(&mut self, mut v: Historique) {
        for n in v.vide_corbeille() {
            self.geste_garde(n, Geste::Supprimer);
        }
    }
}
