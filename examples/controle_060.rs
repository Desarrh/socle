//! Images de contrôle de la v0.6.0, rendues **sans aucune fenêtre** par le même rendu CPU (et son
//! cache) que les applis : sélecteur de couleur, loupe de la pipette, fond « Windows » calé sur le
//! bureau. Mesure aussi le coût du fond et la mémoire.
//!
//! `cargo run --release --example controle_060 --features "full" -- images <dossier>`
//! `cargo run --release --example controle_060 --features "full" -- memoire avant|apres`
use egui::{Context, Id, Pos2, RawInput, Rect, Ui, vec2};
use egui_software_backend::{BufferMutRef, ColorFieldOrder, EguiSoftwareRender};
use socle::theme::fond::{Fond, Source};
use socle::theme::{self, Apparence, Habillage, ModeTheme, bureau, identite, pipette, selecteur};
use std::path::Path;
use std::time::{Duration, Instant};

struct Banc {
    ctx: Context,
    rendu: EguiSoftwareRender,
    w: usize,
    h: usize,
}

impl Banc {
    fn new(w: usize, h: usize) -> Banc {
        let ctx = Context::default();
        theme::install_fonts(&ctx);
        Banc { ctx, rendu: EguiSoftwareRender::new(ColorFieldOrder::Bgra), w, h }
    }

    fn image(&mut self, events: Vec<egui::Event>, mut ui: impl FnMut(&mut Ui), fond: impl FnOnce(&Context, &mut [u32], usize, usize)) -> Vec<u32> {
        let (w, h) = (self.w, self.h);
        let entree = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w as f32, h as f32))), events, ..Default::default() };
        let mut out = self.ctx.run_ui(entree, &mut ui);
        let mut buf = vec![0u32; w * h];
        fond(&self.ctx, &mut buf, w, h);
        let prims = self.ctx.tessellate(std::mem::take(&mut out.shapes), out.pixels_per_point);
        let mut r = BufferMutRef::new(bytemuck::cast_slice_mut(&mut buf), w, h);
        self.rendu.render(&mut r, &prims, &out.textures_delta, out.pixels_per_point);
        out.textures_delta.clear();
        buf
    }
}

fn png(dossier: &Path, nom: &str, w: usize, h: usize, px: &[u32]) {
    let o: Vec<u8> = px.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8]).collect();
    image::save_buffer(dossier.join(nom), &o, w as u32, h as u32, image::ColorType::Rgb8).unwrap();
}

fn selecteurs(d: &Path) {
    let p = theme::palette(true);
    for (nom, neuf) in [("selecteur-avant", false), ("selecteur-apres", true)] {
        let mut b = Banc::new(300, 300);
        theme::apply(&b.ctx, &p);
        let mut c = 0x004850u32;
        for (i, teinte) in [None, Some(("rose", 0xB03070)), Some(("vert", 0x309040)), Some(("gris", 0x808080))].into_iter().enumerate() {
            if let Some((_, v)) = teinte {
                c = v;
            }
            let mut buf = vec![];
            for _ in 0..3 {
                buf = b.image(
                    vec![],
                    |ui| {
                        ui.add_space(8.0);
                        if neuf {
                            selecteur::selecteur(ui, &p, Id::unique("c"), &mut c);
                        } else {
                            ui.spacing_mut().slider_width = 250.0;
                            let mut k = theme::hex(c);
                            egui::color_picker::color_picker_color32(ui, &mut k, egui::color_picker::Alpha::Opaque);
                        }
                    },
                    |_, buf, _, _| buf.fill(0x13223A),
                );
            }
            png(d, &format!("{nom}-{i}-{}.png", teinte.map_or("cyan", |t| t.0)), 300, 300, &buf);
        }
    }
}

fn loupe(d: &Path) {
    // dégradé de synthèse : jamais l'écran de l'utilisateur
    let rect = bureau::RectI::new(0, 0, 200, 200);
    let px = (0..200u32).flat_map(|y| (0..200u32).map(move |x| if (x / 5 + y / 5) % 2 == 0 { x << 16 | y << 8 | 0x60 } else { 0xF0A0C0 })).collect();
    let e = pipette::Ecran { rect, px };
    let (w, h, px) = pipette::loupe(&e, 101, 98, 1.25);
    png(d, "loupe.png", w as usize, h as usize, &px);
}

fn habillage(ctx: &Context, theme: ModeTheme, origine: Option<(i32, i32)>) -> Habillage {
    let a = Apparence { theme: Some(theme), fond: Some(Fond { source: Source::FondWindows, ..Fond::default() }), ..Apparence::default() };
    let mut h = Habillage::new(ctx, identite::EXPLORATEUR, a, theme == ModeTheme::Sombre);
    h.set_dossier_cache("SocleControle060");
    h.set_dossier_socle(std::env::temp_dir().join("socle-controle-060"));
    h.set_fichier_centre(std::env::temp_dir().join("socle-controle-060").join("niveau.txt"));
    h.set_origine(origine);
    h
}

fn appli(ui: &mut Ui, h: &mut Habillage) {
    h.debut(ui.ctx());
    let r = ui.max_rect();
    for (r, reglages) in [(Rect::from_min_max(r.min + vec2(20.0, 20.0), Pos2::new(r.min.x + 220.0, r.max.y - 20.0)), false), (Rect::from_min_max(r.min + vec2(320.0, 20.0), r.max - vec2(120.0, 60.0)), true)] {
        ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
            h.cadre().inner_margin(16).show(ui, |ui| {
                ui.set_min_size(r.size() - vec2(34.0, 34.0));
                if reglages {
                    h.reglages_fond(ui);
                } else {
                    let p = *h.palette();
                    for t in ["Accueil", "Documents", "Images", "Musique"] {
                        ui.label(t);
                        ui.colored_label(p.muted, "texte secondaire");
                        ui.add_space(8.0);
                    }
                }
            });
        });
        h.marquer(ui.ctx(), r, h.arrondi() as f32);
    }
}

fn pret(b: &mut Banc, h: &std::cell::RefCell<Habillage>) -> Vec<u32> {
    let t = Instant::now();
    loop {
        let v = b.image(vec![], |ui| appli(ui, &mut h.borrow_mut()), |c, buf, w, ht| h.borrow_mut().composer(c, buf, w, ht));
        if h.borrow().calques().is_some() || t.elapsed() > Duration::from_secs(20) {
            assert!(h.borrow().erreur().is_none(), "{:?}", h.borrow().erreur());
            for _ in 0..2 {
                b.image(vec![], |ui| appli(ui, &mut h.borrow_mut()), |c, buf, w, ht| h.borrow_mut().composer(c, buf, w, ht));
            }
            return b.image(vec![], |ui| appli(ui, &mut h.borrow_mut()), |c, buf, w, ht| h.borrow_mut().composer(c, buf, w, ht));
        }
        std::hint::black_box(&v);
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn vitre(d: &Path) {
    let (w, ht) = (1000usize, 720usize);
    for (nom, th) in [("sombre", ModeTheme::Sombre), ("clair", ModeTheme::Clair)] {
        let mut b = Banc::new(w, ht);
        let h = std::cell::RefCell::new(habillage(&b.ctx, th, Some((1500, 300))));
        let t = Instant::now();
        let un = pret(&mut b, &h);
        println!("{nom} : fond prêt en {:.0} ms", t.elapsed().as_secs_f64() * 1000.0);
        png(d, &format!("vitre-{nom}-1500-300.png"), w, ht, &un);
        h.borrow_mut().set_origine(Some((1460, 420)));
        let deux = pret(&mut b, &h);
        png(d, &format!("vitre-{nom}-1460-420.png"), w, ht, &deux);
        // même point du bureau dans les deux images, hors des panneaux : colonne vide de droite
        let (mut n, mut egaux) = (0, 0);
        for y in 70..600usize {
            for x in 895..990usize {
                let (x1, y1) = (x as i32 + 1460 - 1500, y as i32 + 420 - 300);
                if (885..1000).contains(&x1) && (0..ht as i32).contains(&y1) {
                    n += 1;
                    egaux += (un[y1 as usize * w + x1 as usize] == deux[y * w + x]) as usize;
                }
            }
        }
        println!("{nom} : {egaux}/{n} points du bureau identiques après déplacement");
        // coût d'une image du fond seul
        let mut buf = vec![0u32; w * ht];
        let t = Instant::now();
        for i in 0..300 {
            h.borrow_mut().set_origine(Some((1460 + i, 420)));
            h.borrow_mut().composer(&b.ctx, &mut buf, w, ht);
        }
        println!("{nom} : composer {:.3} ms par image", t.elapsed().as_secs_f64() * 1000.0 / 300.0);
    }
    // à cheval sur le bord du bureau
    let mut b = Banc::new(w, ht);
    let h = std::cell::RefCell::new(habillage(&b.ctx, ModeTheme::Sombre, Some((-150, 900))));
    let v = pret(&mut b, &h);
    png(d, "vitre-bord.png", w, ht, &v);
}

/// Vérité : ce que Windows a vraiment dessiné, lu dans la fenêtre du bureau (cachée ou non par
/// les autres), sans rien afficher.
fn verite(d: &Path) {
    use windows_sys::Win32::Graphics::Gdi::*;
    use windows_sys::Win32::Storage::Xps::PrintWindow;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    unsafe {
        windows_sys::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(windows_sys::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let nom: Vec<u16> = "Progman\0".encode_utf16().collect();
        let f = FindWindowW(nom.as_ptr(), std::ptr::null());
        let mut r = std::mem::zeroed();
        GetWindowRect(f, &mut r);
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let dc = CreateCompatibleDC(std::ptr::null_mut());
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        (bi.bmiHeader.biWidth, bi.bmiHeader.biHeight, bi.bmiHeader.biPlanes, bi.bmiHeader.biBitCount) = (w, -h, 1, 32);
        let mut bits = std::ptr::null_mut();
        let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        SelectObject(dc, bmp);
        let ok = PrintWindow(f, dc, 2);
        GdiFlush();
        let px = std::slice::from_raw_parts(bits as *const u32, (w * h) as usize);
        let vrai = bureau::lire().unwrap();
        println!("bureau {w}×{h} (PrintWindow {ok}) : {vrai:?}");
        // notre image du même écran, sans verre
        let ctx = Context::default();
        let mut hab = habillage(&ctx, ModeTheme::Sombre, Some((r.left, r.top)));
        let mut buf = vec![0u32; (w * h) as usize];
        while hab.calques().is_none() && hab.erreur().is_none() {
            let mut o = ctx.run_ui(Default::default(), |ui| hab.debut(ui.ctx()));
            o.textures_delta.clear();
            hab.composer(&ctx, &mut buf, w as usize, h as usize);
            std::thread::sleep(Duration::from_millis(10));
        }
        hab.composer(&ctx, &mut buf, w as usize, h as usize);
        // écart moyen par canal pour plusieurs décalages : le plus petit doit être (0, 0)
        let ecart = |dx: i32, dy: i32| {
            let (mut s, mut n) = (0u64, 0u64);
            for y in (200..h - 200).step_by(7) {
                for x in (600..w - 200).step_by(7) {
                    let (a, b) = (px[(y * w + x) as usize], buf[((y + dy) * w + x + dx) as usize]);
                    for k in [0, 8, 16] {
                        s += (a >> k & 255).abs_diff(b >> k & 255) as u64;
                    }
                    n += 3;
                }
            }
            s as f64 / n as f64
        };
        for (dx, dy) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1), (8, 0), (0, 8)] {
            println!("écart avec le vrai bureau, décalage {dx},{dy} : {:.3} / 255", ecart(dx, dy));
        }
        png(d, "bureau-windows.png", w as usize, h as usize, &px.iter().map(|p| p & 0xFFFFFF).collect::<Vec<_>>());
        png(d, "bureau-socle.png", w as usize, h as usize, &buf);
    }
}

fn memoire(apres: bool) {
    use windows_sys::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let lire = || unsafe {
        let mut m: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
        GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut m).cast::<PROCESS_MEMORY_COUNTERS>(), size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32);
        (m.PrivateUsage as f64 / 1048576.0, m.WorkingSetSize as f64 / 1048576.0)
    };
    let mut b = Banc::new(1600, 1000);
    let h = std::cell::RefCell::new(habillage(&b.ctx, ModeTheme::Sombre, apres.then_some((1500, 200))));
    b.image(vec![], |ui| ui.ctx().request_repaint(), |_, _, _, _| {});
    let vide = lire();
    pret(&mut b, &h);
    std::thread::sleep(Duration::from_millis(500));
    let plein = lire();
    println!("{} : privée {:.1} → {:.1} Mo (+{:.1}) · en RAM {:.1} → {:.1} Mo (+{:.1})", if apres { "après (calé sur le bureau)" } else { "avant (étiré)" }, vide.0, plein.0, plein.0 - vide.0, vide.1, plein.1, plein.1 - vide.1);
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a.first().map(String::as_str) {
        Some("images") => {
            let d = Path::new(&a[1]);
            std::fs::create_dir_all(d).unwrap();
            selecteurs(d);
            loupe(d);
            vitre(d);
            verite(d);
        }
        Some("memoire") => memoire(a.get(1).is_some_and(|x| x == "apres")),
        _ => eprintln!("images <dossier> | memoire avant|apres"),
    }
}
