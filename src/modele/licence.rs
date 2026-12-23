//! Licence Pro, vérifiée hors ligne : `BS1.<charge>.<signature>`, signée en Ed25519.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use ed25519_compact::{PublicKey, Signature};

/// Clé publique des licences d'essai. Elle ne sert qu'avant la 1.0.
const CLE_ESSAI: [u8; 32] = [
    0xbc, 0xcc, 0xcf, 0x56, 0x5e, 0x24, 0xd2, 0x63, 0xc9, 0x0f, 0x8f, 0x39, 0x62, 0x33, 0xd0, 0xf1,
    0x5c, 0xe0, 0xd4, 0xc9, 0x44, 0x0f, 0xbc, 0x1d, 0x82, 0xa7, 0x62, 0xe5, 0xf8, 0x7f, 0x86, 0x11,
];
const ESSAIS: bool = avant_1_0(env!("CARGO_PKG_VERSION"));
const CLES: &[[u8; 32]] = if ESSAIS { &[CLE_ESSAI] } else { &[] };
/// Licences retirées de la vente, par identifiant.
const REVOQUEES: &[&str] = &[];
pub const LONGUEUR_MAX: usize = 1000;

const fn avant_1_0(v: &str) -> bool {
    let o = v.as_bytes();
    o.len() >= 2 && o[0] == b'0' && o[1] == b'.'
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Licence {
    pub id: String,
    pub essai: bool,
}

pub fn verifie(texte: &str) -> Option<Licence> {
    verifie_avec(texte, CLES, ESSAIS)
}

fn verifie_avec(texte: &str, cles: &[[u8; 32]], essais: bool) -> Option<Licence> {
    let t = texte.trim();
    if t.len() > LONGUEUR_MAX {
        return None;
    }
    let mut p = t.split('.');
    let (Some("BS1"), Some(charge), Some(signature), None) =
        (p.next(), p.next(), p.next(), p.next())
    else {
        return None;
    };
    let charge = URL_SAFE_NO_PAD.decode(charge).ok()?;
    let signature = Signature::from_slice(&URL_SAFE_NO_PAD.decode(signature).ok()?).ok()?;
    let signee = cles
        .iter()
        .any(|c| PublicKey::from_slice(c).is_ok_and(|c| c.verify(&charge, &signature).is_ok()));
    if !signee {
        return None;
    }
    let v: serde_json::Value = serde_json::from_slice(&charge).ok()?;
    let id = v.get("id")?.as_str()?.to_string();
    let essai = v.get("essai").and_then(|e| e.as_bool()).unwrap_or(false);
    let id_bon = (1..=40).contains(&id.len()) && id.bytes().all(|o| (0x20..=0x7e).contains(&o));
    let bonne = v.get("e")?.as_str()? == "pro" && id_bon && !REVOQUEES.contains(&id.as_str());
    (bonne && (essais || !essai)).then_some(Licence { id, essai })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_compact::{KeyPair, Seed};

    const ESSAI: &str = "BS1.eyJlIjoicHJvIiwiaWQiOiJFU1NBSS0wMDAxIiwiZXNzYWkiOnRydWV9.I4De-JCtpViyD58JnJNuH_6o4UVk9ZolP_78hLzqTU76UI1ee_62xGOxiarz_St_6xSPW385zH3cIvUyh_DcCQ";

    #[test]
    fn la_licence_d_essai_ouvre_le_pro_avant_la_1_0() {
        let l = verifie(&format!("  {ESSAI}\r\n")).unwrap();
        assert_eq!((l.id.as_str(), l.essai), ("ESSAI-0001", true));
        assert_eq!(verifie_avec(ESSAI, &[CLE_ESSAI], false), None);
        assert!(!avant_1_0("1.0.0") && avant_1_0("0.9.0"));
    }

    #[test]
    fn une_licence_retouchee_est_refusee() {
        for i in [5, 30, 80, 120] {
            let mut t: Vec<char> = ESSAI.chars().collect();
            t[i] = if t[i] == 'A' { 'B' } else { 'A' };
            assert_eq!(verifie(&t.into_iter().collect::<String>()), None);
        }
        for t in [
            "",
            "BS1",
            "BS1.a.b",
            "BS2.a.b",
            "BS1.a.b.c",
            &"x".repeat(5000),
        ] {
            assert_eq!(verifie(t), None);
        }
    }

    #[test]
    fn seule_l_edition_pro_compte() {
        let k = KeyPair::from_seed(Seed::new([7; 32]));
        let cle: [u8; 32] = *k.pk;
        let fait = |c: &str| {
            let s = k.sk.sign(c.as_bytes(), None);
            format!(
                "BS1.{}.{}",
                URL_SAFE_NO_PAD.encode(c),
                URL_SAFE_NO_PAD.encode(*s)
            )
        };
        let v = |c: &str| verifie_avec(&fait(c), &[cle], false).map(|l| l.id);
        assert_eq!(v(r#"{"e":"pro","id":"A-1"}"#), Some("A-1".into()));
        assert_eq!(v(r#"{"e":"libre","id":"A-1"}"#), None);
        assert_eq!(v(r#"{"e":"pro","id":""}"#), None);
        assert_eq!(v(r#"{"e":"pro","id":"é"}"#), None);
        assert_eq!(v(r#"{"e":"pro","id":"A-1","essai":true}"#), None);
    }
}
