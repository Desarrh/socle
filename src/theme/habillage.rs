//! **Habillage** d'une appli : fond d'image (par appli ou par vue), panneaux de verre lisibles,
//! accent tiré de l'image, identité, animations, onglet « Apparence », glisser-déposer d'une
//! image et commandes Ctrl+K.
//!
//! Branchement dans la boucle de rendu CPU des applis (winit + softbuffer) :
//! ```ignore
//! // au démarrage
//! let mut hab = Habillage::new(&ctx, theme::identite::EXPLORATEUR, reglages.apparence.clone(), sombre);
//! // dans run_ui, en premier
//! hab.debut(ui.ctx());
//! let p = *hab.palette();
//! hab.panneau(ui, egui::Margin::same(12), |ui| { /* contenu sur verre */ });
//! // après run_ui, à la place de `buf.fill(pal.clear_u32())`
//! hab.composer(&ctx, &mut buf, w, h);
//! renderer.render(...);
//! ```
//! Le fond est copié dans le tampon **avant** le rendu d'egui, qui dessine par-dessus.

use super::fond::{self, Calques, Fond, Source, Teintes, Zone};
use super::identite::Identite;
use super::{Palette, anim, couleur};
use crate::Cancel;
use crate::icons::Icon;
use crate::tr;
use crate::ui::Command;
use egui::{Color32, Context, CornerRadius, Frame, Id, InnerResponse, Margin, Rect, Stroke, TextureHandle, Ui};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

/// D'où vient la couleur d'accent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum ModeAccent {
    /// Tirée de l'image de fond (celle de l'appli s'il n'y a pas d'image colorée).
    #[default]
    Image,
    /// Celle de l'appli.
    Appli,
    /// Choisie (`0xRRGGBB`).
    Perso(u32),
}

/// Thème clair, sombre, ou celui de Windows (suivi en direct).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum ModeTheme {
    /// Suit Windows (Paramètres → Personnalisation → Couleurs), y compris quand il change.
    #[default]
    Auto,
    Clair,
    Sombre,
}

/// Réglages d'apparence, à garder dans les réglages de l'appli (`#[serde(default)]`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Apparence {
    /// Fond de l'appli ; `None` = fond par défaut de son identité.
    pub fond: Option<Fond>,
    /// Fonds propres à une vue (clé choisie par l'appli : « bureau », « dev », « son »…).
    pub vues: BTreeMap<String, Fond>,
    pub accent: ModeAccent,
    /// Thème ; `None` = thème de départ de l'identité de l'appli.
    pub theme: Option<ModeTheme>,
    /// Micro-animations (coupées de toute façon si Windows demande moins d'animations).
    pub animations: bool,
}

impl Default for Apparence {
    fn default() -> Self {
        Apparence { fond: None, vues: BTreeMap::new(), accent: ModeAccent::Image, theme: None, animations: true }
    }
}

/// Ce qu'une commande Ctrl+K d'apparence demande à l'appli.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Retour {
    /// Rien à faire de plus (réglage appliqué ; l'appli enregistre si [`Habillage::modifie`]).
    Fait,
    /// Ouvrir l'onglet « Apparence » des réglages.
    OuvrirApparence,
}

#[derive(Clone, Debug, PartialEq)]
struct Demande {
    fond: Fond,
    w: u32,
    h: u32,
    teintes: Teintes,
    /// Avance du diaporama (fond suivant ou minuterie).
    tour: u64,
}

type Resultat = (Demande, Result<(Calques, Option<Duration>), String>);

/// État d'habillage d'une appli.
pub struct Habillage {
    pub identite: Identite,
    pub apparence: Apparence,
    vue: String,
    sombre: bool,
    pal: Palette,
    calques: Option<Arc<Calques>>,
    demande_calques: Option<Demande>,
    en_cours: Option<(Demande, Cancel)>,
    retour: Arc<Mutex<Option<Resultat>>>,
    taille: (u32, u32),
    taille_depuis: Instant,
    tour: u64,
    diapo: Option<Instant>,
    erreur: Option<String>,
    apercu: Option<(usize, TextureHandle)>,
    modifie: bool,
    visuels_image: Option<bool>,
    /// Dossier du cache des fonds : `%LOCALAPPDATA%\<cache>\fonds` (l'`id` de l'identité).
    cache: String,
    /// Calques fournis par l'appli (capture d'écran floutée…) : ils remplacent le fond réglé.
    impose: bool,
}

fn id_zones() -> Id {
    Id::unique("socle.habillage.verre")
}

/// Déclare une zone de verre (en points) pour l'image en cours : le fond très flou et teinté
/// y sera copié avant le rendu. À appeler après avoir dessiné le panneau (son `rect`).
pub fn verre(ctx: &Context, rect: Rect, arrondi: f32) {
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Vec<(Rect, f32)>>(id_zones()).push((rect, arrondi)));
}

impl Habillage {
    /// Crée l'habillage et applique le thème. Rien n'est lu sur disque ici : le fond arrive au
    /// premier [`composer`](Self::composer), préparé sur un thread (démarrage inchangé).
    pub fn new(ctx: &Context, identite: Identite, apparence: Apparence, sombre: bool) -> Habillage {
        let mut h = Habillage {
            identite,
            apparence,
            vue: String::new(),
            sombre,
            pal: super::palette(sombre),
            calques: None,
            demande_calques: None,
            en_cours: None,
            retour: Arc::new(Mutex::new(None)),
            taille: (0, 0),
            taille_depuis: Instant::now(),
            tour: 0,
            diapo: None,
            erreur: None,
            apercu: None,
            modifie: false,
            visuels_image: None,
            cache: identite.id.to_string(),
            impose: false,
        };
        h.sombre = h.theme_voulu(ctx);
        h.pal = h.palette_base();
        h.appliquer(ctx);
        h
    }

    /// Change le dossier du cache des fonds (`%LOCALAPPDATA%\<nom>\fonds`) : tests et
    /// maquettes n'écrivent pas dans le dossier de la vraie appli.
    pub fn set_dossier_cache(&mut self, nom: &str) {
        self.cache = nom.to_string();
    }

    /// Couleurs à utiliser cette image (accent et surfaces adaptés au fond).
    pub fn palette(&self) -> &Palette {
        &self.pal
    }

    pub fn sombre(&self) -> bool {
        self.sombre
    }

    /// Mode de thème en vigueur (choix de l'utilisateur, sinon celui de l'identité).
    pub fn mode_theme(&self) -> ModeTheme {
        self.apparence.theme.unwrap_or(self.identite.perso.theme)
    }

    /// Choisit le thème (Auto suit Windows à chaque image, dans [`debut`](Self::debut)).
    pub fn set_mode_theme(&mut self, ctx: &Context, m: ModeTheme) {
        self.apparence.theme = Some(m);
        self.modifie = true;
        let s = self.theme_voulu(ctx);
        self.sombre = !s;
        self.set_sombre(ctx, s);
        ctx.request_repaint();
    }

    fn theme_voulu(&self, ctx: &Context) -> bool {
        match self.mode_theme() {
            ModeTheme::Auto => ctx.system_theme().map_or(self.sombre, |t| t == egui::Theme::Dark),
            ModeTheme::Clair => false,
            ModeTheme::Sombre => true,
        }
    }

    /// Palette du thème avant habillage : crème / bleu nuit, ou gris neutres si l'identité le
    /// demande (verre d'outil façon acrylique).
    pub fn palette_base(&self) -> Palette {
        let mut p = super::palette(self.sombre);
        if self.identite.perso.neutre {
            use super::hex;
            if self.sombre {
                (p.bg, p.chrome, p.surface, p.side, p.code) = (hex(0x111317), hex(0x0D0F12), hex(0x1A1D23), hex(0x16181D), hex(0x0D0F12));
                (p.border, p.soft, p.hover_bg, p.text, p.muted) = (hex(0x2C3038), hex(0x252830), hex(0x22252C), hex(0xECEEF2), hex(0xA5ABB6));
            } else {
                (p.bg, p.chrome, p.surface, p.side, p.code) = (hex(0xF2F3F5), hex(0xE7E9ED), hex(0xFAFAFB), hex(0xEEF0F3), hex(0xF4F5F7));
                (p.border, p.soft, p.hover_bg, p.text, p.muted) = (hex(0xD6DAE0), hex(0xE8EAEE), hex(0xEDEFF2), hex(0x1C1F24), hex(0x596170));
            }
        }
        p
    }

    /// Un fond d'image est affiché (les panneaux sont alors en verre).
    pub fn avec_image(&self) -> bool {
        self.calques.is_some() && (self.impose || !self.fond_actif().source.est_uni())
    }

    /// Calques affichés (pour une appli qui dessine elle-même sur le fond).
    pub fn calques(&self) -> Option<&Calques> {
        self.calques.as_deref()
    }

    /// Opacité du verre calculée pour la lisibilité (point de départ du curseur quand
    /// l'utilisateur prend la main).
    fn opacite_auto(&self) -> Option<f32> {
        self.calques.as_ref().map(|c| c.voile_min.max(self.fond_actif().verre).clamp(0.0, 1.0))
    }

    /// Verre presque invisible (teinte imposée sous 15 %) : boutons sans fond, texte détouré.
    pub fn verre_invisible(&self) -> bool {
        let f = self.fond_actif();
        f.exact && f.verre < 0.15
    }

    /// À appeler sur `FullOutput::shapes` avant `tessellate` : quand le verre est presque
    /// invisible ou que le texte n'y est plus lisible, chaque texte reçoit un fin contour
    /// (copies décalées d'un pixel, sombre sous un texte clair) au lieu d'un voile. Ne coûte
    /// rien sinon.
    pub fn contour_texte(&self, ctx: &Context, shapes: &mut Vec<egui::epaint::ClippedShape>) {
        if !self.avec_image() || !(self.verre_invisible() || !self.verre_lisible()) {
            return;
        }
        contourer(shapes, 1.0 / ctx.pixels_per_point());
    }

    /// Le texte reste lisible sur le verre (faux seulement si l'utilisateur a imposé une
    /// opacité trop faible).
    pub fn verre_lisible(&self) -> bool {
        self.calques.as_ref().is_none_or(|c| c.verre_lisible)
    }

    /// Dernière erreur de chargement du fond (image illisible, dossier vide…).
    pub fn erreur(&self) -> Option<&str> {
        self.erreur.as_deref()
    }

    /// Vrai une fois après un changement de réglage : l'appli enregistre `apparence`.
    pub fn modifie(&mut self) -> bool {
        std::mem::take(&mut self.modifie)
    }

    /// Change de vue (fond propre à la vue s'il y en a un).
    pub fn vue(&mut self, vue: &str) {
        if self.vue != vue {
            self.vue = vue.to_string();
        }
    }

    pub fn set_sombre(&mut self, ctx: &Context, sombre: bool) {
        if self.sombre != sombre {
            self.sombre = sombre;
            self.appliquer(ctx);
        }
    }

    /// Fond en vigueur pour la vue courante.
    pub fn fond_actif(&self) -> Fond {
        self.apparence.vues.get(&self.vue).or(self.apparence.fond.as_ref()).cloned().unwrap_or_else(self.identite.perso.fond)
    }

    /// Le fond de la vue courante lui est propre (et pas celui de l'appli).
    pub fn fond_propre_a_la_vue(&self) -> bool {
        self.apparence.vues.contains_key(&self.vue)
    }

    /// Remplace le fond (de la vue courante si elle a déjà le sien, sinon de l'appli).
    pub fn set_fond(&mut self, ctx: &Context, f: Fond) {
        if self.fond_propre_a_la_vue() {
            self.apparence.vues.insert(self.vue.clone(), f);
        } else {
            self.apparence.fond = Some(f);
        }
        self.modifie = true;
        self.appliquer(ctx);
        ctx.request_repaint();
    }

    /// Donne à la vue courante son propre fond (`true`) ou lui rend celui de l'appli.
    pub fn fond_pour_la_vue(&mut self, ctx: &Context, propre: bool) {
        if self.vue.is_empty() || propre == self.fond_propre_a_la_vue() {
            return;
        }
        if propre {
            let f = self.fond_actif();
            self.apparence.vues.insert(self.vue.clone(), f);
        } else {
            self.apparence.vues.remove(&self.vue);
        }
        self.modifie = true;
        self.appliquer(ctx);
        ctx.request_repaint();
    }

    /// Utilise une image (ou un dossier, en diaporama) comme fond.
    pub fn utiliser(&mut self, ctx: &Context, chemin: PathBuf) {
        let mut f = self.fond_actif();
        f.source = if chemin.is_dir() { Source::Dossier { chemin, minutes: 30 } } else { Source::Image { chemin } };
        self.set_fond(ctx, f);
    }

    /// Fond fourni par l'appli (ex. capture de l'écran derrière la fenêtre, préparée avec
    /// [`fond::preparer`] et [`teintes`](Self::teintes)) ; `None` rend le fond réglé.
    pub fn imposer_calques(&mut self, ctx: &Context, c: Option<Calques>) {
        self.impose = c.is_some();
        if let Some((_, c)) = self.en_cours.take() {
            c.cancel();
        }
        self.calques = c.map(Arc::new);
        self.demande_calques = None;
        self.appliquer(ctx);
        ctx.request_repaint();
    }

    /// Couleurs que la préparation d'un fond doit utiliser pour ce thème et cette appli.
    pub fn teintes(&self) -> Teintes {
        let p = self.palette_base();
        // le texte le moins contrasté (muted) sert de critère : tout le texte reste lisible
        let verre = self.identite.perso.verre.map_or(p.surface, |(s, c)| if self.sombre { s } else { c });
        Teintes { fond: p.bg, verre, texte: p.muted }
    }

    /// Recalcule la palette et les visuels egui (accent, surfaces translucides sur image).
    fn appliquer(&mut self, ctx: &Context) {
        let base = self.palette_base();
        let mut p = base;
        p.popup = base.surface;
        let image = self.avec_image();
        let accent = match self.apparence.accent {
            ModeAccent::Perso(v) => couleur::accent_lisible(super::hex(v), base.surface),
            ModeAccent::Image => self.calques.as_ref().filter(|_| image).and_then(|c| c.accent).unwrap_or(self.identite.accent(self.sombre)),
            ModeAccent::Appli => self.identite.accent(self.sombre),
        };
        p.accent = accent;
        p.on_accent = if couleur::contraste(Color32::WHITE, accent) >= couleur::contraste(hex_noir(), accent) { Color32::WHITE } else { hex_noir() };
        p.sel_bg = super::blend(base.surface, accent, if self.sombre { 0.30 } else { 0.22 });
        if image {
            let f = self.fond_actif();
            let a = if f.exact { f.verre.clamp(0.0, 1.0) } else { self.calques.as_ref().map_or(0.6, |c| c.voile_min).max(0.55) };
            // surfaces translucides : un panneau qui n'est pas en verre reste lisible
            p.bg = Color32::TRANSPARENT;
            p.surface = base.surface.gamma_multiply(a);
            p.side = base.side.gamma_multiply(a);
            p.chrome = base.chrome.gamma_multiply(a);
            p.code = base.code.gamma_multiply(a.max(0.8));
            let voile = if self.sombre { Color32::WHITE } else { Color32::BLACK };
            p.soft = voile.gamma_multiply(if self.sombre { 0.08 } else { 0.06 });
            p.hover_bg = voile.gamma_multiply(if self.sombre { 0.10 } else { 0.07 });
            p.border = voile.gamma_multiply(if self.sombre { 0.14 } else { 0.12 });
            p.sel_bg = accent.gamma_multiply(if self.sombre { 0.28 } else { 0.20 });
        }
        self.pal = p;
        super::apply(ctx, &p);
        let invisible = image && self.verre_invisible();
        if image {
            let trait_ = if self.sombre { Color32::WHITE.gamma_multiply(0.45) } else { Color32::BLACK.gamma_multiply(0.4) };
            ctx.all_styles_mut(|s| {
                if invisible {
                    // verre invisible : les boutons perdent leur fond, un trait fin les dessine
                    // (bg_fill reste : c'est le rail des curseurs et le fond des cases)
                    s.visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
                    s.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, trait_);
                }
                s.visuals.panel_fill = Color32::TRANSPARENT;
                s.visuals.window_fill = base.surface.gamma_multiply(0.96);
                s.visuals.extreme_bg_color = base.code.gamma_multiply(0.7);
            });
        }
        anim::regler(ctx, self.apparence.animations && !anim::windows_reduit());
        self.visuels_image = Some(image);
        self.apercu = None;
    }

    /// À appeler au début de chaque image (dans `run_ui`) : reçoit un fond prêt, vide les
    /// zones de verre de l'image précédente, avance le diaporama.
    pub fn debut(&mut self, ctx: &Context) {
        ctx.data_mut(|d| d.remove::<Vec<(Rect, f32)>>(id_zones()));
        let voulu = self.theme_voulu(ctx);
        if voulu != self.sombre {
            self.set_sombre(ctx, voulu);
        }
        let pret = self.retour.lock().ok().and_then(|mut r| r.take()).filter(|_| !self.impose);
        if let Some((dem, res)) = pret {
            if self.en_cours.as_ref().is_some_and(|(d, _)| *d == dem) {
                self.en_cours = None;
                match res {
                    Ok((c, reste)) => {
                        self.calques = Some(Arc::new(c));
                        self.demande_calques = Some(dem);
                        self.erreur = None;
                        self.diapo = reste.map(|d| Instant::now() + d);
                        if let Some(d) = reste {
                            ctx.request_repaint_after(d);
                        }
                    }
                    Err(e) => {
                        if !e.is_empty() {
                            self.erreur = Some(e);
                        }
                        self.demande_calques = Some(dem);
                    }
                }
                self.appliquer(ctx);
            }
        }
        if self.diapo.is_some_and(|t| Instant::now() >= t) {
            self.diapo = None;
            self.tour += 1;
        }
        if self.visuels_image != Some(self.avec_image()) {
            self.appliquer(ctx);
        }
    }

    /// Cadre d'un panneau : verre (transparent, liseré clair) sur image, surface sinon.
    pub fn cadre(&self) -> Frame {
        let r = CornerRadius::same(self.identite.perso.arrondi);
        if self.avec_image() {
            let reflet = if self.sombre { Color32::WHITE.gamma_multiply(0.16) } else { Color32::WHITE.gamma_multiply(0.7) };
            Frame::new().fill(Color32::TRANSPARENT).stroke(Stroke::new(1.0, reflet)).corner_radius(r)
        } else {
            let p = self.palette_base();
            Frame::new().fill(p.surface).stroke(Stroke::new(1.0, p.border)).corner_radius(r)
        }
    }

    /// Panneau de verre : [`cadre`](Self::cadre) + zone de verre déclarée.
    pub fn panneau<R>(&self, ui: &mut Ui, marge: Margin, f: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        let r = self.cadre().inner_margin(marge).show(ui, f);
        self.marquer(ui.ctx(), r.response.rect, self.identite.perso.arrondi as f32);
        r
    }

    /// Déclare une zone de verre (panneau latéral, barre…) si un fond d'image est affiché.
    pub fn marquer(&self, ctx: &Context, rect: Rect, arrondi: f32) {
        if self.avec_image() {
            verre(ctx, rect, arrondi);
        }
    }

    /// Remplit le tampon de rendu (`w × h`, `0x00RRGGBB`) avant le rendu d'egui : fond d'image
    /// et verre, ou couleur unie. Lance la préparation d'un fond quand il le faut.
    pub fn composer(&mut self, ctx: &Context, buf: &mut [u32], w: usize, h: usize) {
        if self.impose {
            if let Some(c) = &self.calques {
                let zones = zones(ctx);
                fond::copier(c, buf, w, h, &zones);
                return;
            }
        }
        let fond = self.fond_actif();
        if fond.source.est_uni() {
            if self.calques.is_some() {
                self.calques = None;
                self.demande_calques = None;
                self.appliquer(ctx);
            }
            buf.fill(self.palette_base().clear_u32());
            return;
        }
        self.demander(ctx, fond, w as u32, h as u32);
        match &self.calques {
            Some(c) => fond::copier(c, buf, w, h, &zones(ctx)),
            None => buf.fill(self.palette_base().clear_u32()),
        }
    }

    /// Lance la préparation si la demande a changé. Un simple changement de taille attend
    /// 150 ms de calme (redimensionnement à la souris) ; le reste part tout de suite.
    fn demander(&mut self, ctx: &Context, fond: Fond, w: u32, h: u32) {
        if (w, h) != self.taille {
            self.taille = (w, h);
            self.taille_depuis = Instant::now();
        }
        let dem = Demande { fond, w, h, teintes: self.teintes(), tour: self.tour };
        if self.demande_calques.as_ref() == Some(&dem) || self.en_cours.as_ref().is_some_and(|(d, _)| *d == dem) {
            return;
        }
        let seulement_taille = self.demande_calques.as_ref().is_some_and(|d| Demande { w, h, ..d.clone() } == dem);
        let calme = Duration::from_millis(150);
        if seulement_taille && self.calques.is_some() && self.taille_depuis.elapsed() < calme {
            ctx.request_repaint_after(calme.saturating_sub(self.taille_depuis.elapsed()));
            return;
        }
        if let Some((_, c)) = self.en_cours.take() {
            c.cancel();
        }
        let cancel = Cancel::new();
        self.en_cours = Some((dem.clone(), cancel.clone()));
        let retour = self.retour.clone();
        let app = self.cache.clone();
        let ctx = ctx.clone();
        let _ = std::thread::Builder::new().name("socle-fond".into()).spawn(move || {
            let res = crate::catch(|| {
                let (chemin, reste) = fond::resoudre(&dem.fond.source, dem.tour, SystemTime::now());
                let chemin = chemin.ok_or_else(|| tr!("aucune image trouvée pour ce fond").to_string())?;
                fond::construire(&app, &chemin, dem.w, dem.h, &dem.fond, dem.teintes, &cancel).map(|c| (c, reste))
            })
            .unwrap_or_else(|_| Err(tr!("image de fond illisible").to_string()));
            if !cancel.is_cancelled() {
                if let Ok(mut r) = retour.lock() {
                    *r = Some((dem, res));
                }
                ctx.request_repaint();
            }
        });
    }

    // -----------------------------------------------------------------------------------------
    // Glisser-déposer
    // -----------------------------------------------------------------------------------------

    /// Premier fichier déposé sur la fenêtre qui peut servir de fond (image, ou dossier qui
    /// contient des images), cette image-ci.
    pub fn depot(ctx: &Context) -> Option<PathBuf> {
        ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).find(|p| (p.is_file() && crate::images::is_supported(p)) || (p.is_dir() && !fond::images_du_dossier(p).is_empty())))
    }

    /// Des fichiers sont glissés au-dessus de la fenêtre.
    pub fn survol_fichiers(ctx: &Context) -> bool {
        ctx.input(|i| !i.raw.hovered_files.is_empty())
    }

    /// Glisser-déposer complet pour une appli où déposer une image n'a pas d'autre sens :
    /// affiche l'invite pendant le survol, puis applique le fond. Vrai si le fond a changé.
    /// (L'explorateur, où déposer veut dire copier, réserve ce geste à l'onglet Apparence.)
    pub fn gerer_depot(&mut self, ctx: &Context) -> bool {
        if Self::survol_fichiers(ctx) {
            self.invite_depot(ctx);
        }
        match Self::depot(ctx) {
            Some(p) => {
                self.utiliser(ctx, p);
                true
            }
            None => false,
        }
    }

    /// Invite « Déposer pour en faire le fond », par-dessus tout.
    pub fn invite_depot(&self, ctx: &Context) {
        let p = &self.pal;
        let r = ctx.content_rect();
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::unique("socle.depot")));
        painter.rect_filled(r, 0.0, Color32::BLACK.gamma_multiply(0.45));
        let b = Rect::from_center_size(r.center(), egui::vec2(380.0, 120.0));
        painter.rect(b, CornerRadius::same(18), self.palette_base().surface, Stroke::new(2.0, p.accent), egui::StrokeKind::Inside);
        crate::icons::paint(&painter, Rect::from_center_size(b.center() - egui::vec2(0.0, 22.0), egui::vec2(30.0, 30.0)), Icon::Image, p.accent);
        painter.text(b.center() + egui::vec2(0.0, 22.0), egui::Align2::CENTER_CENTER, tr!("Déposer pour en faire le fond"), egui::FontId::proportional(16.0), p.text);
    }

    // -----------------------------------------------------------------------------------------
    // Commandes Ctrl+K
    // -----------------------------------------------------------------------------------------

    /// Commandes d'apparence pour la palette Ctrl+K (ids `apparence.*`).
    pub fn commandes(&self) -> Vec<Command> {
        let g = tr!("Apparence");
        let diapo = matches!(self.fond_actif().source, Source::Dossier { .. });
        vec![
            Command::new("apparence.ouvrir", tr!("Apparence")).group(g).icon(Icon::Image),
            Command::new("apparence.verre.moins", tr!("Verre : plus transparent")).group(g).icon(Icon::Eye),
            Command::new("apparence.verre.plus", tr!("Verre : plus opaque")).group(g).icon(Icon::Panel),
            Command::new("apparence.verre.zero", tr!("Verre : transparent (0 %)")).group(g).icon(Icon::Eye),
            Command::new("apparence.verre.auto", tr!("Verre : automatique")).group(g).icon(Icon::Refresh),
            Command::new("apparence.verre.net", tr!("Verre : net / flou")).group(g).icon(Icon::Image),
            Command::new("apparence.verre.invisible", tr!("Verre : invisible (fond net, sans teinte)")).group(g).icon(Icon::Eye),
            Command::new("apparence.suivant", tr!("Fond suivant")).group(g).icon(Icon::Next).enabled(diapo),
            Command::new("apparence.windows", tr!("Fond : fond d'écran Windows")).group(g).icon(Icon::Image),
            Command::new("apparence.spotlight", tr!("Fond : Windows Spotlight")).group(g).icon(Icon::Sun),
            Command::new("apparence.uni", tr!("Fond : uni")).group(g).icon(Icon::Panel),
            Command::new("apparence.theme.sombre", tr!("Thème : sombre")).group(g).icon(Icon::Moon),
            Command::new("apparence.theme.clair", tr!("Thème : clair")).group(g).icon(Icon::Sun),
            Command::new("apparence.theme.auto", tr!("Thème : comme Windows")).group(g).icon(Icon::Settings),
            Command::new("apparence.animations", tr!("Animations : activer / couper")).group(g).icon(Icon::Bolt),
        ]
    }

    /// Exécute une commande d'apparence. `None` si l'id n'en est pas une.
    pub fn executer(&mut self, ctx: &Context, id: &str) -> Option<Retour> {
        let mut f = self.fond_actif();
        match id {
            "apparence.ouvrir" => return Some(Retour::OuvrirApparence),
            "apparence.suivant" => {
                self.tour += 1;
                ctx.request_repaint();
            }
            "apparence.windows" => {
                f.source = Source::FondWindows;
                self.set_fond(ctx, f);
            }
            "apparence.spotlight" => {
                f.source = Source::Spotlight;
                self.set_fond(ctx, f);
            }
            "apparence.uni" => {
                f.source = Source::Uni;
                self.set_fond(ctx, f);
            }
            "apparence.verre.moins" | "apparence.verre.plus" | "apparence.verre.zero" => {
                let actuel = if f.exact { f.verre } else { self.opacite_auto().unwrap_or(f.verre) };
                f.verre = match id {
                    "apparence.verre.moins" => (actuel - 0.1).max(0.0),
                    "apparence.verre.plus" => (actuel + 0.1).min(1.0),
                    _ => 0.0,
                };
                f.verre = (f.verre * 100.0).round() / 100.0;
                f.exact = true;
                self.set_fond(ctx, f);
            }
            "apparence.verre.net" => {
                f.flou_verre = if f.flou_verre > 0.0 { 0.0 } else { 1.0 };
                self.set_fond(ctx, f);
            }
            "apparence.verre.invisible" => {
                (f.verre, f.exact, f.flou_verre, f.flou) = (0.0, true, 0.0, 0.0);
                self.set_fond(ctx, f);
            }
            "apparence.verre.auto" => {
                f.exact = false;
                f.verre = (self.identite.perso.fond)().verre;
                self.set_fond(ctx, f);
            }
            "apparence.theme.sombre" => self.set_mode_theme(ctx, ModeTheme::Sombre),
            "apparence.theme.clair" => self.set_mode_theme(ctx, ModeTheme::Clair),
            "apparence.theme.auto" => self.set_mode_theme(ctx, ModeTheme::Auto),
            "apparence.animations" => {
                self.apparence.animations = !self.apparence.animations;
                self.modifie = true;
                self.appliquer(ctx);
            }
            _ => return None,
        }
        Some(Retour::Fait)
    }

    // -----------------------------------------------------------------------------------------
    // Onglet « Apparence »
    // -----------------------------------------------------------------------------------------

    /// Contenu de l'onglet « Apparence » des réglages. Vrai si un réglage a changé (l'appli
    /// enregistre). Accepte aussi une image déposée sur la fenêtre pendant qu'il est ouvert.
    pub fn reglages(&mut self, ui: &mut Ui) -> bool {
        let ctx = ui.ctx().clone();
        let p = self.pal;
        let avant = self.apparence.clone();
        if Self::survol_fichiers(&ctx) {
            self.invite_depot(&ctx);
        }
        if let Some(d) = Self::depot(&ctx) {
            self.utiliser(&ctx, d);
        }
        let mut f = self.fond_actif();

        // thème
        ui.label(egui::RichText::new(tr!("Thème")).size(super::taille::TITRE).strong());
        ui.add_space(4.0);
        let mut t = match self.mode_theme() {
            ModeTheme::Auto => 0,
            ModeTheme::Clair => 1,
            ModeTheme::Sombre => 2,
        };
        if crate::ui::segmented(ui, &p, &mut t, &[(Some(Icon::Settings), tr!("Comme Windows")), (Some(Icon::Sun), tr!("Clair")), (Some(Icon::Moon), tr!("Sombre"))]) {
            self.set_mode_theme(&ctx, [ModeTheme::Auto, ModeTheme::Clair, ModeTheme::Sombre][t]);
        }
        ui.add_space(14.0);

        // source, puis aperçu et chemin
        ui.label(egui::RichText::new(tr!("Fond")).size(super::taille::TITRE).strong());
        ui.add_space(4.0);
        let mut i = match f.source {
            Source::Uni => 0,
            Source::Image { .. } => 1,
            Source::Dossier { .. } => 2,
            Source::FondWindows => 3,
            Source::Spotlight => 4,
        };
        let items = [(Some(Icon::Panel), tr!("Uni")), (Some(Icon::Image), tr!("Image")), (Some(Icon::Folder), tr!("Dossier")), (None, "Windows"), (Some(Icon::Sun), "Spotlight")];
        if crate::ui::segmented(ui, &p, &mut i, &items) {
            let garder = match &f.source {
                Source::Image { chemin } | Source::Dossier { chemin, .. } => chemin.clone(),
                _ => PathBuf::new(),
            };
            f.source = match i {
                0 => Source::Uni,
                1 => Source::Image { chemin: if garder.is_file() { garder } else { PathBuf::new() } },
                2 => Source::Dossier { chemin: if garder.is_dir() { garder } else { garder.parent().map(PathBuf::from).unwrap_or_default() }, minutes: 30 },
                3 => Source::FondWindows,
                _ => Source::Spotlight,
            };
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(egui::vec2(192.0, 108.0), egui::Sense::hover());
            self.dessiner_apercu(ui, r);
            ui.add_space(12.0);
            ui.vertical(|ui| {
                match &mut f.source {
                    Source::Image { chemin } | Source::Dossier { chemin, .. } => {
                        let mut s = chemin.display().to_string();
                        let r = ui.add(egui::TextEdit::singleline(&mut s).hint_text(tr!("Chemin, ou glisser une image sur la fenêtre")).desired_width(ui.available_width()));
                        if r.changed() {
                            *chemin = PathBuf::from(s.trim().trim_matches('"'));
                        }
                    }
                    _ => {}
                }
                if let Source::Dossier { minutes, .. } = &mut f.source {
                    ui.horizontal(|ui| {
                        ui.label(tr!("Changer toutes les"));
                        ui.add(egui::DragValue::new(minutes).range(1..=1440).suffix(" min"));
                    });
                }
                if let Some(e) = &self.erreur {
                    ui.colored_label(p.del, e);
                }
            });
        });
        ui.add_space(12.0);

        let image = !f.source.est_uni();
        ui.add_enabled_ui(image, |ui| {
            ui.spacing_mut().slider_width = (ui.available_width() - 140.0).clamp(120.0, 320.0);
            egui::Grid::new("socle.apparence").num_columns(2).spacing([18.0, 10.0]).show(ui, |ui| {
                ui.label(tr!("Flou du fond"));
                ui.add(egui::Slider::new(&mut f.flou, 0.0..=1.0).show_value(false));
                ui.end_row();
                ui.label(tr!("Assombrir"));
                ui.add(egui::Slider::new(&mut f.voile, 0.0..=0.9).show_value(false));
                ui.end_row();
                ui.label(tr!("Flou du verre"));
                ui.add(egui::Slider::new(&mut f.flou_verre, 0.0..=1.0).custom_formatter(|x, _| if x <= 0.001 { tr!("net").to_string() } else { format!("{:.0} %", x * 100.0) }));
                ui.end_row();
                ui.label(tr!("Teinte du verre"));
                ui.horizontal(|ui| {
                    // automatique : le curseur montre l'opacité réellement obtenue
                    let mut v = if f.exact { f.verre } else { self.opacite_auto().unwrap_or(f.verre) };
                    if ui.add(egui::Slider::new(&mut v, 0.0..=1.0).custom_formatter(|x, _| format!("{:.0} %", x * 100.0))).changed() {
                        (f.verre, f.exact) = (v, true);
                    }
                    if f.exact {
                        let (r, resp) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::click());
                        crate::icons::paint(ui.painter(), r.shrink(3.0), Icon::Refresh, if resp.hovered() { p.text } else { p.muted });
                        if resp.on_hover_text(tr!("Automatique")).clicked() {
                            (f.verre, f.exact) = ((self.identite.perso.fond)().verre, false);
                        }
                        if !self.verre_lisible() {
                            let (r, resp) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                            crate::icons::paint(ui.painter(), r, Icon::Warning, p.live);
                            resp.on_hover_text(tr!("Texte peu lisible"));
                        }
                    }
                });
                ui.end_row();
                ui.label(tr!("Cadrage"));
                let mut c = (f.cadrage == fond::Cadrage::Ajuster) as usize;
                if crate::ui::segmented(ui, &p, &mut c, &[(None, tr!("Remplir")), (None, tr!("Ajuster"))]) {
                    f.cadrage = if c == 1 { fond::Cadrage::Ajuster } else { fond::Cadrage::Remplir };
                }
                ui.end_row();
                ui.label(tr!("Point focal"));
                ui.horizontal(|ui| {
                    // 3 × 3 cases : ce qui reste visible quand l'image est rognée
                    let (r, resp) = ui.allocate_exact_size(egui::vec2(66.0, 42.0), egui::Sense::click());
                    let pt = ui.painter();
                    pt.rect_stroke(r, CornerRadius::same(6), Stroke::new(1.0, p.border), egui::StrokeKind::Inside);
                    for yi in 0..3 {
                        for xi in 0..3 {
                            let a = [xi as f32 / 2.0, yi as f32 / 2.0];
                            let c = egui::pos2(r.left() + 11.0 + xi as f32 * 22.0, r.top() + 7.0 + yi as f32 * 14.0);
                            let on = (f.ancre[0] - a[0]).abs() < 0.2 && (f.ancre[1] - a[1]).abs() < 0.2;
                            pt.circle_filled(c, if on { 4.5 } else { 2.5 }, if on { p.accent } else { p.muted });
                        }
                    }
                    if resp.clicked() {
                        if let Some(pos) = resp.interact_pointer_pos() {
                            let x = ((pos.x - r.left()) / r.width() * 3.0).floor().clamp(0.0, 2.0) / 2.0;
                            let y = ((pos.y - r.top()) / r.height() * 3.0).floor().clamp(0.0, 2.0) / 2.0;
                            f.ancre = [x, y];
                        }
                    }
                });
                ui.end_row();
            });
        });
        if !self.vue.is_empty() {
            ui.add_space(6.0);
            let mut propre = self.fond_propre_a_la_vue();
            if ui.checkbox(&mut propre, tr!("Fond propre à cette vue")).changed() {
                self.fond_pour_la_vue(&ctx, propre);
                f = self.fond_actif();
            }
        }
        if f != self.fond_actif() {
            self.set_fond(&ctx, f);
        }

        ui.add_space(14.0);
        ui.label(egui::RichText::new(tr!("Accent")).size(super::taille::TITRE).strong());
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let mut i = match self.apparence.accent {
                ModeAccent::Image => 0,
                ModeAccent::Appli => 1,
                ModeAccent::Perso(_) => 2,
            };
            if crate::ui::segmented(ui, &p, &mut i, &[(Some(Icon::Image), tr!("De l'image")), (Some(self.identite.icone), tr!("De l'appli")), (None, tr!("Choisi"))]) {
                self.apparence.accent = match i {
                    0 => ModeAccent::Image,
                    1 => ModeAccent::Appli,
                    _ => ModeAccent::Perso(couleur_hex(p.accent)),
                };
            }
            if let ModeAccent::Perso(v) = &mut self.apparence.accent {
                ui.add_space(8.0);
                for c in [0xFF6B9A, 0x5B9DFF, 0x3EE6A8, 0xFFB020, 0xC97CF0, 0xFF6B6B, 0x2DD4BF, 0xF5C84C] {
                    let (r, resp) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::click());
                    let on = *v == c;
                    ui.painter().circle_filled(r.center(), if on || resp.hovered() { 10.0 } else { 8.0 }, super::hex(c));
                    if on {
                        ui.painter().circle_stroke(r.center(), 11.0, Stroke::new(1.5, p.text));
                    }
                    if resp.clicked() {
                        *v = c;
                    }
                }
                let mut c = super::hex(*v);
                if egui::color_picker::color_edit_button_srgba(ui, &mut c, egui::color_picker::Alpha::Opaque).changed() {
                    *v = couleur_hex(c);
                }
            }
        });

        ui.add_space(14.0);
        ui.label(egui::RichText::new(tr!("Mouvement")).size(super::taille::TITRE).strong());
        ui.add_space(4.0);
        ui.add_enabled_ui(!anim::windows_reduit(), |ui| ui.checkbox(&mut self.apparence.animations, tr!("Animations")))
            .response
            .on_disabled_hover_text(tr!("Coupées par Windows"));

        let change = self.apparence != avant;
        if change {
            self.modifie = true;
            self.appliquer(&ctx);
        }
        change || self.modifie
    }

    fn dessiner_apercu(&mut self, ui: &Ui, r: Rect) {
        let p = self.pal;
        let rad = CornerRadius::same(10);
        let Some(c) = self.calques.clone().filter(|_| self.avec_image()) else {
            ui.painter().rect_filled(r, rad, self.palette_base().bg);
            ui.painter().rect_stroke(r, rad, Stroke::new(1.0, p.border), egui::StrokeKind::Inside);
            return;
        };
        let cle = Arc::as_ptr(&c) as usize;
        if self.apercu.as_ref().is_none_or(|(k, _)| *k != cle) {
            let (tw, th) = (r.width() as usize * 2, r.height() as usize * 2);
            let mut px = Vec::with_capacity(tw * th * 4);
            for y in 0..th {
                for x in 0..tw {
                    let v = c.base[(y * c.bh as usize / th) * c.bw as usize + x * c.bw as usize / tw];
                    px.extend_from_slice(&[(v >> 16) as u8, (v >> 8) as u8, v as u8, 255]);
                }
            }
            let img = egui::ColorImage::from_rgba_unmultiplied([tw, th], &px);
            self.apercu = Some((cle, ui.ctx().load_texture("socle.apercu-fond", img, egui::TextureOptions::LINEAR)));
        }
        if let Some((_, t)) = &self.apercu {
            egui::Image::new((t.id(), r.size())).corner_radius(rad).paint_at(ui, r);
            ui.painter().rect_stroke(r, rad, Stroke::new(1.0, p.border), egui::StrokeKind::Inside);
        }
    }
}

/// Ajoute devant chaque texte huit copies décalées de `d` points : sombres sous un texte
/// clair, claires sous un texte sombre (la couleur du texte décide, pas le thème).
pub fn contourer(shapes: &mut Vec<egui::epaint::ClippedShape>, d: f32) {
    use egui::epaint::{ClippedShape, Shape};
    fn textes(s: &Shape, out: &mut Vec<egui::epaint::TextShape>) {
        match s {
            Shape::Text(t) => out.push(t.clone()),
            Shape::Vec(v) => v.iter().for_each(|s| textes(s, out)),
            _ => {}
        }
    }
    let mut res = Vec::with_capacity(shapes.len() * 2);
    let mut t = Vec::new();
    for cs in shapes.drain(..) {
        t.clear();
        textes(&cs.shape, &mut t);
        for ts in &t {
            // contour par portion de couleur : chaque sommet du texte reçoit l'ombre qui
            // convient à sa propre couleur (une ligne qui commence par l'accent n'impose plus
            // son contour au reste)
            let ombre_de = |c: Color32| {
                let c = if c == Color32::PLACEHOLDER { ts.fallback_color } else { c };
                let c = ts.override_text_color.unwrap_or(c);
                // couleur non prémultipliée : un texte estompé (invite, grisé) garde sa vraie teinte
                let [r, g, b, a] = c.to_srgba_unmultiplied();
                let o = if couleur::luminance(Color32::from_rgb(r, g, b)) > 0.3 { Color32::from_black_alpha(120) } else { Color32::from_white_alpha(170) };
                o.gamma_multiply(a as f32 / 255.0 * ts.opacity_factor)
            };
            let mut g = (*ts.galley).clone();
            for pr in &mut g.rows {
                for v in &mut std::sync::Arc::make_mut(&mut pr.row).visuals.mesh.vertices {
                    v.color = ombre_de(v.color);
                }
            }
            let g = std::sync::Arc::new(g);
            for o in [egui::vec2(-d, 0.0), egui::vec2(d, 0.0), egui::vec2(0.0, -d), egui::vec2(0.0, d), egui::vec2(-d, -d), egui::vec2(d, -d), egui::vec2(-d, d), egui::vec2(d, d)] {
                let mut c = ts.clone();
                c.galley = g.clone();
                c.pos += o;
                c.override_text_color = None;
                c.opacity_factor = 1.0;
                c.underline = Stroke::NONE;
                res.push(ClippedShape { clip_rect: cs.clip_rect, shape: Shape::Text(c), transform_after_tessellation: cs.transform_after_tessellation });
            }
        }
        res.push(cs);
    }
    *shapes = res;
}

/// Zones de verre déclarées cette image, en pixels physiques.
fn zones(ctx: &Context) -> Vec<Zone> {
    let ppp = ctx.pixels_per_point();
    ctx.data(|d| d.get_temp::<Vec<(Rect, f32)>>(id_zones()))
        .unwrap_or_default()
        .into_iter()
        .map(|(r, a)| Zone { x0: (r.min.x * ppp).round() as i32, y0: (r.min.y * ppp).round() as i32, x1: (r.max.x * ppp).round() as i32, y1: (r.max.y * ppp).round() as i32, r: (a * ppp).round() as i32 })
        .collect()
}

fn hex_noir() -> Color32 {
    super::hex(0x0A0A0C)
}

fn couleur_hex(c: Color32) -> u32 {
    (c.r() as u32) << 16 | (c.g() as u32) << 8 | c.b() as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apparence_serialisee() {
        let mut a = Apparence::default();
        a.vues.insert("dev".into(), Fond { source: Source::Spotlight, ..Fond::default() });
        a.accent = ModeAccent::Perso(0xFF6B9A);
        let s = serde_json::to_string(&a).unwrap();
        let b: Apparence = serde_json::from_str(&s).unwrap();
        assert_eq!(a, b);
        // réglages d'une version précédente (champ absent) : valeurs par défaut
        let c: Apparence = serde_json::from_str("{}").unwrap();
        assert_eq!(c, Apparence::default());
    }

    #[test]
    fn fond_par_vue_puis_appli() {
        let ctx = Context::default();
        let mut h = Habillage::new(&ctx, super::super::identite::EXPLORATEUR, Apparence::default(), true);
        assert_eq!(h.fond_actif().source, Source::FondWindows, "fond par défaut de l'identité");
        h.vue("dev");
        h.fond_pour_la_vue(&ctx, true);
        h.set_fond(&ctx, Fond { source: Source::Uni, ..Fond::default() });
        assert_eq!(h.fond_actif().source, Source::Uni);
        h.vue("bureau");
        assert_eq!(h.fond_actif().source, Source::FondWindows, "les autres vues gardent le fond de l'appli");
        assert!(h.modifie() && !h.modifie(), "modifié une seule fois");
        assert_eq!(h.executer(&ctx, "apparence.uni"), Some(Retour::Fait));
        assert_eq!(h.fond_actif().source, Source::Uni);
        assert_eq!(h.executer(&ctx, "autre"), None);
    }

    #[test]
    fn theme_choisi_ou_identite() {
        let ctx = Context::default();
        let mut h = Habillage::new(&ctx, super::super::identite::LANCEUR, Apparence::default(), false);
        assert!(h.sombre(), "le Lanceur démarre en sombre (identité)");
        assert_eq!(h.palette().bg, super::super::hex(0x111317), "gris neutres");
        assert_eq!(h.executer(&ctx, "apparence.theme.clair"), Some(Retour::Fait));
        assert!(!h.sombre() && h.modifie());
        let _ = ctx.run_ui(Default::default(), |ui| h.debut(ui.ctx()));
        assert!(!h.sombre(), "le choix tient d'une image à l'autre");
        let m = Habillage::new(&ctx, super::super::identite::MEMOIRE, Apparence { theme: Some(ModeTheme::Sombre), ..Apparence::default() }, false);
        assert!(m.sombre());
    }

    #[test]
    fn calques_imposes_puis_rendus() {
        let ctx = Context::default();
        let mut h = Habillage::new(&ctx, super::super::identite::MEMOIRE, Apparence::default(), true);
        let img = image::RgbaImage::from_pixel(64, 32, image::Rgba([200, 30, 30, 255]));
        let c = fond::preparer(&img, 10, 10, &Fond::default(), h.teintes());
        h.imposer_calques(&ctx, Some(c));
        assert!(h.avec_image(), "fond uni réglé, mais calques imposés : panneaux en verre");
        let mut buf = vec![0u32; 100];
        h.composer(&ctx, &mut buf, 10, 10);
        assert!(h.en_cours.is_none() && buf[0] != h.palette_base().clear_u32());
        h.imposer_calques(&ctx, None);
        assert!(!h.avec_image());
    }

    #[test]
    fn verre_impose_par_commande() {
        let ctx = Context::default();
        let mut h = Habillage::new(&ctx, super::super::identite::EXPLORATEUR, Apparence::default(), true);
        h.executer(&ctx, "apparence.verre.zero");
        assert!(h.fond_actif().exact && h.fond_actif().verre == 0.0);
        h.executer(&ctx, "apparence.verre.plus");
        assert!((h.fond_actif().verre - 0.1).abs() < 1e-6);
        h.executer(&ctx, "apparence.verre.auto");
        assert!(!h.fond_actif().exact);
    }

    #[test]
    fn contour_d_un_texte_estompe_reste_sombre() {
        let ctx = Context::default();
        let mut shapes = Vec::new();
        let _ = ctx.run_ui(Default::default(), |ui| {
            let g = ui.painter().layout_no_wrap("Rechercher".into(), egui::FontId::proportional(14.0), Color32::WHITE.gamma_multiply(0.4));
            shapes.push(egui::epaint::ClippedShape { clip_rect: Rect::EVERYTHING, shape: egui::Shape::galley(egui::pos2(0.0, 0.0), g, Color32::WHITE), transform_after_tessellation: Default::default() });
        });
        contourer(&mut shapes, 1.0);
        let egui::Shape::Text(t) = &shapes[0].shape else { panic!() };
        let v = &t.galley.rows[0].row.visuals.mesh.vertices;
        assert!(!v.is_empty() && v.iter().all(|v| v.color.r() == 0), "texte blanc estompé : contour sombre");
        // deux portions : accent sombre puis texte clair → contour clair puis sombre
        let mut job = egui::text::LayoutJob::default();
        job.append("Verre", 0.0, egui::TextFormat { color: Color32::from_rgb(20, 40, 120), ..Default::default() });
        job.append(" : invisible", 0.0, egui::TextFormat { color: Color32::WHITE, ..Default::default() });
        let mut shapes = Vec::new();
        let _ = ctx.run_ui(Default::default(), |ui| {
            let g = ui.painter().layout_job(job.clone());
            shapes.push(egui::epaint::ClippedShape { clip_rect: Rect::EVERYTHING, shape: egui::Shape::galley(egui::pos2(0.0, 0.0), g, Color32::WHITE), transform_after_tessellation: Default::default() });
        });
        contourer(&mut shapes, 1.0);
        let egui::Shape::Text(t) = &shapes[0].shape else { panic!() };
        let cs: Vec<u8> = t.galley.rows[0].row.visuals.mesh.vertices.iter().map(|v| v.color.r()).collect();
        assert!(cs.first().is_some_and(|&r| r > 0) && cs.last() == Some(&0), "contour par portion : {cs:?}");
    }

    #[test]
    fn uni_remplit_sans_thread() {
        let ctx = Context::default();
        let mut h = Habillage::new(&ctx, super::super::identite::MEMOIRE, Apparence::default(), true);
        let mut buf = vec![0u32; 100];
        h.composer(&ctx, &mut buf, 10, 10);
        assert!(buf.iter().all(|&v| v == h.palette_base().clear_u32()));
        assert!(h.en_cours.is_none(), "fond uni : aucun travail lancé");
    }
}
