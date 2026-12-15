//! Maquettes du Lecteur universel, 3e série (sombre et clair). Voir examples/commun/maquettes.rs.
//! `cargo run --release --example maquettes_lecteur3 --features "habillage testmode" -- tout C:\\Dev\\maquettes`
//!
//! A « Onde » : un fichier son. La forme d'onde traverse toute la fenêtre sur l'horizon de
//! l'image, verre à 0 % (boutons sans fond), typographie d'affiche, aucun panneau.
//! B « Table » : une table lumineuse. Le dossier en planche contact (vraies proportions, sans
//! légendes), le grand aperçu en cours de rognage, une colonne d'outils ; une seule surface de
//! verre (Convertir).
#![allow(dead_code, unused_imports)]
include!("commun/maquettes.rs");

use socle::ui::bouton::{self, Etat as EB, Genre};

fn catalogue() -> Vec<Maquette> {
    vec![
        Maquette {
            nom: "lecteur3-a-onde",
            appli: identite::LECTEUR,
            sombre: true,
            // image nette, verre imposé à 0 % : les boutons perdent leur fond
            fond: Fond { exact: true, flou_verre: 0.0, ..image(wall("ThemeC", "img30.jpg"), 0.0, 0.32, 0.0, [0.5, 0.5]) },
            accent: ModeAccent::Perso(0xE8A33D),
            survol: Some(pos2(650.0, 696.0)),
            dessin: onde_vue,
        },
        Maquette {
            nom: "lecteur3-b-table",
            appli: identite::LECTEUR,
            sombre: true,
            fond: image(wall("ThemeD", "img33.jpg"), 0.3, 0.18, 0.55, [0.5, 0.5]),
            accent: ModeAccent::Perso(0xE5533C),
            survol: Some(pos2(820.0, 720.0)),
            dessin: table,
        },
        Maquette {
            nom: "lecteur3-a-video",
            appli: identite::LECTEUR,
            sombre: true,
            // le fond EST la vidéo : image nette plein cadre, verre à 0 %
            fond: Fond { exact: true, flou_verre: 0.0, ..image(wall("ThemeC", "img29.jpg"), 0.0, 0.2, 0.0, [0.5, 0.5]) },
            accent: ModeAccent::Perso(0xE8A33D),
            survol: None,
            dessin: a_video,
        },
        Maquette {
            nom: "lecteur3-a-image",
            appli: identite::LECTEUR,
            sombre: true,
            // le fond est la photo elle-même, très floue ; la photo entière est posée dessus, nette
            fond: Fond { exact: true, flou_verre: 0.0, ..image(wall("ThemeC", "img28.jpg"), 0.9, 0.3, 0.0, [0.5, 0.5]) },
            accent: ModeAccent::Perso(0xE8A33D),
            survol: Some(pos2(700.0, 590.0)),
            dessin: a_image,
        },
        Maquette {
            nom: "lecteur3-a-document",
            appli: identite::LECTEUR,
            sombre: true,
            fond: Fond { exact: true, flou_verre: 0.0, ..image(wall("ThemeD", "img32.jpg"), 0.0, 0.32, 0.0, [0.5, 0.5]) },
            accent: ModeAccent::Perso(0xE8A33D),
            survol: None,
            dessin: a_document,
        },
    ]
}

fn main() {
    lancer(catalogue)
}

// ---------------------------------------------------------------------------------------------
// Petits outils
// ---------------------------------------------------------------------------------------------

/// Texture d'une image, chargée une fois puis gardée dans la mémoire d'egui.
fn tex(ui: &Ui, nom: &str, chemin: PathBuf, taille: u32) -> TextureHandle {
    let id = Id::unique(("lecteur3-tex", nom));
    if let Some(t) = ui.ctx().data(|d| d.get_temp::<TextureHandle>(id)) {
        return t;
    }
    let img = socle::images::thumbnail(&chemin, taille, &socle::Cancel::new()).expect("image");
    let t = ui.ctx().load_texture(nom, socle::images::to_color_image(&img), egui::TextureOptions::LINEAR);
    ui.ctx().data_mut(|d| d.insert_temp(id, t.clone()));
    t
}

/// Bouton du socle peint à la main, avec survol réel (pointeur egui) et infobulle.
#[allow(clippy::too_many_arguments)]
fn btn(ui: &Ui, id: &str, r: Rect, g: Genre, st: EB, inv: bool, t: &str, ic: Option<Icon>, info: &str, p: &Palette) {
    let resp = ui.interact(r, Id::unique(("l3", id)), Sense::click());
    let st = EB { survol: st.survol || resp.hovered(), ..st };
    peindre_actuel(ui, r, g, st, inv, t, ic, p);
    if !info.is_empty() {
        let _ = resp.on_hover_text(info);
    }
}

/// Bouton au style ACTUEL des applis (celui de `theme::apply` : aplat `weak_bg_fill`, arrondi
/// et bord du thème ; action principale en aplat d'accent). Verre invisible : pas de fond, un
/// trait au survol ou quand le bouton est actif, icône détourée (le texte l'est par le socle).
#[allow(clippy::too_many_arguments)]
fn peindre_actuel(ui: &Ui, r: Rect, g: Genre, st: EB, inv: bool, t: &str, ic: Option<Icon>, p: &Palette) {
    let w = &ui.visuals().widgets;
    let v = if st.actif { &w.active } else if st.survol { &w.hovered } else { &w.inactive };
    let rayon = v.corner_radius;
    let pt = ui.painter();
    let mut fg = p.text;
    if inv {
        let trait_ = if g == Genre::Principal || st.actif { Stroke::new(1.5, p.accent) } else if st.survol { v.bg_stroke } else { Stroke::NONE };
        pt.rect_stroke(r, rayon, trait_, StrokeKind::Inside);
        if g == Genre::Principal || st.actif {
            fg = if p.dark { theme::blend(p.accent, Color32::WHITE, 0.35) } else { theme::blend(p.accent, Color32::BLACK, 0.2) };
        }
    } else if g == Genre::Principal {
        let fond = if st.survol { theme::blend(p.accent, Color32::WHITE, 0.08) } else { p.accent };
        pt.rect_filled(r, rayon, fond);
        fg = p.on_accent;
    } else {
        pt.rect(r, rayon, v.weak_bg_fill, v.bg_stroke, StrokeKind::Inside);
        if st.actif && g == Genre::Icone {
            fg = p.accent;
        }
    }
    let font = f(14.0);
    let gal = (!t.is_empty()).then(|| pt.layout_no_wrap(t.to_string(), font.clone(), fg));
    let iw = if ic.is_some() { 16.0 } else { 0.0 };
    let ecart = if ic.is_some() && gal.is_some() { 8.0 } else { 0.0 };
    let total = iw + ecart + gal.as_ref().map_or(0.0, |g| g.size().x);
    let mut x = (r.center().x - total / 2.0).round();
    if let Some(i) = ic {
        let c = pos2(x + 8.0, r.center().y);
        if inv {
            let o = if p.dark { Color32::from_black_alpha(120) } else { Color32::from_white_alpha(170) };
            let d = 1.0 / ui.ctx().pixels_per_point();
            for dv in [vec2(-d, 0.0), vec2(d, 0.0), vec2(0.0, -d), vec2(0.0, d)] {
                icone(ui, c + dv, 16.0, i, o);
            }
        }
        icone(ui, c, 16.0, i, fg);
        x += iw + ecart;
    }
    if !t.is_empty() {
        texte(ui, pos2(x, r.center().y), Align2::LEFT_CENTER, t, font, fg);
    }
}

fn mur(e: &Etat, nom: &str) -> usize {
    e.murs.iter().position(|(n, _)| n.starts_with(&format!("{nom}."))).unwrap_or(0)
}

fn xorshift(s: &mut u32) -> f32 {
    *s ^= *s << 13;
    *s ^= *s >> 17;
    *s ^= *s << 5;
    (*s % 10_000) as f32 / 10_000.0
}

/// Amplitudes d'un enregistrement de plein air : rafales lentes, bruit, deux silences.
fn amplitudes(n: usize, seed: u32) -> Vec<f32> {
    let mut s = seed.wrapping_mul(2_654_435_761) | 1;
    let mut lisse = 0.4;
    (0..n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let rafale = 0.5 + 0.5 * (t * 17.0).sin() * (t * 3.1 + 0.7).cos();
            let silence = if (0.17..0.2).contains(&t) || (0.71..0.735).contains(&t) { 0.12 } else { 1.0 };
            let entree = (t * 40.0).min(1.0) * ((1.0 - t) * 30.0).min(1.0);
            let r = xorshift(&mut s);
            lisse = lisse * 0.55 + r * 0.45;
            ((0.18 + 0.82 * rafale.powf(1.4)) * (0.35 + 0.65 * lisse) * silence * entree).clamp(0.03, 1.0)
        })
        .collect()
}

fn mmss(s: f32) -> String {
    format!("{:02}:{:02}", (s / 60.0) as u32, (s % 60.0) as u32)
}

// ---------------------------------------------------------------------------------------------
// A — « Onde » : un son. La forme d'onde est posée sur l'horizon de l'image et s'y reflète ;
// pas de panneau, verre à 0 %. Un titre d'affiche, un compteur énorme, l'extrait entre crochets.
// ---------------------------------------------------------------------------------------------

fn onde_vue(ui: &mut Ui, e: &mut Etat) {
    let p = *e.hab.palette();
    let inv = e.hab.verre_invisible();
    let ec = ui.max_rect();
    let (x0, x1) = (ec.left() + 56.0, ec.right() - 56.0);
    let fort = p.text;
    let doux = p.muted;
    let acc = p.accent;

    // --- en-tête : dossier, titre d'affiche, données techniques
    texte(ui, pos2(x0, ec.top() + 46.0), Align2::LEFT_TOP, "Crêtes, août", fb(13.0), doux);
    let titre = texte(ui, pos2(x0 - 3.0, ec.top() + 62.0), Align2::LEFT_TOP, "vent-cretes", fd(66.0), fort);
    let mut x = x0;
    for (i, s) in ["M4A", "AAC 256 kb/s", "48 kHz", "stéréo", "4,7 Mo"].iter().enumerate() {
        let c = if i == 0 { fort } else { doux };
        let r = texte(ui, pos2(x, titre.bottom() + 6.0), Align2::LEFT_TOP, s, mono(13.0), c);
        x = r.right() + 18.0;
    }

    // --- en haut à droite : trois icônes, puis la liste du dossier (comme un dos de disque)
    let mut bx = x1;
    for (id, ic, info) in [("plein", Icon::Fullscreen, "Plein écran (F)"), ("cmd", Icon::Command, "Commandes (Ctrl+K)"), ("ouvrir", Icon::Open, "Ouvrir (Ctrl+O)")] {
        let r = Rect::from_min_size(pos2(bx - 32.0, ec.top() + 40.0), vec2(32.0, 32.0));
        btn(ui, id, r, Genre::Icone, EB::default(), inv, "", Some(ic), info, &p);
        bx -= 38.0;
    }
    let lx0 = x1 - 300.0;
    let mut y = ec.top() + 104.0;
    texte(ui, pos2(x1, y), Align2::RIGHT_TOP, "3 / 11", mono(12.0), doux);
    y += 26.0;
    let pistes = [("01", "aube-chants.m4a", "03:48"), ("02", "marche-foret.mp3", "12:05"), ("03", "vent-cretes.m4a", "02:31"), ("04", "ruisseau.wav", "06:10"), ("05", "refuge-soir.m4a", "04:22"), ("06", "orage-loin.mp3", "08:57")];
    for (i, (n, nom, d)) in pistes.iter().enumerate() {
        let cur = i == 2;
        let cy = y + 12.0;
        if cur {
            ui.painter().rect_filled(Rect::from_min_size(pos2(lx0 - 14.0, cy - 9.0), vec2(2.5, 18.0)), cr(0.0), acc);
        }
        texte(ui, pos2(lx0, cy), Align2::LEFT_CENTER, n, mono(12.0), if cur { acc } else { doux });
        texte(ui, pos2(lx0 + 30.0, cy), Align2::LEFT_CENTER, nom, if cur { fb(14.0) } else { f(14.0) }, if cur { fort } else { fort.gamma_multiply(0.82) });
        texte(ui, pos2(x1, cy), Align2::RIGHT_CENTER, d, mono(12.0), doux);
        y += 26.0;
    }

    // --- l'onde, sur l'horizon de l'image, avec son reflet
    let duree = 151.0;
    let (t_in, t_out, t_lec) = (42.3, 96.8, 72.0);
    let base = ec.top() + 483.0;
    let (haut, bas) = (170.0, 58.0);
    let pas = 4.0;
    let n = ((x1 - x0) / pas) as usize;
    let amp = amplitudes(n, 7);
    let xt = |t: f32| x0 + (x1 - x0) * t / duree;
    let (xi, xo, xl) = (xt(t_in), xt(t_out), xt(t_lec));
    for (i, a) in amp.iter().enumerate() {
        let x = x0 + i as f32 * pas + 1.0;
        let dans = x >= xi && x <= xo;
        let lu = x <= xl;
        let c = match (lu, dans) {
            (true, true) => acc,
            (true, false) => acc.gamma_multiply(0.5),
            (false, true) => fort.gamma_multiply(0.9),
            (false, false) => fort.gamma_multiply(0.38),
        };
        let r = Rect::from_min_max(pos2(x, base - haut * a), pos2(x + 2.5, base - 1.0));
        ui.painter().rect_filled(r, cr(0.0), c);
        let rr = Rect::from_min_max(pos2(x, base + 1.0), pos2(x + 2.5, base + 1.0 + bas * a));
        ui.painter().rect_filled(rr, cr(0.0), c.gamma_multiply(0.38));
    }
    // crochets de l'extrait : traits pleins, temps au-dessus
    let (yh, yb) = (base - haut - 30.0, base + bas + 8.0);
    for (xx, t, ic, al) in [(xi, t_in, Icon::MarkIn, Align2::LEFT_BOTTOM), (xo, t_out, Icon::MarkOut, Align2::RIGHT_BOTTOM)] {
        ui.painter().vline(xx, yh..=yb, Stroke::new(1.5, acc));
        let dx = if al == Align2::LEFT_BOTTOM { 1.0 } else { -1.0 };
        ui.painter().hline(xx..=xx + 8.0 * dx, yh, Stroke::new(1.5, acc));
        ui.painter().hline(xx..=xx + 8.0 * dx, yb, Stroke::new(1.5, acc));
        let s = format!("{}.{}", mmss(t), ((t.fract()) * 10.0).round() as u32);
        texte(ui, pos2(xx + 14.0 * dx, yh + 1.0), if dx > 0.0 { Align2::LEFT_CENTER } else { Align2::RIGHT_CENTER }, &s, mono(13.0), acc);
        let _ = ic;
    }
    // durée de l'extrait, au milieu des crochets
    texte(ui, pos2((xi + xo) / 2.0, yh + 1.0), Align2::CENTER_CENTER, "54,5 s", fb(15.0), acc);
    // tête de lecture
    ui.painter().vline(xl, (base - haut - 8.0)..=yb, Stroke::new(1.0, fort));
    ui.painter().rect_filled(Rect::from_center_size(pos2(xl, base - haut - 8.0), vec2(7.0, 7.0)), cr(0.0), fort);
    // règle des temps
    let yr = yb + 14.0;
    let mut t = 0.0;
    while t <= duree {
        let xx = xt(t);
        let grand = (t as u32) % 30 == 0;
        ui.painter().vline(xx, yr..=yr + if grand { 7.0 } else { 4.0 }, Stroke::new(1.0, doux));
        if grand {
            texte(ui, pos2(xx + 3.0, yr + 9.0), Align2::LEFT_TOP, &format!("{}:{:02}", (t / 60.0) as u32, (t % 60.0) as u32), mono(10.5), doux);
        }
        t += 10.0;
    }

    // --- bas : compteur d'affiche, lecture, puis l'extrait à droite
    let yc = ec.top() + 742.0;
    let cpt = texte(ui, pos2(x0 - 4.0, yc + 6.0), Align2::LEFT_BOTTOM, "01:12", fd(84.0), fort);
    texte(ui, pos2(cpt.right() + 10.0, cpt.bottom() - 18.0), Align2::LEFT_BOTTOM, "/ 02:31", f(20.0), doux);
    let ym = cpt.center().y + 4.0;
    let mut bx = cpt.right() + 120.0;
    let ico = |ui: &Ui, bx: &mut f32, id: &str, ic: Icon, st: EB, info: &str| {
        let r = Rect::from_min_size(pos2(*bx, ym - 18.0), vec2(36.0, 36.0));
        btn(ui, id, r, Genre::Icone, st, inv, "", Some(ic), info, &p);
        *bx += 42.0;
    };
    ico(ui, &mut bx, "prec", Icon::StepBack, EB::default(), "Fichier précédent (PgPréc)");
    ico(ui, &mut bx, "m10", Icon::Back10, EB::default(), "−10 s (J)");
    let rp = Rect::from_min_size(pos2(bx + 4.0, ym - 26.0), vec2(52.0, 52.0));
    btn(ui, "lecture", rp, Genre::Principal, EB::default(), inv, "", Some(Icon::Pause), "Pause (Espace)", &p);
    bx += 66.0;
    ico(ui, &mut bx, "p10", Icon::Fwd10, EB::default(), "+10 s (L)");
    ico(ui, &mut bx, "suiv", Icon::Next, EB::default(), "Fichier suivant (PgSuiv)");
    bx += 22.0;
    ico(ui, &mut bx, "boucle", Icon::Loop, EB { actif: true, ..EB::default() }, "Boucle sur l'extrait");
    let rv = Rect::from_min_size(pos2(bx, ym - 16.0), vec2(56.0, 32.0));
    btn(ui, "vitesse", rv, Genre::Secondaire, EB::default(), inv, "1,25×", None, "Vitesse (clic droit : moins vite)", &p);
    bx += 70.0;
    icone(ui, pos2(bx + 8.0, ym), 18.0, Icon::VolumeLevel(2), doux);
    let vol = Rect::from_min_size(pos2(bx + 26.0, ym - 1.0), vec2(80.0, 2.0));
    ui.painter().rect_filled(vol, cr(0.0), doux.gamma_multiply(0.5));
    ui.painter().rect_filled(Rect::from_min_size(vol.min, vec2(80.0 * 0.72, 2.0)), cr(0.0), fort);

    // extrait : durée en grand, bornes, deux boutons
    let rx = Rect::from_min_size(pos2(x1 - 116.0, ym - 18.0), vec2(116.0, 36.0));
    btn(ui, "extraire", rx, Genre::Principal, EB::default(), inv, "Extraire", Some(Icon::Scissors), "Enregistrer l'extrait à côté (Ctrl+S)", &p);
    let rf = Rect::from_min_size(pos2(rx.left() - 72.0, ym - 18.0), vec2(64.0, 36.0));
    btn(ui, "format", rf, Genre::Secondaire, EB::default(), inv, "M4A", None, "Format : M4A (copie sans réencodage), MP3, WAV", &p);
}

// ---------------------------------------------------------------------------------------------
// B — « Table » : le dossier posé comme sur une table lumineuse. Planche contact aux vraies
// proportions (l'image entre les tirages), aperçu en cours de rognage, outils en colonne ;
// une seule surface de verre : Convertir.
// ---------------------------------------------------------------------------------------------

/// Lignes justifiées : hauteur commune telle que la ligne remplit exactement la largeur.
fn ligne_justifiee(x0: f32, largeur: f32, y: f32, gouttiere: f32, ratios: &[f32]) -> (Vec<Rect>, f32) {
    let h = (largeur - gouttiere * (ratios.len() - 1) as f32) / ratios.iter().sum::<f32>();
    let mut x = x0;
    let v = ratios
        .iter()
        .map(|r| {
            let rr = Rect::from_min_size(pos2(x, y), vec2(r * h, h));
            x += r * h + gouttiere;
            rr
        })
        .collect();
    (v, h)
}

/// Vignette prise dans une zone de l'image (u0, v0, u1, v1), rognée au format du rectangle.
fn detail(ui: &Ui, e: &Etat, i: usize, z: [f32; 4], r: Rect, rayon: f32) {
    let Some((_, t)) = e.murs.get(i) else { return };
    let s = t.size_vec2();
    let (zw, zh) = ((z[2] - z[0]) * s.x, (z[3] - z[1]) * s.y);
    let (ra, za) = (r.width() / r.height(), zw / zh);
    let (cu, cv) = ((z[0] + z[2]) / 2.0, (z[1] + z[3]) / 2.0);
    let (du, dv) = if za > ra { ((z[2] - z[0]) * ra / za / 2.0, (z[3] - z[1]) / 2.0) } else { ((z[2] - z[0]) / 2.0, (z[3] - z[1]) * za / ra / 2.0) };
    let uv = Rect::from_min_max(pos2(cu - du, cv - dv), pos2(cu + du, cv + dv));
    egui::Image::new((t.id(), r.size())).uv(uv).corner_radius(cr(rayon)).paint_at(ui, r);
}

fn table(ui: &mut Ui, e: &mut Etat) {
    let p = *e.hab.palette();
    let inv = e.hab.verre_invisible();
    let ec = ui.max_rect();
    let m = 32.0;
    let fort = p.text;
    let doux = p.muted;
    let acc = p.accent;

    // --- grand aperçu, sans cadre, au format exact de la photo (16:9)
    let big = tex(ui, "b-apercu", wall("ThemeC", "img31.jpg"), 1600);
    let ap = Rect::from_min_size(ec.min + vec2(m, m), vec2(784.0, 441.0));
    egui::Image::new((big.id(), ap.size())).paint_at(ui, ap);
    // rognage 3:2 en cours : dehors assombri, tiers, poignées d'angle
    let rg = Rect::from_min_size(pos2(ap.left() + 150.0, ap.top() + 34.0), vec2(558.0, 372.0));
    let nuit = Color32::from_black_alpha(150);
    for r in [
        Rect::from_min_max(ap.min, pos2(ap.right(), rg.top())),
        Rect::from_min_max(pos2(ap.left(), rg.bottom()), ap.max),
        Rect::from_min_max(pos2(ap.left(), rg.top()), pos2(rg.left(), rg.bottom())),
        Rect::from_min_max(pos2(rg.right(), rg.top()), pos2(ap.right(), rg.bottom())),
    ] {
        ui.painter().rect_filled(r, cr(0.0), nuit);
    }
    let blanc = Color32::WHITE;
    ui.painter().rect_stroke(rg, cr(0.0), Stroke::new(1.0, blanc.gamma_multiply(0.9)), StrokeKind::Inside);
    for k in 1..3 {
        let fx = rg.left() + rg.width() * k as f32 / 3.0;
        let fy = rg.top() + rg.height() * k as f32 / 3.0;
        ui.painter().vline(fx, rg.y_range(), Stroke::new(1.0, blanc.gamma_multiply(0.3)));
        ui.painter().hline(rg.x_range(), fy, Stroke::new(1.0, blanc.gamma_multiply(0.3)));
    }
    let l = 20.0;
    for (c, dx, dy) in [(rg.left_top(), 1.0, 1.0), (rg.right_top(), -1.0, 1.0), (rg.left_bottom(), 1.0, -1.0), (rg.right_bottom(), -1.0, -1.0)] {
        let s = Stroke::new(3.0, blanc);
        ui.painter().line_segment([c, c + vec2(l * dx, 0.0)], s);
        ui.painter().line_segment([c, c + vec2(0.0, l * dy)], s);
    }

    // --- colonne d'outils, collée à l'aperçu
    let tx = ap.right() + 14.0;
    let mut ty = ap.top();
    let outils: [(&str, Icon, &str, bool, f32); 7] = [
        ("rotg", Icon::RotL, "Tourner à gauche (Maj+R)", false, 0.0),
        ("rotd", Icon::RotR, "Tourner à droite (R)", false, 0.0),
        ("mirh", Icon::FlipH, "Miroir horizontal", false, 0.0),
        ("mirv", Icon::FlipV, "Miroir vertical", false, 14.0),
        ("rogner", Icon::Crop, "Rogner", true, 0.0),
        ("taille", Icon::Resize, "Redimensionner", false, 14.0),
        ("annuler", Icon::Undo, "Annuler (Ctrl+Z)", false, 0.0),
    ];
    for (id, ic, info, actif, apres) in outils {
        let r = Rect::from_min_size(pos2(tx, ty), vec2(34.0, 34.0));
        btn(ui, id, r, Genre::Icone, EB { actif, ..EB::default() }, inv, "", Some(ic), info, &p);
        ty += 40.0 + apres;
    }

    // --- colonne d'information : nom en grand, données, rognage
    let cx = tx + 34.0 + 34.0;
    let cx1 = ec.right() - m;
    texte(ui, pos2(cx, ap.top() + 2.0), Align2::LEFT_TOP, "Lacs 2026", fb(13.0), doux);
    texte(ui, pos2(cx1, ap.top() + 2.0), Align2::RIGHT_TOP, "3 / 15", mono(13.0), doux);
    let nom = texte(ui, pos2(cx - 2.0, ap.top() + 22.0), Align2::LEFT_TOP, "dunes-lac", fb(36.0), fort);
    texte(ui, pos2(nom.right() + 2.0, nom.bottom() - 7.0), Align2::LEFT_BOTTOM, ".jpg", f(20.0), doux);
    let mut y = nom.bottom() + 10.0;
    for (a, b) in [("3840 × 2160", "8,3 Mpx"), ("JPEG", "2,9 Mo"), ("14/09/2026", "07:12")] {
        texte(ui, pos2(cx, y), Align2::LEFT_TOP, a, mono(13.0), fort);
        texte(ui, pos2(cx + 128.0, y), Align2::LEFT_TOP, b, mono(13.0), doux);
        y += 21.0;
    }

    // rognage : proportions en onglets typographiques, taille obtenue, deux boutons
    y += 26.0;
    let mut x = cx;
    for (s, sel) in [("Libre", false), ("1:1", false), ("4:3", false), ("3:2", true), ("16:9", false), ("Orig.", false)] {
        let r = texte(ui, pos2(x, y), Align2::LEFT_TOP, s, if sel { fb(14.0) } else { f(14.0) }, if sel { fort } else { doux });
        if sel {
            ui.painter().hline(r.x_range(), r.bottom() + 5.0, Stroke::new(2.0, acc));
        }
        x = r.right() + 16.0;
    }
    ui.painter().hline(cx..=cx1, y + 26.0, Stroke::new(1.0, p.border.gamma_multiply(0.8)));
    y += 42.0;
    texte(ui, pos2(cx, y), Align2::LEFT_TOP, "3456 × 2304", mono(22.0), fort);
    let rr = Rect::from_min_size(pos2(cx1 - 104.0, y - 4.0), vec2(104.0, 34.0));
    btn(ui, "rogner-ok", rr, Genre::Secondaire, EB::default(), inv, "Rogner", Some(Icon::Check), "Rogner (Entrée)", &p);

    // --- Convertir : la seule surface de verre
    let cv = Rect::from_min_max(pos2(cx - 18.0, y + 58.0), pos2(cx1 + 14.0, ap.bottom()));
    verre(ui, e, cv, 12.0);
    let mut y = cv.top() + 18.0;
    texte(ui, pos2(cx, y), Align2::LEFT_TOP, "Convertir", fb(15.0), fort);
    y += 34.0;
    let mut x = cx;
    for (s, sel) in [("PDF", false), ("PNG", false), ("JPG", false), ("WEBP", true), ("GIF", false), ("TIFF", false), ("ICO", false)] {
        let r = texte(ui, pos2(x, y), Align2::LEFT_TOP, s, if sel { fb(13.0) } else { f(13.0) }, if sel { fort } else { doux });
        if sel {
            ui.painter().hline(r.x_range(), r.bottom() + 4.0, Stroke::new(2.0, acc));
        }
        x = r.right() + 14.0;
    }
    y += 36.0;
    // estimation : avant → après, en grand
    let a = texte(ui, pos2(cx, y), Align2::LEFT_TOP, "2,9 Mo", mono(15.0), doux);
    icone(ui, pos2(a.right() + 14.0, a.center().y), 14.0, Icon::ArrowRight, doux);
    let b = texte(ui, pos2(a.right() + 28.0, y - 9.0), Align2::LEFT_TOP, "0,9 Mo", fb(28.0), fort);
    texte(ui, pos2(cx1, y), Align2::RIGHT_TOP, "qualité 80", mono(13.0), doux);
    let _ = b;
    let rb = Rect::from_min_size(pos2(cx1 - 128.0, cv.bottom() - 52.0), vec2(128.0, 36.0));
    btn(ui, "convertir", rb, Genre::Principal, EB::default(), inv, "Convertir", Some(Icon::Convert), "Convertir en WEBP", &p);
    let rl = Rect::from_min_size(pos2(rb.left() - 92.0, rb.top()), vec2(84.0, 36.0));
    btn(ui, "lot", rl, Genre::Secondaire, EB::default(), inv, "Les 13", Some(Icon::Grid), "Convertir les 13 images du dossier", &p);

    // --- planche contact : deux lignes justifiées, vraies proportions, sans légende
    let px0 = ec.left() + m;
    let larg = ec.width() - 2.0 * m;
    let g = 10.0;
    let r1 = [1.5, 0.667, 1.78, 1.0, 1.333, 1.78, 0.75];
    let r2 = [1.78, 1.333, 0.667, 1.5, 1.78, 1.0, 0.72, 0.72];
    let n1 = ["img28", "img34", "img31", "img33", "img29", "img30", "img32"];
    // (image, zone gardée en coordonnées 0..1) : des détails d'images pour varier les tirages
    let n2: [(&str, [f32; 4]); 8] = [
        ("img19", [0.0, 0.0, 1.0, 1.0]),
        ("img28", [0.5, 0.55, 1.0, 1.0]),
        ("img35", [0.0, 0.0, 1.0, 1.0]),
        ("img29", [0.0, 0.3, 0.62, 0.78]),
        ("img0", [0.0, 0.0, 1.0, 1.0]),
        ("img30", [0.3, 0.25, 0.75, 0.75]),
        ("", [0.0; 4]),
        ("", [0.0; 4]),
    ];
    let y1 = ap.bottom() + 30.0;
    let (l1, h1) = ligne_justifiee(px0, larg, y1, g, &r1);
    let (l2, _) = ligne_justifiee(px0, larg, y1 + h1 + g, g, &r2);
    let infos1 = ["aube-cretes.jpg · 3,4 Mo", "pivoine.heic · 2,2 Mo", "dunes-lac.jpg · 2,9 Mo", "jade.jpg · 1,8 Mo", "berge-nord.heic · 2,1 Mo", "lac-panorama.tif · 61,2 Mo", "voile.jpg · 1,6 Mo"];
    let infos2 = ["bleu-nuit.png · 4,1 Mo", "rive-herbes.jpg · 2,6 Mo", "ruban-gris.jpg · 2,0 Mo", "foret-reflet.jpg · 3,1 Mo", "bleu-jour.png · 5,8 Mo", "brume-matin.dng · 28,7 Mo", "", ""];
    for (i, r) in l1.iter().enumerate() {
        miniature(ui, e, mur(e, n1[i]), *r, 3.0);
        let resp = ui.interact(*r, Id::unique(("pl1", i)), Sense::click());
        let _ = resp.on_hover_text(infos1[i]);
        if i == 2 {
            ui.painter().rect_stroke(r.expand(4.0), cr(6.0), Stroke::new(2.0, acc), StrokeKind::Inside);
        }
    }
    for (i, r) in l2.iter().enumerate() {
        if n2[i].0.is_empty() {
            // fichiers qui ne sont pas des images : une fiche nette, pas de vignette inventée
            let (ic, nom, info) = if i == 6 { (Icon::Pdf, "trace-gps.pdf", "2 pages") } else { (Icon::Audio, "vent-cretes.m4a", "02:31") };
            ui.painter().rect(*r, cr(3.0), p.surface, Stroke::new(1.0, p.border), StrokeKind::Inside);
            icone(ui, pos2(r.center().x, r.top() + r.height() * 0.36), 26.0, ic, doux);
            texte(ui, pos2(r.center().x, r.bottom() - 30.0), Align2::CENTER_CENTER, nom, f(11.0), fort);
            texte(ui, pos2(r.center().x, r.bottom() - 15.0), Align2::CENTER_CENTER, info, mono(10.5), doux);
            continue;
        }
        detail(ui, e, mur(e, n2[i].0), n2[i].1, *r, 3.0);
        let resp = ui.interact(*r, Id::unique(("pl2", i)), Sense::click());
        if resp.hovered() {
            ui.painter().rect_stroke(*r, cr(3.0), Stroke::new(1.5, Color32::WHITE.gamma_multiply(0.85)), StrokeKind::Inside);
        }
        let _ = resp.on_hover_text(infos2[i]);
    }
}

// ---------------------------------------------------------------------------------------------
// Variantes de A pour les autres contenus : même principe (aucun panneau, contenu dominant,
// titre et compteur d'affiche, liste du dossier à droite, verre à 0 %).
// ---------------------------------------------------------------------------------------------

fn a_entete(ui: &Ui, p: &Palette, x0: f32, y0: f32, dossier: &str, titre: &str, taille: f32, infos: &[&str]) -> Rect {
    texte(ui, pos2(x0, y0 + 46.0), Align2::LEFT_TOP, dossier, fb(13.0), p.muted);
    let t = texte(ui, pos2(x0 - 3.0, y0 + 62.0), Align2::LEFT_TOP, titre, fd(taille), p.text);
    let mut x = x0;
    for (i, s) in infos.iter().enumerate() {
        let r = texte(ui, pos2(x, t.bottom() + 6.0), Align2::LEFT_TOP, s, mono(13.0), if i == 0 { p.text } else { p.muted });
        x = r.right() + 18.0;
    }
    t
}

fn a_icones(ui: &Ui, p: &Palette, inv: bool, x1: f32, y: f32) {
    let mut bx = x1;
    for (id, ic, info) in [("plein", Icon::Fullscreen, "Plein écran (F)"), ("cmd", Icon::Command, "Commandes (Ctrl+K)"), ("ouvrir", Icon::Open, "Ouvrir (Ctrl+O)")] {
        btn(ui, id, Rect::from_min_size(pos2(bx - 32.0, y), vec2(32.0, 32.0)), Genre::Icone, EB::default(), inv, "", Some(ic), info, p);
        bx -= 38.0;
    }
}

fn a_liste(ui: &Ui, p: &Palette, lx0: f32, x1: f32, y0: f32, pos: &str, items: &[(&str, &str)], cur: usize) {
    texte(ui, pos2(x1, y0), Align2::RIGHT_TOP, pos, mono(12.0), p.muted);
    let mut y = y0 + 26.0;
    for (i, (nom, d)) in items.iter().enumerate() {
        let c = i == cur;
        let cy = y + 12.0;
        if c {
            ui.painter().rect_filled(Rect::from_min_size(pos2(lx0 - 14.0, cy - 9.0), vec2(2.5, 18.0)), cr(0.0), p.accent);
        }
        texte(ui, pos2(lx0, cy), Align2::LEFT_CENTER, &format!("{:02}", i + 1), mono(12.0), if c { p.accent } else { p.muted });
        texte(ui, pos2(lx0 + 30.0, cy), Align2::LEFT_CENTER, nom, if c { fb(14.0) } else { f(14.0) }, if c { p.text } else { p.text.gamma_multiply(0.82) });
        texte(ui, pos2(x1, cy), Align2::RIGHT_CENTER, d, mono(12.0), p.muted);
        y += 26.0;
    }
}

/// Rangée de boutons-icônes (36 pt) ; `principal` = le gros bouton de lecture.
fn a_rangee(ui: &Ui, p: &Palette, inv: bool, mut x: f32, ym: f32, items: &[(&str, Icon, &str, u8)]) -> f32 {
    for (id, ic, info, genre) in items {
        match genre {
            1 => {
                btn(ui, id, Rect::from_min_size(pos2(x + 4.0, ym - 26.0), vec2(52.0, 52.0)), Genre::Principal, EB::default(), inv, "", Some(*ic), info, p);
                x += 66.0;
            }
            2 => {
                btn(ui, id, Rect::from_min_size(pos2(x, ym - 18.0), vec2(36.0, 36.0)), Genre::Icone, EB { actif: true, ..EB::default() }, inv, "", Some(*ic), info, p);
                x += 42.0;
            }
            9 => x += 22.0,
            _ => {
                btn(ui, id, Rect::from_min_size(pos2(x, ym - 18.0), vec2(36.0, 36.0)), Genre::Icone, EB::default(), inv, "", Some(*ic), info, p);
                x += 42.0;
            }
        }
    }
    x
}

/// Compteur d'affiche : grand nombre + petit total. Renvoie le rectangle du grand nombre.
fn a_compteur(ui: &Ui, p: &Palette, x0: f32, bas: f32, grand: &str, taille: f32, petit: &str) -> Rect {
    let c = texte(ui, pos2(x0 - 4.0, bas), Align2::LEFT_BOTTOM, grand, fd(taille), p.text);
    texte(ui, pos2(c.right() + 10.0, c.bottom() - taille * 0.21), Align2::LEFT_BOTTOM, petit, f(20.0), p.muted);
    c
}

fn a_video(ui: &mut Ui, e: &mut Etat) {
    let p = *e.hab.palette();
    let inv = e.hab.verre_invisible();
    let ec = ui.max_rect();
    let (x0, x1) = (ec.left() + 56.0, ec.right() - 56.0);
    let (fort, doux, acc) = (p.text, p.muted, p.accent);
    a_entete(ui, &p, x0, ec.top(), "Randonnée, lac", "randonnee-lac", 66.0, &["MP4", "H.264", "3840 × 2160", "29,97 i/s", "1,42 Go"]);
    a_icones(ui, &p, inv, x1, ec.top() + 40.0);
    let vids = [("randonnee-lac-01.mp4", "09:31"), ("randonnee-lac-02.mp4", "14:05"), ("randonnee-lac.mp4", "12:48"), ("bivouac-nuit.mov", "03:42"), ("drone-cretes.mkv", "06:15"), ("descente.mp4", "22:07")];
    a_liste(ui, &p, x1 - 300.0, x1, ec.top() + 104.0, "3 / 8", &vids, 2);

    // frise : les images de la vidéo (un panoramique), l'extrait entre crochets
    let duree = 768.0;
    let (t_in, t_out, t_lec) = (130.0, 335.2, 252.0);
    let (fy0, fh) = (ec.top() + 530.0, 62.0);
    let xt = |t: f32| x0 + (x1 - x0) * t / duree;
    let (xi, xo, xl) = (xt(t_in), xt(t_out), xt(t_lec));
    let n = 12;
    let iw = (x1 - x0) / n as f32;
    let i29 = mur(e, "img29");
    for k in 0..n {
        let r = Rect::from_min_size(pos2(x0 + k as f32 * iw, fy0), vec2(iw - 1.0, fh));
        let u = 0.04 * k as f32;
        let z = 0.55 - 0.012 * k as f32;
        detail(ui, e, i29, [u, 0.25, (u + z).min(1.0), 0.25 + z * 0.9], r, 0.0);
    }
    // hors extrait : voilé
    let voile = Color32::from_black_alpha(115);
    ui.painter().rect_filled(Rect::from_min_max(pos2(x0, fy0), pos2(xi, fy0 + fh)), cr(0.0), voile);
    ui.painter().rect_filled(Rect::from_min_max(pos2(xo, fy0), pos2(x1, fy0 + fh)), cr(0.0), voile);
    let (yh, yb) = (fy0 - 30.0, fy0 + fh + 8.0);
    for (xx, t, dx) in [(xi, t_in, 1.0), (xo, t_out, -1.0)] {
        ui.painter().vline(xx, yh..=yb, Stroke::new(1.5, acc));
        ui.painter().hline(xx..=xx + 8.0 * dx, yh, Stroke::new(1.5, acc));
        ui.painter().hline(xx..=xx + 8.0 * dx, yb, Stroke::new(1.5, acc));
        ui.painter().rect_stroke(Rect::from_min_max(pos2(xx.min(xx + 3.0 * dx), fy0), pos2(xx.max(xx + 3.0 * dx), fy0 + fh)), cr(0.0), Stroke::new(1.5, acc), StrokeKind::Inside);
        texte(ui, pos2(xx + 14.0 * dx, yh + 1.0), if dx > 0.0 { Align2::LEFT_CENTER } else { Align2::RIGHT_CENTER }, &mmss(t), mono(13.0), acc);
    }
    ui.painter().hline(xi..=xo, fy0, Stroke::new(1.5, acc));
    ui.painter().hline(xi..=xo, fy0 + fh, Stroke::new(1.5, acc));
    texte(ui, pos2((xi + xo) / 2.0, yh + 1.0), Align2::CENTER_CENTER, "3 min 25", fb(15.0), acc);
    // moments forts (bruits soudains, touche N) : petits triangles au-dessus de la frise
    for t in [62.0, 188.0, 301.0, 455.0, 610.0, 702.0] {
        let x = xt(t);
        let y = fy0 - 6.0;
        ui.painter().add(Shape::convex_polygon(vec![pos2(x - 4.0, y - 6.0), pos2(x + 4.0, y - 6.0), pos2(x, y)], fort.gamma_multiply(0.85), Stroke::NONE));
    }
    ui.painter().vline(xl, (fy0 - 14.0)..=yb, Stroke::new(2.0, fort));
    // règle
    let yr = yb + 10.0;
    let mut t = 0.0;
    while t <= duree {
        let xx = xt(t);
        let grand = (t as u32) % 120 == 0;
        ui.painter().vline(xx, yr..=yr + if grand { 7.0 } else { 4.0 }, Stroke::new(1.0, doux));
        if grand {
            texte(ui, pos2(xx + 3.0, yr + 9.0), Align2::LEFT_TOP, &format!("{}:00", (t / 60.0) as u32), mono(10.5), doux);
        }
        t += 30.0;
    }

    // bas : compteur, lecture, puis capture et extrait
    let cpt = a_compteur(ui, &p, x0, ec.top() + 748.0, "04:12", 84.0, "/ 12:48");
    let ym = cpt.center().y + 4.0;
    let mut bx = a_rangee(ui, &p, inv, cpt.right() + 120.0, ym, &[
        ("prec", Icon::StepBack, "Vidéo précédente (PgPréc)", 0),
        ("m10", Icon::Back10, "−10 s (J)", 0),
        ("lecture", Icon::Pause, "Pause (Espace)", 1),
        ("p10", Icon::Fwd10, "+10 s (L)", 0),
        ("suiv", Icon::Next, "Vidéo suivante (PgSuiv)", 0),
        ("", Icon::Dot, "", 9),
        ("st", Icon::Subs, "Sous-titres (V)", 2),
    ]);
    btn(ui, "vitesse", Rect::from_min_size(pos2(bx, ym - 16.0), vec2(56.0, 32.0)), Genre::Secondaire, EB::default(), inv, "1,25×", None, "Vitesse", &p);
    bx += 70.0;
    icone(ui, pos2(bx + 8.0, ym), 18.0, Icon::VolumeLevel(2), doux);
    let vol = Rect::from_min_size(pos2(bx + 26.0, ym - 1.0), vec2(80.0, 2.0));
    ui.painter().rect_filled(vol, cr(0.0), doux.gamma_multiply(0.5));
    ui.painter().rect_filled(Rect::from_min_size(vol.min, vec2(80.0 * 0.72, 2.0)), cr(0.0), fort);
    let rx = Rect::from_min_size(pos2(x1 - 116.0, ym - 18.0), vec2(116.0, 36.0));
    btn(ui, "extraire", rx, Genre::Principal, EB::default(), inv, "Extraire", Some(Icon::Scissors), "Enregistrer l'extrait à côté (Ctrl+S)", &p);
    let rf = Rect::from_min_size(pos2(rx.left() - 72.0, ym - 18.0), vec2(64.0, 36.0));
    btn(ui, "format", rf, Genre::Secondaire, EB::default(), inv, "MP4", None, "Format : MP4 (copie rapide ou à l'image près), GIF, MP3", &p);
    btn(ui, "capture", Rect::from_min_size(pos2(rf.left() - 44.0, ym - 18.0), vec2(36.0, 36.0)), Genre::Icone, EB::default(), inv, "", Some(Icon::Camera), "Capturer l'image (C)", &p);
}

fn a_image(ui: &mut Ui, e: &mut Etat) {
    let p = *e.hab.palette();
    let inv = e.hab.verre_invisible();
    let ec = ui.max_rect();
    let (x0, x1) = (ec.left() + 56.0, ec.right() - 56.0);
    let (fort, doux, acc) = (p.text, p.muted, p.accent);
    a_entete(ui, &p, x0, ec.top(), "Lacs 2026", "aube-cretes", 66.0, &["JPEG", "3840 × 2160", "8,3 Mpx", "3,4 Mo"]);
    texte(ui, pos2(x0, ec.top() + 196.0), Align2::LEFT_TOP, "14/09/2026  06:48", mono(13.0), doux);
    a_icones(ui, &p, inv, x1, ec.top() + 40.0);

    // la photo entière, nette, à droite ; zoom écrit dans le coin
    let big = tex(ui, "a-image", wall("ThemeC", "img28.jpg"), 1600);
    let ir = Rect::from_min_size(pos2(x1 - 704.0, ec.top() + 92.0), vec2(704.0, 396.0));
    egui::Image::new((big.id(), ir.size())).paint_at(ui, ir);
    texte(ui, pos2(ir.left() - 14.0, ir.bottom()), Align2::RIGHT_BOTTOM, "23 %", mono(13.0), doux);

    // bande du dossier : les 15 fichiers, vraies proportions
    let noms = ["img30", "img34", "img28", "img33", "img29", "img31", "img32", "img19", "img35", "img0", "img30", "img28", "img34", "img29", "img31"];
    let zones: [[f32; 4]; 15] = [
        [0.0, 0.0, 1.0, 1.0], [0.0, 0.0, 1.0, 1.0], [0.0, 0.0, 1.0, 1.0], [0.0, 0.0, 1.0, 1.0], [0.0, 0.0, 1.0, 1.0],
        [0.0, 0.0, 1.0, 1.0], [0.0, 0.0, 1.0, 1.0], [0.0, 0.0, 1.0, 1.0], [0.0, 0.0, 1.0, 1.0], [0.0, 0.0, 1.0, 1.0],
        [0.3, 0.25, 0.75, 0.75], [0.5, 0.55, 1.0, 1.0], [0.25, 0.2, 0.75, 0.8], [0.0, 0.3, 0.6, 0.8], [0.1, 0.4, 0.6, 0.9],
    ];
    let ratios = [1.5, 0.667, 1.78, 1.0, 1.333, 1.78, 0.75, 1.78, 0.667, 1.333, 1.0, 1.5, 0.75, 1.333, 1.5];
    let infos = ["dunes-aube.jpg", "pivoine.heic", "aube-cretes.jpg", "jade.jpg", "berge-nord.heic", "dunes-lac.jpg", "voile.jpg", "bleu-nuit.png", "ruban-gris.jpg", "bleu-jour.png", "soleil-bas.jpg", "rive-herbes.jpg", "rose.heic", "foret-reflet.jpg", "lac-plat.webp"];
    let (rs, _) = ligne_justifiee(x0, x1 - x0, ec.top() + 532.0, 8.0, &ratios);
    for (i, r) in rs.iter().enumerate() {
        detail(ui, e, mur(e, noms[i]), zones[i], *r, 2.0);
        let resp = ui.interact(*r, Id::unique(("ai", i)), Sense::click());
        if i == 2 {
            ui.painter().rect_stroke(r.expand(4.0), cr(5.0), Stroke::new(2.0, acc), StrokeKind::Inside);
        } else if resp.hovered() {
            ui.painter().rect_stroke(*r, cr(2.0), Stroke::new(1.5, fort), StrokeKind::Inside);
        }
        let _ = resp.on_hover_text(infos[i]);
    }

    // bas : compteur de position, outils, conversion
    let cpt = a_compteur(ui, &p, x0, ec.top() + 748.0, "3", 96.0, "/ 15");
    let ym = cpt.center().y + 6.0;
    a_rangee(ui, &p, inv, cpt.right() + 120.0, ym, &[
        ("prec", Icon::ArrowLeft, "Image précédente (←)", 0),
        ("suiv", Icon::ArrowRight, "Image suivante (→)", 0),
        ("", Icon::Dot, "", 9),
        ("rotg", Icon::RotL, "Tourner à gauche (Maj+R)", 0),
        ("rotd", Icon::RotR, "Tourner à droite (R)", 0),
        ("mir", Icon::FlipH, "Miroir", 0),
        ("rog", Icon::Crop, "Rogner", 0),
        ("taille", Icon::Resize, "Redimensionner", 0),
    ]);
    let rx = Rect::from_min_size(pos2(x1 - 128.0, ym - 18.0), vec2(128.0, 36.0));
    btn(ui, "convertir", rx, Genre::Principal, EB::default(), inv, "Convertir", Some(Icon::Convert), "Convertir (à côté de l'original)", &p);
    let rf = Rect::from_min_size(pos2(rx.left() - 80.0, ym - 18.0), vec2(72.0, 36.0));
    btn(ui, "format", rf, Genre::Secondaire, EB::default(), inv, "WEBP", None, "Format : PDF, PNG, JPG, WEBP, GIF, TIFF, ICO", &p);
}

/// Page de PDF dessinée (titres, lignes de texte, schéma). `grand` : la page lue, avec ses titres.
fn page_pdf(ui: &Ui, r: Rect, n: u32, grand: bool, recherche: Option<Color32>) {
    let papier = hex(0xFBFAF7);
    let encre = hex(0x2A2D33);
    let gris = hex(0xB9BCC3);
    ui.painter().rect_filled(r, cr(if grand { 2.0 } else { 1.0 }), papier);
    let s = r.width() / 500.0;
    let mx = 56.0 * s;
    let (x0, x1) = (r.left() + mx, r.right() - mx);
    let mut y = r.top() + 60.0 * s;
    let mut graine = n.wrapping_mul(97) | 1;
    if grand {
        texte(ui, pos2(x0, y), Align2::LEFT_TOP, "4. Raccordement du conduit", fb(19.0), encre);
        y += 40.0;
    } else {
        ui.painter().rect_filled(Rect::from_min_size(pos2(x0, y), vec2((x1 - x0) * 0.6, 12.0 * s)), cr(0.0), encre);
        y += 34.0 * s;
    }
    let lh = 15.0 * s;
    for bloc in 0..4 {
        let lignes = 3 + (xorshift(&mut graine) * 4.0) as usize;
        for k in 0..lignes {
            let fin = if k == lignes - 1 { 0.35 + 0.5 * xorshift(&mut graine) } else { 0.96 + 0.04 * xorshift(&mut graine) };
            let lr = Rect::from_min_size(pos2(x0, y), vec2((x1 - x0) * fin, 5.0 * s.max(0.4)));
            ui.painter().rect_filled(lr, cr(0.0), gris);
            if let (Some(c), true, 1, 1) = (recherche, grand, bloc, k) {
                ui.painter().rect_filled(Rect::from_min_size(pos2(x0 + 120.0, y - 4.0), vec2(58.0, 13.0)), cr(1.0), c);
            }
            y += lh;
        }
        y += 14.0 * s;
        if bloc == 1 && (grand || n % 3 == 1) {
            // schéma : poêle, conduit, sortie de toit
            let sch = Rect::from_min_size(pos2(x0, y), vec2((x1 - x0) * 0.7, 150.0 * s));
            let st = Stroke::new((1.5 * s).max(0.6), encre);
            let poele = Rect::from_min_size(pos2(sch.left() + 20.0 * s, sch.bottom() - 70.0 * s), vec2(60.0 * s, 70.0 * s));
            ui.painter().rect_stroke(poele, cr(0.0), st, StrokeKind::Inside);
            let cx = poele.center().x;
            ui.painter().line(vec![pos2(cx, poele.top()), pos2(cx, sch.top() + 40.0 * s), pos2(sch.right() - 30.0 * s, sch.top() + 40.0 * s), pos2(sch.right() - 30.0 * s, sch.top())], st);
            ui.painter().hline(sch.left()..=sch.right(), sch.bottom(), st);
            if grand {
                texte(ui, pos2(sch.right() - 22.0 * s, sch.top() + 10.0 * s), Align2::LEFT_TOP, "≥ 1,5 m", mono(11.0), encre);
                texte(ui, pos2(poele.right() + 8.0, poele.center().y), Align2::LEFT_CENTER, "Ø 80 mm", mono(11.0), encre);
            }
            y = sch.bottom() + 24.0 * s;
        }
    }
    if grand {
        texte(ui, pos2(r.center().x, r.bottom() - 28.0), Align2::CENTER_CENTER, &n.to_string(), f(11.0), gris);
    }
}

fn a_document(ui: &mut Ui, e: &mut Etat) {
    let p = *e.hab.palette();
    let inv = e.hab.verre_invisible();
    let ec = ui.max_rect();
    let (x0, x1) = (ec.left() + 56.0, ec.right() - 56.0);
    let (doux, acc) = (p.muted, p.accent);
    a_entete(ui, &p, x0, ec.top(), "Poêle", "notice", 66.0, &["PDF", "12 pages", "A4", "1,8 Mo"]);
    a_icones(ui, &p, inv, x1, ec.top() + 40.0);
    let docs = [("garantie.pdf", "3 p."), ("notice.pdf", "12 p."), ("plan-salon.pdf", "1 p."), ("facture-pose.pdf", "2 p."), ("entretien.pdf", "5 p.")];
    a_liste(ui, &p, x1 - 190.0, x1, ec.top() + 104.0, "2 / 5", &docs, 1);

    // la page lue, pleine hauteur, décentrée vers la droite
    let ph = ec.height() - 48.0;
    let pg = Rect::from_min_size(pos2(ec.left() + 470.0, ec.top() + 24.0), vec2(ph / 1.414, ph));
    let surligne = acc.gamma_multiply(0.45);
    page_pdf(ui, pg, 4, true, Some(surligne));

    // recherche en cours (Ctrl+F)
    let ys = ec.top() + 196.0;
    icone(ui, pos2(x0 + 7.0, ys + 8.0), 15.0, Icon::Search, doux);
    texte(ui, pos2(x0 + 24.0, ys), Align2::LEFT_TOP, "conduit", fb(14.0), p.text);
    texte(ui, pos2(x0 + 300.0, ys + 1.0), Align2::RIGHT_TOP, "3 / 7", mono(13.0), acc);

    // bande des pages : 12 pages, 6 × 2 ; les pages où le mot apparaît sont marquées
    let (pw, phm, g) = (40.0, 56.0, 12.0);
    let trouvees = [2u32, 4, 7];
    for i in 0..12u32 {
        let (cx, cy) = (i % 6, i / 6);
        let r = Rect::from_min_size(pos2(x0 + cx as f32 * (pw + g), ys + 44.0 + cy as f32 * (phm + 26.0)), vec2(pw, phm));
        page_pdf(ui, r, i + 1, false, None);
        if i + 1 == 4 {
            ui.painter().rect_stroke(r.expand(4.0), cr(4.0), Stroke::new(2.0, acc), StrokeKind::Inside);
        }
        if trouvees.contains(&(i + 1)) {
            ui.painter().rect_filled(Rect::from_min_size(pos2(r.left(), r.bottom() + 6.0), vec2(pw, 2.5)), cr(0.0), acc);
        }
        let _ = ui.interact(r, Id::unique(("pg", i)), Sense::click()).on_hover_text(format!("Page {}", i + 1));
    }

    // bas à gauche : compteur de pages d'affiche, navigation ; bas à droite : conversion
    let cpt = a_compteur(ui, &p, x0, ec.top() + 748.0, "4", 120.0, "/ 12");
    let ym = cpt.top() - 26.0;
    let x = a_rangee(ui, &p, inv, x0, ym, &[
        ("prec", Icon::ArrowLeft, "Page précédente (←)", 0),
        ("suiv", Icon::ArrowRight, "Page suivante (→)", 0),
        ("", Icon::Dot, "", 9),
        ("cherche", Icon::Search, "Rechercher (Ctrl+F)", 2),
        ("copie", Icon::Copy, "Copier le texte de la page", 0),
    ]);
    btn(ui, "zoom", Rect::from_min_size(pos2(x + 8.0, ym - 16.0), vec2(64.0, 32.0)), Genre::Secondaire, EB::default(), inv, "100 %", None, "Zoom (+ / −)", &p);
    let ymb = ec.bottom() - 56.0;
    let rx = Rect::from_min_size(pos2(x1 - 128.0, ymb - 18.0), vec2(128.0, 36.0));
    btn(ui, "convertir", rx, Genre::Principal, EB::default(), inv, "Convertir", Some(Icon::Convert), "Convertir (à côté de l'original)", &p);
    let rf = Rect::from_min_size(pos2(rx.left() - 72.0, ymb - 18.0), vec2(64.0, 36.0));
    btn(ui, "format", rf, Genre::Secondaire, EB::default(), inv, "TXT", None, "Format : PNG, JPG, WEBP (une image par page), TXT, HTML", &p);
}
