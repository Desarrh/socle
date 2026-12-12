//! Maquettes d'habillage : de vrais prototypes egui + socle (fond d'image, verre, accent,
//! identité, micro-interactions), rendus par la même boucle que les applis (winit + rendu CPU),
//! dans une **fenêtre de test invisible** (règle n° 0) et capturés par `PrintWindow`.
//!
//! `cargo run --release --example maquettes --features "habillage testmode" -- tout <dossier>`
//! `cargo run --release --example maquettes --features "habillage testmode" -- <nom> <fichier.png>`
//!
//! Chaque maquette mesure aussi : première image, fond prêt, coût de `composer` et du rendu,
//! et le CPU consommé pendant 2 s de repos après la capture (attendu : 0).
//! Images : fonds fournis avec Windows (`C:\Windows\Web\Wallpaper`), aucune photo personnelle.

use egui::{Align2, Color32, Context, CornerRadius, FontId, Id, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, TextureHandle, Ui, pos2, vec2};
use egui_software_backend::{BufferMutRef, ColorFieldOrder, EguiSoftwareRender};
use socle::icons::{self, Icon};
use socle::theme::fond::{Cadrage, Fond, Source};
use socle::theme::identite::{self, Identite};
use socle::theme::{self, Apparence, Habillage, ModeAccent, Palette, anim, hex};
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{Window, WindowId};

const W: u32 = 1600;
const H: u32 = 1000;
const PPP: f32 = 1.25;

fn wall(dossier: &str, f: &str) -> PathBuf {
    let windir = std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    windir.join(r"Web\Wallpaper").join(dossier).join(f)
}

// ---------------------------------------------------------------------------------------------
// Catalogue
// ---------------------------------------------------------------------------------------------

struct Maquette {
    nom: &'static str,
    appli: Identite,
    sombre: bool,
    fond: Fond,
    accent: ModeAccent,
    /// Pointeur simulé **dans egui** (pas de souris Windows) pour montrer un survol.
    survol: Option<Pos2>,
    dessin: fn(&mut Ui, &mut Etat),
}

fn image(p: PathBuf, flou: f32, voile: f32, verre: f32, ancre: [f32; 2]) -> Fond {
    Fond { source: Source::Image { chemin: p }, flou, voile, verre, exact: false, flou_verre: 1.0, cadrage: Cadrage::Remplir, ancre }
}

fn catalogue() -> Vec<Maquette> {
    vec![
        Maquette {
            nom: "explorateur-a-verre",
            appli: identite::EXPLORATEUR,
            sombre: false,
            fond: image(wall("ThemeC", "img29.jpg"), 0.12, 0.08, 0.4, [0.5, 0.5]),
            accent: ModeAccent::Appli,
            survol: Some(pos2(560.0, 230.0)),
            dessin: explorateur_verre,
        },
        Maquette {
            nom: "explorateur-b-atelier",
            appli: identite::EXPLORATEUR,
            sombre: true,
            fond: image(degrade_atelier(), 0.0, 0.0, 0.6, [0.5, 0.5]),
            accent: ModeAccent::Appli,
            survol: Some(pos2(560.0, 262.0)),
            dessin: explorateur_atelier,
        },
        Maquette {
            nom: "lanceur-a-barre",
            appli: identite::LANCEUR,
            sombre: true,
            fond: image(wall("Windows", "img19.jpg"), 0.0, 0.0, 0.5, [0.5, 0.5]),
            accent: ModeAccent::Appli,
            survol: None,
            dessin: lanceur_barre,
        },
        Maquette {
            nom: "lanceur-b-accueil",
            appli: identite::LANCEUR,
            sombre: true,
            fond: image(wall("ThemeB", "img25.jpg"), 0.55, 0.45, 0.5, [0.6, 0.4]),
            accent: ModeAccent::Image,
            survol: Some(pos2(468.0, 400.0)),
            dessin: lanceur_accueil,
        },
        Maquette {
            nom: "memoire-a-fil",
            appli: identite::MEMOIRE,
            sombre: true,
            fond: Fond::default(),
            accent: ModeAccent::Appli,
            survol: Some(pos2(700.0, 300.0)),
            dessin: memoire_fil,
        },
        Maquette {
            nom: "memoire-b-verre",
            appli: identite::MEMOIRE,
            sombre: false,
            fond: image(wall("ThemeD", "img34.jpg"), 0.35, 0.12, 0.62, [0.5, 0.6]),
            accent: ModeAccent::Image,
            survol: Some(pos2(220.0, 330.0)),
            dessin: memoire_verre,
        },
        Maquette {
            nom: "centre-a-cockpit",
            appli: identite::CENTRE,
            sombre: true,
            fond: image(wall("ThemeA", "img20.jpg"), 0.25, 0.2, 0.5, [0.5, 0.75]),
            accent: ModeAccent::Image,
            survol: Some(pos2(560.0, 200.0)),
            dessin: centre_cockpit,
        },
        Maquette {
            nom: "centre-b-bento",
            appli: identite::CENTRE,
            sombre: true,
            fond: image(wall("ThemeC", "img30.jpg"), 0.08, 0.18, 0.42, [0.5, 0.5]),
            accent: ModeAccent::Image,
            survol: Some(pos2(905.0, 236.0)),
            dessin: centre_bento,
        },
        Maquette {
            nom: "lecteur-a-cinema",
            appli: identite::LECTEUR,
            sombre: true,
            fond: image(wall("ThemeB", "img26.jpg"), 0.85, 0.12, 0.45, [0.5, 0.5]),
            accent: ModeAccent::Image,
            survol: Some(pos2(640.0, 724.0)),
            dessin: lecteur_cinema,
        },
        Maquette {
            nom: "lecteur-a-cinema-lecture",
            appli: identite::LECTEUR,
            sombre: true,
            fond: image(wall("ThemeB", "img26.jpg"), 0.85, 0.12, 0.45, [0.5, 0.5]),
            accent: ModeAccent::Image,
            survol: None,
            dessin: lecteur_cinema_lecture,
        },
        Maquette {
            nom: "lecteur-b-atelier",
            appli: identite::LECTEUR,
            sombre: false,
            fond: image(wall("ThemeD", "img33.jpg"), 0.3, 0.1, 0.55, [0.5, 0.5]),
            accent: ModeAccent::Appli,
            survol: Some(pos2(1030.0, 262.0)),
            dessin: lecteur_atelier,
        },
        Maquette {
            nom: "socle-apparence",
            appli: identite::EXPLORATEUR,
            sombre: true,
            fond: image(wall("ThemeA", "img23.jpg"), 0.45, 0.2, 0.5, [0.5, 0.6]),
            accent: ModeAccent::Image,
            survol: None,
            dessin: apparence,
        },
        Maquette {
            nom: "socle-apparence-perso",
            appli: identite::EXPLORATEUR,
            sombre: true,
            fond: image(wall("ThemeA", "img23.jpg"), 0.45, 0.2, 0.5, [0.5, 0.6]),
            accent: ModeAccent::Image,
            survol: None,
            dessin: apparence_perso,
        },
        Maquette {
            nom: "socle-apparence-couleurs-sombre",
            appli: identite::EXPLORATEUR,
            sombre: true,
            fond: Fond::default(),
            accent: ModeAccent::Appli,
            survol: None,
            dessin: apparence,
        },
        Maquette {
            nom: "socle-apparence-couleurs-clair",
            appli: identite::EXPLORATEUR,
            sombre: true,
            fond: Fond::default(),
            accent: ModeAccent::Appli,
            survol: None,
            dessin: apparence,
        },
    ]
}

// ---------------------------------------------------------------------------------------------
// LECTEUR A — « Cinéma » : le média plein cadre, halo de l'image autour, commandes en verre
// flottantes qui disparaissent pendant la lecture, « À suivre » = fichiers voisins du dossier
// ---------------------------------------------------------------------------------------------

fn lecteur_cinema(ui: &mut Ui, e: &mut Etat) {
    lecteur_cinema_etat(ui, e, true);
}

fn lecteur_cinema_lecture(ui: &mut Ui, e: &mut Etat) {
    lecteur_cinema_etat(ui, e, false);
}

fn lecteur_cinema_etat(ui: &mut Ui, e: &mut Etat, commandes: bool) {
    let p = *e.hab.palette();
    let s = ui.max_rect();
    let blanc = |a: f32| Color32::WHITE.gamma_multiply(a);
    // l'image de la vidéo, 16:9, centrée ; le fond flou de la même image la prolonge (halo)
    let fw = s.width() - 120.0;
    let frame = Rect::from_center_size(s.center() - vec2(0.0, 10.0), vec2(fw, fw * 9.0 / 16.0));
    ombre(ui, frame, 6.0, 60, 0, Color32::BLACK.gamma_multiply(0.6));
    match &e.video {
        Some(t) => {
            let ta = t.size_vec2().x / t.size_vec2().y;
            let h = ta / (16.0 / 9.0);
            let uv = Rect::from_min_max(pos2(0.0, 0.5 - h / 2.0), pos2(1.0, 0.5 + h / 2.0));
            egui::Image::new((t.id(), frame.size())).uv(uv).corner_radius(cr(6.0)).paint_at(ui, frame);
        }
        None => miniature(ui, e, 6, frame, 6.0),
    }
    if !commandes {
        // pendant la lecture : plus rien que l'image, une ligne de progression et ses repères
        let y = s.bottom() - 3.0;
        ui.painter().rect_filled(Rect::from_min_max(pos2(s.left(), y), pos2(s.right(), s.bottom())), cr(0.0), blanc(0.12));
        ui.painter().rect_filled(Rect::from_min_max(pos2(s.left(), y), pos2(s.left() + s.width() * 0.33, s.bottom())), cr(0.0), p.accent);
        for (k, c) in [(0.18, p.live), (0.41, p.live), (0.52, p.accent), (0.77, p.live)] {
            ui.painter().rect_filled(Rect::from_center_size(pos2(s.left() + s.width() * k, y + 1.5), vec2(3.0, 3.0)), cr(0.0), c);
        }
        texte(ui, pos2(s.right() - 24.0, s.bottom() - 22.0), Align2::RIGHT_CENTER, "04:12 / 12:48", f(12.0), blanc(0.45));
        return;
    }
    // haut gauche : retour + titre
    let tl = Rect::from_min_size(s.min + vec2(24.0, 22.0), vec2(430.0, 52.0));
    verre(ui, e, tl, 26.0);
    ui.painter().circle_filled(pos2(tl.left() + 26.0, tl.center().y), 17.0, p.soft);
    icone(ui, pos2(tl.left() + 26.0, tl.center().y), 16.0, Icon::ArrowLeft, p.text);
    texte(ui, pos2(tl.left() + 54.0, tl.center().y - 9.0), Align2::LEFT_CENTER, "tournage-vague-cuivre.mp4", fb(14.5), p.text);
    texte(ui, pos2(tl.left() + 54.0, tl.center().y + 11.0), Align2::LEFT_CENTER, "1920 × 1080 · H.264 · 60 i/s · Vidéos", f(12.0), p.muted);
    // haut droite : actions rapides
    let mut x = s.right() - 24.0;
    for (ic, tip) in [(Icon::Fullscreen, "F"), (Icon::Subs, "V"), (Icon::Command, "Ctrl K")].iter() {
        let r = Rect::from_min_size(pos2(x - 52.0, s.top() + 22.0), vec2(52.0, 52.0));
        verre(ui, e, r, 26.0);
        icone(ui, r.center() - vec2(0.0, 5.0), 18.0, *ic, p.text);
        texte(ui, pos2(r.center().x, r.bottom() - 11.0), Align2::CENTER_CENTER, tip, f(9.5), p.muted);
        x = r.left() - 10.0;
    }
    // à droite : à suivre (fichiers voisins du dossier, PgSuiv)
    let pl = Rect::from_min_size(pos2(s.right() - 24.0 - 270.0, s.top() + 92.0), vec2(270.0, 420.0));
    verre(ui, e, pl, 20.0);
    texte(ui, pos2(pl.left() + 18.0, pl.top() + 22.0), Align2::LEFT_CENTER, "À SUIVRE · Vidéos", fb(11.0), p.muted);
    texte(ui, pos2(pl.right() - 16.0, pl.top() + 22.0), Align2::RIGHT_CENTER, "PgSuiv", f(11.0), p.muted);
    let items = [("tournage-vague-cuivre.mp4", "12:48", 6usize, true), ("ruban-feu-ralenti.mp4", "03:20", 5, false), ("bulles-macro.mov", "01:05", 7, false), ("lac-timelapse.mp4", "08:42", 1, false), ("dunes-drone.mkv", "21:16", 3, false)];
    let mut y = pl.top() + 42.0;
    for (i, (n, d, img, cur)) in items.iter().enumerate() {
        let r = Rect::from_min_size(pos2(pl.left() + 8.0, y), vec2(pl.width() - 16.0, 70.0));
        zone(ui, Id::unique("lc-pl").with(i), r, *cur, &p, 12.0);
        let th = Rect::from_min_size(pos2(r.left() + 8.0, r.top() + 8.0), vec2(96.0, 54.0));
        miniature(ui, e, *img, th, 8.0);
        pastille(ui, Rect::from_min_size(pos2(th.right() - 40.0, th.bottom() - 18.0), vec2(36.0, 15.0)), Color32::BLACK.gamma_multiply(0.7), d, f(10.0), Color32::WHITE);
        if *cur {
            icone(ui, th.center(), 20.0, Icon::Play, Color32::WHITE);
        }
        let g = socle::ui::trunc(ui, n, if *cur { fb(13.0) } else { f(13.0) }, p.text, r.width() - 124.0);
        ui.painter().galley(pos2(th.right() + 10.0, r.top() + 14.0), g, p.text);
        texte(ui, pos2(th.right() + 10.0, r.top() + 44.0), Align2::LEFT_CENTER, if *cur { "en cours · 33 %" } else { "à côté dans le dossier" }, f(11.5), if *cur { p.accent } else { p.muted });
        y += 74.0;
    }
    // bas : capsule de commandes
    let cap = Rect::from_center_size(pos2(s.center().x, s.bottom() - 96.0), vec2(1000.0, 148.0));
    ombre(ui, cap, 28.0, 40, 12, Color32::BLACK.gamma_multiply(0.45));
    verre(ui, e, cap, 28.0);
    texte(ui, pos2(cap.left() + 26.0, cap.top() + 24.0), Align2::LEFT_CENTER, "04:12", fb(15.0), p.text);
    texte(ui, pos2(cap.left() + 74.0, cap.top() + 24.0), Align2::LEFT_CENTER, "/ 12:48", f(13.0), p.muted);
    pastille(ui, Rect::from_min_size(pos2(cap.left() + 150.0, cap.top() + 13.0), vec2(250.0, 22.0)), p.accent.gamma_multiply(0.2), "Réplique trouvée : « on y va » · 3 / 7", f(11.5), p.text);
    texte(ui, pos2(cap.right() - 26.0, cap.top() + 24.0), Align2::RIGHT_CENTER, "Sélection 02:10 → 05:35 · I / O", f(12.0), hex(0xF2B84B));
    // frise de vignettes
    let fr = Rect::from_min_size(pos2(cap.left() + 22.0, cap.top() + 42.0), vec2(cap.width() - 44.0, 46.0));
    let n = 12;
    let tw = fr.width() / n as f32;
    for k in 0..n {
        let r = Rect::from_min_size(pos2(fr.left() + k as f32 * tw, fr.top()), vec2(tw - 2.0, fr.height()));
        miniature(ui, e, [6, 5, 7, 6, 4, 6, 5, 6, 7, 6, 5, 4][k], r, if k == 0 || k == n - 1 { 8.0 } else { 2.0 });
    }
    ui.painter().rect_filled(fr, cr(8.0), Color32::BLACK.gamma_multiply(0.25));
    let sel = Rect::from_min_max(pos2(fr.left() + fr.width() * 0.17, fr.top() - 2.0), pos2(fr.left() + fr.width() * 0.44, fr.bottom() + 2.0));
    ui.painter().rect_filled(sel, cr(4.0), hex(0xF2B84B).gamma_multiply(0.18));
    ui.painter().rect_stroke(sel, cr(4.0), Stroke::new(2.5, hex(0xF2B84B)), StrokeKind::Inside);
    for xk in [sel.left(), sel.right()] {
        ui.painter().rect_filled(Rect::from_center_size(pos2(xk, sel.center().y), vec2(8.0, 30.0)), cr(4.0), hex(0xF2B84B));
    }
    for (k, c) in [(0.18, p.live), (0.41, p.live), (0.52, hex(0x6FA8FF)), (0.61, hex(0x6FA8FF)), (0.77, p.live)] {
        let xk = fr.left() + fr.width() * k;
        ui.painter().circle_filled(pos2(xk, fr.top() - 7.0), 4.0, c);
    }
    let ph = fr.left() + fr.width() * 0.33;
    ui.painter().vline(ph, fr.top() - 4.0..=fr.bottom() + 4.0, Stroke::new(3.0, Color32::WHITE));
    // transport
    let ty = cap.bottom() - 30.0;
    let cx = cap.center().x;
    for (dx, ic) in [(-128.0, Icon::StepBack), (-72.0, Icon::Back10), (72.0, Icon::Fwd10), (128.0, Icon::Next)] {
        let r = Rect::from_center_size(pos2(cx + dx, ty), vec2(40.0, 40.0));
        zone(ui, Id::unique("lc-t").with(dx as i32), r, false, &p, 20.0);
        icone(ui, r.center(), 20.0, ic, p.text);
    }
    let play = Rect::from_center_size(pos2(cx, ty), vec2(52.0, 52.0));
    ombre(ui, play, 26.0, 20, 2, p.accent.gamma_multiply(0.55));
    ui.painter().circle_filled(play.center(), 26.0, p.accent);
    icone(ui, play.center(), 24.0, Icon::Pause, p.on_accent);
    pastille(ui, Rect::from_center_size(pos2(cap.left() + 52.0, ty), vec2(56.0, 28.0)), p.soft, "1,25×", fb(12.5), p.text);
    icone(ui, pos2(cap.left() + 108.0, ty), 18.0, Icon::VolumeLevel(2), p.text);
    curseur(ui, Rect::from_min_size(pos2(cap.left() + 126.0, ty - 3.0), vec2(110.0, 6.0)), 0.7, p.accent, &p);
    let mut bx = cap.right() - 22.0;
    for (t, ic, gold) in [("Convertir", Icon::Convert, false), ("Couper", Icon::Scissors, true), ("Capture", Icon::Camera, false)] {
        let g = galley(ui, t, fb(12.5), if gold { hex(0x2A1C04) } else { p.text });
        let r = Rect::from_min_size(pos2(bx - g.size().x - 46.0, ty - 16.0), vec2(g.size().x + 46.0, 32.0));
        ui.painter().rect_filled(r, cr(16.0), if gold { hex(0xF2B84B) } else { p.soft });
        icone(ui, pos2(r.left() + 18.0, r.center().y), 15.0, ic, if gold { hex(0x2A1C04) } else { p.text });
        ui.painter().galley(pos2(r.left() + 32.0, r.center().y - g.size().y / 2.0), g, p.text);
        bx = r.left() - 8.0;
    }
}

// ---------------------------------------------------------------------------------------------
// LECTEUR B — « Atelier » : clair sur fond d'image, voisins du dossier à gauche, le fichier au
// centre, conversion en un clic à droite (le cœur du lecteur : ouvrir, retoucher, convertir)
// ---------------------------------------------------------------------------------------------

fn lecteur_atelier(ui: &mut Ui, e: &mut Etat) {
    let p = *e.hab.palette();
    let s = ui.max_rect();
    let m = 14.0;
    // onglets par type de fichier
    let mut x = s.left() + m;
    let onglets = [("jardin.heic", 0x2F7D5Bu32, Icon::Image), ("facture-novembre.pdf", 0xB5462F, Icon::Pdf), ("rapport.docx", 0x2E5E9E, Icon::TextFile), ("ambiance.mp3", 0x7A4FA0, Icon::Audio)];
    for (i, (n, c, ic)) in onglets.iter().enumerate() {
        let g = galley(ui, n, if i == 0 { fb(13.0) } else { f(13.0) }, p.text);
        let r = Rect::from_min_size(pos2(x, s.top() + m), vec2(g.size().x + 74.0, 38.0));
        if i == 0 {
            verre(ui, e, r, 19.0);
            ui.painter().rect_filled(r, cr(19.0), Color32::WHITE.gamma_multiply(0.5));
        } else {
            zone(ui, Id::unique("lb-o").with(i), r, false, &p, 19.0);
        }
        let sq = Rect::from_center_size(pos2(r.left() + 22.0, r.center().y), vec2(22.0, 22.0));
        ui.painter().rect_filled(sq, cr(6.0), hex(*c));
        icone(ui, sq.center(), 14.0, *ic, Color32::WHITE);
        ui.painter().galley(pos2(r.left() + 40.0, r.center().y - g.size().y / 2.0), g, p.text);
        icone(ui, pos2(r.right() - 16.0, r.center().y), 11.0, Icon::Close, p.muted);
        x = r.right() + 6.0;
    }
    icone(ui, pos2(x + 16.0, s.top() + m + 19.0), 16.0, Icon::Plus, p.text);
    texte(ui, pos2(s.right() - m - 6.0, s.top() + m + 19.0), Align2::RIGHT_CENTER, "Ctrl+K · F1", f(12.5), p.muted);

    let top = s.top() + m + 50.0;
    // voisins du dossier
    let side = Rect::from_min_max(pos2(s.left() + m, top), pos2(s.left() + m + 236.0, s.bottom() - m - 42.0));
    verre(ui, e, side, 18.0);
    texte(ui, pos2(side.left() + 18.0, side.top() + 22.0), Align2::LEFT_CENTER, "DOSSIER · Photos du jardin", fb(10.5), p.muted);
    texte(ui, pos2(side.left() + 18.0, side.top() + 42.0), Align2::LEFT_CENTER, "PgPréc / PgSuiv · 3 sur 12", f(11.5), p.muted);
    let cw = (side.width() - 36.0) / 2.0;
    for k in 0..8 {
        let r = Rect::from_min_size(pos2(side.left() + 14.0 + (k % 2) as f32 * (cw + 8.0), side.top() + 60.0 + (k / 2) as f32 * (cw * 0.75 + 30.0)), vec2(cw, cw * 0.75));
        let resp = ui.interact(r, Id::unique("lb-v").with(k), Sense::click());
        let lift = anim::soulever(ui, &resp, 3.0);
        let r = r.translate(vec2(0.0, lift));
        miniature(ui, e, [8, 9, 12, 13, 0, 1, 2, 3][k], r, 8.0);
        if k == 2 {
            ui.painter().rect_stroke(r.expand(3.0), cr(10.0), Stroke::new(2.5, p.accent), StrokeKind::Inside);
        }
        texte(ui, pos2(r.left() + 2.0, r.bottom() + 12.0), Align2::LEFT_CENTER, ["rose.heic", "jade.heic", "jardin.heic", "pivoine.jpg", "lac.jpg", "foret.jpg", "soir.png", "dunes.webp"][k], f(11.5), if k == 2 { p.text } else { p.muted });
    }
    // panneau de droite : convertir en un clic
    let rp = Rect::from_min_max(pos2(s.right() - m - 330.0, top), pos2(s.right() - m, s.bottom() - m - 42.0));
    verre(ui, e, rp, 18.0);
    let seg = Rect::from_min_size(pos2(rp.left() + 14.0, rp.top() + 14.0), vec2(rp.width() - 28.0, 34.0));
    ui.painter().rect_filled(seg, cr(17.0), p.soft);
    let tw = seg.width() / 3.0;
    for (i, t) in ["Modifier", "Convertir", "Infos"].iter().enumerate() {
        let r = Rect::from_min_size(pos2(seg.left() + 3.0 + i as f32 * tw, seg.top() + 3.0), vec2(tw - 6.0, 28.0));
        if i == 1 {
            ui.painter().rect_filled(r, cr(14.0), Color32::WHITE.gamma_multiply(0.92));
        }
        texte(ui, r.center(), Align2::CENTER_CENTER, t, if i == 1 { fb(13.0) } else { f(13.0) }, if i == 1 { p.text } else { p.muted });
    }
    texte(ui, pos2(rp.left() + 18.0, rp.top() + 76.0), Align2::LEFT_CENTER, "Convertir en un clic", fd(19.0), p.text);
    texte(ui, pos2(rp.left() + 18.0, rp.top() + 100.0), Align2::LEFT_CENTER, "Écrit à côté : jardin (2).png · l'original ne change pas", f(11.5), p.muted);
    let formats = [("PDF", "A4"), ("PNG", "sans perte"), ("JPG", "léger"), ("WEBP", "web"), ("GIF", ""), ("ICO", "icône"), ("TIFF", ""), ("BMP", ""), ("PDF", "scanné")];
    let fw = (rp.width() - 28.0 - 16.0) / 3.0;
    for (i, (fmt, sub)) in formats.iter().enumerate() {
        let r = Rect::from_min_size(pos2(rp.left() + 14.0 + (i % 3) as f32 * (fw + 8.0), rp.top() + 122.0 + (i / 3) as f32 * 76.0), vec2(fw, 68.0));
        let resp = ui.interact(r, Id::unique("lb-f").with(i), Sense::click());
        let lift = anim::soulever(ui, &resp, 3.0);
        let r = r.translate(vec2(0.0, lift));
        let h = resp.hovered();
        if h {
            ombre(ui, r, 14.0, 14, 4, p.accent.gamma_multiply(0.35));
        }
        ui.painter().rect(r, cr(14.0), if h { p.accent } else { Color32::WHITE.gamma_multiply(0.6) }, Stroke::new(1.0, if h { p.accent } else { p.border }), StrokeKind::Inside);
        texte(ui, pos2(r.center().x, r.center().y - (if sub.is_empty() { 0.0 } else { 8.0 })), Align2::CENTER_CENTER, fmt, fd(18.0), if h { p.on_accent } else { p.text });
        if !sub.is_empty() {
            texte(ui, pos2(r.center().x, r.center().y + 15.0), Align2::CENTER_CENTER, sub, f(11.0), if h { p.on_accent } else { p.muted });
        }
    }
    let lot = Rect::from_min_size(pos2(rp.left() + 14.0, rp.top() + 360.0), vec2(rp.width() - 28.0, 64.0));
    ui.painter().rect(lot, cr(14.0), p.accent.gamma_multiply(0.1), Stroke::new(1.0, p.accent.gamma_multiply(0.5)), StrokeKind::Inside);
    icone(ui, pos2(lot.left() + 26.0, lot.center().y), 20.0, Icon::Pdf, p.accent);
    texte(ui, pos2(lot.left() + 48.0, lot.center().y - 9.0), Align2::LEFT_CENTER, "Les 12 photos → un seul PDF", fb(13.5), p.text);
    texte(ui, pos2(lot.left() + 48.0, lot.center().y + 11.0), Align2::LEFT_CENTER, "conversion par lot · A4 · document scanné", f(11.5), p.muted);
    let mut yy = lot.bottom() + 24.0;
    texte(ui, pos2(rp.left() + 18.0, yy), Align2::LEFT_CENTER, "TAILLE", fb(10.5), p.muted);
    yy += 22.0;
    texte(ui, pos2(rp.left() + 18.0, yy), Align2::LEFT_CENTER, "Largeur 1920 px", f(12.5), p.text);
    curseur(ui, Rect::from_min_size(pos2(rp.left() + 130.0, yy - 3.0), vec2(rp.width() - 150.0, 6.0)), 0.48, p.accent, &p);
    yy += 30.0;
    texte(ui, pos2(rp.left() + 18.0, yy), Align2::LEFT_CENTER, "Qualité 85", f(12.5), p.text);
    curseur(ui, Rect::from_min_size(pos2(rp.left() + 130.0, yy - 3.0), vec2(rp.width() - 150.0, 6.0)), 0.85, p.accent, &p);

    // centre : l'image, en carte, avec recadrage (règle des tiers)
    let cz = Rect::from_min_max(pos2(side.right() + 14.0, top), pos2(rp.left() - 14.0, s.bottom() - m - 42.0));
    let iw = cz.width() - 40.0;
    let ih = (iw * 0.75).min(cz.height() - 90.0);
    let iw = ih / 0.75;
    let img = Rect::from_center_size(pos2(cz.center().x, cz.top() + 10.0 + ih / 2.0), vec2(iw, ih));
    ombre(ui, img, 10.0, 34, 14, Color32::BLACK.gamma_multiply(0.25));
    miniature(ui, e, 12, img, 10.0);
    let crop = img.shrink2(vec2(iw * 0.08, ih * 0.1));
    let voile = Color32::BLACK.gamma_multiply(0.35);
    for r in [
        Rect::from_min_max(img.min, pos2(img.right(), crop.top())),
        Rect::from_min_max(pos2(img.left(), crop.bottom()), img.max),
        Rect::from_min_max(pos2(img.left(), crop.top()), pos2(crop.left(), crop.bottom())),
        Rect::from_min_max(pos2(crop.right(), crop.top()), pos2(img.right(), crop.bottom())),
    ] {
        ui.painter().rect_filled(r, cr(0.0), voile);
    }
    ui.painter().rect_stroke(crop, cr(0.0), Stroke::new(2.0, Color32::WHITE), StrokeKind::Inside);
    for k in 1..3 {
        let xk = crop.left() + crop.width() * k as f32 / 3.0;
        let yk = crop.top() + crop.height() * k as f32 / 3.0;
        ui.painter().vline(xk, crop.top()..=crop.bottom(), Stroke::new(1.0, Color32::WHITE.gamma_multiply(0.6)));
        ui.painter().hline(crop.left()..=crop.right(), yk, Stroke::new(1.0, Color32::WHITE.gamma_multiply(0.6)));
    }
    for c in [crop.left_top(), crop.right_top(), crop.left_bottom(), crop.right_bottom()] {
        ui.painter().rect_filled(Rect::from_center_size(c, vec2(12.0, 12.0)), cr(3.0), Color32::WHITE);
    }
    // outils flottants sous l'image
    let tb = Rect::from_center_size(pos2(cz.center().x, img.bottom() + 40.0), vec2(470.0, 48.0));
    verre(ui, e, tb, 24.0);
    let tools = [(Icon::RotL, false), (Icon::RotR, false), (Icon::FlipH, false), (Icon::Crop, true), (Icon::Resize, false), (Icon::Undo, false)];
    for (i, (ic, on)) in tools.iter().enumerate() {
        let c = pos2(tb.left() + 30.0 + i as f32 * 44.0, tb.center().y);
        let r = Rect::from_center_size(c, vec2(36.0, 36.0));
        if *on {
            ui.painter().rect_filled(r, cr(18.0), p.accent);
        } else {
            zone(ui, Id::unique("lb-t").with(i), r, false, &p, 18.0);
        }
        icone(ui, c, 18.0, *ic, if *on { p.on_accent } else { p.text });
    }
    pastille(ui, Rect::from_min_size(pos2(tb.right() - 176.0, tb.top() + 10.0), vec2(80.0, 28.0)), p.soft, "62 %", fb(12.5), p.text);
    let ok = Rect::from_min_size(pos2(tb.right() - 88.0, tb.top() + 8.0), vec2(80.0, 32.0));
    pastille(ui, ok, p.accent, "Rogner", fb(13.0), p.on_accent);

    // barre d'état
    let st = Rect::from_min_max(pos2(s.left() + m, s.bottom() - m - 32.0), pos2(s.right() - m, s.bottom() - m));
    verre(ui, e, st, 16.0);
    texte(ui, pos2(st.left() + 18.0, st.center().y), Align2::LEFT_CENTER, "jardin.heic · 4032 × 3024 · 3,1 Mo · HEIC (Windows)", f(12.0), p.muted);
    texte(ui, pos2(st.right() - 18.0, st.center().y), Align2::RIGHT_CENTER, "Tab vue épurée · F plein écran · Ctrl+S copie", f(12.0), p.muted);
}

/// Le vrai onglet « Apparence » du socle (`Habillage::reglages`), dans un panneau de verre.
fn apparence(ui: &mut Ui, e: &mut Etat) {
    let s = ui.max_rect();
    let r = Rect::from_center_size(s.center(), vec2(640.0, 700.0));
    verre(ui, e, r, 18.0);
    let p = *e.hab.palette();
    texte(ui, pos2(r.left() + 28.0, r.top() + 34.0), Align2::LEFT_CENTER, "Réglages · Apparence", fb(18.0), p.text);
    e.hab.vue("bureau");
    let inner = r.shrink2(vec2(28.0, 0.0)).with_min_y(r.top() + 64.0);
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
        e.hab.reglages_fond(ui);
    });
}

/// L'onglet « Apparence » complet (v0.3.0) sur deux colonnes, plus l'éditeur de raccourcis.
fn apparence_perso(ui: &mut Ui, e: &mut Etat) {
    use socle::ui::raccourcis::{Entree, Raccourci, editeur};
    let s = ui.max_rect();
    let r = Rect::from_center_size(s.center(), vec2(1220.0, 770.0));
    verre(ui, e, r, 18.0);
    let p = *e.hab.palette();
    texte(ui, pos2(r.left() + 28.0, r.top() + 30.0), Align2::LEFT_CENTER, "Réglages · Apparence", fb(18.0), p.text);
    e.hab.vue("bureau");
    let haut = r.top() + 58.0;
    let g = Rect::from_min_max(pos2(r.left() + 28.0, haut), pos2(r.center().x - 20.0, r.bottom() - 16.0));
    let d = Rect::from_min_max(pos2(r.center().x + 20.0, haut), pos2(r.right() - 28.0, r.bottom() - 16.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(g), |ui| {
        e.hab.reglages_fond(ui);
    });
    ui.scope_builder(egui::UiBuilder::new().max_rect(d), |ui| {
        e.hab.reglages_perso(ui);
        ui.add_space(14.0);
        ui.label(egui::RichText::new("Raccourcis").size(theme::taille::TITRE).strong());
        ui.add_space(4.0);
        let k = |t: &str| Raccourci::lire(t);
        let mut liste = vec![
            Entree::new("chemin", "Copier le chemin", k("Ctrl+Maj+C")),
            Entree::new("panneau", "Panneau latéral", k("Ctrl+Alt+C")),
            Entree::new("coffre", "Coffre", k("Ctrl+Maj+L")),
            Entree::new("onglet", "Nouvel onglet", k("Ctrl+T")),
        ];
        liste[3].raccourci = k("Ctrl+Maj+C");
        editeur(ui, &p, Id::unique("maquette.raccourcis"), "Explorateur", &mut liste);
    });
}

/// Fond « atelier » : dégradé sarcelle → nuit, écrit une fois dans %TEMP% (le système le
/// traite comme n'importe quelle image).
fn degrade_atelier() -> PathBuf {
    let p = std::env::temp_dir().join("socle-maquettes").join("degrade-atelier.png");
    if !p.exists() {
        std::fs::create_dir_all(p.parent().unwrap()).ok();
        let img = image::RgbImage::from_fn(1600, 1000, |x, y| {
            let (fx, fy) = (x as f32 / 1600.0, y as f32 / 1000.0);
            let a = [0x0B as f32, 0x3B as f32, 0x3A as f32];
            let b = [0x0B as f32, 0x14 as f32, 0x22 as f32];
            let c = [0x1D as f32, 0x4E as f32, 0x6B as f32];
            let t = (fx * 0.6 + fy * 0.4).clamp(0.0, 1.0);
            let glow = (1.0 - ((fx - 0.08).powi(2) + (fy - 0.05).powi(2)).sqrt() * 1.6).max(0.0);
            let l = |i: usize| (a[i] * (1.0 - t) + b[i] * t + c[i] * glow * 0.9).min(255.0) as u8;
            image::Rgb([l(0), l(1), l(2)])
        });
        img.save(&p).ok();
    }
    p
}

// ---------------------------------------------------------------------------------------------
// État commun et petits composants
// ---------------------------------------------------------------------------------------------

struct Etat {
    hab: Habillage,
    murs: Vec<(String, TextureHandle)>,
    /// Textures créées pendant l'image (gardées vivantes jusqu'au rendu).
    textures: Vec<TextureHandle>,
    /// Image « vidéo » en haute définition (Lecteur).
    video: Option<TextureHandle>,
}

fn f(size: f32) -> FontId {
    FontId::proportional(size)
}
fn fb(size: f32) -> FontId {
    FontId::new(size, theme::bold())
}
fn fd(size: f32) -> FontId {
    FontId::new(size, theme::display())
}
fn mono(size: f32) -> FontId {
    FontId::monospace(size)
}
fn cr(r: f32) -> CornerRadius {
    CornerRadius::same(r as u8)
}

/// Panneau de verre peint à la main (zone déclarée + liseré + reflet en haut).
fn verre(ui: &Ui, e: &Etat, r: Rect, rayon: f32) {
    let p = e.hab.palette();
    e.hab.marquer(ui.ctx(), r, rayon);
    if !e.hab.avec_image() {
        ui.painter().rect_filled(r, cr(rayon), e.hab.palette_base().surface);
    }
    let reflet = if e.hab.sombre() { Color32::WHITE.gamma_multiply(0.14) } else { Color32::WHITE.gamma_multiply(0.75) };
    ui.painter().rect_stroke(r, cr(rayon), Stroke::new(1.0, if e.hab.avec_image() { reflet } else { p.border }), StrokeKind::Inside);
}

/// Ombre portée douce (couleur libre : sert aussi de halo).
fn ombre(ui: &Ui, r: Rect, rayon: f32, flou: u8, dy: i8, c: Color32) {
    ui.painter().add(egui::Shadow { offset: [0, dy], blur: flou, spread: 0, color: c }.as_shape(r, cr(rayon)));
}

/// Dégradé à coins arrondis : petite texture de 64 px étirée (filtrage linéaire), mise en
/// cache dans la mémoire d'egui. Un rectangle texturé arrondi, comme une image.
fn degrade_arrondi(ui: &Ui, r: Rect, a: Color32, b: Color32, rayon: f32, horizontal: bool) {
    degrade_coins(ui, r, a, b, cr(rayon), horizontal);
}

fn degrade_coins(ui: &Ui, r: Rect, a: Color32, b: Color32, coins: CornerRadius, horizontal: bool) {
    let id = Id::unique("degrade").with((a, b, horizontal));
    let tex = ui.ctx().data(|d| d.get_temp::<TextureHandle>(id)).unwrap_or_else(|| {
        let n = 64;
        let px: Vec<Color32> = (0..n).map(|i| theme::blend(a, b, i as f32 / (n - 1) as f32)).collect();
        let size = if horizontal { [n, 1] } else { [1, n] };
        let t = ui.ctx().load_texture(format!("degrade-{a:?}-{b:?}"), egui::ColorImage::new(size, px), egui::TextureOptions::LINEAR);
        ui.ctx().data_mut(|d| d.insert_temp(id, t.clone()));
        t
    });
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    ui.painter().add(egui::epaint::RectShape::filled(r, coins, Color32::WHITE).with_texture(tex.id(), uv));
}

/// Texte posé dans un rectangle (couleur appliquée à la mise en page, pas en repli).
fn galley(ui: &Ui, s: &str, font: FontId, c: Color32) -> std::sync::Arc<egui::Galley> {
    ui.painter().layout_no_wrap(s.to_string(), font, c)
}

fn texte(ui: &Ui, pos: Pos2, al: Align2, s: &str, font: FontId, c: Color32) -> Rect {
    ui.painter().text(pos, al, s, font, c)
}

/// Élément interactif : survol animé, clic immédiat (anim::fond).
fn zone(ui: &Ui, id: Id, r: Rect, sel: bool, p: &Palette, rayon: f32) -> egui::Response {
    let resp = ui.interact(r, id, Sense::click());
    anim::fond(ui, r, &resp, sel, p.hover_bg, p.sel_bg, cr(rayon));
    resp
}

fn icone(ui: &Ui, c: Pos2, taille: f32, ic: Icon, col: Color32) {
    icons::paint(ui.painter(), Rect::from_center_size(c, vec2(taille, taille)), ic, col);
}

fn pastille(ui: &Ui, r: Rect, fill: Color32, s: &str, font: FontId, fg: Color32) {
    ui.painter().rect_filled(r, cr(r.height() / 2.0), fill);
    texte(ui, r.center(), Align2::CENTER_CENTER, s, font, fg);
}

/// Touche dessinée (⌨ « Ctrl K »).
fn touche(ui: &Ui, pos: Pos2, s: &str, p: &Palette) -> f32 {
    let g = ui.painter().layout_no_wrap(s.into(), f(11.0), p.muted);
    let r = Rect::from_min_size(pos, vec2(g.size().x + 10.0, 18.0));
    ui.painter().rect(r, cr(5.0), p.soft, Stroke::new(1.0, p.border), StrokeKind::Inside);
    ui.painter().galley(pos2(r.left() + 5.0, r.center().y - g.size().y / 2.0), g, p.muted);
    r.width()
}

/// Barre de valeur (curseur peint) avec bouton rond.
fn curseur(ui: &Ui, r: Rect, v: f32, accent: Color32, p: &Palette) {
    let h = r.height();
    ui.painter().rect_filled(r, cr(h / 2.0), p.soft);
    let fill = Rect::from_min_max(r.min, pos2(r.left() + r.width() * v, r.bottom()));
    ui.painter().rect_filled(fill, cr(h / 2.0), accent);
    let c = pos2(fill.right(), r.center().y);
    ui.painter().circle_filled(c, h * 0.9 + 2.0, Color32::WHITE);
    ui.painter().circle_stroke(c, h * 0.9 + 2.0, Stroke::new(1.0, Color32::BLACK.gamma_multiply(0.15)));
}

fn interrupteur(ui: &Ui, pos: Pos2, on: bool, p: &Palette) {
    let r = Rect::from_min_size(pos, vec2(40.0, 22.0));
    ui.painter().rect_filled(r, cr(11.0), if on { p.accent } else { p.soft });
    if !on {
        ui.painter().rect_stroke(r, cr(11.0), Stroke::new(1.0, p.border), StrokeKind::Inside);
    }
    let c = if on { pos2(r.right() - 11.0, r.center().y) } else { pos2(r.left() + 11.0, r.center().y) };
    ui.painter().circle_filled(c, 8.0, if on { p.on_accent } else { p.muted });
}

fn miniature(ui: &Ui, e: &Etat, i: usize, r: Rect, rayon: f32) {
    if let Some((_, t)) = e.murs.get(i % e.murs.len().max(1)) {
        // rogne au format du rectangle
        let s = t.size_vec2();
        let (ra, ta) = (r.width() / r.height(), s.x / s.y);
        let uv = if ta > ra {
            let w = ra / ta;
            Rect::from_min_max(pos2(0.5 - w / 2.0, 0.0), pos2(0.5 + w / 2.0, 1.0))
        } else {
            let h = ta / ra;
            Rect::from_min_max(pos2(0.0, 0.5 - h / 2.0), pos2(1.0, 0.5 + h / 2.0))
        };
        egui::Image::new((t.id(), r.size())).uv(uv).corner_radius(cr(rayon)).paint_at(ui, r);
    }
}

/// Carré d'appli (icône sur fond coloré), pour le lanceur.
fn tuile_appli(ui: &Ui, r: Rect, c: Color32, ic: Icon) {
    degrade_arrondi(ui, r, theme::blend(c, Color32::WHITE, 0.18), theme::blend(c, Color32::BLACK, 0.22), r.width() * 0.26, false);
    icone(ui, r.center(), r.width() * 0.56, ic, Color32::WHITE);
}

// ---------------------------------------------------------------------------------------------
// EXPLORATEUR A — « Verre » : paysage net, panneaux de verre clairs (Files + Mica)
// ---------------------------------------------------------------------------------------------

fn explorateur_verre(ui: &mut Ui, e: &mut Etat) {
    let p = *e.hab.palette();
    let s = ui.max_rect();
    let m = 14.0;
    // barre latérale flottante
    let side = Rect::from_min_size(s.min + vec2(m, m), vec2(232.0, s.height() - 2.0 * m));
    verre(ui, e, side, 16.0);
    let mut y = side.top() + 18.0;
    tuile_appli(ui, Rect::from_min_size(pos2(side.left() + 16.0, y - 2.0), vec2(30.0, 30.0)), p.accent, Icon::Folder);
    texte(ui, pos2(side.left() + 56.0, y + 13.0), Align2::LEFT_CENTER, "Explorateur", fb(16.0), p.text);
    y += 44.0;
    // Bureau / Dev
    let seg = Rect::from_min_size(pos2(side.left() + 14.0, y), vec2(side.width() - 28.0, 32.0));
    ui.painter().rect_filled(seg, cr(10.0), p.soft);
    let half = Rect::from_min_size(seg.min + vec2(3.0, 3.0), vec2(seg.width() / 2.0 - 3.0, 26.0));
    ui.painter().rect_filled(half, cr(8.0), Color32::WHITE.gamma_multiply(0.9));
    ombre(ui, half, 8.0, 6, 1, Color32::BLACK.gamma_multiply(0.08));
    texte(ui, half.center(), Align2::CENTER_CENTER, "Bureau", fb(13.0), p.text);
    texte(ui, pos2(seg.right() - half.width() / 2.0 - 3.0, half.center().y), Align2::CENTER_CENTER, "Dev", f(13.0), p.muted);
    y += 48.0;
    let section = |ui: &Ui, y: f32, t: &str| texte(ui, pos2(side.left() + 18.0, y), Align2::LEFT_CENTER, t, fb(10.5), p.muted);
    section(ui, y, "ACCÈS RAPIDE");
    y += 14.0;
    let lieux = [(Icon::Home, "Bureau"), (Icon::Download, "Téléchargements"), (Icon::TextFile, "Documents"), (Icon::Image, "Images"), (Icon::Audio, "Musique"), (Icon::Video, "Vidéos")];
    for (i, (ic, n)) in lieux.iter().enumerate() {
        let r = Rect::from_min_size(pos2(side.left() + 8.0, y), vec2(side.width() - 16.0, 32.0));
        let sel = i == 3;
        zone(ui, Id::unique("ex-a-lieu").with(i), r, sel, &p, 9.0);
        if sel {
            ui.painter().rect_filled(Rect::from_min_size(pos2(r.left(), r.top() + 8.0), vec2(3.0, 16.0)), cr(2.0), p.accent);
        }
        icone(ui, pos2(r.left() + 22.0, r.center().y), 17.0, *ic, if sel { p.accent } else { p.muted });
        texte(ui, pos2(r.left() + 40.0, r.center().y), Align2::LEFT_CENTER, n, if sel { fb(13.5) } else { f(13.5) }, p.text);
        y += 33.0;
    }
    y += 12.0;
    section(ui, y, "ÉPINGLES · PROJETS");
    y += 14.0;
    for (i, (n, c)) in [("socle", 0x56D4C8), ("explorateur", 0x79B8FF), ("centre", 0xC3A1FF)].iter().enumerate() {
        let r = Rect::from_min_size(pos2(side.left() + 8.0, y), vec2(side.width() - 16.0, 30.0));
        zone(ui, Id::unique("ex-a-pin").with(i), r, false, &p, 9.0);
        ui.painter().circle_filled(pos2(r.left() + 22.0, r.center().y), 5.0, theme::blend(hex(*c), Color32::BLACK, 0.25));
        texte(ui, pos2(r.left() + 40.0, r.center().y), Align2::LEFT_CENTER, n, f(13.5), p.text);
        icone(ui, pos2(r.right() - 16.0, r.center().y), 14.0, Icon::Git, p.muted);
        y += 31.0;
    }
    y += 12.0;
    section(ui, y, "DISQUES");
    y += 16.0;
    for (n, libre, total) in [("Système (C:)", 182.0, 931.0), ("Jeux (D:)", 1240.0, 1863.0)] {
        icone(ui, pos2(side.left() + 30.0, y + 8.0), 17.0, Icon::Drive, p.muted);
        texte(ui, pos2(side.left() + 48.0, y + 8.0), Align2::LEFT_CENTER, n, f(13.0), p.text);
        let bar = Rect::from_min_size(pos2(side.left() + 48.0, y + 22.0), vec2(side.width() - 70.0, 5.0));
        ui.painter().rect_filled(bar, cr(3.0), p.soft);
        let u = 1.0 - libre / total;
        ui.painter().rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * u, 5.0)), cr(3.0), if u > 0.75 { p.live } else { p.accent });
        texte(ui, pos2(side.left() + 48.0, y + 38.0), Align2::LEFT_CENTER, &format!("{libre:.0} Go libres sur {total:.0}"), f(11.5), p.muted);
        y += 54.0;
    }

    // onglets flottants
    let x0 = side.right() + m;
    let mut x = x0;
    for (i, (n, ic)) in [("Fonds d'écran", Icon::Image), ("Téléchargements", Icon::Download), ("socle", Icon::Folder)].iter().enumerate() {
        let wv = 34.0 + ui.painter().layout_no_wrap(n.to_string(), f(13.0), p.text).size().x + 34.0;
        let r = Rect::from_min_size(pos2(x, s.top() + m), vec2(wv, 36.0));
        if i == 0 {
            verre(ui, e, r, 12.0);
            ui.painter().rect_filled(r, cr(12.0), Color32::WHITE.gamma_multiply(0.45));
        } else {
            zone(ui, Id::unique("ex-a-tab").with(i), r, false, &p, 12.0);
        }
        icone(ui, pos2(r.left() + 18.0, r.center().y), 15.0, *ic, if i == 0 { p.accent } else { p.text });
        texte(ui, pos2(r.left() + 32.0, r.center().y), Align2::LEFT_CENTER, n, if i == 0 { fb(13.0) } else { f(13.0) }, p.text);
        icone(ui, pos2(r.right() - 16.0, r.center().y), 12.0, Icon::Close, p.muted);
        x = r.right() + 6.0;
    }
    icone(ui, pos2(x + 16.0, s.top() + m + 18.0), 16.0, Icon::Plus, p.text);

    // barre d'outils
    let tb = Rect::from_min_size(pos2(x0, s.top() + m + 46.0), vec2(s.right() - m - x0, 46.0));
    verre(ui, e, tb, 14.0);
    let mut bx = tb.left() + 22.0;
    for ic in [Icon::ArrowLeft, Icon::ArrowRight, Icon::ArrowUp, Icon::Refresh] {
        icone(ui, pos2(bx, tb.center().y), 17.0, ic, if ic == Icon::ArrowRight { p.muted.gamma_multiply(0.5) } else { p.text });
        bx += 34.0;
    }
    let crumbs = ["Ce PC", "Images", "Fonds d'écran"];
    let mut cx = bx + 6.0;
    for (i, c) in crumbs.iter().enumerate() {
        let last = i == crumbs.len() - 1;
        let g = galley(ui, c, if last { fb(13.5) } else { f(13.5) }, if last { p.accent } else { p.text });
        let r = Rect::from_min_size(pos2(cx, tb.center().y - 14.0), vec2(g.size().x + 18.0, 28.0));
        if last {
            ui.painter().rect_filled(r, cr(8.0), p.accent.gamma_multiply(0.14));
        }
        ui.painter().galley(pos2(r.left() + 9.0, r.center().y - g.size().y / 2.0), g, if last { p.accent } else { p.text });
        cx = r.right() + 2.0;
        if !last {
            icone(ui, pos2(cx + 7.0, tb.center().y), 12.0, Icon::ChevronRight, p.muted);
            cx += 16.0;
        }
    }
    let search = Rect::from_min_size(pos2(tb.right() - 300.0, tb.top() + 8.0), vec2(214.0, 30.0));
    ui.painter().rect_filled(search, cr(15.0), Color32::WHITE.gamma_multiply(0.55));
    icone(ui, pos2(search.left() + 16.0, search.center().y), 14.0, Icon::Search, p.muted);
    texte(ui, pos2(search.left() + 32.0, search.center().y), Align2::LEFT_CENTER, "Rechercher", f(13.0), p.muted);
    touche(ui, pos2(search.right() - 52.0, search.center().y - 9.0), "Ctrl F", &p);
    let mut vx = tb.right() - 72.0;
    for (ic, on) in [(Icon::Grid, true), (Icon::ListView, false)] {
        let r = Rect::from_center_size(pos2(vx, tb.center().y), vec2(28.0, 28.0));
        if on {
            ui.painter().rect_filled(r, cr(8.0), p.accent.gamma_multiply(0.16));
        }
        icone(ui, r.center(), 16.0, ic, if on { p.accent } else { p.muted });
        vx += 32.0;
    }

    // grille
    let prev_w = 300.0;
    let main = Rect::from_min_max(pos2(x0, tb.bottom() + 10.0), pos2(s.right() - m - prev_w - 10.0, s.bottom() - m));
    verre(ui, e, main, 16.0);
    texte(ui, pos2(main.left() + 20.0, main.top() + 26.0), Align2::LEFT_CENTER, "Fonds d'écran", fb(18.0), p.text);
    texte(ui, pos2(main.left() + 152.0, main.top() + 27.0), Align2::LEFT_CENTER, "12 images · trié par date", f(12.5), p.muted);
    let noms = ["lac-matin.jpg", "lac-foret.jpg", "couchant.jpg", "dunes.jpg", "ruban-nuit.jpg", "ruban-feu.jpg", "vague-cuivre.jpg", "bulles.jpg", "fleur-bleue.jpg", "fleur-jade.jpg", "aurore.jpg", "eclipse.jpg"];
    let chh = 158.0;
    let cols = ((main.width() - 32.0 + 12.0) / (160.0 + 12.0)).floor().max(1.0) as usize;
    let cw = (main.width() - 32.0 - 12.0 * (cols as f32 - 1.0)) / cols as f32;
    for (i, n) in noms.iter().enumerate() {
        let (cx, cy) = (i % cols, i / cols);
        let base = Rect::from_min_size(pos2(main.left() + 16.0 + cx as f32 * (cw + 12.0), main.top() + 54.0 + cy as f32 * (chh + 12.0)), vec2(cw, chh));
        if base.bottom() > main.bottom() - 34.0 {
            break;
        }
        let id = Id::unique("ex-a-carte").with(i);
        let resp = ui.interact(base, id, Sense::click());
        let lift = anim::soulever(ui, &resp, 4.0);
        let r = base.translate(vec2(0.0, lift));
        let sel = i == 2;
        if resp.hovered() || sel {
            ombre(ui, r, 12.0, 18, 6, if sel { p.accent.gamma_multiply(0.35) } else { Color32::BLACK.gamma_multiply(0.18) });
            ui.painter().rect_filled(r, cr(12.0), Color32::WHITE.gamma_multiply(0.7));
        }
        let th = Rect::from_min_size(r.min + vec2(8.0, 8.0), vec2(cw - 16.0, 100.0));
        miniature(ui, e, i, th, 9.0);
        if sel {
            ui.painter().rect_stroke(r, cr(12.0), Stroke::new(2.0, p.accent), StrokeKind::Inside);
        }
        if i == 0 {
            pastille(ui, Rect::from_min_size(th.min + vec2(6.0, 6.0), vec2(84.0, 20.0)), p.live, "modifié · 3 s", fb(10.5), Color32::WHITE);
        }
        texte(ui, pos2(r.left() + 10.0, th.bottom() + 16.0), Align2::LEFT_CENTER, n, if sel { fb(13.0) } else { f(13.0) }, p.text);
        texte(ui, pos2(r.left() + 10.0, th.bottom() + 34.0), Align2::LEFT_CENTER, "3840 × 2400 · 1,4 Mo", f(11.5), p.muted);
    }
    texte(ui, pos2(main.left() + 20.0, main.bottom() - 18.0), Align2::LEFT_CENTER, "12 éléments · 1 sélectionné · 1,6 Mo", f(12.0), p.muted);
    texte(ui, pos2(main.right() - 20.0, main.bottom() - 18.0), Align2::RIGHT_CENTER, "Ctrl+K commandes · Espace aperçu", f(12.0), p.muted);

    // aperçu
    let pv = Rect::from_min_max(pos2(main.right() + 10.0, main.top()), pos2(s.right() - m, s.bottom() - m));
    verre(ui, e, pv, 16.0);
    let img = Rect::from_min_size(pv.min + vec2(14.0, 14.0), vec2(pv.width() - 28.0, 176.0));
    ombre(ui, img, 12.0, 20, 8, Color32::BLACK.gamma_multiply(0.18));
    miniature(ui, e, 2, img, 12.0);
    texte(ui, pos2(pv.left() + 18.0, img.bottom() + 24.0), Align2::LEFT_CENTER, "couchant.jpg", fb(17.0), p.text);
    texte(ui, pos2(pv.left() + 18.0, img.bottom() + 46.0), Align2::LEFT_CENTER, "Image JPEG", f(12.5), p.muted);
    let mut yy = img.bottom() + 76.0;
    for (k, v) in [("Dimensions", "3840 × 2400"), ("Taille", "1,6 Mo"), ("Modifié", "aujourd'hui, 09:12"), ("Dossier", "Images › Fonds d'écran")] {
        texte(ui, pos2(pv.left() + 18.0, yy), Align2::LEFT_CENTER, k, f(12.5), p.muted);
        texte(ui, pos2(pv.right() - 18.0, yy), Align2::RIGHT_CENTER, v, f(12.5), p.text);
        ui.painter().hline(pv.left() + 18.0..=pv.right() - 18.0, yy + 15.0, Stroke::new(1.0, p.border));
        yy += 32.0;
    }
    yy += 10.0;
    let b1 = Rect::from_min_size(pos2(pv.left() + 16.0, yy), vec2(pv.width() - 32.0, 40.0));
    ombre(ui, b1, 12.0, 14, 4, p.accent.gamma_multiply(0.35));
    pastille(ui, b1, p.accent, "", fb(14.0), p.on_accent);
    icone(ui, pos2(b1.left() + 60.0, b1.center().y), 16.0, Icon::Image, p.on_accent);
    texte(ui, pos2(b1.left() + 76.0, b1.center().y), Align2::LEFT_CENTER, "Mettre en fond ici", fb(14.0), p.on_accent);
    let b2 = Rect::from_min_size(pos2(pv.left() + 16.0, yy + 48.0), vec2((pv.width() - 40.0) / 2.0, 36.0));
    let b3 = Rect::from_min_size(pos2(b2.right() + 8.0, yy + 48.0), b2.size());
    for (r, t, ic) in [(b2, "Ouvrir", Icon::Open), (b3, "Partager", Icon::Link)] {
        ui.painter().rect(r, cr(18.0), Color32::WHITE.gamma_multiply(0.5), Stroke::new(1.0, p.border), StrokeKind::Inside);
        icone(ui, pos2(r.left() + 22.0, r.center().y), 15.0, ic, p.text);
        texte(ui, pos2(r.left() + 38.0, r.center().y), Align2::LEFT_CENTER, t, f(13.0), p.text);
    }
}

// ---------------------------------------------------------------------------------------------
// EXPLORATEUR B — « Atelier » : cadre coloré façon Arc, carte pleine, vue Dev en direct
// ---------------------------------------------------------------------------------------------

fn explorateur_atelier(ui: &mut Ui, e: &mut Etat) {
    let p = *e.hab.palette();
    let s = ui.max_rect();
    // colonne de gauche directement sur le dégradé (pas de panneau : c'est le cadre de la fenêtre)
    let lx = s.left() + 18.0;
    let mut y = s.top() + 22.0;
    for (i, c) in [0xFF5F57u32, 0xFEBC2E, 0x28C840].iter().enumerate() {
        let _ = c;
        ui.painter().circle_filled(pos2(lx + 6.0 + i as f32 * 16.0, y), 5.0, Color32::WHITE.gamma_multiply(0.18));
    }
    icone(ui, pos2(lx + 196.0, y), 16.0, Icon::Panel, Color32::WHITE.gamma_multiply(0.6));
    y += 26.0;
    // champ « Aller à » (Ctrl+P), grand, en tête de colonne
    let go = Rect::from_min_size(pos2(lx, y), vec2(212.0, 38.0));
    ui.painter().rect_filled(go, cr(12.0), Color32::WHITE.gamma_multiply(0.10));
    icone(ui, pos2(go.left() + 18.0, go.center().y), 15.0, Icon::Search, Color32::WHITE.gamma_multiply(0.75));
    texte(ui, pos2(go.left() + 36.0, go.center().y), Align2::LEFT_CENTER, "Aller à…", f(13.5), Color32::WHITE.gamma_multiply(0.75));
    let kp = ui.painter().layout_no_wrap("Ctrl P".into(), f(11.0), Color32::WHITE.gamma_multiply(0.6));
    texte(ui, pos2(go.right() - 12.0, go.center().y), Align2::RIGHT_CENTER, "Ctrl P", f(11.0), Color32::WHITE.gamma_multiply(0.6));
    let _ = kp;
    y += 54.0;
    // espaces (Bureau / Dev) en pastilles
    let mut x = lx;
    for (n, on) in [("Bureau", false), ("Dev", true), ("Jeux", false)] {
        let g = galley(ui, n, fb(12.5), if on { hex(0x0B2B2E) } else { Color32::WHITE.gamma_multiply(0.8) });
        let r = Rect::from_min_size(pos2(x, y), vec2(g.size().x + 22.0, 26.0));
        ui.painter().rect_filled(r, cr(13.0), if on { Color32::WHITE.gamma_multiply(0.9) } else { Color32::WHITE.gamma_multiply(0.08) });
        ui.painter().galley(pos2(r.left() + 11.0, r.center().y - g.size().y / 2.0), g, Color32::WHITE);
        x = r.right() + 6.0;
    }
    y += 44.0;
    // onglets verticaux (Arc)
    let blanc = |a: f32| Color32::WHITE.gamma_multiply(a);
    texte(ui, pos2(lx + 4.0, y), Align2::LEFT_CENTER, "Épinglés", fb(11.0), blanc(0.55));
    y += 12.0;
    for (i, (n, ic, c)) in [("socle", Icon::Git, 0x56D4C8u32), ("explorateur", Icon::Git, 0x79B8FF), ("lanceur", Icon::Git, 0xFF8BC4)].iter().enumerate() {
        let r = Rect::from_min_size(pos2(lx - 4.0, y), vec2(220.0, 34.0));
        let resp = ui.interact(r, Id::unique("ex-b-pin").with(i), Sense::click());
        anim::fond(ui, r, &resp, i == 0, blanc(0.08), blanc(0.16), cr(10.0));
        let sq = Rect::from_center_size(pos2(r.left() + 20.0, r.center().y), vec2(20.0, 20.0));
        ui.painter().rect_filled(sq, cr(6.0), hex(*c).gamma_multiply(0.9));
        icone(ui, sq.center(), 13.0, *ic, hex(0x0B1525));
        texte(ui, pos2(r.left() + 40.0, r.center().y), Align2::LEFT_CENTER, n, if i == 0 { fb(13.5) } else { f(13.5) }, blanc(0.95));
        if i == 0 {
            pastille(ui, Rect::from_min_size(pos2(r.right() - 42.0, r.center().y - 9.0), vec2(32.0, 18.0)), p.live, "6", fb(11.0), hex(0x2A1606));
        }
        y += 36.0;
    }
    y += 10.0;
    texte(ui, pos2(lx + 4.0, y), Align2::LEFT_CENTER, "Onglets", fb(11.0), blanc(0.55));
    y += 12.0;
    for (i, (n, ic)) in [("Téléchargements", Icon::Download), ("Captures d'écran", Icon::Camera), ("C:\\Dev", Icon::Folder), ("musique-ambiance", Icon::Audio)].iter().enumerate() {
        let r = Rect::from_min_size(pos2(lx - 4.0, y), vec2(220.0, 32.0));
        let resp = ui.interact(r, Id::unique("ex-b-tab").with(i), Sense::click());
        anim::fond(ui, r, &resp, false, blanc(0.08), blanc(0.16), cr(10.0));
        icone(ui, pos2(r.left() + 20.0, r.center().y), 15.0, *ic, blanc(0.7));
        texte(ui, pos2(r.left() + 40.0, r.center().y), Align2::LEFT_CENTER, n, f(13.0), blanc(0.85));
        y += 34.0;
    }
    icone(ui, pos2(lx + 16.0, y + 14.0), 14.0, Icon::Plus, blanc(0.6));
    texte(ui, pos2(lx + 34.0, y + 14.0), Align2::LEFT_CENTER, "Nouvel onglet", f(13.0), blanc(0.6));
    // disque en bas
    let by = s.bottom() - 70.0;
    texte(ui, pos2(lx + 4.0, by), Align2::LEFT_CENTER, "C:  182 Go libres", f(12.0), blanc(0.7));
    let bar = Rect::from_min_size(pos2(lx + 4.0, by + 14.0), vec2(200.0, 4.0));
    ui.painter().rect_filled(bar, cr(2.0), blanc(0.12));
    ui.painter().rect_filled(Rect::from_min_size(bar.min, vec2(200.0 * 0.8, 4.0)), cr(2.0), blanc(0.7));
    texte(ui, pos2(lx + 4.0, by + 36.0), Align2::LEFT_CENTER, "Synchro OK · il y a 2 min", f(12.0), blanc(0.55));

    // carte principale pleine (contenu net, lisible, dense)
    let card = Rect::from_min_max(pos2(s.left() + 248.0, s.top() + 10.0), pos2(s.right() - 10.0, s.bottom() - 10.0));
    ombre(ui, card, 14.0, 30, 10, Color32::BLACK.gamma_multiply(0.45));
    ui.painter().rect_filled(card, cr(14.0), hex(0x0E1828));
    // barre de titre de la carte
    let top = Rect::from_min_size(card.min, vec2(card.width(), 52.0));
    texte(ui, pos2(top.left() + 22.0, top.center().y), Align2::LEFT_CENTER, "socle", fd(20.0), p.text);
    let crumb = ["C:", "Dev", "socle", "src", "theme"];
    let mut cx = top.left() + 100.0;
    for (i, c) in crumb.iter().enumerate() {
        let r = texte(ui, pos2(cx, top.center().y + 1.0), Align2::LEFT_CENTER, c, f(13.0), if i == crumb.len() - 1 { p.text } else { p.muted });
        cx = r.right() + 6.0;
        if i < crumb.len() - 1 {
            texte(ui, pos2(cx, top.center().y + 1.0), Align2::LEFT_CENTER, "/", f(13.0), p.muted.gamma_multiply(0.6));
            cx += 12.0;
        }
    }
    let br = Rect::from_min_size(pos2(top.right() - 330.0, top.top() + 12.0), vec2(128.0, 28.0));
    pastille(ui, br, p.soft, "", f(12.0), p.text);
    icone(ui, pos2(br.left() + 16.0, br.center().y), 14.0, Icon::Git, p.add);
    texte(ui, pos2(br.left() + 30.0, br.center().y), Align2::LEFT_CENTER, "habillage  ↑2", f(12.5), p.text);
    let pr = Rect::from_min_size(pos2(top.right() - 194.0, top.top() + 12.0), vec2(176.0, 28.0));
    ombre(ui, pr, 14.0, 12, 3, p.accent.gamma_multiply(0.4));
    pastille(ui, pr, p.accent, "", f(12.0), p.text);
    icone(ui, pos2(pr.left() + 18.0, pr.center().y), 14.0, Icon::Check, p.on_accent);
    texte(ui, pos2(pr.left() + 34.0, pr.center().y), Align2::LEFT_CENTER, "Commiter la passe", fb(12.5), p.on_accent);
    ui.painter().hline(card.left()..=card.right(), top.bottom(), Stroke::new(1.0, p.border));

    // liste
    let diff_w = 470.0;
    let list = Rect::from_min_max(pos2(card.left(), top.bottom()), pos2(card.right() - diff_w, card.bottom()));
    let mut y = list.top() + 14.0;
    for (k, xk) in [("NOM", 20.0), ("MODIFIÉ", 300.0), ("TAILLE", 430.0)] {
        texte(ui, pos2(list.left() + xk, y + 4.0), Align2::LEFT_CENTER, k, fb(10.5), p.muted);
    }
    y += 18.0;
    let couleurs = [0xFF7B72u32, 0xFFA657, 0xE3C75C, 0x7EE787, 0x56D4C8, 0x79B8FF, 0xC3A1FF, 0xFF8BC4];
    let lignes: [(&str, &str, &str, u8, usize); 10] = [
        ("anim.rs", "modifié · 3 s", "3,1 Ko", 1, 4),
        ("habillage.rs", "modifié · 12 s", "21 Ko", 1, 4),
        ("fond.rs", "modifié · 40 s", "24 Ko", 1, 4),
        ("couleur.rs", "créé · 2 min", "7,8 Ko", 2, 4),
        ("identite.rs", "créé · 2 min", "6,2 Ko", 2, 4),
        ("mod.rs", "hier 22:41", "12 Ko", 0, 4),
        ("README.md", "10/12 13:39", "968 o", 0, 5),
        ("Cargo.toml", "10/12 13:39", "4,3 Ko", 0, 2),
        ("STACK.md", "10/12 13:39", "30 Ko", 0, 5),
        ("en.txt", "à l'instant", "18 Ko", 1, 6),
    ];
    for (i, (n, quand, taille, etat, c)) in lignes.iter().enumerate() {
        let r = Rect::from_min_size(pos2(list.left() + 8.0, y), vec2(list.width() - 16.0, 34.0));
        let sel = i == 1;
        let resp = ui.interact(r, Id::unique("ex-b-ligne").with(i), Sense::click());
        if *etat == 1 {
            ui.painter().rect_filled(r, cr(8.0), p.live_bg.gamma_multiply(if i == 0 { 1.0 } else { 0.6 }));
            ui.painter().rect_filled(Rect::from_min_size(pos2(r.left(), r.top() + 6.0), vec2(3.0, 22.0)), cr(2.0), p.live);
        }
        anim::fond(ui, r, &resp, sel, p.hover_bg, p.sel_bg, cr(8.0));
        icone(ui, pos2(r.left() + 24.0, r.center().y), 16.0, Icon::for_extension(n.rsplit('.').next().unwrap_or("")), hex(couleurs[*c]));
        texte(ui, pos2(r.left() + 44.0, r.center().y), Align2::LEFT_CENTER, n, if sel { fb(13.5) } else { f(13.5) }, p.text);
        let qc = match etat {
            1 => p.live,
            2 => p.add,
            _ => p.muted,
        };
        texte(ui, pos2(list.left() + 300.0, r.center().y), Align2::LEFT_CENTER, quand, f(12.5), qc);
        texte(ui, pos2(list.left() + 430.0, r.center().y), Align2::LEFT_CENTER, taille, f(12.5), p.muted);
        y += 36.0;
    }
    // flux d'activité
    let fy = list.bottom() - 150.0;
    ui.painter().hline(list.left() + 16.0..=list.right() - 16.0, fy, Stroke::new(1.0, p.border));
    texte(ui, pos2(list.left() + 20.0, fy + 20.0), Align2::LEFT_CENTER, "ACTIVITÉ", fb(10.5), p.muted);
    texte(ui, pos2(list.right() - 20.0, fy + 20.0), Align2::RIGHT_CENTER, "Annuler la passe", f(12.0), p.del);
    let mut ay = fy + 44.0;
    for (h, t, c) in [("14:02", "Passe en cours · 6 fichiers modifiés par l'agent", p.live), ("13:39", "Commit « Langue par défaut » · 3 fichiers", p.add), ("11:13", "Ouverture du dossier", p.muted)] {
        ui.painter().circle_filled(pos2(list.left() + 26.0, ay), 4.0, c);
        texte(ui, pos2(list.left() + 40.0, ay), Align2::LEFT_CENTER, h, mono(12.0), p.muted);
        texte(ui, pos2(list.left() + 90.0, ay), Align2::LEFT_CENTER, t, f(13.0), p.text);
        ay += 30.0;
    }

    // volet diff
    let dv = Rect::from_min_max(pos2(card.right() - diff_w, top.bottom()), card.max);
    ui.painter().rect_filled(dv.shrink2(vec2(0.0, 0.0)), CornerRadius { nw: 0, ne: 0, sw: 0, se: 14 }, hex(0x0B1422));
    ui.painter().vline(dv.left(), dv.top()..=dv.bottom(), Stroke::new(1.0, p.border));
    texte(ui, pos2(dv.left() + 20.0, dv.top() + 24.0), Align2::LEFT_CENTER, "habillage.rs", fb(14.0), p.text);
    texte(ui, pos2(dv.left() + 120.0, dv.top() + 25.0), Align2::LEFT_CENTER, "+48  −6", mono(12.5), p.add);
    let code: [(char, &str); 16] = [
        (' ', "    /// Cadre d'un panneau : verre sur image."),
        (' ', "    pub fn cadre(&self) -> Frame {"),
        ('-', "        Frame::new().fill(p.surface)"),
        ('+', "        let r = CornerRadius::same(self.arrondi());"),
        ('+', "        if self.avec_image() {"),
        ('+', "            Frame::new()"),
        ('+', "                .fill(Color32::TRANSPARENT)"),
        ('+', "                .stroke(Stroke::new(1.0, reflet))"),
        ('+', "                .corner_radius(r)"),
        ('+', "        } else {"),
        ('+', "            Frame::new().fill(p.surface)"),
        ('+', "        }"),
        (' ', "    }"),
        (' ', ""),
        (' ', "    /// Panneau de verre : cadre + zone."),
        (' ', "    pub fn panneau<R>(&self, ui: &mut Ui,"),
    ];
    let mut cy = dv.top() + 50.0;
    for (i, (k, l)) in code.iter().enumerate() {
        let r = Rect::from_min_size(pos2(dv.left() + 1.0, cy), vec2(dv.width() - 1.0, 21.0));
        let (bg, fg) = match k {
            '+' => (p.add_bg, p.add),
            '-' => (p.del_bg, p.del),
            _ => (Color32::TRANSPARENT, p.muted),
        };
        ui.painter().rect_filled(r, cr(0.0), bg);
        texte(ui, pos2(r.left() + 14.0, r.center().y), Align2::LEFT_CENTER, &format!("{}", 212 + i), mono(11.5), p.muted.gamma_multiply(0.6));
        texte(ui, pos2(r.left() + 48.0, r.center().y), Align2::LEFT_CENTER, &format!("{k} {l}"), mono(12.0), if *k == ' ' { p.text.gamma_multiply(0.85) } else { fg });
        cy += 21.0;
    }
}

// ---------------------------------------------------------------------------------------------
// LANCEUR A — « Barre » : acrylique sur le bureau, compacte, au clavier
// ---------------------------------------------------------------------------------------------

fn lanceur_barre(ui: &mut Ui, e: &mut Etat) {
    let p = *e.hab.palette();
    let s = ui.max_rect();
    let w = 700.0;
    let bar = Rect::from_min_size(pos2(s.center().x - w / 2.0, s.top() + 150.0), vec2(w, 470.0));
    ombre(ui, bar, 20.0, 40, 18, Color32::BLACK.gamma_multiply(0.55));
    verre(ui, e, bar, 20.0);
    // champ
    let fld = Rect::from_min_size(bar.min, vec2(w, 64.0));
    icone(ui, pos2(fld.left() + 30.0, fld.center().y), 20.0, Icon::Search, p.accent);
    let chip = Rect::from_min_size(pos2(fld.left() + 52.0, fld.center().y - 14.0), vec2(30.0, 28.0));
    ombre(ui, chip, 8.0, 10, 2, p.accent.gamma_multiply(0.5));
    pastille(ui, chip, p.accent, "p", fb(15.0), p.on_accent);
    let t = texte(ui, pos2(chip.right() + 10.0, fld.center().y), Align2::LEFT_CENTER, "explo", f(21.0), p.text);
    ui.painter().vline(t.right() + 2.0, fld.center().y - 12.0..=fld.center().y + 12.0, Stroke::new(2.0, p.accent));
    texte(ui, pos2(t.right() + 6.0, fld.center().y), Align2::LEFT_CENTER, "rateur", f(21.0), p.muted.gamma_multiply(0.6));
    texte(ui, pos2(fld.right() - 22.0, fld.center().y), Align2::RIGHT_CENTER, "Projets", f(13.0), p.muted);
    ui.painter().hline(bar.left() + 1.0..=bar.right() - 1.0, fld.bottom(), Stroke::new(1.0, p.border));
    let mut y = fld.bottom() + 12.0;
    let sect = |ui: &Ui, y: f32, t: &str| texte(ui, pos2(bar.left() + 22.0, y), Align2::LEFT_CENTER, t, fb(10.5), p.muted);
    sect(ui, y + 6.0, "PROJETS");
    y += 18.0;
    let projets = [
        ("explorateur", "C:\\Dev\\explorateur · Rust · modifié il y a 3 min", Icon::Git, 0x3EC6B5u32),
        ("explorateur-issues", "C:\\Dev\\explorateur-issues · 2 branches", Icon::Git, 0x79B8FF),
    ];
    for (i, (n, d, ic, c)) in projets.iter().enumerate() {
        let r = Rect::from_min_size(pos2(bar.left() + 8.0, y), vec2(w - 16.0, 54.0));
        let sel = i == 0;
        zone(ui, Id::unique("la-p").with(i), r, sel, &p, 12.0);
        if sel {
            ui.painter().rect_filled(Rect::from_min_size(pos2(r.left(), r.top() + 13.0), vec2(3.0, 28.0)), cr(2.0), p.accent);
        }
        tuile_appli(ui, Rect::from_center_size(pos2(r.left() + 32.0, r.center().y), vec2(34.0, 34.0)), hex(*c), *ic);
        texte(ui, pos2(r.left() + 62.0, r.center().y - 9.0), Align2::LEFT_CENTER, n, fb(14.5), p.text);
        texte(ui, pos2(r.left() + 62.0, r.center().y + 11.0), Align2::LEFT_CENTER, d, f(12.0), p.muted);
        if sel {
            let mut kx = r.right() - 236.0;
            for (k, lbl) in [("↵", "terminal"), ("Tab", "code"), ("Maj ↵", "dossier")] {
                kx += touche(ui, pos2(kx, r.center().y - 9.0), k, &p) + 4.0;
                let g = texte(ui, pos2(kx, r.center().y), Align2::LEFT_CENTER, lbl, f(11.5), p.muted);
                kx = g.right() + 10.0;
            }
        }
        y += 56.0;
    }
    sect(ui, y + 8.0, "ACTIONS · explorateur");
    y += 20.0;
    let actions = [
        ("Ouvrir dans le terminal", "Windows Terminal · dossier du projet", Icon::Terminal, "↵"),
        ("Ouvrir dans l'éditeur", "VS Code", Icon::Code, "Tab"),
        ("Ouvrir le dossier", "Explorateur", Icon::Folder, "Maj ↵"),
        ("Voir sur GitHub", "github.com/Desarrh/explorateur", Icon::Link, "Ctrl ↵"),
    ];
    for (i, (n, d, ic, k)) in actions.iter().enumerate() {
        let r = Rect::from_min_size(pos2(bar.left() + 8.0, y), vec2(w - 16.0, 44.0));
        zone(ui, Id::unique("la-a").with(i), r, false, &p, 12.0);
        let sq = Rect::from_center_size(pos2(r.left() + 32.0, r.center().y), vec2(30.0, 30.0));
        ui.painter().rect_filled(sq, cr(9.0), Color32::WHITE.gamma_multiply(0.08));
        icone(ui, sq.center(), 16.0, *ic, p.text);
        texte(ui, pos2(r.left() + 62.0, r.center().y - 8.0), Align2::LEFT_CENTER, n, f(14.0), p.text);
        texte(ui, pos2(r.left() + 62.0, r.center().y + 10.0), Align2::LEFT_CENTER, d, f(12.0), p.muted);
        let kw = ui.painter().layout_no_wrap(k.to_string(), f(11.0), p.muted).size().x + 10.0;
        touche(ui, pos2(r.right() - 14.0 - kw, r.center().y - 9.0), k, &p);
        y += 46.0;
    }
    // pied
    let foot = Rect::from_min_max(pos2(bar.left(), bar.bottom() - 40.0), bar.max);
    ui.painter().hline(bar.left() + 1.0..=bar.right() - 1.0, foot.top(), Stroke::new(1.0, p.border));
    let mut kx = foot.left() + 20.0;
    for (k, l) in [("↵", "ouvrir"), ("Maj ↵", "dossier"), ("Tab", "compléter"), ("↑↓", "choisir"), ("Échap", "fermer")] {
        kx += touche(ui, pos2(kx, foot.center().y - 9.0), k, &p) + 5.0;
        let g = texte(ui, pos2(kx, foot.center().y), Align2::LEFT_CENTER, l, f(12.0), p.muted);
        kx = g.right() + 14.0;
    }
    texte(ui, pos2(foot.right() - 20.0, foot.center().y), Align2::RIGHT_CENTER, "Alt+Espace", fb(12.0), p.accent);
    // préfixes rappelés sous la barre
    let mut px = bar.left() + 12.0;
    for (k, l) in [("p", "projets"), ("d", "dossiers"), ("y", "Tube"), ("v", "Mémoire"), ("t", "tâche"), ("n", "écran"), ("=", "calcul")] {
        let g = ui.painter().layout_no_wrap(format!("{k}  {l}"), f(12.5), Color32::WHITE);
        let r = Rect::from_min_size(pos2(px, bar.bottom() + 16.0), vec2(g.size().x + 20.0, 28.0));
        ui.painter().rect_filled(r, cr(14.0), Color32::BLACK.gamma_multiply(0.35));
        ui.painter().rect_stroke(r, cr(14.0), Stroke::new(1.0, Color32::WHITE.gamma_multiply(0.16)), StrokeKind::Inside);
        texte(ui, pos2(r.left() + 10.0, r.center().y), Align2::LEFT_CENTER, k, fb(12.5), p.accent);
        texte(ui, pos2(r.left() + 24.0, r.center().y), Align2::LEFT_CENTER, l, f(12.5), Color32::WHITE.gamma_multiply(0.9));
        px = r.right() + 8.0;
    }
}

// ---------------------------------------------------------------------------------------------
// LANCEUR B — « Accueil » : grand format façon Ultimate (titre affiche, cartes, tuiles)
// ---------------------------------------------------------------------------------------------

fn jaquette(ui: &Ui, r: Rect, a: u32, b: u32, titre: &str, motif: usize) {
    let (ca, cb) = (hex(a), hex(b));
    degrade_arrondi(ui, r, ca, cb, 14.0, false);
    // motif simple (cercles / bandes), pas d'image de jeu réelle
    let c = r.center();
    match motif % 3 {
        0 => {
            ui.painter().circle_filled(pos2(c.x, r.top() + r.height() * 0.38), r.width() * 0.32, theme::blend(ca, Color32::WHITE, 0.35).gamma_multiply(0.85));
            ui.painter().circle_filled(pos2(c.x, r.top() + r.height() * 0.38), r.width() * 0.2, cb);
        }
        1 => {
            for k in 0..5 {
                let y = r.top() + 20.0 + k as f32 * 22.0;
                ui.painter().line_segment([pos2(r.left() + 8.0, y + 30.0), pos2(r.right() - 8.0, y)], Stroke::new(6.0, theme::blend(ca, Color32::WHITE, 0.25).gamma_multiply(0.6)));
            }
        }
        _ => {
            let pts = vec![pos2(r.left(), r.top() + r.height() * 0.62), pos2(r.left() + r.width() * 0.45, r.top() + r.height() * 0.28), pos2(r.right(), r.top() + r.height() * 0.56), r.right_bottom(), r.left_bottom()];
            ui.painter().add(Shape::convex_polygon(pts, theme::blend(cb, Color32::BLACK, 0.3), Stroke::NONE));
        }
    }
    let bas = Rect::from_min_max(pos2(r.left(), r.bottom() - 80.0), r.max);
    degrade_arrondi(ui, bas, Color32::TRANSPARENT, Color32::BLACK.gamma_multiply(0.8), 14.0, false);
    texte(ui, pos2(r.left() + 12.0, r.bottom() - 18.0), Align2::LEFT_CENTER, titre, fd(16.0), Color32::WHITE);
}

fn lanceur_accueil(ui: &mut Ui, e: &mut Etat) {
    let p = *e.hab.palette();
    let s = ui.max_rect();
    // halo d'accent en haut à gauche (comme Ultimate), très peu coûteux : une ombre colorée
    ombre(ui, Rect::from_center_size(pos2(s.left() + 160.0, s.top() - 40.0), vec2(300.0, 120.0)), 60.0, 200, 0, p.accent.gamma_multiply(0.35));
    let lx = s.left() + 56.0;
    texte(ui, pos2(lx, s.top() + 70.0), Align2::LEFT_CENTER, "Bonsoir.", fd(64.0), Color32::WHITE);
    texte(ui, pos2(lx + 4.0, s.top() + 122.0), Align2::LEFT_CENTER, "jeudi 11 décembre · 21:42 · 3 tâches pour demain", f(15.0), Color32::WHITE.gamma_multiply(0.75));
    // recherche
    let sr = Rect::from_min_size(pos2(lx, s.top() + 156.0), vec2(620.0, 56.0));
    ombre(ui, sr, 28.0, 30, 10, Color32::BLACK.gamma_multiply(0.4));
    verre(ui, e, sr, 28.0);
    icone(ui, pos2(sr.left() + 30.0, sr.center().y), 20.0, Icon::Search, p.accent);
    texte(ui, pos2(sr.left() + 54.0, sr.center().y), Align2::LEFT_CENTER, "Tapez deux lettres…  apps, jeux, fichiers, calcul, web", f(16.0), p.muted);
    touche(ui, pos2(sr.right() - 88.0, sr.center().y - 9.0), "Alt Espace", &p);
    // KPI Bilan à droite
    let kpi = Rect::from_min_size(pos2(s.right() - 56.0 - 430.0, s.top() + 40.0), vec2(430.0, 92.0));
    verre(ui, e, kpi, 18.0);
    for (i, (v, l, part)) in [("3 h 12", "écran aujourd'hui", 0.64), ("1 h 40", "concentré", 0.42), ("52 min", "jeu", 0.22)].iter().enumerate() {
        let x = kpi.left() + 22.0 + i as f32 * 138.0;
        texte(ui, pos2(x, kpi.top() + 32.0), Align2::LEFT_CENTER, v, fd(24.0), p.text);
        texte(ui, pos2(x, kpi.top() + 58.0), Align2::LEFT_CENTER, l, f(12.0), p.muted);
        let b = Rect::from_min_size(pos2(x, kpi.top() + 72.0), vec2(112.0, 5.0));
        ui.painter().rect_filled(b, cr(3.0), p.soft);
        ui.painter().rect_filled(Rect::from_min_size(b.min, vec2(112.0 * part, 5.0)), cr(3.0), p.accent);
    }

    // Reprendre : grandes cartes
    let mut y = s.top() + 252.0;
    texte(ui, pos2(lx, y), Align2::LEFT_CENTER, "REPRENDRE", fb(11.5), Color32::WHITE.gamma_multiply(0.7));
    y += 18.0;
    let jeux = [("Nébuleuse", 0x5B9DFFu32, 0x1B1F4A, "2 h 10 · hier"), ("Forge Rouge", 0xFF6B6B, 0x3A0F14, "45 min · lundi"), ("Archipel", 0x3EE6A8, 0x0E3A33, "12 h · samedi"), ("Lumen", 0xF5C84C, 0x3A2A08, "3 h · la semaine dernière")];
    for (i, (n, a, b, t)) in jeux.iter().enumerate() {
        let base = Rect::from_min_size(pos2(lx + i as f32 * 176.0, y), vec2(160.0, 240.0));
        let resp = ui.interact(base, Id::unique("lb-j").with(i), Sense::click());
        let lift = anim::soulever(ui, &resp, 6.0);
        let r = base.translate(vec2(0.0, lift));
        ombre(ui, r, 14.0, if resp.hovered() { 36 } else { 24 }, if resp.hovered() { 16 } else { 10 }, if resp.hovered() { hex(*a).gamma_multiply(0.55) } else { Color32::BLACK.gamma_multiply(0.45) });
        jaquette(ui, r, *a, *b, n, i);
        texte(ui, pos2(r.left() + 2.0, r.bottom() + 16.0), Align2::LEFT_CENTER, t, f(12.0), Color32::WHITE.gamma_multiply(0.75));
        if resp.hovered() {
            let play = Rect::from_center_size(pos2(r.center().x, r.top() + 100.0), vec2(56.0, 56.0));
            ombre(ui, play, 28.0, 20, 4, p.accent.gamma_multiply(0.6));
            ui.painter().circle_filled(play.center(), 28.0, p.accent);
            icone(ui, play.center(), 24.0, Icon::Play, p.on_accent);
        }
    }
    // Fréquents : tuiles d'applis
    let gx = lx + 4.0 * 176.0 + 24.0;
    texte(ui, pos2(gx, s.top() + 252.0), Align2::LEFT_CENTER, "FRÉQUENTS", fb(11.5), Color32::WHITE.gamma_multiply(0.7));
    let panel = Rect::from_min_max(pos2(gx, s.top() + 270.0), pos2(s.right() - 56.0, s.top() + 270.0 + 266.0));
    verre(ui, e, panel, 20.0);
    let apps = [
        ("Explorateur", Icon::Folder, 0x3EC6B5u32),
        ("Tube", Icon::Video, 0xFF5A5A),
        ("Mémoire", Icon::History, 0xF5B83D),
        ("Centre", Icon::Settings, 0x8C9BFF),
        ("Terminal", Icon::Terminal, 0x5B6474),
        ("Lecteur", Icon::Play, 0xC97CF0),
        ("Tâches", Icon::Check, 0xFF8A65),
        ("Bilan", Icon::Chart, 0x3EE6A8),
    ];
    let cols = 4;
    let cw = (panel.width() - 20.0) / cols as f32;
    for (i, (n, ic, c)) in apps.iter().enumerate() {
        let cell = Rect::from_min_size(pos2(panel.left() + 10.0 + (i % cols) as f32 * cw, panel.top() + 12.0 + (i / cols) as f32 * 122.0), vec2(cw, 116.0));
        let resp = ui.interact(cell, Id::unique("lb-a").with(i), Sense::click());
        anim::fond(ui, cell.shrink(4.0), &resp, false, p.hover_bg, p.sel_bg, cr(16.0));
        let lift = anim::soulever(ui, &resp, 3.0);
        tuile_appli(ui, Rect::from_center_size(pos2(cell.center().x, cell.top() + 46.0 + lift), vec2(56.0, 56.0)), hex(*c), *ic);
        texte(ui, pos2(cell.center().x, cell.top() + 94.0), Align2::CENTER_CENTER, n, f(13.0), p.text);
    }
    // bandeau du bas : projets + actions rapides
    let by = s.bottom() - 120.0;
    texte(ui, pos2(lx, by), Align2::LEFT_CENTER, "PROJETS", fb(11.5), Color32::WHITE.gamma_multiply(0.7));
    let mut x = lx;
    for (n, c) in [("socle", 0x56D4C8u32), ("explorateur", 0x79B8FF), ("centre", 0xC3A1FF), ("Ultimate", 0xFF6B9A)] {
        let g = ui.painter().layout_no_wrap(n.into(), f(14.0), p.text);
        let r = Rect::from_min_size(pos2(x, by + 18.0), vec2(g.size().x + 48.0, 40.0));
        verre(ui, e, r, 20.0);
        ui.painter().circle_filled(pos2(r.left() + 20.0, r.center().y), 6.0, hex(c));
        ui.painter().galley(pos2(r.left() + 34.0, r.center().y - g.size().y / 2.0), g, p.text);
        x = r.right() + 10.0;
    }
    let mut ax = s.right() - 56.0;
    for (n, ic) in [("Veille", Icon::Sleep), ("Mode jeu", Icon::Gamepad), ("Verrouiller", Icon::Shield)].iter().rev() {
        let g = ui.painter().layout_no_wrap(n.to_string(), f(14.0), p.text);
        let w = g.size().x + 54.0;
        let r = Rect::from_min_size(pos2(ax - w, by + 18.0), vec2(w, 40.0));
        verre(ui, e, r, 20.0);
        icone(ui, pos2(r.left() + 22.0, r.center().y), 16.0, *ic, p.accent);
        ui.painter().galley(pos2(r.left() + 38.0, r.center().y - g.size().y / 2.0), g, p.text);
        ax = r.left() - 10.0;
    }
}

// ---------------------------------------------------------------------------------------------
// MÉMOIRE A — « Fil » : uni ambre, cartes du jour en colonnes, titre affiche
// ---------------------------------------------------------------------------------------------

fn memoire_fil(ui: &mut Ui, e: &mut Etat) {
    let p = *e.hab.palette();
    let s = ui.max_rect();
    // fond : nuit chaude (identité de Mémoire), halo ambre discret
    ui.painter().rect_filled(s, cr(0.0), hex(0x14110D));
    ombre(ui, Rect::from_center_size(pos2(s.right() - 200.0, s.top() - 60.0), vec2(500.0, 140.0)), 60.0, 220, 0, p.accent.gamma_multiply(0.18));
    let lx = s.left() + 40.0;
    texte(ui, pos2(lx, s.top() + 48.0), Align2::LEFT_CENTER, "Mémoire", fd(34.0), hex(0xF6EBD9));
    texte(ui, pos2(lx + 178.0, s.top() + 54.0), Align2::LEFT_CENTER, "248 entrées · chiffrées sur ce PC", f(13.0), hex(0xA89A86));
    let cap = Rect::from_min_size(pos2(s.right() - 40.0 - 190.0, s.top() + 30.0), vec2(190.0, 38.0));
    ombre(ui, cap, 19.0, 16, 4, p.accent.gamma_multiply(0.35));
    pastille(ui, cap, p.accent, "", f(13.0), p.on_accent);
    icone(ui, pos2(cap.left() + 22.0, cap.center().y), 16.0, Icon::Camera, hex(0x2A1C04));
    texte(ui, pos2(cap.left() + 40.0, cap.center().y), Align2::LEFT_CENTER, "Capture  Ctrl+Maj+S", fb(13.0), hex(0x2A1C04));
    // recherche
    let sr = Rect::from_min_size(pos2(lx, s.top() + 88.0), vec2(s.width() - 80.0, 48.0));
    ui.painter().rect(sr, cr(14.0), hex(0x1E1914), Stroke::new(1.0, hex(0x3A3026)), StrokeKind::Inside);
    icone(ui, pos2(sr.left() + 24.0, sr.center().y), 18.0, Icon::Search, p.accent);
    texte(ui, pos2(sr.left() + 46.0, sr.center().y), Align2::LEFT_CENTER, "Chercher dans l'historique : texte, liens, et le texte des images", f(15.0), hex(0x8E8170));
    let chaud = Palette { soft: hex(0x2A231B), border: hex(0x3A3026), muted: hex(0xA89A86), ..p };
    let mut kx = sr.right() - 120.0;
    for k in ["Alt V", "Ctrl K"] {
        kx += touche(ui, pos2(kx, sr.center().y - 9.0), k, &chaud) + 6.0;
    }
    // filtres
    let mut x = lx;
    for (i, (n, c)) in [("Tout", "248"), ("Texte", "131"), ("Liens", "42"), ("Images", "38"), ("Fichiers", "21"), ("Épinglés", "16")].iter().enumerate() {
        let g = ui.painter().layout_no_wrap(format!("{n}  {c}"), f(13.0), p.text);
        let r = Rect::from_min_size(pos2(x, s.top() + 150.0), vec2(g.size().x + 26.0, 30.0));
        let on = i == 0;
        ui.painter().rect_filled(r, cr(15.0), if on { p.accent } else { hex(0x221C16) });
        texte(ui, pos2(r.left() + 13.0, r.center().y), Align2::LEFT_CENTER, n, if on { fb(13.0) } else { f(13.0) }, if on { hex(0x2A1C04) } else { hex(0xE9DCC8) });
        texte(ui, pos2(r.right() - 13.0, r.center().y), Align2::RIGHT_CENTER, c, f(12.0), if on { hex(0x5A3E08) } else { hex(0x8E8170) });
        x = r.right() + 8.0;
    }
    // colonnes de cartes
    let top = s.top() + 204.0;
    let ncol = 4;
    let gap = 14.0;
    let cw = (s.width() - 80.0 - gap * (ncol as f32 - 1.0)) / ncol as f32;
    let mut hauts = [top + 26.0; 4];
    texte(ui, pos2(lx, top + 6.0), Align2::LEFT_CENTER, "AUJOURD'HUI", fb(11.0), hex(0x8E8170));
    #[derive(Clone, Copy)]
    enum K {
        Lien(&'static str, &'static str),
        Code(&'static str),
        Image(usize, &'static str),
        Secret,
        Texte(&'static str),
        Fichier(&'static str, &'static str),
        Json,
    }
    let cartes: [(K, &str, bool); 11] = [
        (K::Lien("doc.rust-lang.org", "The Rust Programming Language — Chapter 16: Fearless Concurrency"), "il y a 2 min", false),
        (K::Code("git push origin habillage"), "il y a 5 min", false),
        (K::Image(4, "Capture · 1920 × 1080"), "il y a 12 min", false),
        (K::Texte("Réunion jeudi 14 h avec l'équipe : apporter les maquettes et la liste des choix."), "épinglé", true),
        (K::Secret, "il y a 20 min", false),
        (K::Json, "il y a 31 min", false),
        (K::Fichier("rapport-trimestre.pdf", "C:\\Projets\\demo"), "il y a 1 h", false),
        (K::Image(10, "Image · 3840 × 2400"), "il y a 1 h", false),
        (K::Lien("files.community", "Files — A modern file manager"), "il y a 2 h", false),
        (K::Code("cargo test --release --features full"), "il y a 2 h", false),
        (K::Texte("12 rue des Lilas, 69000 Lyon (adresse fictive)"), "hier", false),
    ];
    for (i, (k, quand, pin)) in cartes.iter().enumerate() {
        let col = (0..ncol).min_by(|&a, &b| hauts[a].total_cmp(&hauts[b])).unwrap();
        let x = lx + col as f32 * (cw + gap);
        let h = match k {
            K::Image(..) => 196.0,
            K::Texte(t) if t.len() > 60 => 120.0,
            K::Json => 132.0,
            K::Lien(..) => 124.0,
            _ => 88.0,
        };
        let y = hauts[col];
        if y + h > s.bottom() - 40.0 {
            continue;
        }
        let base = Rect::from_min_size(pos2(x, y), vec2(cw, h));
        hauts[col] += h + gap;
        let resp = ui.interact(base, Id::unique("ma-c").with(i), Sense::click());
        let lift = anim::soulever(ui, &resp, 3.0);
        let r = base.translate(vec2(0.0, lift));
        let hov = anim::t(ui.ctx(), resp.id.with("b"), resp.hovered());
        ombre(ui, r, 14.0, 16, 6, Color32::BLACK.gamma_multiply(0.3 + 0.2 * hov));
        ui.painter().rect(r, cr(14.0), theme::blend(hex(0x1E1914), hex(0x2A231B), hov), Stroke::new(1.0, theme::blend(hex(0x332A21), p.accent.gamma_multiply(0.6), hov)), StrokeKind::Inside);
        if i < 9 {
            let b = Rect::from_min_size(pos2(r.right() - 34.0, r.top() + 10.0), vec2(24.0, 18.0));
            ui.painter().rect_filled(b, cr(5.0), hex(0x2E261E));
            texte(ui, b.center(), Align2::CENTER_CENTER, &format!("{}", i + 1), fb(11.0), hex(0xA89A86));
        }
        let (ic, typ) = match k {
            K::Lien(..) => (Icon::Link, "Lien"),
            K::Code(_) => (Icon::Terminal, "Commande"),
            K::Image(..) => (Icon::Image, "Image"),
            K::Secret => (Icon::Eye, "Secret"),
            K::Texte(_) => (Icon::TextFile, "Texte"),
            K::Fichier(..) => (Icon::File, "Fichier"),
            K::Json => (Icon::Code, "JSON"),
        };
        icone(ui, pos2(r.left() + 22.0, r.top() + 20.0), 15.0, ic, p.accent);
        texte(ui, pos2(r.left() + 38.0, r.top() + 20.0), Align2::LEFT_CENTER, typ, fb(12.0), hex(0xE9DCC8));
        let qx = if i < 9 { r.right() - 44.0 } else { r.right() - 14.0 };
        texte(ui, pos2(qx, r.top() + 20.0), Align2::RIGHT_CENTER, quand, f(11.5), if *pin { p.accent } else { hex(0x8E8170) });
        if *pin {
            icone(ui, pos2(qx - 58.0, r.top() + 20.0), 13.0, Icon::Pin, p.accent);
        }
        let body = Rect::from_min_max(pos2(r.left() + 16.0, r.top() + 38.0), pos2(r.right() - 16.0, r.bottom() - 12.0));
        let clair = hex(0xF3E7D3);
        match k {
            K::Lien(dom, t) => {
                ui.painter().circle_filled(pos2(body.left() + 9.0, body.top() + 12.0), 9.0, hex(0x3A3026));
                texte(ui, pos2(body.left() + 9.0, body.top() + 12.0), Align2::CENTER_CENTER, &dom[..1].to_uppercase(), fb(11.0), p.accent);
                texte(ui, pos2(body.left() + 26.0, body.top() + 12.0), Align2::LEFT_CENTER, dom, f(12.5), hex(0xA89A86));
                let g = ui.painter().layout(t.to_string(), f(14.0), clair, body.width());
                ui.painter().galley(pos2(body.left(), body.top() + 28.0), g, clair);
            }
            K::Code(c) => {
                let cb = Rect::from_min_size(body.min, vec2(body.width(), 34.0));
                ui.painter().rect_filled(cb, cr(8.0), hex(0x110E0B));
                let g = socle::ui::trunc(ui, &format!("$ {c}"), mono(12.5), hex(0xE9C46A), cb.width() - 20.0);
                ui.painter().galley(pos2(cb.left() + 10.0, cb.center().y - g.size().y / 2.0), g, hex(0xE9C46A));
            }
            K::Image(n, t) => {
                let ir = Rect::from_min_size(body.min, vec2(body.width(), 124.0));
                miniature(ui, e, *n, ir, 10.0);
                texte(ui, pos2(body.left(), ir.bottom() + 14.0), Align2::LEFT_CENTER, t, f(12.5), hex(0xA89A86));
                pastille(ui, Rect::from_min_size(pos2(body.right() - 98.0, ir.bottom() + 5.0), vec2(98.0, 20.0)), hex(0x2E261E), "texte reconnu", f(11.0), p.accent);
            }
            K::Secret => {
                texte(ui, pos2(body.left(), body.top() + 12.0), Align2::LEFT_CENTER, "••••••••••••••••", fb(16.0), hex(0x8E8170));
                texte(ui, pos2(body.left(), body.top() + 34.0), Align2::LEFT_CENTER, "Mot de passe masqué · Ctrl+R révéler", f(12.0), hex(0x8E8170));
            }
            K::Texte(t) => {
                let g = ui.painter().layout(t.to_string(), f(14.0), clair, body.width());
                ui.painter().galley(body.min, g, clair);
            }
            K::Fichier(n, d) => {
                icone(ui, pos2(body.left() + 12.0, body.top() + 16.0), 22.0, Icon::Pdf, hex(0xFF7B72));
                texte(ui, pos2(body.left() + 32.0, body.top() + 8.0), Align2::LEFT_CENTER, n, fb(13.5), clair);
                texte(ui, pos2(body.left() + 32.0, body.top() + 27.0), Align2::LEFT_CENTER, d, f(12.0), hex(0x8E8170));
            }
            K::Json => {
                for (j, l) in ["{", "  \"id\": 42,", "  \"statut\": \"ok\"", "}"].iter().enumerate() {
                    texte(ui, pos2(body.left(), body.top() + 8.0 + j as f32 * 18.0), Align2::LEFT_CENTER, l, mono(12.5), if j == 0 || j == 3 { hex(0xA89A86) } else { hex(0x9ECE6A) });
                }
            }
        }
    }
    let foot = s.bottom() - 18.0;
    texte(ui, pos2(lx, foot), Align2::LEFT_CENTER, "Entrée copier · Alt+1…9 copier la carte · glisser vers une appli · Ctrl+P épingler · Suppr", f(12.0), hex(0x8E8170));
    texte(ui, pos2(s.right() - 40.0, foot), Align2::RIGHT_CENTER, "● enregistrement actif", f(12.0), p.add);
}

// ---------------------------------------------------------------------------------------------
// MÉMOIRE B — « Verre rose » : clair, liste + grand aperçu avec texte reconnu
// ---------------------------------------------------------------------------------------------

fn memoire_verre(ui: &mut Ui, e: &mut Etat) {
    let p = *e.hab.palette();
    let s = ui.max_rect();
    let m = 16.0;
    // barre du haut
    let top = Rect::from_min_size(s.min + vec2(m, m), vec2(s.width() - 2.0 * m, 56.0));
    verre(ui, e, top, 18.0);
    tuile_appli(ui, Rect::from_center_size(pos2(top.left() + 32.0, top.center().y), vec2(32.0, 32.0)), p.accent, Icon::History);
    let sr = Rect::from_min_size(pos2(top.left() + 60.0, top.top() + 10.0), vec2(470.0, 36.0));
    ui.painter().rect_filled(sr, cr(18.0), Color32::WHITE.gamma_multiply(0.6));
    icone(ui, pos2(sr.left() + 20.0, sr.center().y), 16.0, Icon::Search, p.muted);
    texte(ui, pos2(sr.left() + 38.0, sr.center().y), Align2::LEFT_CENTER, "facture", f(14.5), p.text);
    texte(ui, pos2(sr.right() - 14.0, sr.center().y), Align2::RIGHT_CENTER, "6 résultats", f(12.0), p.muted);
    let mut x = sr.right() + 14.0;
    for (i, (n, ic)) in [("Tout", None), ("Texte", Some(Icon::TextFile)), ("Liens", Some(Icon::Link)), ("Images", Some(Icon::Image)), ("Fichiers", Some(Icon::File)), ("Épinglés", Some(Icon::Pin))].iter().enumerate() {
        let g = galley(ui, n, f(13.0), if i == 0 { p.text } else { p.muted });
        let iw = if ic.is_some() { 20.0 } else { 0.0 };
        let r = Rect::from_min_size(pos2(x, top.top() + 12.0), vec2(g.size().x + 20.0 + iw, 32.0));
        let on = i == 0;
        if on {
            ui.painter().rect_filled(r, cr(16.0), Color32::WHITE.gamma_multiply(0.9));
            ombre(ui, r, 16.0, 8, 2, Color32::BLACK.gamma_multiply(0.08));
        }
        if let Some(ic) = ic {
            icone(ui, pos2(r.left() + 18.0, r.center().y), 14.0, *ic, p.muted);
        }
        ui.painter().galley(pos2(r.left() + 10.0 + iw, r.center().y - g.size().y / 2.0), g, if on { p.text } else { p.muted });
        x = r.right() + 4.0;
    }
    let cap = Rect::from_min_size(pos2(top.right() - 150.0, top.top() + 10.0), vec2(138.0, 36.0));
    ombre(ui, cap, 18.0, 14, 4, p.accent.gamma_multiply(0.4));
    pastille(ui, cap, p.accent, "", f(13.0), p.on_accent);
    icone(ui, pos2(cap.left() + 22.0, cap.center().y), 16.0, Icon::Camera, p.on_accent);
    texte(ui, pos2(cap.left() + 38.0, cap.center().y), Align2::LEFT_CENTER, "Capturer", fb(13.5), p.on_accent);

    // liste
    let list = Rect::from_min_size(pos2(s.left() + m, top.bottom() + 12.0), vec2(470.0, s.height() - 2.0 * m - 68.0));
    verre(ui, e, list, 18.0);
    let rows: [(Icon, &str, &str, &str, Option<usize>); 8] = [
        (Icon::Image, "Facture électricité · capture", "texte reconnu : « Montant TTC 84,20 € »", "il y a 3 min", Some(8)),
        (Icon::File, "facture-novembre.pdf", "C:\\Projets\\demo\\factures", "il y a 1 h", None),
        (Icon::TextFile, "Réf. facture F-2026-1142", "copié depuis un courriel", "hier", None),
        (Icon::Link, "espace-client.example.fr/factures", "Lien · espace client", "hier", None),
        (Icon::Image, "Facture opérateur · capture", "texte reconnu : « Échéance 15/12 »", "lundi", Some(9)),
        (Icon::TextFile, "Total facture : 1 245,00 €", "Texte", "lundi", None),
        (Icon::Pin, "Payer facture garage avant le 20", "épinglé", "3 déc.", None),
        (Icon::Code, "{\"facture\": 1142, \"payee\": true}", "JSON", "2 déc.", None),
    ];
    let mut y = list.top() + 10.0;
    for (i, (ic, t, sub, q, th)) in rows.iter().enumerate() {
        let r = Rect::from_min_size(pos2(list.left() + 8.0, y), vec2(list.width() - 16.0, 58.0));
        let sel = i == 0;
        let resp = ui.interact(r, Id::unique("mb-r").with(i), Sense::click());
        anim::fond(ui, r, &resp, sel, Color32::WHITE.gamma_multiply(0.35), Color32::WHITE.gamma_multiply(0.85), cr(12.0));
        if sel {
            ombre(ui, r, 12.0, 10, 3, Color32::BLACK.gamma_multiply(0.07));
            ui.painter().rect_filled(Rect::from_min_size(pos2(r.left(), r.top() + 16.0), vec2(3.0, 26.0)), cr(2.0), p.accent);
        }
        let sq = Rect::from_center_size(pos2(r.left() + 30.0, r.center().y), vec2(38.0, 38.0));
        if let Some(n) = th {
            miniature(ui, e, *n, sq, 9.0);
        } else {
            ui.painter().rect_filled(sq, cr(10.0), p.accent.gamma_multiply(0.14));
            icone(ui, sq.center(), 18.0, *ic, p.accent);
        }
        let tx = r.left() + 60.0;
        let g = socle::ui::highlighted(ui, t, "facture", f(14.0), p.text, p.accent, r.width() - 150.0);
        ui.painter().galley(pos2(tx, r.center().y - 18.0), g, p.text);
        texte(ui, pos2(tx, r.center().y + 10.0), Align2::LEFT_CENTER, sub, f(12.0), p.muted);
        texte(ui, pos2(r.right() - 12.0, r.center().y - 9.0), Align2::RIGHT_CENTER, q, f(11.5), p.muted);
        texte(ui, pos2(r.right() - 12.0, r.center().y + 11.0), Align2::RIGHT_CENTER, &format!("Alt+{}", i + 1), f(11.0), p.muted.gamma_multiply(0.7));
        y += 60.0;
    }

    // aperçu
    let pv = Rect::from_min_max(pos2(list.right() + 12.0, list.top()), pos2(s.right() - m, list.bottom()));
    verre(ui, e, pv, 18.0);
    texte(ui, pos2(pv.left() + 24.0, pv.top() + 32.0), Align2::LEFT_CENTER, "Facture électricité", fd(26.0), p.text);
    texte(ui, pos2(pv.left() + 24.0, pv.top() + 60.0), Align2::LEFT_CENTER, "Capture de zone · 1280 × 720 · aujourd'hui 21:39 · depuis Firefox", f(12.5), p.muted);
    let ir = Rect::from_min_size(pos2(pv.left() + 22.0, pv.top() + 82.0), vec2(pv.width() - 44.0, 300.0));
    ombre(ui, ir, 14.0, 24, 10, Color32::BLACK.gamma_multiply(0.15));
    // document fictif dessiné (pas de vraie facture)
    ui.painter().rect_filled(ir, cr(14.0), Color32::WHITE);
    texte(ui, pos2(ir.left() + 28.0, ir.top() + 34.0), Align2::LEFT_CENTER, "ÉNERGIE EXEMPLE", fb(15.0), hex(0x2A2620));
    texte(ui, pos2(ir.right() - 28.0, ir.top() + 34.0), Align2::RIGHT_CENTER, "Facture n° F-2026-1142", f(13.0), hex(0x625846));
    for (j, (a, b)) in [("Abonnement", "12,40 €"), ("Consommation 412 kWh", "64,10 €"), ("Taxes et contributions", "7,70 €")].iter().enumerate() {
        let yy = ir.top() + 84.0 + j as f32 * 34.0;
        texte(ui, pos2(ir.left() + 28.0, yy), Align2::LEFT_CENTER, a, f(13.5), hex(0x2A2620));
        texte(ui, pos2(ir.right() - 28.0, yy), Align2::RIGHT_CENTER, b, f(13.5), hex(0x2A2620));
        ui.painter().hline(ir.left() + 28.0..=ir.right() - 28.0, yy + 17.0, Stroke::new(1.0, hex(0xEEE6DA)));
    }
    let hl = Rect::from_min_size(pos2(ir.left() + 18.0, ir.top() + 200.0), vec2(ir.width() - 36.0, 44.0));
    ui.painter().rect(hl, cr(8.0), p.accent.gamma_multiply(0.12), Stroke::new(2.0, p.accent), StrokeKind::Inside);
    texte(ui, pos2(hl.left() + 10.0, hl.center().y), Align2::LEFT_CENTER, "Montant TTC", fb(15.0), hex(0x2A2620));
    texte(ui, pos2(hl.right() - 10.0, hl.center().y), Align2::RIGHT_CENTER, "84,20 €", fb(18.0), hex(0x2A2620));
    texte(ui, pos2(ir.left() + 28.0, ir.bottom() - 26.0), Align2::LEFT_CENTER, "Échéance : 15/12/2026 · prélèvement", f(12.5), hex(0x625846));
    // texte reconnu
    let ocr = Rect::from_min_size(pos2(pv.left() + 22.0, ir.bottom() + 16.0), vec2(pv.width() - 44.0, 118.0));
    ui.painter().rect_filled(ocr, cr(12.0), Color32::WHITE.gamma_multiply(0.55));
    texte(ui, pos2(ocr.left() + 16.0, ocr.top() + 18.0), Align2::LEFT_CENTER, "TEXTE RECONNU", fb(10.5), p.muted);
    texte(ui, pos2(ocr.right() - 16.0, ocr.top() + 18.0), Align2::RIGHT_CENTER, "Ctrl+Maj+C copier le texte", f(11.5), p.accent);
    let g = ui.painter().layout(
        "ÉNERGIE EXEMPLE — Facture n° F-2026-1142. Abonnement 12,40 € · Consommation 412 kWh 64,10 € · Taxes et contributions 7,70 € · Montant TTC 84,20 € · Échéance : 15/12/2026".into(),
        mono(12.0),
        p.text,
        ocr.width() - 32.0,
    );
    ui.painter().galley(pos2(ocr.left() + 16.0, ocr.top() + 34.0), g, p.text);
    // actions
    let mut bx = pv.left() + 22.0;
    let by = pv.bottom() - 54.0;
    for (i, (t, ic)) in [("Copier", Icon::Copy), ("Copier en…", Icon::Convert), ("Annoter", Icon::Edit), ("Épingler", Icon::Pin)].iter().enumerate() {
        let g = galley(ui, t, if i == 0 { fb(13.5) } else { f(13.5) }, if i == 0 { p.on_accent } else { p.text });
        let r = Rect::from_min_size(pos2(bx, by), vec2(g.size().x + 50.0, 38.0));
        if i == 0 {
            ombre(ui, r, 19.0, 14, 4, p.accent.gamma_multiply(0.35));
            ui.painter().rect_filled(r, cr(19.0), p.accent);
        } else {
            ui.painter().rect(r, cr(19.0), Color32::WHITE.gamma_multiply(0.6), Stroke::new(1.0, p.border), StrokeKind::Inside);
        }
        let c = if i == 0 { p.on_accent } else { p.text };
        icone(ui, pos2(r.left() + 22.0, r.center().y), 15.0, *ic, c);
        ui.painter().galley(pos2(r.left() + 38.0, r.center().y - g.size().y / 2.0), g, c);
        bx = r.right() + 8.0;
    }
    texte(ui, pos2(pv.right() - 22.0, by + 19.0), Align2::RIGHT_CENTER, "Entrée copier · Échap fermer", f(12.0), p.muted);
}

// ---------------------------------------------------------------------------------------------
// CENTRE A — « Cockpit » : colonne d'onglets en verre, scènes lumineuses, cartes 2 colonnes
// ---------------------------------------------------------------------------------------------

fn carte_titre(ui: &Ui, r: Rect, ic: Icon, t: &str, p: &Palette, droite: &str) {
    icone(ui, pos2(r.left() + 26.0, r.top() + 28.0), 18.0, ic, p.accent);
    texte(ui, pos2(r.left() + 44.0, r.top() + 28.0), Align2::LEFT_CENTER, t, fb(15.5), p.text);
    if !droite.is_empty() {
        texte(ui, pos2(r.right() - 20.0, r.top() + 28.0), Align2::RIGHT_CENTER, droite, f(12.5), p.muted);
    }
}

fn centre_cockpit(ui: &mut Ui, e: &mut Etat) {
    let p = *e.hab.palette();
    let s = ui.max_rect();
    let m = 16.0;
    // onglets
    let col = Rect::from_min_size(s.min + vec2(m, m), vec2(210.0, s.height() - 2.0 * m));
    verre(ui, e, col, 20.0);
    let logo = Rect::from_min_size(pos2(col.left() + 18.0, col.top() + 18.0), vec2(34.0, 34.0));
    ui.painter().rect_filled(logo, cr(9.0), hex(0x0F1B2D));
    for (k, c) in [0xF2A65Au32, 0x6FA8FF, 0x7FD49C].iter().enumerate() {
        let x = logo.left() + 9.0 + k as f32 * 8.0;
        ui.painter().vline(x, logo.top() + 8.0..=logo.bottom() - 8.0, Stroke::new(1.5, Color32::WHITE.gamma_multiply(0.3)));
        ui.painter().circle_filled(pos2(x, logo.top() + 12.0 + k as f32 * 5.0), 3.0, hex(*c));
    }
    texte(ui, pos2(logo.right() + 12.0, logo.center().y), Align2::LEFT_CENTER, "Centre", fd(19.0), p.text);
    let onglets = [(Icon::Home, "Accueil"), (Icon::Sun, "Écran"), (Icon::Volume, "Son"), (Icon::Mute, "Micro"), (Icon::Gamepad, "Jeu"), (Icon::Fullscreen, "Affichage"), (Icon::Bolt, "Énergie"), (Icon::Dot, "LED"), (Icon::Settings, "Réglages")];
    let mut y = col.top() + 76.0;
    for (i, (ic, n)) in onglets.iter().enumerate() {
        let r = Rect::from_min_size(pos2(col.left() + 10.0, y), vec2(col.width() - 20.0, 40.0));
        let sel = i == 0;
        if sel {
            ombre(ui, r, 12.0, 16, 2, p.accent.gamma_multiply(0.35));
            ui.painter().rect_filled(r, cr(12.0), p.accent.gamma_multiply(0.9));
        } else {
            zone(ui, Id::unique("ca-o").with(i), r, false, &p, 12.0);
        }
        let c = if sel { p.on_accent } else { p.text };
        icone(ui, pos2(r.left() + 22.0, r.center().y), 17.0, *ic, c);
        texte(ui, pos2(r.left() + 42.0, r.center().y), Align2::LEFT_CENTER, n, if sel { fb(14.0) } else { f(14.0) }, c);
        texte(ui, pos2(r.right() - 12.0, r.center().y), Align2::RIGHT_CENTER, &format!("{}", i + 1), f(11.0), if sel { c.gamma_multiply(0.7) } else { p.muted.gamma_multiply(0.7) });
        y += 44.0;
    }
    texte(ui, pos2(col.left() + 20.0, col.bottom() - 22.0), Align2::LEFT_CENTER, "Ctrl+Alt+C · Ctrl+K", f(12.0), p.muted);

    let x0 = col.right() + 28.0;
    let right = s.right() - m - 12.0;
    texte(ui, pos2(x0, s.top() + 52.0), Align2::LEFT_CENTER, "Bonsoir", fd(38.0), Color32::WHITE);
    texte(ui, pos2(x0 + 4.0, s.top() + 88.0), Align2::LEFT_CENTER, "Scène Jeu active · écran Soir · casque USB · micro coupé", f(14.0), Color32::WHITE.gamma_multiply(0.8));
    // scènes
    let scenes = [(Icon::Gamepad, "Jeu", true), (Icon::Video, "Film", false), (Icon::Moon, "Dodo", false), (Icon::Code, "Travail", false), (Icon::Bolt, "IA", false)];
    let sw = (right - x0 - 4.0 * 12.0) / 5.0;
    for (i, (ic, n, on)) in scenes.iter().enumerate() {
        let r = Rect::from_min_size(pos2(x0 + i as f32 * (sw + 12.0), s.top() + 116.0), vec2(sw, 84.0));
        let resp = ui.interact(r, Id::unique("ca-s").with(i), Sense::click());
        let lift = anim::soulever(ui, &resp, 3.0);
        let r = r.translate(vec2(0.0, lift));
        if *on {
            ombre(ui, r, 18.0, 30, 6, p.accent.gamma_multiply(0.55));
            ui.painter().rect_filled(r, cr(18.0), p.accent);
        } else {
            verre(ui, e, r, 18.0);
            if resp.hovered() {
                ui.painter().rect_filled(r, cr(18.0), p.hover_bg);
            }
        }
        let c = if *on { p.on_accent } else { p.text };
        icone(ui, pos2(r.left() + 30.0, r.top() + 30.0), 22.0, *ic, c);
        texte(ui, pos2(r.left() + 20.0, r.bottom() - 22.0), Align2::LEFT_CENTER, n, fb(16.0), c);
        if *on {
            texte(ui, pos2(r.right() - 16.0, r.top() + 30.0), Align2::RIGHT_CENTER, "active", f(12.0), c.gamma_multiply(0.8));
        }
    }
    // cartes
    let top = s.top() + 222.0;
    let cw = (right - x0 - 14.0) / 2.0;
    let c1 = Rect::from_min_size(pos2(x0, top), vec2(cw, 222.0));
    let c2 = Rect::from_min_size(pos2(x0 + cw + 14.0, top), vec2(cw, 300.0));
    let c3 = Rect::from_min_size(pos2(x0, c1.bottom() + 14.0), vec2(cw, 128.0));
    let c4 = Rect::from_min_size(pos2(x0, c3.bottom() + 14.0), vec2(cw, s.bottom() - m - c3.bottom() - 14.0));
    let c5 = Rect::from_min_size(pos2(c2.left(), c2.bottom() + 14.0), vec2(cw, s.bottom() - m - c2.bottom() - 14.0));
    for c in [c1, c2, c3, c4, c5] {
        verre(ui, e, c, 20.0);
    }
    // Écran
    carte_titre(ui, c1, Icon::Sun, "Écran", &p, "Ctrl+Alt+↑↓");
    let lv = ["Jour", "Soir", "Nuit", "Grotte"];
    let lw = (c1.width() - 40.0) / 4.0;
    for (i, n) in lv.iter().enumerate() {
        let r = Rect::from_min_size(pos2(c1.left() + 20.0 + i as f32 * lw, c1.top() + 56.0), vec2(lw - 6.0, 34.0));
        let on = i == 1;
        ui.painter().rect_filled(r, cr(10.0), if on { Color32::WHITE.gamma_multiply(0.92) } else { p.soft });
        texte(ui, r.center(), Align2::CENTER_CENTER, n, if on { fb(13.5) } else { f(13.5) }, if on { hex(0x101018) } else { p.text });
    }
    texte(ui, pos2(c1.left() + 20.0, c1.top() + 116.0), Align2::LEFT_CENTER, "Luminosité", f(13.0), p.muted);
    texte(ui, pos2(c1.right() - 20.0, c1.top() + 116.0), Align2::RIGHT_CENTER, "62 %", fb(13.5), p.text);
    curseur(ui, Rect::from_min_size(pos2(c1.left() + 20.0, c1.top() + 134.0), vec2(c1.width() - 40.0, 8.0)), 0.62, p.accent, &p);
    texte(ui, pos2(c1.left() + 20.0, c1.top() + 166.0), Align2::LEFT_CENTER, "Teinte chaude", f(13.0), p.muted);
    curseur(ui, Rect::from_min_size(pos2(c1.left() + 20.0, c1.top() + 184.0), vec2(c1.width() - 160.0, 8.0)), 0.35, hex(0xF2A65A), &p);
    pastille(ui, Rect::from_min_size(pos2(c1.right() - 124.0, c1.top() + 174.0), vec2(104.0, 28.0)), p.soft, "Encore 15 min", f(12.0), p.text);
    // Son
    carte_titre(ui, c2, Icon::Volume, "Son", &p, "Ctrl+Alt+S");
    for (i, (n, ic)) in [("Casque USB", Icon::Audio), ("Haut-parleurs", Icon::Volume)].iter().enumerate() {
        let r = Rect::from_min_size(pos2(c2.left() + 20.0 + i as f32 * ((c2.width() - 40.0) / 2.0 + 0.0), c2.top() + 54.0), vec2((c2.width() - 48.0) / 2.0, 38.0));
        let on = i == 0;
        ui.painter().rect(r, cr(12.0), if on { p.accent.gamma_multiply(0.22) } else { p.soft }, Stroke::new(1.0, if on { p.accent } else { Color32::TRANSPARENT }), StrokeKind::Inside);
        icone(ui, pos2(r.left() + 20.0, r.center().y), 16.0, *ic, if on { p.accent } else { p.muted });
        texte(ui, pos2(r.left() + 36.0, r.center().y), Align2::LEFT_CENTER, n, if on { fb(13.5) } else { f(13.5) }, p.text);
    }
    let mut yy = c2.top() + 116.0;
    for (n, v, niv, c) in [("Firefox", 0.40, 0.55, 0xFF9500u32), ("Discord", 0.75, 0.2, 0x5865F2), ("Steam", 0.55, 0.8, 0x66C0F4), ("Spotify", 0.30, 0.45, 0x1ED760)] {
        ui.painter().rect_filled(Rect::from_center_size(pos2(c2.left() + 32.0, yy + 10.0), vec2(24.0, 24.0)), cr(7.0), hex(c));
        texte(ui, pos2(c2.left() + 52.0, yy + 4.0), Align2::LEFT_CENTER, n, f(13.5), p.text);
        texte(ui, pos2(c2.right() - 20.0, yy + 4.0), Align2::RIGHT_CENTER, &format!("{:.0} %", v * 100.0), f(12.5), p.muted);
        let bar = Rect::from_min_size(pos2(c2.left() + 52.0, yy + 18.0), vec2(c2.width() - 72.0, 6.0));
        curseur(ui, bar, v, p.accent, &p);
        // vumètre (niveau instantané)
        let vu = Rect::from_min_size(pos2(c2.left() + 52.0, yy + 30.0), vec2((c2.width() - 72.0) * niv, 3.0));
        ui.painter().rect_filled(vu, cr(1.5), p.add.gamma_multiply(0.8));
        yy += 44.0;
    }
    // Micro
    carte_titre(ui, c3, Icon::Mute, "Micro", &p, "Ctrl+Alt+M");
    let dot = pos2(c3.left() + 34.0, c3.top() + 82.0);
    ui.painter().add(egui::Shadow { offset: [0, 0], blur: 18, spread: 2, color: hex(0xE53B3B).gamma_multiply(0.7) }.as_shape(Rect::from_center_size(dot, vec2(18.0, 18.0)), cr(9.0)));
    ui.painter().circle_filled(dot, 9.0, hex(0xE53B3B));
    texte(ui, pos2(dot.x + 22.0, dot.y - 8.0), Align2::LEFT_CENTER, "Tous coupés", fb(16.0), p.text);
    texte(ui, pos2(dot.x + 22.0, dot.y + 13.0), Align2::LEFT_CENTER, "Maintenir pour parler : Souris 4", f(12.5), p.muted);
    interrupteur(ui, pos2(c3.right() - 60.0, dot.y - 11.0), true, &p);
    // Énergie
    carte_titre(ui, c4, Icon::Bolt, "Énergie", &p, "");
    for (i, n) in ["Équilibré", "Performances"].iter().enumerate() {
        let r = Rect::from_min_size(pos2(c4.left() + 20.0 + i as f32 * 130.0, c4.top() + 52.0), vec2(122.0, 32.0));
        let on = i == 1;
        ui.painter().rect_filled(r, cr(10.0), if on { Color32::WHITE.gamma_multiply(0.92) } else { p.soft });
        texte(ui, r.center(), Align2::CENTER_CENTER, n, if on { fb(13.0) } else { f(13.0) }, if on { hex(0x101018) } else { p.text });
    }
    texte(ui, pos2(c4.left() + 20.0, c4.top() + 104.0), Align2::LEFT_CENTER, "Veille dans 45 min", f(13.5), p.text);
    texte(ui, pos2(c4.right() - 20.0, c4.top() + 104.0), Align2::RIGHT_CENTER, "Je reviens", fb(13.0), p.accent);
    // LED
    carte_titre(ui, c5, Icon::Dot, "LED", &p, "Ctrl+Alt+L");
    let sw = [0xFF6B9Au32, 0x8C9BFF, 0x3EE6A8, 0xF5C84C, 0xFFFFFF, 0x000000];
    for (i, c) in sw.iter().enumerate() {
        let cc = pos2(c5.left() + 34.0 + i as f32 * 34.0, c5.top() + 72.0);
        if i == 0 {
            ui.painter().circle_stroke(cc, 15.0, Stroke::new(2.0, Color32::WHITE));
        }
        ui.painter().circle_filled(cc, 11.0, hex(*c));
        if *c == 0 {
            ui.painter().circle_stroke(cc, 11.0, Stroke::new(1.0, p.border));
        }
    }
    texte(ui, pos2(c5.right() - 20.0, c5.top() + 72.0), Align2::RIGHT_CENTER, "Une couleur partout", f(12.5), p.muted);
    let mut ly = c5.top() + 112.0;
    for (n, detail, on) in [("Mémoire vive", "4 barrettes · statique", true), ("Carte graphique", "statique", true), ("Carte mère", "2 zones · éteinte", false), ("Pompe", "suit la température", true)] {
        ui.painter().circle_filled(pos2(c5.left() + 30.0, ly), 5.0, if on { hex(0xFF6B9A) } else { p.soft });
        texte(ui, pos2(c5.left() + 46.0, ly), Align2::LEFT_CENTER, n, f(13.5), p.text);
        texte(ui, pos2(c5.left() + 190.0, ly), Align2::LEFT_CENTER, detail, f(12.5), p.muted);
        interrupteur(ui, pos2(c5.right() - 60.0, ly - 11.0), on, &p);
        ly += 38.0;
    }
}

// ---------------------------------------------------------------------------------------------
// CENTRE B — « Bento » : tuiles de tailles variées façon centre de contrôle, gros contrôles
// ---------------------------------------------------------------------------------------------

fn centre_bento(ui: &mut Ui, e: &mut Etat) {
    let p = *e.hab.palette();
    let s = ui.max_rect();
    // navigation en pilule, centrée en haut
    let tabs = ["Accueil", "Écran", "Son", "Jeu", "Énergie", "LED"];
    let total: f32 = tabs.iter().map(|t| ui.painter().layout_no_wrap(t.to_string(), f(14.0), p.text).size().x + 32.0).sum::<f32>() + 8.0;
    let nav = Rect::from_center_size(pos2(s.center().x, s.top() + 42.0), vec2(total, 44.0));
    verre(ui, e, nav, 22.0);
    let mut x = nav.left() + 4.0;
    for (i, t) in tabs.iter().enumerate() {
        let g = galley(ui, t, if i == 0 { fb(14.0) } else { f(14.0) }, if i == 0 { hex(0x101018) } else { p.text });
        let r = Rect::from_min_size(pos2(x, nav.top() + 4.0), vec2(g.size().x + 32.0, 36.0));
        if i == 0 {
            ui.painter().rect_filled(r, cr(18.0), Color32::WHITE.gamma_multiply(0.92));
        }
        ui.painter().galley(pos2(r.left() + 16.0, r.center().y - g.size().y / 2.0), g, if i == 0 { hex(0x101018) } else { p.text });
        x = r.right();
    }
    texte(ui, pos2(s.left() + 36.0, s.top() + 42.0), Align2::LEFT_CENTER, "21:42", fd(26.0), Color32::WHITE);
    texte(ui, pos2(s.right() - 36.0, s.top() + 42.0), Align2::RIGHT_CENTER, "Ctrl+K", f(13.0), Color32::WHITE.gamma_multiply(0.75));

    // grille bento : 4 colonnes × 3 rangées
    let g0 = pos2(s.left() + 36.0, s.top() + 96.0);
    let gw = s.width() - 72.0;
    let gh = s.bottom() - 30.0 - g0.y;
    let (nc, nr) = (6.0, 4.0);
    let gap = 14.0;
    let (uw, uh) = ((gw - gap * (nc - 1.0)) / nc, (gh - gap * (nr - 1.0)) / nr);
    let cell = |c: f32, r: f32, wc: f32, hr: f32| Rect::from_min_size(pos2(g0.x + c * (uw + gap), g0.y + r * (uh + gap)), vec2(wc * uw + (wc - 1.0) * gap, hr * uh + (hr - 1.0) * gap));
    let rad = 26.0;

    // luminosité (verticale, grosse)
    let lum = cell(0.0, 0.0, 1.0, 2.0);
    verre(ui, e, lum, rad);
    let track = lum.shrink2(vec2(26.0, 46.0)).translate(vec2(0.0, 16.0));
    ui.painter().rect_filled(track, cr(22.0), p.soft);
    let v = 0.62;
    let fill = Rect::from_min_max(pos2(track.left(), track.bottom() - track.height() * v), track.max);
    ui.painter().rect_filled(fill, cr(22.0), Color32::WHITE.gamma_multiply(0.92));
    icone(ui, pos2(track.center().x, track.bottom() - 28.0), 24.0, Icon::Sun, hex(0x101018));
    texte(ui, pos2(lum.center().x, lum.top() + 26.0), Align2::CENTER_CENTER, "62 %", fb(15.0), p.text);
    // volume
    let vol = cell(1.0, 0.0, 1.0, 2.0);
    verre(ui, e, vol, rad);
    let track = vol.shrink2(vec2(26.0, 46.0)).translate(vec2(0.0, 16.0));
    ui.painter().rect_filled(track, cr(22.0), p.soft);
    let fill = Rect::from_min_max(pos2(track.left(), track.bottom() - track.height() * 0.4), track.max);
    ui.painter().rect_filled(fill, cr(22.0), p.accent);
    icone(ui, pos2(track.center().x, track.bottom() - 28.0), 24.0, Icon::Volume, p.on_accent);
    texte(ui, pos2(vol.center().x, vol.top() + 26.0), Align2::CENTER_CENTER, "40 %", fb(15.0), p.text);

    // scènes (large)
    let sc = cell(2.0, 0.0, 4.0, 1.0);
    verre(ui, e, sc, rad);
    texte(ui, pos2(sc.left() + 24.0, sc.top() + 26.0), Align2::LEFT_CENTER, "Scènes", fb(15.0), p.text);
    let scenes = [(Icon::Gamepad, "Jeu"), (Icon::Video, "Film"), (Icon::Moon, "Dodo"), (Icon::Code, "Travail"), (Icon::Bolt, "IA")];
    let step = (sc.width() - 48.0) / 5.0;
    for (i, (ic, n)) in scenes.iter().enumerate() {
        let c = pos2(sc.left() + 24.0 + step * (i as f32 + 0.5), sc.center().y + 6.0);
        let r = Rect::from_center_size(c, vec2(64.0, 64.0));
        let resp = ui.interact(r, Id::unique("cb-s").with(i), Sense::click());
        let on = i == 1;
        let h = anim::t(ui.ctx(), resp.id.with("h"), resp.hovered());
        let rr = 30.0 + 2.0 * h;
        if on {
            ui.painter().add(egui::Shadow { offset: [0, 4], blur: 26, spread: 0, color: p.accent.gamma_multiply(0.6) }.as_shape(Rect::from_center_size(c, vec2(rr * 2.0, rr * 2.0)), cr(rr)));
            ui.painter().circle_filled(c, rr, p.accent);
        } else {
            ui.painter().circle_filled(c, rr, theme::blend(p.soft, p.hover_bg, h));
        }
        icone(ui, c, 24.0, *ic, if on { p.on_accent } else { p.text });
        texte(ui, pos2(c.x, c.y + 46.0), Align2::CENTER_CENTER, n, if on { fb(13.0) } else { f(13.0) }, p.text);
    }

    // interrupteurs ronds
    let toggles = [(Icon::Mute, "Micro", "coupé", true, hex(0xE53B3B)), (Icon::Gamepad, "Mode jeu", "actif", true, p.accent), (Icon::Eye, "HUD", "masqué", false, p.accent), (Icon::Sleep, "Anti-veille", "jusqu'à 23 h", true, p.accent)];
    for (i, (ic, n, st, on, c)) in toggles.iter().enumerate() {
        let r = cell(2.0 + i as f32, 1.0, 1.0, 1.0);
        let resp = ui.interact(r, Id::unique("cb-t").with(i), Sense::click());
        let lift = anim::soulever(ui, &resp, 3.0);
        let r = r.translate(vec2(0.0, lift));
        verre(ui, e, r, rad);
        let cc = pos2(r.left() + 42.0, r.top() + 44.0);
        if *on {
            ui.painter().circle_filled(cc, 22.0, *c);
        } else {
            ui.painter().circle_filled(cc, 22.0, p.soft);
        }
        icone(ui, cc, 20.0, *ic, if *on { Color32::WHITE } else { p.text });
        texte(ui, pos2(r.left() + 20.0, r.bottom() - 46.0), Align2::LEFT_CENTER, n, fb(15.0), p.text);
        texte(ui, pos2(r.left() + 20.0, r.bottom() - 24.0), Align2::LEFT_CENTER, st, f(12.5), p.muted);
    }

    // sortie audio (large)
    let so = cell(0.0, 2.0, 2.0, 1.0);
    verre(ui, e, so, rad);
    texte(ui, pos2(so.left() + 24.0, so.top() + 26.0), Align2::LEFT_CENTER, "Sortie", fb(15.0), p.text);
    for (i, (n, ic)) in [("Casque USB", Icon::Audio), ("Haut-parleurs", Icon::Volume)].iter().enumerate() {
        let r = Rect::from_min_size(pos2(so.left() + 16.0, so.top() + 48.0 + i as f32 * 46.0), vec2(so.width() - 32.0, 40.0));
        let on = i == 0;
        ui.painter().rect_filled(r, cr(14.0), if on { Color32::WHITE.gamma_multiply(0.9) } else { p.soft });
        icone(ui, pos2(r.left() + 22.0, r.center().y), 17.0, *ic, if on { hex(0x101018) } else { p.text });
        texte(ui, pos2(r.left() + 42.0, r.center().y), Align2::LEFT_CENTER, n, if on { fb(14.0) } else { f(14.0) }, if on { hex(0x101018) } else { p.text });
        if on {
            icone(ui, pos2(r.right() - 22.0, r.center().y), 16.0, Icon::Check, hex(0x101018));
        }
    }
    // affichage
    let af = cell(2.0, 2.0, 2.0, 1.0);
    verre(ui, e, af, rad);
    icone(ui, pos2(af.left() + 30.0, af.top() + 28.0), 18.0, Icon::Fullscreen, p.accent);
    texte(ui, pos2(af.left() + 48.0, af.top() + 28.0), Align2::LEFT_CENTER, "Affichage", fb(15.0), p.text);
    texte(ui, pos2(af.left() + 24.0, af.top() + 76.0), Align2::LEFT_CENTER, "2560 × 1440", fd(28.0), p.text);
    texte(ui, pos2(af.left() + 24.0, af.top() + 108.0), Align2::LEFT_CENTER, "165 Hz · favori : 1920 × 1080 @ 144 Hz", f(13.0), p.muted);
    // énergie
    let en = cell(4.0, 2.0, 2.0, 1.0);
    verre(ui, e, en, rad);
    icone(ui, pos2(en.left() + 30.0, en.top() + 28.0), 18.0, Icon::Bolt, p.accent);
    texte(ui, pos2(en.left() + 48.0, en.top() + 28.0), Align2::LEFT_CENTER, "Énergie", fb(15.0), p.text);
    texte(ui, pos2(en.left() + 24.0, en.top() + 76.0), Align2::LEFT_CENTER, "Performances", fd(28.0), p.text);
    texte(ui, pos2(en.left() + 24.0, en.top() + 108.0), Align2::LEFT_CENTER, "Veille dans 45 min · à la fin de la vidéo", f(13.0), p.muted);

    // LED (large, bas)
    let led = cell(0.0, 3.0, 4.0, 1.0);
    verre(ui, e, led, rad);
    texte(ui, pos2(led.left() + 24.0, led.top() + 26.0), Align2::LEFT_CENTER, "LED", fb(15.0), p.text);
    let bar = Rect::from_min_size(pos2(led.left() + 24.0, led.top() + 52.0), vec2(led.width() - 260.0, 22.0));
    let hues = [0xFF5A5Au32, 0xF5C84C, 0x3EE6A8, 0x4FD1E8, 0x8C9BFF, 0xC97CF0, 0xFF6B9A];
    let seg = bar.width() / (hues.len() - 1) as f32;
    for k in 0..hues.len() - 1 {
        let r = Rect::from_min_size(pos2(bar.left() + k as f32 * seg, bar.top()), vec2(seg + 0.5, bar.height()));
        let rad = 11u8;
        let coins = CornerRadius { nw: if k == 0 { rad } else { 0 }, sw: if k == 0 { rad } else { 0 }, ne: if k == hues.len() - 2 { rad } else { 0 }, se: if k == hues.len() - 2 { rad } else { 0 } };
        degrade_coins(ui, r, hex(hues[k]), hex(hues[k + 1]), coins, true);
    }
    let knob = pos2(bar.right() - 6.0, bar.center().y);
    ui.painter().circle_filled(knob, 14.0, hex(0xFF6B9A));
    ui.painter().circle_stroke(knob, 14.0, Stroke::new(3.0, Color32::WHITE));
    texte(ui, pos2(led.left() + 24.0, led.bottom() - 26.0), Align2::LEFT_CENTER, "RAM ×4 · carte graphique · carte mère · pompe", f(12.5), p.muted);
    let ex = Rect::from_min_size(pos2(led.right() - 214.0, led.top() + 44.0), vec2(190.0, 38.0));
    ui.painter().rect_filled(ex, cr(14.0), p.soft);
    ui.painter().circle_filled(pos2(ex.left() + 22.0, ex.center().y), 8.0, hex(0xFF6B9A));
    texte(ui, pos2(ex.left() + 38.0, ex.center().y), Align2::LEFT_CENTER, "Une couleur partout", f(13.0), p.text);
    // jeu (bas droite)
    let jeu = cell(4.0, 3.0, 2.0, 1.0);
    verre(ui, e, jeu, rad);
    icone(ui, pos2(jeu.left() + 30.0, jeu.top() + 28.0), 18.0, Icon::Gamepad, p.accent);
    texte(ui, pos2(jeu.left() + 48.0, jeu.top() + 28.0), Align2::LEFT_CENTER, "Jeu en cours", fb(15.0), p.text);
    texte(ui, pos2(jeu.left() + 24.0, jeu.top() + 70.0), Align2::LEFT_CENTER, "Archipel", fd(24.0), p.text);
    texte(ui, pos2(jeu.left() + 24.0, jeu.top() + 98.0), Align2::LEFT_CENTER, "fiche : écran Soir · 1920 × 1080 · HUD", f(12.5), p.muted);
}

// ---------------------------------------------------------------------------------------------
// Boucle (celle des applis : winit + softbuffer + rendu CPU) dans une fenêtre de test invisible
// ---------------------------------------------------------------------------------------------

struct Gfx {
    window: Rc<Window>,
    egui: egui_winit::State,
    _context: softbuffer::Context<Rc<Window>>,
    surface: softbuffer::Surface<Rc<Window>, Rc<Window>>,
    renderer: EguiSoftwareRender,
    hwnd: isize,
}

struct Mesures {
    /// Durée de `Habillage::new` (ce que le démarrage d'une appli paie).
    hab_new: f64,
    /// Délai avant la prochaine image demandée par egui à la dernière image (MAX = aucune).
    prochaine: Duration,
    premiere_image: Option<f64>,
    fond_pret: Option<f64>,
    composer: Vec<f64>,
    image: Vec<f64>,
}

struct Runner {
    m: Maquette,
    sortie: PathBuf,
    ctx: Context,
    gfx: Option<Gfx>,
    etat: Option<Etat>,
    t0: Instant,
    pret_depuis: Option<Instant>,
    images_pretes: u32,
    capture: bool,
    repos: Option<(Instant, u64)>,
    mes: Mesures,
    resultat: Option<String>,
}

fn temps_cpu_ms() -> u64 {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    let z = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut a, mut b, mut k, mut u) = (z, z, z, z);
    unsafe { GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut k, &mut u) };
    let v = |f: FILETIME| ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64;
    (v(k) + v(u)) / 10_000
}

fn charger_murs(ctx: &Context) -> Vec<(String, TextureHandle)> {
    let mut fichiers = socle::theme::fond::fonds_de_windows();
    fichiers.retain(|p| !p.to_string_lossy().contains("img50"));
    let mut v = Vec::new();
    for p in fichiers {
        if let Ok(img) = socle::images::thumbnail(&p, 480, &socle::Cancel::new()) {
            let n = p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            v.push((n.clone(), ctx.load_texture(n, socle::images::to_color_image(&img), egui::TextureOptions::LINEAR)));
        }
    }
    // ordre agréable : paysages, rubans, fleurs
    let ordre = ["img28", "img29", "img30", "img31", "img24", "img25", "img26", "img27", "img32", "img33", "img23", "img20", "img34", "img35", "img0", "img19", "img21", "img22", "img14"];
    v.sort_by_key(|(n, _)| ordre.iter().position(|o| n.starts_with(&format!("{o}."))).unwrap_or(99));
    v
}

impl Runner {
    fn paint(&mut self, el: &ActiveEventLoop) {
        let (Some(g), Some(etat)) = (self.gfx.as_mut(), self.etat.as_mut()) else { return };
        let size = g.window.inner_size();
        let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else { return };
        let t_img = Instant::now();
        let mut raw = g.egui.take_egui_input(&g.window);
        socle::testmode::force_focus(&mut raw);
        // pointeur posé une fois (comme une souris immobile) : egui le garde en mémoire
        if let Some(pos) = self.m.survol.filter(|_| self.images_pretes < 3) {
            raw.events.push(egui::Event::PointerMoved(pos));
        }
        let dessin = self.m.dessin;
        let out = self.ctx.run_ui(raw, |ui| {
            etat.textures.clear();
            etat.hab.debut(ui.ctx());
            dessin(ui, etat);
        });
        self.mes.prochaine = out.viewport_output.get(&egui::ViewportId::ROOT).map_or(Duration::MAX, |v| v.repaint_delay);
        let prims = self.ctx.tessellate(out.shapes, out.pixels_per_point);
        if g.surface.resize(w, h).is_err() {
            return;
        }
        let Ok(mut buf) = g.surface.buffer_mut() else { return };
        let t = Instant::now();
        etat.hab.composer(&self.ctx, &mut buf, w.get() as usize, h.get() as usize);
        let composer = t.elapsed().as_secs_f64() * 1000.0;
        {
            let px: &mut [[u8; 4]] = bytemuck::cast_slice_mut(&mut buf[..]);
            let mut target = BufferMutRef::new(px, w.get() as usize, h.get() as usize);
            g.renderer.render(&mut target, &prims, &out.textures_delta, out.pixels_per_point);
        }
        let _ = buf.present();
        let duree = t_img.elapsed().as_secs_f64() * 1000.0;
        if self.mes.premiere_image.is_none() {
            self.mes.premiere_image = Some(self.t0.elapsed().as_secs_f64() * 1000.0);
        }
        let pret = etat.hab.fond_actif().source.est_uni() || etat.hab.calques().is_some();
        if pret && self.pret_depuis.is_none() {
            self.pret_depuis = Some(Instant::now());
            self.mes.fond_pret = Some(self.t0.elapsed().as_secs_f64() * 1000.0);
        }
        if let Some(e) = etat.hab.erreur() {
            eprintln!("{} : erreur de fond : {e}", self.m.nom);
        }
        if self.pret_depuis.is_some() {
            self.images_pretes += 1;
            if self.images_pretes > 3 {
                self.mes.composer.push(composer);
                self.mes.image.push(duree);
            }
        }
        if self.capture {
            return;
        }
        if self.pret_depuis.is_some_and(|t| t.elapsed() > Duration::from_millis(700)) && self.images_pretes > 12 {
            // capture PrintWindow de la fenêtre invisible
            match socle::testmode::capture(g.hwnd) {
                Some((cw, ch, px)) => {
                    if let Some(img) = image::RgbaImage::from_raw(cw, ch, px) {
                        let _ = std::fs::create_dir_all(self.sortie.parent().unwrap_or(std::path::Path::new(".")));
                        img.save(&self.sortie).ok();
                    }
                }
                None => eprintln!("{} : capture impossible", self.m.nom),
            }
            self.capture = true;
            // repos : plus aucune demande d'image, on mesure le CPU pendant 2 s
            self.repos = Some((Instant::now(), temps_cpu_ms()));
            el.set_control_flow(ControlFlow::WaitUntil(Instant::now() + Duration::from_secs(2)));
        } else if self.t0.elapsed() > Duration::from_secs(20) {
            eprintln!("{} : fond jamais prêt", self.m.nom);
            el.exit();
        } else {
            g.window.request_redraw();
        }
    }
}

impl ApplicationHandler for Runner {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.gfx.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title(format!("maquette {}", self.m.nom))
            .with_inner_size(winit::dpi::PhysicalSize::new(W, H))
            .with_decorations(false)
            .with_active(false)
            .with_visible(false);
        let window = Rc::new(el.create_window(attrs).expect("fenêtre"));
        let hwnd = match window.window_handle().map(|h| h.as_raw()) {
            Ok(RawWindowHandle::Win32(h)) => h.hwnd.get(),
            _ => 0,
        };
        socle::testmode::hide(hwnd);
        let context = softbuffer::Context::new(window.clone()).expect("softbuffer");
        let surface = softbuffer::Surface::new(&context, window.clone()).expect("surface");
        let egui = egui_winit::State::new(self.ctx.clone(), egui::ViewportId::ROOT, &*window, Some(window.scale_factor() as f32), None, Some(8192));
        self.ctx.set_zoom_factor(PPP / window.scale_factor() as f32);
        theme::install_fonts_with(&self.ctx, theme::FontOptions { bold: true, emoji: false, symbols: true });
        theme::install_display(&self.ctx);
        let app = Apparence { fond: Some(self.m.fond.clone()), accent: self.m.accent, theme: Some(if self.m.sombre { socle::theme::ModeTheme::Sombre } else { socle::theme::ModeTheme::Clair }), ..Apparence::default() };
        let t = Instant::now();
        // thème Personnalisé (v0.4.0) : deux couleurs, le reste en est déduit
        let couleurs = match self.m.nom {
            "socle-apparence-couleurs-sombre" => Some((0x2A2421, 0x3A322D)),
            "socle-apparence-couleurs-clair" => Some((0xE6ECEF, 0xFBFCFC)),
            _ => None,
        };
        let app = match couleurs {
            Some((principale, secondaire)) => Apparence { theme: Some(socle::theme::ModeTheme::Perso), couleurs: socle::theme::CouleursTheme { principale, secondaire }, ..app },
            None => app,
        };
        let mut hab = Habillage::new(&self.ctx, self.m.appli, app, self.m.sombre);
        // règle n° 0 : rien dans les dossiers des vraies applis
        hab.set_dossier_cache("SocleMaquettes");
        self.mes.hab_new = t.elapsed().as_secs_f64() * 1000.0;
        let socle_test = std::env::temp_dir().join("socle-maquettes").join("Socle");
        if self.m.nom == "socle-apparence-perso" {
            let _ = std::fs::remove_dir_all(&socle_test);
            for (n, d) in [("Compact", theme::Densite::Compacte), ("Lecture", theme::Densite::Aeree)] {
                let _ = theme::perso::exporter(&socle_test, n, &Apparence { densite: d, ..Apparence::default() });
            }
            hab.apparence.nuit.mode = theme::ModeNuit::Auto;
            let _ = std::fs::write(socle_test.join("niveau-ecran.txt"), "jour");
        }
        hab.set_dossier_socle(socle_test.clone());
        hab.set_fichier_centre(socle_test.join("niveau-ecran.txt"));
        let murs = charger_murs(&self.ctx);
        let video = self.m.nom.starts_with("lecteur-a").then(|| {
            let img = socle::images::thumbnail(&wall("ThemeB", "img26.jpg"), 1600, &socle::Cancel::new()).expect("image vidéo");
            self.ctx.load_texture("video", socle::images::to_color_image(&img), egui::TextureOptions::LINEAR)
        });
        self.etat = Some(Etat { hab, murs, textures: Vec::new(), video });
        window.request_redraw();
        self.gfx = Some(Gfx { window, egui, _context: context, surface, renderer: EguiSoftwareRender::new(ColorFieldOrder::Bgra), hwnd });
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(g) = self.gfx.as_mut() else { return };
        let _ = g.egui.on_window_event(&g.window, &event);
        if let WindowEvent::RedrawRequested = event {
            self.paint(el);
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        if let Some((t, cpu)) = self.repos {
            if t.elapsed() >= Duration::from_secs(2) && self.resultat.is_none() {
                let repos = temps_cpu_ms() - cpu;
                let moy = |v: &[f64]| if v.is_empty() { 0.0 } else { v.iter().sum::<f64>() / v.len() as f64 };
                self.resultat = Some(format!(
                    "{} : Habillage::new {:.2} ms · 1re image {:.0} ms · fond prêt {:.0} ms · composer {:.2} ms · image entière {:.1} ms ({} images) · CPU au repos {} ms sur 2 s · egui redemande une image : {}",
                    self.m.nom,
                    self.mes.hab_new,
                    self.mes.premiere_image.unwrap_or(0.0),
                    self.mes.fond_pret.unwrap_or(0.0),
                    moy(&self.mes.composer),
                    moy(&self.mes.image),
                    self.mes.image.len(),
                    repos,
                    if self.mes.prochaine == Duration::MAX { "non".to_string() } else { format!("dans {:?}", self.mes.prochaine) }
                ));
                el.exit();
            } else {
                el.set_control_flow(ControlFlow::WaitUntil(t + Duration::from_secs(2)));
            }
        }
    }
}

fn main() {
    socle::testmode::low_priority();
    let args: Vec<String> = std::env::args().collect();
    let nom = args.get(1).cloned().unwrap_or_else(|| "tout".into());
    if nom == "tout" {
        // une maquette par processus (une seule boucle winit par processus)
        let dossier = PathBuf::from(args.get(2).cloned().unwrap_or_else(|| r"C:\Dev\maquettes".into()));
        let exe = std::env::current_exe().expect("exe");
        for m in catalogue() {
            let appli = m.nom.split('-').next().unwrap_or("divers");
            let sortie = dossier.join(appli).join(format!("{}.png", m.nom));
            let _ = std::process::Command::new(&exe).arg(m.nom).arg(&sortie).status();
        }
        return;
    }
    let Some(m) = catalogue().into_iter().find(|m| m.nom == nom) else {
        eprintln!("maquette inconnue : {nom}");
        return;
    };
    let sortie = PathBuf::from(args.get(2).cloned().unwrap_or_else(|| format!("{nom}.png")));
    let el = EventLoop::new().expect("boucle");
    let mut r = Runner {
        m,
        sortie,
        ctx: Context::default(),
        gfx: None,
        etat: None,
        t0: Instant::now(),
        pret_depuis: None,
        images_pretes: 0,
        capture: false,
        repos: None,
        mes: Mesures { hab_new: 0.0, prochaine: Duration::MAX, premiere_image: None, fond_pret: None, composer: Vec::new(), image: Vec::new() },
        resultat: None,
    };
    let _ = el.run_app(&mut r);
    println!("{}", r.resultat.unwrap_or_else(|| "pas de résultat".into()));
}
