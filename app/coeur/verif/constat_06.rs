//! Constat 06 : un MP4 ou un GIF que l'écrivain n'a pas pu fermer (`finir` en échec, disque
//! plein) reste dans `<local>/Films`.
//!
//! Inclus depuis `src/application/geste_film.rs` : le vrai fil d'écriture
//! (`ecrire_sans_panique` → `ecrire`), avec un écrivain dont `finir` échoue comme
//! `IMFSinkWriter::Finalize()` ou `Gif::finir()` faute de place. Attendu : le fichier de
//! travail, incomplet, est effacé (comme après `Abandonner` ou une création refusée).

use super::*;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};

/// Un écrivain qui écrit ses images puis ne peut pas fermer le fichier (disque plein).
struct EcrivainSansPlace {
    chemin: PathBuf,
}

impl Ecrivain for EcrivainSansPlace {
    fn image(&mut self, _pixels: &Pixels, _instant: Duration) -> Result<Duration, String> {
        let mut f = std::fs::OpenOptions::new()
            .append(true)
            .open(&self.chemin)
            .map_err(|e| e.to_string())?;
        std::io::Write::write_all(&mut f, &[7u8; 64]).map_err(|e| e.to_string())?;
        Ok(Duration::from_millis(1))
    }

    fn meme(&mut self, _instant: Duration) -> Result<Duration, String> {
        Ok(Duration::ZERO)
    }

    fn finir(self: Box<Self>, _duree: Duration) -> Result<(), String> {
        Err("disque plein (essai du constat 06)".to_string())
    }

    fn abandonner(self: Box<Self>) {}
}

#[test]
#[ignore = "constat de relecture : échoue tant que le défaut existe (workflow verif-constats)"]
fn constat_06_fichier_non_ferme_efface() {
    for sorte in [Sorte::Video, Sorte::Gif] {
        let dossier = tempfile::tempdir().unwrap();
        let films = dossier.path().join("Films");
        let (envoi, envois) = mpsc::channel();
        let (rapport_envoi, rapport) = mpsc::channel();
        let (retour, _retours) = mpsc::channel();
        let (fini_envoi, fini) = mpsc::channel();
        let en_file = Arc::new(AtomicUsize::new(0));
        let e = Ecriture {
            sorte,
            cadence: sorte.cadence(),
            dossier_films: films.clone(),
            dossier_glisser: dossier.path().join("Glisser"),
            proteges: Vec::new(),
            maintenant: Local::now(),
            rapport: rapport_envoi,
            envois,
            retour,
            en_file: Arc::clone(&en_file),
            fini: fini_envoi,
        };
        let fabrique: Fabrique = Box::new(|chemin: &Path| {
            std::fs::write(chemin, b"").map_err(|_| "disque")?;
            Ok(Box::new(EcrivainSansPlace {
                chemin: chemin.to_path_buf(),
            }) as Box<dyn Ecrivain>)
        });
        let fil = std::thread::spawn(move || ecrire_sans_panique(e, fabrique));
        let attente = Duration::from_secs(10);
        let fichier = match rapport.recv_timeout(attente).unwrap() {
            Courrier::Pret { fichier, .. } => fichier,
            _ => panic!("harnais : « pret » attendu ({sorte:?})"),
        };
        assert!(fichier.is_file(), "harnais : fichier de travail créé");
        en_file.fetch_add(1, Ordering::SeqCst);
        envoi
            .send(Envoi::Image {
                pixels: Pixels {
                    largeur: 4,
                    hauteur: 4,
                    rgba: vec![128; 64],
                },
                instant: Duration::ZERO,
            })
            .unwrap();
        envoi
            .send(Envoi::Finir {
                duree: Duration::from_millis(66),
            })
            .unwrap();
        assert_eq!(
            fini.recv_timeout(attente),
            Ok(None),
            "harnais : la fermeture refusée est dite ({sorte:?})"
        );
        assert!(
            matches!(
                rapport.recv_timeout(attente).unwrap(),
                Courrier::Ferme(Err(_))
            ),
            "harnais : Ferme(Err) attendu ({sorte:?})"
        );
        fil.join().unwrap();
        assert!(
            sortie::films_a_ranger(&films).is_empty(),
            "harnais : un fichier non fermé n'est pas noté à ranger"
        );
        assert!(
            !fichier.exists(),
            "{sorte:?} : le fichier non fermé (incomplet) reste dans <local>/Films : {}",
            fichier.display()
        );
    }
}
