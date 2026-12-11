//! Maquettes de la 2e vague : lecteur (sombre et clair). Voir examples/commun/maquettes.rs.
//! `cargo run --release --example maquettes_lecteur --features "habillage testmode" -- tout C:\\Dev\\maquettes`
#![allow(dead_code, unused_imports)]
include!("commun/maquettes.rs");

fn catalogue() -> Vec<Maquette> {
    vec![
        Maquette {
            nom: "lecteur2-a-projection",
            appli: identite::LECTEUR,
            sombre: true,
            // le fond EST l'image de la vidéo, nette, plein cadre
            fond: image(wall("ThemeC", "img29.jpg"), 0.0, 0.0, 0.62, [0.5, 0.45]),
            accent: ModeAccent::Perso(0x4A8FE7),
            survol: None,
            dessin: projection,
        },
        Maquette {
            nom: "lecteur2-b-etabli",
            appli: identite::LECTEUR,
            sombre: true,
            fond: Fond::default(),
            accent: ModeAccent::Perso(0x4A8FE7),
            survol: Some(pos2(120.0, 290.0)),
            dessin: etabli,
        },
    ]
}

fn main() {
    lancer(catalogue)
}

// ---------------------------------------------------------------------------------------------
// Petits outils propres à ces maquettes : aplats nets, filets fins, boutons rectangulaires
// ---------------------------------------------------------------------------------------------

const GOLD: Color32 = hex(0xF2B84B);

fn or_texte(p: &Palette) -> Color32 {
    if p.dark { GOLD } else { hex(0x8A5A00) }
}

fn aplat(ui: &Ui, r: Rect, c: Color32) {
    ui.painter().rect_filled(r, cr(0.0), c);
}

fn hfil(ui: &Ui, x0: f32, x1: f32, y: f32, c: Color32) {
    ui.painter().hline(x0..=x1, y, Stroke::new(1.0, c));
}

fn vfil(ui: &Ui, x: f32, y0: f32, y1: f32, c: Color32) {
    ui.painter().vline(x, y0..=y1, Stroke::new(1.0, c));
}

/// Bouton icône carré, sans fond au repos.
fn bouton_icone(ui: &Ui, id: &str, c: Pos2, ic: Icon, p: &Palette, actif: bool, taille: f32) {
    let r = Rect::from_center_size(c, vec2(30.0, 28.0));
    zone(ui, Id::unique(id), r, actif, p, 4.0);
    icone(ui, c, taille, ic, p.text);
}

/// Bouton texte rectangulaire : `plein` = couleur de fond, sinon contour fin. Rend sa largeur.
fn bouton(ui: &Ui, id: &str, droite: Pos2, ic: Option<Icon>, t: &str, touche: &str, p: &Palette, plein: Option<(Color32, Color32)>) -> f32 {
    let (fg, bg) = plein.unwrap_or((p.text, Color32::TRANSPARENT));
    let g = galley(ui, t, fb(12.5), fg);
    let gk = galley(ui, touche, f(11.0), if plein.is_some() { fg.gamma_multiply(0.7) } else { p.muted });
    let w = g.size().x + if ic.is_some() { 26.0 } else { 0.0 } + if touche.is_empty() { 0.0 } else { gk.size().x + 8.0 } + 22.0;
    let r = Rect::from_min_size(pos2(droite.x - w, droite.y - 15.0), vec2(w, 30.0));
    if plein.is_some() {
        ui.painter().rect_filled(r, cr(4.0), bg);
    } else {
        zone(ui, Id::unique(id), r, false, p, 4.0);
        ui.painter().rect_stroke(r, cr(4.0), Stroke::new(1.0, p.border), StrokeKind::Inside);
    }
    let mut x = r.left() + 11.0;
    if let Some(ic) = ic {
        icone(ui, pos2(x + 8.0, r.center().y), 15.0, ic, fg);
        x += 26.0;
    }
    let gw = g.size().x;
    ui.painter().galley(pos2(x, r.center().y - g.size().y / 2.0), g, fg);
    if !touche.is_empty() {
        let gy = gk.size().y;
        ui.painter().galley(pos2(x + gw + 8.0, r.center().y - gy / 2.0), gk, fg);
    }
    w
}

/// Bruit déterministe 0..1.
fn bruit(i: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x % 10_000) as f32 / 10_000.0
}

/// Indice d'un fond de Windows dans `e.murs` (par nom de fichier).
fn mur(e: &Etat, nom: &str) -> usize {
    e.murs.iter().position(|(n, _)| n.starts_with(nom)).unwrap_or(0)
}

/// Vignette rognée dans un fond de Windows : `u` déplace la fenêtre (image d'une vidéo).
fn vignette(ui: &Ui, e: &Etat, i: usize, r: Rect, u: f32, zoom: f32) {
    if let Some((_, t)) = e.murs.get(i) {
        let s = t.size_vec2();
        let ta = s.x / s.y;
        let ra = r.width() / r.height();
        let w = zoom;
        let h = (w * ta / ra).min(1.0);
        let u0 = u.clamp(0.0, 1.0 - w);
        let v0 = (0.55 - h / 2.0).clamp(0.0, 1.0 - h);
        let uv = Rect::from_min_max(pos2(u0, v0), pos2(u0 + w, v0 + h));
        egui::Image::new((t.id(), r.size())).uv(uv).paint_at(ui, r);
    }
}

fn mm_ss(t: f32) -> String {
    let t = t as u32;
    format!("{}:{:02}", t / 60, t % 60)
}

// ---------------------------------------------------------------------------------------------
// LECTEUR2 A — « Projection » : plein écran, la vidéo est tout l'écran. Les commandes
// apparaissent au mouvement de la souris (ici visibles) et ressemblent à celles d'un logiciel de
// montage : timecode précis, règle graduée, piste d'images + piste de son, points forts (L2),
// répliques trouvées (L1), coupe I/O. À droite, le dossier (PgPréc / PgSuiv) avec la reprise
// de chaque vidéo. Une seule surface de verre (la barre du bas), le reste en aplats nets.
// ---------------------------------------------------------------------------------------------

fn projection(ui: &mut Ui, e: &mut Etat) {
    let p = *e.hab.palette();
    let b = e.hab.palette_base();
    let s = ui.max_rect();
    let or = or_texte(&p);
    let duree = 768.0_f32; // 12:48
    let lecture = 252.6_f32;
    let (t_in, t_out) = (130.04_f32, 335.2_f32);

    // ---- barre du haut (aplat) : fichier et informations techniques
    let top = Rect::from_min_max(s.min, pos2(s.right(), s.top() + 40.0));
    aplat(ui, top, b.chrome.gamma_multiply(0.9));
    icone(ui, pos2(top.left() + 26.0, top.center().y), 17.0, Icon::Video, p.muted);
    let r = texte(ui, pos2(top.left() + 44.0, top.center().y), Align2::LEFT_CENTER, "randonnee-lac-03.mp4", fb(14.0), b.text);
    texte(
        ui,
        pos2(r.right() + 16.0, top.center().y + 1.0),
        Align2::LEFT_CENTER,
        "3840 × 2160   H.264 High 5.1   29,97 i/s   48,2 Mb/s   AAC 48 kHz stéréo   1,42 Go",
        mono(11.5),
        b.muted,
    );
    let mut x = top.right() - 16.0;
    let g = galley(ui, "quitter le plein écran", f(11.5), b.muted);
    x -= g.size().x;
    ui.painter().galley(pos2(x, top.center().y - g.size().y / 2.0), g, b.muted);
    let k = galley(ui, "Échap", f(11.0), b.text);
    let kr = Rect::from_min_size(pos2(x - 8.0 - k.size().x - 10.0, top.center().y - 10.0), vec2(k.size().x + 10.0, 20.0));
    ui.painter().rect_stroke(kr, cr(3.0), Stroke::new(1.0, b.border), StrokeKind::Inside);
    ui.painter().galley(pos2(kr.left() + 5.0, kr.center().y - k.size().y / 2.0), k, b.text);

    // ---- zone de la barre de lecture (verre : la seule surface en verre)
    let bar = Rect::from_min_max(pos2(s.left(), s.bottom() - 174.0), s.max);
    verre(ui, e, bar, 0.0);
    hfil(ui, bar.left(), bar.right(), bar.top(), b.border.gamma_multiply(0.8));

    // ---- tiroir du dossier (aplat), à droite, au-dessus de la barre
    let dr = Rect::from_min_max(pos2(s.right() - 300.0, top.bottom()), pos2(s.right(), bar.top()));
    aplat(ui, dr, b.surface.gamma_multiply(0.95));
    vfil(ui, dr.left(), dr.top(), dr.bottom(), b.border);
    texte(ui, pos2(dr.left() + 16.0, dr.top() + 22.0), Align2::LEFT_CENTER, "Randonnée · lac", fb(13.5), b.text);
    texte(ui, pos2(dr.right() - 16.0, dr.top() + 22.0), Align2::RIGHT_CENTER, "3 / 8", mono(11.5), b.muted);
    texte(ui, pos2(dr.left() + 16.0, dr.top() + 42.0), Align2::LEFT_CENTER, "Même dossier · PgPréc / PgSuiv", f(11.5), b.muted);
    hfil(ui, dr.left(), dr.right(), dr.top() + 58.0, b.border);
    let lacs = [mur(e, "img29"), mur(e, "img28"), mur(e, "img30"), mur(e, "img31")];
    let items: [(&str, &str, f32, usize, f32); 8] = [
        ("randonnee-lac-01.mp4", "09:31   3840×2160   1,08 Go", 1.0, lacs[1], 0.05),
        ("randonnee-lac-02.mp4", "14:05   3840×2160   1,61 Go", 1.0, lacs[2], 0.30),
        ("randonnee-lac-03.mp4", "04:12 / 12:48", 0.33, lacs[0], 0.20),
        ("randonnee-lac-04.mp4", "11:20   3840×2160   1,29 Go", 0.0, lacs[3], 0.40),
        ("bivouac-nuit.mov", "03:42   1920×1080   412 Mo", 0.0, lacs[2], 0.70),
        ("drone-cretes.mkv", "06:15   2720×1530   880 Mo", 0.55, lacs[1], 0.62),
        ("descente-gopro.mp4", "22:07   2704×1520   3,9 Go", 0.0, lacs[3], 0.05),
        ("brume-matin.mp4", "00:48   3840×2160   92 Mo", 0.0, lacs[0], 0.50),
    ];
    let mut y = dr.top() + 62.0;
    for (i, (n, info, prog, img, u)) in items.iter().enumerate() {
        let row = Rect::from_min_size(pos2(dr.left() + 1.0, y), vec2(dr.width() - 1.0, 58.0));
        let cur = i == 2;
        if cur {
            aplat(ui, row, b.sel_bg.gamma_multiply(0.9));
            aplat(ui, Rect::from_min_size(row.min, vec2(3.0, row.height())), p.accent);
        } else {
            zone(ui, Id::unique("pa-dos").with(i), row, false, &p, 0.0);
        }
        let th = Rect::from_min_size(pos2(row.left() + 15.0, row.top() + 7.0), vec2(78.0, 44.0));
        vignette(ui, e, *img, th, *u, 0.5);
        if *prog > 0.0 {
            let pb = Rect::from_min_size(pos2(th.left(), th.bottom() - 3.0), vec2(th.width(), 3.0));
            aplat(ui, pb, Color32::BLACK.gamma_multiply(0.55));
            aplat(ui, Rect::from_min_size(pb.min, vec2(pb.width() * prog, 3.0)), if *prog >= 1.0 { Color32::WHITE.gamma_multiply(0.75) } else { p.accent });
        }
        let g = socle::ui::trunc(ui, n, if cur { fb(12.5) } else { f(12.5) }, b.text, row.right() - th.right() - 24.0);
        ui.painter().galley(pos2(th.right() + 12.0, row.top() + 10.0), g, b.text);
        let c = if cur { p.accent } else { b.muted };
        texte(ui, pos2(th.right() + 12.0, row.top() + 40.0), Align2::LEFT_CENTER, info, mono(10.5), c);
        y += 58.0;
    }
    hfil(ui, dr.left(), dr.right(), dr.bottom() - 34.0, b.border);
    icone(ui, pos2(dr.left() + 24.0, dr.bottom() - 17.0), 14.0, Icon::Subs, b.muted);
    let g = socle::ui::trunc(ui, "randonnee-lac-03.fr.srt  ·  décalage +0,0 s", f(11.0), b.muted, dr.width() - 52.0);
    ui.painter().galley(pos2(dr.left() + 38.0, dr.bottom() - 17.0 - g.size().y / 2.0), g, b.muted);

    // ---- sous-titre en cours (style classique : texte blanc sur bande noire)
    let cx = (s.left() + dr.left()) / 2.0;
    let g = galley(ui, "On arrive au lac, regarde la brume sur l'eau.", f(21.0), Color32::WHITE);
    let sr = Rect::from_center_size(pos2(cx, bar.top() - 38.0), g.size() + vec2(20.0, 8.0));
    ui.painter().rect_filled(sr, cr(2.0), Color32::BLACK.gamma_multiply(0.72));
    ui.painter().galley(sr.min + vec2(10.0, 4.0), g, Color32::WHITE);

    // ---- ligne 1 : timecode, recherche L1, coupe I/O
    let y1 = bar.top() + 20.0;
    let l = bar.left() + 16.0;
    let r1 = texte(ui, pos2(l, y1), Align2::LEFT_CENTER, "00:04:12", mono(20.0), p.text);
    let r2 = texte(ui, pos2(r1.right(), y1 + 2.0), Align2::LEFT_CENTER, ".18", mono(14.0), p.muted);
    texte(ui, pos2(r2.right() + 10.0, y1 + 2.0), Align2::LEFT_CENTER, "/ 00:12:48", mono(13.0), p.muted);
    // L1
    let lx = 300.0;
    vfil(ui, lx - 16.0, y1 - 10.0, y1 + 10.0, p.border);
    icone(ui, pos2(lx + 6.0, y1), 14.0, Icon::Search, p.accent);
    let r = texte(ui, pos2(lx + 20.0, y1), Align2::LEFT_CENTER, "« le lac »", fb(12.5), p.text);
    let r = texte(ui, pos2(r.right() + 8.0, y1), Align2::LEFT_CENTER, "réplique 3 / 4", f(12.0), p.text);
    texte(ui, pos2(r.right() + 12.0, y1), Align2::LEFT_CENTER, "Entrée suivante · Maj+Entrée précédente", f(11.5), p.muted);
    // I/O
    let mut x = bar.right() - 16.0;
    for (lab, val, c) in [("durée", "00:03:25.16", p.text), ("fin (O)", "00:05:35.20", p.text), ("début (I)", "00:02:10.04", p.text)] {
        let g = galley(ui, val, mono(12.5), c);
        x -= g.size().x;
        ui.painter().galley(pos2(x, y1 - g.size().y / 2.0), g, c);
        let gl = galley(ui, lab, f(11.5), or);
        x -= gl.size().x + 6.0;
        let lc = if lab == "durée" { p.muted } else { or };
        ui.painter().galley(pos2(x, y1 - gl.size().y / 2.0), gl, lc);
        x -= 20.0;
    }

    // ---- pistes : règle, images, son
    let gut = 62.0;
    let tx0 = bar.left() + gut;
    let tx1 = bar.right() - 16.0;
    let tw = tx1 - tx0;
    let xt = |t: f32| tx0 + tw * t / duree;
    let ry = bar.top() + 38.0; // règle
    let iy = ry + 16.0; // images
    let ih = 44.0;
    let wy = iy + ih + 3.0; // son
    let wh = 22.0;
    texte(ui, pos2(bar.left() + 16.0, iy + ih / 2.0), Align2::LEFT_CENTER, "Image", f(11.0), p.muted);
    texte(ui, pos2(bar.left() + 16.0, wy + wh / 2.0), Align2::LEFT_CENTER, "Son", f(11.0), p.muted);
    // graduations : 15 s, libellé chaque minute
    let mut t = 0.0;
    while t <= duree + 0.1 {
        let x = xt(t);
        let minute = (t as u32) % 60 == 0;
        ui.painter().vline(x, (ry + if minute { 2.0 } else { 9.0 })..=ry + 15.0, Stroke::new(1.0, if minute { p.muted } else { p.border }));
        if minute && t < duree - 20.0 {
            texte(ui, pos2(x + 3.0, ry + 5.0), Align2::LEFT_CENTER, &mm_ss(t), mono(9.5), p.muted);
        }
        t += 15.0;
    }
    // piste d'images : 16 images de la vidéo
    let n = 16;
    let fw = tw / n as f32;
    let seq = [0, 0, 0, 1, 1, 0, 0, 2, 2, 0, 3, 3, 1, 2, 2, 0];
    for k in 0..n {
        let r = Rect::from_min_size(pos2(tx0 + k as f32 * fw, iy), vec2(fw - 1.0, ih));
        vignette(ui, e, lacs[seq[k]], r, bruit(k as u32) * 0.5, 0.45);
    }
    // piste de son : forme d'onde, plus haute aux points forts
    let l2 = [48.0, 131.0, 207.0, 262.0, 318.0, 455.0, 590.0, 702.0];
    let l1 = [97.0, 214.0, 252.0, 611.0];
    aplat(ui, Rect::from_min_size(pos2(tx0, wy), vec2(tw, wh)), Color32::BLACK.gamma_multiply(if p.dark { 0.25 } else { 0.06 }));
    let mut x = tx0 + 1.0;
    let mut i = 0;
    while x < tx1 {
        let tt = (x - tx0) / tw * duree;
        let mut a = 0.18 + 0.28 * bruit(i) + 0.12 * (tt * 0.05).sin().abs();
        for c in l2 {
            let d = (tt - c) / 3.0;
            a += 0.55 * (-d * d).exp();
        }
        let a = a.min(1.0) * (wh / 2.0 - 1.0);
        let dans = tt >= t_in && tt <= t_out;
        let c = if dans { p.text.gamma_multiply(0.85) } else { p.muted.gamma_multiply(0.6) };
        ui.painter().vline(x, (wy + wh / 2.0 - a)..=(wy + wh / 2.0 + a), Stroke::new(1.0, c));
        x += 2.0;
        i += 1;
    }
    // hors sélection : assombri
    let (xi, xo) = (xt(t_in), xt(t_out));
    for rr in [Rect::from_min_max(pos2(tx0, iy), pos2(xi, iy + ih)), Rect::from_min_max(pos2(xo, iy), pos2(tx1, iy + ih))] {
        aplat(ui, rr, Color32::BLACK.gamma_multiply(0.5));
    }
    // sélection I/O : cadre or et poignées en crochets
    let sel = Rect::from_min_max(pos2(xi, iy - 1.0), pos2(xo, wy + wh + 1.0));
    ui.painter().rect_stroke(sel, cr(0.0), Stroke::new(2.0, GOLD), StrokeKind::Inside);
    for (xk, sens) in [(xi, -1.0), (xo, 1.0)] {
        let h = Rect::from_min_max(pos2(xk.min(xk + 7.0 * sens), sel.top()), pos2(xk.max(xk + 7.0 * sens), sel.bottom()));
        ui.painter().rect_filled(h, cr(1.0), GOLD);
        for dy in [-4.0, 0.0, 4.0] {
            let c = h.center() + vec2(0.0, dy);
            ui.painter().hline(c.x - 1.5..=c.x + 1.5, c.y, Stroke::new(1.0, hex(0x5A3D06)));
        }
    }
    // repères sur la règle : L2 (orange, triangles) et L1 (bleu, barres)
    for c in l2 {
        let x = xt(c);
        ui.painter().add(Shape::convex_polygon(vec![pos2(x - 4.5, ry + 1.0), pos2(x + 4.5, ry + 1.0), pos2(x, ry + 8.0)], p.live, Stroke::NONE));
    }
    for c in l1 {
        let x = xt(c);
        aplat(ui, Rect::from_min_max(pos2(x - 1.5, ry + 8.0), pos2(x + 1.5, ry + 16.0)), p.accent);
    }
    // tête de lecture
    let xp = xt(lecture);
    ui.painter().vline(xp, (ry + 2.0)..=(wy + wh + 2.0), Stroke::new(1.5, p.text));
    ui.painter().add(Shape::convex_polygon(vec![pos2(xp - 6.0, ry - 4.0), pos2(xp + 6.0, ry - 4.0), pos2(xp + 6.0, ry + 2.0), pos2(xp, ry + 8.0), pos2(xp - 6.0, ry + 2.0)], p.text, Stroke::NONE));

    // ---- ligne de transport
    let ty = bar.bottom() - 28.0;
    let vit = Rect::from_min_size(pos2(l, ty - 14.0), vec2(54.0, 28.0));
    ui.painter().rect_stroke(vit, cr(4.0), Stroke::new(1.0, p.border), StrokeKind::Inside);
    texte(ui, vit.center(), Align2::CENTER_CENTER, "1,25×", fb(12.5), p.text);
    bouton_icone(ui, "pa-boucle", pos2(vit.right() + 22.0, ty), Icon::Loop, &p, false, 16.0);
    icone(ui, pos2(vit.right() + 58.0, ty), 17.0, Icon::VolumeLevel(2), p.text);
    let vl = Rect::from_min_size(pos2(vit.right() + 76.0, ty - 1.0), vec2(96.0, 2.0));
    aplat(ui, vl, p.border);
    aplat(ui, Rect::from_min_size(vl.min, vec2(vl.width() * 0.72, 2.0)), p.text);
    ui.painter().rect_filled(Rect::from_center_size(pos2(vl.left() + vl.width() * 0.72, ty), vec2(4.0, 14.0)), cr(1.0), p.text);
    texte(ui, pos2(vl.right() + 10.0, ty), Align2::LEFT_CENTER, "72 %", mono(11.5), p.muted);

    let cx = bar.center().x - 60.0;
    for (dx, ic, id) in [(-150.0, Icon::StepBack, "pa-t1"), (-112.0, Icon::ChevronLeft, "pa-t2"), (-74.0, Icon::Back10, "pa-t3"), (74.0, Icon::Fwd10, "pa-t4"), (112.0, Icon::ChevronRight, "pa-t5"), (150.0, Icon::Next, "pa-t6")] {
        bouton_icone(ui, id, pos2(cx + dx, ty), ic, &p, false, 17.0);
    }
    let pl = Rect::from_center_size(pos2(cx, ty), vec2(52.0, 34.0));
    ui.painter().rect_filled(pl, cr(5.0), p.text);
    icone(ui, pl.center(), 18.0, Icon::Pause, if p.dark { hex(0x0B1525) } else { Color32::WHITE });

    let mut x = bar.right() - 16.0;
    bouton_icone(ui, "pa-pe", pos2(x - 15.0, ty), Icon::Unfullscreen, &p, false, 17.0);
    x -= 34.0;
    bouton_icone(ui, "pa-st", pos2(x - 15.0, ty), Icon::Subs, &p, true, 17.0);
    x -= 44.0;
    vfil(ui, x + 6.0, ty - 12.0, ty + 12.0, p.border);
    x -= 8.0;
    x -= bouton(ui, "pa-conv", pos2(x, ty), Some(Icon::Convert), "Convertir…", "", &p, None) + 8.0;
    x -= bouton(ui, "pa-cut", pos2(x, ty), Some(Icon::Scissors), "Couper", "I / O", &p, Some((hex(0x2A1C04), GOLD))) + 8.0;
    bouton(ui, "pa-cap", pos2(x, ty), Some(Icon::Camera), "Capture", "C", &p, None);
}

// ---------------------------------------------------------------------------------------------
// LECTEUR2 B — « Établi » : fenêtre de travail dense, panneaux fixes comme un éditeur. Le dossier
// en liste détaillée à gauche (PgPréc / PgSuiv), l'image au centre (rognage 3:2 en cours), outils
// en barre fixe, et à droite un inspecteur : vrai histogramme, informations techniques, et la
// conversion en tableau (format, réglage, taille estimée) au lieu de tuiles.
// ---------------------------------------------------------------------------------------------

struct Photo {
    tex: TextureHandle,
    histo: std::sync::Arc<Vec<[f32; 4]>>,
}

fn photo(ctx: &Context) -> Option<(TextureHandle, std::sync::Arc<Vec<[f32; 4]>>)> {
    let id = Id::unique("etabli-photo");
    if let Some(v) = ctx.data(|d| d.get_temp::<(TextureHandle, std::sync::Arc<Vec<[f32; 4]>>)>(id)) {
        return Some(v);
    }
    let img = socle::images::thumbnail(&wall("ThemeC", "img31.jpg"), 1600, &socle::Cancel::new()).ok()?;
    let ci = socle::images::to_color_image(&img);
    let mut h = vec![[0.0f32; 4]; 64];
    for px in &ci.pixels {
        let [r, g, b, _] = px.to_array();
        h[r as usize / 4][0] += 1.0;
        h[g as usize / 4][1] += 1.0;
        h[b as usize / 4][2] += 1.0;
        let l = (0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32) as usize;
        h[l.min(255) / 4][3] += 1.0;
    }
    let max = h.iter().flat_map(|c| c.iter().copied()).fold(1.0f32, f32::max);
    for c in &mut h {
        for v in c.iter_mut() {
            *v = (*v / max).sqrt();
        }
    }
    let tex = ctx.load_texture("etabli-photo", ci, egui::TextureOptions::LINEAR);
    let v = (tex, std::sync::Arc::new(h));
    ctx.data_mut(|d| d.insert_temp(id, v.clone()));
    Some(v)
}

fn couleur_type(c: u32, p: &Palette) -> Color32 {
    if p.dark { theme::blend(hex(c), Color32::WHITE, 0.35) } else { hex(c) }
}

fn entete(ui: &Ui, x: f32, x1: f32, y: f32, t: &str, droite: &str, p: &Palette) {
    texte(ui, pos2(x, y), Align2::LEFT_CENTER, t, fb(10.5), p.muted);
    if !droite.is_empty() {
        texte(ui, pos2(x1, y), Align2::RIGHT_CENTER, droite, f(11.0), p.muted);
    }
}

fn etabli(ui: &mut Ui, e: &mut Etat) {
    let p = *e.hab.palette();
    let s = ui.max_rect();
    let ph = photo(ui.ctx());

    // ---- onglets (42 px)
    let tabs = Rect::from_min_max(s.min, pos2(s.right(), s.top() + 42.0));
    aplat(ui, tabs, p.chrome);
    hfil(ui, s.left(), s.right(), tabs.bottom() - 0.5, p.border);
    let onglets = [
        ("dunes-lac.jpg", Icon::Image, 0x2F7D5Bu32),
        ("devis-toiture.pdf", Icon::Pdf, 0xB5462F),
        ("compte-rendu-ag.docx", Icon::TextFile, 0x2E5E9E),
        ("randonnee-lac-03.mp4", Icon::Video, 0xB5462F),
        ("export.toml", Icon::Code, 0xD9822B),
    ];
    let mut x = s.left() + 8.0;
    for (i, (n, ic, c)) in onglets.iter().enumerate() {
        let actif = i == 0;
        let g = galley(ui, n, if actif { fb(12.5) } else { f(12.5) }, p.text);
        let r = Rect::from_min_size(pos2(x, tabs.top() + 6.0), vec2(g.size().x + 64.0, 36.0));
        if actif {
            aplat(ui, r, p.surface);
            aplat(ui, Rect::from_min_size(r.min, vec2(r.width(), 2.0)), p.accent);
            vfil(ui, r.left(), r.top(), r.bottom(), p.border);
            vfil(ui, r.right(), r.top(), r.bottom(), p.border);
        } else {
            zone(ui, Id::unique("eb-tab").with(i), r, false, &p, 0.0);
            if i > 1 {
                vfil(ui, r.left(), r.top() + 10.0, r.bottom() - 10.0, p.border);
            }
        }
        icone(ui, pos2(r.left() + 20.0, r.center().y), 15.0, *ic, couleur_type(*c, &p));
        ui.painter().galley(pos2(r.left() + 34.0, r.center().y - g.size().y / 2.0), g, if actif { p.text } else { p.muted });
        icone(ui, pos2(r.right() - 15.0, r.center().y), 10.0, Icon::Close, p.muted);
        x = r.right();
    }
    bouton_icone(ui, "eb-plus", pos2(x + 22.0, tabs.top() + 24.0), Icon::Plus, &p, false, 15.0);
    bouton_icone(ui, "eb-more", pos2(s.right() - 24.0, tabs.top() + 21.0), Icon::More, &p, false, 16.0);
    let r = Rect::from_min_size(pos2(s.right() - 200.0, tabs.top() + 7.0), vec2(152.0, 28.0));
    ui.painter().rect(r, cr(4.0), p.surface, Stroke::new(1.0, p.border), StrokeKind::Inside);
    icone(ui, pos2(r.left() + 16.0, r.center().y), 14.0, Icon::Search, p.muted);
    texte(ui, pos2(r.left() + 30.0, r.center().y), Align2::LEFT_CENTER, "Commandes", f(12.0), p.muted);
    texte(ui, pos2(r.right() - 8.0, r.center().y), Align2::RIGHT_CENTER, "Ctrl+K", f(11.0), p.muted);

    // ---- barre d'outils (38 px)
    let tb = Rect::from_min_max(pos2(s.left(), tabs.bottom()), pos2(s.right(), tabs.bottom() + 38.0));
    aplat(ui, tb, p.surface);
    hfil(ui, s.left(), s.right(), tb.bottom() - 0.5, p.border);
    let ty = tb.center().y;
    let mut x = s.left() + 22.0;
    let outils: [(&str, Option<Icon>, bool); 10] = [
        ("eb-o1", Some(Icon::RotL), false),
        ("eb-o2", Some(Icon::RotR), false),
        ("eb-o3", Some(Icon::FlipH), false),
        ("eb-o4", Some(Icon::FlipV), false),
        ("|", None, false),
        ("eb-o5", Some(Icon::Crop), true),
        ("eb-o6", Some(Icon::Resize), false),
        ("|", None, false),
        ("eb-o7", Some(Icon::Undo), false),
        ("eb-o8", Some(Icon::Copy), false),
    ];
    for (id, ic, on) in outils {
        match ic {
            Some(ic) => {
                bouton_icone(ui, id, pos2(x, ty), ic, &p, on, 17.0);
                x += 34.0;
            }
            None => {
                vfil(ui, x - 9.0, ty - 11.0, ty + 11.0, p.border);
                x += 8.0;
            }
        }
    }
    texte(ui, pos2(x + 4.0, ty), Align2::LEFT_CENTER, "Proportions", f(12.0), p.muted);
    let mut sx = x + 84.0;
    let seg = ["Libre", "1:1", "4:3", "3:2", "16:9", "Original"];
    let sr = Rect::from_min_size(pos2(sx, ty - 13.0), vec2(0.0, 26.0));
    let mut largeurs = Vec::new();
    for t in seg {
        largeurs.push(galley(ui, t, f(12.0), p.text).size().x + 20.0);
    }
    let total: f32 = largeurs.iter().sum();
    let sr = Rect::from_min_size(sr.min, vec2(total, 26.0));
    ui.painter().rect_stroke(sr, cr(4.0), Stroke::new(1.0, p.border), StrokeKind::Inside);
    for (i, t) in seg.iter().enumerate() {
        let r = Rect::from_min_size(pos2(sx, sr.top()), vec2(largeurs[i], 26.0));
        if i == 3 {
            ui.painter().rect_filled(r.shrink(2.0), cr(3.0), p.sel_bg);
        } else if i > 0 {
            vfil(ui, r.left(), r.top() + 5.0, r.bottom() - 5.0, p.border);
        }
        texte(ui, r.center(), Align2::CENTER_CENTER, t, if i == 3 { fb(12.0) } else { f(12.0) }, if i == 3 { p.text } else { p.muted });
        sx += largeurs[i];
    }
    // à droite : zoom et enregistrement
    let mut x = s.right() - 14.0;
    x -= bouton(ui, "eb-rempl", pos2(x, ty), None, "Remplacer l'original…", "", &p, None) + 8.0;
    x -= bouton(ui, "eb-copie", pos2(x, ty), Some(Icon::Save), "Enregistrer une copie", "Ctrl+S", &p, None) + 18.0;
    vfil(ui, x + 9.0, ty - 11.0, ty + 11.0, p.border);
    bouton_icone(ui, "eb-zp", pos2(x - 15.0, ty), Icon::Plus, &p, false, 14.0);
    texte(ui, pos2(x - 52.0, ty), Align2::CENTER_CENTER, "62 %", mono(12.0), p.text);
    ui.painter().hline(x - 94.0..=x - 84.0, ty, Stroke::new(1.6, p.text));

    // ---- panneaux
    let haut = tb.bottom();
    let st = Rect::from_min_max(pos2(s.left(), s.bottom() - 26.0), s.max);
    let gauche = Rect::from_min_max(pos2(s.left(), haut), pos2(s.left() + 252.0, st.top()));
    let droite = Rect::from_min_max(pos2(s.right() - 290.0, haut), pos2(s.right(), st.top()));
    let centre = Rect::from_min_max(pos2(gauche.right(), haut), pos2(droite.left(), st.top()));

    // dossier : liste détaillée
    aplat(ui, gauche, p.side);
    vfil(ui, gauche.right() - 0.5, gauche.top(), gauche.bottom(), p.border);
    let gx = gauche.left() + 14.0;
    texte(ui, pos2(gx, gauche.top() + 22.0), Align2::LEFT_CENTER, "Lacs 2026", fb(14.0), p.text);
    texte(ui, pos2(gauche.right() - 14.0, gauche.top() + 22.0), Align2::RIGHT_CENTER, "4 / 14", mono(11.5), p.muted);
    texte(ui, pos2(gx, gauche.top() + 41.0), Align2::LEFT_CENTER, r"D:\Photos\2026\Lacs", mono(10.5), p.muted);
    let hy = gauche.top() + 62.0;
    hfil(ui, gauche.left(), gauche.right() - 1.0, hy - 10.0, p.border);
    texte(ui, pos2(gx, hy), Align2::LEFT_CENTER, "Nom", f(11.0), p.muted);
    icone(ui, pos2(gx + 30.0, hy), 10.0, Icon::ChevronUp, p.muted);
    texte(ui, pos2(gauche.right() - 14.0, hy), Align2::RIGHT_CENTER, "Taille", f(11.0), p.muted);
    hfil(ui, gauche.left(), gauche.right() - 1.0, hy + 10.0, p.border);
    let lacs = [mur(e, "img28"), mur(e, "img29"), mur(e, "img30"), mur(e, "img31")];
    let fichiers: [(&str, &str, &str, Option<(usize, f32)>, Icon, u32); 14] = [
        ("aube-cretes.jpg", "4000 × 3000  JPEG", "3,4 Mo", Some((lacs[0], 0.1)), Icon::Image, 0x2F7D5B),
        ("berge-nord.heic", "4032 × 3024  HEIC", "2,1 Mo", Some((lacs[1], 0.4)), Icon::Image, 0x2F7D5B),
        ("brume-matin.dng", "6000 × 4000  RAW", "28,7 Mo", Some((lacs[2], 0.0)), Icon::Image, 0x2F7D5B),
        ("dunes-lac.jpg", "3840 × 2160  JPEG", "2,9 Mo", Some((lacs[3], 0.2)), Icon::Image, 0x2F7D5B),
        ("foret-reflet.jpg", "3840 × 2160  JPEG", "3,1 Mo", Some((lacs[1], 0.05)), Icon::Image, 0x2F7D5B),
        ("lac-panorama.tif", "9216 × 2304  TIFF", "61,2 Mo", Some((lacs[0], 0.3)), Icon::Image, 0x2F7D5B),
        ("ponton.png", "2560 × 1440  PNG", "5,8 Mo", Some((lacs[2], 0.45)), Icon::Image, 0x2F7D5B),
        ("ponton (2).webp", "2560 × 1440  WEBP", "412 Ko", Some((lacs[2], 0.45)), Icon::Image, 0x2F7D5B),
        ("randonnee-lac-03.mp4", "12:48  3840 × 2160", "1,42 Go", Some((lacs[1], 0.2)), Icon::Video, 0xB5462F),
        ("reflets.gif", "800 × 450  GIF animé", "4,6 Mo", Some((lacs[3], 0.5)), Icon::Image, 0x2F7D5B),
        ("sommet.avif", "3840 × 2160  AVIF", "740 Ko", Some((lacs[0], 0.5)), Icon::Image, 0x2F7D5B),
        ("trace-gps.pdf", "2 pages  A4", "188 Ko", None, Icon::Pdf, 0xB5462F),
        ("notes-sortie.md", "1,2 k mots  Markdown", "7 Ko", None, Icon::TextFile, 0xD9822B),
        ("vent-cretes.m4a", "02:31  AAC 256 kb/s", "4,7 Mo", None, Icon::Audio, 0x7A4FA0),
    ];
    let mut y = hy + 11.0;
    for (i, (n, info, taille, img, ic, c)) in fichiers.iter().enumerate() {
        let row = Rect::from_min_size(pos2(gauche.left(), y), vec2(gauche.width() - 1.0, 41.0));
        if row.bottom() > gauche.bottom() - 34.0 {
            break;
        }
        let cur = i == 3;
        if cur {
            aplat(ui, row, p.sel_bg);
            aplat(ui, Rect::from_min_size(row.min, vec2(3.0, row.height())), p.accent);
        } else {
            zone(ui, Id::unique("eb-f").with(i), row, false, &p, 0.0);
        }
        let th = Rect::from_min_size(pos2(gx, row.top() + 6.0), vec2(42.0, 29.0));
        match img {
            Some((k, u)) => vignette(ui, e, *k, th, *u, 0.55),
            None => {
                ui.painter().rect(th, cr(2.0), p.surface, Stroke::new(1.0, p.border), StrokeKind::Inside);
                icone(ui, th.center(), 15.0, *ic, couleur_type(*c, &p));
            }
        }
        if *ic == Icon::Video {
            icone(ui, th.center(), 12.0, Icon::Play, Color32::WHITE);
        }
        let gt = galley(ui, taille, mono(10.5), p.muted);
        let tw = gt.size().x;
        ui.painter().galley(pos2(row.right() - 13.0 - tw, row.top() + 10.0 - 1.0), gt, p.muted);
        let g = socle::ui::trunc(ui, n, if cur { fb(12.5) } else { f(12.5) }, p.text, row.right() - th.right() - 30.0 - tw);
        ui.painter().galley(pos2(th.right() + 10.0, row.top() + 6.0), g, p.text);
        texte(ui, pos2(th.right() + 10.0, row.top() + 29.0), Align2::LEFT_CENTER, info, f(10.5), p.muted);
        y += 41.0;
    }
    hfil(ui, gauche.left(), gauche.right() - 1.0, gauche.bottom() - 34.0, p.border);
    texte(ui, pos2(gx, gauche.bottom() - 17.0), Align2::LEFT_CENTER, "PgPréc / PgSuiv  fichier voisin", f(11.0), p.muted);

    // centre : l'image, rognage en cours
    let fond_c = if p.dark { hex(0x0A1321) } else { hex(0xDCD2BE) };
    aplat(ui, centre, fond_c);
    let iw = centre.width() - 64.0;
    let ih = iw * 9.0 / 16.0;
    let img = Rect::from_center_size(pos2(centre.center().x, centre.center().y - 30.0), vec2(iw, ih));
    if let Some((t, _)) = &ph {
        egui::Image::new((t.id(), img.size())).paint_at(ui, img);
    }
    // cadre de rognage 3:2
    let ch = ih * 0.9;
    let cw = ch * 1.5;
    let crop = Rect::from_min_size(pos2(img.left() + iw * 0.14, img.top() + ih * 0.05), vec2(cw, ch));
    let voile = Color32::BLACK.gamma_multiply(0.55);
    for r in [
        Rect::from_min_max(img.min, pos2(img.right(), crop.top())),
        Rect::from_min_max(pos2(img.left(), crop.bottom()), img.max),
        Rect::from_min_max(pos2(img.left(), crop.top()), pos2(crop.left(), crop.bottom())),
        Rect::from_min_max(pos2(crop.right(), crop.top()), pos2(img.right(), crop.bottom())),
    ] {
        aplat(ui, r, voile);
    }
    let blanc = Color32::WHITE;
    ui.painter().rect_stroke(crop, cr(0.0), Stroke::new(1.0, blanc.gamma_multiply(0.9)), StrokeKind::Inside);
    for k in 1..3 {
        let xk = crop.left() + crop.width() * k as f32 / 3.0;
        let yk = crop.top() + crop.height() * k as f32 / 3.0;
        vfil(ui, xk, crop.top(), crop.bottom(), blanc.gamma_multiply(0.45));
        hfil(ui, crop.left(), crop.right(), yk, blanc.gamma_multiply(0.45));
    }
    let lg = 16.0;
    let ep = 3.0;
    for (c, sx, sy) in [(crop.left_top(), 1.0, 1.0), (crop.right_top(), -1.0, 1.0), (crop.left_bottom(), 1.0, -1.0), (crop.right_bottom(), -1.0, -1.0)] {
        let h = Rect::from_two_pos(c, c + vec2(lg * sx, ep * sy));
        let v = Rect::from_two_pos(c, c + vec2(ep * sx, lg * sy));
        aplat(ui, h, blanc);
        aplat(ui, v, blanc);
    }
    for c in [crop.center_top(), crop.center_bottom()] {
        aplat(ui, Rect::from_center_size(c, vec2(18.0, ep)), blanc);
    }
    for c in [crop.left_center(), crop.right_center()] {
        aplat(ui, Rect::from_center_size(c, vec2(ep, 18.0)), blanc);
    }
    let g = galley(ui, "3456 × 2304   3:2", mono(11.0), blanc);
    let tag = Rect::from_min_size(pos2(crop.left(), crop.bottom() + 6.0), g.size() + vec2(12.0, 6.0));
    ui.painter().rect_filled(tag, cr(2.0), Color32::BLACK.gamma_multiply(0.75));
    ui.painter().galley(tag.min + vec2(6.0, 3.0), g, blanc);
    // validation du rognage
    let vy = img.bottom() + 40.0;
    let mut x = img.right();
    x -= bouton(ui, "eb-ok", pos2(x, vy), Some(Icon::Check), "Rogner", "Entrée", &p, Some((p.on_accent, p.accent))) + 8.0;
    bouton(ui, "eb-annul", pos2(x, vy), None, "Annuler", "Échap", &p, None);
    texte(ui, pos2(img.left(), vy), Align2::LEFT_CENTER, "Glisser les coins · Maj garde les proportions", f(11.5), p.muted);

    // inspecteur
    aplat(ui, droite, p.surface);
    vfil(ui, droite.left() + 0.5, droite.top(), droite.bottom(), p.border);
    let dx = droite.left() + 16.0;
    let dx1 = droite.right() - 16.0;
    // histogramme
    entete(ui, dx, dx1, droite.top() + 20.0, "HISTOGRAMME", "RVB", &p);
    let hr = Rect::from_min_max(pos2(dx, droite.top() + 34.0), pos2(dx1, droite.top() + 124.0));
    ui.painter().rect(hr, cr(2.0), p.code, Stroke::new(1.0, p.border), StrokeKind::Inside);
    for k in 1..4 {
        vfil(ui, hr.left() + hr.width() * k as f32 / 4.0, hr.top() + 1.0, hr.bottom() - 1.0, p.border.gamma_multiply(0.6));
    }
    if let Some((_, h)) = &ph {
        let n = h.len();
        let bw = (hr.width() - 2.0) / n as f32;
        let couleurs = if p.dark {
            [hex(0xE5534B), hex(0x57C27A), hex(0x4F8FEA)]
        } else {
            [hex(0xC8302A), hex(0x2E9150), hex(0x2B66C8)]
        };
        for (ch, col) in couleurs.iter().enumerate() {
            for (i, v) in h.iter().enumerate() {
                let x0 = hr.left() + 1.0 + i as f32 * bw;
                let hh = v[ch] * (hr.height() - 6.0);
                ui.painter().rect_filled(Rect::from_min_max(pos2(x0, hr.bottom() - 1.0 - hh), pos2(x0 + bw, hr.bottom() - 1.0)), cr(0.0), col.gamma_multiply(0.38));
            }
        }
        let pts: Vec<Pos2> = h.iter().enumerate().map(|(i, v)| pos2(hr.left() + 1.0 + (i as f32 + 0.5) * bw, hr.bottom() - 1.0 - v[3] * (hr.height() - 6.0))).collect();
        ui.painter().add(Shape::line(pts, Stroke::new(1.2, p.text.gamma_multiply(0.8))));
    }
    texte(ui, pos2(dx, hr.bottom() + 14.0), Align2::LEFT_CENTER, "Ombres écrêtées 0,0 %", f(11.0), p.muted);
    texte(ui, pos2(dx1, hr.bottom() + 14.0), Align2::RIGHT_CENTER, "Hautes lumières 0,3 %", f(11.0), p.muted);

    // informations
    let mut y = hr.bottom() + 42.0;
    hfil(ui, droite.left() + 1.0, droite.right(), y - 14.0, p.border);
    entete(ui, dx, dx1, y, "INFORMATIONS", "", &p);
    y += 20.0;
    for (k, v) in [
        ("Dimensions", "3840 × 2160 px · 8,3 Mpx"),
        ("Format", "JPEG · sRGB · 8 bits"),
        ("Taille", "2,9 Mo (3 041 552 octets)"),
        ("Prise de vue", "23 mm · f/8 · 1/250 s · ISO 125"),
        ("Date", "14/09/2026 07:12"),
    ] {
        texte(ui, pos2(dx, y), Align2::LEFT_CENTER, k, f(11.5), p.muted);
        let g = socle::ui::trunc(ui, v, f(11.5), p.text, dx1 - dx - 84.0);
        ui.painter().galley(pos2(dx + 84.0, y - g.size().y / 2.0), g, p.text);
        y += 20.0;
    }

    // conversion
    y += 14.0;
    hfil(ui, droite.left() + 1.0, droite.right(), y - 14.0, p.border);
    entete(ui, dx, dx1, y, "CONVERTIR", "taille estimée", &p);
    y += 12.0;
    let lignes = [
        ("PDF", "A4, 1 page", "2,9 Mo"),
        ("PNG", "sans perte", "14,8 Mo"),
        ("JPG", "qualité 85", "1,9 Mo"),
        ("WEBP", "qualité 80", "0,9 Mo"),
        ("TIFF", "sans perte", "24,1 Mo"),
        ("ICO", "256 px", "0,1 Mo"),
        ("GIF", "256 couleurs", "3,2 Mo"),
    ];
    for (i, (fmt, reg, t)) in lignes.iter().enumerate() {
        let row = Rect::from_min_size(pos2(droite.left() + 1.0, y), vec2(droite.width() - 1.0, 25.0));
        let sel = i == 3;
        if sel {
            aplat(ui, row, p.sel_bg);
            aplat(ui, Rect::from_min_size(row.min, vec2(3.0, row.height())), p.accent);
        } else {
            zone(ui, Id::unique("eb-c").with(i), row, false, &p, 0.0);
        }
        texte(ui, pos2(dx, row.center().y), Align2::LEFT_CENTER, fmt, fb(12.0), p.text);
        texte(ui, pos2(dx + 52.0, row.center().y), Align2::LEFT_CENTER, reg, f(11.5), if sel { p.text } else { p.muted });
        texte(ui, pos2(dx1, row.center().y), Align2::RIGHT_CENTER, &format!("≈ {t}"), mono(11.0), if sel { p.text } else { p.muted });
        y += 25.0;
    }
    // réglages du format choisi
    y += 14.0;
    texte(ui, pos2(dx, y), Align2::LEFT_CENTER, "Qualité", f(11.5), p.muted);
    let sl = Rect::from_min_size(pos2(dx + 62.0, y - 1.0), vec2(dx1 - dx - 62.0 - 34.0, 2.0));
    aplat(ui, sl, p.border);
    aplat(ui, Rect::from_min_size(sl.min, vec2(sl.width() * 0.8, 2.0)), p.accent);
    ui.painter().rect_filled(Rect::from_center_size(pos2(sl.left() + sl.width() * 0.8, y), vec2(4.0, 14.0)), cr(1.0), p.accent);
    texte(ui, pos2(dx1, y), Align2::RIGHT_CENTER, "80", mono(11.5), p.text);
    y += 28.0;
    texte(ui, pos2(dx, y), Align2::LEFT_CENTER, "Largeur", f(11.5), p.muted);
    let fr = Rect::from_min_max(pos2(dx + 62.0, y - 12.0), pos2(dx1, y + 12.0));
    ui.painter().rect(fr, cr(3.0), p.code, Stroke::new(1.0, p.border), StrokeKind::Inside);
    texte(ui, pos2(fr.left() + 8.0, y), Align2::LEFT_CENTER, "3840 px", mono(11.5), p.text);
    texte(ui, pos2(fr.right() - 26.0, y), Align2::RIGHT_CENTER, "100 %", f(11.0), p.muted);
    icone(ui, pos2(fr.right() - 12.0, y), 10.0, Icon::ChevronDown, p.muted);
    y += 30.0;
    texte(ui, pos2(dx, y), Align2::LEFT_CENTER, "→ dunes-lac.webp, à côté de l'original", f(11.0), p.muted);
    y += 26.0;
    let go = Rect::from_min_max(pos2(dx, y - 15.0), pos2(dx1, y + 15.0));
    ui.painter().rect_filled(go, cr(4.0), p.accent);
    texte(ui, go.center(), Align2::CENTER_CENTER, "Convertir en WEBP", fb(12.5), p.on_accent);
    y += 30.0;
    texte(ui, pos2(dx, y), Align2::LEFT_CENTER, "Tout le dossier (14 fichiers)…", f(11.5), p.accent);

    // ---- barre d'état (26 px)
    aplat(ui, st, p.chrome);
    hfil(ui, s.left(), s.right(), st.top() + 0.5, p.border);
    texte(ui, pos2(st.left() + 14.0, st.center().y), Align2::LEFT_CENTER, "dunes-lac.jpg   3840 × 2160   JPEG   2,9 Mo   pleine définition", f(11.5), p.muted);
    texte(ui, pos2(centre.center().x, st.center().y), Align2::CENTER_CENTER, "Rognage 3456 × 2304 depuis x 538, y 108", mono(11.0), p.muted);
    texte(ui, pos2(st.right() - 14.0, st.center().y), Align2::RIGHT_CENTER, "Tab vue épurée   F plein écran   F1 raccourcis", f(11.5), p.muted);
}
