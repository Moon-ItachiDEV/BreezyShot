//! Le son d'un film : celui de l'ordinateur et celui du micro, rangés à l'heure exacte de
//! chaque paquet. Ce qui manque est du silence, jamais un décalage.

use super::Res;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};

pub const TAUX: i64 = 48_000;

/// L'heure du compteur de Windows, en centaines de nanosecondes : la même que celle des
/// paquets de son.
pub fn heure() -> i64 {
    static F: OnceLock<i64> = OnceLock::new();
    let f = *F.get_or_init(|| {
        let mut f = 0;
        let _ = unsafe { QueryPerformanceFrequency(&mut f) };
        f.max(1)
    });
    let mut t = 0;
    let _ = unsafe { QueryPerformanceCounter(&mut t) };
    (t as i128 * 10_000_000 / f as i128) as i64
}
/// Une heure, comptée en échantillons.
pub fn en_sons(t: i64) -> i64 {
    (t as i128 * TAUX as i128 / 10_000_000) as i64
}

type Son = [f32; 2];

#[derive(Default)]
struct Piste {
    /// Place du premier son gardé, en échantillons depuis le démarrage de Windows.
    debut: i64,
    sons: VecDeque<Son>,
}

impl Piste {
    fn range(&mut self, t: i64, paquet: &[Son]) {
        if self.sons.is_empty() {
            self.debut = t;
        }
        let ecart = t - self.debut - self.sons.len() as i64;
        let mut paquet = paquet;
        if ecart > 2 * TAUX {
            self.sons.clear();
            self.debut = t;
        } else if ecart > TAUX / 50 {
            // Rien ne jouait : l'ordinateur n'envoie rien, c'est un silence.
            self.sons
                .extend(std::iter::repeat_n([0.0; 2], ecart as usize));
        } else if ecart < -TAUX / 50 {
            paquet = &paquet[paquet.len().min(-ecart as usize)..];
        }
        self.sons.extend(paquet);
        let trop = self.sons.len().saturating_sub(4 * TAUX as usize);
        self.sons.drain(..trop);
        self.debut += trop as i64;
    }

    /// Ajoute à `o` les sons joués depuis `t`, et oublie ce qui précède.
    fn ajoute(&mut self, t: i64, o: &mut [Son]) {
        let ecart = self.debut - t;
        let mut de = 0;
        if ecart > TAUX / 100 {
            de = (ecart as usize).min(o.len());
        } else if ecart < -TAUX / 100 {
            let n = (-ecart as usize).min(self.sons.len());
            self.sons.drain(..n);
            self.debut += n as i64;
        }
        let n = self.sons.len().min(o.len() - de);
        for (d, s) in o[de..].iter_mut().zip(self.sons.drain(..n)) {
            d[0] += s[0];
            d[1] += s[1];
        }
        self.debut += n as i64;
    }
}

struct Partage {
    pistes: Mutex<[Piste; 2]>,
    ordi: bool,
    micro: AtomicBool,
    fin: AtomicBool,
}

pub struct Ecoute {
    p: Arc<Partage>,
    fil: Option<JoinHandle<()>>,
}

impl Ecoute {
    /// `refus` est appelé si le micro ne s'ouvre pas, ou se perd.
    pub fn new(ordi: bool, refus: impl Fn() + Send + 'static) -> Ecoute {
        let p = Arc::new(Partage {
            pistes: Default::default(),
            ordi,
            micro: AtomicBool::new(false),
            fin: AtomicBool::new(false),
        });
        let q = p.clone();
        let fil = std::thread::spawn(move || ecoute(&q, refus));
        Ecoute { p, fil: Some(fil) }
    }
    pub fn micro(&self, oui: bool) {
        self.p.micro.store(oui, Ordering::Release);
    }
    /// Mélange ce qui s'est joué depuis `t`, en échantillons.
    pub fn melange(&self, t: i64, o: &mut [Son]) {
        if let Ok(mut p) = self.p.pistes.lock() {
            for p in p.iter_mut() {
                p.ajoute(t, o);
            }
        }
    }
}

impl Drop for Ecoute {
    fn drop(&mut self) {
        self.p.fin.store(true, Ordering::Release);
        if let Some(f) = self.fil.take() {
            let _ = f.join();
        }
    }
}

fn ecoute(p: &Partage, refus: impl Fn()) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let e: Res<IMMDeviceEnumerator> =
        unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) };
    let Ok(e) = e else {
        crate::journal::note("son indisponible");
        return;
    };
    let mut sources: [Option<Source>; 2] = [None, None];
    let mut essai = [Instant::now() - Duration::from_secs(9); 2];
    while !p.fin.load(Ordering::Acquire) {
        let voulues = [p.ordi, p.micro.load(Ordering::Acquire)];
        for i in 0..2 {
            let boucle = i == 0;
            if !voulues[i] {
                if let Some(s) = sources[i].take() {
                    s.arrete();
                }
                essai[i] = Instant::now() - Duration::from_secs(9);
                continue;
            }
            // La sortie peut changer pendant le film (un casque que l'on branche).
            if sources[i].as_ref().is_some_and(|s| s.partie(&e, boucle)) {
                sources[i] = None;
            }
            if sources[i].is_none() && essai[i].elapsed() > Duration::from_millis(1500) {
                essai[i] = Instant::now();
                match Source::ouvre(&e, boucle) {
                    Ok(s) => sources[i] = Some(s),
                    Err(x) => {
                        crate::journal::note(&format!(
                            "{} {:08x}",
                            if boucle {
                                "son de l'ordinateur"
                            } else {
                                "micro"
                            },
                            x.code().0
                        ));
                        if !boucle {
                            p.micro.store(false, Ordering::Release);
                            refus();
                        }
                    }
                }
            }
            let Some(s) = &mut sources[i] else { continue };
            let r = s.vide(|t, paquet| {
                if let Ok(mut l) = p.pistes.lock() {
                    l[i].range(t, paquet);
                }
            });
            if r.is_err() {
                sources[i] = None;
            }
        }
        std::thread::sleep(Duration::from_millis(8));
    }
    for s in sources.into_iter().flatten() {
        s.arrete();
    }
}

struct Source {
    client: IAudioClient,
    prise: IAudioCaptureClient,
    nom: String,
    vue: std::cell::Cell<Instant>,
    voies: usize,
    taux: i64,
    paquet: Vec<Son>,
}

fn nom(d: &IMMDevice) -> String {
    unsafe {
        let Ok(p) = d.GetId() else {
            return String::new();
        };
        let t = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0.cast()));
        t
    }
}

fn par_defaut(e: &IMMDeviceEnumerator, boucle: bool) -> Res<IMMDevice> {
    unsafe { e.GetDefaultAudioEndpoint(if boucle { eRender } else { eCapture }, eConsole) }
}

impl Source {
    fn ouvre(e: &IMMDeviceEnumerator, boucle: bool) -> Res<Source> {
        const TAMPON: i64 = 2_000_000;
        const FLOTTANT: u16 = 3;
        let d = par_defaut(e, boucle)?;
        let retour = if boucle {
            AUDCLNT_STREAMFLAGS_LOOPBACK
        } else {
            0
        };
        unsafe {
            let mut client: IAudioClient = d.Activate(CLSCTX_ALL, None)?;
            let f = WAVEFORMATEX {
                wFormatTag: FLOTTANT,
                nChannels: 2,
                nSamplesPerSec: TAUX as u32,
                nAvgBytesPerSec: TAUX as u32 * 8,
                nBlockAlign: 8,
                wBitsPerSample: 32,
                cbSize: 0,
            };
            let convertit =
                AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
            let (mut voies, mut taux) = (2, TAUX);
            let r = client.Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                retour | convertit,
                TAMPON,
                0,
                &f,
                None,
            );
            if r.is_err() {
                // Son propre format : des nombres flottants, à nous de les ranger.
                client = d.Activate(CLSCTX_ALL, None)?;
                let m = client.GetMixFormat()?;
                let g = std::ptr::read_unaligned(m);
                let r = client.Initialize(AUDCLNT_SHAREMODE_SHARED, retour, TAMPON, 0, m, None);
                CoTaskMemFree(Some(m.cast()));
                r?;
                if g.wBitsPerSample != 32 {
                    return Err(windows::core::Error::empty());
                }
                (voies, taux) = (g.nChannels.max(1) as usize, g.nSamplesPerSec as i64);
            }
            let prise: IAudioCaptureClient = client.GetService()?;
            client.Start()?;
            Ok(Source {
                client,
                prise,
                nom: nom(&d),
                vue: std::cell::Cell::new(Instant::now()),
                voies,
                taux,
                paquet: Vec::new(),
            })
        }
    }

    fn partie(&self, e: &IMMDeviceEnumerator, boucle: bool) -> bool {
        if self.vue.get().elapsed() < Duration::from_secs(1) {
            return false;
        }
        self.vue.set(Instant::now());
        par_defaut(e, boucle).is_ok_and(|d| nom(&d) != self.nom)
    }

    fn vide(&mut self, mut donne: impl FnMut(i64, &[Son])) -> Res<()> {
        unsafe {
            while self.prise.GetNextPacketSize()? > 0 {
                let (mut p, mut n, mut etat, mut t) = (std::ptr::null_mut(), 0u32, 0u32, 0u64);
                self.prise
                    .GetBuffer(&mut p, &mut n, &mut etat, None, Some(&mut t))?;
                self.paquet.clear();
                let muet = etat & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || p.is_null();
                if muet {
                    self.paquet.resize(n as usize, [0.0; 2]);
                } else {
                    let v = self.voies;
                    let s = std::slice::from_raw_parts(p as *const f32, n as usize * v);
                    self.paquet
                        .extend(s.chunks_exact(v).map(|c| [c[0], c[1.min(v - 1)]]));
                }
                self.prise.ReleaseBuffer(n)?;
                if self.taux != TAUX {
                    self.paquet = a_notre_taux(&self.paquet, self.taux);
                }
                // Une heure fausse est annoncée : le paquet vient alors d'arriver.
                let fausse = etat & AUDCLNT_BUFFERFLAGS_TIMESTAMP_ERROR.0 as u32 != 0 || t == 0;
                let t = if fausse {
                    en_sons(heure()) - self.paquet.len() as i64
                } else {
                    en_sons(t as i64)
                };
                donne(t, &self.paquet);
            }
        }
        Ok(())
    }

    fn arrete(self) {
        unsafe {
            let _ = self.client.Stop();
        }
    }
}

fn a_notre_taux(p: &[Son], taux: i64) -> Vec<Son> {
    let n = (p.len() as i64 * TAUX / taux) as usize;
    let k = taux as f32 / TAUX as f32;
    (0..n)
        .map(|i| {
            let x = i as f32 * k;
            let (a, f) = (x as usize, x.fract());
            let (a, b) = (p[a.min(p.len() - 1)], p[(a + 1).min(p.len() - 1)]);
            [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_silences_gardent_l_heure() {
        let mut p = Piste::default();
        p.range(1000, &[[1.0; 2]; 480]);
        // Trou de 2 000 sons, puis la suite.
        p.range(3480, &[[0.5; 2]; 480]);
        let mut o = vec![[0.0; 2]; 3000];
        p.ajoute(1000, &mut o);
        assert_eq!(o[479][0], 1.0);
        assert_eq!(o[480][0], 0.0);
        assert_eq!(o[2479][0], 0.0);
        assert_eq!(o[2480][0], 0.5);
        assert_eq!(p.sons.len(), 0);
        // Lu plus tard que rangé : le retard est oublié.
        p.range(10_000, &[[0.25; 2]; 4800]);
        let mut o = vec![[0.0; 2]; 100];
        p.ajoute(12_000, &mut o);
        assert_eq!(o[0][0], 0.25);
        assert_eq!(p.debut, 12_100);
    }
}
