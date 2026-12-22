//! Mise à jour depuis GitHub Releases (fusion de `explorateur/src/updater.rs` et
//! `lecteur-universel/src/update.rs`, même mécanisme) :
//! - au plus une fois par 24 h (`due`), en arrière-plan : `curl.exe` (fourni avec Windows 10/11)
//!   lit la redirection de `releases/latest`, puis `SHA256SUMS` (v0.7.4 ; l'API, limitée à 60
//!   requêtes par heure, n'est qu'un secours) ; aucune pile réseau dans l'exe ;
//! - si cette version est plus récente que la version compilée → bandeau « Installer » ;
//! - installation : droit d'écrire vérifié **avant** de télécharger, zip dans %TEMP%, empreinte,
//!   exe extrait puis copié à côté de l'exe en cours, qui est renommé `.old` (Windows l'autorise) ;
//!   le nouveau prend sa place et est relancé avec `--apres-maj`. Si un `.old` tourne encore
//!   (deuxième processus resté ouvert), l'ancien devient `.old1`, `.old2`… Ils sont supprimés à un
//!   démarrage suivant (`cleanup_old`).
//!
//! [`Installation`] fait tout cela sur un thread et garde l'état à montrer (progression, puis
//! erreur avec sa raison) ; `ui::maj::bandeau` l'affiche.
//!
//! **Relance vérifiée** (v0.6.1) : l'ancien exe attend que le nouveau dise « je tourne » (dans
//! [`rollback_on_panic`], tout au début de `main`) avant de se fermer. Bloqué par Windows ou par un
//! antivirus, ou arrêté aussitôt : l'ancienne version est remise en place et l'erreur le dit.
//! L'ancien ne peut pas rester ouvert plus longtemps (5 s par exemple) : il tient l'instance
//! unique, les raccourcis globaux et l'icône de notification dont le nouveau a besoin, et le
//! nouveau n'attend l'instance unique que 30 s. La suite est couverte par l'essai ci-dessous.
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
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const RELAUNCH_FLAG: &str = "--apres-maj";
/// Drapeau de l'ancienne version relancée après un retour arrière.
pub const ROLLBACK_FLAG: &str = "--retour-maj";
/// Démarrages sans confirmation tolérés avant le retour arrière.
pub const MAX_TRIES: u32 = 2;

/// Pourquoi une mise à jour n'a pas abouti. `Display` donne la phrase à montrer, qui dit aussi
/// quoi faire.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Erreur {
    /// GitHub injoignable.
    Connexion,
    /// Connexion établie, mais le fichier n'est pas arrivé entier.
    Telechargement(String),
    /// Fichier reçu différent de celui publié.
    Empreinte,
    /// Zip ou exe inutilisable.
    Fichier(String),
    /// On ne peut pas écrire dans le dossier de l'appli (constaté avant de télécharger).
    DossierProtege(PathBuf),
    /// Échec pendant le remplacement ; l'ancienne version est toujours en place.
    Remplacement(String),
    /// Windows ou un antivirus refuse le nouvel exe ; l'ancienne version est toujours en place.
    Bloque(String),
    /// La nouvelle version **est installée** mais n'a pas démarré, et l'ancienne n'a pas pu être
    /// remise.
    Relance(String),
}

impl std::fmt::Display for Erreur {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            Erreur::Connexion => crate::tr!("Pas de connexion à GitHub. Vérifiez votre connexion internet, puis réessayez.").to_string(),
            Erreur::Telechargement(e) => crate::tr!("Le téléchargement s'est interrompu ({e}). Rien n'a été modifié.", e = e),
            Erreur::Empreinte => crate::tr!("Le fichier reçu n'est pas celui qui a été publié (empreinte SHA-256 différente). Rien n'a été modifié.").to_string(),
            Erreur::Fichier(e) => crate::tr!("Le fichier reçu est inutilisable ({e}). Rien n'a été modifié.", e = e),
            Erreur::DossierProtege(d) => crate::tr!("Dossier protégé : Windows refuse d'écrire dans {d}. Déplacez l'appli dans un autre dossier, ou téléchargez-la à la main.", d = d.display()),
            Erreur::Remplacement(e) => crate::tr!("L'appli n'a pas pu être remplacée ({e}). La version actuelle est toujours en place.", e = e),
            Erreur::Bloque(e) => crate::tr!("Windows ou votre antivirus a bloqué la nouvelle version ({e}). La version actuelle est toujours en place.", e = e),
            Erreur::Relance(e) => crate::tr!("La nouvelle version est installée, mais n'a pas démarré ({e}). Fermez l'appli, puis rouvrez-la.", e = e),
        };
        f.write_str(&s)
    }
}

impl std::error::Error for Erreur {}

/// Étape en cours d'une installation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Etape {
    Telechargement,
    Verification,
    Installation,
    Relance,
}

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
    /// Vide quand l'API n'a pas servi.
    pub notes: String,
    /// Empreinte SHA-256 du zip (`SHA256SUMS`, ou champ `digest` de l'API), en hexadécimal.
    pub sha256: String,
}

/// Taille maximale de l'exe extrait du zip.
const MAX_EXE: u64 = 500 * 1024 * 1024;

/// `curl.exe` de Windows par son chemin complet (jamais un `curl.exe` posé dans le dossier
/// courant ou le PATH), HTTPS obligatoire, redirections comprises.
fn curl() -> Command {
    let root = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let mut c = programme(&root.join("System32").join("curl.exe"));
    // (http : serveur simulé des tests, sur cette machine)
    let protocoles = if cfg!(test) { "=http,https" } else { "=https" };
    c.args(["--proto", protocoles, "--proto-redir", protocoles]);
    c
}

/// Commande qui n'ouvre jamais de console.
fn programme(exe: &Path) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(exe);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, crate::SANS_CONSOLE);
    c
}

const WEB: &str = "https://github.com";
const API: &str = "https://api.github.com";

/// Recherche impossible : la phrase à montrer, et la page à ouvrir pour s'en passer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Echec {
    pub texte: String,
    pub page: Option<String>,
}

impl Echec {
    pub(crate) fn de(texte: &str) -> Echec {
        Echec { texte: texte.to_string(), page: None }
    }
}

/// Réponse de GitHub, en-têtes des redirections compris.
struct Reponse {
    statut: u16,
    entetes: Vec<(String, String)>,
    corps: Vec<u8>,
}

impl Reponse {
    /// Sortie de `curl -i -L` : un bloc d'en-têtes par réponse, puis le corps de la dernière.
    fn lire(mut b: &[u8]) -> Reponse {
        let mut r = Reponse { statut: 0, entetes: Vec::new(), corps: Vec::new() };
        while b.starts_with(b"HTTP/")
            && let Some(fin) = b.windows(4).position(|f| f == b"\r\n\r\n")
        {
            let bloc = String::from_utf8_lossy(&b[..fin]).into_owned();
            let mut lignes = bloc.lines();
            r.statut = lignes.next().and_then(|l| l.split_whitespace().nth(1)).and_then(|s| s.parse().ok()).unwrap_or(0);
            r.entetes.extend(lignes.filter_map(|l| l.split_once(':')).map(|(n, v)| (n.trim().to_ascii_lowercase(), v.trim().to_string())));
            b = &b[fin + 4..];
        }
        r.corps = b.to_vec();
        r
    }

    fn entetes(&self, nom: &str) -> impl DoubleEndedIterator<Item = &str> {
        self.entetes.iter().filter(move |(n, _)| n == nom).map(|(_, v)| v.as_str())
    }

    /// Limite de requêtes atteinte : minutes à attendre (une heure au plus, c'est la période de
    /// GitHub, et si la réponse ne le dit pas).
    fn limite(&self) -> Option<u64> {
        let nombre = |n: &str| self.entetes(n).next_back().and_then(|v| v.parse::<u64>().ok());
        let attente = nombre("retry-after");
        if self.statut != 429 && !(self.statut == 403 && (attente.is_some() || nombre("x-ratelimit-remaining") == Some(0))) {
            return None;
        }
        let maintenant = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let secondes = attente.or_else(|| nombre("x-ratelimit-reset").map(|t| t.saturating_sub(maintenant))).unwrap_or(3600);
        Some(secondes.div_ceil(60).clamp(1, 60))
    }

    /// Pourquoi cette réponse ne convient pas (`None` si elle convient).
    fn refus(&self, page: &str) -> Option<Echec> {
        if let Some(n) = self.limite() {
            return Some(Echec { texte: crate::tr!("GitHub limite les recherches, réessayez dans {n} min", n = n), page: Some(page.to_string()) });
        }
        match self.statut {
            200..=299 => None,
            404 => Some(Echec::de(crate::tr!("aucune release"))),
            _ => Some(Echec::de(crate::tr!("GitHub a répondu par une erreur"))),
        }
    }
}

/// Une requête. `Err` : GitHub injoignable ; une réponse d'erreur est une réponse.
fn demander(url: &str, sans_corps: bool) -> Result<Reponse, Echec> {
    let mut c = curl();
    c.args(["-sL", "--max-time", "15", "--max-filesize", "5000000", "-H", "User-Agent: socle-updater", if sans_corps { "-I" } else { "-i" }, "--", url]);
    let out = c.output().map_err(|e| Echec { texte: crate::tr!("curl introuvable : {e}", e = e), page: None })?;
    let r = Reponse::lire(&out.stdout);
    // une page qui n'arrive pas après la redirection ne gêne pas : l'adresse a suffi
    if out.status.success() || (sans_corps && r.statut != 0) { Ok(r) } else { Err(Echec::de(crate::tr!("pas de connexion"))) }
}

/// Un tag ou un nom de fichier qui entre dans une adresse : caractères simples seulement.
fn nom_simple(n: &str) -> bool {
    !n.is_empty() && n.len() < 120 && !n.starts_with('.') && n.bytes().all(|b| b.is_ascii_alphanumeric() || b".-_+".contains(&b))
}

fn est_sha256(h: &str) -> bool {
    h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit())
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

/// Arguments de la ligne de commande, sans ceux que le socle ajoute en relançant l'appli : une
/// appli qui lit des commandes ou des fichiers dans ses arguments ne doit pas y voir `--apres-maj`.
pub fn arguments() -> Vec<String> {
    sans_drapeaux(std::env::args().skip(1))
}

fn sans_drapeaux(a: impl Iterator<Item = String>) -> Vec<String> {
    a.filter(|a| ![RELAUNCH_FLAG, ROLLBACK_FLAG, "--after-update"].contains(&a.as_str())).collect()
}

impl Updater {
    /// Nom affiché de l'appli : celui de son exe, sinon de son dépôt.
    pub fn nom(&self) -> String {
        match self.exe_name {
            Some(e) => e.trim_end_matches(".exe").to_string(),
            None => {
                let n = self.repo.rsplit('/').next().unwrap_or_default();
                n.chars().next().map(|c| c.to_uppercase().chain(n.chars().skip(1)).collect()).unwrap_or_default()
            }
        }
    }

    /// Cherche une version plus récente (bloquant, ~0,5–1 s : à appeler sur un thread).
    /// `Ok(None)` = à jour.
    pub fn check(&self) -> Result<Option<Release>, String> {
        self.chercher().map_err(|e| e.texte)
    }

    pub(crate) fn chercher(&self) -> Result<Option<Release>, Echec> {
        let exe = std::env::current_exe().ok();
        // Version déjà essayée et abandonnée (retour arrière) : on ne la repropose pas.
        let refusee = exe.and_then(|e| std::fs::read_to_string(side(&e, "refusee")).ok());
        self.chercher_sur(WEB, API, refusee.as_deref().map(str::trim))
    }

    /// Sans l'API, limitée à 60 requêtes par heure et par adresse IP : la version se lit dans la
    /// redirection de `releases/latest`, l'empreinte dans le `SHA256SUMS` de cette version. L'API
    /// ne sert que si ce fichier manque, ou ne dit rien du zip.
    fn chercher_sur(&self, web: &str, api: &str, refusee: Option<&str>) -> Result<Option<Release>, Echec> {
        let derniere = format!("{web}/{}/releases/latest", self.repo);
        let r = demander(&derniere, true)?;
        // dernière redirection : un dépôt renommé en ajoute une avant
        let trouvee = r.entetes("location").rev().find_map(|l| l.split_once("/releases/tag/").filter(|(d, t)| d.starts_with(&format!("{web}/")) && nom_simple(t)));
        let Some((depot, tag)) = trouvee else {
            return Err(r.refus(&derniere).unwrap_or_else(|| Echec::de(crate::tr!("aucune release"))));
        };
        if !is_newer(tag, self.current) || refusee == Some(tag) {
            return Ok(None);
        }
        let page = format!("{depot}/releases/tag/{tag}");
        let fichiers = format!("{depot}/releases/download/{tag}");
        let sommes = demander(&format!("{fichiers}/SHA256SUMS"), false)?;
        if sommes.statut == 200
            && let Some((nom, sha256)) = self.empreinte(&String::from_utf8_lossy(&sommes.corps))
        {
            return Ok(Some(Release { version: tag.trim_start_matches(['v', 'V']).to_string(), tag: tag.to_string(), url: format!("{fichiers}/{nom}"), page, notes: String::new(), sha256 }));
        }
        if sommes.limite().is_some() {
            return Err(sommes.refus(&page).unwrap_or_default());
        }
        let r = demander(&format!("{api}/repos/{}/releases/tags/{tag}", self.repo), false)?;
        match r.refus(&page) {
            Some(e) => Err(e),
            None => self.parse(&r.corps).map_err(|texte| Echec { texte, page: None }),
        }
    }

    /// Zip de l'appli et son empreinte dans un `SHA256SUMS` (`<empreinte>  <fichier>`, ou
    /// `*<fichier>`).
    fn empreinte(&self, sommes: &str) -> Option<(String, String)> {
        let lignes = || {
            sommes.trim_start_matches('\u{feff}').lines().filter_map(|l| {
                let (h, nom) = l.trim().split_once(char::is_whitespace)?;
                let nom = nom.trim().trim_start_matches('*');
                (est_sha256(h) && nom_simple(nom)).then(|| (nom.to_string(), h.to_ascii_lowercase()))
            })
        };
        let fini_par = |s: &str| lignes().find(|(n, _)| n.to_lowercase().ends_with(&s.to_lowercase()));
        fini_par(self.asset_suffix).or_else(|| fini_par(".zip"))
    }

    /// Lit la réponse JSON de l'API (séparé pour les tests).
    pub fn parse(&self, json: &[u8]) -> Result<Option<Release>, String> {
        let v: serde_json::Value = serde_json::from_slice(json).map_err(|_| "réponse GitHub illisible".to_string())?;
        let Some(tag) = v.get("tag_name").and_then(|t| t.as_str()) else {
            // jamais le message de GitHub : en anglais, et il peut contenir l'adresse IP
            return Err(crate::tr!("aucune release").to_string());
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
            .filter(|h| est_sha256(h))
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
    /// puis fermer l'app). `progress` reçoit 0..1. À appeler sur un thread. [`Installation`] fait
    /// la même chose en gardant l'état à afficher, et vérifie la relance.
    pub fn install(&self, r: &Release, progress: &dyn Fn(f32)) -> Result<PathBuf, String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        installer(&exe, self.exe_name, r, &telecharger, &|_, p| progress(p)).map_err(|e| e.to_string())?;
        progress(1.0);
        Ok(exe)
    }
}

/// Récupère `url` dans un fichier en donnant la part reçue (0..1).
type Recuperer<'a> = &'a dyn Fn(&str, &Path, &dyn Fn(f32)) -> Result<(), Erreur>;

/// Toute l'installation sauf la relance. Rend le fichier où l'ancienne version est gardée.
fn installer(exe: &Path, exe_name: Option<&str>, r: &Release, recuperer: Recuperer, progres: &dyn Fn(Etape, f32)) -> Result<PathBuf, Erreur> {
    progres(Etape::Telechargement, 0.0);
    verifier_dossier(exe)?;
    // Copper remplace peut-être cet exe en ce moment ; tenu jusqu'à la fin
    let _verrou = crate::copper::verrou(exe).ok_or_else(|| Erreur::Remplacement(crate::tr!("Copper la met déjà à jour").into()))?;
    // Dossier nommé par le PID et un compteur seulement : la version vient du réseau, elle n'entre pas dans un chemin.
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let tmp = std::env::temp_dir().join(format!("socle-maj-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| Erreur::Telechargement(e.to_string()))?;
    let res = (|| {
        let zip_path = tmp.join("release.zip");
        recuperer(&r.url, &zip_path, &|p| progres(Etape::Telechargement, 0.8 * p.clamp(0.0, 1.0)))?;
        progres(Etape::Verification, 0.8);
        if sha256_file(&zip_path).map_err(Erreur::Fichier)? != r.sha256 {
            return Err(Erreur::Empreinte);
        }
        let new_exe = extract_exe(&zip_path, &tmp, exe_name).map_err(Erreur::Fichier)?;
        progres(Etape::Installation, 0.9);
        let ancien = replace_exe(exe, &new_exe)?;
        // La nouvelle version est à l'essai jusqu'à `confirm_started`.
        let _ = std::fs::write(side(exe, "essai"), temoin(&r.tag, 0, &ancien));
        Ok(ancien)
    })();
    let _ = std::fs::remove_dir_all(&tmp);
    res
}

/// Peut-on créer un fichier à côté de l'exe, et renommer l'exe ? Demandé à Windows sans rien
/// changer, pour ne pas télécharger en vain.
fn verifier_dossier(exe: &Path) -> Result<(), Erreur> {
    use std::os::windows::fs::OpenOptionsExt;
    const DELETE: u32 = 0x0001_0000; // droit de renommer
    let temoin = side(exe, "ecriture");
    let essai = std::fs::write(&temoin, b"x")
        .and_then(|_| std::fs::remove_file(&temoin))
        .and_then(|_| std::fs::OpenOptions::new().access_mode(DELETE).share_mode(7).open(exe).map(|_| ()));
    essai.map_err(|_| Erreur::DossierProtege(exe.parent().unwrap_or(exe).to_path_buf()))
}

/// Raison d'un échec de `curl`, d'après son code de sortie.
fn erreur_curl(code: Option<i32>) -> Erreur {
    let t = |s: &str| Erreur::Telechargement(s.to_string());
    match code {
        Some(5..=7) => Erreur::Connexion,
        Some(18 | 52 | 55 | 56) => t(crate::tr!("connexion coupée")),
        Some(22) => t(crate::tr!("GitHub a répondu par une erreur")),
        Some(23) => t(crate::tr!("écriture impossible, disque plein ?")),
        Some(28) => t(crate::tr!("connexion trop lente")),
        Some(35 | 58..=60 | 77) => t(crate::tr!("connexion sécurisée refusée, par un antivirus ou un proxy ?")),
        Some(c) => Erreur::Telechargement(format!("curl {c}")),
        None => t("curl"),
    }
}

/// Télécharge avec `curl`, en suivant la taille reçue. Abandonne après 30 s sans rien recevoir
/// plutôt qu'au bout d'une durée fixe : une connexion lente finit par aboutir.
fn telecharger(url: &str, vers: &Path, progres: &dyn Fn(f32)) -> Result<(), Erreur> {
    let entetes = vers.with_extension("entetes");
    let mut enfant = curl()
        .args(["-sL", "--fail", "--connect-timeout", "20", "--speed-limit", "200", "--speed-time", "30", "--max-time", "3600", "-H", "User-Agent: socle-updater", "-D"])
        .arg(&entetes)
        .arg("-o")
        .arg(vers)
        .arg("--")
        .arg(url)
        .spawn()
        .map_err(|e| Erreur::Telechargement(crate::tr!("curl introuvable : {e}", e = e)))?;
    let mut total = None;
    loop {
        match enfant.try_wait() {
            Ok(Some(st)) if st.success() => return Ok(()),
            Ok(Some(st)) => return Err(erreur_curl(st.code())),
            Ok(None) => {}
            Err(e) => return Err(Erreur::Telechargement(e.to_string())),
        }
        let recu = std::fs::metadata(vers).map_or(0, |m| m.len());
        if recu > 0 {
            // les en-têtes de la dernière réponse sont complets dès que le corps arrive
            total = total.or_else(|| std::fs::read_to_string(&entetes).ok().and_then(|t| longueur(&t)));
            if let Some(t) = total {
                progres(recu as f32 / t as f32);
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Dernier `Content-Length` (les redirections en ont un aussi).
fn longueur(entetes: &str) -> Option<u64> {
    entetes.lines().rev().filter_map(|l| l.split_once(':')).find(|(n, _)| n.eq_ignore_ascii_case("content-length")).and_then(|(_, v)| v.trim().parse().ok()).filter(|&n| n > 0)
}

// ---------------------------------------------------------------------------------------------
// Installation suivie : ce que l'appli affiche
// ---------------------------------------------------------------------------------------------

/// État d'une installation, à montrer tant qu'il n'est pas [`Etat::Repos`].
#[derive(Clone, Debug, PartialEq)]
pub enum Etat {
    Repos,
    /// `part` de 0 à 1, sur toute l'installation.
    EnCours { etape: Etape, part: f32 },
    /// Reste affiché jusqu'à ce que l'utilisateur réessaie ou ferme.
    Echec(Erreur),
    /// La nouvelle version tourne : fermer l'appli tout de suite.
    Terminee,
}

/// Installation d'une mise à jour, de bout en bout, sur un thread. À garder dans l'appli ; se
/// copie librement (toutes les copies montrent le même état).
#[derive(Clone)]
pub struct Installation(Arc<Mutex<Suivi>>);

struct Suivi {
    etat: Etat,
    /// De quoi réessayer.
    demande: Option<(Updater, Release, Prevenir)>,
}

type Prevenir = Arc<dyn Fn() + Send + Sync>;

impl Default for Installation {
    fn default() -> Self {
        Installation(Arc::new(Mutex::new(Suivi { etat: Etat::Repos, demande: None })))
    }
}

impl Installation {
    fn suivi(&self) -> std::sync::MutexGuard<'_, Suivi> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn etat(&self) -> Etat {
        self.suivi().etat.clone()
    }

    /// Version en cours d'installation (`v1.2.3`).
    pub fn version(&self) -> String {
        self.suivi().demande.as_ref().map(|(_, r, _)| r.tag.clone()).unwrap_or_default()
    }

    /// Page de la version sur GitHub, pour « Télécharger à la main ».
    pub fn page(&self) -> Option<String> {
        self.suivi().demande.as_ref().map(|(u, r, _)| if r.page.starts_with("https://github.com/") { r.page.clone() } else { format!("https://github.com/{}/releases/latest", u.repo) })
    }

    /// La nouvelle version tourne : enregistrer et fermer l'appli.
    pub fn terminee(&self) -> bool {
        self.suivi().etat == Etat::Terminee
    }

    /// Ferme le message d'erreur (sans effet pendant une installation).
    pub fn fermer(&self) {
        let mut s = self.suivi();
        if matches!(s.etat, Etat::Echec(_)) {
            s.etat = Etat::Repos;
        }
    }

    /// Démarre l'installation (sans effet si elle est déjà en cours). `prevenir` est appelé à
    /// chaque changement, depuis le thread : `ctx.request_repaint()`. En mode test
    /// (`SOCLE_TEST`, `--test-hors-ecran`), l'état passe à « en cours » et rien n'est téléchargé.
    pub fn lancer(&self, u: &Updater, r: &Release, prevenir: impl Fn() + Send + Sync + 'static) {
        self.suivi_lancer(u.clone(), r.clone(), Arc::new(prevenir));
    }

    /// Recommence après un échec.
    pub fn reessayer(&self) {
        let d = self.suivi().demande.clone();
        if let Some((u, r, p)) = d {
            self.suivi_lancer(u, r, p);
        }
    }

    fn suivi_lancer(&self, u: Updater, r: Release, prevenir: Prevenir) {
        if !self.commencer(&u, &r, &prevenir) || std::env::var_os("SOCLE_TEST").is_some() || std::env::args().any(|a| a == "--test-hors-ecran") {
            return;
        }
        let moi = self.clone();
        let p = prevenir.clone();
        let lance = std::thread::Builder::new().name("socle-maj".into()).spawn(move || {
            moi.derouler(prevenir, |progres| {
                let exe = std::env::current_exe().map_err(|e| Erreur::Remplacement(e.to_string()))?;
                let ancien = installer(&exe, u.exe_name, &r, &telecharger, progres)?;
                progres(Etape::Relance, 0.97);
                relancer_ou_remettre(&exe, &ancien, programme(&exe).arg(RELAUNCH_FLAG), DELAI_SIGNAL)
            })
        });
        if let Err(e) = lance {
            self.suivi().etat = Etat::Echec(Erreur::Remplacement(e.to_string()));
            p();
        }
    }

    /// Passe à « en cours » ; faux si c'était déjà le cas (ou si l'appli doit se fermer).
    fn commencer(&self, u: &Updater, r: &Release, prevenir: &Prevenir) -> bool {
        let mut s = self.suivi();
        if matches!(s.etat, Etat::EnCours { .. } | Etat::Terminee) {
            return false;
        }
        s.etat = Etat::EnCours { etape: Etape::Telechargement, part: 0.0 };
        s.demande = Some((u.clone(), r.clone(), prevenir.clone()));
        true
    }

    /// Exécute le travail en suivant ses étapes ; une panique devient une erreur affichée.
    fn derouler(&self, prevenir: Prevenir, travail: impl FnOnce(&dyn Fn(Etape, f32)) -> Result<(), Erreur>) {
        let progres = |etape: Etape, part: f32| {
            self.suivi().etat = Etat::EnCours { etape, part };
            prevenir();
        };
        let res = crate::catch(|| travail(&progres)).unwrap_or_else(|_| Err(Erreur::Remplacement(crate::tr!("erreur interne").into())));
        self.suivi().etat = match res {
            Ok(()) => Etat::Terminee,
            Err(e) => Etat::Echec(e),
        };
        prevenir();
    }

    /// Impose un état (captures et tests des applis).
    #[doc(hidden)]
    pub fn montrer(&self, u: &Updater, r: &Release, etat: Etat) {
        *self.suivi() = Suivi { etat, demande: Some((u.clone(), r.clone(), Arc::new(|| {}))) };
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

/// Windows, sa stratégie de sécurité ou l'antivirus a-t-il refusé ce fichier ? (virus signalé,
/// fichier supprimé, stratégie de restriction, contrôle d'application)
fn refuse_par_windows(e: &std::io::Error) -> bool {
    matches!(e.raw_os_error(), Some(225 | 226 | 1260 | 4551))
}

/// Met le nouvel exe à la place de celui en cours, renommé `.old` (ou `.old1`… si un `.old` tourne
/// encore) ; l'ancien est remis en cas d'échec. Rend le chemin de l'ancien.
fn replace_exe(exe: &Path, new_exe: &Path) -> Result<PathBuf, Erreur> {
    let erreur = |e: std::io::Error| if refuse_par_windows(&e) { Erreur::Bloque(e.to_string()) } else { Erreur::Remplacement(e.to_string()) };
    // Copié d'abord à côté : disque plein ou antivirus se voient ici, avant d'avoir rien touché,
    // et l'échange n'est plus fait que de deux renommages.
    let neuf = side(exe, "neuf");
    if let Err(e) = std::fs::copy(new_exe, &neuf) {
        let _ = std::fs::remove_file(&neuf);
        // extrait à l'instant et déjà disparu : mis en quarantaine
        return Err(if e.kind() == std::io::ErrorKind::NotFound { Erreur::Bloque(e.to_string()) } else { erreur(e) });
    }
    let ancien = libre(exe, "old");
    if let Err(e) = renommer(exe, &ancien) {
        let _ = std::fs::remove_file(&neuf);
        return Err(erreur(e));
    }
    if let Err(e) = renommer(&neuf, exe) {
        let _ = renommer(&ancien, exe);
        let _ = std::fs::remove_file(&neuf);
        return Err(erreur(e));
    }
    Ok(ancien)
}

/// Renomme, en réessayant 2 s : un antivirus garde souvent un exe ouvert juste après sa création.
fn renommer(de: &Path, vers: &Path) -> std::io::Result<()> {
    let fin = Instant::now() + Duration::from_secs(2);
    loop {
        match std::fs::rename(de, vers) {
            Err(e) if matches!(e.raw_os_error(), Some(5 | 32)) && Instant::now() < fin => std::thread::sleep(Duration::from_millis(100)),
            r => return r,
        }
    }
}

/// Premier nom libre parmi `<exe>.<suffixe>`, `<exe>.<suffixe>1`, … : un fichier laissé par une
/// fois d'avant est supprimé, sauf s'il tourne encore (Windows refuse).
fn libre(exe: &Path, suffixe: &str) -> PathBuf {
    let mut p = side(exe, suffixe);
    for n in 1..1000 {
        let _ = std::fs::remove_file(&p);
        // (`exists` dirait « absent » d'un fichier que l'on n'a pas le droit de lire)
        if std::fs::symlink_metadata(&p).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound) {
            break;
        }
        p = side(exe, &format!("{suffixe}{n}"));
    }
    p
}

/// `<exe>.old`, `.old1`…, `.echec`…, et les `.old-<date>` de Files 0.15 : ce qui reste des mises à
/// jour d'avant.
fn restes(exe: &Path) -> Vec<PathBuf> {
    let (Some(dossier), Some(nom)) = (exe.parent(), exe.file_name()) else { return Vec::new() };
    let nom = format!("{}.", nom.to_string_lossy());
    let a_nous = |f: &str| {
        let f = f.strip_prefix(nom.as_str())?;
        let f = f.strip_prefix("old-").or_else(|| f.strip_prefix("old")).or_else(|| f.strip_prefix("echec"))?;
        f.bytes().all(|b| b.is_ascii_digit()).then_some(())
    };
    std::fs::read_dir(dossier).map(|d| d.flatten().filter(|e| a_nous(&e.file_name().to_string_lossy()).is_some()).map(|e| e.path()).collect()).unwrap_or_default()
}

/// Contenu du témoin d'essai : version, démarrages, nom du fichier de l'ancienne version.
fn temoin(tag: &str, demarrages: u32, ancien: &Path) -> String {
    format!("{tag}\n{demarrages}\n{}\n", ancien.file_name().unwrap_or_default().to_string_lossy())
}

/// Ancienne version notée dans le témoin, sinon `.old` (témoin écrit par un socle < 0.6.1) ou
/// `app.old` (premières versions de l'explorateur).
fn ancienne(exe: &Path, temoin: &str) -> Option<PathBuf> {
    // le nom vient d'un fichier : un nom seul, jamais un chemin
    let note = temoin.lines().nth(2).map(str::trim).filter(|n| !n.is_empty() && !n.contains(['/', '\\', ':'])).map(|n| exe.with_file_name(n));
    note.into_iter().chain([side(exe, "old"), exe.with_extension("old")]).find(|p| p.is_file())
}

/// Au démarrage : supprime les exe remplacés lors de mises à jour précédentes (`app.exe.old`,
/// `.old1`…, et `app.old` de l'explorateur). Un fichier qui tourne encore reste pour la fois
/// suivante.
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
    for p in restes(exe).into_iter().chain([exe.with_extension("old")]) {
        let _ = std::fs::remove_file(p);
    }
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
    programme(exe).arg(ROLLBACK_FLAG).spawn().map(|_| ()).map_err(|e| e.to_string())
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
    let ancien = lines.next().unwrap_or("");
    let _ = std::fs::write(&trial, temoin(&tag, tries, Path::new(ancien)));
    Startup::Trial
}

/// Après la première image affichée par la nouvelle version : l'essai est réussi, l'ancien exe
/// est supprimé. Sans effet hors essai. Vrai une seule fois, juste après une mise à jour réussie.
pub fn confirm_started() -> bool {
    std::env::current_exe().is_ok_and(|exe| confirm_at(&exe))
}

fn confirm_at(exe: &Path) -> bool {
    let fait = std::fs::remove_file(side(exe, "essai")).is_ok();
    if fait {
        cleanup_at(exe);
    }
    fait
}

/// Appli livrée sous plusieurs noms (`Lookout.exe` et sa copie `Vigie.exe`) : après une mise à
/// jour réussie, les autres fichiers **déjà présents** à côté de l'exe deviennent des copies
/// exactes de celui-ci. À appeler quand [`confirm_started`] rend vrai, avec tous les noms.
pub fn accorder_copies(noms: &[&str]) {
    if let Ok(exe) = std::env::current_exe() {
        accorder_copies_de(&exe, noms);
    }
}

fn accorder_copies_de(exe: &Path, noms: &[&str]) {
    for nom in noms {
        let copie = exe.with_file_name(nom);
        let elle_meme = exe.file_name().is_some_and(|n| n.eq_ignore_ascii_case(nom));
        if !elle_meme && copie.is_file() && sha256_file(&copie) != sha256_file(exe) && replace_exe(&copie, exe).is_ok() {
            cleanup_at(&copie); // l'ancienne copie, si elle ne tourne plus
        }
    }
}

/// Remet l'ancienne version, note la nouvelle comme refusée, et relance.
fn rollback_at(exe: &Path, spawn: &dyn Fn(&Path) -> Result<(), String>) -> Result<(), String> {
    let tag = std::fs::read_to_string(side(exe, "essai")).ok().and_then(|t| t.lines().next().map(String::from)).unwrap_or_default();
    remettre(exe)?;
    if !tag.is_empty() {
        let _ = std::fs::write(side(exe, "refusee"), &tag);
    }
    spawn(exe)
}

/// Exe actuel → `.echec`, ancienne version (celle du témoin) → exe ; l'essai est terminé.
fn remettre(exe: &Path) -> Result<(), String> {
    let trial = side(exe, "essai");
    let old = ancienne(exe, &std::fs::read_to_string(&trial).unwrap_or_default()).ok_or("ancienne version introuvable")?;
    let failed = libre(exe, "echec");
    // l'exe en cours d'exécution peut être renommé, pas écrasé
    renommer(exe, &failed).map_err(|e| crate::tr!("retour arrière impossible : {e}", e = e))?;
    if let Err(e) = renommer(&old, exe) {
        let _ = renommer(&failed, exe);
        return Err(crate::tr!("retour arrière impossible : {e}", e = e));
    }
    let _ = std::fs::remove_file(&trial);
    Ok(())
}

/// À appeler après `crash::install` : pendant l'essai d'une nouvelle version, une panique
/// (hors panique rattrapée par le socle) remet l'ancienne version, la relance et quitte. Dit aussi
/// à l'ancienne version, qui attend pour se fermer, que celle-ci tourne.
pub fn rollback_on_panic() {
    signaler();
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

/// Relance le nouvel exe avec `--apres-maj` (il attend ~0,8 s que l'ancien se ferme). Ne vérifie
/// pas qu'il démarre : préférer [`Installation`].
pub fn relaunch(exe: &Path) -> Result<(), String> {
    programme(exe).arg(RELAUNCH_FLAG).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// Nom de l'évènement par lequel le nouvel exe dit qu'il tourne.
const VAR_SIGNAL: &str = "SOCLE_MAJ_SIGNAL";
/// Au-delà, un nouvel exe silencieux mais vivant est cru : machine lente, ou version qui ne
/// signale pas. (Il attend l'instance unique de son côté : inutile d'insister.)
const DELAI_SIGNAL: Duration = Duration::from_secs(10);

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// Côté nouvel exe : « je tourne ».
fn signaler() {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{EVENT_MODIFY_STATE, OpenEventW, SetEvent};
    let Ok(nom) = std::env::var(VAR_SIGNAL) else { return };
    unsafe {
        let h = OpenEventW(EVENT_MODIFY_STATE, 0, utf16(&nom).as_ptr());
        if !h.is_null() {
            SetEvent(h);
            CloseHandle(h);
        }
    }
}

/// Lance `commande` et attend qu'elle signale qu'elle tourne. Erreur : refus de Windows, ou arrêt
/// avant le signal.
fn relancer(commande: &mut Command, delai: Duration) -> Result<(), String> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Threading::{CreateEventW, WaitForMultipleObjects};
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let nom = format!("Local\\socle-maj-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    let ev = unsafe { CreateEventW(std::ptr::null(), 1, 0, utf16(&nom).as_ptr()) };
    let res = commande.env(VAR_SIGNAL, &nom).spawn().map_err(|e| e.to_string()).and_then(|mut enfant| {
        if ev.is_null() {
            return Ok(());
        }
        // le signal d'abord : un exe qui a signalé puis fini a bien démarré
        let quoi = [ev, enfant.as_raw_handle()];
        let r = unsafe { WaitForMultipleObjects(2, quoi.as_ptr(), 0, delai.as_millis() as u32) };
        if r == WAIT_OBJECT_0 + 1 {
            let code = enfant.wait().ok().and_then(|s| s.code()).unwrap_or(-1);
            return Err(crate::tr!("arrêtée aussitôt, code {code}", code = format!("{code:#x}")));
        }
        Ok(())
    });
    if !ev.is_null() {
        unsafe { CloseHandle(ev) };
    }
    res
}

/// Relance la version installée ; si elle ne démarre pas, remet l'ancienne (rien n'est marqué
/// comme refusé : « Réessayer » reste possible).
fn relancer_ou_remettre(exe: &Path, ancien: &Path, commande: &mut Command, delai: Duration) -> Result<(), Erreur> {
    let Err(e) = relancer(commande, delai) else { return Ok(()) };
    debug_assert!(ancien.is_file());
    // déjà remise par la nouvelle version elle-même (panique au démarrage) : plus de témoin
    if !side(exe, "essai").exists() && !ancien.exists() {
        return Err(Erreur::Bloque(e));
    }
    Err(match remettre(exe) {
        Ok(()) => Erreur::Bloque(e),
        Err(_) => Erreur::Relance(e),
    })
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

    #[test]
    fn drapeaux_internes_caches_aux_applis() {
        let a = ["--apres-maj", "C:\\Dev", "--demarrage", "--retour-maj", "--after-update"].map(String::from);
        assert_eq!(sans_drapeaux(a.into_iter()), ["C:\\Dev", "--demarrage"]);
    }

    #[test]
    fn copies_sous_un_autre_nom_accordees() {
        let d = dossier("copies");
        let (exe, vieille) = (d.join("Lookout.exe"), d.join("Vigie.exe"));
        std::fs::write(&exe, "v2").unwrap();
        std::fs::write(&vieille, "v1").unwrap();
        accorder_copies_de(&exe, &["Lookout.exe", "Vigie.exe", "Absente.exe"]);
        assert_eq!((lu(&exe), lu(&vieille)), ("v2".into(), "v2".into()));
        assert!(!d.join("Absente.exe").exists(), "aucune copie n'est créée");
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 2, "rien d'autre ne reste");
        // l'ancienne copie tourne encore : remplacée quand même
        std::fs::remove_file(&vieille).unwrap();
        let t = Tourne::depuis(&vieille);
        accorder_copies_de(&exe, &["Lookout.exe", "Vigie.exe"]);
        assert_eq!(lu(&vieille), "v2");
        drop(t);
        let _ = std::fs::remove_dir_all(d);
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
        // (témoin d'un socle d'avant la v0.6.1 : sans le nom de l'ancien)
        std::fs::write(side(&exe, "essai"), "v0.2.0\n0\n").unwrap();
        assert_eq!(startup_at(&exe, &spawn), Startup::Trial);
        cleanup_at(&exe);
        assert!(side(&exe, "old").exists(), "le .old est gardé pendant l'essai");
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
        assert!(!side(&exe, "old").exists() && !side(&exe, "essai").exists());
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
        assert_eq!(std::fs::read_to_string(side(&exe, "old")).unwrap(), "ancien");
        // nouvel exe introuvable : l'ancien est remis
        std::fs::remove_file(side(&exe, "old")).unwrap();
        assert!(replace_exe(&exe, &dir.join("absent.exe")).is_err());
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "nouveau");
        let _ = std::fs::remove_dir_all(dir);
    }

    // --- v0.6.1 : chaque façon d'échouer -----------------------------------------------------

    fn dossier(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("socle-maj-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn lu(p: &Path) -> String {
        std::fs::read_to_string(p).unwrap()
    }

    /// Un vrai processus sans fenêtre qui tourne depuis `p` (copie de `cmd.exe`) ; s'arrête avec
    /// la valeur.
    struct Tourne(std::process::Child);
    impl Tourne {
        fn depuis(p: &Path) -> Tourne {
            use std::os::windows::process::CommandExt;
            let cmd = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join(r"System32\cmd.exe");
            std::fs::copy(cmd, p).unwrap();
            Tourne(Command::new(p).args(["/c", "set /p x="]).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).creation_flags(crate::SANS_CONSOLE).spawn().unwrap())
        }
    }
    impl Drop for Tourne {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    fn muet(c: &mut Command) -> &mut Command {
        use std::os::windows::process::CommandExt;
        c.creation_flags(crate::SANS_CONSOLE).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null())
    }

    /// Une release servie depuis un fichier local, avec la bonne empreinte.
    fn release(d: &Path, contenu: &[u8]) -> (Release, PathBuf) {
        use std::io::Write;
        let p = d.join("servi.zip");
        let mut z = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
        z.start_file("app.exe", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(contenu).unwrap();
        z.finish().unwrap();
        let r = Release { version: "2.0.0".into(), tag: "v2.0.0".into(), url: "https://github.com/a/b/app.zip".into(), page: String::new(), notes: String::new(), sha256: sha256_file(&p).unwrap() };
        (r, p)
    }

    fn rien(_: Etape, _: f32) {}

    #[test]
    fn old_verrouille_prend_un_autre_nom_et_revient_au_bon() {
        let d = dossier("verrou");
        let (exe, new) = (d.join("app.exe"), d.join("new.exe"));
        // deux processus tournent encore depuis les versions d'avant
        let (a, b) = (Tourne::depuis(&side(&exe, "old")), Tourne::depuis(&side(&exe, "old1")));
        std::fs::write(&exe, "v3").unwrap();
        std::fs::write(&new, "v4").unwrap();
        let ancien = replace_exe(&exe, &new).unwrap();
        assert_eq!(ancien, side(&exe, "old2"));
        assert_eq!((lu(&exe), lu(&ancien)), ("v4".into(), "v3".into()));
        std::fs::write(side(&exe, "essai"), temoin("v4.0.0", 0, &ancien)).unwrap();
        // l'essai échoue : c'est bien la v3 qui revient, pas le `.old` d'une version plus vieille
        let spawn = |_: &Path| Ok(());
        assert_eq!((startup_at(&exe, &spawn), startup_at(&exe, &spawn)), (Startup::Trial, Startup::Trial));
        cleanup_at(&exe);
        assert!(ancien.exists(), "gardée pendant l'essai");
        assert_eq!(startup_at(&exe, &spawn), Startup::RolledBack);
        assert_eq!((lu(&exe), lu(&side(&exe, "refusee"))), ("v3".into(), "v4.0.0".into()));
        // ménage : ce qui tourne reste, sans erreur ; le reste part ; les fichiers d'autrui restent
        std::fs::write(side(&exe, "old-1765800000000"), "Files 0.15").unwrap();
        std::fs::write(side(&exe, "old-notes.txt"), "à garder").unwrap();
        cleanup_at(&exe);
        assert!(side(&exe, "old").exists() && side(&exe, "old1").exists());
        assert!(!side(&exe, "echec").exists() && !side(&exe, "old-1765800000000").exists());
        drop((a, b));
        let fin = Instant::now() + Duration::from_secs(5);
        while !restes(&exe).is_empty() && Instant::now() < fin {
            cleanup_at(&exe);
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(restes(&exe).is_empty(), "parti une fois arrêté");
        assert!(side(&exe, "old-notes.txt").exists());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn temoin_ne_sort_pas_du_dossier() {
        let d = dossier("temoin");
        let exe = d.join("app.exe");
        std::fs::write(side(&exe, "old"), "ancien").unwrap();
        for nom in [r"..\autre.exe", "C:autre", "/x", "", "absent.exe"] {
            assert_eq!(ancienne(&exe, &format!("v1\n0\n{nom}\n")), Some(side(&exe, "old")), "{nom}");
        }
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn dossier_protege_dit_avant_de_telecharger() {
        let d = dossier("protege");
        let (r, _) = release(&d, b"MZ v2");
        let app = d.join("app");
        std::fs::create_dir_all(&app).unwrap();
        let exe = app.join("app.exe");
        std::fs::write(&exe, "v1").unwrap();
        // refuse la création de fichiers à tout le monde, dans ce dossier de test seulement
        let droits = |a: &[&str]| assert!(muet(Command::new("icacls").arg(&app).args(a)).status().unwrap().success());
        droits(&["/deny", "*S-1-1-0:(WD)"]);
        let demande = std::cell::Cell::new(false);
        let res = installer(&exe, None, &r, &|_, _, _| { demande.set(true); Ok(()) }, &rien);
        droits(&["/remove:d", "*S-1-1-0"]);
        assert_eq!(res, Err(Erreur::DossierProtege(app.clone())));
        assert!(!demande.get(), "rien n'a été téléchargé");
        assert!(res.unwrap_err().to_string().contains("app"), "le message nomme le dossier");
        assert_eq!(lu(&exe), "v1");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn copper_ou_l_appli_jamais_les_deux() {
        let d = dossier("verrou-copper");
        let exe = d.join("app.exe");
        std::fs::write(&exe, "v1").unwrap();
        let (r, _) = release(&d, b"MZ v2");
        let v = crate::copper::verrou(&exe).unwrap();
        assert!(matches!(installer(&exe, None, &r, &|_, _, _| panic!("rien ne doit être téléchargé"), &rien), Err(Erreur::Remplacement(_))));
        drop(v);
        assert_eq!(lu(&exe), "v1");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn telechargement_empreinte_zip_distincts_et_sans_effet() {
        let d = dossier("erreurs");
        let exe = d.join("app.exe");
        std::fs::write(&exe, "v1").unwrap();
        let (r, zip) = release(&d, b"MZ v2");
        let sert = |p: PathBuf| move |_: &str, vers: &Path, _: &dyn Fn(f32)| std::fs::copy(&p, vers).map(|_| ()).map_err(|e| Erreur::Telechargement(e.to_string()));
        assert_eq!(installer(&exe, None, &r, &|_, _, _| Err(Erreur::Connexion), &rien), Err(Erreur::Connexion));
        assert_eq!(installer(&exe, None, &r, &|_, _, _| Err(erreur_curl(Some(56))), &rien), Err(erreur_curl(Some(56))));
        // fichier modifié en route
        let faux = d.join("faux.zip");
        std::fs::write(&faux, b"autre chose").unwrap();
        assert_eq!(installer(&exe, None, &r, &sert(faux.clone()), &rien), Err(Erreur::Empreinte));
        // bonne empreinte, mais pas un zip
        let r2 = Release { sha256: sha256_file(&faux).unwrap(), ..r.clone() };
        assert!(matches!(installer(&exe, None, &r2, &sert(faux), &rien), Err(Erreur::Fichier(_))));
        assert_eq!(lu(&exe), "v1");
        assert!(restes(&exe).is_empty() && !side(&exe, "essai").exists() && !side(&exe, "neuf").exists(), "aucune trace");
        // et le cas normal, étapes dans l'ordre
        let vu = std::cell::RefCell::new(Vec::new());
        let ancien = installer(&exe, Some("app.exe"), &r, &sert(zip), &|e, p| vu.borrow_mut().push((e, p))).unwrap();
        assert_eq!((lu(&exe), lu(&ancien)), ("MZ v2".into(), "v1".into()));
        assert_eq!(lu(&side(&exe, "essai")), "v2.0.0\n0\napp.exe.old\n");
        assert_eq!(vu.borrow().iter().map(|v| v.0).collect::<Vec<_>>(), [Etape::Telechargement, Etape::Verification, Etape::Installation]);
        assert!(vu.borrow().windows(2).all(|w| w[0].1 <= w[1].1));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn vrai_curl_sans_connexion() {
        // port fermé de cette machine : rien ne sort sur le réseau
        let d = dossier("curl");
        assert_eq!(telecharger("https://127.0.0.1:1/a.zip", &d.join("a.zip"), &|_| {}), Err(Erreur::Connexion));
        assert_eq!(erreur_curl(Some(6)), Erreur::Connexion);
        assert_ne!(erreur_curl(Some(22)), erreur_curl(Some(28)));
        assert_eq!(longueur("HTTP/1.1 302\r\nContent-Length: 0\r\n\r\nHTTP/1.1 200\r\ncontent-length: 1234\r\n\r\n"), Some(1234));
        assert_eq!(longueur("HTTP/1.1 302\r\nContent-Length: 9\r\n\r\nHTTP/1.1 200\r\nContent-Length: 0\r\n"), None);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn exe_disparu_ou_refuse() {
        let d = dossier("quarantaine");
        let exe = d.join("app.exe");
        std::fs::write(&exe, "v1").unwrap();
        // mis en quarantaine entre l'extraction et la copie
        assert!(matches!(replace_exe(&exe, &d.join("absent.exe")), Err(Erreur::Bloque(_))));
        assert_eq!(lu(&exe), "v1");
        assert!(!side(&exe, "old").exists());
        assert!(refuse_par_windows(&std::io::Error::from_raw_os_error(225)) && !refuse_par_windows(&std::io::Error::from_raw_os_error(112)));
        let _ = std::fs::remove_dir_all(d);
    }

    /// Lancé par le test suivant dans un autre processus : le début de `main` d'une appli.
    #[test]
    #[ignore]
    fn enfant_qui_demarre() {
        signaler();
        std::thread::sleep(Duration::from_secs(3));
    }

    #[test]
    fn relance_verifiee() {
        let moi = std::env::current_exe().unwrap();
        let enfant = || {
            let mut c = Command::new(&moi);
            muet(c.args(["--exact", "update::tests::enfant_qui_demarre", "--ignored"]));
            c
        };
        let t = Instant::now();
        relancer(&mut enfant(), Duration::from_secs(20)).unwrap();
        assert!(t.elapsed() < Duration::from_millis(2500), "au signal, sans attendre plus ({:?})", t.elapsed());
        // s'arrête avant d'avoir signalé
        let e = relancer(muet(Command::new("cmd").args(["/c", "exit 3"])), Duration::from_secs(20)).unwrap_err();
        assert!(e.contains("0x3"), "{e}");
        // vivant mais silencieux (version sans signal) : cru au bout du délai
        let t = Instant::now();
        relancer(muet(Command::new("cmd").args(["/c", "ping -n 3 127.0.0.1"])), Duration::from_millis(300)).unwrap();
        assert!(t.elapsed() >= Duration::from_millis(250));
    }

    #[test]
    fn relance_ratee_remet_l_ancienne() {
        let d = dossier("relance");
        let (exe, new) = (d.join("app.exe"), d.join("new.exe"));
        let pose = || {
            std::fs::write(&exe, "v1").unwrap();
            std::fs::write(&new, "pas un exe").unwrap();
            let ancien = replace_exe(&exe, &new).unwrap();
            std::fs::write(side(&exe, "essai"), temoin("v2.0.0", 0, &ancien)).unwrap();
            ancien
        };
        // Windows refuse de lancer le fichier
        let ancien = pose();
        assert!(matches!(relancer_ou_remettre(&exe, &ancien, &mut Command::new(&exe), DELAI_SIGNAL), Err(Erreur::Bloque(_))));
        assert_eq!(lu(&exe), "v1", "l'ancienne est remise");
        assert!(!side(&exe, "essai").exists() && !side(&exe, "refusee").exists(), "on peut réessayer");
        // l'ancienne ne peut plus être remise : l'erreur dit que la nouvelle est installée
        let ancien = pose();
        let garde = std::fs::OpenOptions::new();
        let verrou = { use std::os::windows::fs::OpenOptionsExt; garde.clone().read(true).share_mode(1).open(&ancien).unwrap() };
        let e = relancer_ou_remettre(&exe, &ancien, &mut Command::new(&exe), DELAI_SIGNAL).unwrap_err();
        assert!(matches!(e, Erreur::Relance(_)), "{e:?}");
        assert_eq!(lu(&exe), "pas un exe");
        drop(verrou);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn installation_suivie_jusqu_a_la_fermeture() {
        let u = Updater { repo: "Desarrh/app", current: "1.0.0", asset_suffix: ".zip", exe_name: None };
        let r = Release { version: "2.0.0".into(), tag: "v2.0.0".into(), url: String::new(), page: "https://exemple.test/".into(), notes: String::new(), sha256: String::new() };
        let n = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let n2 = n.clone();
        let prevenir: Prevenir = Arc::new(move || { n2.fetch_add(1, std::sync::atomic::Ordering::Relaxed); });
        let i = Installation::default();
        let vue = i.clone();
        assert_eq!(i.etat(), Etat::Repos);
        assert!(i.commencer(&u, &r, &prevenir));
        assert!(!i.commencer(&u, &r, &prevenir), "un second clic ne relance rien");
        i.fermer();
        assert!(matches!(vue.etat(), Etat::EnCours { .. }), "ne se ferme pas en cours de route");
        i.derouler(prevenir.clone(), |p| {
            p(Etape::Telechargement, 0.4);
            assert_eq!(vue.etat(), Etat::EnCours { etape: Etape::Telechargement, part: 0.4 });
            Err(Erreur::Connexion)
        });
        assert_eq!(vue.etat(), Etat::Echec(Erreur::Connexion), "reste affiché");
        assert_eq!((i.version().as_str(), i.page().as_deref()), ("v2.0.0", Some("https://github.com/Desarrh/app/releases/latest")), "page hors de GitHub ignorée");
        // réessayer, une panique, puis fermer
        assert!(i.commencer(&u, &r, &prevenir));
        i.derouler(prevenir.clone(), |_| if n.load(std::sync::atomic::Ordering::Relaxed) > 0 { panic!("test") } else { Ok(()) });
        assert!(matches!(i.etat(), Etat::Echec(Erreur::Remplacement(_))));
        i.fermer();
        assert_eq!(i.etat(), Etat::Repos);
        assert!(i.commencer(&u, &r, &prevenir));
        i.derouler(prevenir.clone(), |_| Ok(()));
        assert!(i.terminee() && !i.commencer(&u, &r, &prevenir));
        assert!(n.load(std::sync::atomic::Ordering::Relaxed) >= 4, "l'interface est prévenue");
    }

    #[test]
    fn chaque_erreur_a_sa_phrase() {
        let e = || "x".to_string();
        let v = [Erreur::Connexion, Erreur::Telechargement(e()), Erreur::Empreinte, Erreur::Fichier(e()), Erreur::DossierProtege("C:/x".into()), Erreur::Remplacement(e()), Erreur::Bloque(e()), Erreur::Relance(e())];
        let t: std::collections::HashSet<String> = v.iter().map(|e| e.to_string()).collect();
        assert_eq!(t.len(), v.len());
        // seule la relance ratée laisse la nouvelle version en place, et elle le dit
        assert!(v.iter().all(|e| e.to_string().contains("est installée") == matches!(e, Erreur::Relance(_))));
    }

    // --- v0.7.4 : sans l'API ------------------------------------------------------------------

    /// GitHub simulé sur cette machine : `routes` donne la réponse d'une adresse ; rend l'adresse
    /// du serveur et les demandes reçues.
    fn serveur(routes: impl Fn(&str, &str) -> (String, Vec<u8>) + Send + 'static) -> (String, Arc<Mutex<Vec<String>>>) {
        use std::io::{BufRead, Write};
        let s = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", s.local_addr().unwrap());
        let vues: Arc<Mutex<Vec<String>>> = Arc::default();
        let (b, v) = (base.clone(), vues.clone());
        std::thread::spawn(move || {
            for mut c in s.incoming().flatten() {
                let mut lignes = std::io::BufReader::new(c.try_clone().unwrap()).lines().map_while(Result::ok);
                let premiere = lignes.next().unwrap_or_default();
                lignes.find(|l| l.is_empty());
                let mut mots = premiere.split(' ');
                let (methode, chemin) = (mots.next().unwrap_or(""), mots.next().unwrap_or(""));
                v.lock().unwrap().push(chemin.to_string());
                let (tete, corps) = routes(&b, chemin);
                let _ = write!(c, "HTTP/1.1 {tete}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", corps.len());
                if methode != "HEAD" {
                    let _ = c.write_all(&corps);
                }
            }
        });
        (base, vues)
    }

    const U074: Updater = Updater { repo: "Desarrh/app", current: "1.0.0", asset_suffix: "windows-x64.zip", exe_name: Some("app.exe") };
    const ZIP: &str = "/Desarrh/app/releases/download/v2.0.0/app-v2.0.0-windows-x64.zip";
    const SOMMES: &str = "/Desarrh/app/releases/download/v2.0.0/SHA256SUMS";
    const SECOURS: &str = "/api/repos/Desarrh/app/releases/tags/v2.0.0";
    const BRUT: &str = r#"{"message":"API rate limit exceeded for 203.0.113.7."}"#;

    /// Redirection de `releases/latest` et page de la version, comme GitHub ; le reste est à `autre`.
    fn github(autre: impl Fn(&str) -> (String, Vec<u8>) + Send + 'static) -> (String, Arc<Mutex<Vec<String>>>) {
        serveur(move |b, chemin| match chemin {
            "/Desarrh/app/releases/latest" => (format!("302 Found\r\nLocation: {b}/Desarrh/app/releases/tag/v2.0.0"), vec![]),
            "/Desarrh/app/releases/tag/v2.0.0" => ("200 OK".into(), b"<html>".to_vec()),
            c => autre(c),
        })
    }

    fn absent() -> (String, Vec<u8>) {
        ("404 Not Found".into(), b"Not Found".to_vec())
    }

    fn cherche(u: &Updater, base: &str) -> Result<Option<Release>, Echec> {
        u.chercher_sur(base, &format!("{base}/api"), None)
    }

    #[test]
    fn sans_api_de_la_recherche_a_l_installation() {
        let d = dossier("sans-api");
        let exe = d.join("app.exe");
        std::fs::write(&exe, "v1").unwrap();
        let (r0, zip) = release(&d, b"MZ v2");
        let zip = std::fs::read(zip).unwrap();
        let sommes = format!("{}  app.exe\r\n{} *app-v2.0.0-windows-x64.zip\r\n", "b".repeat(64), r0.sha256.to_uppercase());
        let (base, vues) = github(move |c| match c {
            SOMMES => ("200 OK".into(), sommes.clone().into_bytes()),
            ZIP => ("200 OK".into(), zip.clone()),
            _ => absent(),
        });
        let r = cherche(&U074, &base).unwrap().unwrap();
        assert_eq!((r.version.as_str(), r.tag.as_str(), r.notes.as_str()), ("2.0.0", "v2.0.0", ""));
        assert_eq!((r.url.clone(), r.page.clone(), &r.sha256), (format!("{base}{ZIP}"), format!("{base}/Desarrh/app/releases/tag/v2.0.0"), &r0.sha256));
        installer(&exe, U074.exe_name, &r, &telecharger, &rien).unwrap();
        assert_eq!(lu(&exe), "MZ v2");
        assert!(!vues.lock().unwrap().iter().any(|v| v.starts_with("/api")), "l'API n'a pas servi");
        // à jour, ou version refusée : une seule question, rien d'autre
        vues.lock().unwrap().clear();
        assert_eq!(cherche(&Updater { current: "2.0.0", ..U074 }, &base), Ok(None));
        assert_eq!(U074.chercher_sur(&base, &format!("{base}/api"), Some("v2.0.0")), Ok(None));
        assert!(vues.lock().unwrap().iter().all(|v| !v.contains("SHA256SUMS") && !v.starts_with("/api")));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn mauvaise_empreinte_rien_n_est_installe() {
        let d = dossier("mauvaise");
        let exe = d.join("app.exe");
        std::fs::write(&exe, "v1").unwrap();
        let (_, zip) = release(&d, b"MZ v2");
        let zip = std::fs::read(zip).unwrap();
        let (base, _) = github(move |c| match c {
            SOMMES => ("200 OK".into(), format!("{}  app-v2.0.0-windows-x64.zip\n", "0".repeat(64)).into_bytes()),
            ZIP => ("200 OK".into(), zip.clone()),
            _ => absent(),
        });
        let r = cherche(&U074, &base).unwrap().unwrap();
        assert_eq!(installer(&exe, U074.exe_name, &r, &telecharger, &rien), Err(Erreur::Empreinte));
        assert_eq!(lu(&exe), "v1");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn sans_sommes_l_api_sert_de_secours_et_l_empreinte_reste_obligatoire() {
        let api = |digest: &str| format!(r#"{{"tag_name":"v2.0.0","html_url":"https://github.com/Desarrh/app/releases/tag/v2.0.0","body":"notes","assets":[{{"name":"app-v2.0.0-windows-x64.zip","browser_download_url":"https://github.com{ZIP}"{digest}}}]}}"#);
        let (avec, sans) = (api(&format!(r#","digest":"sha256:{}""#, "c".repeat(64))), api(""));
        let a = avec.clone();
        let (base, _) = github(move |c| if c == SECOURS { ("200 OK".into(), a.clone().into_bytes()) } else { absent() });
        let r = cherche(&U074, &base).unwrap().unwrap();
        assert_eq!((r.sha256.as_str(), r.notes.as_str()), ("c".repeat(64).as_str(), "notes"));
        // SHA256SUMS présent, mais muet sur le zip : pareil
        let (base, _) = github(move |c| match c {
            SOMMES => ("200 OK".into(), format!("{}  app.exe\npas-une-empreinte  app-v2.0.0-windows-x64.zip\n", "b".repeat(64)).into_bytes()),
            SECOURS => ("200 OK".into(), avec.clone().into_bytes()),
            _ => absent(),
        });
        assert_eq!(cherche(&U074, &base).unwrap().unwrap().sha256, "c".repeat(64));
        // aucune empreinte nulle part : refusée
        let (base, _) = github(move |c| if c == SECOURS { ("200 OK".into(), sans.clone().into_bytes()) } else { absent() });
        assert!(cherche(&U074, &base).unwrap_err().texte.contains("SHA-256"));
    }

    #[test]
    fn limite_atteinte_dite_sans_le_texte_de_github() {
        let dans = |s: u64| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() + s;
        // l'API de secours, limitée comme chez l'utilisateur
        let (base, _) = github(move |c| if c == SECOURS { (format!("403 rate limit exceeded\r\nX-RateLimit-Remaining: 0\r\nX-RateLimit-Reset: {}", dans(20 * 60 - 5)), BRUT.into()) } else { absent() });
        let e = cherche(&U074, &base).unwrap_err();
        assert_eq!(e, Echec { texte: "GitHub limite les recherches, réessayez dans 20 min".into(), page: Some(format!("{base}/Desarrh/app/releases/tag/v2.0.0")) });
        // le site lui-même
        let (base, _) = serveur(|_, _| ("429 Too Many Requests\r\nRetry-After: 61".into(), BRUT.into()));
        let e = cherche(&U074, &base).unwrap_err();
        assert_eq!(e, Echec { texte: "GitHub limite les recherches, réessayez dans 2 min".into(), page: Some(format!("{base}/Desarrh/app/releases/latest")) });
        // les autres erreurs ne montrent pas non plus la réponse
        for tete in ["403 Forbidden", "500 Oops", "404 Not Found", "200 OK"] {
            let (base, _) = serveur(move |_, _| (tete.into(), BRUT.into()));
            let e = cherche(&U074, &base).unwrap_err();
            assert!(!e.texte.contains("203.0.113.7") && !e.texte.contains("rate") && e.page.is_none(), "{tete} : {e:?}");
        }
        assert!(!U074.parse(BRUT.as_bytes()).unwrap_err().contains("203.0.113.7"));
        assert_eq!(cherche(&U074, "http://127.0.0.1:1").unwrap_err().texte, "pas de connexion");
    }

    #[test]
    fn redirections_suivies_et_adresses_etrangeres_refusees() {
        // dépôt renommé : GitHub redirige d'abord vers le nouveau nom
        let (base, _) = serveur(|b, c| match c {
            "/Desarrh/app/releases/latest" => (format!("301 Moved\r\nLocation: {b}/Desarrh/neuf/releases/latest"), vec![]),
            "/Desarrh/neuf/releases/latest" => (format!("302 Found\r\nLocation: {b}/Desarrh/neuf/releases/tag/v2.0.0"), vec![]),
            "/Desarrh/neuf/releases/tag/v2.0.0" => ("200 OK".into(), vec![]),
            "/Desarrh/neuf/releases/download/v2.0.0/SHA256SUMS" => ("200 OK".into(), format!("\u{feff}{}  neuf-windows-x64.zip\n", "a".repeat(64)).into_bytes()),
            _ => absent(),
        });
        assert_eq!(cherche(&U074, &base).unwrap().unwrap().url, format!("{base}/Desarrh/neuf/releases/download/v2.0.0/neuf-windows-x64.zip"));
        // hors de GitHub, ou un tag qui changerait l'adresse
        for vers in ["http://127.0.0.1:1/Desarrh/app/releases/tag/v2.0.0", "BASE/Desarrh/app/releases/tag/v2.0.0/../../x", "BASE/Desarrh/app/releases/tag/v2?a=b", "BASE/Desarrh/app/releases"] {
            let (base, _) = serveur(move |b, c| if c.ends_with("latest") { (format!("302 Found\r\nLocation: {}", vers.replace("BASE", b)), vec![]) } else { ("200 OK".into(), vec![]) });
            assert!(cherche(&U074, &base).is_err(), "{vers}");
        }
        // un nom de fichier qui sortirait de la version est ignoré
        assert_eq!(U074.empreinte(&format!("{}  ../x-windows-x64.zip\n", "a".repeat(64))), None);
    }

    /// Clip S4 : aucun lancement du socle ne peut ouvrir de console.
    #[test]
    fn jamais_de_console() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut dossiers = vec![src];
        while let Some(d) = dossiers.pop() {
            for f in std::fs::read_dir(d).unwrap().flatten().map(|e| e.path()) {
                if f.is_dir() {
                    dossiers.push(f);
                } else if let Ok(t) = std::fs::read_to_string(&f) {
                    let lignes: Vec<&str> = t.lines().collect();
                    for (i, l) in lignes.iter().enumerate().filter(|(_, l)| l.contains(".spawn()") || l.contains(".output()") || l.contains("process::Command::new")) {
                        let autour = lignes[i.saturating_sub(12)..(i + 4).min(lignes.len())].join("\n");
                        assert!(["creation_flags", "programme(", "curl(", "std::thread::Builder", "commande: &mut Command", "commande.env("].iter().any(|x| autour.contains(x)), "{} ligne {} : {l}", f.display(), i + 1);
                    }
                }
            }
        }
    }
}
