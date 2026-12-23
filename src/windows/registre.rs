//! Registre de Windows : lire et écrire quelques valeurs de l'utilisateur.

use super::large;
use windows::core::PCWSTR;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::*;

pub const MACHINE: HKEY = HKEY_LOCAL_MACHINE;
pub const UTILISATEUR: HKEY = HKEY_CURRENT_USER;

/// Vraie clé de l'utilisateur, ou sa copie dans la racine d'essai.
pub fn a_nous(cle: &str) -> String {
    match super::dossier_essai() {
        Some(d) => {
            let nom = d.file_name().unwrap_or_default().to_string_lossy();
            format!(r"Software\BreezyShot-essais\{nom}\{cle}")
        }
        None => cle.into(),
    }
}

pub fn lit_texte(racine: HKEY, cle: &str, nom: &str) -> Option<String> {
    let (cle, nom) = (large(cle), large(nom));
    let mut n = 0u32;
    unsafe {
        let lit = |p, n: &mut u32| {
            RegGetValueW(
                racine,
                PCWSTR(cle.as_ptr()),
                PCWSTR(nom.as_ptr()),
                RRF_RT_REG_SZ,
                None,
                p,
                Some(n),
            )
        };
        if lit(None, &mut n) != ERROR_SUCCESS || n == 0 {
            return None;
        }
        let mut t = vec![0u16; (n as usize).div_ceil(2) + 1];
        n = (t.len() * 2) as u32;
        if lit(Some(t.as_mut_ptr().cast()), &mut n) != ERROR_SUCCESS {
            return None;
        }
        let fin = t.iter().position(|c| *c == 0).unwrap_or(t.len());
        Some(String::from_utf16_lossy(&t[..fin]))
    }
}

pub fn lit_nombre(racine: HKEY, cle: &str, nom: &str) -> Option<u32> {
    let (cle, nom) = (large(cle), large(nom));
    let (mut v, mut n) = (0u32, 4u32);
    let r = unsafe {
        RegGetValueW(
            racine,
            PCWSTR(cle.as_ptr()),
            PCWSTR(nom.as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut v as *mut u32).cast()),
            Some(&mut n),
        )
    };
    (r == ERROR_SUCCESS).then_some(v)
}

pub fn lit_octets(racine: HKEY, cle: &str, nom: &str) -> Option<Vec<u8>> {
    let (cle, nom) = (large(cle), large(nom));
    let mut o = vec![0u8; 256];
    let mut n = o.len() as u32;
    let r = unsafe {
        RegGetValueW(
            racine,
            PCWSTR(cle.as_ptr()),
            PCWSTR(nom.as_ptr()),
            RRF_RT_REG_BINARY,
            None,
            Some(o.as_mut_ptr().cast()),
            Some(&mut n),
        )
    };
    o.truncate(n as usize);
    (r == ERROR_SUCCESS).then_some(o)
}

fn ecrit(cle: &str, nom: &str, genre: REG_VALUE_TYPE, o: &[u8]) -> bool {
    let (cle, nom) = (large(cle), large(nom));
    unsafe {
        RegSetKeyValueW(
            UTILISATEUR,
            PCWSTR(cle.as_ptr()),
            PCWSTR(nom.as_ptr()),
            genre.0,
            Some(o.as_ptr().cast()),
            o.len() as u32,
        ) == ERROR_SUCCESS
    }
}
pub fn ecrit_texte(cle: &str, nom: &str, v: &str) -> bool {
    let o: Vec<u8> = v
        .encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect();
    ecrit(cle, nom, REG_SZ, &o)
}
#[cfg(test)]
pub fn ecrit_octets(cle: &str, nom: &str, o: &[u8]) -> bool {
    ecrit(cle, nom, REG_BINARY, o)
}
pub fn ecrit_nombre(cle: &str, nom: &str, v: u32) -> bool {
    ecrit(cle, nom, REG_DWORD, &v.to_le_bytes())
}
pub fn efface_valeur(cle: &str, nom: &str) -> bool {
    let (cle, nom) = (large(cle), large(nom));
    unsafe {
        let r = RegDeleteKeyValueW(UTILISATEUR, PCWSTR(cle.as_ptr()), PCWSTR(nom.as_ptr()));
        r == ERROR_SUCCESS || r.0 == 2
    }
}
pub fn efface_cle(cle: &str) -> bool {
    let cle = large(cle);
    unsafe {
        let r = RegDeleteTreeW(UTILISATEUR, PCWSTR(cle.as_ptr()));
        r == ERROR_SUCCESS || r.0 == 2
    }
}
