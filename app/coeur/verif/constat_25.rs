//! Constat 25 : course sur `capture.partie` dans `vignette::decider`.
//!
//! Inclus à la fin de `src/application/vignette.rs` :
//! `#[cfg(test)] #[path = "../../verif/constat_25.rs"] mod verif_constat_25;`
//!
//! Scénario : `Signal::DelaiEcoule` a déjà posé `c.partie = true` (la carte part, sans
//! suppression en attente), puis un clic « Supprimer » arrive de la page. Attendu : une
//! carte partie n'accepte plus Supprimer (sinon `Signal::Terminee` -> `quitter` lance
//! l'effacement tout de suite, sans les 4 s d'Annuler).

use super::*;

/// Une carte d'image telle que la laisse `Signal::DelaiEcoule` sans suppression en
/// attente : partie, rien d'effacé, un fichier « Récents » à effacer.
fn carte_partie() -> CaptureMontree {
    CaptureMontree {
        id: 25,
        contenu: Contenu::Image(Arc::new(Pixels {
            largeur: 2,
            hauteur: 2,
            rgba: vec![0; 16],
        })),
        transparence: false,
        maintenant: Local::now(),
        recent: Some(PathBuf::from("/l/Recents/20261210-101500-000.png")),
        enregistre: None,
        liens: Vec::new(),
        suppression: EtatSuppression::Aucune,
        copie: None,
        enregistrement: None,
        enregistrer_attendu: false,
        glisser: false,
        reduites: false,
        partie: true,
        annonce: Annonce::Reussite {
            titre: "Copié dans le presse-papiers".into(),
        },
        relache: Instant::now(),
        souffle_a: None,
    }
}

#[test]
#[ignore = "constat de relecture : échoue tant que le défaut existe (workflow verif-constats)"]
fn constat_25_supprimer_refuse_sur_une_carte_partie() {
    let c = carte_partie();
    // Ce que ferait le cœur si `decider` acceptait : `EnAttente`, puis à `Terminee`,
    // `quitter` -> `suppression_au_depart(EnAttente, false)` = effacement immédiat.
    assert_eq!(
        suppression_au_depart(EtatSuppression::EnAttente, false),
        SuppressionAuDepart::DansUnFil
    );
    assert!(a_supprimer(&c).recent.is_some());
    let geste = decider(&c, SUPPRIMER, Instant::now());
    assert_eq!(
        geste,
        Geste::Ignorer,
        "CONSTAT 25 CONFIRME : decider accepte Supprimer ({geste:?}) sur une carte deja partie \
         (partie = true) ; a Signal::Terminee, quitter l'efface sans delai d'annulation"
    );
}
