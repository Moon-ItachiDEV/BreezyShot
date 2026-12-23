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
    h.app.sortie_editeur(Sortie::Breezy);
    h.attend(0.1);
    assert!(c.exists());
    // Enregistré, il se ferme sans rien demander.
    h.ev(Ev::FermeDemande(Fen::Editeur));
    h.attend(0.5);
    assert!(!h.ouvertes.contains(&Fen::Editeur));
    h.ev(Ev::Ouvre(c));
    h.attend(0.3);
    assert_eq!(editeur(&h).h.doc.json(), notes);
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
