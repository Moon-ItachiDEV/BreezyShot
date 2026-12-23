//! Aperçus des vues, sans Windows : `cargo run --example apercus -- barre menu …`
#[cfg(windows)]
fn main() {}

#[cfg(not(windows))]
mod banc {
    pub use breezyshot::app::*;
    pub use breezyshot::composants::*;
    pub use breezyshot::couleur::*;
    pub use breezyshot::geo::*;
    pub use breezyshot::logiciel::*;
    pub use breezyshot::modele::action::Action;
    pub use breezyshot::pixels::*;
    pub use breezyshot::theme::Theme;
    pub use breezyshot::ui::*;
    pub use breezyshot::vues::*;

    /// Un faux bureau : papier peint, une fenêtre de texte, une photo.
    pub fn bureau(l: u32, h: u32, k: f32, sombre: bool) -> Image {
        let f = PolicesLogicielles::new();
        let th = Theme::de(sombre);
        let mut m = Memoire::new();
        let (ll, hh) = (l as f32 / k, h as f32 / k);
        let mut u = Ui::new(Entrees::default(), &mut m, &th, &f, (ll, hh), k);
        let deg = |a: u32, b: u32| Pinceau::Lineaire { de: pt(0.0, 0.0), a: pt(ll, hh), arrets: vec![(0.0, hex(a)), (1.0, hex(b))] };
        u.t.remplir(rect(0.0, 0.0, ll, hh), if sombre { deg(0x10243E, 0x3B1D4A) } else { deg(0x7FB7F0, 0xF3C6D8) });
        for (x, y, r, c) in [(0.2, 0.9, 0.5, 0x3C7DD9), (0.75, 1.05, 0.55, 0xE58FB0), (0.55, 0.2, 0.25, 0xFFD9A8)] {
            u.t.disque(pt(ll * x, hh * y), hh * r, hex(c).alpha(0.45));
        }
        let w = rect(ll * 0.10, hh * 0.09, ll * 0.52, hh * 0.72);
        u.t.ombre(w, 10.0, 60.0, 20.0, hexa(0, 0.3));
        u.t.arrondi(w, 10.0, th.contenu);
        u.t.arrondi(rect(w.x, w.y, w.l, 34.0), 10.0, th.fond);
        u.texte(rect(w.x + 16.0, w.y, 300.0, 34.0), "Compte rendu de réunion", T_CORPS, th.texte2);
        u.texte(rect(w.x + 40.0, w.y + 60.0, w.l - 80.0, 40.0), "Réunion du 22 décembre", T_TITRE, th.texte);
        let mut y = w.y + 120.0;
        for t in ["Présents : Claire, Yanis, Sofia, Marc.", "Le lot de janvier part comme prévu, le devis est signé.", "Marc envoie les photos du chantier avant vendredi.", "Prochain point le 5 janvier à 10 h, salle bleue.", "Budget restant : 12 480 €, hors transport."] {
            u.texte(rect(w.x + 40.0, y, w.l - 80.0, 24.0), t, T_CORPS, th.texte);
            y += 30.0;
        }
        for (i, v) in [0.4, 0.7, 0.55, 0.9, 0.65, 0.8].iter().enumerate() {
            let b = rect(w.x + 40.0 + i as f32 * 52.0, w.bas() - 30.0 - 150.0 * v, 36.0, 150.0 * v);
            u.t.arrondi(b, 5.0, hex([0x3B82F6, 0xF59E0B, 0x10B981][i % 3]));
        }
        let q = rect(ll * 0.58, hh * 0.30, ll * 0.34, hh * 0.52);
        u.t.ombre(q, 10.0, 60.0, 20.0, hexa(0, 0.3));
        u.t.arrondi(q, 10.0, deg(0x1D3557, 0xE76F51));
        u.t.disque(pt(q.x + q.l * 0.7, q.y + q.h * 0.35), q.h * 0.14, hex(0xFFE8B0));
        u.t.arrondi(rect(q.x, q.bas() - q.h * 0.3, q.l, q.h * 0.3), 10.0, hexa(0x0B1D2E, 0.75));
        u.t.remplir(rect(0.0, hh - 44.0, ll, 44.0), th.verre_plein);
        for i in 0..7 {
            u.t.arrondi(rect(ll / 2.0 - 160.0 + i as f32 * 44.0, hh - 36.0, 28.0, 28.0), 7.0, hex([0x2563EB, 0xF97316, 0x16A34A, 0x9333EA, 0xEAB308, 0xDB2777, 0x0891B2][i]));
        }
        let p = u.finir();
        Logiciel::new().peindre(&p.toile.cmds, l, h, None).partage()
    }

    pub fn floute(b: &Image, r: RectPx) -> Image {
        let v = b.recadre(r);
        v.taille((v.l / 8).max(1), (v.h / 8).max(1)).flou(3.0).partage()
    }

    /// Joue `s` secondes puis peint la dernière image, posée sur `fond`.
    pub struct Banc {
        pub f: PolicesLogicielles,
        pub m: Memoire,
        pub th: Theme,
        pub k: f32,
        pub t: f64,
        pub e: Entrees,
    }
    impl Banc {
        pub fn new(sombre: bool) -> Banc {
            Banc { f: PolicesLogicielles::new(), m: Memoire::new(), th: Theme::de(sombre), k: 2.0, t: 0.0, e: Entrees { actif: true, ..Entrees::default() } }
        }
        pub fn passe(&mut self, (l, h): (f32, f32), f: &mut dyn FnMut(&mut Ui)) -> Passe {
            let mut e = self.e.clone();
            e.temps = self.t;
            self.t += 1.0 / 60.0;
            for x in [&mut self.e.appui, &mut self.e.relache, &mut self.e.double, &mut self.e.droit] {
                *x = false;
            }
            self.e.frappes.clear();
            self.e.saisie.clear();
            let mut u = Ui::new(e, &mut self.m, &self.th, &self.f, (l, h), self.k);
            f(&mut u);
            u.finir()
        }
        pub fn joue(&mut self, t: (f32, f32), s: f32, f: &mut dyn FnMut(&mut Ui)) -> Passe {
            let mut p = self.passe(t, f);
            for _ in 0..(s * 60.0) as usize {
                p = self.passe(t, f);
            }
            p
        }
        pub fn clique(&mut self, t: (f32, f32), p: Pt, f: &mut dyn FnMut(&mut Ui)) -> Vec<Msg> {
            self.e.souris = Some(p);
            let mut v = self.passe(t, f).msgs;
            self.e.appui = true;
            self.e.bouton = true;
            v.extend(self.passe(t, f).msgs);
            self.e.relache = true;
            self.e.bouton = false;
            v.extend(self.passe(t, f).msgs);
            v
        }
        pub fn image(&self, p: &Passe, (l, h): (f32, f32), fond: Option<&Pixels>) -> Pixels {
            Logiciel::new().peindre(&p.toile.cmds, (l * self.k).round() as u32, (h * self.k).round() as u32, fond)
        }
    }

    pub fn montre(nom: &str, p: &Pixels) {
        png(p, &format!("/tmp/apercus/{nom}.png"));
        println!("{nom} {}×{}", p.l, p.h);
    }
    /// Plusieurs images côte à côte.
    pub fn planche(nom: &str, v: &[Pixels], colonnes: usize) {
        let l = v.iter().map(|p| p.l).max().unwrap_or(1) + 8;
        let h = v.iter().map(|p| p.h).max().unwrap_or(1) + 8;
        let n = colonnes.min(v.len()).max(1);
        let mut o = Pixels::uni(l * n as u32, h * v.len().div_ceil(n) as u32, hex(0x808080));
        for (i, p) in v.iter().enumerate() {
            o.pose(p, (i % n) as i32 * l as i32 + 4, (i / n) as i32 * h as i32 + 4);
        }
        montre(nom, &o);
    }
}

#[cfg(not(windows))]
fn main() {
    use banc::*;
    let voulus: Vec<String> = std::env::args().skip(1).collect();
    let veut = |n: &str| voulus.is_empty() || voulus.iter().any(|v| v == n);

    if veut("barre") {
        let mut v = Vec::new();
        for (sombre, pro, retard, souris, etage) in [(false, true, 0, Some(pt(56.0 + 7.0 + 22.0 + 46.0, 40.0)), false), (true, false, 5, Some(pt(56.0 + 7.0 + 22.0 + 46.0 * 3.0, 40.0)), false), (false, false, 10, None, true), (true, true, 3, None, true)] {
            let t = barre::taille();
            let mut b = Banc::new(sombre);
            let bu = bureau((t.0 * 2.0) as u32 + 400, (t.1 * 2.0) as u32 + 300, 2.0, sombre);
            let z = rect_px(200, 100, (t.0 * 2.0).round() as i32, (t.1 * 2.0).round() as i32);
            let mut vue = barre::Barre::new(pro, retard);
            vue.fond = Some(floute(&bu, z));
            b.e.souris = souris;
            let mut f = |u: &mut Ui| vue.peindre(u);
            if etage {
                b.joue(t, 0.4, &mut f);
                b.clique(t, pt(56.0 + 7.0 + 22.0 + 46.0 * 4.0, 40.0), &mut f);
            }
            let p = b.joue(t, 0.8, &mut f);
            v.push(b.image(&p, t, Some(&bu.recadre(z))));
        }
        planche("barre", &v, 2);
    }
    if veut("menu") {
        let mut v = Vec::new();
        for sombre in [false, true] {
            let mut lignes: Vec<menu::Ligne> = Vec::new();
            for g in [&[Action::Zone, Action::PleinEcran, Action::Fenetre, Action::DerniereZone, Action::Pipette][..], &[Action::Defilante, Action::Texte, Action::Video, Action::Gif][..], &[Action::Historique, Action::Reglages][..], &[Action::Quitter][..]] {
                if !lignes.is_empty() {
                    lignes.push(None);
                }
                for a in g {
                    let r = breezyshot::modele::reglages::raccourci_defaut(*a);
                    lignes.push(Some((*a, r.replace('+', " + "))));
                }
            }
            let t = menu::taille(&lignes);
            let mut b = Banc::new(sombre);
            let bu = bureau((t.0 * 2.0) as u32 + 1200, (t.1 * 2.0) as u32 + 200, 2.0, sombre);
            let z = rect_px(500, 100, (t.0 * 2.0).round() as i32, (t.1 * 2.0).round() as i32);
            let mut vue = menu::Menu::new(lignes, (true, true));
            vue.fond = Some(floute(&bu, z));
            b.e.souris = Some(pt(150.0, 98.0));
            let p = b.joue(t, 0.8, &mut |u| vue.peindre(u));
            v.push(b.image(&p, t, Some(&bu.recadre(z))));
        }
        planche("menu", &v, 2);
    }
    if veut("bandeau") {
        use bandeau::*;
        let mut v = Vec::new();
        for sombre in [false, true] {
            for a in [
                Annonce { texte: "Copié dans le presse-papiers".into(), ton: Ton::Succes, couleur: None, suite: None },
                Annonce { texte: "#FF7E6B copié".into(), ton: Ton::Succes, couleur: Some(hex(0xFF7E6B)) },
                Annonce { texte: "Aucun texte trouvé".into(), ton: Ton::Info, couleur: None, suite: None },
                Annonce { texte: "Impossible d'enregistrer".into(), ton: Ton::Erreur { cause: "Le dossier Images › BreezyShot est introuvable.".into(), dossier: true }, couleur: None, suite: None },
            ] {
                let t = (LARGEUR, HAUTEUR);
                let mut b = Banc::new(sombre);
                let bu = bureau((t.0 * 2.0) as u32 + 400, (t.1 * 2.0) as u32 + 300, 2.0, sombre);
                let z = rect_px(200, 100, (t.0 * 2.0).round() as i32, (t.1 * 2.0).round() as i32);
                let mut vue = Bandeau::new(a);
                vue.fond = Some(floute(&bu, z));
                let p = b.joue(t, 1.0, &mut |u| vue.peindre(u));
                v.push(b.image(&p, t, Some(&bu.recadre(z))).taille(552, 208));
            }
        }
        planche("bandeau", &v, 4);
    }
    if veut("decompte") {
        let mut v = Vec::new();
        for (sombre, s) in [(false, 1.3), (true, 2.05)] {
            let t = decompte::TAILLE;
            let mut b = Banc::new(sombre);
            let bu = bureau((t.0 * 2.0) as u32 * 3, (t.1 * 2.0) as u32 * 2, 2.0, sombre);
            let mut vue = decompte::Decompte::new(3.0);
            let p = b.joue(t, s, &mut |u| vue.peindre(u));
            v.push(b.image(&p, t, Some(&bu.recadre(rect_px(300, 200, 400, 440)))));
        }
        planche("decompte", &v, 2);
    }
    if veut("vignettes") {
        use breezyshot::modele::reglages::Coin;
        let mut v = Vec::new();
        for (n, sombre) in [(0, false), (1, false), (2, true), (3, true)] {
            let t = (vignettes::COLONNE, 640.0);
            let mut b = Banc::new(sombre);
            let bu = bureau(1920 * 2, 1080 * 2, 2.0, sombre);
            let z = rect_px(0, 2160 - 1280 - 88, (t.0 * 2.0) as i32, 1280);
            let mut vue = vignettes::Vignettes::new(Coin::BasGauche);
            let large = bu.recadre(rect_px(384, 200, 1900, 1200));
            let fine = bu.recadre(rect_px(384, 400, 1900, 260));
            let haute = bu.recadre(rect_px(2200, 500, 700, 1500));
            let c = |i, p: &Pixels| vignettes::Carte::new(i, vignettes::reduite(p, 2.0).partage(), 6, false);
            vue.ajoute(c(1, &haute), 0.0);
            vue.ajoute(if n == 1 { c(2, &fine).film("0:42".into()) } else { c(2, &fine) }, 0.0);
            vue.ajoute(c(3, &large), 0.0);
            if n == 0 {
                b.e.souris = Some(pt(200.0, 540.0));
            }
            if n == 3 {
                b.e.souris = Some(pt(64.0 + 244.0 - 60.0, 508.0));
            }
            let mut p = b.joue(t, 1.2, &mut |u| vue.peindre(u));
            if n == 1 || n == 2 {
                vue.carte(3).unwrap().dit(vignettes::Etat::Copiee, b.t);
                vue.carte(1).unwrap().supprime(b.t);
                p = b.joue(t, 0.9, &mut |u| vue.peindre(u));
            }
            v.push(b.image(&p, t, Some(&bu.recadre(z))));
        }
        planche("vignettes", &v, 4);
    }
    if veut("voile") {
        use breezyshot::modele::reglages::Coin;
        use voile::*;
        let (l, h) = (1600u32, 1000u32);
        let k = 1.25;
        let ecran = Ecran { num: 0, r: rect_px(0, 0, l as i32, h as i32), travail: rect_px(0, 0, l as i32, h as i32 - 55), k };
        let t = ecran.logique();
        let mut v = Vec::new();
        for cas in 0..8 {
            let bu = bureau(l, h, k, cas == 1 || cas == 5);
            let mut b = Banc::new(cas == 5);
            b.k = k;
            let mode = [Mode::Zone, Mode::Fenetre, Mode::Texte, Mode::Pipette, Mode::Zone, Mode::Zone, Mode::Zone, Mode::Texte][cas];
            let mut vue = Voile::new(ecran, (&bu).into(), mode);
            vue.pixels = Some(bu.clone());
            vue.cibles = vec![Cible { hwnd: 1, r: rect_px(928, 300, 544, 520), rayon: 12.0 }, Cible { hwnd: 2, r: rect_px(160, 90, 832, 720), rayon: 12.0 }];
            let z = rect_px(200, 130, 700, 440);
            let p = match cas {
                0 => {
                    b.e.souris = Some(pt(180.0, 100.0));
                    b.joue(t, 0.2, &mut |u| vue.peindre(u));
                    b.e.appui = true;
                    b.e.bouton = true;
                    b.joue(t, 0.05, &mut |u| vue.peindre(u));
                    b.e.souris = Some(pt(640.0, 420.0));
                    b.joue(t, 0.1, &mut |u| vue.peindre(u))
                }
                1 | 3 => {
                    b.e.souris = Some(if cas == 1 { pt(300.0, 300.0) } else { pt(812.0, 238.0) });
                    b.joue(t, 0.6, &mut |u| vue.peindre(u))
                }
                2 | 7 => {
                    vue.lit(z, b.t);
                    let mut p = b.joue(t, 0.45, &mut |u| vue.peindre(u));
                    if cas == 7 {
                        vue.surligne((0..5).map(|i| rect_px(210, 235 + i * 38, 420 - i * 30, 24)).collect(), b.t);
                        p = b.joue(t, 0.22, &mut |u| vue.peindre(u));
                    }
                    p
                }
                _ => {
                    let im = bu.recadre(z);
                    let col = (vignettes::COLONNE, 700.0);
                    let c = vignettes::Vignettes::cible(Coin::BasGauche, col, im.l, im.h).decale(-44.0, t.1 - 44.0 - 700.0);
                    vue.vole(Envol { reduite: vignettes::reduite(&im, k).partage(), image: im.partage(), de: z, rayon: 0.0, vers: Some(c) }, b.t);
                    b.joue(t, [0.06, 0.13, 0.42][cas - 4], &mut |u| vue.peindre(u))
                }
            };
            v.push(b.image(&p, t, Some(&bu)).taille(800, 500));
        }
        planche("voile", &v, 3);
    }
}
