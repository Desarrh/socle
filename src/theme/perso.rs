//! Personnalisation poussée (v0.3.0) : densité, profil Nuit (niveau d'écran du Centre),
//! polices installées, thèmes exportés, importés et partagés entre applis.
//!
//! Fichiers :
//! - `%APPDATA%\Socle\themes\<nom>.json` : thèmes exportés (une [`Apparence`] sans fonds de vue) ;
//! - `%APPDATA%\Socle\theme-partage.json` : `{ "horodatage": ms, "theme": … }`, adopté par
//!   chaque appli s'il est plus récent que `Apparence::partage_vu` ;
//! - `%LOCALAPPDATA%\Centre\niveau-ecran.txt` : une ligne `jour`, `soir` ou `nuit` (écrit par le Centre).

use super::fond::Source;
use super::habillage::{Apparence, ModeAccent, ModeTheme};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Espacements des listes et des contrôles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Densite {
    Compacte,
    #[default]
    Normale,
    Aeree,
}

impl Densite {
    /// Facteur appliqué aux espacements egui et à [`Personnalite::ligne`](super::identite::Personnalite).
    pub fn facteur(self) -> f32 {
        match self {
            Densite::Compacte => 0.8,
            Densite::Normale => 1.0,
            Densite::Aeree => 1.25,
        }
    }
}

/// Quand le profil Nuit s'applique.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum ModeNuit {
    /// Jamais (comportement d'avant la v0.3.0).
    #[default]
    Jour,
    /// Toujours.
    Nuit,
    /// Niveau d'écran du Centre (Soir ou Nuit) si « Suivre le Centre », sinon 20 h – 7 h.
    Auto,
}

/// Profil Nuit : ce qui change le soir.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProfilNuit {
    pub mode: ModeNuit,
    /// En mode Auto, suivre le niveau d'écran du Centre (sinon l'heure).
    pub suivre_centre: bool,
    pub theme: ModeTheme,
    /// `None` = accent du jour.
    pub accent: Option<ModeAccent>,
    /// Assombrissement ajouté au fond (0 à 0,6).
    pub voile: f32,
    /// Teinte du verre imposée ; `None` = celle du jour.
    pub verre: Option<f32>,
}

impl Default for ProfilNuit {
    fn default() -> Self {
        ProfilNuit { mode: ModeNuit::Jour, suivre_centre: true, theme: ModeTheme::Sombre, accent: None, voile: 0.25, verre: None }
    }
}

/// Niveau d'écran publié par le Centre.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Niveau {
    Jour,
    Soir,
    Nuit,
}

/// Lit le contenu de `niveau-ecran.txt` (première ligne, casse et espaces ignorés).
pub fn lire_niveau(texte: &str) -> Option<Niveau> {
    match texte.lines().next()?.trim().to_lowercase().as_str() {
        "jour" => Some(Niveau::Jour),
        "soir" => Some(Niveau::Soir),
        "nuit" => Some(Niveau::Nuit),
        _ => None,
    }
}

/// `%LOCALAPPDATA%\Centre\niveau-ecran.txt`.
/// `%LOCALAPPDATA%\Control\niveau-ecran.txt`, ou celui de l'ancien Centre s'il est le seul.
pub fn fichier_centre() -> PathBuf {
    let neuf = crate::paths::cache_dir("Control").join("niveau-ecran.txt");
    let ancien = crate::paths::cache_dir("Centre").join("niveau-ecran.txt");
    if !neuf.exists() && ancien.exists() { ancien } else { neuf }
}

/// `%APPDATA%\Socle` (thèmes, thème partagé).
pub fn dossier_socle() -> PathBuf {
    if crate::paths::en_essai() { crate::paths::dossier_d_essai().join("Socle") } else { crate::paths::config_dir("Socle") }
}

/// Nom du fichier du thème partagé, dans [`dossier_socle`].
pub const FICHIER_PARTAGE: &str = "theme-partage.json";

/// Heure locale entre 20 h et 7 h.
pub fn heure_de_nuit() -> bool {
    #[cfg(windows)]
    {
        let mut t: windows_sys::Win32::Foundation::SYSTEMTIME = unsafe { std::mem::zeroed() };
        unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
        t.wHour >= 20 || t.wHour < 7
    }
    #[cfg(not(windows))]
    false
}

// ---------------------------------------------------------------------------------------------
// Thèmes
// ---------------------------------------------------------------------------------------------

#[derive(Serialize, Deserialize)]
struct Partage {
    horodatage: u64,
    theme: Apparence,
}

/// Un fichier de thème : l'apparence, et de quoi la retrouver sur un autre PC.
#[derive(Serialize, Deserialize)]
struct Fichier {
    #[serde(flatten)]
    theme: Apparence,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    image: Option<ImageJointe>,
    /// Sauvegarde d'une appli (fonds de vue compris) : tout est repris tel quel.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    complet: bool,
}

/// Image de fond jointe au thème.
#[derive(Serialize, Deserialize)]
struct ImageJointe {
    nom: String,
    /// Fichier JPEG, PNG ou WebP, en base 64.
    base64: String,
}

/// Ce qui manque à un thème lu, à dire à l'utilisateur.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Manque {
    Rien,
    /// Fichier d'avant la v0.7.2, qui ne dit pas quel était le fond : celui de l'appli reste.
    Fond,
    /// L'image de fond n'est ni jointe ni à sa place : le fond de l'appli reste.
    Image(String),
}

/// Un thème lu, prêt à être adopté.
#[derive(Clone, Debug, PartialEq)]
pub struct Lu {
    pub theme: Apparence,
    pub manque: Manque,
    /// Vrai pour une sauvegarde : ses fonds de vue et ses valeurs absentes sont repris.
    pub complet: bool,
}

/// Image jointe au-delà de laquelle elle est réduite (le thème reste facile à envoyer).
const MAX_IMAGE: usize = 3 << 20;
/// Côté le plus long d'une image réduite.
const COTE_IMAGE: u32 = 3840;
/// Fichier de thème refusé au-delà (aucun n'approche cette taille).
const MAX_FICHIER: u64 = 64 << 20;

/// Ce qui voyage dans un thème : tout sauf les fonds propres aux vues et la marque du partage.
/// [`super::Habillage::theme`] y ajoute les valeurs par défaut de l'appli qui envoie.
pub fn portable(a: &Apparence) -> Apparence {
    Apparence { vues: Default::default(), derniers_fonds: Default::default(), partage_vu: 0, ..a.clone() }
}

fn image_du_fond(a: &Apparence) -> Option<&Path> {
    match a.fond.as_ref().map(|f| &f.source) {
        Some(Source::Image { chemin }) => Some(chemin),
        _ => None,
    }
}

/// L'image de fond a changé de place : le thème la suit.
fn deplacer_image(a: &mut Apparence, vers: &Path) {
    if let Some(Source::Image { chemin }) = a.fond.as_mut().map(|f| &mut f.source) {
        *chemin = vers.to_path_buf();
    }
    if let Some((chemin, _)) = a.aspect.as_mut().and_then(|x| x.accent_image.as_mut()) {
        *chemin = vers.to_path_buf();
    }
}

/// Format d'un fichier que toutes les applis savent lire, d'après son contenu.
fn extension(octets: &[u8]) -> Option<&'static str> {
    match image::guess_format(octets).ok()? {
        image::ImageFormat::Jpeg => Some("jpg"),
        image::ImageFormat::Png => Some("png"),
        image::ImageFormat::WebP => Some("webp"),
        _ => None,
    }
}

/// Prépare l'image à joindre : telle quelle si elle est petite, sinon réduite en JPEG.
fn joindre(chemin: &Path) -> Result<ImageJointe, String> {
    let absente = || crate::tr!("Image du fond introuvable : {f}", f = chemin.display());
    let taille = std::fs::metadata(chemin).map_err(|_| absente())?.len();
    let mut octets = if taille <= MAX_IMAGE as u64 { std::fs::read(chemin).map_err(|_| absente())? } else { Vec::new() };
    if extension(&octets).is_none() {
        let img = crate::images::thumbnail(chemin, COTE_IMAGE, &crate::Cancel::new())?;
        let rgb = image::DynamicImage::ImageRgba8(img).into_rgb8();
        for qualite in [90, 80, 65] {
            octets.clear();
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut octets, qualite).encode_image(&rgb).map_err(|e| e.to_string())?;
            if octets.len() <= MAX_IMAGE {
                break;
            }
        }
    }
    Ok(ImageJointe { nom: chemin.file_stem().unwrap_or_default().to_string_lossy().into_owned(), base64: base64(&octets) })
}

/// Pose l'image jointe dans `<dossier>\images` (une seule fois par image) et rend sa place.
fn poser_image(dossier: &Path, i: &ImageJointe) -> Option<PathBuf> {
    let octets = de_base64(&i.base64)?;
    let ext = extension(&octets)?;
    let h = octets.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    let p = dossier.join("images").join(format!("{}-{h:016x}.{ext}", nom_de_fichier(&i.nom)));
    if std::fs::metadata(&p).is_ok_and(|m| m.len() == octets.len() as u64) {
        return Some(p);
    }
    crate::paths::write_atomic(&p, &octets).ok().map(|_| p)
}

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn base64(o: &[u8]) -> String {
    let mut s = String::with_capacity(o.len().div_ceil(3) * 4);
    for c in o.chunks(3) {
        let v = (c[0] as u32) << 16 | (c.get(1).copied().unwrap_or(0) as u32) << 8 | c.get(2).copied().unwrap_or(0) as u32;
        for k in 0..4 {
            s.push(if k <= c.len() { ALPHABET[(v >> (18 - 6 * k) & 63) as usize] as char } else { '=' });
        }
    }
    s
}

fn de_base64(s: &str) -> Option<Vec<u8>> {
    let s = s.trim().trim_end_matches('=').as_bytes();
    let mut o = Vec::with_capacity(s.len() * 3 / 4);
    for c in s.chunks(4) {
        let mut v = 0u32;
        for k in 0..4 {
            v = v << 6 | c.get(k).map_or(Some(0), |b| ALPHABET.iter().position(|a| a == b).map(|p| p as u32))?;
        }
        if c.len() < 2 {
            return None;
        }
        o.extend_from_slice(&v.to_be_bytes()[1..c.len()]);
    }
    Some(o)
}

/// Nom utilisable comme nom de fichier (lettres, chiffres, espace, `-`, `_`).
pub fn nom_de_fichier(nom: &str) -> String {
    let s: String = nom.trim().chars().map(|c| if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_') { c } else { '-' }).collect();
    let s = s.trim().to_string();
    if s.is_empty() { "theme".into() } else { s.chars().take(60).collect() }
}

/// Écrit `<dossier>\themes\<nom>.json`, image de fond jointe : le fichier suffit sur un autre PC.
/// `a` vient de [`super::Habillage::theme`]. Peut réduire une grande image : à appeler sur un thread.
pub fn exporter(dossier: &Path, nom: &str, a: &Apparence) -> Result<PathBuf, String> {
    let p = dossier.join("themes").join(format!("{}.json", nom_de_fichier(nom)));
    let mut theme = portable(a);
    let image = image_du_fond(&theme).map(joindre).transpose()?;
    if let Some(i) = &image {
        // le chemin ne dirait rien ailleurs, et montrerait le nom de l'utilisateur
        deplacer_image(&mut theme, Path::new(&i.nom));
    }
    let json = serde_json::to_vec_pretty(&Fichier { theme, image, complet: false }).map_err(|e| e.to_string())?;
    crate::paths::write_atomic(&p, &json)?;
    Ok(p)
}

/// Lit un thème (fichier exporté, sauvegarde, ou thème partagé). L'image jointe est posée dans
/// `<dossier>\images`.
pub fn lire_theme(chemin: &Path, dossier: &Path) -> Result<Lu, String> {
    let erreur = |e: String| format!("{} : {e}", chemin.display());
    if std::fs::metadata(chemin).map_err(|e| erreur(e.to_string()))?.len() > MAX_FICHIER {
        return Err(erreur(crate::tr!("fichier trop gros").into()));
    }
    let s = std::fs::read_to_string(chemin).map_err(|e| erreur(e.to_string()))?;
    if let Ok(p) = serde_json::from_str::<Partage>(&s) {
        return Ok(verifier(p.theme.normalise()));
    }
    let f: Fichier = serde_json::from_str(&s).map_err(|e| erreur(e.to_string()))?;
    let mut theme = f.theme.normalise();
    if f.complet {
        return Ok(Lu { theme, manque: Manque::Rien, complet: true });
    }
    if let Some(i) = &f.image {
        match poser_image(dossier, i) {
            Some(p) => deplacer_image(&mut theme, &p),
            None => return Ok(Lu { theme, manque: Manque::Image(i.nom.clone()), complet: false }),
        }
    }
    Ok(verifier(theme))
}

/// Le thème a-t-il un fond, et son image est-elle là ?
fn verifier(theme: Apparence) -> Lu {
    let manque = match (&theme.fond, image_du_fond(&theme)) {
        (None, _) => Manque::Fond,
        (_, Some(p)) if !p.is_file() => Manque::Image(p.file_name().unwrap_or_default().to_string_lossy().into_owned()),
        _ => Manque::Rien,
    };
    Lu { theme, manque, complet: false }
}

/// Garde l'apparence d'une appli avant qu'un thème la remplace :
/// `<dossier>\sauvegardes\<appli> <date>.json` (les 10 dernières de chaque appli). Ce fichier
/// s'importe comme un thème et remet tout, fonds de vue compris.
pub fn sauvegarder(dossier: &Path, appli: &str, a: &Apparence) -> Result<PathBuf, String> {
    let d = dossier.join("sauvegardes");
    let date = crate::paths::horodatage();
    let libre = (0..).map(|n| if n == 0 { format!("{appli} {date}.json") } else { format!("{appli} {date} {n}.json") }).map(|n| d.join(n)).find(|p| !p.exists());
    let p = libre.unwrap_or_else(|| d.join(format!("{appli}.json")));
    let json = serde_json::to_vec_pretty(&Fichier { theme: a.clone(), image: None, complet: true }).map_err(|e| e.to_string())?;
    crate::paths::write_atomic(&p, &json)?;
    let debut = format!("{appli} ");
    let mut v: Vec<PathBuf> = std::fs::read_dir(&d).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(&debut))).collect();
    v.sort();
    for vieux in v.iter().rev().skip(10) {
        let _ = std::fs::remove_file(vieux);
    }
    Ok(p)
}

/// Thèmes exportés : (nom, chemin), triés par nom.
pub fn themes(dossier: &Path) -> Vec<(String, PathBuf)> {
    let mut v: Vec<(String, PathBuf)> = std::fs::read_dir(dossier.join("themes"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("json")))
        .filter_map(|p| Some((p.file_stem()?.to_string_lossy().into_owned(), p)))
        .collect();
    v.sort_by_key(|(n, _)| n.to_lowercase());
    v
}

/// Écrit le thème partagé avec un horodatage (ms) plus récent que `deja_vu` ; le renvoie.
/// Refuse si l'image de fond n'existe plus : les autres applis n'auraient rien à montrer.
pub fn partager(dossier: &Path, a: &Apparence, deja_vu: u64) -> Result<u64, String> {
    if let Some(p) = image_du_fond(a).filter(|p| !p.is_file()) {
        return Err(crate::tr!("Image du fond introuvable : {f}", f = p.display()));
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    let horodatage = now.max(deja_vu + 1);
    let json = serde_json::to_vec_pretty(&Partage { horodatage, theme: portable(a) }).map_err(|e| e.to_string())?;
    crate::paths::write_atomic(&dossier.join(FICHIER_PARTAGE), &json)?;
    Ok(horodatage)
}

/// Thème partagé et son horodatage.
pub fn lire_partage(dossier: &Path) -> Option<(u64, Lu)> {
    let s = std::fs::read_to_string(dossier.join(FICHIER_PARTAGE)).ok()?;
    let p: Partage = serde_json::from_str(&s).ok()?;
    Some((p.horodatage, verifier(p.theme.normalise())))
}

/// Attend que le dossier du thème partagé change et appelle `avertir` : une appli ouverte et
/// immobile l'adopte sans minuterie. Le thread dort entre deux changements et s'arrête quand la
/// valeur est libérée.
pub struct Guetteur(Arc<super::bureau::Evenement>);

impl Guetteur {
    pub fn new(dossier: &Path, avertir: impl Fn() + Send + 'static) -> Option<Guetteur> {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Foundation::{INVALID_HANDLE_VALUE, WAIT_OBJECT_0};
        use windows_sys::Win32::Storage::FileSystem::{FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE, FindCloseChangeNotification, FindFirstChangeNotificationW, FindNextChangeNotification};
        use windows_sys::Win32::System::Threading::{INFINITE, WaitForMultipleObjects};
        let d: Vec<u16> = dossier.as_os_str().encode_wide().chain([0]).collect();
        let h = unsafe { FindFirstChangeNotificationW(d.as_ptr(), 0, FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE) };
        if h == INVALID_HANDLE_VALUE || h.is_null() {
            return None;
        }
        let fin = Arc::new(super::bureau::Evenement::manuel());
        let (h, f) = (h as isize, fin.clone());
        let lance = std::thread::Builder::new().name("socle-theme-partage".into()).stack_size(128 * 1024).spawn(move || {
            while unsafe { WaitForMultipleObjects(2, [f.0 as _, h as _].as_ptr(), 0, INFINITE) } == WAIT_OBJECT_0 + 1 {
                avertir();
                if unsafe { FindNextChangeNotification(h as _) } == 0 {
                    break;
                }
            }
            unsafe { FindCloseChangeNotification(h as _) };
        });
        if lance.is_err() {
            unsafe { FindCloseChangeNotification(h as _) };
            return None;
        }
        Some(Guetteur(fin))
    }
}

impl Drop for Guetteur {
    fn drop(&mut self) {
        self.0.declencher();
    }
}

// ---------------------------------------------------------------------------------------------
// Polices
// ---------------------------------------------------------------------------------------------

/// Clé de la police choisie dans les `FontDefinitions`.
pub const CLE_POLICE: &str = "socle-perso";

/// Polices installées (Windows et utilisateur) : (famille, fichier), triées. Lit seulement le
/// registre (quelques ms), aucun fichier de police.
pub fn polices_installees() -> Vec<(String, PathBuf)> {
    let mut v = Vec::new();
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
        lire_registre(HKEY_LOCAL_MACHINE, &mut v);
        lire_registre(HKEY_CURRENT_USER, &mut v);
    }
    v.sort_by_key(|a: &(String, PathBuf)| a.0.to_lowercase());
    v.dedup_by(|a, b| a.0.eq_ignore_ascii_case(&b.0));
    v
}

/// Famille affichable d'une valeur du registre (« Segoe UI (TrueType) » → « Segoe UI ») ;
/// `None` pour les variantes grasses ou italiques.
pub fn famille(nom_registre: &str) -> Option<String> {
    let n = nom_registre.split(" (").next()?.split(" & ").next()?.trim();
    let styles = ["bold", "italic", "oblique", "gras", "italique"];
    let bas = n.to_lowercase();
    if n.is_empty() || bas.split_whitespace().any(|m| styles.contains(&m)) {
        return None;
    }
    Some(n.to_string())
}

#[cfg(windows)]
fn lire_registre(racine: windows_sys::Win32::System::Registry::HKEY, out: &mut Vec<(String, PathBuf)>) {
    use windows_sys::Win32::System::Registry::{KEY_READ, REG_EXPAND_SZ, REG_SZ, RegCloseKey, RegEnumValueW, RegOpenKeyExW};
    let sous: Vec<u16> = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Fonts\0".encode_utf16().collect();
    let mut cle = std::ptr::null_mut();
    if unsafe { RegOpenKeyExW(racine, sous.as_ptr(), 0, KEY_READ, &mut cle) } != 0 {
        return;
    }
    let windir = std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let fonts = windir.join("Fonts");
    let mut nom = vec![0u16; 1024];
    let mut val = vec![0u16; 1024];
    for i in 0.. {
        let mut ln = nom.len() as u32;
        let mut lv = (val.len() * 2) as u32;
        let mut ty = 0u32;
        let r = unsafe { RegEnumValueW(cle, i, nom.as_mut_ptr(), &mut ln, std::ptr::null(), &mut ty, val.as_mut_ptr().cast(), &mut lv) };
        if r == 259 {
            break; // ERROR_NO_MORE_ITEMS
        }
        if r != 0 || (ty != REG_SZ && ty != REG_EXPAND_SZ) {
            continue;
        }
        let n = String::from_utf16_lossy(&nom[..ln as usize]);
        let v = &val[..(lv as usize / 2).min(val.len())];
        let v = String::from_utf16_lossy(v.split(|&c| c == 0).next().unwrap_or(&[]));
        let f = PathBuf::from(v.trim());
        let ext = f.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        if !matches!(ext.as_str(), "ttf" | "otf" | "ttc") {
            continue;
        }
        if let Some(fam) = famille(&n) {
            out.push((fam, if f.is_absolute() { f } else { fonts.join(f) }));
        }
    }
    unsafe { RegCloseKey(cle) };
}

/// Fichier d'une famille installée.
pub fn chemin_police(famille: &str) -> Option<PathBuf> {
    polices_installees().into_iter().find(|(n, _)| n.eq_ignore_ascii_case(famille)).map(|(_, p)| p)
}

/// Applique la police choisie (en tête de la famille proportionnelle) et la taille du texte :
/// chaque police est mise à l'échelle par `rapport` (nouvelle taille / taille déjà appliquée,
/// les réglages propres des polices sont gardés) ; la police choisie reçoit `echelle`.
pub fn ajuster_polices(defs: &mut egui::FontDefinitions, perso: Option<egui::FontData>, rapport: f32, echelle: f32) {
    use egui::FontFamily;
    defs.font_data.remove(CLE_POLICE);
    for v in defs.families.values_mut() {
        v.retain(|n| n != CLE_POLICE);
    }
    if (rapport - 1.0).abs() > 1e-4 {
        for fd in defs.font_data.values_mut() {
            Arc::make_mut(fd).tweak.scale *= rapport;
        }
    }
    if let Some(mut fd) = perso {
        fd.tweak.scale = echelle;
        defs.font_data.insert(CLE_POLICE.into(), Arc::new(fd));
        defs.families.entry(FontFamily::Proportional).or_default().insert(0, CLE_POLICE.into());
        // gras : le vrai Segoe UI Bold reste s'il est installé
        if let Some(b) = defs.families.get_mut(&FontFamily::Name("bold".into())) {
            if !b.iter().any(|n| n == "segoe-bold") {
                b.insert(0, CLE_POLICE.into());
            }
        }
    }
}

impl Apparence {
    /// Valeurs ramenées dans leurs bornes (thème importé à la main).
    pub fn normalise(mut self) -> Apparence {
        self.taille_texte = if self.taille_texte.is_finite() { self.taille_texte.clamp(0.85, 1.3) } else { 1.0 };
        self.arrondi = self.arrondi.map(|a| a.min(24));
        self.nuit.voile = if self.nuit.voile.is_finite() { self.nuit.voile.clamp(0.0, 0.6) } else { 0.25 };
        self.nuit.verre = self.nuit.verre.filter(|v| v.is_finite()).map(|v| v.clamp(0.0, 1.0));
        let borne = |v: &mut f32, defaut: f32| *v = if v.is_finite() { v.clamp(0.0, 1.0) } else { defaut };
        borne(&mut self.vitre.flou, 0.0);
        borne(&mut self.vitre.voile, 0.0);
        for f in self.fond.iter_mut().chain(self.vues.values_mut()) {
            borne(&mut f.flou, 0.0);
            borne(&mut f.voile, 0.0);
            borne(&mut f.verre, 0.45);
            borne(&mut f.flou_verre, 1.0);
            f.ancre.iter_mut().for_each(|a| borne(a, 0.5));
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dossier(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("socle-test-perso-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn niveau_du_centre() {
        assert_eq!(lire_niveau("soir\r\n"), Some(Niveau::Soir));
        assert_eq!(lire_niveau(" Nuit "), Some(Niveau::Nuit));
        assert_eq!(lire_niveau("jour"), Some(Niveau::Jour));
        assert_eq!(lire_niveau(""), None);
        assert_eq!(lire_niveau("midi"), None);
    }

    #[test]
    fn familles_du_registre() {
        assert_eq!(famille("Segoe UI (TrueType)").as_deref(), Some("Segoe UI"));
        assert_eq!(famille("Cambria & Cambria Math (TrueType)").as_deref(), Some("Cambria"));
        assert_eq!(famille("Segoe UI Bold Italic (TrueType)"), None);
        assert_eq!(famille("Arial Italic (TrueType)"), None);
        assert_eq!(famille("Segoe UI Light (TrueType)").as_deref(), Some("Segoe UI Light"));
    }

    #[test]
    fn export_import_et_liste() {
        let d = dossier("export");
        let mut a = Apparence { taille_texte: 1.1, densite: Densite::Aeree, arrondi: Some(4), police: Some("Bahnschrift".into()), ..Apparence::default() };
        a.vues.insert("dev".into(), Default::default());
        a.partage_vu = 42;
        let p = exporter(&d, "Mon thème: nuit/2", &a).unwrap();
        assert_eq!(p.file_name().unwrap().to_string_lossy(), "Mon thème- nuit-2.json");
        let b = lire_theme(&p, &d).unwrap();
        assert_eq!((&b.manque, b.complet), (&Manque::Fond, false), "aucun fond dans ce thème");
        let b = b.theme;
        assert!(b.vues.is_empty() && b.partage_vu == 0, "ni fonds de vue ni marque de partage");
        assert_eq!(b, portable(&a));
        assert_eq!(themes(&d).len(), 1);
        // bornes
        std::fs::write(d.join("x.json"), r#"{"taille_texte": 9.0, "arrondi": 200}"#).unwrap();
        let c = lire_theme(&d.join("x.json"), &d).unwrap().theme;
        assert_eq!((c.taille_texte, c.arrondi), (1.3, Some(24)));
        assert!(lire_theme(&d.join("absent.json"), &d).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn base64_aller_retour() {
        assert_eq!((base64(b""), base64(b"M"), base64(b"Ma"), base64(b"Man")), ("".into(), "TQ==".into(), "TWE=".into(), "TWFu".into()));
        let o: Vec<u8> = (0..1000u32).map(|i| (i * 7 % 256) as u8).collect();
        for n in [0, 1, 2, 3, 4, 998, 999, 1000] {
            assert_eq!(de_base64(&base64(&o[..n])).as_deref(), Some(&o[..n]));
        }
        assert_eq!((de_base64("T"), de_base64("T*Fu")), (None, None));
    }

    fn avec_image(p: &Path) -> Apparence {
        Apparence { fond: Some(super::super::fond::Fond { source: Source::Image { chemin: p.to_path_buf() }, ..Default::default() }), ..Apparence::default() }
    }

    #[test]
    fn le_fichier_suffit_sur_un_autre_pc() {
        let (a, b) = (dossier("pc-a"), dossier("pc-b"));
        std::fs::create_dir_all(&a).unwrap();
        let img = a.join("été à la mer.png");
        image::RgbImage::from_fn(300, 200, |x, y| image::Rgb([x as u8, y as u8, 90])).save(&img).unwrap();
        let origine = std::fs::read(&img).unwrap();
        let f = exporter(&a, "mer", &avec_image(&img)).unwrap();
        let json = std::fs::read_to_string(&f).unwrap();
        assert!(!json.contains("socle-test-perso"), "aucun chemin de ce PC dans le fichier");
        // l'autre PC n'a que le .json
        std::fs::create_dir_all(&b).unwrap();
        let recu = b.join("recu.json");
        std::fs::rename(&f, &recu).unwrap();
        std::fs::remove_dir_all(&a).unwrap();
        let t = lire_theme(&recu, &b).unwrap();
        assert_eq!(t.manque, Manque::Rien);
        let posee = image_du_fond(&t.theme).unwrap().to_path_buf();
        assert!(posee.starts_with(b.join("images")));
        assert_eq!(std::fs::read(&posee).unwrap(), origine, "petite image : jointe telle quelle");
        // deux imports : une seule copie
        assert_eq!(image_du_fond(&lire_theme(&recu, &b).unwrap().theme), Some(posee.as_path()));
        assert_eq!(std::fs::read_dir(b.join("images")).unwrap().count(), 1);
        // image jointe abîmée : dit, pas d'erreur
        let abime = json.replace("\"base64\": \"iVBOR", "\"base64\": \"AAAAA");
        assert_ne!(abime, json);
        std::fs::write(&recu, abime).unwrap();
        assert_eq!(lire_theme(&recu, &b).unwrap().manque, Manque::Image("été à la mer".into()));
        let _ = std::fs::remove_dir_all(&b);
    }

    #[test]
    fn grande_image_reduite() {
        let d = dossier("grande");
        std::fs::create_dir_all(&d).unwrap();
        let img = d.join("grande.bmp");
        // bruit : le pire cas pour le JPEG
        let mut g = 7u32;
        image::RgbImage::from_fn(5000, 1500, |_, _| { g = g.wrapping_mul(1664525).wrapping_add(1013904223); image::Rgb([(g >> 24) as u8 / 2, (g >> 16) as u8 / 4, 60]) }).save(&img).unwrap();
        let f = exporter(&d, "grande", &avec_image(&img)).unwrap();
        let taille = std::fs::metadata(&f).unwrap().len();
        assert!(taille < 8 << 20, "{} Mo", taille >> 20);
        let t = lire_theme(&f, &d).unwrap();
        let (w, h) = image::image_dimensions(image_du_fond(&t.theme).unwrap()).unwrap();
        assert_eq!((w, h), (3840, 1152));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn image_absente_dite_des_l_envoi() {
        let d = dossier("absente");
        let a = avec_image(&d.join("partie.jpg"));
        assert!(exporter(&d, "x", &a).unwrap_err().contains("partie.jpg"));
        assert!(partager(&d, &a, 0).unwrap_err().contains("partie.jpg"));
        assert!(!d.join(FICHIER_PARTAGE).exists(), "rien d'envoyé");
        // ancien fichier, avec un chemin qui n'existe plus
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("vieux.json"), serde_json::to_vec(&a).unwrap()).unwrap();
        assert_eq!(lire_theme(&d.join("vieux.json"), &d).unwrap().manque, Manque::Image("partie.jpg".into()));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn sauvegarde_complete_et_bornee() {
        let d = dossier("sauvegarde");
        let mut a = Apparence { arrondi: Some(7), ..Apparence::default() };
        a.vues.insert("bureau".into(), Default::default());
        let p = sauvegarder(&d, "Files", &a).unwrap();
        let t = lire_theme(&p, &d).unwrap();
        assert!(t.complet && t.theme == a && t.manque == Manque::Rien, "fonds de vue compris");
        for _ in 0..14 {
            sauvegarder(&d, "Files", &a).unwrap();
        }
        sauvegarder(&d, "Clip", &a).unwrap();
        assert_eq!(std::fs::read_dir(d.join("sauvegardes")).unwrap().count(), 11, "10 de Files, 1 de Clip");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn guetteur_previent_puis_s_arrete() {
        let d = dossier("guetteur");
        std::fs::create_dir_all(&d).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let g = Guetteur::new(&d, move || { let _ = tx.send(()); }).unwrap();
        assert!(rx.recv_timeout(std::time::Duration::from_millis(200)).is_err(), "rien tant que rien ne change");
        partager(&d, &Apparence::default(), 0).unwrap();
        rx.recv_timeout(std::time::Duration::from_secs(5)).expect("prévenu");
        drop(g);
        // le thread rend sa copie de `tx` en s'arrêtant
        let fin = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while rx.recv_timeout(std::time::Duration::from_millis(50)) != Err(std::sync::mpsc::RecvTimeoutError::Disconnected) {
            assert!(std::time::Instant::now() < fin, "le thread ne s'arrête pas");
        }
        assert!(Guetteur::new(&d.join("absent"), || {}).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn partage_horodate() {
        let d = dossier("partage");
        assert!(lire_partage(&d).is_none());
        let a = Apparence { densite: Densite::Compacte, ..Apparence::default() };
        let h = partager(&d, &a, u64::MAX - 10).unwrap();
        assert_eq!(h, u64::MAX - 9, "toujours plus récent que ce qu'on a vu");
        let (h2, b) = lire_partage(&d).unwrap();
        assert_eq!((h2, b.theme.densite), (h, Densite::Compacte));
        // un thème partagé s'importe aussi comme un thème
        assert_eq!(lire_theme(&d.join(FICHIER_PARTAGE), &d).unwrap().theme.densite, Densite::Compacte);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn polices_listees_sans_les_charger() {
        let v = polices_installees();
        if cfg!(windows) {
            assert!(v.iter().any(|(n, _)| n == "Segoe UI"), "Segoe UI installée");
            assert!(v.iter().all(|(n, _)| !n.contains("Bold")));
        }
    }

    #[test]
    fn echelle_des_polices() {
        let mut defs = crate::theme::font_definitions(crate::theme::FontOptions::default());
        let avant: Vec<f32> = defs.font_data.values().map(|f| f.tweak.scale).collect();
        ajuster_polices(&mut defs, Some(egui::FontData::from_static(&[])), 1.2, 1.2);
        assert_eq!(defs.families[&egui::FontFamily::Proportional][0], CLE_POLICE);
        assert_eq!(defs.font_data[CLE_POLICE].tweak.scale, 1.2);
        // retour : police retirée, échelles d'origine (réglages propres des polices gardés)
        ajuster_polices(&mut defs, None, 1.0 / 1.2, 1.0);
        assert!(!defs.font_data.contains_key(CLE_POLICE));
        let apres: Vec<f32> = defs.font_data.values().map(|f| f.tweak.scale).collect();
        assert!(avant.iter().zip(&apres).all(|(a, b)| (a - b).abs() < 1e-5), "{avant:?} {apres:?}");
    }
}
