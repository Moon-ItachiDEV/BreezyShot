//! « Copier le texte » : ce qui a été lu dans la zone, texte ou code QR.

use super::capture::Etape;
use super::*;
use crate::modele::lecture::{assemble, code, code_voulu, Code};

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
        let texte = assemble(&l.lignes);
        // Sans texte autour, un petit code est encore ce qu'on voulait.
        let seul = match &l.codes[..] {
            [(c, _)] if texte.trim().is_empty() => Some(c.as_str()),
            _ => None,
        };
        if let Some(c) = code_voulu(&l.codes, (zone.l, zone.h)).or(seul) {
            return self.code_lu(code(c));
        }
        if texte.trim().is_empty() {
            let suite = Some(("Réessayer".into(), Suivant::Reessayer));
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

    fn code_lu(&mut self, c: Code) {
        let (contenu, dit, suite) = match c {
            Code::Lien { lien, site } => {
                // Le bouton dit où il mène ; d'un nom trop long, c'est la fin qui compte.
                let trop = site.len().saturating_sub(34);
                let site = if trop > 0 {
                    format!("…{}", &site[trop..])
                } else {
                    site
                };
                let suite = (format!("Ouvrir {site}"), Suivant::Lien(lien.clone()));
                (Contenu::Texte(lien), "Lien copié", Some(suite))
            }
            Code::Wifi { passe: Some(p), .. } => {
                (Contenu::Secret(p), "Mot de passe Wi-Fi copié", None)
            }
            Code::Wifi { nom, passe: None } => {
                (Contenu::Texte(nom), "Nom du réseau Wi-Fi copié", None)
            }
            Code::Texte(t) => (Contenu::Texte(t), "Texte du QR code copié", None),
        };
        self.effets.push(Effet::Copie(Pour::Rien, contenu));
        self.annonce(Annonce {
            texte: dit.into(),
            ton: Ton::Succes,
            couleur: None,
            suite,
        });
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
