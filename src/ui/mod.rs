//! Composants communs (DIRECTION.md §3) : texte tronqué, toasts de barre d'état, contrôle
//! segmenté, modale sur fond assombri, champ de recherche, champ d'autocomplétion et palette
//! de commandes Ctrl+K.
//!
//! Règle des apps respectée : les composants **renvoient** ce qui s'est passé (clic, choix,
//! validation) ; c'est l'app qui applique l'action ensuite.

pub mod bouton;
#[cfg(all(feature = "update", windows))]
pub mod maj;
mod palette;
pub mod raccourcis;
pub use bouton::Bouton;
pub use palette::{Command, Palette, help_window};

use crate::autocomplete::{Autocomplete, Suggestion};
use crate::icons::{self, Icon};
use crate::theme::Palette as Colors;
use egui::{Align2, Color32, CornerRadius, FontId, Frame, Key, Margin, Modifiers, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

// ---------------------------------------------------------------------------------------------
// Texte
// ---------------------------------------------------------------------------------------------

/// Texte sur une ligne, tronqué avec « … » au-delà de `max_w` (explorateur `ui::trunc`).
pub fn trunc(ui: &Ui, text: &str, font: FontId, color: Color32, max_w: f32) -> Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_w.max(8.0));
    ui.painter().layout_job(job)
}

/// Peint un texte tronqué, aligné à gauche à `x`, centré verticalement dans `rect`.
pub fn paint_text_left(ui: &Ui, rect: Rect, x: f32, text: &str, font: FontId, color: Color32, max_w: f32) {
    let g = trunc(ui, text, font, color, max_w);
    let y = rect.center().y - g.size().y / 2.0;
    ui.painter().galley(pos2(x, y), g, color);
}

/// Peint un texte aligné à droite sur `right`, centré verticalement dans `rect`.
pub fn paint_text_right(ui: &Ui, rect: Rect, right: f32, text: &str, font: FontId, color: Color32) {
    ui.painter().text(pos2(right, rect.center().y), Align2::RIGHT_CENTER, text, font, color);
}

/// Durée écoulée lisible : « 3 s », « 2 min », « 5 h », « 4 j ».
pub fn ago(secs: f32) -> String {
    let s = secs.max(0.0) as u64;
    match s {
        0..60 => crate::tr!("{n} s", n = s),
        60..3600 => crate::tr!("{n} min", n = s / 60),
        3600..86_400 => crate::tr!("{n} h", n = s / 3600),
        _ => crate::tr!("{n} j", n = s / 86_400),
    }
}

/// Texte avec les caractères trouvés par la recherche floue en couleur d'accent (et en gras si
/// la famille `bold` est installée), tronqué à `max_w`.
pub fn highlighted(ui: &Ui, text: &str, query: &str, font: FontId, color: Color32, accent: Color32, max_w: f32) -> Arc<egui::Galley> {
    let marks = crate::fuzzy::highlight(text, query);
    let mut job = egui::text::LayoutJob::default();
    let mut on = false;
    let mut run = String::new();
    let flush = |job: &mut egui::text::LayoutJob, run: &mut String, on: bool| {
        if !run.is_empty() {
            let fmt = egui::TextFormat { font_id: font.clone(), color: if on { accent } else { color }, ..Default::default() };
            job.append(run, 0.0, fmt);
            run.clear();
        }
    };
    let mut k = 0;
    for (i, c) in text.chars().enumerate() {
        let m = k < marks.len() && marks[k] == i;
        if m {
            k += 1;
        }
        if m != on {
            flush(&mut job, &mut run, on);
            on = m;
        }
        run.push(c);
    }
    flush(&mut job, &mut run, on);
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_w.max(8.0));
    ui.painter().layout_job(job)
}

/// En-tête de section : 11 px, MAJUSCULES, `muted`.
pub fn section_header(ui: &mut Ui, p: &Colors, text: &str) -> Response {
    ui.label(egui::RichText::new(text.to_uppercase()).size(crate::theme::taille::ENTETE).strong().color(p.muted))
}

// ---------------------------------------------------------------------------------------------
// Toasts
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Ok,
    Error,
}

#[derive(Clone, Debug)]
pub struct Toast {
    pub msg: String,
    pub kind: ToastKind,
    /// Première image où il a été montré : sa durée part de là.
    vu: Option<Instant>,
    ttl: Duration,
}

impl Toast {
    fn reste(&self) -> Duration {
        self.ttl.saturating_sub(self.vu.map_or(Duration::ZERO, |v| v.elapsed()))
    }
}

/// File de messages éphémères affichés dans la barre d'état (le plus récent d'abord).
/// Aucun sondage : un seul `request_repaint_after` jusqu'à la prochaine expiration.
/// Un message émis fenêtre cachée attend d'être dessiné ([`Toasts::ui`]) pour commencer à compter.
#[derive(Default)]
pub struct Toasts {
    items: VecDeque<Toast>,
}

impl Toasts {
    pub fn push(&mut self, msg: impl Into<String>, kind: ToastKind) {
        let ttl = Duration::from_secs(if kind == ToastKind::Error { 8 } else { 4 });
        self.items.push_front(Toast { msg: msg.into(), kind, vu: None, ttl });
        self.items.truncate(4);
    }
    pub fn info(&mut self, msg: impl Into<String>) {
        self.push(msg, ToastKind::Info);
    }
    pub fn ok(&mut self, msg: impl Into<String>) {
        self.push(msg, ToastKind::Ok);
    }
    pub fn error(&mut self, msg: impl Into<String>) {
        self.push(msg, ToastKind::Error);
    }
    /// Message affiché en ce moment.
    pub fn current(&self) -> Option<&Toast> {
        self.items.iter().find(|t| !t.reste().is_zero())
    }

    /// Dessine le toast courant (à placer dans la barre d'état), coupé par « … » à la place
    /// disponible : le texte entier est au survol, qui le retient. Il s'estompe sur ses 400
    /// dernières ms. Un clic le ferme.
    pub fn ui(&mut self, ui: &mut Ui, p: &Colors) {
        self.items.retain(|t| !t.reste().is_zero());
        for t in &mut self.items {
            t.vu.get_or_insert_with(Instant::now);
        }
        let Some(t) = self.items.front_mut() else { return };
        let left = t.reste();
        let alpha = (left.as_secs_f32() / 0.4).min(1.0);
        let (color, icon) = match t.kind {
            ToastKind::Info => (p.text, Icon::Info),
            ToastKind::Ok => (p.add, Icon::Check),
            ToastKind::Error => (p.del, Icon::Warning),
        };
        let color = color.gamma_multiply(alpha);
        let r = ui
            .horizontal(|ui| {
                let (ir, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                icons::paint(ui.painter(), ir, icon, color);
                let g = trunc(ui, &t.msg, FontId::proportional(crate::theme::taille::ETAT), color, ui.available_width());
                let coupe = g.elided;
                let r = ui.label(g);
                if coupe && r.hovered() {
                    t.vu = Some(Instant::now());
                }
                if coupe { r.on_hover_text(&t.msg) } else { r }
            })
            .inner;
        if r.interact(Sense::click()).clicked() {
            self.items.pop_front();
        }
        // réveil pour le fondu puis l'expiration, sans sondage
        let wake = if left > Duration::from_millis(400) { left - Duration::from_millis(400) } else { Duration::from_millis(16) };
        ui.ctx().request_repaint_after(wake);
    }
}

// ---------------------------------------------------------------------------------------------
// Contrôle segmenté
// ---------------------------------------------------------------------------------------------

/// Contrôle segmenté (Bureau / Dev de l'explorateur). Renvoie vrai si la sélection a changé.
pub fn segmented(ui: &mut Ui, p: &Colors, current: &mut usize, items: &[(Option<Icon>, &str)]) -> bool {
    let mut changed = false;
    Frame::new().fill(p.soft).corner_radius(CornerRadius::same(9)).inner_margin(Margin::same(3)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for (i, (icon, label)) in items.iter().enumerate() {
                let on = i == *current;
                let font = FontId::proportional(crate::theme::taille::TEXTE);
                let color = if on { p.text } else { p.muted };
                let g = ui.painter().layout_no_wrap(label.to_string(), font, color);
                let iw = if icon.is_some() { 22.0 } else { 0.0 };
                let w = g.size().x + iw + 20.0;
                let (rect, r) = ui.allocate_exact_size(vec2(w, 28.0), Sense::click());
                let fill = if on { p.seg_on() } else if r.hovered() { p.hover_bg } else { Color32::TRANSPARENT };
                ui.painter().rect_filled(rect, CornerRadius::same(7), fill);
                let mut x = rect.left() + 10.0;
                if let Some(ic) = icon {
                    icons::paint(ui.painter(), Rect::from_center_size(pos2(x + 8.0, rect.center().y), vec2(16.0, 16.0)), *ic, color);
                    x += iw;
                }
                ui.painter().galley(pos2(x, rect.center().y - g.size().y / 2.0), g, color);
                if r.clicked() && !on {
                    *current = i;
                    changed = true;
                }
            }
        });
    });
    changed
}

// ---------------------------------------------------------------------------------------------
// Modale
// ---------------------------------------------------------------------------------------------

/// Résultat d'une modale.
pub struct Modal<R> {
    pub inner: R,
    /// Clic sur le fond ou Échap : l'app doit fermer la modale.
    pub close: bool,
}

/// Marge et bord du cadre d'une modale, des deux côtés.
const CADRE_MODALE: f32 = 22.0;

/// Fenêtre modale sur fond assombri, centrée horizontalement, à `top` px du haut (moins si la
/// fenêtre est petite). `width` : largeur du contenu, réduite à la place disponible.
/// Échap et clic sur le fond demandent la fermeture.
pub fn modal<R>(ctx: &egui::Context, id: &str, p: &Colors, width: f32, top: f32, add: impl FnOnce(&mut Ui) -> R) -> Modal<R> {
    let screen = ctx.content_rect();
    let w = width.min(screen.width() - 32.0 - CADRE_MODALE);
    let top = haut_modale(screen.height(), top);
    let esc = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
    let backdrop = egui::Area::new(egui::Id::unique((id, "fond"))).order(egui::Order::Foreground).fade_in(false).fixed_pos(screen.min).show(ctx, |ui| {
        let (r, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
        ui.painter().rect_filled(r, CornerRadius::ZERO, Color32::from_black_alpha(90));
        resp.clicked()
    });
    let inner = egui::Area::new(egui::Id::unique(id))
        .order(egui::Order::Tooltip)
        .fade_in(false) // apparition immédiate : réponse en moins d'une image
        .fixed_pos(pos2(screen.center().x - (w + CADRE_MODALE) / 2.0, screen.top() + top))
        .show(ctx, |ui| {
            Frame::new()
                .fill(p.popup)
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(CornerRadius::same(crate::theme::arrondi::CARTE))
                .inner_margin(Margin::same(10))
                .shadow(egui::Shadow { offset: [0, 12], blur: 40, spread: 0, color: Color32::from_black_alpha(70) })
                .show(ui, |ui| {
                    ui.set_width(w);
                    add(ui)
                })
                .inner
        })
        .inner;
    Modal { inner, close: esc || backdrop.inner }
}

/// Distance au haut de la fenêtre : `top`, ou 13 % de la hauteur dans une petite fenêtre.
fn haut_modale(hauteur: f32, top: f32) -> f32 {
    top.min(hauteur * 0.13).round()
}

// ---------------------------------------------------------------------------------------------
// Champ de recherche
// ---------------------------------------------------------------------------------------------

/// Champ de recherche : loupe à gauche, × pour vider à droite, fond `champ()`, bord
/// `accent` quand il a le focus. Renvoie la réponse du `TextEdit`.
pub fn search_field(ui: &mut Ui, p: &Colors, id: egui::Id, text: &mut String, hint: &str, width: f32) -> Response {
    let h = 32.0;
    let (rect, _) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
    let focused = ui.memory(|m| m.has_focus(id));
    ui.painter().rect(rect, CornerRadius::same(8), p.champ(), if focused { Stroke::new(1.0, p.accent) } else { Stroke::NONE }, StrokeKind::Inside);
    icons::paint(ui.painter(), Rect::from_center_size(pos2(rect.left() + 16.0, rect.center().y), vec2(16.0, 16.0)), Icon::Search, p.muted);
    let clear_w = if text.is_empty() { 0.0 } else { 26.0 };
    let er = Rect::from_min_max(pos2(rect.left() + 30.0, rect.top()), pos2(rect.right() - 6.0 - clear_w, rect.bottom()));
    // Le TextEdit est dessiné dans un Ui enfant qui ne touche pas au curseur du parent : avec
    // `ui.put`, le curseur reculait au bord droit du TextEdit (avant le bouton ×) et le widget
    // suivant chevauchait le cadre de ~26 px (défaut signalé par le lecteur).
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(er).layout(egui::Layout::left_to_right(egui::Align::Center)));
    let resp = child.add(
        egui::TextEdit::singleline(text)
            .id(id)
            .hint_text(hint)
            .frame(Frame::NONE)
            // largeur et marge explicites : sinon le TextEdit prend sa largeur par défaut + marge
            .desired_width(er.width())
            .margin(Margin::ZERO)
            .font(FontId::proportional(crate::theme::taille::TEXTE))
            .align(egui::Align2::LEFT_CENTER),
    );
    if !text.is_empty() {
        let cr = Rect::from_center_size(pos2(rect.right() - 17.0, rect.center().y), vec2(22.0, 22.0));
        let c = ui.interact(cr, id.with("vider"), Sense::click());
        if c.hovered() {
            ui.painter().rect_filled(cr, CornerRadius::same(6), p.hover_bg);
        }
        icons::paint(ui.painter(), cr.shrink(5.0), Icon::Close, p.muted);
        if c.on_hover_text(crate::tr!("Effacer (Échap)")).clicked() {
            text.clear();
            resp.request_focus();
        }
    }
    if focused && !text.is_empty() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        text.clear();
    }
    resp
}

// ---------------------------------------------------------------------------------------------
// Champ d'autocomplétion
// ---------------------------------------------------------------------------------------------

/// État d'un champ d'autocomplétion (à garder dans l'app, un par champ).
#[derive(Default)]
pub struct AutoField {
    pub suggestions: Vec<Suggestion>,
    /// Suggestion surlignée (↑↓), `None` = la saisie.
    pub sel: Option<usize>,
    /// (saisie, version des données) des suggestions affichées.
    last: Option<(String, u64)>,
    open: bool,
}

/// Ce qui s'est passé dans le champ.
pub struct AutoResponse {
    pub response: Response,
    /// Entrée : texte validé (déjà enregistré dans l'historique par l'app si elle le veut).
    pub submitted: Option<String>,
    /// Tab a complété le texte.
    pub completed: bool,
}

/// Champ de recherche avec suggestions floues (historique + candidats) dans une liste
/// déroulante. ↑↓ choisit, **Tab complète**, Entrée valide, Échap ferme la liste.
#[allow(clippy::too_many_arguments)]
pub fn autocomplete_field(ui: &mut Ui, p: &Colors, id: egui::Id, state: &mut AutoField, ac: &Autocomplete, text: &mut String, hint: &str, width: f32) -> AutoResponse {
    let focused = ui.memory(|m| m.has_focus(id));
    let mut completed = false;
    let mut submitted = None;
    // Touches lues AVANT le TextEdit (sinon Tab ferait perdre le focus, ↑↓ bougeraient le curseur).
    if focused && state.open && !state.suggestions.is_empty() {
        let n = state.suggestions.len();
        let (up, down, tab, esc) = ui.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::ArrowUp),
                i.consume_key(Modifiers::NONE, Key::ArrowDown),
                i.consume_key(Modifiers::NONE, Key::Tab),
                i.consume_key(Modifiers::NONE, Key::Escape),
            )
        });
        if down {
            state.sel = Some(state.sel.map_or(0, |s| (s + 1).min(n - 1)));
        }
        if up {
            state.sel = state.sel.and_then(|s| s.checked_sub(1));
        }
        if esc {
            state.open = false;
        }
        if tab {
            if let Some(t) = ac.complete(text, &state.suggestions, state.sel) {
                *text = t;
                completed = true;
                state.sel = None;
                set_cursor_end(ui.ctx(), id, text);
            }
        }
    } else if focused && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown)) {
        state.open = true;
    }
    let resp = search_field(ui, p, id, text, hint, width);
    if resp.has_focus() && ui.input(|i| i.key_pressed(Key::Enter)) || resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
        let t = state.sel.and_then(|s| state.suggestions.get(s)).map(|s| s.text.clone()).unwrap_or_else(|| text.clone());
        *text = t.clone();
        submitted = Some(t);
        state.open = false;
        state.sel = None;
    }
    if resp.changed() {
        state.open = true;
        state.sel = None;
    }
    // Suggestions recalculées quand la saisie OU les données changent (candidats arrivés après la frappe).
    let key = (text.clone(), ac.generation());
    if state.last.as_ref() != Some(&key) {
        state.suggestions = ac.suggest(text, 8);
        state.last = Some(key);
    }
    let show = (resp.has_focus() || completed) && state.open && !state.suggestions.is_empty();
    if show {
        let top_left = resp.rect.left_bottom() + vec2(-30.0, 6.0);
        let w = width;
        let mut clicked = None;
        egui::Area::new(id.with("liste")).order(egui::Order::Foreground).fade_in(false).fixed_pos(top_left).show(ui.ctx(), |ui| {
            Frame::new()
                .fill(p.popup)
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(4))
                .shadow(egui::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(50) })
                .show(ui, |ui| {
                    ui.set_width(w - 8.0);
                    for (i, s) in state.suggestions.iter().enumerate() {
                        let (rect, r) = ui.allocate_exact_size(vec2(w - 8.0, 28.0), Sense::click());
                        let on = state.sel == Some(i);
                        if on || r.hovered() {
                            ui.painter().rect_filled(rect, CornerRadius::same(6), if on { p.sel_bg } else { p.hover_bg });
                        }
                        let ic = if s.past { Icon::History } else { Icon::Search };
                        icons::paint(ui.painter(), Rect::from_center_size(pos2(rect.left() + 14.0, rect.center().y), vec2(14.0, 14.0)), ic, p.muted);
                        let g = highlighted(ui, &s.text, text, FontId::proportional(crate::theme::taille::TEXTE), p.text, p.accent, rect.width() - 40.0);
                        ui.painter().galley(pos2(rect.left() + 30.0, rect.center().y - g.size().y / 2.0), g, p.text);
                        if r.clicked() {
                            clicked = Some(i);
                        }
                    }
                    ui.label(egui::RichText::new(crate::tr!("Tab compléter · ↑↓ choisir · Entrée valider")).size(11.0).color(p.muted));
                });
        });
        if let Some(i) = clicked {
            let t = state.suggestions[i].text.clone();
            *text = t.clone();
            submitted = Some(t);
            state.open = false;
            resp.request_focus();
            set_cursor_end(ui.ctx(), id, text);
        }
    }
    AutoResponse { response: resp, submitted, completed }
}

/// Place le curseur en fin de texte (après une complétion).
pub(crate) fn set_cursor_end(ctx: &egui::Context, id: egui::Id, text: &str) {
    // état absent (1ʳᵉ ouverture) : on le crée, sinon le curseur partirait au début
    let mut st = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
    let end = egui::text::CCursor::new(text.chars().count());
    st.cursor.set_char_range(Some(egui::text::CCursorRange::one(end)));
    st.store(ctx, id);
}

/// Point d'ancrage utile : coin d'un rectangle décalé (pour placer un menu ⋯).
pub fn below(r: Rect, dx: f32) -> Pos2 {
    r.left_bottom() + vec2(dx, 4.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(ctx: &egui::Context, events: Vec<egui::Event>, f: impl FnMut(&mut Ui)) {
        let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0))), events, ..Default::default() };
        let _ = crate::image_d_essai(ctx, raw, f);
    }

    /// Le champ occupe exactement sa largeur, avec ou sans texte (bouton ×), et le widget
    /// suivant commence après le cadre (avant : il le chevauchait de ~26 px).
    #[test]
    fn champ_de_recherche_dans_sa_zone() {
        let ctx = egui::Context::default();
        let p = crate::theme::palette(false);
        for initial in ["", "texte assez long pour remplir le champ de recherche"] {
            let mut t = initial.to_string();
            let mut used = 0.0;
            frame(&ctx, vec![], |ui| {
                ui.horizontal(|ui| {
                    let x0 = ui.cursor().left();
                    let r = search_field(ui, &p, egui::Id::unique("s"), &mut t, "x", 200.0);
                    assert!(r.rect.right() <= x0 + 200.0 + 0.5, "TextEdit déborde : {:?}", r.rect);
                    used = ui.min_rect().width();
                    let next = ui.label("suite").rect.left();
                    assert!(next >= x0 + 200.0, "le widget suivant commence à {next}, dans le cadre (fin à {})", x0 + 200.0);
                });
            });
            assert!(used <= 200.5, "le champ occupe {used} px au lieu de 200");
        }
    }

    fn image(ctx: &egui::Context, w: f32, h: f32, mut events: Vec<egui::Event>, f: impl FnMut(&mut Ui)) -> egui::FullOutput {
        events.insert(0, egui::Event::WindowFocused(true));
        crate::image_d_essai(ctx, egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(w, h))), events, ..Default::default() }, f)
    }
    fn textes(s: &[egui::epaint::ClippedShape]) -> Vec<(Rect, String)> {
        fn voir(s: &egui::Shape, v: &mut Vec<(Rect, String)>) {
            match s {
                egui::Shape::Text(t) => v.push((t.visual_bounding_rect(), t.galley.rows.iter().map(|r| r.text()).collect())),
                egui::Shape::Vec(l) => l.iter().for_each(|s| voir(s, v)),
                _ => {}
            }
        }
        let mut v = Vec::new();
        s.iter().for_each(|s| voir(&s.shape, &mut v));
        v
    }

    /// Lookout S1 : un message trop long est coupé à la place disponible, et le survol montre tout.
    #[test]
    fn toast_coupe_et_survol() {
        let p = crate::theme::palette(false);
        let ctx = egui::Context::default();
        ctx.set_fonts(egui::FontDefinitions::default());
        let mut t = Toasts::default();
        let long = "Impossible d'enregistrer les réglages : le fichier est utilisé par un autre programme, réessayez plus tard";
        t.error(long);
        let mut pos = pos2(-10.0, -10.0);
        let mut dernier = Vec::new();
        for i in 0..40 {
            // le pointeur se pose sur le message puis ne bouge plus ; l'horloge d'egui avance de 100 ms
            let events = if i < 3 { vec![egui::Event::PointerMoved(pos)] } else { vec![] };
            let entree = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(350.0, 300.0))), time: Some(i as f64 * 0.1), focused: true, events, ..Default::default() };
            let o = crate::image_d_essai(&ctx, entree, |ui| {
                ui.horizontal(|ui| t.ui(ui, &p));
            });
            dernier = textes(&o.shapes);
            let (r, s) = dernier[0].clone();
            assert!(r.right() <= 350.0 && s.ends_with('…'), "{r:?} {s}");
            pos = r.center();
        }
        let tout: String = dernier[1..].iter().map(|t| t.1.as_str()).collect::<String>().replace(' ', "");
        assert!(tout.contains(&long.replace(' ', "")), "infobulle : {dernier:?}");
        // court : ni coupé ni infobulle
        let mut t = Toasts::default();
        t.ok("Copié");
        let o = image(&ctx, 350.0, 300.0, vec![], |ui| t.ui(ui, &p));
        assert_eq!(textes(&o.shapes).last().unwrap().1, "Copié");
    }

    /// Clip S2 : émis fenêtre cachée, un message dure depuis sa première image, pas depuis son
    /// émission ; deux messages émis ensemble vieillissent ensemble.
    #[test]
    fn toast_compte_depuis_l_affichage() {
        let p = crate::theme::palette(false);
        let ctx = egui::Context::default();
        ctx.set_fonts(egui::FontDefinitions::default());
        let mut t = Toasts::default();
        t.info("un");
        t.info("deux");
        assert!(t.items.iter().all(|t| t.vu.is_none()) && t.current().is_some_and(|t| t.msg == "deux"));
        image(&ctx, 350.0, 300.0, vec![], |ui| t.ui(ui, &p));
        assert!(t.items.iter().all(|t| t.vu.is_some()));
        let avant = Instant::now() - Duration::from_secs(5);
        t.items.iter_mut().for_each(|t| t.vu = Some(avant));
        assert!(t.current().is_none(), "4 s après l'affichage : fini");
        image(&ctx, 350.0, 300.0, vec![], |ui| t.ui(ui, &p));
        assert!(t.items.is_empty());
    }

    /// Tasks S2 : une modale garde la même marge des deux côtés, même en fenêtre étroite.
    #[test]
    fn modale_centree() {
        let p = crate::theme::palette(false);
        for (large, haut) in [(350.0, 300.0), (900.0, 700.0)] {
            let ctx = egui::Context::default();
            ctx.set_fonts(egui::FontDefinitions::default());
            for _ in 0..2 {
                image(&ctx, large, haut, vec![], |ui| {
                    modal(ui.ctx(), "essai", &p, 560.0, 70.0, |ui| ui.allocate_space(vec2(ui.available_width(), 40.0)));
                });
            }
            let r = ctx.memory(|m| m.area_rect(egui::Id::unique("essai"))).unwrap();
            assert!((r.left() - (large - r.right())).abs() <= 1.0 && r.left() >= 15.0, "{large} : {r:?}");
        }
    }

    /// Candidats arrivés après la frappe : la liste se remplit sans nouvelle touche.
    #[test]
    fn candidats_tardifs() {
        let ctx = egui::Context::default();
        let p = crate::theme::palette(false);
        let mut ac = Autocomplete::default();
        let mut st = AutoField::default();
        let mut t = String::new();
        let id = egui::Id::unique("a");
        let run = |ac: &Autocomplete, st: &mut AutoField, t: &mut String, ev: Vec<egui::Event>| {
            frame(&ctx, ev, |ui| {
                autocomplete_field(ui, &p, id, st, ac, t, "", 200.0);
            });
        };
        ctx.memory_mut(|m| m.request_focus(id));
        run(&ac, &mut st, &mut t, vec![]);
        run(&ac, &mut st, &mut t, vec![egui::Event::Text("tel".into())]);
        assert_eq!(t, "tel");
        assert!(st.suggestions.is_empty());
        ac.set_candidates(["Téléchargements".to_string()]);
        run(&ac, &mut st, &mut t, vec![]);
        assert_eq!(st.suggestions.first().map(|s| s.text.as_str()), Some("Téléchargements"));
    }
}
