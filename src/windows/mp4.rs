//! Écrire un MP4 avec Media Foundation : H.264 par la carte graphique si elle sait le faire,
//! sinon par Windows, et une piste de son toujours présente.

use super::{large, Res};
use std::path::{Path, PathBuf};
use windows::core::{w, Interface, GUID, PCWSTR};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::LibraryLoader::{LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};

use super::ecoute::TAUX;

/// Media Foundation, ouvert le temps d'un film.
pub struct Moteur;

impl Moteur {
    pub fn new() -> Option<Moteur> {
        unsafe {
            // Absentes des éditions N de Windows : vérifiées avant le premier appel.
            for d in [w!("mfplat.dll"), w!("mfreadwrite.dll")] {
                LoadLibraryExW(d, None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            }
            MFStartup(MF_VERSION, MFSTARTUP_LITE).ok()?;
        }
        Some(Moteur)
    }
}
impl Drop for Moteur {
    fn drop(&mut self) {
        unsafe {
            let _ = MFShutdown();
        }
    }
}

pub struct Mp4 {
    w: IMFSinkWriter,
    video: u32,
    son: Option<u32>,
    l: u32,
    h: u32,
    cadence: u32,
    chemin: PathBuf,
    /// La dernière image attend la suivante : sa durée est l'écart réel.
    attente: Option<(IMFMediaBuffer, i64)>,
    ecrites: u32,
    /// La carte graphique peut encore se dédire.
    materiel: bool,
    /// Sons déjà écrits, en échantillons.
    pub sons: i64,
}

fn paire(a: u32, b: u32) -> u64 {
    (a as u64) << 32 | b as u64
}

fn type_video(l: u32, h: u32, cadence: u32, sortie: bool) -> Res<IMFMediaType> {
    unsafe {
        let t = MFCreateMediaType()?;
        t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        if sortie {
            let debit = (l as u64 * h as u64 * cadence as u64 / 9).clamp(1_500_000, 40_000_000);
            t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264)?;
            t.SetUINT32(&MF_MT_AVG_BITRATE, debit as u32)?;
            t.SetUINT32(&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0 as u32)?;
            t.SetUINT32(&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0 as u32)?;
        } else {
            t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)?;
            t.SetUINT32(&MF_MT_DEFAULT_STRIDE, l)?;
        }
        t.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32)?;
        t.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32)?;
        t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
        t.SetUINT64(&MF_MT_FRAME_SIZE, paire(l, h))?;
        t.SetUINT64(&MF_MT_FRAME_RATE, paire(cadence, 1))?;
        t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, paire(1, 1))?;
        Ok(t)
    }
}

fn type_son(aac: bool) -> Res<IMFMediaType> {
    unsafe {
        let t = MFCreateMediaType()?;
        t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
        t.SetGUID(
            &MF_MT_SUBTYPE,
            if aac {
                &MFAudioFormat_AAC
            } else {
                &MFAudioFormat_PCM
            },
        )?;
        t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
        t.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, TAUX as u32)?;
        t.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?;
        if aac {
            t.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 20_000)?;
        } else {
            t.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4)?;
            t.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, TAUX as u32 * 4)?;
        }
        Ok(t)
    }
}

fn attributs(n: u32) -> Res<IMFAttributes> {
    let mut a = None;
    unsafe { MFCreateAttributes(&mut a, n)? };
    a.ok_or_else(windows::core::Error::empty)
}

/// Un tampon de Media Foundation, rempli sur place.
fn tampon(n: usize, f: impl FnOnce(&mut [u8])) -> Res<IMFMediaBuffer> {
    unsafe {
        let b = MFCreateMemoryBuffer(n as u32)?;
        let mut p = std::ptr::null_mut();
        b.Lock(&mut p, None, None)?;
        f(std::slice::from_raw_parts_mut(p, n));
        b.Unlock()?;
        b.SetCurrentLength(n as u32)?;
        Ok(b)
    }
}

impl Mp4 {
    /// Du mieux au plus simple : carte graphique et qualité constante d'abord, codeur de
    /// Windows et débit moyen en dernier.
    pub fn new(chemin: &Path, l: u32, h: u32, cadence: u32) -> Res<Mp4> {
        let mut erreur = None;
        for (materiel, soigne, son) in [
            (true, true, true),
            (true, false, true),
            (false, true, true),
            (false, false, true),
            (false, false, false),
        ] {
            match Mp4::ouvre(chemin, l, h, cadence, materiel, soigne, son) {
                Ok(m) => return Ok(m),
                Err(e) => {
                    crate::journal::note(&format!(
                        "codeur carte={materiel} soigne={soigne} son={son} {:08x}",
                        e.code().0
                    ));
                    erreur.get_or_insert(e);
                }
            }
        }
        Err(erreur.unwrap_or_else(windows::core::Error::empty))
    }

    fn ouvre(
        chemin: &Path,
        l: u32,
        h: u32,
        cadence: u32,
        materiel: bool,
        soigne: bool,
        avec_son: bool,
    ) -> Res<Mp4> {
        unsafe {
            let a = attributs(2)?;
            a.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, materiel as u32)?;
            a.SetGUID(&MF_TRANSCODE_CONTAINERTYPE, &MFTranscodeContainerType_MPEG4)?;
            let t = large(&chemin.to_string_lossy());
            let w = MFCreateSinkWriterFromURL(PCWSTR(t.as_ptr()), None, &a)?;
            let r = (|| {
                let video = w.AddStream(&type_video(l, h, cadence, true)?)?;
                let p = if soigne {
                    let p = attributs(4)?;
                    p.SetUINT32(
                        &CODECAPI_AVEncCommonRateControlMode,
                        eAVEncCommonRateControlMode_Quality.0 as u32,
                    )?;
                    p.SetUINT32(&CODECAPI_AVEncCommonQuality, 72)?;
                    p.SetUINT32(&CODECAPI_AVEncMPVGOPSize, cadence * 2)?;
                    p.SetUINT32(&CODECAPI_AVEncMPVDefaultBPictureCount, 0)?;
                    Some(p)
                } else {
                    None
                };
                w.SetInputMediaType(video, &type_video(l, h, cadence, false)?, p.as_ref())?;
                let son = if avec_son {
                    let s = w.AddStream(&type_son(true)?)?;
                    w.SetInputMediaType(s, &type_son(false)?, None)?;
                    Some(s)
                } else {
                    None
                };
                w.BeginWriting()?;
                Ok((video, son))
            })();
            match r {
                Ok((video, son)) => Ok(Mp4 {
                    w,
                    video,
                    son,
                    l,
                    h,
                    cadence,
                    chemin: chemin.to_path_buf(),
                    attente: None,
                    ecrites: 0,
                    materiel,
                    sons: 0,
                }),
                Err(e) => {
                    lache(&w);
                    Err(e)
                }
            }
        }
    }

    fn ecrit(&self, flux: u32, b: &IMFMediaBuffer, t: i64, duree: i64) -> Res<()> {
        unsafe {
            let s = MFCreateSample()?;
            s.AddBuffer(b)?;
            s.SetSampleTime(t)?;
            s.SetSampleDuration(duree)?;
            self.w.WriteSample(flux, &s)
        }
    }

    /// Une image nouvelle, en BGRA. `t` en centaines de nanosecondes.
    pub fn image(&mut self, t: i64, bgra: &[u8]) -> Res<()> {
        let (l, h) = (self.l as usize, self.h as usize);
        let b = tampon(l * h * 3 / 2, |o| {
            crate::nv12::de_bgra(bgra, l * 4, l, h, o);
        })?;
        self.pose(t, b)
    }
    /// Rien n'a changé : la même, sans la refaire.
    pub fn meme(&mut self, t: i64) -> Res<()> {
        match &self.attente {
            Some((b, _)) => {
                let b = b.clone();
                self.pose(t, b)
            }
            None => Ok(()),
        }
    }

    fn pose(&mut self, t: i64, b: IMFMediaBuffer) -> Res<()> {
        if let Some((avant, de)) = self.attente.replace((b, t)) {
            self.donne(avant, de, t)?;
        }
        Ok(())
    }

    fn donne(&mut self, b: IMFMediaBuffer, de: i64, a: i64) -> Res<()> {
        match self.ecrit(self.video, &b, de, (a - de).max(1)) {
            Ok(()) => {
                self.ecrites += 1;
                Ok(())
            }
            Err(e) if self.materiel && self.ecrites < 45 => {
                crate::journal::note(&format!(
                    "la carte a refuse l'image {} {:08x}",
                    self.ecrites,
                    e.code().0
                ));
                self.recommence(b, a)
            }
            Err(e) => Err(e),
        }
    }

    /// Tout reprendre avec le codeur de Windows, l'image en place depuis le début.
    fn recommence(&mut self, b: IMFMediaBuffer, a: i64) -> Res<()> {
        lache(&self.w);
        let mut dernier = Err(windows::core::Error::empty());
        for soigne in [true, false] {
            for _ in 0..20 {
                dernier = Mp4::ouvre(
                    &self.chemin,
                    self.l,
                    self.h,
                    self.cadence,
                    false,
                    soigne,
                    self.son.is_some(),
                );
                if dernier.is_ok() {
                    break;
                }
                // L'ancien codeur tient le fichier encore un instant.
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
            if dernier.is_ok() {
                break;
            }
        }
        let n = dernier?;
        let (attente, sons) = (self.attente.take(), self.sons);
        *self = n;
        self.ecrit(self.video, &b, 0, a.max(1))?;
        self.ecrites = 1;
        self.attente = attente;
        while self.sons < sons {
            let n = (sons - self.sons).min(TAUX);
            self.son(&vec![[0.0; 2]; n as usize])?;
        }
        Ok(())
    }

    pub fn son(&mut self, s: &[[f32; 2]]) -> Res<()> {
        let t = |n: i64| (n as i128 * 10_000_000 / TAUX as i128) as i64;
        let (de, a) = (self.sons, self.sons + s.len() as i64);
        self.sons = a;
        let Some(flux) = self.son.filter(|_| !s.is_empty()) else {
            return Ok(());
        };
        let b = tampon(s.len() * 4, |o| {
            for (o, s) in o.chunks_exact_mut(4).zip(s) {
                for (o, v) in o.chunks_exact_mut(2).zip(s) {
                    let v = (v.clamp(-1.0, 1.0) * 32_767.0) as i16;
                    o.copy_from_slice(&v.to_le_bytes());
                }
            }
        })?;
        self.ecrit(flux, &b, t(de), t(a) - t(de))
    }

    pub fn finit(mut self, fin: i64) -> Res<()> {
        if let Some((b, de)) = self.attente.take() {
            let un = 10_000_000 / self.cadence as i64;
            let a = fin.max(de + un);
            // Peut recommencer avec le codeur de Windows : l'image est alors déjà écrite.
            let derniere = self.donne(b, de, a);
            // Refusée en fin de film : il se ferme sans elle.
            if self.ecrites == 0 {
                derniere?;
            }
        }
        let r = unsafe { self.w.Finalize() };
        lache(&self.w);
        r
    }
    pub fn jette(self) {
        lache(&self.w);
    }
}

/// Rend le fichier tout de suite, sans attendre que Media Foundation l'oublie.
fn lache(w: &IMFSinkWriter) {
    unsafe {
        let mut p = std::ptr::null_mut();
        let r = w.GetServiceForStream(
            MF_SINK_WRITER_MEDIASINK.0,
            &GUID::zeroed(),
            &IMFMediaSink::IID,
            &mut p,
        );
        if r.is_ok() && !p.is_null() {
            let _ = IMFMediaSink::from_raw(p).Shutdown();
        }
    }
}

/// Une cause que l'on peut lire.
pub fn cause(e: &windows::core::Error) -> String {
    match e.code().0 as u32 {
        0x8007_0070 | 0x8003_0070 => "Le disque est plein.".into(),
        0x8007_0005 => "Windows refuse l'écriture dans ce dossier.".into(),
        0x8007_0003 | 0x8007_0002 => "Le dossier est introuvable.".into(),
        0xC00D_5212 | 0xC00D_36B4 => {
            "Windows n'a pas de quoi coder une vidéo de cette taille.".into()
        }
        c => format!("Windows a répondu {c:08X}."),
    }
}
