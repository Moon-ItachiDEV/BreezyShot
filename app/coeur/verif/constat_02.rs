//! Constat 02 : le son enregistré pendant la Pause d'une vidéo entre dans le MP4.
//!
//! Inclus depuis `src/application/geste_film/tests.rs` (module `tests` de `geste_film`) pour
//! reprendre son banc : le vrai fil `film` (`Fil`, mené par `tour` et `recevoir`), le vrai
//! `Calage` du micro (`Liens::calage`, `Liens::ouvert`). Le micro (WASAPI, fil `film-son`)
//! est joué par l'essai : il range 10 ms de son à chaque tour de 10 ms, comme le rappel de
//! `micro::ouvrir` (`calage.ranger(pcm)`), sans rien savoir de la pause. Le fil d'écriture
//! est joué par `ecrire_son`, qui fait ce que fait `EcrivainVideo::nourrir_son` à chaque
//! envoi (image, « la même ») : `tirer` le micro jusqu'au temps de l'envoi, puis `suivre`
//! avec le son de l'ordinateur (un second `Calage`, rangé de la même façon).
//!
//! Le son est marqué par sa valeur : 1 avant la pause, 9 pendant la pause (privé), 2 après
//! la reprise. Attendu : aucun échantillon 9 dans la piste écrite.

use super::*;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// Son d'avant la pause.
const AVANT: i16 = 1;
/// Son pris pendant la pause (ce qu'on dit ou joue en privé).
const PRIVE: i16 = 9;
/// Son d'après la reprise.
const APRES: i16 = 2;
/// 10 ms de son à 48 kHz mono.
const PAQUET: usize = 480;

/// La valeur du son pris entre `n - 10` et `n` ms.
fn valeur(n: u64, pause: u64, reprise: u64) -> i16 {
    if n <= pause {
        AVANT
    } else if n <= reprise {
        PRIVE
    } else {
        APRES
    }
}

/// Le fil d'écriture : pour chaque envoi du fil `film`, le son tiré comme par
/// `EcrivainVideo::nourrir_son` (micro par `tirer`, ordinateur par `suivre`).
fn ecrire_son(
    b: &mut Banc,
    ordinateur: &Mutex<Calage>,
    piste: &mut Vec<i16>,
    piste_ordinateur: &mut Vec<i16>,
) {
    for envoi in b.vider_file() {
        let jusqu_a = match envoi {
            Vu2::Image(_, _, t) | Vu2::Meme(t) | Vu2::Finir(t) => t,
            Vu2::Abandonner => continue,
        };
        let ouvert = b.fil.liens.ouvert.load(Ordering::SeqCst);
        let mut pcm: Vec<i16> = Vec::new();
        b.fil
            .liens
            .calage
            .lock()
            .unwrap()
            .tirer(jusqu_a, ouvert, &mut pcm);
        if !pcm.is_empty() {
            let mut autre: Vec<i16> = Vec::new();
            ordinateur
                .lock()
                .unwrap()
                .suivre(pcm.len(), true, &mut autre);
            piste_ordinateur.extend(autre);
        }
        piste.extend(pcm);
    }
}

#[test]
#[ignore = "constat de relecture : échoue tant que le défaut existe (workflow verif-constats)"]
fn constat_02_le_son_de_la_pause_n_entre_pas_dans_la_video() {
    // Pause entre deux pas de la grille (image 30 à 1000 ms, image 31 à 1033 ms), 2 s de
    // pause, puis encore un peu de film.
    let (pause, reprise, fin) = (1020u64, 3020u64, 3500u64);
    let mut b = banc(Sorte::Video);
    b.tour(0);
    b.en_marche(0);
    b.ordre(Ordre::Micro(true), 0);
    b.fil.recevoir(
        Courrier::Micro(Ok(Box::new(FauxMicro(Arc::new(AtomicBool::new(false)))))),
        b.a(0),
    );
    assert!(
        b.fil.liens.ouvert.load(Ordering::SeqCst),
        "harnais : le micro doit être ouvert"
    );
    let ordinateur = Mutex::new(Calage::default());
    let mut piste: Vec<i16> = Vec::new();
    let mut piste_ordinateur: Vec<i16> = Vec::new();
    let mut n = 0u64;
    while n <= fin {
        if n > 0 {
            let v = valeur(n, pause, reprise);
            let paquet = [v; PAQUET];
            b.fil.liens.calage.lock().unwrap().ranger(&paquet);
            ordinateur.lock().unwrap().ranger(&paquet);
        }
        if n == pause {
            b.ordre(Ordre::Suspendre(b.a(n)), n);
        }
        if n == reprise {
            b.ordre(Ordre::Reprendre(b.a(n)), n);
        }
        b.tour(n);
        ecrire_son(&mut b, &ordinateur, &mut piste, &mut piste_ordinateur);
        n += 10;
    }
    // Le harnais a bien écrit du son avant et après la pause.
    assert!(
        piste.contains(&AVANT),
        "harnais : son d'avant la pause absent"
    );
    assert!(
        piste.contains(&APRES),
        "harnais : son d'après la reprise absent"
    );
    assert!(
        piste_ordinateur.contains(&APRES),
        "harnais : son de l'ordinateur d'après la reprise absent"
    );
    let prives_micro = piste.iter().filter(|&&s| s == PRIVE).count();
    let prives_ordinateur = piste_ordinateur.iter().filter(|&&s| s == PRIVE).count();
    assert_eq!(
        (prives_micro, prives_ordinateur),
        (0, 0),
        "son pris pendant la pause écrit dans la vidéo : {prives_micro} échantillons du micro \
         ({} ms), {prives_ordinateur} du son de l'ordinateur ({} ms)",
        prives_micro / 48,
        prives_ordinateur / 48
    );
}
