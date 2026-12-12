//! Personnalisation poussée (v0.3.0) : densité, profil Nuit (niveau d'écran du Centre),
//! polices installées, thèmes exportés, importés et partagés entre applis.
//!
//! Fichiers :
//! - `%APPDATA%\Socle\themes\<nom>.json` : thèmes exportés (une [`Apparence`] sans fonds de vue) ;
//! - `%APPDATA%\Socle\theme-partage.json` : `{ "horodatage": ms, "theme": … }`, adopté par
//!   chaque appli s'il est plus récent que `Apparence::partage_vu` ;
//! - `%LOCALAPPDATA%\Centre\niveau-ecran.txt` : une ligne `jour`, `soir` ou `nuit` (écrit par le Centre).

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
    crate::paths::config_dir("Socle")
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

/// Ce qui voyage dans un thème : tout sauf les fonds propres aux vues et la marque du partage.
pub fn portable(a: &Apparence) -> Apparence {
    Apparence { vues: Default::default(), derniers_fonds: Default::default(), partage_vu: 0, ..a.clone() }
}

/// Nom utilisable comme nom de fichier (lettres, chiffres, espace, `-`, `_`).
pub fn nom_de_fichier(nom: &str) -> String {
    let s: String = nom.trim().chars().map(|c| if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_') { c } else { '-' }).collect();
    let s = s.trim().to_string();
    if s.is_empty() { "theme".into() } else { s.chars().take(60).collect() }
}

/// Écrit `<dossier>\themes\<nom>.json`.
pub fn exporter(dossier: &Path, nom: &str, a: &Apparence) -> Result<PathBuf, String> {
    let p = dossier.join("themes").join(format!("{}.json", nom_de_fichier(nom)));
    let json = serde_json::to_vec_pretty(&portable(a)).map_err(|e| e.to_string())?;
    crate::paths::write_atomic(&p, &json)?;
    Ok(p)
}

/// Lit un thème (fichier exporté, ou thème partagé).
pub fn lire_theme(chemin: &Path) -> Result<Apparence, String> {
    let s = std::fs::read_to_string(chemin).map_err(|e| format!("{} : {e}", chemin.display()))?;
    if let Ok(p) = serde_json::from_str::<Partage>(&s) {
        return Ok(p.theme.normalise());
    }
    serde_json::from_str::<Apparence>(&s).map(Apparence::normalise).map_err(|e| format!("{} : {e}", chemin.display()))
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
pub fn partager(dossier: &Path, a: &Apparence, deja_vu: u64) -> Result<u64, String> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    let horodatage = now.max(deja_vu + 1);
    let json = serde_json::to_vec_pretty(&Partage { horodatage, theme: portable(a) }).map_err(|e| e.to_string())?;
    crate::paths::write_atomic(&dossier.join(FICHIER_PARTAGE), &json)?;
    Ok(horodatage)
}

/// Thème partagé et son horodatage.
pub fn lire_partage(dossier: &Path) -> Option<(u64, Apparence)> {
    let s = std::fs::read_to_string(dossier.join(FICHIER_PARTAGE)).ok()?;
    let p: Partage = serde_json::from_str(&s).ok()?;
    Some((p.horodatage, p.theme.normalise()))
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
    v.sort_by(|a: &(String, PathBuf), b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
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
        let b = lire_theme(&p).unwrap();
        assert!(b.vues.is_empty() && b.partage_vu == 0, "ni fonds de vue ni marque de partage");
        assert_eq!(b, portable(&a));
        assert_eq!(themes(&d).len(), 1);
        // bornes
        std::fs::write(d.join("x.json"), r#"{"taille_texte": 9.0, "arrondi": 200}"#).unwrap();
        let c = lire_theme(&d.join("x.json")).unwrap();
        assert_eq!((c.taille_texte, c.arrondi), (1.3, Some(24)));
        assert!(lire_theme(&d.join("absent.json")).is_err());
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
        assert_eq!((h2, b.densite), (h, Densite::Compacte));
        // un thème partagé s'importe aussi comme un thème
        assert_eq!(lire_theme(&d.join(FICHIER_PARTAGE)).unwrap().densite, Densite::Compacte);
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
