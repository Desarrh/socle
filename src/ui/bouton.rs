//! Boutons du socle : principal (accent), secondaire, icône. Relief discret (dégradé léger,
//! liseré clair en haut, ombre courte), états soignés (survol, pressé, actif, désactivé,
//! focus clavier) et variante « verre invisible » (plus de fond : un trait fin, texte détouré)
//! quand l'utilisateur a mis le verre à 0 %.
//!
//! ```ignore
//! if Bouton::principal("Mettre en fond").icone(Icon::Image).show(ui, &p).clicked() { … }
//! Bouton::secondaire("Annuler").show(ui, &p);
//! Bouton::icone(Icon::Settings).infobulle("Réglages").show(ui, &p);
//! ```

use crate::icons::{self, Icon};
use crate::theme::{Palette as Colors, blend};
use egui::{Align2, Color32, CornerRadius, FontId, Id, Pos2, Rect, Response, Sense, Stroke, StrokeKind, TextureHandle, Ui, pos2, vec2};

/// Variante de bouton.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Genre {
    /// Action principale : fond d'accent (une par zone, au plus).
    Principal,
    /// Action courante.
    Secondaire,
    /// Icône seule, carrée.
    Icone,
}

/// État visuel (pour les planches, ou un dessin à la main).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Etat {
    pub survol: bool,
    pub presse: bool,
    /// Bouton bascule enclenché, ou onglet choisi.
    pub actif: bool,
    pub desactive: bool,
    pub focus: bool,
}

/// Hauteur par défaut (points).
pub const HAUTEUR: f32 = 32.0;
/// Arrondi : sobre, pas de pilule.
pub const ARRONDI: f32 = 8.0;

/// Un bouton à construire puis afficher.
pub struct Bouton<'a> {
    genre: Genre,
    texte: &'a str,
    icone: Option<Icon>,
    actif: bool,
    desactive: bool,
    invisible: bool,
    hauteur: f32,
    infobulle: Option<&'a str>,
}

impl<'a> Bouton<'a> {
    pub fn principal(texte: &'a str) -> Self {
        Self::new(Genre::Principal, texte, None)
    }
    pub fn secondaire(texte: &'a str) -> Self {
        Self::new(Genre::Secondaire, texte, None)
    }
    pub fn icone(i: Icon) -> Self {
        Self::new(Genre::Icone, "", Some(i))
    }
    fn new(genre: Genre, texte: &'a str, icone: Option<Icon>) -> Self {
        Bouton { genre, texte, icone, actif: false, desactive: false, invisible: false, hauteur: HAUTEUR, infobulle: None }
    }
    /// Icône devant le texte.
    pub fn avec_icone(mut self, i: Icon) -> Self {
        self.icone = Some(i);
        self
    }
    pub fn actif(mut self, v: bool) -> Self {
        self.actif = v;
        self
    }
    pub fn desactive(mut self, v: bool) -> Self {
        self.desactive = v;
        self
    }
    /// Verre invisible : passer `hab.verre_invisible()`.
    pub fn invisible(mut self, v: bool) -> Self {
        self.invisible = v;
        self
    }
    pub fn hauteur(mut self, h: f32) -> Self {
        self.hauteur = h;
        self
    }
    pub fn infobulle(mut self, t: &'a str) -> Self {
        self.infobulle = Some(t);
        self
    }

    /// Largeur que prendra le bouton.
    pub fn largeur(&self, ui: &Ui) -> f32 {
        if self.genre == Genre::Icone {
            return self.hauteur;
        }
        let tw = if self.texte.is_empty() { 0.0 } else { ui.painter().layout_no_wrap(self.texte.to_string(), police(self.hauteur), Color32::WHITE).size().x };
        let iw = if self.icone.is_some() { 16.0 + if self.texte.is_empty() { 0.0 } else { 8.0 } } else { 0.0 };
        (tw + iw + 2.0 * marge(self.hauteur)).ceil()
    }

    pub fn show(self, ui: &mut Ui, p: &Colors) -> Response {
        let (r, resp) = ui.allocate_exact_size(vec2(self.largeur(ui), self.hauteur), if self.desactive { Sense::hover() } else { Sense::click() });
        let e = Etat { survol: resp.hovered(), presse: resp.is_pointer_button_down_on(), actif: self.actif, desactive: self.desactive, focus: resp.has_focus() };
        peindre(ui, r, self.genre, e, self.invisible, self.texte, self.icone, p);
        let resp = if self.desactive { resp } else { resp.on_hover_cursor(egui::CursorIcon::PointingHand) };
        match self.infobulle {
            Some(t) => resp.on_hover_text(t),
            None => resp,
        }
    }
}

fn police(h: f32) -> FontId {
    FontId::proportional((h * 0.42).round().max(12.0))
}
fn marge(h: f32) -> f32 {
    (h * 0.44).round()
}

fn eclaircir(c: Color32, t: f32) -> Color32 {
    blend(c, Color32::from_rgba_unmultiplied(255, 255, 255, c.a()), t)
}
fn assombrir(c: Color32, t: f32) -> Color32 {
    blend(c, Color32::from_rgba_unmultiplied(0, 0, 0, c.a()), t)
}

/// Dégradé vertical à coins arrondis : texture de 32 px gardée dans la mémoire d'egui.
fn degrade(ui: &Ui, r: Rect, haut: Color32, bas: Color32, rayon: f32) {
    let id = Id::unique("socle.bouton.degrade").with((haut, bas));
    let tex = ui.ctx().data(|d| d.get_temp::<TextureHandle>(id)).unwrap_or_else(|| {
        let n = 32;
        let px: Vec<Color32> = (0..n).map(|i| blend(haut, bas, i as f32 / (n - 1) as f32)).collect();
        let t = ui.ctx().load_texture("socle-bouton", egui::ColorImage::new([1, n], px), egui::TextureOptions::LINEAR);
        ui.ctx().data_mut(|d| d.insert_temp(id, t.clone()));
        t
    });
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    ui.painter().add(egui::epaint::RectShape::filled(r, CornerRadius::same(rayon as u8), Color32::WHITE).with_texture(tex.id(), uv));
}

/// Texte (ou icône) détouré : 4 copies décalées d'un pixel, pour rester lisible sans fond.
fn detoure(ui: &Ui, f: impl Fn(Pos2, Color32), pos: Pos2, c: Color32, ombre: Color32) {
    let d = 1.0 / ui.ctx().pixels_per_point();
    for o in [vec2(-d, 0.0), vec2(d, 0.0), vec2(0.0, -d), vec2(0.0, d), vec2(-d, -d), vec2(d, -d), vec2(-d, d), vec2(d, d)] {
        f(pos + o, ombre);
    }
    f(pos, c);
}

/// Peint un bouton dans `r` avec l'état donné (sans interaction : planches, dessin à la main).
pub fn peindre(ui: &Ui, r: Rect, genre: Genre, e: Etat, invisible: bool, texte: &str, icone: Option<Icon>, p: &Colors) {
    let sombre = p.dark;
    let rayon = ARRONDI.min(r.height() / 2.0);
    let pt = ui.painter();
    let mut contenu = p.text;
    let ombre_de = |c: Color32| if { let [r, g, b, _] = c.to_srgba_unmultiplied(); crate::theme::couleur::luminance(Color32::from_rgb(r, g, b)) } > 0.3 { Color32::from_black_alpha(120) } else { Color32::from_white_alpha(170) };

    if invisible {
        // verre invisible : pas de fond, un trait fin ; le survol pose un voile léger
        let voile = if sombre { Color32::WHITE } else { Color32::BLACK };
        if e.presse {
            pt.rect_filled(r, CornerRadius::same(rayon as u8), voile.gamma_multiply(0.16));
        } else if e.survol || e.actif {
            pt.rect_filled(r, CornerRadius::same(rayon as u8), voile.gamma_multiply(0.09));
        }
        let trait_ = match genre {
            Genre::Principal => Stroke::new(1.5, p.accent),
            _ if e.actif => Stroke::new(1.5, p.accent),
            Genre::Icone if !e.survol => Stroke::NONE,
            _ => Stroke::new(1.0, voile.gamma_multiply(if sombre { 0.55 } else { 0.45 })),
        };
        pt.rect_stroke(r, CornerRadius::same(rayon as u8), trait_, StrokeKind::Inside);
        if genre == Genre::Principal || e.actif {
            contenu = if sombre { eclaircir(p.accent, 0.35) } else { assombrir(p.accent, 0.2) };
        }
    } else {
        // fond : dégradé léger (plus clair en haut), inversé et plus sombre quand pressé
        let (fond, bord, reflet) = match genre {
            Genre::Principal => {
                contenu = p.on_accent;
                (p.accent, assombrir(p.accent, 0.38), Color32::WHITE.gamma_multiply(if sombre { 0.30 } else { 0.38 }))
            }
            _ if e.actif => {
                let f = if sombre { blend(Color32::from_rgb(0x2E, 0x31, 0x38), p.accent, 0.26) } else { blend(Color32::WHITE, p.accent, 0.14) };
                (f, p.accent.gamma_multiply(0.75), Color32::WHITE.gamma_multiply(if sombre { 0.10 } else { 0.8 }))
            }
            _ if sombre => (Color32::from_rgb(0x33, 0x36, 0x3E), Color32::from_black_alpha(110), Color32::WHITE.gamma_multiply(0.11)),
            _ => (Color32::from_rgb(0xFB, 0xFB, 0xFC), Color32::from_black_alpha(38), Color32::WHITE),
        };
        let fond = if e.survol && !e.presse && !e.desactive { if sombre || genre == Genre::Principal { eclaircir(fond, 0.07) } else { assombrir(fond, 0.025) } } else { fond };
        let (haut, bas) = if e.presse { (assombrir(fond, 0.10), assombrir(fond, 0.02)) } else { (eclaircir(fond, if sombre { 0.06 } else { 0.03 }), assombrir(fond, if sombre { 0.05 } else { 0.035 })) };
        if !e.presse && !e.desactive {
            // ombre courte, une seule
            pt.add(egui::Shadow { offset: [0, 1], blur: 3, spread: 0, color: Color32::from_black_alpha(if sombre { 90 } else { 28 }) }.as_shape(r, CornerRadius::same(rayon as u8)));
        }
        degrade(ui, r, haut, bas, rayon);
        if !e.presse {
            // liseré clair en haut, à l'intérieur
            let y = r.top() + 1.0;
            pt.hline((r.left() + rayon * 0.7)..=(r.right() - rayon * 0.7), y, Stroke::new(1.0, reflet));
        }
        pt.rect_stroke(r, CornerRadius::same(rayon as u8), Stroke::new(1.0, bord), StrokeKind::Inside);
        if e.actif && genre != Genre::Principal {
            contenu = p.text;
        }
    }
    if e.desactive && !invisible {
        // voile de désactivation sur le fond
        let voile = if sombre { Color32::from_black_alpha(70) } else { Color32::from_white_alpha(120) };
        pt.rect_filled(r, CornerRadius::same(rayon as u8), voile);
    }
    if e.focus {
        pt.rect_stroke(r.expand(2.5), CornerRadius::same((rayon + 2.5) as u8), Stroke::new(1.5, p.accent), StrokeKind::Outside);
    }

    // contenu : icône puis texte, centrés ; enfoncé d'un demi-point quand pressé
    let dy = if e.presse { 0.5 } else { 0.0 };
    let font = police(r.height());
    let g = (!texte.is_empty()).then(|| pt.layout_no_wrap(texte.to_string(), font.clone(), contenu));
    let iw = if icone.is_some() { 16.0 } else { 0.0 };
    let ecart = if icone.is_some() && g.is_some() { 8.0 } else { 0.0 };
    let total = iw + ecart + g.as_ref().map_or(0.0, |g| g.size().x);
    let mut x = (r.center().x - total / 2.0).round();
    let cy = r.center().y + dy;
    let teinte_icone = if genre == Genre::Secondaire && e.actif && !invisible { p.accent } else { contenu };
    let mut c_icone = teinte_icone;
    let mut c_texte = contenu;
    if e.desactive {
        c_icone = c_icone.gamma_multiply(0.45);
        c_texte = c_texte.gamma_multiply(0.45);
    }
    if let Some(ic) = icone {
        let paint = |c: Pos2, col: Color32| icons::paint(ui.painter(), Rect::from_center_size(c, vec2(16.0, 16.0)), ic, col);
        let c = pos2(x + 8.0, cy);
        if invisible { detoure(ui, paint, c, c_icone, ombre_de(c_icone)) } else { paint(c, c_icone) }
        x += iw + ecart;
    }
    if !texte.is_empty() {
        let paint = |pos: Pos2, col: Color32| {
            ui.painter().text(pos, Align2::LEFT_CENTER, texte, font.clone(), col);
        };
        let pos = pos2(x, cy);
        if invisible { detoure(ui, paint, pos, c_texte, ombre_de(c_texte)) } else { paint(pos, c_texte) }
    }
}
