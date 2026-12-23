//! Les deux fenêtres de Windows que l'app ouvre : choisir un dossier, enregistrer sous.

use super::{large, Res};
use crate::modele::reglages::FormatImage;
use std::path::{Path, PathBuf};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::*;

fn chemin(i: &IShellItem) -> Res<PathBuf> {
    unsafe {
        let p = i.GetDisplayName(SIGDN_FILESYSPATH)?;
        let t = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0.cast()));
        Ok(PathBuf::from(t))
    }
}

/// Le dossier, ou le plus proche parent qui existe.
fn element(d: &Path) -> Option<IShellItem> {
    let d = d.ancestors().find(|d| d.is_dir())?;
    let t = large(&d.to_string_lossy());
    unsafe { SHCreateItemFromParsingName(PCWSTR(t.as_ptr()), None) }.ok()
}

pub fn dossier(parent: Option<HWND>, depart: &Path) -> Option<PathBuf> {
    let f = || -> Res<PathBuf> {
        unsafe {
            let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            d.SetOptions(
                d.GetOptions()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_NOCHANGEDIR,
            )?;
            if let Some(i) = element(depart) {
                d.SetFolder(&i)?;
            }
            d.Show(parent)?;
            chemin(&d.GetResult()?)
        }
    };
    f().ok().filter(|p| p.is_absolute())
}

/// Sans format : un fichier `.breezy`, qui se rouvre avec ses annotations.
pub fn sous(
    parent: Option<HWND>,
    depart: &Path,
    nom: &str,
    format: Option<FormatImage>,
) -> Option<PathBuf> {
    let f = || -> Res<PathBuf> {
        unsafe {
            let d: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)?;
            d.SetOptions(
                d.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_NOCHANGEDIR | FOS_OVERWRITEPROMPT,
            )?;
            let genre = |n, m| COMDLG_FILTERSPEC {
                pszName: n,
                pszSpec: m,
            };
            if format.is_none() {
                d.SetFileTypes(&[genre(w!("Capture BreezyShot"), w!("*.breezy"))])?;
            } else {
                d.SetFileTypes(&[
                    genre(w!("Image PNG"), w!("*.png")),
                    genre(w!("Image JPG"), w!("*.jpg;*.jpeg")),
                    genre(w!("Image WebP"), w!("*.webp")),
                ])?;
            }
            d.SetFileTypeIndex(match format {
                None | Some(FormatImage::Png) => 1,
                Some(FormatImage::Jpg) => 2,
                Some(FormatImage::Webp) => 3,
            })?;
            let ext = format.map_or("breezy", |f| f.extension());
            let (ext, n) = (large(ext), large(nom));
            d.SetDefaultExtension(PCWSTR(ext.as_ptr()))?;
            d.SetFileName(PCWSTR(n.as_ptr()))?;
            if let Some(i) = element(depart) {
                d.SetFolder(&i)?;
            }
            d.Show(parent)?;
            chemin(&d.GetResult()?)
        }
    };
    f().ok().filter(|p| p.is_absolute())
}
