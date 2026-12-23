//! « Copier le texte » : ce qui a été lu dans la zone, texte ou code QR.

use super::capture::Etape;
use super::*;
use crate::modele::lecture::{assemble, code, Code};

impl App {
    /// Un texte vient d'être lu : pour l'éditeur, ou pour la zone choisie.
    pub(super) fn lu(&mut self, jeton: u32, r: Result<Lecture, String>) {
        let mut r = Some(r);
        if self.editeur_lu(jeton, &mut r) {
            return;
        }
        let Some(r) = r else { return };
        let (fen, zone) = match std::mem::take(&mut self.etape) {
            Etape::Lit {
                jeton: j,
                fen,
                zone,
            } if j == jeton => (fen, zone),
            autre => {
                self.etape = autre;
                return;
            }
        };
        let t = self.temps;
        let lignes: Vec<RectPx> = match &r {
            Ok(l) => l
                .lignes
                .iter()
                .filter_map(|l| l.mots.iter().map(|m| m.r).reduce(|a, b| a.union(&b)))
                .chain(l.codes.iter().map(|c| c.1))
                .map(|r| r.decale(zone.x, zone.y))
                .collect(),
            Err(_) => Vec::new(),
        };
        if let Some(Vue::Voile(o)) = self.vues.get_mut(&fen) {
            if lignes.is_empty() {
                o.sort(t);
            } else {
                o.surligne(lignes, t);
            }
            self.sales.insert(fen);
        }
        self.effets.push(Effet::Rend);
        let l = match r {
            Ok(l) => l,
            Err(cause) => return self.erreur("Impossible de lire le texte", cause, false),
        };
        // Un code seul dans la zone : c'est lui qu'on voulait.
        if let Some((c, _)) = l.codes.first() {
            let (texte, dit, suite) = match code(c) {
                Code::Lien(u) => (u.clone(), "Lien copié", Some(("Ouvrir", Suivant::Lien(u)))),
                Code::Wifi { passe: Some(p), .. } => (p, "Mot de passe Wi-Fi copié", None),
                Code::Wifi { nom, passe: None } => (nom, "Nom du réseau Wi-Fi copié", None),
                Code::Texte(t) => (t, "Texte du QR code copié", None),
            };
            self.effets
                .push(Effet::Copie(Pour::Rien, Contenu::Texte(texte)));
            return self.annonce(Annonce {
                texte: dit.into(),
                ton: Ton::Succes,
                couleur: None,
                suite,
            });
        }
        let texte = assemble(&l.lignes);
        if texte.trim().is_empty() {
            let suite = Some(("Réessayer", Suivant::Reessayer));
            return self.annonce(Annonce {
                texte: "Aucun texte trouvé".into(),
                ton: Ton::Info,
                couleur: None,
                suite,
            });
        }
        self.effets.push(Effet::Copie(
            Pour::Texte("Texte copié"),
            Contenu::Texte(texte),
        ));
    }

    /// Le bouton d'un bandeau.
    pub(super) fn suite(&mut self, s: Suivant) {
        self.ferme(Fen::Bandeau);
        match s {
            Suivant::Lien(u) => self.effets.push(Effet::Ouvrir(u)),
            Suivant::Reessayer => self.action(Action::Texte),
        }
    }
}
