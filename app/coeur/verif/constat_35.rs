//! Constat 35 : « Clics visibles », anneaux fantômes après une pause et clics sur la pilule.
//!
//! Inclusion, à la fin de `src/application/geste_film.rs` :
//! `#[cfg(test)] #[path = "../../verif/constat_35.rs"] mod verif_constat_35;`
//!
//! Le vrai `Fil` (vrais `cadencer`, `pousser`, `composer`, vrai `capture::clics::Clics`)
//! filme tout l'écran (640 × 360) avec « Clics visibles ». La souris est une fausse
//! `souris::lire` : elle rend ce que `GetAsyncKeyState` rendrait (bit fort : enfoncé ;
//! bit faible : enfoncé depuis la lecture précédente). Un anneau dessiné se voit dans
//! l'image envoyée au fil d'écriture : la fausse source peint chaque image d'une seule
//! valeur sur les quatre canaux, et l'anneau ne change que le RVB.

use super::*;

/// Une source qui rend toujours une image neuve, unie, à la taille de la zone.
struct Source35 {
    zone: Rect,
}

impl Prise for Source35 {
    fn prendre(&mut self, dest: &mut Pixels) -> Result<(vivant::Image, Duration), String> {
        dest.largeur = self.zone.largeur as u32;
        dest.hauteur = self.zone.hauteur as u32;
        dest.rgba.clear();
        dest.rgba
            .resize(dest.largeur as usize * dest.hauteur as usize * 4, 90);
        Ok((vivant::Image::Nouvelle, Duration::from_millis(2)))
    }

    fn replier(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn repli(&mut self) -> Option<(&'static str, String)> {
        None
    }

    fn moyen(&self) -> &'static str {
        "duplication"
    }
}

fn ecran35() -> EcranInfo {
    let r = Rect {
        x: 0,
        y: 0,
        largeur: 640,
        hauteur: 360,
    };
    EcranInfo {
        rect: r,
        zone_utile: r,
        echelle: 1.0,
        principal: true,
    }
}

fn lecture(position: (i32, i32), enfonce: bool, appuye: bool) -> souris::Lecture {
    souris::Lecture {
        position,
        enfonce,
        appuye,
    }
}

struct Banc35 {
    fil: Fil<Source35>,
    signaux: Receiver<Signal>,
    envois: Receiver<Envoi>,
    _retour: Sender<Pixels>,
    _moi: Receiver<Courrier>,
    souris: Arc<Mutex<souris::Lecture>>,
    t0: Instant,
}

/// Plein écran (la zone est tout l'écran), clics visibles à 100 %.
fn banc35() -> Banc35 {
    let t0 = Instant::now();
    let zone = ecran35().rect;
    let cadre = Cadre {
        zone,
        image: (640, 360),
        agrandie: false,
        reduite: false,
    };
    let souris_partagee = Arc::new(Mutex::new(lecture((5, 5), false, false)));
    let pour_fil = Arc::clone(&souris_partagee);
    let (envoi_signal, signaux) = mpsc::channel::<Signal>();
    let (ecriture, envois) = mpsc::channel::<Envoi>();
    let (retour, retours) = mpsc::channel::<Pixels>();
    let (moi, boite) = mpsc::channel::<Courrier>();
    let fil = Fil::nouveau(
        Lancement {
            numero: 5,
            sorte: Sorte::Video,
            cadence: film::CADENCE_VIDEO,
            clics: Some(1.0),
            relache: t0,
            cadre,
            ecrans: vec![ecran35()],
            verrouillages: 7,
            veilles: 3,
            envoyees: Arc::new(AtomicU64::new(0)),
            moi,
        },
        Ok(Source35 { zone }),
        Liens {
            sortie: Box::new(move |s| {
                let _ = envoi_signal.send(s);
            }),
            ecriture,
            en_file: Arc::new(AtomicUsize::new(0)),
            retours,
            calage: Arc::new(Mutex::new(Calage::default())),
            ouvert: Arc::new(AtomicBool::new(false)),
        },
        Bureau {
            ecrans: Box::new(|| vec![ecran35()]),
            verrouillages: Box::new(|| 7u64),
            veilles: Box::new(|| 3u64),
            place: Box::new(|| Some(50u64 << 30)),
            taille: Box::new(|_| Some(0u64)),
            pointeur: Box::new(|| None::<Pointeur>),
            souris: Box::new(move || Some(*pour_fil.lock().unwrap())),
            ouvrir_micro: Box::new(|_, _| {}),
            apercu: |_| None,
        },
        Delais::du_film(Sorte::Video),
        None,
    );
    Banc35 {
        fil,
        signaux,
        envois,
        _retour: retour,
        _moi: boite,
        souris: souris_partagee,
        t0,
    }
}

impl Banc35 {
    fn a(&self, ms: u64) -> Instant {
        self.t0 + Duration::from_millis(ms)
    }

    fn poser_souris(&self, l: souris::Lecture) {
        *self.souris.lock().unwrap() = l;
    }

    /// Un tour à `ms`, puis la file vidée : le nombre de pixels où un anneau est peint
    /// dans chaque image envoyée pendant ce tour.
    fn tour(&mut self, ms: u64) -> Vec<usize> {
        let a = self.a(ms);
        let _ = self.fil.tour(a);
        let mut anneaux = Vec::new();
        while let Ok(e) = self.envois.try_recv() {
            match e {
                Envoi::Image { pixels, .. } => {
                    self.fil.liens.en_file.fetch_sub(1, Ordering::SeqCst);
                    anneaux.push(pixels_peints(&pixels));
                }
                Envoi::Meme { .. } => {
                    self.fil.liens.en_file.fetch_sub(1, Ordering::SeqCst);
                }
                _ => {}
            }
        }
        anneaux
    }

    fn ordre(&mut self, o: Ordre, ms: u64) {
        let a = self.a(ms);
        self.fil.recevoir(Courrier::Ordre(o), a);
    }

    fn en_marche(&mut self) {
        let a = self.t0;
        let _ = self.fil.tour(a);
        self.fil.recevoir(
            Courrier::Pret {
                fichier: PathBuf::from("/l/Films/20261114-101500-000.mp4"),
                a,
                son: true,
            },
            a,
        );
        let vus: Vec<Vu> = self
            .signaux
            .try_iter()
            .filter_map(|s| match s {
                Signal::Vu { vu, .. } => Some(vu),
                _ => None,
            })
            .collect();
        assert!(
            vus.contains(&Vu::Pret),
            "HARNAIS : le fil ne s'est pas dit prêt ({vus:?}), essai non concluant"
        );
        self.ordre(Ordre::PageMontree, 0);
        self.ordre(Ordre::Demarrer(a), 0);
    }
}

/// Pixels dont le RVB n'est plus la valeur unie de la source (l'alpha n'est jamais touché
/// par l'anneau) : les pixels de l'anneau.
fn pixels_peints(p: &Pixels) -> usize {
    p.rgba
        .chunks_exact(4)
        .filter(|px| px[0] != px[3] || px[1] != px[3] || px[2] != px[3])
        .count()
}

/// Volet « pause » : l'utilisateur clique pendant la pause (par exemple sur « Reprendre »
/// de la pilule). Le fil ne lit pas la souris en pause ; à la reprise, la première lecture
/// a le bit « enfoncé depuis le dernier appel » armé. Attendu : aucun anneau à la reprise
/// (le clic a eu lieu pendant la pause, il n'est pas filmé).
#[test]
#[ignore = "constat de relecture : échoue tant que le défaut existe (workflow verif-constats)"]
fn constat_35_clic_pendant_la_pause_aucun_anneau_a_la_reprise() {
    let mut b = banc35();
    b.en_marche();
    // Trois images en marche, sans clic (la première lecture amorce).
    let mut avant = Vec::new();
    for ms in [0, 40, 80] {
        avant.extend(b.tour(ms));
    }
    assert!(
        !avant.is_empty() && avant.iter().all(|n| *n == 0),
        "HARNAIS : images avant la pause absentes ou déjà peintes ({avant:?}), essai non concluant"
    );
    b.ordre(Ordre::Suspendre(b.a(100)), 100);
    // Pendant la pause : un clic (bouton relâché depuis), que GetAsyncKeyState garde dans
    // son bit faible jusqu'à la lecture suivante.
    b.poser_souris(lecture((320, 180), false, true));
    b.ordre(Ordre::Reprendre(b.a(2000)), 2000);
    let apres = b.tour(2000);
    assert!(
        !apres.is_empty(),
        "HARNAIS : aucune image envoyée à la reprise, essai non concluant"
    );
    assert!(
        apres.iter().all(|n| *n == 0),
        "CONSTAT 35 (pause) CONFIRMÉ : un clic fait pendant la pause dessine un anneau dans la \
         première image après la reprise ({apres:?} pixels peints)"
    );
}

/// Volet « pilule » : en plein écran, la pilule (exclue des captures) est posée dans la
/// zone filmée. Attendu : un clic sur la pilule (bouton de BreezyShot, invisible dans le
/// film) ne dessine pas d'anneau sur le fond.
#[test]
#[ignore = "constat de relecture : échoue tant que le défaut existe (workflow verif-constats)"]
fn constat_35_clic_sur_la_pilule_plein_ecran_aucun_anneau() {
    let e = ecran35();
    let pilule = film::taille_pilule((143.0, 36.0), &e);
    let (px, py) = film::placer(e.rect, &e, pilule);
    let centre = (px + (pilule.0 / 2.0) as i32, py + (pilule.1 / 2.0) as i32);
    assert!(
        centre.0 >= 0 && centre.0 < 640 && centre.1 >= 0 && centre.1 < 360,
        "HARNAIS : la pilule n'est pas dans la zone plein écran ({centre:?}), essai non concluant"
    );
    let mut b = banc35();
    b.en_marche();
    let premiere = b.tour(0);
    assert!(
        premiere.iter().all(|n| *n == 0),
        "HARNAIS : première image déjà peinte, essai non concluant"
    );
    // Clic sur la pilule.
    b.poser_souris(lecture(centre, true, true));
    let apres = b.tour(40);
    assert!(
        !apres.is_empty(),
        "HARNAIS : aucune image envoyée après le clic, essai non concluant"
    );
    assert!(
        apres.iter().all(|n| *n == 0),
        "CONSTAT 35 (pilule) CONFIRMÉ : un clic sur la pilule ({centre:?}), posée dans la zone \
         en plein écran, dessine un anneau dans le film ({apres:?} pixels peints)"
    );
}
