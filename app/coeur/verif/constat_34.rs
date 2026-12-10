//! Constat 34 : cadencement vidéo, attente calculée sur l'instant d'avant `pousser()`.
//!
//! Inclusion, à la fin de `src/application/geste_film.rs` :
//! `#[cfg(test)] #[path = "../../verif/constat_34.rs"] mod verif_constat_34;`
//!
//! Le vrai `Fil` (vraie `Horloge`, vrai `cadencer`) est mené comme le mène `boucler` :
//! `tour(maintenant)`, puis `recv_timeout(attente)`. Le temps est simulé : un tour qui
//! prend une image dure `COUT_POUSSER` (17 ms, une prise + composition un peu lente),
//! les autres ne durent rien. `boucler` compte son attente à partir de la fin du tour,
//! donc le tour suivant a lieu à `debut_du_tour + duree_du_tour + attente`.
//!
//! Attendu (comportement correct) : à 60 i/s, avec des tours de 17 ms, environ 55 à
//! 58 images par seconde (une par tour, aucune attente inutile). Le défaut décrit fait
//! dormir une période entière de plus après chaque image : environ 30 images par seconde.

use super::*;

/// Durée d'un tour qui prend une image (prise, composition, envoi).
const COUT_POUSSER: Duration = Duration::from_millis(17);

/// Une source qui rend toujours une image neuve, à la taille de la zone.
struct Source34 {
    zone: Rect,
    teinte: u8,
}

impl Prise for Source34 {
    fn prendre(&mut self, dest: &mut Pixels) -> Result<(vivant::Image, Duration), String> {
        self.teinte = self.teinte.wrapping_add(1);
        dest.largeur = self.zone.largeur as u32;
        dest.hauteur = self.zone.hauteur as u32;
        dest.rgba.clear();
        dest.rgba.resize(
            dest.largeur as usize * dest.hauteur as usize * 4,
            self.teinte,
        );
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

fn ecran34() -> EcranInfo {
    let r = Rect {
        x: 0,
        y: 0,
        largeur: 1920,
        hauteur: 1080,
    };
    EcranInfo {
        rect: r,
        zone_utile: r,
        echelle: 1.0,
        principal: true,
    }
}

struct Banc34 {
    fil: Fil<Source34>,
    signaux: Receiver<Signal>,
    envois: Receiver<Envoi>,
    _retour: Sender<Pixels>,
    _moi: Receiver<Courrier>,
    t0: Instant,
}

fn banc34(cadence: u32) -> Banc34 {
    let t0 = Instant::now();
    let zone = Rect {
        x: 100,
        y: 100,
        largeur: 64,
        hauteur: 48,
    };
    let cadre = Cadre {
        zone,
        image: (64, 48),
        agrandie: false,
        reduite: false,
    };
    let (envoi_signal, signaux) = mpsc::channel::<Signal>();
    let (ecriture, envois) = mpsc::channel::<Envoi>();
    let (retour, retours) = mpsc::channel::<Pixels>();
    let (moi, boite) = mpsc::channel::<Courrier>();
    let fil = Fil::nouveau(
        Lancement {
            numero: 5,
            sorte: Sorte::Video,
            cadence,
            clics: None,
            relache: t0,
            cadre,
            ecrans: vec![ecran34()],
            verrouillages: 7,
            veilles: 3,
            envoyees: Arc::new(AtomicU64::new(0)),
            moi,
        },
        Ok(Source34 { zone, teinte: 0 }),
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
            ecrans: Box::new(|| vec![ecran34()]),
            verrouillages: Box::new(|| 7u64),
            veilles: Box::new(|| 3u64),
            place: Box::new(|| Some(50u64 << 30)),
            taille: Box::new(|_| Some(0u64)),
            pointeur: Box::new(|| None::<Pointeur>),
            souris: Box::new(|| None::<souris::Lecture>),
            ouvrir_micro: Box::new(|_, _| {}),
            apercu: |_| None,
        },
        Delais::du_film(Sorte::Video),
        None,
    );
    Banc34 {
        fil,
        signaux,
        envois,
        _retour: retour,
        _moi: boite,
        t0,
    }
}

impl Banc34 {
    fn envoyees(&self) -> u64 {
        self.fil.l.envoyees.load(Ordering::SeqCst)
    }

    /// Le fil d'écriture vide la file (sans rien écrire).
    fn vider(&mut self) {
        while let Ok(e) = self.envois.try_recv() {
            if matches!(e, Envoi::Image { .. } | Envoi::Meme { .. }) {
                self.fil.liens.en_file.fetch_sub(1, Ordering::SeqCst);
            }
        }
    }

    /// Prêt, page montrée, départ, tous à `t0`.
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
        self.fil.recevoir(Courrier::Ordre(Ordre::PageMontree), a);
        self.fil.recevoir(Courrier::Ordre(Ordre::Demarrer(a)), a);
    }
}

#[test]
#[ignore = "constat de relecture : échoue tant que le défaut existe (workflow verif-constats)"]
fn constat_34_soixante_images_par_seconde_avec_un_pousser_de_17_ms() {
    let mut b = banc34(film::CADENCE_VIDEO_FLUIDE);
    b.en_marche();
    let fin = Duration::from_secs(1);
    let mut t = Duration::ZERO;
    let mut tours = 0u32;
    let mut attentes_apres_image = Vec::new();
    while t < fin {
        tours += 1;
        assert!(tours < 100_000, "HARNAIS : boucle sans fin");
        let avant = b.envoyees();
        let attente = b
            .fil
            .tour(b.t0 + t)
            .expect("HARNAIS : le fil s'est arrêté, essai non concluant");
        b.vider();
        let image = b.envoyees() > avant;
        if image {
            attentes_apres_image.push(attente);
            t += COUT_POUSSER;
        }
        t += attente;
        if !image && attente.is_zero() {
            t += Duration::from_millis(1);
        }
    }
    let images = b.envoyees();
    assert!(
        images >= 20,
        "HARNAIS : seulement {images} images en 1 s, essai non concluant"
    );
    let premiere_attente = attentes_apres_image.first().copied().unwrap_or_default();
    eprintln!(
        "constat 34 : {images} images en 1 s à 60 i/s, {} pas sautés, première attente après \
         une image de 17 ms : {premiere_attente:?}",
        b.fil.sautees
    );
    assert!(
        images >= 50,
        "CONSTAT 34 CONFIRMÉ : à 60 i/s avec un pousser() de 17 ms, seulement {images} images \
         en 1 s ({} pas sautés) au lieu d'environ 55 ; après une image, le fil attend encore \
         {premiere_attente:?} alors que le pas suivant est déjà échu (h.pas(a) avec l'ancien a)",
        b.fil.sautees
    );
}
