//! Fond d'image : sources (image, dossier en diaporama, fond d'écran Windows, Windows
//! Spotlight, uni), préparation **une fois** à la taille de la fenêtre (cadrage, flou, voile,
//! calque de verre teinté au contraste vérifié), cache disque, et copie dans le tampon de rendu.
//!
//! Coût par image : une copie de mémoire du calque à la place du `fill` du fond (même coût),
//! plus la copie des rectangles de verre. Tout le reste tourne sur un thread, une fois par
//! taille de fenêtre (ou par changement de réglage), et le résultat est gardé sur disque
//! (`%LOCALAPPDATA%\<App>\fonds\*.qoi`) pour les lancements suivants.

use super::couleur;
use crate::Cancel;
use egui::Color32;
use image::RgbaImage;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// D'où vient l'image de fond.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Source {
    /// Couleur unie du thème (aucun travail, aucune mémoire).
    #[default]
    Uni,
    /// Une image choisie.
    Image { chemin: PathBuf },
    /// Diaporama : une image du dossier toutes les `minutes` (ordre alphabétique, sans état).
    Dossier { chemin: PathBuf, minutes: u32 },
    /// Le fond d'écran Windows actuel.
    FondWindows,
    /// L'image Windows Spotlight la plus récente (repli : celles fournies avec Windows).
    Spotlight,
}

impl Source {
    pub fn est_uni(&self) -> bool {
        matches!(self, Source::Uni)
    }
}

/// Cadrage de l'image dans la fenêtre.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Cadrage {
    /// Remplit la fenêtre (rogne autour du point focal).
    #[default]
    Remplir,
    /// Image entière, posée sur une version très floue d'elle-même (pas de bandes noires).
    Ajuster,
}

/// Réglages d'un fond.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fond {
    pub source: Source,
    /// Flou, 0 (net) à 1 (≈ 64 px).
    pub flou: f32,
    /// Voile vers la couleur de fond du thème, 0 à 1.
    pub voile: f32,
    /// Opacité du verre, 0 à 1 : minimale (le contraste du texte l'augmente si besoin), ou
    /// exacte si [`exact`](Self::exact).
    pub verre: f32,
    /// Opacité choisie par l'utilisateur, tenue telle quelle même si le texte devient peu
    /// lisible (jusqu'à 0 % pour voir le fond) ; [`Calques::verre_lisible`] le signale.
    pub exact: bool,
    /// Flou du verre, 0 (image nette sous les panneaux) à 1 (≈ 40 px, le défaut).
    pub flou_verre: f32,
    pub cadrage: Cadrage,
    /// Point focal (0..1, 0..1) : ce qui reste visible quand l'image est rognée.
    pub ancre: [f32; 2],
}

impl Default for Fond {
    fn default() -> Self {
        Fond { source: Source::Uni, flou: 0.3, voile: 0.25, verre: 0.45, exact: false, flou_verre: 1.0, cadrage: Cadrage::Remplir, ancre: [0.5, 0.4] }
    }
}

/// Fond prêt à copier : calque de base et calque de verre (déjà teinté), en `0x00RRGGBB`.
/// Le verre, et la base quand elle est floue, sont gardés à **demi-résolution** (4× moins de
/// mémoire : ~7 Mo au lieu de ~29 Mo à 2560×1440) ; l'écart ne se voit pas sur une image floue.
pub struct Calques {
    /// Taille de la fenêtre pour laquelle les calques ont été préparés.
    pub w: u32,
    pub h: u32,
    pub base: Vec<u32>,
    /// Taille réelle du calque de base (`w × h`, ou la moitié s'il est flou).
    pub bw: u32,
    pub bh: u32,
    pub verre: Vec<u32>,
    /// Taille réelle du calque de verre (la moitié de la fenêtre).
    pub vw: u32,
    pub vh: u32,
    /// Couleur dominante vive de l'image (déjà rendue lisible), si elle en a une.
    pub accent: Option<Color32>,
    /// Le texte du thème reste lisible directement sur la base (contraste ≥ 4,5 au pire endroit).
    pub texte_lisible_sur_base: bool,
    /// Le texte reste lisible sur le verre (faux seulement si l'opacité est imposée).
    pub verre_lisible: bool,
    /// Opacité minimale d'une surface du thème posée sur la base pour que le texte y reste
    /// lisible (panneaux qui ne sont pas en verre).
    pub voile_min: f32,
    /// Image source (pour l'afficher dans les réglages).
    pub chemin: Option<PathBuf>,
}

/// Couleurs du thème dont la préparation a besoin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Teintes {
    /// Couleur vers laquelle va le voile (fond du thème).
    pub fond: Color32,
    /// Teinte du verre (surface du thème).
    pub verre: Color32,
    /// Texte courant (sert au contrôle du contraste).
    pub texte: Color32,
}

// ---------------------------------------------------------------------------------------------
// Sources
// ---------------------------------------------------------------------------------------------

fn env(k: &str) -> Option<PathBuf> {
    std::env::var_os(k).map(PathBuf::from)
}

/// Fond d'écran Windows actuel : `SystemParametersInfo`, sinon la copie que Windows garde
/// (`TranscodedWallpaper`, qui suit aussi les diaporamas de Windows).
pub fn fond_windows() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETDESKWALLPAPER, SystemParametersInfoW};
        let mut buf = [0u16; 520];
        let ok = unsafe { SystemParametersInfoW(SPI_GETDESKWALLPAPER, buf.len() as u32, buf.as_mut_ptr().cast(), 0) } != 0;
        if ok {
            let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            let p = PathBuf::from(String::from_utf16_lossy(&buf[..n]));
            if n > 0 && p.is_file() {
                return Some(p);
            }
        }
    }
    let t = env("APPDATA")?.join(r"Microsoft\Windows\Themes\TranscodedWallpaper");
    t.is_file().then_some(t)
}

/// Image Windows Spotlight la plus récente, en paysage : bureau (Windows 11), puis écran de
/// verrouillage, puis les images Spotlight fournies avec Windows.
pub fn spotlight() -> Option<PathBuf> {
    let mut cands: Vec<(SystemTime, PathBuf)> = Vec::new();
    if let Some(local) = env("LOCALAPPDATA") {
        let pk = local.join("Packages");
        let mut pile = vec![pk.join(r"MicrosoftWindows.Client.CBS_cw5n1h2txyewy\LocalCache\Microsoft\IrisService")];
        let mut vus = 0;
        while let Some(d) = pile.pop() {
            let Ok(rd) = std::fs::read_dir(&d) else { continue };
            for e in rd.flatten() {
                vus += 1;
                if vus > 2000 {
                    break;
                }
                let p = e.path();
                if p.is_dir() {
                    pile.push(p);
                } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("jpg")) {
                    cands.push((e.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH), p));
                }
            }
        }
        if let Ok(rd) = std::fs::read_dir(pk.join(r"Microsoft.Windows.ContentDeliveryManager_cw5n1h2txyewy\LocalState\Assets")) {
            for e in rd.flatten() {
                let Ok(m) = e.metadata() else { continue };
                if m.len() > 150_000 {
                    cands.push((m.modified().unwrap_or(SystemTime::UNIX_EPOCH), e.path()));
                }
            }
        }
    }
    cands.sort_by_key(|a| std::cmp::Reverse(a.0));
    let paysage = |p: &Path| {
        image::ImageReader::open(p).ok().and_then(|r| r.with_guessed_format().ok()).and_then(|r| r.into_dimensions().ok()).is_some_and(|(w, h)| w > h && w >= 1280)
    };
    if let Some((_, p)) = cands.into_iter().find(|(_, p)| paysage(p)) {
        return Some(p);
    }
    let windir = env("WINDIR").unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let mut v = images_du_dossier(&windir.join(r"Web\Wallpaper\Spotlight"));
    v.pop()
}

/// Images lisibles d'un dossier (non récursif), triées par nom.
pub fn images_du_dossier(d: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(d).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_file() && crate::images::is_supported(p)).collect()).unwrap_or_default();
    v.sort();
    v
}

/// Fonds fournis avec Windows (libres d'usage sur la machine) : `C:\Windows\Web\Wallpaper\*`.
pub fn fonds_de_windows() -> Vec<PathBuf> {
    let windir = env("WINDIR").unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let base = windir.join(r"Web\Wallpaper");
    let mut v = Vec::new();
    if let Ok(rd) = std::fs::read_dir(&base) {
        let mut ds: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
        ds.sort();
        for d in ds {
            v.extend(images_du_dossier(&d));
        }
    }
    v
}

/// Image à afficher pour `source` maintenant, et dans combien de temps elle changera
/// (diaporama). `decalage` avance le diaporama (« fond suivant »).
pub fn resoudre(source: &Source, decalage: u64, maintenant: SystemTime) -> (Option<PathBuf>, Option<Duration>) {
    match source {
        Source::Uni => (None, None),
        Source::Image { chemin } => (Some(chemin.clone()), None),
        Source::FondWindows => (fond_windows(), None),
        Source::Spotlight => (spotlight(), None),
        Source::Dossier { chemin, minutes } => {
            let v = images_du_dossier(chemin);
            if v.is_empty() {
                return (None, None);
            }
            let periode = (*minutes).max(1) as u64 * 60;
            let s = maintenant.duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
            let i = ((s / periode + decalage) % v.len() as u64) as usize;
            (Some(v[i].clone()), Some(Duration::from_secs(periode - s % periode)))
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Traitement d'image (pixels 0x00RRGGBB)
// ---------------------------------------------------------------------------------------------

#[inline]
fn rgb(p: u32) -> (u32, u32, u32) {
    (p >> 16 & 255, p >> 8 & 255, p & 255)
}

#[inline]
fn pack(r: u32, g: u32, b: u32) -> u32 {
    (r.min(255) << 16) | (g.min(255) << 8) | b.min(255)
}

/// Flou par boîte, une passe horizontale puis verticale (sommes glissantes, bords répétés).
fn boite(px: &mut [u32], w: usize, h: usize, r: usize) {
    if r == 0 || w == 0 || h == 0 {
        return;
    }
    let n = (2 * r + 1) as u32;
    let mut tmp = vec![0u32; w.max(h)];
    // lignes
    for y in 0..h {
        let row = &mut px[y * w..(y + 1) * w];
        let at = |i: isize| row[i.clamp(0, w as isize - 1) as usize];
        let (mut sr, mut sg, mut sb) = (0u32, 0u32, 0u32);
        for i in -(r as isize)..=(r as isize) {
            let (a, b, c) = rgb(at(i));
            sr += a;
            sg += b;
            sb += c;
        }
        for x in 0..w {
            tmp[x] = pack(sr / n, sg / n, sb / n);
            let (a, b, c) = rgb(at(x as isize + r as isize + 1));
            let (d, e, f) = rgb(at(x as isize - r as isize));
            sr = sr + a - d;
            sg = sg + b - e;
            sb = sb + c - f;
        }
        row.copy_from_slice(&tmp[..w]);
    }
    // colonnes
    for x in 0..w {
        let at = |px: &[u32], i: isize| px[i.clamp(0, h as isize - 1) as usize * w + x];
        let (mut sr, mut sg, mut sb) = (0u32, 0u32, 0u32);
        for i in -(r as isize)..=(r as isize) {
            let (a, b, c) = rgb(at(px, i));
            sr += a;
            sg += b;
            sb += c;
        }
        for (y, t) in tmp.iter_mut().enumerate().take(h) {
            *t = pack(sr / n, sg / n, sb / n);
            let (a, b, c) = rgb(at(px, y as isize + r as isize + 1));
            let (d, e, f) = rgb(at(px, y as isize - r as isize));
            sr = sr + a - d;
            sg = sg + b - e;
            sb = sb + c - f;
        }
        for y in 0..h {
            px[y * w + x] = tmp[y];
        }
    }
}

/// Flou proche d'un flou gaussien de rayon ≈ `r` : trois boîtes.
pub fn flouter(px: &mut [u32], w: usize, h: usize, r: f32) {
    if r < 0.5 {
        return;
    }
    let b = ((r / 1.7).round() as usize).max(1);
    for _ in 0..3 {
        boite(px, w, h, b);
    }
}

/// Agrandissement bilinéaire (l'image est floue : bilinéaire suffit et reste rapide).
pub(super) fn agrandir(src: &[u32], sw: usize, sh: usize, w: usize, h: usize) -> Vec<u32> {
    let mut out = vec![0u32; w * h];
    let fx = sw as f32 / w as f32;
    let fy = sh as f32 / h as f32;
    let xs: Vec<(usize, usize, u32)> = (0..w)
        .map(|x| {
            let sx = ((x as f32 + 0.5) * fx - 0.5).clamp(0.0, (sw - 1) as f32);
            let x0 = sx as usize;
            (x0, (x0 + 1).min(sw - 1), ((sx - x0 as f32) * 256.0) as u32)
        })
        .collect();
    for y in 0..h {
        let sy = ((y as f32 + 0.5) * fy - 0.5).clamp(0.0, (sh - 1) as f32);
        let y0 = sy as usize;
        let y1 = (y0 + 1).min(sh - 1);
        let ty = ((sy - y0 as f32) * 256.0) as u32;
        let (r0, r1) = (&src[y0 * sw..(y0 + 1) * sw], &src[y1 * sw..(y1 + 1) * sw]);
        let row = &mut out[y * w..(y + 1) * w];
        for (o, &(x0, x1, tx)) in row.iter_mut().zip(&xs) {
            let mix = |a: u32, b: u32, t: u32| (a * (256 - t) + b * t) >> 8;
            let (a, b, c, d) = (rgb(r0[x0]), rgb(r0[x1]), rgb(r1[x0]), rgb(r1[x1]));
            let top = (mix(a.0, b.0, tx), mix(a.1, b.1, tx), mix(a.2, b.2, tx));
            let bot = (mix(c.0, d.0, tx), mix(c.1, d.1, tx), mix(c.2, d.2, tx));
            *o = pack(mix(top.0, bot.0, ty), mix(top.1, bot.1, ty), mix(top.2, bot.2, ty));
        }
    }
    out
}

/// Mélange chaque pixel vers `c` (proportion `a`).
pub(super) fn teinter(px: &mut [u32], c: Color32, a: f32) {
    if a <= 0.0 {
        return;
    }
    let t = (a.clamp(0.0, 1.0) * 256.0) as u32;
    let (cr, cg, cb) = (c.r() as u32 * t, c.g() as u32 * t, c.b() as u32 * t);
    for p in px {
        let (r, g, b) = rgb(*p);
        *p = pack((r * (256 - t) + cr) >> 8, (g * (256 - t) + cg) >> 8, (b * (256 - t) + cb) >> 8);
    }
}

/// Luminance au 95ᵉ centile (le « pire endroit » pour un texte clair, au 5ᵉ pour un sombre).
pub(super) fn centile(px: &[u32], q: f32) -> f32 {
    let mut v: Vec<f32> = px.iter().step_by(7).map(|&p| couleur::luminance_u32(p)).collect();
    if v.is_empty() {
        return 0.0;
    }
    let k = ((v.len() - 1) as f32 * q) as usize;
    v.select_nth_unstable_by(k, |a, b| a.total_cmp(b));
    v[k]
}

/// Image rognée / mise à l'échelle vers `tw × th` (cadrage autour de l'ancre).
fn cadrer(img: &RgbaImage, tw: u32, th: u32, ancre: [f32; 2], remplir: bool) -> (RgbaImage, u32, u32) {
    let (iw, ih) = img.dimensions();
    let s = if remplir { (tw as f32 / iw as f32).max(th as f32 / ih as f32) } else { (tw as f32 / iw as f32).min(th as f32 / ih as f32) };
    if remplir {
        let cw = ((tw as f32 / s).round() as u32).clamp(1, iw);
        let ch = ((th as f32 / s).round() as u32).clamp(1, ih);
        let x = ((iw - cw) as f32 * ancre[0].clamp(0.0, 1.0)) as u32;
        let y = ((ih - ch) as f32 * ancre[1].clamp(0.0, 1.0)) as u32;
        let c = image::imageops::crop_imm(img, x, y, cw, ch).to_image();
        (image::imageops::resize(&c, tw, th, image::imageops::FilterType::Triangle), tw, th)
    } else {
        let (w, h) = (((iw as f32 * s) as u32).max(1), ((ih as f32 * s) as u32).max(1));
        (image::imageops::resize(img, w, h, image::imageops::FilterType::Triangle), w, h)
    }
}

fn vers_u32(img: &RgbaImage) -> Vec<u32> {
    img.pixels().map(|p| pack(p[0] as u32, p[1] as u32, p[2] as u32)).collect()
}

/// Contraste visé pour le texte secondaire (`muted`) : 4,5 en thème sombre ; 3 en thème clair,
/// où le texte principal dépasse alors largement 4,5 — le verre clair laisse ainsi voir l'image
/// au lieu de devenir opaque sur un fond sombre.
pub fn cible(texte_clair: bool) -> f32 {
    if texte_clair { couleur::CONTRASTE_TEXTE } else { 3.0 }
}

/// Texte de luminance `lt` lisible sur un fond de luminance `lf` : contraste atteint **et**
/// fond du bon côté (plus sombre qu'un texte clair, plus clair qu'un texte sombre).
pub(super) fn lisible(lf: f32, lt: f32, texte_clair: bool, cible: f32) -> bool {
    (if texte_clair { lf < lt } else { lf > lt }) && couleur::contraste_lum(lf, lt) >= cible
}

/// Prépare les calques pour une fenêtre de `w × h` pixels. Pur (testé), sans E/S.
pub fn preparer(img: &RgbaImage, w: u32, h: u32, fond: &Fond, t: Teintes) -> Calques {
    let (w, h) = (w.max(1), h.max(1));
    // travail au quart de la taille : flou 16× moins cher, et l'agrandissement d'une image floue
    // ne se voit pas
    let k = 4u32;
    let (sw, sh) = (w.div_ceil(k), h.div_ceil(k));
    let flou_px = fond.flou.clamp(0.0, 1.0) * 64.0;
    let net = flou_px < 2.0;
    let remplir = fond.cadrage == Cadrage::Remplir;

    // petite version floue (sert au verre, et à la base si elle est floue)
    let (petit, _, _) = cadrer(img, sw, sh, fond.ancre, true);
    let mut petit = vers_u32(&petit);
    let mut base_petite = petit.clone();
    if !remplir {
        // Ajuster : image entière sur sa propre version très floue
        flouter(&mut base_petite, sw as usize, sh as usize, 12.0);
        let (fit, fw, fh) = cadrer(img, sw, sh, fond.ancre, false);
        let mut fit = vers_u32(&fit);
        flouter(&mut fit, fw as usize, fh as usize, flou_px / k as f32);
        let (ox, oy) = ((sw - fw) / 2, (sh - fh) / 2);
        for y in 0..fh as usize {
            let d = (oy as usize + y) * sw as usize + ox as usize;
            base_petite[d..d + fw as usize].copy_from_slice(&fit[y * fw as usize..(y + 1) * fw as usize]);
        }
    } else {
        flouter(&mut base_petite, sw as usize, sh as usize, flou_px / k as f32);
    }

    let (hw, hh) = (w.div_ceil(2), h.div_ceil(2));
    let (bw, bh) = if net { (w, h) } else { (hw, hh) };
    let mut base = if net && remplir {
        vers_u32(&cadrer(img, w, h, fond.ancre, true).0)
    } else if net {
        // Ajuster net : fond flou agrandi + image nette au centre
        let mut b = agrandir(&base_petite, sw as usize, sh as usize, w as usize, h as usize);
        let (fit, fw, fh) = cadrer(img, w, h, fond.ancre, false);
        let fit = vers_u32(&fit);
        let (ox, oy) = ((w - fw) / 2, (h - fh) / 2);
        for y in 0..fh as usize {
            let d = (oy as usize + y) * w as usize + ox as usize;
            b[d..d + fw as usize].copy_from_slice(&fit[y * fw as usize..(y + 1) * fw as usize]);
        }
        b
    } else {
        agrandir(&base_petite, sw as usize, sh as usize, hw as usize, hh as usize)
    };
    teinter(&mut base, t.fond, fond.voile);
    let accent = couleur::dominante(&base, 61).map(|c| couleur::accent_lisible(c, t.verre));

    // verre : flou (réglable, jusqu'à net), voilé comme la base, puis teinté juste assez pour
    // le texte. Flou fort : au quart de la taille ; faible ou nul : depuis la base elle-même
    // (à 0, le verre montre exactement l'image).
    let flou_verre = fond.flou_verre.clamp(0.0, 1.0) * 40.0;
    let (mut petit, gw, gh) = if flou_verre >= 8.0 {
        flouter(&mut petit, sw as usize, sh as usize, flou_verre / k as f32);
        teinter(&mut petit, t.fond, fond.voile);
        (petit, sw, sh)
    } else {
        let mut g = base.clone();
        let r = flou_verre * bw as f32 / w as f32;
        if r >= 0.5 {
            flouter(&mut g, bw as usize, bh as usize, r);
        }
        (g, bw, bh)
    };
    // texte plus clair que la teinte : le pire endroit est le plus clair (et inversement)
    let clair = couleur::luminance(t.texte) > couleur::luminance(t.verre);
    let cible = cible(clair);
    let lt = couleur::luminance(t.texte);
    let verre_lisible;
    if fond.exact {
        // choix de l'utilisateur : tenu tel quel, la lisibilité est seulement mesurée
        teinter(&mut petit, t.verre, fond.verre.clamp(0.0, 1.0));
        verre_lisible = lisible(centile(&petit, if clair { 0.995 } else { 0.005 }), lt, clair, cible - 0.05);
    } else {
        let pire = centile(&petit, if clair { 0.97 } else { 0.03 });
        let mut a = couleur::opacite_min(pire, t.verre, t.texte, cible).max(fond.verre.clamp(0.0, 1.0));
        // contrôle sur le résultat réel (couleurs du fond, arrondis) : on renforce s'il le faut
        let brut = petit.clone();
        loop {
            teinter(&mut petit, t.verre, a);
            let pire = centile(&petit, if clair { 0.995 } else { 0.005 });
            if a >= 1.0 || lisible(pire, lt, clair, cible) {
                break;
            }
            a = (a + 0.04).min(1.0);
            petit.copy_from_slice(&brut);
        }
        verre_lisible = true;
    }
    let (verre, vw, vh) = if gw == sw && gh == sh && flou_verre >= 8.0 { (agrandir(&petit, sw as usize, sh as usize, hw as usize, hh as usize), hw, hh) } else { (petit, gw, gh) };

    let pire_base = centile(&base, if clair { 0.97 } else { 0.03 });
    let texte_lisible_sur_base = lisible(pire_base, lt, clair, cible);
    let voile_min = couleur::opacite_min(pire_base, t.verre, t.texte, cible);
    Calques { w, h, base, bw, bh, verre, vw, vh, accent, texte_lisible_sur_base, verre_lisible, voile_min, chemin: None }
}

// ---------------------------------------------------------------------------------------------
// Cache disque
// ---------------------------------------------------------------------------------------------

/// Clé de cache : image (chemin, taille, date), taille de fenêtre, réglages, couleurs.
pub(crate) fn cle(chemin: &Path, w: u32, h: u32, fond: &Fond, t: Teintes) -> u64 {
    let mut s = format!("v5|{}|{w}x{h}|{:?}|{:?}|{:?}|{:?}|{}|{:?}", chemin.display(), fond.flou, fond.voile, fond.verre, fond.cadrage, fond.exact, fond.flou_verre);
    s.push_str(&format!("|{:?}|{:?}|{:?}|{:?}", fond.ancre, t.fond, t.verre, t.texte));
    if let Ok(m) = std::fs::metadata(chemin) {
        s.push_str(&format!("|{}|{:?}", m.len(), m.modified().ok()));
    }
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in s.bytes() {
        h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3);
    }
    h
}

fn chemin_cache(app: &str, cle: u64, calque: &str) -> PathBuf {
    crate::paths::cache_dir(app).join("fonds").join(format!("{cle:016x}.{calque}.qoi"))
}

fn lire_qoi(f: &Path) -> Option<(u32, u32, Vec<u32>)> {
    let data = std::fs::read(f).ok()?;
    let (hd, px) = qoi::decode_to_vec(&data).ok()?;
    if hd.channels.as_u8() != 3 {
        return None;
    }
    Some((hd.width, hd.height, px.chunks_exact(3).map(|c| pack(c[0] as u32, c[1] as u32, c[2] as u32)).collect()))
}

fn ecrire_qoi(f: &Path, w: u32, h: u32, px: &[u32]) -> bool {
    let rgb: Vec<u8> = px.iter().flat_map(|&p| [(p >> 16) as u8, (p >> 8) as u8, p as u8]).collect();
    qoi::encode_to_vec(&rgb, w, h).is_ok_and(|d| crate::paths::write_atomic(f, &d).is_ok())
}

/// Lit des calques en cache (`<clé>.b.qoi` pour la base, `<clé>.v.qoi` pour le verre).
pub(crate) fn lire_cache(app: &str, cle: u64, w: u32, h: u32, t: Teintes) -> Option<Calques> {
    // (verre_lisible relu sur le calque de verre lui-même)
    let (bw, bh, base) = lire_qoi(&chemin_cache(app, cle, "b"))?;
    let (vw, vh, verre) = lire_qoi(&chemin_cache(app, cle, "v"))?;
    let accent = couleur::dominante(&base, 61).map(|c| couleur::accent_lisible(c, t.verre));
    let clair = couleur::luminance(t.texte) > couleur::luminance(t.verre);
    let pire = centile(&base, if clair { 0.97 } else { 0.03 });
    let (cible, lt) = (cible(clair), couleur::luminance(t.texte));
    let verre_lisible = lisible(centile(&verre, if clair { 0.995 } else { 0.005 }), lt, clair, cible - 0.05);
    Some(Calques {
        w,
        h,
        base,
        bw,
        bh,
        verre,
        vw,
        vh,
        accent,
        texte_lisible_sur_base: lisible(pire, lt, clair, cible),
        verre_lisible,
        voile_min: couleur::opacite_min(pire, t.verre, t.texte, cible),
        chemin: None,
    })
}

/// Écrit des calques en cache et ne garde que les 8 fonds les plus récents.
pub(crate) fn ecrire_cache(app: &str, cle: u64, c: &Calques) {
    let f = chemin_cache(app, cle, "b");
    if !ecrire_qoi(&f, c.bw, c.bh, &c.base) || !ecrire_qoi(&chemin_cache(app, cle, "v"), c.vw, c.vh, &c.verre) {
        return;
    }
    if let Some(d) = f.parent() {
        let mut v: Vec<(SystemTime, PathBuf)> = std::fs::read_dir(d)
            .map(|rd| rd.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "qoi")).map(|e| (e.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH), e.path())).collect())
            .unwrap_or_default();
        v.sort_by_key(|a| std::cmp::Reverse(a.0));
        for (_, p) in v.into_iter().skip(16) {
            let _ = std::fs::remove_file(p);
        }
    }
}

/// Tout le travail d'un fond, pour le thread : résolution déjà faite, lecture du cache sinon
/// décodage réduit, préparation, écriture du cache.
pub(crate) fn construire(app: &str, chemin: &Path, w: u32, h: u32, fond: &Fond, t: Teintes, cancel: &Cancel) -> Result<Calques, String> {
    let k = cle(chemin, w, h, fond, t);
    if let Some(mut c) = lire_cache(app, k, w, h, t) {
        c.chemin = Some(chemin.to_path_buf());
        return Ok(c);
    }
    // décodage réduit (WIC sait réduire un JPEG au décodage) : jamais plus que la fenêtre
    let img = crate::images::thumbnail(chemin, w.max(h).max(64), cancel)?;
    if cancel.is_cancelled() {
        return Err(String::new());
    }
    let mut c = preparer(&img, w, h, fond, t);
    if cancel.is_cancelled() {
        return Err(String::new());
    }
    ecrire_cache(app, k, &c);
    c.chemin = Some(chemin.to_path_buf());
    Ok(c)
}

// ---------------------------------------------------------------------------------------------
// Copie dans le tampon de rendu
// ---------------------------------------------------------------------------------------------

/// Rectangle de verre en pixels physiques, avec son arrondi.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zone {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
    pub r: i32,
}

/// Retrait d'un coin arrondi de rayon `r` à la ligne `dy` (depuis le bord, 0..r).
fn retrait(r: i32, dy: i32) -> i32 {
    let d = (r - dy) as f32 - 0.5;
    r - ((r * r) as f32 - d * d).max(0.0).sqrt().round() as i32
}

/// Segments de verre de la ligne `y` (coins arrondis compris), triés.
pub(super) fn segments(zones: &[Zone], y: usize, w: usize, h: usize, segs: &mut Vec<(usize, usize)>) {
    segs.clear();
    let yi = y as i32;
    for z in zones {
        if yi < z.y0.max(0) || yi >= z.y1.min(h as i32) {
            continue;
        }
        let r = z.r.min((z.x1 - z.x0) / 2).min((z.y1 - z.y0) / 2).max(0);
        let dy = (yi - z.y0).min(z.y1 - 1 - yi);
        let ins = if dy < r { retrait(r, dy) } else { 0 };
        let (a, b) = ((z.x0 + ins).max(0), (z.x1 - ins).min(w as i32));
        if a < b {
            segs.push((a as usize, b as usize));
        }
    }
    segs.sort_unstable();
}

/// Copie la base dans `buf` (`w × h`, `0x00RRGGBB`), et le verre dans chaque zone. Chaque
/// pixel n'est écrit qu'une fois : ligne par ligne, les segments de verre sont calculés, et la
/// base ne remplit que ce qui reste. Si la fenêtre n'a pas la taille des calques
/// (redimensionnement en cours), l'image est étirée au plus proche en attendant les nouveaux.
pub fn copier(c: &Calques, buf: &mut [u32], w: usize, h: usize, zones: &[Zone]) {
    if buf.len() < w * h || w == 0 || h == 0 || c.bw == 0 || c.bh == 0 || c.vw == 0 || c.vh == 0 {
        return;
    }
    // correspondance colonne → pixel source de chaque calque : même taille (memcpy), moitié
    // exacte (chaque pixel source écrit deux fois), sinon table (redimensionnement en cours)
    enum Carte {
        Meme,
        Moitie,
        Table(Vec<usize>),
    }
    let carte = |lw: u32| -> Carte {
        let lw = lw as usize;
        if lw == w {
            Carte::Meme
        } else if lw == w.div_ceil(2) {
            Carte::Moitie
        } else {
            Carte::Table((0..w).map(|x| (x * lw / w).min(lw - 1)).collect())
        }
    };
    let (xb, xv) = (carte(c.bw), carte(c.vw));
    let ligne = |lh: u32, y: usize| (y * lh as usize / h).min(lh as usize - 1);
    let mut segs: Vec<(usize, usize)> = Vec::with_capacity(zones.len());
    for y in 0..h {
        segments(zones, y, w, h, &mut segs);
        let row = &mut buf[y * w..(y + 1) * w];
        let sb = ligne(c.bh, y) * c.bw as usize;
        let sv = ligne(c.vh, y) * c.vw as usize;
        let base = &c.base[sb..sb + c.bw as usize];
        let verre = &c.verre[sv..sv + c.vw as usize];
        let put = |dst: &mut [u32], src: &[u32], xs: &Carte, a: usize, b: usize| match xs {
            Carte::Meme => dst[a..b].copy_from_slice(&src[a..b]),
            Carte::Moitie => {
                let mut x = a;
                if x < b && x % 2 == 1 {
                    dst[x] = src[x / 2];
                    x += 1;
                }
                let n = (b - x) / 2;
                for (d, &p) in dst[x..x + 2 * n].chunks_exact_mut(2).zip(&src[x / 2..x / 2 + n]) {
                    d[0] = p;
                    d[1] = p;
                }
                if x + 2 * n < b {
                    dst[b - 1] = src[(b - 1) / 2];
                }
            }
            Carte::Table(xs) => {
                for (d, &sx) in dst[a..b].iter_mut().zip(&xs[a..b]) {
                    *d = src[sx];
                }
            }
        };
        let mut x = 0;
        for &(a, b) in &segs {
            if b <= x {
                continue;
            }
            let a = a.max(x);
            put(row, base, &xb, x, a);
            put(row, verre, &xv, a, b);
            x = b;
        }
        put(row, base, &xb, x, w);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn teintes_sombres() -> Teintes {
        Teintes { fond: Color32::from_rgb(0x0F, 0x1B, 0x2D), verre: Color32::from_rgb(0x13, 0x22, 0x3A), texte: Color32::from_rgb(0xE7, 0xEC, 0xF4) }
    }

    fn damier(w: u32, h: u32) -> RgbaImage {
        RgbaImage::from_fn(w, h, |x, y| if (x / 16 + y / 16) % 2 == 0 { image::Rgba([255, 255, 255, 255]) } else { image::Rgba([230, 120, 30, 255]) })
    }

    #[test]
    fn verre_lisible_sur_fond_blanc() {
        // pire cas pour un texte clair : image blanche
        let img = RgbaImage::from_pixel(640, 400, image::Rgba([255, 255, 255, 255]));
        let t = teintes_sombres();
        let c = preparer(&img, 320, 200, &Fond { voile: 0.0, verre: 0.0, ..Fond::default() }, t);
        let lt = couleur::luminance(t.texte);
        for &p in c.verre.iter().step_by(13) {
            assert!(couleur::contraste_lum(couleur::luminance_u32(p), lt) >= couleur::CONTRASTE_TEXTE - 0.05);
        }
        assert!(!c.texte_lisible_sur_base, "texte clair sur base blanche : signalé illisible");
    }

    #[test]
    fn verre_lisible_pour_le_texte_secondaire() {
        // texte « muted » (luminance 0,42 : ni clair ni sombre) sur un ciel clair
        let img = RgbaImage::from_fn(400, 250, |x, _| if x < 200 { image::Rgba([235, 225, 215, 255]) } else { image::Rgba([120, 140, 160, 255]) });
        let t = Teintes { texte: Color32::from_rgb(0x9F, 0xB0, 0xC8), ..teintes_sombres() };
        let c = preparer(&img, 400, 250, &Fond { voile: 0.0, verre: 0.0, ..Fond::default() }, t);
        let lt = couleur::luminance(t.texte);
        let pire = c.verre.iter().map(|&p| couleur::contraste_lum(couleur::luminance_u32(p), lt)).fold(f32::MAX, f32::min);
        assert!(pire >= couleur::CONTRASTE_TEXTE - 0.05, "contraste {pire}");
    }

    #[test]
    fn verre_lisible_theme_clair() {
        let img = RgbaImage::from_pixel(300, 200, image::Rgba([0, 0, 0, 255]));
        // texte secondaire du thème clair ; image noire : pire cas
        let t = Teintes { fond: Color32::from_rgb(0xEF, 0xE6, 0xD3), verre: Color32::from_rgb(0xF5, 0xED, 0xDC), texte: Color32::from_rgb(0x62, 0x58, 0x46) };
        let c = preparer(&img, 300, 200, &Fond { voile: 0.0, verre: 0.0, ..Fond::default() }, t);
        let lt = couleur::luminance(t.texte);
        assert!(c.verre.iter().all(|&p| couleur::contraste_lum(couleur::luminance_u32(p), lt) >= 3.0 - 0.05));
        // texte principal largement lisible, et le verre laisse voir l'image (pas opaque)
        let principal = couleur::luminance(Color32::from_rgb(0x2A, 0x26, 0x20));
        let pp = c.verre.iter().map(|&p| couleur::contraste_lum(couleur::luminance_u32(p), principal)).fold(f32::MAX, f32::min);
        assert!(pp >= 6.0, "texte principal {pp}");
        assert!(couleur::luminance_u32(c.verre[0]) < couleur::luminance(t.verre) - 0.1, "verre clair translucide");
    }

    #[test]
    fn verre_invisible_montre_l_image_nette() {
        let img = RgbaImage::from_fn(200, 100, |x, y| image::Rgba([(x * 5 % 256) as u8, (y * 7 % 256) as u8, 90, 255]));
        let f = Fond { flou: 0.0, voile: 0.0, verre: 0.0, exact: true, flou_verre: 0.0, ..Fond::default() };
        let c = preparer(&img, 200, 100, &f, teintes_sombres());
        assert_eq!((c.vw, c.vh), (c.bw, c.bh));
        assert!(c.verre == c.base, "teinte 0 et flou 0 : le verre est l'image elle-même");
        let flou = preparer(&img, 200, 100, &Fond { flou_verre: 1.0, ..f }, teintes_sombres());
        assert!(flou.verre.len() < flou.base.len(), "flou fort : calque réduit");
    }

    #[test]
    fn opacite_imposee_tenue_meme_illisible() {
        let img = RgbaImage::from_pixel(200, 100, image::Rgba([255, 255, 255, 255]));
        let t = teintes_sombres();
        let c = preparer(&img, 200, 100, &Fond { voile: 0.0, verre: 0.0, exact: true, ..Fond::default() }, t);
        assert!(!c.verre_lisible, "0 % sur une image blanche : signalé");
        assert!(couleur::luminance_u32(c.verre[0]) > 0.9, "0 % : on voit l'image");
        let d = preparer(&img, 200, 100, &Fond { voile: 0.0, verre: 1.0, exact: true, ..Fond::default() }, t);
        assert!(d.verre_lisible);
        assert_eq!(d.verre[0], pack(0x13, 0x22, 0x3A), "100 % : teinte pleine");
    }

    #[test]
    fn calques_a_la_taille_et_accent() {
        let c = preparer(&damier(800, 500), 333, 211, &Fond::default(), teintes_sombres());
        assert_eq!((c.w, c.h), (333, 211));
        assert_eq!((c.bw, c.bh, c.base.len()), (167, 106, 167 * 106), "base floue : demi-résolution");
        assert_eq!((c.vw, c.vh, c.verre.len()), (167, 106, 167 * 106));
        let net = preparer(&damier(800, 500), 333, 211, &Fond { flou: 0.0, ..Fond::default() }, teintes_sombres());
        assert_eq!((net.bw, net.bh), (333, 211), "base nette : pleine résolution");
        let (h, _, _) = couleur::vers_tsl(c.accent.expect("accent orange"));
        assert!((10.0..45.0).contains(&h), "teinte {h}");
        // ajuster + net : passe aussi
        let a = preparer(&damier(100, 400), 200, 100, &Fond { flou: 0.0, cadrage: Cadrage::Ajuster, ..Fond::default() }, teintes_sombres());
        assert_eq!(a.base.len(), 200 * 100);
        assert_eq!(a.verre.len(), 100 * 50);
    }

    #[test]
    fn flou_conserve_une_couleur_unie() {
        let mut px = vec![0x336699u32; 50 * 40];
        flouter(&mut px, 50, 40, 9.0);
        assert!(px.iter().all(|&p| p == 0x336699));
    }

    #[test]
    fn copie_avec_coins_arrondis() {
        let c = Calques { w: 40, h: 30, base: vec![1; 1200], bw: 40, bh: 30, verre: vec![2; 300], vw: 20, vh: 15, accent: None, texte_lisible_sur_base: true, verre_lisible: true, voile_min: 0.0, chemin: None };
        let mut buf = vec![0u32; 1200];
        copier(&c, &mut buf, 40, 30, &[Zone { x0: 5, y0: 5, x1: 35, y1: 25, r: 6 }]);
        assert_eq!(buf[0], 1);
        assert_eq!(buf[5 * 40 + 5], 1, "coin arrondi : base visible");
        assert_eq!(buf[15 * 40 + 5], 2, "bord gauche au milieu : verre");
        assert_eq!(buf[5 * 40 + 20], 2, "bord haut au milieu : verre");
        // taille différente : étirement, sans panique
        let mut big = vec![0u32; 80 * 60];
        copier(&c, &mut big, 80, 60, &[Zone { x0: -10, y0: 50, x1: 200, y1: 90, r: 4 }]);
        assert_eq!(big[0], 1);
        assert_eq!(big[55 * 80 + 40], 2);
    }

    /// Mesure (ignorée par défaut) : `cargo test --release --features full mesure_ -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn mesure_copier_et_preparer() {
        let (w, h) = (2560usize, 1440usize);
        let img = damier(3840, 2400);
        let t = std::time::Instant::now();
        let c = preparer(&img, w as u32, h as u32, &Fond::default(), teintes_sombres());
        let prep = t.elapsed();
        let mut buf = vec![0u32; w * h];
        let zones = [Zone { x0: 16, y0: 16, x1: 300, y1: 1424, r: 20 }, Zone { x0: 320, y0: 80, x1: 2544, y1: 1424, r: 20 }];
        let n = 200;
        let t = std::time::Instant::now();
        for _ in 0..n {
            buf.fill(0x0F1B2D);
            std::hint::black_box(&buf);
        }
        let remplir = t.elapsed() / n;
        let t = std::time::Instant::now();
        for _ in 0..n {
            copier(&c, &mut buf, w, h, &zones);
            std::hint::black_box(&buf);
        }
        let copie = t.elapsed() / n;
        let t = std::time::Instant::now();
        for _ in 0..n {
            copier(&c, &mut buf, w - 7, h - 5, &zones);
            std::hint::black_box(&buf);
        }
        let etire = t.elapsed() / n;
        println!("{w}×{h} : remplir {remplir:?} · copier base + verre {copie:?} · pendant un redimensionnement {etire:?} · préparer (3840×2400 → {w}×{h}) {prep:?}");
    }

    #[test]
    fn diaporama_sans_etat() {
        let d = std::env::temp_dir().join(format!("socle-diapo-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for n in ["a.png", "b.png", "c.png"] {
            RgbaImage::from_pixel(4, 4, image::Rgba([9, 9, 9, 255])).save(d.join(n)).unwrap();
        }
        let src = Source::Dossier { chemin: d.clone(), minutes: 10 };
        let t = SystemTime::UNIX_EPOCH + Duration::from_secs(600 * 7 + 30);
        let (p, reste) = resoudre(&src, 0, t);
        assert_eq!(p.unwrap().file_name().unwrap(), "b.png"); // 7 % 3 = 1
        assert_eq!(reste, Some(Duration::from_secs(570)));
        assert_eq!(resoudre(&src, 1, t).0.unwrap().file_name().unwrap(), "c.png");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn cache_aller_retour() {
        let app = format!("SocleTestFond{}", std::process::id());
        let t = teintes_sombres();
        let c = preparer(&damier(200, 100), 64, 32, &Fond::default(), t);
        ecrire_cache(&app, 42, &c);
        let l = lire_cache(&app, 42, 64, 32, t).expect("relu");
        assert_eq!((l.w, l.h, l.bw, l.vw), (64, 32, c.bw, c.vw));
        assert!(l.base == c.base && l.verre == c.verre);
        let _ = std::fs::remove_dir_all(crate::paths::cache_dir(&app));
    }
}
