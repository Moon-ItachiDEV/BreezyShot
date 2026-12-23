//! Le vocabulaire commun : écrans, fenêtres, messages des vues, événements et effets.

use crate::dessin::{Cmd, Img};
use crate::geo::{pt, rect, Pt, Rect, RectPx};
use crate::modele::action::Action;
use crate::modele::formats;
use crate::modele::raccourci::Combi;
use crate::modele::reglages::{Allure, Coin, FormatImage};
use crate::pixels::Image;
use crate::ui::Frappe;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ecran {
    pub num: u8,
    /// Tout l'écran, puis sans la barre des tâches ; pixels réels du bureau.
    pub r: RectPx,
    pub travail: RectPx,
    pub k: f32,
}

impl Ecran {
    /// Rectangle logique, relatif à l'écran, vers les pixels du bureau.
    pub fn px(&self, r: Rect) -> RectPx {
        RectPx::de_rect(&r.echelle(self.k)).decale(self.r.x, self.r.y)
    }
    pub fn logique(&self) -> (f32, f32) {
        (self.r.l as f32 / self.k, self.r.h as f32 / self.k)
    }
    pub fn travail_logique(&self) -> Rect {
        let t = self.travail.decale(-self.r.x, -self.r.y).en_rect();
        t.echelle(1.0 / self.k)
    }
    pub fn vers_logique(&self, x: i32, y: i32) -> Pt {
        pt(
            (x - self.r.x) as f32 / self.k,
            (y - self.r.y) as f32 / self.k,
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Fen {
    Voile(u8),
    Barre,
    Menu,
    Vignettes,
    Bandeau,
    Decompte,
    Editeur,
    Historique,
    Reglages,
    Installateur,
    Epingle(u32),
    /// Contour d'une zone filmée ou défilée.
    Contour,
    Film,
    Defilante,
    Mot,
    /// Le logo qui rejoint la zone de notification après l'installation.
    Envol,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Genre {
    /// Couvre un écran, prend la souris et le clavier.
    Voile,
    /// Au-dessus de tout, sans prendre le clavier.
    Flottant,
    /// Au-dessus de tout, prend le clavier ; se ferme quand elle le perd.
    Popup,
    /// Fenêtre ordinaire, dans la barre des tâches.
    Cadre,
    /// Capture épinglée.
    Epingle,
    /// Au-dessus de tout, traversée par la souris partout (cadre d'un enregistrement).
    Fantome,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pose {
    pub r: RectPx,
    pub k: f32,
    pub genre: Genre,
    pub titre: &'static str,
    /// Taille logique minimale d'une fenêtre redimensionnable.
    pub min: Option<(f32, f32)>,
}

/// Fenêtre d'une autre application, de la plus haute à la plus basse.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cible {
    pub hwnd: isize,
    /// Relatif à l'écran, en pixels réels.
    pub r: RectPx,
    pub rayon: f32,
}

/// Ce que les vues demandent.
#[derive(Clone, Debug)]
pub enum Msg {
    /// La sortie de cette fenêtre est jouée : elle peut disparaître.
    Finie,
    Lance(Action),
    OuvreLicence,
    Retard(u32),
    /// Sélection terminée sur cet écran, en pixels réels de l'écran.
    Zone(RectPx),
    Cible(Cible),
    Couleur(String, crate::couleur::Couleur),
    Annule,
    VolFini,
    // Vignettes et historique
    Carte(u32, Geste),
    CarteFinie(u32),
    // Fenêtres ordinaires
    Ferme,
    Reduit,
    Agrandit,
    // Bandeau
    ChoisitDossier,
    Suite(Suivant),
    // Décompte, film, défilante
    Termine,
    Pause,
    Micro,
    // Éditeur
    Editeur(Sortie),
    // Historique
    Garde(String, Geste),
    /// La carte de cette capture se voit : il lui faut son aperçu.
    Apercu(String),
    ToutEffacer,
    // Réglages
    Regle(Reglage),
    // Installateur
    Installe,
    Essaye,
    // Épingles
    Epingle(Geste),
    /// La capture épinglée suit le pointeur ; vrai quand il vient de la prendre.
    Bouge(bool),
    /// Sa taille ou sa place a changé : la fenêtre doit suivre.
    Taille,
}

/// Ce que propose le bouton d'un bandeau.
#[derive(Clone, Debug, PartialEq)]
pub enum Suivant {
    Lien(String),
    Reessayer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Geste {
    Copier,
    Enregistrer,
    Annoter,
    Epingler,
    Supprimer,
    Annuler,
    Fermer,
    Glisser,
    Lire,
    Montrer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sortie {
    Copier { ferme: bool },
    Enregistrer,
    EnregistrerSous,
    Breezy,
    Epingler,
    Glisser,
    Texte,
    CopierTexte,
    Fermer,
}

#[derive(Clone, Debug)]
pub enum Reglage {
    Retard(u32),
    Pointeur(bool),
    Son(bool),
    Icones(bool),
    Copier(bool),
    Enregistrer(bool),
    Nom(String),
    Dossier,
    Format(FormatImage),
    Editeur(bool),
    Vignette(bool),
    Duree(u32),
    Coin(Coin),
    Film60(bool),
    FilmSon(bool),
    FilmClics(bool),
    FilmDossier,
    FilmDossierDefaut,
    Gardes(u32),
    Vider,
    ImprEcran(Option<Action>),
    WinMajS(Option<Action>),
    /// La saisie commence (les raccourcis se taisent) ou finit.
    Saisie(bool),
    Raccourci(Action, Option<Combi>),
    Retablir(Action),
    Allure(Allure),
    Demarrage(bool),
    Activer(String),
    Retirer,
    Mouvement(bool),
}

/// Écran figé : l'image à montrer tout de suite, et ses pixels dès qu'ils sont lus.
#[derive(Clone)]
pub struct Gele {
    pub ecran: Ecran,
    pub img: Img,
    pub pixels: Option<Image>,
    pub cibles: Vec<Cible>,
}

/// Une image et son PNG, fait une seule fois, par le premier fil qui en a besoin.
/// Une fois le PNG prêt, les pixels peuvent partir : ils se relisent.
#[derive(Clone)]
pub struct Source {
    pub l: u32,
    pub h: u32,
    image: Option<Image>,
    png: Arc<OnceLock<Vec<u8>>>,
}

impl Source {
    pub fn de(image: Image) -> Source {
        Source {
            l: image.l,
            h: image.h,
            image: Some(image),
            png: Arc::default(),
        }
    }
    /// D'un PNG déjà écrit : les pixels ne se lisent que si quelqu'un les demande.
    pub fn de_png(o: Vec<u8>) -> Option<Source> {
        let (l, h) = formats::taille_png(&o)?;
        Some(Source {
            l,
            h,
            image: None,
            png: Arc::new(OnceLock::from(o)),
        })
    }
    pub fn png(&self) -> &[u8] {
        self.png.get_or_init(|| {
            self.image
                .as_ref()
                .map(|i| formats::png(i, true))
                .unwrap_or_default()
        })
    }
    pub fn pixels(&self) -> Option<Image> {
        self.image
            .clone()
            .or_else(|| formats::lire_png(self.png()).map(|p| p.partage()))
    }
    /// Les pixels, s'ils sont encore là.
    pub fn prets(&self) -> Option<&Image> {
        self.image.as_ref()
    }
    pub fn allege(&mut self) {
        if self.png.get().is_some_and(|p| !p.is_empty()) {
            self.image = None;
        }
    }
}

#[derive(Clone)]
pub enum Contenu {
    Image(Source),
    Texte(String),
    /// Un mot de passe : ni dans l'historique du presse-papiers, ni dans le nuage.
    Secret(String),
    Fichiers(Vec<PathBuf>),
}

/// Où va l'image rendue par l'éditeur.
#[derive(Clone, Debug, PartialEq)]
pub enum Export {
    Copier {
        ferme: bool,
    },
    Enregistrer,
    /// Chemin choisi dans « Enregistrer sous… ».
    Sous(PathBuf),
    Epingler,
    Glisser,
    /// Pour y lire du texte.
    Lire(u32),
}

/// Ce qu'une réponse du système concerne.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pour {
    /// Rien à en dire.
    Rien,
    Carte(u32),
    Couleur(crate::couleur::Couleur),
    Texte(&'static str),
    Editeur {
        ferme: bool,
    },
    EditeurTexte,
    /// Une capture de l'historique, par son numéro d'attente.
    Garde(u32),
    Epingle(u32),
}

/// Une ligne lue dans l'image, en pixels de l'image.
#[derive(Clone, Debug, PartialEq)]
pub struct Mot {
    pub texte: String,
    pub r: RectPx,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LigneLue {
    pub mots: Vec<Mot>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Systeme {
    pub sombre: bool,
    pub contraste: bool,
    pub anime: bool,
    pub transparence: bool,
}

/// Ce qui arrive à l'app.
pub enum Ev {
    Action(Action),
    Ouvre(PathBuf),
    /// Clic sur l'icône de la zone de notification, et où.
    Icone {
        x: i32,
        y: i32,
    },
    /// L'app est lancée alors qu'elle tourne déjà.
    Relance,
    Ecrans(Vec<Ecran>),
    /// La session Windows se verrouille.
    Verrouillee,
    Systeme(Systeme),
    Gele(u32, Gele),
    Pixels(u32, u8, Image),
    GelRate(u32),
    FocusPerdu(Fen),
    /// L'utilisateur ferme la fenêtre par le système (Alt+F4, barre des tâches).
    FermeDemande(Fen),
    /// La fenêtre a changé de place, de taille ou d'écran.
    Deplacee(Fen, RectPx, f32),
    Fond(Fen, Image),
    /// Échap, capté partout pendant un décompte ou une page qui défile.
    Echap,
    /// Entrée, captée partout pendant une page qui défile.
    Entree,
    Copie(Pour, Result<(), String>),
    /// Une capture relue, prête à partir vers le presse-papiers.
    ACopier(Pour, Source),
    Range(u32, Rangement),
    Enregistre(Pour, Result<PathBuf, String>),
    Relue(Relue, Option<Image>),
    Pret(Fen, Pour, Option<PathBuf>),
    Glisse(Pour, bool),
    Dossier(bool, Option<PathBuf>),
    /// Chemin choisi dans « Enregistrer sous… ».
    Sous(Option<PathBuf>),
    Rendu(Export, Option<Image>),
    Lu(u32, Result<Lecture, String>),
    /// Résultat de l'enregistrement des raccourcis : ceux que Windows a refusés.
    Raccourcis(Vec<Action>),
    /// La touche Impr. écran, quand elle est à nous.
    ToucheImpr,
    /// À qui est la touche, et ce qui était demandé.
    ImprEcran {
        a_nous: bool,
        voulu: Option<bool>,
    },
    WinMajS(bool),
    Demarrage {
        oui: bool,
        voulu: Option<bool>,
    },
    /// Combinaison tapée pendant une saisie dans les Réglages.
    Saisie(Frappe),
    Historique(Vec<crate::modele::fichiers::Recent>),
    Apercu(String, Option<Image>),
    Efface(bool),
    /// Un travail s'est arrêté en route : ce qu'il devait rendre ne viendra pas.
    Interrompu,
    Breezy(
        PathBuf,
        Result<Box<(Image, serde_json::Value)>, &'static str>,
    ),
    Film(EvFilm),
    Defile(EvDefile),
    Installation(EvInstallation),
    Rien,
}

/// Ce que l'on fera d'une image relue.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Relue {
    /// Heure de la capture.
    Annoter(i64),
    Epingler(Option<(i32, i32)>),
}

/// Bilan du rangement d'une capture : historique, puis dossier d'images.
#[derive(Clone, Debug, Default)]
pub struct Rangement {
    pub recent: Option<Result<String, String>>,
    pub fichier: Option<Result<PathBuf, String>>,
}

#[derive(Clone, Debug, Default)]
pub struct Lecture {
    pub lignes: Vec<LigneLue>,
    /// Contenu des codes QR, avec leur place.
    pub codes: Vec<(String, RectPx)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DemandeFilm {
    pub gif: bool,
    /// Pixels du bureau.
    pub zone: RectPx,
    pub ecran: Ecran,
    pub cadence: u32,
    pub son: bool,
    pub clics: bool,
    pub pointeur: bool,
    pub icones: bool,
}

pub enum EvFilm {
    /// Le premier instant filmé.
    Parti,
    Rate(String),
    /// Le micro n'a pas pu s'ouvrir, ou s'est perdu.
    Micro(bool),
    Fini(Result<BilanFilm, String>),
}

#[derive(Clone)]
pub struct BilanFilm {
    pub chemin: PathBuf,
    pub duree: f64,
    pub image: Image,
    /// Coupé avant l'arrêt demandé (disque plein, écran débranché…).
    pub coupe: Option<String>,
}

pub enum EvDefile {
    Apercu { image: Image, hauteur: u32 },
    TropVite(bool),
    Change,
    Bout,
    Fini(Option<Image>),
}

pub enum EvInstallation {
    Avance { fait: u64, total: u64 },
    Finie,
    Ratee(String),
}

/// Travail long, sur un autre fil ; ce qu'il rend revient à l'app.
pub type Travail = Box<dyn FnOnce() -> Ev + Send>;

/// Ce que l'app demande au système.
pub enum Effet {
    Ouvre(Fen, Pose),
    Place(Fen, Pose),
    Ferme(Fen),
    Devant(Fen),
    Reduit(Fen),
    Agrandit(Fen),
    /// Opacité d'une fenêtre entière.
    Voit(Fen, f32),
    Gele {
        jeton: u32,
        seul: Option<u8>,
        pointeur: bool,
        icones: bool,
    },
    /// Demande le bureau flouté derrière une fenêtre.
    Fond(Fen),
    /// Touches à nous, où que soit le clavier : Échap, puis Entrée.
    Globales {
        echap: bool,
        entree: bool,
    },
    /// Le choix est fini : la fenêtre qui était devant reprend le clavier.
    Rend,
    Son,
    Copie(Pour, Contenu),
    Fil(Travail),
    Glisse(Pour, Vec<PathBuf>, Option<Image>),
    ChoisitDossier {
        film: bool,
        depart: PathBuf,
    },
    EnregistreSous {
        dossier: PathBuf,
        nom: String,
        /// Aucun : un fichier `.breezy`.
        format: Option<FormatImage>,
    },
    /// Peint ces commandes dans une image de cette taille.
    Rendu(Export, Vec<Cmd>, u32, u32),
    Ouvrir(String),
    Montrer(PathBuf),
    Lit(u32, Image),
    Raccourcis(Vec<(Action, Combi)>),
    /// Les touches vont à l'app brutes, avant Windows.
    Saisie(bool),
    /// Relit ce que Windows peut avoir changé sans nous : Impr. écran, le démarrage.
    Constate,
    ImprEcran(bool),
    WinMajS(Option<Action>),
    Demarrage(bool),
    Film(OrdreFilm),
    Defile(OrdreDefile),
    Installe {
        retire: bool,
    },
    /// Lance l'app installée.
    Lance {
        capture: bool,
    },
    Quitte,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OrdreFilm {
    Prepare(DemandeFilm),
    Part,
    Pause(bool),
    Micro(bool),
    Arrete,
    Jette,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OrdreDefile {
    /// Zone du bureau, et la fenêtre à faire défiler si elle a été cliquée.
    Part {
        zone: RectPx,
        hwnd: Option<isize>,
    },
    Termine,
    Jette,
}

/// Place une carte de `l` × `h` dans un coin d'une zone.
pub fn au_coin(z: Rect, coin: Coin, l: f32, h: f32, marge: f32) -> Rect {
    let x = match coin {
        Coin::BasGauche | Coin::HautGauche => z.x + marge,
        _ => z.droite() - l - marge,
    };
    let y = match coin {
        Coin::HautGauche | Coin::HautDroite => z.y + marge,
        _ => z.bas() - h - marge,
    };
    rect(x, y, l, h)
}
