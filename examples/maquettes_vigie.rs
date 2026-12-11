//! Maquettes de la 2e vague : vigie (sombre et clair). Voir examples/commun/maquettes.rs.
//! `cargo run --release --example maquettes_vigie --features "habillage testmode" -- tout C:\\Dev\\maquettes`
#![allow(dead_code, unused_imports)]
include!("commun/maquettes.rs");

fn catalogue() -> Vec<Maquette> {
    vec![
        Maquette {
            nom: "vigie-a-releve",
            appli: identite::VIGIE,
            sombre: true,
            fond: Fond::default(),
            accent: ModeAccent::Appli,
            survol: Some(pos2(400.0, 164.0 + 24.0 * 17.0 + 12.0)),
            dessin: vigie_releve,
        },
        Maquette {
            nom: "vigie-b-chasse",
            appli: identite::VIGIE,
            sombre: false,
            fond: image(wall("ThemeC", "img28.jpg"), 0.35, 0.15, 0.6, [0.5, 0.55]),
            accent: ModeAccent::Appli,
            survol: Some(pos2(400.0, 590.0)),
            dessin: vigie_chasse,
        },
    ]
}

fn main() {
    lancer(catalogue)
}

// ---------------------------------------------------------------------------------------------
// Petits outils propres à Vigie : traits, séries de mesures, graphique en aire, case à cocher
// ---------------------------------------------------------------------------------------------

fn hl(ui: &Ui, x0: f32, x1: f32, y: f32, c: Color32) {
    ui.painter().hline(x0..=x1, y, Stroke::new(1.0, c));
}

fn vl(ui: &Ui, x: f32, y0: f32, y1: f32, c: Color32) {
    ui.painter().vline(x, y0..=y1, Stroke::new(1.0, c));
}

/// Série de mesures déterministe (bruit xorshift + deux ondes lentes), bornée.
fn serie(seed: u32, n: usize, base: f32, amp: f32, lo: f32, hi: f32) -> Vec<f32> {
    let mut s = seed.wrapping_mul(2654435761) | 1;
    (0..n)
        .map(|i| {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            let r = (s % 1000) as f32 / 1000.0 - 0.5;
            let t = i as f32;
            (base + amp * ((t * 0.21 + seed as f32).sin() * 0.5 + (t * 0.057).sin() * 0.4) + r * amp * 0.9).clamp(lo, hi)
        })
        .collect()
}

/// Graphique en aire de Vigie : ligne 1,5 px + remplissage alpha 0,22.
fn aire(ui: &Ui, r: Rect, v: &[f32], max: f32, c: Color32) {
    let n = v.len();
    let pt = |i: usize| pos2(r.left() + r.width() * i as f32 / (n - 1) as f32, r.bottom() - r.height() * (v[i] / max).clamp(0.0, 1.0));
    let mut m = egui::epaint::Mesh::default();
    let fill = c.gamma_multiply(0.22);
    for i in 0..n {
        let q = pt(i);
        m.colored_vertex(q, fill);
        m.colored_vertex(pos2(q.x, r.bottom()), fill);
    }
    for i in 0..n - 1 {
        let a = (2 * i) as u32;
        m.add_triangle(a, a + 1, a + 2);
        m.add_triangle(a + 1, a + 3, a + 2);
    }
    ui.painter().add(Shape::mesh(m));
    ui.painter().add(Shape::line((0..n).map(pt).collect(), Stroke::new(1.5, c)));
}

/// Cadre d'un graphique : trait du bas, grille à mi-hauteur et en haut, échelle écrite.
fn grille(ui: &Ui, r: Rect, p: &Palette, haut: &str) {
    let g = p.border.gamma_multiply(0.7);
    let lab = texte(ui, pos2(r.right(), r.top()), Align2::RIGHT_CENTER, haut, f(9.5), p.muted);
    hl(ui, r.left(), lab.left() - 5.0, r.top(), g);
    hl(ui, r.left(), r.right(), r.center().y, g.gamma_multiply(0.6));
    hl(ui, r.left(), r.right(), r.bottom(), p.border);
}

fn case(ui: &Ui, c: Pos2, on: bool, p: &Palette) {
    let r = Rect::from_center_size(c, vec2(15.0, 15.0));
    if on {
        ui.painter().rect_filled(r, cr(3.0), p.accent);
        icone(ui, c, 12.0, Icon::Check, p.on_accent);
    } else {
        ui.painter().rect_stroke(r, cr(3.0), Stroke::new(1.2, p.muted), StrokeKind::Inside);
    }
}

/// Petit carré d'exe (à la place de l'icône extraite par le shell).
fn exe(ui: &Ui, c: Pos2, nom: &str, p: &Palette) {
    let r = Rect::from_center_size(c, vec2(15.0, 15.0));
    ui.painter().rect_filled(r, cr(3.0), p.soft);
    let l: String = nom.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
    texte(ui, c, Align2::CENTER_CENTER, &l, fb(9.5), p.muted);
}

// ---------------------------------------------------------------------------------------------
// VIGIE A — « Relevé » : l'outil d'expert. Tout à l'écran en même temps, comme un relevé
// d'instruments : quatre courbes à l'échelle écrite, une table dense triée par mémoire (arbre,
// totaux repliés, cellules teintées selon la charge), le détail du processus choisi à droite.
// ---------------------------------------------------------------------------------------------

struct Ligne {
    niv: u8,
    /// 0 = feuille, 1 = déplié, n > 1 = replié avec n processus
    kids: u16,
    nom: &'static str,
    desc: &'static str,
    statut: &'static str,
    cpu: f32,
    mo: u32,
    disque: f32,
    gpu: u8,
    ports: &'static str,
    threads: u16,
    pid: u32,
}

const fn l(niv: u8, kids: u16, nom: &'static str, desc: &'static str, statut: &'static str, cpu: f32, mo: u32, disque: f32, gpu: u8, ports: &'static str, threads: u16, pid: u32) -> Ligne {
    Ligne { niv, kids, nom, desc, statut, cpu, mo, disque, gpu, ports, threads, pid }
}

const LIGNES: &[Ligne] = &[
    l(0, 1, "Code.exe", "Visual Studio Code", "App", 0.4, 412, 0.0, 0, "", 58, 14208),
    l(1, 0, "rust-analyzer.exe", "C:\\Dev\\vigie", "Fond", 0.6, 2944, 0.2, 0, "", 34, 15620),
    l(1, 0, "Code.exe", "fenêtre · ui.rs — vigie", "App", 2.6, 1126, 0.0, 1, "", 41, 14376),
    l(1, 0, "Code.exe", "extensionHost", "Fond", 0.3, 684, 0.1, 0, "", 27, 14552),
    l(1, 6, "Code.exe", "6 processus", "Fond", 0.1, 538, 0.0, 0, "", 88, 14290),
    l(0, 23, "msedge.exe", "23 processus · 4 onglets", "App", 1.1, 3412, 0.3, 1, "", 412, 8124),
    l(0, 0, "vmmemWSL", "VM WSL · aucune distribution active", "Fantôme", 0.0, 2816, 0.0, 0, "", 18, 5724),
    l(0, 84, "svchost.exe", "84 processus", "Système", 0.9, 1962, 0.6, 0, ":135 :5040", 1206, 1160),
    l(0, 7, "Discord.exe", "7 processus", "App", 0.5, 1204, 0.0, 1, "", 136, 11872),
    l(0, 5, "steamwebhelper.exe", "5 processus", "Fond", 0.2, 1088, 0.0, 0, "", 154, 9340),
    l(0, 1, "node.exe", "npm run dev · C:\\Dev\\Launcher", "Fantôme", 0.0, 132, 0.0, 0, "", 11, 18432),
    l(1, 0, "node.exe", "vite --port 5173", "Fantôme", 0.0, 612, 0.0, 0, ":5173 :24678", 23, 18520),
    l(1, 0, "esbuild.exe", "--service=0.21.5", "Fantôme", 0.0, 94, 0.0, 0, "", 7, 18604),
    l(1, 0, "conhost.exe", "Hôte de la fenêtre de console", "Fond", 0.0, 8, 0.0, 0, "", 4, 18448),
    l(0, 0, "VBCSCompiler.exe", "compilateur C# · inactif 38 min", "Fantôme", 0.0, 702, 0.0, 0, "", 19, 20116),
    l(0, 4, "Spotify.exe", "4 processus", "Fond", 0.3, 512, 0.0, 0, ":57621", 92, 7712),
    l(0, 0, "claude.exe", "Claude Code · C:\\Dev\\socle", "App", 1.4, 386, 0.1, 0, "", 26, 21980),
    l(0, 0, "MsMpEng.exe", "Antivirus Microsoft Defender", "Système", 1.2, 268, 2.4, 0, "", 61, 4388),
    l(0, 0, "explorer.exe", "Explorateur Windows", "App", 0.2, 214, 0.0, 0, "", 118, 6604),
    l(0, 0, "dwm.exe", "Gestionnaire de fenêtres", "Système", 0.8, 182, 0.0, 3, "", 24, 1532),
    l(0, 0, "OneDrive.exe", "Microsoft OneDrive", "Fond", 0.0, 164, 0.0, 0, "", 46, 10208),
    l(0, 0, "Widgets.exe", "aucune fenêtre", "Fantôme", 0.0, 142, 0.0, 0, "", 22, 12644),
    l(0, 0, "SearchHost.exe", "Recherche Windows", "Système", 0.0, 118, 0.0, 0, "", 39, 9960),
    l(0, 0, "Vigie.exe", "", "App", 0.6, 35, 0.0, 0, "", 9, 23408),
];

fn mo(v: u32) -> String {
    if v >= 1000 { format!("{} {:03} Mo", v / 1000, v % 1000) } else { format!("{v} Mo") }
}

fn virgule(v: f32, dec: usize) -> String {
    format!("{v:.dec$}").replace('.', ",")
}

fn vigie_releve(ui: &mut Ui, e: &mut Etat) {
    let p = *e.hab.palette();
    let s = ui.max_rect();
    let dx = 940.0; // début du volet de détails
    let barre = 44.0;
    let bas = s.bottom() - 24.0;
    ui.painter().rect_filled(s, cr(0.0), p.bg);

    // --- barre d'outils (chrome) ---
    let tb = Rect::from_min_max(s.min, pos2(s.right(), barre));
    ui.painter().rect_filled(tb, cr(0.0), p.chrome);
    hl(ui, s.left(), s.right(), barre - 0.5, p.border);
    icone(ui, pos2(24.0, 22.0), 18.0, Icon::Shield, p.accent);
    texte(ui, pos2(40.0, 22.0), Align2::LEFT_CENTER, "Vigie", fb(15.0), p.text);
    let mut x = 116.0;
    for (i, (t, n)) in [("Processus", ""), ("Chasseur", "6,8 Go"), ("Performances", ""), ("Démarrage", "")].iter().enumerate() {
        let actif = i == 0;
        let g = galley(ui, t, if actif { fb(13.0) } else { f(13.0) }, if actif { p.text } else { p.muted });
        let w = g.size().x;
        ui.painter().galley(pos2(x, 22.0 - g.size().y / 2.0), g, p.text);
        let mut fin = x + w;
        if !n.is_empty() {
            let r = texte(ui, pos2(fin + 6.0, 22.5), Align2::LEFT_CENTER, n, f(11.5), p.live);
            fin = r.right();
        }
        if actif {
            ui.painter().rect_filled(Rect::from_min_max(pos2(x, barre - 3.0), pos2(x + w, barre - 1.0)), cr(0.0), p.accent);
        }
        x = fin + 22.0;
    }
    let sr = Rect::from_min_max(pos2(540.0, 9.0), pos2(880.0, 35.0));
    ui.painter().rect(sr, cr(6.0), p.bg, Stroke::new(1.0, p.border), StrokeKind::Inside);
    icone(ui, pos2(sr.left() + 15.0, sr.center().y), 14.0, Icon::Search, p.muted);
    texte(ui, pos2(sr.left() + 30.0, sr.center().y), Align2::LEFT_CENTER, "Rechercher — nom, PID, :port", f(12.5), p.muted);
    texte(ui, pos2(sr.right() - 10.0, sr.center().y), Align2::RIGHT_CENTER, "Ctrl+F", f(11.0), p.muted);
    texte(ui, pos2(912.0, 22.0), Align2::LEFT_CENTER, "Arbre", fb(12.5), p.text);
    texte(ui, pos2(956.0, 22.0), Align2::LEFT_CENTER, "Liste", f(12.5), p.muted);
    texte(ui, pos2(996.0, 22.0), Align2::LEFT_CENTER, "Ctrl+T", f(11.0), p.muted);
    let jeu = Rect::from_min_max(pos2(1072.0, 9.0), pos2(1232.0, 35.0));
    ui.painter().rect_filled(jeu, cr(6.0), p.accent);
    icone(ui, pos2(jeu.left() + 15.0, jeu.center().y), 15.0, Icon::Gamepad, p.on_accent);
    texte(ui, pos2(jeu.left() + 30.0, jeu.center().y), Align2::LEFT_CENTER, "Avant de jouer", fb(12.5), p.on_accent);
    texte(ui, pos2(jeu.right() - 9.0, jeu.center().y), Align2::RIGHT_CENTER, "Ctrl+G", f(10.5), p.on_accent.gamma_multiply(0.75));
    icone(ui, pos2(1256.0, 22.0), 18.0, Icon::More, p.muted);

    // --- bandeau de quatre courbes (60 s, échelles écrites) ---
    let bh = 96.0;
    let cw = dx / 4.0;
    let cpu = serie(3, 60, 22.0, 9.0, 4.0, 100.0);
    let ram: Vec<f32> = (0..60).map(|i| 30.6 + 0.8 * (i as f32 / 59.0) + ((i as f32) * 0.4).sin() * 0.08).collect();
    let gpu = serie(7, 60, 4.0, 2.0, 0.0, 100.0);
    let disque: Vec<f32> = serie(11, 60, 2.0, 2.5, 0.0, 50.0).iter().enumerate().map(|(i, v)| if i == 21 { 34.0 } else if i == 22 { 18.0 } else if i == 47 { 12.0 } else { *v }).collect();
    let cellules: [(&str, &str, &str, &[f32], f32, &str); 4] = [
        ("Processeur", "23 %", "16 cœurs logiques · 4,62 GHz", &cpu, 100.0, "100 %"),
        ("Mémoire", "31,4 Go", "sur 47,8 · engagée 38,2 · cache 9,2", &ram, 47.8, "47,8 Go"),
        ("GPU", "4 %", "RTX 4070 · VRAM 2,1 / 12 Go", &gpu, 100.0, "100 %"),
        ("Disque", "3,1 Mo/s", "lect. 2,4 · écr. 0,7 · réseau ↓ 1,2", &disque, 50.0, "50 Mo/s"),
    ];
    for (k, (t, v, sub, data, max, haut)) in cellules.iter().enumerate() {
        let x0 = k as f32 * cw + 14.0;
        let x1 = (k + 1) as f32 * cw - 14.0;
        texte(ui, pos2(x0, barre + 16.0), Align2::LEFT_CENTER, t, fb(12.0), p.text);
        texte(ui, pos2(x1, barre + 16.0), Align2::RIGHT_CENTER, v, fb(15.0), p.text);
        texte(ui, pos2(x0, barre + 33.0), Align2::LEFT_CENTER, sub, f(11.0), p.muted);
        let gr = Rect::from_min_max(pos2(x0, barre + 46.0), pos2(x1, barre + bh - 10.0));
        grille(ui, gr, &p, haut);
        aire(ui, gr, data, *max, p.accent);
        if k > 0 {
            vl(ui, k as f32 * cw, barre + 8.0, barre + bh - 8.0, p.border);
        }
    }
    let ty = barre + bh;
    hl(ui, s.left(), dx, ty - 0.5, p.border);

    // --- table ---
    let hh = 24.0;
    let rh = 24.0;
    ui.painter().rect_filled(Rect::from_min_max(pos2(0.0, ty), pos2(dx, ty + hh)), cr(0.0), p.side);
    hl(ui, 0.0, dx, ty + hh - 0.5, p.border);
    // colonnes : (titre, bord droit si aligné à droite / gauche sinon, à droite ?)
    let (c_nom, c_stat, c_cpu, c_mem, c_dsk, c_gpu, c_port, c_thr, c_pid) = (12.0, 298.0, 438.0, 532.0, 604.0, 652.0, 672.0, 818.0, 926.0);
    let hy = ty + hh / 2.0;
    let entete = |s: &str, x: f32, droite: bool, tri: bool| {
        let c = if tri { p.text } else { p.muted };
        let font = if tri { fb(11.5) } else { f(11.5) };
        if droite {
            let r = texte(ui, pos2(x, hy), Align2::RIGHT_CENTER, s, font, c);
            if tri {
                icone(ui, pos2(r.left() - 8.0, hy), 10.0, Icon::ArrowDown, p.accent);
            }
        } else {
            texte(ui, pos2(x, hy), Align2::LEFT_CENTER, s, font, c);
        }
    };
    entete("Nom", c_nom + 18.0, false, false);
    entete("Statut", c_stat, false, false);
    entete("Processeur", c_cpu, true, false);
    entete("Mémoire", c_mem, true, true);
    entete("Disque", c_dsk, true, false);
    entete("GPU", c_gpu, true, false);
    entete("Ports", c_port, false, false);
    entete("Threads", c_thr, true, false);
    entete("PID", c_pid, true, false);

    let sel = 10;
    let mut y = ty + hh;
    for (i, r) in LIGNES.iter().enumerate() {
        if y + rh > bas {
            break;
        }
        let rr = Rect::from_min_max(pos2(0.0, y), pos2(dx, y + rh));
        zone(ui, Id::unique("va-l").with(i), rr, i == sel, &p, 0.0);
        if i == sel {
            ui.painter().rect_filled(Rect::from_min_max(rr.min, pos2(3.0, rr.bottom())), cr(0.0), p.accent);
        }
        let cy = rr.center().y;
        // cellules teintées selon la charge (processeur, mémoire)
        let teinte = |x0: f32, x1: f32, v: f32| {
            if v > 0.02 {
                let a = 0.05 + 0.40 * v.clamp(0.0, 1.0);
                ui.painter().rect_filled(Rect::from_min_max(pos2(x0, y + 1.0), pos2(x1, y + rh - 1.0)), cr(0.0), p.accent.gamma_multiply(a));
            }
        };
        teinte(c_cpu - 64.0, c_cpu + 6.0, r.cpu / 12.0);
        let tot = if r.kids == 1 { r.mo } else { r.mo };
        teinte(c_mem - 84.0, c_mem + 6.0, tot as f32 / 3500.0);
        // nom (arbre)
        let ix = c_nom + r.niv as f32 * 16.0;
        if r.kids == 1 {
            icone(ui, pos2(ix + 5.0, cy), 12.0, Icon::ChevronDown, p.muted);
        } else if r.kids > 1 {
            icone(ui, pos2(ix + 5.0, cy), 12.0, Icon::ChevronRight, p.muted);
        }
        exe(ui, pos2(ix + 22.0, cy), r.nom, &p);
        let nr = texte(ui, pos2(ix + 35.0, cy), Align2::LEFT_CENTER, r.nom, if i == sel { fb(12.5) } else { f(12.5) }, p.text);
        if !r.desc.is_empty() {
            let g = socle::ui::trunc(ui, r.desc, f(11.5), p.muted, (c_stat - 14.0 - nr.right() - 8.0).max(10.0));
            ui.painter().galley(pos2(nr.right() + 8.0, cy - g.size().y / 2.0), g, p.muted);
        }
        let sc = match r.statut {
            "Fantôme" => p.live,
            "App" => p.text,
            _ => p.muted,
        };
        texte(ui, pos2(c_stat, cy), Align2::LEFT_CENTER, r.statut, f(12.0), sc);
        let num = |x: f32, s: &str, c: Color32| {
            texte(ui, pos2(x, cy), Align2::RIGHT_CENTER, s, f(12.0), c);
        };
        num(c_cpu, &format!("{} %", virgule(r.cpu, 1)), if r.cpu > 0.0 { p.text } else { p.muted });
        num(c_mem, &mo(r.mo), p.text);
        num(c_dsk, &if r.disque > 0.0 { format!("{} Mo/s", virgule(r.disque, 1)) } else { "—".into() }, if r.disque > 0.0 { p.text } else { p.muted });
        num(c_gpu, &if r.gpu > 0 { format!("{} %", r.gpu) } else { "—".into() }, if r.gpu > 0 { p.text } else { p.muted });
        texte(ui, pos2(c_port, cy), Align2::LEFT_CENTER, r.ports, mono(11.5), p.text);
        num(c_thr, &r.threads.to_string(), p.muted);
        texte(ui, pos2(c_pid, cy), Align2::RIGHT_CENTER, &r.pid.to_string(), mono(11.5), p.muted);
        hl(ui, 0.0, dx, y + rh - 0.5, p.border.gamma_multiply(0.45));
        y += rh;
    }

    // --- volet de détails ---
    let d = Rect::from_min_max(pos2(dx, barre), pos2(s.right(), bas));
    ui.painter().rect_filled(d, cr(0.0), p.side);
    vl(ui, dx + 0.5, barre, bas, p.border);
    let (x0, x1) = (dx + 18.0, s.right() - 18.0);
    let mut y = barre + 24.0;
    texte(ui, pos2(x0, y), Align2::LEFT_CENTER, "node.exe", fb(20.0), p.text);
    texte(ui, pos2(x1, y + 1.0), Align2::RIGHT_CENTER, "Fantôme · sûr", fb(12.0), p.live);
    y += 24.0;
    texte(ui, pos2(x0, y), Align2::LEFT_CENTER, "Node.js JavaScript Runtime · 22.11.0", f(12.0), p.muted);
    y += 18.0;
    texte(ui, pos2(x0, y), Align2::LEFT_CENTER, "npm run dev · C:\\Dev\\Launcher · 4 processus", f(12.0), p.text);
    y += 18.0;
    hl(ui, x0, x1, y, p.border);
    y += 18.0;
    texte(ui, pos2(x0, y), Align2::LEFT_CENTER, "POURQUOI FANTÔME", fb(10.5), p.muted);
    y += 19.0;
    for t in ["Serveur de dev : écoute sur :5173 depuis 3 h 12 min", "Processeur à 0,0 % depuis 47 min", "Terminal parent fermé (pwsh.exe 17960) : orphelin"] {
        ui.painter().circle_filled(pos2(x0 + 3.0, y), 2.0, p.muted);
        texte(ui, pos2(x0 + 12.0, y), Align2::LEFT_CENTER, t, f(12.0), p.text);
        y += 18.0;
    }
    y += 10.0;
    // deux courbes du processus (arbre), 120 s
    let cpu_p: Vec<f32> = (0..120).map(|i| if i < 26 { serie(5, 120, 2.2, 1.6, 0.0, 10.0)[i] } else { 0.0 }).collect();
    let mem_p: Vec<f32> = (0..120).map(|i| if i < 26 { 700.0 + i as f32 * 5.6 } else { 846.0 }).collect();
    for (t, v, data, max, haut) in [("PROCESSEUR · ARBRE · 120 s", "0,0 %", &cpu_p, 10.0, "10 %"), ("MÉMOIRE PRIVÉE · ARBRE · 120 s", "846 Mo", &mem_p, 1024.0, "1 Go")] {
        texte(ui, pos2(x0, y), Align2::LEFT_CENTER, t, fb(10.5), p.muted);
        texte(ui, pos2(x1, y), Align2::RIGHT_CENTER, v, fb(12.5), p.text);
        let gr = Rect::from_min_max(pos2(x0, y + 18.0), pos2(x1, y + 60.0));
        grille(ui, gr, &p, haut);
        aire(ui, gr, data, max, p.accent);
        y += 80.0;
    }
    // fiche
    for (k, v) in [
        ("PID", "18432 · créé à 14:06:51"),
        ("Parent", "pwsh.exe (17960), fermé"),
        ("Lancé", "il y a 3 h 12 min"),
        ("Ports TCP", "5173 (vite), 24678 (HMR)"),
        ("Threads", "11 · arbre : 45"),
        ("E/S", "lecture 0 o/s · écriture 0 o/s"),
        ("Priorité", "Normale"),
    ] {
        texte(ui, pos2(x0, y), Align2::LEFT_CENTER, k, f(12.0), p.muted);
        texte(ui, pos2(x0 + 86.0, y), Align2::LEFT_CENTER, v, f(12.0), p.text);
        y += 19.0;
    }
    y += 6.0;
    texte(ui, pos2(x0, y), Align2::LEFT_CENTER, "LIGNE DE COMMANDE", fb(10.5), p.muted);
    y += 10.0;
    let g = ui.painter().layout("\"C:\\Program Files\\nodejs\\node.exe\" C:\\Dev\\Launcher\\node_modules\\vite\\bin\\vite.js --port 5173".into(), mono(11.0), p.text, x1 - x0 - 16.0);
    let cb = Rect::from_min_size(pos2(x0, y), vec2(x1 - x0, g.size().y + 12.0));
    ui.painter().rect(cb, cr(4.0), p.code, Stroke::new(1.0, p.border), StrokeKind::Inside);
    ui.painter().galley(pos2(x0 + 8.0, y + 6.0), g, p.text);
    y = cb.bottom() + 14.0;
    // actions
    let tr = Rect::from_min_max(pos2(x0, y), pos2(x1, y + 30.0));
    ui.painter().rect(tr, cr(5.0), p.del_bg, Stroke::new(1.0, p.del.gamma_multiply(0.6)), StrokeKind::Inside);
    texte(ui, pos2(tr.left() + 12.0, tr.center().y), Align2::LEFT_CENTER, "Terminer l’arborescence · 846 Mo", fb(12.5), p.del);
    texte(ui, pos2(tr.right() - 10.0, tr.center().y), Align2::RIGHT_CENTER, "Maj+Suppr", f(11.0), p.del);
    y = tr.bottom() + 4.0;
    for (i, (t, k)) in [("Suspendre", "Espace"), ("Mettre en veille (vider sa RAM)", ""), ("Ouvrir http://localhost:5173", ""), ("Ouvrir l’emplacement", "Ctrl+E")].iter().enumerate() {
        let r = Rect::from_min_max(pos2(x0, y), pos2(x1, y + 25.0));
        zone(ui, Id::unique("va-a").with(i), r, false, &p, 4.0);
        texte(ui, pos2(r.left() + 12.0, r.center().y), Align2::LEFT_CENTER, t, f(12.5), p.text);
        texte(ui, pos2(r.right() - 10.0, r.center().y), Align2::RIGHT_CENTER, k, f(11.0), p.muted);
        y += 25.0;
    }

    // --- barre d'état ---
    let st = Rect::from_min_max(pos2(0.0, bas), s.max);
    ui.painter().rect_filled(st, cr(0.0), p.chrome);
    hl(ui, 0.0, s.right(), bas + 0.5, p.border);
    texte(ui, pos2(12.0, st.center().y), Align2::LEFT_CENTER, "372 processus · 4 906 threads · tri : mémoire, arbre entier", f(11.5), p.muted);
    texte(ui, pos2(430.0, st.center().y), Align2::LEFT_CENTER, "6 fantômes sûrs · 3,5 Go à récupérer (Ctrl+2)", f(11.5), p.live);
    texte(ui, pos2(s.right() - 12.0, st.center().y), Align2::RIGHT_CENTER, "Plan : Performances optimales · sans admin · mesure 9 ms · image 4 ms", f(11.5), p.muted);
}

// ---------------------------------------------------------------------------------------------
// VIGIE B — « Chasse » : la question avant la liste. Ce qui tourne pour rien, combien ça pèse
// sur 47,8 Go, et si le prochain jeu passe. Une barre de mémoire à l'échelle, les coupables
// groupés avec leur raison, le mode jeu expliqué étape par étape, le journal de la semaine.
// Deux surfaces de verre sur le fond d'écran, tout le reste en aplats et filets.
// ---------------------------------------------------------------------------------------------

fn vigie_chasse(ui: &mut Ui, e: &mut Etat) {
    let p = *e.hab.palette();
    let s = ui.max_rect();
    let m = Rect::from_min_max(s.min + vec2(20.0, 20.0), pos2(852.0, s.bottom() - 20.0));
    let rp = Rect::from_min_max(pos2(868.0, s.top() + 20.0), s.max - vec2(20.0, 20.0));
    verre(ui, e, m, 10.0);
    verre(ui, e, rp, 10.0);

    // ===== panneau principal =====
    let (x0, x1) = (m.left() + 24.0, m.right() - 24.0);
    let ny = m.top() + 26.0;
    let mut x = x0;
    for (i, t) in ["Processus", "Chasseur", "Performances", "Démarrage"].iter().enumerate() {
        let actif = i == 1;
        let g = galley(ui, t, if actif { fb(13.0) } else { f(13.0) }, if actif { p.text } else { p.muted });
        let w = g.size().x;
        ui.painter().galley(pos2(x, ny - g.size().y / 2.0), g, p.text);
        if actif {
            ui.painter().rect_filled(Rect::from_min_max(pos2(x, ny + 14.0), pos2(x + w, ny + 16.0)), cr(0.0), p.accent);
        }
        x += w + 24.0;
    }
    texte(ui, pos2(x1, ny), Align2::RIGHT_CENTER, "Ctrl+K", f(11.5), p.muted);
    icone(ui, pos2(x1 - 52.0, ny), 15.0, Icon::Search, p.muted);
    hl(ui, m.left(), m.right(), ny + 16.0, p.border);

    // chiffre principal
    let gy = m.top() + 92.0;
    let r = texte(ui, pos2(x0, gy), Align2::LEFT_CENTER, "6,8 Go", fd(42.0), p.text);
    texte(ui, pos2(r.right() + 18.0, gy - 10.0), Align2::LEFT_CENTER, "récupérables sans fermer une seule fenêtre", f(16.0), p.text);
    texte(ui, pos2(r.right() + 18.0, gy + 13.0), Align2::LEFT_CENTER, "3,5 Go sûrs déjà cochés · le reste est à décider : WSL et Teams", f(12.5), p.muted);

    // barre de la mémoire physique, à l'échelle
    let by = m.top() + 146.0;
    texte(ui, pos2(x0, by), Align2::LEFT_CENTER, "MÉMOIRE PHYSIQUE", fb(10.5), p.muted);
    texte(ui, pos2(x1, by), Align2::RIGHT_CENTER, "47,8 Go · 31,4 utilisés · 9,2 en cache · 7,2 libres", f(11.5), p.muted);
    let bar = Rect::from_min_max(pos2(x0, by + 12.0), pos2(x1, by + 34.0));
    let tot = 47.8;
    let segs = [
        ("Tes apps", 18.9, p.text.gamma_multiply(0.62)),
        ("Windows et services", 5.7, p.text.gamma_multiply(0.36)),
        ("Fantômes", 6.8, p.accent),
        ("En veille (cache)", 9.2, p.text.gamma_multiply(0.14)),
        ("Libre", 7.2, Color32::TRANSPARENT),
    ];
    let mut bx = bar.left();
    for (_, v, c) in segs.iter() {
        let w = bar.width() * v / tot;
        ui.painter().rect_filled(Rect::from_min_max(pos2(bx, bar.top()), pos2(bx + w, bar.bottom())), cr(0.0), *c);
        bx += w;
    }
    ui.painter().rect_stroke(bar, cr(0.0), Stroke::new(1.0, p.border), StrokeKind::Outside);
    for g in [0.0, 8.0, 16.0, 24.0, 32.0, 40.0] {
        let tx = bar.left() + bar.width() * g / tot;
        vl(ui, tx, bar.bottom() + 1.0, bar.bottom() + 5.0, p.muted);
        texte(ui, pos2(tx, bar.bottom() + 7.0), if g == 0.0 { Align2::LEFT_TOP } else { Align2::CENTER_TOP }, &format!("{g:.0}"), f(10.0), p.muted);
    }
    vl(ui, bar.right(), bar.bottom() + 1.0, bar.bottom() + 5.0, p.muted);
    texte(ui, pos2(bar.right(), bar.bottom() + 7.0), Align2::RIGHT_TOP, "47,8 Go", f(10.0), p.muted);
    let mut lx = x0;
    let ly = bar.bottom() + 34.0;
    for (t, v, c) in segs.iter() {
        let sq = Rect::from_min_size(pos2(lx, ly - 5.0), vec2(10.0, 10.0));
        ui.painter().rect_filled(sq, cr(2.0), *c);
        ui.painter().rect_stroke(sq, cr(2.0), Stroke::new(1.0, p.border), StrokeKind::Inside);
        let a = texte(ui, pos2(lx + 16.0, ly), Align2::LEFT_CENTER, t, f(12.0), p.text);
        let b = texte(ui, pos2(a.right() + 6.0, ly), Align2::LEFT_CENTER, &format!("{} Go", virgule(*v as f32, 1)), fb(12.0), p.text);
        lx = b.right() + 22.0;
    }
    let mut y = ly + 22.0;
    hl(ui, m.left(), m.right(), y, p.border);
    y += 4.0;

    // coupables groupés
    struct C {
        on: bool,
        nom: &'static str,
        raison: &'static str,
        mo: u32,
        sur: bool,
    }
    let groupes: [(&str, &[C]); 4] = [
        ("SERVEURS DE DEV OUBLIÉS", &[
            C { on: true, nom: "npm run dev — C:\\Dev\\Launcher", raison: "node.exe ×2, esbuild, conhost · écoute :5173 · inactif 47 min · terminal fermé", mo: 846, sur: true },
            C { on: true, nom: "python -m http.server 8000 — C:\\Dev\\penombre", raison: "python.exe · écoute :8000 · inactif depuis 2 h 05", mo: 212, sur: true },
        ]),
        ("DÉMONS DE BUILD", &[
            C { on: true, nom: "VBCSCompiler.exe", raison: "serveur du compilateur C# · inactif 38 min · se relance au prochain build", mo: 702, sur: true },
            C { on: true, nom: "MSBuild.exe ×3", raison: "nœuds réutilisables (/nodeReuse) · inactifs depuis 38 min", mo: 486, sur: true },
        ]),
        ("APPS SANS FENÊTRE", &[
            C { on: true, nom: "Adobe en arrière-plan ×4", raison: "CCXProcess, AdobeCollabSync, Adobe Desktop Service · aucune fenêtre Adobe", mo: 1184, sur: true },
            C { on: true, nom: "Widgets.exe", raison: "Widgets Windows · aucun panneau ouvert", mo: 142, sur: true },
            C { on: false, nom: "ms-teams.exe ×4", raison: "dernière fenêtre fermée il y a 3 h · reçoit encore les appels", mo: 618, sur: false },
        ]),
        ("MACHINE VIRTUELLE", &[C { on: false, nom: "WSL — vmmemWSL", raison: "aucune distribution active depuis 1 h 20 · sera arrêtée par wsl --shutdown", mo: 2816, sur: false }]),
    ];
    let mut k = 0;
    for (gi, (titre, items)) in groupes.iter().enumerate() {
        if gi > 0 {
            y += 6.0;
        }
        let somme: u32 = items.iter().map(|c| c.mo).sum();
        texte(ui, pos2(x0, y + 14.0), Align2::LEFT_CENTER, titre, fb(10.5), p.muted);
        texte(ui, pos2(x1 - 112.0, y + 14.0), Align2::RIGHT_CENTER, &mo(somme), f(11.0), p.muted);
        y += 26.0;
        for c in items.iter() {
            let rr = Rect::from_min_max(pos2(m.left() + 8.0, y), pos2(m.right() - 8.0, y + 42.0));
            let resp = zone(ui, Id::unique("vb-c").with(k), rr, false, &p, 6.0);
            case(ui, pos2(x0 + 7.0, y + 15.0), c.on, &p);
            texte(ui, pos2(x0 + 28.0, y + 15.0), Align2::LEFT_CENTER, c.nom, fb(13.0), p.text);
            let g = socle::ui::trunc(ui, c.raison, f(11.5), p.muted, x1 - 140.0 - (x0 + 28.0));
            ui.painter().galley(pos2(x0 + 28.0, y + 30.0 - g.size().y / 2.0), g, p.muted);
            texte(ui, pos2(x1 - 112.0, y + 15.0), Align2::RIGHT_CENTER, &mo(c.mo), fb(13.0), p.text);
            texte(ui, pos2(x1 - 112.0, y + 30.0), Align2::RIGHT_CENTER, if c.sur { "sûr" } else { "à décider" }, f(11.0), if c.sur { p.accent } else { p.muted });
            if resp.hovered() {
                texte(ui, pos2(x1, y + 15.0), Align2::RIGHT_CENTER, "Toujours ignorer", f(11.5), p.text);
                texte(ui, pos2(x1, y + 30.0), Align2::RIGHT_CENTER, "Détail", f(11.5), p.muted);
            }
            y += 42.0;
            k += 1;
        }
    }

    // barre d'action
    let ay = m.bottom() - 52.0;
    hl(ui, m.left(), m.right(), ay, p.border);
    let bt = Rect::from_min_size(pos2(x0, ay + 12.0), vec2(232.0, 30.0));
    ui.painter().rect_filled(bt, cr(6.0), p.accent);
    icone(ui, pos2(bt.left() + 17.0, bt.center().y), 15.0, Icon::Broom, p.on_accent);
    texte(ui, pos2(bt.left() + 33.0, bt.center().y), Align2::LEFT_CENTER, "Nettoyer la sélection · 3,5 Go", fb(12.5), p.on_accent);
    texte(ui, pos2(bt.right() + 16.0, bt.center().y), Align2::LEFT_CENTER, "6 cochés sur 8 · chaque cible part avec ses descendants", f(12.0), p.muted);
    texte(ui, pos2(x1, bt.center().y), Align2::RIGHT_CENTER, "Tout cocher", f(12.0), p.text);

    // ===== panneau de droite : avant de jouer =====
    let (x0, x1) = (rp.left() + 22.0, rp.right() - 22.0);
    let mut y = rp.top() + 26.0;
    texte(ui, pos2(x0, y), Align2::LEFT_CENTER, "AVANT DE JOUER", fb(10.5), p.muted);
    texte(ui, pos2(x1, y), Align2::RIGHT_CENTER, "Ctrl+G", f(11.5), p.muted);
    y += 28.0;
    texte(ui, pos2(x0, y), Align2::LEFT_CENTER, "Cyberpunk 2077", fb(20.0), p.text);
    y += 22.0;
    texte(ui, pos2(x0, y), Align2::LEFT_CENTER, "dernier jeu lancé · Steam · pic mesuré le 6 déc. : 14,2 Go", f(12.0), p.muted);
    y += 26.0;
    // trois barres sur une même échelle 0–24 Go
    let echelle = 24.0;
    let w = x1 - x0;
    let besoin = 15.6;
    let haut_barres = y;
    for (t, v, c) in [("Besoin : pic + 10 % de marge", besoin, p.text.gamma_multiply(0.55)), ("Disponible maintenant", 12.9, p.live), ("Disponible après nettoyage des sûrs", 16.4, p.accent)] {
        texte(ui, pos2(x0, y), Align2::LEFT_CENTER, t, f(12.0), p.text);
        texte(ui, pos2(x1, y), Align2::RIGHT_CENTER, &format!("{} Go", virgule(v, 1)), fb(12.5), p.text);
        let b = Rect::from_min_size(pos2(x0, y + 10.0), vec2(w, 9.0));
        ui.painter().rect_filled(b, cr(0.0), p.text.gamma_multiply(0.07));
        ui.painter().rect_filled(Rect::from_min_size(b.min, vec2(w * v / echelle, 9.0)), cr(0.0), c);
        y += 38.0;
    }
    let bxn = x0 + w * besoin / echelle;
    ui.painter().add(Shape::dashed_line(&[pos2(bxn, haut_barres + 6.0), pos2(bxn, y - 14.0)], Stroke::new(1.0, p.text), 3.0, 3.0));
    let ay = y - 12.0;
    hl(ui, x0, x1, ay, p.border);
    for g in [0.0, 8.0, 16.0, 24.0] {
        let tx = x0 + w * g / echelle;
        vl(ui, tx, ay, ay + 4.0, p.muted);
        let al = if g == 0.0 { Align2::LEFT_TOP } else if g == 24.0 { Align2::RIGHT_TOP } else { Align2::CENTER_TOP };
        texte(ui, pos2(tx, ay + 6.0), al, &if g == 24.0 { "24 Go".to_string() } else { format!("{g:.0}") }, f(10.0), p.muted);
    }
    y += 22.0;
    texte(ui, pos2(x0, y), Align2::LEFT_CENTER, "Il te manque 2,7 Go.", fb(15.0), p.live);
    y += 20.0;
    texte(ui, pos2(x0, y), Align2::LEFT_CENTER, "Après nettoyage : ça passe, avec 0,8 Go de marge.", f(12.5), p.text);
    y += 20.0;
    hl(ui, x0, x1, y, p.border);
    y += 18.0;
    texte(ui, pos2(x0, y), Align2::LEFT_CENTER, "CE QUE FAIT LE MODE JEU", fb(10.5), p.muted);
    y += 12.0;
    for (n, t, sub, actif) in [
        ("1", "Chasser les fantômes sûrs", "6 cibles · 3,5 Go", true),
        ("2", "Mettre en veille les apps en fond", "Spotify, OneDrive, Notion · jusqu’à 1,1 Go · rien n’est fermé", true),
        ("3", "Vider la mémoire en veille", "9,2 Go de cache · sauté : demande l’admin", false),
        ("4", "Plan d’alimentation", "Performances optimales : déjà au maximum", false),
    ] {
        let c = if actif { p.text } else { p.muted };
        texte(ui, pos2(x0, y + 12.0), Align2::LEFT_CENTER, n, mono(12.0), p.muted);
        texte(ui, pos2(x0 + 18.0, y + 12.0), Align2::LEFT_CENTER, t, f(13.0), c);
        let g = socle::ui::trunc(ui, sub, f(11.5), p.muted, w - 18.0);
        ui.painter().galley(pos2(x0 + 18.0, y + 28.0 - g.size().y / 2.0), g, p.muted);
        y += 40.0;
    }
    y += 6.0;
    let bt = Rect::from_min_size(pos2(x0, y), vec2(w, 34.0));
    ui.painter().rect_filled(bt, cr(6.0), p.accent);
    icone(ui, pos2(bt.left() + 18.0, bt.center().y), 16.0, Icon::Gamepad, p.on_accent);
    texte(ui, pos2(bt.left() + 36.0, bt.center().y), Align2::LEFT_CENTER, "Lancer le mode jeu", fb(13.5), p.on_accent);
    texte(ui, pos2(bt.right() - 12.0, bt.center().y), Align2::RIGHT_CENTER, "Ctrl+G", f(11.5), p.on_accent.gamma_multiply(0.75));
    y = bt.bottom() + 14.0;
    texte(ui, pos2(x0, y), Align2::LEFT_CENTER, "« Quitter » restaure le plan et réveille les apps.", f(11.5), p.muted);
    y += 18.0;
    hl(ui, x0, x1, y, p.border);
    y += 18.0;
    // journal de la semaine
    texte(ui, pos2(x0, y), Align2::LEFT_CENTER, "RÉCUPÉRÉ · 7 DERNIERS JOURS", fb(10.5), p.muted);
    texte(ui, pos2(x1, y), Align2::RIGHT_CENTER, "28,4 Go", fb(12.5), p.text);
    let jours = [("sam", 4.2), ("dim", 0.0), ("lun", 6.1), ("mar", 2.3), ("mer", 8.4), ("jeu", 5.0), ("ven", 2.4)];
    let g = Rect::from_min_max(pos2(x0 + 26.0, y + 16.0), pos2(x1, rp.bottom() - 58.0));
    for (v, t) in [(0.0, "0"), (5.0, "5"), (10.0, "10 Go")] {
        let yy = g.bottom() - g.height() * v / 10.0;
        hl(ui, g.left(), g.right(), yy, if v == 0.0 { p.border } else { p.border.gamma_multiply(0.5) });
        texte(ui, pos2(g.left() - 6.0, yy), Align2::RIGHT_CENTER, t, f(9.5), p.muted);
    }
    let pas = g.width() / 7.0;
    for (i, (j, v)) in jours.iter().enumerate() {
        let cx = g.left() + pas * (i as f32 + 0.5);
        let h = g.height() * v / 10.0;
        let c = if i == 6 { p.accent } else { p.text.gamma_multiply(0.4) };
        if *v > 0.0 {
            ui.painter().rect_filled(Rect::from_min_max(pos2(cx - pas * 0.28, g.bottom() - h), pos2(cx + pas * 0.28, g.bottom())), cr(0.0), c);
            texte(ui, pos2(cx, g.bottom() - h - 2.0), Align2::CENTER_BOTTOM, &virgule(*v, 1), f(9.5), p.muted);
        }
        texte(ui, pos2(cx, g.bottom() + 4.0), Align2::CENTER_TOP, j, f(10.5), if i == 6 { p.text } else { p.muted });
    }
    texte(ui, pos2(x0, rp.bottom() - 18.0), Align2::LEFT_CENTER, "Coupable n°1 : vmmemWSL — 11,3 Go en 4 fois", f(12.0), p.muted);
}
