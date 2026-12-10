//! Constat 05 : la mise à jour écrase `breezyshot.exe` (étape Copie, `sys::remplacer`)
//! avant de vérifier la copie (étape Vérification, `sys::identiques`), sans retour arrière.
//!
//! Test de LECTURE DU SOURCE (absence structurelle) : `installer` (application/
//! installateur.rs) ne s'exécute qu'avec une vraie `AppHandle` et une copie altérée par le
//! disque ne se provoque pas. On reconstitue l'ordre réel des appels : l'ordre des étapes
//! est la vraie constante `ETAPES` ; pour chaque étape, les appels du bras `Etape::…` du
//! `match` d'`installer`, en dépliant les fonctions du même fichier qu'il appelle
//! (`copier`, `inscrire`…). Attendu (le contrat écrit sur `NOM_NOUVEAU` : « Copie en cours,
//! renommée en `NOM_EXE` une fois vérifiée ») : `identiques` est appelé avant `remplacer`.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use breezyshot::installation::emplacements::NOM_NOUVEAU;
use breezyshot::installation::parcours::ETAPES;
use syn::visit::{self, Visit};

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

/// Les bras `Etape::X => …` des `match` visités : (X, appels du bras).
#[derive(Default)]
struct Bras {
    bras: Vec<(String, Vec<String>)>,
}

impl<'ast> Visit<'ast> for Bras {
    fn visit_expr_match(&mut self, m: &'ast syn::ExprMatch) {
        for arm in &m.arms {
            if let syn::Pat::Path(p) = &arm.pat {
                let segments: Vec<String> = p
                    .path
                    .segments
                    .iter()
                    .map(|s| s.ident.to_string())
                    .collect();
                if segments.len() == 2 && segments[0] == "Etape" {
                    let mut a = Appels::default();
                    a.visit_expr(&arm.body);
                    self.bras.push((segments[1].clone(), a.noms));
                }
            }
        }
        visit::visit_expr_match(self, m);
    }
}

/// Déplie les appels aux fonctions du même fichier (profondeur bornée).
fn deplier(
    noms: &[String],
    fonctions: &HashMap<String, Vec<String>>,
    profondeur: u32,
) -> Vec<String> {
    let mut sortie = Vec::new();
    for n in noms {
        sortie.push(n.clone());
        if profondeur > 0 {
            if let Some(dedans) = fonctions.get(n) {
                sortie.extend(deplier(dedans, fonctions, profondeur - 1));
            }
        }
    }
    sortie
}

#[test]
#[ignore = "constat de relecture : échoue tant que le défaut existe (workflow verif-constats)"]
fn constat_05_copie_verifiee_avant_d_ecraser_l_exe_installe() {
    let chemin = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/application/installateur.rs");
    let texte = fs::read_to_string(&chemin).unwrap();
    let fichier = syn::parse_file(&texte).unwrap();
    let mut fonctions: HashMap<String, Vec<String>> = HashMap::new();
    let mut installer = None;
    for item in &fichier.items {
        if let syn::Item::Fn(f) = item {
            let mut a = Appels::default();
            a.visit_block(&f.block);
            fonctions.insert(f.sig.ident.to_string(), a.noms);
            if f.sig.ident == "installer" {
                installer = Some(f);
            }
        }
    }
    let installer = installer.expect("harnais : fonction installer introuvable");
    let mut b = Bras::default();
    b.visit_block(&installer.block);

    // L'ordre réel : les étapes de `ETAPES`, chacune avec les appels de son bras.
    let mut suite: Vec<(String, String)> = Vec::new();
    for etape in ETAPES {
        let nom = format!("{etape:?}");
        let (_, appels) =
            b.bras.iter().find(|(n, _)| *n == nom).unwrap_or_else(|| {
                panic!("harnais : bras Etape::{nom} introuvable dans installer")
            });
        for appel in deplier(appels, &fonctions, 3) {
            suite.push((nom.clone(), appel));
        }
    }
    let premier = |quoi: &str| suite.iter().position(|(_, a)| a == quoi);
    let remplacer = premier("remplacer").expect("harnais : remplacer n'est plus appelé");
    let identiques = premier("identiques").expect("harnais : identiques n'est plus appelé");
    assert!(
        identiques < remplacer,
        "l'exe installé est remplacé (étape {}, sys::remplacer de {NOM_NOUVEAU}) avant que la \
         copie ne soit vérifiée (étape {}, sys::identiques) : une copie altérée détruit \
         l'installation qui marchait",
        suite[remplacer].0,
        suite[identiques].0
    );
}
