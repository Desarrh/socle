//! Maquettes de la 2e vague : bilan (sombre et clair). Voir examples/commun/maquettes.rs.
//! `cargo run --release --example maquettes_bilan --features "habillage testmode" -- tout C:\\Dev\\maquettes`
#![allow(dead_code, unused_imports)]
include!("commun/maquettes.rs");

use egui::text::{LayoutJob, TextFormat};

fn catalogue() -> Vec<Maquette> {
    vec![
        Maquette {
            nom: "bilan-a-lettre",
            appli: identite::BILAN,
            sombre: false,
            fond: Fond::default(),
            accent: ModeAccent::Appli,
            survol: None,
            dessin: bilan_lettre,
        },
        Maquette {
            nom: "bilan-b-releve",
            appli: identite::BILAN,
            sombre: true,
            fond: image(wall("ThemeA", "img21.jpg"), 0.35, 0.3, 0.72, [0.5, 0.5]),
            accent: ModeAccent::Appli,
            survol: Some(pos2(700.0, 300.0)),
            dessin: bilan_releve,
        },
    ]
}

fn main() {
    lancer(catalogue)
}

// ---------------------------------------------------------------------------------------------
// Données plausibles : 12 semaines (S39 → S50, S50 en cours), semaine affichée S49
// (lundi 30 novembre → dimanche 6 décembre 2026).
// ---------------------------------------------------------------------------------------------

const SEMAINES: [(u32, &str); 12] = [
    (39, "21/9"),
    (40, "28/9"),
    (41, "5/10"),
    (42, "12/10"),
    (43, "19/10"),
    (44, "26/10"),
    (45, "2/11"),
    (46, "9/11"),
    (47, "16/11"),
    (48, "23/11"),
    (49, "30/11"),
    (50, "7/12"),
];
/// Heures de jeu estimées.
const JEU_H: [f32; 12] = [14.5, 18.0, 9.5, 21.0, 16.5, 7.0, 12.0, 19.5, 8.5, 11.0, 6.5, 2.0];
/// Séances de sport (`None` = pas d'export couvrant la semaine).
const SEANCES: [Option<u32>; 12] = [Some(3), Some(1), None, Some(0), Some(2), Some(4), Some(3), Some(1), Some(3), Some(3), Some(4), Some(2)];
const COMMITS: [u32; 12] = [42, 18, 61, 12, 35, 74, 58, 22, 80, 66, 71, 38];
const SEL: usize = 10;
const EN_COURS: usize = 11;

const JOURS: [&str; 7] = ["lun. 30", "mar. 1er", "mer. 2", "jeu. 3", "ven. 4", "sam. 5", "dim. 6"];
const SERIES_J: [u32; 7] = [22, 0, 19, 0, 21, 15, 0];
const COMMITS_J: [u32; 7] = [9, 14, 6, 0, 22, 13, 7];
const COPIES_J: [u32; 7] = [41, 38, 29, 12, 52, 30, 12];

/// (muscle, séries, objectif)
const MUSCLES: [(&str, u32, u32); 12] = [
    ("Dos", 12, 10),
    ("Biceps", 8, 8),
    ("Avant-bras", 14, 12),
    ("Pectoraux", 6, 8),
    ("Triceps", 7, 8),
    ("Épaules", 9, 8),
    ("Quadriceps", 4, 6),
    ("Ischio-jambiers", 3, 6),
    ("Adducteurs", 2, 4),
    ("Fessiers", 4, 4),
    ("Mollets", 3, 4),
    ("Abdos", 5, 4),
];

// ---------------------------------------------------------------------------------------------
// Petits outils de dessin
// ---------------------------------------------------------------------------------------------

fn filet(ui: &Ui, a: Pos2, b: Pos2, c: Color32) {
    ui.painter().line_segment([a, b], Stroke::new(1.0, c));
}

fn pointilles(ui: &Ui, a: Pos2, b: Pos2, c: Color32) {
    ui.painter().extend(Shape::dashed_line(&[a, b], Stroke::new(1.0, c), 3.0, 3.0));
}

/// Phrase avec des passages en gras (`*…*`), repliée à `largeur`. Rend sa hauteur.
fn phrase(ui: &Ui, pos: Pos2, largeur: f32, s: &str, taille: f32, c: Color32, fort: Color32) -> f32 {
    let mut job = LayoutJob::default();
    job.wrap.max_width = largeur;
    for (i, morceau) in s.split('*').enumerate() {
        if morceau.is_empty() {
            continue;
        }
        let gras = i % 2 == 1;
        let fmt = TextFormat { font_id: if gras { fb(taille) } else { f(taille) }, color: if gras { fort } else { c }, line_height: Some(taille * 1.42), ..Default::default() };
        job.append(morceau, 0.0, fmt);
    }
    let g = ui.painter().layout_job(job);
    let h = g.size().y;
    ui.painter().galley(pos, g, c);
    h
}

// ---------------------------------------------------------------------------------------------
// A « La lettre du lundi » : une semaine, lue comme une page. Les constats d'abord, en
// phrases ; les chiffres qui les fondent juste dessous, à plat, sans verre.
// ---------------------------------------------------------------------------------------------

fn bilan_lettre(ui: &mut Ui, e: &mut Etat) {
    let p = *e.hab.palette();
    let s = ui.max_rect();
    let (g, d) = (s.left() + 56.0, s.right() - 56.0);
    let trait_ = p.border;

    // en-tête
    let y0 = s.top() + 46.0;
    for (k, ic) in [Icon::ArrowLeft, Icon::ArrowRight].into_iter().enumerate() {
        let c = pos2(g + 12.0 + k as f32 * 36.0, y0);
        zone(ui, Id::unique("bl-nav").with(k), Rect::from_center_size(c, vec2(32.0, 32.0)), false, &p, 6.0);
        icone(ui, c, 17.0, ic, if k == 1 { p.muted } else { p.text });
    }
    texte(ui, pos2(g + 86.0, y0 - 2.0), Align2::LEFT_CENTER, "Semaine du 30 novembre au 6 décembre", fd(30.0), p.text);
    texte(ui, pos2(g + 88.0, y0 + 30.0), Align2::LEFT_CENTER, "Semaine 49 · terminée · comparée aux 4 semaines d'avant (S45 à S48)", f(13.0), p.muted);
    texte(ui, pos2(d, y0 - 6.0), Align2::RIGHT_CENTER, "← → semaines   F5 recharger   Ctrl+K", f(12.0), p.muted);
    texte(ui, pos2(d, y0 + 14.0), Align2::RIGHT_CENTER, "lu le lundi 7 à 10 h 02", f(12.0), p.muted);
    let yl = s.top() + 104.0;
    filet(ui, pos2(g, yl), pos2(d, yl), trait_);

    // constats
    let col = g + 700.0;
    let mut y = yl + 26.0;
    texte(ui, pos2(g, y), Align2::LEFT_CENTER, "CONSTATS", fb(11.0), p.muted);
    y += 22.0;
    let constats = [
        "*4 séances* de sport, contre *2,5* en moyenne les semaines d'avant.",
        "Charge en hausse : tirage vertical (*55 → 57,5 kg*), hip thrust (*80 → 85 kg*), wrist curl (*14 → 16 kg*).",
        "Sous l'objectif de séries : pectoraux 6/8, triceps 7/8, quadriceps 4/6, ischio-jambiers 3/6, adducteurs 2/4, mollets 3/4.",
        "Environ *6,5 h* de jeu, moins que d'habitude (*12,8 h*).",
        "*71 commits* sur 6 jours, surtout le vendredi.",
        "Les semaines à plus de 12 h de jeu : *1,4 séance* en moyenne, contre *3,4* les autres.",
    ];
    for (i, c) in constats.iter().enumerate() {
        texte(ui, pos2(g, y + 1.0), Align2::LEFT_TOP, &format!("{}", i + 1), fb(15.0), p.accent);
        let h = phrase(ui, pos2(g + 28.0, y), col - g - 60.0, c, 16.5, p.text, p.text);
        y += h + 12.0;
    }

    // séries par muscle (barres + repère d'objectif)
    let (mx, mw) = (col, d - col);
    let mut my = yl + 26.0;
    texte(ui, pos2(mx, my), Align2::LEFT_CENTER, "SÉRIES PAR MUSCLE", fb(11.0), p.muted);
    texte(ui, pos2(d, my), Align2::RIGHT_CENTER, "barre = fait   | = objectif", f(11.5), p.muted);
    my += 24.0;
    let (bx0, bx1) = (mx + 118.0, d - 46.0);
    let echelle = 16.0;
    let xv = |v: f32| bx0 + (bx1 - bx0) * v / echelle;
    let haut = my - 4.0;
    let rang = 21.0;
    let bas = my + rang * MUSCLES.len() as f32;
    for t in [0, 4, 8, 12, 16] {
        let x = xv(t as f32);
        filet(ui, pos2(x, haut), pos2(x, bas), if t == 0 { p.muted.gamma_multiply(0.6) } else { trait_.gamma_multiply(0.7) });
        texte(ui, pos2(x, bas + 10.0), Align2::CENTER_CENTER, &t.to_string(), f(11.0), p.muted);
    }
    texte(ui, pos2(bx1, bas + 26.0), Align2::RIGHT_CENTER, "séries dans la semaine (unilatéral : max gauche/droite)", f(11.0), p.muted);
    for (i, (nom, n, obj)) in MUSCLES.iter().enumerate() {
        let cy = my + rang * i as f32 + rang / 2.0;
        texte(ui, pos2(bx0 - 12.0, cy), Align2::RIGHT_CENTER, nom, f(13.0), p.text);
        let r = Rect::from_min_max(pos2(bx0, cy - 5.0), pos2(xv(*n as f32), cy + 5.0));
        ui.painter().rect_filled(r, cr(1.0), if n >= obj { p.accent } else { p.accent.gamma_multiply(0.45) });
        let ox = xv(*obj as f32);
        ui.painter().line_segment([pos2(ox, cy - 8.0), pos2(ox, cy + 8.0)], Stroke::new(2.0, p.text));
        let sous = n < obj;
        texte(ui, pos2(bx1 + 8.0, cy), Align2::LEFT_CENTER, &format!("{n}/{obj}"), if sous { fb(12.0) } else { f(12.0) }, if sous { p.text } else { p.muted });
    }
    let _ = mw;

    // jour par jour
    let yj = s.top() + 452.0;
    filet(ui, pos2(g, yj), pos2(d, yj), trait_);
    let lab = g + 250.0;
    let cw = (d - lab) / 7.0;
    texte(ui, pos2(g, yj + 24.0), Align2::LEFT_CENTER, "JOUR PAR JOUR", fb(11.0), p.muted);
    for (k, j) in JOURS.iter().enumerate() {
        let fort = k == 4;
        texte(ui, pos2(lab + cw * (k as f32 + 0.5), yj + 24.0), Align2::CENTER_CENTER, j, if fort { fb(12.5) } else { f(12.5) }, if fort { p.text } else { p.muted });
    }
    let lignes: [(&str, &str, &[u32; 7], u32, &str); 3] = [
        ("Sport", "4 séances · 77 séries · 18 640 kg", &SERIES_J, 25, "séries"),
        ("Dev", "71 commits · 6 dépôts", &COMMITS_J, 25, "commits"),
        ("Presse-papiers", "214 copies · 37 captures", &COPIES_J, 60, "copies"),
    ];
    let hr = 64.0;
    for (r, (titre, sous, v, max, unite)) in lignes.iter().enumerate() {
        let top = yj + 46.0 + r as f32 * (hr + 12.0);
        let base = top + hr;
        texte(ui, pos2(g, top + 18.0), Align2::LEFT_CENTER, titre, fb(15.0), p.text);
        texte(ui, pos2(g, top + 40.0), Align2::LEFT_CENTER, sous, f(12.5), p.muted);
        // échelle : ligne de base + repère du haut, avec son unité
        filet(ui, pos2(lab, base), pos2(d, base), p.muted.gamma_multiply(0.7));
        let yt = base - hr + 14.0;
        pointilles(ui, pos2(lab, yt), pos2(d, yt), trait_);
        texte(ui, pos2(lab - 8.0, yt), Align2::RIGHT_CENTER, &format!("{max} {unite}"), f(11.0), p.muted);
        texte(ui, pos2(lab - 8.0, base), Align2::RIGHT_CENTER, "0", f(11.0), p.muted);
        for (k, n) in v.iter().enumerate() {
            let cx = lab + cw * (k as f32 + 0.5);
            let h = (base - yt) * *n as f32 / *max as f32;
            if *n > 0 {
                ui.painter().rect_filled(Rect::from_min_max(pos2(cx - 15.0, base - h), pos2(cx + 15.0, base)), cr(1.0), if r == 0 { p.accent } else { p.text.gamma_multiply(0.55) });
            }
            texte(ui, pos2(cx, base - h - 9.0), Align2::CENTER_CENTER, &n.to_string(), f(12.0), if *n > 0 { p.text } else { p.muted });
        }
    }
    // jeu : pas de détail par jour, on le dit
    let yg = yj + 46.0 + 3.0 * (hr + 12.0) + 4.0;
    texte(ui, pos2(g, yg + 10.0), Align2::LEFT_CENTER, "Jeu", fb(15.0), p.text);
    phrase(
        ui,
        pos2(lab, yg),
        d - lab,
        "*≈ 6,5 h* sur la semaine : Hades II 3,5 h, Balatro 2 h, Satisfactory 1 h. Estimation par écarts entre relevés d'Ultimate : pas de détail par jour.",
        13.0,
        p.muted,
        p.text,
    );
}

// ---------------------------------------------------------------------------------------------
// B « Le relevé » : 12 semaines côte à côte. Tableau à gauche, trois séries alignées sur le
// même axe des semaines, et le croisement jeu × sport en nuage de points. Dense, pour comparer.
// ---------------------------------------------------------------------------------------------

fn bilan_releve(ui: &mut Ui, e: &mut Etat) {
    let p = *e.hab.palette();
    let s = ui.max_rect();
    let m = 16.0;
    let trait_ = p.border;
    let neutre = p.text.gamma_multiply(0.42);

    // --- tableau des semaines (verre 1)
    let top = s.top() + m;
    let side = Rect::from_min_max(pos2(s.left() + m, top), pos2(s.left() + m + 300.0, s.bottom() - m));
    verre(ui, e, side, 12.0);
    let cols = [side.left() + 18.0, side.left() + 150.0, side.left() + 214.0, side.right() - 18.0];
    icone(ui, pos2(cols[0] + 9.0, side.top() + 28.0), 18.0, Icon::Chart, p.accent);
    texte(ui, pos2(cols[0] + 28.0, side.top() + 28.0), Align2::LEFT_CENTER, "Bilan", fb(16.0), p.text);
    texte(ui, pos2(cols[3], side.top() + 28.0), Align2::RIGHT_CENTER, "Ctrl+K", f(12.0), p.muted);
    let mut y = side.top() + 68.0;
    texte(ui, pos2(cols[0], y), Align2::LEFT_CENTER, "Semaine", fb(11.5), p.muted);
    texte(ui, pos2(cols[1], y), Align2::RIGHT_CENTER, "Jeu h", fb(11.5), p.muted);
    texte(ui, pos2(cols[2], y), Align2::RIGHT_CENTER, "Séances", fb(11.5), p.muted);
    texte(ui, pos2(cols[3], y), Align2::RIGHT_CENTER, "Commits", fb(11.5), p.muted);
    y += 16.0;
    filet(ui, pos2(side.left() + 12.0, y), pos2(side.right() - 12.0, y), trait_);
    let rh = 33.0;
    for i in (0..12).rev() {
        let r = Rect::from_min_size(pos2(side.left() + 6.0, y + 2.0), vec2(side.width() - 12.0, rh - 4.0));
        let resp = zone(ui, Id::unique("br-sem").with(i), r, i == SEL, &p, 6.0);
        let _ = resp;
        if i == SEL {
            ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(3.0, r.height())), cr(1.5), p.accent);
        }
        let cy = y + rh / 2.0;
        let (n, lundi) = SEMAINES[i];
        let c = if i == EN_COURS { p.muted } else { p.text };
        texte(ui, pos2(cols[0], cy), Align2::LEFT_CENTER, &format!("S{n}"), if i == SEL { fb(13.5) } else { f(13.5) }, c);
        texte(ui, pos2(cols[0] + 40.0, cy), Align2::LEFT_CENTER, if i == EN_COURS { "en cours" } else { lundi }, f(12.0), p.muted);
        texte(ui, pos2(cols[1], cy), Align2::RIGHT_CENTER, &un(JEU_H[i]), f(13.5), c);
        texte(ui, pos2(cols[2], cy), Align2::RIGHT_CENTER, &SEANCES[i].map_or("—".into(), |v| v.to_string()), f(13.5), c);
        texte(ui, pos2(cols[3], cy), Align2::RIGHT_CENTER, &COMMITS[i].to_string(), f(13.5), c);
        y += rh;
    }
    filet(ui, pos2(side.left() + 12.0, y + 2.0), pos2(side.right() - 12.0, y + 2.0), trait_);
    y += 18.0;
    texte(ui, pos2(cols[0], y), Align2::LEFT_CENTER, "Moy. S39–S49", f(12.5), p.muted);
    texte(ui, pos2(cols[1], y), Align2::RIGHT_CENTER, "13,1", fb(12.5), p.text);
    texte(ui, pos2(cols[2], y), Align2::RIGHT_CENTER, "2,4", fb(12.5), p.text);
    texte(ui, pos2(cols[3], y), Align2::RIGHT_CENTER, "49", fb(12.5), p.text);
    y += 30.0;
    texte(ui, pos2(cols[0], y), Align2::LEFT_CENTER, "SOURCES", fb(11.0), p.muted);
    let sources = [
        ("Dev", "git, 9 dépôts sous C:\\Dev"),
        ("Jeu", "relevés d'Ultimate (estimation)"),
        ("Sport", "appli-sport-2026-12-07.json"),
        ("Presse-papiers", "Memoire.exe --stats-semaine"),
    ];
    for (k, (a, b)) in sources.iter().enumerate() {
        let yy = y + 22.0 + k as f32 * 20.0;
        texte(ui, pos2(cols[0], yy), Align2::LEFT_CENTER, a, f(12.0), p.text);
        texte(ui, pos2(cols[0] + 100.0, yy), Align2::LEFT_CENTER, b, f(11.5), p.muted);
    }

    // --- zone principale (verre 2)
    let main = Rect::from_min_max(pos2(side.right() + 12.0, top), pos2(s.right() - m, s.bottom() - m));
    verre(ui, e, main, 12.0);
    let (ax0, ax1) = (main.left() + 74.0, main.right() - 22.0);
    let cw = (ax1 - ax0) / 12.0;
    let cx = |i: usize| ax0 + cw * (i as f32 + 0.5);
    // en-tête : semaine affichée
    let yb = main.top() + 28.0;
    for (k, ic) in [Icon::ChevronLeft, Icon::ChevronRight].into_iter().enumerate() {
        let c = pos2(main.left() + 30.0 + k as f32 * 30.0, yb);
        zone(ui, Id::unique("br-nav").with(k), Rect::from_center_size(c, vec2(28.0, 28.0)), false, &p, 6.0);
        icone(ui, c, 15.0, ic, p.text);
    }
    let gs = texte(ui, pos2(main.left() + 82.0, yb), Align2::LEFT_CENTER, "S49", fb(22.0), p.text);
    texte(ui, pos2(gs.right() + 12.0, yb + 1.0), Align2::LEFT_CENTER, "30 novembre – 6 décembre 2026", f(15.0), p.text);
    let dr = main.right() - 20.0;
    icone(ui, pos2(dr - 8.0, yb), 17.0, Icon::More, p.text);
    icone(ui, pos2(dr - 40.0, yb), 16.0, Icon::Refresh, p.text);
    texte(ui, pos2(dr - 62.0, yb), Align2::RIGHT_CENTER, "4 sources, 9 dépôts lus en 262 ms", f(12.0), p.muted);
    filet(ui, pos2(main.left() + 16.0, main.top() + 54.0), pos2(main.right() - 16.0, main.top() + 54.0), trait_);
    let ht = main.top() + 76.0;
    texte(ui, pos2(main.left() + 20.0, ht), Align2::LEFT_CENTER, "12 semaines, de S39 à S50", fb(14.0), p.text);
    // légende
    let lx = main.right() - 20.0;
    let g1 = texte(ui, pos2(lx, ht), Align2::RIGHT_CENTER, "en cours (provisoire)", f(12.0), p.muted);
    let rr = Rect::from_center_size(pos2(g1.left() - 12.0, ht), vec2(10.0, 10.0));
    ui.painter().rect_stroke(rr, cr(1.0), Stroke::new(1.0, p.muted), StrokeKind::Inside);
    let g2 = texte(ui, pos2(rr.left() - 18.0, ht), Align2::RIGHT_CENTER, "semaine affichée", f(12.0), p.muted);
    ui.painter().rect_filled(Rect::from_center_size(pos2(g2.left() - 12.0, ht), vec2(10.0, 10.0)), cr(1.0), p.accent);

    let panneaux: [(&str, [f32; 12], f32, &[f32], &str); 3] = [
        ("Jeu", JEU_H, 24.0, &[0.0, 8.0, 16.0, 24.0], "heures, estimées"),
        ("Sport", SEANCES.map(|v| v.map_or(-1.0, |x| x as f32)), 5.0, &[0.0, 1.0, 2.0, 3.0, 4.0, 5.0], "séances (jours avec au moins une série)"),
        ("Dev", COMMITS.map(|v| v as f32), 90.0, &[0.0, 30.0, 60.0, 90.0], "commits, sans les fusions"),
    ];
    let ph = 86.0;
    let p0 = main.top() + 100.0;
    let bande_haut = p0;
    let mut bas_dernier = 0.0;
    // bande de la semaine affichée, sous les trois panneaux
    let bande_bas = p0 + 3.0 * (ph + 40.0) - 18.0;
    ui.painter().rect_filled(Rect::from_min_max(pos2(cx(SEL) - cw / 2.0, bande_haut), pos2(cx(SEL) + cw / 2.0, bande_bas)), cr(3.0), p.accent.gamma_multiply(0.09));
    for (k, (titre, v, max, ticks, unite)) in panneaux.iter().enumerate() {
        let t = p0 + k as f32 * (ph + 40.0);
        let tt = texte(ui, pos2(main.left() + 20.0, t + 8.0), Align2::LEFT_CENTER, titre, fb(13.5), p.text);
        texte(ui, pos2(tt.right() + 8.0, t + 8.0), Align2::LEFT_CENTER, unite, f(12.0), p.muted);
        let (yh, yb) = (t + 26.0, t + 26.0 + ph);
        bas_dernier = yb;
        let yv = |x: f32| yb - (yb - yh) * x / max;
        for tk in ticks.iter() {
            let yy = yv(*tk);
            if *tk == 0.0 {
                filet(ui, pos2(ax0, yy), pos2(ax1, yy), p.muted.gamma_multiply(0.8));
            } else {
                filet(ui, pos2(ax0, yy), pos2(ax1, yy), trait_.gamma_multiply(0.6));
            }
            texte(ui, pos2(ax0 - 10.0, yy), Align2::RIGHT_CENTER, &un(*tk), f(11.0), p.muted);
        }
        for i in 0..12 {
            let x = cx(i);
            let bw = (cw * 0.46).min(30.0);
            if v[i] < 0.0 {
                texte(ui, pos2(x, yb - 9.0), Align2::CENTER_CENTER, "—", f(12.0), p.muted);
                continue;
            }
            let r = Rect::from_min_max(pos2(x - bw / 2.0, yv(v[i])), pos2(x + bw / 2.0, yb));
            if i == EN_COURS {
                ui.painter().rect_stroke(r, cr(1.0), Stroke::new(1.0, p.muted), StrokeKind::Inside);
            } else {
                ui.painter().rect_filled(r, cr(1.0), if i == SEL { p.accent } else { neutre });
            }
            let lab = if k == 0 { un(v[i]) } else { format!("{}", v[i] as u32) };
            texte(ui, pos2(x, r.top() - 8.0), Align2::CENTER_CENTER, &lab, if i == SEL { fb(11.5) } else { f(11.0) }, if i == SEL { p.text } else { p.muted });
        }
        if k == 1 {
            texte(ui, pos2(cx(2), yb - 26.0), Align2::CENTER_CENTER, "pas d'export", f(10.5), p.muted);
        }
    }
    // axe des semaines
    for i in 0..12 {
        let (n, l) = SEMAINES[i];
        let fort = i == SEL;
        texte(ui, pos2(cx(i), bas_dernier + 14.0), Align2::CENTER_CENTER, &format!("S{n}"), if fort { fb(12.0) } else { f(12.0) }, if fort { p.text } else { p.muted });
        texte(ui, pos2(cx(i), bas_dernier + 30.0), Align2::CENTER_CENTER, l, f(10.5), p.muted);
    }

    // --- bas : nuage jeu × séances, et constats
    let yb0 = bas_dernier + 50.0;
    filet(ui, pos2(main.left() + 16.0, yb0), pos2(main.right() - 16.0, yb0), trait_);
    let nuage = Rect::from_min_max(pos2(main.left() + 20.0, yb0 + 14.0), pos2(main.left() + 440.0, main.bottom() - 14.0));
    texte(ui, pos2(nuage.left(), nuage.top() + 8.0), Align2::LEFT_CENTER, "Jeu × sport", fb(13.5), p.text);
    texte(ui, pos2(nuage.left() + 84.0, nuage.top() + 8.0), Align2::LEFT_CENTER, "10 semaines terminées (S41 sans export)", f(12.0), p.muted);
    let pl = Rect::from_min_max(pos2(nuage.left() + 34.0, nuage.top() + 46.0), pos2(nuage.right() - 6.0, nuage.bottom() - 30.0));
    let px = |h: f32| pl.left() + pl.width() * h / 24.0;
    let py = |n: f32| pl.bottom() - pl.height() * n / 5.0;
    for h in [0.0, 6.0, 12.0, 18.0, 24.0] {
        filet(ui, pos2(px(h), pl.top()), pos2(px(h), pl.bottom()), trait_.gamma_multiply(0.5));
        texte(ui, pos2(px(h), pl.bottom() + 10.0), Align2::CENTER_CENTER, &format!("{h:.0}"), f(11.0), p.muted);
    }
    for n in 0..=5 {
        filet(ui, pos2(pl.left(), py(n as f32)), pos2(pl.right(), py(n as f32)), if n == 0 { p.muted.gamma_multiply(0.8) } else { trait_.gamma_multiply(0.5) });
        texte(ui, pos2(pl.left() - 8.0, py(n as f32)), Align2::RIGHT_CENTER, &n.to_string(), f(11.0), p.muted);
    }
    texte(ui, pos2(pl.right(), pl.bottom() + 24.0), Align2::RIGHT_CENTER, "heures de jeu (estimées) →", f(11.0), p.muted);
    texte(ui, pos2(pl.left() - 30.0, pl.top() - 16.0), Align2::LEFT_CENTER, "séances", f(11.0), p.muted);
    // médiane et moyennes de part et d'autre
    pointilles(ui, pos2(px(12.0), pl.top()), pos2(px(12.0), pl.bottom()), p.text.gamma_multiply(0.7));
    texte(ui, pos2(px(12.0) + 4.0, pl.top() + 6.0), Align2::LEFT_CENTER, "médiane 12 h", f(11.0), p.text);
    ui.painter().line_segment([pos2(px(0.0), py(3.4)), pos2(px(12.0), py(3.4))], Stroke::new(1.5, p.text.gamma_multiply(0.75)));
    texte(ui, pos2(px(0.4), py(3.4) - 8.0), Align2::LEFT_CENTER, "moy. 3,4", f(11.0), p.text);
    ui.painter().line_segment([pos2(px(12.0), py(1.4)), pos2(px(24.0), py(1.4))], Stroke::new(1.5, p.text.gamma_multiply(0.75)));
    texte(ui, pos2(px(23.8), py(1.4) - 8.0), Align2::RIGHT_CENTER, "moy. 1,4", f(11.0), p.text);
    for i in 0..=SEL {
        let Some(n) = SEANCES[i] else { continue };
        let c = pos2(px(JEU_H[i]), py(n as f32));
        if i == SEL {
            ui.painter().circle_filled(c, 5.5, p.accent);
            texte(ui, c + vec2(0.0, -13.0), Align2::CENTER_CENTER, "S49", fb(11.5), p.text);
        } else {
            ui.painter().circle_filled(c, 4.0, neutre);
        }
    }

    // constats
    let cx0 = nuage.right() + 28.0;
    filet(ui, pos2(cx0 - 14.0, yb0 + 14.0), pos2(cx0 - 14.0, main.bottom() - 14.0), trait_);
    texte(ui, pos2(cx0, yb0 + 22.0), Align2::LEFT_CENTER, "Constats S49", fb(13.5), p.text);
    let constats = [
        "*4 séances*, contre 2,5 en moyenne (S45–S48).",
        "Environ *6,5 h* de jeu, moins que d'habitude (12,8 h).",
        "*71 commits* sur 6 jours, surtout le vendredi.",
        "Plus de 12 h de jeu : *1,4 séance* en moyenne, contre 3,4.",
        "Plus de 11 h de jeu : *31 commits* en moyenne, contre 70.",
        "Charge en hausse : tirage vertical 55 → 57,5 kg, hip thrust 80 → 85 kg.",
    ];
    let mut yc = yb0 + 40.0;
    for c in constats {
        let h = phrase(ui, pos2(cx0, yc), main.right() - 20.0 - cx0, c, 13.0, p.muted, p.text);
        yc += h + 6.0;
    }
}

/// Nombre à une décimale au plus, virgule française (comme `constats::un` de Bilan).
fn un(x: f32) -> String {
    let r = (x * 10.0).round() / 10.0;
    if r.fract() == 0.0 { format!("{r:.0}") } else { format!("{r:.1}").replace('.', ",") }
}
