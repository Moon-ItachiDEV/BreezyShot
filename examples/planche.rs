//! Planche de contrôle : pictogrammes, logo et composants, en clair et en sombre.
#[cfg(not(windows))]
fn main() {
    use breezyshot::composants::*;
    use breezyshot::geo::{pt, rect};
    use breezyshot::icones::Icone::*;
    use breezyshot::logiciel::{Logiciel, PolicesLogicielles};
    use breezyshot::theme::Theme;
    use breezyshot::ui::*;
    let toutes = [
        Zone,
        Ecran,
        Fenetre,
        DerniereZone,
        Retardateur,
        Pipette,
        Defilante,
        Video,
        Gif,
        Texte,
        Historique,
        Reglages,
        Quitter,
        Copier,
        Enregistrer,
        Annoter,
        Supprimer,
        Fermer,
        Epingler,
        Glisser,
        Points,
        ChevronBas,
        ChevronDroit,
        Coche,
        Annuler,
        Retablir,
        Fleche,
        Formes,
        Lettre,
        Numero,
        Stylo,
        Surligneur,
        Flou,
        Projecteur,
        Gomme,
        Fond,
        Rectangle,
        Ellipse,
        Ligne,
        Mosaique,
        Goutte,
        Bande,
        Lecture,
        Pause,
        Arret,
        Micro,
        MicroCoupe,
        Son,
        Clic,
        Dossier,
        Clavier,
        Soleil,
        Lune,
        Systeme,
        Cle,
        Info,
        Alerte,
        Appareil,
        Apres,
        Reduire,
        Agrandir,
        Restaurer,
        Lien,
        Wifi,
        Film,
        Editer,
        Actualiser,
        Barre,
        Image,
        Plus,
        Main,
    ];
    let f = PolicesLogicielles::new();
    let k = 2.0;
    let (l, h) = (760.0, 560.0);
    for sombre in [false, true] {
        let th = Theme::de(sombre);
        let mut m = Memoire::new();
        let mut derniere = None;
        for i in 0..40 {
            let e = Entrees {
                souris: Some(pt(110.0, 330.0)),
                temps: i as f64 / 60.0,
                actif: true,
                ..Entrees::default()
            };
            let mut u = Ui::new(e, &mut m, &th, &f, (l, h), k);
            u.t.remplir(rect(0.0, 0.0, l, h), th.fond);
            for (i, ic) in toutes.iter().enumerate() {
                let c = pt(30.0 + (i % 18) as f32 * 40.0, 30.0 + (i / 18) as f32 * 42.0);
                u.t.icone(*ic, c, 22.0, th.texte);
                u.t.texte(
                    &u.f.mettre(
                        &format!("{ic:?}").chars().take(7).collect::<String>(),
                        &breezyshot::texte::Style::de(7.0, 400),
                        None,
                    ),
                    c.x - 13.0,
                    c.y + 13.0,
                    th.texte3,
                );
            }
            u.t.moulinet(pt(60.0, 240.0), 88.0, 0.0);
            u.t.moulinet(pt(140.0, 240.0), 32.0, 0.0);
            u.t.moulinet(pt(180.0, 240.0), 16.0, 0.0);
            u.carte(rect(220.0, 196.0, 500.0, 90.0), 12.0);
            u.texte(
                rect(240.0, 206.0, 300.0, 24.0),
                "Copier après chaque capture",
                T_CORPS,
                th.texte,
            );
            u.interrupteur(id("a"), 700.0, 218.0, true);
            u.filet(240.0, 240.0, 460.0);
            u.texte(
                rect(240.0, 252.0, 300.0, 24.0),
                "Démarrer avec Windows",
                T_CORPS,
                th.texte,
            );
            u.interrupteur(id("b"), 700.0, 264.0, false);
            u.bouton(
                id("p"),
                rect(20.0, 310.0, 120.0, 34.0),
                "Copier",
                Some(Copier),
                Genre::Principal,
            );
            u.bouton(
                id("l"),
                rect(150.0, 310.0, 120.0, 34.0),
                "Enregistrer",
                Some(Enregistrer),
                Genre::Leve,
            );
            u.bouton(
                id("d"),
                rect(280.0, 310.0, 110.0, 34.0),
                "Annuler",
                None,
                Genre::Discret,
            );
            u.bouton(
                id("x"),
                rect(400.0, 310.0, 120.0, 34.0),
                "Supprimer",
                None,
                Genre::Danger,
            );
            u.bouton_icone(
                id("i"),
                rect(530.0, 310.0, 34.0, 34.0),
                Epingler,
                Genre::Leve,
            );
            u.bouton_icone(
                id("v"),
                rect(574.0, 310.0, 34.0, 34.0),
                Fermer,
                Genre::Voile,
            );
            u.segments(
                id("s"),
                rect(20.0, 362.0, 320.0, 34.0),
                &["Système", "Clair", "Sombre"],
                1,
            );
            u.curseur_valeur(id("c"), rect(360.0, 362.0, 200.0, 34.0), 0.6, None);
            let mut v = "BreezyShot {date} à {heure}".to_string();
            u.m.focus = Some(id("t"));
            u.champ(
                id("t"),
                rect(580.0, 362.0, 160.0, 34.0),
                &mut v,
                "Nom",
                false,
            );
            let mut x = 20.0;
            for t in ["Ctrl", "Maj", "1"] {
                x += u.touche_clavier(x, 425.0, t) + 5.0;
            }
            u.pastille_pro(x + 10.0, 425.0);
            u.panneau(
                rect(240.0, 415.0, 300.0, 100.0),
                18.0,
                breezyshot::composants::Fond::Plein,
            );
            u.texte(
                rect(260.0, 420.0, 260.0, 40.0),
                "Portez ce vieux whisky au juge",
                T_SOUS_TITRE,
                th.texte,
            );
            u.texte(
                rect(260.0, 450.0, 260.0, 30.0),
                "blond qui fume, 0123456789",
                T_CORPS,
                th.texte2,
            );
            u.coche_dessinee(
                pt(600.0, 450.0),
                14.0,
                1.0,
                th.succes,
                breezyshot::couleur::BLANC,
            );
            u.attente(pt(650.0, 450.0), 10.0, th.accent);
            derniere = Some(u.finir());
        }
        let p = derniere.unwrap();
        let lo = Logiciel::new();
        let img = lo.peindre(&p.toile.cmds, (l * k) as u32, (h * k) as u32, None);
        breezyshot::logiciel::png(
            &img,
            &format!(
                "/tmp/apercus/planche-{}.png",
                if sombre { "nuit" } else { "jour" }
            ),
        );
    }
}
#[cfg(windows)]
fn main() {}
