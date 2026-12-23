//! Dossiers de l'app, noms de fichiers, écriture sûre, captures gardées.

use super::temps::{self, Date};
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};

/// Où vit l'app. Les essais redirigent tout sous un seul dossier.
#[derive(Clone, Debug, Default)]
pub struct Dossiers {
    pub reglages: PathBuf,
    pub local: PathBuf,
    pub images: PathBuf,
    pub temp: PathBuf,
}

impl Dossiers {
    pub fn fichier_reglages(&self) -> PathBuf {
        self.reglages.join("reglages.json")
    }
    pub fn fichier_licence(&self) -> PathBuf {
        self.reglages.join("licence.txt")
    }
    pub fn recents(&self) -> PathBuf {
        self.local.join("Recents")
    }
    pub fn apercus(&self) -> PathBuf {
        self.local.join("Apercus")
    }
    pub fn films(&self) -> PathBuf {
        self.local.join("Films")
    }
    pub fn journal(&self) -> PathBuf {
        self.local.join("Journal")
    }
}

/// Écrit à côté puis renomme : jamais de fichier à moitié écrit.
pub fn remplace(chemin: &Path, octets: &[u8]) -> io::Result<()> {
    if let Some(d) = chemin.parent() {
        fs::create_dir_all(d)?;
    }
    let mut nom = chemin.file_name().unwrap_or_default().to_os_string();
    nom.push(".tmp");
    let tmp = chemin.with_file_name(nom);
    let r = (|| {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(octets)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, chemin)
    })();
    if r.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    r
}

/// Écrit sous un nom libre (« nom.png », « nom (2).png »…) sans jamais rien écraser.
pub fn ecrit_libre(dossier: &Path, nom: &str, ext: &str, octets: &[u8]) -> Result<PathBuf, String> {
    let (mut f, chemin) = cree_libre(dossier, nom, ext)?;
    if let Err(e) = f.write_all(octets).and_then(|()| f.flush()) {
        drop(f);
        let _ = fs::remove_file(&chemin);
        return Err(cause(&e, dossier));
    }
    Ok(chemin)
}

pub fn cree_libre(dossier: &Path, nom: &str, ext: &str) -> Result<(fs::File, PathBuf), String> {
    fs::create_dir_all(dossier).map_err(|e| cause(&e, dossier))?;
    for n in 1..10_000 {
        let c = if n == 1 {
            dossier.join(format!("{nom}.{ext}"))
        } else {
            dossier.join(format!("{nom} ({n}).{ext}"))
        };
        match fs::OpenOptions::new().write(true).create_new(true).open(&c) {
            Ok(f) => return Ok((f, c)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(cause(&e, dossier)),
        }
    }
    Err("Trop de fichiers portent ce nom.".into())
}

/// Phrase courte pour le bandeau d'erreur.
pub fn cause(e: &io::Error, dossier: &Path) -> String {
    let ou = affiche(dossier);
    match e.kind() {
        io::ErrorKind::NotFound => format!("Le dossier {ou} est introuvable."),
        io::ErrorKind::PermissionDenied => format!("Windows refuse l'accès au dossier {ou}."),
        io::ErrorKind::StorageFull => "Le disque est plein.".into(),
        _ => match e.raw_os_error() {
            Some(112 | 39) => "Le disque est plein.".into(),
            Some(32 | 33) => "Le fichier est ouvert dans une autre application.".into(),
            Some(3 | 15 | 21 | 53 | 67) => format!("Le dossier {ou} est introuvable."),
            _ => format!("Le dossier {ou} n'accepte pas le fichier."),
        },
    }
}

/// « Images › BreezyShot » : les deux derniers dossiers.
pub fn affiche(d: &Path) -> String {
    let p: Vec<String> = d
        .components()
        .filter_map(|c| match c {
            Component::Normal(p) => Some(p.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();
    let nom = |t: &str| {
        if t == "Pictures" {
            "Images".to_string()
        } else {
            t.to_string()
        }
    };
    match p.len() {
        0 => d.to_string_lossy().into_owned(),
        n => p[n.saturating_sub(2)..]
            .iter()
            .map(|t| nom(t))
            .collect::<Vec<_>>()
            .join(" › "),
    }
}

const RESERVES: [&str; 6] = ["CON", "PRN", "AUX", "NUL", "COM", "LPT"];

/// Nom sans extension, d'après le modèle : « BreezyShot {date} à {heure} ».
pub fn nom(modele: &str, d: &Date) -> String {
    let t = modele
        .replace("{date}", &d.texte_jour())
        .replace("{heure}", &d.texte_heure());
    let mut t: String = t
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                '-'
            } else {
                c
            }
        })
        .take(120)
        .collect();
    while t.len() > 200 {
        t.pop();
    }
    let t = t.trim_start().trim_end_matches([' ', '.']).to_string();
    let tige = t
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    let reserve = RESERVES.iter().any(|r| {
        tige.strip_prefix(r).is_some_and(|q| {
            q.is_empty()
                || (r.len() == 3
                    && "CL".contains(&r[..1])
                    && q.chars().count() == 1
                    && !q.starts_with(|c: char| c.is_alphabetic()))
        })
    });
    if t.is_empty() || reserve {
        format!("BreezyShot {} {}", d.texte_jour(), d.texte_heure())
    } else {
        t
    }
}

// ------------------------------------------------------------ captures gardées

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recent {
    pub nom: String,
    pub ms: i64,
    pub l: u32,
    pub h: u32,
}

/// Un fichier que l'app a écrit : `20261222-234501-123.png`, ou `…_2.png`.
fn cle(nom: &str) -> Option<(i64, u32)> {
    let t = nom.strip_suffix(".png")?;
    let d = Date::lire_recent(t.get(..19)?)?;
    let n = match &t[19..] {
        "" => 1,
        r => r
            .strip_prefix('_')
            .filter(|r| r.bytes().all(|c| c.is_ascii_digit()))
            .and_then(|r| r.parse().ok())?,
    };
    Some((d.en_ms(), n))
}

/// Taille d'un PNG d'après son en-tête, sans le décoder.
pub fn taille_png(c: &Path) -> Option<(u32, u32)> {
    let mut t = [0u8; 24];
    fs::File::open(c).ok()?.read_exact(&mut t).ok()?;
    super::formats::taille_png(&t)
}

fn noms(dossier: &Path) -> Vec<(i64, u32, String)> {
    let mut v: Vec<_> = fs::read_dir(dossier)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| e.file_name().into_string().ok())
        .filter_map(|n| cle(&n).map(|(ms, k)| (ms, k, n)))
        .collect();
    v.sort_by_key(|x| std::cmp::Reverse((x.0, x.1)));
    v
}

/// Les captures gardées, de la plus récente à la plus ancienne.
pub fn recents(d: &Dossiers) -> Vec<Recent> {
    noms(&d.recents())
        .into_iter()
        .filter_map(|(ms, _, nom)| {
            let (l, h) = taille_png(&d.recents().join(&nom))?;
            Some(Recent { nom, ms, l, h })
        })
        .collect()
}

/// Range une capture, puis efface les plus anciennes au-delà de `gardes`.
pub fn garde(d: &Dossiers, png: &[u8], gardes: usize) -> Result<PathBuf, String> {
    let base = Date::de_ms(temps::maintenant()).nom_recent();
    let dossier = d.recents();
    fs::create_dir_all(&dossier).map_err(|e| cause(&e, &dossier))?;
    let mut n = 1;
    let chemin = loop {
        let c = dossier.join(if n == 1 {
            format!("{base}.png")
        } else {
            format!("{base}_{n}.png")
        });
        match fs::OpenOptions::new().write(true).create_new(true).open(&c) {
            Ok(mut f) => {
                if let Err(e) = f.write_all(png) {
                    drop(f);
                    let _ = fs::remove_file(&c);
                    return Err(cause(&e, &dossier));
                }
                break c;
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists && n < 1000 => n += 1,
            Err(e) => return Err(cause(&e, &dossier)),
        }
    };
    taille_recents(d, gardes.max(1));
    Ok(chemin)
}

pub fn taille_recents(d: &Dossiers, gardes: usize) {
    for (_, _, nom) in noms(&d.recents()).into_iter().skip(gardes) {
        efface_recent(d, &nom).ok();
    }
    // Aperçus sans capture.
    let vus: std::collections::HashSet<String> =
        noms(&d.recents()).into_iter().map(|x| x.2).collect();
    for (_, _, nom) in noms(&d.apercus()) {
        if !vus.contains(&nom) {
            let _ = fs::remove_file(d.apercus().join(nom));
        }
    }
}

pub fn efface_recent(d: &Dossiers, nom: &str) -> io::Result<()> {
    if cle(nom).is_none() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let _ = fs::remove_file(d.apercus().join(nom));
    match fs::remove_file(d.recents().join(nom)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

#[cfg(test)]
pub fn essai(nom: &str) -> Dossiers {
    let d = std::env::temp_dir().join(format!("breezyshot-essai-{nom}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    Dossiers {
        reglages: d.join("reglages"),
        local: d.join("local"),
        images: d.join("images"),
        temp: d.join("temp"),
    }
}

/// « 0.10.2 » ; ces nombres se comparent comme des versions.
pub fn version(t: &str) -> Option<[u32; 3]> {
    let v: Option<Vec<u32>> = t.trim().split('.').map(|n| n.parse().ok()).collect();
    v?.try_into().ok()
}

#[cfg(test)]
mod tests {
    #[test]
    fn les_versions_se_comparent() {
        assert!(version("0.10.0") > version("0.9.2") && version("1.0.0") > version("0.99.9"));
        for t in [
            "",
            "0.3",
            "0.3.0.1",
            "0.3.0-essai",
            "v0.3.0",
            "0..1",
            "a.b.c",
        ] {
            assert_eq!(version(t), None, "{t}");
        }
    }

    use super::*;

    #[test]
    fn les_noms_sont_acceptes_par_windows() {
        let d = Date {
            an: 2026,
            mois: 12,
            jour: 23,
            h: 7,
            mi: 5,
            s: 9,
            ms: 0,
        };
        assert_eq!(
            nom("BreezyShot {date} à {heure}", &d),
            "BreezyShot 2026-12-23 à 07.05.09"
        );
        assert_eq!(nom("a/b:c*?\"<>|\\ . ", &d), "a-b-c-------");
        let repli = "BreezyShot 2026-12-23 07.05.09";
        for m in ["", " . ", "con", "NUL.txt", "com1", "LPT9.a", "COM²"] {
            assert_eq!(nom(m, &d), repli, "{m}");
        }
        for m in ["comète", "console", "com12", "aux1"] {
            assert_eq!(nom(m, &d), m);
        }
        assert!(nom(&"é".repeat(300), &d).len() <= 200);
    }

    #[test]
    fn rien_n_est_ecrase() {
        let d = essai("libre");
        let a = ecrit_libre(&d.images, "x", "png", b"1").unwrap();
        let b = ecrit_libre(&d.images, "x", "png", b"2").unwrap();
        assert_eq!(b.file_name().unwrap(), "x (2).png");
        assert_eq!(
            (fs::read(a).unwrap(), fs::read(b).unwrap()),
            (b"1".to_vec(), b"2".to_vec())
        );
        remplace(&d.fichier_reglages(), b"a").unwrap();
        remplace(&d.fichier_reglages(), b"b").unwrap();
        assert_eq!(fs::read(d.fichier_reglages()).unwrap(), b"b");
        assert_eq!(fs::read_dir(&d.reglages).unwrap().count(), 1);
        fs::remove_dir_all(d.images.parent().unwrap()).unwrap();
    }

    #[test]
    fn les_plus_anciennes_partent() {
        let d = essai("recents");
        let png = crate::modele::formats::png(
            &crate::pixels::Pixels::uni(4, 3, crate::couleur::BLANC),
            true,
        );
        fs::create_dir_all(d.recents()).unwrap();
        for n in [
            "20250101-000000-000.png",
            "20250101-000000-000_2.png",
            "20240101-000000-000.png",
        ] {
            fs::write(d.recents().join(n), &png).unwrap();
        }
        fs::write(d.recents().join("photo de vacances.png"), &png).unwrap();
        garde(&d, &png, 3).unwrap();
        let l = recents(&d);
        assert_eq!(l.len(), 3);
        assert_eq!(
            (l[1].nom.as_str(), l[1].l, l[1].h),
            ("20250101-000000-000_2.png", 4, 3)
        );
        assert!(
            d.recents().join("photo de vacances.png").exists(),
            "jamais touché"
        );
        assert!(!d.recents().join("20240101-000000-000.png").exists());
        assert!(efface_recent(&d, "../reglages.json").is_err());
        fs::remove_dir_all(d.images.parent().unwrap()).unwrap();
    }

    #[test]
    fn les_dossiers_se_disent_court() {
        assert_eq!(
            affiche(Path::new("/c/Users/x/Pictures/BreezyShot")),
            "Images › BreezyShot"
        );
        assert_eq!(affiche(Path::new("/d")), "d");
    }
}
