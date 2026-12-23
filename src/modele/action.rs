//! Les actions que l'on peut demander, par la barre, le menu, un raccourci ou la ligne de commande.

use crate::icones::Icone;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Action {
    Zone,
    PleinEcran,
    Fenetre,
    DerniereZone,
    Pipette,
    Defilante,
    Texte,
    Video,
    Gif,
    Historique,
    Barre,
    Reglages,
    Quitter,
}

use Action::*;

impl Action {
    /// Celles qui ont un raccourci, dans l'ordre du menu et des Réglages.
    pub const AVEC_RACCOURCI: [Action; 10] = [
        Zone,
        PleinEcran,
        Fenetre,
        DerniereZone,
        Pipette,
        Defilante,
        Texte,
        Video,
        Gif,
        Historique,
    ];

    pub fn cle(self) -> &'static str {
        match self {
            Zone => "zone",
            PleinEcran => "plein_ecran",
            Fenetre => "fenetre",
            DerniereZone => "derniere_zone",
            Pipette => "pipette",
            Defilante => "defilante",
            Texte => "texte",
            Video => "video",
            Gif => "gif",
            Historique => "historique",
            Barre => "barre",
            Reglages => "reglages",
            Quitter => "quitter",
        }
    }

    pub fn de_cle(t: &str) -> Option<Action> {
        Self::AVEC_RACCOURCI
            .into_iter()
            .chain([Barre, Reglages, Quitter])
            .find(|a| a.cle() == t)
    }

    pub fn nom(self) -> &'static str {
        match self {
            Zone => "Zone",
            PleinEcran => "Plein écran",
            Fenetre => "Fenêtre",
            DerniereZone => "Refaire la dernière zone",
            Pipette => "Pipette de couleur",
            Defilante => "Capture défilante",
            Texte => "Copier le texte",
            Video => "Vidéo",
            Gif => "GIF",
            Historique => "Historique",
            Barre => "Barre de capture",
            Reglages => "Réglages",
            Quitter => "Quitter BreezyShot",
        }
    }

    /// Dans le menu de l'icône, où rien autour ne dit qu'il s'agit d'une capture.
    pub fn nom_menu(self) -> &'static str {
        match self {
            Zone => "Capturer une zone",
            PleinEcran => "Capturer l'écran",
            Fenetre => "Capturer une fenêtre",
            Video => "Enregistrer une vidéo",
            Gif => "Enregistrer un GIF",
            a => a.nom(),
        }
    }

    pub fn icone(self) -> Icone {
        match self {
            Zone => Icone::Zone,
            PleinEcran => Icone::Ecran,
            Fenetre => Icone::Fenetre,
            DerniereZone => Icone::DerniereZone,
            Pipette => Icone::Pipette,
            Defilante => Icone::Defilante,
            Texte => Icone::Texte,
            Video => Icone::Video,
            Gif => Icone::Gif,
            Historique => Icone::Historique,
            Barre => Icone::Barre,
            Reglages => Icone::Reglages,
            Quitter => Icone::Quitter,
        }
    }

    pub fn pro(self) -> bool {
        matches!(self, Defilante | Texte | Video | Gif | Historique)
    }

    /// Le retardateur n'attend que pour les captures d'image simples.
    pub fn retardable(self) -> bool {
        matches!(self, Zone | PleinEcran | Fenetre | DerniereZone)
    }

    /// Prend la main sur l'écran : une seule à la fois.
    pub fn capture(self) -> bool {
        !matches!(self, Historique | Barre | Reglages | Quitter)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_cles_se_relisent() {
        for a in Action::AVEC_RACCOURCI
            .into_iter()
            .chain([Barre, Reglages, Quitter])
        {
            assert_eq!(Action::de_cle(a.cle()), Some(a));
        }
        assert_eq!(Action::de_cle("autre"), None);
    }
}
