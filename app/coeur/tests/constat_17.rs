//! Constat 17 : garde `remove_dir_all` fail-open sur le dossier WebView2 de l'installateur.
//!
//! Test d'intégration (API publique seulement, aucune ligne à ajouter dans `src/`).
//!
//! Le vrai câblage (`application/installateur.rs`, `nettoyer_webview` et
//! `Retrait::DossierWebview`) fait :
//! `d.is_dir() && installation::dossier_webview_a_nous(&sys::entrees(&d))` puis
//! `sys::supprimer_dossier_webview(&d)` (= `remove_dir_all`). On exerce ces deux mêmes
//! fonctions publiques sur un dossier qui existe, contient un fichier de l'utilisateur,
//! mais dont le listage est refusé (ACL « deny list directory » posée par `icacls` sur un
//! dossier temporaire, retirée à la fin). Attendu : un dossier illisible n'est pas
//! « à nous ».
#![cfg(windows)]

use std::path::{Path, PathBuf};
use std::process::Command;

use breezyshot::installation::dossier_webview_a_nous;
use breezyshot::systeme::installation::entrees;

/// SID « Tout le monde » : évite tout souci de nom de compte localisé.
const TOUT_LE_MONDE: &str = "*S-1-1-0";

/// Retire le refus posé par `icacls`, quoi qu'il arrive (avant l'effacement du dossier).
struct Refus(PathBuf);

impl Drop for Refus {
    fn drop(&mut self) {
        let _ = Command::new("icacls")
            .arg(&self.0)
            .arg("/remove:d")
            .arg(TOUT_LE_MONDE)
            .output();
    }
}

fn refuser_le_listage(dossier: &Path) -> Refus {
    let sortie = Command::new("icacls")
        .arg(dossier)
        .arg("/deny")
        .arg(format!("{TOUT_LE_MONDE}:(RD)"))
        .output()
        .expect("HARNAIS : icacls introuvable");
    assert!(
        sortie.status.success(),
        "HARNAIS : icacls /deny a echoue : {}",
        String::from_utf8_lossy(&sortie.stderr)
    );
    Refus(dossier.to_path_buf())
}

#[test]
#[ignore = "constat de relecture : échoue tant que le défaut existe (workflow verif-constats)"]
fn constat_17_dossier_illisible_pas_a_nous() {
    let base = tempfile::tempdir().expect("HARNAIS : dossier temporaire");
    let dossier = base.path().join("BreezyShot-installateur");
    std::fs::create_dir(&dossier).unwrap();
    std::fs::write(dossier.join("mes notes.txt"), b"a l'utilisateur").unwrap();

    // Lisible : la garde voit le fichier étranger et refuse (comportement sain).
    assert!(
        !dossier_webview_a_nous(&entrees(&dossier)),
        "HARNAIS : dossier lisible pris pour celui de WebView2"
    );

    let refus = refuser_le_listage(&dossier);
    // Préconditions du scénario : le dossier existe (`is_dir`, première moitié de la
    // garde réelle) mais son listage échoue.
    let listage_refuse = std::fs::read_dir(&dossier).is_err();
    let existe = dossier.is_dir();
    let vu = entrees(&dossier);
    let a_nous = dossier_webview_a_nous(&vu);
    drop(refus);

    assert!(
        listage_refuse && existe,
        "HARNAIS : precondition non remplie (listage_refuse={listage_refuse}, is_dir={existe}) : \
         le test n'est pas concluant"
    );
    assert!(
        !a_nous,
        "CONSTAT 17 CONFIRME : dossier existant mais illisible, entrees() rend {vu:?} et \
         dossier_webview_a_nous vaut true ; le cablage lancerait remove_dir_all sur un dossier \
         contenant un fichier de l'utilisateur"
    );
}
