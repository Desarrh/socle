//! Maquettes de la 2e vague : taches (sombre et clair). Voir examples/commun/maquettes.rs.
//! `cargo run --release --example maquettes_taches --features "habillage testmode" -- tout C:\\Dev\\maquettes`
#![allow(dead_code, unused_imports)]
include!("commun/maquettes.rs");

fn catalogue() -> Vec<Maquette> {
    vec![
        // A : le registre. Tout l'échéancier d'un coup d'œil, en tableau dense, sans image.
        Maquette {
            nom: "taches-a-registre",
            appli: identite::TACHES,
            sombre: true,
            fond: Fond::default(),
            accent: ModeAccent::Appli,
            survol: None,
            dessin: taches_registre,
        },
        // B : la journée. Une seule colonne de verre sur l'image, une tâche à la fois.
        Maquette {
            nom: "taches-b-journee",
            appli: identite::TACHES,
            sombre: true,
            fond: image(wall("ThemeC", "img28.jpg"), 0.0, 0.1, 0.55, [0.62, 0.5]),
            accent: ModeAccent::Appli,
            survol: None,
            dessin: taches_journee,
        },
    ]
}

// ---------------------------------------------------------------------------------------------
// Petits dessins propres à Tâches
// ---------------------------------------------------------------------------------------------

/// Coche ronde : vide, faite, ou compteur (arc + nombre).
fn coche(ui: &Ui, c: Pos2, rayon: f32, etat: Coche, p: &Palette) {
    match etat {
        Coche::AFaire => {
            ui.painter().circle_stroke(c, rayon, Stroke::new(1.4, p.muted));
        }
        Coche::Faite => {
            ui.painter().circle_filled(c, rayon, p.accent);
            icone(ui, c, rayon * 1.3, Icon::Check, p.on_accent);
        }
        Coche::Compteur(k, n) => {
            ui.painter().circle_stroke(c, rayon, Stroke::new(1.4, p.border));
            let frac = k as f32 / n as f32;
            let pas = (40.0 * frac).ceil() as usize + 1;
            let pts: Vec<Pos2> = (0..pas)
                .map(|i| {
                    let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * frac * i as f32 / (pas - 1) as f32;
                    c + vec2(a.cos(), a.sin()) * rayon
                })
                .collect();
            ui.painter().add(Shape::line(pts, Stroke::new(2.5, p.accent)));
            texte(ui, c, Align2::CENTER_CENTER, &k.to_string(), f(rayon * 1.05), p.text);
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Coche {
    AFaire,
    Faite,
    Compteur(u32, u32),
}

/// Texte barré (tâche terminée).
fn barre_texte(ui: &Ui, pos: Pos2, s: &str, font: FontId, c: Color32) -> Rect {
    let r = texte(ui, pos, Align2::LEFT_CENTER, s, font, c);
    ui.painter().line_segment([pos2(r.left(), r.center().y + 1.0), pos2(r.right(), r.center().y + 1.0)], Stroke::new(1.0, c));
    r
}

/// Barre de progression fine et nette (pas de bouton, pas d'arrondi exagéré).
fn jauge(ui: &Ui, r: Rect, v: f32, fond: Color32, plein: Color32) {
    ui.painter().rect_filled(r, cr(1.0), fond);
    ui.painter().rect_filled(Rect::from_min_max(r.min, pos2(r.left() + r.width() * v, r.bottom())), cr(1.0), plein);
}

fn trait_h(ui: &Ui, x0: f32, x1: f32, y: f32, c: Color32) {
    ui.painter().line_segment([pos2(x0, y), pos2(x1, y)], Stroke::new(1.0, c));
}

fn trait_v(ui: &Ui, x: f32, y0: f32, y1: f32, c: Color32) {
    ui.painter().line_segment([pos2(x, y0), pos2(x, y1)], Stroke::new(1.0, c));
}

/// Texte en morceaux colorés sur une ligne ; renvoie l'abscisse de fin.
fn morceaux(ui: &Ui, mut x: f32, y: f32, parts: &[(&str, FontId, Color32, Option<Color32>)]) -> f32 {
    for (s, font, c, fond) in parts {
        let g = galley(ui, s, font.clone(), *c);
        let r = Rect::from_min_size(pos2(x, y - g.size().y / 2.0), g.size());
        if let Some(b) = fond {
            ui.painter().rect_filled(r.expand2(vec2(1.0, 0.0)), cr(3.0), *b);
        }
        ui.painter().galley(r.min, g, *c);
        x = r.right();
    }
    x
}

// ---------------------------------------------------------------------------------------------
// A : le registre
// ---------------------------------------------------------------------------------------------

fn taches_registre(ui: &mut Ui, e: &mut Etat) {
    let p = *e.hab.palette();
    let s = ui.max_rect();
    let ligne = p.border;

    // --- trois colonnes : listes | échéancier | détail ; barre d'état en bas
    let etat_h = 26.0;
    let rail = Rect::from_min_max(s.min, pos2(s.left() + 212.0, s.bottom() - etat_h));
    let detail = Rect::from_min_max(pos2(s.right() - 330.0, s.top()), pos2(s.right(), s.bottom() - etat_h));
    let main = Rect::from_min_max(pos2(rail.right(), s.top()), pos2(detail.left(), s.bottom() - etat_h));
    let barre = Rect::from_min_max(pos2(s.left(), s.bottom() - etat_h), s.max);
    ui.painter().rect_filled(rail, cr(0.0), p.side);
    ui.painter().rect_filled(detail, cr(0.0), p.surface);
    ui.painter().rect_filled(barre, cr(0.0), p.chrome);
    trait_v(ui, rail.right(), rail.top(), rail.bottom(), ligne);
    trait_v(ui, detail.left(), detail.top(), detail.bottom(), ligne);
    trait_h(ui, s.left(), s.right(), barre.top(), ligne);

    // --- rail des listes
    let x0 = rail.left() + 16.0;
    let x1 = rail.right() - 14.0;
    let sr = Rect::from_min_max(pos2(x0 - 4.0, rail.top() + 16.0), pos2(x1 + 4.0, rail.top() + 46.0));
    ui.painter().rect(sr, cr(6.0), p.bg, Stroke::new(1.0, ligne), StrokeKind::Inside);
    icone(ui, pos2(sr.left() + 16.0, sr.center().y), 14.0, Icon::Search, p.muted);
    texte(ui, pos2(sr.left() + 32.0, sr.center().y), Align2::LEFT_CENTER, "Rechercher", f(13.0), p.muted);
    texte(ui, pos2(sr.right() - 10.0, sr.center().y), Align2::RIGHT_CENTER, "Ctrl+F", f(11.5), p.muted);
    let mut y = rail.top() + 70.0;
    let vues = [(Icon::Sun, "Ma journée", "6", "1"), (Icon::Star, "Important", "4", "2"), (Icon::Clock, "Planifié", "14", "3"), (Icon::Home, "Tâches", "23", "4")];
    for (i, (ic, n, k, _)) in vues.iter().enumerate() {
        let sel = i == 2;
        let r = Rect::from_min_max(pos2(rail.left() + 8.0, y - 15.0), pos2(rail.right() - 8.0, y + 15.0));
        if sel {
            ui.painter().rect_filled(r, cr(5.0), p.sel_bg);
            ui.painter().rect_filled(Rect::from_min_size(pos2(r.left(), r.top() + 7.0), vec2(3.0, 16.0)), cr(1.0), p.accent);
        }
        icone(ui, pos2(x0 + 6.0, y), 15.0, *ic, if sel { p.accent } else { p.muted });
        texte(ui, pos2(x0 + 24.0, y), Align2::LEFT_CENTER, n, if sel { fb(13.5) } else { f(13.5) }, p.text);
        texte(ui, pos2(x1, y), Align2::RIGHT_CENTER, k, f(12.5), p.muted);
        y += 32.0;
    }
    y += 12.0;
    texte(ui, pos2(x0, y), Align2::LEFT_CENTER, "LISTES", fb(11.0), p.muted);
    y += 26.0;
    for (n, k) in [("Courses", "7"), ("Maison", "5"), ("Travail", "6"), ("Sport", "2"), ("Administratif", "3")] {
        texte(ui, pos2(x0 + 24.0, y), Align2::LEFT_CENTER, n, f(13.5), p.text);
        ui.painter().circle_filled(pos2(x0 + 6.0, y), 2.5, p.muted);
        texte(ui, pos2(x1, y), Align2::RIGHT_CENTER, k, f(12.5), p.muted);
        y += 30.0;
    }
    y += 4.0;
    icone(ui, pos2(x0 + 6.0, y), 14.0, Icon::Plus, p.muted);
    texte(ui, pos2(x0 + 24.0, y), Align2::LEFT_CENTER, "Nouvelle liste", f(13.0), p.muted);
    texte(ui, pos2(x1, y), Align2::RIGHT_CENTER, "Ctrl+Maj+N", f(11.0), p.muted);
    // pomodoro en bas du rail : une ligne de chiffres, pas d'anneau
    let py = rail.bottom() - 70.0;
    trait_h(ui, rail.left(), rail.right(), py - 14.0, ligne);
    texte(ui, pos2(x0, py), Align2::LEFT_CENTER, "POMODORO · TRAVAIL 2/4", fb(11.0), p.muted);
    texte(ui, pos2(x0, py + 28.0), Align2::LEFT_CENTER, "18:42", fd(26.0), p.text);
    texte(ui, pos2(x1, py + 30.0), Align2::RIGHT_CENTER, "en pause", f(12.0), p.muted);
    jauge(ui, Rect::from_min_size(pos2(x0, py + 48.0), vec2(x1 - x0, 3.0)), 0.25, p.soft, p.accent);

    // --- échéancier
    let mx0 = main.left() + 28.0;
    let mx1 = main.right() - 24.0;
    texte(ui, pos2(mx0, main.top() + 40.0), Align2::LEFT_CENTER, "Planifié", fd(30.0), p.text);
    texte(ui, pos2(mx0 + 128.0, main.top() + 46.0), Align2::LEFT_CENTER, "14 tâches · 2 en retard", f(13.0), p.muted);
    texte(ui, pos2(mx1, main.top() + 46.0), Align2::RIGHT_CENTER, "vendredi 11 décembre", f(13.0), p.muted);

    // saisie naturelle, avec ce qui a été compris
    let ir = Rect::from_min_max(pos2(mx0, main.top() + 72.0), pos2(mx1, main.top() + 134.0));
    ui.painter().rect(ir, cr(6.0), p.surface, Stroke::new(1.0, p.accent), StrokeKind::Inside);
    icone(ui, pos2(ir.left() + 18.0, ir.top() + 20.0), 14.0, Icon::Plus, p.accent);
    let hl = Some(p.sel_bg);
    let fin = morceaux(
        ui,
        ir.left() + 34.0,
        ir.top() + 20.0,
        &[
            ("rendre les clés à l'agence ", f(14.5), p.text, None),
            ("lundi 9h", f(14.5), p.accent, hl),
            (" ", f(14.5), p.text, None),
            ("#maison", f(14.5), p.accent, hl),
            (" ", f(14.5), p.text, None),
            ("!", f(14.5), p.accent, hl),
        ],
    );
    ui.painter().rect_filled(Rect::from_min_size(pos2(fin + 2.0, ir.top() + 11.0), vec2(1.5, 18.0)), cr(0.0), p.text);
    texte(ui, pos2(ir.right() - 12.0, ir.top() + 20.0), Align2::RIGHT_CENTER, "Entrée", f(11.5), p.muted);
    texte(
        ui,
        pos2(ir.left() + 34.0, ir.top() + 44.0),
        Align2::LEFT_CENTER,
        "« rendre les clés à l'agence »  ·  Échéance lun. 14 déc.  ·  Rappel lun. 9:00  ·  Liste : Maison  ·  Important",
        f(12.0),
        p.muted,
    );

    // colonnes
    let c_titre = mx0 + 30.0;
    let c_liste = mx1 - 262.0;
    let c_ech = mx1 - 150.0;
    let c_rap = mx1 - 34.0;
    let mut y = ir.bottom() + 26.0;
    for (x, n, al) in [(c_titre, "TÂCHE", Align2::LEFT_CENTER), (c_liste, "LISTE", Align2::LEFT_CENTER), (c_ech, "ÉCHÉANCE", Align2::LEFT_CENTER), (c_rap, "RAPPEL", Align2::RIGHT_CENTER)] {
        texte(ui, pos2(x, y), al, n, fb(10.5), p.muted);
    }
    y += 12.0;
    trait_h(ui, mx0, mx1, y, ligne);

    struct L {
        t: &'static str,
        suite: &'static str,
        liste: &'static str,
        ech: &'static str,
        rap: &'static str,
        imp: bool,
        coche: Coche,
        retard: bool,
        sel: bool,
    }
    let l = |t, suite, liste, ech, rap, imp, coche, retard, sel| L { t, suite, liste, ech, rap, imp, coche, retard, sel };
    let groupes: [(&str, &str, Vec<L>); 5] = [
        (
            "EN RETARD",
            "2",
            vec![
                l("Renvoyer le formulaire de la CAF", "", "Administratif", "mer. 9 déc.", "", true, Coche::AFaire, true, false),
                l("Payer la cantine de décembre", "", "Maison", "jeu. 10 déc.", "", false, Coche::Faite, true, false),
            ],
        ),
        (
            "AUJOURD'HUI",
            "ven. 11",
            vec![
                l("Préparer la présentation client", "étape 2/4", "Travail", "aujourd'hui", "14:00", true, Coche::AFaire, false, true),
                l("Pompes", "chaque jour", "Sport", "aujourd'hui", "", false, Coche::Compteur(3, 8), false, false),
                l("Pain, beurre, œufs", "", "Courses", "aujourd'hui", "18:00", false, Coche::AFaire, false, false),
                l("Appeler le garage (contrôle technique)", "", "Maison", "aujourd'hui", "", false, Coche::AFaire, false, false),
            ],
        ),
        (
            "DEMAIN",
            "sam. 12",
            vec![
                l("Marché : légumes de la semaine", "", "Courses", "sam. 12 déc.", "", false, Coche::AFaire, false, false),
                l("Courir 5 km", "", "Sport", "sam. 12 déc.", "9:00", false, Coche::AFaire, false, false),
                l("Cadeau d'anniversaire pour Léa", "", "Maison", "sam. 12 déc.", "", true, Coche::AFaire, false, false),
            ],
        ),
        (
            "CETTE SEMAINE",
            "",
            vec![
                l("Relire le contrat de bail", "note", "Administratif", "lun. 14 déc.", "", false, Coche::AFaire, false, false),
                l("Revue de code : module des rappels", "", "Travail", "mar. 15 déc.", "10:00", false, Coche::AFaire, false, false),
                l("Vider le grenier", "3/5 étapes", "Maison", "jeu. 17 déc.", "", false, Coche::AFaire, false, false),
            ],
        ),
        (
            "PLUS TARD",
            "",
            vec![
                l("Déclarer les frais de garde", "", "Administratif", "8 janv.", "", false, Coche::AFaire, false, false),
                l("Réserver le train pour Lyon", "", "Maison", "18 janv.", "", false, Coche::AFaire, false, false),
            ],
        ),
    ];
    let rh = 29.0;
    for (g, sous, lignes) in &groupes {
        y += 20.0;
        let r = texte(ui, pos2(mx0, y), Align2::LEFT_CENTER, g, fb(11.0), if *g == "EN RETARD" { p.accent } else { p.text });
        if !sous.is_empty() {
            texte(ui, pos2(r.right() + 8.0, y), Align2::LEFT_CENTER, sous, f(11.5), p.muted);
        }
        y += 12.0;
        for t in lignes {
            let row = Rect::from_min_max(pos2(mx0 - 8.0, y), pos2(mx1 + 8.0, y + rh));
            if row.bottom() > main.bottom() - 4.0 {
                break;
            }
            if t.sel {
                ui.painter().rect_filled(row, cr(4.0), p.sel_bg);
            }
            let cy = row.center().y;
            coche(ui, pos2(mx0 + 9.0, cy), 8.0, t.coche, &p);
            let fait = t.coche == Coche::Faite;
            let tr = if fait { barre_texte(ui, pos2(c_titre, cy), t.t, f(13.5), p.muted) } else { texte(ui, pos2(c_titre, cy), Align2::LEFT_CENTER, t.t, if t.sel { fb(13.5) } else { f(13.5) }, p.text) };
            if !t.suite.is_empty() {
                texte(ui, pos2(tr.right() + 10.0, cy + 1.0), Align2::LEFT_CENTER, t.suite, f(11.5), p.muted);
            }
            if fait {
                // la tâche cochée reste 5 s en place avec « Annuler »
                texte(ui, pos2(c_liste - 14.0, cy), Align2::RIGHT_CENTER, "Annuler 4", fb(12.0), p.accent);
            }
            texte(ui, pos2(c_liste, cy), Align2::LEFT_CENTER, t.liste, f(12.5), p.muted);
            let ce = if t.retard && !fait { p.accent } else if t.ech == "aujourd'hui" { p.text } else { p.muted };
            texte(ui, pos2(c_ech, cy), Align2::LEFT_CENTER, t.ech, if t.retard && !fait { fb(12.5) } else { f(12.5) }, ce);
            if !t.rap.is_empty() {
                texte(ui, pos2(c_rap, cy), Align2::RIGHT_CENTER, t.rap, f(12.5), p.text);
            }
            icone(ui, pos2(mx1 - 6.0, cy), 13.0, Icon::Star, if t.imp { p.accent } else { p.border });
            y += rh;
            trait_h(ui, mx0, mx1, y, p.soft);
        }
    }

    // --- détail de la tâche choisie
    let dx0 = detail.left() + 22.0;
    let dx1 = detail.right() - 22.0;
    let mut y = detail.top() + 30.0;
    coche(ui, pos2(dx0 + 9.0, y + 2.0), 9.0, Coche::AFaire, &p);
    let g = ui.painter().layout("Préparer la présentation client".into(), fb(18.0), p.text, dx1 - dx0 - 54.0);
    let gh = g.size().y;
    ui.painter().galley(pos2(dx0 + 28.0, y - 10.0), g, p.text);
    icone(ui, pos2(dx1 - 4.0, y + 2.0), 16.0, Icon::Star, p.accent);
    y += gh + 4.0;
    texte(ui, pos2(dx0 + 28.0, y), Align2::LEFT_CENTER, "Travail · créée le 7 déc.", f(12.0), p.muted);
    y += 30.0;
    texte(ui, pos2(dx0, y), Align2::LEFT_CENTER, "ÉTAPES", fb(11.0), p.muted);
    texte(ui, pos2(dx1, y), Align2::RIGHT_CENTER, "1/4", f(12.0), p.muted);
    y += 12.0;
    jauge(ui, Rect::from_min_size(pos2(dx0, y), vec2(dx1 - dx0, 3.0)), 0.25, p.soft, p.accent);
    y += 22.0;
    coche(ui, pos2(dx0 + 7.0, y), 7.0, Coche::Faite, &p);
    barre_texte(ui, pos2(dx0 + 24.0, y), "Récupérer les chiffres du T4", f(13.0), p.muted);
    y += 28.0;
    coche(ui, pos2(dx0 + 7.0, y), 7.0, Coche::AFaire, &p);
    texte(ui, pos2(dx0 + 24.0, y), Align2::LEFT_CENTER, "Graphiques des ventes", f(13.0), p.text);
    y += 26.0;
    texte(ui, pos2(dx0 + 24.0, y), Align2::LEFT_CENTER, "+ 2 étapes à débloquer — voir", f(12.0), p.muted);
    y += 24.0;
    texte(ui, pos2(dx0 + 24.0, y), Align2::LEFT_CENTER, "Ajouter une étape", f(12.5), p.accent);
    y += 22.0;
    trait_h(ui, dx0, dx1, y, ligne);
    // propriétés en tableau clé / valeur
    for (k, v, raccourci, fort) in [
        ("Échéance", "aujourd'hui, ven. 11 déc.", "Ctrl+T", true),
        ("Rappel", "aujourd'hui 14:00", "", false),
        ("Ma journée", "oui", "Ctrl+D", false),
        ("Compteur", "aucun", "", false),
        ("Pomodoro", "50 min passées", "Ctrl+P", false),
    ] {
        y += 22.0;
        texte(ui, pos2(dx0, y), Align2::LEFT_CENTER, k, f(12.5), p.muted);
        texte(ui, pos2(dx0 + 92.0, y), Align2::LEFT_CENTER, v, if fort { fb(13.0) } else { f(13.0) }, p.text);
        if !raccourci.is_empty() {
            texte(ui, pos2(dx1, y), Align2::RIGHT_CENTER, raccourci, f(11.0), p.muted);
        }
        y += 20.0;
        trait_h(ui, dx0, dx1, y, p.soft);
    }
    y += 26.0;
    texte(ui, pos2(dx0, y), Align2::LEFT_CENTER, "NOTE", fb(11.0), p.muted);
    y += 12.0;
    let g = ui.painter().layout("Salle 3B, 15 diapositives au plus. Les chiffres de novembre en annexe ; envoyer le PDF à l'équipe la veille.".into(), f(13.0), p.text, dx1 - dx0);
    ui.painter().galley(pos2(dx0, y), g, p.text);
    let by = detail.bottom() - 22.0;
    trait_h(ui, detail.left(), detail.right(), by - 20.0, ligne);
    icone(ui, pos2(dx0 + 6.0, by), 14.0, Icon::Trash, p.muted);
    texte(ui, pos2(dx0 + 22.0, by), Align2::LEFT_CENTER, "Supprimer", f(12.5), p.muted);
    texte(ui, pos2(dx1, by), Align2::RIGHT_CENTER, "Suppr", f(11.0), p.muted);

    // --- barre d'état
    let cy = barre.center().y;
    texte(ui, pos2(barre.left() + 16.0, cy), Align2::LEFT_CENTER, "Ajoutée depuis le Lanceur il y a 3 min : « Pain, beurre, œufs ce soir 18h #courses »", f(12.0), p.muted);
    texte(ui, pos2(barre.right() - 16.0, cy), Align2::RIGHT_CENTER, "Espace cocher · Ctrl+Z annuler · Ctrl+K commandes · F1 aide", f(12.0), p.muted);
}

// ---------------------------------------------------------------------------------------------
// B : la journée
// ---------------------------------------------------------------------------------------------

fn taches_journee(ui: &mut Ui, e: &mut Etat) {
    let p = *e.hab.palette();
    let s = ui.max_rect();
    // une seule surface : la colonne du jour, posée à gauche ; l'image garde le reste
    let col = Rect::from_min_max(pos2(s.left() + 36.0, s.top() + 32.0), pos2(s.left() + 36.0 + 560.0, s.bottom() - 32.0));
    verre(ui, e, col, 14.0);
    let x0 = col.left() + 34.0;
    let x1 = col.right() - 34.0;
    let sep = p.border;

    // en-tête : le jour, et où on en est
    let mut y = col.top() + 50.0;
    texte(ui, pos2(x0, y), Align2::LEFT_CENTER, "Ma journée", fd(34.0), p.text);
    texte(ui, pos2(x1, y + 4.0), Align2::RIGHT_CENTER, "3 sur 8", fb(15.0), p.text);
    y += 32.0;
    texte(ui, pos2(x0, y), Align2::LEFT_CENTER, "vendredi 11 décembre", f(14.0), p.muted);
    texte(ui, pos2(x1, y), Align2::RIGHT_CENTER, "faites", f(13.0), p.muted);
    y += 16.0;
    // 8 traits : un par tâche du jour
    let n = 8;
    let w = (x1 - x0 - 4.0 * (n as f32 - 1.0)) / n as f32;
    for i in 0..n {
        let r = Rect::from_min_size(pos2(x0 + i as f32 * (w + 4.0), y), vec2(w, 3.0));
        ui.painter().rect_filled(r, cr(1.0), if i < 3 { p.accent } else { p.soft });
    }

    // maintenant : la tâche en cours, son étape, le pomodoro
    y += 34.0;
    texte(ui, pos2(x0, y), Align2::LEFT_CENTER, "MAINTENANT", fb(11.0), p.accent);
    texte(ui, pos2(x1, y), Align2::RIGHT_CENTER, "Travail · rappel 14:00", f(12.0), p.muted);
    y += 28.0;
    texte(ui, pos2(x0, y), Align2::LEFT_CENTER, "Préparer la présentation client", fb(21.0), p.text);
    y += 30.0;
    morceaux(ui, x0, y, &[("Étape 2 sur 4  ", f(14.0), p.muted, None), ("Graphiques des ventes", f(14.0), p.text, None)]);
    y += 50.0;
    let r = texte(ui, pos2(x0 - 2.0, y), Align2::LEFT_CENTER, "18:42", fd(52.0), p.text);
    let bx = r.right() + 22.0;
    texte(ui, pos2(bx, y - 12.0), Align2::LEFT_CENTER, "Travail 2/4 · 25 min", f(13.0), p.muted);
    jauge(ui, Rect::from_min_size(pos2(bx, y + 2.0), vec2(x1 - bx, 3.0)), 0.25, p.soft, p.accent);
    morceaux(
        ui,
        bx,
        y + 22.0,
        &[
            ("Pause", fb(13.0), p.accent, None),
            ("  Espace", f(12.0), p.muted, None),
            ("      Passer", f(13.0), p.text, None),
            ("      Étape faite", f(13.0), p.text, None),
            ("  Ctrl+Entrée", f(12.0), p.muted, None),
        ],
    );
    y += 44.0;
    trait_h(ui, x0, x1, y, sep);

    // la suite de la journée
    y += 22.0;
    texte(ui, pos2(x0, y), Align2::LEFT_CENTER, "ENSUITE", fb(11.0), p.muted);
    y += 8.0;
    let rh = 38.0;
    let suite: [(&str, &str, &str, Coche, bool); 5] = [
        ("Renvoyer le formulaire de la CAF", "Administratif", "en retard depuis mer.", Coche::AFaire, true),
        ("Pompes", "Sport · chaque jour", "3 sur 8", Coche::Compteur(3, 8), false),
        ("Pain, beurre, œufs", "Courses", "18:00", Coche::AFaire, false),
        ("Appeler le garage (contrôle technique)", "Maison", "", Coche::AFaire, false),
        ("Cadeau d'anniversaire pour Léa", "Maison", "demain", Coche::AFaire, false),
    ];
    for (i, (t, liste, quand, c, urgent)) in suite.iter().enumerate() {
        let cy = y + rh / 2.0;
        coche(ui, pos2(x0 + 10.0, cy), 10.0, *c, &p);
        texte(ui, pos2(x0 + 34.0, cy - 8.0), Align2::LEFT_CENTER, t, f(15.0), p.text);
        texte(ui, pos2(x0 + 34.0, cy + 10.0), Align2::LEFT_CENTER, liste, f(12.0), p.muted);
        if !quand.is_empty() {
            texte(ui, pos2(x1, cy - 8.0), Align2::RIGHT_CENTER, quand, if *urgent { fb(12.5) } else { f(12.5) }, if *urgent { p.accent } else { p.muted });
        }
        y += rh;
        if i + 1 < suite.len() {
            trait_h(ui, x0 + 34.0, x1, y, p.soft);
        }
    }
    y += 20.0;
    texte(ui, pos2(x0, y), Align2::LEFT_CENTER, "▸  Faites (3) : la cantine, la réponse à Marc, les plantes", f(12.5), p.muted);
    y += 16.0;
    trait_h(ui, x0, x1, y, sep);

    // suggestions : ce que l'appli propose pour aujourd'hui, ajoutées avec 1, 2, 3
    y += 22.0;
    texte(ui, pos2(x0, y), Align2::LEFT_CENTER, "À AJOUTER ?", fb(11.0), p.muted);
    texte(ui, pos2(x1, y), Align2::RIGHT_CENTER, "touches 1 à 3 · Ctrl+J", f(12.0), p.muted);
    y += 8.0;
    for (k, t, pourquoi) in [("1", "Relire le contrat de bail", "échéance lundi"), ("2", "Vider le grenier", "oubliée depuis 12 jours"), ("3", "Réserver le train pour Lyon", "ajoutée hier")] {
        y += 25.0;
        texte(ui, pos2(x0 + 10.0, y), Align2::CENTER_CENTER, k, fb(13.0), p.accent);
        texte(ui, pos2(x0 + 34.0, y), Align2::LEFT_CENTER, t, f(13.5), p.text);
        texte(ui, pos2(x1, y), Align2::RIGHT_CENTER, pourquoi, f(12.0), p.muted);
    }

    // saisie au pied de la colonne
    let ir = Rect::from_min_max(pos2(x0 - 10.0, col.bottom() - 58.0), pos2(x1 + 10.0, col.bottom() - 22.0));
    ui.painter().rect(ir, cr(8.0), p.soft, Stroke::new(1.0, sep), StrokeKind::Inside);
    icone(ui, pos2(ir.left() + 20.0, ir.center().y), 14.0, Icon::Plus, p.accent);
    texte(ui, pos2(ir.left() + 38.0, ir.center().y), Align2::LEFT_CENTER, "Ajouter à Ma journée   (ex. : appeler Paul ce soir 19h)", f(13.5), p.muted);
    texte(ui, pos2(ir.right() - 12.0, ir.center().y), Align2::RIGHT_CENTER, "Ctrl+N", f(11.5), p.muted);
}

fn main() {
    lancer(catalogue)
}
