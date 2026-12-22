//! Dossiers communs (DIRECTION.md §4) :
//! - réglages, `crash.log` : `%APPDATA%\<App>\` ;
//! - caches et données lourdes : `%LOCALAPPDATA%\<App>\`.
//!
//! Lus depuis les variables d'environnement (aucune dépendance) ; repli sur le dossier courant.

use std::path::PathBuf;

fn env_dir(var: &str) -> PathBuf {
    std::env::var_os(var).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
}

/// Vrai pendant un essai : `cargo test` d'une appli ou du socle, `SOCLE_TEST=1` ou
/// `--test-hors-ecran`. Ce qui est commun à toutes les applis (thème partagé, sauvegardes, images du
/// bureau) et les journaux de plantage vont alors dans [`dossier_d_essai`], jamais chez l'utilisateur.
pub fn en_essai() -> bool {
    static E: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *E.get_or_init(|| {
        // les exe de `cargo test` sont dans `target\…\deps`
        let cargo = std::env::current_exe().is_ok_and(|e| e.parent().and_then(|d| d.file_name()).is_some_and(|d| d == "deps"));
        cfg!(test) || cargo || std::env::var_os("SOCLE_TEST").is_some() || std::env::args().any(|a| a == "--test-hors-ecran")
    })
}

/// `%TEMP%\socle-essai-<pid>`.
pub fn dossier_d_essai() -> PathBuf {
    std::env::temp_dir().join(format!("socle-essai-{}", std::process::id()))
}

/// `%APPDATA%\<app>` (réglages, crash.log). Non créé.
pub fn config_dir(app: &str) -> PathBuf {
    env_dir("APPDATA").join(app)
}

/// `%LOCALAPPDATA%\<app>` (caches, index, miniatures). Non créé.
pub fn cache_dir(app: &str) -> PathBuf {
    env_dir("LOCALAPPDATA").join(app)
}

/// Date et heure locales pour un nom de fichier : `2026-12-15 19h04m12`.
#[cfg(feature = "habillage")]
pub fn horodatage() -> String {
    let mut t: windows_sys::Win32::Foundation::SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
    format!("{:04}-{:02}-{:02} {:02}h{:02}m{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

/// Résultat de [`migrer`].
#[derive(Debug, PartialEq, Eq)]
pub enum Migration {
    /// Rien à déplacer (pas d'ancien dossier, ou déjà migré).
    Rien,
    /// Données copiées, vérifiées ; l'ancien dossier s'appelle maintenant `<ancien>.migre`.
    Faite,
    /// Échec (fichier verrouillé, disque plein…) : rien n'a été retiré, l'appli garde l'ancien nom
    /// pour cette session et on réessaie au démarrage suivant.
    Echec(String),
}

/// Renommage d'une appli : déplace `%APPDATA%\<ancien>` et `%LOCALAPPDATA%\<ancien>` vers
/// `<nouveau>`. Rien n'est jamais supprimé : copie de chaque fichier (un fichier déjà présent
/// dans le nouveau dossier est gardé s'il est plus récent), relecture octet par octet, puis
/// l'ancien dossier est renommé `<ancien>.migre`. Les deux racines sont copiées avant le moindre
/// renommage : en cas d'échec, l'ancien nom reste entier et utilisable.
pub fn migrer(ancien: &str, nouveau: &str) -> Migration {
    migrer_dans(&[env_dir("APPDATA"), env_dir("LOCALAPPDATA")], ancien, nouveau)
}

/// [`migrer`] sur des racines données (tests).
pub fn migrer_dans(racines: &[PathBuf], ancien: &str, nouveau: &str) -> Migration {
    let paires: Vec<(PathBuf, PathBuf)> = racines.iter().map(|r| (r.join(ancien), r.join(nouveau))).filter(|(a, _)| a.is_dir()).collect();
    if paires.is_empty() || ancien == nouveau {
        return Migration::Rien;
    }
    for (a, n) in &paires {
        if let Err(e) = copier_verifier(a, n) {
            return Migration::Echec(format!("{} : {e}", a.display()));
        }
    }
    for (a, _) in &paires {
        let mut m = a.as_os_str().to_owned();
        m.push(".migre");
        let mut dest = PathBuf::from(m);
        // un `.migre` d'un essai précédent : on n'écrase rien
        let mut k = 2;
        while dest.exists() {
            let mut m = a.as_os_str().to_owned();
            m.push(format!(".migre{k}"));
            dest = PathBuf::from(m);
            k += 1;
        }
        if let Err(e) = std::fs::rename(a, &dest) {
            // copie complète et vérifiée : le nouveau dossier sert ; l'ancien reste en place
            return Migration::Echec(format!("{} : {e}", a.display()));
        }
    }
    Migration::Faite
}

fn copier_verifier(a: &std::path::Path, n: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(n)?;
    for e in std::fs::read_dir(a)? {
        let e = e?;
        let (src, dst) = (e.path(), n.join(e.file_name()));
        let t = e.file_type()?;
        if t.is_dir() {
            copier_verifier(&src, &dst)?;
        } else if t.is_file() {
            let ms = e.metadata()?;
            // déjà là et plus récent dans le nouveau dossier : on le garde
            if let Ok(md) = std::fs::metadata(&dst) {
                if md.modified().ok() >= ms.modified().ok() {
                    continue;
                }
            }
            let tmp = dst.with_file_name(format!("{}.migration.tmp", e.file_name().to_string_lossy()));
            std::fs::copy(&src, &tmp)?;
            if !memes_octets(&src, &tmp)? {
                let _ = std::fs::remove_file(&tmp);
                return Err(std::io::Error::other(format!("copie différente : {}", src.display())));
            }
            std::fs::rename(&tmp, &dst)?;
        }
    }
    Ok(())
}

fn memes_octets(a: &std::path::Path, b: &std::path::Path) -> std::io::Result<bool> {
    use std::io::Read;
    let (mut fa, mut fb) = (std::fs::File::open(a)?, std::fs::File::open(b)?);
    if fa.metadata()?.len() != fb.metadata()?.len() {
        return Ok(false);
    }
    let (mut ba, mut bb) = (vec![0u8; 1 << 16], vec![0u8; 1 << 16]);
    loop {
        let na = fa.read(&mut ba)?;
        if na == 0 {
            return Ok(true);
        }
        fb.read_exact(&mut bb[..na])?;
        if ba[..na] != bb[..na] {
            return Ok(false);
        }
    }
}

/// Fichiers qui existent mais n'ont pas pu être lus ([`crate::settings`]) : rien ne les remplace.
static NON_LUS: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

#[cfg(feature = "settings")]
pub(crate) fn proteger(path: &std::path::Path, oui: bool) {
    let mut v = NON_LUS.lock().unwrap_or_else(|e| e.into_inner());
    v.retain(|p| p != path);
    if oui {
        v.push(path.to_path_buf());
    }
}

/// Écriture atomique : `<fichier>.<pid>.<n>.tmp` puis renommage (un fichier n'est jamais à moitié écrit,
/// même si l'app plante pendant l'écriture). Crée le dossier parent au besoin.
///
/// Refusée si le fichier existe et que [`crate::settings`] n'a pas pu le lire : on écraserait des
/// données jamais vues.
pub fn write_atomic(path: &std::path::Path, bytes: &[u8]) -> Result<(), String> {
    if NON_LUS.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|p| p == path) && path.exists() {
        return Err(crate::tr!("{f} n'a pas pu être lu : rien n'est écrit par-dessus", f = path.display()));
    }
    ecrire(path, bytes, true)
}

/// [`write_atomic`] sans attendre que le disque ait tout reçu : 5 à 10 fois plus rapide, mais le
/// contenu peut manquer après une coupure de courant. Pour ce qui se refait tout seul (état
/// partagé, cache, miniature), jamais pour les données de l'utilisateur.
pub fn write_jetable(path: &std::path::Path, bytes: &[u8]) -> Result<(), String> {
    ecrire(path, bytes, false)
}

fn ecrire(path: &std::path::Path, bytes: &[u8], sur_le_disque: bool) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| crate::tr!("dossier {d} : {e}", d = dir.display(), e = e))?;
    }
    // `.tmp` unique (PID + compteur) : deux écritures simultanées (deux threads, deux
    // instances) ne se marchent jamais dessus.
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(format!(".{}.{n}.tmp", std::process::id()));
    let tmp = PathBuf::from(tmp);
    {
        use std::io::Write;
        let ecrire = |e: std::io::Error| crate::tr!("écriture de {f} : {e}", f = tmp.display(), e = e);
        let mut f = std::fs::File::create(&tmp).map_err(ecrire)?;
        f.write_all(bytes).map_err(ecrire)?;
        // données sur le disque avant le renommage : tient aussi face à une coupure de courant
        if sur_le_disque {
            f.sync_all().map_err(ecrire)?;
        }
    }
    // refus passager : autre remplacement au même instant, ou antivirus qui lit le fichier
    let fin = std::time::Instant::now() + std::time::Duration::from_millis(500);
    let res = loop {
        match std::fs::rename(&tmp, path) {
            Err(e) if matches!(e.raw_os_error(), Some(5 | 32)) && std::time::Instant::now() < fin => std::thread::sleep(std::time::Duration::from_millis(10)),
            r => break r,
        }
    };
    res.map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        crate::tr!("remplacement de {f} : {e}", f = path.display(), e = e)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migration_profil_factice() {
        let base = std::env::temp_dir().join(format!("socle-migration-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (roaming, local) = (base.join("Roaming"), base.join("Local"));
        for r in [&roaming, &local] {
            std::fs::create_dir_all(r.join("Vieux").join("sous")).unwrap();
        }
        std::fs::write(roaming.join("Vieux").join("settings.json"), b"{\"langue\":\"fr\"}").unwrap();
        let gros: Vec<u8> = (0..300_000u32).map(|i| (i * 7) as u8).collect();
        std::fs::write(local.join("Vieux").join("sous").join("journal.bin"), &gros).unwrap();
        // un cache déjà créé sous le nouveau nom ne bloque pas la migration
        std::fs::create_dir_all(local.join("Neuf").join("fonds")).unwrap();
        std::fs::write(local.join("Neuf").join("fonds").join("a.qoi"), b"x").unwrap();
        let racines = [roaming.clone(), local.clone()];
        assert_eq!(migrer_dans(&racines, "Vieux", "Neuf"), Migration::Faite);
        assert_eq!(std::fs::read(roaming.join("Neuf").join("settings.json")).unwrap(), b"{\"langue\":\"fr\"}");
        assert_eq!(std::fs::read(local.join("Neuf").join("sous").join("journal.bin")).unwrap(), gros);
        assert!(local.join("Neuf").join("fonds").join("a.qoi").exists());
        // rien supprimé : l'ancien est renommé
        assert!(!roaming.join("Vieux").exists() && roaming.join("Vieux.migre").join("settings.json").exists());
        assert!(local.join("Vieux.migre").join("sous").join("journal.bin").exists());
        // deuxième démarrage : rien à faire
        assert_eq!(migrer_dans(&racines, "Vieux", "Neuf"), Migration::Rien);
        // fichier verrouillé (ouvert sans partage) : échec, l'ancien reste entier
        std::fs::create_dir_all(roaming.join("Autre")).unwrap();
        std::fs::write(roaming.join("Autre").join("base.db"), b"donnees").unwrap();
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            let verrou = std::fs::OpenOptions::new().read(true).share_mode(0).open(roaming.join("Autre").join("base.db")).unwrap();
            assert!(matches!(migrer_dans(&racines, "Autre", "Nouveau"), Migration::Echec(_)));
            drop(verrou);
            assert!(roaming.join("Autre").join("base.db").exists());
            assert_eq!(migrer_dans(&racines, "Autre", "Nouveau"), Migration::Faite);
            assert_eq!(std::fs::read(roaming.join("Nouveau").join("base.db")).unwrap(), b"donnees");
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Control S4 : même résultat que `write_atomic`, sans attendre le disque.
    #[test]
    fn ecriture_jetable() {
        let d = std::env::temp_dir().join(format!("socle-jetable-{}", std::process::id()));
        let p = d.join("sous").join("etat.json");
        for i in 0..20 {
            write_jetable(&p, format!("{i}").as_bytes()).unwrap();
        }
        assert_eq!(std::fs::read(&p).unwrap(), b"19");
        assert_eq!(std::fs::read_dir(p.parent().unwrap()).unwrap().count(), 1, "aucun .tmp laissé");
        // le gain, à titre indicatif : le verdict dépend du disque
        let mesure = |f: &dyn Fn(&std::path::Path, &[u8]) -> Result<(), String>| {
            let t = std::time::Instant::now();
            (0..30).for_each(|_| f(&p, b"{}").unwrap());
            t.elapsed() / 30
        };
        println!("write_atomic {:?}, write_jetable {:?}", mesure(&write_atomic), mesure(&write_jetable));
        let _ = std::fs::remove_dir_all(d);
    }
}
