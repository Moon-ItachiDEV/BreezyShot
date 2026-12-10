//! Constat 12 (volet « aucun réessai sur `deplacer_exe` ») : un verrou passager sur
//! `breezyshot.exe` (antivirus, indexation, instance qui vient de quitter) fait échouer
//! toute la désinstallation.
//!
//! Inclus depuis `src/application/installateur.rs` : la vraie `deplacer_exe` (et
//! `systeme::installation::deplacer` derrière elle), sur de vrais fichiers d'un dossier
//! temporaire. Le fichier est ouvert sans partage pendant 300 ms, puis relâché. Attendu :
//! l'exe est quand même déplacé (réessai, comme `sys::remplacer` le fait pour
//! l'installation avec `ATTENTE_REMPLACEMENT`). Windows seulement (ailleurs, un fichier
//! ouvert se renomme).
//!
//! Les autres volets (valeur `PrintScreenKeyForSnippingEnabled` laissée à 0, exe déplacé
//! jamais effacé, `StartupApproved\Run` gardé) ne se jouent pas sans toucher au vrai
//! registre de l'utilisateur ni redémarrer : constatés à la lecture seulement.

#[cfg(windows)]
#[test]
#[ignore = "constat de relecture : échoue tant que le défaut existe (workflow verif-constats)"]
fn constat_12_exe_verrouille_un_instant_quand_meme_deplace() {
    use std::os::windows::fs::OpenOptionsExt;
    use std::time::Duration;

    let d = tempfile::tempdir().unwrap();
    let dossier = d.path().join("programmes").join("BreezyShot");
    std::fs::create_dir_all(&dossier).unwrap();
    let de = dossier.join("breezyshot.exe");
    std::fs::write(&de, b"exe installe").unwrap();
    let temp = d.path().join("temp");
    std::fs::create_dir_all(&temp).unwrap();
    let vers = temp.join("BreezyShot-desinstalle-1.exe");
    let secours = d.path().join("BreezyShot-desinstalle-1.exe");

    // Ouvert sans aucun partage (ni lecture, ni écriture, ni effacement).
    let verrou = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&de)
        .unwrap();
    assert!(
        std::fs::OpenOptions::new().read(true).open(&de).is_err(),
        "harnais : le fichier doit être verrouillé"
    );
    let relache = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        drop(verrou);
    });
    let parti = super::deplacer_exe(&de, &vers, &secours, false);
    relache.join().unwrap();
    assert!(
        parti && !de.exists() && (vers.is_file() || secours.is_file()),
        "verrou de 300 ms sur breezyshot.exe : exe non déplacé (parti = {parti}), la \
         désinstallation échoue sans réessai"
    );
}
