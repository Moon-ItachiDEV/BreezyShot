//! Chef d'orchestre : reçoit ce qui arrive, décide, et dit au système quoi faire.
//! Aucun appel au système ici : `Ev` entre, `Effet` sort, et les fenêtres à redessiner
//! s'inscrivent dans `sales`. Les essais jouent donc l'app entière sans Windows.

mod capture;
mod cartes;
mod editeur;
mod epingles;
mod film;
mod garde;
mod installe;
mod lecture;
mod regler;
pub mod types;
pub use types::*;

// Joués avec le rendu logiciel, qui n'est compilé que hors de Windows.
#[cfg(all(test, not(windows)))]
mod essais;
#[cfg(all(test, not(windows)))]
mod essais_fenetres;

use crate::dessin::Toile;
use crate::geo::{rect_px, RectPx};
use crate::modele::action::Action;
use crate::modele::fichiers::Dossiers;
use crate::modele::licence::{self, Licence};
use crate::modele::reglages::{Mouvement, Reglages};
use crate::modele::temps::{self, Date};
use crate::pixels::Image;
use crate::texte::Polices;
use crate::theme::Theme;
use crate::ui::{Curseur, Entrees, Memoire, Passe, Ui};
use crate::vues::bandeau::{self, Annonce, Bandeau, Ton};
use crate::vues::barre::{self, Barre};
use crate::vues::decompte::{self, Decompte};
use crate::vues::editeur::Editeur;
use crate::vues::epingle::Epingle;
use crate::vues::film::{Contour, Defilante, Mot as VueMot, Pilule};
use crate::vues::historique::Historique;
use crate::vues::installateur::{Envol, Installateur};
use crate::vues::menu::{self, Menu};
use crate::vues::reglages::Reglages as VueReglages;
use crate::vues::vignettes::Vignettes;
use crate::vues::voile::Voile;
use cartes::Prise;
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

pub enum Vue {
    Voile(Box<Voile>),
    Barre(Barre),
    Menu(Menu),
    Vignettes(Vignettes),
    Bandeau(Bandeau),
    Decompte(Decompte),
    Editeur(Box<Editeur>),
    Reglages(Box<VueReglages>),
    Historique(Historique),
    Epingle(Box<Epingle>),
    Installateur(Installateur),
    Envol(Envol),
    Contour(Contour),
    Film(Pilule),
    Defilante(Defilante),
    Mot(VueMot),
}

impl Vue {
    fn peindre(&mut self, ui: &mut Ui) {
        match self {
            Vue::Voile(v) => v.peindre(ui),
            Vue::Barre(v) => v.peindre(ui),
            Vue::Menu(v) => v.peindre(ui),
            Vue::Vignettes(v) => v.peindre(ui),
            Vue::Bandeau(v) => v.peindre(ui),
            Vue::Decompte(v) => v.peindre(ui),
            Vue::Editeur(v) => v.peindre(ui),
            Vue::Reglages(v) => v.peindre(ui),
            Vue::Historique(v) => v.peindre(ui),
            Vue::Epingle(v) => v.peindre(ui),
            Vue::Installateur(v) => v.peindre(ui),
            Vue::Envol(v) => v.peindre(ui),
            Vue::Contour(v) => v.peindre(ui),
            Vue::Film(v) => v.peindre(ui),
            Vue::Defilante(v) => v.peindre(ui),
            Vue::Mot(v) => v.peindre(ui),
        }
    }
}

pub struct App {
    pub dossiers: Dossiers,
    pub reglages: Reglages,
    pub licence: Option<Licence>,
    pub systeme: Systeme,
    pub theme: Theme,
    pub ecrans: Vec<Ecran>,
    pub pointeur: (i32, i32),
    pub temps: f64,
    pub effets: Vec<Effet>,
    pub sales: BTreeSet<Fen>,
    pub vues: BTreeMap<Fen, Vue>,
    pub poses: BTreeMap<Fen, Pose>,
    memoires: HashMap<Fen, Memoire>,
    etape: capture::Etape,
    prises: BTreeMap<u32, Prise>,
    jeton: u32,
    derniere_zone: Option<(Ecran, RectPx)>,
    format_couleur: crate::vues::voile::Format,
    couleur_copiee: String,
    /// Le voile en plein envol, et la carte qui l'attend.
    vol: Option<(Fen, u32)>,
    /// Supprimées alors que leurs fichiers s'écrivaient encore.
    jetees: BTreeSet<u32>,
    /// Les outils de l'éditeur, tels qu'on les a laissés.
    outils: crate::vues::editeur::Reglages,
    a_ouvrir: VecDeque<editeur::AOuvrir>,
    jeton_lecture: Option<u32>,
    /// Ce que Windows a dit en dernier.
    impr_ecran: bool,
    demarrage: bool,
    pris: Vec<Action>,
    film: Option<film::Film>,
    defile: Option<film::Defile>,
    /// Épingle prise à la souris : où était le pointeur, où était son coin.
    prise: Option<(u32, (i32, i32), crate::geo::Pt)>,
    /// Captures de l'historique en route vers le presse-papiers, un dossier ou une autre app.
    gardes_en_main: BTreeMap<u32, garde::EnMain>,
    /// On quitte dès que l'éditeur se ferme.
    quitte_apres: bool,
    /// La fenêtre cliquée pendant le choix, pour la faire défiler.
    cible: Option<isize>,
    /// Échap et Entrée, prises à tout Windows.
    globales: (bool, bool),
    /// Quand le menu a perdu le clavier.
    menu_perdu: f64,
    /// L'installateur finit son travail, fenêtre fermée.
    pose_cachee: bool,
    retire: bool,
}

impl App {
    pub fn new(dossiers: Dossiers, systeme: Systeme, ecrans: Vec<Ecran>) -> App {
        let reglages = App::lit_reglages(&dossiers);
        let licence = std::fs::read_to_string(dossiers.fichier_licence())
            .ok()
            .and_then(|t| licence::verifie(&t));
        let mut a = App {
            dossiers,
            reglages,
            licence,
            systeme,
            theme: Theme::clair(),
            ecrans,
            pointeur: (0, 0),
            temps: 0.0,
            effets: Vec::new(),
            sales: BTreeSet::new(),
            vues: BTreeMap::new(),
            poses: BTreeMap::new(),
            memoires: HashMap::new(),
            etape: capture::Etape::Libre,
            prises: BTreeMap::new(),
            jeton: 0,
            derniere_zone: None,
            format_couleur: Default::default(),
            couleur_copiee: String::new(),
            vol: None,
            jetees: BTreeSet::new(),
            outils: Default::default(),
            a_ouvrir: VecDeque::new(),
            jeton_lecture: None,
            impr_ecran: false,
            demarrage: false,
            pris: Vec::new(),
            film: None,
            defile: None,
            prise: None,
            gardes_en_main: BTreeMap::new(),
            quitte_apres: false,
            cible: None,
            globales: (false, false),
            menu_perdu: -1.0,
            pose_cachee: false,
            retire: false,
        };
        a.habille();
        a
    }

    /// Un fichier illisible est mis de côté, jamais écrasé.
    fn lit_reglages(d: &Dossiers) -> Reglages {
        let f = d.fichier_reglages();
        match std::fs::read(&f) {
            Ok(o) => Reglages::lire(&o).unwrap_or_else(|| {
                let _ = std::fs::rename(&f, f.with_extension("json.illisible"));
                Reglages::default()
            }),
            Err(_) => Reglages::default(),
        }
    }

    /// Au lancement : les raccourcis se posent.
    pub fn demarre(&mut self) {
        self.pose_raccourcis();
        self.effets.push(Effet::Constate);
    }

    pub(crate) fn pose_raccourcis(&mut self) {
        let pro = self.pro();
        let mut l: Vec<(Action, crate::modele::raccourci::Combi)> = Vec::new();
        for a in Action::AVEC_RACCOURCI {
            if a.pro() && !pro {
                continue;
            }
            if let Some(c) = self
                .reglages
                .voulus(a)
                .into_iter()
                .find(|c| l.iter().all(|x| x.1 != *c))
            {
                l.push((a, c));
            }
        }
        self.effets.push(Effet::Raccourcis(l));
        self.effets.push(Effet::WinMajS(
            self.reglages.win_maj_s.filter(|a| pro || !a.pro()),
        ));
    }

    pub fn pro(&self) -> bool {
        self.licence.is_some()
    }

    fn habille(&mut self) {
        use crate::modele::reglages::Allure;
        let sombre = match self.reglages.allure {
            Allure::Systeme => self.systeme.sombre,
            Allure::Clair => false,
            Allure::Sombre => true,
        };
        let mut t = Theme::de(sombre);
        if self.systeme.contraste {
            t = t.contraste();
        }
        t.transparence &= self.systeme.transparence;
        t.anime = match self.reglages.mouvement {
            Mouvement::Systeme => self.systeme.anime,
            Mouvement::Normal => true,
            Mouvement::Reduit => false,
        };
        self.theme = t;
        self.sales.extend(self.vues.keys().copied());
    }

    fn jeton(&mut self) -> u32 {
        self.jeton += 1;
        self.jeton
    }

    // ------------------------------------------------------------ fenêtres

    pub fn ecran_du_pointeur(&self) -> Ecran {
        self.ecran_en(self.pointeur)
    }
    fn ecran_en(&self, (x, y): (i32, i32)) -> Ecran {
        self.ecrans
            .iter()
            .find(|e| e.r.contient(x, y))
            .or(self.ecrans.first())
            .copied()
            .unwrap_or(Ecran {
                num: 0,
                r: rect_px(0, 0, 1920, 1080),
                travail: rect_px(0, 0, 1920, 1040),
                k: 1.0,
            })
    }

    fn ouvre(&mut self, f: Fen, vue: Vue, pose: Pose) {
        // Le voile d'avant s'envolait encore : sa carte n'attend plus.
        self.vol_fini(f);
        self.memoires.remove(&f);
        self.vues.insert(f, vue);
        self.effets.push(Effet::Ouvre(f, pose.clone()));
        self.poses.insert(f, pose);
        self.sales.insert(f);
    }

    fn place(&mut self, f: Fen, pose: Pose) {
        if self.poses.get(&f) != Some(&pose) {
            self.effets.push(Effet::Place(f, pose.clone()));
            self.poses.insert(f, pose);
            self.sales.insert(f);
        }
    }

    fn ferme(&mut self, f: Fen) {
        self.memoires.remove(&f);
        self.sales.remove(&f);
        self.poses.remove(&f);
        let Some(vue) = self.vues.remove(&f) else {
            return;
        };
        self.effets.push(Effet::Ferme(f));
        match vue {
            Vue::Voile(_) => self.vol_fini(f),
            Vue::Editeur(v) => self.editeur_ferme(*v),
            Vue::Reglages(v) if v.saisie.is_some() => self.effets.push(Effet::Saisie(false)),
            Vue::Historique(v) => self.historique_ferme(v),
            Vue::Installateur(_) | Vue::Envol(_) => self.installateur_ferme(),
            _ => {}
        }
    }

    /// La croix, Alt+F4, la barre des tâches.
    fn ferme_demandee(&mut self, f: Fen) {
        match f {
            Fen::Editeur => self.ferme_editeur(),
            Fen::Installateur => self.ferme_installateur(),
            Fen::Voile(_) => {
                self.ferme(f);
                self.annule();
            }
            Fen::Decompte => self.echap(),
            Fen::Film | Fen::Defilante => self.arrete(f),
            f => self.ferme(f),
        }
    }

    /// Fenêtre flottante centrée en haut de la place libre d'un écran.
    fn pose_haut(e: &Ecran, (l, h): (f32, f32), haut: f32, genre: Genre) -> Pose {
        let (l, h) = ((l * e.k).round() as i32, (h * e.k).round() as i32);
        let x = e.travail.x + (e.travail.l - l) / 2;
        Pose {
            r: rect_px(x, e.travail.y + (haut * e.k).round() as i32, l, h),
            k: e.k,
            genre,
            titre: "BreezyShot",
            min: None,
        }
    }

    /// Fenêtre ordinaire, au milieu de l'écran du pointeur.
    fn pose_cadre(&self, titre: &'static str, (l, h): (f32, f32), min: Option<(f32, f32)>) -> Pose {
        let e = self.ecran_du_pointeur();
        let l = ((l * e.k).round() as i32).min(e.travail.l * 95 / 100);
        let h = ((h * e.k).round() as i32).min(e.travail.h * 95 / 100);
        let r = rect_px(
            e.travail.x + (e.travail.l - l) / 2,
            e.travail.y + (e.travail.h - h) / 2,
            l,
            h,
        );
        Pose {
            r,
            k: e.k,
            genre: Genre::Cadre,
            titre,
            min,
        }
    }

    /// Une passe sur une fenêtre : elle réagit aux entrées et rend sa liste de dessin.
    pub fn peindre(&mut self, f: Fen, e: Entrees, polices: &dyn Polices) -> Passe {
        self.temps = e.temps;
        self.sales.remove(&f);
        let (Some(mut vue), Some(pose)) = (self.vues.remove(&f), self.poses.get(&f).cloned())
        else {
            return passe_vide();
        };
        let mut m = self.memoires.remove(&f).unwrap_or_default();
        let taille = (pose.r.l as f32 / pose.k, pose.r.h as f32 / pose.k);
        let mut ui = Ui::new(e, &mut m, &self.theme, polices, taille, pose.k);
        vue.peindre(&mut ui);
        let mut passe = ui.finir();
        self.memoires.insert(f, m);
        self.vues.insert(f, vue);
        for m in std::mem::take(&mut passe.msgs) {
            self.message(f, m);
        }
        if f == Fen::Vignettes {
            self.oublie_prises();
        }
        // La question de l'éditeur est restée sans suite : on ne quitte plus.
        if let Some(Vue::Editeur(v)) = self.vues.get(&Fen::Editeur) {
            self.quitte_apres &= v.demande_ouverte() || v.occupe();
        }
        self.suit_globales();
        passe
    }

    /// Échap arrête un décompte ou une page qui défile, où que soit le clavier ; Entrée finit
    /// la page.
    fn suit_globales(&mut self) {
        let entree = self.defile.is_some();
        let decompte = self.vues.get(&Fen::Decompte);
        let echap = entree || matches!(decompte, Some(Vue::Decompte(d)) if !d.presence.part());
        if self.globales != (echap, entree) {
            self.globales = (echap, entree);
            self.effets.push(Effet::Globales { echap, entree });
        }
    }

    // ------------------------------------------------------------ messages des vues

    fn message(&mut self, f: Fen, m: Msg) {
        match m {
            Msg::Finie => self.ferme(f),
            Msg::Lance(a) => {
                self.recoit(Ev::Action(a));
            }
            Msg::OuvreLicence => self.ouvre_reglages(true),
            Msg::Regle(r) => self.regle(r),
            Msg::Retard(s) => {
                self.reglages.retard = s;
                self.garde_reglages();
                self.montre_reglages();
            }
            Msg::Zone(r) => self.zone_choisie(f, r, 0.0),
            Msg::Cible(c) => self.cible_choisie(f, c),
            Msg::Couleur(t, c) => self.couleur_choisie(f, t, c),
            Msg::Termine if matches!(f, Fen::Film | Fen::Defilante) => self.arrete(f),
            Msg::Termine if f == Fen::Installateur => self.installateur_fini(false),
            Msg::Termine => self.termine(),
            Msg::Annule if f == Fen::Film => self.jette_film(),
            Msg::Pause => self.pause(),
            Msg::Micro => self.micro(),
            Msg::Suite(s) => self.suite(s),
            Msg::Apercu(n) => self.demande_apercu(n),
            Msg::Garde(n, g) => self.geste_garde(n, g),
            Msg::ToutEffacer => self.vide_historique(),
            Msg::Installe => self.installe(),
            Msg::Essaye => self.installateur_fini(true),
            Msg::Epingle(g) => self.geste_epingle(f, g),
            Msg::Bouge(debut) => self.bouge_epingle(f, debut),
            Msg::Taille => self.suit_epingle(f),
            Msg::Annule => self.annule(),
            Msg::VolFini => self.vol_fini(f),
            Msg::Carte(id, g) => self.geste_carte(id, g),
            Msg::CarteFinie(id) => self.carte_supprimee(id),
            Msg::ChoisitDossier => {
                let depart = self.dossier_images();
                self.effets.push(Effet::ChoisitDossier {
                    film: false,
                    depart,
                });
            }
            Msg::Ferme => self.ferme_demandee(f),
            Msg::Reduit => self.effets.push(Effet::Reduit(f)),
            Msg::Agrandit => self.effets.push(Effet::Agrandit(f)),
            Msg::Editeur(s) => self.sortie_editeur(s),
        }
    }

    // ------------------------------------------------------------ événements

    pub fn recoit(&mut self, ev: Ev) {
        self.traite(ev);
        self.suit_globales();
    }

    fn traite(&mut self, ev: Ev) {
        match ev {
            Ev::Action(a) => self.action(a),
            Ev::Icone { x, y } => {
                self.pointeur = (x, y);
                self.bascule_menu();
            }
            Ev::Relance => self.montre_barre(),
            Ev::Ecrans(e) => {
                // La barre des tâches qui bouge n'est pas un écran qui change.
                let memes = self.ecrans.len() == e.len()
                    && self
                        .ecrans
                        .iter()
                        .zip(&e)
                        .all(|(a, b)| a.r == b.r && a.k == b.k);
                self.ecrans = e;
                if !memes {
                    self.interrompt();
                    self.annule();
                    self.ramene_epingles();
                }
            }
            Ev::Verrouillee => {
                self.interrompt();
                // Un retardateur ou un choix ne doivent pas finir sur l'écran de verrouillage.
                if matches!(
                    self.etape,
                    capture::Etape::Attend(_) | capture::Etape::Vise(_)
                ) {
                    self.annule();
                }
            }
            Ev::Systeme(s) => {
                self.systeme = s;
                self.habille();
            }
            Ev::Gele(j, g) => self.gele(j, g),
            Ev::Pixels(j, e, p) => self.pixels(j, e, p),
            Ev::GelRate(j) => self.gel_rate(j),
            Ev::FocusPerdu(f) => self.focus_perdu(f),
            Ev::FermeDemande(f) => self.ferme_demandee(f),
            Ev::Deplacee(f, r, k) => {
                if let Some(p) = self.poses.get_mut(&f) {
                    p.r = r;
                    p.k = k;
                    self.sales.insert(f);
                }
            }
            Ev::Fond(f, i) => {
                let place = match self.vues.get_mut(&f) {
                    Some(Vue::Barre(v)) => &mut v.fond,
                    Some(Vue::Menu(v)) => &mut v.fond,
                    Some(Vue::Bandeau(v)) => &mut v.fond,
                    _ => return,
                };
                *place = Some(i);
                self.sales.insert(f);
            }
            Ev::Echap => self.echap(),
            Ev::Entree => self.arrete(Fen::Defilante),
            Ev::Copie(p, r) => self.copie_faite(p, r),
            Ev::ACopier(p, s) => self.effets.push(Effet::Copie(p, Contenu::Image(s))),
            Ev::Range(id, r) => self.rangee(id, r),
            Ev::Enregistre(p, r) => self.enregistree(p, r),
            Ev::Relue(Relue::Annoter(ms), i) => match i {
                Some(i) => self.ouvre_capture(i, ms),
                None => self.erreur(
                    "Impossible d'ouvrir l'éditeur",
                    "L'image n'a pas pu être relue.",
                    false,
                ),
            },
            Ev::Relue(Relue::Epingler(en), i) => match i {
                Some(i) => self.pose_epingle(i, en),
                None => self.erreur(
                    "Impossible d'épingler la capture",
                    "L'image n'a pas pu être relue.",
                    false,
                ),
            },
            Ev::Ouvre(c) => self.ouvre_fichier(c),
            Ev::Breezy(c, r) => self.breezy_lu(c, r),
            Ev::Rendu(e, i) => self.rendue(e, i),
            Ev::Sous(c) => self.sous(c),
            Ev::Lu(j, r) => self.lu(j, r),
            Ev::Pret(Fen::Editeur, _, c) => self.editeur_pret(c),
            Ev::Pret(_, Pour::Garde(n), c) => self.garde_prete(n, c),
            Ev::Interrompu => self.interrompu(),
            Ev::Pret(_, p, c) => self.pret_a_glisser(p, c),
            Ev::Glisse(Pour::Editeur { .. }, ok) => self.editeur_glisse(ok),
            Ev::Glisse(p, ok) => self.glissee(p, ok),
            Ev::Dossier(film, Some(d)) => {
                if film {
                    self.reglages.film_dossier = Some(d);
                } else {
                    self.reglages.dossier = Some(d);
                }
                self.applique_reglages();
            }
            Ev::Raccourcis(pris) => self.raccourcis_poses(pris),
            Ev::ToucheImpr => {
                let a = self.reglages.impr_ecran;
                self.action(if a.pro() && !self.pro() {
                    Action::Barre
                } else {
                    a
                });
            }
            Ev::ImprEcran { a_nous, voulu } => self.impr_ecran_posee(a_nous, voulu),
            Ev::WinMajS(ok) => self.win_maj_s_posee(ok),
            Ev::Demarrage { oui, voulu } => self.demarrage_pose(oui, voulu),
            Ev::Saisie(f) => self.frappe_saisie(f),
            Ev::Dossier(_, None) => {}
            Ev::Historique(l) => self.historique_lu(l),
            Ev::Apercu(n, i) => self.apercu_lu(n, i),
            Ev::Efface(ok) => {
                if !ok {
                    self.erreur(
                        "Impossible de supprimer",
                        "Le fichier est ouvert dans une autre application.",
                        false,
                    );
                }
                self.historique_change();
            }
            Ev::Film(e) => self.film_dit(e),
            Ev::Defile(e) => self.defile_dit(e),
            Ev::Installation(e) => self.installation_dit(e),
            Ev::Rien => {}
        }
    }

    pub fn action(&mut self, a: Action) {
        if a.pro() && !self.pro() {
            return;
        }
        // Pendant un film ou une page qui défile, rien d'autre ne vient se poser sur l'image.
        let permise = match a {
            Action::Quitter => true,
            Action::Video | Action::Gif => self.defile.is_none(),
            Action::Defilante => self.film.is_none(),
            _ => !self.occupee(),
        };
        if !permise {
            return;
        }
        match a {
            Action::Barre => self.bascule_barre(),
            Action::Reglages => self.ouvre_reglages(false),
            Action::Historique => self.ouvre_historique(),
            // Le raccourci qui a lancé un film l'arrête.
            Action::Video | Action::Gif if self.film.is_some() => self.arrete(Fen::Film),
            Action::Defilante if self.defile.is_some() => self.arrete(Fen::Defilante),
            // Des annotations pas encore sorties : l'éditeur demande d'abord.
            Action::Quitter if self.vues.contains_key(&Fen::Editeur) => {
                self.quitte_apres = true;
                self.ferme_editeur();
                if self.quitte_apres {
                    self.effets.push(Effet::Devant(Fen::Editeur));
                }
            }
            Action::Quitter => self.quitte(),
            a => self.capture(a),
        }
    }

    /// Sans rien demander : l'installateur attend, ou tout est déjà rangé.
    pub fn quitte(&mut self) {
        self.solde();
        self.effets.push(Effet::Quitte);
    }

    /// Avant de quitter : ce qui pouvait encore être rattrapé part pour de bon.
    pub fn solde(&mut self) {
        let cartes = match self.vues.get(&Fen::Vignettes) {
            Some(Vue::Vignettes(v)) => v.supprimees(),
            _ => Vec::new(),
        };
        for id in cartes {
            if let Some(t) = self.jette_prise(id) {
                t();
            }
        }
        if let Some(Vue::Historique(v)) = self.vues.get_mut(&Fen::Historique) {
            for n in v.vide_corbeille() {
                let _ = crate::modele::fichiers::efface_recent(&self.dossiers, &n);
            }
        }
    }

    fn focus_perdu(&mut self, f: Fen) {
        let t = self.temps;
        match self.vues.get_mut(&f) {
            Some(Vue::Barre(v)) => v.presence.sort(t),
            Some(Vue::Menu(v)) => {
                self.menu_perdu = t;
                v.presence.sort(t);
            }
            Some(Vue::Voile(v)) if v.vise() => self.annule(),
            _ => return,
        }
        self.sales.insert(f);
    }

    // ------------------------------------------------------------ barre, menu, bandeau

    fn bascule_barre(&mut self) {
        let t = self.temps;
        match self.vues.get_mut(&Fen::Barre) {
            Some(Vue::Barre(v)) if !v.presence.part() => {
                v.presence.sort(t);
                self.sales.insert(Fen::Barre);
            }
            _ => self.montre_barre(),
        }
    }

    /// L'app est relancée : la barre vient sur l'écran du pointeur, même déjà ouverte.
    fn montre_barre(&mut self) {
        if !self.etape.libre() || self.occupee() {
            return;
        }
        self.ferme(Fen::Menu);
        let e = self.ecran_du_pointeur();
        let pose = App::pose_haut(&e, barre::taille(), 0.0, Genre::Popup);
        self.ouvre(
            Fen::Barre,
            Vue::Barre(Barre::new(self.pro(), self.reglages.retard)),
            pose,
        );
        self.effets.push(Effet::Fond(Fen::Barre));
    }

    /// Un clic sur l'icône. Celui qui vient de fermer le menu ne le rouvre pas.
    fn bascule_menu(&mut self) {
        let t = self.temps;
        match self.vues.get_mut(&Fen::Menu) {
            Some(Vue::Menu(v)) if !v.presence.part() => {
                v.presence.sort(t);
                self.sales.insert(Fen::Menu);
            }
            _ if t - self.menu_perdu < 0.5 => {}
            _ => {
                self.ferme(Fen::Barre);
                self.ouvre_menu();
            }
        }
    }

    pub fn ouvre_menu(&mut self) {
        let (pro, occupee) = (self.pro(), self.occupee());
        let mut lignes: Vec<menu::Ligne> = Vec::new();
        use Action::*;
        for groupe in [
            &[Zone, PleinEcran, Fenetre, DerniereZone, Pipette][..],
            &[Defilante, Texte, Video, Gif],
            &[Historique],
            &[Reglages, Quitter],
        ] {
            let l: Vec<_> = groupe
                .iter()
                .filter(|a| (pro || !a.pro()) && (!occupee || **a == Quitter))
                .collect();
            if l.is_empty() {
                continue;
            }
            if !lignes.is_empty() {
                lignes.push(None);
            }
            for a in l {
                let r = self
                    .reglages
                    .voulus(*a)
                    .first()
                    .map(|c| c.affiche())
                    .unwrap_or_default();
                lignes.push(Some((*a, r)));
            }
        }
        let e = self.ecran_du_pointeur();
        let (l, h) = menu::taille(&lignes);
        let m = menu::MARGE * e.k;
        let (l, h) = ((l * e.k).round(), (h * e.k).round());
        let (x, y) = (self.pointeur.0 as f32, self.pointeur.1 as f32);
        let t = e.travail;
        let bas = y > (t.y + t.h / 2) as f32;
        let droite = x + (l - 2.0 * m) > t.droite() as f32;
        let bord = 8.0 * e.k;
        let px = if droite { x - (l - 2.0 * m) } else { x };
        let py = if bas { y - (h - 2.0 * m) } else { y };
        let px = px
            .min(t.droite() as f32 - (l - 2.0 * m) - bord)
            .max(t.x as f32 + bord);
        let py = py
            .min(t.bas() as f32 - (h - 2.0 * m) - bord)
            .max(t.y as f32 + bord);
        let r = rect_px((px - m) as i32, (py - m) as i32, l as i32, h as i32);
        let pose = Pose {
            r,
            k: e.k,
            genre: Genre::Popup,
            titre: "BreezyShot",
            min: None,
        };
        self.ouvre(Fen::Menu, Vue::Menu(Menu::new(lignes, (droite, bas))), pose);
        self.effets.push(Effet::Fond(Fen::Menu));
    }

    pub fn annonce(&mut self, a: Annonce) {
        let e = self.ecran_du_pointeur();
        let pose = App::pose_haut(
            &e,
            (bandeau::LARGEUR, bandeau::HAUTEUR),
            bandeau::HAUT,
            Genre::Flottant,
        );
        if let Some(Vue::Bandeau(b)) = self.vues.get_mut(&Fen::Bandeau) {
            b.remplace(a);
            self.sales.insert(Fen::Bandeau);
            if self.poses.get(&Fen::Bandeau) != Some(&pose) {
                self.place(Fen::Bandeau, pose);
            }
        } else {
            self.ouvre(Fen::Bandeau, Vue::Bandeau(Bandeau::new(a)), pose);
        }
        self.effets.push(Effet::Fond(Fen::Bandeau));
    }
    pub fn reussite(&mut self, texte: &str) {
        self.annonce(Annonce {
            texte: texte.into(),
            ton: Ton::Succes,
            couleur: None,
            suite: None,
        });
    }
    pub fn erreur(&mut self, texte: &str, cause: impl Into<String>, dossier: bool) {
        let cause = cause.into();
        crate::journal::note(&format!("erreur : {texte} {cause}"));
        self.annonce(Annonce {
            texte: texte.into(),
            ton: Ton::Erreur { cause, dossier },
            couleur: None,
            suite: None,
        });
    }

    fn ouvre_decompte(&mut self, e: &Ecran, secondes: f32) {
        let pose = App::pose_haut(e, decompte::TAILLE, 24.0, Genre::Flottant);
        self.ouvre(Fen::Decompte, Vue::Decompte(Decompte::new(secondes)), pose);
    }
    fn ferme_decompte(&mut self) {
        let t = self.temps;
        if let Some(Vue::Decompte(d)) = self.vues.get_mut(&Fen::Decompte) {
            d.presence.sort(t);
            self.sales.insert(Fen::Decompte);
        }
    }

    // ------------------------------------------------------------ réglages

    pub fn garde_reglages(&mut self) -> bool {
        self.reglages.assure_une_sortie();
        let ok = crate::modele::fichiers::remplace(
            &self.dossiers.fichier_reglages(),
            &self.reglages.ecrire(),
        )
        .is_ok();
        self.habille();
        ok
    }

    pub fn dossier_images(&self) -> std::path::PathBuf {
        self.reglages
            .dossier
            .clone()
            .unwrap_or_else(|| self.dossiers.images.clone())
    }
    pub fn dossier_films(&self) -> std::path::PathBuf {
        self.reglages
            .film_dossier
            .clone()
            .unwrap_or_else(|| self.dossier_images())
    }
    pub fn nom_fichier(&self, ms: i64) -> String {
        crate::modele::fichiers::nom(&self.reglages.nom, &Date::ici(ms))
    }
    fn maintenant(&self) -> i64 {
        temps::maintenant()
    }
}

fn passe_vide() -> Passe {
    Passe {
        toile: Toile::new(1.0),
        curseur: Curseur::Fleche,
        anime: false,
        reveil: None,
        msgs: Vec::new(),
        solides: Vec::new(),
        saisie_en: None,
        copie: None,
        poignees: Vec::new(),
        actives: Vec::new(),
    }
}
