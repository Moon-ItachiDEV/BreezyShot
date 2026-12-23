//! Raccourcis clavier : lecture, écriture, règles. « Ctrl+Maj+1 » dans le fichier.

use crate::ui::{Mods, Touche};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Combi {
    pub mods: Mods,
    pub touche: Touche,
}

/// (écrit, montré, touche)
const NOMMEES: &[(&str, &str, Touche)] = &[
    ("ImprEcran", "Impr. écran", Touche::ImprEcran),
    ("Espace", "Espace", Touche::Espace),
    ("Entree", "Entrée", Touche::Entree),
    ("Tab", "Tab", Touche::Tab),
    ("Echap", "Échap", Touche::Echap),
    ("Suppr", "Suppr", Touche::Suppr),
    ("Inser", "Inser", Touche::Inser),
    ("Debut", "Début", Touche::Debut),
    ("Fin", "Fin", Touche::Fin),
    ("PagePrec", "Page préc.", Touche::PageHaut),
    ("PageSuiv", "Page suiv.", Touche::PageBas),
    ("Haut", "Haut", Touche::Haut),
    ("Bas", "Bas", Touche::Bas),
    ("Gauche", "Gauche", Touche::Gauche),
    ("Droite", "Droite", Touche::Droite),
];

/// Windows ou toute application s'en sert déjà.
const RESERVES: [&str; 11] = [
    "Ctrl+C",
    "Ctrl+V",
    "Ctrl+X",
    "Ctrl+Z",
    "Ctrl+A",
    "Ctrl+S",
    "Alt+F4",
    "Alt+Tab",
    "Alt+Espace",
    "Ctrl+Alt+Suppr",
    "Win+L",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refus {
    NonLue,
    /// Une lettre ou une flèche seule, ou avec Maj seulement.
    TropCourt,
    Reserve,
}

impl Refus {
    pub fn texte(self) -> &'static str {
        match self {
            Refus::NonLue => "Touche non prise en charge",
            Refus::TropCourt => "Ajoutez Ctrl ou Alt",
            Refus::Reserve => "Réservé par Windows",
        }
    }
}

fn simple(t: &str) -> String {
    let t: String = t
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '.')
        .flat_map(char::to_lowercase)
        .collect();
    if t.chars().count() <= 1 {
        return t;
    }
    t.chars()
        .map(|c| match c {
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'à' | 'â' => 'a',
            'î' | 'ï' => 'i',
            'ô' => 'o',
            'û' | 'ù' => 'u',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

fn lire_touche(t: &str) -> Option<Touche> {
    let mut c = t.chars();
    if let (Some(k), None) = (c.next(), c.next()) {
        return k
            .is_ascii_alphanumeric()
            .then(|| Touche::Car(k.to_ascii_uppercase()));
    }
    if let Some(n) = t.strip_prefix('f').and_then(|n| n.parse::<u8>().ok()) {
        return (1..=24).contains(&n).then_some(Touche::F(n));
    }
    NOMMEES
        .iter()
        .find(|(n, _, _)| n.to_ascii_lowercase() == t)
        .map(|x| x.2)
}

impl Combi {
    pub fn lire(texte: &str) -> Option<Combi> {
        let mut mods = Mods::default();
        let mut touche = None;
        for m in texte.split('+') {
            if touche.is_some() {
                return None;
            }
            let m = simple(m);
            match m.as_str() {
                "ctrl" => mods.ctrl = true,
                "maj" | "shift" => mods.maj = true,
                "alt" | "option" => mods.alt = true,
                "win" | "cmd" => mods.win = true,
                t => touche = Some(lire_touche(t)?),
            }
        }
        Some(Combi {
            mods,
            touche: touche?,
        })
    }

    fn morceaux(&self, montre: bool) -> Vec<String> {
        let m = self.mods;
        let mut v: Vec<String> = [
            (m.win, "Win"),
            (m.ctrl, "Ctrl"),
            (m.alt, "Alt"),
            (m.maj, "Maj"),
        ]
        .into_iter()
        .filter(|x| x.0)
        .map(|x| x.1.to_string())
        .collect();
        v.push(match self.touche {
            Touche::Car(c) => c.to_string(),
            Touche::F(n) => format!("F{n}"),
            t => NOMMEES
                .iter()
                .find(|x| x.2 == t)
                .map(|x| if montre { x.1 } else { x.0 })
                .unwrap_or("?")
                .to_string(),
        });
        v
    }

    /// Une touche en relief par morceau.
    pub fn touches(&self) -> Vec<String> {
        self.morceaux(true)
    }
    pub fn affiche(&self) -> String {
        self.touches().join(" + ")
    }
    pub fn ecrit(&self) -> String {
        self.morceaux(false).join("+")
    }

    pub fn verifie(&self) -> Result<Combi, Refus> {
        if let Touche::Autre(_) = self.touche {
            return Err(Refus::NonLue);
        }
        let m = self.mods;
        let seule = matches!(self.touche, Touche::ImprEcran | Touche::F(_));
        if !seule && !(m.ctrl || m.alt || m.win) {
            return Err(Refus::TropCourt);
        }
        if RESERVES.iter().any(|r| Combi::lire(r) == Some(*self)) {
            return Err(Refus::Reserve);
        }
        Ok(*self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_notation_aller_retour() {
        for (t, a) in [
            ("Ctrl+Maj+1", "Ctrl + Maj + 1"),
            ("ImprEcran", "Impr. écran"),
            ("Win+Maj+S", "Win + Maj + S"),
            ("Ctrl+Alt+PageSuiv", "Ctrl + Alt + Page suiv."),
            ("F12", "F12"),
        ] {
            let c = Combi::lire(t).unwrap();
            assert_eq!(c.affiche(), a);
            assert_eq!(c.ecrit(), t);
        }
        assert_eq!(Combi::lire("ctrl + maj + h"), Combi::lire("Maj+Ctrl+H"));
        assert_eq!(Combi::lire("Impr. écran"), Combi::lire("ImprEcran"));
        for t in [
            "",
            "+",
            "Ctrl",
            "Ctrl+",
            "Ctrl+Truc",
            "A+Ctrl",
            "F25",
            "Ctrl+é",
        ] {
            assert_eq!(Combi::lire(t), None, "{t}");
        }
    }

    #[test]
    fn les_regles() {
        let v = |t: &str| Combi::lire(t).unwrap().verifie();
        assert!(v("Ctrl+Maj+1").is_ok() && v("F9").is_ok() && v("ImprEcran").is_ok());
        assert_eq!(v("Maj+A"), Err(Refus::TropCourt));
        assert_eq!(v("Haut"), Err(Refus::TropCourt));
        assert_eq!(v("Ctrl+C"), Err(Refus::Reserve));
        assert_eq!(v("Alt+F4"), Err(Refus::Reserve));
    }
}
