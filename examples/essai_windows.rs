//! Joue l'app sur un vrai Windows : vraies touches, vraie souris, vraies captures.
//! `essai_windows <exe> <dossier des résultats> [scénario…]`

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    essai::main();
}

#[cfg(windows)]
mod essai {
    use breezyshot::geo::{rect_px, RectPx};
    use breezyshot::modele::formats;
    use breezyshot::pixels::Pixels;
    use breezyshot::windows::gel;
    use std::path::{Path, PathBuf};
    use std::process::{Child, Command};
    use std::time::{Duration, Instant};
    use windows::core::{w, BOOL, PCWSTR};
    use windows::Win32::Foundation::*;
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::System::DataExchange::*;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Memory::*;
    use windows::Win32::System::ProcessStatus::*;
    use windows::Win32::System::Threading::*;
    use windows::Win32::UI::HiDpi::*;
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    use windows::Win32::UI::WindowsAndMessaging::*;

    pub struct Banc {
        exe: PathBuf,
        dossier: PathBuf,
        essai: PathBuf,
        app: Option<Child>,
        n: usize,
        rapport: Vec<String>,
        echecs: usize,
        ecran: RectPx,
    }

    fn dors(ms: u64) {
        std::thread::sleep(Duration::from_millis(ms));
    }

    pub fn main() {
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        }
        let a: Vec<String> = std::env::args().skip(1).collect();
        let exe = std::fs::canonicalize(&a[0]).expect("exe");
        let dossier = PathBuf::from(&a[1]);
        let _ = std::fs::create_dir_all(&dossier);
        let essai = std::env::temp_dir().join(format!("breezy-essai-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&essai);
        let ecran = gel::ecrans()
            .first()
            .map(|e| e.r)
            .unwrap_or(rect_px(0, 0, 1024, 768));
        let mut b = Banc {
            exe,
            dossier,
            essai,
            app: None,
            n: 0,
            rapport: vec![],
            echecs: 0,
            ecran,
        };
        for e in gel::ecrans() {
            b.dit(format!("écran {e:?}"));
        }
        let veut = |n: &str| a.len() < 3 || a[2..].iter().any(|x| x == n);
        if veut("base") {
            b.base();
        }
        b.arrete();
        let r = b.rapport.join("\n");
        println!("{r}");
        let journal = std::fs::read_to_string(b.essai.join("local/Journal/breezyshot.log"))
            .unwrap_or_default();
        println!("--- journal\n{journal}");
        let _ = std::fs::write(
            b.dossier.join("rapport.txt"),
            format!("{r}\n--- journal\n{journal}"),
        );
        let _ = std::fs::remove_dir_all(&b.essai);
        println!("{} échec(s)", b.echecs);
        std::process::exit(if b.echecs > 0 { 1 } else { 0 });
    }

    impl Banc {
        fn dit(&mut self, t: impl Into<String>) {
            let t = t.into();
            println!("{t}");
            self.rapport.push(t);
        }
        fn verifie(&mut self, nom: &str, ok: bool, detail: impl std::fmt::Display) {
            if !ok {
                self.echecs += 1;
            }
            self.dit(format!(
                "{} {nom} : {detail}",
                if ok { "OK   " } else { "ÉCHEC" }
            ));
        }
        fn photo(&mut self, nom: &str) {
            self.n += 1;
            let r = self.ecran;
            if let Some(p) = gel::par_windows(&r) {
                self.garde(nom, &p);
            }
        }
        fn garde(&mut self, nom: &str, p: &Pixels) {
            if let Some(o) = formats::jpg(p, 88) {
                let _ = std::fs::write(self.dossier.join(format!("{:02}-{nom}.jpg", self.n)), o);
            }
        }
        fn commande(&self, args: &[&str]) -> Command {
            let mut c = Command::new(&self.exe);
            c.args(args).env("BREEZYSHOT_DOSSIER_ESSAI", &self.essai);
            c
        }
        fn lance(&mut self) -> f64 {
            let t = Instant::now();
            self.app = self.commande(&["--discret"]).spawn().ok();
            let ok = attend(8000, || centre().is_some());
            let ms = t.elapsed().as_secs_f64() * 1000.0;
            self.verifie("démarrage", ok, format!("{ms:.0} ms"));
            ms
        }
        fn arrete(&mut self) {
            if self.app.is_some() {
                let _ = self.commande(&["--quitter"]).status();
                if let Some(mut a) = self.app.take() {
                    let ok = attend(4000, || matches!(a.try_wait(), Ok(Some(_))));
                    self.verifie("--quitter arrête l'app", ok, "");
                    let _ = a.kill();
                }
            }
        }
        fn memoire(&self) -> (f64, f64) {
            let Some(a) = &self.app else {
                return (0.0, 0.0);
            };
            unsafe {
                let Ok(h) = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, false, a.id())
                else {
                    return (0.0, 0.0);
                };
                let mut c = PROCESS_MEMORY_COUNTERS_EX::default();
                let n = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
                let _ =
                    GetProcessMemoryInfo(h, (&mut c as *mut PROCESS_MEMORY_COUNTERS_EX).cast(), n);
                let _ = CloseHandle(h);
                (
                    c.PrivateUsage as f64 / 1048576.0,
                    c.WorkingSetSize as f64 / 1048576.0,
                )
            }
        }
        fn fenetres(&self) -> Vec<RectPx> {
            self.app
                .as_ref()
                .map(|a| visibles(a.id()))
                .unwrap_or_default()
        }

        fn base(&mut self) {
            let mire = Mire::new();
            dors(300);
            self.lance();
            dors(1500);
            let (p, w) = self.memoire();
            self.dit(format!(
                "mémoire au repos : {p:.1} Mo privés, {w:.1} Mo résidents"
            ));
            self.photo("bureau");

            // Zone
            souris(300, 300);
            let t = Instant::now();
            touches(&[VK_CONTROL, VK_SHIFT, VIRTUAL_KEY(b'1' as u16)]);
            let grand = self.ecran;
            let ok = attend(3000, || self.fenetres().contains(&grand));
            self.verifie(
                "Ctrl+Maj+1 fige l'écran",
                ok,
                format!("{} ms", t.elapsed().as_millis()),
            );
            dors(250);
            self.photo("voile");
            bouton(true);
            dors(30);
            for i in 1..=10 {
                souris(300 + i * 25, 300 + i * 12);
                dors(12);
            }
            dors(80);
            self.photo("zone");
            let t = Instant::now();
            bouton(false);
            for (nom, a) in [("envol-1", 90u64), ("envol-2", 200), ("envol-3", 420)] {
                let ici = t.elapsed().as_millis() as u64;
                dors(a.saturating_sub(ici));
                self.photo(nom);
            }
            let ok = attend(2000, || presse_papiers("PNG").is_some());
            let i = presse_papiers("PNG").and_then(|o| formats::lire_png(&o));
            self.verifie(
                "l'image est copiée",
                ok,
                format!("{:?}", i.as_ref().map(|i| (i.l, i.h))),
            );
            self.verifie(
                "taille de la zone",
                i.as_ref().is_some_and(|i| (i.l, i.h) == (251, 121)),
                "251 x 121",
            );
            if let Some(i) = i {
                self.n += 1;
                self.garde("zone-copiee", &i);
            }
            dors(400);
            let ok = attend(1500, || !self.fenetres().contains(&grand));
            self.verifie(
                "le voile s'est refermé",
                ok,
                format!("{:?}", self.fenetres()),
            );
            self.photo("vignette");
            if let Some(v) = self.fenetres().iter().max_by_key(|r| r.h).copied() {
                souris(v.x + 64 + 120, v.bas() - 20 - 60);
                dors(500);
                self.photo("vignette-survol");
            }
            souris(600, 200);

            // Barre
            let _ = self.commande(&[]).status();
            dors(700);
            self.photo("barre");
            let b = self.fenetres();
            self.verifie(
                "un second lancement ouvre la barre",
                b.len() >= 2,
                format!("{b:?}"),
            );
            souris(self.ecran.l / 2 - 100, 45);
            dors(800);
            self.photo("barre-survol");
            touches(&[VK_ESCAPE]);
            dors(500);

            // Fenêtre
            touches(&[VK_CONTROL, VK_SHIFT, VIRTUAL_KEY(b'3' as u16)]);
            dors(500);
            souris(mire.r.x + 100, mire.r.y + 200);
            dors(500);
            self.photo("fenetre");
            let avant = sequence();
            clic();
            attend(2000, || {
                sequence() != avant && presse_papiers("PNG").is_some()
            });
            let i = presse_papiers("PNG").and_then(|o| formats::lire_png(&o));
            self.verifie(
                "fenêtre copiée",
                i.is_some(),
                format!("{:?} pour {:?}", i.as_ref().map(|i| (i.l, i.h)), mire.r),
            );
            if let Some(i) = i {
                self.n += 1;
                self.garde("fenetre-copiee", &i);
            }
            dors(900);

            // Pipette
            touches(&[VK_CONTROL, VK_SHIFT, VIRTUAL_KEY(b'C' as u16)]);
            dors(500);
            souris(mire.r.x + 60, mire.r.y + 120);
            dors(400);
            self.photo("pipette");
            clic();
            dors(500);
            self.photo("couleur-copiee");
            let t = texte();
            self.verifie("pipette", t.as_deref() == Some("#FF8000"), format!("{t:?}"));

            // Plein écran
            let avant = sequence();
            touches(&[VK_CONTROL, VK_SHIFT, VIRTUAL_KEY(b'2' as u16)]);
            attend(2000, || {
                sequence() != avant && presse_papiers("PNG").is_some()
            });
            let i = presse_papiers("PNG").and_then(|o| formats::lire_png(&o));
            let d = i.as_ref().map(|i| (i.l as i32, i.h as i32));
            self.verifie(
                "plein écran",
                d == Some((grand.l, grand.h)),
                format!("{d:?}"),
            );
            dors(900);
            self.photo("plein-ecran");

            // Échap
            touches(&[VK_CONTROL, VK_SHIFT, VIRTUAL_KEY(b'1' as u16)]);
            dors(500);
            touches(&[VK_ESCAPE]);
            let ok = attend(1000, || !self.fenetres().contains(&grand));
            self.verifie("Échap referme le voile", ok, "");
            dors(8000);
            let f = self.fenetres();
            self.verifie("tout se referme seul", f.is_empty(), format!("{f:?}"));
            dors(1500);
            let (p, w) = self.memoire();
            self.dit(format!(
                "mémoire après usage : {p:.1} Mo privés, {w:.1} Mo résidents"
            ));
            drop(mire);
        }
    }

    pub fn attend(ms: u64, mut f: impl FnMut() -> bool) -> bool {
        let t = Instant::now();
        loop {
            pompe();
            if f() {
                return true;
            }
            if t.elapsed().as_millis() as u64 > ms {
                return false;
            }
            std::thread::sleep(Duration::from_millis(4));
        }
    }

    fn pompe() {
        let mut m = MSG::default();
        unsafe {
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&m);
            }
        }
    }

    fn centre() -> Option<HWND> {
        unsafe { FindWindowW(w!("BreezyShotCentre"), None).ok() }
    }

    pub fn visibles(pid: u32) -> Vec<RectPx> {
        struct C(u32, Vec<RectPx>);
        unsafe extern "system" fn une(h: HWND, d: LPARAM) -> BOOL {
            let c = unsafe { &mut *(d.0 as *mut C) };
            let mut p = 0;
            unsafe {
                GetWindowThreadProcessId(h, Some(&mut p));
                if p == c.0 && IsWindowVisible(h).as_bool() && gel::classe(h) == "BreezyShot" {
                    let mut r = RECT::default();
                    let _ = GetWindowRect(h, &mut r);
                    c.1.push(gel::de_rect(&r));
                }
            }
            true.into()
        }
        let mut c = C(pid, Vec::new());
        unsafe {
            let _ = EnumWindows(Some(une), LPARAM(&mut c as *mut C as isize));
        }
        c.1
    }

    pub fn souris(x: i32, y: i32) {
        unsafe {
            let (l, h) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
            let mut e = INPUT {
                r#type: INPUT_MOUSE,
                ..Default::default()
            };
            e.Anonymous.mi = MOUSEINPUT {
                dx: ((x * 65536 + 32768) / l) as i32,
                dy: ((y * 65536 + 32768) / h) as i32,
                dwFlags: MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE,
                ..Default::default()
            };
            SendInput(&[e], size_of::<INPUT>() as i32);
        }
    }
    pub fn bouton(bas: bool) {
        unsafe {
            let mut e = INPUT {
                r#type: INPUT_MOUSE,
                ..Default::default()
            };
            e.Anonymous.mi.dwFlags = if bas {
                MOUSEEVENTF_LEFTDOWN
            } else {
                MOUSEEVENTF_LEFTUP
            };
            SendInput(&[e], size_of::<INPUT>() as i32);
        }
    }
    pub fn clic() {
        bouton(true);
        dors(30);
        bouton(false);
    }
    fn touche(v: VIRTUAL_KEY, bas: bool) {
        unsafe {
            let mut e = INPUT {
                r#type: INPUT_KEYBOARD,
                ..Default::default()
            };
            e.Anonymous.ki = KEYBDINPUT {
                wVk: v,
                wScan: MapVirtualKeyW(v.0 as u32, MAPVK_VK_TO_VSC) as u16,
                dwFlags: if bas {
                    KEYBD_EVENT_FLAGS(0)
                } else {
                    KEYEVENTF_KEYUP
                },
                ..Default::default()
            };
            SendInput(&[e], size_of::<INPUT>() as i32);
        }
    }
    pub fn touches(t: &[VIRTUAL_KEY]) {
        for v in t {
            touche(*v, true);
        }
        dors(20);
        for v in t.iter().rev() {
            touche(*v, false);
        }
    }

    fn sequence() -> u32 {
        unsafe { GetClipboardSequenceNumber() }
    }
    fn lit_format(f: u32) -> Option<Vec<u8>> {
        unsafe {
            if IsClipboardFormatAvailable(f).is_err() || OpenClipboard(None).is_err() {
                return None;
            }
            let r = GetClipboardData(f).ok().map(|h| {
                let g = HGLOBAL(h.0);
                let o =
                    std::slice::from_raw_parts(GlobalLock(g) as *const u8, GlobalSize(g)).to_vec();
                let _ = GlobalUnlock(g);
                o
            });
            let _ = CloseClipboard();
            r
        }
    }
    fn presse_papiers(nom: &str) -> Option<Vec<u8>> {
        let n = breezyshot::windows::large(nom);
        lit_format(unsafe { RegisterClipboardFormatW(PCWSTR(n.as_ptr())) })
    }
    fn texte() -> Option<String> {
        let o = lit_format(13)?;
        let t: Vec<u16> = o
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .take_while(|c| *c != 0)
            .collect();
        Some(String::from_utf16_lossy(&t))
    }

    /// Une fenêtre ordinaire, aux couleurs connues.
    struct Mire {
        h: HWND,
        r: RectPx,
    }
    unsafe extern "system" fn mire(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        unsafe {
            if m == WM_PAINT {
                let mut p = PAINTSTRUCT::default();
                let dc = BeginPaint(h, &mut p);
                for (r, c) in [
                    (
                        RECT {
                            left: 0,
                            top: 0,
                            right: 4000,
                            bottom: 4000,
                        },
                        0x00F4F1EE,
                    ),
                    (
                        RECT {
                            left: 30,
                            top: 60,
                            right: 180,
                            bottom: 160,
                        },
                        0x000080FF,
                    ),
                    (
                        RECT {
                            left: 210,
                            top: 60,
                            right: 360,
                            bottom: 160,
                        },
                        0x00C06700,
                    ),
                    (
                        RECT {
                            left: 390,
                            top: 60,
                            right: 540,
                            bottom: 160,
                        },
                        0x0060A050,
                    ),
                ] {
                    let b = CreateSolidBrush(COLORREF(c));
                    FillRect(dc, &r, b);
                    let _ = DeleteObject(b.into());
                }
                let mut y = 190;
                for t in [
                    "Compte rendu du 23 décembre",
                    "Marc envoie les photos avant vendredi.",
                    "Budget restant : 12 480 euros.",
                ] {
                    let t: Vec<u16> = t.encode_utf16().collect();
                    let _ = TextOutW(dc, 30, y, &t);
                    y += 26;
                }
                let _ = EndPaint(h, &p);
                return LRESULT(0);
            }
            DefWindowProcW(h, m, w, l)
        }
    }
    impl Mire {
        fn new() -> Mire {
            unsafe {
                let m = GetModuleHandleW(None).unwrap();
                let c = WNDCLASSW {
                    lpfnWndProc: Some(mire),
                    hInstance: m.into(),
                    lpszClassName: w!("Mire"),
                    hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                    ..Default::default()
                };
                RegisterClassW(&c);
                let h = CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    w!("Mire"),
                    w!("Compte rendu"),
                    WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                    220,
                    180,
                    640,
                    420,
                    None,
                    None,
                    Some(m.into()),
                    None,
                )
                .unwrap();
                let _ = SetForegroundWindow(h);
                pompe();
                let r = gel::cadre_reel(h).unwrap_or(rect_px(220, 180, 640, 420));
                Mire { h, r }
            }
        }
    }
    impl Drop for Mire {
        fn drop(&mut self) {
            unsafe {
                let _ = DestroyWindow(self.h);
            }
        }
    }
    #[allow(dead_code)]
    fn existe(p: &Path) -> bool {
        p.exists()
    }
}
