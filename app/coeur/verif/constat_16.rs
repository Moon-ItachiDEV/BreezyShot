//! Constat 16 : capture défilante en `Moyen::Automation` sans garde de fenêtre.
//!
//! Inclus à la fin de `src/systeme/defiler/mod.rs` :
//! `#[cfg(test)] #[path = "../../../verif/constat_16.rs"] mod verif_constat_16;`
//!
//! On exerce la vraie garde pure `garde` (celle que `Defileur::descendre` consulte à chaque
//! pas) avec un `Constat` qui décrit l'obstacle : une autre fenêtre (racine 3) est passée
//! devant le centre de la zone, sous le pointeur et au premier plan (notification posée sur
//! la zone, ou `Alt+Tab` vers une autre application), la cible étant la racine 7.
//! Attendu : le pas est retenu (`Saute`), comme pour `Moyen::Message` dans la même
//! situation ; sinon le défilement continue et l'assemblage incruste l'obstacle.
//!
//! Limite : sous Windows, `constat()` ne lit même rien pour `Moyen::Automation`
//! (`Moyen::Automation => {}`) et `verifier()` rend `Ok(())` d'office ; ces deux méthodes
//! demandent une vraie fenêtre UI Automation et ne sont pas exercées ici.

use super::*;

fn zone() -> Rect {
    Rect {
        x: 100,
        y: 100,
        largeur: 200,
        hauteur: 150,
    }
}

/// Une autre application (racine 3) devant la zone de la cible (racine 7).
fn obstacle_devant() -> Constat {
    Constat {
        touches_tenues: false,
        racine_sous_centre: Some(3),
        pointeur: Some((150, 120)),
        racine_sous_pointeur: Some(3),
        premier_plan: Some(3),
        survol_actif: true,
        focus_dans_cible: false,
        fil_occupe: false,
    }
}

#[test]
#[ignore = "constat de relecture : échoue tant que le défaut existe (workflow verif-constats)"]
fn constat_16_automation_retenue_si_une_fenetre_couvre_la_zone() {
    let c = obstacle_devant();
    // Témoin : le moyen « message » retient bien ce pas.
    assert_eq!(garde(Moyen::Message, zone(), 7, &c), Envoi::Saute);
    let envoi = garde(Moyen::Automation, zone(), 7, &c);
    assert_eq!(
        envoi,
        Envoi::Saute,
        "CONSTAT 16 CONFIRME (garde) : avec une autre fenetre devant le centre de la zone et au \
         premier plan, garde(Automation) rend {envoi:?} ; le defilement continue sous l'obstacle"
    );
}
