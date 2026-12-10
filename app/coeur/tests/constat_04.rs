//! Constat 04 (volet Rust) : l'OCR de l'éditeur (bouton « Texte ») et la copie du texte lu
//! ne vérifient pas la licence Pro côté cœur.
//!
//! Test de LECTURE DU SOURCE (absence structurelle) : `exporter_editeur` (`But::Texte`) et
//! `editeur_copier_texte` ne s'exercent qu'avec une vraie `AppHandle` et une
//! `tauri::ipc::Request` (la crate n'active pas `tauri/test`). On lit donc, avec `syn`, les
//! appels faits sur chaque chemin, de la commande jusqu'au fil qui lit ou copie :
//! - export « Texte » : `exporter_editeur` → `geste_texte::lire_export` →
//!   `geste_texte::lancer_lecture` ;
//! - copie : `editeur_copier_texte` → `geste_texte::copier_extrait`.
//!
//! Attendu : sur chacun, un contrôle de la licence en vigueur (`pro`, `texte_construit`,
//! `mode_construit`, `actions_en_vigueur`, `licence_en_vigueur` ou `droits::ouverte`).

use std::fs;
use std::path::Path;

use syn::visit::{self, Visit};

/// Les noms qui disent si la licence ouvre la fonction en ce moment.
const GARDES: &[&str] = &[
    "pro",
    "texte_construit",
    "mode_construit",
    "actions_en_vigueur",
    "licence_en_vigueur",
    "ouverte",
];

/// Les noms des fonctions et méthodes appelées, dans l'ordre du source.
#[derive(Default)]
struct Appels {
    noms: Vec<String>,
}

impl<'ast> Visit<'ast> for Appels {
    fn visit_expr_call(&mut self, c: &'ast syn::ExprCall) {
        if let syn::Expr::Path(p) = &*c.func {
            if let Some(s) = p.path.segments.last() {
                self.noms.push(s.ident.to_string());
            }
        }
        visit::visit_expr_call(self, c);
    }

    fn visit_expr_method_call(&mut self, m: &'ast syn::ExprMethodCall) {
        self.noms.push(m.method.to_string());
        visit::visit_expr_method_call(self, m);
    }
}

/// Les appels de la fonction libre `nom` de `src/<relatif>`.
fn appels(relatif: &str, nom: &str) -> Vec<String> {
    let chemin = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join(relatif);
    let texte = fs::read_to_string(&chemin).unwrap_or_else(|e| panic!("{}: {e}", chemin.display()));
    let fichier = syn::parse_file(&texte).unwrap_or_else(|e| panic!("{}: {e}", chemin.display()));
    let fonction = fichier
        .items
        .iter()
        .find_map(|i| match i {
            syn::Item::Fn(f) if f.sig.ident == nom => Some(f),
            _ => None,
        })
        .unwrap_or_else(|| panic!("harnais : fonction {nom} introuvable dans {relatif}"));
    let mut a = Appels::default();
    a.visit_block(&fonction.block);
    a.noms
}

fn gardes(noms: &[String]) -> Vec<&String> {
    noms.iter()
        .filter(|n| GARDES.contains(&n.as_str()))
        .collect()
}

#[test]
#[ignore = "constat de relecture : échoue tant que le défaut existe (workflow verif-constats)"]
fn constat_04_export_texte_de_l_editeur_verifie_la_licence() {
    let export = appels("application/geste_editeur.rs", "exporter_editeur");
    let lire = appels("application/geste_texte.rs", "lire_export");
    let lancer = appels("application/geste_texte.rs", "lancer_lecture");
    // Le chemin lu est bien celui du code.
    assert!(
        export.iter().any(|n| n == "lire_export"),
        "harnais : exporter_editeur n'appelle plus lire_export"
    );
    assert!(
        lire.iter().any(|n| n == "lancer_lecture"),
        "harnais : lire_export n'appelle plus lancer_lecture"
    );
    let mut chemin = export;
    chemin.extend(lire);
    chemin.extend(lancer);
    assert!(
        !gardes(&chemin).is_empty(),
        "exporter_editeur (But::Texte) → lire_export → lancer_lecture : aucun contrôle de la \
         licence (attendu l'un de {GARDES:?})"
    );
}

#[test]
#[ignore = "constat de relecture : échoue tant que le défaut existe (workflow verif-constats)"]
fn constat_04_copie_du_texte_de_l_editeur_verifie_la_licence() {
    let commande = appels("application/fenetre_editeur.rs", "editeur_copier_texte");
    let copie = appels("application/geste_texte.rs", "copier_extrait");
    assert!(
        commande.iter().any(|n| n == "copier_extrait"),
        "harnais : editeur_copier_texte n'appelle plus copier_extrait"
    );
    let mut chemin = commande;
    chemin.extend(copie);
    assert!(
        !gardes(&chemin).is_empty(),
        "editeur_copier_texte → copier_extrait : aucun contrôle de la licence (attendu l'un \
         de {GARDES:?})"
    );
}
