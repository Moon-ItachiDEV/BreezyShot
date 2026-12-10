//! Constat 38 (volet Rust) : un `.breezy` dont l'image a des pixels transparents mais dont
//! le manifeste dit `"transparence": false` sort avec des zones noires opaques
//! (`sortie/breezy.rs` `lire`, puis `sortie/png.rs` `opaques`).
//!
//! Inclusion, à la fin de `src/sortie/breezy.rs` :
//! `#[cfg(test)] #[path = "../../verif/constat_38.rs"] mod verif_constat_38;`
//!
//! Parcours réel : fichier écrit sur le disque (dossier temporaire), relu par
//! `sortie::lire_breezy_a`, puis enregistré par `sortie::enregistrer_a` avec la
//! transparence que la lecture a rendue (celle que l'éditeur reçoit et renvoie à la sortie),
//! et le PNG produit relu.

use super::*;

/// 2 × 1 : un pixel entièrement transparent (RVB nul, ce que laisse un fond retiré), un
/// pixel rouge opaque.
fn image_transparente() -> Pixels {
    Pixels {
        largeur: 2,
        hauteur: 1,
        rgba: vec![0, 0, 0, 0, 255, 0, 0, 255],
    }
}

/// Le fichier : image avec son alpha, manifeste `"transparence": false` (fichier fait par
/// un autre outil, ou modifié à la main ; l'archive reste valide, CRC compris).
fn fichier_forge() -> Vec<u8> {
    let p = image_transparente();
    let png = crate::sortie::png::encoder_rgba(p.largeur, p.hauteur, &p.rgba)
        .expect("HARNAIS : encodage PNG, essai non concluant");
    let manifeste = serde_json::json!({
        "format": "breezy",
        "version": VERSION_FORMAT,
        "app": "0.8.5",
        "largeur": p.largeur,
        "hauteur": p.hauteur,
        "transparence": false,
        "cree": "2026-12-10T10:00:00+01:00",
    })
    .to_string();
    zip_ecrire(&[
        (NOM_MANIFESTE, manifeste.as_bytes()),
        (NOM_IMAGE, &png[..]),
        (NOM_ANNOTATIONS, &b"{}"[..]),
    ])
    .expect("HARNAIS : archive, essai non concluant")
}

#[test]
#[ignore = "constat de relecture : échoue tant que le défaut existe (workflow verif-constats)"]
fn constat_38_breezy_transparent_manifeste_faux_ne_sort_pas_en_noir() {
    let dossier = tempfile::tempdir().expect("HARNAIS : dossier temporaire");
    let source = dossier.path().join("forge.breezy");
    std::fs::write(&source, fichier_forge()).expect("HARNAIS : écriture du .breezy");

    let contenu = crate::sortie::lire_breezy_a(&source)
        .expect("HARNAIS : le .breezy forgé n'est pas lu, essai non concluant");
    assert_eq!(
        &contenu.pixels.rgba[..4],
        &[0u8, 0, 0, 0][..],
        "HARNAIS : l'alpha n'est pas gardé à la lecture, essai non concluant"
    );

    let sortie_png = dossier.path().join("export.png");
    let etape = crate::sortie::enregistrer_a(&contenu.pixels, &sortie_png, contenu.transparence);
    assert!(
        matches!(etape, crate::sortie::EtapeFichier::Fait(_)),
        "HARNAIS : l'enregistrement a échoué ({etape:?}), essai non concluant"
    );
    let octets = std::fs::read(&sortie_png).expect("HARNAIS : PNG écrit illisible");
    let relu = decoder_rgba8(std::io::Cursor::new(&octets[..]))
        .expect("HARNAIS : PNG écrit non décodable");
    let pixel = [relu.rgba[0], relu.rgba[1], relu.rgba[2], relu.rgba[3]];
    eprintln!(
        "constat 38 : transparence lue = {}, pixel transparent exporté = {pixel:?}",
        contenu.transparence
    );
    assert_ne!(
        pixel,
        [0, 0, 0, 255],
        "CONSTAT 38 CONFIRMÉ : le pixel transparent du .breezy (manifeste transparence:false, \
         transparence lue = {}) sort noir opaque à l'enregistrement (png::opaques)",
        contenu.transparence
    );
    drop(dossier);
}
