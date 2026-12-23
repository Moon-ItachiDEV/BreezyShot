//! Pictogrammes sur une grille de 20, au trait, et le Moulinet.

use crate::chemin::Chemin;
use crate::couleur::{Couleur, Pinceau, BLANC};
use crate::dessin::{Forme, Toile, Trait};
use crate::geo::{pt, rect, Affine, Pt, Rect};
use crate::theme::AURORE;
use std::cell::RefCell;
use std::collections::HashMap;
use std::f32::consts::FRAC_PI_2;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icone {
    /// Place vide.
    Rien,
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
    FlecheDouble,
    Plein,
    Devant,
    Derriere,
    Ombre,
    LumiereRect,
    LumiereOvale,
}

enum E {
    /// Tracé au trait.
    T(&'static str),
    /// Tracé plein.
    P(&'static str),
    /// Trait en pointillé.
    D(&'static str, f32, f32),
    /// Rectangle arrondi au trait.
    R(f32, f32, f32, f32, f32),
    /// Cercle au trait, puis plein.
    C(f32, f32, f32),
    B(f32, f32, f32),
}
use E::*;

fn formes(i: Icone) -> Vec<E> {
    use Icone::*;
    match i {
        Icone::Rien => vec![],
        Zone => vec![
            T("M3 6.8V5A2 2 0 0 1 5 3h1.8M13.2 3H15a2 2 0 0 1 2 2v1.8M17 13.2V15a2 2 0 0 1-2 2h-1.8M6.8 17H5a2 2 0 0 1-2-2v-1.8"),
            T("M10 7.4v5.2M7.4 10h5.2"),
        ],
        Ecran => vec![R(2.4, 3.4, 15.2, 10.4, 2.0), T("M7 16.8h6M10 13.8v3")],
        Fenetre => vec![R(2.4, 3.6, 15.2, 12.8, 2.2), T("M2.4 7.4h15.2"), B(4.9, 5.5, 0.62), B(6.9, 5.5, 0.62)],
        DerniereZone => vec![
            D("M7 3H5a2 2 0 0 0-2 2v6a2 2 0 0 0 2 2h1M10 3h2a2 2 0 0 1 2 2v1", 2.0, 1.9),
            T("M17 10.4v2.1a3 3 0 0 1-3 3H8.6M10.9 13.1 8.5 15.5l2.4 2.4"),
        ],
        Retardateur => vec![C(10.0, 11.2, 6.3), T("M10 11.2V7.9M8 2.4h4M15.2 5.4l1.1-1.1")],
        Pipette => vec![
            T("M11.2 6.1 4.6 12.7c-.5.5-.8 1.1-.9 1.8l-.3 1.9 1.9-.3c.7-.1 1.3-.4 1.8-.9l6.6-6.6"),
            T("M9.8 4.9l5.3 5.3M12.3 7.4l2.1-2.1a1.7 1.7 0 0 1 2.4-2.4 1.7 1.7 0 0 1 .2 2.6L15 7.7"),
        ],
        Defilante => vec![
            T("M4 8.6V5a2 2 0 0 1 2-2h8a2 2 0 0 1 2 2v3.6"),
            D("M4 11.4V15a2 2 0 0 0 2 2h8a2 2 0 0 0 2-2v-3.6", 1.9, 1.9),
            T("M10 6.2v7.2M7.5 11l2.5 2.5 2.5-2.5"),
        ],
        Video => vec![R(2.2, 5.0, 10.8, 10.0, 2.4), T("M13 9.1l3.6-2.2a.8.8 0 0 1 1.2.7v4.8a.8.8 0 0 1-1.2.7L13 10.9")],
        Gif => vec![
            R(2.2, 4.4, 15.6, 11.2, 2.6),
            T("M8.1 8.3a1.7 1.7 0 1 0 .1 3.3v-1.5H7.1M10.7 8.2v3.5M13 11.7V8.2h2.1M13 10h1.7"),
        ],
        Texte => vec![
            T("M3 6.6V5a2 2 0 0 1 2-2h1.6M13.4 3H15a2 2 0 0 1 2 2v1.6M17 13.4V15a2 2 0 0 1-2 2h-1.6M6.6 17H5a2 2 0 0 1-2-2v-1.6"),
            T("M7 8V7h6v1M10 7v6.2M8.8 13.2h2.4"),
        ],
        Historique => vec![T("M3.3 10.2a6.8 6.8 0 1 0 1.9-4.9L3.3 7.1"), T("M3.2 3.4v3.8H7M10 6.5v3.8l2.6 1.6")],
        Reglages => vec![T("M3 6.5h5.5M13.5 6.5H17M3 13.5h2.5M10.5 13.5H17"), C(11.0, 6.5, 2.2), C(8.0, 13.5, 2.2)],
        Quitter => vec![T("M10 2.9v6.4M6.2 5.3a6.2 6.2 0 1 0 7.6 0")],
        Copier => vec![R(6.8, 6.8, 10.2, 10.2, 2.3), T("M4.6 13.2H4.4A1.9 1.9 0 0 1 3 11.3V5a2 2 0 0 1 2-2h6.3a1.9 1.9 0 0 1 1.9 1.4v.2")],
        Enregistrer => vec![T("M10 3v9.2M6.3 8.7 10 12.4l3.7-3.7M3.2 13v2a2 2 0 0 0 2 2h9.6a2 2 0 0 0 2-2v-2")],
        Annoter | Stylo => vec![T("M12.7 4.2 4.6 12.3c-.4.4-.6.8-.7 1.3l-.6 3.1 3.1-.6c.5-.1.9-.3 1.3-.7l8.1-8.1M12.7 4.2l1-1a2.19 2.19 0 0 1 3.1 3.1l-1 1M12.7 4.2l3.1 3.1")],
        Supprimer => vec![T("M3.6 5.6h12.8M8 5.4V4.3A1.3 1.3 0 0 1 9.3 3h1.4A1.3 1.3 0 0 1 12 4.3v1.1M5.3 5.6l.7 9.6A2 2 0 0 0 8 17h4a2 2 0 0 0 2-1.8l.7-9.6M8.5 8.9v4.6M11.5 8.9v4.6")],
        Fermer => vec![T("M5.2 5.2l9.6 9.6M14.8 5.2l-9.6 9.6")],
        Epingler => vec![T("M7.2 3h5.6M8 3l-.4 5.3c0 .5-.3.9-.7 1.2L5.4 10.7a1 1 0 0 0-.4.8v.7c0 .3.2.5.5.5h9c.3 0 .5-.2.5-.5v-.7a1 1 0 0 0-.4-.8l-1.5-1.2c-.4-.3-.7-.7-.7-1.2L12 3M10 12.7V17.2")],
        Glisser => vec![T("M11.3 3H5.2A2.2 2.2 0 0 0 3 5.2v9.6A2.2 2.2 0 0 0 5.2 17h9.6a2.2 2.2 0 0 0 2.2-2.2V8.7"), T("M9 11l7.6-7.6M12.6 3H17v4.4")],
        Points => vec![B(4.6, 10.0, 1.35), B(10.0, 10.0, 1.35), B(15.4, 10.0, 1.35)],
        ChevronBas => vec![T("M5.4 7.9 10 12.5l4.6-4.6")],
        ChevronDroit => vec![T("M7.9 5.4 12.5 10l-4.6 4.6")],
        Coche => vec![T("M4.2 10.6l3.9 3.9 7.7-8.6")],
        Annuler => vec![T("M7 4 3.3 7.7 7 11.4M3.6 7.7h8a4.7 4.7 0 0 1 0 9.3H8.3")],
        Retablir => vec![T("M13 4l3.7 3.7L13 11.4M16.4 7.7h-8a4.7 4.7 0 0 0 0 9.3h3.3")],
        Fleche => vec![T("M4.2 15.8 15.6 4.4M8.6 4.2h7.2v7.2")],
        Formes => vec![R(2.8, 7.4, 9.8, 9.8, 2.2), T("M7.6 5.1a5 5 0 1 1 7.3 7.1")],
        Lettre => vec![T("M4.3 6.3V5.5a1.3 1.3 0 0 1 1.3-1.3h8.8a1.3 1.3 0 0 1 1.3 1.3v.8M10 4.2v11.6M7.7 15.8h4.6")],
        Numero => vec![C(10.0, 10.0, 7.0), T("M8.6 8.2 10.4 7v6.2")],
        Surligneur => vec![T("M7.3 11.2 13.6 3.7a1.5 1.5 0 0 1 2.2-.1l1.2 1.1a1.5 1.5 0 0 1 0 2.2l-7.1 6.6M7.3 11.2l2.6 2.3M7.3 11.2l-.9 1.2a1 1 0 0 0 0 1.2l.1.1-1.4 1.6h2.8l.6-.6c.4.3.9.3 1.2-.1l.2-1.1"), T("M3.2 17.3h13.6")],
        Flou | Goutte => vec![T("M10 2.9c2.5 2.9 5 5.7 5 8.9a5 5 0 0 1-10 0c0-3.2 2.5-6 5-8.9zM7.7 12.3A2.4 2.4 0 0 0 10 14.5")],
        Projecteur => vec![C(10.0, 10.0, 3.3), T("M10 2.6v1.6M10 15.8v1.6M2.6 10h1.6M15.8 10h1.6M4.8 4.8l1.1 1.1M14.1 14.1l1.1 1.1M4.8 15.2l1.1-1.1M14.1 5.9l1.1-1.1")],
        Gomme => vec![T("M8.3 16.7 3.6 12a1.9 1.9 0 0 1 0-2.7l5.7-5.7a1.9 1.9 0 0 1 2.7 0l4.4 4.4a1.9 1.9 0 0 1 0 2.7l-6 6M6.4 6.5l7.1 7.1M8.3 16.7H17")],
        Fond => vec![R(2.4, 3.4, 15.2, 13.2, 2.6), R(5.8, 6.6, 8.4, 6.8, 1.4)],
        Rectangle => vec![R(3.0, 4.6, 14.0, 10.8, 2.0)],
        Ellipse => vec![T("M17.4 10a7.4 5.7 0 1 1-14.8 0 7.4 5.7 0 0 1 14.8 0z")],
        Ligne => vec![T("M4 16 16 4")],
        Mosaique => vec![P("M3 3h4.7v4.7H3zM12.3 3H17v4.7h-4.7zM7.7 7.7h4.6v4.6H7.7zM3 12.3h4.7V17H3zM12.3 12.3H17V17h-4.7z")],
        Bande => vec![P("M3.5 6.8h13a1.2 1.2 0 0 1 1.2 1.2v4a1.2 1.2 0 0 1-1.2 1.2h-13A1.2 1.2 0 0 1 2.3 12V8a1.2 1.2 0 0 1 1.2-1.2z")],
        Lecture => vec![P("M6.6 4.3a1 1 0 0 1 1.5-.9l8 5.7a1.1 1.1 0 0 1 0 1.8l-8 5.7a1 1 0 0 1-1.5-.9z")],
        Pause => vec![P("M5.6 4.4A1 1 0 0 1 6.6 3.4h1.2a1 1 0 0 1 1 1v11.2a1 1 0 0 1-1 1H6.6a1 1 0 0 1-1-1zM11.2 4.4a1 1 0 0 1 1-1h1.2a1 1 0 0 1 1 1v11.2a1 1 0 0 1-1 1h-1.2a1 1 0 0 1-1-1z")],
        Arret => vec![P("M4.6 6.4a1.8 1.8 0 0 1 1.8-1.8h7.2a1.8 1.8 0 0 1 1.8 1.8v7.2a1.8 1.8 0 0 1-1.8 1.8H6.4a1.8 1.8 0 0 1-1.8-1.8z")],
        Micro => vec![R(7.3, 2.6, 5.4, 9.0, 2.7), T("M4.6 9.4a5.4 5.4 0 0 0 10.8 0M10 14.8v2.6M7.6 17.4h4.8")],
        MicroCoupe => vec![T("M12.7 8.8V5.3a2.7 2.7 0 0 0-5.2-1M7.3 7.3v1.6a2.7 2.7 0 0 0 4 2.4M4.6 9.4a5.4 5.4 0 0 0 8.2 4.6M15.4 9.4c0 .8-.2 1.6-.5 2.3M10 14.8v2.6M7.6 17.4h4.8M3 3l14 14")],
        Son => vec![T("M3 8v4h2.6L9.4 15.3V4.7L5.6 8zM12.4 7.5a3.6 3.6 0 0 1 0 5M14.7 5.2a6.8 6.8 0 0 1 0 9.6")],
        Clic => vec![T("M8.3 8.3l8.3 3-3.7 1.6-1.6 3.7zM7.7 2.8v1.9M2.8 7.7h1.9M4.2 4.2l1.3 1.3M11.2 4.2 9.9 5.5M4.2 11.2l1.3-1.3")],
        Dossier => vec![T("M2.6 6.3V5.2a1.8 1.8 0 0 1 1.8-1.8h2.9c.5 0 1 .2 1.3.6l1 1.2h6a1.8 1.8 0 0 1 1.8 1.8v7.6a1.8 1.8 0 0 1-1.8 1.8H4.4a1.8 1.8 0 0 1-1.8-1.8z")],
        Clavier => vec![R(2.2, 5.0, 15.6, 10.0, 2.2), T("M5.5 8.2h.01M8.5 8.2h.01M11.5 8.2h.01M14.5 8.2h.01M7 11.8h6")],
        Soleil => vec![C(10.0, 10.0, 3.4), T("M10 2.5v1.7M10 15.8v1.7M2.5 10h1.7M15.8 10h1.7M4.7 4.7l1.2 1.2M14.1 14.1l1.2 1.2M4.7 15.3l1.2-1.2M14.1 5.9l1.2-1.2")],
        Lune => vec![T("M16.8 11.6A7 7 0 0 1 8.4 3.2a7 7 0 1 0 8.4 8.4z")],
        Systeme => vec![C(10.0, 10.0, 7.0), P("M10 3a7 7 0 0 1 0 14z")],
        Cle => vec![C(6.8, 13.2, 3.6), T("M9.4 10.6 16.6 3.4M13.6 6.4l2.4 2.4M11.6 8.4l1.6 1.6")],
        Info => vec![C(10.0, 10.0, 7.2), T("M10 9.3v4.2"), B(10.0, 6.6, 0.95)],
        Alerte => vec![T("M8.5 3.8 2.7 14.1A1.7 1.7 0 0 0 4.2 16.6h11.6a1.7 1.7 0 0 0 1.5-2.5L11.5 3.8a1.7 1.7 0 0 0-3 0zM10 7.7v3.7"), B(10.0, 13.9, 0.9)],
        Appareil => vec![T("M7.2 4.2 6.3 5.8H4.4a2 2 0 0 0-2 2v6.6a2 2 0 0 0 2 2h11.2a2 2 0 0 0 2-2V7.8a2 2 0 0 0-2-2h-1.9l-.9-1.6a1.2 1.2 0 0 0-1-.6H8.2a1.2 1.2 0 0 0-1 .6z"), C(10.0, 10.9, 2.9)],
        Apres => vec![T("M3 10a7 7 0 1 0 7-7"), T("M6.9 10.2l2.2 2.2 4-4.4"), D("M3.3 7.9A7 7 0 0 1 8 3.3", 1.6, 1.9)],
        Reduire => vec![T("M5 10h10")],
        Agrandir => vec![R(5.0, 5.0, 10.0, 10.0, 1.6)],
        Restaurer => vec![R(4.6, 7.0, 8.4, 8.4, 1.5), T("M7.6 4.8h5.8a2 2 0 0 1 2 2v5.6")],
        Lien => vec![T("M8.5 11.5a3.2 3.2 0 0 0 4.5 0l2.7-2.7a3.2 3.2 0 0 0-4.5-4.5l-.9.9M11.5 8.5a3.2 3.2 0 0 0-4.5 0l-2.7 2.7a3.2 3.2 0 0 0 4.5 4.5l.9-.9")],
        Wifi => vec![T("M2.7 8.1a10.6 10.6 0 0 1 14.6 0M5.3 11a6.9 6.9 0 0 1 9.4 0M7.8 13.7a3.2 3.2 0 0 1 4.4 0"), B(10.0, 16.0, 1.0)],
        Film => vec![R(2.6, 3.6, 14.8, 12.8, 2.4), T("M6.6 3.6v12.8M13.4 3.6v12.8M2.6 10h14.8M2.6 6.8h4M2.6 13.2h4M13.4 6.8h4M13.4 13.2h4")],
        Editer => vec![T("M10 16.6h7M12.5 4l3.5 3.5L7.5 16l-4 .5.5-4z")],
        Actualiser => vec![T("M16.7 9.8a6.7 6.7 0 1 1-1.9-4.5l1.9 1.8M16.8 3.4v3.8H13")],
        Barre => vec![R(2.0, 6.4, 16.0, 7.2, 3.2), B(6.0, 10.0, 0.95), B(10.0, 10.0, 0.95), B(14.0, 10.0, 0.95)],
        Image => vec![R(2.6, 3.6, 14.8, 12.8, 2.4), T("M2.9 13.5l3.6-3.4a1.5 1.5 0 0 1 2 0l5.6 5.7M11.3 12.7l1.5-1.4a1.5 1.5 0 0 1 2 0l2.4 2.3"), C(13.0, 7.4, 1.2)],
        FlecheDouble => vec![T("M4.6 15.4 15.4 4.6M9.4 4.2h6.4v6.4M10.6 15.8H4.2V9.4")],
        Plein => vec![P("M5.2 4.4h9.6A2.2 2.2 0 0 1 17 6.6v6.8a2.2 2.2 0 0 1-2.2 2.2H5.2A2.2 2.2 0 0 1 3 13.4V6.6a2.2 2.2 0 0 1 2.2-2.2z")],
        Devant => vec![D("M12.4 7V5a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2v5.4a2 2 0 0 0 2 2h2", 1.7, 1.7), P("M9.6 7.6h5.4a2 2 0 0 1 2 2V15a2 2 0 0 1-2 2H9.6a2 2 0 0 1-2-2V9.6a2 2 0 0 1 2-2z")],
        Derriere => vec![P("M5 3h5.4a2 2 0 0 1 2 2v2.6H9.6a2 2 0 0 0-2 2v2.8H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z"), R(7.6, 7.6, 9.4, 9.4, 2.0)],
        Ombre => vec![R(2.8, 2.8, 10.8, 10.8, 2.2), T("M16.8 7v7a2.8 2.8 0 0 1-2.8 2.8H7")],
        LumiereRect => vec![D("M4.4 3h11.2A1.9 1.9 0 0 1 17.5 5v10a1.9 1.9 0 0 1-1.9 1.9H4.4A1.9 1.9 0 0 1 2.5 15V5a1.9 1.9 0 0 1 1.9-2z", 1.6, 1.8), P("M7.2 6.7h5.6a1.2 1.2 0 0 1 1.2 1.2v4.2a1.2 1.2 0 0 1-1.2 1.2H7.2A1.2 1.2 0 0 1 6 12.1V7.9a1.2 1.2 0 0 1 1.2-1.2z")],
        LumiereOvale => vec![D("M4.4 3h11.2A1.9 1.9 0 0 1 17.5 5v10a1.9 1.9 0 0 1-1.9 1.9H4.4A1.9 1.9 0 0 1 2.5 15V5a1.9 1.9 0 0 1 1.9-2z", 1.6, 1.8), P("M14.6 10c0 1.9-2.1 3.5-4.6 3.5S5.4 11.9 5.4 10 7.5 6.5 10 6.5s4.6 1.6 4.6 3.5z")],
        Plus => vec![T("M10 4v12M4 10h12")],
        Main => vec![T("M7 10.5V4.8a1.2 1.2 0 0 1 2.4 0v4.4M9.4 9V3.7a1.2 1.2 0 0 1 2.4 0V9M11.8 9.2V4.8a1.2 1.2 0 0 1 2.4 0v5.7M14.2 7.6a1.2 1.2 0 0 1 2.4 0v4.2a5.4 5.4 0 0 1-5.4 5.4h-.7c-1.5 0-2.9-.7-3.8-1.9L4 11.6a1.2 1.2 0 0 1 1.9-1.5L7 11.3")],
    }
}

type Trace = (Arc<Chemin>, Option<(f32, f32)>, bool);

thread_local! {
    static GARDE: RefCell<HashMap<Icone, Arc<Vec<Trace>>>> = RefCell::default();
}

pub fn traces(i: Icone) -> Arc<Vec<Trace>> {
    GARDE.with(|g| {
        g.borrow_mut()
            .entry(i)
            .or_insert_with(|| {
                Arc::new(
                    formes(i)
                        .into_iter()
                        .map(|f| match f {
                            T(d) => (Arc::new(Chemin::svg(d)), None, false),
                            P(d) => (Arc::new(Chemin::svg(d)), None, true),
                            D(d, a, b) => (Arc::new(Chemin::svg(d)), Some((a, b)), false),
                            R(x, y, l, h, r) => (
                                Arc::new(Chemin::arrondi(rect(x, y, l, h), [r; 4])),
                                None,
                                false,
                            ),
                            C(x, y, r) => (Arc::new(Chemin::cercle(pt(x, y), r)), None, false),
                            B(x, y, r) => (Arc::new(Chemin::cercle(pt(x, y), r)), None, true),
                        })
                        .collect(),
                )
            })
            .clone()
    })
}

impl Toile {
    /// Pictogramme centré sur `c`, `taille` unités de côté, trait d'épaisseur constante.
    pub fn icone(&mut self, i: Icone, c: Pt, taille: f32, couleur: Couleur) {
        self.icone_ep(i, c, taille, 1.5, couleur);
    }
    pub fn icone_ep(&mut self, i: Icone, c: Pt, taille: f32, ep: f32, couleur: Couleur) {
        let k = taille / 20.0;
        self.pousse(
            Affine::echelle(k).puis(Affine::deplace(c.x - taille / 2.0, c.y - taille / 2.0)),
        );
        for (ch, tirets, plein) in traces(i).iter() {
            if *plein {
                self.remplir(ch.clone(), couleur);
            } else {
                let mut t = Trait::de(ep / k.max(0.01) * (k.sqrt()).min(1.4));
                if let Some((a, b)) = tirets {
                    t.tirets = vec![*a, *b];
                }
                self.tracer(ch.clone(), t, couleur);
            }
        }
        self.retire();
    }

    /// Le Moulinet Aurore : l'icône de l'app, ses pales tournées de `angle` radians.
    pub fn moulinet(&mut self, c: Pt, taille: f32, angle: f32) {
        let k = taille / 256.0;
        self.pousse(
            Affine::echelle(k).puis(Affine::deplace(c.x - taille / 2.0, c.y - taille / 2.0)),
        );
        let r = rect(8.0, 8.0, 240.0, 240.0);
        self.arrondi(
            r,
            58.0,
            Pinceau::Lineaire {
                de: pt(20.0, 10.0),
                a: pt(236.0, 246.0),
                arrets: AURORE.to_vec(),
            },
        );
        self.arrondi(
            r,
            58.0,
            Pinceau::Radial {
                c: pt(68.0, 37.0),
                r: 216.0,
                arrets: vec![
                    (0.0, BLANC.alpha(0.38)),
                    (0.6, BLANC.alpha(0.0)),
                    (1.0, BLANC.alpha(0.0)),
                ],
            },
        );
        self.pousse(Affine::autour(pt(128.0, 128.0), 0.8, angle));
        self.pales(BLANC, true);
        self.retire();
        self.retire();
    }

    /// Les quatre pales seules, repère 256 × 256.
    pub fn pales(&mut self, couleur: Couleur, degrade: bool) {
        thread_local! {
            static PALE: Arc<Chemin> = Arc::new(pale());
        }
        let p = PALE.with(|p| p.clone());
        for (i, o) in [1.0, 0.86, 0.72, 0.58].into_iter().enumerate() {
            self.pousse(Affine::autour(pt(128.0, 128.0), 1.0, i as f32 * FRAC_PI_2));
            self.remplir(
                Forme::Chemin(p.clone()),
                couleur.alpha(if degrade { o } else { 1.0 }),
            );
            self.retire();
        }
    }
}

/// Une pale du Moulinet, déjà séparée de ses voisines.
fn pale() -> Chemin {
    // La pale d'origine moins l'écart de 9 unités avec ses voisines : même dessin que le logo,
    // sans masque à calculer.
    Chemin::svg("M102.3 93.5C104.1 66.6 98.2 54.9 87.1 41.5A95.5 95.5 0 0 1 208.7 79.6C191.9 95.3 173.5 95.3 158 93.5Z")
}

/// Le dessin de l'icône pour un carré donné (barres de titre, menus).
pub fn logo(t: &mut Toile, r: Rect, angle: f32) {
    t.moulinet(r.centre(), r.l, angle);
}
