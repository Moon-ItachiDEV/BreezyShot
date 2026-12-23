//! Journal local : des événements, jamais d'image, de texte lu ni de contenu copié.

use crate::modele::temps::{maintenant, Date};
use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::sync::Mutex;

static FICHIER: Mutex<Option<File>> = Mutex::new(None);
const TAILLE_MAX: u64 = 512 * 1024;

pub fn ouvre(dossier: &Path) {
    let _ = std::fs::create_dir_all(dossier);
    let c = dossier.join("breezyshot.log");
    if std::fs::metadata(&c).is_ok_and(|m| m.len() > TAILLE_MAX) {
        let _ = std::fs::rename(&c, dossier.join("breezyshot.1.log"));
    }
    if let Ok(mut f) = FICHIER.lock() {
        *f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(c)
            .ok();
    }
}

pub fn note(t: &str) {
    if let Ok(mut f) = FICHIER.lock() {
        if let Some(f) = f.as_mut() {
            let d = Date::de_ms(maintenant());
            let _ = writeln!(
                f,
                "{} {:02}:{:02}:{:02}.{:03} {t}",
                d.texte_jour(),
                d.h,
                d.mi,
                d.s,
                d.ms
            );
        }
    }
}
