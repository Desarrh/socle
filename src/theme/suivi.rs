//! **Déplacement d'une fenêtre dont le fond est calé sur le bureau** ([`super::Habillage::suivre`]).
//!
//! Sans cela : Windows déplace la fenêtre avec son ancienne image, puis l'appli se redessine ;
//! entre les deux, l'écran montre le fond décalé, et il « grésille ». Ici :
//! 1. Windows annonce la place **à venir** (`WM_WINDOWPOSCHANGING`), la fenêtre n'a pas encore bougé ;
//! 2. l'image de cette place est préparée en mémoire : copie du fond avec un décalage, et
//!    l'interface telle qu'elle est déjà dessinée (egui ne tourne pas, aucun flou n'est refait) ;
//! 3. on attend que l'écran vienne d'être rafraîchi (`DwmFlush`), on pose l'image, et on rend la
//!    main : la fenêtre bouge aussitôt. Les deux changements tombent dans le même rafraîchissement.

use super::bureau::{self, EcranPret, RectI};
use super::fond::Zone;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::{Dwm, Gdi as gdi};
use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging as wm;

/// Dessine l'interface déjà rendue par-dessus le fond (`0x00RRGGBB`, largeur, hauteur).
pub type Interface = Box<dyn FnMut(&mut [u32], usize, usize)>;

/// Ce qu'il faut pour refaire l'image de la fenêtre ailleurs, tenu à jour par `composer`.
pub(super) struct Scene {
    pub ecrans: Arc<Vec<EcranPret>>,
    pub hors: u32,
    pub zones: Vec<Zone>,
    pub taille: (usize, usize),
}

struct Suivi {
    interface: Interface,
    scene: Option<Scene>,
    image: Option<Image>,
    /// Interface extraite au premier déplacement après un dessin.
    pixels: Option<Extrait>,
}

/// Les seuls pixels non transparents de l'interface (texte, icônes, traits : quelques pour cent
/// de la fenêtre), par suites sur chaque ligne.
struct Extrait {
    /// Première suite de chaque ligne, puis la fin.
    lignes: Vec<u32>,
    /// (colonne, longueur)
    suites: Vec<(u32, u32)>,
    /// Début des pixels de chaque ligne dans `px`.
    debuts: Vec<u32>,
    px: Vec<u32>,
}

impl Extrait {
    fn de(px: &[u32], w: usize) -> Extrait {
        let mut e = Extrait { lignes: vec![0], suites: Vec::new(), debuts: vec![0], px: Vec::new() };
        for ligne in px.chunks_exact(w) {
            let mut x = 0;
            while x < w {
                if ligne[x] == 0 {
                    x += 1;
                    continue;
                }
                let d = x;
                while x < w && ligne[x] != 0 {
                    x += 1;
                }
                e.suites.push((d as u32, (x - d) as u32));
                e.px.extend_from_slice(&ligne[d..x]);
            }
            e.lignes.push(e.suites.len() as u32);
            e.debuts.push(e.px.len() as u32);
        }
        e
    }

    /// Pose l'interface sur les lignes de `bande`, à partir de la ligne `y0`.
    fn poser(&self, bande: &mut [u32], y0: usize, w: usize) {
        for (i, ligne) in bande.chunks_exact_mut(w).enumerate() {
            let y = y0 + i;
            let mut k = self.debuts[y] as usize;
            for &(x, n) in &self.suites[self.lignes[y] as usize..self.lignes[y + 1] as usize] {
                let (x, n) = (x as usize, n as usize);
                for (d, &s) in ligne[x..x + n].iter_mut().zip(&self.px[k..k + n]) {
                    *d = melanger(*d, s);
                }
                k += n;
            }
        }
    }
}

/// `s` (prémultiplié, opacité dans l'octet de poids fort) posé sur `d`, arrondi au plus proche.
#[inline]
fn melanger(d: u32, s: u32) -> u32 {
    let a = 255 - (s >> 24);
    let deux = |v: u32| {
        let t = v * a + 0x0080_0080;
        ((t + (t >> 8 & 0x00FF_00FF)) >> 8) & 0x00FF_00FF
    };
    let (rb, v) = (deux(d & 0x00FF_00FF) + (s & 0x00FF_00FF), deux(d >> 8 & 0xFF) + (s >> 8 & 0xFF));
    // (couleur additive : peut dépasser 255)
    let plein = |x: u32| if x > 255 { 255 } else { x };
    plein(rb >> 16) << 16 | plein(v) << 8 | plein(rb & 0xFFFF)
}

/// Temps passé, en nanosecondes : préparer l'image, la poser ; et nombre d'images (mesures).
static MESURES: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// Images posées pendant des déplacements, et leur coût moyen en ms : préparation, pose.
#[doc(hidden)]
pub fn mesures() -> (u64, f64, f64) {
    let [p, b, n] = [0, 1, 2].map(|i| MESURES[i].load(Ordering::Relaxed));
    (n, p as f64 / 1e6 / n.max(1) as f64, b as f64 / 1e6 / n.max(1) as f64)
}

thread_local! {
    /// Par fenêtre, sur le thread qui la possède (c'est lui qui reçoit ses messages).
    static SUIVIS: RefCell<HashMap<isize, Suivi>> = RefCell::new(HashMap::new());
}

const ID: usize = 0x50C1E;

/// Commence à suivre `hwnd` (à appeler sur le thread de la fenêtre). Faux si Windows refuse.
pub(super) fn installer(hwnd: isize, interface: Interface) -> bool {
    SUIVIS.with(|s| s.borrow_mut().insert(hwnd, Suivi { interface, scene: None, image: None, pixels: None }));
    let ok = unsafe { SetWindowSubclass(hwnd as HWND, Some(procedure), ID, 0) } != 0;
    if !ok {
        SUIVIS.with(|s| s.borrow_mut().remove(&hwnd));
    }
    ok
}

/// Nouvelle scène, ou `None` quand le fond n'est plus calé : la fenêtre se déplace normalement.
pub(super) fn scene(hwnd: isize, scene: Option<Scene>) {
    SUIVIS.with(|s| {
        if let Ok(mut s) = s.try_borrow_mut()
            && let Some(s) = s.get_mut(&hwnd)
        {
            if scene.is_none() {
                s.image = None;
            }
            // l'appli vient de dessiner : l'interface extraite n'est plus la bonne
            s.pixels = None;
            s.scene = scene;
        }
    });
}

/// Image GDI en mémoire, prête à poser sur la fenêtre.
struct Image {
    dc: gdi::HDC,
    bmp: gdi::HBITMAP,
    avant: gdi::HGDIOBJ,
    bits: *mut u32,
    taille: (usize, usize),
}

impl Image {
    fn new(w: usize, h: usize) -> Option<Image> {
        unsafe {
            let dc = gdi::CreateCompatibleDC(std::ptr::null_mut());
            let mut b: gdi::BITMAPINFO = std::mem::zeroed();
            b.bmiHeader.biSize = size_of::<gdi::BITMAPINFOHEADER>() as u32;
            (b.bmiHeader.biWidth, b.bmiHeader.biHeight) = (w as i32, -(h as i32));
            (b.bmiHeader.biPlanes, b.bmiHeader.biBitCount) = (1, 32);
            let mut bits = std::ptr::null_mut();
            let bmp = gdi::CreateDIBSection(dc, &b, gdi::DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
            if bmp.is_null() || bits.is_null() {
                gdi::DeleteDC(dc);
                return None;
            }
            let avant = gdi::SelectObject(dc, bmp);
            Some(Image { dc, bmp, avant, bits: bits.cast(), taille: (w, h) })
        }
    }

    fn pixels(&mut self) -> &mut [u32] {
        unsafe {
            gdi::GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, self.taille.0 * self.taille.1)
        }
    }
}

impl Drop for Image {
    fn drop(&mut self) {
        unsafe {
            gdi::SelectObject(self.dc, self.avant);
            gdi::DeleteObject(self.bmp);
            gdi::DeleteDC(self.dc);
        }
    }
}

/// La fenêtre va-t-elle seulement changer de place ? Rend son déplacement.
fn deplacement(p: &wm::WINDOWPOS, actuel: RectI) -> Option<(i32, i32)> {
    let taille = p.flags & wm::SWP_NOSIZE != 0 || (p.cx, p.cy) == (actuel.w() as i32, actuel.h() as i32);
    let d = (p.x - actuel.x0, p.y - actuel.y0);
    (p.flags & (wm::SWP_NOMOVE | wm::SWP_HIDEWINDOW | wm::SWP_SHOWWINDOW) == 0 && taille && d != (0, 0)).then_some(d)
}

impl Suivi {
    /// Prépare l'image de la fenêtre dont le contenu sera en `o`, et la pose juste après un
    /// rafraîchissement de l'écran.
    fn avancer(&mut self, hwnd: HWND, o: (i32, i32)) {
        let Some(s) = &self.scene else { return };
        let (w, h) = s.taille;
        if self.image.as_ref().is_none_or(|i| i.taille != s.taille) {
            self.image = Image::new(w, h);
        }
        let Some(image) = &mut self.image else { return };
        let t = Instant::now();
        let px = image.pixels();
        let interface = self.pixels.get_or_insert_with(|| {
            px.fill(0);
            (self.interface)(px, w, h);
            Extrait::de(px, w)
        });
        // par bandes : recopier une grande fenêtre est limité par la mémoire, pas par le calcul
        let hauteur = h.div_ceil(if w * h > 1_000_000 { 4 } else { 1 });
        std::thread::scope(|fils| {
            let mut bandes = px.chunks_mut(w * hauteur).enumerate();
            let (premiere, interface) = (bandes.next(), &*interface);
            let faire = |(i, bande): (usize, &mut [u32])| {
                bureau::copier_bande(&s.ecrans, s.hors, bande, i * hauteur, w, h, o, &s.zones);
                interface.poser(bande, i * hauteur, w);
            };
            for b in bandes {
                fils.spawn(move || faire(b));
            }
            premiere.map(faire);
        });
        MESURES[0].fetch_add(t.elapsed().as_nanos() as u64, Ordering::Relaxed);
        unsafe {
            Dwm::DwmFlush();
        }
        let t = Instant::now();
        unsafe {
            let dc = gdi::GetDC(hwnd);
            gdi::BitBlt(dc, 0, 0, w as i32, h as i32, image.dc, 0, 0, gdi::SRCCOPY);
            gdi::ReleaseDC(hwnd, dc);
            gdi::GdiFlush();
        }
        MESURES[1].fetch_add(t.elapsed().as_nanos() as u64, Ordering::Relaxed);
        MESURES[2].fetch_add(1, Ordering::Relaxed);
    }
}

unsafe extern "system" fn procedure(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    match msg {
        wm::WM_WINDOWPOSCHANGING => {
            // les autres d'abord : winit peut corriger la place
            let r = unsafe { DefSubclassProc(h, msg, wp, lp) };
            let p = unsafe { &*(lp as *const wm::WINDOWPOS) };
            let mut f: RECT = unsafe { std::mem::zeroed() };
            let mut c = POINT { x: 0, y: 0 };
            let visible = unsafe { wm::GetWindowRect(h, &mut f) != 0 && gdi::ClientToScreen(h, &mut c) != 0 && wm::IsWindowVisible(h) != 0 && wm::IsIconic(h) == 0 };
            if visible
                && let Some((dx, dy)) = deplacement(p, RectI::new(f.left, f.top, f.right, f.bottom))
            {
                SUIVIS.with(|s| {
                    // (pris : l'appli est en train de dessiner, elle le fera à la bonne place)
                    if let Ok(mut s) = s.try_borrow_mut()
                        && let Some(s) = s.get_mut(&(h as isize))
                    {
                        s.avancer(h, (c.x + dx, c.y + dy));
                    }
                });
            }
            r
        }
        wm::WM_EXITSIZEMOVE => {
            // plus besoin de l'image de travail (autant de mémoire que la fenêtre)
            SUIVIS.with(|s| {
                if let Ok(mut s) = s.try_borrow_mut()
                    && let Some(s) = s.get_mut(&(h as isize))
                {
                    (s.image, s.pixels) = (None, None);
                }
            });
            unsafe { DefSubclassProc(h, msg, wp, lp) }
        }
        wm::WM_NCDESTROY => {
            SUIVIS.with(|s| s.try_borrow_mut().ok().map(|mut s| s.remove(&(h as isize))));
            unsafe {
                RemoveWindowSubclass(h, Some(procedure), ID);
                DefSubclassProc(h, msg, wp, lp)
            }
        }
        _ => unsafe { DefSubclassProc(h, msg, wp, lp) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interface_extraite_puis_reposee() {
        // au hasard : transparent, opaque, à moitié, additif (opacité 0 mais couleur)
        let (w, h) = (97usize, 31usize);
        let mut g = 1u32;
        let mut hasard = || { g = g.wrapping_mul(1664525).wrapping_add(1013904223); g >> 8 };
        let ui: Vec<u32> = (0..w * h).map(|_| match hasard() % 5 { 0 | 1 => 0, 2 => 0xFF00_0000 | hasard() & 0xFF_FFFF, 3 => 0x8000_0000 | hasard() & 0x7F_7F7F, _ => hasard() & 0x3F_3F3F }).collect();
        let fond: Vec<u32> = (0..w * h).map(|_| hasard() & 0xFF_FFFF).collect();
        let e = Extrait::de(&ui, w);
        let mut buf = fond.clone();
        for (i, b) in buf.chunks_mut(w * 8).enumerate() {
            e.poser(b, i * 8, w);
        }
        for i in 0..w * h {
            let a = 255 - (ui[i] >> 24);
            for k in [0, 8, 16] {
                let attendu = (((fond[i] >> k & 255) * a) as f32 / 255.0).round() as u32 + (ui[i] >> k & 255);
                assert_eq!(buf[i] >> k & 255, attendu.min(255), "pixel {i}");
            }
        }
    }

    #[test]
    fn seuls_les_vrais_deplacements_comptent() {
        let r = RectI::new(100, 50, 900, 650);
        let p = |x, y, cx, cy, flags| wm::WINDOWPOS { hwnd: std::ptr::null_mut(), hwndInsertAfter: std::ptr::null_mut(), x, y, cx, cy, flags };
        assert_eq!(deplacement(&p(130, 45, 800, 600, 0), r), Some((30, -5)));
        assert_eq!(deplacement(&p(130, 45, 0, 0, wm::SWP_NOSIZE), r), Some((30, -5)));
        assert_eq!(deplacement(&p(100, 50, 800, 600, 0), r), None, "sur place");
        assert_eq!(deplacement(&p(130, 45, 810, 600, 0), r), None, "redimensionnement : l'appli se redessine");
        assert_eq!(deplacement(&p(0, 0, 0, 0, wm::SWP_NOMOVE | wm::SWP_NOSIZE), r), None, "ordre des fenêtres");
        assert_eq!(deplacement(&p(130, 45, 800, 600, wm::SWP_HIDEWINDOW), r), None);
    }
}
