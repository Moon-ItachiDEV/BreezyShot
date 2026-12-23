//! Réglages de l'app, dans un fichier JSON que les versions précédentes savent relire.
//! Une valeur illisible reprend son défaut sans emporter les autres ; une clé inconnue reste.

use super::action::Action;
use super::raccourci::Combi;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;

pub const VERSION: u64 = 12;
pub const DUREES: [u32; 5] = [3, 6, 10, 20, 0];
pub const RETARDS: [u32; 4] = [0, 3, 5, 10];
pub const GARDES: [u32; 5] = [0, 25, 50, 100, 200];
pub const NOM_MAX: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Coin {
    BasGauche,
    BasDroite,
    HautGauche,
    HautDroite,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormatImage {
    Png,
    Jpg,
    Webp,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Allure {
    Systeme,
    Clair,
    Sombre,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mouvement {
    Systeme,
    Normal,
    Reduit,
}

/// Aller-retour entre une énumération et son texte dans le fichier.
trait Nomme: Sized + Copy + 'static {
    const NOMS: &'static [(Self, &'static str)];
    fn egal(&self, o: &Self) -> bool;
    fn cle(&self) -> &'static str {
        Self::NOMS
            .iter()
            .find(|x| x.0.egal(self))
            .map(|x| x.1)
            .unwrap_or("")
    }
    fn de(v: &Value) -> Option<Self> {
        let t = v.as_str()?;
        Self::NOMS.iter().find(|x| x.1 == t).map(|x| x.0)
    }
}
macro_rules! nomme {
    ($t:ident { $($v:ident $n:literal),+ }) => {
        impl Nomme for $t {
            const NOMS: &'static [(Self, &'static str)] = &[$(($t::$v, $n)),+];
            fn egal(&self, o: &Self) -> bool { self == o }
        }
    };
}
nomme!(Coin { BasGauche "bas_gauche", BasDroite "bas_droite", HautGauche "haut_gauche", HautDroite "haut_droite" });
nomme!(FormatImage { Png "png", Jpg "jpg", Webp "webp" });
nomme!(Allure { Systeme "systeme", Clair "clair", Sombre "sombre" });
nomme!(Mouvement { Systeme "systeme", Normal "normales", Reduit "reduites" });

impl FormatImage {
    pub fn extension(self) -> &'static str {
        self.cle()
    }
    pub const TOUS: [FormatImage; 3] = [FormatImage::Png, FormatImage::Jpg, FormatImage::Webp];
    pub fn nom(self) -> &'static str {
        match self {
            FormatImage::Png => "PNG",
            FormatImage::Jpg => "JPG",
            FormatImage::Webp => "WebP",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Reglages {
    /// Par action, les raccourcis voulus, du préféré au moins bon.
    pub raccourcis: BTreeMap<Action, Vec<String>>,
    pub impr_ecran: Action,
    pub win_maj_s: Option<Action>,
    pub copier: bool,
    pub enregistrer: bool,
    pub format: FormatImage,
    pub editeur: bool,
    pub son: bool,
    pub vignette: bool,
    pub vignette_duree: u32,
    pub coin: Coin,
    pub retard: u32,
    pub pointeur: bool,
    pub masquer_icones: bool,
    pub film_60: bool,
    pub film_son: bool,
    pub film_clics: bool,
    pub film_dossier: Option<PathBuf>,
    pub gardes: u32,
    pub demarrage: bool,
    pub dossier: Option<PathBuf>,
    pub nom: String,
    pub mouvement: Mouvement,
    pub allure: Allure,
    /// L'objet lu, avec ce que cette version ne connaît pas.
    brut: Map<String, Value>,
}

pub fn raccourci_defaut(a: Action) -> &'static str {
    match a {
        Action::Zone => "Ctrl+Maj+1",
        Action::PleinEcran => "Ctrl+Maj+2",
        Action::Fenetre => "Ctrl+Maj+3",
        Action::DerniereZone => "Ctrl+Maj+4",
        Action::Defilante => "Ctrl+Maj+5",
        Action::Video => "Ctrl+Maj+6",
        Action::Gif => "Ctrl+Maj+7",
        Action::Pipette => "Ctrl+Maj+C",
        Action::Texte => "Ctrl+Maj+T",
        Action::Historique => "Ctrl+Maj+H",
        _ => "",
    }
}

impl Default for Reglages {
    fn default() -> Self {
        Reglages {
            raccourcis: Action::AVEC_RACCOURCI
                .into_iter()
                .map(|a| (a, vec![raccourci_defaut(a).to_string()]))
                .collect(),
            impr_ecran: Action::Zone,
            win_maj_s: None,
            copier: true,
            enregistrer: false,
            format: FormatImage::Png,
            editeur: false,
            son: true,
            vignette: true,
            vignette_duree: 6,
            coin: Coin::BasGauche,
            retard: 0,
            pointeur: false,
            masquer_icones: false,
            film_60: false,
            film_son: false,
            film_clics: false,
            film_dossier: None,
            gardes: 50,
            demarrage: false,
            dossier: None,
            nom: "BreezyShot {date} à {heure}".into(),
            mouvement: Mouvement::Systeme,
            allure: Allure::Systeme,
            brut: Map::new(),
        }
    }
}

/// Un dossier en entier : un bout de chemin dépendrait de l'endroit d'où l'app se lance.
fn chemin(v: &Value) -> Option<PathBuf> {
    v.as_str().map(PathBuf::from).filter(|c| c.is_absolute())
}

impl Reglages {
    /// Rend aussi vrai si le fichier était illisible en entier (il est alors mis de côté).
    pub fn lire(octets: &[u8]) -> Option<Reglages> {
        let o = octets.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(octets);
        if o.len() > 1 << 20 {
            return None;
        }
        match serde_json::from_slice::<Value>(o) {
            Ok(Value::Object(m)) => Some(Reglages::de(m)),
            _ => None,
        }
    }

    fn de(m: Map<String, Value>) -> Reglages {
        let mut r = Reglages::default();
        let vide = Value::Null;
        let prend = |chemin: &str| -> &Value {
            let mut v: Option<&Value> = None;
            for c in chemin.split('/') {
                v = match v {
                    None => m.get(c),
                    Some(v) => v.get(c),
                };
                if v.is_none() {
                    return &vide;
                }
            }
            v.unwrap_or(&vide)
        };
        let oui = |c: &str, d: bool| prend(c).as_bool().unwrap_or(d);
        let nombre = |c: &str, max: u32, d: u32| {
            prend(c)
                .as_f64()
                .filter(|n| *n >= 0.0 && *n <= max as f64)
                .map(|n| n as u32)
                .unwrap_or(d)
        };
        let action = |v: &Value| v.as_str().and_then(Action::de_cle);

        // Avant la 0.8, « Impr. écran » était un raccourci comme un autre.
        let impr = Combi::lire("ImprEcran");
        let mut herite = None;
        let lus = prend("raccourcis").as_object();
        for a in Action::AVEC_RACCOURCI {
            let l = lus.and_then(|o| o.get(a.cle())).and_then(Value::as_array);
            let Some(l) = l else { continue };
            let mut l: Vec<String> = l
                .iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect();
            if l.iter().any(|t| Combi::lire(t) == impr) {
                herite = herite.or(Some(a));
                l.retain(|t| Combi::lire(t) != impr);
            }
            r.raccourcis.insert(a, l);
        }
        // Une action arrivée depuis ne prend pas un raccourci déjà donné à une autre.
        for a in Action::AVEC_RACCOURCI {
            if lus.is_some_and(|o| !o.contains_key(a.cle())) {
                let d = Combi::lire(raccourci_defaut(a));
                let pris = r
                    .raccourcis
                    .iter()
                    .any(|(b, l)| *b != a && l.iter().any(|t| Combi::lire(t) == d));
                if pris {
                    r.raccourcis.insert(a, Vec::new());
                }
            }
        }
        r.impr_ecran = action(prend("impr_ecran_ouvre"))
            .or(herite)
            .unwrap_or(r.impr_ecran);
        r.win_maj_s = action(prend("win_maj_s_ouvre"));
        r.copier = oui("copier_apres_capture", true);
        r.enregistrer = oui("enregistrer_apres_capture", false);
        r.format = FormatImage::de(prend("format_image")).unwrap_or(r.format);
        r.editeur = oui("editeur_apres_capture", false);
        r.son = oui("son_capture", true);
        r.vignette = oui("vignette/afficher", true);
        r.vignette_duree = nombre("vignette/duree_s", 60, 6);
        r.coin = Coin::de(prend("vignette/coin")).unwrap_or(r.coin);
        r.retard = nombre("capture/retardateur_s", 10, 0);
        r.pointeur = oui("capture/pointeur", false);
        r.masquer_icones = oui("capture/masquer_icones_bureau", false);
        r.film_60 = nombre("film/fluidite", 60, 30) >= 60;
        r.film_son = oui("film/son_systeme", false);
        r.film_clics = oui("film/clics_visibles", false);
        r.film_dossier = chemin(prend("film/dossier"));
        r.gardes = nombre("historique/gardes", 200, 50);
        r.demarrage = oui("demarrer_avec_systeme", false);
        r.dossier = chemin(prend("dossier_enregistrement"));
        if let Some(t) = prend("modele_nom").as_str() {
            if !t.trim().is_empty() && t.chars().count() <= NOM_MAX {
                r.nom = t.to_string();
            }
        }
        r.mouvement = Mouvement::de(prend("animations")).unwrap_or(r.mouvement);
        r.allure = Allure::de(prend("theme")).unwrap_or(r.allure);
        r.assure_une_sortie();
        r.brut = m;
        r
    }

    /// Une capture doit aller quelque part : copie, fichier, vignette ou éditeur.
    pub fn assure_une_sortie(&mut self) {
        if !(self.copier || self.enregistrer || self.vignette || self.editeur) {
            self.copier = true;
        }
    }

    pub fn ecrire(&self) -> Vec<u8> {
        fn pose(m: &mut Map<String, Value>, chemin: &str, v: Value) {
            match chemin.split_once('/') {
                None => {
                    m.insert(chemin.into(), v);
                }
                Some((tete, reste)) => {
                    let o = m.entry(tete).or_insert_with(|| json!({}));
                    if !o.is_object() {
                        *o = json!({});
                    }
                    if let Value::Object(o) = o {
                        pose(o, reste, v);
                    }
                }
            }
        }
        let mut m = self.brut.clone();
        let texte = |c: &Option<PathBuf>| match c {
            Some(c) => Value::String(c.to_string_lossy().into_owned()),
            None => Value::Null,
        };
        let version = m
            .get("version")
            .and_then(Value::as_u64)
            .unwrap_or(0)
            .max(VERSION);
        for (a, l) in &self.raccourcis {
            pose(&mut m, &format!("raccourcis/{}", a.cle()), json!(l));
        }
        for (c, v) in [
            ("version", json!(version)),
            ("impr_ecran_ouvre", json!(self.impr_ecran.cle())),
            (
                "win_maj_s_ouvre",
                self.win_maj_s
                    .map(|a| json!(a.cle()))
                    .unwrap_or(Value::Null),
            ),
            ("copier_apres_capture", json!(self.copier)),
            ("enregistrer_apres_capture", json!(self.enregistrer)),
            ("format_image", json!(self.format.cle())),
            ("editeur_apres_capture", json!(self.editeur)),
            ("son_capture", json!(self.son)),
            ("vignette/afficher", json!(self.vignette)),
            ("vignette/duree_s", json!(self.vignette_duree)),
            ("vignette/coin", json!(self.coin.cle())),
            ("capture/retardateur_s", json!(self.retard)),
            ("capture/pointeur", json!(self.pointeur)),
            ("capture/masquer_icones_bureau", json!(self.masquer_icones)),
            ("film/fluidite", json!(if self.film_60 { 60 } else { 30 })),
            ("film/son_systeme", json!(self.film_son)),
            ("film/clics_visibles", json!(self.film_clics)),
            ("film/dossier", texte(&self.film_dossier)),
            ("historique/gardes", json!(self.gardes)),
            ("demarrer_avec_systeme", json!(self.demarrage)),
            ("dossier_enregistrement", texte(&self.dossier)),
            ("modele_nom", json!(self.nom)),
            ("animations", json!(self.mouvement.cle())),
            ("theme", json!(self.allure.cle())),
        ] {
            pose(&mut m, c, v);
        }
        serde_json::to_vec_pretty(&Value::Object(m)).unwrap_or_default()
    }

    /// Le raccourci voulu par une action : le premier de sa liste qui se lit.
    pub fn voulus(&self, a: Action) -> Vec<Combi> {
        self.raccourcis
            .get(&a)
            .map(|l| {
                l.iter()
                    .filter_map(|t| Combi::lire(t))
                    .filter(|c| c.verifie().is_ok())
                    .collect()
            })
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aller_retour_et_cles_inconnues() {
        let mut r = Reglages::lire(
            br#"{"version":14,"futur":{"a":1},"vignette":{"rebond":3},"theme":"sombre"}"#,
        )
        .unwrap();
        assert_eq!(r.allure, Allure::Sombre);
        r.vignette_duree = 20;
        r.dossier = Some(std::env::temp_dir());
        let lu = Reglages::lire(&r.ecrire()).unwrap();
        assert_eq!(
            (lu.vignette_duree, lu.allure, lu.dossier.clone()),
            (20, Allure::Sombre, r.dossier.clone())
        );
        assert_eq!(lu.brut["futur"]["a"], 1);
        assert_eq!(lu.brut["vignette"]["rebond"], 3);
        assert_eq!(lu.brut["version"], 14);
        assert_eq!(lu.ecrire(), r.ecrire());
    }

    #[test]
    fn un_bout_de_chemin_n_est_pas_un_dossier() {
        for t in ["Captures", "", " ", "../ici"] {
            let o = json!({"dossier_enregistrement": t, "film": {"dossier": t}});
            let r = Reglages::lire(o.to_string().as_bytes()).unwrap();
            assert_eq!((r.dossier, r.film_dossier), (None, None), "{t:?}");
        }
    }

    #[test]
    fn une_valeur_fausse_n_emporte_pas_les_autres() {
        let r = Reglages::lire(
            br#"{"vignette":{"duree_s":-4,"coin":"milieu","afficher":false},"copier_apres_capture":"oui","modele_nom":"  ","historique":{"gardes":9999},"son_capture":false}"#,
        )
        .unwrap();
        let d = Reglages::default();
        assert_eq!(
            (r.vignette_duree, r.coin, r.nom.as_str(), r.gardes),
            (6, d.coin, d.nom.as_str(), 50)
        );
        assert!(r.copier && !r.vignette && !r.son);
        for t in ["", "[]", "{", "\"a\""] {
            assert!(Reglages::lire(t.as_bytes()).is_none());
        }
    }

    #[test]
    fn un_fichier_de_la_0_4_garde_ses_choix() {
        let r = Reglages::lire(
            r#"{"version":3,"raccourcis":{"zone":["Ctrl+Maj+1"],"plein_ecran":["ImprEcran","Ctrl+Maj+2"],"fenetre":["Ctrl+Maj+H"],"derniere_zone":[]},"copier_apres_capture":false,"enregistrer_apres_capture":false,"vignette":{"afficher":false}}"#
                .as_bytes(),
        )
        .unwrap();
        assert_eq!(r.impr_ecran, Action::PleinEcran);
        assert_eq!(r.raccourcis[&Action::PleinEcran], ["Ctrl+Maj+2"]);
        assert!(
            r.raccourcis[&Action::Historique].is_empty(),
            "déjà donné à Fenêtre"
        );
        assert!(r.raccourcis[&Action::DerniereZone].is_empty());
        assert_eq!(r.raccourcis[&Action::Texte], ["Ctrl+Maj+T"]);
        assert!(r.copier, "une sortie au moins");
    }
}
