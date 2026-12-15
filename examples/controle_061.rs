//! Images de contrôle du bandeau de mise à jour (v0.6.1), rendues sans fenêtre.
//! `cargo run --release --example controle_061 --features "ui update" -- <dossier>`
//! `controle_061 --vraie-release` (copié ailleurs) : se remplace par la vraie dernière release de
//! Files, sans la lancer.
use egui::{Context, Pos2, RawInput, Rect, vec2};
use egui_software_backend::{BufferMutRef, ColorFieldOrder, EguiSoftwareRender};
use socle::update::{Erreur, Etape, Etat, Installation, Release, Updater};

fn main() {
    if std::env::args().any(|a| a == "--vraie-release") {
        let u = Updater { repo: "Desarrh/files", current: "0.0.1", asset_suffix: "windows-x64.zip", exe_name: None };
        let t = std::time::Instant::now();
        let r = u.check().unwrap().unwrap();
        let vus = std::cell::RefCell::new(Vec::<u32>::new());
        let res = u.install(&r, &|p| vus.borrow_mut().push((p * 100.0) as u32));
        vus.borrow_mut().dedup();
        return println!("{} : {res:?} en {:.1} s, progression {:?}", r.tag, t.elapsed().as_secs_f32(), vus.borrow());
    }
    let Some(d) = std::env::args().nth(1).map(std::path::PathBuf::from) else { return eprintln!("controle_061 <dossier>") };
    std::fs::create_dir_all(&d).unwrap();
    let u = Updater { repo: "Desarrh/files", current: "0.14.0", asset_suffix: ".zip", exe_name: None };
    let r = Release { version: "0.15.0".into(), tag: "v0.15.0".into(), url: String::new(), page: String::new(), notes: String::new(), sha256: String::new() };
    let etats = [
        Etat::EnCours { etape: Etape::Telechargement, part: 0.42 },
        Etat::Echec(Erreur::Connexion),
        Etat::Echec(Erreur::DossierProtege(r"C:\Program Files\Files".into())),
        Etat::Echec(Erreur::Bloque("Access is denied. (os error 5)".into())),
        Etat::Echec(Erreur::Relance("arrêtée aussitôt, code 0xc0000135".into())),
    ];
    for (nom, sombre) in [("sombre", true), ("clair", false)] {
        let (w, h) = (620usize, 660usize);
        let ctx = Context::default();
        let p = socle::theme::palette(sombre);
        socle::theme::install_fonts(&ctx);
        socle::theme::apply(&ctx, &p);
        let mut rendu = EguiSoftwareRender::new(ColorFieldOrder::Bgra);
        let mut buf = vec![p.clear_u32(); w * h];
        for _ in 0..2 {
            buf.fill(p.clear_u32());
            let entree = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w as f32, h as f32))), ..Default::default() };
            let mut out = ctx.run_ui(entree, |ui| {
                for (n, e) in etats.iter().enumerate() {
                    let i = Installation::default();
                    i.montrer(&u, &r, e.clone());
                    ui.push_id(n, |ui| socle::ui::maj::bandeau(ui, &p, &i));
                    ui.add_space(8.0);
                }
            });
            let prims = ctx.tessellate(std::mem::take(&mut out.shapes), 1.0);
            rendu.render(&mut BufferMutRef::new(bytemuck::cast_slice_mut(&mut buf), w, h), &prims, &out.textures_delta, 1.0);
            out.textures_delta.clear();
        }
        let o: Vec<u8> = buf.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8]).collect();
        image::save_buffer(d.join(format!("bandeau-{nom}.png")), &o, w as u32, h as u32, image::ColorType::Rgb8).unwrap();
    }
}
