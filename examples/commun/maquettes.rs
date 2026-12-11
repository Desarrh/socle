// Socle commun des maquettes de la 2e vague :
// examples/maquettes_<appli>.rs (`include!("commun/maquettes.rs")`), puis `fn main() { lancer(catalogue) }`.
// Contient : le catalogue (`Maquette`), les petits composants (`verre`, `zone`, `texte`,
// `touche`, `curseur`, `interrupteur`, `miniature`, `tuile_appli`, `degrade_arrondi`…), et la
// boucle de rendu en fenêtre de test invisible avec capture PrintWindow et mesures.
#[allow(unused_imports)]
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
        let mut out = out;
        etat.hab.contour_texte(&self.ctx, &mut out.shapes);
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
        let mut hab = Habillage::new(&self.ctx, self.m.appli, app, self.m.sombre);
        // règle n° 0 : rien dans les dossiers des vraies applis
        hab.set_dossier_cache("SocleMaquettes");
        self.mes.hab_new = t.elapsed().as_secs_f64() * 1000.0;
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

/// Lance les maquettes : `tout <dossier>` (chacune en sombre et en clair, un processus par
/// capture), ou `<nom> <fichier.png> [sombre|clair]`.
fn lancer(catalogue: fn() -> Vec<Maquette>) {
    socle::testmode::low_priority();
    let args: Vec<String> = std::env::args().collect();
    let nom = args.get(1).cloned().unwrap_or_else(|| "tout".into());
    if nom == "tout" {
        let dossier = PathBuf::from(args.get(2).cloned().unwrap_or_else(|| r"C:\Dev\maquettes".into()));
        let exe = std::env::current_exe().expect("exe");
        for m in catalogue() {
            let appli = m.nom.split('-').next().unwrap_or("divers");
            for t in ["sombre", "clair"] {
                let sortie = dossier.join(appli).join(format!("{}-{t}.png", m.nom));
                let _ = std::process::Command::new(&exe).arg(m.nom).arg(&sortie).arg(t).status();
            }
        }
        return;
    }
    let Some(mut m) = catalogue().into_iter().find(|m| m.nom == nom) else {
        eprintln!("maquette inconnue : {nom}");
        return;
    };
    match args.get(3).map(String::as_str) {
        Some("sombre") => m.sombre = true,
        Some("clair") => m.sombre = false,
        _ => {}
    }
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
