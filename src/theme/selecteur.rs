//! **Sélecteur de couleur** : pastille qui ouvre un carré saturation × luminosité, une barre de
//! teinte et le code hexa, avec la [pipette](super::pipette) à côté.
//!
//! Il remplace celui d'egui pour deux raisons :
//! - egui peint son carré dans une texture mise à jour sur place. Le rendu CPU des applis garde
//!   chaque dessin en cache d'après sa forme et le **numéro** de sa texture, pas son contenu : le
//!   carré gardait donc l'ancienne teinte. Ici le dégradé est fait de sommets colorés, sans
//!   texture : une autre teinte est un autre dessin.
//! - la teinte est gardée à part de la couleur : le gris, le noir et le blanc n'en ont pas, et un
//!   aller-retour par `0xRRGGBB` la perdrait.

use super::{Palette, hex, pipette};
use crate::icons::{self, Icon};
use crate::tr;
use egui::{Color32, Id, Mesh, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};

/// Rayon du repère rond ; le carré est en retrait d'autant pour qu'il reste entier au bord.
const REPERE: f32 = 8.0;
const LARGEUR: f32 = 250.0;
const HAUTEUR: f32 = 170.0;

/// Teinte, saturation, valeur (0 à 1), et la couleur affichée qu'elles donnent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tsv {
    pub t: f32,
    pub s: f32,
    pub v: f32,
    rgb: u32,
}

/// Couleur d'une teinte, saturation, valeur.
fn rgb(t: f32, s: f32, v: f32) -> Color32 {
    let k = |n: f32| {
        let k = (n + t * 6.0).rem_euclid(6.0);
        ((v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0).round() as u8
    };
    Color32::from_rgb(k(5.0), k(3.0), k(1.0))
}

fn u32_de(c: Color32) -> u32 {
    (c.r() as u32) << 16 | (c.g() as u32) << 8 | c.b() as u32
}

impl Tsv {
    pub fn new(t: f32, s: f32, v: f32) -> Tsv {
        Tsv { t, s, v, rgb: u32_de(rgb(t, s, v)) }
    }

    pub fn rgb(&self) -> u32 {
        self.rgb
    }

    /// État à montrer pour `couleur` : `avant` s'il la donne déjà, sinon recalculé, en gardant
    /// de `avant` ce que la couleur ne dit pas (teinte d'un gris ; teinte et saturation du noir).
    pub fn accorder(avant: Option<Tsv>, couleur: u32) -> Tsv {
        let couleur = couleur & 0xFF_FFFF;
        if let Some(a) = avant.filter(|a| a.rgb == couleur) {
            return a;
        }
        let c = [couleur >> 16 & 255, couleur >> 8 & 255, couleur & 255].map(|v| v as f32 / 255.0);
        let (max, min) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
        let d = max - min;
        let (t0, s0) = avant.map_or((0.0, 0.0), |a| (a.t, a.s));
        let t = if d <= 0.0 {
            t0
        } else if max == c[0] {
            ((c[1] - c[2]) / d).rem_euclid(6.0) / 6.0
        } else if max == c[1] {
            ((c[2] - c[0]) / d + 2.0) / 6.0
        } else {
            ((c[0] - c[1]) / d + 4.0) / 6.0
        };
        Tsv { t, s: if max <= 0.0 { s0 } else { d / max }, v: max, rgb: couleur }
    }
}

/// Lit `#RRGGBB`, `RRGGBB` ou `#RGB`.
pub fn lire_hexa(s: &str) -> Option<u32> {
    let s = s.trim().trim_start_matches('#');
    if !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let v = u32::from_str_radix(s, 16).ok()?;
    match s.len() {
        6 => Some(v),
        3 => Some((v >> 8 & 15) * 0x11_0000 | (v >> 4 & 15) * 0x1100 | (v & 15) * 0x11),
        _ => None,
    }
}

/// Grille de sommets colorés : `couleur(x, y)` avec x et y de 0 à 1 (y vers le bas).
fn degrade(r: Rect, nx: usize, ny: usize, couleur: impl Fn(f32, f32) -> Color32) -> Mesh {
    let mut m = Mesh::default();
    for j in 0..=ny {
        for i in 0..=nx {
            let (x, y) = (i as f32 / nx as f32, j as f32 / ny as f32);
            m.colored_vertex(pos2(egui::lerp(r.x_range(), x), egui::lerp(r.y_range(), y)), couleur(x, y));
        }
    }
    let l = nx as u32 + 1;
    for j in 0..ny as u32 {
        for i in 0..nx as u32 {
            let a = j * l + i;
            m.add_triangle(a, a + 1, a + l);
            m.add_triangle(a + 1, a + l + 1, a + l);
        }
    }
    m
}

/// Repère rond : anneau blanc cerné de noir, lisible sur toute couleur.
fn repere(ui: &Ui, c: Pos2, couleur: Color32) {
    ui.painter().circle(c, REPERE - 1.0, couleur, Stroke::new(2.0, Color32::WHITE));
    ui.painter().circle_stroke(c, REPERE, Stroke::new(1.0, Color32::from_black_alpha(140)));
}

/// Position (0 à 1) du pointeur dans `r` pendant un clic ou un glissement.
fn prise(resp: &Response, r: Rect) -> Option<(f32, f32)> {
    let p = resp.interact_pointer_pos()?;
    Some((egui::remap_clamp(p.x, r.x_range(), 0.0..=1.0), egui::remap_clamp(p.y, r.y_range(), 0.0..=1.0)))
}

/// Carré, barre de teinte et code hexa. Vrai si la couleur (`0xRRGGBB`) a changé.
pub fn selecteur(ui: &mut Ui, p: &Palette, id: Id, couleur: &mut u32) -> bool {
    let mut e = Tsv::accorder(ui.data(|d| d.get_temp(id)), *couleur);
    let bord = Stroke::new(1.0, p.border);

    let (r, carre_resp) = ui.allocate_exact_size(vec2(LARGEUR, HAUTEUR), Sense::click_and_drag());
    let carre = r.shrink(REPERE + 1.0);
    let (r, barre_resp) = ui.allocate_exact_size(vec2(LARGEUR, 2.0 * REPERE + 2.0), Sense::click_and_drag());
    let barre = r.shrink2(vec2(REPERE + 1.0, 3.0));
    if let Some((x, y)) = prise(&carre_resp, carre) {
        e = Tsv::new(e.t, x, 1.0 - y);
    }
    if let Some((x, _)) = prise(&barre_resp, barre) {
        e = Tsv::new(x, e.s, e.v);
    }

    ui.painter().add(Shape::mesh(degrade(carre, 24, 24, |x, y| rgb(e.t, x, 1.0 - y))));
    ui.painter().rect_stroke(carre, 0.0, bord, StrokeKind::Outside);
    repere(ui, pos2(egui::lerp(carre.x_range(), e.s), egui::lerp(carre.y_range(), 1.0 - e.v)), hex(e.rgb));
    ui.painter().add(Shape::mesh(degrade(barre, 36, 1, |x, _| rgb(x, 1.0, 1.0))));
    ui.painter().rect_stroke(barre, 0.0, bord, StrokeKind::Outside);
    repere(ui, pos2(egui::lerp(barre.x_range(), e.t), barre.center().y), rgb(e.t, 1.0, 1.0));

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.add_space(REPERE + 1.0);
        let (r, _) = ui.allocate_exact_size(vec2(44.0, 24.0), Sense::hover());
        ui.painter().rect(r, 6.0, hex(e.rgb), bord, StrokeKind::Inside);
        // le texte en cours de frappe est gardé tant que le champ a le focus
        let champ = id.with("hexa");
        let mut s = ui.data(|d| d.get_temp::<String>(champ)).unwrap_or_else(|| format!("#{:06X}", e.rgb));
        // (marges inégales : Consolas dessine ses majuscules haut dans sa ligne)
        let resp = ui.add(egui::TextEdit::singleline(&mut s).id(champ).font(egui::TextStyle::Monospace).char_limit(9).desired_width(84.0).margin(egui::Margin { left: 8, right: 8, top: 6, bottom: 2 }).align(egui::Align2::LEFT_CENTER));
        if resp.changed()
            && let Some(v) = lire_hexa(&s)
        {
            e = Tsv::accorder(Some(e), v);
        }
        if resp.has_focus() && !carre_resp.dragged() && !barre_resp.dragged() {
            ui.data_mut(|d| d.insert_temp(champ, s));
        } else {
            ui.data_mut(|d| d.remove::<String>(champ));
        }
    });
    ui.add_space(4.0);

    ui.data_mut(|d| d.insert_temp(id, e));
    let change = e.rgb != *couleur & 0xFF_FFFF;
    *couleur = e.rgb;
    change
}

/// Pastille (ouvre le sélecteur) et pipette, pour une couleur `0xRRGGBB`. Vrai si elle a changé.
/// `id` doit être propre à cette couleur.
pub fn couleur(ui: &mut Ui, p: &Palette, id: Id, couleur: &mut u32) -> bool {
    let avant = *couleur;
    let (r, resp) = ui.allocate_exact_size(vec2(44.0, 24.0), Sense::click());
    let bord = if resp.hovered() { p.text } else { p.muted };
    ui.painter().rect(r, 6.0, hex(*couleur), Stroke::new(1.0, bord), StrokeKind::Inside);
    egui::Popup::menu(&resp).id(id.with("menu")).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| selecteur(ui, p, id, couleur));

    let (r, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
    icons::paint(ui.painter(), r.shrink(3.0), Icon::Pipette, if resp.hovered() { p.text } else { p.muted });
    let prise = id.with("pipette");
    if resp.on_hover_text(tr!("Prendre une couleur à l'écran")).clicked()
        && let Some(x) = pipette::lancer(ui.ctx())
    {
        ui.data_mut(|d| d.insert_temp(prise, x));
    }
    if let Some(x) = ui.data(|d| d.get_temp::<pipette::Prise>(prise))
        && let Some(fin) = x.resultat()
    {
        ui.data_mut(|d| d.remove::<pipette::Prise>(prise));
        if let Some(c) = fin {
            *couleur = c;
        }
    }
    *couleur != avant
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, PointerButton, RawInput};

    const ROSE: f32 = 330.0 / 360.0;

    #[test]
    fn tsv_aller_retour_exact() {
        // chaque couleur relue donne la même couleur (aucune dérive)
        for i in 0..4096u32 {
            let c = (i >> 8 & 15) * 0x11_0000 | (i >> 4 & 15) * 0x1100 | (i & 15) * 0x11;
            let e = Tsv::accorder(None, c);
            assert_eq!(Tsv::new(e.t, e.s, e.v).rgb(), c, "{c:06x}");
        }
    }

    #[test]
    fn gris_noir_blanc_gardent_la_teinte() {
        let rose = Tsv::new(ROSE, 0.6, 0.8);
        for c in [0x808080, 0xFFFFFF] {
            let e = Tsv::accorder(Some(rose), c);
            assert_eq!((e.t, e.s), (ROSE, 0.0), "{c:06x}");
        }
        let noir = Tsv::accorder(Some(rose), 0);
        assert_eq!((noir.t, noir.s, noir.v), (ROSE, 0.6, 0.0), "le noir garde aussi la saturation");
        // une autre couleur vive remplace la teinte
        assert!((Tsv::accorder(Some(noir), 0x00FF00).t - 1.0 / 3.0).abs() < 1e-4);
    }

    #[test]
    fn hexa_lu() {
        assert_eq!(lire_hexa(" #1b2622 "), Some(0x1B2622));
        assert_eq!(lire_hexa("f0A"), Some(0xFF00AA));
        assert_eq!((lire_hexa("12345"), lire_hexa("+12345"), lire_hexa("zzzzzz")), (None, None, None));
    }

    /// Une image du sélecteur : dessins produits.
    fn image(ctx: &egui::Context, c: &mut u32, events: Vec<Event>) -> Vec<egui::epaint::ClippedShape> {
        let p = super::super::palette(true);
        let mut out = ctx.run_ui(RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(300.0, 300.0))), events, ..Default::default() }, |ui| {
            selecteur(ui, &p, Id::unique("t"), c);
        });
        out.textures_delta.clear();
        out.shapes
    }

    fn bouton(pos: Pos2, pressed: bool) -> Vec<Event> {
        vec![Event::PointerMoved(pos), Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]
    }

    /// Appui puis relâchement, sur deux images.
    fn clic(ctx: &egui::Context, c: &mut u32, pos: Pos2) {
        image(ctx, c, bouton(pos, true));
        image(ctx, c, bouton(pos, false));
    }

    /// Dégradés peints : le carré, puis la barre.
    fn degrades(s: &[egui::epaint::ClippedShape]) -> Vec<&Mesh> {
        s.iter().filter_map(|c| if let Shape::Mesh(m) = &c.shape { Some(&**m) } else { None }).collect()
    }

    /// Teinte pure du carré (coin haut droit).
    fn coin(s: &[egui::epaint::ClippedShape]) -> Color32 {
        degrades(s)[0].vertices[24].color
    }

    #[test]
    fn le_carre_suit_la_teinte() {
        let ctx = egui::Context::default();
        let mut c = 0x004850; // le bleu-vert de la capture de l'utilisateur
        image(&ctx, &mut c, vec![]);
        let s = image(&ctx, &mut c, vec![]);
        assert_eq!(degrades(&s)[0].texture_id, egui::TextureId::default(), "pas de texture propre : le cache du rendu ne peut pas rester en retard");
        assert!(coin(&s).g() > 200 && coin(&s).r() == 0, "cyan au départ");

        let barre = degrades(&s)[1].calc_bounds();
        clic(&ctx, &mut c, pos2(egui::lerp(barre.x_range(), ROSE), barre.center().y));
        let v = coin(&image(&ctx, &mut c, vec![]));
        assert!(v.r() == 255 && v.g() == 0 && (110..150).contains(&v.b()), "le carré est rose : {v:?}");
        assert!((Tsv::accorder(None, c).t - ROSE).abs() < 0.01, "et la couleur aussi : {c:06x}");

        // couleur changée ailleurs (pipette, thème importé) : le carré suit
        c = 0x20A040;
        let v = coin(&image(&ctx, &mut c, vec![]));
        assert!(v.g() == 255 && v.r() == 0, "vert : {v:?}");
    }

    #[test]
    fn noir_puis_teinte_puis_nuance() {
        // au noir, choisir une teinte ne change pas la couleur mais change le carré
        let ctx = egui::Context::default();
        let mut c = 0x000000;
        image(&ctx, &mut c, vec![]);
        let s = image(&ctx, &mut c, vec![]);
        let (carre, barre) = (degrades(&s)[0].calc_bounds(), degrades(&s)[1].calc_bounds());
        clic(&ctx, &mut c, pos2(egui::lerp(barre.x_range(), 1.0 / 3.0), barre.center().y));
        assert_eq!(c, 0);
        clic(&ctx, &mut c, carre.right_top());
        assert_eq!(c, 0x00FF00, "une nuance de la teinte choisie");
    }

    #[test]
    fn hexa_centre_dans_son_champ() {
        // dans le menu, avec les polices de Windows et les réglages de Control
        let ctx = egui::Context::default();
        super::super::install_fonts(&ctx);
        ctx.all_styles_mut(|s| (s.spacing.interact_size.y, s.spacing.button_padding) = (28.0, vec2(12.0, 6.0)));
        let (p, id, mut c) = (super::super::palette(true), Id::unique("menu"), 0x1B2622);
        egui::Popup::open_id(&ctx, id.with("menu"));
        let mut formes = vec![];
        for _ in 0..3 {
            let mut out = ctx.run_ui(RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 400.0))), ..Default::default() }, |ui| {
                couleur(ui, &p, id, &mut c);
            });
            out.textures_delta.clear();
            formes = out.shapes;
        }
        // encre du texte, et cadre du champ : le plus petit rectangle qui la contient
        let encre = formes.iter().find_map(|s| if let Shape::Text(t) = &s.shape { Some(t.galley.mesh_bounds.translate(t.pos.to_vec2())) } else { None }).expect("menu ouvert");
        let champ = formes.iter().filter_map(|s| if let Shape::Rect(r) = &s.shape { Some(r.rect) } else { None }).filter(|r| r.contains_rect(encre)).min_by(|a, b| a.area().total_cmp(&b.area())).unwrap();
        assert!((champ.center().y - encre.center().y).abs() <= 1.5, "encre {encre:?} dans {champ:?}");
        assert!(encre.min.x - champ.min.x >= 5.0, "marge à gauche");
    }

    #[test]
    fn repere_entier_au_bord() {
        let ctx = egui::Context::default();
        for mut c in [0x004850, 0xFFFFFF, 0x000000, 0xFF0000, 0xFF0004] {
            image(&ctx, &mut c, vec![]);
            let mut vus = 0;
            for s in image(&ctx, &mut c, vec![]) {
                if let Shape::Circle(k) = &s.shape {
                    let r = Rect::from_center_size(k.center, egui::Vec2::splat(2.0 * k.radius + k.stroke.width));
                    assert!(s.clip_rect.contains_rect(r), "{c:06x} : {r:?} dans {:?}", s.clip_rect);
                    vus += 1;
                }
            }
            assert_eq!(vus, 4);
        }
    }
}
