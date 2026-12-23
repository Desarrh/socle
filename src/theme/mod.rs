//! Thème commun : palettes « crème » (clair) et « bleu nuit » (sombre), 19 rôles nommés,
//! application aux `Visuals` d'egui et polices Windows (Segoe UI, Bold, Emoji, Symbol, Consolas).
//!
//! Source : `explorateur/src/theme.rs` (référence de style), complétée par la version du lecteur
//! et de Tube (famille `bold` + police emoji). Les 4 copies étaient identiques par ailleurs.
use egui::{Color32, CornerRadius, Stroke, Visuals};

pub mod anim;
pub mod couleur;

#[cfg(feature = "habillage")]
pub mod bureau;
#[cfg(feature = "habillage")]
mod fin;
#[cfg(feature = "habillage")]
pub mod fond;
#[cfg(feature = "habillage")]
pub mod habillage;
#[cfg(feature = "habillage")]
pub mod identite;
#[cfg(feature = "habillage")]
pub mod perso;
#[cfg(feature = "habillage")]
pub mod pipette;
#[cfg(feature = "habillage")]
pub mod selecteur;
#[cfg(feature = "habillage")]
#[doc(hidden)]
pub mod suivi;
#[cfg(feature = "habillage")]
pub use habillage::{Apparence, Aspect, CouleursTheme, Habillage, Vitre, ModeAccent, ModeTheme, Retour, verre};
#[cfg(feature = "habillage")]
pub use perso::{Densite, ModeNuit, ProfilNuit};

/// Tailles de texte communes (DIRECTION.md §3).
pub mod taille {
    /// Titres, onglets.
    pub const TITRE: f32 = 15.0;
    /// Texte courant.
    pub const TEXTE: f32 = 13.5;
    /// Métadonnées, colonnes.
    pub const META: f32 = 12.5;
    /// Barre d'état.
    pub const ETAT: f32 = 12.0;
    /// En-têtes en MAJUSCULES, couleur `muted`.
    pub const ENTETE: f32 = 11.0;
}

/// Arrondis communs.
pub mod arrondi {
    pub const WIDGET: u8 = 6;
    pub const MENU: u8 = 8;
    pub const MINIATURE: u8 = 8;
    pub const FENETRE: u8 = 10;
    pub const ONGLET: u8 = 10;
    pub const CARTE: u8 = 12;
}

/// Dimensions communes.
pub mod dim {
    /// Hauteur d'une ligne de liste.
    pub const LIGNE: f32 = 28.0;
    /// Côté d'un bouton d'outil.
    pub const BOUTON_OUTIL: f32 = 32.0;
}

/// Famille de police grasse (Segoe UI Bold), installée par [`install_fonts`].
pub fn bold() -> egui::FontFamily {
    egui::FontFamily::Name("bold".into())
}

/// Famille « affiche » (Segoe UI Black) pour les grands titres, installée par
/// [`install_display`]. Sans elle, egui retomberait sur une famille inconnue : n'utiliser
/// qu'après l'installation.
pub fn display() -> egui::FontFamily {
    egui::FontFamily::Name("display".into())
}

/// Ajoute Segoe UI Black pour les titres « affiche » des applis dont
/// l'identité le demande. Famille [`display`] ; repli sur Segoe UI pour les glyphes absents.
pub fn install_display(ctx: &egui::Context) -> bool {
    let Some(police) = police_windows("seguibl.ttf") else { return false };
    ctx.add_font(egui::epaint::text::FontInsert::new(
        "segoe-black",
        police,
        vec![egui::epaint::text::InsertFontFamily { family: display(), priority: egui::epaint::text::FontPriority::Highest }],
    ));
    true
}

/// Vrai si Windows est en thème sombre (connu d'egui-winit au lancement). `None` = inconnu → clair.
pub fn system_dark(ctx: &egui::Context) -> bool {
    ctx.system_theme() == Some(egui::Theme::Dark)
}

/// Mélange linéaire de deux couleurs (`t` = 0 → `a`, 1 → `b`). Sert au fondu de l'état « live ».
pub fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    // les composantes de Color32 portent déjà la transparence
    Color32::from_rgba_premultiplied(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()), l(a.a(), b.a()))
}

/// Les 19 rôles de couleur (+ `dark`). Table complète : `explorateur/STACK.md` §4.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color32,
    pub chrome: Color32,
    pub surface: Color32,
    pub side: Color32,
    pub code: Color32,
    pub border: Color32,
    pub soft: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub live: Color32,
    pub add: Color32,
    pub del: Color32,
    pub add_bg: Color32,
    pub del_bg: Color32,
    pub live_bg: Color32,
    pub sel_bg: Color32,
    pub hover_bg: Color32,
    /// Fond des fenêtres posées par-dessus (palette Ctrl+K, modales, listes) : toujours
    /// opaque, même quand le verre est transparent.
    pub popup: Color32,
}

/// `0xRRGGBB` → couleur opaque.
pub const fn hex(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

/// Clair : crème. Sombre : bleu nuit.
pub fn palette(dark: bool) -> Palette {
    if dark {
        Palette {
            dark,
            bg: hex(0x0F1B2D),
            chrome: hex(0x0B1525),
            surface: hex(0x13223A),
            side: hex(0x101D31),
            code: hex(0x0D182A),
            border: hex(0x243756),
            soft: hex(0x1C2D48),
            text: hex(0xE7ECF4),
            muted: hex(0x9FB0C8),
            accent: hex(0x6FA8FF),
            on_accent: hex(0x0B1525),
            live: hex(0xF2A65A),
            add: hex(0x7FD49C),
            del: hex(0xF0A7A7),
            add_bg: hex(0x123024),
            del_bg: hex(0x341C24),
            live_bg: hex(0x2A2420),
            sel_bg: hex(0x23406B),
            hover_bg: hex(0x182A44),
            popup: hex(0x13223A),
        }
    } else {
        Palette {
            dark,
            bg: hex(0xEFE6D3),
            chrome: hex(0xE4D8BF),
            surface: hex(0xF5EDDC),
            side: hex(0xEEE4CF),
            code: hex(0xF7F0E1),
            border: hex(0xD6C8AA),
            soft: hex(0xE8DCC3),
            text: hex(0x2A2620),
            muted: hex(0x625846),
            accent: hex(0x2E5E9E),
            on_accent: hex(0xFFFFFF),
            live: hex(0xA9561A),
            add: hex(0x2F7346),
            del: hex(0xA83434),
            add_bg: hex(0xE0EBD6),
            del_bg: hex(0xF2DCD4),
            live_bg: hex(0xF1DFC4),
            sel_bg: hex(0xD5DDE6),
            hover_bg: hex(0xEBE1CB),
            popup: hex(0xF5EDDC),
        }
    }
}

/// Palette « Personnalisé » tirée de deux couleurs : `principale` (fond de la fenêtre) et
/// `secondaire` (panneaux, cartes, champs). Le texte, le texte secondaire et les états
/// (survol, sélection, bordures, ajouts / suppressions) en sont déduits pour rester lisibles
/// sur les deux. Rend aussi le pire contraste du texte courant (< 4,5 : peu lisible).
pub fn palette_perso(principale: Color32, secondaire: Color32) -> (Palette, f32) {
    use couleur::contraste;
    let (bg, surface) = (principale, secondaire);
    let pire = |t: Color32| contraste(t, bg).min(contraste(t, surface));
    // texte : le clair ou le foncé qui se lit le mieux sur les deux couleurs
    let (clair, fonce) = (hex(0xF2F4F7), hex(0x16181D));
    let dark = pire(clair) >= pire(fonce);
    let text = if dark { clair } else { fonce };
    // texte secondaire : le plus proche des surfaces qui garde 4,5 (sinon le texte lui-même)
    let mut muted = text;
    for k in (1..=9).rev() {
        let m = blend(text, surface, k as f32 * 0.05);
        if pire(m) >= 4.5 {
            muted = m;
            break;
        }
    }
    let base = palette(dark);
    let vers = |t: f32| blend(surface, text, t);
    let p = Palette {
        dark,
        bg,
        chrome: blend(bg, if dark { Color32::BLACK } else { text }, 0.08),
        surface,
        side: blend(bg, surface, 0.5),
        code: blend(surface, bg, 0.6),
        border: vers(0.18),
        soft: vers(0.07),
        text,
        muted,
        accent: base.accent,
        on_accent: base.on_accent,
        live: base.live,
        add: base.add,
        del: base.del,
        add_bg: blend(surface, base.add, 0.18),
        del_bg: blend(surface, base.del, 0.18),
        live_bg: blend(surface, base.live, 0.18),
        sel_bg: vers(0.16),
        hover_bg: vers(0.11),
        popup: surface,
    };
    (p, pire(text))
}

/// Applique la palette aux `Visuals` egui (arrondis 6/8/10, sélection = accent à 35 %).
pub fn apply(ctx: &egui::Context, p: &Palette) {
    let mut v = if p.dark { Visuals::dark() } else { Visuals::light() };
    v.panel_fill = p.surface;
    v.window_fill = p.surface;
    v.faint_bg_color = p.side;
    v.extreme_bg_color = p.code;
    v.text_edit_bg_color = Some(p.champ());
    v.code_bg_color = p.code;
    v.hyperlink_color = p.accent;
    v.override_text_color = Some(p.text);
    v.window_stroke = Stroke::new(1.0, p.border);
    v.selection.bg_fill = p.accent.gamma_multiply(0.35);
    v.selection.stroke = Stroke::new(1.0, p.accent);
    let r = CornerRadius::same(6);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = p.surface;
    w.noninteractive.weak_bg_fill = p.surface;
    w.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    w.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    w.inactive.bg_fill = p.case();
    w.inactive.weak_bg_fill = p.soft;
    w.inactive.bg_stroke = Stroke::NONE;
    w.inactive.fg_stroke = Stroke::new(1.0, p.text);
    w.hovered.bg_fill = blend(p.border, p.muted, 0.38);
    w.hovered.weak_bg_fill = p.hover_bg;
    w.hovered.bg_stroke = Stroke::new(1.0, p.border);
    w.hovered.fg_stroke = Stroke::new(1.0, p.text);
    w.active.bg_fill = blend(p.border, p.muted, 0.5);
    w.active.weak_bg_fill = p.sel_bg;
    w.active.bg_stroke = Stroke::new(1.0, p.accent);
    w.active.fg_stroke = Stroke::new(1.0, p.text);
    w.open.bg_fill = p.soft;
    w.open.weak_bg_fill = p.soft;
    for s in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
        s.corner_radius = r;
    }
    v.menu_corner_radius = CornerRadius::same(8);
    v.window_corner_radius = CornerRadius::same(10);
    let th = if p.dark { egui::Theme::Dark } else { egui::Theme::Light };
    ctx.set_theme(th);
    ctx.set_visuals_of(th, v);
}

/// Polices facultatives : chacune coûte de la RAM (le fichier entier reste en mémoire), et les
/// apps dessinent leurs pictogrammes en icônes vectorielles. Mesures dans STACK.md §2.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FontOptions {
    /// Segoe UI Bold (~1 Mo) pour la famille `bold`. Sans lui, `bold` est un alias de Segoe UI
    /// normal (même rendu, aucun coût) : le code qui l'utilise marche toujours.
    pub bold: bool,
    /// Segoe UI Emoji (~13 Mo, projetés) : seulement si l'app affiche des emoji venus de
    /// l'extérieur (titres YouTube, noms de fichiers…).
    pub emoji: bool,
    /// Segoe UI Symbol (~2,5 Mo) en secours : flèches, ⋯, ●, symboles techniques. Activé par
    /// défaut comme dans l'explorateur d'origine.
    pub symbols: bool,
}

impl Default for FontOptions {
    /// Ni gras ni emoji ; symboles oui (ce que chargeait l'explorateur avant le socle).
    fn default() -> Self {
        FontOptions { bold: false, emoji: false, symbols: true }
    }
}

/// Installe Segoe UI et Consolas, plus les polices choisies par défaut (`FontOptions::default()`).
/// À appeler une fois au démarrage.
pub fn install_fonts(ctx: &egui::Context) {
    install_fonts_with(ctx, FontOptions::default());
}

/// Installe Segoe UI, Consolas et les polices facultatives demandées.
pub fn install_fonts_with(ctx: &egui::Context, opt: FontOptions) {
    ctx.set_fonts(font_definitions(opt));
    #[cfg(feature = "icons")]
    crate::icons::set_bold_available(true);
}

/// Police de `C:\Windows\Fonts`, projetée en mémoire jusqu'à la fin du programme : ses pages sont
/// celles du cache de Windows, partagées entre les applis, et ne comptent pas dans la mémoire de
/// celle-ci. Lue normalement si la projection échoue.
fn police_windows(nom: &str) -> Option<egui::FontData> {
    let chemin = std::path::Path::new(r"C:\Windows\Fonts").join(nom);
    #[cfg(windows)]
    if let Some(vue) = projeter(&chemin) {
        return Some(egui::FontData::from_static(vue));
    }
    std::fs::read(chemin).ok().map(egui::FontData::from_owned)
}

/// Contenu d'un fichier que rien ne modifie, sans le copier. Une seule vue par fichier, gardée
/// jusqu'à la fin.
#[cfg(windows)]
fn projeter(chemin: &std::path::Path) -> Option<&'static [u8]> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Memory::{CreateFileMappingW, FILE_MAP_READ, MapViewOfFile, PAGE_READONLY};
    static VUES: std::sync::Mutex<Vec<(std::path::PathBuf, &'static [u8])>> = std::sync::Mutex::new(Vec::new());
    let mut vues = VUES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, v)) = vues.iter().find(|(p, _)| p == chemin) {
        return Some(v);
    }
    let f = std::fs::File::open(chemin).ok()?;
    let n = usize::try_from(f.metadata().ok()?.len()).ok().filter(|n| *n > 0)?;
    // la vue garde le fichier ouvert : Windows refuse alors de le raccourcir, elle reste valide
    let vue = unsafe {
        let m = CreateFileMappingW(f.as_raw_handle(), std::ptr::null(), PAGE_READONLY, 0, 0, std::ptr::null());
        if m.is_null() {
            return None;
        }
        let v = MapViewOfFile(m, FILE_MAP_READ, 0, 0, n);
        CloseHandle(m);
        if v.Value.is_null() {
            return None;
        }
        std::slice::from_raw_parts(v.Value.cast::<u8>(), n)
    };
    vues.push((chemin.to_path_buf(), vue));
    Some(vue)
}

/// Définitions de polices (séparé pour les tests et la mesure de RAM).
pub fn font_definitions(opt: FontOptions) -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();
    if let Some(bytes) = police_windows("segoeui.ttf") {
        fonts.font_data.insert("segoe".into(), bytes.into());
        fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "segoe".into());
    }
    if let Some(bytes) = police_windows("consola.ttf") {
        fonts.font_data.insert("consolas".into(), bytes.into());
        fonts.families.entry(egui::FontFamily::Monospace).or_default().insert(0, "consolas".into());
    }
    if opt.emoji {
        if let Some(bytes) = police_windows("seguiemj.ttf") {
            fonts.font_data.insert("emoji".into(), bytes.into());
            fonts.families.entry(egui::FontFamily::Proportional).or_default().push("emoji".into());
        }
    }
    if opt.symbols {
        if let Some(bytes) = police_windows("seguisym.ttf") {
            fonts.font_data.insert("segsym".into(), bytes.into());
            fonts.families.entry(egui::FontFamily::Proportional).or_default().push("segsym".into());
        }
    }
    // Famille `bold` : toujours définie (sinon egui paniquerait), vrai gras seulement sur demande.
    let mut bold = Vec::new();
    if opt.bold {
        if let Some(bytes) = police_windows("segoeuib.ttf") {
            fonts.font_data.insert("segoe-bold".into(), bytes.into());
            bold.push("segoe-bold".to_string());
        }
    }
    bold.extend(fonts.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default());
    fonts.families.insert(egui::FontFamily::Name("bold".into()), bold);
    fonts
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tasks O3 : les polices de Windows sont projetées, une seule fois, et identiques au fichier.
    #[cfg(windows)]
    #[test]
    fn polices_projetees() {
        let (a, b) = (font_definitions(FontOptions::default()), font_definitions(FontOptions::default()));
        for (n, f) in [("segoe", "segoeui.ttf"), ("consolas", "consola.ttf"), ("segsym", "seguisym.ttf")] {
            let (va, vb): (&[u8], &[u8]) = ((*a.font_data[n].font).as_ref(), (*b.font_data[n].font).as_ref());
            assert_eq!(va.as_ptr(), vb.as_ptr(), "{n} : une copie par appel");
            assert!(va == std::fs::read(std::path::Path::new(r"C:\Windows\Fonts").join(f)).unwrap(), "{n}");
        }
        assert!(projeter(std::path::Path::new(r"C:\Windows\Fonts\absente.ttf")).is_none());
    }

    #[test]
    fn polices_par_defaut_legeres() {
        let f = font_definitions(FontOptions::default());
        assert!(!f.font_data.contains_key("emoji"), "pas d'emoji par défaut (13 Mo)");
        assert!(!f.font_data.contains_key("segoe-bold"), "pas de gras par défaut");
        assert!(f.families.contains_key(&egui::FontFamily::Name("bold".into())), "la famille bold existe quand même");
        let all = font_definitions(FontOptions { bold: true, emoji: true, symbols: true });
        assert!(all.font_data.contains_key("emoji") && all.font_data.contains_key("segoe-bold"));
        // rendu avec la famille bold sans gras installé : ne panique pas
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let _ = crate::image_d_essai(&ctx, Default::default(), |ui| {
            ui.label(egui::RichText::new("Titre").family(bold()));
        });
    }
}

#[cfg(test)]
mod tests_visuel {
    use super::couleur::contraste;
    use super::*;

    /// Control S1 et S2, Viewer V5 : un champ et une case se distinguent du panneau, et le texte
    /// (même secondaire) reste lisible dans le champ.
    #[test]
    fn champs_et_cases_visibles() {
        let perso = [(0x101010, 0x1C1C20), (0xFFFFFF, 0xF2F2F2), (0x2A2018, 0x3A2E24), (0xFFD7E5, 0xFFEAF2)];
        let toutes = [palette(false), palette(true)].into_iter().chain(perso.map(|(a, b)| palette_perso(hex(a), hex(b)).0));
        for p in toutes {
            let (ch, ca) = (contraste(p.champ(), p.surface), contraste(p.case(), p.surface));
            assert!(ch >= 1.2 && ca >= 1.6, "champ {ch:.2}, case {ca:.2} : {:?}", p.surface);
            assert!(contraste(p.text, p.champ()) >= 7.0 && contraste(p.muted, p.champ()) >= 3.6, "{:?}", p.surface);
            // la coche se lit dans sa case
            assert!(contraste(p.text, p.case()) >= 4.5, "{:?}", p.surface);
        }
    }

    /// Sur image : un mélange de deux voiles reste entre les deux, et la case se voit sur le verre.
    #[test]
    fn melange_de_couleurs_translucides() {
        let (a, b) = (Color32::WHITE.gamma_multiply(0.14), hex(0x9FB0C8));
        assert_eq!((blend(a, b, 0.0), blend(a, b, 1.0)), (a, b));
        let m = blend(a, b, 0.25);
        assert!(m.r() > a.r() && m.r() < b.r() && m.a() > a.a() && m.a() < 255, "{m:?}");
    }

    /// Launcher S2 : l'onglet choisi suit l'accent, et son texte reste lisible.
    #[test]
    fn onglet_choisi_suit_l_accent() {
        for dark in [false, true] {
            let mut p = palette(dark);
            let bleu = p.seg_on();
            for a in [0xFF6B9A, 0x3EE6A8, 0xFFB020, 0xC97CF0, 0xF5C84C] {
                p.accent = couleur::accent_lisible(hex(a), p.surface);
                assert_ne!(p.seg_on(), bleu);
                assert!(contraste(p.text, p.seg_on()) >= 4.5 && contraste(p.seg_on(), p.soft) >= 1.15, "{a:06X}");
            }
        }
    }
}

impl Palette {
    /// Couleur du bouton actif d'un contrôle segmenté : suit l'accent (`popup` est la surface
    /// opaque, même sur image).
    pub fn seg_on(&self) -> Color32 {
        blend(self.popup, self.accent, if self.dark { 0.26 } else { 0.35 })
    }
    /// Fond d'un champ de saisie : se détache du panneau sans contour. La couleur des bordures,
    /// adoucie si elle est trop marquée pour le texte d'aide (`muted`) ; sur image, `code`, plus
    /// opaque que le verre.
    pub fn champ(&self) -> Color32 {
        if self.border.a() < 255 {
            return self.code;
        }
        let (mut c, mut t) = (self.border, 1.0);
        while t > 0.3 && couleur::contraste(c, self.popup) > 1.36 {
            t -= 0.1;
            c = blend(self.popup, self.border, t);
        }
        c
    }
    /// Fond d'une case, d'un bouton rond, d'un rail de curseur : plus soutenu, car plus petit.
    pub fn case(&self) -> Color32 {
        blend(self.border, self.muted, 0.25)
    }
    /// Valeur `0x00RRGGBB` du fond, pour vider le tampon softbuffer avant le rendu.
    pub fn clear_u32(&self) -> u32 {
        ((self.bg.r() as u32) << 16) | ((self.bg.g() as u32) << 8) | self.bg.b() as u32
    }
}
