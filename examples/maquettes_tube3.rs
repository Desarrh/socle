//! Maquettes Tube, 3e vague : deux renouvellements visuels (sombre et clair), avec les
//! boutons au style actuel de Tube (pastilles `chrome::pill`, icônes sans fond). Voir examples/commun/maquettes.rs.
//! `cargo run --release --example maquettes_tube3 --features "habillage testmode" -- tout C:\\Dev\\maquettes`
//!
//! - A « Une » : mise en page éditoriale. Le fond est l'image de la vidéo à la une, nette ; titre
//!   énorme posé dessus, sommaire (reprendre, file) et rayon des abonnements en blocs séparés.
//!   Page vidéo : le texte à gauche comme un article, le lecteur à droite, chapitres en sommaire.
//! - B « Salon » : pensé pour l'écran large et la souris lointaine. Fond ambiant tiré de la vidéo
//!   survolée (flou), grandes affiches en rayons qui défilent, cibles de 44 points. Page vidéo :
//!   le lecteur flotte au centre, transport, actions et suite en éléments séparés.
#![allow(dead_code, unused_imports)]
include!("commun/maquettes.rs");

use socle::ui::bouton::{Etat as EB, Genre};
use std::sync::Arc;

fn catalogue() -> Vec<Maquette> {
    let dunes = |flou: f32, voile: f32| image(wall("ThemeC", "img31.jpg"), flou, voile, 0.55, [0.5, 0.45]);
    let fleur = |flou: f32, voile: f32| image(wall("ThemeD", "img32.jpg"), flou, voile, 0.5, [0.5, 0.5]);
    let m = |nom, fond, dessin| Maquette { nom, appli: identite::TUBE, sombre: true, fond, accent: ModeAccent::Appli, survol: None, dessin };
    vec![
        m("tube3-a-une-accueil", dunes(0.0, 0.38), a_accueil),
        m("tube3-a-une-video", dunes(0.6, 0.6), a_video),
        m("tube3-b-salon-accueil", fleur(0.7, 0.54), b_accueil),
        m("tube3-b-salon-video", fleur(1.0, 0.55), b_video),
    ]
}

fn main() {
    lancer(catalogue)
}

// ---------------------------------------------------------------------------------------------
// Outils
// ---------------------------------------------------------------------------------------------

fn ombre_txt(e: &Etat) -> Color32 {
    if e.hab.sombre() { Color32::from_black_alpha(75) } else { Color32::from_white_alpha(110) }
}

/// Pose un texte mis en page ; détouré quand il est posé à même l'image (pas sur du verre).
fn poser(ui: &Ui, e: &Etat, pos: Pos2, g: Arc<egui::Galley>, c: Color32, sur_image: bool) {
    if sur_image && e.hab.avec_image() && e.hab.sombre() && (c == e.hab.palette().text || c == e.hab.palette().accent) {
        let o = ombre_txt(e);
        let d = 1.0 / ui.ctx().pixels_per_point();
        for v in [vec2(-d, 0.0), vec2(d, 0.0), vec2(0.0, -d), vec2(0.0, d), vec2(-d, -d), vec2(d, -d), vec2(-d, d), vec2(d, d)] {
            ui.painter().galley_with_override_text_color(pos + v, g.clone(), o);
        }
    }
    ui.painter().galley(pos, g, c);
}

/// Texte sur une ligne, posé à même l'image (détouré).
fn ecrire(ui: &Ui, e: &Etat, pos: Pos2, al: Align2, s: &str, font: FontId, c: Color32) -> Rect {
    let g = galley(ui, s, font, c);
    let r = al.anchor_size(pos, g.size());
    poser(ui, e, r.min, g, c, true);
    r
}

fn job(s: &str, font: FontId, c: Color32, w: f32, rows: usize, espace: f32) -> egui::text::LayoutJob {
    let interligne = (font.size >= 24.0).then(|| (font.size * 1.06).round());
    let fmt = egui::TextFormat { font_id: font, color: c, extra_letter_spacing: espace, line_height: interligne, ..Default::default() };
    let mut j = egui::text::LayoutJob::single_section(s.to_owned(), fmt);
    j.wrap = egui::text::TextWrapping { max_width: w, max_rows: rows, break_anywhere: false, overflow_character: Some('…') };
    j
}

fn para(ui: &Ui, s: &str, font: FontId, c: Color32, w: f32, rows: usize) -> Arc<egui::Galley> {
    ui.painter().layout_job(job(s, font, c, w, rows, 0.0))
}

/// Capitales espacées (surtitres).
fn capitales(ui: &Ui, e: &Etat, pos: Pos2, al: Align2, s: &str, taille: f32, c: Color32, sur_image: bool) -> Rect {
    let g = ui.painter().layout_job(job(&s.to_uppercase(), fb(taille), c, f32::INFINITY, 1, taille * 0.14));
    let r = al.anchor_size(pos, g.size());
    poser(ui, e, r.min, g, c, sur_image);
    r
}

/// Police des boutons actuels de Tube (`chrome::pill` : gras 13,5 à 34 points de haut).
fn police_bouton(h: f32) -> FontId {
    fb((h * 0.4).max(13.5))
}

fn largeur(ui: &Ui, g: Genre, t: &str, ic: Option<Icon>, h: f32) -> f32 {
    if g == Genre::Icone {
        return h;
    }
    let tw = if t.is_empty() { 0.0 } else { galley(ui, t, police_bouton(h), Color32::WHITE).size().x };
    let iw = if ic.is_some() { h * 0.47 + if t.is_empty() { 0.0 } else { 6.0 } } else { 0.0 };
    (tw + iw + 2.0 * (h * 0.44).round()).ceil()
}

/// Bouton au style ACTUEL de Tube : pastille (`chrome::pill`, fond `soft`, ou fond `text` quand
/// il est fort), ou icône seule sans fond (rond `soft` au survol, comme la barre d'outils).
fn bouton_tube(ui: &Ui, r: Rect, g: Genre, st: EB, t: &str, ic: Option<Icon>, p: &Palette) {
    let pt = ui.painter();
    let h = r.height();
    let fg = match g {
        Genre::Icone => {
            if st.survol || st.actif || st.presse {
                pt.circle_filled(r.center(), h / 2.0, p.soft);
            }
            if let Some(i) = ic {
                icone(ui, r.center(), (h * 0.5).round(), i, p.text);
            }
            return;
        }
        _ => {
            let fort = g == Genre::Principal || st.actif;
            // p.bg est transparent sur image : l'encre de la pastille forte est fixée ici
            let encre = if p.dark { hex(0x0F0F0F) } else { Color32::WHITE };
            let (fond, fg) = if fort { (p.text, encre) } else { (p.soft, p.text) };
            let fond = if st.survol && !fort { theme::blend(fond, p.text, 0.08) } else { fond };
            pt.rect_filled(r, cr(h / 2.0), fond);
            fg
        }
    };
    let font = police_bouton(h);
    let gt = (!t.is_empty()).then(|| galley(ui, t, font, fg));
    let iw = if ic.is_some() { h * 0.47 } else { 0.0 };
    let ecart = if ic.is_some() && gt.is_some() { 6.0 } else { 0.0 };
    let total = iw + ecart + gt.as_ref().map_or(0.0, |g| g.size().x);
    let mut x = (r.center().x - total / 2.0).round();
    if let Some(i) = ic {
        icone(ui, pos2(x + iw / 2.0, r.center().y), iw, i, fg);
        x += iw + ecart;
    }
    if let Some(g) = gt {
        let y = r.center().y - g.size().y / 2.0;
        ui.painter().galley(pos2(x, y), g, fg);
    }
}

/// Bouton au style actuel de Tube à la position donnée ; renvoie son rectangle.
fn bt(ui: &Ui, e: &Etat, pos: Pos2, h: f32, g: Genre, st: EB, t: &str, ic: Option<Icon>) -> Rect {
    let r = Rect::from_min_size(pos, vec2(largeur(ui, g, t, ic, h), h));
    bouton_tube(ui, r, g, st, t, ic, e.hab.palette());
    r
}

fn survol() -> EB {
    EB { survol: true, ..Default::default() }
}
fn actif() -> EB {
    EB { actif: true, ..Default::default() }
}

/// Infobulle sombre, sous (ou à droite de) la cible.
fn infobulle(ui: &Ui, cible: Rect, s: &str, cote: u8) {
    let g = galley(ui, s, f(12.0), Color32::WHITE);
    let taille = g.size() + vec2(14.0, 8.0);
    let r = match cote {
        1 => Rect::from_min_size(pos2(cible.right() + 8.0, cible.center().y - taille.y / 2.0), taille),
        2 => Rect::from_min_size(pos2(cible.center().x - taille.x / 2.0, cible.top() - 7.0 - taille.y), taille),
        _ => Rect::from_min_size(pos2(cible.center().x - taille.x / 2.0, cible.bottom() + 7.0), taille),
    };
    ui.painter().rect_filled(r, cr(4.0), hex(0x1C1C1E));
    ui.painter().rect_stroke(r, cr(4.0), Stroke::new(1.0, Color32::WHITE.gamma_multiply(0.12)), StrokeKind::Inside);
    ui.painter().galley(r.min + vec2(7.0, 4.0), g, Color32::WHITE);
}

/// Peint une texture rognée au format de `r` (centre cx, cy ; zoom ≥ 1).
fn peindre(ui: &Ui, t: &TextureHandle, r: Rect, cx: f32, cy: f32, z: f32, rayon: f32) {
    let s = t.size_vec2();
    let (ra, ta) = (r.width() / r.height(), s.x / s.y);
    let (mut w, mut h) = if ta > ra { (ra / ta, 1.0) } else { (1.0, ta / ra) };
    w /= z.max(1.0);
    h /= z.max(1.0);
    let x0 = (cx - w / 2.0).clamp(0.0, 1.0 - w);
    let y0 = (cy - h / 2.0).clamp(0.0, 1.0 - h);
    let uv = Rect::from_min_size(pos2(x0, y0), vec2(w, h));
    egui::Image::new((t.id(), r.size())).uv(uv).corner_radius(cr(rayon)).paint_at(ui, r);
}

/// Image « haute définition » d'une vidéo ouverte (mise en cache dans egui).
fn tex_hd(ui: &Ui, dossier: &str, fichier: &str) -> Option<TextureHandle> {
    let id = Id::NULL.with(("tube3-hd", fichier));
    if let Some(t) = ui.ctx().data(|d| d.get_temp::<TextureHandle>(id)) {
        return Some(t);
    }
    let img = socle::images::thumbnail(&wall(dossier, fichier), 1800, &socle::Cancel::new()).ok()?;
    let t = ui.ctx().load_texture(format!("tube3-{fichier}"), socle::images::to_color_image(&img), egui::TextureOptions::LINEAR);
    ui.ctx().data_mut(|d| d.insert_temp(id, t.clone()));
    Some(t)
}

// ---------------------------------------------------------------------------------------------
// Données inventées (aucune vraie miniature : fonds de Windows et aplats)
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy)]
enum Img {
    /// Fond Windows n° i (ordre de `charger_murs`), centre (cx, cy), zoom.
    Mur(usize, f32, f32, f32),
    /// Aplat : couleur, texte en gros.
    Aplat(u32, &'static str),
}

#[derive(Clone, Copy)]
struct V {
    t: &'static str,
    c: &'static str,
    vues: &'static str,
    age: &'static str,
    d: &'static str,
    img: Img,
    vu: f32,
}

const fn v(t: &'static str, c: &'static str, vues: &'static str, age: &'static str, d: &'static str, img: Img, vu: f32) -> V {
    V { t, c, vues, age, d, img, vu }
}

const DUNES: V = v("Les dunes et le lac salé, sans un mot", "Carnet Boréal", "210 k", "il y a 7 mois", "22:48", Img::Mur(3, 0.5, 0.5, 1.0), 0.0);
const LAPONIE: V = v("Lacs de Laponie en été, une semaine sans réseau", "Carnet Boréal", "1,2 M", "il y a 2 ans", "41:52", Img::Mur(1, 0.5, 0.5, 1.0), 0.28);
const PODCAST: V = v("Podcast #212 — Pourquoi on oublie ce qu'on vient de lire", "Synapse Radio", "130 k", "il y a 6 jours", "1:32:05", Img::Aplat(0x4E2219, "#212"), 0.15);
const RUBAN: V = v("Blender : simuler un ruban de soie en 40 minutes", "Polygone Studio", "86 k", "il y a 5 jours", "38:10", Img::Mur(5, 0.45, 0.5, 1.1), 0.0);
const TRAINS: V = v("Pourquoi les trains de nuit reviennent en Europe", "Le Rail Lent", "312 k", "il y a 2 semaines", "18:47", Img::Aplat(0x262B45, "Trains\nde nuit"), 0.0);
const PC: V = v("Un PC 100 % passif : 0 dB, vraiment ?", "Silence Machine", "254 k", "il y a 5 mois", "21:37", Img::Mur(15, 0.35, 0.6, 1.2), 0.0);
const GODOT: V = v("Shader de verre liquide dans Godot, pas à pas", "Polygone Studio", "41 k", "il y a 2 h", "27:33", Img::Mur(7, 0.5, 0.5, 1.0), 0.0);
const RUST: V = v("Rust : j'ai réécrit mon outil de sauvegarde, bilan après 3 mois", "Code Lumière", "48 k", "il y a 5 h", "24:13", Img::Aplat(0x1E3B30, "3 mois\nde Rust"), 0.0);
const BIVOUAC: V = v("Bivouac au bord d'un lac, nuit à −4\u{00A0}°C", "Hors Sentier", "1,8 M", "hier", "32:19", Img::Mur(2, 0.3, 0.45, 2.2), 0.0);
const REGLAGES: V = v("Windows 11 : les réglages que personne ne touche", "Pixel Débranché", "720 k", "hier", "16:41", Img::Mur(14, 0.6, 0.5, 1.15), 0.62);
const SCULPT: V = v("Sculpture procédurale : un objet, douze matériaux", "Polygone Studio", "29 k", "il y a 3 semaines", "19:20", Img::Mur(8, 0.5, 0.55, 1.0), 0.0);
const PAPIER: V = v("Papier plié : la lumière douce expliquée", "Atelier Lumen", "64 k", "il y a 1 mois", "16:05", Img::Mur(13, 0.5, 0.5, 1.0), 0.0);
const COTE: V = v("La côte à marée basse, filmée au drone", "Carnet Boréal", "95 k", "il y a 4 mois", "12:05", Img::Mur(0, 0.72, 0.62, 1.9), 0.0);
const VERRE: V = v("Ruban de verre : 3 nuits de rendu pour 9 secondes", "Polygone Studio", "112 k", "il y a 2 mois", "9:41", Img::Mur(4, 0.55, 0.5, 1.1), 0.0);
const MIX: V = v("Mix ambient du soir — synthés analogiques", "Salle d'Étude", "403 k", "il y a 8 mois", "1:58:40", Img::Mur(6, 0.5, 0.6, 1.3), 0.4);
const FLEUR: V = v("Douze plis : une fleur de papier en une seule feuille", "Atelier Lumen", "38 k", "il y a 2 semaines", "14:12", Img::Mur(12, 0.5, 0.5, 1.0), 0.0);

/// Chapitres : (début en s, affichage, nom).
const CHAP_A: [(f32, &str, &str); 6] =
    [(0.0, "0:00", "Aube sur le sel"), (185.0, "3:05", "Les dunes de gypse"), (452.0, "7:32", "Midi, sans ombre"), (770.0, "12:50", "Le lac miroir"), (1090.0, "18:10", "Crépuscule"), (1260.0, "21:00", "Nuit")];
const DUREE_A: f32 = 1368.0;
const POS_A: f32 = 812.0;

const CHAP_B: [(f32, &str, &str); 5] = [(0.0, "0:00", "Le maillage"), (148.0, "2:28", "Plis et froissés"), (402.0, "6:42", "Douze matériaux"), (760.0, "12:40", "Lumière studio"), (1000.0, "16:40", "Rendu final")];
const DUREE_B: f32 = 1160.0;
const POS_B: f32 = 545.0;

fn vignette(ui: &Ui, e: &Etat, img: Img, r: Rect, rayon: f32) {
    match img {
        Img::Mur(i, cx, cy, z) => {
            if let Some((_, t)) = e.murs.get(i % e.murs.len().max(1)) {
                peindre(ui, t, r, cx, cy, z, rayon);
            }
        }
        Img::Aplat(c, s) => {
            ui.painter().rect_filled(r, cr(rayon), hex(c));
            let taille = (r.height() * 0.2).clamp(12.0, 40.0);
            let g = ui.painter().layout(s.to_string(), fd(taille), Color32::WHITE, r.width() - 20.0);
            ui.painter().galley(pos2(r.left() + r.width() * 0.08, r.bottom() - r.height() * 0.12 - g.size().y), g, Color32::WHITE);
        }
    }
}

/// Vignette + durée + part déjà vue.
fn vignette_video(ui: &Ui, e: &Etat, x: &V, r: Rect, rayon: f32) {
    vignette(ui, e, x.img, r, rayon);
    let g = galley(ui, x.d, fb(if r.width() > 200.0 { 12.0 } else { 10.5 }), Color32::WHITE);
    let b = Rect::from_min_size(pos2(r.right() - g.size().x - 14.0, r.bottom() - g.size().y - 12.0), g.size() + vec2(8.0, 3.0));
    ui.painter().rect_filled(b, cr(3.0), Color32::BLACK.gamma_multiply(0.78));
    ui.painter().galley(b.min + vec2(4.0, 1.5), g, Color32::WHITE);
    if x.vu > 0.0 {
        let tr = Rect::from_min_max(pos2(r.left(), r.bottom() - 3.0), pos2(r.right(), r.bottom()));
        let coins = CornerRadius { nw: 0, ne: 0, sw: rayon as u8, se: rayon as u8 };
        ui.painter().rect_filled(tr, coins, Color32::from_gray(120).gamma_multiply(0.85));
        let fr = Rect::from_min_max(tr.min, pos2(tr.left() + tr.width() * x.vu, tr.bottom()));
        ui.painter().rect_filled(fr, CornerRadius { nw: 0, ne: 0, sw: rayon as u8, se: 0 }, e.hab.palette().accent);
    }
}

fn avatar(ui: &Ui, c: Pos2, r: f32, nom: &str, fond: Color32) {
    ui.painter().circle_filled(c, r, fond);
    let ini: String = nom.chars().next().unwrap_or('?').to_uppercase().collect();
    texte(ui, c, Align2::CENTER_CENTER, &ini, fb(r * 0.95), Color32::WHITE);
}

/// Pouce levé (le jeu d'icônes du socle n'en a pas).
fn pouce(ui: &Ui, c: Pos2, col: Color32) {
    let st = Stroke::new(1.5, col);
    let paume = Rect::from_center_size(c + vec2(1.5, 2.0), vec2(9.0, 8.0));
    ui.painter().rect_stroke(paume, cr(2.0), st, StrokeKind::Middle);
    ui.painter().rect_stroke(Rect::from_center_size(c + vec2(-6.0, 2.0), vec2(3.0, 8.0)), cr(1.0), st, StrokeKind::Middle);
    ui.painter().line_segment([paume.left_top(), c + vec2(0.0, -7.0)], st);
}

/// Petit logo : rectangle d'accent et triangle de lecture.
fn logo(ui: &Ui, e: &Etat, pos: Pos2, h: f32) -> Rect {
    let p = e.hab.palette();
    let lg = Rect::from_min_size(pos2(pos.x, pos.y - h / 2.0), vec2(h * 1.4, h));
    ui.painter().rect_filled(lg, cr(h * 0.24), p.accent);
    let o = lg.center() + vec2(h * 0.05, 0.0);
    let k = h * 0.27;
    ui.painter().add(Shape::convex_polygon(vec![o + vec2(-k * 0.75, -k), o + vec2(k, 0.0), o + vec2(-k * 0.75, k)], Color32::WHITE, Stroke::NONE));
    lg
}

/// Barre de lecture : chapitres séparés par un jour, part vue en accent, sponsor en vert.
fn frise(ui: &Ui, e: &Etat, a: f32, b: f32, y: f32, chap: &[(f32, &str, &str)], duree: f32, pos: f32, sponsor: (f32, f32), piste: Color32) {
    let p = e.hab.palette();
    let px = |t: f32| a + (b - a) * t / duree;
    for (k, (deb, _, _)) in chap.iter().enumerate() {
        let fin = chap.get(k + 1).map_or(duree, |c| c.0);
        let cur = pos >= *deb && pos < fin;
        let h = if cur { 6.0 } else { 4.0 };
        let (l, r) = (px(*deb) + if k > 0 { 1.5 } else { 0.0 }, px(fin) - if k + 1 < chap.len() { 1.5 } else { 0.0 });
        let seg = Rect::from_min_max(pos2(l, y - h / 2.0), pos2(r, y + h / 2.0));
        ui.painter().rect_filled(seg, cr(2.0), piste);
        if pos > *deb {
            ui.painter().rect_filled(Rect::from_min_max(seg.min, pos2(px(pos).min(r), seg.bottom())), cr(2.0), p.accent);
        }
    }
    let sb = Rect::from_min_max(pos2(px(sponsor.0), y - 2.0), pos2(px(sponsor.1), y + 2.0));
    ui.painter().rect_filled(sb, cr(1.0), hex(0x1DB954));
    ui.painter().circle_filled(pos2(px(pos), y), 7.0, p.accent);
}

// ---------------------------------------------------------------------------------------------
// A « Une » — accueil
// ---------------------------------------------------------------------------------------------

/// En-tête éditorial : logo, rubriques en texte (soulignées), recherche et réglages en icônes.
fn entete_a(ui: &Ui, e: &Etat, s: Rect, sel: Option<usize>) {
    let p = *e.hab.palette();
    let y = s.top() + 34.0;
    let lg = logo(ui, e, pos2(s.left() + 40.0, y), 17.0);
    ecrire(ui, e, pos2(lg.right() + 8.0, y), Align2::LEFT_CENTER, "Tube", fb(19.0), p.text);
    let mut x = s.left() + 168.0;
    for (i, t) in ["Accueil", "Abonnements", "Plus tard", "Playlists", "Historique"].iter().enumerate() {
        let on = sel == Some(i);
        let r = ecrire(ui, e, pos2(x, y), Align2::LEFT_CENTER, t, if on { fb(14.5) } else { f(14.5) }, if on { p.text } else { p.text.gamma_multiply(0.78) });
        if on {
            ui.painter().rect_filled(Rect::from_min_size(pos2(r.left(), y + 13.0), vec2(r.width(), 2.0)), cr(1.0), p.accent);
        }
        if i == 1 {
            ecrire(ui, e, pos2(r.right() + 3.0, y - 9.0), Align2::LEFT_CENTER, "6", fb(10.5), p.accent);
        }
        x = r.right() + 30.0;
    }
    avatar(ui, pos2(s.right() - 48.0, y), 16.0, "M", hex(0x8A4B7A));
    bt(ui, e, pos2(s.right() - 84.0 - 34.0, y - 17.0), 34.0, Genre::Icone, EB::default(), "", Some(Icon::Settings));
    let rs = bt(ui, e, pos2(s.right() - 84.0 - 34.0 - 42.0, y - 17.0), 34.0, Genre::Icone, EB::default(), "", Some(Icon::Search));
    let _ = rs;
}

fn a_accueil(ui: &mut Ui, e: &mut Etat) {
    let p = *e.hab.palette();
    let s = ui.max_rect();
    entete_a(ui, e, s, Some(0));

    // la une : l'image du fond est la vignette ; le titre se pose dessus
    let x0 = s.left() + 40.0;
    let mut y = s.top() + 226.0;
    let k = capitales(ui, e, pos2(x0, y), Align2::LEFT_TOP, DUNES.c, 12.0, p.text, true);
    capitales(ui, e, pos2(k.right() + 10.0, y), Align2::LEFT_TOP, "· nouveau", 12.0, p.accent, true);
    y += 24.0;
    let g = ui.painter().layout_job(job(DUNES.t, fd(62.0), p.text, 720.0, 3, -0.8));
    let h = g.size().y;
    poser(ui, e, pos2(x0 - 3.0, y), g, p.text, true);
    y += h + 14.0;
    ecrire(ui, e, pos2(x0, y), Align2::LEFT_TOP, "22:48 · 4K · 210 k vues · il y a 7 mois", f(14.5), p.text);
    y += 36.0;
    let r = bt(ui, e, pos2(x0, y), 40.0, Genre::Principal, EB::default(), "Lire", Some(Icon::Play));
    let r2 = bt(ui, e, pos2(r.right() + 10.0, y), 40.0, Genre::Icone, survol(), "", Some(Icon::Clock));
    bt(ui, e, pos2(r2.right() + 8.0, y), 40.0, Genre::Icone, EB::default(), "", Some(Icon::Playlist));
    infobulle(ui, r2, "Plus tard", 0);

    // sommaire à droite : reprendre, puis la file (numérotée, sans images)
    let pr = Rect::from_min_max(pos2(s.right() - 420.0, s.top() + 76.0), pos2(s.right() - 32.0, s.top() + 476.0));
    verre(ui, e, pr, 6.0);
    let (lx, rx) = (pr.left() + 20.0, pr.right() - 20.0);
    let mut y = pr.top() + 18.0;
    texte(ui, pos2(lx, y), Align2::LEFT_TOP, "Reprendre", fb(15.0), p.text);
    y += 32.0;
    for (x, reste) in [(&LAPONIE, "reste 30 min"), (&PODCAST, "reste 1 h 18")] {
        let th = Rect::from_min_size(pos2(lx, y), vec2(112.0, 63.0));
        vignette_video(ui, e, x, th, 3.0);
        let tw = rx - th.right() - 14.0;
        let t = para(ui, x.t, fb(13.5), p.text, tw, 2);
        let th_h = t.size().y;
        ui.painter().galley(pos2(th.right() + 14.0, y - 1.0), t, p.text);
        texte(ui, pos2(th.right() + 14.0, y + th_h + 4.0), Align2::LEFT_TOP, reste, fb(12.0), p.accent);
        y += 63.0 + 14.0;
    }
    y += 2.0;
    ui.painter().hline(lx..=rx, y, Stroke::new(1.0, p.border));
    y += 16.0;
    texte(ui, pos2(lx, y), Align2::LEFT_TOP, "File d'attente", fb(15.0), p.text);
    texte(ui, pos2(rx, y + 2.0), Align2::RIGHT_TOP, "1 h 19", f(13.0), p.muted);
    y += 32.0;
    for (i, x) in [&RUBAN, &TRAINS, &PC].iter().enumerate() {
        texte(ui, pos2(lx, y - 4.0), Align2::LEFT_TOP, &format!("{}", i + 1), fd(26.0), if i == 0 { p.accent } else { p.muted });
        let tw = rx - lx - 34.0;
        let t = socle::ui::trunc(ui, x.t, fb(13.5), p.text, tw);
        ui.painter().galley(pos2(lx + 34.0, y), t, p.text);
        texte(ui, pos2(lx + 34.0, y + 19.0), Align2::LEFT_TOP, &format!("{} · {}", x.c, x.d), f(12.0), p.muted);
        y += 46.0;
    }

    // rayon des abonnements : une grande entrée, trois petites
    let br = Rect::from_min_max(pos2(s.left() + 32.0, s.top() + 500.0), pos2(s.right() - 32.0, s.bottom() - 24.0));
    verre(ui, e, br, 6.0);
    let (lx, rx) = (br.left() + 20.0, br.right() - 20.0);
    let y = br.top() + 16.0;
    let t = texte(ui, pos2(lx, y), Align2::LEFT_TOP, "Abonnements", fd(22.0), p.text);
    texte(ui, pos2(t.right() + 12.0, t.bottom() - 4.0), Align2::LEFT_BOTTOM, "6 nouvelles", f(13.0), p.muted);
    let mut fx = rx;
    let filtres = ["Tout", "Nature", "3D", "Programmation", "Podcasts"];
    for (i, n) in filtres.iter().enumerate().rev() {
        let on = i == 0;
        let r = texte(ui, pos2(fx, y + 8.0), Align2::RIGHT_TOP, n, if on { fb(13.5) } else { f(13.5) }, if on { p.text } else { p.muted });
        if on {
            ui.painter().rect_filled(Rect::from_min_size(pos2(r.left(), r.bottom() + 4.0), vec2(r.width(), 2.0)), cr(1.0), p.accent);
        }
        fx = r.left() - 22.0;
    }
    let y = br.top() + 62.0;
    let big = Rect::from_min_size(pos2(lx, y), vec2(352.0, 198.0));
    vignette_video(ui, e, &GODOT, big, 4.0);
    let tx = big.right() + 18.0;
    let tw = 210.0;
    capitales(ui, e, pos2(tx, y + 2.0), Align2::LEFT_TOP, "il y a 2 h", 11.0, p.accent, false);
    let g = para(ui, GODOT.t, fb(19.0), p.text, tw, 4);
    let gh = g.size().y;
    ui.painter().galley(pos2(tx, y + 22.0), g, p.text);
    texte(ui, pos2(tx, y + 30.0 + gh), Align2::LEFT_TOP, GODOT.c, fb(13.0), p.text);
    texte(ui, pos2(tx, y + 48.0 + gh), Align2::LEFT_TOP, "41 k vues", f(12.5), p.muted);
    let sep = tx + tw + 20.0;
    ui.painter().vline(sep, y..=y + 198.0, Stroke::new(1.0, p.border));
    let x1 = sep + 20.0;
    let w = (rx - x1 - 2.0 * 20.0) / 3.0;
    for (k, x) in [&RUST, &BIVOUAC, &REGLAGES].iter().enumerate() {
        let xx = x1 + k as f32 * (w + 20.0);
        let th = Rect::from_min_size(pos2(xx, y), vec2(w, w * 9.0 / 16.0));
        vignette_video(ui, e, x, th, 4.0);
        let t = para(ui, x.t, fb(13.5), p.text, w, 2);
        let h = t.size().y;
        ui.painter().galley(pos2(xx, th.bottom() + 9.0), t, p.text);
        let meta = socle::ui::trunc(ui, &format!("{} · {}", x.c, x.age), f(12.0), p.muted, w);
        ui.painter().galley(pos2(xx, th.bottom() + 13.0 + h), meta, p.muted);
    }
}

// ---------------------------------------------------------------------------------------------
// A « Une » — page vidéo : l'article à gauche, le lecteur à droite, chapitres en sommaire
// ---------------------------------------------------------------------------------------------

fn a_video(ui: &mut Ui, e: &mut Etat) {
    let p = *e.hab.palette();
    let s = ui.max_rect();
    entete_a(ui, e, s, None);

    // lecteur à droite, commandes visibles (survol) en boutons sans fond
    let vw = 836.0;
    let vr = Rect::from_min_size(pos2(s.right() - 32.0 - vw, s.top() + 72.0), vec2(vw, vw * 9.0 / 16.0));
    ui.painter().rect_filled(vr, cr(6.0), Color32::BLACK);
    if let Some(t) = tex_hd(ui, "ThemeC", "img31.jpg") {
        peindre(ui, &t, vr, 0.5, 0.5, 1.0, 6.0);
    }
    let bas = Rect::from_min_max(pos2(vr.left(), vr.bottom() - 70.0), vr.max);
    degrade_coins(ui, bas, Color32::TRANSPARENT, Color32::BLACK.gamma_multiply(0.6), CornerRadius { nw: 0, ne: 0, sw: 6, se: 6 }, false);
    let mut pv = p;
    pv.dark = true;
    pv.text = Color32::WHITE;
    frise(ui, e, vr.left() + 16.0, vr.right() - 16.0, vr.bottom() - 46.0, &CHAP_A, DUREE_A, POS_A, (40.0, 62.0), Color32::WHITE.gamma_multiply(0.35));
    let cy = vr.bottom() - 20.0;
    let mut x = vr.left() + 10.0;
    for ic in [Icon::Pause, Icon::Next, Icon::Volume] {
        bouton_tube(ui, Rect::from_min_size(pos2(x, cy - 16.0), vec2(32.0, 32.0)), Genre::Icone, EB::default(), "", Some(ic), &pv);
        x += 36.0;
    }
    texte(ui, pos2(x + 6.0, cy), Align2::LEFT_CENTER, "13:32 / 22:48", fb(12.5), Color32::WHITE);
    texte(ui, pos2(x + 104.0, cy), Align2::LEFT_CENTER, "· Le lac miroir", f(12.5), Color32::WHITE.gamma_multiply(0.85));
    let mut x = vr.right() - 10.0;
    for ic in [Icon::Fullscreen, Icon::Half, Icon::Mini, Icon::Settings, Icon::Subs] {
        x -= 32.0;
        bouton_tube(ui, Rect::from_min_size(pos2(x, cy - 16.0), vec2(32.0, 32.0)), Genre::Icone, EB::default(), "", Some(ic), &pv);
        x -= 4.0;
    }
    texte(ui, pos2(x - 4.0, cy), Align2::RIGHT_CENTER, "4K", fb(12.0), Color32::WHITE);

    // l'article : surtitre, titre, chiffres, actions, description, chapitres
    let x0 = s.left() + 40.0;
    let cw = vr.left() - 36.0 - x0;
    let mut y = vr.top() + 6.0;
    let k = capitales(ui, e, pos2(x0, y), Align2::LEFT_TOP, "Carnet Boréal", 12.0, p.text, true);
    ecrire(ui, e, pos2(k.right() + 8.0, y), Align2::LEFT_TOP, "412 k", f(12.5), p.muted);
    y += 24.0;
    let g = ui.painter().layout_job(job(DUNES.t, fd(34.0), p.text, cw, 4, -0.3));
    let h = g.size().y;
    poser(ui, e, pos2(x0 - 2.0, y), g, p.text, true);
    y += h + 10.0;
    ecrire(ui, e, pos2(x0, y), Align2::LEFT_TOP, "210 k vues · 7 mois · 2160p60", f(13.5), p.text);
    y += 32.0;
    let ab = bt(ui, e, pos2(x0, y), 34.0, Genre::Secondaire, actif(), "Abonné", Some(Icon::Check));
    let lk = bt(ui, e, pos2(ab.right() + 8.0, y), 34.0, Genre::Secondaire, EB::default(), "     8,4 k", None);
    pouce(ui, pos2(lk.left() + 19.0, lk.center().y), p.text);
    let mut xx = lk.right() + 8.0;
    let mut lien = Rect::NOTHING;
    for (ic, st) in [(Icon::Clock, EB::default()), (Icon::Link, survol()), (Icon::Playlist, EB::default())] {
        let r = bt(ui, e, pos2(xx, y), 34.0, Genre::Icone, st, "", Some(ic));
        if ic == Icon::Link {
            lien = r;
        }
        xx = r.right() + 6.0;
    }
    y += 52.0;
    let d = para(ui, "Trois jours entre les dunes de gypse et un lac salé à sec. Pas de voix, pas de musique : le vent, le sel qui craque sous les pas.", f(14.0), p.text, cw, 4);
    let dh = d.size().y;
    poser(ui, e, pos2(x0, y), d, p.text, true);
    infobulle(ui, lien, "Lien à 13:32", 2);
    y += dh + 22.0;
    capitales(ui, e, pos2(x0, y), Align2::LEFT_TOP, "Chapitres", 11.5, p.text, true);
    y += 26.0;
    for (k, (deb, t, nom)) in CHAP_A.iter().enumerate() {
        let fin = CHAP_A.get(k + 1).map_or(DUREE_A, |c| c.0);
        let cur = POS_A >= *deb && POS_A < fin;
        let passe = POS_A >= fin;
        let c = if passe { p.muted } else { p.text };
        if cur {
            ui.painter().rect_filled(Rect::from_min_size(pos2(x0 - 14.0, y - 1.0), vec2(3.0, 22.0)), cr(1.0), p.accent);
        }
        ecrire(ui, e, pos2(x0 + 40.0, y + 10.0), Align2::RIGHT_CENTER, t, f(13.0), if cur { p.accent } else { p.muted });
        ecrire(ui, e, pos2(x0 + 54.0, y + 10.0), Align2::LEFT_CENTER, nom, if cur { fb(14.5) } else { f(14.5) }, c);
        y += 28.0;
    }

    // sous le lecteur : la suite et un commentaire en exergue
    let br = Rect::from_min_max(pos2(vr.left(), vr.bottom() + 20.0), pos2(vr.right(), s.bottom() - 24.0));
    verre(ui, e, br, 6.0);
    let mid = br.left() + 420.0;
    ui.painter().vline(mid, br.top() + 18.0..=br.bottom() - 18.0, Stroke::new(1.0, p.border));
    let (lx, y0) = (br.left() + 20.0, br.top() + 16.0);
    texte(ui, pos2(lx, y0), Align2::LEFT_TOP, "Ensuite", fb(15.0), p.text);
    let mut pp = p;
    pp.soft = p.border;
    texte(ui, pos2(mid - 70.0, y0 + 1.0), Align2::RIGHT_TOP, "Auto", f(12.5), p.muted);
    interrupteur(ui, pos2(mid - 60.0, y0 - 2.0), true, &pp);
    let mut y = y0 + 34.0;
    for (i, x) in [&RUBAN, &TRAINS].iter().enumerate() {
        texte(ui, pos2(lx, y - 3.0), Align2::LEFT_TOP, &format!("{}", i + 1), fd(22.0), if i == 0 { p.accent } else { p.muted });
        let th = Rect::from_min_size(pos2(lx + 28.0, y), vec2(96.0, 54.0));
        vignette_video(ui, e, x, th, 3.0);
        let tw = mid - 20.0 - th.right() - 12.0;
        let t = para(ui, x.t, fb(13.0), p.text, tw, 2);
        let h = t.size().y;
        ui.painter().galley(pos2(th.right() + 12.0, y - 1.0), t, p.text);
        texte(ui, pos2(th.right() + 12.0, y + h + 3.0), Align2::LEFT_TOP, x.c, f(12.0), p.muted);
        y += 66.0;
    }
    texte(ui, pos2(lx + 28.0, y + 2.0), Align2::LEFT_TOP, "+ 3 dans la file · 1 h 02", f(12.5), p.muted);

    let qx = mid + 22.0;
    let qw = br.right() - 22.0 - qx;
    let t = texte(ui, pos2(qx, y0), Align2::LEFT_TOP, "318 commentaires", fb(15.0), p.text);
    texte(ui, pos2(t.right() + 10.0, y0 + 1.0), Align2::LEFT_TOP, "les plus utiles", f(12.5), p.muted);
    let mut j = egui::text::LayoutJob::default();
    let it = |c: Color32| egui::TextFormat { font_id: f(20.0), color: c, italics: true, line_height: Some(28.0), ..Default::default() };
    j.append("« Le moment à ", 0.0, it(p.text));
    j.append("12:50", 0.0, it(p.accent));
    j.append(" où le vent tombe et le lac devient un miroir. On retient son souffle. »", 0.0, it(p.text));
    j.wrap = egui::text::TextWrapping { max_width: qw, max_rows: 4, break_anywhere: false, overflow_character: Some('…') };
    let g = ui.painter().layout_job(j);
    let gh = g.size().y;
    ui.painter().galley(pos2(qx, y0 + 36.0), g, p.text);
    let ya = y0 + 36.0 + gh + 14.0;
    avatar(ui, pos2(qx + 10.0, ya + 9.0), 10.0, "Inès", hex(0x3D6FB6));
    texte(ui, pos2(qx + 28.0, ya + 9.0), Align2::LEFT_CENTER, "Inès V.", fb(12.5), p.text);
    texte(ui, pos2(qx + 84.0, ya + 9.0), Align2::LEFT_CENTER, "2,1 k  ·  il y a 3 semaines", f(12.5), p.muted);
}

// ---------------------------------------------------------------------------------------------
// B « Salon » — accueil : fond ambiant de l'affiche survolée, grandes affiches en rayons
// ---------------------------------------------------------------------------------------------

fn dock(ui: &Ui, e: &Etat, s: Rect, sel: usize) -> Vec<Rect> {
    let ics = [Icon::Search, Icon::Home, Icon::ListView, Icon::Clock, Icon::Playlist, Icon::History];
    let h = 44.0;
    let haut = ics.len() as f32 * (h + 8.0) + 12.0;
    let r = Rect::from_min_size(pos2(s.left() + 20.0, s.center().y - haut / 2.0), vec2(h + 12.0, haut));
    verre(ui, e, r, 14.0);
    let mut v = Vec::new();
    let mut y = r.top() + 10.0;
    for (i, ic) in ics.iter().enumerate() {
        let st = if i == sel { actif() } else if i == 2 { survol() } else { EB::default() };
        let b = bt(ui, e, pos2(r.left() + 6.0, y), h, Genre::Icone, st, "", Some(*ic));
        if i == 2 {
            ui.painter().circle_filled(b.right_top() + vec2(-9.0, 9.0), 4.0, e.hab.palette().accent);
        }
        v.push(b);
        y += h + 8.0;
        if i == 0 {
            ui.painter().hline(r.left() + 14.0..=r.right() - 14.0, y - 4.0, Stroke::new(1.0, e.hab.palette().border));
            y += 4.0;
        }
    }
    v
}

fn b_accueil(ui: &mut Ui, e: &mut Etat) {
    let p = *e.hab.palette();
    let s = ui.max_rect();
    let boutons = dock(ui, e, s, 1);
    avatar(ui, pos2(s.right() - 44.0, s.top() + 40.0), 18.0, "M", hex(0x8A4B7A));
    bt(ui, e, pos2(s.right() - 76.0 - 40.0, s.top() + 20.0), 40.0, Genre::Icone, EB::default(), "", Some(Icon::Settings));

    // la vidéo survolée, en grand, à même le fond
    let x0 = s.left() + 112.0;
    let mut y = s.top() + 52.0;
    avatar(ui, pos2(x0 + 12.0, y + 12.0), 12.0, SCULPT.c, hex(0x4A5A78));
    let k = ecrire(ui, e, pos2(x0 + 32.0, y + 12.0), Align2::LEFT_CENTER, SCULPT.c, fb(15.0), p.text);
    ecrire(ui, e, pos2(k.right() + 8.0, y + 12.0), Align2::LEFT_CENTER, "412 k", f(14.0), p.text.gamma_multiply(0.75));
    y += 36.0;
    let g = ui.painter().layout_job(job(SCULPT.t, fb(40.0), p.text, 680.0, 2, -0.3));
    let h = g.size().y;
    poser(ui, e, pos2(x0 - 2.0, y), g, p.text, true);
    y += h + 12.0;
    ecrire(ui, e, pos2(x0, y), Align2::LEFT_TOP, "19:20   4K   29 k vues   il y a 3 semaines", f(16.0), p.text.gamma_multiply(0.85));
    y += 40.0;
    let r = bt(ui, e, pos2(x0, y), 48.0, Genre::Principal, EB::default(), "Lire", Some(Icon::Play));
    let r = bt(ui, e, pos2(r.right() + 12.0, y), 48.0, Genre::Secondaire, EB::default(), "Ensuite", Some(Icon::Next));
    bt(ui, e, pos2(r.right() + 12.0, y), 48.0, Genre::Icone, EB::default(), "", Some(Icon::Clock));

    // rayon 1 : pour toi (grandes affiches, la 2e a le focus)
    let mut y = s.top() + 318.0;
    ecrire(ui, e, pos2(x0, y), Align2::LEFT_TOP, "Pour toi", fb(19.0), p.text);
    y += 32.0;
    let (w, h) = (288.0, 162.0);
    for (k, x) in [&PAPIER, &SCULPT, &COTE, &VERRE].iter().enumerate() {
        let xx = x0 + k as f32 * (w + 22.0);
        let mut th = Rect::from_min_size(pos2(xx, y), vec2(w, h));
        let focus = k == 1;
        if focus {
            th = th.expand2(vec2(10.0, 6.0));
        }
        vignette_video(ui, e, x, th, 12.0);
        if focus {
            ui.painter().rect_stroke(th, cr(12.0), Stroke::new(3.0, p.text), StrokeKind::Outside);
            // aperçu muet qui joue dans la vignette
            let m = Rect::from_min_size(th.left_bottom() + vec2(12.0, -38.0), vec2(26.0, 26.0));
            ui.painter().rect_filled(m, cr(5.0), Color32::BLACK.gamma_multiply(0.7));
            icone(ui, m.center(), 14.0, Icon::Mute, Color32::WHITE);
            let pb = Rect::from_min_max(pos2(th.left(), th.bottom() - 3.0), pos2(th.left() + th.width() * 0.18, th.bottom()));
            ui.painter().rect_filled(pb, CornerRadius { nw: 0, ne: 0, sw: 12, se: 0 }, Color32::WHITE);
        }
        let tt = socle::ui::trunc(ui, x.t, if focus { fb(15.0) } else { fb(14.0) }, p.text, th.width());
        poser(ui, e, pos2(th.left(), th.bottom() + 10.0), tt, p.text, true);
        let cc = socle::ui::trunc(ui, &format!("{} · {}", x.c, x.age), f(12.5), p.muted, th.width());
        poser(ui, e, pos2(th.left(), th.bottom() + 30.0), cc, p.muted, true);
    }

    // rayon 2 : reprendre (plus petites, avec la part vue)
    let mut y = s.top() + 590.0;
    ecrire(ui, e, pos2(x0, y), Align2::LEFT_TOP, "Reprendre", fb(19.0), p.text);
    y += 32.0;
    let (w, h) = (214.0, 120.0);
    for (k, (x, reste)) in [(&LAPONIE, "reste 30 min"), (&PODCAST, "reste 1 h 18"), (&REGLAGES, "reste 6 min"), (&MIX, "reste 1 h 11"), (&FLEUR, "reste 9 min"), (&BIVOUAC, "")].iter().enumerate() {
        let xx = x0 + k as f32 * (w + 18.0);
        let mut v = **x;
        if v.vu == 0.0 {
            v.vu = 0.5;
        }
        let th = Rect::from_min_size(pos2(xx, y), vec2(w, h));
        vignette_video(ui, e, &v, th, 10.0);
        let r = ecrire(ui, e, pos2(xx, th.bottom() + 7.0), Align2::LEFT_TOP, reste, fb(12.5), p.text);
        let tt = socle::ui::trunc(ui, x.t, f(12.5), p.muted, (xx + w - r.right() - 8.0).max(0.0));
        ui.painter().galley(pos2(r.right() + 8.0, th.bottom() + 7.0), tt, p.muted);
    }
    infobulle(ui, boutons[2], "Abonnements · 6", 1);
}

// ---------------------------------------------------------------------------------------------
// B « Salon » — page vidéo : le lecteur flotte au centre ; transport, actions, suite à part
// ---------------------------------------------------------------------------------------------

fn b_video(ui: &mut Ui, e: &mut Etat) {
    let p = *e.hab.palette();
    let s = ui.max_rect();
    bt(ui, e, pos2(s.left() + 24.0, s.top() + 24.0), 44.0, Genre::Icone, EB::default(), "", Some(Icon::ArrowLeft));

    let vw = 940.0;
    let vr = Rect::from_min_size(pos2(s.center().x - vw / 2.0 - 10.0, s.top() + 24.0), vec2(vw, vw * 9.0 / 16.0));
    ui.painter().rect_filled(vr, cr(14.0), Color32::BLACK);
    let tex = tex_hd(ui, "ThemeD", "img32.jpg");
    if let Some(t) = &tex {
        peindre(ui, t, vr, 0.5, 0.5, 1.0, 14.0);
    }

    // actions : une colonne d'icônes à droite du lecteur
    let ar = Rect::from_min_size(pos2(vr.right() + 14.0, vr.top()), vec2(56.0, 5.0 * 52.0 + 4.0));
    verre(ui, e, ar, 14.0);
    let mut y = ar.top() + 6.0;
    let mut lien = Rect::NOTHING;
    for (i, ic) in [None, Some(Icon::Clock), Some(Icon::Playlist), Some(Icon::Link), Some(Icon::Camera)].iter().enumerate() {
        let st = if i == 3 { survol() } else { EB::default() };
        let r = bt(ui, e, pos2(ar.left() + 6.0, y), 44.0, Genre::Icone, st, "", *ic);
        if i == 0 {
            pouce(ui, r.center(), p.text);
        }
        if i == 3 {
            lien = r;
        }
        y += 52.0;
    }
    infobulle(ui, lien, "Lien à 9:05", 1);

    // transport : barre séparée sous le lecteur, chapitres nommés au-dessus de la frise
    let tr = Rect::from_min_max(pos2(vr.left(), vr.bottom() + 14.0), pos2(vr.right(), vr.bottom() + 14.0 + 64.0));
    verre(ui, e, tr, 14.0);
    let cy = tr.center().y;
    let r = Rect::from_min_size(pos2(tr.left() + 10.0, cy - 22.0), vec2(44.0, 44.0));
    bouton_tube(ui, r, Genre::Principal, EB::default(), "", Some(Icon::Pause), &p);
    let r = bt(ui, e, pos2(r.right() + 8.0, cy - 18.0), 36.0, Genre::Icone, EB::default(), "", Some(Icon::Back10));
    let r = bt(ui, e, pos2(r.right() + 4.0, cy - 18.0), 36.0, Genre::Icone, EB::default(), "", Some(Icon::Fwd10));
    let t = texte(ui, pos2(r.right() + 14.0, cy + 7.0), Align2::LEFT_CENTER, "9:05", fb(15.0), p.text);
    // à droite : vitesse, qualité, sous-titres, mini, plein écran
    let mut x = tr.right() - 10.0;
    for ic in [Icon::Fullscreen, Icon::Mini, Icon::Subs] {
        x -= 36.0;
        bt(ui, e, pos2(x, cy - 18.0), 36.0, Genre::Icone, EB::default(), "", Some(ic));
        x -= 4.0;
    }
    let wq = largeur(ui, Genre::Secondaire, "4K", None, 32.0);
    x -= wq + 4.0;
    bt(ui, e, pos2(x, cy - 16.0), 32.0, Genre::Secondaire, EB::default(), "4K", None);
    let wv = largeur(ui, Genre::Secondaire, "1,25×", None, 32.0);
    x -= wv + 8.0;
    bt(ui, e, pos2(x, cy - 16.0), 32.0, Genre::Secondaire, EB::default(), "1,25×", None);
    let fin = texte(ui, pos2(x - 16.0, cy + 7.0), Align2::RIGHT_CENTER, "19:20", f(14.0), p.muted);
    let (a, b) = (t.right() + 16.0, fin.left() - 16.0);
    let piste = if e.hab.sombre() { Color32::WHITE.gamma_multiply(0.22) } else { Color32::BLACK.gamma_multiply(0.15) };
    frise(ui, e, a, b, cy + 7.0, &CHAP_B, DUREE_B, POS_B, (30.0, 62.0), piste);
    let px = |t: f32| a + (b - a) * t / DUREE_B;
    for (k, (deb, _, nom)) in CHAP_B.iter().enumerate() {
        let fin = CHAP_B.get(k + 1).map_or(DUREE_B, |c| c.0);
        let cur = POS_B >= *deb && POS_B < fin;
        let g = socle::ui::trunc(ui, nom, if cur { fb(12.0) } else { f(12.0) }, if cur { p.text } else { p.muted }, px(fin) - px(*deb) - 8.0);
        ui.painter().galley(pos2(px(*deb) + if k > 0 { 2.0 } else { 0.0 }, cy - 19.0), g, p.text);
    }
    // survol de la frise : image de l'instant (storyboard), posée au-dessus
    let hx = px(800.0);
    ui.painter().vline(hx, cy + 1.0..=cy + 13.0, Stroke::new(2.0, p.text));
    let pw = 192.0;
    let fr = Rect::from_min_size(pos2(hx - pw / 2.0, tr.top() - 10.0 - pw * 9.0 / 16.0 - 24.0), vec2(pw, pw * 9.0 / 16.0));
    ui.painter().rect_filled(fr.expand(2.0), cr(8.0), Color32::WHITE);
    if let Some(t) = &tex {
        peindre(ui, t, fr, 0.62, 0.42, 2.4, 6.0);
    }
    let lb = Rect::from_min_size(pos2(fr.left() - 2.0, fr.bottom() + 2.0), vec2(fr.width() + 4.0, 22.0));
    ui.painter().rect_filled(lb, CornerRadius { nw: 0, ne: 0, sw: 8, se: 8 }, Color32::WHITE);
    ui.painter().rect_filled(Rect::from_min_size(fr.left_bottom() - vec2(2.0, 4.0), vec2(fr.width() + 4.0, 6.0)), cr(0.0), Color32::WHITE);
    texte(ui, lb.center(), Align2::CENTER_CENTER, "13:20 · Lumière studio", fb(12.0), hex(0x111111));

    // dessous : titre à gauche, la suite à droite (à même le fond)
    let y0 = tr.bottom() + 20.0;
    let x0 = vr.left() + 4.0;
    let k = capitales(ui, e, pos2(x0, y0), Align2::LEFT_TOP, SCULPT.c, 12.0, p.text, true);
    ecrire(ui, e, pos2(k.right() + 8.0, y0), Align2::LEFT_TOP, "· 29 k vues · il y a 3 semaines", f(12.5), p.muted);
    let g = ui.painter().layout_job(job(SCULPT.t, fd(26.0), p.text, 470.0, 2, -0.2));
    poser(ui, e, pos2(x0 - 1.0, y0 + 22.0), g, p.text, true);

    let qx = vr.left() + 520.0;
    let t = ecrire(ui, e, pos2(qx, y0), Align2::LEFT_TOP, "Ensuite", fb(15.0), p.text);
    ecrire(ui, e, pos2(t.right() + 10.0, y0 + 1.0), Align2::LEFT_TOP, "dans 14 min · file 2 / 4", f(12.5), p.muted);
    let cw = (vr.right() - qx - 16.0) / 2.0;
    for (i, x) in [&FLEUR, &RUBAN].iter().enumerate() {
        let xx = qx + i as f32 * (cw + 16.0);
        let th = Rect::from_min_size(pos2(xx, y0 + 28.0), vec2(104.0, 58.5));
        vignette_video(ui, e, x, th, 8.0);
        let tw = cw - 104.0 - 12.0;
        let g = para(ui, x.t, fb(13.0), p.text, tw, 2);
        let h = g.size().y;
        poser(ui, e, pos2(th.right() + 12.0, th.top() - 1.0), g, p.text, true);
        let c = socle::ui::trunc(ui, x.c, f(12.0), p.muted, tw);
        poser(ui, e, pos2(th.right() + 12.0, th.top() + h + 3.0), c, p.muted, true);
    }
}
