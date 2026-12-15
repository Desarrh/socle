//! **Fond d'écran Windows calé sur le bureau** : la fenêtre se comporte comme une vitre. Chaque
//! écran a une image préparée une seule fois, à sa taille, sur un thread ; dessiner une image de
//! la fenêtre revient ensuite à recopier ces pixels avec un décalage (celui de la fenêtre).
//!
//! - L'image nette de chaque écran est un fichier **projeté en mémoire**
//!   (`%LOCALAPPDATA%\Socle\bureau\*.px`) : toutes les applis partagent les mêmes pages, et seules
//!   celles affichées comptent.
//! - Le verre dépoli (flou et teinte, exactement ceux des réglages) est propre à chaque appli, à
//!   demi-résolution dès que le flou le permet.
//! - [`Veille`] attend les changements de fond d'écran dans le registre, sans jamais sonder.

use super::couleur;
use super::fin::{Fin, flou_continu, variance};
use super::fond::{self, Calques, Fond, Teintes, Zone};
use crate::Cancel;
use image::RgbaImage;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// Rectangle en pixels physiques du bureau (l'écran principal commence en 0, 0).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RectI {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl RectI {
    pub const fn new(x0: i32, y0: i32, x1: i32, y1: i32) -> Self {
        RectI { x0, y0, x1, y1 }
    }
    pub fn w(&self) -> u32 {
        (self.x1 - self.x0).max(0) as u32
    }
    pub fn h(&self) -> u32 {
        (self.y1 - self.y0).max(0) as u32
    }
    fn union(self, o: RectI) -> RectI {
        RectI::new(self.x0.min(o.x0), self.y0.min(o.y0), self.x1.max(o.x1), self.y1.max(o.y1))
    }
    pub(super) fn contient(&self, x: i32, y: i32) -> bool {
        x >= self.x0 && x < self.x1 && y >= self.y0 && y < self.y1
    }
}

/// Mode d'ajustement du fond d'écran (Paramètres → Personnalisation → Arrière-plan).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ajustement {
    Remplir,
    Ajuster,
    Etirer,
    Centrer,
    Mosaique,
    /// Une seule image sur tous les écrans.
    Etendre,
}

/// Un écran et son image (`None` : couleur unie).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EcranBureau {
    pub rect: RectI,
    pub image: Option<PathBuf>,
}

/// Le bureau tel que Windows le dessine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bureau {
    pub ecrans: Vec<EcranBureau>,
    pub mode: Ajustement,
    /// Couleur derrière une image qui ne couvre pas l'écran, `0x00RRGGBB`.
    pub couleur: u32,
}

impl Bureau {
    fn total(&self) -> RectI {
        self.ecrans.iter().map(|e| e.rect).reduce(RectI::union).unwrap_or(RectI::new(0, 0, 1, 1))
    }
}

// ---------------------------------------------------------------------------------------------
// Lecture du bureau
// ---------------------------------------------------------------------------------------------

static IMPOSE: std::sync::Mutex<Option<Bureau>> = std::sync::Mutex::new(None);

/// Fait croire à un autre bureau (captures, tests) : le vrai fond d'écran n'est jamais touché.
#[doc(hidden)]
pub fn imposer(b: Option<Bureau>) {
    *IMPOSE.lock().unwrap_or_else(|e| e.into_inner()) = b;
}

pub(super) fn impose() -> Option<Bureau> {
    IMPOSE.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Lit les écrans, leur image, le mode et la couleur (`IDesktopWallpaper`). À appeler sur un
/// thread à soi : initialise COM et le rend conscient du DPI de chaque écran.
pub fn lire() -> Result<Bureau, String> {
    if let Some(b) = impose() {
        return Ok(b);
    }
    use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize};
    use windows::Win32::UI::Shell::{DWPOS_CENTER, DWPOS_FIT, DWPOS_SPAN, DWPOS_STRETCH, DWPOS_TILE, DesktopWallpaper, IDesktopWallpaper};
    use windows::core::{PCWSTR, PWSTR};
    struct Com(bool);
    impl Drop for Com {
        fn drop(&mut self) {
            if self.0 {
                unsafe { CoUninitialize() };
            }
        }
    }
    let texte = |p: PWSTR| unsafe {
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0.cast()));
        s
    };
    pixels_physiques();
    unsafe {
        let _com = Com(CoInitializeEx(None, COINIT_MULTITHREADED).is_ok());
        let e = |e: windows::core::Error| e.message();
        let d: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL).map_err(e)?;
        let mode = match d.GetPosition().map_err(e)? {
            DWPOS_CENTER => Ajustement::Centrer,
            DWPOS_TILE => Ajustement::Mosaique,
            DWPOS_STRETCH => Ajustement::Etirer,
            DWPOS_FIT => Ajustement::Ajuster,
            DWPOS_SPAN => Ajustement::Etendre,
            _ => Ajustement::Remplir,
        };
        let c = d.GetBackgroundColor().map(|c| c.0).unwrap_or(0); // 0x00BBGGRR
        let couleur = (c & 0xFF) << 16 | (c & 0xFF00) | (c >> 16 & 0xFF);
        let mut ecrans = Vec::new();
        for i in 0..d.GetMonitorDevicePathCount().map_err(e)? {
            let Ok(id) = d.GetMonitorDevicePathAt(i) else { continue };
            let id16: Vec<u16> = texte(id).encode_utf16().chain([0]).collect();
            let id = PCWSTR(id16.as_ptr());
            // un écran connu mais débranché n'a pas de rectangle
            let Ok(r) = d.GetMonitorRECT(id) else { continue };
            let rect = RectI::new(r.left, r.top, r.right, r.bottom);
            if rect.w() == 0 || rect.h() == 0 {
                continue;
            }
            let chemin = d.GetWallpaper(id).map(texte).unwrap_or_default();
            let image = (!chemin.is_empty()).then(|| PathBuf::from(chemin)).and_then(|p| if p.is_file() { Some(p) } else { fond::fond_windows() });
            ecrans.push(EcranBureau { rect, image });
        }
        if ecrans.is_empty() {
            return Err(crate::tr!("aucune image trouvée pour ce fond").to_string());
        }
        Ok(Bureau { ecrans, mode, couleur })
    }
}

/// Le thread appelant voit les coordonnées d'écran en pixels physiques, même avec des écrans
/// d'échelles différentes.
pub(crate) fn pixels_physiques() {
    use windows_sys::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext};
    unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

/// Position à l'écran du coin haut-gauche du contenu de la fenêtre, en pixels physiques.
pub(crate) fn origine(hwnd: isize) -> Option<(i32, i32)> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    let mut p = POINT { x: 0, y: 0 };
    (unsafe { ClientToScreen(hwnd as _, &mut p) } != 0).then_some((p.x, p.y))
}

// ---------------------------------------------------------------------------------------------
// Placement de l'image
// ---------------------------------------------------------------------------------------------

/// Rectangle du bureau couvert par une image de `iw × ih` (une seule tuile pour la mosaïque, qui
/// part du coin de l'écran principal).
pub fn placer(mode: Ajustement, iw: u32, ih: u32, ecran: RectI, total: RectI) -> RectI {
    let zone = if mode == Ajustement::Etendre { total } else { ecran };
    let (zw, zh, fw, fh) = (zone.w() as f64, zone.h() as f64, iw.max(1) as f64, ih.max(1) as f64);
    let (w, h) = match mode {
        Ajustement::Mosaique => return RectI::new(0, 0, iw as i32, ih as i32),
        Ajustement::Centrer => (fw, fh),
        Ajustement::Etirer => (zw, zh),
        Ajustement::Remplir | Ajustement::Etendre => {
            let s = (zw / fw).max(zh / fh);
            (fw * s, fh * s)
        }
        Ajustement::Ajuster => {
            let s = (zw / fw).min(zh / fh);
            (fw * s, fh * s)
        }
    };
    let (w, h) = ((w.round() as i32).max(1), (h.round() as i32).max(1));
    let x = zone.x0 + (zone.w() as i32 - w).div_euclid(2);
    let y = zone.y0 + (zone.h() as i32 - h).div_euclid(2);
    RectI::new(x, y, x + w, y + h)
}

/// Pixels d'un écran : l'image placée comme Windows la place, sur la couleur du bureau. `img`
/// peut être une version réduite de l'image `iw × ih`.
pub fn dessiner_ecran(img: &RgbaImage, (iw, ih): (u32, u32), mode: Ajustement, ecran: RectI, total: RectI, couleur: u32) -> Vec<u32> {
    let r = placer(mode, iw, ih, ecran, total);
    let redim;
    let img = if img.dimensions() == (r.w(), r.h()) {
        img
    } else {
        redim = image::imageops::resize(img, r.w(), r.h(), image::imageops::FilterType::Triangle);
        &redim
    };
    let (w, h) = (ecran.w() as usize, ecran.h() as usize);
    let mut out = vec![couleur; w * h];
    let (tw, th) = (r.w() as i32, r.h() as i32);
    let brut = img.as_raw();
    for (y, ligne) in out.chunks_exact_mut(w).enumerate() {
        let mut sy = ecran.y0 + y as i32 - r.y0;
        if mode == Ajustement::Mosaique {
            sy = sy.rem_euclid(th);
        } else if sy < 0 || sy >= th {
            continue;
        }
        let src = &brut[sy as usize * tw as usize * 4..][..tw as usize * 4];
        for (x, d) in ligne.iter_mut().enumerate() {
            let mut sx = ecran.x0 + x as i32 - r.x0;
            if mode == Ajustement::Mosaique {
                sx = sx.rem_euclid(tw);
            } else if sx < 0 || sx >= tw {
                continue;
            }
            let p = &src[sx as usize * 4..][..4];
            *d = (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32;
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Pixels nets, partagés entre les applis
// ---------------------------------------------------------------------------------------------

/// Pixels `0x00RRGGBB` : en mémoire, ou dans un fichier projeté (lecture seule).
pub enum Pixels {
    Memoire(Vec<u32>),
    Fichier { vue: *const u32, debut: usize, n: usize },
}

// la vue est en lecture seule et vit aussi longtemps que la valeur
unsafe impl Send for Pixels {}
unsafe impl Sync for Pixels {}

impl std::ops::Deref for Pixels {
    type Target = [u32];
    fn deref(&self) -> &[u32] {
        match self {
            Pixels::Memoire(v) => v,
            Pixels::Fichier { vue, debut, n } => unsafe { std::slice::from_raw_parts(vue.add(*debut), *n) },
        }
    }
}

impl Drop for Pixels {
    fn drop(&mut self) {
        if let Pixels::Fichier { vue, .. } = self {
            use windows_sys::Win32::System::Memory::{MEMORY_MAPPED_VIEW_ADDRESS, UnmapViewOfFile};
            unsafe { UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: *vue as *mut _ }) };
        }
    }
}

/// En-tête des fichiers `.px` (en `u32`) : marque, largeur, hauteur, puis réserve.
const ENTETE: usize = 8;
const MARQUE: u32 = 0x3158_5053; // « SPX1 »

/// Image nette d'un écran, et sa réduction au quart (dont le verre est tiré sans relire les
/// pixels nets).
struct Net {
    px: Pixels,
    quart: Vec<u32>,
}

fn quart_de(w: u32, h: u32) -> (usize, usize) {
    (w.div_ceil(4) as usize, h.div_ceil(4) as usize)
}

/// Réduction par quatre (moyenne des blocs).
pub(super) fn reduire(px: &[u32], w: usize, h: usize) -> Vec<u32> {
    let (qw, qh) = quart_de(w as u32, h as u32);
    let mut out = Vec::with_capacity(qw * qh);
    for qy in 0..qh {
        for qx in 0..qw {
            let (mut r, mut g, mut b, mut n) = (0u32, 0u32, 0u32, 0u32);
            for y in qy * 4..(qy * 4 + 4).min(h) {
                for &p in &px[y * w + qx * 4..y * w + (qx * 4 + 4).min(w)] {
                    r += p >> 16 & 255;
                    g += p >> 8 & 255;
                    b += p & 255;
                    n += 1;
                }
            }
            out.push((r + n / 2) / n << 16 | (g + n / 2) / n << 8 | (b + n / 2) / n);
        }
    }
    out
}

fn projeter(f: &Path, w: u32, h: u32) -> Option<Net> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Memory::{CreateFileMappingW, FILE_MAP_READ, MapViewOfFile, PAGE_READONLY};
    let n = w as usize * h as usize;
    let (qw, qh) = quart_de(w, h);
    let file = std::fs::File::open(f).ok()?;
    if file.metadata().ok()?.len() != ((ENTETE + n + qw * qh) * 4) as u64 {
        return None;
    }
    let vue = unsafe {
        let m = CreateFileMappingW(file.as_raw_handle(), std::ptr::null(), PAGE_READONLY, 0, 0, std::ptr::null());
        if m.is_null() {
            return None;
        }
        let v = MapViewOfFile(m, FILE_MAP_READ, 0, 0, 0);
        CloseHandle(m);
        v.Value as *const u32
    };
    if vue.is_null() {
        return None;
    }
    let px = Pixels::Fichier { vue, debut: ENTETE, n };
    // (la longueur est vérifiée : en-tête et quart sont dans la vue)
    let (entete, quart) = unsafe { (std::slice::from_raw_parts(vue, 3), std::slice::from_raw_parts(vue.add(ENTETE + n), qw * qh)) };
    (entete == [MARQUE, w, h]).then(|| Net { quart: quart.to_vec(), px })
}

/// Nom de fichier d'une image placée : tout ce qui change les pixels.
fn cle(b: &Bureau, e: &EcranBureau) -> String {
    let mut s = format!("{:?}|{:?}|{:?}|{:06x}|{:?}", e.image, e.rect, b.mode, b.couleur, (b.mode == Ajustement::Etendre).then(|| b.total()));
    if let Some(m) = e.image.as_ref().and_then(|p| std::fs::metadata(p).ok()) {
        s.push_str(&format!("|{}|{:?}", m.len(), m.modified().ok()));
    }
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in s.bytes() {
        h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3);
    }
    format!("{h:016x}.px")
}

fn charger(dossier: &Path, b: &Bureau, e: &EcranBureau, cancel: &Cancel) -> Result<Net, String> {
    let (w, h) = (e.rect.w(), e.rect.h());
    let Some(chemin) = &e.image else {
        let (qw, qh) = quart_de(w, h);
        return Ok(Net { px: Pixels::Memoire(vec![b.couleur; w as usize * h as usize]), quart: vec![b.couleur; qw * qh] });
    };
    let f = dossier.join(cle(b, e));
    if let Some(n) = projeter(&f, w, h) {
        return Ok(n);
    }
    // décodage réduit seulement si l'image doit l'être
    let dims = image::ImageReader::open(chemin).ok().and_then(|r| r.with_guessed_format().ok()).and_then(|r| r.into_dimensions().ok());
    let img = match dims {
        Some((iw, ih)) => {
            let r = placer(b.mode, iw, ih, e.rect, b.total());
            crate::images::thumbnail(chemin, r.w().max(r.h()).min(iw.max(ih)), cancel)?
        }
        None => crate::images::decode(chemin, cancel)?,
    };
    if cancel.is_cancelled() {
        return Err(String::new());
    }
    // dimensions inverses : photo tournée au décodage (EXIF)
    let (iw, ih) = img.dimensions();
    let dims = match dims {
        Some((a, b)) if (a > b) == (iw > ih) => (a, b),
        Some((a, b)) => (b, a),
        None => (iw, ih),
    };
    let px = dessiner_ecran(&img, dims, b.mode, e.rect, b.total(), b.couleur);
    drop(img);
    let quart = reduire(&px, w as usize, h as usize);
    let mut octets = Vec::with_capacity((ENTETE + px.len() + quart.len()) * 4);
    for v in [MARQUE, w, h, 0, 0, 0, 0, 0].iter().chain(&px).chain(&quart) {
        octets.extend_from_slice(&v.to_ne_bytes());
    }
    if crate::paths::write_atomic(&f, &octets).is_ok() {
        drop(octets);
        if let Some(n) = projeter(&f, w, h) {
            return Ok(n);
        }
    }
    Ok(Net { px: Pixels::Memoire(px), quart })
}

/// Garde les images des écrans actuels et les plus récentes (un fichier encore projeté par une
/// autre appli ne peut pas être effacé : il le sera la fois suivante).
fn menage(dossier: &Path, b: &Bureau) {
    let gardes: Vec<String> = b.ecrans.iter().map(|e| cle(b, e)).collect();
    let mut v: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(dossier)
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.path().extension().is_some_and(|x| x == "px") && !gardes.iter().any(|g| e.file_name() == g.as_str()))
                .map(|e| (e.metadata().and_then(|m| m.modified()).unwrap_or(std::time::SystemTime::UNIX_EPOCH), e.path()))
                .collect()
        })
        .unwrap_or_default();
    v.sort_by_key(|a| std::cmp::Reverse(a.0));
    for (_, p) in v.into_iter().skip(2) {
        let _ = std::fs::remove_file(p);
    }
}

// ---------------------------------------------------------------------------------------------
// Habillage d'un écran : flou, voile, verre
// ---------------------------------------------------------------------------------------------

/// Un calque : pleine résolution, ou moitié (chaque pixel couvre 2 × 2 pixels de l'écran).
struct Calque {
    px: Pixels,
    w: usize,
    demi: bool,
}

/// Écran prêt à recopier.
pub struct EcranPret {
    pub rect: RectI,
    base: Calque,
    /// `None` : flou et teinte à 0, le verre est l'image elle-même.
    verre: Option<Calque>,
    /// Image réduite (480 px de large au plus), pour l'aperçu et l'accent.
    petit: (u32, u32, Vec<u32>),
}

/// Teinte du verre tant que l'utilisateur n'a rien choisi : celle de l'appli, ou plus s'il le faut
/// pour que le texte se lise (4,5 de contraste) presque partout. La même partout : le curseur la
/// montre, et le bouger part d'elle sans à-coup.
fn teinte_auto(nets: &[(RectI, Net)], f: &Fond, t: Teintes) -> f32 {
    let clair = couleur::luminance(t.texte) > couleur::luminance(t.verre);
    nets.iter().fold(f.verre.clamp(0.0, 1.0), |a, (r, net)| {
        let (qw, qh) = quart_de(r.w(), r.h());
        let mut q = Fin::depuis(&net.quart, qw, qh);
        q.flouter((variance(f.flou.clamp(0.0, 1.0) * 64.0) + variance(f.flou_verre.clamp(0.0, 1.0) * 40.0)) / 16.0);
        q.teinter(t.fond, f.voile);
        a.max(couleur::opacite_min(fond::centile(&q.vers_u32(), if clair { 0.95 } else { 0.05 }), t.verre, t.texte, couleur::CONTRASTE_TEXTE))
    })
}

/// `f` : flou et voile de l'image, flou du verre ; `teinte` : celle du verre.
fn habiller(net: Net, rect: RectI, f: &Fond, t: Teintes, teinte: f32) -> EcranPret {
    let (w, h) = (rect.w() as usize, rect.h() as usize);
    let (qw, qh) = quart_de(rect.w(), rect.h());
    let (v_fond, v_verre) = (variance(f.flou.clamp(0.0, 1.0) * 64.0), variance(f.flou_verre.clamp(0.0, 1.0) * 40.0));
    let calque = |(px, demi): (Vec<u32>, bool)| Calque { px: Pixels::Memoire(px), w: if demi { w.div_ceil(2) } else { w }, demi };
    // réduction tirée du quart : relire l'image nette chargerait tout son fichier en mémoire
    let pw = rect.w().min(480);
    let ph = (rect.h() * pw / rect.w()).max(1);
    let mut petit: Vec<u32> = (0..ph as usize).flat_map(|y| (0..pw as usize).map(move |x| (x, y))).map(|(x, y)| net.quart[y * qh / ph as usize * qw + x * qw / pw as usize]).collect();
    fond::teinter(&mut petit, t.fond, f.voile);

    // le verre prolonge l'image : à 0 de flou et de teinte, c'est elle, voile et flou compris
    let verre = (v_verre > 0.0 || teinte > 0.0).then(|| {
        calque(flou_continu(&net.px, &net.quart, w, h, v_fond + v_verre, |x| {
            x.teinter(t.fond, f.voile);
            x.teinter(t.verre, teinte);
        }))
    });
    let base = if v_fond > 0.0 || f.voile > 0.0 { calque(flou_continu(&net.px, &net.quart, w, h, v_fond, |x| x.teinter(t.fond, f.voile))) } else { Calque { px: net.px, w, demi: false } };
    EcranPret { rect, base, verre, petit: (pw, ph, petit) }
}

/// Tout le travail d'un thread : chaque écran prêt, plus un résumé réduit (aperçu, accent,
/// lisibilité) de l'écran où se trouve `fenetre`, et la teinte du verre appliquée.
pub(crate) fn preparer(dossier: &Path, b: &Bureau, fenetre: (i32, i32), f: &Fond, t: Teintes, cancel: &Cancel) -> Result<(Vec<EcranPret>, Calques, f32), String> {
    let mut nets = Vec::new();
    for e in &b.ecrans {
        // une image illisible laisse la couleur du bureau, comme Windows
        let net = match charger(dossier, b, e, cancel) {
            Err(m) if cancel.is_cancelled() => return Err(m),
            Err(_) => charger(dossier, b, &EcranBureau { image: None, ..e.clone() }, cancel)?,
            Ok(n) => n,
        };
        nets.push((e.rect, net));
    }
    menage(dossier, b);
    // choisie par l'utilisateur : tenue telle quelle, jusqu'à 0
    let teinte = if f.exact { f.verre.clamp(0.0, 1.0) } else { teinte_auto(&nets, f, t) };
    let mut prets = Vec::new();
    for (rect, net) in nets {
        if cancel.is_cancelled() {
            return Err(String::new());
        }
        prets.push(habiller(net, rect, f, t, teinte));
    }
    let i = b.ecrans.iter().position(|e| e.rect.contient(fenetre.0, fenetre.1)).unwrap_or(0);
    let resume = resumer(&prets[i], b.ecrans[i].image.clone(), t, teinte);
    Ok((prets, resume, teinte))
}

/// Calques réduits d'un écran.
fn resumer(e: &EcranPret, chemin: Option<PathBuf>, t: Teintes, teinte: f32) -> Calques {
    let (w, h, base) = e.petit.clone();
    let mut verre = base.clone();
    fond::teinter(&mut verre, t.verre, teinte);
    let lt = couleur::luminance(t.texte);
    let clair = lt > couleur::luminance(t.verre);
    let pire = fond::centile(&base, if clair { 0.995 } else { 0.005 });
    Calques {
        w,
        h,
        accent: couleur::dominante(&base, 7).map(|c| couleur::accent_lisible(c, t.verre)),
        texte_lisible_sur_base: fond::lisible(pire, lt, clair, couleur::CONTRASTE_TEXTE),
        verre_lisible: fond::lisible(fond::centile(e.verre.as_ref().map_or(&verre, |v| &v.px), if clair { 0.95 } else { 0.05 }), lt, clair, couleur::CONTRASTE_TEXTE - 0.1),
        voile_min: couleur::opacite_min(pire, t.verre, t.texte, couleur::CONTRASTE_TEXTE),
        base,
        bw: w,
        bh: h,
        verre,
        vw: w,
        vh: h,
        chemin,
    }
}

// ---------------------------------------------------------------------------------------------
// Copie dans le tampon de rendu
// ---------------------------------------------------------------------------------------------

/// Recopie la ligne `sy` de l'écran, colonnes `sx..sx + dst.len()`.
fn copier_ligne(c: &Calque, sx: usize, sy: usize, dst: &mut [u32]) {
    if !c.demi {
        let d = sy * c.w + sx;
        dst.copy_from_slice(&c.px[d..d + dst.len()]);
        return;
    }
    let ligne = &c.px[sy / 2 * c.w..(sy / 2 + 1) * c.w];
    let impair = sx % 2; // le premier pixel source n'est couvert qu'à moitié
    let mut src = sx / 2;
    let (tete, reste) = dst.split_at_mut(impair.min(dst.len()));
    if let [d] = tete {
        *d = ligne[src];
        src += 1;
    }
    for (d, &p) in reste.chunks_mut(2).zip(&ligne[src..]) {
        d.fill(p);
    }
}

/// Remplit la fenêtre (`w × h`, coin à `origine` sur le bureau) : l'image à sa vraie place, le
/// verre dépoli dans chaque zone, `hors` là où il n'y a pas d'écran.
pub fn copier(ecrans: &[EcranPret], hors: u32, buf: &mut [u32], w: usize, h: usize, (ox, oy): (i32, i32), zones: &[Zone]) {
    if buf.len() >= w * h && w > 0 {
        copier_bande(ecrans, hors, &mut buf[..w * h], 0, w, h, (ox, oy), zones);
    }
}

/// [`copier`] pour les seules lignes de `bande`, à partir de la ligne `y0` de la fenêtre.
pub(super) fn copier_bande(ecrans: &[EcranPret], hors: u32, bande: &mut [u32], y0: usize, w: usize, h: usize, (ox, oy): (i32, i32), zones: &[Zone]) {
    let mut segs = Vec::with_capacity(zones.len());
    for (i, ligne) in bande.chunks_exact_mut(w).enumerate() {
        let y = y0 + i;
        fond::segments(zones, y, w, h, &mut segs);
        let dy = oy + y as i32;
        let mut couvert = 0;
        for e in ecrans.iter().filter(|e| dy >= e.rect.y0 && dy < e.rect.y1) {
            couvert += ((e.rect.x1 - ox).clamp(0, w as i32) - (e.rect.x0 - ox).clamp(0, w as i32)) as usize;
        }
        if couvert < w {
            ligne.fill(hors);
        }
        for e in ecrans.iter().filter(|e| dy >= e.rect.y0 && dy < e.rect.y1) {
            let (a, b) = ((e.rect.x0 - ox).clamp(0, w as i32) as usize, (e.rect.x1 - ox).clamp(0, w as i32) as usize);
            let sy = (dy - e.rect.y0) as usize;
            let mut mettre = |c: &Calque, x0: usize, x1: usize| {
                if x0 < x1 {
                    copier_ligne(c, (ox + x0 as i32 - e.rect.x0) as usize, sy, &mut ligne[x0..x1]);
                }
            };
            let mut x = a;
            for &(sa, sb) in &segs {
                let (sa, sb) = (sa.clamp(x, b), sb.clamp(x, b));
                mettre(&e.base, x, sa);
                mettre(e.verre.as_ref().unwrap_or(&e.base), sa, sb);
                x = sb;
            }
            mettre(&e.base, x, b);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Changement de fond en cours de route
// ---------------------------------------------------------------------------------------------

/// Attend que Windows change le fond (`HKCU\Control Panel\Desktop`) et appelle `avertir` ; le
/// thread dort entre deux changements. S'arrête quand la valeur est libérée.
pub struct Veille {
    fin: Arc<AtomicBool>,
    evenement: Arc<Evenement>,
}

/// Évènement Windows, fermé par le dernier qui s'en sert.
pub(super) struct Evenement(pub(super) isize);

impl Evenement {
    /// Reste déclenché une fois qu'il l'est.
    pub(super) fn manuel() -> Evenement {
        Evenement(unsafe { windows_sys::Win32::System::Threading::CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) } as isize)
    }

    pub(super) fn declencher(&self) {
        unsafe { windows_sys::Win32::System::Threading::SetEvent(self.0 as _) };
    }

    fn attendre(&self) {
        use windows_sys::Win32::System::Threading::{INFINITE, WaitForSingleObject};
        unsafe { WaitForSingleObject(self.0 as _, INFINITE) };
    }
}

impl Drop for Evenement {
    fn drop(&mut self) {
        unsafe { windows_sys::Win32::Foundation::CloseHandle(self.0 as _) };
    }
}

impl Veille {
    pub fn fond_windows(version: Arc<AtomicU64>, avertir: impl Fn() + Send + 'static) -> Option<Veille> {
        Veille::cle(r"Control Panel\Desktop", version, avertir)
    }

    fn cle(chemin: &str, version: Arc<AtomicU64>, avertir: impl Fn() + Send + 'static) -> Option<Veille> {
        use windows_sys::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, KEY_NOTIFY, REG_NOTIFY_CHANGE_LAST_SET, RegCloseKey, RegNotifyChangeKeyValue, RegOpenKeyExW};
        use windows_sys::Win32::System::Threading::CreateEventW;
        let c: Vec<u16> = chemin.encode_utf16().chain([0]).collect();
        let mut k: HKEY = std::ptr::null_mut();
        if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, c.as_ptr(), 0, KEY_NOTIFY, &mut k) } != 0 {
            return None;
        }
        let evenement = Arc::new(Evenement(unsafe { CreateEventW(std::ptr::null(), 0, 0, std::ptr::null()) } as isize));
        let fin = Arc::new(AtomicBool::new(false));
        let (k, fin2, ev) = (k as isize, fin.clone(), evenement.clone());
        let lance = std::thread::Builder::new().name("socle-fond-windows".into()).stack_size(128 * 1024).spawn(move || {
            let armer = || unsafe { RegNotifyChangeKeyValue(k as HKEY, 0, REG_NOTIFY_CHANGE_LAST_SET, ev.0 as _, 1) == 0 };
            while armer() {
                // armer efface l'évènement : une fin demandée juste avant ne réveillerait personne
                if fin2.load(Ordering::Acquire) {
                    break;
                }
                ev.attendre();
                // Windows écrit plusieurs valeurs à la suite : on le laisse finir
                if !fin2.load(Ordering::Acquire) {
                    std::thread::sleep(std::time::Duration::from_millis(400));
                }
                if fin2.load(Ordering::Acquire) {
                    break;
                }
                version.fetch_add(1, Ordering::AcqRel);
                avertir();
            }
            unsafe { RegCloseKey(k as HKEY) };
        });
        if lance.is_err() {
            unsafe { RegCloseKey(k as HKEY) };
            return None;
        }
        Some(Veille { fin, evenement })
    }
}

impl Drop for Veille {
    fn drop(&mut self) {
        self.fin.store(true, Ordering::Release);
        self.evenement.declencher();
    }
}

#[cfg(test)]
mod tests {
    use egui::Color32;
    use super::*;

    const E1: RectI = RectI::new(0, 0, 400, 200);

    fn teintes(sombre: bool) -> Teintes {
        let p = super::super::palette(sombre);
        Teintes { fond: p.bg, verre: p.surface, texte: p.muted }
    }

    /// Image où chaque pixel dit sa place.
    fn reperee(w: u32, h: u32) -> RgbaImage {
        RgbaImage::from_fn(w, h, |x, y| image::Rgba([(x % 256) as u8, (y % 256) as u8, (x / 256) as u8, 255]))
    }

    fn ici(x: i32, y: i32) -> u32 {
        ((x % 256) as u32) << 16 | ((y % 256) as u32) << 8 | (x / 256) as u32
    }

    fn net(px: Vec<u32>, w: usize, h: usize) -> Net {
        Net { quart: reduire(&px, w, h), px: Pixels::Memoire(px) }
    }

    fn dossier(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("socle-test-bureau-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn placement_selon_le_mode() {
        use Ajustement::*;
        let t = RectI::new(-300, 0, 400, 200);
        assert_eq!(placer(Remplir, 100, 100, E1, t), RectI::new(0, -100, 400, 300), "rognée en hauteur, centrée");
        assert_eq!(placer(Ajuster, 100, 100, E1, t), RectI::new(100, 0, 300, 200), "bandes à gauche et à droite");
        assert_eq!(placer(Etirer, 100, 100, E1, t), E1);
        assert_eq!(placer(Centrer, 100, 100, E1, t), RectI::new(150, 50, 250, 150), "taille réelle");
        assert_eq!(placer(Centrer, 500, 300, E1, t), RectI::new(-50, -50, 450, 250), "plus grande que l'écran");
        assert_eq!(placer(Etendre, 700, 200, E1, t), t, "une image pour tous les écrans");
        assert_eq!(placer(Mosaique, 64, 32, RectI::new(-300, 0, 0, 200), t), RectI::new(0, 0, 64, 32));
        // écran à coordonnées négatives
        assert_eq!(placer(Remplir, 100, 100, RectI::new(-300, 0, 0, 200), t), RectI::new(-300, -50, 0, 250));
    }

    #[test]
    fn pixels_selon_le_mode() {
        let img = reperee(100, 80);
        let gauche = RectI::new(-300, 0, 0, 200);
        let t = gauche.union(E1);
        let lire = |v: &[u32], e: RectI, x: i32, y: i32| v[((y - e.y0) * e.w() as i32 + x - e.x0) as usize];
        let c = dessiner_ecran(&img, (100, 80), Ajustement::Centrer, E1, t, 0x112233);
        assert_eq!((lire(&c, E1, 150, 60), lire(&c, E1, 249, 139)), (ici(0, 0), ici(99, 79)));
        assert_eq!((lire(&c, E1, 149, 60), lire(&c, E1, 200, 140)), (0x112233, 0x112233), "couleur du bureau autour");
        // la mosaïque part du coin de l'écran principal et continue sur les autres écrans
        let m = dessiner_ecran(&img, (100, 80), Ajustement::Mosaique, E1, t, 0);
        assert_eq!((lire(&m, E1, 0, 0), lire(&m, E1, 205, 81)), (ici(0, 0), ici(5, 1)));
        let m = dessiner_ecran(&img, (100, 80), Ajustement::Mosaique, gauche, t, 0);
        assert_eq!(lire(&m, gauche, -1, 0), ici(99, 0));
        // étendre : les deux écrans se raccordent
        let large = reperee(700, 200);
        let (a, b) = (dessiner_ecran(&large, (700, 200), Ajustement::Etendre, gauche, t, 0), dessiner_ecran(&large, (700, 200), Ajustement::Etendre, E1, t, 0));
        assert_eq!((lire(&a, gauche, -1, 7), lire(&b, E1, 0, 7)), (ici(299, 7), ici(300, 7)));
    }

    #[test]
    fn l_image_reste_calee_sur_le_bureau() {
        let gauche = RectI::new(-301, -20, 0, 180);
        let pret = |e: RectI| {
            let px = (e.y0..e.y1).flat_map(|y| (e.x0..e.x1).map(move |x| ici(x + 400, y + 100))).collect();
            habiller(net(px, e.w() as usize, e.h() as usize), e, &Fond { flou: 0.0, voile: 0.0, ..Fond::default() }, teintes(true), 0.45)
        };
        let ecrans = [pret(gauche), pret(E1)];
        let (w, h) = (160usize, 90usize);
        let zone = Zone { x0: 41, y0: 20, x1: 120, y1: 70, r: 0 };
        let mut verre_vu = std::collections::HashMap::new();
        // dans un écran, à cheval sur les deux, en partie hors de tout écran
        for o in [(10, 5), (11, 5), (60, 33), (-80, 3), (-81, 4), (330, 150), (-350, -60)] {
            let mut buf = vec![9u32; w * h];
            copier(&ecrans, 0xABCDEF, &mut buf, w, h, o, &[zone]);
            for y in 0..h as i32 {
                for x in 0..w as i32 {
                    let (bx, by, v) = (x + o.0, y + o.1, buf[y as usize * w + x as usize]);
                    if !ecrans.iter().any(|e| e.rect.contient(bx, by)) {
                        assert_eq!(v, 0xABCDEF, "hors écran en {bx},{by}");
                    } else if x >= zone.x0 && x < zone.x1 && y >= zone.y0 && y < zone.y1 {
                        // le verre aussi : un point du bureau a toujours la même couleur
                        assert_eq!(*verre_vu.entry((bx, by)).or_insert(v), v, "verre en {bx},{by} (fenêtre en {o:?})");
                    } else {
                        assert_eq!(v, ici(bx + 400, by + 100), "image en {bx},{by} (fenêtre en {o:?})");
                    }
                }
            }
        }
    }

    /// Le retour de l'utilisateur sur la 0.6.1 : « tout au minimum, le panneau reste opaque ».
    #[test]
    fn le_curseur_gagne_et_zero_est_l_image() {
        let (w, h) = (400usize, 200usize);
        // image claire et contrastée, texte clair : la lisibilité voudrait un verre presque opaque
        let px: Vec<u32> = (0..w * h).map(|i| if (i % w / 50 + i / w / 50) % 2 == 0 { 0xFFFFFF } else { 0xC0E0FF }).collect();
        let d = dossier("curseur");
        let f = d.join("fond.png");
        RgbaImage::from_fn(400, 200, |x, y| { let p = px[y as usize * w + x as usize]; image::Rgba([(p >> 16) as u8, (p >> 8) as u8, p as u8, 255]) }).save(&f).unwrap();
        let b = Bureau { ecrans: vec![EcranBureau { rect: E1, image: Some(f) }], mode: Ajustement::Centrer, couleur: 0 };
        for sombre in [true, false] {
            let t = teintes(sombre);
            let fait = |verre: f32, flou_verre: f32| {
                let f = Fond { flou: 0.0, voile: 0.0, verre, flou_verre, exact: true, ..Fond::default() };
                let (e, _, a) = preparer(&d, &b, (0, 0), &f, t, &Cancel::new()).unwrap();
                assert_eq!(a, verre, "teinte tenue telle quelle");
                let mut buf = vec![0; w * h];
                copier(&e, 0, &mut buf, w, h, (0, 0), &[Zone { x0: 0, y0: 0, x1: w as i32, y1: h as i32, r: 0 }]);
                buf
            };
            assert!(fait(0.0, 0.0) == px, "tout au minimum : l'image elle-même, au pixel près");
            // la teinte monte régulièrement de l'image à la couleur du panneau, sans palier
            let cible = t.verre.g() as f32;
            let moyennes: Vec<f32> = (0..=20).map(|i| fait(i as f32 / 20.0, 0.0).iter().map(|p| (p >> 8 & 255) as f32).sum::<f32>() / (w * h) as f32).collect();
            for (i, m) in moyennes.iter().enumerate() {
                let attendu = moyennes[0] + (cible - moyennes[0]) * i as f32 / 20.0;
                assert!((m - attendu).abs() < 1.0, "teinte {} : {m} au lieu de {attendu}", i * 5);
            }
        }
        // sans choix de l'utilisateur : assez teinté pour l'essentiel de l'image, pas opaque
        let (_, r, a) = preparer(&d, &b, (0, 0), &Fond { flou: 0.0, voile: 0.0, ..Fond::default() }, teintes(true), &Cancel::new()).unwrap();
        assert!((0.5..0.95).contains(&a) && r.verre_lisible, "teinte automatique {a}");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn fichier_partage_puis_relu() {
        let d = dossier("fichier");
        let img = d.join("fond.png");
        reperee(400, 200).save(&img).unwrap();
        let b = Bureau { ecrans: vec![EcranBureau { rect: E1, image: Some(img.clone()) }, EcranBureau { rect: RectI::new(400, 0, 500, 100), image: None }], mode: Ajustement::Centrer, couleur: 0x010203 };
        let cancel = Cancel::new();
        let n = charger(&d, &b, &b.ecrans[0], &cancel).unwrap();
        assert!(matches!(n.px, Pixels::Fichier { .. }), "projeté, pas copié");
        assert_eq!((n.px[0], n.px[399], n.px.len(), n.quart.len()), (ici(0, 0), ici(399, 0), 80_000, 5_000));
        let n2 = charger(&d, &b, &b.ecrans[0], &cancel).unwrap();
        assert!(n.px[..] == n2.px[..] && n.quart == n2.quart, "relu à l'identique");
        assert!(charger(&d, &b, &b.ecrans[1], &cancel).unwrap().px.iter().all(|&p| p == 0x010203), "écran sans image : couleur unie");
        // tronqué (disque plein, coupure) : refait au lieu d'être cru
        drop((n, n2));
        let f = d.join(cle(&b, &b.ecrans[0]));
        std::fs::write(&f, b"court").unwrap();
        assert_eq!(charger(&d, &b, &b.ecrans[0], &cancel).unwrap().px[1], ici(1, 0));
        // ménage : l'image en cours et les deux plus récentes restent
        for i in 0..5 {
            std::fs::write(d.join(format!("vieux{i}.px")), b"x").unwrap();
        }
        menage(&d, &b);
        assert!(f.is_file() && img.is_file());
        assert_eq!(std::fs::read_dir(&d).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "px")).count(), 3);
        // image illisible : la couleur du bureau, sans erreur
        std::fs::write(&img, b"pas une image").unwrap();
        let (e, _, _) = preparer(&d, &b, (0, 0), &Fond { voile: 0.0, ..Fond::default() }, teintes(true), &cancel).unwrap();
        assert_eq!(e[0].base.px[0], 0x010203);
        drop(e);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn veille_previent_puis_s_arrete() {
        use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegDeleteKeyW, RegSetKeyValueW};
        // clé à nous : le vrai fond d'écran n'est jamais touché
        let nom = format!(r"Software\SocleTest{}", std::process::id());
        let (k, v): (Vec<u16>, Vec<u16>) = (nom.encode_utf16().chain([0]).collect(), "Wallpaper\0".encode_utf16().collect());
        let ecrire = |t: &str| {
            let t: Vec<u16> = t.encode_utf16().chain([0]).collect();
            assert_eq!(unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, k.as_ptr(), v.as_ptr(), REG_SZ, t.as_ptr().cast(), t.len() as u32 * 2) }, 0);
        };
        ecrire("a");
        let version = Arc::new(AtomicU64::new(0));
        let (tx, rx) = std::sync::mpsc::channel();
        let veille = Veille::cle(&nom, version.clone(), move || tx.send(()).unwrap()).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(200));
        assert_eq!(version.load(Ordering::Acquire), 0, "rien tant que rien ne change");
        for n in 1..=2 {
            ecrire(&format!("fond {n}"));
            rx.recv_timeout(std::time::Duration::from_secs(5)).expect("prévenu");
            assert_eq!(version.load(Ordering::Acquire), n);
        }
        drop(veille);
        // le thread rend sa copie de `tx` en s'arrêtant
        assert_eq!(rx.recv_timeout(std::time::Duration::from_secs(5)), Err(std::sync::mpsc::RecvTimeoutError::Disconnected));
        unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, k.as_ptr()) };
    }

    /// Lecture seule du vrai bureau (aucune fenêtre, aucune écriture).
    #[test]
    fn vrai_bureau_lu() {
        let Ok(b) = std::thread::spawn(lire).join().unwrap() else { return };
        println!("{b:?}");
        assert!(b.ecrans.iter().all(|e| e.rect.w() >= 320 && e.rect.h() >= 200));
    }

    #[test]
    fn teinte_unie_exacte() {
        let t = Teintes { fond: Color32::BLACK, verre: Color32::from_rgb(10, 20, 30), texte: Color32::WHITE };
        let e = habiller(net(vec![0x808080; 80_000], 400, 200), E1, &Fond { voile: 0.0, ..Fond::default() }, t, 1.0);
        assert!(e.verre.unwrap().px.iter().all(|&p| p == 0x0A141E));
    }
}
