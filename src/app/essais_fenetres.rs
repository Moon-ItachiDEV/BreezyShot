//! L'éditeur, les réglages, l'historique, les épingles et les enregistrements, joués sans
//! Windows.

use super::essais::*;
use super::*;
use crate::couleur::hex;
use crate::geo::pt;
use crate::modele::fichiers;
use crate::pixels::Pixels;
use crate::ui::{Frappe, Mods, Touche};
use crate::vues::editeur::Bouton;

const CTRL: Mods = Mods { ctrl: true, ..RIEN };

fn milieu(h: &Hote, f: Fen) -> (f32, f32) {
    let p = &h.app.poses[&f];
    (p.r.l as f32 / p.k / 2.0, p.r.h as f32 / p.k / 2.0)
}
fn compte(d: &std::path::Path) -> usize {
    std::fs::read_dir(d).map(|x| x.count()).unwrap_or(0)
}
fn dans_l_editeur(nom: &str) -> Hote {
    let mut h = Hote::pro(nom);
    h.app.reglages.editeur = true;
    h.action(Action::PleinEcran);
    h.attend(1.0);
    assert!(h.ouvertes.contains(&Fen::Editeur));
    h
}
/// Une flèche près du milieu, comme à la souris.
fn fleche(h: &mut Hote) {
    let c = milieu(h, Fen::Editeur);
    h.tire(Fen::Editeur, (c.0 - 90.0, c.1 - 60.0), (c.0 + 60.0, c.1));
}
fn rectangle(h: &mut Hote) {
    let c = milieu(h, Fen::Editeur);
    h.touche(Fen::Editeur, Touche::Car('R'), RIEN);
    h.tire(
        Fen::Editeur,
        (c.0 + 20.0, c.1 - 80.0),
        (c.0 + 100.0, c.1 + 10.0),
    );
}
/// Demande une sortie à l'éditeur, comme un clic sur son bouton.
fn sort(h: &mut Hote, s: Sortie) {
    h.app.editeur().unwrap().sort(s);
    h.attend(0.05);
}
fn editeur(h: &Hote) -> &crate::vues::editeur::Editeur {
    match h.app.vues.get(&Fen::Editeur) {
        Some(Vue::Editeur(v)) => v,
        _ => panic!("pas d'éditeur"),
    }
}

#[test]
fn annoter_copier_fermer() {
    let mut h = dans_l_editeur("annoter");
    let nue = editeur(&h).base.clone();
    fleche(&mut h);
    assert!(!editeur(&h).h.doc.vierge());
    let n = h.copies.len();
    h.touche(Fen::Editeur, Touche::Car('C'), CTRL);
    h.attend(0.1);
    assert_eq!(h.copies.len(), n + 1);
    let i = h.derniere_image();
    assert_eq!((i.l, i.h), (nue.l, nue.h));
    let changes = i.o.chunks(4).zip(nue.o.chunks(4)).filter(|c| c.0 != c.1);
    assert!((300..20_000).contains(&changes.count()));
    // Copiée, l'image n'est plus à perdre.
    h.ev(Ev::FermeDemande(Fen::Editeur));
    assert!(!h.ouvertes.contains(&Fen::Editeur));
}

#[test]
fn fermer_avec_des_notes_se_confirme() {
    let mut h = dans_l_editeur("confirme");
    fleche(&mut h);
    h.ev(Ev::FermeDemande(Fen::Editeur));
    h.attend(0.5);
    assert!(h.ouvertes.contains(&Fen::Editeur), "il demande d'abord");
    // Une nouvelle capture à annoter attend son tour.
    h.action(Action::PleinEcran);
    h.attend(1.0);
    assert!(!editeur(&h).h.doc.vierge(), "les notes sont toujours là");
    h.app.sortie_editeur(Sortie::Fermer);
    h.attend(0.5);
    assert!(editeur(&h).h.doc.vierge(), "puis la suivante s'ouvre");
}

#[test]
fn un_fichier_breezy_garde_les_notes() {
    let mut h = dans_l_editeur("breezy");
    fleche(&mut h);
    let notes = editeur(&h).h.doc.json();
    let c = h.app.dossiers.temp.join("choisi.breezy");
    std::fs::create_dir_all(c.parent().unwrap()).unwrap();
    h.sous = Some(c.clone());
    h.app.editeur().unwrap().sort(Sortie::Breezy);
    h.attend(0.1);
    assert!(c.exists());
    // Enregistré, il se ferme sans rien demander.
    h.ev(Ev::FermeDemande(Fen::Editeur));
    h.attend(0.5);
    assert!(!h.ouvertes.contains(&Fen::Editeur));
    h.ev(Ev::Ouvre(c.clone()));
    h.attend(0.3);
    assert_eq!(editeur(&h).h.doc.json(), notes);
    // Rouvert, il se range à sa place, sous son nom.
    h.app.editeur().unwrap().sort(Sortie::Breezy);
    h.attend(0.1);
    let ici = (c.parent().unwrap().to_path_buf(), "choisi".to_string());
    assert_eq!(h.proposes.last(), Some(&ici));
    assert_ne!(h.proposes.first(), Some(&ici));
}

#[test]
fn les_sorties_se_suivent_puis_l_editeur_se_ferme() {
    let mut h = dans_l_editeur("suite");
    fleche(&mut h);
    let images = h.app.dossiers.images.clone();
    let (copies, fichiers) = (h.copies.len(), compte(&images));
    h.retient = true;
    for t in ['C', 'S', 'S'] {
        h.touche(Fen::Editeur, Touche::Car(t), CTRL);
    }
    h.ev(Ev::FermeDemande(Fen::Editeur));
    h.attend(0.2);
    assert!(
        h.ouvertes.contains(&Fen::Editeur),
        "rien n'est encore sorti"
    );
    h.libere();
    h.attend(0.3);
    assert_eq!(
        (h.copies.len(), compte(&images)),
        (copies + 1, fichiers + 1)
    );
    assert!(!h.ouvertes.contains(&Fen::Editeur), "tout est sorti");
}

#[test]
fn une_capture_pendant_une_sortie_attend_son_tour() {
    let mut h = dans_l_editeur("tour");
    fleche(&mut h);
    h.retient = true;
    h.touche(Fen::Editeur, Touche::Car('C'), CTRL);
    h.action(Action::PleinEcran);
    h.attend(0.5);
    assert!(!editeur(&h).h.doc.vierge(), "les notes sortent encore");
    let n = h.copies.len();
    h.libere();
    h.attend(0.3);
    assert_eq!(h.copies.len(), n + 2);
    assert!(editeur(&h).h.doc.vierge(), "la suivante a pris la place");
    assert!(!editeur(&h).occupe());
}

#[test]
fn quitter_demande_d_abord_pour_les_notes() {
    let mut h = dans_l_editeur("quitte");
    fleche(&mut h);
    h.action(Action::Quitter);
    h.attend(0.3);
    assert!(!h.quitte && h.ouvertes.contains(&Fen::Editeur));
    // On se ravise : fermer plus tard ne quitte plus.
    h.touche(Fen::Editeur, Touche::Echap, RIEN);
    h.attend(0.5);
    h.touche(Fen::Editeur, Touche::Car('C'), CTRL);
    h.attend(0.1);
    h.ev(Ev::FermeDemande(Fen::Editeur));
    assert!(!h.quitte && !h.ouvertes.contains(&Fen::Editeur));

    h.action(Action::PleinEcran);
    h.attend(1.0);
    fleche(&mut h);
    h.action(Action::Quitter);
    h.attend(0.3);
    h.app.sortie_editeur(Sortie::Fermer);
    h.tourne();
    assert!(h.quitte, "sans copier : on quitte");
}

#[test]
fn un_travail_perdu_ne_bloque_pas_l_editeur() {
    let mut h = dans_l_editeur("perdu");
    fleche(&mut h);
    h.retient = true;
    h.touche(Fen::Editeur, Touche::Car('C'), CTRL);
    h.retenus.clear();
    h.retient = false;
    h.ev(Ev::Interrompu);
    h.attend(0.1);
    let n = h.copies.len();
    h.touche(Fen::Editeur, Touche::Car('C'), CTRL);
    h.attend(0.1);
    assert_eq!(h.copies.len(), n + 1);
}

#[test]
fn chaque_capture_gardee_a_sa_reponse() {
    use crate::vues::vignettes::Etat;
    let mut h = Hote::pro("reponses");
    for _ in 0..2 {
        h.action(Action::PleinEcran);
        h.attend(8.0);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let l = fichiers::recents(&h.app.dossiers);
    h.action(Action::Historique);
    h.attend(1.0);
    h.retient = true;
    h.app.geste_garde(l[0].nom.clone(), Geste::Copier);
    h.app.geste_garde(l[1].nom.clone(), Geste::Enregistrer);
    h.tourne();
    h.libere();
    let Some(Vue::Historique(v)) = h.app.vues.get(&Fen::Historique) else {
        panic!("pas d'historique")
    };
    assert_eq!(v.etat(&l[0].nom), Some(Etat::Copiee));
    assert_eq!(v.etat(&l[1].nom), Some(Etat::Enregistree));
}

#[test]
fn garder_moins_de_captures_n_efface_rien_tout_de_suite() {
    let mut h = Hote::pro("gardes");
    let d = h.app.dossiers.clone();
    for _ in 0..2 {
        h.action(Action::PleinEcran);
        h.attend(8.0);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    h.app.regle(Reglage::Gardes(0));
    h.tourne();
    assert_eq!(fichiers::recents(&d).len(), 2, "on peut encore revenir");
    h.action(Action::PleinEcran);
    h.attend(1.0);
    assert!(fichiers::recents(&d).is_empty(), "la suivante fait le tri");
}

#[test]
fn enregistrer_sous_suit_l_extension() {
    let mut h = dans_l_editeur("sous");
    fleche(&mut h);
    for (ext, debut) in [
        ("jpg", &b"\xFF\xD8"[..]),
        ("webp", b"RIFF"),
        ("png", b"\x89PNG"),
    ] {
        let c = h.app.dossiers.temp.join(format!("choisi.{ext}"));
        std::fs::create_dir_all(c.parent().unwrap()).unwrap();
        h.sous = Some(c.clone());
        h.attend(0.1);
        h.touche(Fen::Editeur, Touche::Car('S'), Mods { maj: true, ..CTRL });
        h.attend(0.1);
        assert!(std::fs::read(&c).unwrap().starts_with(debut), "{ext}");
    }
}

#[test]
fn le_texte_d_une_zone_ou_de_l_editeur() {
    let mut h = Hote::pro("texte");
    let mot = |t: &str, x: i32, y: i32| Mot {
        texte: t.into(),
        r: rect_px(x, y, 40, 14),
    };
    h.lecture.lignes = vec![
        LigneLue {
            mots: vec![mot("Bonjour", 4, 4), mot("Claire", 50, 4)],
        },
        LigneLue {
            mots: vec![mot("Merci", 4, 24)],
        },
    ];
    h.action(Action::Texte);
    h.tire(V, (100.0, 100.0), (299.0, 199.0));
    h.attend(0.2);
    assert_eq!(h.texte_copie(), "Bonjour Claire\nMerci");
    h.attend(5.0);
    assert!(h.ouvertes.is_empty(), "{:?}", h.ouvertes);
    // Un code seul dans la zone passe devant le texte.
    h.lecture.codes = vec![("https://breezyshot.app".into(), rect_px(0, 0, 60, 60))];
    h.action(Action::Texte);
    h.tire(V, (100.0, 100.0), (299.0, 199.0));
    h.attend(0.2);
    assert_eq!(h.texte_copie(), "https://breezyshot.app");
    h.app.suite(Suivant::Lien("https://breezyshot.app".into()));
    h.tourne();
    assert_eq!(h.ouverts, ["https://breezyshot.app"]);
}

#[test]
fn l_historique_liste_copie_et_supprime() {
    let mut h = Hote::pro("historique");
    for x in [10.0, 40.0] {
        h.action(Action::Zone);
        h.tire(V, (x, 10.0), (x + 199.0, 109.0));
        h.attend(8.0);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let d = h.app.dossiers.clone();
    let l = fichiers::recents(&d);
    assert_eq!(l.len(), 2);
    h.action(Action::Historique);
    h.attend(1.0);
    assert!(h.ouvertes.contains(&Fen::Historique));
    assert_eq!(compte(&d.apercus()), 2, "les aperçus se font à l'affichage");
    let n = h.copies.len();
    h.app.geste_garde(l[0].nom.clone(), Geste::Copier);
    h.tourne();
    assert_eq!(h.copies.len(), n + 1);
    assert_eq!(h.derniere_image().l, 200);
    h.app.geste_garde(l[0].nom.clone(), Geste::Supprimer);
    h.tourne();
    assert_eq!(fichiers::recents(&d).len(), 1);
    h.touche(Fen::Historique, Touche::Echap, RIEN);
    h.attend(0.5);
    assert!(!h.ouvertes.contains(&Fen::Historique));
}

#[test]
fn les_epingles_se_posent_se_deplacent_et_se_ferment() {
    let mut h = Hote::new("epingles");
    let image = |l| Pixels::uni(l, 100, hex(0x3366CC)).partage();
    for _ in 0..2 {
        assert!(h.app.epingle(Source::de(image(200)), None));
        h.tourne();
    }
    let v: Vec<Fen> = h.ouvertes.iter().copied().collect();
    let place = |h: &Hote, f| h.app.poses[f].r;
    assert_ne!(place(&h, &v[0]), place(&h, &v[1]), "pas l'une sur l'autre");
    h.attend(0.5);
    let avant = place(&h, &v[1]);
    h.app.pointeur = (400, 300);
    h.app.bouge_epingle(v[1], true);
    h.app.pointeur = (470, 340);
    h.app.bouge_epingle(v[1], false);
    h.tourne();
    let apres = place(&h, &v[1]);
    assert_eq!((apres.x - avant.x, apres.y - avant.y), (70, 40));
    // Lâchée en plein mouvement, elle va jusqu'au bout : le dernier pas arrive au relâché.
    let (avant, c) = (apres, milieu(&h, v[1]));
    for (p, x, bouton) in [
        ((400, 300), 0.0, true),
        ((440, 300), 40.0, true),
        ((500, 310), 60.0, false),
    ] {
        h.app.pointeur = p;
        h.souris(v[1], c.0 + x, c.1, x == 0.0, bouton, !bouton);
    }
    let apres = place(&h, &v[1]);
    assert_eq!((apres.x - avant.x, apres.y - avant.y), (100, 10));
    for f in &v {
        h.touche(*f, Touche::Echap, RIEN);
    }
    h.attend(0.6);
    assert!(h.ouvertes.is_empty(), "{:?}", h.ouvertes);
    for _ in 0..12 {
        assert!(h.app.epingle(Source::de(image(50)), None));
        h.tourne();
    }
    assert!(!h.app.epingle(Source::de(image(50)), None), "douze au plus");
}

#[test]
fn une_epingle_qu_on_zoome_tient_dans_sa_fenetre() {
    for (l, haut, cran) in [(900, 600, 96.0), (900, 600, -96.0), (300, 16_383, 96.0)] {
        let mut h = Hote::new("epingle-zoom");
        let i = Pixels::uni(l, haut, hex(0x3366CC)).partage();
        assert!(h.app.epingle(Source::de(i), None));
        h.tourne();
        h.attend(0.5);
        let f = *h.ouvertes.first().unwrap();
        let place = |h: &Hote| h.app.poses[&f].r;
        let image = |h: &Hote| match h.app.vues.get(&f) {
            Some(Vue::Epingle(v)) => RectPx::de_rect(&v.place()),
            _ => panic!("fermée"),
        };
        let depart = image(&h);
        let (mut vues, c) = (vec![place(&h)], milieu(&h, f));
        for _ in 0..40 {
            h.souris(f, c.0, c.1, false, false, false);
            h.t += 0.03;
            h.passe(
                f,
                Entrees {
                    souris: Some(pt(c.0, c.1)),
                    molette: pt(0.0, cran),
                    ..Default::default()
                },
            );
            let r = place(&h);
            assert_eq!(r.union(&image(&h)), r, "{l} x {haut} : l'image est coupée");
            assert!(r.l.max(r.h) <= 16_384, "{r:?}");
            if vues.last() != Some(&r) {
                vues.push(r);
            }
        }
        assert!(vues.len() < 12, "{} fenêtres pour 40 crans", vues.len());
        assert_ne!(image(&h), depart);
        h.attend(2.5);
        assert_eq!(place(&h), image(&h).gonfle(30), "resserrée à la fin");
    }
}

#[test]
fn une_epingle_se_tire_en_plein_zoom_sans_sauter() {
    let mut h = Hote::new("epingle-tire");
    let i = Pixels::uni(600, 400, hex(0x3366CC)).partage();
    assert!(h.app.epingle(Source::de(i), None));
    h.tourne();
    h.attend(0.5);
    let f = *h.ouvertes.first().unwrap();
    let coin = |h: &Hote| match h.app.vues.get(&f) {
        Some(Vue::Epingle(v)) => v.coin(),
        _ => panic!("fermée"),
    };
    // Le pointeur, sur le bureau, et la souris dans la fenêtre du moment.
    let geste = |h: &mut Hote, p: (i32, i32), molette: f32, appui: bool, bouton: bool| {
        let r = h.app.poses[&f].r;
        h.app.pointeur = p;
        h.t += 0.016;
        h.passe(
            f,
            Entrees {
                souris: Some(pt((p.0 - r.x) as f32, (p.1 - r.y) as f32)),
                molette: pt(0.0, molette),
                appui,
                bouton,
                ..Default::default()
            },
        );
    };
    let p = h.app.poses[&f].r.centre();
    geste(&mut h, p, 0.0, false, false);
    for _ in 0..4 {
        geste(&mut h, p, 96.0, false, false);
    }
    geste(&mut h, p, 0.0, true, true);
    let mut avant = coin(&h);
    for n in 1..=12 {
        geste(&mut h, (p.0 + 10 * n, p.1), 0.0, false, true);
        let c = coin(&h);
        assert!(
            (c.x - avant.x).abs() < 30.0,
            "un saut : {avant:?} puis {c:?}"
        );
        avant = c;
    }
    // Tenue sans bouger, elle ne se redessine plus.
    let fin = (p.0 + 120, p.1);
    for _ in 0..200 {
        geste(&mut h, fin, 0.0, false, true);
    }
    h.app.sales.clear();
    geste(&mut h, fin, 0.0, false, true);
    assert!(!h.app.sales.contains(&f), "rien à redessiner");
}

fn bilan(h: &Hote, nom: &str) -> BilanFilm {
    let chemin = h.app.dossier_films().join(nom);
    let _ = std::fs::create_dir_all(h.app.dossier_films());
    std::fs::write(&chemin, b"film").unwrap();
    BilanFilm {
        chemin,
        duree: 4.2,
        image: Pixels::uni(320, 200, hex(0x448822)).partage(),
        coupe: None,
    }
}

#[test]
fn une_video_se_prepare_tourne_et_se_range() {
    let mut h = Hote::pro("video");
    h.action(Action::Video);
    h.tire(V, (100.0, 100.0), (400.0, 300.0));
    let Some(OrdreFilm::Prepare(d)) = h.films.first().copied() else {
        panic!("rien de préparé : {:?}", h.films)
    };
    assert_eq!(d.zone, rect_px(100, 100, 300, 200), "côtés pairs");
    assert!(h.echap && h.ouvertes.contains(&Fen::Decompte));
    h.attend(3.3);
    assert_eq!(h.films.last(), Some(&OrdreFilm::Part));
    assert!(!h.echap, "Échap revient aux autres applications");
    h.ev(Ev::Film(EvFilm::Parti));
    h.attend(1.0);
    h.app.pause();
    h.app.pause();
    h.app.micro();
    h.tourne();
    assert_eq!(
        h.films[2..],
        [
            OrdreFilm::Pause(true),
            OrdreFilm::Pause(false),
            OrdreFilm::Micro(true)
        ]
    );
    // Rien d'autre ne vient se poser sur l'image ; le même raccourci arrête.
    for a in [Action::PleinEcran, Action::Barre, Action::Defilante] {
        h.action(a);
    }
    assert!(h.copies.is_empty() && h.defiles.is_empty());
    assert!(!h.ouvertes.contains(&Fen::Barre));
    h.action(Action::Video);
    h.action(Action::Video);
    let arrets = h.films.iter().filter(|o| **o == OrdreFilm::Arrete).count();
    assert_eq!(arrets, 1);
    let b = bilan(&h, "film.mp4");
    let c = b.chemin.clone();
    h.ev(Ev::Film(EvFilm::Fini(Ok(b))));
    h.attend(1.0);
    assert!(h.ouvertes.contains(&Fen::Vignettes) && !h.ouvertes.contains(&Fen::Film));
    assert!(!h.ouvertes.contains(&Fen::Contour));
    let id = *h.app.prises.keys().last().unwrap();
    h.app.geste_carte(id, Geste::Copier);
    h.tourne();
    assert!(matches!(h.copies.last(), Some(Contenu::Fichiers(v)) if v[..] == [c.clone()]));
    h.app.geste_carte(id, Geste::Supprimer);
    h.attend(6.0);
    assert!(!c.exists(), "supprimer la vignette supprime le film");
}

#[test]
fn echap_abandonne_le_decompte_d_un_film() {
    let mut h = Hote::pro("film-annule");
    h.action(Action::Gif);
    h.tire(V, (100.0, 100.0), (140.0, 130.0));
    let Some(OrdreFilm::Prepare(d)) = h.films.first().copied() else {
        panic!()
    };
    assert_eq!((d.gif, d.zone.l, d.zone.h), (true, 120, 120), "agrandie");
    h.attend(1.0);
    h.ev(Ev::Echap);
    h.attend(1.0);
    assert_eq!(h.films.last(), Some(&OrdreFilm::Jette));
    assert!(h.ouvertes.is_empty() && !h.echap, "{:?}", h.ouvertes);
    // Un refus du codeur se dit, et tout se ferme.
    h.action(Action::Video);
    h.tire(V, (100.0, 100.0), (400.0, 300.0));
    h.ev(Ev::Film(EvFilm::Rate("codeur absent".into())));
    h.attend(1.0);
    assert_eq!(h.ouvertes, BTreeSet::from([Fen::Bandeau]));
}

#[test]
fn une_page_defile_puis_se_copie() {
    let mut h = Hote::pro("defile");
    h.action(Action::Defilante);
    h.tire(V, (100.0, 100.0), (400.0, 400.0));
    let Some(OrdreDefile::Part { zone, .. }) = h.defiles.first().copied() else {
        panic!("rien n'est parti")
    };
    assert_eq!(zone, rect_px(100, 100, 301, 301));
    h.ev(Ev::Defile(EvDefile::Apercu {
        image: Pixels::uni(100, 300, hex(0xAACCEE)).partage(),
        hauteur: 900,
    }));
    h.ev(Ev::Defile(EvDefile::TropVite(true)));
    h.attend(0.3);
    assert!(h.ouvertes.contains(&Fen::Mot));
    h.ev(Ev::Defile(EvDefile::TropVite(false)));
    h.action(Action::Video);
    assert!(h.films.is_empty() && h.echap && h.entree);
    h.ev(Ev::Entree);
    assert_eq!(h.defiles.last(), Some(&OrdreDefile::Termine));
    let i = Pixels::uni(301, 2400, hex(0xAACCEE)).partage();
    h.ev(Ev::Defile(EvDefile::Fini(Some(i))));
    assert_eq!(h.derniere_image().h, 2400);
    assert!(!h.echap && !h.entree, "les touches sont rendues");
    h.attend(1.0);
    assert_eq!(h.ouvertes, BTreeSet::from([Fen::Vignettes]));
}

#[test]
fn les_reglages_se_gardent_et_se_defendent() {
    let mut h = Hote::pro("reglages");
    h.action(Action::Reglages);
    h.attend(0.4);
    assert!(h.ouvertes.contains(&Fen::Reglages));
    let regle = |h: &mut Hote, r| {
        h.app.regle(r);
        h.tourne();
    };
    regle(&mut h, Reglage::Copier(false));
    regle(&mut h, Reglage::Enregistrer(false));
    regle(&mut h, Reglage::Vignette(false));
    assert!(
        h.app.reglages.vignette,
        "une capture va toujours quelque part"
    );
    regle(&mut h, Reglage::Nom("  ".into()));
    assert_ne!(h.app.reglages.nom.trim(), "");
    regle(&mut h, Reglage::Demarrage(true));
    regle(&mut h, Reglage::Film60(true));
    let relus = App::new(h.app.dossiers.clone(), h.app.systeme, h.app.ecrans.clone()).reglages;
    let texte = |r: &crate::modele::reglages::Reglages| String::from_utf8(r.ecrire()).unwrap();
    assert_eq!(
        texte(&relus),
        texte(&h.app.reglages),
        "le disque dit pareil"
    );
    assert!(relus.demarrage && relus.film_60 && !relus.copier);

    // Un raccourci déjà pris est refusé, un libre est gardé.
    let saisit = |h: &mut Hote, c: char| {
        if let Some(Vue::Reglages(v)) = h.app.vues.get_mut(&Fen::Reglages) {
            v.saisie = Some(Action::Zone);
        }
        h.ev(Ev::Saisie(Frappe {
            touche: Touche::Car(c),
            mods: Mods { maj: true, ..CTRL },
            repete: false,
        }));
    };
    let avant = h.app.reglages.voulus(Action::Zone);
    saisit(&mut h, 'C');
    assert_eq!(h.app.reglages.voulus(Action::Zone), avant);
    saisit(&mut h, 'K');
    assert_ne!(h.app.reglages.voulus(Action::Zone), avant);
    // Sans licence, le Pro se referme.
    regle(&mut h, Reglage::Activer("BS1.faux.faux".into()));
    assert!(h.app.pro());
    regle(&mut h, Reglage::Retirer);
    assert!(!h.app.pro());
}

#[test]
fn l_installateur_pose_puis_lance() {
    let mut h = Hote::new("installateur");
    h.app.ouvre_installateur(false);
    h.tourne();
    h.attend(0.8);
    h.app.installe();
    h.tourne();
    for fait in [100, 700, 1000] {
        h.ev(Ev::Installation(EvInstallation::Avance {
            fait,
            total: 1000,
        }));
        h.attend(0.1);
    }
    h.ev(Ev::Installation(EvInstallation::Finie));
    h.attend(1.0);
    h.touche(Fen::Installateur, Touche::Entree, RIEN);
    h.attend(3.0);
    assert!(h.lance.is_some() && h.quitte, "{:?} {}", h.lance, h.quitte);
}

#[test]
fn un_ecran_debranche_n_oublie_personne() {
    let mut h = Hote::pro("debranche");
    h.action(Action::Reglages);
    let f = Fen::Reglages;
    h.ev(Ev::Deplacee(f, rect_px(900, 50, 640, 480), 1.25));
    h.action(Action::Zone);
    let e = h.app.ecrans[0];
    h.ev(Ev::Ecrans(vec![e]));
    h.attend(0.5);
    assert!(h.app.etape.libre(), "la sélection s'arrête");
    assert!(!h.ouvertes.contains(&Fen::Voile(1)));
    h.souris(V, pt(5.0, 5.0).x, 5.0, false, false, false);
    h.action(Action::Zone);
    h.tire(V, (10.0, 10.0), (59.0, 59.0));
    assert_eq!(h.derniere_image().l, 50);
}

#[test]
fn deux_captures_de_suite_gardent_leurs_vignettes() {
    let mut h = Hote::new("suite");
    for _ in 0..2 {
        h.action(Action::PleinEcran);
        h.attend(0.05);
    }
    h.attend(1.0);
    let Some(Vue::Vignettes(v)) = h.app.vues.get(&Fen::Vignettes) else {
        panic!("pas de vignettes")
    };
    assert_eq!(v.cartes.len(), 2);
    assert!(v.cartes.iter().all(|c| !c.attendue()), "chacune se voit");
}

#[test]
fn quitter_fait_les_suppressions_en_attente() {
    let mut h = Hote::pro("quitter");
    h.app.reglages.enregistrer = true;
    for _ in 0..2 {
        h.action(Action::PleinEcran);
        h.attend(1.0);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let (images, recents) = (h.app.dossiers.images.clone(), h.app.dossiers.recents());
    assert_eq!((compte(&images), compte(&recents)), (2, 2));
    let id = *h.app.prises.keys().next().unwrap();
    h.app.geste_carte(id, Geste::Supprimer);
    h.attend(0.5);
    h.action(Action::Quitter);
    assert!(h.quitte);
    assert_eq!((compte(&images), compte(&recents)), (1, 1));
}

#[test]
fn trop_de_vignettes_une_suppression_en_attente_se_fait() {
    let mut h = Hote::new("trop");
    h.app.reglages.enregistrer = true;
    h.app.reglages.vignette_duree = 0;
    h.action(Action::PleinEcran);
    h.attend(1.0);
    let id = *h.app.prises.keys().next().unwrap();
    h.app.geste_carte(id, Geste::Supprimer);
    for _ in 0..4 {
        h.action(Action::PleinEcran);
        h.attend(0.6);
    }
    assert_eq!(
        compte(&h.app.dossiers.images),
        4,
        "poussée dehors, elle part aussi"
    );
}

#[test]
fn l_icone_ouvre_et_ferme_le_menu() {
    let mut h = Hote::new("icone");
    let clic = |h: &mut Hote| h.ev(Ev::Icone { x: 780, y: 580 });
    clic(&mut h);
    h.attend(0.5);
    assert!(h.ouvertes.contains(&Fen::Menu));
    // Le clic lui prend d'abord le clavier : le menu se ferme, et reste fermé.
    h.ev(Ev::FocusPerdu(Fen::Menu));
    h.attend(0.1);
    clic(&mut h);
    h.attend(0.5);
    assert!(!h.ouvertes.contains(&Fen::Menu));
    clic(&mut h);
    assert!(h.ouvertes.contains(&Fen::Menu));
    // Relancer l'app montre la barre, deux fois plutôt qu'une.
    for _ in 0..2 {
        h.ev(Ev::Relance);
        h.attend(0.5);
        assert!(h.ouvertes.contains(&Fen::Barre) && !h.ouvertes.contains(&Fen::Menu));
    }
}

#[test]
fn un_film_s_arrete_quand_la_session_se_verrouille() {
    let mut h = Hote::pro("verrou");
    h.action(Action::Video);
    h.tire(V, (100.0, 100.0), (400.0, 300.0));
    h.ev(Ev::Verrouillee);
    assert_eq!(
        h.films.last(),
        Some(&OrdreFilm::Jette),
        "rien n'était filmé"
    );
    h.attend(1.0);
    h.action(Action::Video);
    h.tire(V, (100.0, 100.0), (400.0, 300.0));
    h.attend(3.3);
    h.ev(Ev::Film(EvFilm::Parti));
    h.attend(1.0);
    h.ev(Ev::Verrouillee);
    assert_eq!(h.films.last(), Some(&OrdreFilm::Arrete));
}

#[test]
fn choisir_deplacer_et_supprimer_plusieurs_annotations() {
    let mut h = dans_l_editeur("plusieurs");
    let c = milieu(&h, Fen::Editeur);
    let e = Fen::Editeur;
    h.tire(e, (c.0 - 120.0, c.1 - 80.0), (c.0 - 40.0, c.1 - 60.0));
    h.tire(e, (c.0 - 120.0, c.1 + 40.0), (c.0 - 40.0, c.1 + 60.0));
    let places = |h: &Hote| -> Vec<(f32, f32)> {
        let l = editeur(h).h.doc.objets.iter();
        l.map(|o| (o.cadre().x, o.cadre().y)).collect()
    };
    assert_eq!(places(&h).len(), 2);
    h.touche(e, Touche::Car('A'), CTRL);
    let avant = places(&h);
    h.touche(e, Touche::Droite, Mods { maj: true, ..RIEN });
    for (a, b) in avant.iter().zip(places(&h)) {
        assert!((b.0 - a.0 - 10.0).abs() < 0.01 && (b.1 - a.1).abs() < 0.01);
    }
    h.touche(e, Touche::Car('D'), CTRL);
    assert_eq!(places(&h).len(), 4);
    h.touche(e, Touche::Suppr, RIEN);
    assert_eq!(places(&h).len(), 2, "seules les copies étaient choisies");
    // Poussées loin, elles restent à portée.
    h.touche(e, Touche::Car('A'), CTRL);
    for _ in 0..200 {
        h.touche(e, Touche::Gauche, Mods { maj: true, ..RIEN });
    }
    let doc = &editeur(&h).h.doc;
    let k = doc.cadre().en_rect();
    let b = doc
        .objets
        .iter()
        .map(|o| o.cadre())
        .reduce(|a, b| a.union(&b));
    assert!(b.unwrap().droite() > k.x + 1.0, "{b:?}");
    // Rien ne se crée hors de l'image.
    let n = doc.objets.len();
    h.tire(e, (12.0, c.1), (40.0, c.1 + 30.0));
    assert_eq!(editeur(&h).h.doc.objets.len(), n);
}

#[test]
fn le_fond_s_ouvre_sans_se_poser() {
    let mut h = dans_l_editeur("fond");
    let e = Fen::Editeur;
    h.touche(e, Touche::Car('F'), RIEN);
    h.attend(0.3);
    assert!(editeur(&h).h.doc.fond.is_none());
    assert!(editeur(&h).main.outil == crate::vues::editeur::Outil::Fond);
    h.ev(Ev::FermeDemande(e));
    h.attend(0.5);
    h.action(Action::PleinEcran);
    h.attend(1.0);
    assert!(editeur(&h).main.outil != crate::vues::editeur::Outil::Fond);
}

#[test]
fn epingler_n_est_pas_enregistrer() {
    let mut h = dans_l_editeur("garder");
    fleche(&mut h);
    h.app.sortie_editeur(Sortie::Epingler);
    h.attend(0.1);
    h.ev(Ev::FermeDemande(Fen::Editeur));
    h.attend(0.3);
    assert!(
        h.ouvertes.contains(&Fen::Editeur),
        "les notes ne sont nulle part"
    );
}

#[test]
fn une_touche_tenue_n_enregistre_qu_une_fois() {
    let mut h = dans_l_editeur("tenue");
    fleche(&mut h);
    let avant = compte(&h.app.dossiers.images);
    for repete in [false, true, true, true] {
        h.t += 0.03;
        let f = Frappe {
            touche: Touche::Car('S'),
            mods: CTRL,
            repete,
        };
        h.passe(
            Fen::Editeur,
            Entrees {
                frappes: vec![f],
                mods: CTRL,
                ..Default::default()
            },
        );
    }
    assert_eq!(compte(&h.app.dossiers.images), avant + 1);
}

#[test]
fn ce_qui_est_masque_ne_se_lit_pas() {
    let mut h = dans_l_editeur("masque");
    let nue = editeur(&h).base.clone();
    let bouton = h.app.memoires[&Fen::Editeur]
        .place(crate::ui::id(("sortie", Bouton::Texte)))
        .unwrap()
        .centre();
    h.clic(Fen::Editeur, bouton.x, bouton.y);
    h.attend(1.0);
    assert_eq!(h.lues.last().unwrap().o, nue.o);
    fleche(&mut h);
    // Un fond ne déplace pas les mots.
    if let Some(Vue::Editeur(v)) = h.app.vues.get_mut(&Fen::Editeur) {
        v.h.fait(|d| d.fond = Some(Default::default()));
    }
    h.clic(Fen::Editeur, bouton.x, bouton.y);
    h.attend(0.2);
    let lue = h.lues.last().unwrap();
    assert_eq!((lue.l, lue.h), (nue.l, nue.h));
    assert_ne!(lue.o, nue.o, "l'image lue porte les annotations");
}

#[test]
fn un_trace_revenu_a_son_depart_ne_laisse_rien() {
    let mut h = dans_l_editeur("trace-nul");
    let (e, c) = (Fen::Editeur, milieu(&h, Fen::Editeur));
    for o in ['A', 'R', 'E', 'L', 'B'] {
        h.touche(e, Touche::Car(o), RIEN);
        h.souris(e, c.0, c.1, false, false, false);
        h.souris(e, c.0, c.1, true, true, false);
        h.souris(e, c.0 + 60.0, c.1 + 40.0, false, true, false);
        assert_eq!(editeur(&h).h.doc.objets.len(), 1, "{o}");
        h.souris(e, c.0 + 1.0, c.1, false, true, false);
        h.souris(e, c.0 + 1.0, c.1, false, false, true);
        assert!(editeur(&h).h.doc.objets.is_empty(), "{o}");
    }
    assert!(!editeur(&h).a_perdre());
}

#[test]
fn un_trace_plat_reste_et_se_relit() {
    let e = Fen::Editeur;
    for (o, fin, reste) in [
        ('B', 3.0, true),
        ('B', 0.0, false),
        ('L', 0.0, true),
        ('R', 0.0, true),
        ('E', 0.0, true),
    ] {
        let mut h = dans_l_editeur("trace-plat");
        let c = milieu(&h, e);
        h.touche(e, Touche::Car(o), RIEN);
        h.souris(e, c.0, c.1, false, false, false);
        h.souris(e, c.0, c.1, true, true, false);
        h.souris(e, c.0 + 100.0, c.1 + 12.0, false, true, false);
        h.souris(e, c.0 + 200.0, c.1 + fin, false, true, false);
        h.souris(e, c.0 + 200.0, c.1 + fin, false, false, true);
        let d = &editeur(&h).h.doc;
        let relu = crate::editeur::document::Document::lire(&d.json(), d.l, d.h);
        let n = (d.objets.len(), relu.objets.len());
        let voulu = reste as usize;
        assert_eq!(n, (voulu, voulu), "{o}, haut de {fin}");
    }
}

#[test]
fn echap_en_plein_trace_ne_laisse_rien_de_choisi() {
    let mut h = dans_l_editeur("trace-echap");
    let (e, c) = (Fen::Editeur, milieu(&h, Fen::Editeur));
    h.touche(e, Touche::Car('A'), RIEN);
    h.souris(e, c.0, c.1, false, false, false);
    h.souris(e, c.0, c.1, true, true, false);
    h.souris(e, c.0 + 60.0, c.1 + 40.0, false, true, false);
    h.touche(e, Touche::Echap, RIEN);
    h.souris(e, c.0 + 60.0, c.1 + 40.0, false, false, true);
    assert!(editeur(&h).h.doc.objets.is_empty());
    h.touche(e, Touche::Echap, RIEN);
    h.attend(0.6);
    assert!(!h.ouvertes.contains(&e), "le second Échap ferme");
}

#[test]
fn la_couleur_prise_pendant_la_frappe_va_au_texte() {
    let mut h = dans_l_editeur("texte-couleur");
    let e = Fen::Editeur;
    let c = milieu(&h, e);
    let tape = |h: &mut Hote, t: &str| {
        h.t += 0.02;
        h.passe(
            e,
            Entrees {
                saisie: t.into(),
                ..Default::default()
            },
        );
    };
    h.touche(e, Touche::Car('T'), RIEN);
    h.clic(e, c.0, c.1);
    tape(&mut h, "un");
    h.attend(0.3);
    let etage = crate::ui::id(("etage", crate::vues::editeur::Outil::Texte, true));
    let bleu = (0..12usize)
        .map(|n| crate::ui::id((crate::ui::id((etage, n)), 5usize)))
        .find_map(|i| h.app.memoires[&e].place(i))
        .expect("les couleurs du texte");
    h.clic(e, bleu.centre().x, bleu.centre().y);
    tape(&mut h, " deux");
    h.touche(e, Touche::Entree, RIEN);
    h.attend(0.1);
    let l = &editeur(&h).h.doc.objets;
    assert!(
        matches!(&l[..], [o] if o.couleur.code() == hex(crate::editeur::document::COULEURS[5].0).code()
            && matches!(&o.corps, crate::editeur::document::Corps::Texte { texte, .. } if texte == "un deux"))
    );
}

#[test]
fn entree_pose_le_texte_et_echap_l_abandonne() {
    let mut h = dans_l_editeur("saisie");
    let e = Fen::Editeur;
    let c = milieu(&h, e);
    let tape = |h: &mut Hote, t: &str| {
        h.t += 0.02;
        h.passe(
            e,
            Entrees {
                saisie: t.into(),
                ..Default::default()
            },
        );
    };
    h.touche(e, Touche::Car('T'), RIEN);
    h.clic(e, c.0, c.1);
    tape(&mut h, "un");
    h.touche(e, Touche::Entree, Mods { maj: true, ..RIEN });
    tape(&mut h, "deux");
    h.touche(e, Touche::Entree, RIEN);
    h.attend(0.1);
    let textes = |h: &Hote| -> Vec<String> {
        let l = editeur(h).h.doc.objets.iter();
        l.filter_map(|o| match &o.corps {
            crate::editeur::document::Corps::Texte { texte, .. } => Some(texte.clone()),
            _ => None,
        })
        .collect()
    };
    assert_eq!(textes(&h), ["un\ndeux"]);
    h.clic(e, c.0 - 150.0, c.1 - 90.0);
    h.clic(e, c.0 - 150.0, c.1 - 90.0);
    tape(&mut h, "oubli");
    h.touche(e, Touche::Echap, RIEN);
    h.attend(0.1);
    assert_eq!(textes(&h), ["un\ndeux"], "Échap ne garde rien");
    assert!(h.ouvertes.contains(&e));
}

#[test]
fn tout_choisir_effacer_copier() {
    let mut h = dans_l_editeur("tout-efface");
    let e = Fen::Editeur;
    let nue = editeur(&h).base.clone();
    let c = milieu(&h, e);
    let tape = |h: &mut Hote, t: &str| {
        h.t += 0.02;
        h.passe(
            e,
            Entrees {
                saisie: t.into(),
                ..Default::default()
            },
        );
    };
    h.touche(e, Touche::Car('A'), RIEN);
    h.tire(e, (c.0 - 100.0, c.1 - 60.0), (c.0 - 60.0, c.1 + 20.0));
    h.touche(e, Touche::Car('R'), RIEN);
    h.tire(e, (c.0 + 20.0, c.1 - 80.0), (c.0 + 100.0, c.1 + 10.0));
    h.touche(e, Touche::Car('B'), RIEN);
    h.tire(e, (c.0 - 100.0, c.1 + 40.0), (c.0 + 40.0, c.1 + 60.0));
    h.touche(e, Touche::Car('T'), RIEN);
    h.clic(e, c.0 + 60.0, c.1 + 60.0);
    for l in "Voilà l'été !".chars() {
        tape(&mut h, &l.to_string());
    }
    h.touche(e, Touche::Entree, Mods { maj: true, ..RIEN });
    for l in "Ça marche.".chars() {
        tape(&mut h, &l.to_string());
    }
    h.touche(e, Touche::Entree, RIEN);
    h.attend(0.5);
    assert_eq!(editeur(&h).h.doc.objets.len(), 4);
    h.touche(e, Touche::Car('C'), CTRL);
    h.attend(1.0);
    h.touche(e, Touche::Car('A'), CTRL);
    h.attend(0.5);
    h.touche(e, Touche::Suppr, RIEN);
    h.attend(0.3);
    assert!(editeur(&h).h.doc.objets.is_empty());
    h.touche(e, Touche::Car('C'), CTRL);
    h.attend(1.0);
    assert_eq!(h.derniere_image().o, nue.o);
    h.touche(e, Touche::Car('Z'), CTRL);
    h.attend(0.3);
    assert_eq!(editeur(&h).h.doc.objets.len(), 4);
}

/// Une fenêtre à laquelle personne ne touche ne coûte rien, même sous un pointeur au repos.
#[test]
fn au_calme_rien_ne_se_redessine() {
    let mut h = dans_l_editeur("calme");
    let e = Fen::Editeur;
    fleche(&mut h);
    h.touche(e, Touche::Car('C'), CTRL);
    let calmes = |h: &mut Hote, quoi: &str| {
        // Les vignettes, elles, montrent le temps qui passe.
        for f in h
            .ouvertes
            .clone()
            .into_iter()
            .filter(|f| *f != Fen::Vignettes)
        {
            let p = &h.app.poses[&f];
            let (l, b) = (p.r.l as f32 / p.k, p.r.h as f32 / p.k);
            for s in [None, Some(pt(l * 0.4, 20.0)), Some(pt(l * 0.5, b * 0.5))] {
                h.redessins(f, s, 3.0);
                let n = h.redessins(f, s, 5.0);
                assert_eq!(n, 0, "{quoi} {f:?} {s:?} se redessine tout seul");
            }
        }
    };
    calmes(&mut h, "éditeur");
    h.touche(e, Touche::Echap, RIEN);
    h.touche(e, Touche::Echap, RIEN);
    h.attend(8.0);
    assert!(h.ouvertes.is_empty());
    for a in [
        Action::Barre,
        Action::Reglages,
        Action::Historique,
        Action::Zone,
        Action::Fenetre,
        Action::Pipette,
    ] {
        h.action(a);
        calmes(&mut h, a.cle());
        for f in h.ouvertes.clone() {
            h.touche(f, Touche::Echap, RIEN);
        }
        h.attend(2.0);
        assert!(h.ouvertes.is_empty(), "{a:?}");
    }
}

fn preuve_film(nom: &str) -> Hote {
    let mut h = Hote::pro(nom);
    h.action(Action::Video);
    h.tire(V, (100.0, 100.0), (400.0, 300.0));
    h.attend(3.3);
    h.ev(Ev::Film(EvFilm::Parti));
    h.attend(1.0);
    h
}

#[test]
fn preuve_barre_des_taches_qui_bouge_n_arrete_pas_le_film() {
    let mut h = preuve_film("p-barre");
    let mut e = h.app.ecrans.clone();
    e[1].travail.h -= 40;
    h.ev(Ev::Ecrans(e));
    assert_ne!(
        h.films.last(),
        Some(&OrdreFilm::Arrete),
        "film arrêté par la zone de travail"
    );
}

#[test]
fn preuve_verrou_pendant_le_retardateur() {
    let mut h = Hote::new("p-verrou");
    h.app.reglages.retard = 3;
    h.action(Action::PleinEcran);
    h.attend(1.0);
    h.ev(Ev::Verrouillee);
    h.attend(4.0);
    assert!(
        h.copies.is_empty(),
        "une capture est partie, session verrouillée"
    );
}

#[test]
fn preuve_epingle_d_un_ecran_debranche() {
    let mut h = Hote::new("p-epingle");
    let i = Pixels::uni(200, 150, hex(0xFF8000)).partage();
    assert!(h.app.epingle(Source::de(i), Some((1100, 200))));
    h.tourne();
    h.attend(0.5);
    let f = *h
        .ouvertes
        .iter()
        .find(|f| matches!(f, Fen::Epingle(_)))
        .unwrap();
    let e = h.app.ecrans[0];
    h.ev(Ev::Ecrans(vec![e]));
    h.attend(0.5);
    // Windows, lui, a pu ramener la fenêtre ; l'app ne le sait pas.
    h.app.pointeur = (300, 200);
    h.app.bouge_epingle(f, true);
    h.app.pointeur = (310, 210);
    h.app.bouge_epingle(f, false);
    let r = h.app.poses[&f].r;
    assert!(
        r.x < e.r.droite(),
        "l'épingle repart hors de l'écran : {r:?}"
    );
}

// ---------------------------------------------------------------- gestes qui se chevauchent

#[test]
fn enregistrer_pendant_copier_et_fermer() {
    let mut h = dans_l_editeur("copie-puis-ecrit");
    fleche(&mut h);
    let images = h.app.dossiers.images.clone();
    let avant = compte(&images);
    h.retient = true;
    sort(&mut h, Sortie::Copier { ferme: true });
    h.touche(Fen::Editeur, Touche::Car('S'), CTRL);
    h.libere();
    h.attend(0.5);
    assert_eq!(compte(&images), avant + 1, "les deux se font");
    assert!(!h.ouvertes.contains(&Fen::Editeur), "puis il se ferme");
}

#[test]
fn une_annotation_pendant_copier_et_fermer_n_est_pas_perdue() {
    let mut h = dans_l_editeur("copie-puis-note");
    fleche(&mut h);
    h.retient = true;
    sort(&mut h, Sortie::Copier { ferme: true });
    rectangle(&mut h);
    h.libere();
    h.attend(0.5);
    assert!(editeur(&h).demande_ouverte(), "il demande avant de fermer");
}

#[test]
fn copier_le_texte_en_attente_n_empeche_ni_de_fermer_ni_de_quitter() {
    for quitte in [false, true] {
        let mut h = dans_l_editeur(if quitte {
            "texte-quitte"
        } else {
            "texte-ferme"
        });
        fleche(&mut h);
        h.retient = true;
        h.touche(Fen::Editeur, Touche::Car('S'), CTRL);
        h.app.editeur().unwrap().sort(Sortie::Texte);
        if quitte {
            h.action(Action::Quitter);
        } else {
            h.ev(Ev::FermeDemande(Fen::Editeur));
        }
        h.attend(0.1);
        h.libere();
        h.attend(0.5);
        assert_eq!(h.quitte, quitte);
        assert!(!h.ouvertes.contains(&Fen::Editeur));
    }
}

#[test]
fn deux_sorties_demandees_dans_la_meme_passe() {
    let mut h = dans_l_editeur("meme-passe");
    fleche(&mut h);
    h.attend(0.2);
    let bouton = crate::ui::id(("sortie", Bouton::Texte));
    let c = h.app.memoires[&Fen::Editeur]
        .place(bouton)
        .unwrap()
        .centre();
    let n = h.copies.len();
    h.souris(Fen::Editeur, c.x, c.y, false, false, false);
    h.souris(Fen::Editeur, c.x, c.y, true, true, false);
    let copier = Sortie::Copier { ferme: false };
    h.app.editeur().unwrap().sort(copier);
    h.souris(Fen::Editeur, c.x, c.y, false, false, true);
    h.attend(0.1);
    assert_eq!((h.lues.len(), h.copies.len()), (1, n + 1));
}

#[test]
fn un_relache_vu_trop_tard_ne_deplace_rien() {
    let mut h = dans_l_editeur("relache");
    let (e, c) = (Fen::Editeur, milieu(&h, Fen::Editeur));
    rectangle(&mut h);
    let r = editeur(&h).h.doc.objets[0].cadre();
    h.touche(e, Touche::Echap, RIEN);
    let bord = (c.0 + 20.0, c.1 - 40.0);
    h.souris(e, bord.0, bord.1, false, false, false);
    h.souris(e, bord.0, bord.1, true, true, false);
    h.souris(e, bord.0 + 10.0, bord.1, false, true, false);
    let tire = editeur(&h).h.doc.objets[0].cadre();
    assert!(tire.x > r.x);
    h.t += 0.01;
    h.passe(
        e,
        Entrees {
            souris: Some(pt(c.0 - 200.0, c.1 + 40.0)),
            relache: true,
            perdu: true,
            ..Default::default()
        },
    );
    assert_eq!(editeur(&h).h.doc.objets[0].cadre(), tire);
}

#[test]
fn un_travail_perdu_n_oublie_pas_la_fermeture() {
    let mut h = dans_l_editeur("perdu-ferme");
    fleche(&mut h);
    h.retient = true;
    h.touche(Fen::Editeur, Touche::Car('S'), CTRL);
    h.ev(Ev::FermeDemande(Fen::Editeur));
    h.retenus.clear();
    h.retient = false;
    h.ev(Ev::Interrompu);
    h.attend(0.2);
    assert!(editeur(&h).demande_ouverte());
}

#[test]
fn le_meme_breezy_ouvert_deux_fois_garde_ses_notes() {
    let mut h = dans_l_editeur("deux-fois");
    fleche(&mut h);
    let c = h.app.dossiers.temp.join("x.breezy");
    std::fs::create_dir_all(c.parent().unwrap()).unwrap();
    h.sous = Some(c.clone());
    sort(&mut h, Sortie::Breezy);
    rectangle(&mut h);
    // Double-clic sur le même fichier : ce qu'il contient est plus vieux que l'éditeur.
    h.ev(Ev::Ouvre(c));
    h.attend(0.2);
    assert!(!editeur(&h).demande_ouverte());
    sort(&mut h, Sortie::Breezy);
    h.ev(Ev::FermeDemande(Fen::Editeur));
    h.attend(0.3);
    assert!(!h.ouvertes.contains(&Fen::Editeur));
}
