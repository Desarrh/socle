//! Mise à jour depuis GitHub Releases (fusion de `explorateur/src/updater.rs` et
//! `lecteur-universel/src/update.rs`, même mécanisme) :
//! - au plus une fois par 24 h (`due`), en arrière-plan : `curl.exe` (fourni avec Windows 10/11)
//!   interroge l'API ; aucune pile réseau dans l'exe ;
//! - si `tag_name` est plus récent que la version compilée → bandeau « Installer » ;
//! - installation : zip dans %TEMP%, exe extrait, l'exe en cours est renommé `.old` (Windows
//!   l'autorise), le nouveau prend sa place, relance avec `--apres-maj`. Le `.old` est supprimé
//!   au démarrage suivant (`cleanup_old`).
//!
//! **Essai et retour arrière** (v0.1.6) : après l'installation, la nouvelle version est « à
//! l'essai » (témoin `<exe>.essai`) et l'ancien exe `.old` est gardé. L'app appelle :
//! - [`startup`] tout au début de `main` : compte les démarrages ; après [`MAX_TRIES`]
//!   démarrages sans confirmation, remet l'ancienne version, la relance (`--retour-maj`) et
//!   refuse cette version aux vérifications suivantes ;
//! - [`confirm_started`] après la première image affichée : l'essai est réussi ;
//! - [`rollback_on_panic`] après `crash::install` : une panique pendant l'essai remet
//!   l'ancienne version tout de suite.
//!
//! Drapeau de relance unifié : `--apres-maj`. `is_after_update()` reconnaît aussi l'ancien
//! `--after-update` de l'explorateur (une ancienne version installée relance la nouvelle avec).

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

const NO_WINDOW: u32 = 0x0800_0000;
pub const RELAUNCH_FLAG: &str = "--apres-maj";
/// Drapeau de l'ancienne version relancée après un retour arrière.
pub const ROLLBACK_FLAG: &str = "--retour-maj";
/// Démarrages sans confirmation tolérés avant le retour arrière.
pub const MAX_TRIES: u32 = 2;

/// Paramètres propres à chaque app.
#[derive(Clone, Debug)]
pub struct Updater {
    /// `Desarrh/explorateur`
    pub repo: &'static str,
    /// Version compilée : `env!("CARGO_PKG_VERSION")`.
    pub current: &'static str,
    /// Fin du nom de l'asset zip, ex. `windows-x64.zip`.
    pub asset_suffix: &'static str,
    /// Nom de l'exe dans le zip (`None` = le premier `.exe`).
    pub exe_name: Option<&'static str>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    /// Version sans le `v` (`0.3.1`).
    pub version: String,
    pub tag: String,
    pub url: String,
    /// Page de la release (« nouveautés »).
    pub page: String,
    pub notes: String,
    /// Empreinte SHA-256 de l'asset (champ `digest` de l'API GitHub), en hexadécimal.
    pub sha256: String,
}

/// Taille maximale de l'exe extrait du zip.
const MAX_EXE: u64 = 500 * 1024 * 1024;

/// `curl.exe` de Windows par son chemin complet (jamais un `curl.exe` posé dans le dossier
/// courant ou le PATH), HTTPS obligatoire, redirections comprises.
fn curl() -> Command {
    let root = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let mut c = Command::new(root.join("System32").join("curl.exe"));
    c.args(["--proto", "=https", "--proto-redir", "=https"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(NO_WINDOW);
    }
    c
}

fn parse_ver(s: &str) -> Option<(u32, u32, u32)> {
    let s = s.trim().trim_start_matches(['v', 'V']);
    let mut it = s.split(['.', '-']).map(|x| x.parse::<u32>().ok());
    Some((it.next()??, it.next().flatten().unwrap_or(0), it.next().flatten().unwrap_or(0)))
}

/// `v0.3.0` est-il plus récent que `0.2.9` ?
pub fn is_newer(tag: &str, current: &str) -> bool {
    matches!((parse_ver(tag), parse_ver(current)), (Some(a), Some(b)) if a > b)
}

/// Faut-il vérifier ? (dernière vérification il y a plus de 24 h ; secondes Unix, 0 = jamais).
pub fn due(last_check: u64) -> bool {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    now.saturating_sub(last_check) >= 24 * 3600
}

/// Relancé par une mise à jour ou un retour arrière ? (l'instance précédente est en train de
/// se fermer)
pub fn is_after_update() -> bool {
    std::env::args().any(|a| a == RELAUNCH_FLAG || a == ROLLBACK_FLAG || a == "--after-update")
}

impl Updater {
    /// Interroge GitHub (bloquant, ~0,3–1 s : à appeler sur un thread). `Ok(None)` = à jour.
    pub fn check(&self) -> Result<Option<Release>, String> {
        let ua = format!("User-Agent: {}-updater", self.repo.rsplit('/').next().unwrap_or("socle"));
        let out = curl()
            .args(["-sL", "--max-time", "15", "-H", &ua, "-H", "Accept: application/vnd.github+json", "--"])
            .arg(format!("https://api.github.com/repos/{}/releases/latest", self.repo))
            .output()
            .map_err(|e| crate::tr!("curl introuvable : {e}", e = e))?;
        if !out.status.success() {
            return Err(crate::tr!("pas de connexion").into());
        }
        let r = self.parse(&out.stdout)?;
        // Version déjà essayée et abandonnée (retour arrière) : on ne la repropose pas.
        let refused = std::env::current_exe().ok().and_then(|e| std::fs::read_to_string(side(&e, "refusee")).ok());
        Ok(r.filter(|r| refused.as_deref().map(str::trim) != Some(r.tag.as_str())))
    }

    /// Lit la réponse JSON de l'API (séparé pour les tests).
    pub fn parse(&self, json: &[u8]) -> Result<Option<Release>, String> {
        let v: serde_json::Value = serde_json::from_slice(json).map_err(|_| "réponse GitHub illisible".to_string())?;
        let Some(tag) = v.get("tag_name").and_then(|t| t.as_str()) else {
            return Err(v.get("message").and_then(|m| m.as_str()).unwrap_or(crate::tr!("aucune release")).to_string());
        };
        if !is_newer(tag, self.current) {
            return Ok(None);
        }
        let assets = v.get("assets").and_then(|a| a.as_array()).cloned().unwrap_or_default();
        let name = |a: &serde_json::Value| a.get("name").and_then(|n| n.as_str()).map(str::to_lowercase);
        let suffix = self.asset_suffix.to_lowercase();
        let asset = assets
            .iter()
            .find(|a| name(a).is_some_and(|n| n.ends_with(&suffix)))
            .or_else(|| assets.iter().find(|a| name(a).is_some_and(|n| n.ends_with(".zip"))))
            .ok_or("aucun zip Windows dans la release")?;
        let url = asset.get("browser_download_url").and_then(|u| u.as_str()).ok_or("asset sans adresse")?.to_string();
        // Seulement depuis GitHub, en HTTPS.
        if !url.starts_with("https://github.com/") {
            return Err(crate::tr!("adresse de téléchargement refusée : {url}", url = url));
        }
        let sha256 = asset
            .get("digest")
            .and_then(|d| d.as_str())
            .and_then(|d| d.strip_prefix("sha256:"))
            .filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
            .ok_or("release sans empreinte SHA-256 : mise à jour refusée")?
            .to_ascii_lowercase();
        Ok(Some(Release {
            version: tag.trim_start_matches(['v', 'V']).to_string(),
            tag: tag.to_string(),
            url,
            page: v.get("html_url").and_then(|b| b.as_str()).unwrap_or("").to_string(),
            notes: v.get("body").and_then(|b| b.as_str()).unwrap_or("").to_string(),
            sha256,
        }))
    }

    /// Télécharge, remplace l'exe en cours et renvoie son chemin (à relancer avec `relaunch`,
    /// puis fermer l'app). `progress` reçoit 0..1. À appeler sur un thread.
    pub fn install(&self, r: &Release, progress: &dyn Fn(f32)) -> Result<PathBuf, String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        // Dossier nommé par le PID seulement : la version vient du réseau, elle n'entre pas dans un chemin.
        let tmp = std::env::temp_dir().join(format!("socle-maj-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
        let zip_path = tmp.join("release.zip");
        progress(0.05);
        let st = curl()
            .args(["-sL", "--fail", "--max-time", "600", "-H", "User-Agent: socle-updater", "-o"])
            .arg(&zip_path)
            .arg("--")
            .arg(&r.url)
            .status()
            .map_err(|e| e.to_string())?;
        if !st.success() {
            return Err(crate::tr!("téléchargement échoué").into());
        }
        progress(0.6);
        let got = sha256_file(&zip_path)?;
        if got != r.sha256 {
            let _ = std::fs::remove_dir_all(&tmp);
            return Err(crate::tr!("empreinte SHA-256 différente : téléchargement corrompu ou modifié, mise à jour annulée").into());
        }
        progress(0.7);
        let new_exe = extract_exe(&zip_path, &tmp, self.exe_name)?;
        progress(0.9);
        replace_exe(&exe, &new_exe)?;
        // La nouvelle version est à l'essai jusqu'à `confirm_started`.
        let _ = std::fs::write(side(&exe, "essai"), format!("{}\n0\n", r.tag));
        let _ = std::fs::remove_dir_all(&tmp);
        progress(1.0);
        Ok(exe)
    }
}

/// SHA-256 d'un fichier, en hexadécimal minuscule.
fn sha256_file(p: &Path) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    let mut f = std::fs::File::open(p).map_err(|e| e.to_string())?;
    let mut h = Sha256::new();
    std::io::copy(&mut f, &mut h).map_err(|e| e.to_string())?;
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

fn extract_exe(zip_path: &Path, dir: &Path, want: Option<&str>) -> Result<PathBuf, String> {
    let f = std::fs::File::open(zip_path).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| crate::tr!("zip invalide : {e}", e = e))?;
    for i in 0..z.len() {
        let mut e = z.by_index(i).map_err(|e| e.to_string())?;
        let Some(name) = e.enclosed_name() else { continue };
        let Some(file) = name.file_name().map(|s| s.to_string_lossy().into_owned()) else { continue };
        let ok = match want {
            Some(w) => file.eq_ignore_ascii_case(w),
            None => file.to_lowercase().ends_with(".exe"),
        };
        if ok {
            if e.size() > MAX_EXE {
                return Err(crate::tr!("exe du zip trop gros").into());
            }
            let out = dir.join(&file);
            let mut o = std::fs::File::create(&out).map_err(|e| e.to_string())?;
            // Taille réelle bornée aussi (la taille annoncée peut mentir).
            let n = std::io::copy(&mut (&mut e).take(MAX_EXE + 1), &mut o).map_err(|e| e.to_string())?;
            drop(o);
            if n > MAX_EXE {
                return Err(crate::tr!("exe du zip trop gros").into());
            }
            let mut head = [0u8; 2];
            let ok_mz = std::fs::File::open(&out).and_then(|mut f| f.read_exact(&mut head)).is_ok() && &head == b"MZ";
            if !ok_mz {
                return Err(crate::tr!("le fichier du zip n'est pas un exe Windows").into());
            }
            return Ok(out);
        }
    }
    Err(crate::tr!("{f} absent du zip", f = want.unwrap_or("exe")))
}

/// Renomme l'exe en cours en `.old`, copie le nouveau à sa place ; remet l'ancien en cas d'échec.
fn replace_exe(exe: &Path, new_exe: &Path) -> Result<(), String> {
    let old = old_path(exe);
    let _ = std::fs::remove_file(&old);
    std::fs::rename(exe, &old).map_err(|e| crate::tr!("impossible de renommer l'exe : {e}", e = e))?;
    if let Err(e) = std::fs::copy(new_exe, exe) {
        let _ = std::fs::rename(&old, exe);
        return Err(crate::tr!("impossible d'installer : {e}", e = e));
    }
    Ok(())
}

fn old_path(exe: &Path) -> PathBuf {
    let mut s = exe.as_os_str().to_owned();
    s.push(".old");
    PathBuf::from(s)
}

/// Au démarrage : supprime l'exe remplacé lors d'une mise à jour précédente (les deux
/// conventions : `app.exe.old` du lecteur et `app.old` de l'explorateur).
///
/// Pendant l'essai d'une nouvelle version (témoin `.essai`), le `.old` est gardé pour pouvoir
/// revenir en arrière.
pub fn cleanup_old() {
    if let Ok(exe) = std::env::current_exe() {
        cleanup_at(&exe);
    }
}

fn cleanup_at(exe: &Path) {
    if side(exe, "essai").exists() {
        return;
    }
    let _ = std::fs::remove_file(old_path(exe));
    let _ = std::fs::remove_file(exe.with_extension("old"));
    let _ = std::fs::remove_file(side(exe, "echec"));
}

/// `<exe>.<suffixe>` (témoin d'essai, version refusée, exe en échec).
fn side(exe: &Path, suffix: &str) -> PathBuf {
    let mut s = exe.as_os_str().to_owned();
    s.push(".");
    s.push(suffix);
    PathBuf::from(s)
}

/// Résultat de [`startup`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Startup {
    /// Pas de mise à jour en cours d'essai.
    Normal,
    /// Nouvelle version à l'essai : appeler `confirm_started` après la première image.
    Trial,
    /// La nouvelle version a échoué trop souvent : l'ancienne est remise et relancée. Quitter.
    RolledBack,
}

/// Tout au début de `main`, avant `instance::start`. Voir la doc du module.
pub fn startup() -> Startup {
    match std::env::current_exe() {
        Ok(exe) => startup_at(&exe, &spawn_rollback),
        Err(_) => Startup::Normal,
    }
}

fn spawn_rollback(exe: &Path) -> Result<(), String> {
    Command::new(exe).arg(ROLLBACK_FLAG).spawn().map(|_| ()).map_err(|e| e.to_string())
}

fn startup_at(exe: &Path, spawn: &dyn Fn(&Path) -> Result<(), String>) -> Startup {
    let trial = side(exe, "essai");
    let Ok(text) = std::fs::read_to_string(&trial) else { return Startup::Normal };
    let mut lines = text.lines();
    let tag = lines.next().unwrap_or("").to_string();
    let tries = lines.next().and_then(|n| n.trim().parse::<u32>().ok()).unwrap_or(0) + 1;
    if tries > MAX_TRIES && rollback_at(exe, spawn).is_ok() {
        return Startup::RolledBack;
    }
    let _ = std::fs::write(&trial, format!("{tag}\n{tries}\n"));
    Startup::Trial
}

/// Après la première image affichée par la nouvelle version : l'essai est réussi, l'ancien exe
/// est supprimé. Sans effet hors essai.
pub fn confirm_started() {
    if let Ok(exe) = std::env::current_exe() {
        confirm_at(&exe);
    }
}

fn confirm_at(exe: &Path) {
    if std::fs::remove_file(side(exe, "essai")).is_ok() {
        cleanup_at(exe);
    }
}

/// Remet l'ancienne version : exe actuel → `.echec`, `.old` → exe, version refusée, relance.
fn rollback_at(exe: &Path, spawn: &dyn Fn(&Path) -> Result<(), String>) -> Result<(), String> {
    let old = [old_path(exe), exe.with_extension("old")].into_iter().find(|p| p.exists()).ok_or("ancienne version introuvable")?;
    let trial = side(exe, "essai");
    let tag = std::fs::read_to_string(&trial).ok().and_then(|t| t.lines().next().map(String::from)).unwrap_or_default();
    let failed = side(exe, "echec");
    let _ = std::fs::remove_file(&failed);
    // l'exe en cours d'exécution peut être renommé, pas écrasé
    std::fs::rename(exe, &failed).map_err(|e| crate::tr!("retour arrière impossible : {e}", e = e))?;
    if let Err(e) = std::fs::rename(&old, exe) {
        let _ = std::fs::rename(&failed, exe);
        return Err(crate::tr!("retour arrière impossible : {e}", e = e));
    }
    if !tag.is_empty() {
        let _ = std::fs::write(side(exe, "refusee"), &tag);
    }
    let _ = std::fs::remove_file(&trial);
    spawn(exe)
}

/// À appeler après `crash::install` : pendant l'essai d'une nouvelle version, une panique
/// (hors panique rattrapée par le socle) remet l'ancienne version, la relance et quitte.
pub fn rollback_on_panic() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        previous(info);
        if crate::panic_is_caught() {
            return;
        }
        if let Ok(exe) = std::env::current_exe() {
            if side(&exe, "essai").exists() && rollback_at(&exe, &spawn_rollback).is_ok() {
                std::process::exit(1);
            }
        }
    }));
}

/// Relance le nouvel exe avec `--apres-maj` (il attend ~0,8 s que l'ancien se ferme).
pub fn relaunch(exe: &Path) -> Result<(), String> {
    Command::new(exe).arg(RELAUNCH_FLAG).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert!(is_newer("v0.3.0", "0.2.9"));
        assert!(is_newer("1.0", "0.9.9"));
        assert!(!is_newer("v0.2.0", "0.2.0"));
        assert!(!is_newer("nimporte", "0.1.0"));
        assert!(due(0));
    }

    #[test]
    fn lecture_release() {
        let u = Updater { repo: "Desarrh/explorateur", current: "0.2.0", asset_suffix: "windows-x64.zip", exe_name: None };
        let j = br#"{"tag_name":"v0.3.0","html_url":"https://x","body":"notes","assets":[
            {"name":"src.tar.gz","browser_download_url":"a"},
            {"name":"Explorateur-v0.3.0-windows-x64.zip","browser_download_url":"https://github.com/Desarrh/explorateur/releases/download/v0.3.0/E.zip","digest":"sha256:A9B5CA862645937F1EDBEAFB375DBCAF53FD7DD0976ACDB072B8A16446FE8F33"}]}"#;
        let r = u.parse(j).unwrap().unwrap();
        assert_eq!((r.version.as_str(), r.page.as_str()), ("0.3.0", "https://x"));
        assert_eq!(r.url, "https://github.com/Desarrh/explorateur/releases/download/v0.3.0/E.zip");
        assert_eq!(r.sha256, "a9b5ca862645937f1edbeafb375dbcaf53fd7dd0976acdb072b8a16446fe8f33");
        // adresse hors de GitHub : refusée
        let hors = br#"{"tag_name":"v0.3.0","assets":[{"name":"a-windows-x64.zip","browser_download_url":"http://exemple.test/a.zip","digest":"sha256:a9b5ca862645937f1edbeafb375dbcaf53fd7dd0976acdb072b8a16446fe8f33"}]}"#;
        assert!(u.parse(hors).is_err());
        // pas d'empreinte : refusée
        let sans = br#"{"tag_name":"v0.3.0","assets":[{"name":"a-windows-x64.zip","browser_download_url":"https://github.com/a/b/a.zip"}]}"#;
        assert!(u.parse(sans).unwrap_err().contains("SHA-256"));
        assert_eq!(u.parse(br#"{"tag_name":"v0.1.0","assets":[]}"#).unwrap(), None);
        assert!(u.parse(br#"{"message":"Not Found"}"#).is_err());
    }

    #[test]
    fn empreinte_et_extraction() {
        use std::io::Write;
        let dir = std::env::temp_dir().join(format!("socle-maj-zip-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // SHA-256 de « abc » (vecteur de test FIPS 180-2)
        let f = dir.join("abc.txt");
        std::fs::write(&f, "abc").unwrap();
        assert_eq!(sha256_file(&f).unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        // zip avec un « exe » qui n'en est pas un : refusé ; avec un en-tête MZ : accepté
        let make = |name: &str, body: &[u8]| {
            let p = dir.join(name);
            let mut z = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
            z.start_file("app.exe", zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(body).unwrap();
            z.finish().unwrap();
            p
        };
        let faux = make("faux.zip", b"#!/bin/sh");
        assert!(extract_exe(&faux, &dir, Some("app.exe")).unwrap_err().contains("exe"));
        let vrai = make("vrai.zip", b"MZ\x90\0reste");
        assert!(extract_exe(&vrai, &dir, Some("app.exe")).is_ok());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Essai d'une nouvelle version : 2 démarrages sans confirmation tolérés, puis retour à
    /// l'ancienne, relancée, et version refusée. Avec confirmation : l'ancien exe disparaît.
    #[test]
    fn essai_puis_retour_arriere() {
        let dir = std::env::temp_dir().join(format!("socle-essai-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("app.exe");
        let new = dir.join("new.exe");
        let lances = std::cell::RefCell::new(Vec::new());
        let spawn = |p: &Path| {
            lances.borrow_mut().push(p.to_path_buf());
            Ok(())
        };
        // installation : ancien → .old, nouveau en place, témoin d'essai
        std::fs::write(&exe, "ancien").unwrap();
        std::fs::write(&new, "nouveau").unwrap();
        replace_exe(&exe, &new).unwrap();
        std::fs::write(side(&exe, "essai"), "v0.2.0\n0\n").unwrap();
        assert_eq!(startup_at(&exe, &spawn), Startup::Trial);
        cleanup_at(&exe);
        assert!(old_path(&exe).exists(), "le .old est gardé pendant l'essai");
        assert_eq!(startup_at(&exe, &spawn), Startup::Trial);
        assert_eq!(startup_at(&exe, &spawn), Startup::RolledBack, "3e démarrage sans confirmation");
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "ancien");
        assert_eq!(std::fs::read_to_string(side(&exe, "refusee")).unwrap(), "v0.2.0");
        assert!(!side(&exe, "essai").exists());
        assert_eq!(*lances.borrow(), vec![exe.clone()], "ancienne version relancée");
        // la version d'après : confirmée au 1er démarrage
        std::fs::write(&new, "suivant").unwrap();
        replace_exe(&exe, &new).unwrap();
        std::fs::write(side(&exe, "essai"), "v0.3.0\n0\n").unwrap();
        assert_eq!(startup_at(&exe, &spawn), Startup::Trial);
        confirm_at(&exe);
        assert!(!old_path(&exe).exists() && !side(&exe, "essai").exists());
        assert_eq!(startup_at(&exe, &spawn), Startup::Normal);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn remplacement_et_retour_arriere() {
        let dir = std::env::temp_dir().join(format!("socle-maj-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("app.exe");
        let new = dir.join("new.exe");
        std::fs::write(&exe, "ancien").unwrap();
        std::fs::write(&new, "nouveau").unwrap();
        replace_exe(&exe, &new).unwrap();
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "nouveau");
        assert_eq!(std::fs::read_to_string(old_path(&exe)).unwrap(), "ancien");
        // nouvel exe introuvable : l'ancien est remis
        std::fs::remove_file(old_path(&exe)).unwrap();
        assert!(replace_exe(&exe, &dir.join("absent.exe")).is_err());
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "nouveau");
        let _ = std::fs::remove_dir_all(dir);
    }
}
