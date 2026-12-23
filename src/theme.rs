//! Couleurs et réglages d'allure. Un thème clair, un sombre, les contrastes élevés.

use crate::couleur::{hex, hexa, Couleur, BLANC, NOIR};

#[derive(Clone, Debug)]
pub struct Theme {
    pub sombre: bool,
    pub contraste: bool,
    /// Mouvement voulu (réglage de l'app, sinon celui de Windows).
    pub anime: bool,
    /// « Effets de transparence » de Windows.
    pub transparence: bool,
    pub accent: Couleur,
    pub accent_haut: Couleur,
    pub accent_bas: Couleur,
    pub sur_accent: Couleur,
    /// Accent lisible en texte sur le fond.
    pub accent_texte: Couleur,
    pub fond: Couleur,
    pub fond_haut: Couleur,
    pub contenu: Couleur,
    pub carte: Couleur,
    pub carte_bord: Couleur,
    pub champ: Couleur,
    pub champ_bord: Couleur,
    pub texte: Couleur,
    pub texte2: Couleur,
    pub texte3: Couleur,
    pub survol: Couleur,
    pub appui: Couleur,
    pub sillon: Couleur,
    pub verre: Couleur,
    pub verre_plein: Couleur,
    pub verre_bord: Couleur,
    pub verre_reflet: Couleur,
    pub leve: Couleur,
    pub leve_bord: Couleur,
    pub ombre: f32,
    pub danger: Couleur,
    pub succes: Couleur,
    pub scene: Couleur,
    pub scene_point: Couleur,
}

pub const AURORE: [(f32, Couleur); 3] = [
    (0.0, hex(0xFFC06B)),
    (0.55, hex(0xFF7E6B)),
    (1.0, hex(0xF0509A)),
];

impl Theme {
    pub fn clair() -> Theme {
        Theme {
            sombre: false,
            contraste: false,
            anime: true,
            transparence: true,
            accent: hex(0x0067C0),
            accent_haut: hex(0x1B7FD9),
            accent_bas: hex(0x005BB0),
            sur_accent: BLANC,
            accent_texte: hex(0x005FB8),
            fond: hex(0xEEF0F4),
            fond_haut: hex(0xF6F7FA),
            contenu: hex(0xF9FAFC),
            carte: hex(0xFFFFFF),
            carte_bord: hexa(0x141E32, 0.075),
            champ: hex(0xFFFFFF),
            champ_bord: hexa(0x141E32, 0.16),
            texte: hex(0x16181D),
            texte2: hex(0x575D69),
            texte3: hex(0x737A87),
            survol: hexa(0x141E32, 0.05),
            appui: hexa(0x141E32, 0.095),
            sillon: hexa(0x141E32, 0.085),
            verre: hexa(0xF8F9FC, 0.80),
            verre_plein: hex(0xF8F9FB),
            verre_bord: hexa(0x141E32, 0.13),
            verre_reflet: hexa(0xFFFFFF, 0.92),
            leve: hex(0xFFFFFF),
            leve_bord: hexa(0x141E32, 0.10),
            ombre: 1.0,
            danger: hex(0xC9252D),
            succes: hex(0x0E7A3B),
            scene: hex(0xE4E7EC),
            scene_point: hexa(0x141E32, 0.075),
        }
    }

    pub fn nuit() -> Theme {
        Theme {
            sombre: true,
            contraste: false,
            anime: true,
            transparence: true,
            accent: hex(0x4CC2FF),
            accent_haut: hex(0x72D0FF),
            accent_bas: hex(0x35AEEE),
            sur_accent: hex(0x04141F),
            accent_texte: hex(0x74D0FF),
            fond: hex(0x191B20),
            fond_haut: hex(0x202329),
            contenu: hex(0x1F2228),
            carte: hex(0x292D34),
            carte_bord: hexa(0xFFFFFF, 0.065),
            champ: hex(0x1B1E23),
            champ_bord: hexa(0xFFFFFF, 0.15),
            texte: hex(0xF3F5F8),
            texte2: hex(0xB6BCC8),
            texte3: hex(0x8D94A1),
            survol: hexa(0xFFFFFF, 0.065),
            appui: hexa(0xFFFFFF, 0.11),
            sillon: hexa(0xFFFFFF, 0.095),
            verre: hexa(0x23272E, 0.80),
            verre_plein: hex(0x25292F),
            verre_bord: hexa(0x000000, 0.50),
            verre_reflet: hexa(0xFFFFFF, 0.13),
            leve: hex(0x3B414B),
            leve_bord: hexa(0xFFFFFF, 0.10),
            ombre: 1.7,
            danger: hex(0xFF7A80),
            succes: hex(0x6BD48F),
            scene: hex(0x141619),
            scene_point: hexa(0xFFFFFF, 0.05),
        }
    }

    pub fn de(sombre: bool) -> Theme {
        if sombre {
            Theme::nuit()
        } else {
            Theme::clair()
        }
    }

    /// Contraste élevé de Windows : fonds unis, bords nets, plus de verre.
    pub fn contraste(mut self) -> Theme {
        let (fond, encre) = if self.sombre {
            (NOIR, BLANC)
        } else {
            (BLANC, NOIR)
        };
        self.contraste = true;
        self.transparence = false;
        for c in [
            &mut self.fond,
            &mut self.fond_haut,
            &mut self.contenu,
            &mut self.carte,
            &mut self.champ,
            &mut self.verre,
            &mut self.verre_plein,
            &mut self.scene,
        ] {
            *c = fond;
        }
        for c in [
            &mut self.texte,
            &mut self.texte2,
            &mut self.texte3,
            &mut self.carte_bord,
            &mut self.champ_bord,
            &mut self.verre_bord,
            &mut self.leve_bord,
        ] {
            *c = encre;
        }
        self.sillon = encre.alpha(0.5);
        self.survol = encre.alpha(0.18);
        self.appui = encre.alpha(0.3);
        self
    }

    pub fn noir_ombre(&self, a: f32) -> Couleur {
        hexa(
            if self.sombre { 0x000000 } else { 0x0C1626 },
            (a * self.ombre).min(0.85),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_textes_se_lisent() {
        for t in [
            Theme::clair(),
            Theme::nuit(),
            Theme::clair().contraste(),
            Theme::nuit().contraste(),
        ] {
            for fond in [t.fond, t.contenu, t.carte, t.verre_plein] {
                for (nom, c) in [
                    ("texte", t.texte),
                    ("texte2", t.texte2),
                    ("texte3", t.texte3),
                    ("accent", t.accent_texte),
                    ("danger", t.danger),
                ] {
                    let k = c.contraste(fond);
                    let mini = if nom == "texte3" { 3.6 } else { 4.5 };
                    assert!(
                        k >= mini,
                        "{nom} sur {} (sombre {}) : {k:.2}",
                        fond.texte_hex(),
                        t.sombre
                    );
                }
            }
            for a in [t.accent, t.accent_haut, t.accent_bas] {
                let k = t.sur_accent.contraste(a);
                assert!(k >= 4.0, "sur accent : {k:.2} ({})", a.texte_hex());
            }
        }
    }
}
