# Migration vers le socle

Guide court pour la session de chaque app. **Le socle ne modifie aucune app** : chacune migre à son rythme, et peut le faire par morceaux (thème d'abord, le reste ensuite).

## 0. Comment dépendre du socle (adopté)

`explorateur` et `lecteur-universel` sont publics, avec une CI GitHub : une dépendance `path = "../socle"` ferait échouer leur build CI, car le dossier n'existe pas sur le runner.

**Option recommandée : dépôt public `Desarrh/socle` + dépendance git épinglée par tag.**

```toml
# Cargo.toml de l'app
socle = { git = "https://github.com/Desarrh/socle", tag = "v0.1.7", default-features = false, features = ["ui", "settings", "crash", "instance"] }
```

Pour développer le socle et une app en même temps, sans toucher au `Cargo.toml` ni à la CI, chaque app ajoute un fichier **non versionné** `.cargo/config.toml` (à mettre dans `.gitignore`) :

```toml
[patch."https://github.com/Desarrh/socle"]
socle = { path = "../socle" }
```

En local, Cargo prend `C:\Dev\socle`. En CI, il prend le tag. Une montée de version reste un changement explicite (`tag = "v0.2.0"`) : une app ne casse jamais à cause d'un changement du socle qu'elle n'a pas choisi.

Alternatives écartées :
- **`path` seul** : casse la CI des dépôts publics.
- **Copier le code (subtree, vendoring)** : on retrouve les copies qui divergent, ce que le socle doit justement supprimer.
- **crates.io** : publication publique et versions immuables, c'est lourd pour une crate interne.
- **Dépôt privé** : la CI des dépôts publics n'y aurait pas accès sans jeton.

Fait le 20/11 : dépôt public https://github.com/Desarrh/socle (GPL-3.0-or-later), tags `v0.1.0`, `v0.1.1` (mode test), `v0.1.2` (mode test corrigé : invisible à l'écran au lieu de hors écran), `v0.1.3` (polices facultatives, `Palette::open_with`), `v0.1.4` (corrections du lecteur et de l'audit, voir « Changements de la v0.1.4 »), `v0.1.5` (revue de la documentation et petits correctifs, voir « Changements de la v0.1.5 »), `v0.1.6` (essai et retour arrière des mises à jour, réglages au fil de l'eau), `v0.1.7` (traduction français / anglais, voir « Changements de la v0.1.7 »), `v0.1.8` (langue par défaut), `v0.2.0` (habillage, voir « Changements de la v0.2.0 »), `v0.2.1` (thème Sombre / Clair / Comme Windows), …, `v0.4.0` (thème Personnalisé, mémoire des fonds), `v0.4.1` (noms de touches anglais : souris, verrouillages, Impr), `v0.5.0` (applis renommées : migration des données, identités anglaises). Chaque nouvelle version = un nouveau tag ; une app ne change de version qu'en modifiant son `tag = "…"`.

## Polices (toutes les apps, v0.1.3)

`socle::theme::install_fonts(ctx)` charge Segoe UI, Consolas et Segoe UI Symbol (+4,1 Mo de RAM), **sans gras ni emoji**. Pour plus, `install_fonts_with(ctx, FontOptions { bold: true, emoji: false, symbols: true })` :

- `bold` (+1,0 Mo) : vrai Segoe UI Bold pour `theme::bold()`. Sans lui, la famille `bold` existe toujours, mais en poids normal, et rien ne casse.
- `emoji` (+12,1 Mo) : seulement si l'app affiche des emoji qu'elle ne contrôle pas (titres, noms de fichiers). Sans lui, un emoji s'affiche comme un carré vide.

Conseil : explorateur et Vigie en défaut, lecteur avec `bold` (titres Word), Tube avec `bold`. Pour Tube, `emoji` seulement si les titres YouTube avec emoji sont jugés importants (12 Mo).

## 1. Explorateur

Features : `["ui", "images", "img-svg", "img-wic", "settings", "crash", "instance", "update", "testmode"]` (+ `img-exr` / `img-jxl` si voulu).

| Avant | Après |
|---|---|
| `src/theme.rs` | supprimer ; `use socle::theme` (identique ; `install_fonts` charge les mêmes polices qu'avant) |
| emoji de `fsx::icon_for` (📁 📄 🖼 📝 🎵 🎞 📦 ⚙ 📕) | `Icon::for_extension(&e.ext)` (et `Icon::Folder` pour un dossier) + `icons::paint(painter, rect, icon, couleur)` |
| barre d'outils ← → ↑ ⟳ 🔍 ⤵ ▦ ☰ ☀ 🌙 ⋯ ⎇ 📌 🖴 ▲▼ | `Icon::ArrowLeft/ArrowRight/ArrowUp/Refresh/Search/SearchDeep/Grid/ListView/Sun/Moon/More/Git/Pin/Drive/ChevronUp/ChevronDown` avec `icons::button(ui, icon, 32.0, Look::tool(&pal), "infobulle")` |
| Ctrl+1/2 impossibles en AZERTY | `socle::keys::consume(ctx, Modifiers::COMMAND, Key::Num1)` : touche physique, ça marche |
| `fsx::fuzzy_score` | `socle::fuzzy::score` ou, mieux, un `fuzzy::Index` construit une fois par dossier (accents, initiales, fautes en plus) |
| `trunc`, `paint_text_left/right`, `blend`, `ago` dans `ui.rs` | `socle::ui::{trunc, paint_text_left, paint_text_right, ago}`, `socle::theme::blend` |
| sélecteur Bureau / Dev | `socle::ui::segmented(ui, &pal, &mut idx, &[(Some(Icon::Grid), "Bureau"), (Some(Icon::Code), "Dev")])` |
| fond assombri de Ctrl+P / plein écran | `socle::ui::modal(...)` (Échap et clic à côté renvoient `close`) |
| filtre, barre d'adresse (QoL E4 / T4) | `socle::ui::autocomplete_field` + un `Autocomplete` par champ (candidats = sous-dossiers déjà chargés, historique dans `Settings`) |
| pas de Ctrl+K | `socle::ui::Palette` : `handle_shortcut` + `show` → id de commande → `Action`. **Ctrl+P reste « Aller à »** |
| `thumbs.rs` : `decode` Rust + fournisseur Windows | garder le fournisseur Windows (vidéos, PDF, Office) en dernier recours ; avant lui `socle::images::thumbnail_cached(&DiskCache::for_app("Explorateur"), path, taille, &cancel)`. Ou remplacer le pool maison par `socle::images::Pool` (LIFO + annulation au changement de dossier) |
| `winx::single` (inbox de fichiers sondée toutes les 250 ms) | `socle::instance::start("Explorateur", &args)` : plus de sondage, transmission < 1 ms. Supprimer `inbox\` et le thread de 250 ms |
| `updater.rs` | `socle::update::Updater { repo: "Desarrh/explorateur", current: env!("CARGO_PKG_VERSION"), asset_suffix: "windows-x64.zip", exe_name: None }`. `cleanup_old()` supprime aussi l'ancien `Explorateur.old`, `is_after_update()` reconnaît `--after-update` **et** `--apres-maj` |
| `install_crash_log` | `socle::crash::install("Explorateur", env!("CARGO_PKG_VERSION"))` puis, au lancement, `socle::crash::pending("Explorateur")` → toast |
| `Settings::save` (atomique) | `socle::settings::save("Explorateur", &s)` ; garder `#[serde(default)]` |

`windows` : l'explorateur est passé en 0.62, comme le lecteur, Tube et `img-wic` : une seule version est embarquée.

## 2. Lecteur universel

Features : `["ui", "images", "img-exr", "img-svg", "img-jxl", "img-wic", "settings", "crash", "instance", "update", "testmode"]`.

| Avant | Après |
|---|---|
| `src/theme.rs` | `socle::theme` ; garder le gras des titres Word avec `install_fonts_with(ctx, FontOptions { bold: true, ..Default::default() })` (+1 Mo). Ajouter `emoji: true` seulement si on veut voir les emoji dans les documents (+12 Mo) |
| `src/icons.rs` | `socle::icons` : mêmes noms (`Icon::Play`… `Icon::Clean`), même dessin, mêmes `button` / `wide` (ce dernier prend `&socle::theme::Palette`) |
| `src/wic.rs` + `open_any` | `socle::images::decode(path, &cancel)` : `image` d'abord, puis PSD, RAW, SVG, EXR, JXL en Rust, et WIC en repli. Les messages « installez l'extension HEIF / AV1 / RAW » sont conservés. `encode_heic` reste dans le lecteur (sert aux tests) |
| `ui.add_space(26.0)` après `autocomplete_field` / `search_field` (v0.1.4) | à retirer : le curseur ne recule plus dans le cadre du champ |
| `kind::ALL_EXTS` pour les images | compléter avec `socle::images::extensions()` (psd, psb, exr, svg, jxl, qoi, tga, hdr…) |
| `winx::forward_to_running` / `serve` (tube nommé) | `socle::instance::start("Lecteur", &args)` / `.listen(...)` : même principe, plus un mutex contre la course au démarrage. Le nom du tube change : une ancienne version ouverte ne recevra pas les fichiers d'une nouvelle (une seule fois, après la mise à jour) |
| `update.rs` | `socle::update::Updater { repo: "Desarrh/lecteur-universel", asset_suffix: "windows-x64.zip", exe_name: Some("lecteur-universel.exe"), .. }` ; `install` renvoie l'exe, puis `relaunch` |
| pas de Ctrl+K (T5) | `socle::ui::Palette` + `help_window` (F1) |
| pas de J/L | sans rapport avec le socle (convention média) ; lire les touches avec `socle::keys` pour les chiffres |

## 3. Vigie

Features : `["ui", "settings", "crash", "instance", "testmode"]`.

| Avant | Après |
|---|---|
| `src/theme.rs` (CRLF, `#![allow(dead_code)]`) | `socle::theme` |
| emoji ⏸ ⏻ ⏾ ⊘ 🎮 🐳 👻 📈 🛡 🧹 ⚙ ☀ 🌙 🔍 ⋯ ▸ ▾ ▲▼ 📁 📷 🔊 🌳 ⟳ | `Icon::Pause/Power/Sleep/Block/Gamepad/Container/Ghost/Chart/Shield/Broom/Settings/Sun/Moon/Search/More/ChevronRight/ChevronDown/ChevronUp/Folder/Camera/Volume/Tree/Refresh` ; aussi `Cpu`, `Memory`, `Bolt` pour les graphiques |
| palette maison (`Palette2`, Ctrl+K / Ctrl+P) | `socle::ui::Palette` ; pour V1 « tuer par port », lire `palette.query()` (`:3000`) et ajouter une commande dynamique avant `show`. Ouvrir directement sur `:` avec `palette.open_with(":")` (v0.1.3) |
| `already_running` (mutex + FindWindow) | `socle::instance::start("Vigie", &args)` pour la fenêtre. Ne pas l'appeler en mode sans fenêtre (`--avant-jeu` / `--apres-jeu`) ni après une élévation (même contournement qu'aujourd'hui) |
| `install_crash_log` | `socle::crash::install("Vigie", ...)`. Marche avec `panic = "abort"` |
| Ctrl+1–4 cassés en AZERTY | `socle::keys::consume_ctrl_digit(ctx)` (ou `keys::consume(ctx, Modifiers::COMMAND, Key::Num1)`) : touche physique pour les chiffres |

## 4. Tube

Features : `["ui", "settings", "crash", "instance", "testmode"]` (+ `images` si les miniatures passent par le cache disque du socle).

| Avant | Après |
|---|---|
| `src/theme.rs` | `socle::theme` ; `FontOptions { bold: true, .. }` si Tube utilise du gras, et `emoji: true` seulement pour les titres avec emoji (+12 Mo) |
| `src/icons.rs` (`Ic`) | `socle::icons::Icon`. Correspondance : `Full` → `Fullscreen`, `ExitFull` → `Unfullscreen`, `Vol(n)` → `VolumeLevel(n)`, `Gear` → `Settings`, `List` → `Playlist`. Les autres gardent leur nom. Les icônes reprises de Tube sont ~18 % plus grandes qu'avant pour s'aligner sur la grille 24 : passer un rectangle plus petit si besoin |
| `Play/Pause/Close/Sun/Moon/Plus/Mute` | ce sont maintenant les dessins du lecteur (légères différences) |
| `already_running` (mutex + EnumWindows) | `socle::instance::start("Tube", &args)` : permet enfin `Tube.exe "recherche"` depuis Ultimate (intégration « Guide ») |
| réglages dans `%LOCALAPPDATA%\Tube` | la convention est `%APPDATA%\Tube\settings.json` : `socle::settings::load("Tube")`, en reprenant l'ancien fichier une fois s'il existe. Cookies, outils et cache restent dans `%LOCALAPPDATA%\Tube` (`socle::paths::cache_dir("Tube")`) |
| correctif AZERTY de `handle_keys` (touche physique des chiffres) | `socle::keys::pressed(ctx)` fait la même chose (même règle, reprise de Tube) |
| `smtc.rs` (panneau média Windows) | reste dans Tube pour l'instant ; candidat pour une feature `smtc` du socle quand le lecteur fera T7 |
| Y4 recherche locale dans l'historique | `socle::fuzzy::Index` sur les titres, ou `ui::autocomplete_field` |

## 5. Mode test (règle n° 0, toutes les apps)

Pendant les tests, l'utilisateur doit pouvoir se servir de son PC comme si de rien n'était. Feature `testmode` (`socle::testmode`) :

| Besoin | Outil |
|---|---|
| savoir si on est en test | `testmode::enabled()` : `--test-hors-ecran` ou `SOCLE_TEST=1` |
| fenêtre qui ne dérange pas | créer la fenêtre **invisible et sans focus** (`with_visible(false)`, `with_active(false)`), puis `testmode::hide(hwnd)` juste après la création. La fenêtre reste à l'écran mais à opacité 0, traversée par la souris, sans activation, hors de la barre des tâches et tout au fond de la pile. Elle continue à se dessiner normalement, et le focus de l'utilisateur ne bouge pas (vérifié) |
| **ne pas** placer la fenêtre hors écran | À (-32000, -32000), Windows ne demande plus de dessin : l'app se fige et la capture sort blanche (85 % de blanc mesuré en v0.1.1). `hide_offscreen` et `OFFSCREEN` ont été supprimées en v0.1.4 |
| capture d'écran de l'app | `testmode::capture(hwnd)` → `(largeur, hauteur, RGBA)` par `PrintWindow`, interface et vidéo comprises, sans toucher à l'écran |
| focus inchangé | `testmode::foreground()` avant et après le test |
| champs qui gardent le focus (v0.1.4) | `testmode::prepare_input(&mut raw)` juste après `take_egui_input`. Une fenêtre `hide` n'est jamais au premier plan : egui reçoit `focused = false` et `has_focus()` reste faux. En mode test, on force `focused = true` |
| capture de l'interface seule | préférer le rendu **sans fenêtre** : egui + rendu CPU dans un tampon, puis PNG. Voir `capture()` dans `examples/demo.rs` (`--capture <dossier>`) |
| ne pas ralentir le PC | `testmode::low_priority()` au début d'un test ; lancer les compilations en priorité basse (`start /low cargo …` ou `Start-Process -Priority BelowNormal`) |
| instance unique pendant un test | utiliser un nom d'app de test (`socle::instance::start("MonAppTest123", …)`) pour ne jamais écrire dans l'instance ouverte de l'utilisateur |

Le socle ne fournit volontairement **aucune entrée simulée** (souris, clavier). Les événements se passent directement à egui (`RawInput.events`), comme dans la démo.

En mode test, pas de son ni de notification, et aucun réglage de l'utilisateur modifié : pointer les réglages vers un dossier temporaire (`socle::settings::save_to`).

## 6. Lancement depuis une app empaquetée MSIX : fichiers invisibles

Un processus lancé depuis une app empaquetée MSIX (par exemple un outil de développement installé depuis le Microsoft Store qui lance `cargo run` ou des tests) tourne dans le conteneur MSIX de cette app. Les **nouveaux** fichiers qu'il crée sous `%APPDATA%` ou `%LOCALAPPDATA%` sont redirigés vers `%LOCALAPPDATA%\Packages\<paquet>\LocalCache\…`, invisibles pour l'utilisateur et pour ses apps lancées normalement. Les fichiers qui existaient déjà sont lus et modifiés à leur vraie place.

- **Tests** : écrire réglages, caches et captures sous `C:\Dev\<app>\…` ou `%TEMP%`, avec des chemins explicites (`socle::settings::save_to`, `DiskCache { dir }`), jamais via `settings::save("App")` ou `DiskCache::for_app`.
- **Relancer une app pour l'utilisateur** depuis un tel outil : passer par `explorer.exe "C:\…\App.exe"`, qui sort du conteneur, plutôt que de lancer l'exe directement.
- **`update::relaunch`** : l'app relance son nouvel exe elle-même, comme processus enfant, et l'enfant hérite du conteneur de son parent. Lancée normalement (menu Démarrer, raccourci), l'app n'est dans aucun conteneur et la relance non plus : rien à faire. Seule une app lancée depuis une app MSIX se relancerait dans le conteneur, ce qui ne concerne que les tests.

## 7. Changements de la v0.1.4

À faire dans chaque app qui passe en v0.1.4 :

| Changement | Cassant ? | À faire |
|---|---|---|
| `testmode::hide_offscreen` et `testmode::OFFSCREEN` supprimés | oui, si utilisés | utiliser `testmode::hide` |
| `update::Release` a un champ `sha256` | seulement si l'app construit un `Release` à la main (tests) | ajouter `sha256` |
| Mise à jour : refusée si l'asset n'a pas d'empreinte SHA-256 dans l'API GitHub, si l'adresse n'est pas `https://github.com/…`, si l'exe du zip n'a pas d'en-tête `MZ` ou dépasse 500 Mo | non | rien. Les releases GitHub récentes ont toutes une empreinte (vérifié pour l'explorateur v0.2.0 et le lecteur v0.3.1) |
| Instance unique : tube renommé (`…-s<session>-socle-v2`) | non | une instance ouverte en v0.1.3 ou avant ne reçoit pas les arguments d'une v0.1.4, une seule fois, juste après la mise à jour |
| Instance unique après `--apres-maj` : réessaie le mutex 3 s | non | rien. On peut retirer une éventuelle attente de 800 ms ajoutée avant `instance::start` |
| `settings::Saver::flush(app, &valeur)` | non | l'appeler à la fermeture (`exiting`), sinon la dernière modification peut être perdue |
| `search_field` / `autocomplete_field` : le curseur ne recule plus dans le cadre | non | retirer les `ui.add_space(26.0)` de compensation (lecteur) |
| `testmode::prepare_input(&mut raw)` | non | l'appeler après `take_egui_input` dans les apps qui font des tests scriptés |
| Images : fichiers de plus de 1 Go et images de plus de 268 Mpx refusés ; une panique de décodeur dans le `Pool` devient une erreur ; DDS non compressés et TGA non compressés lus | non | rien |

## 8. Changements de la v0.1.5

Aucun changement cassant.

| Changement | À faire |
|---|---|
| `images::Pool` : demandes identiques dédoublonnées, un seul décodage d'image complète à la fois | rien |
| `DiskCache` ne se vide pas tout seul | appeler `DiskCache::prune(500 << 20)` (500 Mo, par exemple) sur un thread au démarrage |
| `settings::Saver::take_error()` : erreur de la dernière écriture en arrière-plan ; `flush` la renvoie aussi | l'appeler à chaque image et afficher l'erreur en toast rouge |
| `write_atomic` fait un `sync_all` avant le renommage | rien (quelques ms de plus par écriture, sur un thread) |
| `crash` : une panique rattrapée par le `Pool` est journalisée sans être signalée au lancement suivant | rien |
| `socle::VERSION` | l'afficher dans « À propos » ou l'aide F1, pour repérer une app restée en arrière |
| instance : le passage au premier plan n'est plus autorisé qu'à l'instance principale | rien |
| instance : si l'écoute s'arrête (tube nommé impossible à recréer), le mutex est relâché | rien : le lancement suivant ouvre une fenêtre au lieu d'attendre 3 s |
| `catch_unwind` du `Pool` ne protège qu'en `panic = "unwind"` (défaut de Rust) | une app en `panic = "abort"` (Vigie) ne doit pas activer `images` sans repasser en `unwind` |

## 9. Changements de la v0.1.6

Aucun changement cassant : une app qui n'appelle pas les nouvelles fonctions garde le comportement d'avant.

### Essai et retour arrière d'une mise à jour (apps avec `update`)

```rust
fn main() {
    socle::crash::install("Lecteur", env!("CARGO_PKG_VERSION"));
    socle::update::rollback_on_panic(); // après crash::install
    if socle::update::startup() == socle::update::Startup::RolledBack {
        return; // l'ancienne version est relancée : on s'arrête
    }
    socle::update::cleanup_old(); // ne supprime rien pendant l'essai
    // … instance::start, fenêtre …
}

// après la première image affichée (une seule fois) :
socle::update::confirm_started();
```

Ce qui se passe :
- après l'installation, la nouvelle version est à l'essai : l'ancien exe (`.old`) reste à côté ;
- si la nouvelle version plante pendant l'essai, ou si elle démarre 2 fois sans atteindre `confirm_started`, l'ancienne est remise en place et relancée avec `--retour-maj`, et la version ratée n'est plus proposée ;
- `instance::start` reconnaît `--retour-maj` comme `--apres-maj` (il réessaie le mutex pendant 3 s).

### Réglages au fil de l'eau

```rust
// au lieu de Saver::new(Duration::from_secs(2)) :
let saver = socle::settings::Saver::debounced(Duration::from_millis(300), Duration::from_secs(2));
```

On écrit 300 ms après le dernier changement, et au plus tard 2 s après le premier changement non écrit. `touch`, `tick`, `flush` et `take_error` ne changent pas.

## 10. Changements de la v0.1.7 : traduction (français + anglais)

Aucun changement cassant : sans `i18n::init`, tout reste en français comme avant. Le module `socle::i18n` est toujours compilé, sans feature ni dépendance.

**Principe** : la clé est le texte français lui-même. L'anglais est dans `lang/en.txt`, compilé dans l'exe par `include_str!` : rien n'est lu à côté de l'exe. Les textes du socle (palette, aide F1, champs, erreurs de mise à jour et d'images, textes communs) sont déjà traduits par le socle.

### Adopter le module en 3 étapes

**1. Écrire la table anglaise** `lang/en.txt` à la racine de l'app, une ligne par texte, `français = English` :

```text
@nom = English
Nouveau dossier = New folder
{n} fichier|{n} fichiers = {n} file|{n} files
Copier {a} vers {b} = Copy {a} to {b}
```

Et un test qui garde la table juste :

```rust
#[test]
fn anglais_complet() {
    let en = include_str!("../lang/en.txt");
    socle::i18n::check(en).unwrap();                     // format, doublons, {arguments}, pluriels
    let manque = socle::i18n::missing(std::path::Path::new("src"), en);
    assert!(manque.is_empty(), "textes sans anglais : {manque:#?}");
}
```

**2. Démarrer dans la bonne langue et entourer les textes de `tr!`**

```rust
// Settings : #[serde(default)] pub langue: String,   // "" = langue de Windows
socle::i18n::init(&[("en", include_str!("../lang/en.txt"))], &settings.langue); // avant la 1re image

use socle::tr;
ui.label(tr!("Nouveau dossier"));                          // &str, aucune allocation
toasts.info(tr!("{n} fichier copié|{n} fichiers copiés", n = total)); // String
toasts.error(tr!(socle::i18n::txt::MAJ_IMPOSSIBLE, e = err));         // texte commun, déjà traduit
if let Some(m) = socle::crash::pending_toast("Vigie", "Vigie") { toasts.error(m) }
```

Sans réglage, la langue suit Windows : d'abord les formats régionaux (`GetUserDefaultLocaleName`), puis la langue de l'interface (`GetUserDefaultUILanguage`) ; la première connue gagne, sinon anglais. Les libellés de la palette et de l'aide F1 passent eux aussi par `tr!` (l'app construit sa liste de commandes à chaque image, ou à chaque changement de langue). Les raccourcis s'écrivent toujours en français (`"Ctrl+Maj+N"`) : la palette et F1 affichent `Ctrl+Shift+N` en anglais.

**3. Laisser choisir la langue** : réglages et palette Ctrl+K, sans redémarrer.

```rust
// réglages : liste « Automatique (Windows) / Français / English »
ui.label(tr!(socle::i18n::txt::LANGUE));
if socle::i18n::setting(ui, &mut s.langue) { saver.touch(); }

// palette : « Langue : English » (« Language: Français » en anglais)
commands.extend(socle::i18n::commands());
// … puis, avec l'id choisi :
if let Some(code) = socle::i18n::run_command(&id) { s.langue = code.into(); saver.touch(); }
```

Le changement est immédiat : la prochaine image est dans la nouvelle langue. Seuls les textes déjà fabriqués (toasts affichés, titre de fenêtre) restent dans l'ancienne ; si le titre de la fenêtre est traduit, le remettre (`window.set_title`) après un changement de langue.

### Règles d'écriture

- Un texte avec des valeurs s'écrit `tr!("Copier {a} vers {b}", a = x, b = y)`, jamais `format!` puis `tr!` : l'ordre des mots change d'une langue à l'autre.
- Pluriel : formes `singulier|pluriel` et un argument nommé `n`. Le français met 0 et 1 au singulier, l'anglais seulement 1.
- Pas de `\n` dans un texte traduit (la table est ligne à ligne) : couper en deux textes.
- Un même texte français qui doit se traduire de deux façons (« Annuler » : *Cancel* ou *Undo*) : reformuler le français (« Annuler », « Annuler l'action »).
- Un texte absent de la table reste en français : rien ne casse, `missing` le signale dans les tests.
- Ajouter une langue : un fichier `lang/de.txt` (`@nom = Deutsch`) et une entrée `("de", include_str!(…))` dans `init`. La langue de Windows est reconnue toute seule, la liste des réglages et la palette la proposent. Le pluriel suit la règle anglaise (1 = singulier) pour toute langue autre que le français.

### Checklist qualité de l'anglais

À relire pour chaque app avant la release. L'anglais est écrit à la main, en anglais américain, jamais par traduction automatique.

1. **Termes de Windows en anglais**, tels que Windows les affiche : File Explorer (pas « Explorer » seul), taskbar, notification area (pas « systray »), Start menu, Task Manager, Settings, Recycle Bin, This PC, Downloads, Desktop, folder (pas « directory »), drive, shortcut, Properties, clipboard, « Open with », « Run as administrator », Microsoft Store.
2. **Aucun gallicisme** :
   - faux amis : *actuellement* → currently (pas actually), *éventuellement* → possibly (pas eventually), *réaliser* → do / carry out, *contrôler* → check, *proposer* → suggest, *sensible* → sensitive, *librairie* → library, *recherche* → search (pas research), *actualiser* → refresh, *supprimer* → delete (pas suppress), *paramètres* → settings, *répertoire* → folder ;
   - tournures : « Couldn't open the file » (pas « Impossible to open »), « Update failed » (pas « Error during the update »), « 3 files selected » (pas « 3 selected files ») ;
   - typographie : pas d'espace avant `:` `?` `!`, guillemets "…" (pas « »), point décimal (1.5 MB), unités anglaises (KB, MB, GB ; s, min, h, d), majuscule seulement en début de phrase (sentence case, comme Windows), « … » pour une commande qui ouvre une fenêtre ;
   - orthographe américaine : color, canceled, gray, favorite.
3. **Raccourcis inchangés** : mêmes touches dans les deux langues (Ctrl+K, F1, Ctrl+chiffre en AZERTY…). Seul leur nom affiché change (Maj → Shift, Échap → Esc, Entrée → Enter, Suppr → Del), automatiquement par `i18n::keys`.
4. Tous les pluriels ont leurs deux formes ; aucun texte français n'apparaît en anglais (`missing` vide, puis un tour de l'app en anglais).
5. Le texte tient dans son bouton ou sa colonne (capture `--capture` en anglais).
6. Relecture par quelqu'un qui lit l'anglais couramment avant la release.

## 11. Changements de la v0.2.0 : habillage (fond d'image, verre, accent, identité)

Tag `v0.2.0`. Aucun changement cassant : sans la feature `habillage`, tout reste comme avant. `socle::theme` devient un dossier (`theme/mod.rs`) ; les chemins `socle::theme::*` ne changent pas. Nouveautés sans feature : `theme::couleur` (contraste WCAG, TSL, couleur dominante), `theme::anim` (micro-animations), `install_display` / `display()` (Segoe UI Black pour les titres « affiche », +0,9 Mo de RAM, seulement si l'appli l'appelle).

Feature `habillage` = `ui` + `images` + `serde` + `windows-sys`. Pour une appli sans `images` (Vigie, Tube, Centre), elle ajoute la taille de `images` (voir STACK.md §2).

### Adopter l'habillage en 5 étapes

**1. Réglages** : un champ dans les réglages de l'appli (les anciens fichiers se relisent tels quels) :

```rust
#[serde(default)]
pub apparence: socle::theme::Apparence,
```

**2. Au démarrage**, après `install_fonts` (rien n'est lu sur disque : 0,03 à 0,2 ms mesurées) :

```rust
let mut hab = socle::theme::Habillage::new(&ctx, socle::theme::identite::EXPLORATEUR, reglages.apparence.clone(), sombre);
```

**3. Dans `run_ui`** : `hab.debut(ui.ctx())` en premier, puis `let p = *hab.palette();` à la place de `theme::palette(dark)` (accent et surfaces suivent le fond). Les panneaux deviennent du verre :

```rust
hab.panneau(ui, egui::Margin::same(12), |ui| { /* contenu */ });          // cadre + zone de verre
let r = egui::Panel::left("cote").frame(hab.cadre()).show(ui, |ui| { … });  // panneau egui
hab.marquer(ui.ctx(), r.response.rect, 0.0);
```

Sans image (fond uni), `cadre()` redonne la surface opaque du thème : le même code sert dans les deux cas.

**4. Dans la boucle de rendu**, à la place du vidage du tampon :

```rust
// avant : buf.fill(pal.clear_u32());
hab.composer(&ctx, &mut buf, w, h);   // fond + verre, puis egui dessine par-dessus
renderer.render(&mut target, &prims, &out.textures_delta, out.pixels_per_point);
```

**5. Réglages, glisser-déposer et Ctrl+K** :
- onglet « Apparence » : `if hab.reglages(ui) { reglages.apparence = hab.apparence.clone(); saver.touch(); }` ;
- palette : ajouter `hab.commandes()` aux commandes, et pour l'id choisi : `match hab.executer(&ctx, &id) { Some(Retour::OuvrirApparence) => ouvrir l'onglet, Some(Retour::Fait) => enregistrer si hab.modifie(), None => commande de l'appli }` ;
- glisser une image sur la fenêtre : `hab.gerer_depot(&ctx)` dans les applis où déposer n'a pas d'autre sens (Centre, Mémoire, Lanceur…). **Explorateur** : déposer veut dire copier, donc le dépôt n'est pris que dans l'onglet Apparence (`reglages` le gère seul) ;
- vue courante (fond propre à une vue) : `hab.vue("dev")` quand l'appli change de vue.

### Ce qu'il faut savoir

- **Coût** : la préparation (décodage réduit, flou, voile, verre, contrôle du contraste) tourne sur un thread, une fois par taille de fenêtre ou par réglage, puis reste en cache dans `%LOCALAPPDATA%\<App>\fonds\` (8 fonds au plus). Par image dessinée, `composer` remplace le `fill` pour à peu près le même coût. Au repos : rien (mesures dans STACK.md §6).
- **Le verre est le fond très flou et teinté**, copié sous le panneau avant le rendu : il ne floute pas le contenu d'egui qui serait dessous. Les fenêtres flottantes (menus, palette, modales) gardent un remplissage presque opaque (`window_fill`).
- **Contraste** : l'opacité du verre est calculée pour que le texte secondaire (`muted`) garde un contraste d'au moins 4,5 à l'endroit le plus défavorable de l'image, puis vérifiée sur le résultat. Le texte directement posé sur le fond n'est pas garanti : `hab.calques().map(|c| c.texte_lisible_sur_base)` le dit, sinon le mettre sur du verre.
- **Animations** : `theme::anim::{t, fond, soulever}` (150 ms). Coupées par l'utilisateur (Apparence) ou si Windows demande moins d'animations.
- **Tests et maquettes** : `hab.set_dossier_cache("MonAppliTest")` pour ne pas écrire dans le cache de la vraie appli (règle n° 0).

## 12. Changements de la v0.2.1 : thème Sombre / Clair / Comme Windows

- `Apparence::theme: Option<ModeTheme>` (`Auto`, `Clair`, `Sombre`) ; `None` = thème de départ de l'identité (`Personnalite::theme` ; le Lanceur part en sombre, les autres suivent Windows). Les réglages existants se relisent tels quels.
- `Habillage` décide du thème : `new` l'applique, `debut` suit Windows en direct en mode Auto (`ctx.system_theme()`). L'appli **ne passe plus son propre booléen** : elle lit `hab.sombre()`. Un ancien réglage de thème de l'appli (bouton soleil / lune, `dark: bool`) se convertit une fois en `hab.set_mode_theme(ctx, …)` puis disparaît, ou devient un raccourci vers `set_mode_theme`.
- Onglet Apparence : section « Thème » en premier. Ctrl+K : « Thème : sombre / clair / comme Windows » (ids `apparence.theme.*`, gérés par `executer`).
- `Personnalite::neutre` et `Habillage::palette_base()` : gris neutres au lieu de crème / bleu nuit (verre d'outil façon acrylique ; le Lanceur). Utiliser `palette_base()` à la place de `theme::palette(dark)` partout où l'appli lit la palette de base.
- Maquettes : `examples/commun/maquettes.rs` (composants + boucle de capture), une maquette par appli dans `examples/maquettes_<appli>.rs`, capturée en sombre et en clair.

## 13. Changements de la v0.2.2 : transparence choisie, clair translucide, teinte par appli

- `Fond::exact` (`#[serde(default)]`, faux) : l'opacité `Fond::verre` est alors tenue telle quelle, jusqu'à 0 % (« pour bien voir le fond d'écran ») ; la lisibilité est seulement mesurée : `Calques::verre_lisible`, `Habillage::verre_lisible()`. Les surfaces translucides de la palette (`surface`, `side`, `chrome`) suivent la même opacité. Un struct literal `Fond { … }` doit ajouter `exact: false` (ou `..Fond::default()`).
- Onglet Apparence : curseur « Opacité » en % (part de l'opacité réellement obtenue ; le bouger passe en opacité choisie ; bouton ↻ « Automatique » ; icône ⚠ « Texte peu lisible »). Ctrl+K : `apparence.verre.moins / plus / zero / auto`.
- Thème clair : le contraste visé pour le texte secondaire (`muted`) est 3 au lieu de 4,5 (`fond::cible`) ; le texte principal reste au-dessus de 6. Le verre clair laisse voir l'image au lieu de devenir opaque sur un fond sombre.
- `Personnalite::verre: Option<(Color32, Color32)>` : teinte du verre (sombre, clair) propre à l'appli (Mémoire : brun chaud). Struct literal : ajouter `verre: None`.
- `Habillage::imposer_calques(ctx, Some(calques))` : fond fourni par l'appli (capture d'écran floutée derrière la fenêtre…), préparé avec `fond::preparer(&img, w, h, &fond, hab.teintes())` ; `None` rend le fond réglé. `Habillage::teintes()` est public.
- Libellés raccourcis : « Apparence » (Ctrl+K), « Animations » ; ligne d'aide du glisser-déposer retirée (l'invite apparaît au survol).
- Cache des fonds : clé v4 (les anciens fichiers sont ignorés puis élagués).

## 14. Changements de la v0.2.3 : flou du verre réglable, verre invisible, boutons

- `Fond::flou_verre` (0 = net, 1 = ≈ 40 px, le défaut ; `#[serde(default)]`). À 0, le verre est l'image elle-même : avec une teinte 0 (`exact`, `verre: 0.0`), le fond se voit tel quel sous les panneaux. Struct literal : ajouter `flou_verre: 1.0`. Cache des fonds : clé v5.
- Onglet Apparence : « Flou du fond », « Flou du verre » (« net » à 0) et « Teinte du verre ». Ctrl+K : `apparence.verre.net` (bascule net / flou) et `apparence.verre.invisible` (teinte 0, flou du verre 0, flou du fond 0).
- `Habillage::verre_invisible()` (teinte imposée sous 15 %) : les boutons egui perdent leur fond (trait fin).
- **Une ligne à ajouter dans la boucle de rendu**, avant `tessellate` : `hab.contour_texte(&ctx, &mut out.shapes);` — quand le verre est invisible ou illisible, chaque texte reçoit un fin contour (8 copies décalées d'un pixel) au lieu d'un voile ; ne coûte rien sinon.
- `socle::ui::bouton` (`Bouton::principal / secondaire / icone`, `bouton::peindre`) : nouveau style de boutons (relief discret, états soignés, variante verre invisible). **Planche à valider** (C:\Dev\maquettes\socle\boutons.png) : ne pas l'appliquer aux applis avant le retour de l'utilisateur.

## 15. Changements de la v0.2.4 : verre invisible, finitions

- `Palette::popup` : fond toujours opaque des fenêtres posées par-dessus (palette Ctrl+K, modales, listes d'autocomplétion) ; à utiliser pour les fenêtres propres à l'appli (réglages, aide) à la place de `surface`. Les correctifs propres à une appli (fond opaque forcé) peuvent être retirés.
- Contour du texte (`contour_texte`, boutons) : sa couleur suit celle du texte (sombre sous un texte clair, clair sous un texte sombre), quel que soit le thème.
- Verre invisible : seuls les boutons perdent leur fond ; les rails des curseurs et les cases restent visibles.

## 16. v0.2.5

- Contour du texte : la couleur du texte est lue sans prémultiplication ; un texte estompé (invite « Rechercher », commande grisée) garde un contour sombre au lieu de paraître en gras blanc. Rien à changer dans les applis.

## 17. v0.2.6

- Contour du texte calculé par portion de couleur (chaque glyphe reçoit l'ombre de sa propre couleur) : une ligne de la palette qui commence par l'accent ne paraît plus en gras. Rien à changer dans les applis.

## 18. v0.3.0 : personnalisation poussée

Rien de cassant : les anciens réglages `Apparence` se relisent tels quels (nouveaux champs `#[serde(default)]`), et tant que l'utilisateur ne change rien, rien ne change (aucune police lue, espacements et arrondis intacts). La feature `habillage` ajoute `serde_json` et deux modules de `windows-sys` (registre, heure locale).

**Gratuit pour toutes les applis qui appellent déjà `hab.reglages(ui)`, `hab.commandes()` / `hab.executer` et `hab.debut(ctx)`** :
- onglet Apparence complété : **police** (polices installées, lues dans le registre à l'ouverture de la liste ; seule la police choisie est chargée), **taille du texte** 85 – 130 % (appliquée aux polices elles-mêmes par `FontTweak::scale` : tout le texte suit, même celui peint avec un `FontId` fixe), **densité** Compacte / Normale / Aérée (espacements egui), **coins** (rayon), **profil Nuit** (Jour / Nuit / Auto, « Suivre le Centre », thème, accent, assombrissement, teinte du verre), **thèmes** (export `%APPDATA%\Socle\themes\<nom>.json`, liste, import par chemin ou glisser-déposer d'un `.json` sur l'onglet, « Appliquer à toutes mes applis ») ;
- Ctrl+K : `apparence.texte.plus / moins / normal`, `apparence.densite.compacte / normale / aeree`, `apparence.nuit.jour / nuit / auto`, `apparence.partager` ;
- thème partagé adopté à la 1re image puis au plus toutes les 5 s pendant le dessin (`Apparence::partage_vu`) ; niveau d'écran du Centre lu de la même façon (`%LOCALAPPDATA%\Centre\niveau-ecran.txt`, une ligne `jour` / `soir` / `nuit`). L'appli enregistre quand `hab.modifie()`, comme avant.
- `hab.reglages(ui)` = `hab.reglages_fond(ui)` + `hab.reglages_perso(ui)` : une appli qui manque de hauteur peut les poser sur deux colonnes.

**À brancher dans chaque appli** :
1. **Hauteurs de ligne** : `hab.ligne()` (= `Personnalite::ligne` × densité) à la place de `identite.perso.ligne` / `dim::LIGNE` / des constantes propres ; `hab.densite()` (0,8 / 1 / 1,25) pour les autres espacements faits main (marges de cartes, écarts de grilles).
2. **Coins** : `hab.arrondi()` à la place de `Personnalite::arrondi` (et des constantes propres) pour les cartes et le verre peints à la main ; `cadre`, `panneau`, `marquer` et les visuels egui le suivent déjà.
3. **Texte** : rien si l'appli passe par les polices installées par le socle. Ne pas réinstaller les polices après `Habillage::new` (sinon la taille et la police choisies sont perdues jusqu'au prochain changement) ; si l'appli doit le faire, recréer l'Habillage ou changer de taille une fois. Les hauteurs fixes calculées pour un texte de 13,5 points peuvent couper le texte à 130 % : les faire dépendre de `ui.text_style_height` ou de la taille × `hab.apparence.taille_texte`.
4. **Raccourcis** (si l'appli en a de modifiables) : onglet ou section « Raccourcis » avec `socle::ui::raccourcis::editeur(ui, &p, id, "<Appli>", &mut liste)` ; `liste` = `Vec<Entree>` (`Entree::new(id, nom, Raccourci::lire("Ctrl+Maj+L"))`), rebâtie depuis les réglages ; la fonction renvoie l'indice changé : enregistrer `liste[i].raccourci.map(|r| r.texte())`. Lecture dans la boucle : `r.appuye(ctx)` (AZERTY compris). Conflits signalés (icône ⚠ + infobulle) contre `raccourcis::GLOBAUX` (raccourcis globaux de l'écosystème, Ctrl+K, F1) et contre la liste elle-même ; les globaux de l'appli elle-même ne comptent pas (nom d'appli identique à `GLOBAUX::appli`). Ajouter tout nouveau raccourci global à `GLOBAUX` et aux notes communes.
5. **Centre** : écrire `%LOCALAPPDATA%\Centre\niveau-ecran.txt` (contrat dans les notes communes, `habillage-consignes.md`).
6. **Tests et maquettes** : `hab.set_dossier_socle(dossier_temporaire)` et `hab.set_fichier_centre(fichier_temporaire)` (règle n° 0 : rien dans le vrai `%APPDATA%\Socle`). En `cfg(test)` du socle, ils pointent déjà vers `%TEMP%`.

API ajoutée : `Habillage::{ligne, densite, arrondi, nuit, fond_affiche, mode_theme_jour, theme, exporter_theme, importer_theme, themes, partager_theme, set_dossier_socle, set_fichier_centre, reglages_fond, reglages_perso}`, `theme::perso` (`Densite`, `ModeNuit`, `ProfilNuit`, `polices_installees`, `exporter`, `lire_theme`, `partager`, `lire_partage`, `lire_niveau`), `ui::raccourcis` (`Raccourci`, `Entree`, `Conflit`, `GLOBAUX`, `conflits`, `editeur`).

## 19. v0.3.1

- Éditeur de raccourcis : `Entree::depuis_texte(id, nom, defaut, texte)` garde et affiche tel quel un raccourci qu'egui ne sait pas saisir (Win+…, Impr) au lieu de « — » ; `Entree::texte()` donne le texte à enregistrer ; conflits comparés en texte pour ces raccourcis. Remplacer `Entree { raccourci: Raccourci::lire(v), ..Entree::new(..) }` par `Entree::depuis_texte(..)` et enregistrer `e.texte()`.

## 20. v0.3.2

- **Contour du texte retiré** (jugé laid quand on baisse l'opacité du verre) : `Habillage::contour_texte` ne fait plus rien et est marqué obsolète ; **retirer la ligne `hab.contour_texte(&ctx, &mut out.shapes);`** de la boucle de rendu. `contourer` est supprimé. Les boutons en verre invisible (`Bouton::invisible`) ne détourent plus leur texte. L'avertissement « Texte peu lisible » de l'onglet Apparence reste.

## 21. v0.4.0 : thème Personnalisé, mémoire des fonds

- **Thème « Personnalisé »** : nouveau `ModeTheme::Perso` à côté de Clair, Sombre et Comme Windows. Deux couleurs, `Apparence::couleurs` (`CouleursTheme { principale, secondaire }`, `0xRRGGBB`) : principale = fond de la fenêtre, secondaire = panneaux, cartes et champs. Texte, texte secondaire, survol, sélection, bordures et accent en sont déduits (`theme::palette_perso`) pour rester lisibles ; « Texte peu lisible » s'affiche si aucune couleur de texte n'atteint 4,5 sur les deux (`Habillage::couleurs_peu_lisibles`). Couleurs enregistrées avec l'apparence, incluses dans les thèmes exportés et partagés, et gardées quand on repasse sur un autre thème. Commande Ctrl+K `apparence.theme.perso`.
- **Le fond retrouve le dernier choix de chaque type** : Dossier → Uni → Dossier rend le dossier choisi (idem image). `Apparence::derniers_fonds` (gardé dans les réglages, pas dans un thème exporté ou partagé) ; `Habillage::changer_type_de_fond(&mut fond, i)` pour une appli qui a son propre sélecteur.
- **À faire dans une appli** : `tag = "v0.4.0"`, rien d'autre si elle utilise `Habillage::reglages` / `reglages_fond`. Un `match` exhaustif sur `ModeTheme` dans l'appli doit traiter `ModeTheme::Perso` (en général comme un thème dont le côté sombre se lit sur `hab.sombre()`). Les réglages existants se relisent sans changement (`#[serde(default)]`).

## Ce qui ne change pas

- Le rendu (winit + softbuffer + hdrshot) reste dans chaque app ; la démo du socle en contient une copie.
- Les couleurs propres à une app (doré du lecteur, rouge et vert de Tube) restent dans l'app.

## 22. v0.4.1 : noms de touches en anglais

- `i18n::keys` traduit aussi `Souris4` / `Souris5` (« Mouse 4 »), `VerrMaj`, `VerrNum` et `Impr`. Une appli qui affiche un raccourci enregistré (bouton, indication d'un champ) doit le passer par `i18n::keys`, jamais tel quel. Rien d'autre à changer : `tag = "v0.4.1"`.

## 23. v0.5.0 : applis renommées (Control, Files, Launcher, Clip, Recap, Tasks, Lookout, Viewer)

- Le nom d'une appli est une marque, en anglais dans les deux langues. Identités (`theme::identite`) : `id` et `nom` = nouveau nom (Centre → Control, Explorateur → Files, Lanceur → Launcher, Mémoire → Clip, Bilan → Recap, Tâches → Tasks, Vigie → Lookout, Lecteur universel → Viewer). Le cache des fonds suit (`%LOCALAPPDATA%\<id>\fonds`) : une appli qui garde l'ancien nom pour une session appelle `Habillage::set_dossier_cache(nom)`.
- **`socle::instance::renommage(ancien, nouveau) -> &'static str`**, tout au début de `main` (avant toute lecture de réglage, hors mode test) : attend 5 s au plus qu'une instance de l'ancien nom se ferme, puis `paths::migrer`. Utiliser le nom renvoyé pour tout (réglages, caches, crash, instance unique) : c'est l'ancien si une instance de l'ancien nom tourne encore (`instance::start(ancien, …)` lui transmet alors les arguments) ou si la copie a échoué (fichier verrouillé) ; on réessaie au démarrage suivant.
- **`socle::paths::migrer(ancien, nouveau)`** : copie `%APPDATA%\<ancien>` et `%LOCALAPPDATA%\<ancien>` vers le nouveau nom (fichier déjà présent et plus récent dans le nouveau dossier gardé), relit chaque copie octet par octet, puis renomme l'ancien dossier en `<ancien>.migre`. Rien n'est jamais supprimé. `instance::tourne(app)` dit si une instance de `app` tourne.
- Niveau d'écran : `%LOCALAPPDATA%\Control\niveau-ecran.txt`, repli sur `Centre` (`perso::fichier_centre`). Raccourcis globaux (`ui::raccourcis::GLOBAUX`) : `appli` = nouveaux noms ; passer le nouveau nom à `conflits` / `editeur`.
- À faire dans une appli : `tag = "v0.5.0"`, `renommage` au début de `main`, nom d'exe et métadonnées, valeurs `Run` existantes renommées vers le nouvel exe, repli sur l'ancien nom pour les autres applis appelées.

## 24. v0.6.0 : sélecteur de couleur, pipette, fond « Windows » calé sur le bureau

- **Sélecteur de couleur du socle** (`theme::selecteur`) : `couleur(ui, &palette, id, &mut 0xRRGGBB) -> bool` = pastille (carré, teinte, code hexa) et pipette. Il remplace celui d'egui, dont le carré gardait l'ancienne teinte : egui met à jour sa texture sur place, et le rendu `hdrshot-egui-backend` garde un dessin en cache tant que sa forme et le **numéro** de sa texture ne changent pas. Même piège pour toute texture mise à jour avec `TextureHandle::set` : créer une nouvelle texture (`load_texture`) à la place.
- **Pipette** (`theme::pipette`) : sur un thread à part, copie des écrans, loupe et code hexa près du pointeur ; clic = valider, Échap ou clic droit = annuler. Refuse de s'ouvrir en mode test.
- **Fond « Windows »** (`theme::bureau`) : une fois la fenêtre donnée par `Habillage::set_fenetre`, le fond est le vrai fond d'écran à sa vraie place (mode d'ajustement, image par écran, couleur du bureau), net ; les zones de verre montrent le même endroit flouté et teinté, plus fort seulement là où le texte passerait sous 4,5 de contraste. Suit les changements de fond d'écran (registre, sans sondage). « Flou du fond » et « Assombrir » ont leurs propres valeurs pour ce fond (`Apparence::vitre`, 0 au départ) ; `Fond::exact` y est ignoré (la teinte demandée est un minimum). L'image nette est un fichier projeté en mémoire, commun à toutes les applis (`%LOCALAPPDATA%\Socle\bureau`). Les autres fonds ne changent pas.
- **À faire dans une appli** :
  1. `tag = "v0.6.0"`.
  2. Après la création de la fenêtre et de l'habillage : `hab.set_fenetre(hwnd)` (`RawWindowHandle::Win32(h) => h.hwnd.get()`). Sans cet appel, le fond « Windows » reste étiré comme avant.
  3. Redessiner quand la fenêtre bouge : `WindowEvent::Moved(_) => if app.hab.suit_le_bureau() { window.request_redraw() }`.
  4. Le fond est net et sans voile : tout texte posé directement dessus, hors d'un panneau (`hab.panneau`) ou d'une zone `hab.marquer`, doit passer dans une zone de verre.
  5. Remplacer les `egui::color_picker` de l'appli par `selecteur::couleur`.

## 25. v0.6.1 : mise à jour visible et plus robuste

- **`.old` encore en cours d'exécution** (deuxième processus, serveur resté ouvert) : l'ancienne version prend le premier nom libre (`.old1`, `.old2`…), noté dans le témoin d'essai pour que le retour arrière remette la bonne. `cleanup_old` efface tous ces fichiers, et les `.old-<date>` de Files 0.15, quand ils ne tournent plus.
- **Droit d'écrire vérifié avant de télécharger.** Erreurs distinctes (`update::Erreur`) : connexion, téléchargement, empreinte, fichier inutilisable, dossier protégé, remplacement, blocage par Windows ou l'antivirus, relance. Chaque phrase dit si la version actuelle est toujours en place.
- **Relance vérifiée** : l'ancienne version attend que la nouvelle signale qu'elle tourne (`rollback_on_panic`, au début de `main`) avant de se fermer. Sinon l'ancienne est remise et l'erreur est affichée.
- `Updater::install` et `update::relaunch` gardent leur signature : une appli qui ne change rien profite du premier point et des messages, pas du bandeau ni de la relance vérifiée.
- **À faire dans une appli** :
  1. Un champ `installation: socle::update::Installation` (`Default`).
  2. Clic sur « Mettre à jour » : `self.installation.lancer(&UPDATER, &release, { let c = ctx.clone(); move || c.request_repaint() })`. Retirer le thread, le toast et les messages « installé » de l'appli.
  3. À chaque image, à un endroit visible quel que soit l'onglet (en bas de la fenêtre par exemple) : `if socle::ui::maj::bandeau(ui, &pal, &self.installation) { /* enregistrer les réglages puis quitter */ }`. Cacher le bouton « Mettre à jour » tant que `installation.etat() != Etat::Repos`.
  4. Vérifier que `socle::update::rollback_on_panic()` est appelé tôt dans `main`, avant toute attente et avant `instance::start`.
  5. « Télécharger à la main » passe par `egui::OpenUrl` : la feature `links` d'`egui-winit` est nécessaire.
- Captures et tests d'une appli : `installation.montrer(&updater, &release, etat)`. En mode test, `lancer` ne télécharge rien.

## 26. v0.6.2

- Sélecteur de couleur : le code hexa est centré dans son champ, quelle que soit la hauteur des lignes de l'appli.
- **`theme::pipette::ouverte()`** : la pipette prend le focus. Une appli dont la fenêtre se cache à la perte du focus doit l'ignorer tant que `ouverte()` est vrai, sinon elle se ferme au clic sur la pipette (remplace la recherche d'une fenêtre « SoclePipette »).

## 27. v0.7.0 : le curseur décide, fond fixe, déplacement fluide, mises à jour au même endroit

- **Teinte et flou du verre** : appliqués tels quels sur tous les fonds, sans renfort automatique. À 0 et 0, le panneau est l'image elle-même. Sans choix de l'utilisateur, la teinte de départ est calculée pour que le texte se lise ; le curseur la montre et part d'elle. Le flou est continu depuis 0 et calculé en 16 bits (plus de bandes ni de blocs).
- **Fond « Windows » fixe** : `Apparence::vitre.fixe`, choix « Suit le bureau / Fixe » dans l'onglet Apparence.
- **Déplacement** : `Habillage::suivre` redessine le fond avant que la fenêtre bouge, calé sur le rafraîchissement de l'écran, sans refaire l'interface.
- **Mises à jour** : `socle::ui::maj::MiseAJour` (bloc des réglages, pastille, bandeau, recherche quotidienne, « Tout mettre à jour » si l'appli vient de Copper ≥ 0.3.0). `socle::copper` : côté appli du contrat de Copper.
- `instance::start` attend 15 s (au lieu de 3) l'ancienne instance après une mise à jour. `update::arguments()` : arguments sans `--apres-maj` et consorts. `update::confirm_started()` rend vrai juste après une mise à jour ; `update::accorder_copies(&[…])` remet alors les autres noms de l'exe au même contenu.
- **À faire dans une appli** :
  1. `tag = "v0.7.0"`.
  2. Moteur de rendu partagé : `Rc<RefCell<EguiSoftwareRender>>`, et `.borrow_mut().render(…)`.
  3. Après `set_fenetre` : `let r = renderer.clone(); hab.suivre(move |px, w, h| if let Ok(mut r) = r.try_borrow_mut() { r.blit_canvas_to_buffer(&mut BufferMutRef::new(bytemuck::cast_slice_mut(px), w, h)) });`. Garder la ligne `Moved` : elle ne sert plus que si Windows refuse.
  4. Un champ `maj: MiseAJour` (`MiseAJour::new(UPDATER, reglages.maj.clone())`) et un réglage `maj: socle::ui::maj::Reglages`. À chaque image : `if self.maj.debut(ctx) { réglages.maj = self.maj.reglages.clone(); enregistrer }`, `self.maj.pastille(ui, &pal)` dans une barre toujours visible, `self.maj.bandeau(ui, &pal)` en bas, et `if self.maj.terminee() { enregistrer puis quitter }`. `self.maj.bloc(ui, &pal)` en haut des réglages **et** de la fenêtre Apparence. Retirer l'ancien code de mise à jour.
  5. `copper::ecouter(move || …)` au démarrage : enregistrer et se fermer en moins de 15 s, sans question. `copper::Occupe::nouveau()` gardé tant qu'un travail n'est pas enregistré.
  6. Lire la ligne de commande par `update::arguments()`.

## 28. v0.7.1

- **Appli qui vit fenêtre cachée** (zone de notification) : appeler une fois `maj.reveiller_par(move || { let _ = proxy.send_event(…); })`, et à ce réveil regarder `maj.terminee()` (enregistrer et quitter) et `maj.etat()` (annoncer un échec), même sans dessiner. Fenêtre cachée, egui n'annonce que la première demande d'image : la fin d'une installation pouvait passer inaperçue, et la nouvelle version quitter avant l'ancienne. Remplace les passes egui vides.
- Après une mise à jour, `instance::start` attend l'ancienne instance 30 s, puis rend `Start::Alone` au lieu de lui transmettre les arguments : la nouvelle version ne quitte plus jamais au profit d'une ancienne qui se ferme.

## 29. v0.7.2 : un thème partagé ou importé donne le même aspect partout

- **Ce qui voyage** : l'aspect affiché dans la vue courante. Fond (image comprise), vitre, thème, couleurs, accent, coins, police, taille du texte, densité, animations, profil Nuit. Les valeurs par défaut de l'appli qui envoie sont écrites en clair, y compris ce qui vient de son identité (`Apparence::aspect` : gris neutres, teinte du verre, accent).
- **À la réception**, tout est remplacé, fonds de vue compris. L'ancienne apparence est gardée dans `%APPDATA%\Socle\sauvegardes\<appli> <date>.json` (10 par appli), un fichier qui s'importe comme un thème.
- **Fichier exporté** (`%APPDATA%\Socle\themes\<nom>.json`) : image jointe, réduite si elle dépasse 3 Mo. À l'import elle est posée dans `%APPDATA%\Socle\images`. Les anciens fichiers s'importent toujours ; le message dit si le fond ou l'image manque, et celui de l'appli reste alors en place.
- **Adoption** : une appli ouverte est prévenue par Windows quand le thème partagé change et l'adopte aussitôt, sans minuterie ; cachée, réduite ou fermée, dès qu'elle dessine.
- `Habillage::importer_theme` rend maintenant la phrase à afficher (`Result<String, String>`). `perso::lire_theme` et `lire_partage` rendent un `perso::Lu`.
- **À faire dans une appli** : `tag = "v0.7.2"`. Puis chercher ce qui échappe au thème reçu : couleurs ou opacités fixées dans le code, accent lu dans l'identité (`theme::identite::X.accent…`) au lieu de `hab.palette().accent`, fond ou thème remis au démarrage selon l'appli. Après `hab.modifie()`, enregistrer `hab.apparence` en entier.

### Format (pour une appli sans le socle)

`%APPDATA%\Socle\theme-partage.json` : `{ "horodatage": <ms Unix>, "theme": { … } }`, remplacé d'un coup (renommage). L'adopter si `horodatage` est plus grand que le dernier vu, à garder dans ses réglages. Un fichier exporté a les champs de `theme` à la racine, plus `image`. Champs de `theme` (tous facultatifs, couleurs en entier `0xRRGGBB`) :

| Champ | Valeur |
|---|---|
| `fond` | `null` (thème d'avant la v0.7.2 : garder le sien) ou `{ source, flou, voile, verre, exact, flou_verre, cadrage, ancre }` ; nombres de 0 à 1 |
| `fond.source` | `{"type":"uni"}`, `{"type":"image","chemin":…}`, `{"type":"dossier","chemin":…,"minutes":…}`, `{"type":"fond-windows"}`, `{"type":"spotlight"}` |
| `fond.flou`, `flou_verre` | 1 = 64 px et 40 px |
| `fond.voile` | mélange vers la couleur de fond du thème |
| `fond.verre`, `exact` | opacité des panneaux ; `exact: false` = au moins cette valeur, plus s'il le faut pour lire |
| `fond.cadrage`, `ancre` | `"Remplir"` ou `"Ajuster"` ; point focal `[x, y]` |
| `vitre` | `{ flou, voile, fixe }` : remplace `flou` et `voile` quand la source est `fond-windows` et que `fixe` est faux |
| `theme` | `"auto"` (Windows), `"clair"`, `"sombre"`, `"perso"` |
| `couleurs` | `{ principale, secondaire }`, pour `"perso"` : fond de la fenêtre, panneaux |
| `accent` | `"image"`, `"appli"` ou `{"perso": couleur}` |
| `aspect` | `{ neutre, verre: [sombre, clair] ou null, accent: [sombre, clair], accent_image: [chemin, couleur] ou null }` : avec `"image"`, prendre `accent_image` si c'est la même image, sinon `accent` ; avec `"appli"`, `accent` |
| `arrondi` | rayon des coins, 0 à 24 |
| `police`, `taille_texte`, `densite` | famille ou `null` (Segoe UI) ; 0,85 à 1,3 ; `"compacte"`, `"normale"`, `"aeree"` |
| `animations`, `nuit` | booléen ; profil Nuit |
| `image` (fichier exporté) | `{ nom, base64 }` : JPEG, PNG ou WebP |

Couleurs de base : `theme::palette` (crème, bleu nuit), ou les gris de `Habillage::palette_base` si `aspect.neutre`.

## 30. v0.7.3

- **Essais sans trace chez l'utilisateur** : sous `cargo test`, avec `SOCLE_TEST=1` ou `--test-hors-ecran`, le thème partagé, les sauvegardes, les caches de fonds et le journal de plantage vont dans `%TEMP%\socle-essai-<pid>` (`paths::en_essai`). `set_dossier_socle` et `set_dossier_cache` restent utiles pour partager un dossier entre plusieurs essais ; le cache, lui, est toujours temporaire.
- Accent d'un thème reçu appliqué dès la première image, avant que le fond soit prêt, et dans ce qui n'a pas de fond (widget).
- `Habillage::debut` s'appelle **dans** `run_ui` : avant la première image d'egui, changer de police paniquerait.

## 31. v0.7.4

- **Recherche de mise à jour sans l'API GitHub** (60 requêtes par heure et par adresse IP, toutes applis confondues) : la version vient de la redirection de `releases/latest`, l'empreinte du fichier `SHA256SUMS` de cette version. L'API ne sert que si ce fichier manque ou ne cite pas le zip. Sans empreinte, rien n'est installé.
- Limite atteinte : « GitHub limite les recherches, réessayez dans N min », avec un lien vers la page de la version. La réponse de GitHub n'est jamais montrée.
- `Release::notes` est vide quand l'API n'a pas servi.
- Rien à changer dans le code des applis. **À chaque publication**, joindre `SHA256SUMS` : une ligne `<empreinte en minuscules>  <fichier>` par fichier de la version, zip compris, sans BOM. Garder les noms de fichiers actuels : les versions installées (socle < 0.7.4) passent par l'API et `digest`.

## 32. v0.7.5

- `voisines::trouver(&["lecteur-universel"], &["Viewer.exe", "lecteur-universel.exe"])` : exe d'une autre appli, à côté de celui en cours, dans le même dossier de projets ou dans l'installation de Copper. `voisines::racine()` : ce dossier de projets. Ne plus écrire `C:\Dev` dans le code.

## 33. v0.8.0 : rien n'est perdu, rien n'est coupé

Compatible : aucun appel ne change de forme. `tag = "v0.8.0"`, puis `cargo update -p socle` (nécessaire même avec le `[patch]` local), et le premier tableau est acquis.

### Automatique, sans rien changer dans l'appli

| Sujet | Ce qui change |
|---|---|
| **Réglages** (`settings::load`, `load_from`, `save`, `save_to`, `Saver`) | Fichier verrouillé : réessayé pendant 1,5 s, puis valeurs d'office **et plus aucune écriture** dans ce fichier (`save` rend une erreur, `write_atomic` aussi). Abîmé : copié en `.bad`, `.bad2`… sans écraser les copies d'avant. Une valeur incomprise reprend seule sa valeur d'office. Champs inconnus et valeurs incomprises restent dans le fichier. Ce qui est modifié à la main pendant que l'appli tourne n'est plus écrasé. Marque UTF-8 du Bloc-notes et virgule en trop acceptées |
| `Saver` | Écriture ratée : gardée et réessayée (5 s, 10 s… 5 min), dite une seule fois. `take_error()` rend aussi le message d'un `load` qui a mal tourné. Contenu identique : aucune écriture |
| **Arrêt de Windows** | Toute appli qui appelle `copper::ecouter(quitter)` est aussi prévenue de l'arrêt, du redémarrage et de la fermeture de session : la même fermeture est appelée, et Windows attend 4,5 s |
| **Photos** (`images::decode`, `thumbnail`, `thumbnail_cached`, `Pool`) | Redressées selon l'EXIF (JPEG, PNG, WebP, TIFF, aperçu RAW). Largeur et hauteur sont celles de l'image redressée. Les miniatures déjà en cache sont refaites |
| **Erreurs d'image** | En français : « fichier abîmé ou incomplet », etc., au lieu du texte anglais du décodeur |
| **SVG** | Trop lourd : dessiné plus petit ; sinon abandonné après 10 s (« SVG trop lourd à dessiner ») |
| **Recherche floue** | Deux lettres inversées = une faute (`chorme`, `discrod`). Au-delà de 100 signes, plus de lettres dispersées ni d'initiales : le mot, ou une faute de frappe |
| `ui::Toasts` | Coupé par « … » à la place disponible, texte entier au survol (qui le retient). La durée part de la première image, pas de l'émission |
| `ui::modal`, `Palette`, `help_window` | Centrées pour de bon (même marge à gauche et à droite), et dans la fenêtre même à 300 px de haut |
| `GLOBAUX` | Ctrl+Alt+N (Tasks), Ctrl+Alt+PgPréc / PgSuiv / Début / D / V (Control), Ctrl+Alt+V (Clip) |
| Lancements | `CREATE_NO_WINDOW` partout |

### À faire dans chaque appli

1. **Dire ce qui s'est passé à la lecture** (deux lignes, et l'enregistrement devient exact) :
   ```rust
   let (s, lecture) = socle::settings::lire::<Settings>("Files");      // ou lire_de(&chemin)
   if let Some(m) = lecture.message() { toasts.error(m) }
   ```
   `Lecture` : `Absent`, `Lu`, `Partiel(noms)`, `Illisible(erreur)`, `Abime(copie)`. `lecture.sure()` est faux pour les deux derniers : c'est là qu'il faut proposer une sauvegarde ou bloquer la saisie. Avec `load`, au premier enregistrement après le démarrage, le socle ne distingue pas une valeur d'office d'un choix de l'utilisateur ; avec `lire`, si.
2. **Relire** quand la fenêtre revient au premier plan : `if socle::settings::relire("Files", &mut self.s) { /* appliquer */ }`. Vrai seulement si le fichier a changé tout seul ; les changements non enregistrés de l'appli survivent. Rend aussi les vrais réglages après un `Illisible`. Coût sans changement : une lecture de date.
3. Structures de réglages : `#[serde(default)]` partout, y compris sur les structures imbriquées et dans les listes. Sans lui, une valeur incomprise fait écarter tout l'élément (il reste dans le fichier). Les champs inconnus ne sont pas vus à travers `#[serde(flatten)]` ni dans une énumération étiquetée (`tag = "…"`).
4. Contenu JSON qui n'est pas un fichier du socle (chiffré, par exemple) : `settings::comprendre::<T>(&octets)`, même tolérance. Une appli qui lit ses réglages elle-même (Lookout) gagne tout en passant par `lire_de` et `save_to`.
5. **Arrêt de Windows** : vérifier que la fermeture donnée à `copper::ecouter` enregistre **et** remet en état, sans question, en moins de 4 s. `socle::arret::en_cours()` est vrai à ce moment : s'en servir pour ne pas refuser (« une copie est en cours ») ni demander. Autre fermeture que celle de Copper : `socle::arret::ecouter(f)` **avant** `copper::ecouter`.
6. **SVG** : `images::texte_svg_ignore(&chemin)` dit si du texte manque à l'image ; ou activer la feature `img-svg-text` (+1,5 Mo dans l'exe), et il est dessiné avec les polices de Windows (lues à la première image qui en a besoin).
7. Décodage maison d'une photo (aperçu rapide de Viewer) : `images::redresser(img, images::orientation(&octets, &chemin))`, et échanger largeur et hauteur d'origine si l'orientation vaut 5 à 8.
8. Fichiers jetables réécrits souvent (état partagé, cache) : `paths::write_jetable` au lieu de `write_atomic`, même garantie de fichier jamais à moitié écrit, sans attendre le disque.

## 34. v0.8.1 : l'onglet Apparence aux couleurs de l'appli, petites demandes

- **Automatique** : recherche floue, deux lettres inversées acceptées dès 4 lettres, au début d'un mot (`wrod` pour Word). Aucune autre faute sous 5 lettres.
- **Automatique** : F1, les noms sont alignés d'un groupe à l'autre.
- **Automatique** : dans l'onglet Apparence, un réglage sans effet n'est plus montré (flou, verre et cadrage sur un fond uni ; détails de la nuit en mode Jour) au lieu d'être grisé.
- **À appeler**, seulement si l'appli dessine avec d'autres couleurs que `hab.palette()` (Clip) : `hab.set_palette_affichee(Some(p))` chaque fois qu'elles changent. `reglages`, `reglages_fond`, `reglages_perso` et l'invite de dépôt les prennent.

## 35. v0.8.2 : moins de mémoire

- **Automatique** : Segoe UI, Consolas, les symboles, le gras et les emoji sont projetés depuis `C:\Windows\Fonts` au lieu d'être copiés (mesuré : 4,1 → 0,6 Mo par appli avec les polices par défaut, 17,3 → 0,1 Mo avec toutes). Une appli qui le faisait elle-même (Tasks) peut retirer son code.
- **À appeler** quand la fenêtre se cache pour longtemps : `hab.liberer()` rend la mémoire du fond (7 à 30 Mo). Rien à appeler au retour : il revient du cache en 15 à 60 ms, et l'accent ne change pas en attendant.

## 36. Branche `visuel` : champs, cases et onglet choisi (à valider sur images)

Pour l'essayer : `socle = { git = "https://github.com/Desarrh/socle", branch = "visuel", … }`, puis `cargo update -p socle`. Base : v0.8.2.

- **Automatique** : champs de saisie, cases, boutons ronds et rails des curseurs se détachent du panneau par leur fond, sans contour (sur image, les champs gardent leur fond) ; l'onglet choisi (`ui::segmented`) suit l'accent.
- **Composants dessinés par l'appli** : `p.champ()` pour un champ, `p.case()` pour une case ou un choix non coché, au lieu de `p.code` et `p.soft`. Les deux tiennent aussi sur le verre.
- `theme::blend` ne noircit plus deux couleurs translucides : sur image, les fondus au survol ne passent plus par une teinte sombre.
