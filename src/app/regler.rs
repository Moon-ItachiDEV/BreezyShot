//! Les Réglages vus de l'app : chaque changement s'applique, se garde, ou dit pourquoi non.

use super::*;
use crate::modele::fichiers;
use crate::modele::raccourci::Combi;
use crate::modele::reglages::{raccourci_defaut, NOM_MAX};
use crate::vues::reglages::{self as vue, Cle, Etat, Rubrique};

impl App {
    fn etat_reglages(&self) -> Etat {
        Etat {
            r: self.reglages.clone(),
            pro: self.pro(),
            dossier: fichiers::affiche(&self.dossier_images()),
            film_dossier: self
                .reglages
                .film_dossier
                .as_ref()
                .map(|d| fichiers::affiche(d)),
            impr_ecran: self.impr_ecran.then_some(self.reglages.impr_ecran),
            demarrage: self.demarrage,
            pris: self.pris.clone(),
        }
    }

    pub(super) fn ouvre_reglages(&mut self, licence: bool) {
        if !self.vues.contains_key(&Fen::Reglages) {
            let pose = self.pose_cadre("Réglages", vue::TAILLE, Some(vue::MINIMUM));
            let v = vue::Reglages::new(self.etat_reglages(), Rubrique::Capture);
            self.ouvre(Fen::Reglages, Vue::Reglages(Box::new(v)), pose);
            // Windows a pu changer entre-temps : la touche Impr. écran, le démarrage.
            self.effets.push(Effet::Constate);
        } else {
            self.effets.push(Effet::Devant(Fen::Reglages));
        }
        if let (Some(v), true) = (self.vue_reglages(), licence) {
            v.montre_licence();
        }
    }

    fn vue_reglages(&mut self) -> Option<&mut vue::Reglages> {
        match self.vues.get_mut(&Fen::Reglages) {
            Some(Vue::Reglages(v)) => {
                self.sales.insert(Fen::Reglages);
                Some(v)
            }
            _ => None,
        }
    }
    pub(super) fn montre_reglages(&mut self) {
        let (e, t) = (self.etat_reglages(), self.temps);
        if let Some(v) = self.vue_reglages() {
            v.change(e, t);
        }
    }
    fn refuse(&mut self, c: Cle, texte: impl Into<String>) {
        if let Some(v) = self.vue_reglages() {
            v.refus = Some((c, texte.into()));
        }
    }

    pub(super) fn regle(&mut self, r: Reglage) {
        const UNE_SORTIE: &str = "Gardez au moins la copie, l'enregistrement ou la vignette";
        let avant = self.reglages.clone();
        let g = &mut self.reglages;
        match r {
            Reglage::Retard(v) => g.retard = v,
            Reglage::Pointeur(v) => g.pointeur = v,
            Reglage::Son(v) => {
                g.son = v;
                if v {
                    self.effets.push(Effet::Son);
                }
            }
            Reglage::Icones(v) => g.masquer_icones = v,
            Reglage::Copier(v) => g.copier = v,
            Reglage::Enregistrer(v) => g.enregistrer = v,
            Reglage::Editeur(v) => g.editeur = v,
            Reglage::Vignette(v) => g.vignette = v,
            Reglage::Nom(t) => {
                if t.trim().is_empty() {
                    return self.refuse(Cle::Nom, "Nom vide");
                }
                if t.chars().count() > NOM_MAX {
                    return self.refuse(Cle::Nom, "Nom trop long");
                }
                g.nom = t;
            }
            Reglage::Dossier => {
                let depart = self.dossier_images();
                return self.effets.push(Effet::ChoisitDossier {
                    film: false,
                    depart,
                });
            }
            Reglage::FilmDossier => {
                let depart = self.dossier_films();
                return self
                    .effets
                    .push(Effet::ChoisitDossier { film: true, depart });
            }
            Reglage::FilmDossierDefaut => g.film_dossier = None,
            Reglage::Format(f) => g.format = f,
            Reglage::Duree(v) => g.vignette_duree = v,
            Reglage::Coin(c) => g.coin = c,
            Reglage::Film60(v) => g.film_60 = v,
            Reglage::FilmSon(v) => g.film_son = v,
            Reglage::FilmClics(v) => g.film_clics = v,
            Reglage::Gardes(v) => {
                g.gardes = v;
                let d = self.dossiers.clone();
                self.effets.push(Effet::Fil(Box::new(move || {
                    fichiers::taille_recents(&d, v as usize);
                    Ev::Efface(true)
                })));
            }
            Reglage::Vider => {
                let d = self.dossiers.clone();
                return self.effets.push(Effet::Fil(Box::new(move || {
                    fichiers::taille_recents(&d, 0);
                    Ev::Efface(fichiers::recents(&d).is_empty())
                })));
            }
            Reglage::ImprEcran(a) => {
                if let Some(a) = a {
                    g.impr_ecran = a;
                }
                self.effets.push(Effet::ImprEcran(a.is_some()));
            }
            Reglage::WinMajS(a) => g.win_maj_s = a,
            Reglage::Saisie(v) => return self.effets.push(Effet::Saisie(v)),
            Reglage::Raccourci(a, c) => {
                g.raccourcis
                    .insert(a, c.map(|c| c.ecrit()).into_iter().collect());
            }
            Reglage::Retablir(a) => {
                let c = Combi::lire(raccourci_defaut(a));
                if let Some(b) = c.and_then(|c| self.a_qui(a, c)) {
                    return self
                        .refuse(Cle::Raccourci(a), format!("Déjà pris par « {} »", b.nom()));
                }
                self.reglages
                    .raccourcis
                    .insert(a, vec![raccourci_defaut(a).into()]);
            }
            Reglage::Allure(a) => g.allure = a,
            Reglage::Mouvement(v) => {
                g.mouvement = if v {
                    Mouvement::Normal
                } else {
                    Mouvement::Reduit
                }
            }
            Reglage::Demarrage(v) => {
                g.demarrage = v;
                self.effets.push(Effet::Demarrage(v));
            }
            Reglage::Activer(t) => {
                let Some(l) = licence::verifie(&t) else {
                    return self.refuse(Cle::Licence, "Licence non valide");
                };
                if fichiers::remplace(&self.dossiers.fichier_licence(), t.trim().as_bytes())
                    .is_err()
                {
                    return self.refuse(Cle::Licence, "Réglages non enregistrés");
                }
                self.licence = Some(l);
                self.licence_change();
            }
            Reglage::Retirer => {
                let f = self.dossiers.fichier_licence();
                if f.exists() && std::fs::remove_file(f).is_err() {
                    return self.refuse(Cle::Licence, "Réglages non enregistrés");
                }
                self.licence = None;
                self.ferme(Fen::Historique);
                self.licence_change();
            }
        }
        // Une capture doit toujours aller quelque part.
        let n = &self.reglages;
        if !(n.copier || n.enregistrer || n.vignette || n.editeur) {
            let c = if avant.copier {
                Cle::Copier
            } else if avant.enregistrer {
                Cle::Enregistrer
            } else if avant.editeur {
                Cle::Editeur
            } else {
                Cle::Vignette
            };
            self.reglages = avant;
            return self.refuse(c, UNE_SORTIE);
        }
        self.applique_reglages();
    }

    /// Les fenêtres ouvertes montrent ou cachent ce que la licence ouvre.
    fn licence_change(&mut self) {
        let pro = self.pro();
        if let Some(Vue::Editeur(v)) = self.vues.get_mut(&Fen::Editeur) {
            v.pro = pro;
            self.sales.insert(Fen::Editeur);
        }
        self.ferme(Fen::Barre);
    }

    /// Garde les réglages et montre leur nouvel état.
    pub(super) fn applique_reglages(&mut self) {
        if !self.garde_reglages() {
            self.erreur(
                "Réglages non enregistrés",
                "Windows refuse d'écrire le fichier des réglages.",
                false,
            );
        }
        self.pose_raccourcis();
        self.montre_reglages();
    }

    /// L'autre action qui a déjà ce raccourci.
    fn a_qui(&self, a: Action, c: Combi) -> Option<Action> {
        let pro = self.pro();
        Action::AVEC_RACCOURCI
            .into_iter()
            .filter(|b| *b != a && (pro || !b.pro()))
            .find(|b| self.reglages.voulus(*b).first() == Some(&c))
    }

    /// Une combinaison tapée pendant la saisie d'un raccourci.
    pub(super) fn frappe_saisie(&mut self, f: crate::ui::Frappe) {
        let Some(v) = self.vue_reglages() else {
            return self.effets.push(Effet::Saisie(false));
        };
        let Some(a) = v.saisie else { return };
        let nue = f.mods == Default::default();
        let fini = |s: &mut App| {
            if let Some(v) = s.vue_reglages() {
                v.saisie = None;
            }
            s.effets.push(Effet::Saisie(false));
        };
        use crate::ui::Touche;
        match f.touche {
            Touche::Echap if nue => return fini(self),
            // Ctrl, Maj, Alt ou Win seules : la touche vient ensuite.
            Touche::Autre(0) => {
                self.sales.insert(Fen::Reglages);
                return;
            }
            Touche::Suppr | Touche::Retour if nue => {
                fini(self);
                return self.regle(Reglage::Raccourci(a, None));
            }
            _ => {}
        }
        let c = Combi {
            mods: f.mods,
            touche: f.touche,
        };
        match c.verifie() {
            Err(r) => self.refuse(Cle::Raccourci(a), r.texte()),
            Ok(c) => {
                if let Some(b) = self.a_qui(a, c) {
                    return self
                        .refuse(Cle::Raccourci(a), format!("Déjà pris par « {} »", b.nom()));
                }
                fini(self);
                self.refuse_rien();
                self.regle(Reglage::Raccourci(a, Some(c)));
            }
        }
    }
    fn refuse_rien(&mut self) {
        if let Some(v) = self.vue_reglages() {
            v.refus = None;
        }
    }

    // ------------------------------------------------------------ réponses de Windows

    pub(super) fn raccourcis_poses(&mut self, pris: Vec<Action>) {
        self.pris = pris;
        self.montre_reglages();
    }
    pub(super) fn impr_ecran_posee(&mut self, a_nous: bool, voulu: Option<bool>) {
        self.impr_ecran = a_nous;
        self.montre_reglages();
        if voulu.is_some_and(|v| v != a_nous) {
            self.refuse(Cle::ImprEcran, "Impossible de changer Impr. écran");
        }
    }
    pub(super) fn win_maj_s_posee(&mut self, ok: bool) {
        if !ok && self.reglages.win_maj_s.is_some() {
            self.reglages.win_maj_s = None;
            self.garde_reglages();
            self.montre_reglages();
            self.refuse(Cle::WinMajS, "Impossible d'intercepter Win + Maj + S");
        }
    }
    pub(super) fn demarrage_pose(&mut self, oui: bool, voulu: Option<bool>) {
        self.demarrage = oui;
        if self.reglages.demarrage != oui {
            self.reglages.demarrage = oui;
            self.garde_reglages();
        }
        self.montre_reglages();
        if voulu.is_some_and(|v| v != oui) {
            self.refuse(Cle::Demarrage, "Impossible de changer le démarrage");
        }
    }
}
