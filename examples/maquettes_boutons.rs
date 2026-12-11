//! Planche des boutons du socle (`socle::ui::bouton`) : sombre et clair, sur fond d'image net,
//! verre par défaut à gauche, verre invisible (teinte 0, flou 0) à droite.
//! `cargo run --release --example maquettes_boutons --features "habillage testmode" -- tout C:\\Dev\\maquettes`
#![allow(dead_code, unused_imports)]
include!("commun/maquettes.rs");

use socle::ui::bouton::{self, Etat as EtatB, Genre};

fn catalogue() -> Vec<Maquette> {
    vec![Maquette {
        nom: "socle-boutons",
        appli: identite::EXPLORATEUR,
        sombre: true,
        fond: image(wall("ThemeC", "img29.jpg"), 0.0, 0.0, 0.5, [0.5, 0.5]),
        accent: ModeAccent::Appli,
        survol: None,
        dessin: planche,
    }]
}

fn main() {
    lancer(catalogue)
}

/// Texte détouré (lisible sans fond).
fn libelle(ui: &Ui, pos: Pos2, s: &str, font: FontId, c: Color32, sombre: bool) {
    let o = if sombre { Color32::from_black_alpha(120) } else { Color32::from_white_alpha(170) };
    let d = 1.0 / ui.ctx().pixels_per_point();
    for v in [vec2(-d, 0.0), vec2(d, 0.0), vec2(0.0, -d), vec2(0.0, d), vec2(-d, -d), vec2(d, -d), vec2(-d, d), vec2(d, d)] {
        texte(ui, pos + v, Align2::LEFT_TOP, s, font.clone(), o);
    }
    texte(ui, pos, Align2::LEFT_TOP, s, font, c);
}

fn planche(ui: &mut Ui, e: &mut Etat) {
    let p = *e.hab.palette();
    let sombre = e.hab.sombre();
    let ecran = ui.max_rect();
    let mi = ecran.center().x;
    // gauche : panneau de verre par défaut ; droite : rien (verre invisible)
    let gauche = Rect::from_min_max(pos2(ecran.left() + 20.0, ecran.top() + 24.0), pos2(mi - 8.0, ecran.bottom() - 24.0));
    verre(ui, e, gauche, 16.0);
    let droite = Rect::from_min_max(pos2(mi + 8.0, ecran.top() + 24.0), pos2(ecran.right() - 20.0, ecran.bottom() - 24.0));
    let p_invisible = p;
    for (zone_r, invisible, titre) in [(gauche, false, "Verre par défaut"), (droite, true, "Teinte 0 · flou 0")] {
        let x0 = zone_r.left() + 24.0;
        let mut y = zone_r.top() + 26.0;
        libelle(ui, pos2(x0, y), titre, fb(17.0), p.text, sombre);
        y += 44.0;
        let etats: [(&str, EtatB); 5] = [
            ("normal", EtatB::default()),
            ("survol", EtatB { survol: true, ..Default::default() }),
            ("pressé", EtatB { survol: true, presse: true, ..Default::default() }),
            ("actif", EtatB { actif: true, ..Default::default() }),
            ("désactivé", EtatB { desactive: true, ..Default::default() }),
        ];
        let col = 98.0;
        for (i, (n, _)) in etats.iter().enumerate() {
            libelle(ui, pos2(x0 + 92.0 + i as f32 * col, y), n, f(12.0), p.muted, sombre);
        }
        y += 26.0;
        let lignes: [(&str, Genre, &str, Option<Icon>); 4] = [
            ("Principal", Genre::Principal, "Ouvrir", None),
            ("Secondaire", Genre::Secondaire, "Annuler", None),
            ("Avec icône", Genre::Secondaire, "Copier", Some(Icon::Copy)),
            ("Icône", Genre::Icone, "", Some(Icon::Settings)),
        ];
        for (nom, genre, t, ic) in lignes {
            libelle(ui, pos2(x0, y + 8.0), nom, f(13.0), p.muted, sombre);
            for (i, (_, st)) in etats.iter().enumerate() {
                let w = if genre == Genre::Icone { bouton::HAUTEUR } else { 86.0 };
                let r = Rect::from_min_size(pos2(x0 + 92.0 + i as f32 * col, y), vec2(w, bouton::HAUTEUR));
                bouton::peindre(ui, r, genre, *st, invisible, t, ic, &p_invisible);
            }
            y += 54.0;
        }
        // exemples d'usage réel
        y += 14.0;
        libelle(ui, pos2(x0, y), "En situation", fb(14.0), p.text, sombre);
        y += 32.0;
        let mut x = x0;
        for (genre, t, ic, st) in [
            (Genre::Icone, "", Some(Icon::ArrowLeft), EtatB::default()),
            (Genre::Icone, "", Some(Icon::ArrowRight), EtatB { desactive: true, ..Default::default() }),
            (Genre::Icone, "", Some(Icon::ArrowUp), EtatB::default()),
            (Genre::Secondaire, "Grille", Some(Icon::Grid), EtatB { actif: true, ..Default::default() }),
            (Genre::Secondaire, "Liste", Some(Icon::ListView), EtatB::default()),
            (Genre::Icone, "", Some(Icon::Search), EtatB::default()),
        ] {
            let w = if genre == Genre::Icone { bouton::HAUTEUR } else { 92.0 };
            bouton::peindre(ui, Rect::from_min_size(pos2(x, y), vec2(w, bouton::HAUTEUR)), genre, st, invisible, t, ic, &p);
            x += w + if genre == Genre::Icone { 6.0 } else { 4.0 };
        }
        y += 56.0;
        let r_ann = Rect::from_min_size(pos2(x0, y), vec2(104.0, 36.0));
        bouton::peindre(ui, r_ann, Genre::Secondaire, EtatB::default(), invisible, "Annuler", None, &p);
        let r_ok = Rect::from_min_size(pos2(x0 + 116.0, y), vec2(220.0, 36.0));
        bouton::peindre(ui, r_ok, Genre::Principal, EtatB { focus: true, ..Default::default() }, invisible, "Mettre en fond ici", Some(Icon::Image), &p);
        libelle(ui, pos2(x0 + 352.0, y + 10.0), "focus clavier", f(12.0), p.muted, sombre);
    }
}
