//! Constat 31 (volet saisie) : saisie d'un raccourci dans la fenêtre Réglages avec AltGr
//! (AZERTY) ou une disposition non latine (`application/page_reglages.rs`,
//! `notation_saisie` / `touche_saisie`).
//!
//! Test d'intégration (API publique) : `cargo test constat_31`.
//!
//! Le volet « échange de deux raccourcis dans reglages.json » passe par
//! `fenetre_reglages::relire` et `raccourcis::Reservations::changer`, qui demandent un
//! `AppHandle` Tauri vivant (le runtime simulé de Tauri, fonctionnalité `test`, n'est pas
//! activé) : il n'est pas essayé ici.

use breezyshot::application::page_reglages::{notation_saisie, Saisie};

fn saisie(ctrl: bool, maj: bool, alt: bool, cle: &str, code: &str) -> Saisie {
    Saisie {
        ctrl,
        maj,
        alt,
        win: false,
        cle: cle.to_string(),
        code: code.to_string(),
    }
}

/// Témoin : la même touche sur un clavier où `key` vaut la lettre passe.
#[test]
#[ignore = "constat de relecture : échoue tant que le défaut existe (workflow verif-constats)"]
fn constat_31_temoin_ctrl_alt_e_latin_accepte() {
    let r = notation_saisie(&saisie(true, false, true, "e", "KeyE"));
    assert_eq!(
        r.as_ref().ok().map(String::as_str),
        Some("Ctrl+Alt+E"),
        "HARNAIS : la saisie témoin est refusée ({r:?}), essai non concluant"
    );
}

/// AZERTY : `Ctrl + Alt + E` (AltGr + E) donne `key = "€"`, `code = "KeyE"`. Attendu : la
/// position physique sert de repli, et le raccourci `Ctrl+Alt+E` est accepté.
#[test]
#[ignore = "constat de relecture : échoue tant que le défaut existe (workflow verif-constats)"]
fn constat_31_altgr_e_azerty_accepte() {
    let r = notation_saisie(&saisie(true, false, true, "€", "KeyE"));
    assert_eq!(
        r.as_ref().ok().map(String::as_str),
        Some("Ctrl+Alt+E"),
        "CONSTAT 31 (AltGr) CONFIRMÉ : la saisie Ctrl+Alt+E sur AZERTY (key « € », code KeyE) \
         est refusée : {r:?}"
    );
}

/// Clavier russe : `Ctrl + Maj + Q` donne `key = "Й"`, `code = "KeyQ"`. Attendu : accepté
/// (repli sur la position physique, comme le fait le système pour les lettres).
#[test]
#[ignore = "constat de relecture : échoue tant que le défaut existe (workflow verif-constats)"]
fn constat_31_lettre_non_latine_acceptee() {
    let r = notation_saisie(&saisie(true, true, false, "Й", "KeyQ"));
    assert_eq!(
        r.as_ref().ok().map(String::as_str),
        Some("Ctrl+Maj+Q"),
        "CONSTAT 31 (non latin) CONFIRMÉ : la saisie Ctrl+Maj+Q sur un clavier russe \
         (key « Й », code KeyQ) est refusée : {r:?}"
    );
}
