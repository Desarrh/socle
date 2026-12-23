//! Composants communs (onglets, champs, cases) en clair, en sombre et sur image, **sans fenêtre**,
//! pour comparer deux versions du socle à la même taille et au même endroit.
//!
//! `cargo run --example planche_visuel --features full -- <dossier> <avant|apres>`
use egui::{Context, Pos2, RawInput, Rect, Ui, vec2};
use egui_software_backend::{BufferMutRef, ColorFieldOrder, EguiSoftwareRender};
use socle::icons::Icon;
use socle::theme::fond::{Fond, Source};
use socle::theme::{self, Apparence, Habillage, ModeAccent, ModeTheme, identite};
use std::path::Path;

const W: usize = 470;
const H: usize = 560;
const PPP: f32 = 1.25;

fn contenu(ui: &mut Ui, h: &mut Habillage, s: &mut (usize, String, String, String, bool, bool, usize, f32, i32)) {
    h.debut(ui.ctx());
    let p = *h.palette();
    let r = ui.max_rect().shrink(14.0);
    h.marquer(ui.ctx(), r, h.arrondi() as f32);
    ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
        h.cadre().inner_margin(16).show(ui, |ui| {
            ui.set_min_size(r.size() - vec2(34.0, 34.0));
            ui.spacing_mut().item_spacing.y = 9.0;
            socle::ui::segmented(ui, &p, &mut s.0, &[(Some(Icon::Search), "Recherche"), (Some(Icon::Grid), "Accueil"), (None, "Raccourcis")]);
            socle::ui::search_field(ui, &p, egui::Id::unique("r"), &mut s.1, "Rechercher", 290.0);
            ui.horizontal(|ui| {
                ui.label("Heure");
                ui.add(egui::TextEdit::singleline(&mut s.2).desired_width(52.0));
                ui.label("à");
                ui.add(egui::TextEdit::singleline(&mut s.3).desired_width(52.0));
                ui.label("toutes les");
                ui.add(egui::DragValue::new(&mut s.8).suffix(" min"));
            });
            ui.horizontal(|ui| {
                ui.checkbox(&mut s.4, "HDR");
                ui.checkbox(&mut s.5, "Plein écran");
                let mut non = false;
                ui.add_enabled(false, egui::Checkbox::new(&mut non, "Indisponible"));
            });
            ui.horizontal(|ui| {
                for (i, t) in ["Auto", "Toujours", "Jamais"].iter().enumerate() {
                    ui.radio_value(&mut s.6, i, *t);
                }
            });
            ui.add(egui::Slider::new(&mut s.7, 0.0..=1.0).text("Verre"));
            ui.add(egui::TextEdit::multiline(&mut "Un mémo sur\ndeux lignes".to_string()).desired_rows(2).desired_width(290.0));
            ui.horizontal(|ui| {
                let _ = ui.button("Annuler");
                let _ = ui.selectable_label(true, "Choisi");
                let _ = ui.selectable_label(false, "Autre");
            });
            egui::ComboBox::from_id_salt("c").selected_text("Haut-parleurs").show_ui(ui, |_| {});
        });
    });
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [dossier, nom] = &a[..] else { return eprintln!("planche_visuel <dossier> <avant|apres>") };
    let dossier = Path::new(dossier);
    std::fs::create_dir_all(dossier).unwrap();
    // paysage de synthèse : ciel, soleil, collines
    let fond = dossier.join("fond.png");
    let img = image::RgbImage::from_fn(1280, 800, |x, y| {
        let (u, v) = (x as f32 / 1280.0, y as f32 / 800.0);
        let col = |a: [f32; 3], b: [f32; 3], t: f32| [0, 1, 2].map(|i| (a[i] + (b[i] - a[i]) * t.clamp(0.0, 1.0)) as u8);
        let l1 = 0.62 + 0.10 * (u * 5.0).sin();
        let l2 = 0.78 + 0.07 * (u * 8.0 + 1.0).sin();
        if v > l2 {
            image::Rgb(col([38.0, 92.0, 84.0], [16.0, 44.0, 52.0], (v - l2) * 4.0))
        } else if v > l1 {
            image::Rgb(col([96.0, 140.0, 120.0], [60.0, 104.0, 100.0], (v - l1) * 5.0))
        } else if (u - 0.7).hypot((v - 0.34) * 0.625) < 0.06 {
            image::Rgb([255, 236, 190])
        } else {
            image::Rgb(col([70.0, 110.0, 180.0], [250.0, 190.0, 150.0], v * 1.6))
        }
    });
    img.save(&fond).unwrap();
    let cas = [
        ("clair", ModeTheme::Clair, false, None),
        ("sombre", ModeTheme::Sombre, false, None),
        ("sombre-rose", ModeTheme::Sombre, false, Some(0xF06AA8)),
        ("image-clair", ModeTheme::Clair, true, None),
        ("image-sombre", ModeTheme::Sombre, true, Some(0xF0A040)),
    ];
    for (c, theme, image, accent) in cas {
        let ctx = Context::default();
        theme::install_fonts(&ctx);
        ctx.set_pixels_per_point(PPP);
        let source = if image { Source::Image { chemin: fond.clone() } } else { Source::Uni };
        let ap = Apparence { theme: Some(theme), fond: Some(Fond { source, ..Fond::default() }), accent: accent.map_or(ModeAccent::Appli, ModeAccent::Perso), ..Apparence::default() };
        let mut h = Habillage::new(&ctx, identite::EXPLORATEUR, ap, theme == ModeTheme::Sombre);
        h.set_dossier_cache("SoclePlanche");
        h.set_dossier_socle(dossier.join("socle"));
        let mut s = (1usize, String::new(), "21:00".to_string(), "07:00".to_string(), false, true, 1usize, 0.4f32, 30i32);
        let mut rendu = EguiSoftwareRender::new(ColorFieldOrder::Bgra);
        let mut buf = vec![0u32; W * H];
        let t = std::time::Instant::now();
        let mut apres = 0;
        while apres < 4 {
            let entree = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(W as f32, H as f32) / PPP)), ..Default::default() };
            let mut out = ctx.run_ui(entree, |ui| contenu(ui, &mut h, &mut s));
            buf.fill(0);
            h.composer(&ctx, &mut buf, W, H);
            let prims = ctx.tessellate(std::mem::take(&mut out.shapes), out.pixels_per_point);
            rendu.render(&mut BufferMutRef::new(bytemuck::cast_slice_mut(&mut buf), W, H), &prims, &out.textures_delta, out.pixels_per_point);
            out.textures_delta.clear();
            assert!(t.elapsed().as_secs() < 30 && h.erreur().is_none(), "{:?}", h.erreur());
            if !image || h.calques().is_some() {
                apres += 1;
            } else {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        }
        let o: Vec<u8> = buf.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8]).collect();
        image::save_buffer(dossier.join(format!("{c}-{nom}.png")), &o, W as u32, H as u32, image::ColorType::Rgb8).unwrap();
        // contraste de chaque fond de composant avec le panneau
        let vis = &ctx.global_style().visuals;
        println!("{c} : champ {:?} case {:?} panneau {:?}", vis.text_edit_bg_color(), vis.widgets.inactive.bg_fill, h.palette().surface);
    }
}
