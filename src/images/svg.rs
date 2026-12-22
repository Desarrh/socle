//! SVG / SVGZ par `resvg` (Rust pur). Le texte demande la feature `img-svg-text` ; sans elle, les
//! `<text>` ne sont pas dessinés et [`super::texte_svg_ignore`] permet de le dire.
//!
//! Un SVG de 1 Ko peut demander des minutes de calcul et des Go de mémoire (flous géants
//! imbriqués). Deux gardes : le travail est estimé avant de dessiner et la taille du rendu réduite
//! d'autant ; et le dessin se fait sur un fil à part, abandonné après [`DELAI`].

use super::RgbaImage;
use crate::Cancel;
use resvg::usvg::{self, filter::Kind};
use resvg::tiny_skia;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

/// Au-delà, le dessin est abandonné. Large : le PC peut être très occupé.
const DELAI: Duration = Duration::from_secs(10);
/// Travail accepté, en pixels traités (≈ 2 s de calcul).
const BUDGET: f64 = 600e6;
/// Rendu à `max` px de côté (0 = taille propre du SVG, bornée à 512–4096 px).
pub fn render(bytes: &[u8], max: u32, cancel: &Cancel) -> Result<RgbaImage, String> {
    let octets = bytes.to_vec();
    /// Dessins abandonnés qui tournent encore (un fil ne s'arrête pas de force).
    static ABANDONNES: AtomicIsize = AtomicIsize::new(0);
    limiter(&ABANDONNES, DELAI, cancel, move || dessiner(&octets, max))
}

/// Exécute `f` sur un fil à part et l'attend au plus `delai` ; refuse si deux précédents, comptés
/// dans `abandonnes`, tournent encore.
fn limiter(abandonnes: &'static AtomicIsize, delai: Duration, cancel: &Cancel, f: impl FnOnce() -> Result<RgbaImage, String> + Send + 'static) -> Result<RgbaImage, String> {
    let lourd = || crate::tr!("SVG trop lourd à dessiner").to_string();
    if abandonnes.load(Ordering::SeqCst) >= 2 {
        return Err(lourd());
    }
    let (tx, rx) = std::sync::mpsc::channel();
    // vrai dès que l'un des deux (dessin fini, attente abandonnée) est passé
    let passe = Arc::new(AtomicBool::new(false));
    let p = passe.clone();
    let fil = std::thread::Builder::new().name("socle-svg".into()).stack_size(8 << 20).spawn(move || {
        let r = crate::catch(f).unwrap_or_else(|_| Err(crate::tr!("le décodeur a planté sur ce fichier").into()));
        let _ = tx.send(r);
        if p.swap(true, Ordering::SeqCst) {
            abandonnes.fetch_sub(1, Ordering::SeqCst);
        }
    });
    fil.map_err(|e| e.to_string())?;
    let debut = Instant::now();
    loop {
        let e = match rx.recv_timeout(Duration::from_millis(30)) {
            Ok(r) => return r,
            Err(RecvTimeoutError::Disconnected) => return Err(lourd()),
            Err(RecvTimeoutError::Timeout) if cancel.is_cancelled() => crate::tr!("annulé").to_string(),
            Err(RecvTimeoutError::Timeout) if debut.elapsed() >= delai => lourd(),
            Err(RecvTimeoutError::Timeout) => continue,
        };
        if !passe.swap(true, Ordering::SeqCst) {
            abandonnes.fetch_add(1, Ordering::SeqCst);
        }
        return Err(e);
    }
}

fn dessiner(bytes: &[u8], max: u32) -> Result<RgbaImage, String> {
    #[allow(unused_mut)]
    let mut options = usvg::Options::default();
    #[cfg(feature = "img-svg-text")]
    if contient_texte(bytes) {
        options.fontdb = polices();
        options.font_family = "Segoe UI".into();
    }
    let tree = usvg::Tree::from_data(bytes, &options).map_err(|_| crate::tr!("fichier abîmé ou incomplet"))?;
    let size = tree.size();
    let (sw, sh) = (size.width().max(1.0), size.height().max(1.0));
    let target = if max > 0 { max as f32 } else { sw.max(sh).clamp(512.0, 4096.0) };
    let mut k = target / sw.max(sh);
    // le travail suit la surface : trop lourd, on dessine plus petit
    let toile = (sw * sh) as f64;
    let travail = toile + travail(tree.root(), toile);
    let trop = travail * (k * k) as f64 / BUDGET;
    if trop > 1.0 {
        k /= trop.sqrt() as f32;
        if k * sw.max(sh) < 1.0 {
            return Err(crate::tr!("SVG trop lourd à dessiner").into());
        }
    }
    let (w, h) = (((sw * k).round() as u32).max(1), ((sh * k).round() as u32).max(1));
    let mut pm = tiny_skia::Pixmap::new(w, h).ok_or("SVG : taille invalide")?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(k, k), &mut pm.as_mut());
    // tiny-skia travaille en alpha prémultiplié
    let mut px = pm.take();
    for p in px.chunks_exact_mut(4) {
        let a = p[3] as u32;
        if a > 0 && a < 255 {
            for c in &mut p[..3] {
                *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    RgbaImage::from_raw(w, h, px).ok_or_else(|| "SVG : image vide".into())
}

/// Pixels traités par les calques et les filtres de `g`, à l'échelle 1. resvg donne à chaque calque
/// jusqu'à 25 fois la surface de la toile, et garde en mémoire l'image de chaque étape d'un filtre.
fn travail(g: &usvg::Group, toile: f64) -> f64 {
    let mut n = 0.0;
    if g.should_isolate() {
        let aire = g.abs_layer_bounding_box().map_or(0.0, |r| r.width() as f64 * r.height() as f64).min(25.0 * toile);
        let etapes: f64 = g.filters().iter().flat_map(|f| f.primitives()).map(|p| poids(p.kind())).sum();
        n += aire * (2.0 + etapes);
        if let Some(c) = g.clip_path() {
            n += aire + travail(c.root(), toile);
        }
        if let Some(m) = g.mask() {
            n += aire * 2.0 + travail(m.root(), toile);
        }
    }
    for e in g.children() {
        if let usvg::Node::Group(g) = e {
            n += travail(g, toile);
        }
    }
    n
}

/// Coût d'une étape de filtre, par pixel (une copie = 1).
fn poids(k: &Kind) -> f64 {
    match k {
        Kind::GaussianBlur(_) | Kind::DropShadow(_) => 12.0,
        Kind::DiffuseLighting(_) | Kind::SpecularLighting(_) => 12.0,
        Kind::Turbulence(t) => 30.0 * t.num_octaves().max(1) as f64,
        Kind::ConvolveMatrix(m) => 4.0 + (m.matrix().columns() * m.matrix().rows()) as f64 * 2.0,
        // fenêtre glissante : chaque pixel relit tout le rectangle
        Kind::Morphology(m) => 4.0 + (m.radius_x().get() as f64 * 2.0 + 1.0).min(4096.0) * (m.radius_y().get() as f64 * 2.0 + 1.0).min(4096.0),
        _ => 4.0,
    }
}

/// Le SVG contient-il du texte ?
pub fn contient_texte(bytes: &[u8]) -> bool {
    let voir = |b: &[u8]| memchr::memmem::find(b, b"<text").is_some() || memchr::memmem::find(b, b":text").is_some();
    if bytes.starts_with(&[0x1F, 0x8B]) { usvg::decompress_svgz(bytes).is_ok_and(|b| voir(&b)) } else { voir(bytes) }
}

/// Polices de Windows, repérées au premier SVG qui a du texte (leur contenu n'est lu qu'au besoin).
#[cfg(feature = "img-svg-text")]
fn polices() -> Arc<usvg::fontdb::Database> {
    static P: std::sync::OnceLock<Arc<usvg::fontdb::Database>> = std::sync::OnceLock::new();
    P.get_or_init(|| {
        let mut db = usvg::fontdb::Database::new();
        let windows = std::env::var_os("SystemRoot").map_or_else(|| r"C:\Windows".into(), std::path::PathBuf::from);
        db.load_fonts_dir(windows.join("Fonts"));
        db.load_fonts_dir(crate::paths::cache_dir(r"Microsoft\Windows\Fonts"));
        db.set_sans_serif_family("Segoe UI");
        db.set_serif_family("Times New Roman");
        db.set_monospace_family("Consolas");
        Arc::new(db)
    })
    .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn svg(corps: &str) -> Vec<u8> {
        format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="4096" height="4096">{corps}</svg>"##).into_bytes()
    }

    /// Viewer S3 : 1,5 Ko de flous géants imbriqués demandaient plus de 50 s et 1,8 Go.
    #[test]
    fn flous_geants_en_temps_borne() {
        let etapes: String = (0..24).map(|i| format!(r#"<feGaussianBlur stdDeviation="{}"/>"#, 400 + i)).collect();
        let mut corps = r##"<rect width="4096" height="4096" fill="#ff0000"/>"##.to_string();
        for _ in 0..6 {
            corps = format!(r#"<g filter="url(#f)">{corps}</g>"#);
        }
        let f = svg(&format!(r#"<filter id="f" x="-200%" y="-200%" width="500%" height="500%">{etapes}</filter>{corps}"#));
        let t = Instant::now();
        let i = render(&f, 0, &Cancel::new()).expect("dessiné, plus petit");
        println!("{} octets : {}×{} en {:?}", f.len(), i.width(), i.height(), t.elapsed());
        assert!(i.width() >= 16 && t.elapsed() < DELAI, "{:?}", t.elapsed());
        // un SVG normal garde sa taille, même avec quelques flous
        let i = render(&svg(r##"<filter id="f"><feGaussianBlur stdDeviation="9"/></filter><rect width="900" height="900" filter="url(#f)"/>"##), 0, &Cancel::new()).unwrap();
        assert_eq!(i.width(), 4096);
    }

    /// Ce que l'estimation n'a pas vu : le dessin est abandonné, sans en empiler plus de deux.
    #[test]
    fn dessin_abandonne() {
        static N: AtomicIsize = AtomicIsize::new(0);
        let lent = |ms| move || {
            std::thread::sleep(Duration::from_millis(ms));
            Ok(RgbaImage::new(1, 1))
        };
        assert!(limiter(&N, Duration::from_secs(20), &Cancel::new(), lent(1)).is_ok());
        assert!(limiter(&N, Duration::from_millis(40), &Cancel::new(), lent(1500)).is_err());
        let annule = Cancel::new();
        annule.cancel();
        assert_eq!(limiter(&N, Duration::from_secs(20), &annule, lent(1500)).unwrap_err(), crate::tr!("annulé"));
        let t = Instant::now();
        assert!(limiter(&N, Duration::from_secs(20), &Cancel::new(), lent(1)).is_err() && t.elapsed() < Duration::from_millis(500), "déjà deux abandonnés");
        std::thread::sleep(Duration::from_millis(2500));
        assert!(limiter(&N, Duration::from_secs(20), &Cancel::new(), lent(1)).is_ok(), "libérés quand ils finissent");
    }

    /// Viewer S2 : le texte est dessiné, ou l'appli peut dire qu'il manque.
    #[test]
    fn texte() {
        let f = svg(r##"<rect width="4096" height="4096" fill="#fff"/><text x="200" y="2000" font-size="900">Bonjour</text>"##);
        assert!(contient_texte(&f) && !contient_texte(&svg("<rect/>")));
        let t = Instant::now();
        let i = render(&f, 256, &Cancel::new()).unwrap();
        let noirs = i.pixels().filter(|p| p[0] < 100).count();
        println!("{noirs} pixels sombres en {:?}", t.elapsed());
        assert_eq!(noirs > 300, cfg!(feature = "img-svg-text"));
    }
}
