//! Le fond « Windows » tient-il en place quand la fenêtre bouge ? Vraie fenêtre, **invisible**
//! (opacité 0, sans focus, règle n° 0), déplacée par `SetWindowPos` depuis un autre thread. Un
//! observateur relit en continu la place de la fenêtre et ses pixels, et les compare au fond
//! d'écran à cet endroit : il dit à quels moments, entre deux rafraîchissements, l'image est fausse.
//!
//! `cargo run --release --example banc_deplacement --features full -- avant|apres [largeur hauteur]`
use egui_software_backend::{BufferMutRef, ColorFieldOrder, EguiSoftwareRender};
use socle::theme::fond::{Fond, Source};
use socle::theme::{Apparence, Habillage, ModeTheme, bureau, identite};
use std::cell::{Cell, RefCell};
use std::num::NonZeroU32;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{POINT, RECT};
use windows_sys::Win32::Graphics::Dwm::DwmFlush;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{Window, WindowId};

/// Bande sans interface où l'observateur lit les pixels (en haut, pixels physiques).
const BANDE: i32 = 4;
const N: usize = 256;

struct Banc {
    apres: bool,
    taille: (u32, u32),
    ctx: egui::Context,
    f: Option<Fenetre>,
    images: Rc<Cell<(u32, f64)>>,
    peint: (u32, f64),
    fini: Arc<AtomicBool>,
    lance: bool,
}

struct Fenetre {
    w: Rc<Window>,
    egui: egui_winit::State,
    surface: softbuffer::Surface<Rc<Window>, Rc<Window>>,
    rendu: Rc<RefCell<EguiSoftwareRender>>,
    hab: Habillage,
    hwnd: isize,
}

/// Une interface de la taille d'une vraie : panneau latéral, barre, 45 lignes de 4 colonnes.
fn interface(ui: &mut egui::Ui, h: &mut Habillage) {
    h.debut(ui.ctx());
    let r = ui.max_rect();
    let haut = r.min.y + 16.0;
    for (r, lignes, colonnes) in [(egui::Rect::from_min_max(egui::pos2(16.0, haut), egui::pos2(260.0, r.max.y - 16.0)), 24, 1), (egui::Rect::from_min_max(egui::pos2(280.0, haut), r.max - egui::vec2(16.0, 16.0)), 45, 4)] {
        h.marquer(ui.ctx(), r, 14.0);
        ui.painter().rect_stroke(r, 14.0, egui::Stroke::new(1.0, egui::Color32::from_white_alpha(40)), egui::StrokeKind::Inside);
        for l in 0..lignes {
            let y = r.min.y + 14.0 + l as f32 * 26.0;
            if y + 26.0 > r.max.y {
                break;
            }
            if l % 7 == 3 {
                ui.painter().rect_filled(egui::Rect::from_min_size(egui::pos2(r.min.x + 8.0, y), egui::vec2(r.width() - 16.0, 25.0)), 6.0, h.palette().hover_bg);
            }
            for c in 0..colonnes {
                ui.painter().text(egui::pos2(r.min.x + 20.0 + c as f32 * r.width() / colonnes as f32, y + 4.0), egui::Align2::LEFT_TOP, format!("Document numéro {l} colonne {c}.txt"), egui::FontId::proportional(14.0), h.palette().text);
            }
        }
    }
}

impl Banc {
    fn peindre(&mut self) {
        let Some(f) = &mut self.f else { return };
        let t = Instant::now();
        let s = f.w.inner_size();
        let (Some(w), Some(h)) = (NonZeroU32::new(s.width), NonZeroU32::new(s.height)) else { return };
        let raw = f.egui.take_egui_input(&f.w);
        let mut out = self.ctx.run_ui(raw, |ui| interface(ui, &mut f.hab));
        let prims = self.ctx.tessellate(std::mem::take(&mut out.shapes), out.pixels_per_point);
        f.surface.resize(w, h).unwrap();
        let mut buf = f.surface.buffer_mut().unwrap();
        f.hab.composer(&self.ctx, &mut buf, w.get() as usize, h.get() as usize);
        f.rendu.borrow_mut().render(&mut BufferMutRef::new(bytemuck::cast_slice_mut(&mut buf[..]), w.get() as usize, h.get() as usize), &prims, &out.textures_delta, out.pixels_per_point);
        out.textures_delta.clear();
        buf.present().unwrap();
        if f.hab.calques().is_some() {
            self.peint = (self.peint.0 + 1, self.peint.1 + t.elapsed().as_secs_f64() * 1000.0);
            if !self.lance && self.peint.0 > 3 {
                self.lance = true;
                self.peint = (0, 0.0);
                self.images.set((0, 0.0));
                let (hwnd, fini) = (f.hwnd, self.fini.clone());
                std::thread::spawn(move || {
                    observer(hwnd, &fini);
                    fini.store(true, Ordering::Release);
                    unsafe { PostMessageW(hwnd as _, WM_CLOSE, 0, 0) };
                });
            }
        }
        if !self.lance {
            std::thread::sleep(Duration::from_millis(10));
            f.w.request_redraw();
        }
    }
}

/// Déplace la fenêtre pendant 6 s et juge l'accord entre sa place et ses pixels.
fn observer(hwnd: isize, _: &AtomicBool) {
    socle_dpi();
    let vrai = bureau::lire().unwrap();
    let e = vrai.ecrans[0].clone();
    let img = socle::images::decode(e.image.as_ref().expect("fond d'écran"), &socle::Cancel::new()).unwrap();
    let px = Arc::new(bureau::dessiner_ecran(&img, img.dimensions(), vrai.mode, e.rect, e.rect, vrai.couleur));
    drop(img);
    let stop = Arc::new(AtomicBool::new(false));
    let vsync = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let t0 = Instant::now();
    let (s2, v2) = (stop.clone(), vsync.clone());
    // rafraîchissements de l'écran
    let battement = std::thread::spawn(move || {
        let mut d = Vec::new();
        while !s2.load(Ordering::Acquire) {
            unsafe { DwmFlush() };
            let t = t0.elapsed().as_nanos() as u64;
            d.push((t - v2.swap(t, Ordering::AcqRel)) as f64 / 1e6);
        }
        d.sort_by(f64::total_cmp);
        d[d.len() / 2]
    });
    let s3 = stop.clone();
    // la souris : une place par milliseconde, va-et-vient rapide
    let souris = std::thread::spawn(move || {
        socle_dpi();
        let t = Instant::now();
        let mut n = 0u32;
        while !s3.load(Ordering::Acquire) {
            let a = t.elapsed().as_secs_f32();
            let (x, y) = (300 + (a * 2.1).sin().mul_add(250.0, 250.0) as i32, 10 + (a * 1.3).sin().mul_add(40.0, 40.0) as i32);
            unsafe { SetWindowPos(hwnd as _, std::ptr::null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
            n += 1;
            std::thread::sleep(Duration::from_millis(1));
        }
        n
    });
    let mut faux = [0u32; 10];
    let mut total = [0u32; 10];
    let mut ecart_max = 0;
    let mut periode = 8.0f64;
    let mut buf = [0u32; N];
    unsafe {
        let dc = CreateCompatibleDC(std::ptr::null_mut());
        let mut b: BITMAPINFO = std::mem::zeroed();
        b.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        (b.bmiHeader.biWidth, b.bmiHeader.biHeight, b.bmiHeader.biPlanes, b.bmiHeader.biBitCount) = (N as i32, -1, 1, 32);
        let mut bits = std::ptr::null_mut();
        let bmp = CreateDIBSection(dc, &b, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        SelectObject(dc, bmp);
        let place = || {
            let mut p = POINT { x: 0, y: 0 };
            ClientToScreen(hwnd as _, &mut p);
            (p.x, p.y)
        };
        let (mut dernier, mut vus) = (0, Vec::new());
        while t0.elapsed() < Duration::from_secs(6) {
            let t = t0.elapsed().as_nanos() as u64;
            let v = vsync.load(Ordering::Acquire);
            if v != dernier {
                if dernier > 0 {
                    vus.push((v - dernier) as f64 / 1e6);
                    periode = vus.iter().sum::<f64>() / vus.len() as f64;
                }
                dernier = v;
            }
            let avant = place();
            let wdc = GetDC(hwnd as _);
            BitBlt(dc, 0, 0, N as i32, 1, wdc, 400, BANDE, SRCCOPY);
            ReleaseDC(hwnd as _, wdc);
            GdiFlush();
            std::ptr::copy_nonoverlapping(bits as *const u32, buf.as_mut_ptr(), N);
            if place() != avant || v == 0 {
                continue; // a bougé pendant la lecture : rien à conclure
            }
            let ecart = |dx: i32, dy: i32| {
                let (x, y) = (avant.0 + 400 + dx - e.rect.x0, avant.1 + BANDE + dy - e.rect.y0);
                if x < 0 || y < 0 || x as u32 + N as u32 > e.rect.w() || y as u32 >= e.rect.h() {
                    return u32::MAX;
                }
                let o = y as usize * e.rect.w() as usize + x as usize;
                px[o..o + N].iter().zip(&buf).map(|(a, b)| (a & 255).abs_diff(b & 255) + (a >> 8 & 255).abs_diff(b >> 8 & 255)).sum::<u32>() / N as u32
            };
            let k = (((t - v) as f64 / 1e6 / periode * 10.0) as usize).min(9);
            total[k] += 1;
            if ecart(0, 0) > 4 {
                faux[k] += 1;
                for d in 1..80 {
                    if ecart(d, 0).min(ecart(-d, 0)) <= 4 {
                        ecart_max = ecart_max.max(d);
                        break;
                    }
                }
            }
        }
    }
    stop.store(true, Ordering::Release);
    let (n, p) = (souris.join().unwrap(), battement.join().unwrap());
    println!("écran : un rafraîchissement toutes les {p:.2} ms · {n} déplacements en 6 s ({:.2} ms chacun)", 6000.0 / n as f64);
    println!("image fausse, selon le moment entre deux rafraîchissements : {}", (0..10).map(|k| format!("{:.0} %", 100.0 * faux[k] as f64 / total[k].max(1) as f64)).collect::<Vec<_>>().join(" · "));
    let (f, t) = (faux.iter().sum::<u32>(), total.iter().sum::<u32>());
    println!("image fausse {:.1} % du temps ({t} lectures), écart le plus grand vu : {ecart_max} px", 100.0 * f as f64 / t as f64);
}

fn socle_dpi() {
    use windows_sys::Win32::UI::HiDpi::*;
    unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

impl ApplicationHandler for Banc {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        let w = Rc::new(el.create_window(Window::default_attributes().with_decorations(false).with_active(false).with_visible(false).with_inner_size(winit::dpi::PhysicalSize::new(self.taille.0, self.taille.1)).with_position(winit::dpi::PhysicalPosition::new(300, 10))).unwrap());
        let RawWindowHandle::Win32(h) = w.window_handle().unwrap().as_raw() else { return };
        let hwnd = h.hwnd.get();
        socle::testmode::hide(hwnd);
        let sctx = softbuffer::Context::new(w.clone()).unwrap();
        let surface = softbuffer::Surface::new(&sctx, w.clone()).unwrap();
        socle::theme::install_fonts(&self.ctx);
        let a = Apparence { theme: Some(ModeTheme::Sombre), fond: Some(Fond { source: Source::FondWindows, ..Fond::default() }), ..Apparence::default() };
        let mut hab = Habillage::new(&self.ctx, identite::EXPLORATEUR, a, true);
        hab.set_dossier_cache("SocleBanc");
        hab.set_dossier_socle(std::env::temp_dir().join("socle-banc"));
        hab.set_fenetre(hwnd);
        let rendu = Rc::new(RefCell::new(EguiSoftwareRender::new(ColorFieldOrder::Bgra)));
        if self.apres {
            let (r, n) = (rendu.clone(), self.images.clone());
            hab.suivre(move |px, w, h| {
                let t = Instant::now();
                if let Ok(mut r) = r.try_borrow_mut() {
                    r.blit_canvas_to_buffer(&mut BufferMutRef::new(bytemuck::cast_slice_mut(px), w, h));
                }
                let (k, s) = n.get();
                n.set((k + 1, s + t.elapsed().as_secs_f64() * 1000.0));
            });
        }
        let egui = egui_winit::State::new(self.ctx.clone(), egui::ViewportId::ROOT, &w, None, None, None);
        w.request_redraw();
        self.f = Some(Fenetre { w, egui, surface, rendu, hab, hwnd });
        el.set_control_flow(ControlFlow::Wait);
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, e: WindowEvent) {
        match e {
            WindowEvent::RedrawRequested => self.peindre(),
            WindowEvent::Moved(_) => {
                if let Some(f) = self.f.as_ref().filter(|f| f.hab.suit_le_bureau()) {
                    f.w.request_redraw();
                }
            }
            WindowEvent::CloseRequested if self.fini.load(Ordering::Acquire) => el.exit(),
            _ => {}
        }
        let mut r: RECT = unsafe { std::mem::zeroed() };
        if let Some(f) = &self.f {
            unsafe { GetWindowRect(f.hwnd as _, &mut r) };
        }
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n = |i: usize, d| a.get(i).and_then(|s| s.parse().ok()).unwrap_or(d);
    socle::testmode::low_priority();
    let mut b = Banc { apres: a.first().is_some_and(|s| s == "apres"), taille: (n(1, 2560), n(2, 1300)), ctx: egui::Context::default(), f: None, images: Rc::default(), peint: (0, 0.0), fini: Arc::default(), lance: false };
    println!("--- {} · fenêtre {}×{}", if b.apres { "après" } else { "avant" }, b.taille.0, b.taille.1);
    EventLoop::new().unwrap().run_app(&mut b).unwrap();
    let (n, p, q) = socle::theme::suivi::mesures();
    println!("socle : {n} images, préparer {p:.2} ms, poser {q:.2} ms");
    println!("interface redessinée en entier {} fois ({:.1} ms chacune) · interface reposée {} fois ({:.2} ms chacune)", b.peint.0, b.peint.1 / b.peint.0.max(1) as f64, b.images.get().0, b.images.get().1 / b.images.get().0.max(1) as f64);
}
