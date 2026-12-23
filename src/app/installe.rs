//! L'installateur : la fenêtre, le travail, puis l'app installée prend le relais.

use super::*;
use crate::geo::pt;
use crate::vues::installateur::{self as vue, Etat};

impl App {
    pub fn ouvre_installateur(&mut self, retire: bool) {
        let titre = if retire {
            "Désinstaller BreezyShot"
        } else {
            "Installer BreezyShot"
        };
        let pose = self.pose_cadre(titre, vue::TAILLE, None);
        self.ouvre(
            Fen::Installateur,
            Vue::Installateur(Installateur::new(retire)),
            pose,
        );
    }

    fn vue_installateur(&mut self) -> Option<&mut Installateur> {
        match self.vues.get_mut(&Fen::Installateur) {
            Some(Vue::Installateur(v)) => {
                self.sales.insert(Fen::Installateur);
                Some(v)
            }
            _ => None,
        }
    }

    pub(super) fn installe(&mut self) {
        let Some(v) = self.vue_installateur() else {
            return;
        };
        if matches!(v.etat, Etat::Marche { .. }) {
            return;
        }
        let retire = v.retire;
        v.etat = Etat::Marche { fait: 0, total: 0 };
        self.effets.push(Effet::Installe { retire });
    }

    /// La croix, Échap. Ce qui est commencé se finit, ce qui est posé se lance.
    pub(super) fn ferme_installateur(&mut self) {
        let Some(v) = self.vue_installateur() else {
            return;
        };
        match (&v.etat, v.retire) {
            (Etat::Fini, false) => self.installateur_fini(false),
            (Etat::Marche { .. }, retire) => {
                self.pose_cachee = true;
                self.retire = retire;
                self.ferme(Fen::Installateur);
            }
            _ => self.ferme(Fen::Installateur),
        }
    }

    pub(super) fn installation_dit(&mut self, e: EvInstallation) {
        if self.pose_cachee {
            match &e {
                EvInstallation::Avance { .. } => return,
                EvInstallation::Finie => {
                    if !self.retire {
                        self.effets.push(Effet::Lance { capture: false });
                    }
                    return self.effets.push(Effet::Quitte);
                }
                // Un échec se montre : la fenêtre revient le dire.
                EvInstallation::Ratee(_) => {
                    self.pose_cachee = false;
                    self.ouvre_installateur(self.retire);
                }
            }
        }
        let Some(v) = self.vue_installateur() else {
            return;
        };
        v.etat = match e {
            EvInstallation::Avance { fait, total } => Etat::Marche { fait, total },
            EvInstallation::Finie => Etat::Fini,
            EvInstallation::Ratee(c) => {
                crate::journal::note(&format!("installation : {c}"));
                Etat::Echec(c)
            }
        };
    }

    /// Terminé, ou un premier essai : la fenêtre s'en va, l'app installée se lance.
    pub(super) fn installateur_fini(&mut self, essaye: bool) {
        let Some(p) = self.poses.get(&Fen::Installateur).cloned() else {
            return;
        };
        self.effets.push(Effet::Lance { capture: essaye });
        if essaye || !self.theme.anime {
            return self.ferme(Fen::Installateur);
        }
        // Le logo part d'où il était et rejoint l'icône.
        let c = p.r.centre();
        let e = self.ecran_en(c);
        let (l, _) = Installateur::logo();
        let de = e.vers_logique(p.r.x, p.r.y);
        let t = e.travail_logique();
        let vers = pt(
            t.droite() - 128.0,
            t.bas() + (e.logique().1 - t.bas()) / 2.0,
        );
        let v = Envol::new(pt(de.x + l.x, de.y + l.y), vers);
        let pose = Pose {
            r: e.r,
            k: e.k,
            genre: Genre::Fantome,
            titre: "BreezyShot",
            min: None,
        };
        self.ouvre(Fen::Envol, Vue::Envol(v), pose);
        self.ferme(Fen::Installateur);
    }

    /// Plus rien à montrer : l'installateur s'arrête.
    pub(super) fn installateur_ferme(&mut self) {
        if !self.pose_cachee
            && !self
                .vues
                .keys()
                .any(|f| matches!(f, Fen::Installateur | Fen::Envol))
        {
            self.effets.push(Effet::Quitte);
        }
    }
}
