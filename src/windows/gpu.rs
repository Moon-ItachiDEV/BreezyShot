//! La carte graphique : un appareil Direct3D pour toute l'app, une surface par fenêtre,
//! posée dans la composition de Windows avec sa transparence.

use super::Res;
use windows::core::Interface;
use windows::Win32::Foundation::{HMODULE, HWND};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;

#[derive(Clone)]
pub struct Gpu {
    pub d3d: ID3D11Device,
    pub ctx: ID3D11DeviceContext,
    pub adaptateur: IDXGIAdapter1,
    usine: IDXGIFactory2,
    pub d2d_usine: ID2D1Factory1,
    pub d2d: ID2D1Device,
    dcomp: IDCompositionDevice,
    /// Rendu par le processeur : pas de carte graphique utilisable.
    pub logiciel: bool,
}

// L'appareil est protégé pour plusieurs fils, et Direct2D créé pour l'être.
unsafe impl Send for Gpu {}
unsafe impl Sync for Gpu {}

impl Gpu {
    pub fn new() -> Res<Gpu> {
        unsafe {
            let mut fait = None;
            let mut erreur = None;
            for (genre, logiciel) in [
                (D3D_DRIVER_TYPE_HARDWARE, false),
                (D3D_DRIVER_TYPE_WARP, true),
            ] {
                let mut d = None;
                let mut c = None;
                let r = D3D11CreateDevice(
                    None,
                    genre,
                    HMODULE::default(),
                    D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                    Some(&[
                        D3D_FEATURE_LEVEL_11_1,
                        D3D_FEATURE_LEVEL_11_0,
                        D3D_FEATURE_LEVEL_10_1,
                        D3D_FEATURE_LEVEL_10_0,
                    ]),
                    D3D11_SDK_VERSION,
                    Some(&mut d),
                    None,
                    Some(&mut c),
                );
                match r {
                    Ok(()) => {
                        if let (Some(d), Some(c)) = (d, c) {
                            fait = Some((d, c, logiciel));
                            break;
                        }
                    }
                    Err(e) => erreur = Some(e),
                }
            }
            let (d3d, ctx, logiciel) =
                fait.ok_or_else(|| erreur.unwrap_or_else(windows::core::Error::empty))?;
            // Les fils de capture copient pendant que l'interface dessine.
            let _ = ctx
                .cast::<ID3D11Multithread>()?
                .SetMultithreadProtected(true);
            let dxgi: IDXGIDevice1 = d3d.cast()?;
            let _ = dxgi.SetMaximumFrameLatency(1);
            let adaptateur: IDXGIAdapter1 = dxgi.GetAdapter()?.cast()?;
            let usine: IDXGIFactory2 = adaptateur.GetParent()?;
            let d2d_usine: ID2D1Factory1 =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_MULTI_THREADED, None)?;
            let d2d = d2d_usine.CreateDevice(&dxgi)?;
            let dcomp: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;
            Ok(Gpu {
                d3d,
                ctx,
                adaptateur,
                usine,
                d2d_usine,
                d2d,
                dcomp,
                logiciel,
            })
        }
    }

    pub fn perdue(&self) -> bool {
        unsafe { self.d3d.GetDeviceRemovedReason() }.is_err()
    }
    /// Faux si les écrans ou les cartes ont changé depuis : DXGI garde ce qu'il a lu.
    pub fn a_jour(&self) -> bool {
        !self.perdue() && unsafe { self.usine.IsCurrent() }.as_bool()
    }

    /// Rend à la carte ce que l'app ne montre plus.
    pub fn repose(&self) {
        unsafe {
            self.d2d.ClearResources(0);
            if let Ok(d) = self.d3d.cast::<IDXGIDevice3>() {
                d.Trim();
            }
        }
    }
}

pub struct Surface {
    chaine: IDXGISwapChain1,
    _cible: Option<IDCompositionTarget>,
    _visuel: IDCompositionVisual,
    pub l: u32,
    pub h: u32,
    toile: Option<ID2D1Bitmap1>,
}

impl Surface {
    pub fn new(g: &Gpu, hwnd: HWND, l: u32, h: u32) -> Res<Surface> {
        unsafe {
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: l.max(1),
                Height: h.max(1),
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                ..Default::default()
            };
            let chaine = g.usine.CreateSwapChainForComposition(&g.d3d, &desc, None)?;
            let cible = g.dcomp.CreateTargetForHwnd(hwnd, true)?;
            let visuel = g.dcomp.CreateVisual()?;
            visuel.SetContent(&chaine)?;
            cible.SetRoot(&visuel)?;
            g.dcomp.Commit()?;
            Ok(Surface {
                chaine,
                _cible: Some(cible),
                _visuel: visuel,
                l: l.max(1),
                h: h.max(1),
                toile: None,
            })
        }
    }

    /// Une fenêtre n'a qu'une cible : l'ancienne part avant la nouvelle.
    pub fn refait(&mut self, g: &Gpu, hwnd: HWND, l: u32, h: u32) -> Res<()> {
        self._cible = None;
        *self = Surface::new(g, hwnd, l, h)?;
        Ok(())
    }

    pub fn taille(&mut self, l: u32, h: u32) -> Res<()> {
        let (l, h) = (l.max(1), h.max(1));
        if (l, h) == (self.l, self.h) {
            return Ok(());
        }
        self.toile = None;
        unsafe {
            self.chaine
                .ResizeBuffers(0, l, h, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0))?
        };
        (self.l, self.h) = (l, h);
        Ok(())
    }

    /// Dessine une image entière puis la donne à Windows.
    pub fn dessine(&mut self, dc: &ID2D1DeviceContext, f: impl FnOnce() -> Res<()>) -> Res<()> {
        unsafe {
            let toile = match &self.toile {
                Some(t) => t.clone(),
                None => {
                    let s: IDXGISurface = self.chaine.GetBuffer(0)?;
                    let p = D2D1_BITMAP_PROPERTIES1 {
                        pixelFormat: D2D1_PIXEL_FORMAT {
                            format: DXGI_FORMAT_B8G8R8A8_UNORM,
                            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                        },
                        dpiX: 96.0,
                        dpiY: 96.0,
                        bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                        ..Default::default()
                    };
                    let t = dc.CreateBitmapFromDxgiSurface(&s, Some(&p))?;
                    self.toile = Some(t.clone());
                    t
                }
            };
            dc.SetTarget(&toile);
            dc.BeginDraw();
            dc.Clear(Some(&D2D1_COLOR_F::default()));
            let r = f();
            let fin = dc.EndDraw(None, None);
            dc.SetTarget(None);
            r?;
            fin?;
            self.chaine.Present(0, DXGI_PRESENT(0)).ok()?;
            Ok(())
        }
    }
}
