//! Maquettes de la 2e vague : tube (sombre et clair). Voir examples/commun/maquettes.rs.
//! `cargo run --release --example maquettes_tube --features "habillage testmode" -- tout C:\\Dev\\maquettes`
//!
//! Base : la maquette A de Tube (C:\Dev\tube\maquettes\A-*.png), choisie par l'utilisateur.
//! Deux améliorations qui en gardent la structure (barre du haut, guide à gauche, puces,
//! grille ; vidéo à gauche, suite à droite) :
//! - A « Dense » : plus d'information par écran. Grille de 5 colonnes, rangée « Reprendre »,
//!   barre de chapitres nommés sous la vidéo, fiche technique sur une ligne, suite compacte.
//! - B « File » : on regarde en série. Guide réduit en rail, grandes cartes, file d'attente
//!   toujours visible à droite ; page vidéo en lumière d'ambiance (fond d'image) avec la file
//!   en onglet et des chapitres en vignettes.
#![allow(dead_code, unused_imports)]
include!("commun/maquettes.rs");

fn catalogue() -> Vec<Maquette> {
    let uni = || Fond::default();
    vec![
        Maquette { nom: "tube-a-dense-accueil", appli: identite::TUBE, sombre: true, fond: uni(), accent: ModeAccent::Appli, survol: None, dessin: a_accueil },
        Maquette { nom: "tube-a-dense-video", appli: identite::TUBE, sombre: true, fond: uni(), accent: ModeAccent::Appli, survol: None, dessin: a_video },
        Maquette { nom: "tube-b-file-accueil", appli: identite::TUBE, sombre: true, fond: uni(), accent: ModeAccent::Appli, survol: None, dessin: b_accueil },
        Maquette {
            nom: "tube-b-file-video",
            appli: identite::TUBE,
            sombre: true,
            fond: image(wall("ThemeC", "img29.jpg"), 1.0, 0.62, 0.55, [0.5, 0.55]),
            accent: ModeAccent::Appli,
            survol: None,
            dessin: b_video,
        },
    ]
}

fn main() {
    lancer(catalogue)
}

// ---------------------------------------------------------------------------------------------
// Couleurs : les gris neutres de Tube (comme la base A), un seul accent rouge
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct N {
    bg: Color32,
    champ: Color32,
    chip: Color32,
    panneau: Color32,
    line: Color32,
    text: Color32,
    sub: Color32,
    red: Color32,
    sel_bg: Color32,
    sel_fg: Color32,
}

fn neutres(e: &Etat) -> N {
    let p = e.hab.palette();
    if e.hab.avec_image() {
        let s = e.hab.sombre();
        return N {
            bg: Color32::TRANSPARENT,
            champ: if s { Color32::BLACK.gamma_multiply(0.28) } else { Color32::WHITE.gamma_multiply(0.55) },
            chip: p.text.gamma_multiply(0.10),
            panneau: Color32::TRANSPARENT,
            line: p.text.gamma_multiply(0.16),
            text: p.text,
            sub: p.muted,
            red: p.accent,
            sel_bg: p.text,
            sel_fg: p.bg,
        };
    }
    if e.hab.sombre() {
        N {
            bg: hex(0x0F0F0F),
            champ: hex(0x121212),
            chip: hex(0x272727),
            panneau: hex(0x181818),
            line: hex(0x303030),
            text: hex(0xF1F1F1),
            sub: hex(0xAAAAAA),
            red: hex(0xFF4E45),
            sel_bg: hex(0xF1F1F1),
            sel_fg: hex(0x0F0F0F),
        }
    } else {
        N {
            bg: hex(0xFFFFFF),
            champ: hex(0xFFFFFF),
            chip: hex(0xF0F0F0),
            panneau: hex(0xF7F7F7),
            line: hex(0xE2E2E2),
            text: hex(0x0F0F0F),
            sub: hex(0x5F5F5F),
            red: hex(0xD42A20),
            sel_bg: hex(0x0F0F0F),
            sel_fg: hex(0xFFFFFF),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Données inventées (titres et chaînes plausibles, aucune vraie miniature)
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy)]
enum Img {
    /// Fond Windows n° i (ordre de `charger_murs`), centre (cx, cy), zoom.
    Mur(usize, f32, f32, f32),
    /// Aplat : couleur, texte en gros, texte sombre (aplat clair).
    Aplat(u32, &'static str, bool),
}

#[derive(Clone, Copy)]
struct V {
    t: &'static str,
    c: &'static str,
    vues: &'static str,
    age: &'static str,
    d: &'static str,
    img: Img,
    /// Part déjà vue (0 = jamais).
    vu: f32,
}

const fn v(t: &'static str, c: &'static str, vues: &'static str, age: &'static str, d: &'static str, img: Img, vu: f32) -> V {
    V { t, c, vues, age, d, img, vu }
}

const VIDEOS: [V; 16] = [
    v("Lacs de Laponie en été, une semaine sans réseau (4K)", "Carnet Boréal", "1,2 M", "il y a 2 ans", "41:52", Img::Mur(1, 0.5, 0.5, 1.0), 0.28),
    v("Blender : simuler un ruban de soie en 40 minutes", "Polygone Studio", "86 k", "il y a 5 jours", "38:10", Img::Mur(5, 0.45, 0.5, 1.1), 0.0),
    v("Rust : j'ai réécrit mon outil de sauvegarde, bilan après 3 mois", "Code Lumière", "48 k", "il y a 3 jours", "24:13", Img::Aplat(0x1E3B30, "3 mois\nde Rust", false), 0.0),
    v("Musique pour se concentrer — 3 h, sans coupure", "Salle d'Étude", "2,4 M", "il y a 1 an", "3:00:00", Img::Mur(10, 0.5, 0.6, 1.2), 0.0),
    v("Pourquoi les trains de nuit reviennent en Europe", "Le Rail Lent", "312 k", "il y a 2 semaines", "18:47", Img::Aplat(0x262B45, "Trains\nde nuit", false), 0.62),
    v("La côte à marée basse, filmée au drone", "Carnet Boréal", "95 k", "il y a 4 mois", "12:05", Img::Mur(0, 0.72, 0.62, 1.9), 0.0),
    v("Shader de verre liquide dans Godot, pas à pas", "Polygone Studio", "41 k", "il y a 1 mois", "27:33", Img::Mur(7, 0.5, 0.5, 1.0), 0.0),
    v("Podcast #212 — Pourquoi on oublie ce qu'on vient de lire", "Synapse Radio", "130 k", "il y a 6 jours", "1:32:05", Img::Aplat(0x4E2219, "#212", false), 0.15),
    v("Windows 11 : les réglages que personne ne touche (et qui changent tout)", "Pixel Débranché", "720 k", "il y a 3 mois", "16:41", Img::Mur(14, 0.6, 0.5, 1.15), 0.0),
    v("Bivouac au bord d'un lac, nuit à −4\u{00A0}°C", "Hors Sentier", "1,8 M", "il y a 1 an", "32:19", Img::Mur(2, 0.3, 0.45, 2.2), 0.0),
    v("Mix ambient du soir — synthés analogiques", "Salle d'Étude", "403 k", "il y a 8 mois", "1:58:40", Img::Mur(11, 0.5, 0.62, 1.3), 0.0),
    v("Construire un clavier 40 % de A à Z", "Atelier Touche", "67 k", "il y a 2 semaines", "44:02", Img::Aplat(0xD9CBAA, "40 %", true), 0.0),
    v("Les dunes et le lac salé, sans un mot (4K)", "Carnet Boréal", "210 k", "il y a 7 mois", "22:48", Img::Mur(3, 0.5, 0.55, 1.0), 0.0),
    v("Sculpture procédurale : un objet, douze matériaux", "Polygone Studio", "29 k", "il y a 3 semaines", "19:20", Img::Mur(8, 0.5, 0.6, 1.2), 0.0),
    v("Un PC 100 % passif : 0 dB, vraiment ?", "Silence Machine", "254 k", "il y a 5 mois", "21:37", Img::Mur(15, 0.35, 0.6, 1.2), 0.0),
    v("72 h de fermentation : la pâte à pizza napolitaine", "Four à Bois", "1,1 M", "il y a 2 ans", "14:58", Img::Aplat(0x7A5A24, "72 h", false), 0.0),
];

/// Chapitres de la vidéo ouverte (début en secondes, nom). Durée : 41:52.
const CHAP: [(f32, &str, &str); 6] = [
    (0.0, "0:00", "Départ de Kiruna"),
    (252.0, "4:12", "Le lac Torneträsk"),
    (690.0, "11:30", "Soleil de minuit"),
    (1145.0, "19:05", "Forêt d'Abisko"),
    (1660.0, "27:40", "Canoë sur l'Alta"),
    (2170.0, "36:10", "Retour"),
];
const DUREE: f32 = 2512.0;
const POS: f32 = 702.0;

const CHAINES: [(&str, bool); 9] = [
    ("Carnet Boréal", true),
    ("Polygone Studio", true),
    ("Code Lumière", true),
    ("Le Rail Lent", false),
    ("Synapse Radio", true),
    ("Salle d'Étude", false),
    ("Pixel Débranché", false),
    ("Hors Sentier", false),
    ("Atelier Touche", false),
];

// ---------------------------------------------------------------------------------------------
// Petits outils propres à Tube
// ---------------------------------------------------------------------------------------------

fn para(ui: &Ui, s: &str, font: FontId, c: Color32, w: f32, rows: usize) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::single_section(s.to_owned(), egui::TextFormat::simple(font, c));
    job.wrap = egui::text::TextWrapping { max_width: w, max_rows: rows, break_anywhere: false, overflow_character: Some('…') };
    ui.painter().layout_job(job)
}

fn coul_chaine(c: &str) -> Color32 {
    let h = c.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    [hex(0x3D6FB6), hex(0x7A4FB0), hex(0x2E8B7A), hex(0xB5652A), hex(0xA23B5B), hex(0x5C7A2E), hex(0x4A5A78)][(h % 7) as usize]
}

fn avatar(ui: &Ui, c: Pos2, r: f32, nom: &str) {
    ui.painter().circle_filled(c, r, coul_chaine(nom));
    let ini: String = nom.chars().next().unwrap_or('?').to_uppercase().collect();
    texte(ui, c, Align2::CENTER_CENTER, &ini, fb(r * 0.95), Color32::WHITE);
}

/// Texture « haute définition » de la vidéo ouverte (mise en cache dans egui).
fn tex_video(ui: &Ui) -> Option<TextureHandle> {
    let id = Id::unique("tube-video-hd");
    if let Some(t) = ui.ctx().data(|d| d.get_temp::<TextureHandle>(id)) {
        return Some(t);
    }
    let img = socle::images::thumbnail(&wall("ThemeC", "img29.jpg"), 1800, &socle::Cancel::new()).ok()?;
    let t = ui.ctx().load_texture("tube-video", socle::images::to_color_image(&img), egui::TextureOptions::LINEAR);
    ui.ctx().data_mut(|d| d.insert_temp(id, t.clone()));
    Some(t)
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

fn vignette(ui: &Ui, e: &Etat, img: Img, r: Rect, rayon: f32) {
    match img {
        Img::Mur(i, cx, cy, z) => {
            if let Some((_, t)) = e.murs.get(i % e.murs.len().max(1)) {
                peindre(ui, t, r, cx, cy, z, rayon);
            }
        }
        Img::Aplat(c, s, clair) => {
            ui.painter().rect_filled(r, cr(rayon), hex(c));
            let fg = if clair { hex(0x1A1610) } else { Color32::WHITE };
            let taille = (r.height() * 0.22).clamp(13.0, 40.0);
            let g = ui.painter().layout(s.to_string(), fd(taille), fg, r.width() - 24.0);
            ui.painter().galley(pos2(r.left() + r.width() * 0.08, r.bottom() - r.height() * 0.12 - g.size().y), g, fg);
        }
    }
}

/// Vignette + durée + barre de visionnage.
fn vignette_video(ui: &Ui, e: &Etat, n: &N, x: &V, r: Rect, rayon: f32) {
    vignette(ui, e, x.img, r, rayon);
    let g = galley(ui, x.d, fb(if r.width() > 150.0 { 11.5 } else { 10.5 }), Color32::WHITE);
    let b = Rect::from_min_size(pos2(r.right() - g.size().x - 12.0, r.bottom() - g.size().y - 10.0), g.size() + vec2(8.0, 3.0));
    ui.painter().rect_filled(b, cr(4.0), Color32::BLACK.gamma_multiply(0.78));
    ui.painter().galley(b.min + vec2(4.0, 1.5), g, Color32::WHITE);
    if x.vu > 0.0 {
        let tr = Rect::from_min_max(pos2(r.left(), r.bottom() - 4.0), pos2(r.right(), r.bottom()));
        let coins = CornerRadius { nw: 0, ne: 0, sw: rayon as u8, se: rayon as u8 };
        ui.painter().rect_filled(tr, coins, Color32::from_gray(120).gamma_multiply(0.85));
        let fr = Rect::from_min_max(tr.min, pos2(tr.left() + tr.width() * x.vu, tr.bottom()));
        ui.painter().rect_filled(fr, CornerRadius { nw: 0, ne: 0, sw: rayon as u8, se: 0 }, n.red);
    }
}

fn logo(ui: &Ui, n: &N, c: Pos2) -> f32 {
    let lg = Rect::from_center_size(c, vec2(28.0, 20.0));
    ui.painter().rect_filled(lg, cr(6.0), n.red);
    let o = lg.center() + vec2(1.0, 0.0);
    ui.painter().add(Shape::convex_polygon(vec![o + vec2(-4.0, -5.5), o + vec2(5.5, 0.0), o + vec2(-4.0, 5.5)], Color32::WHITE, Stroke::NONE));
    let r = texte(ui, pos2(lg.right() + 6.0, c.y), Align2::LEFT_CENTER, "Tube", fb(18.0), n.text);
    r.right()
}

/// Barre du haut de la base A : guide, logo, recherche centrée, aide, réglages, compte.
fn barre(ui: &Ui, n: &N, s: Rect) {
    let y = s.top() + 30.0;
    for k in -1..=1 {
        ui.painter().hline(s.left() + 22.0..=s.left() + 40.0, y + k as f32 * 6.0, Stroke::new(1.6, n.text));
    }
    logo(ui, n, pos2(s.left() + 78.0, y));
    let sr = Rect::from_center_size(pos2(s.center().x, y), vec2(560.0, 38.0));
    let champ = Rect::from_min_max(sr.min, pos2(sr.right() - 62.0, sr.bottom()));
    ui.painter().rect(champ, CornerRadius { nw: 19, sw: 19, ne: 0, se: 0 }, n.champ, Stroke::new(1.0, n.line), StrokeKind::Inside);
    let bt = Rect::from_min_max(pos2(champ.right() - 1.0, sr.top()), sr.max);
    ui.painter().rect(bt, CornerRadius { nw: 0, sw: 0, ne: 19, se: 19 }, n.chip, Stroke::new(1.0, n.line), StrokeKind::Inside);
    icone(ui, bt.center(), 18.0, Icon::Search, n.text);
    texte(ui, pos2(champ.left() + 18.0, y), Align2::LEFT_CENTER, "Rechercher ou coller un lien", f(14.0), n.sub);
    texte(ui, pos2(champ.right() - 16.0, y), Align2::RIGHT_CENTER, "Ctrl+F", f(11.5), n.sub.gamma_multiply(0.8));
    ui.painter().circle_filled(pos2(s.right() - 38.0, y), 16.0, hex(0xB8458F));
    texte(ui, pos2(s.right() - 38.0, y), Align2::CENTER_CENTER, "M", fb(15.0), Color32::WHITE);
    icone(ui, pos2(s.right() - 86.0, y), 20.0, Icon::Settings, n.text);
    icone(ui, pos2(s.right() - 128.0, y), 20.0, Icon::Help, n.text);
}

fn fond(ui: &Ui, n: &N, s: Rect) {
    if n.bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(s, cr(0.0), n.bg);
    }
}

/// Puces de catégories ; renvoie la droite de la dernière.
fn puces(ui: &Ui, n: &N, x: f32, y: f32, max_x: f32, noms: &[&str]) -> f32 {
    let mut x = x;
    for (i, t) in noms.iter().enumerate() {
        let g = galley(ui, t, fb(13.0), if i == 0 { n.sel_fg } else { n.text });
        let r = Rect::from_min_size(pos2(x, y), vec2(g.size().x + 24.0, 32.0));
        if r.right() > max_x {
            break;
        }
        ui.painter().rect_filled(r, cr(8.0), if i == 0 { n.sel_bg } else { n.chip });
        ui.painter().galley(pos2(r.left() + 12.0, r.center().y - g.size().y / 2.0), g, n.text);
        x = r.right() + 10.0;
    }
    x
}

/// Pastille d'action sous la vidéo (icône facultative + texte).
fn action(ui: &Ui, n: &N, x_droite: f32, y: f32, ic: Option<Icon>, t: &str) -> f32 {
    let g = galley(ui, t, fb(13.0), n.text);
    let w = g.size().x + 28.0 + if ic.is_some() { 24.0 } else { 0.0 };
    let r = Rect::from_min_size(pos2(x_droite - w, y), vec2(w, 36.0));
    ui.painter().rect_filled(r, cr(18.0), n.chip);
    let mut tx = r.left() + 14.0;
    if let Some(ic) = ic {
        icone(ui, pos2(tx + 8.0, r.center().y), 16.0, ic, n.text);
        tx += 24.0;
    }
    ui.painter().galley(pos2(tx, r.center().y - g.size().y / 2.0), g, n.text);
    r.left() - 8.0
}

/// Pouce levé (le jeu d'icônes du socle n'en a pas) : paume + pouce.
fn pouce(ui: &Ui, c: Pos2, col: Color32, bas: bool) {
    let s = if bas { -1.0 } else { 1.0 };
    let st = Stroke::new(1.5, col);
    let paume = Rect::from_center_size(c + vec2(1.5, 2.0 * s), vec2(9.0, 8.0));
    ui.painter().rect_stroke(paume, cr(2.0), st, StrokeKind::Middle);
    ui.painter().rect_stroke(Rect::from_center_size(c + vec2(-6.0, 2.0 * s), vec2(3.0, 8.0)), cr(1.0), st, StrokeKind::Middle);
    ui.painter().line_segment([paume.left_top() + vec2(0.0, if bas { 8.0 } else { 0.0 }), c + vec2(0.0, -7.0 * s)], st);
}

// ---------------------------------------------------------------------------------------------
// A « Dense » — accueil : guide complet, rangée « Reprendre », grille de 5 colonnes compactes
// ---------------------------------------------------------------------------------------------

fn guide_complet(ui: &Ui, n: &N, s: Rect) {
    let x0 = s.left() + 12.0;
    let w = 196.0;
    let mut y = s.top() + 66.0;
    let nav = [(Icon::Home, "Accueil", ""), (Icon::ListView, "Abonnements", "14"), (Icon::History, "Historique", ""), (Icon::Clock, "À regarder plus tard", "7"), (Icon::Playlist, "Playlists", "")];
    for (i, (ic, t, c)) in nav.iter().enumerate() {
        let r = Rect::from_min_size(pos2(x0, y), vec2(w, 36.0));
        if i == 0 {
            ui.painter().rect_filled(r, cr(10.0), n.chip);
        }
        icone(ui, pos2(r.left() + 22.0, r.center().y), 18.0, *ic, n.text);
        texte(ui, pos2(r.left() + 48.0, r.center().y), Align2::LEFT_CENTER, t, if i == 0 { fb(14.0) } else { f(14.0) }, n.text);
        if !c.is_empty() {
            texte(ui, pos2(r.right() - 12.0, r.center().y), Align2::RIGHT_CENTER, c, f(12.0), n.sub);
        }
        y += 38.0;
    }
    y += 8.0;
    ui.painter().hline(x0 + 8.0..=x0 + w - 8.0, y, Stroke::new(1.0, n.line));
    y += 18.0;
    texte(ui, pos2(x0 + 12.0, y), Align2::LEFT_CENTER, "Abonnements", fb(14.5), n.text);
    texte(ui, pos2(x0 + w - 12.0, y), Align2::RIGHT_CENTER, "récents", f(12.0), n.sub);
    y += 22.0;
    for (c, neuf) in CHAINES {
        let r = Rect::from_min_size(pos2(x0, y), vec2(w, 32.0));
        avatar(ui, pos2(r.left() + 22.0, r.center().y), 11.0, c);
        texte(ui, pos2(r.left() + 48.0, r.center().y), Align2::LEFT_CENTER, c, if neuf { fb(13.5) } else { f(13.5) }, if neuf { n.text } else { n.sub });
        if neuf {
            ui.painter().circle_filled(pos2(r.right() - 14.0, r.center().y), 3.5, n.red);
        }
        y += 32.0;
    }
    texte(ui, pos2(x0 + 48.0, y + 14.0), Align2::LEFT_CENTER, "Tout afficher · 38", f(13.0), n.sub);
}

fn a_accueil(ui: &mut Ui, e: &mut Etat) {
    let n = neutres(e);
    let s = ui.max_rect();
    fond(ui, &n, s);
    barre(ui, &n, s);
    guide_complet(ui, &n, s);
    let x0 = s.left() + 228.0;
    let x1 = s.right() - 24.0;
    let cw = x1 - x0;
    let mut y = s.top() + 66.0;
    puces(ui, &n, x0, y, x1 - 240.0, &["Tout", "Abonnements", "Nature", "3D", "Programmation", "Podcasts", "Musique", "En direct"]);
    texte(ui, pos2(x1, y + 16.0), Align2::RIGHT_CENTER, "Shorts et vidéos vues masqués", f(12.0), n.sub);
    y += 52.0;

    // Reprendre : ce qui est commencé, avec le temps restant
    texte(ui, pos2(x0, y), Align2::LEFT_CENTER, "Reprendre", fb(16.0), n.text);
    let g = galley(ui, "Reprendre", fb(16.0), n.text);
    texte(ui, pos2(x0 + g.size().x + 10.0, y + 1.0), Align2::LEFT_CENTER, "3 vidéos commencées", f(12.5), n.sub);
    y += 18.0;
    let rep = [(0usize, "reste 30 min · Soleil de minuit"), (4, "reste 7 min"), (7, "reste 1 h 18")];
    let iw = (cw - 2.0 * 20.0) / 3.0;
    for (k, (i, reste)) in rep.iter().enumerate() {
        let x = x0 + k as f32 * (iw + 20.0);
        let th = Rect::from_min_size(pos2(x, y), vec2(136.0, 76.5));
        vignette_video(ui, e, &n, &VIDEOS[*i], th, 8.0);
        let tw = iw - 136.0 - 12.0;
        let t = para(ui, VIDEOS[*i].t, fb(13.0), n.text, tw, 2);
        let th_h = t.size().y;
        ui.painter().galley(pos2(th.right() + 12.0, y + 1.0), t, n.text);
        texte(ui, pos2(th.right() + 12.0, y + th_h + 12.0), Align2::LEFT_CENTER, VIDEOS[*i].c, f(12.0), n.sub);
        let r = socle::ui::trunc(ui, reste, f(12.0), n.red, tw);
        ui.painter().galley(pos2(th.right() + 12.0, y + th_h + 22.0), r, n.red);
    }
    y += 76.5 + 22.0;
    ui.painter().hline(x0..=x1, y, Stroke::new(1.0, n.line));
    y += 22.0;

    // Pour toi : 5 colonnes, titre sur 2 lignes, chaîne et chiffres sur une ligne
    texte(ui, pos2(x0, y), Align2::LEFT_CENTER, "Pour toi", fb(16.0), n.text);
    y += 18.0;
    let cols = 5;
    let gap = 16.0;
    let w = (cw - gap * (cols - 1) as f32) / cols as f32;
    let th_h = w * 9.0 / 16.0;
    let ordre = [1usize, 2, 3, 5, 6, 8, 9, 10, 11, 12, 13, 14, 15, 0, 4];
    for (k, i) in ordre.iter().enumerate() {
        let (c, l) = (k % cols, k / cols);
        let x = x0 + c as f32 * (w + gap);
        let yy = y + l as f32 * (th_h + 92.0);
        if yy > s.bottom() {
            break;
        }
        let vd = &VIDEOS[*i];
        let th = Rect::from_min_size(pos2(x, yy), vec2(w, th_h));
        vignette_video(ui, e, &n, vd, th, 8.0);
        if k == 3 {
            // survol : actions rapides sur la vignette
            for (j, ic) in [Icon::Clock, Icon::Playlist].iter().enumerate() {
                let b = Rect::from_min_size(pos2(th.right() - 34.0, th.top() + 6.0 + j as f32 * 32.0), vec2(28.0, 28.0));
                ui.painter().rect_filled(b, cr(6.0), Color32::BLACK.gamma_multiply(0.78));
                icone(ui, b.center(), 15.0, *ic, Color32::WHITE);
            }
            let tip = galley(ui, "Ajouter à la file (Q)", f(11.5), Color32::WHITE);
            let tr = Rect::from_min_size(pos2(th.right() - 42.0 - tip.size().x - 12.0, th.top() + 41.0), tip.size() + vec2(12.0, 6.0));
            ui.painter().rect_filled(tr, cr(4.0), hex(0x3A3A3A));
            ui.painter().galley(tr.min + vec2(6.0, 3.0), tip, Color32::WHITE);
        }
        let t = para(ui, vd.t, fb(13.5), n.text, w, 2);
        ui.painter().galley(pos2(x, th.bottom() + 9.0), t, n.text);
        let ym = th.bottom() + 9.0 + 40.0;
        let ch = socle::ui::trunc(ui, vd.c, f(12.0), n.sub, w);
        ui.painter().galley(pos2(x, ym), ch, n.sub);
        let meta = format!("{} vues · {}", vd.vues, vd.age.trim_start_matches("il y a "));
        texte(ui, pos2(x, ym + 17.0), Align2::LEFT_TOP, &meta, f(12.0), n.sub);
    }
}

// ---------------------------------------------------------------------------------------------
// A « Dense » — page vidéo : barre de chapitres nommés, fiche technique, suite compacte
// ---------------------------------------------------------------------------------------------

fn a_video(ui: &mut Ui, e: &mut Etat) {
    let n = neutres(e);
    let s = ui.max_rect();
    fond(ui, &n, s);
    barre(ui, &n, s);
    let x0 = s.left() + 24.0;
    let colw = 380.0;
    let vw = s.width() - 48.0 - colw - 20.0;
    let vr = Rect::from_min_size(pos2(x0, s.top() + 64.0), vec2(vw, vw * 9.0 / 16.0));
    ui.painter().rect_filled(vr, cr(12.0), Color32::BLACK);
    if let Some(t) = tex_video(ui) {
        peindre(ui, &t, vr, 0.5, 0.55, 1.0, 12.0);
    }

    // barre de chapitres : segments proportionnels, nom de chacun dessous, sponsor en vert
    let by = vr.bottom() + 14.0;
    let xa = x0;
    let xb = vr.right();
    let px = |t: f32| xa + (xb - xa) * t / DUREE;
    for (k, (deb, _, nom)) in CHAP.iter().enumerate() {
        let fin = CHAP.get(k + 1).map_or(DUREE, |c| c.0);
        let cur = POS >= *deb && POS < fin;
        let (l, r) = (px(*deb) + if k > 0 { 1.5 } else { 0.0 }, px(fin) - if k < CHAP.len() - 1 { 1.5 } else { 0.0 });
        let h = if cur { 6.0 } else { 4.0 };
        let seg = Rect::from_min_max(pos2(l, by - h / 2.0), pos2(r, by + h / 2.0));
        ui.painter().rect_filled(seg, cr(2.0), n.chip);
        let vu = Rect::from_min_max(seg.min, pos2(px(POS).min(r).max(l), seg.bottom()));
        if POS > *deb {
            ui.painter().rect_filled(vu, cr(2.0), n.red);
        }
        let g = socle::ui::trunc(ui, nom, if cur { fb(12.0) } else { f(12.0) }, if cur { n.text } else { n.sub }, r - l - 8.0);
        ui.painter().galley(pos2(l, by + 9.0), g, n.text);
    }
    let sb = Rect::from_min_max(pos2(px(42.0), by - 2.0), pos2(px(80.0), by + 2.0));
    ui.painter().rect_filled(sb, cr(1.0), hex(0x00C853));
    ui.painter().circle_filled(pos2(px(POS), by), 7.0, n.red);
    let tg = galley(ui, "11:42", fb(11.0), Color32::WHITE);
    let tb = Rect::from_center_size(pos2(px(POS), by - 18.0), tg.size() + vec2(10.0, 4.0));
    ui.painter().rect_filled(tb, cr(4.0), Color32::BLACK.gamma_multiply(0.85));
    ui.painter().galley(tb.min + vec2(5.0, 2.0), tg, Color32::WHITE);

    // titre, chaîne, actions
    let mut y = by + 40.0;
    texte(ui, pos2(x0, y), Align2::LEFT_TOP, VIDEOS[0].t, fb(20.0), n.text);
    y += 38.0;
    avatar(ui, pos2(x0 + 18.0, y + 18.0), 18.0, "Carnet Boréal");
    texte(ui, pos2(x0 + 46.0, y + 9.0), Align2::LEFT_CENTER, "Carnet Boréal", fb(14.5), n.text);
    texte(ui, pos2(x0 + 46.0, y + 28.0), Align2::LEFT_CENTER, "412 k abonnés", f(12.0), n.sub);
    let ab = Rect::from_min_size(pos2(x0 + 170.0, y), vec2(96.0, 36.0));
    ui.painter().rect_filled(ab, cr(18.0), n.chip);
    texte(ui, ab.center(), Align2::CENTER_CENTER, "Abonné", fb(13.0), n.text);
    let mut xr = vr.right();
    xr = action(ui, &n, xr, y, Some(Icon::Camera), "Capture");
    xr = action(ui, &n, xr, y, Some(Icon::Playlist), "File");
    xr = action(ui, &n, xr, y, Some(Icon::Clock), "Plus tard");
    xr = action(ui, &n, xr, y, Some(Icon::Link), "Lien à 11:42");
    // j'aime | je n'aime pas
    let lr = Rect::from_min_size(pos2(xr - 118.0, y), vec2(118.0, 36.0));
    ui.painter().rect_filled(lr, cr(18.0), n.chip);
    pouce(ui, pos2(lr.left() + 22.0, lr.center().y), n.text, false);
    texte(ui, pos2(lr.left() + 36.0, lr.center().y), Align2::LEFT_CENTER, "48 k", fb(13.0), n.text);
    ui.painter().vline(lr.left() + 80.0, lr.top() + 9.0..=lr.bottom() - 9.0, Stroke::new(1.0, n.line));
    pouce(ui, pos2(lr.left() + 98.0, lr.center().y), n.text, true);
    y += 52.0;

    // fiche : ce qu'on lit d'habitude en ouvrant la description, sur deux lignes nettes
    let l1 = "1 204 311 vues · 14 juin 2024 · 2160p60 VP9 + Opus · 1 segment sponsorisé sauté (0:42 → 1:20)";
    let g1 = galley(ui, l1, fb(12.5), n.text);
    ui.painter().galley(pos2(x0, y), g1, n.text);
    y += 22.0;
    let d = para(ui, "Une semaine de canoë et de marche entre Kiruna et Abisko, sans réseau ni musique ajoutée : seulement le son pris sur place. Matériel, carte et itinéraire dans la description complète.", f(13.0), n.sub, vw - 60.0, 2);
    let dh = d.size().y;
    ui.painter().galley(pos2(x0, y), d, n.sub);
    texte(ui, pos2(x0, y + dh + 4.0), Align2::LEFT_TOP, "Description complète", fb(12.5), n.text);
    y += dh + 34.0;
    ui.painter().hline(x0..=vr.right(), y, Stroke::new(1.0, n.line));
    y += 16.0;
    texte(ui, pos2(x0, y), Align2::LEFT_TOP, "318 commentaires", fb(15.0), n.text);
    texte(ui, pos2(x0 + 150.0, y + 2.0), Align2::LEFT_TOP, "Les plus utiles", f(13.0), n.sub);
    y += 30.0;
    avatar(ui, pos2(x0 + 14.0, y + 12.0), 14.0, "Inès V.");
    texte(ui, pos2(x0 + 38.0, y), Align2::LEFT_TOP, "Inès V. · il y a 3 semaines", fb(12.5), n.text);
    texte(ui, pos2(x0 + 38.0, y + 18.0), Align2::LEFT_TOP, "Le passage à 19:05 sous la pluie, avec juste le bruit des pagaies… merci de ne pas avoir mis de musique.", f(13.0), n.text);

    // colonne de droite : ensuite + suite compacte
    let cx = s.right() - 24.0 - colw;
    let mut y = s.top() + 64.0;
    texte(ui, pos2(cx, y + 11.0), Align2::LEFT_CENTER, "Ensuite", fb(15.0), n.text);
    texte(ui, pos2(cx + colw - 52.0, y + 11.0), Align2::RIGHT_CENTER, "Lecture auto", f(12.5), n.sub);
    let p = *e.hab.palette();
    let mut pp = p;
    pp.accent = n.red;
    pp.on_accent = Color32::WHITE;
    pp.soft = n.chip;
    pp.border = n.line;
    interrupteur(ui, pos2(cx + colw - 40.0, y), true, &pp);
    y += 34.0;
    let suite = [12usize, 5, 9, 1, 3, 8, 14, 10];
    for (k, i) in suite.iter().enumerate() {
        let vd = &VIDEOS[*i];
        let th = Rect::from_min_size(pos2(cx, y), vec2(152.0, 85.5));
        if y + 85.5 > s.bottom() + 40.0 {
            break;
        }
        vignette_video(ui, e, &n, vd, th, 8.0);
        let tw = colw - 152.0 - 10.0;
        let t = para(ui, vd.t, fb(13.0), n.text, tw, 2);
        let h = t.size().y;
        ui.painter().galley(pos2(th.right() + 10.0, y), t, n.text);
        texte(ui, pos2(th.right() + 10.0, y + h + 4.0), Align2::LEFT_TOP, vd.c, f(12.0), n.sub);
        let meta = if k == 0 { "Ensuite · dans 30 min".to_string() } else { format!("{} vues · {}", vd.vues, vd.age.trim_start_matches("il y a ")) };
        texte(ui, pos2(th.right() + 10.0, y + h + 21.0), Align2::LEFT_TOP, &meta, if k == 0 { fb(12.0) } else { f(12.0) }, if k == 0 { n.red } else { n.sub });
        y += 85.5 + 10.0;
    }
}

// ---------------------------------------------------------------------------------------------
// B « File » — accueil : rail d'icônes, grandes cartes, file d'attente toujours ouverte
// ---------------------------------------------------------------------------------------------

fn rail(ui: &Ui, n: &N, s: Rect, sel: usize) {
    let mut y = s.top() + 64.0;
    for (i, (ic, t)) in [(Icon::Home, "Accueil"), (Icon::ListView, "Abonnements"), (Icon::Clock, "Plus tard"), (Icon::Playlist, "Playlists"), (Icon::History, "Historique")].iter().enumerate() {
        let r = Rect::from_min_size(pos2(s.left() + 4.0, y), vec2(72.0, 62.0));
        if i == sel {
            ui.painter().rect_filled(r.shrink2(vec2(2.0, 2.0)), cr(10.0), n.chip);
        }
        icone(ui, pos2(r.center().x, r.top() + 22.0), 20.0, *ic, n.text);
        texte(ui, pos2(r.center().x, r.top() + 45.0), Align2::CENTER_CENTER, t, f(10.0), n.text);
        if i == 1 {
            ui.painter().circle_filled(pos2(r.center().x + 13.0, r.top() + 12.0), 3.5, n.red);
        }
        y += 64.0;
    }
}

struct Ligne {
    i: usize,
    etat: &'static str,
}

fn ligne_file(ui: &Ui, e: &Etat, n: &N, r: Rect, num: &str, l: &Ligne, cur: bool) {
    let vd = &VIDEOS[l.i];
    if cur {
        ui.painter().rect_filled(r, cr(8.0), n.chip);
    }
    icone(ui, pos2(r.left() + 12.0, r.center().y), 14.0, Icon::Drag, n.sub);
    if cur {
        icone(ui, pos2(r.left() + 30.0, r.center().y), 12.0, Icon::Play, n.red);
    } else {
        texte(ui, pos2(r.left() + 30.0, r.center().y), Align2::CENTER_CENTER, num, f(12.0), n.sub);
    }
    let th = Rect::from_min_size(pos2(r.left() + 42.0, r.center().y - 27.0), vec2(96.0, 54.0));
    vignette_video(ui, e, n, vd, th, 6.0);
    let tw = r.right() - th.right() - 18.0;
    let t = para(ui, vd.t, fb(12.5), n.text, tw, 2);
    let h = t.size().y;
    ui.painter().galley(pos2(th.right() + 10.0, th.top() - 1.0), t, n.text);
    let g = socle::ui::trunc(ui, &format!("{} · {}", vd.c, l.etat), f(11.5), if cur { n.red } else { n.sub }, tw);
    ui.painter().galley(pos2(th.right() + 10.0, th.top() + h + 3.0), g, n.sub);
}

fn b_accueil(ui: &mut Ui, e: &mut Etat) {
    let n = neutres(e);
    let s = ui.max_rect();
    fond(ui, &n, s);
    barre(ui, &n, s);
    rail(ui, &n, s, 0);

    // file d'attente : panneau plein à droite
    let pw = 316.0;
    let pr = Rect::from_min_max(pos2(s.right() - 16.0 - pw, s.top() + 64.0), pos2(s.right() - 16.0, s.bottom() - 16.0));
    ui.painter().rect(pr, cr(12.0), n.panneau, Stroke::new(1.0, n.line), StrokeKind::Inside);
    let mut y = pr.top() + 18.0;
    texte(ui, pos2(pr.left() + 18.0, y + 8.0), Align2::LEFT_CENTER, "File d'attente", fb(17.0), n.text);
    texte(ui, pos2(pr.left() + 18.0, y + 32.0), Align2::LEFT_CENTER, "5 vidéos · 2 h 41 min · finit vers 23 h 10", f(12.0), n.sub);
    y += 52.0;
    let lire = Rect::from_min_size(pos2(pr.left() + 18.0, y), vec2(110.0, 34.0));
    ui.painter().rect_filled(lire, cr(17.0), n.sel_bg);
    icone(ui, pos2(lire.left() + 20.0, lire.center().y), 13.0, Icon::Play, n.sel_fg);
    texte(ui, pos2(lire.left() + 34.0, lire.center().y), Align2::LEFT_CENTER, "Tout lire", fb(13.0), n.sel_fg);
    let mel = Rect::from_min_size(pos2(lire.right() + 8.0, y), vec2(96.0, 34.0));
    ui.painter().rect_filled(mel, cr(17.0), n.chip);
    texte(ui, mel.center(), Align2::CENTER_CENTER, "Mélanger", fb(13.0), n.text);
    texte(ui, pos2(pr.right() - 18.0, y + 17.0), Align2::RIGHT_CENTER, "Vider", f(13.0), n.sub);
    y += 48.0;
    let file = [
        Ligne { i: 1, etat: "38:10" },
        Ligne { i: 2, etat: "24:13" },
        Ligne { i: 6, etat: "27:33" },
        Ligne { i: 13, etat: "19:20" },
        Ligne { i: 7, etat: "reste 1 h 18" },
    ];
    for (k, l) in file.iter().enumerate() {
        let r = Rect::from_min_size(pos2(pr.left() + 8.0, y), vec2(pw - 16.0, 66.0));
        ligne_file(ui, e, &n, r, &format!("{}", k + 1), l, false);
        y += 68.0;
    }
    // emplacement de dépôt : l'endroit où arrive la carte glissée
    let dz = Rect::from_min_size(pos2(pr.left() + 16.0, y + 4.0), vec2(pw - 32.0, 40.0));
    let st = Stroke::new(1.0, n.sub.gamma_multiply(0.6));
    let mut xx = dz.left();
    while xx < dz.right() {
        let x2 = (xx + 6.0).min(dz.right());
        ui.painter().hline(xx..=x2, dz.top(), st);
        ui.painter().hline(xx..=x2, dz.bottom(), st);
        xx += 10.0;
    }
    texte(ui, dz.center(), Align2::CENTER_CENTER, "Glisser une carte ici · ou Q au survol", f(12.0), n.sub);
    y += 64.0;
    ui.painter().hline(pr.left() + 16.0..=pr.right() - 16.0, y, Stroke::new(1.0, n.line));
    y += 18.0;
    texte(ui, pos2(pr.left() + 18.0, y), Align2::LEFT_CENTER, "À regarder plus tard", fb(14.0), n.text);
    texte(ui, pos2(pr.right() - 18.0, y), Align2::RIGHT_CENTER, "7", f(13.0), n.sub);
    y += 14.0;
    for (k, i) in [9usize, 15].iter().enumerate() {
        if y + 60.0 > pr.bottom() {
            break;
        }
        let r = Rect::from_min_size(pos2(pr.left() + 8.0, y), vec2(pw - 16.0, 62.0));
        ligne_file(ui, e, &n, r, "", &Ligne { i: *i, etat: VIDEOS[*i].d }, false);
        let _ = k;
        y += 64.0;
    }

    // grille : 3 colonnes de grandes cartes
    let x0 = s.left() + 92.0;
    let x1 = pr.left() - 24.0;
    let mut y = s.top() + 66.0;
    puces(ui, &n, x0, y, x1, &["Tout", "Abonnements", "Nature", "3D", "Programmation", "Podcasts", "Musique"]);
    y += 50.0;
    let cols = 3;
    let gap = 20.0;
    let w = (x1 - x0 - gap * (cols - 1) as f32) / cols as f32;
    let thh = w * 9.0 / 16.0;
    let ordre = [5usize, 2, 8, 12, 4, 3, 9, 14, 11];
    for (k, i) in ordre.iter().enumerate() {
        let (c, l) = (k % cols, k / cols);
        let x = x0 + c as f32 * (w + gap);
        let yy = y + l as f32 * (thh + 104.0);
        if yy > s.bottom() {
            break;
        }
        let vd = &VIDEOS[*i];
        let th = Rect::from_min_size(pos2(x, yy), vec2(w, thh));
        vignette_video(ui, e, &n, vd, th, 12.0);
        if *i == 2 {
            // déjà dans la file : repère sur la vignette
            let g = galley(ui, "Dans la file · 2", fb(11.5), Color32::WHITE);
            let b = Rect::from_min_size(th.min + vec2(10.0, 10.0), g.size() + vec2(28.0, 8.0));
            ui.painter().rect_filled(b, cr(5.0), Color32::BLACK.gamma_multiply(0.8));
            icone(ui, pos2(b.left() + 12.0, b.center().y), 12.0, Icon::Playlist, Color32::WHITE);
            ui.painter().galley(pos2(b.left() + 22.0, b.top() + 4.0), g, Color32::WHITE);
        }
        if k == 0 {
            // survol : deux gestes, en bas de la vignette
            let band = Rect::from_min_max(pos2(th.left(), th.bottom() - 44.0), th.max);
            degrade_coins(ui, band, Color32::TRANSPARENT, Color32::BLACK.gamma_multiply(0.7), CornerRadius { nw: 0, ne: 0, sw: 12, se: 12 }, false);
            let mut bx = th.left() + 10.0;
            for (ic, t) in [(Icon::Next, "Lire ensuite"), (Icon::Plus, "File")] {
                let g = galley(ui, t, fb(12.0), hex(0x0F0F0F));
                let b = Rect::from_min_size(pos2(bx, th.bottom() - 38.0), vec2(g.size().x + 34.0, 28.0));
                ui.painter().rect_filled(b, cr(14.0), Color32::WHITE.gamma_multiply(0.94));
                icone(ui, pos2(b.left() + 14.0, b.center().y), 13.0, ic, hex(0x0F0F0F));
                ui.painter().galley(pos2(b.left() + 26.0, b.center().y - g.size().y / 2.0), g, hex(0x0F0F0F));
                bx = b.right() + 6.0;
            }
        }
        avatar(ui, pos2(x + 17.0, th.bottom() + 28.0), 17.0, vd.c);
        let tw = w - 46.0;
        let t = para(ui, vd.t, fb(15.0), n.text, tw, 2);
        let h = t.size().y;
        ui.painter().galley(pos2(x + 46.0, th.bottom() + 12.0), t, n.text);
        texte(ui, pos2(x + 46.0, th.bottom() + 16.0 + h), Align2::LEFT_TOP, vd.c, f(13.0), n.sub);
        texte(ui, pos2(x + 46.0, th.bottom() + 34.0 + h), Align2::LEFT_TOP, &format!("{} vues · {}", vd.vues, vd.age), f(13.0), n.sub);
    }
}

// ---------------------------------------------------------------------------------------------
// B « File » — page vidéo : lumière d'ambiance (l'image floutée de la vidéo en fond), file en
// onglet à droite, chapitres en vignettes sous la vidéo
// ---------------------------------------------------------------------------------------------

fn b_video(ui: &mut Ui, e: &mut Etat) {
    let n = neutres(e);
    let p = *e.hab.palette();
    let s = ui.max_rect();
    fond(ui, &n, s);
    barre(ui, &n, s);
    let pw = 324.0;
    let x0 = s.left() + 24.0;
    let vw = s.width() - 48.0 - pw - 20.0;
    let vr = Rect::from_min_size(pos2(x0, s.top() + 64.0), vec2(vw, vw * 9.0 / 16.0));
    let tex = tex_video(ui);
    if let Some(t) = &tex {
        peindre(ui, t, vr, 0.5, 0.55, 1.0, 12.0);
    }
    // progression fine au bas de l'image (commandes masquées hors survol)
    let pb = Rect::from_min_max(pos2(vr.left() + 12.0, vr.bottom() - 9.0), pos2(vr.right() - 12.0, vr.bottom() - 6.0));
    ui.painter().rect_filled(pb, cr(1.5), Color32::WHITE.gamma_multiply(0.3));
    ui.painter().rect_filled(Rect::from_min_max(pb.min, pos2(pb.left() + pb.width() * POS / DUREE, pb.bottom())), cr(1.5), n.red);

    let mut y = vr.bottom() + 16.0;
    texte(ui, pos2(x0, y), Align2::LEFT_TOP, VIDEOS[0].t, fb(21.0), n.text);
    y += 38.0;
    avatar(ui, pos2(x0 + 18.0, y + 18.0), 18.0, "Carnet Boréal");
    texte(ui, pos2(x0 + 46.0, y + 9.0), Align2::LEFT_CENTER, "Carnet Boréal", fb(14.5), n.text);
    texte(ui, pos2(x0 + 46.0, y + 28.0), Align2::LEFT_CENTER, "412 k abonnés · 1,2 M vues · il y a 2 ans", f(12.0), n.sub);
    let mut xr = vr.right();
    xr = action(ui, &n, xr, y, Some(Icon::Link), "Lien à 11:42");
    xr = action(ui, &n, xr, y, Some(Icon::Clock), "Plus tard");
    let lr = Rect::from_min_size(pos2(xr - 118.0, y), vec2(118.0, 36.0));
    ui.painter().rect_filled(lr, cr(18.0), n.chip);
    pouce(ui, pos2(lr.left() + 22.0, lr.center().y), n.text, false);
    texte(ui, pos2(lr.left() + 36.0, lr.center().y), Align2::LEFT_CENTER, "48 k", fb(13.0), n.text);
    ui.painter().vline(lr.left() + 80.0, lr.top() + 9.0..=lr.bottom() - 9.0, Stroke::new(1.0, n.line));
    pouce(ui, pos2(lr.left() + 98.0, lr.center().y), n.text, true);
    y += 50.0;

    // chapitres en vignettes
    let k_n = CHAP.len();
    let gap = 10.0;
    let cw = (vw - gap * (k_n - 1) as f32) / k_n as f32;
    let crops = [(0.2, 0.6, 2.4), (0.5, 0.62, 1.6), (0.8, 0.4, 2.2), (0.35, 0.55, 3.0), (0.65, 0.75, 2.6), (0.5, 0.5, 1.2)];
    for (k, (deb, t, nom)) in CHAP.iter().enumerate() {
        let fin = CHAP.get(k + 1).map_or(DUREE, |c| c.0);
        let cur = POS >= *deb && POS < fin;
        let x = x0 + k as f32 * (cw + gap);
        let th = Rect::from_min_size(pos2(x, y), vec2(cw, cw * 9.0 / 16.0));
        if let Some(tx) = &tex {
            let (cx, cy, z) = crops[k];
            peindre(ui, tx, th, cx, cy, z, 8.0);
        }
        if cur {
            ui.painter().rect_stroke(th, cr(8.0), Stroke::new(2.0, n.red), StrokeKind::Outside);
            let pb = Rect::from_min_max(pos2(th.left(), th.bottom() - 3.0), pos2(th.left() + th.width() * (POS - deb) / (fin - deb), th.bottom()));
            ui.painter().rect_filled(pb, CornerRadius { nw: 0, ne: 0, sw: 8, se: 0 }, n.red);
        } else if POS >= fin {
            ui.painter().rect_filled(th, cr(8.0), Color32::BLACK.gamma_multiply(0.35));
        }
        texte(ui, pos2(x, th.bottom() + 8.0), Align2::LEFT_TOP, t, if cur { fb(12.0) } else { f(12.0) }, if cur { n.red } else { n.sub });
        let g = socle::ui::trunc(ui, nom, fb(12.5), n.text, cw);
        ui.painter().galley(pos2(x, th.bottom() + 24.0), g, n.text);
    }

    // panneau de droite (verre) : onglets File / Suggestions / Commentaires
    let pr = Rect::from_min_max(pos2(s.right() - 24.0 - pw, s.top() + 64.0), pos2(s.right() - 24.0, s.bottom() - 18.0));
    verre(ui, e, pr, 14.0);
    let mut y = pr.top() + 16.0;
    let mut tx = pr.left() + 18.0;
    for (i, t) in ["File · 2 / 5", "Suggestions", "Commentaires 318"].iter().enumerate() {
        let g = galley(ui, t, if i == 0 { fb(13.5) } else { f(13.5) }, if i == 0 { n.text } else { n.sub });
        let w = g.size().x;
        ui.painter().galley(pos2(tx, y), g, n.text);
        if i == 0 {
            ui.painter().rect_filled(Rect::from_min_size(pos2(tx, y + 25.0), vec2(w, 2.5)), cr(1.0), n.red);
        }
        tx += w + 20.0;
    }
    y += 28.0;
    ui.painter().hline(pr.left() + 1.0..=pr.right() - 1.0, y, Stroke::new(1.0, n.line));
    y += 12.0;
    texte(ui, pos2(pr.left() + 18.0, y + 8.0), Align2::LEFT_CENTER, "Reste 2 h 03 · finit vers 22 h 58", f(12.0), n.sub);
    y += 26.0;
    let file = [
        (Ligne { i: 4, etat: "vue" }, false, "1"),
        (Ligne { i: 0, etat: "11:42 / 41:52" }, true, "2"),
        (Ligne { i: 1, etat: "38:10" }, false, "3"),
        (Ligne { i: 6, etat: "27:33" }, false, "4"),
        (Ligne { i: 13, etat: "19:20" }, false, "5"),
    ];
    for (l, cur, num) in file.iter() {
        let r = Rect::from_min_size(pos2(pr.left() + 8.0, y), vec2(pw - 16.0, 66.0));
        ligne_file(ui, e, &n, r, num, l, *cur);
        if l.etat == "vue" {
            ui.painter().rect_filled(r, cr(8.0), if e.hab.sombre() { Color32::BLACK.gamma_multiply(0.35) } else { Color32::WHITE.gamma_multiply(0.45) });
        }
        y += 68.0;
    }
    y += 6.0;
    ui.painter().hline(pr.left() + 16.0..=pr.right() - 16.0, y, Stroke::new(1.0, n.line));
    y += 14.0;
    // après la file : réglages réels de Tube (lecture auto, minuterie)
    let mut pp = p;
    pp.accent = n.red;
    pp.on_accent = Color32::WHITE;
    pp.soft = n.chip;
    pp.border = n.line;
    for (t, sous, on) in [("Ensuite, lecture auto", "Suggestions de la dernière vidéo", true), ("Minuterie", "Pause à la fin de la file", true), ("Sauter les sponsors", "SponsorBlock · 3 segments dans la file", true)] {
        texte(ui, pos2(pr.left() + 18.0, y + 2.0), Align2::LEFT_TOP, t, fb(13.0), n.text);
        texte(ui, pos2(pr.left() + 18.0, y + 20.0), Align2::LEFT_TOP, sous, f(11.5), n.sub);
        interrupteur(ui, pos2(pr.right() - 58.0, y + 6.0), on, &pp);
        y += 46.0;
    }
}
