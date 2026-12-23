//! Du texte lu dans une image : mise en ordre des lignes, et sens d'un code QR.

use crate::app::types::{LigneLue, Mot};
use crate::geo::RectPx;

/// Les lignes l'une sous l'autre ; un interligne plus grand fait un paragraphe.
pub fn assemble(l: &[LigneLue]) -> String {
    let mut t = String::new();
    let mut avant: Option<(i32, i32)> = None;
    for ligne in l {
        let Some((haut, bas)) = bornes(&ligne.mots) else {
            continue;
        };
        if let Some((_, fin)) = avant {
            t.push('\n');
            if haut - fin > (bas - haut) * 9 / 10 {
                t.push('\n');
            }
        }
        t.push_str(&joint(&ligne.mots));
        avant = Some((haut, bas));
    }
    t
}

fn bornes(m: &[Mot]) -> Option<(i32, i32)> {
    let haut = m.iter().map(|m| m.r.y).min()?;
    Some((haut, m.iter().map(|m| m.r.bas()).max()?))
}

/// Une écriture sans espaces ne se coupe pas entre deux mots.
fn joint(m: &[Mot]) -> String {
    let mut t = String::new();
    for x in m {
        let colle =
            t.chars().last().is_some_and(serre) && x.texte.chars().next().is_some_and(serre);
        if !t.is_empty() && !colle {
            t.push(' ');
        }
        t.push_str(&x.texte);
    }
    t
}
fn serre(c: char) -> bool {
    matches!(c as u32, 0x3000..=0x30FF | 0x3400..=0x9FFF | 0xF900..=0xFAFF | 0xFF00..=0xFFEF)
}

/// Un seul mot après l'autre, dans l'ordre de lecture : ce qui est choisi à la souris.
pub fn choisi(l: &[LigneLue], de: usize, a: usize) -> String {
    let (de, a) = (de.min(a), de.max(a));
    let mut n = 0;
    let v: Vec<LigneLue> = l
        .iter()
        .map(|ligne| LigneLue {
            mots: ligne
                .mots
                .iter()
                .filter(|_| {
                    n += 1;
                    (de..=a).contains(&(n - 1))
                })
                .cloned()
                .collect(),
        })
        .collect();
    assemble(&v)
}

/// Un code plus petit que cette part de la zone n'est pas ce que l'on voulait lire.
const PART_MIN: f32 = 0.1;

/// Le code que la zone montre : le seul, et assez grand. Sinon, c'est le texte qui compte.
pub fn code_voulu(codes: &[(String, RectPx)], zone: (i32, i32)) -> Option<&str> {
    let [(t, r)] = codes else { return None };
    let part = (r.l as f32 * r.h as f32) / (zone.0 as f32 * zone.1 as f32).max(1.0);
    (part >= PART_MIN).then_some(t.as_str())
}

#[derive(Clone, Debug, PartialEq)]
pub enum Code {
    /// Un lien que l'on peut ouvrir d'un clic, et le site où il mène.
    Lien {
        lien: String,
        site: String,
    },
    /// Mot de passe d'un réseau, ou son nom s'il est ouvert.
    Wifi {
        nom: String,
        passe: Option<String>,
    },
    Texte(String),
}

pub fn code(t: &str) -> Code {
    let t = t.trim();
    if let Some(r) = t.strip_prefix("WIFI:").or(t.strip_prefix("wifi:")) {
        let (mut nom, mut passe, mut ouvert) = (String::new(), String::new(), false);
        for (cle, v) in champs(r) {
            match cle.as_str() {
                "S" => nom = v,
                "P" => passe = v,
                "T" => ouvert = v.eq_ignore_ascii_case("nopass"),
                _ => {}
            }
        }
        if !nom.is_empty() || !passe.is_empty() {
            return Code::Wifi {
                nom,
                passe: (!passe.is_empty() && !ouvert).then_some(passe),
            };
        }
    }
    match site(t) {
        Some(site) => Code::Lien {
            lien: t.into(),
            site,
        },
        None => Code::Texte(t.into()),
    }
}

/// Le site d'un lien sûr. Aucun si ce n'est pas un lien, ou s'il peut tromper l'œil : un
/// identifiant devant le nom (`https://banque.fr@ailleurs.com`), des lettres qui en imitent
/// d'autres, une adresse en chiffres écrite de travers, ou qui mène à ce PC.
fn site(t: &str) -> Option<String> {
    const LONG: usize = 2048;
    let visible = |b: u8| (0x21..=0x7e).contains(&b) && !b"\"<>^|{}`\\".contains(&b);
    if t.len() > LONG || !t.bytes().all(visible) {
        return None;
    }
    let bas = t.to_ascii_lowercase();
    let reste = bas
        .strip_prefix("https://")
        .or(bas.strip_prefix("http://"))?;
    let nom = reste.split(['/', '?', '#']).next()?;
    let (hote, port) = nom.split_once(':').unwrap_or((nom, "443"));
    let port = port.bytes().all(|b| b.is_ascii_digit()) && port.parse().is_ok_and(|p: u16| p > 0);
    (port && hote_sur(hote)).then(|| nom.to_string())
}

fn hote_sur(h: &str) -> bool {
    let etiquette = |e: &str| {
        !e.is_empty()
            && !e.starts_with('-')
            && !e.ends_with('-')
            && e.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    };
    let morceaux: Vec<&str> = h.split('.').collect();
    let dernier = morceaux[morceaux.len() - 1];
    if !morceaux.iter().all(|e| etiquette(e)) || dernier == "localhost" {
        return false;
    }
    if !dernier.starts_with(|c: char| c.is_ascii_digit()) {
        return true;
    }
    // Quatre nombres, écrits comme on les lit.
    let nombres: Vec<u8> = morceaux
        .iter()
        .filter(|m| m.len() == 1 || !m.starts_with('0'))
        .filter_map(|m| m.parse().ok())
        .collect();
    morceaux.len() == 4 && nombres.len() == 4 && nombres[0] != 127 && nombres != [0; 4]
}

/// « T:WPA;S:nom;P:mot;; » : un antislash protège « ; », « , », « : » et lui-même.
fn champs(t: &str) -> Vec<(String, String)> {
    let mut v = Vec::new();
    let (mut cle, mut val, mut dans, mut echappe) = (String::new(), String::new(), false, false);
    for c in t.chars() {
        let cible = if dans { &mut val } else { &mut cle };
        match c {
            _ if echappe => {
                cible.push(c);
                echappe = false;
            }
            '\\' => echappe = true,
            ':' if !dans => dans = true,
            ';' => {
                if dans {
                    let brut = std::mem::take(&mut val);
                    let nu = brut
                        .strip_prefix('"')
                        .and_then(|b| b.strip_suffix('"'))
                        .map(str::to_string);
                    v.push((
                        std::mem::take(&mut cle).to_ascii_uppercase(),
                        nu.unwrap_or(brut),
                    ));
                }
                cle.clear();
                dans = false;
            }
            c => cible.push(c),
        }
    }
    if dans && !val.is_empty() {
        v.push((cle.to_ascii_uppercase(), val));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::rect_px;

    fn ligne(y: i32, t: &str) -> LigneLue {
        let mots = t
            .split(' ')
            .enumerate()
            .map(|(i, m)| Mot {
                texte: m.into(),
                r: rect_px(i as i32 * 50, y, 40, 20),
            })
            .collect();
        LigneLue { mots }
    }

    #[test]
    fn les_lignes_et_les_paragraphes() {
        let l = [
            ligne(0, "Bonjour à tous"),
            ligne(28, "la suite"),
            ligne(90, "Un autre"),
        ];
        assert_eq!(assemble(&l), "Bonjour à tous\nla suite\n\nUn autre");
        assert_eq!(choisi(&l, 3, 1), "à tous\nla");
        assert_eq!(assemble(&[ligne(0, "日本 語")]), "日本語");
    }

    #[test]
    fn les_codes_qr() {
        let mene = |t: &str| match code(t) {
            Code::Lien { site, .. } => Some(site),
            _ => None,
        };
        for (t, site) in [
            ("https://exemple.fr/a?b=1", Some("exemple.fr")),
            ("HTTP://Exemple.FR:8080", Some("exemple.fr:8080")),
            ("https://192.168.1.10/x", Some("192.168.1.10")),
            ("https://banque.fr@ailleurs.com", None),
            ("https://bаnque.fr", None),
            ("http://localhost/x", None),
            ("http://127.0.0.1", None),
            ("http://0x7f.1", None),
            ("http://017.0.0.1", None),
            ("http://3232235777", None),
            ("https://exemple.fr:0", None),
            ("https://exemple.fr:1:2", None),
            ("https://", None),
        ] {
            assert_eq!(mene(t).as_deref(), site, "{t}");
        }
        assert_eq!(
            code("javascript:alert(1)"),
            Code::Texte("javascript:alert(1)".into())
        );
        assert_eq!(code("https://a b"), Code::Texte("https://a b".into()));
        let w = code(r#"WIFI:T:WPA;S:Mon\;Reseau;P:"a\:b";;"#);
        assert_eq!(
            w,
            Code::Wifi {
                nom: "Mon;Reseau".into(),
                passe: Some("a:b".into())
            }
        );
        assert_eq!(
            code("WIFI:T:nopass;S:Café;;"),
            Code::Wifi {
                nom: "Café".into(),
                passe: None
            }
        );
        assert_eq!(code("WIFI:rien"), Code::Texte("WIFI:rien".into()));
    }

    #[test]
    fn un_petit_code_dans_une_page_laisse_lire_le_texte() {
        let c = |t: &str, l| (t.to_string(), rect_px(0, 0, l, l));
        assert_eq!(code_voulu(&[c("a", 100)], (200, 200)), Some("a"));
        assert_eq!(code_voulu(&[c("a", 60)], (200, 200)), None);
        assert_eq!(code_voulu(&[c("a", 100), c("b", 100)], (200, 200)), None);
        assert_eq!(code_voulu(&[], (200, 200)), None);
    }
}
