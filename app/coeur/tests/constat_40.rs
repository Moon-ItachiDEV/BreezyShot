//! Constat 40 : variables `BREEZYSHOT_ESSAI_*` actives hors du mode essai.
//!
//! Test d'intégration (API publique) : `cargo test constat_40`. Il tourne dans son propre
//! processus : les variables d'environnement posées ici ne touchent aucun autre essai, et
//! elles sont retirées à la fin de chaque essai.
//!
//! Attendu (comportement correct, celui de `essai_animations_forcees`, qui exige aussi
//! `BREEZYSHOT_DOSSIER_ESSAI`) : sans dossier d'essai, une variable d'essai est sans effet.
//! Le volet « `donner_impr_ecran` écrit dans la vraie clé HKCU même en essai » n'est pas
//! essayé : il faudrait écrire dans le vrai registre de l'utilisateur.

use std::ffi::OsString;
use std::sync::Mutex;

use breezyshot::systeme;

/// Les essais de ce fichier changent l'environnement du processus : un à la fois.
static UN_A_LA_FOIS: Mutex<()> = Mutex::new(());

/// Retire `BREEZYSHOT_DOSSIER_ESSAI` et pose `variable = valeur` le temps de `f`, puis
/// remet l'environnement comme avant.
fn avec_variable<T>(variable: &str, valeur: &str, f: impl FnOnce() -> T) -> T {
    let _garde = UN_A_LA_FOIS.lock().unwrap_or_else(|e| e.into_inner());
    let essai_avant: Option<OsString> = std::env::var_os(systeme::VARIABLE_ESSAI);
    let avant: Option<OsString> = std::env::var_os(variable);
    std::env::remove_var(systeme::VARIABLE_ESSAI);
    std::env::set_var(variable, valeur);
    let r = f();
    match avant {
        Some(v) => std::env::set_var(variable, v),
        None => std::env::remove_var(variable),
    }
    if let Some(v) = essai_avant {
        std::env::set_var(systeme::VARIABLE_ESSAI, v);
    }
    r
}

#[test]
#[ignore = "constat de relecture : échoue tant que le défaut existe (workflow verif-constats)"]
fn constat_40_capturable_sans_dossier_d_essai_sans_effet() {
    let actif = avec_variable(systeme::VARIABLE_CAPTURABLE, "1", systeme::essai_capturable);
    assert!(
        !actif,
        "CONSTAT 40 (BREEZYSHOT_ESSAI_CAPTURABLE) CONFIRMÉ : sans BREEZYSHOT_DOSSIER_ESSAI, \
         essai_capturable() vaut vrai (le bandeau devient capturable)"
    );
}

#[test]
#[ignore = "constat de relecture : échoue tant que le défaut existe (workflow verif-constats)"]
fn constat_40_sans_texte_sans_dossier_d_essai_sans_effet() {
    let actif = avec_variable(
        systeme::texte::VARIABLE_SANS_TEXTE,
        "1",
        systeme::texte::essai_sans_texte,
    );
    assert!(
        !actif,
        "CONSTAT 40 (BREEZYSHOT_ESSAI_SANS_TEXTE) CONFIRMÉ : sans BREEZYSHOT_DOSSIER_ESSAI, \
         essai_sans_texte() vaut vrai (Copier le texte disparaît)"
    );
}

#[test]
#[ignore = "constat de relecture : échoue tant que le défaut existe (workflow verif-constats)"]
fn constat_40_libre_octets_sans_dossier_d_essai_sans_effet() {
    let dossier = tempfile::tempdir().expect("HARNAIS : dossier temporaire");
    let lu = avec_variable(systeme::installation::VARIABLE_LIBRE, "123", || {
        systeme::installation::espace_libre(dossier.path())
    });
    drop(dossier);
    assert_ne!(
        lu,
        Some(123),
        "CONSTAT 40 (BREEZYSHOT_ESSAI_LIBRE_OCTETS) CONFIRMÉ : sans BREEZYSHOT_DOSSIER_ESSAI, \
         espace_libre() rend la valeur de la variable (123 octets) au lieu de la place réelle"
    );
}

#[test]
#[ignore = "constat de relecture : échoue tant que le défaut existe (workflow verif-constats)"]
fn constat_40_sans_webview2_sans_dossier_d_essai_sans_effet() {
    let reel = {
        let _garde = UN_A_LA_FOIS.lock().unwrap_or_else(|e| e.into_inner());
        if std::env::var_os(systeme::installation::VARIABLE_SANS_WEBVIEW2).is_some() {
            panic!("HARNAIS : BREEZYSHOT_ESSAI_SANS_WEBVIEW2 déjà posée, essai non concluant");
        }
        systeme::installation::version_webview2()
    };
    let avec = avec_variable(
        systeme::installation::VARIABLE_SANS_WEBVIEW2,
        "1",
        systeme::installation::version_webview2,
    );
    eprintln!("constat 40 : WebView2 réel {reel:?}, avec la variable {avec:?}");
    assert!(
        reel.is_some(),
        "HARNAIS : WebView2 absent de la machine, essai non concluant"
    );
    assert_eq!(
        avec, reel,
        "CONSTAT 40 (BREEZYSHOT_ESSAI_SANS_WEBVIEW2) CONFIRMÉ : sans BREEZYSHOT_DOSSIER_ESSAI, \
         WebView2 est dit absent"
    );
}
