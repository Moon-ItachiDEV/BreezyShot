//! Constat 41 (volet réglages) : un dossier relatif dans `reglages.json` est accepté à la
//! lecture (`reglages/lecture.rs`, `lire_dossier`), alors que la sortie le refuse
//! (`sortie::fichier::dossier_utilisable`) et que la fenêtre Réglages ne le laisse jamais
//! choisir (`page_reglages::dossier_choisi`).
//!
//! Test d'intégration (API publique) : `cargo test constat_41`. Tout se passe dans un
//! dossier temporaire ; le chemin relatif n'est jamais créé (la sortie refuse avant).
//!
//! Volets non essayés ici (fenêtres Tauri vivantes ou affichage de la page) :
//! `cacher_souffle` / `DELAI_SOUFFLE`, `Vignette::creer` qui laisse `souffle` allouée, et
//! le retrait de licence sur `licence.txt` verrouillé (le message manquant est côté page).

use std::fs;
use std::path::PathBuf;

use breezyshot::reglages::{charger, Plateforme, NOM_FICHIER};
use breezyshot::sortie::{enregistrer_a, EtapeFichier};
use breezyshot::systeme::gel::Pixels;

const RELATIF: &str = "Captures-relatif-breezyshot-verif/BreezyShot";

#[test]
#[ignore = "constat de relecture : échoue tant que le défaut existe (workflow verif-constats)"]
fn constat_41_dossier_relatif_dans_reglages_json_refuse_a_la_lecture() {
    let d = tempfile::tempdir().expect("HARNAIS : dossier temporaire");
    // Premier lancement : le fichier par défaut est créé.
    let (defaut, _) = charger(d.path(), Plateforme::Windows);
    assert_eq!(
        defaut.dossier_enregistrement, None,
        "HARNAIS : réglages par défaut inattendus, essai non concluant"
    );
    let chemin = d.path().join(NOM_FICHIER);
    let texte = fs::read_to_string(&chemin).expect("HARNAIS : reglages.json absent");
    let mut v: serde_json::Value =
        serde_json::from_str(&texte).expect("HARNAIS : reglages.json illisible");
    v["dossier_enregistrement"] = serde_json::json!(RELATIF);
    v["film"]["dossier"] = serde_json::json!(RELATIF);
    fs::write(&chemin, serde_json::to_string_pretty(&v).unwrap())
        .expect("HARNAIS : écriture de reglages.json");

    // Modification extérieure relue (démarrage suivant ou relecture des Réglages).
    let (relu, constats) = charger(d.path(), Plateforme::Windows);
    let codes: Vec<&str> = constats.iter().map(|c| c.code()).collect();

    // La sortie, elle, refuse ce dossier (aucun fichier écrit, rien créé).
    let pixels = Pixels {
        largeur: 1,
        hauteur: 1,
        rgba: vec![1, 2, 3, 255],
    };
    let etape = enregistrer_a(&pixels, &PathBuf::from(RELATIF).join("x.png"), false);
    eprintln!(
        "constat 41 : dossier lu {:?}, film.dossier lu {:?}, constats {codes:?}, sortie dans ce \
         dossier : {etape:?}",
        relu.dossier_enregistrement, relu.film.dossier
    );
    assert!(
        matches!(etape, EtapeFichier::Echec { .. }),
        "HARNAIS : la sortie accepte un dossier relatif, le constat ne tient pas sur ce point"
    );

    let relatif = RELATIF;
    let accepte = |p: &Option<PathBuf>| p.as_ref().is_some_and(|p| !p.is_absolute());
    assert!(
        !accepte(&relu.dossier_enregistrement) && !accepte(&relu.film.dossier),
        "CONSTAT 41 (dossier relatif) CONFIRMÉ : reglages.json avec « {relatif} » est accepté \
         tel quel (dossier_enregistrement {:?}, film.dossier {:?}, constats {codes:?}), alors \
         que la sortie refuse ce dossier ({etape:?})",
        relu.dossier_enregistrement,
        relu.film.dossier
    );
    drop(d);
}
