//! Dates sans bibliothèque : le calendrier grégorien et l'heure du système.

use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

/// Du temps universel à l'heure d'ici, été et hiver compris. Le système la donne au
/// lancement ; sans elle, l'heure d'ici est l'heure universelle.
pub static ICI: OnceLock<fn(i64) -> i64> = OnceLock::new();

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Date {
    pub an: i32,
    pub mois: u32,
    pub jour: u32,
    pub h: u32,
    pub mi: u32,
    pub s: u32,
    pub ms: u32,
}

/// Millisecondes depuis 1970, temps universel.
pub fn maintenant() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

impl Date {
    pub fn de_ms(ms: i64) -> Date {
        let j = ms.div_euclid(86_400_000);
        let r = ms.rem_euclid(86_400_000) as u32;
        // Jours civils (Howard Hinnant).
        let z = j + 719_468;
        let ere = z.div_euclid(146_097);
        let d = z.rem_euclid(146_097);
        let a = (d - d / 1460 + d / 36_524 - d / 146_096) / 365;
        let jour_an = d - (365 * a + a / 4 - a / 100);
        let m = (5 * jour_an + 2) / 153;
        let jour = (jour_an - (153 * m + 2) / 5 + 1) as u32;
        let mois = if m < 10 { m + 3 } else { m - 9 } as u32;
        let an = (a + ere * 400) as i32 + i32::from(mois <= 2);
        Date {
            an,
            mois,
            jour,
            h: r / 3_600_000,
            mi: r / 60_000 % 60,
            s: r / 1000 % 60,
            ms: r % 1000,
        }
    }

    /// La même, à l'heure d'ici.
    pub fn ici(ms: i64) -> Date {
        Date::de_ms(ICI.get().map(|f| f(ms)).unwrap_or(ms))
    }

    /// Jours écoulés depuis 1970.
    fn rang(&self) -> i64 {
        Date {
            h: 0,
            mi: 0,
            s: 0,
            ms: 0,
            ..*self
        }
        .en_ms()
        .div_euclid(86_400_000)
    }

    pub fn en_ms(&self) -> i64 {
        let a = self.an as i64 - i64::from(self.mois <= 2);
        let ere = a.div_euclid(400);
        let ae = a.rem_euclid(400);
        let m = self.mois as i64;
        let ja = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + self.jour as i64 - 1;
        let j = ere * 146_097 + ae * 365 + ae / 4 - ae / 100 + ja - 719_468;
        j * 86_400_000
            + self.h as i64 * 3_600_000
            + self.mi as i64 * 60_000
            + self.s as i64 * 1000
            + self.ms as i64
    }

    /// Nom d'une capture gardée, en temps universel : `20261222-234501-123`.
    pub fn nom_recent(&self) -> String {
        format!(
            "{:04}{:02}{:02}-{:02}{:02}{:02}-{:03}",
            self.an, self.mois, self.jour, self.h, self.mi, self.s, self.ms
        )
    }

    pub fn lire_recent(t: &str) -> Option<Date> {
        let o = t.as_bytes();
        if o.len() != 19 || o[8] != b'-' || o[15] != b'-' {
            return None;
        }
        let n = |a: usize, b: usize| -> Option<u32> {
            let t = t.get(a..b)?;
            t.bytes()
                .all(|c| c.is_ascii_digit())
                .then(|| t.parse().ok())?
        };
        let d = Date {
            an: n(0, 4)? as i32,
            mois: n(4, 6)?,
            jour: n(6, 8)?,
            h: n(9, 11)?,
            mi: n(11, 13)?,
            s: n(13, 15)?,
            ms: n(16, 19)?,
        };
        (Date::de_ms(d.en_ms()) == d).then_some(d)
    }

    pub fn texte_jour(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.an, self.mois, self.jour)
    }
    pub fn texte_heure(&self) -> String {
        format!("{:02}.{:02}.{:02}", self.h, self.mi, self.s)
    }
    /// Pour le journal et les fichiers : `2026-12-22T23:45:01.123Z`.
    pub fn iso(&self) -> String {
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
            self.an, self.mois, self.jour, self.h, self.mi, self.s, self.ms
        )
    }
}

/// « À l'instant », « il y a 3 min », « hier »…
pub fn age(ms: i64, maintenant: i64) -> String {
    let m = (maintenant - ms).max(0) / 60_000;
    match m {
        0 => "à l'instant".into(),
        1..=59 => format!("il y a {m} min"),
        60..=1439 => format!("il y a {} h", m / 60),
        1440..=2879 => "hier".into(),
        _ => format!("il y a {} j", m / 1440),
    }
}

/// « Aujourd'hui », « Hier », « Lundi 21 décembre », « 3 mars 2025 ».
pub fn jour_dit(ms: i64, maintenant: i64) -> String {
    const JOURS: [&str; 7] = [
        "Lundi", "Mardi", "Mercredi", "Jeudi", "Vendredi", "Samedi", "Dimanche",
    ];
    const MOIS: [&str; 12] = [
        "janvier",
        "février",
        "mars",
        "avril",
        "mai",
        "juin",
        "juillet",
        "août",
        "septembre",
        "octobre",
        "novembre",
        "décembre",
    ];
    let (d, m) = (Date::ici(ms), Date::ici(maintenant));
    let mois = MOIS[(d.mois as usize - 1).min(11)];
    let jour = if d.jour == 1 {
        "1er".to_string()
    } else {
        d.jour.to_string()
    };
    match m.rang() - d.rang() {
        ..=0 => "Aujourd'hui".into(),
        1 => "Hier".into(),
        _ if d.an == m.an => format!(
            "{} {jour} {mois}",
            JOURS[(d.rang() + 3).rem_euclid(7) as usize]
        ),
        _ => format!("{jour} {mois} {}", d.an),
    }
}

/// « à l'instant », « il y a 3 min », puis l'heure : « 14:32 ».
pub fn moment(ms: i64, maintenant: i64) -> String {
    if maintenant - ms < 3_600_000 {
        return age(ms, maintenant);
    }
    let d = Date::ici(ms);
    format!("{:02}:{:02}", d.h, d.mi)
}

/// Durée d'un film : `0:07`, `12:30`, `1:02:03`.
pub fn duree(s: f64) -> String {
    let s = s.max(0.0) as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aller_retour() {
        for ms in [
            0,
            951_782_400_000,
            1_782_172_800_123,
            4_102_444_799_999,
            -86_400_000,
        ] {
            assert_eq!(Date::de_ms(ms).en_ms(), ms);
        }
        let d = Date::de_ms(1_798_000_000_000);
        assert_eq!(d.texte_jour(), "2026-12-23");
        assert_eq!(Date::lire_recent(&d.nom_recent()), Some(d));
        assert_eq!(Date::lire_recent("20261332-250000-000"), None);
        assert_eq!(Date::lire_recent("2026-12-2-234501-12"), None);
    }

    #[test]
    fn les_ages_se_disent() {
        let t = 1_798_000_000_000;
        for (d, v) in [
            (5, "à l'instant"),
            (200, "il y a 3 min"),
            (7300, "il y a 2 h"),
            (90_000, "hier"),
            (300_000, "il y a 3 j"),
        ] {
            assert_eq!(age(t - d * 1000, t), v);
        }
        for (d, v) in [
            ("20261223-120000-000", "Aujourd'hui"),
            ("20261222-235959-000", "Hier"),
            ("20261221-080000-000", "Lundi 21 décembre"),
            ("20260301-080000-000", "Dimanche 1er mars"),
            ("20250303-080000-000", "3 mars 2025"),
        ] {
            let m = Date::lire_recent("20261223-140000-000").unwrap().en_ms();
            assert_eq!(jour_dit(Date::lire_recent(d).unwrap().en_ms(), m), v);
        }
        assert_eq!(duree(67.9), "1:07");
        assert_eq!(duree(3723.0), "1:02:03");
    }
}
