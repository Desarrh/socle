//! Réglages JSON : `%APPDATA%\<App>\settings.json`, `#[serde(default)]` côté app (un champ
//! ajouté ou retiré ne casse jamais la lecture), écriture atomique (`.tmp` + renommage).
//!
//! ```ignore
//! #[derive(serde::Serialize, serde::Deserialize, Default)]
//! #[serde(default)]
//! struct Settings { dark: bool }
//! let (s, lecture) = socle::settings::lire::<Settings>("Explorateur");
//! if let Some(m) = lecture.message() { toasts.error(m) }
//! socle::settings::save("Explorateur", &s)?;
//! ```
//!
//! **Rien de ce que l'utilisateur a dans son fichier n'est perdu** (v0.8.0) :
//! - un fichier pris par un autre programme n'est pas un fichier absent : on réessaie un peu, puis
//!   on le dit ([`Lecture::Illisible`]) et plus rien n'est écrit par-dessus ;
//! - un fichier abîmé est copié à côté (`.bad`, `.bad2`… sans écraser les copies précédentes) ;
//! - une valeur que l'appli ne comprend pas (version plus récente, faute de frappe) est la seule à
//!   reprendre sa valeur d'office ; elle reste dans le fichier tant que l'appli ne la change pas ;
//! - les champs inconnus restent dans le fichier ;
//! - ce qui est modifié à la main pendant que l'appli tourne est gardé à l'enregistrement
//!   suivant, et [`relire`] le donne à l'appli.
//!
//! Le module retient pour cela, par fichier, ce qui a été lu et ce que l'appli a en mémoire.

use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant, SystemTime};

/// `%APPDATA%\<app>\settings.json`.
pub fn path(app: &str) -> PathBuf {
    crate::paths::config_dir(app).join("settings.json")
}

/// Ce que la lecture a trouvé.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lecture {
    /// Pas de fichier (premier lancement) : valeurs d'office.
    Absent,
    Lu,
    /// Lu, sauf ces valeurs (« apparence.theme ») qui ont repris leur valeur d'office.
    Partiel(Vec<String>),
    /// Pris par un autre programme, droits… Valeurs d'office rendues, et **rien ne sera écrit**
    /// dans ce fichier tant qu'il n'a pas été relu ([`relire`], ou l'appli relancée).
    Illisible(String),
    /// Le contenu n'est plus lisible : valeurs d'office rendues, contenu gardé dans cette copie.
    Abime(PathBuf),
}

impl Lecture {
    /// Phrase à montrer à l'utilisateur ; `None` s'il n'y a rien à dire.
    pub fn message(&self) -> Option<String> {
        match self {
            Lecture::Absent | Lecture::Lu => None,
            Lecture::Partiel(v) => Some(crate::tr!("Réglages non reconnus, laissés dans le fichier : {v}", v = v.join(", "))),
            Lecture::Illisible(e) => Some(crate::tr!("Réglages illisibles pour l'instant, rien ne sera écrit : {e}", e = e)),
            Lecture::Abime(c) => Some(crate::tr!("Réglages abîmés, copie gardée : {f}", f = c.display())),
        }
    }
    /// Vrai si l'appli a bien les réglages de l'utilisateur (ou s'il n'en a pas encore).
    pub fn sure(&self) -> bool {
        !matches!(self, Lecture::Illisible(_) | Lecture::Abime(_))
    }
}

/// Charge les réglages, sans rien dire de ce qui n'allait pas (sauf par [`Saver::take_error`]).
/// Préférer [`lire`], qui le dit.
pub fn load<T: DeserializeOwned + Default>(app: &str) -> T {
    load_from(&path(app))
}

pub fn load_from<T: DeserializeOwned + Default>(p: &Path) -> T {
    let (v, l) = ouvrir(p, None);
    if !l.sure() {
        a_dire().extend(l.message());
    }
    v
}

/// Charge les réglages et dit ce qui s'est passé.
pub fn lire<T: Serialize + DeserializeOwned + Default>(app: &str) -> (T, Lecture) {
    lire_de(&path(app))
}

pub fn lire_de<T: Serialize + DeserializeOwned + Default>(p: &Path) -> (T, Lecture) {
    ouvrir(p, Some(|v: &T| en_json(v)))
}

/// Lit `T` dans un contenu JSON qui ne vient pas d'un fichier du socle (chiffré, reçu…), avec la
/// même tolérance. `None` : ce n'est pas du JSON, ou `T` n'en tire rien. Le second élément nomme
/// les valeurs qui ont repris leur valeur d'office.
pub fn comprendre<T: DeserializeOwned>(octets: &[u8]) -> Option<(T, Vec<String>)> {
    let (v, restes) = tolerant(&json(octets)?)?;
    Some((v, refuses(&restes)))
}

/// Enregistre les réglages (JSON indenté, écriture atomique).
pub fn save<T: Serialize>(app: &str, value: &T) -> Result<(), String> {
    save_to(&path(app), value)
}

pub fn save_to<T: Serialize>(p: &Path, value: &T) -> Result<(), String> {
    ecrire(p, &serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?)
}

/// Le fichier a changé tout seul (modifié à la main, autre programme) : ses changements passent
/// dans `valeur`, sans toucher à ce que l'appli a changé de son côté. Vrai si `valeur` a changé.
/// Presque gratuit quand rien n'a bougé (date et taille du fichier) : à appeler quand la fenêtre
/// revient au premier plan, par exemple. Redonne aussi les vrais réglages après
/// [`Lecture::Illisible`].
pub fn relire<T: Serialize + DeserializeOwned + Default>(app: &str, valeur: &mut T) -> bool {
    relire_de(&path(app), valeur)
}

pub fn relire_de<T: Serialize + DeserializeOwned + Default>(p: &Path, valeur: &mut T) -> bool {
    let s = suivi(p);
    // une écriture est en cours : au prochain appel
    let Ok(mut s) = s.try_lock() else { return false };
    let marque = marque(p);
    if marque.is_none() || marque == s.marque && !s.a_relire && !s.non_lu {
        return false;
    }
    // contenu illisible à cet instant ou en cours de frappe : au prochain appel
    let Contenu::Octets(octets) = contenu(p, Duration::ZERO) else { return false };
    let Some((disque, (lu, _))) = json(&octets).and_then(|v| tolerant::<T>(&v).map(|t| (v, t))) else { return false };
    let (Some(disque_vu), Some(mien)) = (en_json(&lu), en_json(valeur)) else { return false };
    let base = match (&s.vue, &s.brut) {
        (Some(v), _) => Some(v.clone()),
        (None, Some(b)) => tolerant::<T>(b).and_then(|(t, _)| en_json(&t)),
        _ => en_json(&T::default()),
    };
    let fusionne = fusion(Some(base.as_ref()), base.as_ref(), mien.clone(), &disque_vu);
    let nouveau = if egal(&fusionne, &mien) { None } else { T::deserialize(&fusionne).ok() };
    let change = nouveau.is_some();
    if let Some(n) = nouveau {
        *valeur = n;
    }
    *s = Suivi { brut: Some(disque), vue: Some(disque_vu), marque, restes: Some(restes_de::<T>), ..Default::default() };
    crate::paths::proteger(p, false);
    change
}

// ---------------------------------------------------------------------------------------------
// Ce que l'on retient de chaque fichier
// ---------------------------------------------------------------------------------------------

#[derive(Default)]
struct Suivi {
    /// Jamais lu alors qu'il existe : rien n'est écrit.
    non_lu: bool,
    /// Contenu du fichier quand l'appli l'a lu, ou celui de son dernier enregistrement sans ce qui
    /// avait été changé à la main.
    brut: Option<Value>,
    /// Ce que l'appli a en mémoire, d'après sa dernière lecture ([`lire`]) ou son dernier
    /// enregistrement. `None` après [`load`], qui ne sait pas l'écrire.
    vue: Option<Value>,
    /// Date et taille du fichier à ce moment.
    marque: Option<(SystemTime, u64)>,
    /// Le fichier contient des changements que l'appli n'a pas encore.
    a_relire: bool,
    /// Ce que le type de l'appli laisse de côté dans un contenu ([`tolerant`]).
    restes: Option<fn(&Value) -> Vec<Reste>>,
}

fn suivi(p: &Path) -> Arc<Mutex<Suivi>> {
    static S: OnceLock<Mutex<HashMap<PathBuf, Arc<Mutex<Suivi>>>>> = OnceLock::new();
    verrou(S.get_or_init(Default::default)).entry(p.to_path_buf()).or_default().clone()
}

fn verrou<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Messages de [`load`] en attente, rendus par le premier [`Saver::take_error`].
fn a_dire() -> MutexGuard<'static, Vec<String>> {
    static M: Mutex<Vec<String>> = Mutex::new(Vec::new());
    verrou(&M)
}

fn marque(p: &Path) -> Option<(SystemTime, u64)> {
    let m = std::fs::metadata(p).ok()?;
    Some((m.modified().ok()?, m.len()))
}

enum Contenu {
    Absent,
    Octets(Vec<u8>),
    Illisible(std::io::Error),
}

/// Lit le fichier ; pris par un autre programme (antivirus, copie, sauvegarde), on réessaie
/// pendant `attente`.
fn contenu(p: &Path, attente: Duration) -> Contenu {
    let debut = Instant::now();
    loop {
        match std::fs::read(p) {
            Ok(b) => return Contenu::Octets(b),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Contenu::Absent,
            Err(e) => {
                // 32, 33 : fichier ou zone verrouillés ; 5 : surtout un vrai refus, donc peu d'attente
                let max = if matches!(e.raw_os_error(), Some(32 | 33)) { attente } else { attente / 8 };
                if debut.elapsed() >= max {
                    return Contenu::Illisible(e);
                }
                std::thread::sleep(Duration::from_millis(15));
            }
        }
    }
}

/// JSON, en acceptant la marque UTF-8 du Bloc-notes et une virgule en trop avant `}` ou `]`.
fn json(octets: &[u8]) -> Option<Value> {
    let o = octets.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(octets);
    if let Ok(v) = serde_json::from_slice(o) {
        return Some(v);
    }
    let (mut net, mut texte, mut echap) = (Vec::with_capacity(o.len()), false, false);
    for (i, &c) in o.iter().enumerate() {
        if texte {
            (texte, echap) = (echap || c != b'"', !echap && c == b'\\');
        } else if c == b'"' {
            texte = true;
        } else if c == b',' && matches!(o[i + 1..].iter().find(|c| !c.is_ascii_whitespace()), Some(b'}' | b']')) {
            continue;
        }
        net.push(c);
    }
    serde_json::from_slice(&net).ok()
}

/// Valeur telle qu'elle sera écrite (par le texte : un `f32` garde ses décimales).
fn en_json<T: Serialize>(v: &T) -> Option<Value> {
    serde_json::from_str(&serde_json::to_string(v).ok()?).ok()
}

/// Copie `octets` dans `<fichier>.bad`, ou `.bad2`… `.bad9` : une copie précédente n'est jamais
/// remplacée (sauf la neuvième), et le même contenu n'est pas copié deux fois.
fn mettre_de_cote(p: &Path, octets: &[u8]) -> PathBuf {
    let mut c = PathBuf::new();
    for n in 1..=9 {
        let mut f = p.as_os_str().to_owned();
        f.push(if n == 1 { ".bad".into() } else { format!(".bad{n}") });
        c = PathBuf::from(f);
        match std::fs::read(&c) {
            Ok(b) if b == octets => return c,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => break,
            _ => {}
        }
    }
    let _ = crate::paths::write_atomic(&c, octets);
    c
}

/// Attente au plus pour un fichier pris par un autre programme. Rare, et bien moins grave que
/// démarrer sans les réglages de l'utilisateur.
const ATTENTE: Duration = Duration::from_millis(1500);

fn ouvrir<T: DeserializeOwned + Default>(p: &Path, vers_json: Option<fn(&T) -> Option<Value>>) -> (T, Lecture) {
    let s = suivi(p);
    let mut s = verrou(&s);
    let marque = marque(p);
    let mut n = Suivi { marque, restes: Some(restes_de::<T>), ..Default::default() };
    let (v, l) = match contenu(p, ATTENTE) {
        Contenu::Absent => (T::default(), Lecture::Absent),
        Contenu::Illisible(e) => {
            n.non_lu = true;
            (T::default(), Lecture::Illisible(e.to_string()))
        }
        Contenu::Octets(o) => match json(&o).and_then(|j| tolerant::<T>(&j).map(|t| (j, t))) {
            Some((j, (v, restes))) => {
                n.brut = Some(j);
                let r = refuses(&restes);
                (v, if r.is_empty() { Lecture::Lu } else { Lecture::Partiel(r) })
            }
            None => (T::default(), Lecture::Abime(mettre_de_cote(p, &o))),
        },
    };
    n.vue = vers_json.and_then(|f| f(&v));
    crate::paths::proteger(p, n.non_lu);
    *s = n;
    (v, l)
}

/// Enregistre `octets` (JSON de l'appli) en gardant ce qui, dans le fichier, n'est pas à elle.
fn ecrire(p: &Path, octets: &[u8]) -> Result<(), String> {
    let s = suivi(p);
    let mut s = verrou(&s);
    let Some(restes) = s.restes else {
        // fichier que ce module n'a jamais lu : simple écriture
        return crate::paths::write_atomic(p, octets);
    };
    let mien: Value = serde_json::from_slice(octets).map_err(|e| e.to_string())?;
    let (mut fin, mut brut) = (mien.clone(), mien.clone());
    let mut ancien = None;
    match contenu(p, ATTENTE / 3) {
        Contenu::Absent => {}
        Contenu::Illisible(e) => return Err(crate::tr!("lecture de {f} : {e}", f = p.display(), e = e)),
        Contenu::Octets(_) if s.non_lu => return Err(crate::tr!("le fichier était pris par un autre programme au démarrage ; relancez l'application").into()),
        Contenu::Octets(o) => {
            match json(&o) {
                Some(disque) => {
                    fin = fusion(s.vue.as_ref().map(Some), s.brut.as_ref(), fin, &disque);
                    s.a_relire |= !egal(&fin, &mien);
                    for r in restes(&disque) {
                        r.remettre(&mut fin, &mien, s.vue.as_ref(), &disque);
                        r.remettre(&mut brut, &mien, s.vue.as_ref(), &disque);
                    }
                }
                // abîmé depuis la lecture (modifié à la main) : gardé à côté
                None => a_dire().extend(Lecture::Abime(mettre_de_cote(p, &o)).message()),
            }
            ancien = Some(o);
        }
    }
    let texte;
    let ecrit = if fin == mien {
        octets
    } else {
        texte = serde_json::to_vec_pretty(&fin).map_err(|e| e.to_string())?;
        &texte
    };
    // même contenu : aucune écriture
    if ancien.as_deref() != Some(ecrit) {
        crate::paths::proteger(p, false);
        crate::paths::write_atomic(p, ecrit)?;
    }
    (s.non_lu, s.vue, s.brut, s.marque) = (false, Some(mien), Some(brut), marque(p));
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Lecture tolérante
// ---------------------------------------------------------------------------------------------

/// Un pas dans un contenu JSON.
#[derive(Clone, Debug, PartialEq)]
enum Pas {
    Cle(String),
    Rang(usize),
    /// L'unique valeur d'un objet `{"Variante": …}`.
    Variante,
}

/// Une valeur du fichier que `T` n'a pas prise.
#[derive(Clone, Debug, PartialEq)]
struct Reste {
    chemin: Vec<Pas>,
    /// Champ que `T` connaît, mais avec une valeur qu'il ne comprend pas.
    refuse: bool,
}

fn refuses(restes: &[Reste]) -> Vec<String> {
    let nom = |r: &Reste| {
        let pas = r.chemin.iter().filter_map(|p| match p {
            Pas::Cle(k) => Some(k.clone()),
            Pas::Rang(i) => Some((i + 1).to_string()),
            Pas::Variante => None,
        });
        pas.collect::<Vec<_>>().join(".")
    };
    restes.iter().filter(|r| r.refuse).map(nom).collect()
}

fn restes_de<T: DeserializeOwned>(v: &Value) -> Vec<Reste> {
    tolerant::<T>(v).map(|t| t.1).unwrap_or_default()
}

/// Lit `T` ; si une valeur ne convient pas, elle seule est écartée (il faut `#[serde(default)]`
/// sur les structures). `None` : rien à en tirer.
///
/// Les champs inconnus ne sont pas vus à travers `#[serde(flatten)]`, ni dans une énumération
/// étiquetée (`#[serde(tag = "…")]`) : ceux-là sont perdus à l'enregistrement.
fn tolerant<T: DeserializeOwned>(v: &Value) -> Option<(T, Vec<Reste>)> {
    let lire = |v: &Value| {
        let mut inconnus = Vec::new();
        let t: Result<T, _> = serde_ignored::deserialize(v, |c| inconnus.push(Reste { chemin: pas(&c), refuse: false }));
        t.ok().map(|t| (t, inconnus))
    };
    if let Some(r) = lire(v) {
        return Some(r);
    }
    let mut perdus = Vec::new();
    let repare = reparer(v, &mut Vec::new(), &|v| T::deserialize(v).is_ok(), &mut perdus)?;
    let (t, mut restes) = lire(&repare)?;
    // un rang du contenu réparé redevient celui du fichier
    for r in &mut restes {
        for i in 0..r.chemin.len() {
            let Pas::Rang(mut n) = r.chemin[i] else { continue };
            for p in &perdus {
                if p.len() == i + 1 && p[..i] == r.chemin[..i] && matches!(p[i], Pas::Rang(k) if k <= n) {
                    n += 1;
                }
            }
            r.chemin[i] = Pas::Rang(n);
        }
    }
    restes.extend(perdus.into_iter().map(|chemin| Reste { chemin, refuse: true }));
    Some((t, restes))
}

fn pas(c: &serde_ignored::Path) -> Vec<Pas> {
    use serde_ignored::Path as P;
    let (parent, p) = match c {
        P::Root => return Vec::new(),
        P::Seq { parent, index } => (parent, Some(Pas::Rang(*index))),
        P::Map { parent, key } => (parent, Some(Pas::Cle(key.clone()))),
        P::NewtypeVariant { parent } => (parent, Some(Pas::Variante)),
        P::Some { parent } | P::NewtypeStruct { parent } => (parent, None),
    };
    let mut v = pas(parent);
    v.extend(p);
    v
}

/// Plus grande partie de `v` acceptée par `ok` (qui remet la valeur essayée à sa place et relit le
/// tout). Chaque élément est essayé seul : un gros tableau ne coûte qu'une lecture par élément.
fn reparer(v: &Value, ici: &mut Vec<Pas>, ok: &dyn Fn(&Value) -> bool, perdus: &mut Vec<Vec<Pas>>) -> Option<Value> {
    if ok(v) {
        return Some(v.clone());
    }
    let mut essayer = |p: Pas, x: &Value, ok: &dyn Fn(&Value) -> bool, facultatif: bool| {
        ici.push(p);
        let n = perdus.len();
        let r = reparer(x, ici, ok, perdus);
        if r.is_none() {
            perdus.truncate(n);
            perdus.extend(facultatif.then(|| ici.clone()));
        }
        ici.pop();
        r
    };
    match v {
        Value::Array(a) if ok(&Value::Array(vec![])) => {
            let garde = a.iter().enumerate().filter_map(|(i, x)| essayer(Pas::Rang(i), x, &|x| ok(&Value::Array(vec![x.clone()])), true));
            Some(Value::Array(garde.collect()))
        }
        Value::Object(m) if ok(&Value::Object(Map::new())) => {
            let seul = |k: &String, x: &Value| Value::Object(Map::from_iter([(k.clone(), x.clone())]));
            let garde = m.iter().filter_map(|(k, x)| Some((k.clone(), essayer(Pas::Cle(k.clone()), x, &|x| ok(&seul(k, x)), true)?)));
            Some(Value::Object(garde.collect()))
        }
        // structure aux champs obligatoires : un seul champ peut être retiré ou réparé
        Value::Object(m) => m.iter().find_map(|(k, x)| {
            let avec = |x: Option<&Value>| {
                let mut m = m.clone();
                match x {
                    Some(x) => m.insert(k.clone(), x.clone()),
                    None => m.remove(k),
                };
                Value::Object(m)
            };
            let facultatif = ok(&avec(None));
            let r = essayer(Pas::Cle(k.clone()), x, &|x| ok(&avec(Some(x))), facultatif);
            r.map(|r| avec(Some(&r))).or_else(|| facultatif.then(|| avec(None)))
        }),
        _ => None,
    }
}

impl Reste {
    /// Remet la valeur du fichier (`disque`) dans `fin`, le contenu à écrire.
    fn remettre(&self, fin: &mut Value, mien: &Value, vue: Option<&Value>, disque: &Value) {
        let Some((dernier, parents)) = self.chemin.split_last() else { return };
        let (mut f, mut d) = (fin, disque);
        // la même place chez l'appli : maintenant, et à sa dernière lecture
        let (mut m, mut a) = (Some(mien), vue);
        for p in parents {
            m = m.and_then(|v| descendre(v, &meme_place(v, d, p)?));
            a = a.and_then(|v| descendre(v, &meme_place(v, d, p)?));
            let Some(rang) = meme_place(f, d, p) else { return };
            let (Some(f2), Some(d2)) = (descendre_mut(f, &rang), descendre(d, p)) else { return };
            (f, d) = (f2, d2);
        }
        let Some(valeur) = descendre(d, dernier) else { return };
        match (f, dernier) {
            (Value::Object(f), Pas::Cle(k)) => {
                let (m, a) = (m.and_then(|m| m.get(k)), a.map(|a| a.get(k)));
                // inconnu : absent chez l'appli ; refusé : l'appli n'y a pas touché
                let intact = match a {
                    Some(a) => a == m,
                    None => self.refuse || m.is_none(),
                };
                if intact {
                    f.insert(k.clone(), valeur.clone());
                }
            }
            (Value::Array(f), Pas::Rang(i)) if !f.contains(valeur) => f.insert((*i).min(f.len()), valeur.clone()),
            _ => {}
        }
    }
}

fn descendre<'a>(v: &'a Value, p: &Pas) -> Option<&'a Value> {
    match (v, p) {
        (Value::Object(m), Pas::Cle(k)) => m.get(k),
        (Value::Object(m), Pas::Variante) => m.values().next(),
        (Value::Array(a), Pas::Rang(i)) => a.get(*i),
        _ => None,
    }
}

fn descendre_mut<'a>(v: &'a mut Value, p: &Pas) -> Option<&'a mut Value> {
    match (v, p) {
        (Value::Object(m), Pas::Cle(k)) => m.get_mut(k),
        (Value::Object(m), Pas::Variante) => m.values_mut().next(),
        (Value::Array(a), Pas::Rang(i)) => a.get_mut(*i),
        _ => None,
    }
}

/// Le pas qui mène, dans `v`, à l'élément où mène `p` dans `disque` : les listes bougent (tâche
/// supprimée, déplacée), un élément se retrouve à son identifiant, sinon à son contenu.
fn meme_place(v: &Value, disque: &Value, p: &Pas) -> Option<Pas> {
    let (Pas::Rang(i), Value::Array(a), Value::Array(d)) = (p, v, disque) else { return Some(p.clone()) };
    let cherche = d.get(*i)?;
    let id = identifiant(cherche);
    let meme = |x: &Value| if id.is_some() { identifiant(x) == id } else { semblable(x, cherche) };
    a.iter().position(meme).or((id.is_none() && a.len() == d.len()).then_some(*i)).map(Pas::Rang)
}

fn identifiant(v: &Value) -> Option<&Value> {
    v.get("id")
}

// ---------------------------------------------------------------------------------------------
// Fusion
// ---------------------------------------------------------------------------------------------

/// Égalité qui ne distingue pas `1` et `1.0`.
fn egal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x == y || x.as_f64().zip(y.as_f64()).is_some_and(|(x, y)| (x - y).abs() <= x.abs().max(y.abs()) * 1e-6),
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(x, y)| egal(x, y)),
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, x)| y.get(k).is_some_and(|y| egal(x, y))),
        _ => a == b,
    }
}

/// Réunit ce que l'appli enregistre (`mien`) et ce qui est dans le fichier (`disque`). Chacun est
/// comparé à son propre passé : `vue`, ce que l'appli avait ; `brut`, ce que le fichier contenait
/// alors. Changé d'un seul côté : gardé. Des deux : l'appli gagne, sauf une liste de textes ou
/// d'objets, qui garde les changements des deux.
///
/// `vue` vaut `None` si on ne la connaît pas (après [`load`]) : un champ qui n'était pas dans le
/// fichier a pu garder sa valeur d'office, et c'est alors le fichier qui gagne.
fn fusion(vue: Option<Option<&Value>>, brut: Option<&Value>, mien: Value, disque: &Value) -> Value {
    let intact = |v: Option<Option<&Value>>, b: Option<&Value>, x: &Value| v.map_or(b.is_none_or(|b| egal(b, x)), |v| v.is_some_and(|v| egal(v, x)));
    if let (Value::Object(m), Value::Object(d)) = (&mien, disque) {
        let mut out = Map::new();
        for (k, x) in m {
            let (v, b) = (vue.map(|v| v.and_then(|v| v.get(k))), brut.and_then(|b| b.get(k)));
            match d.get(k) {
                Some(d) => _ = out.insert(k.clone(), fusion(v, b, x.clone(), d)),
                // retiré du fichier à la main
                None if b.is_some() && intact(v, b, x) => {}
                None => _ = out.insert(k.clone(), x.clone()),
            }
        }
        // ajouté à la main (ce qui y était déjà a été retiré par l'appli, ou lui est inconnu)
        out.extend(d.iter().filter(|(k, _)| !m.contains_key(*k) && brut.and_then(|b| b.get(*k)).is_none()).map(|(k, x)| (k.clone(), x.clone())));
        return Value::Object(out);
    }
    if brut.is_some_and(|b| egal(b, disque)) {
        return mien;
    }
    if intact(vue, brut, &mien) {
        return disque.clone();
    }
    match (vue.unwrap_or(brut), mien, disque) {
        (Some(Value::Array(b)), Value::Array(m), Value::Array(d)) if [b, &m, d].iter().all(|l| l.iter().all(|x| x.is_string() || x.is_object())) => Value::Array(reunir(b, vue.is_some(), &m, d)),
        (_, mien, _) => mien,
    }
}

/// La liste du fichier, avec les ajouts, les retraits et les changements de l'appli. `exacte` :
/// `base` est ce que l'appli avait, et non le fichier, où des champs peuvent manquer.
fn reunir(base: &[Value], exacte: bool, mien: &[Value], disque: &[Value]) -> Vec<Value> {
    // le même élément : même identifiant, sinon mêmes valeurs dans les champs communs
    let meme = |x: &Value, y: &Value| match (identifiant(x), identifiant(y)) {
        (Some(a), Some(b)) => a == b,
        _ => semblable(x, y),
    };
    let dans = |l: &[Value], x: &Value| l.iter().any(|y| meme(x, y));
    // changés ou ajoutés par l'appli
    let touches: Vec<&Value> = mien.iter().filter(|x| !base.iter().any(|y| if exacte { egal(x, y) } else { semblable(x, y) })).collect();
    let mut v: Vec<Value> = disque
        .iter()
        .filter(|x| !dans(base, x) || dans(mien, x))
        .map(|x| touches.iter().find(|y| meme(x, y)).map_or(x, |y| *y).clone())
        .collect();
    v.extend(touches.into_iter().filter(|x| !dans(disque, x)).cloned());
    v
}

/// Égaux, sans compter les champs que l'un des deux n'a pas.
fn semblable(x: &Value, y: &Value) -> bool {
    match (x, y) {
        (Value::Object(a), Value::Object(b)) => a.iter().all(|(k, x)| b.get(k).is_none_or(|y| egal(x, y))),
        _ => egal(x, y),
    }
}

/// Enregistrement différé : appelez `touch()` à chaque changement et `tick()` à chaque image ;
/// l'écriture a lieu sur un thread (l'interface ne bloque jamais). Deux réglages :
/// - [`Saver::new`]`(delay)` : au plus une écriture par `delay` après le premier changement ;
/// - [`Saver::debounced`]`(quiet, max_wait)` : **au fil de l'eau**. On écrit dès que les
///   changements s'arrêtent pendant `quiet` (ex. 300 ms), et au plus tard `max_wait` après le
///   premier changement non écrit (ex. 2 s), même si l'utilisateur ne s'arrête pas.
///
/// Une écriture ratée (fichier pris, disque plein) est réessayée après 5 s, puis de plus en plus
/// rarement ; l'erreur n'est dite qu'une fois ([`Saver::take_error`]).
///
/// À la fermeture de l'app, appeler `flush` : il écrit ce qui reste et attend l'écriture en
/// cours (sinon le thread pourrait être tué avant la fin et la dernière modification perdue).
pub struct Saver {
    /// Silence après le dernier changement avant d'écrire.
    quiet: Duration,
    /// Attente maximale après le premier changement non écrit.
    max_wait: Duration,
    /// (premier changement non écrit, dernier changement)
    dirty: Option<(Instant, Instant)>,
    writing: Option<std::thread::JoinHandle<Result<(), String>>>,
    /// Dernière erreur d'écriture, à montrer en toast (`take_error`).
    error: Option<String>,
    /// Écritures ratées d'affilée, et moment du prochain essai.
    echecs: u32,
    reprise: Option<Instant>,
}

impl Saver {
    /// Écrit `delay` après le premier changement (comportement d'avant la v0.1.6).
    pub fn new(delay: Duration) -> Self {
        Self::debounced(delay, delay)
    }

    /// Écrit au fil de l'eau : après `quiet` sans changement, ou au plus tard `max_wait` après
    /// le premier changement non écrit.
    pub fn debounced(quiet: Duration, max_wait: Duration) -> Self {
        Saver { quiet, max_wait: max_wait.max(quiet), dirty: None, writing: None, error: None, echecs: 0, reprise: None }
    }

    pub fn touch(&mut self) {
        let now = Instant::now();
        let first = self.dirty.map_or(now, |d| d.0);
        self.dirty = Some((first, now));
    }

    /// Temps restant avant l'écriture (`None` = rien à écrire, `Some(0)` = maintenant).
    fn due_in(&self, now: Instant) -> Option<Duration> {
        let (first, last) = self.dirty?;
        let a = (last + self.quiet).saturating_duration_since(now);
        let b = (first + self.max_wait).saturating_duration_since(now);
        let reprise = self.reprise.map_or(Duration::ZERO, |r| r.saturating_duration_since(now));
        Some(a.min(b).max(reprise))
    }
    /// Si l'échéance est passée, sérialise maintenant et écrit sur un thread. Renvoie le temps
    /// restant avant la prochaine échéance (à passer à `request_repaint_after`).
    pub fn tick<T: Serialize>(&mut self, app: &str, value: &T) -> Option<Duration> {
        if self.writing.as_ref().is_some_and(|h| h.is_finished()) {
            self.collect();
        }
        let left = self.due_in(Instant::now())?;
        if !left.is_zero() {
            return Some(left);
        }
        self.dirty = None;
        if let Ok(json) = serde_json::to_vec_pretty(value) {
            let p = path(app);
            // une écriture à la fois, dans l'ordre : on attend la précédente (déjà finie en pratique)
            self.collect();
            self.writing = Some(std::thread::spawn(move || ecrire(&p, &json)));
        }
        None
    }

    /// Écrit tout de suite ce qui reste à écrire et attend l'écriture en cours (fermeture).
    pub fn flush<T: Serialize>(&mut self, app: &str, value: &T) -> Result<(), String> {
        self.collect();
        if self.dirty.is_some() {
            save(app, value)?;
            (self.dirty, self.error, self.echecs, self.reprise) = (None, None, 0, None);
        }
        Ok(())
    }

    /// Erreur de la dernière écriture en arrière-plan (disque plein, droits…), une seule fois ;
    /// ou ce que [`load`] n'a pas pu dire (fichier illisible ou abîmé au démarrage).
    pub fn take_error(&mut self) -> Option<String> {
        if self.writing.as_ref().is_some_and(|h| h.is_finished()) {
            self.collect();
        }
        self.error.take().or_else(|| a_dire().pop())
    }

    /// Attend l'écriture en cours. Ratée : elle reste à faire.
    fn collect(&mut self) {
        let Some(h) = self.writing.take() else { return };
        let e = match h.join() {
            Ok(Ok(())) => {
                (self.echecs, self.reprise) = (0, None);
                return;
            }
            Ok(Err(e)) => e,
            Err(_) => crate::tr!("écriture des réglages interrompue").into(),
        };
        if self.echecs == 0 {
            self.error = Some(e);
        }
        let now = Instant::now();
        self.reprise = Some(now + Duration::from_secs((5 << self.echecs.min(6)).min(300)));
        self.echecs += 1;
        self.dirty.get_or_insert((now, now));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(serde::Serialize, serde::Deserialize, Default, PartialEq, Debug)]
    #[serde(default)]
    struct S {
        dark: bool,
        n: u32,
    }

    /// Au fil de l'eau : on attend la fin de la frappe (`quiet`), sans dépasser `max_wait`.
    #[test]
    fn ecriture_au_fil_de_l_eau() {
        use std::time::Duration as D;
        let mut s = Saver::debounced(D::from_millis(300), D::from_secs(2));
        let t0 = Instant::now();
        assert_eq!(s.due_in(t0), None);
        s.dirty = Some((t0, t0));
        assert_eq!(s.due_in(t0), Some(D::from_millis(300)));
        // frappe continue : chaque changement repousse, mais jamais au-delà de 2 s
        s.dirty = Some((t0, t0 + D::from_millis(1900)));
        assert_eq!(s.due_in(t0 + D::from_millis(1900)), Some(D::from_millis(100)));
        assert_eq!(s.due_in(t0 + D::from_millis(2000)), Some(D::ZERO));
        // comportement historique : `delay` après le premier changement
        let mut h = Saver::new(D::from_secs(1));
        h.dirty = Some((t0, t0 + D::from_millis(900)));
        assert_eq!(h.due_in(t0 + D::from_millis(900)), Some(D::from_millis(100)));
        // touch : le premier changement reste la référence de max_wait
        let mut t = Saver::debounced(D::from_millis(300), D::from_secs(2));
        t.touch();
        let first = t.dirty.unwrap().0;
        t.touch();
        assert_eq!(t.dirty.unwrap().0, first);
    }

    #[test]
    fn aller_retour_et_fichier_abime() {
        let dir = std::env::temp_dir().join(format!("socle-settings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir); // restes d'un passage interrompu (numéro réutilisé)
        let p = dir.join("settings.json");
        save_to(&p, &S { dark: true, n: 3 }).unwrap();
        assert_eq!(load_from::<S>(&p), S { dark: true, n: 3 });
        assert!(std::fs::read_dir(&dir).unwrap().flatten().all(|e| !e.file_name().to_string_lossy().ends_with(".tmp")), "aucun .tmp laissé");
        // écritures simultanées : jamais de fichier partiel ni d'erreur de renommage
        let hs: Vec<_> = (0..8).map(|i| { let p = p.clone(); std::thread::spawn(move || save_to(&p, &S { dark: false, n: i })) }).collect();
        for h in hs {
            h.join().unwrap().unwrap();
        }
        assert!(load_from::<S>(&p).n < 8);
        // erreur d'écriture remontée par flush (dossier parent = un fichier)
        let mut sv = Saver::new(Duration::ZERO);
        sv.touch();
        let bloque = dir.join("fichier");
        std::fs::write(&bloque, "x").unwrap();
        assert!(save_to(&bloque.join("settings.json"), &S::default()).is_err());
        // champ inconnu / manquant : tolérés
        std::fs::write(&p, r#"{"dark":true,"ancien":1}"#).unwrap();
        assert_eq!(load_from::<S>(&p), S { dark: true, n: 0 });
        // fichier abîmé : défaut + copie .bad
        std::fs::write(&p, "{pas du json").unwrap();
        assert_eq!(load_from::<S>(&p), S::default());
        assert!(dir.join("settings.json.bad").exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    // --- v0.8.0 : rien de ce qui est dans le fichier n'est perdu ---

    fn dossier(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("socle-reglages-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn texte(p: &Path) -> Value {
        serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap()
    }
    /// Fichier ouvert sans partage, comme par un antivirus.
    fn verrouiller(p: &Path) -> std::fs::File {
        use std::os::windows::fs::OpenOptionsExt;
        std::fs::OpenOptions::new().read(true).share_mode(0).open(p).unwrap()
    }

    #[derive(serde::Serialize, serde::Deserialize, Default, PartialEq, Debug, Clone)]
    enum Mode {
        #[default]
        Clair,
        Sombre,
        Image(Detail),
    }
    #[derive(serde::Serialize, serde::Deserialize, Default, PartialEq, Debug, Clone)]
    #[serde(default)]
    struct Detail {
        flou: f32,
        chemin: String,
    }
    #[derive(serde::Serialize, serde::Deserialize, Default, PartialEq, Debug, Clone)]
    #[serde(default)]
    struct Tache {
        id: u64,
        titre: String,
        mode: Mode,
    }
    /// Champs obligatoires, sans `#[serde(default)]`.
    #[derive(serde::Serialize, serde::Deserialize, PartialEq, Debug, Clone)]
    struct Stricte {
        nom: String,
        mode: Mode,
    }
    #[derive(serde::Serialize, serde::Deserialize, Default, PartialEq, Debug, Clone)]
    #[serde(default)]
    struct Reglages {
        langue: String,
        volume: f32,
        n: u32,
        mode: Mode,
        exclues: Vec<String>,
        taches: Vec<Tache>,
        strictes: Vec<Stricte>,
        raccourcis: Vec<(Mode, String)>,
        detail: Detail,
        #[serde(skip_serializing_if = "Option::is_none")]
        option: Option<u32>,
        #[serde(skip_serializing)]
        ancien: Option<bool>,
        #[serde(alias = "vieux_nom")]
        nouveau_nom: u32,
        poids: std::collections::BTreeMap<String, u32>,
    }

    /// Tasks S1 et D3, Ultimate D3 : un fichier verrouillé au démarrage n'est pas un fichier
    /// absent, et rien ne l'écrase ensuite, ni `save`, ni `Saver`, ni `write_atomic`.
    #[test]
    fn fichier_verrouille_jamais_ecrase() {
        let d = dossier("verrou");
        let p = d.join("settings.json");
        let avant = br#"{"langue":"fr","exclues":["a","b"]}"#;
        std::fs::write(&p, avant).unwrap();
        // tant que l'autre programme le tient
        let v = verrouiller(&p);
        let t = Instant::now();
        let s: Reglages = load_from(&p);
        assert!(t.elapsed() < Duration::from_secs(4), "attente bornée");
        assert_eq!(s, Reglages::default());
        assert!(save_to(&p, &s).is_err());
        drop(v);
        // lâché ensuite : toujours rien, l'appli n'a jamais eu ces réglages
        assert!(save_to(&p, &Reglages { n: 1, ..s.clone() }).is_err());
        assert!(crate::paths::write_atomic(&p, b"{}").unwrap_err().contains("settings.json"));
        assert_eq!(std::fs::read(&p).unwrap(), avant);
        assert!(!d.join("settings.json.bad").exists());
        // relu : l'appli retrouve les réglages, garde son changement, et peut écrire
        let mut s = Reglages { n: 1, ..Default::default() };
        assert!(relire_de(&p, &mut s));
        assert_eq!((s.langue.as_str(), s.n, s.exclues.len()), ("fr", 1, 2));
        save_to(&p, &s).unwrap();
        assert_eq!(texte(&p)["n"], 1);
        // l'appel qui dit ce qui se passe
        let v = verrouiller(&p);
        let (_, l) = lire_de::<Reglages>(&p);
        assert!(matches!(l, Lecture::Illisible(_)) && !l.sure() && l.message().is_some());
        drop(v);
        assert_eq!(lire_de::<Reglages>(&p).1, Lecture::Lu);
        assert_eq!(lire_de::<Reglages>(&d.join("absent.json")).1, Lecture::Absent);
        let _ = std::fs::remove_dir_all(d);
    }

    /// Un verrou bref (antivirus) ne se voit pas.
    #[test]
    fn verrou_bref_attendu() {
        let d = dossier("bref");
        let p = d.join("settings.json");
        std::fs::write(&p, br#"{"n":7}"#).unwrap();
        let (v, t) = (verrouiller(&p), Instant::now());
        let h = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            drop(v);
            t.elapsed()
        });
        let n = load_from::<Reglages>(&p).n;
        let duree = h.join().unwrap();
        // PC saturé : le verrou a pu durer plus longtemps que l'attente
        assert!(n == 7 || duree > ATTENTE / 2, "{n} après {duree:?}");
        let _ = std::fs::remove_dir_all(d);
    }

    /// Lookout D2, Launcher D11 : une valeur inconnue ne remet qu'elle à sa valeur d'office, et
    /// les champs d'une version plus récente survivent à l'enregistrement.
    #[test]
    fn version_plus_recente() {
        let d = dossier("recente");
        let p = d.join("settings.json");
        let json = r#"{
            "langue": "en", "mode": "Neon", "nouveau": {"a": [1, 2]}, "volume": "fort",
            "detail": {"flou": 0.5, "chemin": "x", "grain": 3},
            "raccourcis": [["Futur", "Ctrl+Z"], ["Sombre", "Ctrl+S"]],
            "taches": [{"id": 1, "titre": "un", "couleur": "rouge"}, {"id": 2, "titre": "deux", "mode": "Neon"}, {"id": 3, "titre": "trois", "couleur": "vert"}],
            "strictes": [{"nom": "a", "mode": "Neon"}, {"nom": "b", "mode": "Sombre", "plus": 1}]
        }"#;
        std::fs::write(&p, json).unwrap();
        let (mut s, l) = lire_de::<Reglages>(&p);
        assert_eq!((s.langue.as_str(), s.detail.flou, s.taches.len()), ("en", 0.5, 3));
        assert_eq!(s.raccourcis, [(Mode::Sombre, "Ctrl+S".to_string())]);
        assert_eq!(s.strictes.len(), 1);
        let Lecture::Partiel(v) = &l else { panic!("{l:?}") };
        for x in ["mode", "volume", "raccourcis.1", "taches.2.mode", "strictes.1"] {
            assert!(v.iter().any(|v| v == x), "{x} manque dans {v:?}");
        }
        assert!(l.sure());
        // l'appli change une chose, supprime la première tâche et enregistre
        s.langue = "fr".into();
        s.taches.remove(0);
        save_to(&p, &s).unwrap();
        let t = texte(&p);
        assert_eq!(t["langue"], "fr");
        assert_eq!((&t["mode"], &t["volume"]), (&Value::from("Neon"), &Value::from("fort")), "valeurs incomprises gardées");
        assert_eq!(t["nouveau"]["a"][1], 2, "champ inconnu gardé");
        assert_eq!(t["detail"]["grain"], 3);
        assert_eq!(t["raccourcis"][0][0], "Futur");
        assert_eq!(t["strictes"].as_array().unwrap().len(), 2);
        assert_eq!(t["strictes"][1]["plus"], 1);
        let taches = t["taches"].as_array().unwrap();
        assert_eq!(taches.len(), 2, "la tâche supprimée ne revient pas : {taches:?}");
        assert_eq!((&taches[0]["mode"], &taches[1]["couleur"]), (&Value::from("Neon"), &Value::from("vert")));
        // une fois choisie dans l'appli, la valeur incomprise est remplacée
        s.mode = Mode::Sombre;
        save_to(&p, &s).unwrap();
        assert_eq!((&texte(&p)["mode"], &texte(&p)["volume"]), (&Value::from("Sombre"), &Value::from("fort")));
        let _ = std::fs::remove_dir_all(d);
    }

    /// Les applis qui gardent `load` / `save` profitent de la même chose.
    #[test]
    fn anciens_appels() {
        let d = dossier("anciens");
        let p = d.join("settings.json");
        std::fs::write(&p, r#"{"langue":"en","mode":"Neon","inconnu":1,"ancien":true,"vieux_nom":5,"option":3,"n":2}"#).unwrap();
        let mut s: Reglages = load_from(&p);
        assert_eq!((s.langue.as_str(), s.ancien, s.nouveau_nom, s.option), ("en", Some(true), 5, Some(3)));
        s.n = 9;
        s.option = None;
        save_to(&p, &s).unwrap();
        let t = texte(&p);
        assert_eq!((&t["mode"], &t["inconnu"], &t["n"]), (&Value::from("Neon"), &Value::from(1), &Value::from(9)));
        assert!(t.get("ancien").is_none() && t.get("vieux_nom").is_none() && t.get("option").is_none(), "champs convertis ou vidés par l'appli : partis ({t})");
        assert_eq!(load_from::<Reglages>(&p).nouveau_nom, 5);
        let _ = std::fs::remove_dir_all(d);
    }

    /// Clip S3 et D19, Launcher D11 : le fichier modifié à la main pendant que l'appli tourne.
    #[test]
    fn modifie_a_la_main() {
        let d = dossier("main");
        let p = d.join("settings.json");
        std::fs::write(&p, r#"{"langue":"fr","n":1,"exclues":["a"],"poids":{"x":1}}"#).unwrap();
        let mut s: Reglages = load_from(&p);
        std::fs::write(&p, r#"{"langue":"fr","n":50,"exclues":["a","b"],"poids":{"x":1,"y":2},"volume":0.25,}"#).unwrap();
        // l'appli enregistre autre chose, deux fois : ses anciennes valeurs n'écrasent rien
        s.langue = "en".into();
        for _ in 0..2 {
            save_to(&p, &s).unwrap();
            let t = texte(&p);
            assert_eq!((&t["langue"], &t["n"], &t["exclues"][1], &t["poids"]["y"], &t["volume"]), (&"en".into(), &50.into(), &"b".into(), &2.into(), &0.25.into()));
        }
        // la même liste changée des deux côtés garde les deux ajouts
        s.exclues.push("c".into());
        save_to(&p, &s).unwrap();
        assert_eq!(texte(&p)["exclues"], serde_json::json!(["a", "b", "c"]));
        // relu par l'appli ; un changement pas encore enregistré survit, et s'enregistre
        s.nouveau_nom = 4;
        assert!(relire_de(&p, &mut s));
        assert_eq!((s.n, s.volume, s.exclues.len(), s.nouveau_nom, s.poids.len()), (50, 0.25, 3, 4, 2));
        assert!(!relire_de(&p, &mut s), "rien de neuf");
        save_to(&p, &s).unwrap();
        assert_eq!(texte(&p)["nouveau_nom"], 4);
        // et l'appli peut encore changer ce qui l'avait été à la main
        s.n = 1;
        save_to(&p, &s).unwrap();
        assert_eq!(texte(&p)["n"], 1);
        // fichier en cours de frappe (JSON incomplet) : l'appli garde les siens, la saisie est mise de côté
        std::fs::write(&p, "{\"n\": 3, ").unwrap();
        assert!(!relire_de(&p, &mut s));
        save_to(&p, &s).unwrap();
        assert_eq!(std::fs::read(d.join("settings.json.bad")).unwrap(), b"{\"n\": 3, ");
        let _ = std::fs::remove_dir_all(d);
    }

    /// La même liste changée à la main et dans l'appli : les changements des deux restent.
    #[test]
    fn listes_changees_des_deux_cotes() {
        let d = dossier("listes");
        let p = d.join("settings.json");
        let t = |id: u64, titre: &str| serde_json::json!({"id": id, "titre": titre});
        std::fs::write(&p, serde_json::json!({"taches": [t(1, "un"), t(2, "deux"), t(3, "trois")]}).to_string()).unwrap();
        for ancien in [true, false] {
            let mut s: Reglages = if ancien { load_from(&p) } else { lire_de(&p).0 };
            // à la main : 1 renommée, 4 ajoutée ; dans l'appli : 2 renommée, 3 supprimée, 5 ajoutée
            std::fs::write(&p, serde_json::json!({"taches": [t(1, "UN"), t(2, "deux"), t(3, "trois"), t(4, "quatre")]}).to_string()).unwrap();
            s.taches[1].titre = "DEUX".into();
            s.taches[2] = Tache { id: 5, titre: "cinq".into(), ..Default::default() };
            save_to(&p, &s).unwrap();
            let lu: Vec<String> = load_from::<Reglages>(&p).taches.iter().map(|t| format!("{}{}", t.id, t.titre)).collect();
            assert_eq!(lu, ["1UN", "2DEUX", "4quatre", "5cinq"], "ancien appel : {ancien}");
            std::fs::write(&p, serde_json::json!({"taches": [t(1, "un"), t(2, "deux"), t(3, "trois")]}).to_string()).unwrap();
        }
        let _ = std::fs::remove_dir_all(d);
    }

    /// Une copie `.bad` n'est jamais chassée par la suivante ; marque UTF-8 et virgule en trop lues.
    #[test]
    fn copies_abimees_gardees() {
        let d = dossier("bad");
        let p = d.join("settings.json");
        for (contenu, copie) in [("{un", "settings.json.bad"), ("{deux", "settings.json.bad2"), ("{un", "settings.json.bad")] {
            std::fs::write(&p, contenu).unwrap();
            assert_eq!(lire_de::<Reglages>(&p).1, Lecture::Abime(d.join(copie)));
            assert_eq!(std::fs::read(d.join(copie)).unwrap(), contenu.as_bytes());
        }
        std::fs::write(&p, "\u{feff}{\"n\":3,\"langue\":\"a,}\\\\\",\"exclues\":[\"x\", ],\n}").unwrap();
        let (s, l) = lire_de::<Reglages>(&p);
        assert_eq!((s.n, s.langue.as_str(), s.exclues.len(), l), (3, "a,}\\", 1, Lecture::Lu));
        assert_eq!(comprendre::<Reglages>(br#"{"n":4,"mode":"?"}"#).unwrap(), (Reglages { n: 4, ..Default::default() }, vec!["mode".to_string()]));
        let _ = std::fs::remove_dir_all(d);
    }

    /// Un gros fichier avec une seule valeur incomprise se lit vite, sans rien perdre.
    #[test]
    fn gros_fichier_repare_vite() {
        let mut s = Reglages { taches: (0..5000).map(|i| Tache { id: i, titre: format!("tâche {i}"), ..Default::default() }).collect(), ..Default::default() };
        let mut v = en_json(&s).unwrap();
        v["taches"][4321]["mode"] = "Neon".into();
        let t = Instant::now();
        let (lu, noms) = comprendre::<Reglages>(v.to_string().as_bytes()).unwrap();
        assert!(t.elapsed() < Duration::from_secs(3), "{:?}", t.elapsed());
        assert_eq!(noms, ["taches.4322.mode"]);
        s.taches[4321].mode = Mode::Clair;
        assert_eq!(lu, s);
    }

    /// Une écriture ratée est dite une fois, réessayée, et `flush` a le dernier mot.
    #[test]
    fn ecriture_ratee_reessayee() {
        let mut sv = Saver::new(Duration::ZERO);
        sv.writing = Some(std::thread::spawn(|| Err("disque plein".into())));
        sv.collect();
        assert_eq!(sv.error.take().as_deref(), Some("disque plein"));
        let att = sv.due_in(Instant::now()).expect("reste à faire");
        assert!(att > Duration::from_secs(3) && att <= Duration::from_secs(5), "{att:?}");
        sv.writing = Some(std::thread::spawn(|| Err("disque plein".into())));
        sv.collect();
        assert!(sv.error.is_none(), "dite une seule fois");
        assert!(sv.due_in(Instant::now()).unwrap() > Duration::from_secs(8));
    }
}
