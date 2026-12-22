//! Éditeur de raccourcis commun : liste (nom, raccourci) modifiable par capture de touche, avec
//! détection des conflits contre les raccourcis globaux de l'écosystème ([`GLOBAUX`]) et contre
//! les autres lignes de la liste. Il **rend** le changement ; l'appli l'applique et l'enregistre
//! (texte de [`Raccourci::texte`], relu par [`Raccourci::lire`]).
//!
//! ```ignore
//! if let Some(i) = socle::ui::raccourcis::editeur(ui, &p, egui::Id::new("rac"), "Files", &mut liste) {
//!     reglages.raccourcis.insert(liste[i].id.clone(), liste[i].raccourci.map(|r| r.texte()));
//! }
//! ```

use crate::icons::{self, Icon};
use crate::theme::Palette as Colors;
use crate::tr;
use egui::{Event, Key, Modifiers, Sense, Stroke, StrokeKind, Ui, vec2};

/// Une combinaison de touches (Ctrl, Alt, Maj + une touche).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Raccourci {
    pub mods: Modifiers,
    pub touche: Key,
}

/// Noms français des touches (ceux que traduit `i18n::keys`).
const NOMS: &[(Key, &str)] = &[
    (Key::Space, "Espace"),
    (Key::Enter, "Entrée"),
    (Key::Escape, "Échap"),
    (Key::Delete, "Suppr"),
    (Key::Insert, "Inser"),
    (Key::Backspace, "Retour arrière"),
    (Key::Home, "Début"),
    (Key::End, "Fin"),
    (Key::PageUp, "PgPréc"),
    (Key::PageDown, "PgSuiv"),
    (Key::ArrowUp, "↑"),
    (Key::ArrowDown, "↓"),
    (Key::ArrowLeft, "←"),
    (Key::ArrowRight, "→"),
    (Key::Pause, "Pause"),
];

impl Raccourci {
    pub fn new(mods: Modifiers, touche: Key) -> Raccourci {
        // sous Windows, Ctrl = command : un seul drapeau compte
        let ctrl = mods.ctrl || mods.command;
        Raccourci { mods: Modifiers { alt: mods.alt, ctrl, shift: mods.shift, mac_cmd: false, command: ctrl }, touche }
    }

    /// Texte canonique en français : `Ctrl+Alt+Maj+K` (à enregistrer ; à afficher avec
    /// `i18n::keys`).
    pub fn texte(&self) -> String {
        let mut s = String::new();
        for (on, n) in [(self.mods.ctrl, "Ctrl+"), (self.mods.alt, "Alt+"), (self.mods.shift, "Maj+")] {
            if on {
                s.push_str(n);
            }
        }
        s.push_str(NOMS.iter().find(|(k, _)| *k == self.touche).map_or(self.touche.name(), |(_, n)| n));
        s
    }

    /// Relit [`texte`](Self::texte) (accepte aussi `Shift`, `Control`, les noms anglais d'egui).
    pub fn lire(s: &str) -> Option<Raccourci> {
        let mut mods = Modifiers::NONE;
        let mut touche = None;
        for p in s.split('+').map(str::trim) {
            match p.to_lowercase().as_str() {
                "ctrl" | "control" => mods.ctrl = true,
                "alt" => mods.alt = true,
                "maj" | "shift" => mods.shift = true,
                // Win n'arrive jamais jusqu'à egui : pas un raccourci d'appli
                "win" => return None,
                _ => touche = NOMS.iter().find(|(_, n)| n.eq_ignore_ascii_case(p)).map(|(k, _)| *k).or_else(|| Key::from_name(p)).or_else(|| {
                    let mut c = p.chars();
                    let t: String = c.next().map(|f| f.to_uppercase().chain(c.flat_map(char::to_lowercase)).collect()).unwrap_or_default();
                    Key::from_name(&t)
                }),
            }
        }
        Some(Raccourci::new(mods, touche?))
    }

    /// Vrai (et la touche est consommée) si le raccourci vient d'être enfoncé ; AZERTY compris.
    pub fn appuye(&self, ctx: &egui::Context) -> bool {
        crate::keys::consume(ctx, self.mods, self.touche)
    }
}

impl std::fmt::Display for Raccourci {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.texte())
    }
}

/// Un raccourci global (RegisterHotKey) ou réservé de l'écosystème.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Global {
    pub touches: &'static str,
    pub appli: &'static str,
    pub action: &'static str,
}

const fn g(touches: &'static str, appli: &'static str, action: &'static str) -> Global {
    Global { touches, appli, action }
}

/// Raccourcis globaux de l'écosystème (relevés dans le code des applis le 23/12/2026), plus
/// ceux que le socle réserve dans toutes les fenêtres. À tenir à jour avec les notes communes.
pub const GLOBAUX: &[Global] = &[
    g("Alt+Espace", "Launcher", "Barre de recherche"),
    g("Alt+Maj+Espace", "Launcher", "Accueil en grand"),
    g("Alt+V", "Clip", "Historique"),
    g("Ctrl+Maj+V", "Clip", "Secours de l'historique"),
    g("Ctrl+Maj+S", "Clip", "Capture"),
    g("Ctrl+Alt+V", "Clip", "File de collage : coller le suivant"),
    g("Ctrl+Alt+C", "Control", "Panneau"),
    g("Ctrl+Alt+Fin", "Control", "Écran suivant"),
    g("Ctrl+Alt+↑", "Control", "Luminosité +"),
    g("Ctrl+Alt+↓", "Control", "Luminosité −"),
    g("Ctrl+Alt+Pause", "Control", "Urgence"),
    g("Alt+Pause", "Control", "Urgence"),
    g("Ctrl+Alt+S", "Control", "Sortie audio suivante"),
    g("Ctrl+Alt+H", "Control", "HUD"),
    g("Ctrl+Alt+M", "Control", "Micro"),
    g("Ctrl+Alt+G", "Control", "Mode jeu"),
    g("Ctrl+Alt+L", "Control", "LED"),
    g("Ctrl+Alt+I", "Control", "Mode IA"),
    g("Ctrl+Alt+PgPréc", "Control", "Appli active : volume +"),
    g("Ctrl+Alt+PgSuiv", "Control", "Appli active : volume −"),
    g("Ctrl+Alt+Début", "Control", "Appli active : son"),
    g("Ctrl+Alt+D", "Control", "HDR"),
    g("Ctrl+Alt+V", "Control", "Entrée vidéo"),
    g("Ctrl+Alt+T", "Tasks", "Widget : montrer / masquer"),
    g("Ctrl+Alt+W", "Tasks", "Widget : cliquable"),
    g("Ctrl+Alt+N", "Tasks", "Saisie rapide"),
    g("Win+Alt+Espace", "Tube", "Lecture / pause"),
    g("Win+Alt+←", "Tube", "−10 s"),
    g("Win+Alt+→", "Tube", "+10 s"),
    g("Win+Alt+↑", "Tube", "Volume +"),
    g("Win+Alt+↓", "Tube", "Volume −"),
    g("Win+Alt+M", "Tube", "Mini-lecteur"),
    g("Win+Alt+H", "Tube", "Demi-écran"),
    g("Win+Alt+N", "Tube", "Muet"),
    g("Ctrl+K", "Toutes", "Palette de commandes"),
    g("F1", "Toutes", "Aide"),
];

/// Forme comparable d'un raccourci écrit à la main : modificateurs dans un ordre fixe, casse ignorée.
fn normaliser(s: &str) -> String {
    let parts: Vec<String> = s.split('+').map(|p| p.trim().to_lowercase()).map(|p| if p == "shift" { "maj".into() } else { p }).collect();
    let mut out: Vec<String> = ["ctrl", "win", "alt", "maj"].iter().filter(|m| parts.iter().any(|p| p == *m)).map(|m| m.to_string()).collect();
    out.extend(parts.into_iter().filter(|p| !["ctrl", "win", "alt", "maj"].contains(&p.as_str())));
    out.join("+")
}

/// Raccourci global d'une **autre** appli (ou réservé partout) qui prend déjà `r`.
pub fn conflit_global(appli: &str, r: &Raccourci) -> Option<&'static Global> {
    let n = normaliser(&r.texte());
    GLOBAUX.iter().find(|g| g.appli != appli && normaliser(g.touches) == n)
}

/// Une ligne de l'éditeur.
#[derive(Clone, Debug, PartialEq)]
pub struct Entree {
    /// Identifiant stable (clé d'enregistrement de l'appli).
    pub id: String,
    pub nom: String,
    pub raccourci: Option<Raccourci>,
    pub defaut: Option<Raccourci>,
    /// Raccourci enregistré qu'egui ne sait pas saisir (Win+…, Impr) : affiché tel quel et
    /// gardé tant que l'utilisateur ne le remplace pas.
    pub texte_libre: Option<String>,
}

impl Entree {
    pub fn new(id: impl Into<String>, nom: impl Into<String>, defaut: Option<Raccourci>) -> Entree {
        Entree { id: id.into(), nom: nom.into(), raccourci: defaut, defaut, texte_libre: None }
    }

    /// Ligne relue depuis le texte enregistré par l'appli : un raccourci qu'egui ne sait pas
    /// saisir (Win+…, Impr) reste affiché tel quel au lieu de « — ».
    pub fn depuis_texte(id: impl Into<String>, nom: impl Into<String>, defaut: Option<Raccourci>, texte: &str) -> Entree {
        let mut e = Entree::new(id, nom, defaut);
        e.raccourci = Raccourci::lire(texte);
        if e.raccourci.is_none() && !texte.trim().is_empty() {
            e.texte_libre = Some(texte.trim().to_string());
        }
        e
    }

    /// Texte à enregistrer (`None` : aucun raccourci).
    pub fn texte(&self) -> Option<String> {
        self.raccourci.map(|r| r.texte()).or_else(|| self.texte_libre.clone())
    }
}

/// Ce qui gêne une ligne.
#[derive(Clone, Debug, PartialEq)]
pub enum Conflit {
    /// Pris par un raccourci global de l'écosystème (ou réservé partout).
    Global(Global),
    /// Même raccourci qu'une autre ligne (son indice).
    Liste(usize),
}

/// Conflits de la ligne `i` de `liste` pour l'appli `appli` (ses propres raccourcis globaux
/// ne comptent pas : ils sont dans la liste).
pub fn conflits(appli: &str, liste: &[Entree], i: usize) -> Vec<Conflit> {
    let Some(r) = liste.get(i).and_then(|e| e.raccourci) else {
        // raccourci non saisissable (Win+…) : comparé en texte aux globaux et à la liste
        let Some(t) = liste.get(i).and_then(|e| e.texte_libre.as_deref()) else { return Vec::new() };
        let mut v: Vec<Conflit> = GLOBAUX.iter().filter(|g| g.appli != appli && g.touches.eq_ignore_ascii_case(t)).map(|g| Conflit::Global(*g)).collect();
        v.extend(liste.iter().enumerate().filter(|(j, e)| *j != i && e.texte_libre.as_deref().is_some_and(|o| o.eq_ignore_ascii_case(t))).map(|(j, _)| Conflit::Liste(j)));
        return v;
    };
    let mut v: Vec<Conflit> = conflit_global(appli, &r).map(|g| Conflit::Global(*g)).into_iter().collect();
    let t = r.texte();
    v.extend(liste.iter().enumerate().filter(|(j, e)| *j != i && e.raccourci.is_some_and(|o| o.texte() == t)).map(|(j, _)| Conflit::Liste(j)));
    v
}

/// Texte d'un conflit (infobulle).
pub fn decrire(c: &Conflit, liste: &[Entree]) -> String {
    match c {
        Conflit::Global(g) => tr!("Pris par {appli} : {action}", appli = crate::i18n::tr(g.appli), action = crate::i18n::tr(g.action)),
        Conflit::Liste(j) => tr!("Déjà pris : {nom}", nom = liste.get(*j).map_or("", |e| e.nom.as_str())),
    }
}

/// Lit la combinaison tapée pendant une capture (et retire les événements clavier de l'image).
/// `Some(None)` : Retour arrière ou Suppr seuls effacent ; Échap seul annule (`None`).
fn capturer(ctx: &egui::Context) -> Option<Option<Option<Raccourci>>> {
    ctx.input_mut(|i| {
        let mut res = None;
        for e in &i.events {
            if let Event::Key { key, physical_key, pressed: true, modifiers, .. } = e {
                let k = crate::keys::effective(*key, *physical_key, *modifiers);
                let seul = !modifiers.ctrl && !modifiers.alt && !modifiers.shift && !modifiers.command;
                res = Some(match k {
                    Key::Escape if seul => None,
                    Key::Backspace | Key::Delete if seul => Some(None),
                    _ => Some(Some(Raccourci::new(*modifiers, k))),
                });
                break;
            }
        }
        if res.is_some() {
            i.events.retain(|e| !matches!(e, Event::Key { .. } | Event::Text(_)));
        }
        res
    })
}

/// Liste des raccourcis : clic sur un raccourci puis touches (Échap annule, Retour arrière
/// efface). Renvoie l'indice de la ligne changée cette image.
pub fn editeur(ui: &mut Ui, p: &Colors, id: egui::Id, appli: &str, liste: &mut [Entree]) -> Option<usize> {
    let mut en_capture: Option<usize> = ui.data(|d| d.get_temp(id));
    let mut change = None;
    if let Some(i) = en_capture.filter(|&i| i < liste.len()) {
        if let Some(res) = capturer(ui.ctx()) {
            if let Some(r) = res {
                if liste[i].raccourci != r || liste[i].texte_libre.is_some() {
                    liste[i].raccourci = r;
                    liste[i].texte_libre = None;
                    change = Some(i);
                }
            }
            en_capture = None;
        }
    }
    egui::Grid::new(id.with("grille")).num_columns(3).spacing([14.0, 6.0]).show(ui, |ui| {
        for i in 0..liste.len() {
            ui.label(&liste[i].nom);
            let capture = en_capture == Some(i);
            let texte = if capture { tr!("Touches…").to_string() } else { liste[i].texte().map_or("—".to_string(), |t| crate::i18n::keys(&t)) };
            let font = egui::FontId::proportional(crate::theme::taille::TEXTE);
            let g = ui.painter().layout_no_wrap(texte, font, if capture { p.accent } else { p.text });
            let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x.max(110.0) + 20.0, ui.spacing().interact_size.y.max(24.0)), Sense::click());
            let fond = if resp.hovered() { p.hover_bg } else { p.soft };
            ui.painter().rect(rect, egui::CornerRadius::same(6), fond, Stroke::new(1.0, if capture { p.accent } else { egui::Color32::TRANSPARENT }), StrokeKind::Inside);
            ui.painter().galley(egui::pos2(rect.left() + 10.0, rect.center().y - g.size().y / 2.0), g, p.text);
            if resp.on_hover_text(tr!("Cliquer puis taper les touches")).clicked() {
                en_capture = if capture { None } else { Some(i) };
            }
            ui.horizontal(|ui| {
                let c = conflits(appli, liste, i);
                if !c.is_empty() {
                    let (r, resp) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
                    icons::paint(ui.painter(), r.shrink(2.0), Icon::Warning, p.live);
                    let t: Vec<String> = c.iter().map(|c| decrire(c, liste)).collect();
                    resp.on_hover_text(t.join("\n"));
                }
                if liste[i].raccourci != liste[i].defaut || liste[i].texte_libre.is_some() {
                    let (r, resp) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::click());
                    icons::paint(ui.painter(), r.shrink(2.0), Icon::Refresh, if resp.hovered() { p.text } else { p.muted });
                    if resp.on_hover_text(tr!("Par défaut")).clicked() {
                        liste[i].raccourci = liste[i].defaut;
                        liste[i].texte_libre = None;
                        change = Some(i);
                    }
                }
            });
            ui.end_row();
        }
    });
    ui.data_mut(|d| match en_capture {
        Some(i) => {
            d.insert_temp(id, i);
        }
        None => d.remove::<usize>(id),
    });
    change
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texte_et_relecture() {
        let r = Raccourci::new(Modifiers::CTRL | Modifiers::ALT, Key::C);
        assert_eq!(r.texte(), "Ctrl+Alt+C");
        assert_eq!(Raccourci::lire("Ctrl+Alt+C"), Some(r));
        assert_eq!(Raccourci::lire("alt+shift+space").map(|r| r.texte()).as_deref(), Some("Alt+Maj+Espace"));
        assert_eq!(Raccourci::lire("Ctrl+Alt+↑").map(|r| r.touche), Some(Key::ArrowUp));
        assert_eq!(Raccourci::lire("Win+Alt+M"), None);
        let e = Entree::depuis_texte("a", "A", None, "Win+Alt+M");
        assert_eq!(e.texte().as_deref(), Some("Win+Alt+M"), "Win+… gardé tel quel");
        assert!(matches!(conflits("Launcher", &[e], 0).as_slice(), [Conflit::Global(g)] if g.appli == "Tube"));
        assert_eq!(Entree::depuis_texte("b", "B", None, "Impr").texte().as_deref(), Some("Impr"));
        assert_eq!(Entree::depuis_texte("c", "C", None, "Ctrl+Alt+C").texte_libre, None);
        assert_eq!(Raccourci::lire("Ctrl+"), None);
        // chaque raccourci global sans Win se relit et garde son texte
        for g in GLOBAUX.iter().filter(|g| !g.touches.starts_with("Win")) {
            let r = Raccourci::lire(g.touches).unwrap_or_else(|| panic!("{}", g.touches));
            assert_eq!(normaliser(&r.texte()), normaliser(g.touches));
        }
    }

    #[test]
    fn conflits_globaux_et_internes() {
        let k = |s: &str| Raccourci::lire(s);
        let liste = vec![
            Entree::new("panneau", "Panneau", k("Ctrl+Alt+C")),
            Entree::new("a", "Copier le chemin", k("Ctrl+Maj+C")),
            Entree::new("b", "Coffre", k("Ctrl+Maj+C")),
            Entree::new("c", "Palette", k("Ctrl+K")),
            Entree::new("d", "Rien", None),
        ];
        // l'Explorateur : Ctrl+Alt+C est au Centre
        let c = conflits("Files", &liste, 0);
        assert!(matches!(&c[..], [Conflit::Global(g)] if g.appli == "Control" && g.action == "Panneau"), "{c:?}");
        // le Centre lui-même : pas de conflit avec son propre raccourci
        assert!(conflits("Control", &liste, 0).is_empty());
        assert_eq!(conflits("Files", &liste, 1), vec![Conflit::Liste(2)]);
        assert_eq!(conflits("Files", &liste, 2), vec![Conflit::Liste(1)]);
        assert!(matches!(&conflits("Files", &liste, 3)[..], [Conflit::Global(g)] if g.appli == "Toutes"));
        assert!(conflits("Files", &liste, 4).is_empty());
        // Maj ou Shift, ordre des modificateurs : même raccourci
        assert!(conflit_global("Files", &Raccourci::new(Modifiers::SHIFT | Modifiers::CTRL, Key::V)).is_some_and(|g| g.appli == "Clip"));
        assert!(decrire(&Conflit::Liste(2), &liste).contains("Coffre"));
    }

    /// Tasks S4 : les raccourcis ajoutés depuis sont signalés aux autres applis.
    #[test]
    fn raccourcis_recents_connus() {
        for (t, appli) in [("Ctrl+Alt+N", "Tasks"), ("Ctrl+Alt+PgPréc", "Control"), ("Ctrl+Alt+PgSuiv", "Control"), ("Ctrl+Alt+Début", "Control"), ("Ctrl+Alt+D", "Control")] {
            assert_eq!(conflit_global("Files", &Raccourci::lire(t).unwrap()).map(|g| g.appli), Some(appli), "{t}");
        }
        // pris par Clip et par Control : chacun voit l'autre
        let v = Raccourci::lire("Ctrl+Alt+V").unwrap();
        assert_eq!((conflit_global("Clip", &v).map(|g| g.appli), conflit_global("Control", &v).map(|g| g.appli)), (Some("Control"), Some("Clip")));
    }

    #[test]
    fn capture_d_une_touche() {
        let ctx = egui::Context::default();
        let id = egui::Id::unique("rac-test");
        let mut liste = vec![Entree::new("a", "Action", None)];
        let p = crate::theme::palette(true);
        // capture en cours sur la ligne 0, puis Ctrl+Alt+J (AZERTY : touche logique)
        let mut out = ctx.run_ui(Default::default(), |ui| {
            editeur(ui, &p, id, "Files", &mut liste);
        });
        out.textures_delta.clear();
        ctx.data_mut(|d| d.insert_temp(id, 0usize));
        let ev = Event::Key { key: Key::J, physical_key: Some(Key::J), pressed: true, repeat: false, modifiers: Modifiers::CTRL | Modifiers::ALT };
        let mut change = None;
        let mut out = ctx.run_ui(egui::RawInput { events: vec![ev], ..Default::default() }, |ui| change = editeur(ui, &p, id, "Files", &mut liste));
        out.textures_delta.clear();
        assert_eq!(change, Some(0));
        assert_eq!(liste[0].raccourci.map(|r| r.texte()).as_deref(), Some("Ctrl+Alt+J"));
        assert_eq!(ctx.data(|d| d.get_temp::<usize>(id)), None, "capture terminée");
    }
}
