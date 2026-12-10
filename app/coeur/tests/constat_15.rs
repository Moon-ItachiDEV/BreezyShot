//! Constat 15 : fragilités du crochet `WH_KEYBOARD_LL` pour `Win + Maj + S`.
//!
//! Test d'intégration (API publique, aucune ligne à ajouter dans `src/`). Seul le volet
//! « des `s` répétés fuient si `Win`/`Maj` est relâchée avant `S` » est testable sans
//! clavier réel : le rappel du crochet (`systeme/raccourci_win/windows.rs`) lit les
//! modificateurs avec `GetAsyncKeyState` puis demande la décision au vrai
//! `FiltreWinMajS::traiter`, qu'on exerce ici avec la suite d'événements que Windows
//! livre pour : Win+Maj tenues, S enfoncée (déclenche), Win et Maj relâchées, S toujours
//! tenue (répétitions automatiques de `S`, sans modificateur), puis S relâchée.
//!
//! Attendu : tant que la même pression de `S` dure, ses répétitions restent avalées (aucun
//! `s` ne doit être tapé dans l'application au premier plan).
//!
//! Note : le filtre ne voit pas de drapeau « répétition » ; l'essai existant
//! `relachement_perdu_ne_bloque_pas_la_frappe_normale` (src/systeme/raccourci_win/mod.rs)
//! fixe volontairement `Passer` pour un appui de `S` sans modificateur après un
//! déclenchement (cas d'un relâchement perdu derrière l'écran verrouillé). Les deux cas
//! sont indiscernables pour ce filtre : c'est un compromis assumé, pas une étourderie.

use breezyshot::systeme::raccourci_win::{Decision, FiltreWinMajS, ModificateursWin, VK_S};

const AUCUN: ModificateursWin = ModificateursWin {
    win: false,
    maj: false,
    ctrl: false,
    alt: false,
};
const WIN_MAJ: ModificateursWin = ModificateursWin {
    win: true,
    maj: true,
    ctrl: false,
    alt: false,
};

#[test]
#[ignore = "constat de relecture : échoue tant que le défaut existe (workflow verif-constats)"]
fn constat_15_repetitions_de_s_apres_relachement_de_win() {
    let mut f = FiltreWinMajS::nouveau();
    // S enfoncée avec Win + Maj : le raccourci part, S est avalée.
    assert_eq!(f.traiter(true, VK_S, WIN_MAJ), Decision::Declencher);
    // Répétition automatique, Win + Maj encore tenues : avalée.
    assert_eq!(f.traiter(true, VK_S, WIN_MAJ), Decision::Avaler);
    // Win et Maj relâchées, S toujours enfoncée : Windows continue d'envoyer des
    // WM_KEYDOWN répétés de S, sans modificateur.
    let repetitions: Vec<Decision> = (0..3).map(|_| f.traiter(true, VK_S, AUCUN)).collect();
    let fuites = repetitions
        .iter()
        .filter(|d| **d == Decision::Passer)
        .count();
    assert_eq!(
        fuites, 0,
        "CONSTAT 15 CONFIRME (volet repetitions) : apres relachement de Win/Maj, {fuites} \
         repetition(s) de S sur 3 passent a l'application ({repetitions:?})"
    );
}
