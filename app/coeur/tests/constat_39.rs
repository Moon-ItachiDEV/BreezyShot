//! Constat 39 (volet listage) : « Récents » listé sans plafond de quantité
//! (`sortie/historique.rs`, `lister_recents`).
//!
//! Test d'intégration (API publique) : `cargo test constat_39`.
//!
//! La liste rendue par `lister_recents` est celle que `geste_historique::lancer_liste`
//! passe à `faire_apercus_manquants`, qui décode chaque capture sans aperçu ; seule la vue
//! (`historique::entrees_vues`) est bornée à `RECENTS_MAX`. Le volet « lien symbolique /
//! TOCTOU de `historique_apercu` » (commande Tauri asynchrone, `AppHandle`) n'est pas
//! essayé ici.

use std::fs;

use breezyshot::sortie::{encoder_png, lister_recents, RECENTS_MAX};
use breezyshot::systeme::gel::Pixels;

/// `RECENTS_MAX + 40` PNG valides au format exact des noms dans un dossier « Recents »
/// temporaire. Attendu : la liste ne dépasse jamais `RECENTS_MAX` (le plus grand choix
/// du réglage, « la liste de l'historique ne montre jamais davantage »).
#[test]
#[ignore = "constat de relecture : échoue tant que le défaut existe (workflow verif-constats)"]
fn constat_39_recents_liste_bornee_a_recents_max() {
    let racine = tempfile::tempdir().expect("HARNAIS : dossier temporaire");
    let recents = racine.path().join("Recents");
    fs::create_dir_all(&recents).expect("HARNAIS : création de Recents");
    let png = encoder_png(&Pixels {
        largeur: 2,
        hauteur: 2,
        rgba: vec![200; 16],
    })
    .expect("HARNAIS : encodage PNG");
    let nombre = RECENTS_MAX + 40;
    for i in 0..nombre {
        let nom = format!(
            "20261210-{:02}{:02}{:02}-000.png",
            i / 3600,
            (i / 60) % 60,
            i % 60
        );
        fs::write(recents.join(nom), &png).expect("HARNAIS : écriture d'une capture");
    }
    let liste = lister_recents(&recents);
    assert!(
        liste.len() >= RECENTS_MAX.min(nombre),
        "HARNAIS : seulement {} entrées lues sur {nombre}, essai non concluant",
        liste.len()
    );
    assert!(
        liste.len() <= RECENTS_MAX,
        "CONSTAT 39 (listage) CONFIRMÉ : {} captures listées (et rendues aux aperçus) pour un \
         plafond de {RECENTS_MAX}",
        liste.len()
    );
    drop(racine);
}
