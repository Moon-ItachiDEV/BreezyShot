//! BreezyShot : capture d'écran native. Tout ce qui se voit et se décide ici ne dépend
//! d'aucun système ; `windows/` seul parle à Windows.

pub mod anim;
pub mod app;
pub mod chemin;
pub mod composants;
pub mod couleur;
pub mod defilement;
pub mod dessin;
pub mod editeur;
pub mod geo;
pub mod gif_ecrit;
pub mod icones;
pub mod journal;
#[cfg(not(windows))]
pub mod logiciel;
pub mod modele;
pub mod nv12;
pub mod pixels;
pub mod qr;
pub mod texte;
pub mod theme;
pub mod ui;
pub mod vues;
#[cfg(windows)]
pub mod windows;
