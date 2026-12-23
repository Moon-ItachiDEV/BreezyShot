//! Barre de titre commune aux fenêtres ordinaires : poignée, titre, boutons du système.

use crate::anim::Ressort;
use crate::app::Msg;
use crate::composants::T_FORT;
use crate::couleur::{hex, BLANC};
use crate::geo::{pt, rect, Rect};
use crate::ui::{id, Ui};

pub const HAUTEUR: f32 = 48.0;
const BOUTON: f32 = 46.0;

/// Peint la barre de titre et rend la place libre entre le titre et les boutons du système.
pub fn titre(ui: &mut Ui, texte: &str, agrandir: bool) -> Rect {
    let th = ui.th.clone();
    let r = rect(0.0, 0.0, ui.l, HAUTEUR);
    ui.poignee(r);
    let encre = if ui.e.actif { th.texte } else { th.texte3 };
    let l = if texte.is_empty() {
        0.0
    } else {
        ui.texte(rect(20.0, 0.0, ui.l * 0.5, HAUTEUR), texte, T_FORT, encre)
    };
    let mut x = ui.l;
    let mut place = || {
        x -= BOUTON;
        rect(x, 0.0, BOUTON, HAUTEUR)
    };
    let bouton = |ui: &mut Ui, nom: &str, r: Rect| {
        let rep = ui.zone(id(("cadre", nom)), r);
        let s = ui.oui(id(("cadre s", nom)), rep.survol, Ressort::VIF);
        let p = ui.oui(id(("cadre p", nom)), rep.tenu && rep.survol, Ressort::VIF);
        let c = if nom == "Fermer" {
            ui.t.remplir(r, hex(0xC42B1C).alpha(s * (1.0 - 0.14 * p)));
            encre.vers(BLANC, s)
        } else {
            ui.t.remplir(r, th.survol.alpha(s * 1.2 + p * 0.5));
            encre
        };
        (rep.clic, c)
    };
    let net = |ui: &Ui, r: Rect| pt(ui.net(r.centre().x), ui.net(r.centre().y));
    let ep = ui.px().max(1.0);

    let r = place();
    let (clic, c) = bouton(ui, "Fermer", r);
    let m = net(ui, r);
    let d = 4.8;
    ui.t.segment(pt(m.x - d, m.y - d), pt(m.x + d, m.y + d), ep * 1.05, c);
    ui.t.segment(pt(m.x + d, m.y - d), pt(m.x - d, m.y + d), ep * 1.05, c);
    if clic {
        ui.dire(Msg::Ferme);
    }
    if agrandir {
        let r = place();
        let (clic, c) = bouton(ui, "Agrandir", r);
        let m = net(ui, r);
        if ui.e.agrandie {
            ui.t.bord(rect(m.x - 5.0, m.y - 3.0, 8.0, 8.0), 1.6, ep, c);
            let mut k = crate::chemin::Chemin::new();
            k.va(m.x - 2.5, m.y - 5.0).ligne(m.x + 3.2, m.y - 5.0);
            k.quad(pt(m.x + 5.0, m.y - 5.0), pt(m.x + 5.0, m.y - 3.2))
                .ligne(m.x + 5.0, m.y + 2.5);
            ui.t.tracer(k, crate::dessin::Trait::de(ep), c);
        } else {
            ui.t.bord(rect(m.x - 5.0, m.y - 5.0, 10.0, 10.0), 1.8, ep, c);
        }
        if clic {
            ui.dire(Msg::Agrandit);
        }
    }
    let r = place();
    let (clic, c) = bouton(ui, "Réduire", r);
    let m = net(ui, r);
    ui.t.segment(
        pt(m.x - 5.0, m.y + ep / 2.0),
        pt(m.x + 5.0, m.y + ep / 2.0),
        ep,
        c,
    );
    if clic {
        ui.dire(Msg::Reduit);
    }
    let gauche = if l > 0.0 { 20.0 + l + 16.0 } else { 0.0 };
    rect(gauche, 0.0, (x - gauche).max(0.0), HAUTEUR)
}
