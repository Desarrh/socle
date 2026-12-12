//! Traduction de l'interface. Le français est la langue source : **la clé est le texte français
//! lui-même**, et chaque autre langue est un fichier texte `lang/<code>.txt` compilé dans l'exe
//! (`include_str!`). Rien n'est lu à côté de l'exe.
//!
//! ```ignore
//! use socle::tr;
//! socle::i18n::init(&[("en", include_str!("../lang/en.txt"))], &settings.langue); // "" = Windows
//! ui.label(tr!("Nouveau dossier"));                          // &str, sans allocation
//! ui.label(tr!("{n} fichier|{n} fichiers", n = total));      // String, pluriel par `n`
//! ```
//!
//! Format d'un fichier de langue (UTF-8, une entrée par ligne, `#` = commentaire) :
//! ```text
//! @nom = English
//! Nouveau dossier = New folder
//! {n} fichier|{n} fichiers = {n} file|{n} files
//! ```
//! Un texte absent de la table reste en français. [`check`] vérifie un fichier dans les tests
//! et [`missing`] liste les textes du code source qui n'ont pas de traduction.

use std::collections::HashMap;
use std::fmt::Display;
use std::hash::{BuildHasherDefault, Hasher};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Tables du socle lui-même (aide F1, palette, champs, erreurs, textes communs).
const SOCLE: &[(&str, &str)] = &[("en", include_str!("../lang/en.txt"))];

struct Lang {
    code: &'static str,
    name: &'static str,
    map: HashMap<&'static str, &'static str, BuildHasherDefault<Fnv>>,
}

static LANGS: OnceLock<Vec<Lang>> = OnceLock::new();
/// Langue affichée : indice dans `LANGS`, 0 = français (aucune recherche).
static CUR: AtomicUsize = AtomicUsize::new(0);

/// FNV-1a : plus rapide que SipHash sur des textes courts, et les clés viennent de l'exe.
#[derive(Default)]
struct Fnv(u64);
impl Hasher for Fnv {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        let mut h = if self.0 == 0 { 0xcbf2_9ce4_8422_2325 } else { self.0 };
        for &b in bytes {
            h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3);
        }
        self.0 = h;
    }
}

fn parse(text: &'static str, lang: &mut Lang) {
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once(" = ") {
            if k == "@nom" {
                lang.name = v;
            } else {
                lang.map.insert(k, v);
            }
        }
    }
}

/// À appeler une fois au démarrage, avant la première image. `tables` = langues de l'app
/// (`("en", include_str!("../lang/en.txt"))`), qui complètent et priment sur celles du socle.
/// `choice` = code enregistré dans les réglages (`"en"`), ou `""` pour suivre Windows.
/// Les appels suivants ne changent que la langue.
pub fn init(tables: &[(&'static str, &'static str)], choice: &str) {
    LANGS.get_or_init(|| {
        let mut v = vec![Lang { code: "fr", name: "Français", map: HashMap::default() }];
        for &(code, text) in SOCLE.iter().chain(tables) {
            let i = match v.iter().position(|l| l.code == code) {
                Some(i) => i,
                None => {
                    v.push(Lang { code, name: code, map: HashMap::default() });
                    v.len() - 1
                }
            };
            parse(text, &mut v[i]);
        }
        v
    });
    set(choice);
}

/// Change la langue tout de suite (l'interface suit dès l'image suivante). `""` ou un code
/// inconnu = langue de Windows. Renvoie le code effectivement choisi.
pub fn set(choice: &str) -> &'static str {
    let Some(langs) = LANGS.get() else { return "fr" };
    let i = langs.iter().position(|l| l.code == choice).unwrap_or_else(|| {
        let sys = system();
        sys.iter()
            .find_map(|s| langs.iter().position(|l| l.code == s))
            .or_else(|| langs.iter().position(|l| l.code == "en"))
            .unwrap_or(0)
    });
    CUR.store(i, Ordering::Relaxed);
    langs[i].code
}

/// Code de la langue affichée (`"fr"`, `"en"`…).
pub fn current() -> &'static str {
    LANGS.get().map_or("fr", |l| l[CUR.load(Ordering::Relaxed)].code)
}

/// Langues disponibles : `(code, nom dans sa propre langue)`, le français d'abord.
pub fn languages() -> Vec<(&'static str, &'static str)> {
    LANGS.get().map_or(vec![("fr", "Français")], |l| l.iter().map(|l| (l.code, l.name)).collect())
}

/// Langues de l'utilisateur selon Windows, en minuscules et sans région, par ordre de préférence :
/// d'abord celle des formats régionaux (un Windows en anglais réglé sur `fr-FR` donne le
/// français), puis celle de l'interface de Windows.
pub fn system() -> Vec<String> {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetUserDefaultUILanguage() -> u16;
            fn GetUserDefaultLocaleName(name: *mut u16, len: i32) -> i32;
            fn LCIDToLocaleName(locale: u32, name: *mut u16, len: i32, flags: u32) -> i32;
        }
        fn lang(buf: &[u16], n: i32) -> String {
            let name = String::from_utf16_lossy(&buf[..(n.max(1) - 1) as usize]);
            name.split('-').next().unwrap_or("").to_lowercase()
        }
        let mut buf = [0u16; 85];
        // SAFETY : appels Win32 sans état ; `buf` est assez grand (LOCALE_NAME_MAX_LENGTH = 85).
        let n = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
        let formats = lang(&buf, n);
        // SAFETY : idem.
        let n = unsafe { LCIDToLocaleName(GetUserDefaultUILanguage() as u32, buf.as_mut_ptr(), buf.len() as i32, 0) };
        let ui = lang(&buf, n);
        vec![formats, ui]
    }
    #[cfg(not(windows))]
    {
        vec![std::env::var("LANG").unwrap_or_default().get(..2).unwrap_or("").to_lowercase()]
    }
}

/// Traduit `fr` dans la langue affichée, ou le renvoie tel quel s'il n'a pas de traduction.
/// En français : une lecture atomique, rien d'autre.
#[inline]
pub fn tr(fr: &str) -> &str {
    let i = CUR.load(Ordering::Relaxed);
    if i == 0 {
        return fr;
    }
    match LANGS.get() {
        Some(l) => l[i].map.get(fr).copied().unwrap_or(fr),
        None => fr,
    }
}

/// Remplace les `{nom}` par les valeurs. Si un argument s'appelle `n` et que le texte a des
/// formes `singulier|pluriel`, la forme est choisie selon `n` (français : 0 et 1 au singulier ;
/// autres langues : 1 seulement). Utilisé par `tr!` avec arguments.
pub fn fill(text: &str, args: &[(&str, &dyn Display)]) -> String {
    let vals: Vec<(&str, String)> = args.iter().map(|(k, v)| (*k, v.to_string())).collect();
    let mut text = text;
    if let Some((_, n)) = vals.iter().find(|(k, _)| *k == "n")
        && text.contains('|')
    {
        let n: f64 = n.trim().replace(['\u{a0}', '\u{202f}', ' '], "").replace(',', ".").parse().unwrap_or(2.0);
        let one = if current() == "fr" { n.abs() < 2.0 } else { n == 1.0 };
        let mut forms = text.split('|');
        let first = forms.next().unwrap_or("");
        text = if one { first } else { forms.next().unwrap_or(first) };
    }
    let mut out = String::with_capacity(text.len() + 16);
    let mut rest = text;
    while let Some(a) = rest.find('{') {
        out.push_str(&rest[..a]);
        let after = &rest[a + 1..];
        match after.find('}').and_then(|b| vals.iter().find(|(k, _)| *k == &after[..b]).map(|(_, v)| (b, v))) {
            Some((b, v)) => {
                out.push_str(v);
                rest = &after[b + 1..];
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// `tr!("texte")` → `&str` traduit ; `tr!("{n} fichier|{n} fichiers", n = 3)` → `String`.
#[macro_export]
macro_rules! tr {
    ($fr:expr $(,)?) => {
        $crate::i18n::tr($fr)
    };
    ($fr:expr, $($k:ident = $v:expr),+ $(,)?) => {
        $crate::i18n::fill($crate::i18n::tr($fr), &[$((stringify!($k), &$v as &dyn ::std::fmt::Display)),+])
    };
}

/// Traduit un raccourci affiché, touche par touche (« Ctrl+Maj+Suppr » → « Ctrl+Shift+Del »).
/// Les touches elles-mêmes ne changent pas. Les boutons de souris s'écrivent `Souris4`, `Souris5`
/// (« Mouse 4 », « Mouse 5 »).
pub fn keys(k: &str) -> String {
    if CUR.load(Ordering::Relaxed) == 0 {
        return k.to_string();
    }
    k.split('+')
        .map(|t| match t.strip_prefix("Souris").filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) {
            Some(n) => format!("{} {n}", tr("Souris")),
            None => tr(t).to_string(),
        })
        .collect::<Vec<_>>()
        .join("+")
}

/// Vérifie un fichier de langue (pour les tests de l'app) : chaque ligne a la forme
/// `français = traduction`, sans doublon, avec les mêmes `{arguments}` des deux côtés, le même
/// nombre de formes `|`, et `@nom` présent.
pub fn check(text: &str) -> Result<(), Vec<String>> {
    let args = |s: &str| {
        let mut v: Vec<String> = s.split('{').skip(1).filter_map(|x| x.split_once('}').map(|(a, _)| a.to_string())).collect();
        v.sort();
        v.dedup();
        v
    };
    let mut errs = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut name = false;
    for (no, line) in text.lines().enumerate() {
        let line = line.trim_end_matches('\r');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let no = no + 1;
        let Some((k, v)) = line.split_once(" = ") else {
            errs.push(format!("ligne {no} : pas de « = » : {line}"));
            continue;
        };
        if k == "@nom" {
            name = true;
            continue;
        }
        if v.trim().is_empty() || k != k.trim() || v != v.trim() {
            errs.push(format!("ligne {no} : espace en trop ou traduction vide : {line}"));
        }
        if !seen.insert(k) {
            errs.push(format!("ligne {no} : doublon : {k}"));
        }
        if args(k) != args(v) {
            errs.push(format!("ligne {no} : arguments différents : {line}"));
        }
        if k.matches('|').count() != v.matches('|').count() {
            errs.push(format!("ligne {no} : formes du pluriel différentes : {line}"));
        }
    }
    if !name {
        errs.push("« @nom = … » manquant".into());
    }
    if errs.is_empty() { Ok(()) } else { Err(errs) }
}

/// Textes passés à `tr!("…")` ou `tr("…")` dans les `.rs` de `dir` (récursif) et absents de
/// `table` comme de la table du socle : à appeler dans un test de l'app pour ne rien oublier. Seuls les littéraux simples
/// sur une ligne (sans `\"` ni `\n`) sont vus, hors commentaires et hors `#[cfg(test)]` ; un
/// texte passé par une variable doit être vérifié à la main.
pub fn missing(dir: &std::path::Path, table: &str) -> Vec<String> {
    // les textes du socle (`i18n::txt`, noms de touches…) comptent comme traduits
    let known: std::collections::HashSet<&str> =
        SOCLE.iter().map(|t| t.1).chain([table]).flat_map(|t| t.lines()).filter_map(|l| l.trim_end_matches('\r').split_once(" = ").map(|(k, _)| k)).collect();
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "rs")
                && let Ok(src) = std::fs::read_to_string(&p)
            {
                // ni les tests (textes factices) ni les commentaires
                let code = src.split("#[cfg(test)]").next().unwrap_or("");
                for line in code.lines().filter(|l| !l.trim_start().starts_with("//")) {
                    for pat in ["tr!(\"", "tr(\""] {
                        for (i, _) in line.match_indices(pat) {
                            // `ptr(`, `attr(`… ne comptent pas
                            if line[..i].ends_with(|c: char| c.is_alphanumeric() || c == '_') {
                                continue;
                            }
                            let s = &line[i + pat.len()..];
                            let Some(end) = s.find('"') else { continue };
                            let k = &s[..end];
                            if !k.contains('\\') && !known.contains(k) && !out.iter().any(|x| x == k) {
                                out.push(k.to_string());
                            }
                        }
                    }
                }
            }
        }
    }
    out.sort();
    out
}

// ---------------------------------------------------------------------------------------------
// Réglage et palette (feature `ui`)
// ---------------------------------------------------------------------------------------------

/// Préfixe des ids des commandes de langue dans la palette.
pub const COMMAND: &str = "socle.langue.";

/// Commandes Ctrl+K « Langue : English », une par langue autre que l'actuelle.
#[cfg(feature = "ui")]
pub fn commands() -> Vec<crate::ui::Command> {
    let cur = current();
    languages()
        .into_iter()
        .filter(|(c, _)| *c != cur)
        .map(|(c, name)| crate::ui::Command::new(format!("{COMMAND}{c}"), tr!("Langue : {nom}", nom = name)).group(tr("Affichage")))
        .collect()
}

/// Si `id` est une commande de langue, change de langue et renvoie le code à enregistrer dans
/// les réglages.
pub fn run_command(id: &str) -> Option<&'static str> {
    id.strip_prefix(COMMAND).map(set)
}

/// Liste déroulante « Langue » pour les réglages. `choice` = code enregistré (`""` = Windows).
/// Change la langue tout de suite et renvoie `true` si le choix a changé (à enregistrer).
#[cfg(feature = "ui")]
pub fn setting(ui: &mut egui::Ui, choice: &mut String) -> bool {
    let auto = tr("Automatique (Windows)");
    let langs = languages();
    let shown = if choice.is_empty() { auto } else { langs.iter().find(|(c, _)| c == choice).map_or(auto, |l| l.1) };
    let mut changed = false;
    egui::ComboBox::from_id_salt("socle-langue").selected_text(shown).show_ui(ui, |ui| {
        changed |= ui.selectable_value(choice, String::new(), auto).changed();
        for (c, name) in &langs {
            changed |= ui.selectable_value(choice, c.to_string(), *name).changed();
        }
    });
    if changed {
        set(choice);
    }
    changed
}

/// Textes communs aux apps, déjà traduits par le socle : `tr!(i18n::txt::INSTALLER)`.
/// « Annuler » n'y est pas : bouton (Cancel) ou action (Undo), le sens dépend de l'app.
pub mod txt {
    pub const A_PROPOS: &str = "À propos";
    pub const REGLAGES: &str = "Réglages";
    pub const LANGUE: &str = "Langue";
    pub const AUTO: &str = "Automatique (Windows)";
    pub const AFFICHAGE: &str = "Affichage";
    /// `v` = version de l'app, `s` = `socle::VERSION`.
    pub const VERSIONS: &str = "{app} {v} · socle {s}";
    /// `v` = tag de la release.
    pub const MAJ_DISPO: &str = "Mise à jour {v} disponible";
    pub const INSTALLER: &str = "Installer";
    pub const MAJ_INFOBULLE: &str = "Télécharge la nouvelle version depuis GitHub, remplace l'app et la relance";
    pub const MAJ_EN_COURS: &str = "Installation de la mise à jour…";
    pub const MAJ_VERIF: &str = "Recherche de mises à jour…";
    pub const MAJ_AUCUNE: &str = "L'app est à jour";
    pub const MAJ_IMPOSSIBLE: &str = "Mise à jour impossible : {e}";
    pub const MAJ_FAITE: &str = "Mise à jour installée : version {v}";
    pub const RETOUR_ARRIERE: &str = "La nouvelle version n'a pas démarré correctement : retour à la version précédente";
    pub const REGLAGES_ERREUR: &str = "Réglages non enregistrés : {e}";
    pub const OUVRIR_JOURNAL: &str = "Ouvrir le journal";
    pub const COPIE: &str = "Copié dans le presse-papiers";
    pub const OK: &str = "OK";
    pub const FERMER: &str = "Fermer";
}

#[cfg(test)]
mod tests {
    use super::*;

    const EN: &str = "@nom = English\n# commentaire\nNouveau dossier = New folder\n{n} fichier|{n} fichiers = {n} file|{n} files\nCopier {a} vers {b} = Copy {a} to {b}\n";

    #[test]
    fn traduction_arguments_pluriel_et_bascule() {
        init(&[("en", EN)], "fr");
        assert_eq!(tr!("Nouveau dossier"), "Nouveau dossier");
        assert_eq!(tr!("{n} fichier|{n} fichiers", n = 0), "0 fichier");
        assert_eq!(tr!("{n} fichier|{n} fichiers", n = 1), "1 fichier");
        assert_eq!(tr!("{n} fichier|{n} fichiers", n = 2), "2 fichiers");
        set("en");
        assert_eq!(keys("Ctrl+Maj+S"), "Ctrl+Shift+S");
        assert_eq!(keys("Ctrl+Souris5"), "Ctrl+Mouse 5");
        assert_eq!(current(), "en");
        assert_eq!(tr!("Nouveau dossier"), "New folder");
        assert_eq!(tr!("Pas traduit"), "Pas traduit");
        assert_eq!(tr!("{n} fichier|{n} fichiers", n = 0), "0 files");
        assert_eq!(tr!("{n} fichier|{n} fichiers", n = 1), "1 file");
        assert_eq!(tr!("{n} fichier|{n} fichiers", n = 1.5), "1.5 files");
        assert_eq!(tr!("Copier {a} vers {b}", b = "D:", a = "C:"), "Copy C: to D:");
        assert_eq!(tr!("Mise à jour impossible : {e}", e = "x"), "Couldn't update: x", "table du socle");
        assert_eq!(keys("Ctrl+Maj+Suppr"), "Ctrl+Shift+Del");
        assert_eq!(fill("{inconnu} {", &[]), "{inconnu} {");
        assert_eq!(run_command("socle.langue.fr"), Some("fr"));
        assert_eq!(tr!("Nouveau dossier"), "Nouveau dossier");
        assert!(languages().contains(&("en", "English")));
        set("fr");
    }

    #[test]
    fn langue_de_windows() {
        for s in system() {
            assert!(s.len() >= 2 && s.chars().all(|c| c.is_ascii_lowercase()), "{s:?}");
        }
    }

    #[test]
    fn table_du_socle_valide_et_complete() {
        for (_, t) in SOCLE {
            check(t).unwrap_or_else(|e| panic!("{e:#?}"));
        }
        assert!(check("a = b\nx\na = c\n{n} x = y\n").unwrap_err().len() >= 4);
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let manque = missing(&dir, SOCLE[0].1);
        assert!(manque.is_empty(), "textes du socle sans traduction : {manque:#?}");
        let consts = [
            txt::A_PROPOS, txt::REGLAGES, txt::LANGUE, txt::AUTO, txt::AFFICHAGE, txt::VERSIONS, txt::MAJ_DISPO, txt::INSTALLER, txt::MAJ_INFOBULLE, txt::MAJ_EN_COURS,
            txt::MAJ_VERIF, txt::MAJ_AUCUNE, txt::MAJ_IMPOSSIBLE, txt::MAJ_FAITE, txt::RETOUR_ARRIERE, txt::REGLAGES_ERREUR, txt::OUVRIR_JOURNAL, txt::COPIE,
            txt::OK, txt::FERMER,
        ];
        for k in consts {
            assert!(SOCLE[0].1.lines().any(|l| l.starts_with(&format!("{k} = "))), "txt sans traduction : {k}");
        }
    }
}
