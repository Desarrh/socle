//! **Pipette** : prendre la couleur exacte d'un pixel n'importe où à l'écran.
//!
//! Sur un thread à part : copie de tous les écrans, puis une fenêtre par-dessus qui montre cette
//! copie (rien ne bouge pendant le choix), avec une loupe et le code hexa près du pointeur. Clic =
//! valider, Échap, clic droit ou changement de fenêtre = annuler. Tout est en pixels physiques :
//! la valeur lue est celle du pixel visé, quelles que soient les échelles des écrans.

use super::bureau::{RectI, pixels_physiques};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi as gdi;
use windows_sys::Win32::UI::WindowsAndMessaging as wm;

/// Une prise en cours ; [`resultat`](Prise::resultat) rend la couleur une fois le choix fait.
#[derive(Clone)]
pub struct Prise(Arc<Mutex<Option<Option<u32>>>>);

impl Prise {
    /// `None` : choix en cours ; `Some(None)` : annulé ; `Some(Some(0xRRGGBB))` : couleur prise.
    pub fn resultat(&self) -> Option<Option<u32>> {
        *self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Une seule pipette à la fois dans l'appli.
static OUVERTE: AtomicBool = AtomicBool::new(false);

/// La pipette est à l'écran. Elle prend le focus : une appli qui se cache en le perdant doit
/// rester ouverte tant que c'est vrai.
pub fn ouverte() -> bool {
    OUVERTE.load(Ordering::Acquire)
}

/// Ouvre la pipette ; l'appli est redessinée quand le choix est fait. `None` si elle est déjà
/// ouverte, ou en mode test (règle n° 0 : rien à l'écran).
pub fn lancer(ctx: &egui::Context) -> Option<Prise> {
    let test = cfg!(test) || std::env::var_os("SOCLE_TEST").is_some() || std::env::args().any(|a| a == "--test-hors-ecran");
    if test || OUVERTE.swap(true, Ordering::AcqRel) {
        return None;
    }
    let prise = Prise(Arc::new(Mutex::new(None)));
    let (p, ctx) = (prise.clone(), ctx.clone());
    let lance = std::thread::Builder::new().name("socle-pipette".into()).spawn(move || {
        let c = crate::catch(choisir).unwrap_or(None);
        OUVERTE.store(false, Ordering::Release);
        *p.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(c);
        ctx.request_repaint();
    });
    if lance.is_err() {
        OUVERTE.store(false, Ordering::Release);
        return None;
    }
    Some(prise)
}

// ---------------------------------------------------------------------------------------------
// Logique (testée sans fenêtre)
// ---------------------------------------------------------------------------------------------

/// Copie des écrans : `rect` est l'ensemble des écrans, pixels `0x00RRGGBB`.
pub struct Ecran {
    pub rect: RectI,
    pub px: Vec<u32>,
}

impl Ecran {
    /// Pixel du bureau ; `None` hors de la copie.
    pub fn pixel(&self, x: i32, y: i32) -> Option<u32> {
        let r = self.rect;
        r.contient(x, y).then(|| self.px[(y - r.y0) as usize * r.w() as usize + (x - r.x0) as usize] & 0xFF_FFFF)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Geste {
    Appui,
    Relache,
    AppuiDroit,
    RelacheDroit,
    Echap,
    Perdue,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Suite {
    Continuer,
    Prendre,
    Annuler,
}

/// Boutons enfoncés **sur la pipette**. On conclut au relâchement : conclure à l'appui ferait
/// tomber le relâchement (donc un clic, ou un menu) sur la fenêtre du dessous.
#[derive(Default)]
struct Boutons {
    gauche: bool,
    droit: bool,
}

impl Boutons {
    fn suite(&mut self, g: Geste) -> Suite {
        match g {
            Geste::Appui => self.gauche = true,
            Geste::AppuiDroit => self.droit = true,
            Geste::Relache if self.gauche => return Suite::Prendre,
            Geste::RelacheDroit if self.droit => return Suite::Annuler,
            Geste::Echap | Geste::Perdue => return Suite::Annuler,
            _ => {}
        }
        Suite::Continuer
    }
}

/// Pixels montrés de chaque côté du pixel visé.
const AUTOUR: i32 = 7;

/// Mesures de la loupe à l'échelle d'un écran : côté d'un pixel grossi, hauteur du bandeau, marge.
fn mesures(echelle: f32) -> (i32, i32, i32) {
    let k = |v: f32| (v * echelle).round().max(1.0) as i32;
    (k(9.0), k(30.0), k(20.0))
}

fn taille(echelle: f32) -> (i32, i32) {
    let (c, bandeau, _) = mesures(echelle);
    let n = (2 * AUTOUR + 1) * c + 2;
    (n, n + bandeau)
}

/// Place de la loupe : en bas à droite du pointeur, de l'autre côté près d'un bord de l'écran.
fn place(x: i32, y: i32, ecran: RectI, echelle: f32) -> RectI {
    let (w, h) = taille(echelle);
    let m = mesures(echelle).2;
    let px = if x + m + w <= ecran.x1 { x + m } else { x - m - w };
    let py = if y + m + h <= ecran.y1 { y + m } else { y - m - h };
    let (px, py) = (px.max(ecran.x0), py.max(ecran.y0));
    RectI::new(px, py, px + w, py + h)
}

/// Dessine la loupe centrée sur le pixel (x, y) : pixels grossis, pixel visé encadré, pastille et
/// code hexa. Rend largeur, hauteur et pixels. (Public pour les images de contrôle.)
#[doc(hidden)]
pub fn loupe(e: &Ecran, x: i32, y: i32, echelle: f32) -> (i32, i32, Vec<u32>) {
    let (cote, bandeau, _) = mesures(echelle);
    let (w, h) = taille(echelle);
    let (fond, trait_) = (0x16181D, 0x5A606B);
    let mut px = vec![fond; (w * h) as usize];
    let n = 2 * AUTOUR + 1;
    let mut rect = |x0: i32, y0: i32, x1: i32, y1: i32, c: u32| {
        for yy in y0.max(0)..y1.min(h) {
            px[(yy * w + x0.max(0)) as usize..(yy * w + x1.min(w)) as usize].fill(c);
        }
    };
    for j in 0..n {
        for i in 0..n {
            let c = e.pixel(x + i - AUTOUR, y + j - AUTOUR).unwrap_or(fond);
            rect(1 + i * cote, 1 + j * cote, 1 + (i + 1) * cote, 1 + (j + 1) * cote, c);
        }
    }
    let visee = e.pixel(x, y).unwrap_or(0);
    // cadre du pixel visé : noir puis blanc, lisible sur tout
    let a = 1 + AUTOUR * cote;
    for (d, c) in [(2, 0x000000), (1, 0xFFFFFF)] {
        rect(a - d, a - d, a + cote + d, a - d + 1, c);
        rect(a - d, a + cote + d - 1, a + cote + d, a + cote + d, c);
        rect(a - d, a - d, a - d + 1, a + cote + d, c);
        rect(a + cote + d - 1, a - d, a + cote + d, a + cote + d, c);
    }
    let haut = h - bandeau;
    let m = bandeau / 4;
    rect(m, haut + m, m + bandeau - 2 * m, h - m, trait_);
    rect(m + 1, haut + m + 1, m + bandeau - 2 * m - 1, h - m - 1, visee);
    for (x0, y0, x1, y1) in [(0, 0, w, 1), (0, h - 1, w, h), (0, 0, 1, h), (w - 1, 0, w, h), (0, haut - 1, w, haut)] {
        rect(x0, y0, x1, y1, trait_);
    }
    ecrire(&mut px, w, h, RECT { left: bandeau, top: haut, right: w - 2, bottom: h - 1 }, &format!("#{visee:06X}"), (14.0 * echelle).round() as i32);
    (w, h, px)
}

/// Image GDI en mémoire (haut en bas, 32 bits) avec son contexte ; tout est rendu à la fin.
struct Dib {
    dc: gdi::HDC,
    bmp: gdi::HBITMAP,
    avant: gdi::HGDIOBJ,
    bits: *mut u32,
    n: usize,
}

impl Dib {
    fn new(w: i32, h: i32) -> Option<Dib> {
        unsafe {
            let dc = gdi::CreateCompatibleDC(std::ptr::null_mut());
            if dc.is_null() {
                return None;
            }
            let mut bits = std::ptr::null_mut();
            let bmp = gdi::CreateDIBSection(dc, &entete(w, h), gdi::DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
            if bmp.is_null() || bits.is_null() {
                gdi::DeleteDC(dc);
                return None;
            }
            let avant = gdi::SelectObject(dc, bmp);
            Some(Dib { dc, bmp, avant, bits: bits.cast(), n: (w * h) as usize })
        }
    }

    fn pixels(&mut self) -> &mut [u32] {
        unsafe {
            gdi::GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, self.n)
        }
    }
}

impl Drop for Dib {
    fn drop(&mut self) {
        unsafe {
            gdi::SelectObject(self.dc, self.avant);
            gdi::DeleteObject(self.bmp);
            gdi::DeleteDC(self.dc);
        }
    }
}

fn entete(w: i32, h: i32) -> gdi::BITMAPINFO {
    let mut b: gdi::BITMAPINFO = unsafe { std::mem::zeroed() };
    b.bmiHeader.biSize = size_of::<gdi::BITMAPINFOHEADER>() as u32;
    (b.bmiHeader.biWidth, b.bmiHeader.biHeight) = (w, -h);
    (b.bmiHeader.biPlanes, b.bmiHeader.biBitCount) = (1, 32);
    b
}

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// Texte clair (Consolas) dans une image, sans fenêtre.
fn ecrire(px: &mut [u32], w: i32, h: i32, mut r: RECT, texte: &str, corps: i32) {
    let Some(mut d) = Dib::new(w, h) else { return };
    d.pixels().copy_from_slice(px);
    let (nom, t) = (utf16("Consolas"), utf16(texte));
    unsafe {
        let police = gdi::CreateFontW(-corps, 0, 0, 0, 600, 0, 0, 0, gdi::DEFAULT_CHARSET as _, 0, 0, gdi::ANTIALIASED_QUALITY as _, 0, nom.as_ptr());
        let avant = gdi::SelectObject(d.dc, police);
        gdi::SetBkMode(d.dc, gdi::TRANSPARENT as _);
        gdi::SetTextColor(d.dc, 0x00F7_F4F2);
        gdi::DrawTextW(d.dc, t.as_ptr(), t.len() as i32 - 1, &mut r, gdi::DT_LEFT | gdi::DT_VCENTER | gdi::DT_SINGLELINE);
        gdi::SelectObject(d.dc, avant);
        gdi::DeleteObject(police);
    }
    for (a, b) in px.iter_mut().zip(d.pixels().iter()) {
        *a = b & 0xFF_FFFF;
    }
}

// ---------------------------------------------------------------------------------------------
// Fenêtre
// ---------------------------------------------------------------------------------------------

/// Copie tous les écrans, à la valeur exacte des pixels.
fn copier_ecrans() -> Option<Ecran> {
    unsafe {
        let m = |i| wm::GetSystemMetrics(i);
        let (x, y, w, h) = (m(wm::SM_XVIRTUALSCREEN), m(wm::SM_YVIRTUALSCREEN), m(wm::SM_CXVIRTUALSCREEN), m(wm::SM_CYVIRTUALSCREEN));
        if w <= 0 || h <= 0 {
            return None;
        }
        let mut d = Dib::new(w, h)?;
        let ecran = gdi::GetDC(std::ptr::null_mut());
        let ok = gdi::BitBlt(d.dc, 0, 0, w, h, ecran, x, y, gdi::SRCCOPY | gdi::CAPTUREBLT);
        gdi::ReleaseDC(std::ptr::null_mut(), ecran);
        (ok != 0).then(|| Ecran { rect: RectI::new(x, y, x + w, y + h), px: d.pixels().to_vec() })
    }
}

/// Rectangle et échelle (1 = 96 ppp) de l'écran qui contient le point.
fn ecran_de(x: i32, y: i32) -> (RectI, f32) {
    use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
    unsafe {
        let m = gdi::MonitorFromPoint(POINT { x, y }, gdi::MONITOR_DEFAULTTONEAREST);
        let mut i: gdi::MONITORINFO = std::mem::zeroed();
        i.cbSize = size_of::<gdi::MONITORINFO>() as u32;
        gdi::GetMonitorInfoW(m, &mut i);
        let (mut dx, mut dy) = (96, 96);
        GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        let r = i.rcMonitor;
        (RectI::new(r.left, r.top, r.right, r.bottom), dx as f32 / 96.0)
    }
}

struct Session {
    ecran: Ecran,
    pos: (i32, i32),
    loupe: RectI,
    image: Vec<u32>,
    boutons: Boutons,
    fin: Option<Option<u32>>,
}

impl Session {
    fn viser(&mut self, x: i32, y: i32) {
        let (r, k) = ecran_de(x, y);
        self.pos = (x, y);
        self.loupe = place(x, y, r, k);
        self.image = loupe(&self.ecran, x, y, k).2;
    }

    /// Zone `r` (bureau) : la copie d'écran, et la loupe par-dessus.
    fn peindre(&self, r: RectI) -> Vec<u32> {
        let mut v = Vec::with_capacity(r.w() as usize * r.h() as usize);
        let l = self.loupe;
        for y in r.y0..r.y1 {
            for x in r.x0..r.x1 {
                v.push(if l.contient(x, y) { self.image[(y - l.y0) as usize * l.w() as usize + (x - l.x0) as usize] } else { self.ecran.pixel(x, y).unwrap_or(0) });
            }
        }
        v
    }
}

thread_local! {
    static SESSION: RefCell<Option<Session>> = const { RefCell::new(None) };
}

unsafe extern "system" fn procedure(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let geste = match msg {
        wm::WM_LBUTTONDOWN => Some(Geste::Appui),
        wm::WM_LBUTTONUP => Some(Geste::Relache),
        wm::WM_RBUTTONDOWN => Some(Geste::AppuiDroit),
        wm::WM_RBUTTONUP => Some(Geste::RelacheDroit),
        wm::WM_KEYDOWN if wp == windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE as usize => Some(Geste::Echap),
        wm::WM_ACTIVATE if wp & 0xFFFF == 0 => Some(Geste::Perdue),
        wm::WM_DISPLAYCHANGE | wm::WM_CLOSE => Some(Geste::Perdue),
        _ => None,
    };
    // `try_borrow_mut` : un message reçu pendant un autre (destruction…) est laissé à Windows
    let traite = SESSION.with(|s| {
        let Ok(mut s) = s.try_borrow_mut() else { return false };
        let Some(s) = s.as_mut() else { return false };
        let (ox, oy) = (s.ecran.rect.x0, s.ecran.rect.y0);
        if matches!(msg, wm::WM_MOUSEMOVE | wm::WM_LBUTTONUP) {
            let (x, y) = (ox + (lp & 0xFFFF) as i16 as i32, oy + (lp >> 16 & 0xFFFF) as i16 as i32);
            if (x, y) != s.pos {
                let avant = s.loupe;
                s.viser(x, y);
                for r in [avant, s.loupe] {
                    let r = RECT { left: r.x0 - ox, top: r.y0 - oy, right: r.x1 - ox, bottom: r.y1 - oy };
                    unsafe { gdi::InvalidateRect(h, &r, 0) };
                }
            }
        }
        match geste.map(|g| s.boutons.suite(g)) {
            Some(Suite::Prendre) => s.fin = Some(s.ecran.pixel(s.pos.0, s.pos.1)),
            Some(Suite::Annuler) => s.fin = Some(None),
            _ => {}
        }
        if msg == wm::WM_PAINT {
            unsafe {
                let mut ps: gdi::PAINTSTRUCT = std::mem::zeroed();
                let dc = gdi::BeginPaint(h, &mut ps);
                let r = ps.rcPaint;
                let (w, ht) = (r.right - r.left, r.bottom - r.top);
                if w > 0 && ht > 0 {
                    let px = s.peindre(RectI::new(r.left + ox, r.top + oy, r.right + ox, r.bottom + oy));
                    gdi::SetDIBitsToDevice(dc, r.left, r.top, w as u32, ht as u32, 0, 0, 0, ht as u32, px.as_ptr().cast(), &entete(w, ht), gdi::DIB_RGB_COLORS);
                }
                gdi::EndPaint(h, &ps);
            }
            return true;
        }
        geste.is_some() || msg == wm::WM_ERASEBKGND
    });
    match msg {
        _ if !traite => unsafe { wm::DefWindowProcW(h, msg, wp, lp) },
        wm::WM_ERASEBKGND => 1,
        _ => 0,
    }
}

/// Montre la pipette et attend le choix (thread dédié).
fn choisir() -> Option<u32> {
    pixels_physiques();
    let ecran = copier_ecrans()?;
    let r = ecran.rect;
    let mut p = POINT { x: 0, y: 0 };
    let mut s = Session { ecran, pos: (0, 0), loupe: RectI::new(0, 0, 0, 0), image: Vec::new(), boutons: Boutons::default(), fin: None };
    unsafe {
        wm::GetCursorPos(&mut p);
        s.viser(p.x, p.y);
        SESSION.with(|x| *x.borrow_mut() = Some(s));
        let nom = utf16("SoclePipette");
        let inst = windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null());
        let mut c: wm::WNDCLASSW = std::mem::zeroed();
        c.lpfnWndProc = Some(procedure);
        (c.hInstance, c.lpszClassName) = (inst, nom.as_ptr());
        c.hCursor = wm::LoadCursorW(std::ptr::null_mut(), wm::IDC_CROSS);
        wm::RegisterClassW(&c); // déjà enregistrée la deuxième fois : sans effet
        let h = wm::CreateWindowExW(wm::WS_EX_TOPMOST | wm::WS_EX_TOOLWINDOW, nom.as_ptr(), nom.as_ptr(), wm::WS_POPUP, r.x0, r.y0, r.w() as i32, r.h() as i32, std::ptr::null_mut(), std::ptr::null_mut(), inst, std::ptr::null());
        let mut fin = None;
        if !h.is_null() {
            wm::ShowWindow(h, wm::SW_SHOW);
            wm::SetForegroundWindow(h);
            let mut m: wm::MSG = std::mem::zeroed();
            while wm::GetMessageW(&mut m, std::ptr::null_mut(), 0, 0) > 0 {
                wm::DispatchMessageW(&m);
                fin = SESSION.with(|x| x.borrow().as_ref().and_then(|s| s.fin));
                if fin.is_some() {
                    break;
                }
            }
            wm::DestroyWindow(h);
        }
        SESSION.with(|x| x.borrow_mut().take());
        fin.flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Écrans qui commencent à gauche et au-dessus de l'écran principal.
    fn ecran() -> Ecran {
        let rect = RectI::new(-200, -50, 300, 200);
        let px = (rect.y0..rect.y1).flat_map(|y| (rect.x0..rect.x1).map(move |x| ((x + 200) as u32) << 8 | (y + 50) as u32 | 0xFF00_0000)).collect();
        Ecran { rect, px }
    }

    #[test]
    fn pixel_exact_coordonnees_negatives() {
        let e = ecran();
        assert_eq!(e.pixel(-200, -50), Some(0));
        assert_eq!(e.pixel(-1, 10), Some(199 << 8 | 60), "octet alpha retiré");
        assert_eq!(e.pixel(299, 199), Some(499 << 8 | 249));
        assert_eq!((e.pixel(300, 0), e.pixel(0, -51)), (None, None));
    }

    #[test]
    fn clic_valide_droit_et_echap_annulent() {
        let mut b = Boutons::default();
        assert_eq!(b.suite(Geste::Relache), Suite::Continuer, "relâchement du clic qui a ouvert la pipette");
        assert_eq!(b.suite(Geste::RelacheDroit), Suite::Continuer);
        assert_eq!(b.suite(Geste::Appui), Suite::Continuer, "on attend le relâchement");
        assert_eq!(b.suite(Geste::Relache), Suite::Prendre);
        let mut b = Boutons::default();
        b.suite(Geste::AppuiDroit);
        assert_eq!(b.suite(Geste::RelacheDroit), Suite::Annuler);
        assert_eq!(Boutons::default().suite(Geste::Echap), Suite::Annuler);
        assert_eq!(Boutons::default().suite(Geste::Perdue), Suite::Annuler);
    }

    #[test]
    fn loupe_toujours_dans_l_ecran() {
        let gauche = RectI::new(-1920, -300, 0, 780);
        for k in [1.0, 1.25, 2.0] {
            for (x, y) in [(-1920, -300), (-1, 779), (-1920, 779), (-1, -300), (-900, 200)] {
                let r = place(x, y, gauche, k);
                assert!(r.x0 >= gauche.x0 && r.y0 >= gauche.y0 && r.x1 <= gauche.x1 && r.y1 <= gauche.y1, "{x},{y} ×{k} : {r:?}");
                assert!(!r.contient(x, y), "ne cache pas le pixel visé");
            }
        }
    }

    #[test]
    fn loupe_centree_sur_le_pixel() {
        let e = ecran();
        for k in [1.0, 1.5] {
            let (w, h, px) = loupe(&e, 10, 20, k);
            assert_eq!(px.len(), (w * h) as usize);
            let c = mesures(k).0;
            let m = 1 + AUTOUR * c + c / 2;
            assert_eq!(px[(m * w + m) as usize], e.pixel(10, 20).unwrap());
            assert_eq!(px[(m * w + m + 2 * c) as usize], e.pixel(12, 20).unwrap());
            let texte = px[((h - mesures(k).1) * w) as usize..].iter().filter(|&&p| p == 0xF2F4F7).count();
            assert!(texte > 20, "code hexa écrit ({texte})");
        }
    }

    #[test]
    fn pas_de_fenetre_en_test() {
        assert!(lancer(&egui::Context::default()).is_none());
    }
}
