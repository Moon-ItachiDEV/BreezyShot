//! Constat 36 (volet Rust) : captures épinglées, zoom d'une petite image et changement
//! d'écran d'échelle différente (`application/epingle.rs`, `geste_epingle.rs`).
//!
//! Test d'intégration (API publique) : `cargo test constat_36`.

use breezyshot::application::epingle::{redimensionner, taille_initiale};

/// Une épingle de 20 × 20 pixels sur un écran 1920 × 1080 à 100 % s'ouvre à 20 × 20
/// (échelle 1). Attendu : un cran de zoom arrière (facteur 0,9) ne l'agrandit pas.
#[test]
#[ignore = "constat de relecture : échoue tant que le défaut existe (workflow verif-constats)"]
fn constat_36_epingle_20x20_le_zoom_arriere_ne_l_agrandit_pas() {
    let (l, h, echelle) = taille_initiale(20, 20, 1920, 1080, 1.0);
    assert_eq!(
        (l, h),
        (20, 20),
        "HARNAIS : taille initiale inattendue ({l} × {h}, échelle {echelle}), essai non concluant"
    );
    let t = redimensionner(20, 20, 1.0, echelle, 0.9, 1920, 1080)
        .expect("HARNAIS : facteur refusé, essai non concluant");
    assert!(
        t.largeur <= l && t.hauteur <= h && t.echelle <= echelle,
        "CONSTAT 36 (zoom 20×20) CONFIRMÉ : un zoom arrière fait passer l'épingle de {l} × {h} \
         (échelle {echelle}) à {} × {} (échelle {})",
        t.largeur,
        t.hauteur,
        t.echelle
    );
}

/// Une épingle de 400 × 300 ouverte sur un écran à 100 % (400 × 300 logiques, échelle 1),
/// glissée sur un écran à 200 % : Windows (PerMonitorV2, `WM_DPICHANGED` appliqué par tao)
/// garde sa taille logique, 400 × 300. `geste_epingle::redimensionner` passe alors la
/// nouvelle échelle d'écran (2.0) avec l'échelle retenue (1.0). Attendu : un zoom avant
/// (facteur 1,1) l'agrandit par rapport à ce qui est montré (400 × 300 logiques).
/// Hypothèse non vérifiable ici : la taille logique gardée au passage d'écran.
#[test]
#[ignore = "constat de relecture : échoue tant que le défaut existe (workflow verif-constats)"]
fn constat_36_epingle_passee_a_200_pourcent_le_zoom_avant_l_agrandit() {
    let (l, h, echelle) = taille_initiale(400, 300, 1920, 1080, 1.0);
    assert_eq!(
        (l, h),
        (400, 300),
        "HARNAIS : taille initiale inattendue ({l} × {h}, échelle {echelle}), essai non concluant"
    );
    // Sur l'écran à 200 % (3840 × 2160 réels), mêmes arguments que geste_epingle.
    let t = redimensionner(400, 300, 2.0, echelle, 1.1, 3840, 2160)
        .expect("HARNAIS : facteur refusé, essai non concluant");
    assert!(
        t.largeur > l && t.hauteur > h,
        "CONSTAT 36 (multi-DPI) CONFIRMÉ (sous l'hypothèse de la taille logique gardée) : un \
         zoom avant fait passer l'épingle montrée à {l} × {h} logiques à {} × {} ({} %)",
        t.largeur,
        t.hauteur,
        (f64::from(t.largeur) * 100.0 / f64::from(l)).round()
    );
}
