//! Thème d'essai commun aux captures des applis : celui que Files envoie en vue « bureau » avec une
//! image. Écrit `<dossier>\theme-partage.json` et `<dossier>\themes\Essai.json`. Sans fenêtre.
//!
//! `cargo run --release --example theme_072 --features habillage -- <dossier> <image>`
use socle::theme::fond::{Fond, Source};
use socle::theme::{Apparence, Habillage, ModeTheme, identite};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [dossier, image] = &a[..] else { return eprintln!("theme_072 <dossier> <image>") };
    std::fs::create_dir_all(dossier).unwrap();
    let ctx = egui::Context::default();
    let mut app = Apparence { theme: Some(ModeTheme::Sombre), police: Some("Arial".into()), ..Apparence::default() };
    app.vues.insert("bureau".into(), Fond { source: Source::Image { chemin: image.into() }, flou: 0.0, voile: 0.0, verre: 0.65, exact: true, flou_verre: 0.17, ..Fond::default() });
    let mut h = Habillage::new(&ctx, identite::EXPLORATEUR, app, true);
    h.set_dossier_socle(dossier.into());
    h.set_dossier_cache("SocleControle072");
    h.vue("bureau");
    let mut buf = vec![0u32; 1280 * 760];
    while h.calques().is_none() {
        assert!(h.erreur().is_none(), "{:?}", h.erreur());
        ctx.run_ui(Default::default(), |ui| h.debut(ui.ctx())).textures_delta.clear();
        h.composer(&ctx, &mut buf, 1280, 760);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    println!("{:?}", h.exporter_theme("Essai").unwrap());
    h.partager_theme().unwrap();
}
