//! Assemblage d'une page qui défile : chaque vue est recalée sur la précédente, et seules les
//! lignes nouvelles s'ajoutent. L'en-tête et le pied qui ne bougent pas ne se répètent pas.

use crate::geo::rect_px;
use crate::pixels::Pixels;

/// Au-delà, l'image ne s'ouvrirait plus partout.
pub const HAUTEUR_MAX: usize = 16_384;
const CASES: usize = 32;
/// Un écart plus grand ne compte pas davantage : une colonne fixe ou une image animée
/// n'empêche pas de reconnaître le reste.
const ECART_MAX: u8 = 24;
/// Une couleur différente pèse plus qu'une case retrouvée : dans une liste, seuls quelques
/// chiffres disent quelle ligne est laquelle.
const POIDS: f32 = 4.0;

type Cases = [u16; CASES];

/// Chaque ligne découpée en cases : leur signature au pixel près, et si la case porte un
/// dessin. Une case unie ressemble à toutes les autres, elle ne prouve rien.
struct Trace {
    cases: Vec<Cases>,
    dessin: Vec<Cases>,
}

/// Ressemblance d'une ligne : clarté moyenne par case, puis son relief.
type Ligne = [u8; CASES * 2];

/// Partage des calculs entre quelques fils.
fn partage<T: Send>(v: &mut [T], f: impl Fn(usize, &mut T) + Sync) {
    let fils = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .min(4);
    let part = v.len().div_ceil(fils).max(1);
    std::thread::scope(|s| {
        for (i, bloc) in v.chunks_mut(part).enumerate() {
            let f = &f;
            s.spawn(move || {
                for (j, x) in bloc.iter_mut().enumerate() {
                    f(i * part + j, x);
                }
            });
        }
    });
}

/// Pixels couverts par une case.
fn bornes(c: usize, l: usize) -> (usize, usize) {
    let a = (c * l / CASES).min(l - 1);
    (a, ((c + 1) * l / CASES).clamp(a + 1, l))
}

impl Trace {
    fn de(p: &Pixels) -> Trace {
        let l = p.l as usize;
        let mut v = vec![([0u16; CASES], [0u16; CASES]); p.h as usize];
        partage(&mut v, |y, (cases, dessin)| {
            let ligne = p.ligne(y as u32);
            for c in 0..CASES {
                let (a, b) = bornes(c, l);
                let lit = |q: &[u8]| u32::from_ne_bytes([q[0], q[1], q[2], q[3]]);
                let premier = lit(&ligne[a * 4..]);
                let (mut h, mut uni) = (0x811C_9DC5u32, true);
                for q in ligne[a * 4..b * 4].chunks_exact(4) {
                    let v = lit(q);
                    uni &= v == premier;
                    h = (h ^ v).wrapping_mul(0x0100_0193).rotate_left(7);
                }
                cases[c] = (h ^ (h >> 16)) as u16;
                dessin[c] = if uni { 0 } else { u16::MAX };
            }
        });
        let (cases, dessin) = v.into_iter().unzip();
        Trace { cases, dessin }
    }
}

fn empreinte(p: &Pixels) -> Vec<Ligne> {
    let l = p.l as usize;
    let mut v = vec![[0u8; CASES * 2]; p.h as usize];
    partage(&mut v, |y, o| {
        let gris: Vec<u8> = p
            .ligne(y as u32)
            .chunks_exact(4)
            .map(|q| ((q[0] as u16 + 2 * q[1] as u16 + q[2] as u16) >> 2) as u8)
            .collect();
        for c in 0..CASES {
            let (a, b) = bornes(c, l);
            let s = &gris[a..b];
            let n = s.len() as u32;
            o[c] = (s.iter().map(|x| *x as u32).sum::<u32>() / n) as u8;
            let relief: u32 = s.windows(2).map(|w| w[0].abs_diff(w[1]) as u32).sum();
            o[CASES + c] = (relief * 6 / n).min(255) as u8;
        }
    });
    v
}

fn ecart(a: &Ligne, b: &Ligne) -> u32 {
    let mut s = 0u32;
    for (x, y) in a.iter().zip(b) {
        s += x.abs_diff(*y).min(ECART_MAX) as u32;
    }
    s
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Suite {
    /// Rien n'a bougé.
    Immobile,
    /// La page a avancé (ou reculé) de tant de lignes.
    Avance(i32),
    /// Rien de commun avec la vue précédente.
    Perdue,
}

pub struct Assembleur {
    l: usize,
    /// Lignes sûres : le bas de la vue porte souvent un bouton flottant ou une image encore
    /// vide, il attend d'être monté plus haut.
    lignes: Vec<u8>,
    vue: Pixels,
    trace: Trace,
    /// Haut de la vue dans la page assemblée, et le plus bas qu'il ait atteint.
    haut: i64,
    plus_bas: i64,
    dernier: i32,
    /// Colonnes qui ne défilent pas (un menu à gauche), et fin de ce qui défile.
    menu: Option<Menu>,
    bas_mobile: usize,
    premier: usize,
}

struct Menu {
    /// Colonnes, en pixels.
    ou: Vec<(usize, usize)>,
    /// Une ligne sans dessin de ces colonnes : elle les prolonge sous le menu.
    calme: usize,
}

impl Assembleur {
    pub fn new(vue: Pixels) -> Assembleur {
        let trace = Trace::de(&vue);
        let h = vue.h as usize;
        Assembleur {
            l: vue.l as usize,
            lignes: Vec::new(),
            vue,
            trace,
            haut: 0,
            plus_bas: 0,
            dernier: 0,
            menu: None,
            bas_mobile: h,
            premier: h,
        }
    }

    fn faites(&self) -> i64 {
        (self.lignes.len() / (self.l * 4)) as i64
    }
    /// Hauteur de l'image si l'on s'arrêtait maintenant.
    pub fn hauteur(&self) -> usize {
        (self.faites().max(self.plus_bas + self.vue.h as i64) as usize).min(HAUTEUR_MAX)
    }
    pub fn pleine(&self) -> bool {
        self.hauteur() >= HAUTEUR_MAX
    }
    pub fn vue(&self) -> &Pixels {
        &self.vue
    }
    /// Le pas que la page devrait faire : il départage deux recalages aussi bons.
    pub fn prevoit(&mut self, d: i32) {
        self.dernier = d;
    }

    /// Prend dans la vue en place les lignes de la page qui manquent, jusqu'à `fin`.
    fn prend(&mut self, fin: i64) {
        let pas = self.l * 4;
        let debut = (self.faites() - self.haut).max(0) as usize;
        let fin = (fin - self.haut).clamp(0, self.vue.h as i64) as usize;
        for v in debut..fin {
            self.lignes.extend_from_slice(self.vue.ligne(v as u32));
            let Some(m) = self.menu.as_ref().filter(|_| v < self.bas_mobile) else {
                continue;
            };
            // Le menu fixe ne se répète pas : il est là une fois, puis son fond continue.
            let page = (self.haut + v as i64) as usize;
            let de = if page < self.premier { page } else { m.calme };
            let ligne = self.lignes.len() - pas;
            for (a, b) in &m.ou {
                let src = &self.vue.o[de * pas + a * 4..de * pas + b * 4];
                self.lignes[ligne + a * 4..ligne + b * 4].copy_from_slice(src);
            }
        }
    }

    pub fn ajoute(&mut self, vue: Pixels) -> Suite {
        let h = self.vue.h as usize;
        if vue.l != self.vue.l || vue.h != self.vue.h {
            return Suite::Perdue;
        }
        if vue.o == self.vue.o {
            return Suite::Immobile;
        }
        let trace = Trace::de(&vue);
        // Ce qui n'a pas bougé en haut et en bas de la vue. La barre de défilement, à droite,
        // bouge toujours.
        let bord = 24.max(self.l / 40).div_ceil(self.l.div_ceil(CASES)).min(8);
        let change =
            |y: &usize| self.trace.cases[*y][..CASES - bord] != trace.cases[*y][..CASES - bord];
        let Some(a) = (0..h).find(change) else {
            self.vue = vue;
            self.trace = trace;
            return Suite::Immobile;
        };
        let b = (0..h).rev().find(change).map_or(h, |y| y + 1);
        let fixes = colonnes_fixes(&self.trace, &trace, a, b);
        let bouge = (a..b).filter(change).count();
        let d = match exact(&self.trace, &trace, a, b, &fixes, self.dernier) {
            Recale::Oui(d) => Some(d),
            // Un curseur qui clignote, une horloge, une vidéo : la page est au même endroit.
            _ if bouge * 100 <= h * 40 => Some(0),
            Recale::Non => None,
            // Rien n'est identique au pixel : la page glisse entre deux pixels.
            Recale::Flou => ressemble(&empreinte(&self.vue)[a..b], &empreinte(&vue)[a..b]),
        };
        let Some(d) = d else { return Suite::Perdue };
        if d != 0 {
            if self.lignes.is_empty() {
                self.premier = b;
            }
            let marge = h * 28 / 100;
            let sures = b.saturating_sub(marge).max(a) as i64;
            if d > 0 {
                // Ce que la nouvelle vue ne montrera plus, et ce qui est déjà sûr.
                self.prend(self.haut + sures.max(d as i64 + a as i64));
            } else if self.haut == self.plus_bas {
                // On remonte : tout ce qui a été vu en bas est gardé.
                self.prend(self.haut + b as i64);
            }
            self.haut += d as i64;
            self.plus_bas = self.plus_bas.max(self.haut);
            self.menu = menu(&self.trace, &trace, (a, b), d, &fixes, self.l);
            self.bas_mobile = b;
            self.vue = vue;
            self.trace = trace;
            if d > 0 {
                self.prend(self.haut + sures);
            }
            self.dernier = d;
            return Suite::Avance(d);
        }
        self.vue = vue;
        self.trace = trace;
        Suite::Immobile
    }

    /// L'image entière : ce qui est sûr, puis le reste de la dernière vue.
    pub fn finit(mut self) -> Pixels {
        if self.haut == self.plus_bas {
            self.prend(self.haut + self.vue.h as i64);
        }
        let pas = self.l * 4;
        let h = (self.lignes.len() / pas).min(HAUTEUR_MAX);
        self.lignes.truncate(h * pas);
        Pixels::de_octets(self.l as u32, h as u32, self.lignes)
    }

    /// Le bas de ce qui est assemblé, à cette largeur, pour l'aperçu.
    pub fn apercu(&self, l: u32, h_max: u32) -> Pixels {
        let hv = (h_max as u64 * self.vue.l as u64 / l.max(1) as u64) as i64;
        let sures = self.faites();
        let fin = sures.max(self.haut + self.vue.h as i64);
        let debut = (fin - hv).max(0);
        let pas = self.l * 4;
        let mut p = Pixels::new(self.vue.l, (fin - debut) as u32);
        for y in debut..fin {
            let vers = (y - debut) as usize * pas;
            let src = if y < sures {
                &self.lignes[y as usize * pas..(y as usize + 1) * pas]
            } else {
                self.vue
                    .ligne((y - self.haut).clamp(0, self.vue.h as i64 - 1) as u32)
            };
            p.o[vers..vers + pas].copy_from_slice(src);
        }
        let h = ((fin - debut) as u64 * l as u64 / self.vue.l as u64).max(1) as u32;
        p.taille(l, h)
    }
}

/// Cases qui n'ont pas changé d'une vue à l'autre.
fn colonnes_fixes(x: &Trace, y: &Trace, a: usize, b: usize) -> [bool; CASES] {
    let mut n = [0usize; CASES];
    for (x, y) in x.cases[a..b].iter().zip(&y.cases[a..b]) {
        for (n, (x, y)) in n.iter_mut().zip(x.iter().zip(y)) {
            *n += (x != y) as usize;
        }
    }
    n.map(|n| n * 100 <= (b - a) * 3)
}

/// Lignes communes à deux vues décalées de `d` : où elles commencent, et combien.
fn communes(h: usize, d: i32) -> (usize, usize, usize) {
    let (i, j) = ((d.max(0)) as usize, (-d).max(0) as usize);
    (i, j, h - i.max(j))
}

/// Un vrai menu fixe : ses cases n'ont pas bougé alors que la page, elle, a bougé. Une liste
/// de lignes toutes pareilles semble fixe aussi, mais elle suit la page.
fn menu(
    x: &Trace,
    y: &Trace,
    (a, b): (usize, usize),
    d: i32,
    fixes: &[bool; CASES],
    l: usize,
) -> Option<Menu> {
    let (i, j, n) = communes(b - a, d);
    let est = |c: usize| {
        let faux = (0..n).filter(|k| x.cases[a + i + k][c] != y.cases[a + j + k][c]);
        fixes[c] && faux.count() * 100 > n * 6
    };
    let cases: Vec<usize> = (0..CASES).filter(|c| est(*c)).collect();
    if cases.is_empty() {
        return None;
    }
    let calme = (a..b)
        .rev()
        .find(|v| cases.iter().all(|c| y.dessin[*v][*c] == 0))?;
    let mut ou: Vec<(usize, usize)> = Vec::new();
    for c in cases {
        let (x0, x1) = bornes(c, l);
        match ou.last_mut() {
            Some(o) if o.1 == x0 => o.1 = x1,
            _ => ou.push((x0, x1)),
        }
    }
    Some(Menu { ou, calme })
}

#[derive(Debug, PartialEq)]
enum Recale {
    Oui(i32),
    /// Les vues se ressemblent par endroits, mais aucun décalage ne s'impose.
    Non,
    /// Aucune ligne dessinée ne se retrouve telle quelle.
    Flou,
}

/// De combien de lignes la page a avancé entre `x` et `y`, au pixel près.
fn exact(x: &Trace, y: &Trace, a: usize, b: usize, fixes: &[bool; CASES], attendu: i32) -> Recale {
    let h = b - a;
    let max = h as i32 - 8;
    if max < 1 {
        return Recale::Non;
    }
    // Un menu fixe ne dit rien de la page.
    let vues: Cases = fixes.map(|f| if f { 0 } else { 1 });
    let pas = 1 + h / 900;
    let compte = |d: i32| -> (u32, u32) {
        let (i, j, n) = communes(h, d);
        let (mut bonnes, mut fausses) = (0u32, 0u32);
        for k in (0..n).step_by(pas) {
            let (p, q) = (&x.cases[a + i + k], &y.cases[a + j + k]);
            let (dx, dy) = (&x.dessin[a + i + k], &y.dessin[a + j + k]);
            let (mut e, mut f) = (0u16, 0u16);
            for c in 0..CASES {
                let meme = if p[c] == q[c] { u16::MAX } else { 0 };
                e += meme & dx[c] & vues[c];
                // Un fond uni qui change (la ligne sous la souris) ne prouve rien non plus.
                f += !meme & (dx[c] | dy[c]) & vues[c];
            }
            bonnes += e as u32;
            fausses += f as u32;
        }
        (bonnes, fausses)
    };
    let mut l: Vec<(i32, u32, u32)> = (-max..=max).map(|d| (d, 0, 0)).collect();
    partage(&mut l, |_, r| (r.1, r.2) = compte(r.0));
    let part = |r: &(i32, u32, u32)| r.1 as f32 / (r.1 + r.2).max(1) as f32;
    // Peu de cases retrouvées, c'est peut-être un hasard. À égalité, la page fait plutôt le
    // pas prévu, et plutôt vers le bas.
    let note = |r: &(i32, u32, u32)| {
        let (e, f) = (r.1 as f32, r.2 as f32 * POIDS);
        (e - f) / (e + f + 60.0 / pas as f32)
            - (r.0 - attendu).unsigned_abs() as f32 * 0.0001
            - if r.0 < 0 { 0.01 } else { 0.0 }
    };
    let Some(m) = l.iter().max_by(|p, q| note(p).total_cmp(&note(q))) else {
        return Recale::Non;
    };
    let assez = |r: &(i32, u32, u32)| r.1 as usize * pas >= 24;
    let ici = part(m);
    let autre = l
        .iter()
        .filter(|r| (r.0 - m.0).abs() > 3 && r.1 * 4 >= m.1)
        .map(part)
        .fold(0.0, f32::max);
    // Sur peu de lignes communes, des lignes semblables (journal, tableur) se retrouvent par
    // hasard : le recalage doit alors être presque parfait.
    let peu = (h as i32 - m.0.abs()) < h as i32 / 4;
    let franc = ici >= if peu { 0.985 } else { 0.66 };
    if assez(m) && (franc || !peu && ici >= 0.35 && autre <= ici - 0.15) {
        return Recale::Oui(m.0);
    }
    if l.iter().any(|r| assez(r) && part(r) >= 0.2) {
        Recale::Non
    } else {
        Recale::Flou
    }
}

/// Le même recalage quand rien n'est identique : la page glisse entre deux pixels, ou l'app
/// lisse ses images. Il faut alors une ressemblance franche, et une seule.
fn ressemble(a: &[Ligne], b: &[Ligne]) -> Option<i32> {
    let h = a.len();
    let commun = (h / 10).clamp(12, 200).min(h.saturating_sub(1)).max(1);
    let pas = if h > 700 { 2 } else { 1 };
    let relief = |l: &[Ligne]| -> Vec<u32> {
        l.iter()
            .map(|l| {
                if l[CASES..].iter().any(|r| *r > 3) {
                    48 + l[CASES..].iter().map(|r| *r as u32).sum::<u32>() / 12
                } else {
                    0
                }
            })
            .collect()
    };
    let (ra, rb) = (relief(a), relief(b));
    let compte = |d: i32| -> (i32, i32) {
        let (i, j, n) = communes(h, d);
        let (mut bonnes, mut fausses) = (0, 0);
        for k in (0..n).step_by(pas) {
            let r = ra[i + k].max(rb[j + k]);
            if ecart(&a[i + k], &b[j + k]) > r.max(48) {
                fausses += 1;
            } else if r > 0 {
                bonnes += 1;
            }
        }
        (bonnes, fausses)
    };
    let max = (h - commun) as i32;
    let mut l: Vec<(i32, i32, i32)> = (-max..=max).map(|d| (d, 0, 0)).collect();
    partage(&mut l, |_, x| (x.1, x.2) = compte(x.0));
    let part = |r: &(i32, i32, i32)| (r.1 - r.2) as f32 / (r.1 + r.2 + 20) as f32;
    let m = l.iter().max_by(|x, y| part(x).total_cmp(&part(y)))?;
    let autre = l
        .iter()
        .filter(|r| (r.0 - m.0).abs() > 6)
        .map(part)
        .fold(-1.0, f32::max);
    (m.1 >= 20 && part(m) >= 0.6 && autre <= part(m) - 0.12).then_some(m.0)
}

/// Une vue découpée dans une grande page, pour les essais.
pub fn vue_de(page: &Pixels, y: i32, h: i32) -> Pixels {
    page.recadre(rect_px(0, y, page.l as i32, h))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::couleur::{hex, Couleur};

    /// Une page de faux texte : des lignes de mots de longueurs variées, des images, des blancs.
    fn page(l: u32, h: u32, graine: u32) -> Pixels {
        let mut p = Pixels::uni(l, h, hex(0xFFFFFF));
        let mut s = graine;
        let mut n = move || {
            s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            s >> 16
        };
        let bloc = |p: &mut Pixels, x: u32, y: u32, bl: u32, bh: u32, c: Couleur| {
            p.colle(&Pixels::uni(bl, bh, c), x as i32, y as i32);
        };
        let mut y = 20;
        while y + 30 < h {
            match n() % 12 {
                0 => y += 60,
                1 => {
                    bloc(&mut p, 40, y, l / 2, 70, hex(n() * 97 % 0xFFFFFF));
                    y += 90;
                }
                _ => {
                    let mut x = 30;
                    while x + 80 < l - 40 {
                        let lm = 12 + n() % 60;
                        bloc(&mut p, x, y, lm, 9, hex(0x202020 + (n() % 60) * 0x010101));
                        x += lm + 8 + n() % 5;
                        if n() % 9 == 0 {
                            break;
                        }
                    }
                    y += 22;
                }
            }
        }
        p
    }

    fn egales(a: &Pixels, b: &Pixels) -> usize {
        let pas = a.l as usize * 4;
        a.o.chunks(pas)
            .zip(b.o.chunks(pas))
            .filter(|(x, y)| x != y)
            .count()
    }

    #[test]
    fn une_page_simple_se_recolle_au_pixel() {
        let p = page(700, 4000, 7);
        let mut a = Assembleur::new(vue_de(&p, 0, 600));
        let mut y = 0;
        for d in [
            37, 120, 300, 5, 411, 90, 240, 333, 410, 222, 17, 380, 390, 445,
        ] {
            y += d;
            assert_eq!(a.ajoute(vue_de(&p, y, 600)), Suite::Avance(d), "à {y}");
        }
        assert_eq!(a.ajoute(vue_de(&p, y, 600)), Suite::Immobile);
        assert_eq!(a.hauteur(), (y + 600) as usize);
        let f = a.finit();
        assert_eq!((f.l, f.h), (700, y as u32 + 600));
        assert_eq!(egales(&f, &vue_de(&p, 0, y + 600)), 0);
    }

    #[test]
    fn entete_pied_et_bouton_flottant_ne_se_repetent_pas() {
        let p = page(640, 3000, 99);
        let (haut, bas) = (page(640, 60, 3), page(640, 44, 5));
        let vue = |y: i32| {
            let mut v = vue_de(&p, y, 700);
            v.colle(&haut, 0, 0);
            v.colle(&bas, 0, 700 - 44);
            // Un bouton rond en bas à droite, et la barre de défilement.
            v.colle(&Pixels::uni(48, 48, hex(0xFF5500)), 570, 580);
            v.colle(&Pixels::uni(8, 90, hex(0x909090)), 632, 60 + y * 500 / 2300);
            v
        };
        let mut a = Assembleur::new(vue(0));
        let mut y = 0;
        for _ in 0..11 {
            y += 200;
            assert_eq!(a.ajoute(vue(y)), Suite::Avance(200), "à {y}");
        }
        let f = a.finit();
        assert_eq!(f.h, 700 + 2200);
        // Le bouton n'apparaît qu'une fois : dans la dernière vue.
        let orange = (0..f.h as i32)
            .filter(|y| f.lire(590, *y).unwrap().r > 0.99 && f.lire(590, *y).unwrap().b < 0.01)
            .count();
        assert_eq!(orange, 48);
        // Le texte entre l'en-tête et le pied est celui de la page.
        let q = p.recadre(rect_px(0, 60, 560, 2700));
        let g = f.recadre(rect_px(0, 60, 560, 2700));
        assert_eq!(egales(&g, &q), 0);
    }

    #[test]
    fn revenir_en_arriere_ne_casse_rien() {
        let p = page(500, 2500, 21);
        let mut a = Assembleur::new(vue_de(&p, 0, 500));
        for (y, d) in [
            (200, 200),
            (380, 180),
            (300, -80),
            (120, -180),
            (320, 200),
            (560, 240),
            (800, 240),
        ] {
            assert_eq!(a.ajoute(vue_de(&p, y, 500)), Suite::Avance(d), "à {y}");
        }
        assert_eq!(egales(&a.finit(), &vue_de(&p, 0, 1300)), 0);
    }

    #[test]
    fn un_saut_trop_grand_se_voit_et_se_rattrape() {
        let p = page(600, 5000, 4);
        let mut a = Assembleur::new(vue_de(&p, 0, 500));
        assert_eq!(a.ajoute(vue_de(&p, 150, 500)), Suite::Avance(150));
        assert_eq!(a.ajoute(vue_de(&p, 2100, 500)), Suite::Perdue);
        assert_eq!(a.ajoute(page(600, 500, 1234)), Suite::Perdue);
        assert_eq!(a.ajoute(vue_de(&p, 420, 500)), Suite::Avance(270));
        assert_eq!(egales(&a.finit(), &vue_de(&p, 0, 920)), 0);
    }

    #[test]
    fn une_page_vide_ou_un_curseur_qui_clignote_ne_bougent_pas() {
        let blanc = Pixels::uni(400, 400, hex(0xFFFFFF));
        let mut a = Assembleur::new(blanc.clone());
        assert_eq!(a.ajoute(blanc.clone()), Suite::Immobile);
        let mut c = blanc.clone();
        c.colle(&Pixels::uni(2, 6, hex(0)), 100, 100);
        assert_eq!(a.ajoute(c), Suite::Immobile);
        assert_eq!(a.finit().h, 400);
    }

    #[test]
    fn un_menu_fixe_ne_se_repete_pas() {
        let p = page(800, 3000, 77);
        let menu = {
            let mut m = Pixels::uni(200, 600, hex(0xEEF0F4));
            m.colle(&page(180, 420, 8), 10, 10);
            m
        };
        let vue = |y: i32| {
            let mut v = vue_de(&p, y, 600);
            v.colle(&menu, 0, 0);
            v
        };
        let mut a = Assembleur::new(vue(0));
        let mut y = 0;
        for d in [180, 200, 170, 220] {
            y += d;
            assert_eq!(a.ajoute(vue(y)), Suite::Avance(d), "à {y}");
        }
        let f = a.finit();
        assert_eq!(f.h, 600 + 770);
        let droite = rect_px(225, 0, 575, 1370);
        assert_eq!(egales(&f.recadre(droite), &p.recadre(droite)), 0);
        let m = rect_px(0, 0, 200, 600);
        assert_eq!(egales(&f.recadre(m), &menu), 0);
        // Dessous, le fond du menu seul.
        let dessous = f.recadre(rect_px(0, 600, 200, 770));
        assert_eq!(egales(&dessous, &Pixels::uni(200, 770, hex(0xEEF0F4))), 0);
    }

    #[test]
    fn une_liste_de_lignes_pareilles_garde_ses_colonnes() {
        // Un explorateur de fichiers : des noms différents, une colonne partout la même.
        let mut p = Pixels::uni(700, 3000, hex(0xFFFFFF));
        let noms = page(260, 3000, 31);
        p.colle(&noms, 0, 0);
        for i in 0..150 {
            p.colle(&Pixels::uni(60, 9, hex(0x303030)), 400, i * 20 + 5);
            p.colle(&Pixels::uni(30, 9, hex(0x606060)), 470, i * 20 + 5);
        }
        let mut a = Assembleur::new(vue_de(&p, 0, 500));
        let mut y = 0;
        for _ in 0..8 {
            y += 180;
            assert_eq!(a.ajoute(vue_de(&p, y, 500)), Suite::Avance(180), "à {y}");
        }
        assert_eq!(egales(&a.finit(), &vue_de(&p, 0, y + 500)), 0);
    }

    /// Un mot en faux caractères : la même lettre a toujours le même dessin.
    fn ecrit(p: &mut Pixels, x: i32, y: i32, texte: &str, c: Couleur) {
        for (i, l) in texte.chars().enumerate().filter(|c| c.1 != ' ') {
            let mut s = (l as u32).wrapping_mul(2_654_435_761) | 1;
            for v in 0..9 {
                for u in 0..6 {
                    s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    if s >> 30 != 0 {
                        continue;
                    }
                    p.colle(&Pixels::uni(1, 1, c), x + i as i32 * 8 + u, y + v);
                }
            }
        }
    }

    #[test]
    fn des_lignes_qui_ne_different_que_par_leur_numero() {
        // Un pas de trois lignes juste : tout semble à sa place, sauf les numéros.
        let encre = hex(0x202428);
        for (periode, cran) in [(20, 57), (20, 60), (25, 100), (33, 99)] {
            let mut p = Pixels::uni(544, 2600, hex(0xFFFFFF));
            for i in 0..2600 / periode {
                ecrit(
                    &mut p,
                    24,
                    i * periode + 6,
                    &format!("Ligne {i:03} de la page"),
                    encre,
                );
            }
            let mut a = Assembleur::new(vue_de(&p, 0, 461));
            let (mut y, mut crans) = (0, 1);
            while y < 2600 - 461 {
                let d = (cran * crans).min(2600 - 461 - y);
                y += d;
                let s = a.ajoute(vue_de(&p, y, 461));
                assert_eq!(s, Suite::Avance(d), "à {y}, lignes de {periode}");
                crans = 461 * 45 / 100 / cran;
                a.prevoit(cran * crans);
            }
            assert_eq!(egales(&a.finit(), &p), 0);
        }
    }

    #[test]
    fn un_site_avec_en_tete_menu_et_paragraphes_semblables() {
        let (l, h) = (760, 560);
        let mut p = Pixels::uni(l, 4700, hex(0xFFFFFF));
        for i in 1..=58 {
            let y = 60 + (i - 1) * 78;
            ecrit(&mut p, 210, y, &format!("Partie {i}"), hex(0));
            let t = format!(
                "Le paragraphe {i} parle de {} choses et en oublie {}.",
                i * 37 % 101,
                i * 53 % 89
            );
            ecrit(&mut p, 210, y + 38, &t, hex(0x111111));
        }
        let vue = |y: i32| {
            let mut v = vue_de(&p, y, h);
            v.colle(&Pixels::uni(l, 50, hex(0xFFFFFF)), 0, 0);
            v.colle(&Pixels::uni(l, 1, hex(0xDDDDDD)), 0, 49);
            ecrit(&mut v, 24, 16, "En-tete qui reste", hex(0));
            for (i, m) in ["Accueil", "Tarifs", "Aide"].iter().enumerate() {
                ecrit(&mut v, 24, 66 + 24 * i as i32, m, hex(0x666666));
            }
            // La barre de défilement remonte moins vite que la page.
            v.colle(&Pixels::uni(16, h as u32, hex(0xF0F0F0)), l as i32 - 16, 0);
            v.colle(
                &Pixels::uni(12, 66, hex(0x909090)),
                l as i32 - 14,
                4 + y * h / 4700,
            );
            v
        };
        let mut a = Assembleur::new(vue(0));
        let mut y = 0;
        while y < 4700 - h {
            let d = if y == 0 { 100 } else { 200.min(4700 - h - y) };
            y += d;
            assert_eq!(a.ajoute(vue(y)), Suite::Avance(d), "à {y}");
        }
        let f = a.finit();
        assert_eq!(f.h, 4700);
        let texte = rect_px(200, 50, 530, 4650);
        assert_eq!(egales(&f.recadre(texte), &p.recadre(texte)), 0);
        // Le menu n'est là qu'une fois.
        let dessous = f.recadre(rect_px(0, 600, 190, 4000));
        assert_eq!(egales(&dessous, &Pixels::uni(190, 4000, hex(0xFFFFFF))), 0);
    }

    #[test]
    fn une_video_dans_la_page_ne_la_fait_pas_bouger() {
        let p = page(700, 3000, 5);
        let vue = |y: i32, image: u32| {
            let mut v = vue_de(&p, y, 600);
            v.colle(&page(300, 170, image), 60, 300 - y);
            v
        };
        let mut a = Assembleur::new(vue(0, 1));
        for i in 2..6 {
            assert_eq!(a.ajoute(vue(0, i)), Suite::Immobile);
        }
        assert_eq!(a.ajoute(vue(120, 7)), Suite::Avance(120));
        assert_eq!(a.ajoute(vue(260, 8)), Suite::Avance(140));
    }

    #[test]
    fn une_page_qui_glisse_entre_deux_pixels() {
        // Deux pages mélangées : chaque ligne est à cheval sur deux.
        let p = page(640, 2400, 13);
        let entre = |y: i32, k: u32| {
            let (a, b) = (vue_de(&p, y, 520), vue_de(&p, y + 1, 520));
            let mut v = a.clone();
            for (o, (x, z)) in v.o.iter_mut().zip(a.o.iter().zip(&b.o)) {
                *o = ((*x as u32 * (4 - k) + *z as u32 * k) / 4) as u8;
            }
            v
        };
        let mut a = Assembleur::new(entre(0, 1));
        assert_eq!(a.ajoute(entre(130, 2)), Suite::Avance(130));
        assert_eq!(a.ajoute(entre(300, 3)), Suite::Avance(170));
    }

    #[test]
    fn l_apercu_montre_le_bas() {
        let p = page(800, 3000, 11);
        let mut a = Assembleur::new(vue_de(&p, 0, 600));
        a.ajoute(vue_de(&p, 300, 600));
        let v = a.apercu(168, 464);
        assert_eq!((v.l, v.h), (168, 189));
    }
}
