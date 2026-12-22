//! # Socle
//!
//! Bibliothèque commune aux applis egui (`explorateur`, `lecteur-universel`, `vigie`, `tube`).
//! Elle est **compilée dans chaque exe** : aucune dépendance à l'exécution, chaque appli marche
//! seule. Chaque module est derrière une feature Cargo pour que chaque app n'embarque que ce
//! qu'elle utilise (voir `Cargo.toml` et `STACK.md`).
//!
//! | Module | Feature | Contenu |
//! |---|---|---|
//! | [`theme`] | `theme` | palettes crème / bleu nuit, 19 rôles, `apply`, polices, contraste, micro-animations ; avec `habillage` : fond d’image, verre, accent tiré de l’image, identité des applis, onglet Apparence |
//! | [`icons`] | `icons` | 108 icônes vectorielles (grille 24, trait 1,8) |
//! | [`keys`] | `keys` | raccourcis compatibles AZERTY (Ctrl+chiffre par la touche physique) |
//! | [`ui`] | `ui` | toasts, texte tronqué, segmenté, modale, recherche, autocomplétion, palette Ctrl+K |
//! | [`fuzzy`], [`autocomplete`] | `fuzzy` | recherche floue < 5 ms / 100 000 entrées, historique, Tab |
//! | [`images`] | `images`, `img-*` | décodage étendu, miniature rapide, cache disque, pool annulable |
//! | [`settings`] | `settings` | `%APPDATA%\<App>\settings.json`, écriture atomique |
//! | [`i18n`], [`tr!`] | toujours compilé | traduction : clé = texte français, une table `lang/<code>.txt` par langue |
//! | [`crash`] | `crash` | `crash.log` + signalement au lancement suivant |
//! | [`instance`] | `instance` | instance unique (mutex + tube nommé) |
//! | [`update`] | `update` | mise à jour depuis GitHub Releases |
//! | [`arret`] | `instance` ou `update` | arrêt de Windows : enregistrer et remettre en état avant la fin |
//! | [`testmode`] | `testmode` | mode test : fenêtre invisible à l'écran (opacité 0) sans focus, capture PrintWindow, focus egui forcé, priorité basse |
//! | [`paths`] | toujours compilé | dossiers `%APPDATA%` / `%LOCALAPPDATA%`, écriture atomique |
//! | [`voisines`] | toujours compilé | retrouver les autres applis de la suite, où que soit leur dossier |

#[cfg(feature = "theme")]
pub mod theme;

#[cfg(feature = "icons")]
pub mod icons;

#[cfg(feature = "keys")]
pub mod keys;

#[cfg(feature = "fuzzy")]
pub mod fuzzy;

#[cfg(feature = "fuzzy")]
pub mod autocomplete;

#[cfg(feature = "ui")]
pub mod ui;

#[cfg(feature = "images")]
pub mod images;

pub mod paths;

pub mod voisines;

pub mod i18n;

#[cfg(feature = "settings")]
pub mod settings;

#[cfg(feature = "crash")]
pub mod crash;

#[cfg(all(feature = "instance", windows))]
pub mod instance;

#[cfg(feature = "update")]
pub mod update;

#[cfg(all(feature = "update", windows))]
pub mod copper;

#[cfg(all(any(feature = "instance", feature = "update"), windows))]
pub mod arret;

/// `CREATE_NO_WINDOW` : aucun programme lancé n'ouvre de console.
#[cfg(all(feature = "update", windows))]
pub(crate) const SANS_CONSOLE: u32 = 0x0800_0000;

#[cfg(all(feature = "testmode", windows))]
pub mod testmode;

thread_local! {
    /// Vrai pendant un code dont les paniques sont rattrapées par le socle (`catch_unwind` du
    /// pool d'images) : le journal de plantage les note sans les signaler comme plantage.
    static PANIC_CAUGHT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Exécute `f` en marquant ses paniques comme rattrapées, puis les rattrape.
#[allow(dead_code)]
pub(crate) fn catch<R>(f: impl FnOnce() -> R) -> std::thread::Result<R> {
    PANIC_CAUGHT.with(|c| c.set(true));
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
    PANIC_CAUGHT.with(|c| c.set(false));
    r
}

#[allow(dead_code)]
pub(crate) fn panic_is_caught() -> bool {
    cfg!(panic = "unwind") && PANIC_CAUGHT.with(|c| c.get())
}

/// Une image d'essai, sans rien dessiner : egui exige que les textures rendues soient reprises.
#[cfg(all(test, feature = "theme"))]
pub(crate) fn image_d_essai(ctx: &egui::Context, entree: egui::RawInput, f: impl FnMut(&mut egui::Ui)) -> egui::FullOutput {
    let mut o = ctx.run_ui(entree, f);
    o.textures_delta.clear();
    o
}

/// Version du socle compilée dans l'exe (à afficher dans « À propos » pour repérer les apps
/// restées sur une ancienne version).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Jeton d'annulation partagé entre l'interface et un thread de travail.
/// Cloner = même jeton. `cancel()` est vu par tous les clones.
#[derive(Clone, Default, Debug)]
pub struct Cancel(std::sync::Arc<std::sync::atomic::AtomicBool>);

impl Cancel {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn cancel(&self) {
        self.0.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    pub fn is_cancelled(&self) -> bool {
        self.0.load(std::sync::atomic::Ordering::Relaxed)
    }
}
