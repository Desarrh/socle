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

use super::bureau::{self, EcranPret, Veille};
use super::fond::{self, Calques, Fond, Source, Teintes, Zone};
use super::identite::Identite;
use super::perso::{self, Densite, ModeNuit, Niveau, ProfilNuit};
use super::{Palette, anim, couleur, selecteur, suivi};
use crate::Cancel;
use crate::icons::Icon;
use crate::tr;
use crate::ui::Command;
use egui::{Color32, Context, CornerRadius, Frame, Id, InnerResponse, Margin, Rect, Stroke, TextureHandle, Ui};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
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
    /// Deux couleurs choisies ([`Apparence::couleurs`]) ; texte et états en sont déduits.
    Perso,
}

/// Couleurs du thème « Personnalisé » (`0xRRGGBB`), gardées même quand un autre thème est
/// choisi (on les retrouve en revenant à « Personnalisé »).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CouleursTheme {
    /// Fond de la fenêtre.
    pub principale: u32,
    /// Panneaux, cartes et champs.
    pub secondaire: u32,
}

impl Default for CouleursTheme {
    fn default() -> Self {
        CouleursTheme { principale: 0x1B2622, secondaire: 0x24332D }
    }
}

/// Image du fond « Windows » calé sur le bureau ([`Habillage::set_fenetre`]). À part des réglages
/// de [`Fond`], qui valent pour les autres sources : par défaut on voit le vrai fond d'écran.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Vitre {
    /// Flou de l'image, 0 (nette) à 1.
    pub flou: f32,
    /// Voile vers la couleur de fond du thème, 0 à 1.
    pub voile: f32,
    /// Le fond d'écran reste immobile dans la fenêtre, comme une image normale (cadrage, flou et
    /// voile du [`Fond`]), au lieu de suivre le bureau.
    pub fixe: bool,
}

/// Type d'une source de fond, clé de [`Apparence::derniers_fonds`].
fn type_de_source(s: &Source) -> &'static str {
    match s {
        Source::Uni => "uni",
        Source::Image { .. } => "image",
        Source::Dossier { .. } => "dossier",
        Source::FondWindows => "windows",
        Source::Spotlight => "spotlight",
    }
}

/// Ce qu'une appli tient de son identité et qui se voit : couleurs de base, teinte du verre,
/// accent. Il voyage avec un thème, pour que l'appli qui le reçoit ait le même aspect que celle qui
/// l'envoie. Couleurs `0xRRGGBB`, sombre puis clair.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Aspect {
    /// Gris neutres au lieu du crème et du bleu nuit.
    pub neutre: bool,
    /// Teinte du verre ; `None` = surface du thème.
    pub verre: Option<(u32, u32)>,
    /// Accent quand l'image n'en donne pas, ou « De l'appli » ; `None` = celui de l'appli.
    pub accent: Option<(u32, u32)>,
    /// Accent tiré de cette image par l'appli qui envoie (il dépend un peu de la taille de la
    /// fenêtre).
    pub accent_image: Option<(PathBuf, u32)>,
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
    /// Famille de police installée (registre de Windows) ; `None` = Segoe UI.
    pub police: Option<String>,
    /// Taille de tout le texte (0,85 à 1,3), appliquée aux polices elles-mêmes.
    pub taille_texte: f32,
    pub densite: Densite,
    /// Rayon des coins ; `None` = celui de l'identité de l'appli.
    pub arrondi: Option<u8>,
    pub nuit: ProfilNuit,
    /// Horodatage du dernier thème partagé adopté (`%APPDATA%\Socle\theme-partage.json`).
    pub partage_vu: u64,
    /// Couleurs du thème « Personnalisé ».
    pub couleurs: CouleursTheme,
    /// Dernier choix de chaque type de fond (« image », « dossier »…) : revenir sur un type
    /// rend l'image ou le dossier choisi avant.
    pub derniers_fonds: BTreeMap<String, Source>,
    /// Image du fond « Windows » calé sur le bureau.
    pub vitre: Vitre,
    /// Aspect de l'appli d'où vient le thème ; `None` = celui de cette appli.
    pub aspect: Option<Aspect>,
}

impl Default for Apparence {
    fn default() -> Self {
        Apparence {
            fond: None,
            vues: BTreeMap::new(),
            accent: ModeAccent::Image,
            theme: None,
            animations: true,
            police: None,
            taille_texte: 1.0,
            densite: Densite::Normale,
            arrondi: None,
            nuit: ProfilNuit::default(),
            partage_vu: 0,
            couleurs: CouleursTheme::default(),
            derniers_fonds: BTreeMap::new(),
            vitre: Vitre::default(),
            aspect: None,
        }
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

/// Fond prêt : calques, teinte du verre appliquée, durée avant le suivant (diaporama), écrans
/// (fond calé sur le bureau).
type FondPret = (Calques, f32, Option<Duration>, Option<Arc<Vec<EcranPret>>>);
type Resultat = (Demande, Result<FondPret, String>);

/// État d'habillage d'une appli.
pub struct Habillage {
    pub identite: Identite,
    pub apparence: Apparence,
    vue: String,
    sombre: bool,
    pal: Palette,
    /// Couleurs de l'appli, si elle ne garde pas celles de [`palette`](Self::palette).
    pal_appli: Option<Palette>,
    calques: Option<Arc<Calques>>,
    /// Accent de l'image, gardé entre [`liberer`](Self::liberer) et le retour du fond.
    accent_garde: Option<Color32>,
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
    /// Prochaine lecture du thème partagé et du niveau du Centre (`None` : à la 1re image).
    verif: Option<Instant>,
    /// `%APPDATA%\Socle` (thèmes, thème partagé).
    dossier_socle: PathBuf,
    /// `%LOCALAPPDATA%\Centre\niveau-ecran.txt`.
    fichier_centre: PathBuf,
    /// Date et taille du thème partagé à la dernière lecture.
    partage_date: Option<(SystemTime, u64)>,
    /// Résultat de la dernière vérification en mode Nuit « Auto ».
    nuit_auto: bool,
    /// Police et taille du texte installées dans egui.
    polices: (Option<String>, f32),
    /// Espacements de l'appli avant la densité.
    espacement: Option<egui::style::Spacing>,
    /// Polices installées (lues à l'ouverture de la liste).
    liste_polices: Option<Vec<(String, PathBuf)>>,
    themes: Option<Vec<(String, PathBuf)>>,
    nom_theme: String,
    chemin_theme: String,
    message: Option<Result<String, String>>,
    /// Fenêtre de l'appli (0 : inconnue, le fond « Windows » n'est pas calé sur le bureau).
    hwnd: isize,
    /// Position imposée (tests, rendu sans fenêtre).
    origine: Option<(i32, i32)>,
    /// Écrans prêts, tant que le fond est calé sur le bureau.
    bureau: Option<Arc<Vec<EcranPret>>>,
    /// Teinte du verre réellement appliquée au fond affiché.
    teinte: Option<f32>,
    /// Avance à chaque changement du fond d'écran Windows.
    version_bureau: Arc<AtomicU64>,
    veille: Option<Veille>,
    /// Le socle redessine lui-même le fond pendant les déplacements ([`Habillage::suivre`]).
    suivi: bool,
    /// Prévient quand une appli partage un thème (`None` : pas encore lancé).
    guetteur: Option<Option<perso::Guetteur>>,
    partage_bouge: Arc<AtomicBool>,
    /// Export en cours : réponse posée par son thread.
    export: Option<Arc<Mutex<Option<Result<String, String>>>>>,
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
            pal_appli: None,
            calques: None,
            accent_garde: None,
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
            verif: None,
            dossier_socle: if cfg!(test) { std::env::temp_dir().join("socle-test-sans-partage") } else { perso::dossier_socle() },
            fichier_centre: if cfg!(test) { std::env::temp_dir().join("socle-test-sans-centre.txt") } else { perso::fichier_centre() },
            partage_date: None,
            nuit_auto: false,
            polices: (None, 1.0),
            espacement: None,
            liste_polices: None,
            themes: None,
            nom_theme: String::new(),
            chemin_theme: String::new(),
            message: None,
            hwnd: 0,
            origine: None,
            bureau: None,
            teinte: None,
            version_bureau: Arc::new(AtomicU64::new(0)),
            veille: None,
            suivi: false,
            guetteur: None,
            partage_bouge: Arc::new(AtomicBool::new(false)),
            export: None,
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

    /// Dossier des thèmes et du thème partagé (`%APPDATA%\Socle` par défaut) : tests et
    /// maquettes en donnent un autre.
    pub fn set_dossier_socle(&mut self, d: PathBuf) {
        self.dossier_socle = d;
        self.verif = None;
        self.guetteur = None;
    }

    /// Fichier du niveau d'écran du Centre (`%LOCALAPPDATA%\Centre\niveau-ecran.txt`).
    pub fn set_fichier_centre(&mut self, f: PathBuf) {
        self.fichier_centre = f;
        self.verif = None;
    }

    /// Donne la fenêtre de l'appli (`HWND`) : le fond « Windows » montre alors le vrai fond
    /// d'écran à sa vraie place, comme à travers une vitre. L'appli redessine quand sa fenêtre
    /// bouge, si [`suit_le_bureau`](Self::suit_le_bureau).
    pub fn set_fenetre(&mut self, hwnd: isize) {
        self.hwnd = hwnd;
    }

    /// Le socle redessine lui-même le fond quand la fenêtre bouge, calé sur le rafraîchissement de
    /// l'écran : il glisse sans décalage ni scintillement, et sans refaire l'interface. À appeler
    /// après [`set_fenetre`](Self::set_fenetre), sur le thread de la fenêtre. `interface` pose le
    /// dernier rendu d'egui sur l'image donnée (`0x00RRGGBB`, largeur, hauteur), avec le moteur de
    /// rendu partagé par un `Rc<RefCell<…>>` :
    /// ```ignore
    /// let r = renderer.clone();
    /// hab.suivre(move |px, w, h| r.borrow_mut().blit_canvas_to_buffer(&mut BufferMutRef::new(bytemuck::cast_slice_mut(px), w, h)));
    /// ```
    pub fn suivre(&mut self, interface: impl FnMut(&mut [u32], usize, usize) + 'static) {
        self.suivi = self.hwnd != 0 && suivi::installer(self.hwnd, Box::new(interface));
    }

    /// Impose la position du contenu de la fenêtre sur le bureau (pixels physiques) : rendu sans
    /// fenêtre, tests.
    pub fn set_origine(&mut self, origine: Option<(i32, i32)>) {
        self.origine = origine;
    }

    /// Le fond dépend de la place de la fenêtre, et l'appli doit se redessiner quand elle bouge
    /// (faux si [`suivre`](Self::suivre) s'en charge).
    pub fn suit_le_bureau(&self) -> bool {
        self.cale() && !self.suivi
    }

    /// Le fond est calé sur le bureau.
    fn cale(&self) -> bool {
        !self.apparence.vitre.fixe && self.peut_suivre()
    }

    /// Le fond est le fond d'écran Windows, et la place de la fenêtre est connue.
    fn peut_suivre(&self) -> bool {
        !self.impose && (self.hwnd != 0 || self.origine.is_some()) && self.fond_actif().source == Source::FondWindows
    }

    fn position(&self) -> Option<(i32, i32)> {
        self.origine.or_else(|| bureau::origine(self.hwnd))
    }

    /// Facteur de densité (0,8 compacte, 1 normale, 1,25 aérée).
    pub fn densite(&self) -> f32 {
        self.apparence.densite.facteur()
    }

    /// Hauteur d'une ligne de liste : celle de l'identité × densité.
    pub fn ligne(&self) -> f32 {
        (self.identite.perso.ligne * self.densite()).round()
    }

    /// Rayon des coins des cartes et panneaux (choix de l'utilisateur, sinon l'identité).
    pub fn arrondi(&self) -> u8 {
        self.apparence.arrondi.unwrap_or(self.identite.perso.arrondi)
    }

    /// Le profil Nuit est en vigueur.
    pub fn nuit(&self) -> bool {
        match self.apparence.nuit.mode {
            ModeNuit::Jour => false,
            ModeNuit::Nuit => true,
            ModeNuit::Auto => self.nuit_auto,
        }
    }

    fn mode_accent(&self) -> ModeAccent {
        match self.apparence.nuit.accent {
            Some(a) if self.nuit() => a,
            _ => self.apparence.accent,
        }
    }

    /// Fond dessiné : celui de la vue, assombri et reteinté par le profil Nuit.
    pub fn fond_affiche(&self) -> Fond {
        let mut f = self.fond_actif();
        if self.cale() {
            let v = self.apparence.vitre;
            f = Fond { source: f.source, flou: v.flou, voile: v.voile, verre: f.verre, exact: f.exact, flou_verre: f.flou_verre, ..Fond::default() };
        }
        if self.nuit() {
            let n = &self.apparence.nuit;
            f.voile = (f.voile + n.voile).min(0.95);
            if let Some(v) = n.verre {
                (f.verre, f.exact) = (v, true);
            }
        }
        f
    }

    /// Couleurs à utiliser cette image (accent et surfaces adaptés au fond).
    pub fn palette(&self) -> &Palette {
        &self.pal
    }

    /// Couleurs avec lesquelles l'appli dessine, si elle remplace celles de
    /// [`palette`](Self::palette) : l'onglet « Apparence » les prend. À redonner quand elles
    /// changent (chaque image convient) ; `None` : celles du socle.
    pub fn set_palette_affichee(&mut self, p: Option<Palette>) {
        self.pal_appli = p;
    }

    fn palette_affichee(&self) -> Palette {
        self.pal_appli.unwrap_or(self.pal)
    }

    pub fn sombre(&self) -> bool {
        self.sombre
    }

    /// Mode de thème en vigueur (choix de l'utilisateur, sinon celui de l'identité).
    pub fn mode_theme(&self) -> ModeTheme {
        if self.nuit() { self.apparence.nuit.theme } else { self.mode_theme_jour() }
    }

    /// Mode de thème de jour (hors profil Nuit).
    pub fn mode_theme_jour(&self) -> ModeTheme {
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
            ModeTheme::Perso => self.palette_perso().0.dark,
        }
    }

    /// Palette du thème « Personnalisé » et pire contraste du texte.
    fn palette_perso(&self) -> (Palette, f32) {
        let c = self.apparence.couleurs;
        super::palette_perso(super::hex(c.principale), super::hex(c.secondaire))
    }

    /// Le texte du thème « Personnalisé » se lit mal sur l'une des deux couleurs (< 4,5).
    pub fn couleurs_peu_lisibles(&self) -> bool {
        self.palette_perso().1 < couleur::CONTRASTE_TEXTE
    }

    /// Aspect en vigueur : celui du thème reçu, sinon celui de l'appli.
    fn aspect(&self) -> Aspect {
        let i = &self.identite;
        let mut a = self.apparence.aspect.clone().unwrap_or_else(|| Aspect { neutre: i.perso.neutre, verre: i.perso.verre.map(|(s, c)| (couleur_hex(s), couleur_hex(c))), ..Aspect::default() });
        a.accent.get_or_insert((couleur_hex(i.accent_sombre), couleur_hex(i.accent_clair)));
        a
    }

    /// Accent quand ni l'image ni l'utilisateur n'en donnent.
    fn accent_de_base(&self) -> Color32 {
        let (s, c) = self.aspect().accent.unwrap_or_default();
        super::hex(if self.sombre { s } else { c })
    }

    /// Accent tiré de l'image affichée.
    fn accent_de_l_image(&self) -> Option<Color32> {
        let recu = self.apparence.aspect.as_ref().and_then(|a| a.accent_image.as_ref());
        let Some(c) = &self.calques else {
            // image pas encore prête (ou fenêtre jamais montrée : widget, icône) : l'accent reçu
            // avec le thème est déjà le bon
            return recu.filter(|(p, _)| matches!(self.fond_actif().source, Source::Image { chemin } if chemin == *p)).map(|(_, v)| super::hex(*v)).or(self.accent_garde.filter(|_| !self.fond_actif().source.est_uni()));
        };
        recu.filter(|(p, _)| c.chemin.as_ref() == Some(p)).map(|(_, v)| super::hex(*v)).or(c.accent)
    }

    /// Palette du thème avant habillage : crème / bleu nuit, ou gris neutres si l'identité le
    /// demande (verre d'outil façon acrylique).
    pub fn palette_base(&self) -> Palette {
        if self.mode_theme() == ModeTheme::Perso {
            return self.palette_perso().0;
        }
        let mut p = super::palette(self.sombre);
        if self.aspect().neutre {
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
        if self.teinte.is_some() {
            return self.teinte;
        }
        self.calques.as_ref().map(|c| c.voile_min.max(self.fond_affiche().verre).clamp(0.0, 1.0))
    }

    /// Verre presque invisible (teinte imposée sous 15 %) : boutons sans fond (trait fin).
    pub fn verre_invisible(&self) -> bool {
        let f = self.fond_affiche();
        f.exact && f.verre < 0.15
    }

    /// Ne fait plus rien depuis la v0.3.2 (le contour du texte a été retiré : jugé laid) ;
    /// gardé pour que les applis qui l'appellent compilent encore. Retirer l'appel.
    #[deprecated(since = "0.3.2", note = "le contour du texte a été retiré : supprimer l'appel")]
    pub fn contour_texte(&self, _ctx: &Context, _shapes: &mut Vec<egui::epaint::ClippedShape>) {}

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
        self.apparence.derniers_fonds.insert(type_de_source(&f.source).to_string(), f.source.clone());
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

    /// Change le type du fond (0 uni, 1 image, 2 dossier, 3 Windows, 4 Spotlight) en gardant
    /// le dernier choix de chaque type : revenir sur « Dossier » rend le dossier choisi avant.
    pub fn changer_type_de_fond(&mut self, f: &mut Fond, i: usize) {
        self.apparence.derniers_fonds.insert(type_de_source(&f.source).to_string(), f.source.clone());
        let cle = ["uni", "image", "dossier", "windows", "spotlight"][i];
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
        // dernier choix de ce type (image ou dossier choisi avant), s'il existe encore
        if let Some(s) = self.apparence.derniers_fonds.get(cle) {
            let existe = match s {
                Source::Image { chemin } => chemin.is_file(),
                Source::Dossier { chemin, .. } => chemin.is_dir(),
                _ => true,
            };
            if existe {
                f.source = s.clone();
            }
        }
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
        self.teinte = None;
        self.demande_calques = None;
        self.appliquer(ctx);
        ctx.request_repaint();
    }

    /// Couleurs que la préparation d'un fond doit utiliser pour ce thème et cette appli.
    pub fn teintes(&self) -> Teintes {
        let p = self.palette_base();
        // le texte le moins contrasté (muted) sert de critère : tout le texte reste lisible
        let verre = self.aspect().verre.map_or(p.surface, |(s, c)| super::hex(if self.sombre { s } else { c }));
        Teintes { fond: p.bg, verre, texte: p.muted }
    }

    /// Arrondis des visuels egui et espacements selon la densité. Ne touche à rien tant que
    /// l'utilisateur n'a rien changé.
    fn disposition(&mut self, ctx: &Context) {
        if let Some(a) = self.apparence.arrondi {
            let (w, m, f) = (CornerRadius::same(a / 2), CornerRadius::same((a as u16 * 2 / 3) as u8), CornerRadius::same((a as u16 * 5 / 6) as u8));
            ctx.all_styles_mut(|s| {
                let v = &mut s.visuals;
                for st in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
                    st.corner_radius = w;
                }
                (v.menu_corner_radius, v.window_corner_radius) = (m, f);
            });
        }
        let d = self.apparence.densite;
        if d == Densite::Normale && self.espacement.is_none() {
            return;
        }
        let base = self.espacement.get_or_insert_with(|| ctx.style_of(ctx.theme()).spacing.clone()).clone();
        let k = d.facteur();
        ctx.all_styles_mut(|s| {
            let sp = &mut s.spacing;
            sp.item_spacing = (base.item_spacing * k).round();
            sp.button_padding = (base.button_padding * k).round();
            sp.interact_size = egui::vec2(base.interact_size.x, (base.interact_size.y * k).round());
            sp.indent = (base.indent * k).round();
        });
        if d == Densite::Normale {
            self.espacement = None;
        }
    }

    /// Installe la police choisie et la taille du texte (seulement quand elles changent : la
    /// police n'est lue sur disque qu'à ce moment).
    fn polices(&mut self, ctx: &Context) {
        if self.apparence.police == self.polices.0 && self.apparence.taille_texte == self.polices.1 {
            return;
        }
        let taille = self.apparence.taille_texte.clamp(0.85, 1.3);
        let rapport = taille / self.polices.1;
        let fd = self.apparence.police.as_deref().and_then(perso::chemin_police).and_then(|p| std::fs::read(p).ok()).map(egui::FontData::from_owned);
        let mut defs = ctx.fonts(|f| f.definitions().clone());
        perso::ajuster_polices(&mut defs, fd, rapport, taille);
        ctx.set_fonts(defs);
        self.polices = (self.apparence.police.clone(), taille);
        self.apparence.taille_texte = taille;
    }

    /// Thème partagé et niveau du Centre : à la 1re image puis au plus toutes les 5 s, et
    /// seulement pendant que l'appli dessine (aucune minuterie).
    fn verifier(&mut self, ctx: &Context) {
        if self.guetteur.is_none() {
            self.guetter(ctx);
        }
        let maintenant = Instant::now();
        if !self.partage_bouge.swap(false, Ordering::AcqRel) && self.verif.is_some_and(|t| maintenant < t) {
            return;
        }
        self.verif = Some(maintenant + Duration::from_secs(5));
        let d = std::fs::metadata(self.dossier_socle.join(perso::FICHIER_PARTAGE)).ok().and_then(|m| Some((m.modified().ok()?, m.len())));
        if d != self.partage_date {
            self.partage_date = d;
            if d.is_some()
                && let Some((h, t)) = perso::lire_partage(&self.dossier_socle)
                && h > self.apparence.partage_vu
            {
                self.adopter(ctx, t, Some(h));
            }
        }
        if self.apparence.nuit.mode == ModeNuit::Auto {
            let n = if self.apparence.nuit.suivre_centre {
                // fichier d'une ligne : le lire coûte autant que sa date (et la date d'un fichier
                // réécrit dans la même milliseconde ne change pas toujours)
                let niveau = std::fs::read_to_string(&self.fichier_centre).ok().and_then(|s| perso::lire_niveau(&s));
                niveau.map_or_else(perso::heure_de_nuit, |n| n != Niveau::Jour)
            } else {
                perso::heure_de_nuit()
            };
            if n != self.nuit_auto {
                self.nuit_auto = n;
                self.rafraichir(ctx);
            }
        }
    }

    /// Thème et visuels recalculés après un changement qui peut toucher au thème.
    fn rafraichir(&mut self, ctx: &Context) {
        self.sombre = self.theme_voulu(ctx);
        self.appliquer(ctx);
        ctx.request_repaint();
    }

    /// Se fait réveiller quand une appli partage un thème : une fenêtre ouverte mais immobile
    /// l'adopte aussi, sans minuterie.
    fn guetter(&mut self, ctx: &Context) {
        let d = &self.dossier_socle;
        if !cfg!(test) {
            let _ = std::fs::create_dir_all(d);
        }
        let (bouge, ctx) = (self.partage_bouge.clone(), ctx.clone());
        self.guetteur = Some(perso::Guetteur::new(d, move || {
            bouge.store(true, Ordering::Release);
            ctx.request_repaint();
        }));
    }

    /// Prend un thème (importé ou partagé) : il remplace tout, fonds de vue compris, sinon ils le
    /// masqueraient. L'ancienne apparence est gardée dans un fichier ([`perso::sauvegarder`]). Un
    /// thème sans fond, ou dont l'image manque, laisse les fonds de l'appli comme ils sont.
    fn adopter(&mut self, ctx: &Context, lu: perso::Lu, partage: Option<u64>) {
        let _ = perso::sauvegarder(&self.dossier_socle, self.identite.id, &self.apparence);
        let vu = partage.unwrap_or(self.apparence.partage_vu);
        let avant = std::mem::take(&mut self.apparence);
        let mut t = lu.theme;
        if !lu.complet {
            t.derniers_fonds = avant.derniers_fonds;
            if lu.manque == perso::Manque::Rien {
                t.vues.clear();
            } else {
                (t.fond, t.vues) = (avant.fond, avant.vues);
            }
        }
        self.apparence = Apparence { partage_vu: vu, ..t };
        self.modifie = true;
        self.verif = None;
        self.rafraichir(ctx);
    }

    /// Thème tel qu'il se voit dans la vue courante : son fond, et les valeurs par défaut de
    /// l'appli écrites en clair, pour donner le même aspect partout.
    pub fn theme(&self) -> Apparence {
        let mut fond = self.fond_actif();
        match &fond.source {
            // « Image » choisie sans image : c'est la couleur du thème que l'on voit
            Source::Image { chemin } if chemin.as_os_str().is_empty() => fond.source = Source::Uni,
            Source::Dossier { chemin, .. } if chemin.as_os_str().is_empty() => fond.source = Source::Uni,
            _ => {}
        }
        let image = self.calques.as_ref().and_then(|c| Some((c.chemin.clone()?, couleur_hex(self.accent_de_l_image()?))));
        let aspect = Aspect { accent_image: image.filter(|(p, _)| matches!(&fond.source, Source::Image { chemin } if chemin == p)), ..self.aspect() };
        Apparence { fond: Some(fond), theme: Some(self.mode_theme_jour()), arrondi: Some(self.arrondi()), aspect: Some(aspect), ..perso::portable(&self.apparence) }
    }

    /// Thème à mettre dans un fichier : un dossier en diaporama n'existe pas ailleurs, on prend
    /// l'image affichée.
    fn theme_a_exporter(&self) -> Apparence {
        let mut t = self.theme();
        if let Some(f) = &mut t.fond
            && matches!(f.source, Source::Dossier { .. })
        {
            f.source = match self.calques.as_ref().and_then(|c| c.chemin.clone()) {
                Some(chemin) => Source::Image { chemin },
                None => Source::Uni,
            };
        }
        t
    }

    /// Exporte le thème dans `%APPDATA%\Socle\themes\<nom>.json`, image de fond comprise. Peut
    /// prendre une demi-seconde avec une grande image (l'onglet Apparence le fait sur un thread).
    pub fn exporter_theme(&mut self, nom: &str) -> Result<PathBuf, String> {
        let p = perso::exporter(&self.dossier_socle, nom, &self.theme_a_exporter())?;
        self.themes = None;
        Ok(p)
    }

    /// Export depuis l'onglet : sur un thread, le message arrive à la fin.
    fn exporter_en_fond(&mut self, ctx: &Context, nom: String) {
        let reponse: Arc<Mutex<Option<Result<String, String>>>> = Arc::default();
        let (d, t, r, ctx) = (self.dossier_socle.clone(), self.theme_a_exporter(), reponse.clone(), ctx.clone());
        self.message = None;
        self.export = Some(reponse);
        std::thread::spawn(move || {
            let res = crate::catch(|| perso::exporter(&d, &nom, &t)).unwrap_or_else(|_| Err(tr!("image de fond illisible").into()));
            *r.lock().unwrap_or_else(|e| e.into_inner()) = Some(res.map(|_| tr!("Exporté : {nom}", nom = perso::nom_de_fichier(&nom))));
            ctx.request_repaint();
        });
    }

    /// Importe un thème (fichier `.json`) : il remplace tout, fonds de vue compris. Rend la phrase
    /// à montrer, qui dit ce qui manque.
    pub fn importer_theme(&mut self, ctx: &Context, chemin: &std::path::Path) -> Result<String, String> {
        let lu = perso::lire_theme(chemin, &self.dossier_socle)?;
        let dit = match &lu.manque {
            perso::Manque::Rien => tr!("Thème importé").to_string(),
            perso::Manque::Fond => tr!("Thème importé sans fond : ce fichier n'en contient pas").to_string(),
            perso::Manque::Image(f) => tr!("Thème importé sans son image de fond, introuvable : {f}", f = f),
        };
        self.adopter(ctx, lu, None);
        Ok(dit)
    }

    /// Thèmes exportés (nom, fichier), lus une fois puis gardés.
    pub fn themes(&mut self) -> &[(String, PathBuf)] {
        let d = &self.dossier_socle;
        self.themes.get_or_insert_with(|| perso::themes(d))
    }

    /// « Appliquer à toutes mes applis » : écrit `%APPDATA%\Socle\theme-partage.json`, que
    /// chaque appli ouverte adopte aussitôt, et les autres dès qu'elles se montrent.
    pub fn partager_theme(&mut self) -> Result<(), String> {
        let h = perso::partager(&self.dossier_socle, &self.theme(), self.apparence.partage_vu)?;
        self.apparence.partage_vu = h;
        self.modifie = true;
        Ok(())
    }

    /// Recalcule la palette et les visuels egui (accent, surfaces translucides sur image).
    fn appliquer(&mut self, ctx: &Context) {
        let base = self.palette_base();
        let mut p = base;
        p.popup = base.surface;
        let image = self.avec_image();
        let accent = match self.mode_accent() {
            ModeAccent::Perso(v) => couleur::accent_lisible(super::hex(v), base.surface),
            ModeAccent::Image => self.accent_de_l_image().filter(|_| image || self.calques.is_none()).unwrap_or(self.accent_de_base()),
            ModeAccent::Appli => self.accent_de_base(),
        };
        // couleurs choisies : l'accent de l'image ou de l'appli est ajusté à leurs surfaces
        let accent = if self.mode_theme() == ModeTheme::Perso { couleur::accent_lisible(accent, base.surface) } else { accent };
        p.accent = accent;
        p.on_accent = if couleur::contraste(Color32::WHITE, accent) >= couleur::contraste(hex_noir(), accent) { Color32::WHITE } else { hex_noir() };
        p.sel_bg = super::blend(base.surface, accent, if self.sombre { 0.30 } else { 0.22 });
        if image {
            let f = self.fond_affiche();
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
        self.disposition(ctx);
        anim::regler(ctx, self.apparence.animations && !anim::windows_reduit());
        self.visuels_image = Some(image);
        self.apercu = None;
    }

    /// À appeler au début de chaque image (dans `run_ui`) : reçoit un fond prêt, vide les
    /// zones de verre de l'image précédente, avance le diaporama.
    pub fn debut(&mut self, ctx: &Context) {
        ctx.data_mut(|d| d.remove::<Vec<(Rect, f32)>>(id_zones()));
        self.verifier(ctx);
        self.polices(ctx);
        let voulu = self.theme_voulu(ctx);
        if voulu != self.sombre {
            self.set_sombre(ctx, voulu);
        }
        let pret = self.retour.lock().ok().and_then(|mut r| r.take()).filter(|_| !self.impose);
        if let Some((dem, res)) = pret {
            if self.en_cours.as_ref().is_some_and(|(d, _)| *d == dem) {
                self.en_cours = None;
                match res {
                    Ok((c, teinte, reste, bureau)) => {
                        self.calques = Some(Arc::new(c));
                        self.teinte = Some(teinte);
                        self.bureau = bureau;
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
        let r = CornerRadius::same(self.arrondi());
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
        self.marquer(ui.ctx(), r.response.rect, self.arrondi() as f32);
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
        if self.suivi && !self.cale() {
            suivi::scene(self.hwnd, None);
        }
        if self.impose {
            if let Some(c) = &self.calques {
                let zones = zones(ctx);
                fond::copier(c, buf, w, h, &zones);
                return;
            }
        }
        let fond = self.fond_affiche();
        if fond.source.est_uni() {
            if self.calques.is_some() {
                self.calques = None;
                self.bureau = None;
                self.demande_calques = None;
                self.appliquer(ctx);
            }
            self.veille = None;
            buf.fill(self.palette_base().clear_u32());
            return;
        }
        // (en mode fixe aussi : le fond change quand Windows en change)
        if fond.source != Source::FondWindows {
            self.veille = None;
        } else if self.veille.is_none() {
            let ctx = ctx.clone();
            self.veille = Veille::fond_windows(self.version_bureau.clone(), move || ctx.request_repaint());
        }
        if !self.cale() {
            if self.bureau.take().is_some() {
                // les calques n'étaient qu'un résumé réduit : couleur du thème en attendant
                self.calques = None;
                self.demande_calques = None;
                self.appliquer(ctx);
            }
        }
        self.demander(ctx, fond, w as u32, h as u32);
        if let Some(b) = &self.bureau {
            let (hors, zones) = (self.palette_base().clear_u32(), zones(ctx));
            bureau::copier(b, hors, buf, w, h, self.position().unwrap_or_default(), &zones);
            if self.suivi {
                suivi::scene(self.hwnd, Some(suivi::Scene { ecrans: b.clone(), hors, zones, taille: (w, h) }));
            }
            return;
        }
        if self.suivi {
            suivi::scene(self.hwnd, None);
        }
        match &self.calques {
            Some(c) => fond::copier(c, buf, w, h, &zones(ctx)),
            None => buf.fill(self.palette_base().clear_u32()),
        }
    }

    /// La fenêtre se cache pour longtemps (près de l'horloge) : rend la mémoire du fond, 7 à 30 Mo.
    /// Rien à appeler au retour : la première image le redemande, et il revient du cache en 15 à
    /// 60 ms (couleur du thème en attendant). Sans effet sur un fond uni ou imposé par l'appli.
    pub fn liberer(&mut self) {
        if self.impose {
            return;
        }
        self.accent_garde = self.accent_de_l_image();
        if let Some((_, c)) = self.en_cours.take() {
            c.cancel();
        }
        if let Ok(mut r) = self.retour.lock() {
            *r = None;
        }
        if self.suivi {
            suivi::scene(self.hwnd, None);
        }
        (self.calques, self.bureau, self.demande_calques, self.apercu) = (None, None, None, None);
    }

    /// Lance la préparation si la demande a changé. Un simple changement de taille attend
    /// 150 ms de calme (redimensionnement à la souris) ; le reste part tout de suite.
    fn demander(&mut self, ctx: &Context, fond: Fond, w: u32, h: u32) {
        if (w, h) != self.taille {
            self.taille = (w, h);
            self.taille_depuis = Instant::now();
        }
        // calé sur le bureau : la taille de la fenêtre ne compte pas, le fond d'écran si
        let cale = self.cale();
        let tour = if fond.source == Source::FondWindows { self.version_bureau.load(Ordering::Acquire) } else { self.tour };
        let (w, h) = if cale { (0, 0) } else { (w, h) };
        let dem = Demande { fond, w, h, teintes: self.teintes(), tour };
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
        // images nettes partagées entre les applis ; à part pour les tests et maquettes
        let dossier = if crate::paths::en_essai() { crate::paths::dossier_d_essai() } else { crate::paths::cache_dir(if app == self.identite.id { "Socle" } else { &app }) }.join("bureau");
        let place = cale.then(|| self.position().unwrap_or_default());
        let ctx = ctx.clone();
        let _ = std::thread::Builder::new().name("socle-fond".into()).spawn(move || {
            let res = crate::catch(|| {
                if let Some(o) = place {
                    let (ecrans, resume, teinte) = bureau::preparer(&dossier, &bureau::lire()?, o, &dem.fond, dem.teintes, &cancel)?;
                    return Ok((resume, teinte, None, Some(Arc::new(ecrans))));
                }
                let (chemin, reste) = fond::resoudre(&dem.fond.source, dem.tour, SystemTime::now());
                let chemin = chemin.ok_or_else(|| tr!("aucune image trouvée pour ce fond").to_string())?;
                fond::construire(&app, &chemin, dem.w, dem.h, &dem.fond, dem.teintes, &cancel).map(|(c, teinte)| (c, teinte, reste, None))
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
        let p = &self.palette_affichee();
        let r = ctx.content_rect();
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::unique("socle.depot")));
        painter.rect_filled(r, 0.0, Color32::BLACK.gamma_multiply(0.45));
        let b = Rect::from_center_size(r.center(), egui::vec2(380.0, 120.0));
        painter.rect(b, CornerRadius::same(18), p.popup, Stroke::new(2.0, p.accent), egui::StrokeKind::Inside);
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
            Command::new("apparence.theme.perso", tr!("Thème : personnalisé")).group(g).icon(Icon::Panel),
            Command::new("apparence.animations", tr!("Animations : activer / couper")).group(g).icon(Icon::Bolt),
            Command::new("apparence.texte.plus", tr!("Texte : plus grand")).group(g).icon(Icon::Plus),
            Command::new("apparence.texte.moins", tr!("Texte : plus petit")).group(g).icon(Icon::Resize),
            Command::new("apparence.texte.normal", tr!("Texte : taille normale")).group(g).icon(Icon::Reset),
            Command::new("apparence.densite.compacte", tr!("Densité : compacte")).group(g).icon(Icon::ListView),
            Command::new("apparence.densite.normale", tr!("Densité : normale")).group(g).icon(Icon::ListView),
            Command::new("apparence.densite.aeree", tr!("Densité : aérée")).group(g).icon(Icon::ListView),
            Command::new("apparence.nuit.jour", tr!("Profil : jour")).group(g).icon(Icon::Sun),
            Command::new("apparence.nuit.nuit", tr!("Profil : nuit")).group(g).icon(Icon::Moon),
            Command::new("apparence.nuit.auto", tr!("Profil : automatique")).group(g).icon(Icon::Clock),
            Command::new("apparence.partager", tr!("Appliquer à toutes mes applis")).group(g).icon(Icon::Upload),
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
            "apparence.theme.perso" => self.set_mode_theme(ctx, ModeTheme::Perso),
            "apparence.animations" => {
                self.apparence.animations = !self.apparence.animations;
                self.modifie = true;
                self.appliquer(ctx);
            }
            "apparence.texte.plus" | "apparence.texte.moins" | "apparence.texte.normal" => {
                let t = self.apparence.taille_texte;
                self.apparence.taille_texte = match id {
                    "apparence.texte.plus" => ((t + 0.05) * 100.0).round() / 100.0,
                    "apparence.texte.moins" => ((t - 0.05) * 100.0).round() / 100.0,
                    _ => 1.0,
                }
                .clamp(0.85, 1.3);
                self.modifie = true;
                ctx.request_repaint();
            }
            "apparence.densite.compacte" | "apparence.densite.normale" | "apparence.densite.aeree" => {
                self.apparence.densite = match id {
                    "apparence.densite.compacte" => Densite::Compacte,
                    "apparence.densite.aeree" => Densite::Aeree,
                    _ => Densite::Normale,
                };
                self.modifie = true;
                self.rafraichir(ctx);
            }
            "apparence.nuit.jour" | "apparence.nuit.nuit" | "apparence.nuit.auto" => {
                self.apparence.nuit.mode = match id {
                    "apparence.nuit.nuit" => ModeNuit::Nuit,
                    "apparence.nuit.auto" => ModeNuit::Auto,
                    _ => ModeNuit::Jour,
                };
                self.modifie = true;
                self.verif = None;
                self.rafraichir(ctx);
            }
            "apparence.partager" => {
                if let Err(e) = self.partager_theme() {
                    self.message = Some(Err(e));
                }
            }
            _ => return None,
        }
        Some(Retour::Fait)
    }

    // -----------------------------------------------------------------------------------------
    // Onglet « Apparence »
    // -----------------------------------------------------------------------------------------

    /// Contenu de l'onglet « Apparence » des réglages. Vrai si un réglage a changé (l'appli
    /// enregistre). Accepte aussi une image ou un thème `.json` déposé sur la fenêtre pendant
    /// qu'il est ouvert.
    pub fn reglages(&mut self, ui: &mut Ui) -> bool {
        let a = self.reglages_fond(ui);
        ui.add_space(14.0);
        let b = self.reglages_perso(ui);
        a || b
    }

    /// Première moitié de l'onglet : thème, fond, accent, mouvement.
    pub fn reglages_fond(&mut self, ui: &mut Ui) -> bool {
        let ctx = ui.ctx().clone();
        let p = self.palette_affichee();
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
        let mut t = match self.mode_theme_jour() {
            ModeTheme::Auto => 0,
            ModeTheme::Clair => 1,
            ModeTheme::Sombre => 2,
            ModeTheme::Perso => 3,
        };
        let choix = [(Some(Icon::Settings), tr!("Comme Windows")), (Some(Icon::Sun), tr!("Clair")), (Some(Icon::Moon), tr!("Sombre")), (Some(Icon::Panel), tr!("Personnalisé"))];
        if crate::ui::segmented(ui, &p, &mut t, &choix) {
            self.set_mode_theme(&ctx, [ModeTheme::Auto, ModeTheme::Clair, ModeTheme::Sombre, ModeTheme::Perso][t]);
        }
        if t == 3 {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let c = &mut self.apparence.couleurs;
                for (id, texte, v) in [("principale", tr!("Couleur principale"), &mut c.principale), ("secondaire", tr!("Couleur secondaire"), &mut c.secondaire)] {
                    selecteur::couleur(ui, &p, Id::unique("socle.couleur").with(id), v);
                    ui.label(texte);
                    ui.add_space(12.0);
                }
                if self.couleurs_peu_lisibles() {
                    let (r, resp) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                    crate::icons::paint(ui.painter(), r, Icon::Warning, p.live);
                    resp.on_hover_text(tr!("Texte peu lisible"));
                }
            });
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
            self.changer_type_de_fond(&mut f, i);
        }
        if f.source == Source::FondWindows && (self.hwnd != 0 || self.origine.is_some()) {
            ui.add_space(6.0);
            let mut fixe = self.apparence.vitre.fixe as usize;
            if crate::ui::segmented(ui, &p, &mut fixe, &[(None, tr!("Suit le bureau")), (None, tr!("Fixe"))]) {
                self.apparence.vitre.fixe = fixe == 1;
            }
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

        // sur un fond uni, ces réglages n'ont aucun effet
        let image = !f.source.est_uni();
        ui.scope(|ui| {
            if !image {
                return;
            }
            ui.spacing_mut().slider_width = (ui.available_width() - 140.0).clamp(120.0, 320.0);
            egui::Grid::new("socle.apparence").num_columns(2).spacing([18.0, 10.0]).show(ui, |ui| {
                ui.label(tr!("Flou du fond"));
                let cale = self.cale() && f.source == Source::FondWindows;
                let vitre = &mut self.apparence.vitre;
                ui.add(egui::Slider::new(if cale { &mut vitre.flou } else { &mut f.flou }, 0.0..=1.0).show_value(false));
                ui.end_row();
                ui.label(tr!("Assombrir"));
                ui.add(egui::Slider::new(if cale { &mut vitre.voile } else { &mut f.voile }, 0.0..=0.9).show_value(false));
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
                // le cadrage du bureau est celui de Windows
                if cale {
                    return;
                }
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
                    1 => {
                        // choisi ici : l'accent de cette appli, plus celui d'un thème reçu
                        if let Some(a) = &mut self.apparence.aspect {
                            a.accent = None;
                        }
                        ModeAccent::Appli
                    }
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
                selecteur::couleur(ui, &p, Id::unique("socle.couleur").with("accent"), v);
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

    /// Seconde moitié de l'onglet : texte, disposition, profil Nuit, thèmes.
    pub fn reglages_perso(&mut self, ui: &mut Ui) -> bool {
        let ctx = ui.ctx().clone();
        let p = self.palette_affichee();
        let avant = self.apparence.clone();
        let json = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).find(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("json"))));
        if let Some(j) = json {
            self.message = Some(self.importer_theme(&ctx, &j));
        }
        let titre = |ui: &mut Ui, t: &str| {
            ui.label(egui::RichText::new(t).size(super::taille::TITRE).strong());
            ui.add_space(4.0);
        };

        ui.spacing_mut().slider_width = (ui.available_width() - 240.0).clamp(120.0, 320.0);
        titre(ui, tr!("Texte et disposition"));
        egui::Grid::new("socle.apparence.texte").num_columns(2).spacing([18.0, 10.0]).show(ui, |ui| {
            ui.label(tr!("Police"));
            let nom = self.apparence.police.clone().unwrap_or_else(|| "Segoe UI".into());
            egui::ComboBox::from_id_salt("socle.police").selected_text(nom).width(220.0).height(360.0).show_ui(ui, |ui| {
                if ui.selectable_label(self.apparence.police.is_none(), "Segoe UI").clicked() {
                    self.apparence.police = None;
                }
                // lue à la première ouverture seulement (registre, aucun fichier de police)
                for (n, _) in self.liste_polices.get_or_insert_with(perso::polices_installees).iter().filter(|(n, _)| n != "Segoe UI") {
                    if ui.selectable_label(self.apparence.police.as_deref() == Some(n), n).clicked() {
                        self.apparence.police = Some(n.clone());
                    }
                }
            });
            ui.end_row();
            ui.label(tr!("Taille du texte"));
            ui.horizontal(|ui| {
                let mut t = self.apparence.taille_texte;
                if ui.add(egui::Slider::new(&mut t, 0.85..=1.3).step_by(0.05).custom_formatter(|x, _| format!("{:.0} %", x * 100.0))).changed() {
                    self.apparence.taille_texte = t;
                }
                if (t - 1.0).abs() > 1e-3 && icone(ui, &p, Icon::Refresh, tr!("Par défaut")) {
                    self.apparence.taille_texte = 1.0;
                }
            });
            ui.end_row();
            ui.label(tr!("Densité"));
            let mut d = self.apparence.densite as usize;
            if crate::ui::segmented(ui, &p, &mut d, &[(None, tr!("Compacte")), (None, tr!("Normale")), (None, tr!("Aérée"))]) {
                self.apparence.densite = [Densite::Compacte, Densite::Normale, Densite::Aeree][d];
            }
            ui.end_row();
            ui.label(tr!("Coins"));
            ui.horizontal(|ui| {
                let mut a = self.arrondi();
                if ui.add(egui::Slider::new(&mut a, 0..=24).suffix(" px")).changed() {
                    self.apparence.arrondi = Some(a);
                }
                if self.apparence.arrondi.is_some() && icone(ui, &p, Icon::Refresh, tr!("Par défaut")) {
                    self.apparence.arrondi = None;
                }
            });
            ui.end_row();
        });

        ui.add_space(14.0);
        titre(ui, tr!("Nuit"));
        ui.horizontal(|ui| {
            let n = &mut self.apparence.nuit;
            let mut m = n.mode as usize;
            if crate::ui::segmented(ui, &p, &mut m, &[(Some(Icon::Sun), tr!("Jour")), (Some(Icon::Moon), tr!("Nuit")), (Some(Icon::Clock), tr!("Auto"))]) {
                n.mode = [ModeNuit::Jour, ModeNuit::Nuit, ModeNuit::Auto][m];
            }
            if n.mode == ModeNuit::Auto {
                ui.add_space(8.0);
                ui.checkbox(&mut n.suivre_centre, tr!("Suivre Control")).on_hover_text(tr!("Soir ou Nuit dans Control ; sinon de 20 h à 7 h"));
            }
        });
        ui.add_space(8.0);
        let actif = self.apparence.nuit.mode != ModeNuit::Jour;
        ui.scope(|ui| {
            if !actif {
                return;
            }
            egui::Grid::new("socle.apparence.nuit").num_columns(2).spacing([18.0, 10.0]).show(ui, |ui| {
                let n = &mut self.apparence.nuit;
                ui.label(tr!("Thème"));
                let mut t = (n.theme != ModeTheme::Clair) as usize;
                if crate::ui::segmented(ui, &p, &mut t, &[(Some(Icon::Sun), tr!("Clair")), (Some(Icon::Moon), tr!("Sombre"))]) {
                    n.theme = if t == 0 { ModeTheme::Clair } else { ModeTheme::Sombre };
                }
                ui.end_row();
                ui.label(tr!("Accent"));
                ui.horizontal(|ui| {
                    let mut propre = n.accent.is_some() as usize;
                    if crate::ui::segmented(ui, &p, &mut propre, &[(None, tr!("Du jour")), (None, tr!("Choisi"))]) {
                        n.accent = (propre == 1).then_some(ModeAccent::Perso(0xC97CF0));
                    }
                    if let Some(ModeAccent::Perso(v)) = &mut n.accent {
                        selecteur::couleur(ui, &p, Id::unique("socle.couleur").with("accent-nuit"), v);
                    }
                });
                ui.end_row();
                ui.label(tr!("Assombrir"));
                ui.add(egui::Slider::new(&mut n.voile, 0.0..=0.6).custom_formatter(|x, _| format!("+{:.0} %", x * 100.0)));
                ui.end_row();
                ui.label(tr!("Teinte du verre"));
                ui.horizontal(|ui| {
                    let mut propre = n.verre.is_some();
                    if ui.checkbox(&mut propre, "").on_hover_text(tr!("Teinte propre à la nuit")).changed() {
                        n.verre = propre.then_some(0.6);
                    }
                    if let Some(v) = &mut n.verre {
                        ui.add(egui::Slider::new(v, 0.0..=1.0).custom_formatter(|x, _| format!("{:.0} %", x * 100.0)));
                    }
                });
                ui.end_row();
            });
        });

        let fini = self.export.as_ref().and_then(|e| e.lock().unwrap_or_else(|e| e.into_inner()).take());
        if let Some(r) = fini {
            (self.message, self.export, self.themes) = (Some(r), None, None);
        }
        ui.add_space(14.0);
        titre(ui, tr!("Thèmes"));
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.nom_theme).hint_text(tr!("Nom")).desired_width(170.0));
            if icone(ui, &p, Icon::Save, tr!("Exporter")) && !self.nom_theme.trim().is_empty() {
                let nom = self.nom_theme.clone();
                self.exporter_en_fond(&ctx, nom);
            }
            ui.add_space(8.0);
            if ui.add(egui::Button::new(tr!("Appliquer à toutes mes applis"))).on_hover_text(tr!("Chaque appli l'adopte à sa prochaine image")).clicked() {
                self.message = Some(self.partager_theme().map(|_| tr!("Envoyé à toutes les applis").to_string()));
            }
        });
        let liste = self.themes().to_vec();
        if !liste.is_empty() {
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                for (n, chemin) in &liste {
                    if ui.button(n).on_hover_text(tr!("Appliquer")).clicked() {
                        self.message = Some(self.importer_theme(&ctx, chemin));
                    }
                }
            });
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let r = ui.add(egui::TextEdit::singleline(&mut self.chemin_theme).hint_text(tr!("Chemin d'un thème .json, ou le glisser ici")).desired_width(330.0));
            let entree = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (icone(ui, &p, Icon::Open, tr!("Importer")) || entree) && !self.chemin_theme.trim().is_empty() {
                let c = PathBuf::from(self.chemin_theme.trim().trim_matches('"'));
                self.message = Some(self.importer_theme(&ctx, &c));
            }
        });
        match &self.message {
            Some(Ok(m)) => {
                ui.colored_label(p.add, m);
            }
            Some(Err(e)) => {
                ui.colored_label(p.del, e);
            }
            None => {}
        }

        let change = self.apparence != avant;
        if change {
            if self.apparence.nuit != avant.nuit {
                self.verif = None;
            }
            self.modifie = true;
            self.rafraichir(&ctx);
        }
        change || self.modifie
    }

    fn dessiner_apercu(&mut self, ui: &Ui, r: Rect) {
        let p = self.palette_affichee();
        let rad = CornerRadius::same(10);
        let Some(c) = self.calques.clone().filter(|_| self.avec_image()) else {
            ui.painter().rect_filled(r, rad, self.pal_appli.map_or(self.palette_base().bg, |p| p.bg));
            ui.painter().rect_stroke(r, rad, Stroke::new(1.0, p.border), egui::StrokeKind::Inside);
            return;
        };
        let cle = Arc::as_ptr(&c) as usize;
        if self.apercu.as_ref().is_none_or(|(k, _)| *k != cle) {
            let (tw, th) = (r.width() as usize * 2, r.height() as usize * 2);
            // l'image d'un écran n'a pas les proportions de l'aperçu : rognée, pas écrasée
            let (bw, bh) = (c.bw as usize, c.bh as usize);
            let (lw, lh) = if self.bureau.is_some() { ((bh * tw / th).clamp(1, bw), (bw * th / tw).clamp(1, bh)) } else { (bw, bh) };
            let (x0, y0) = ((bw - lw) / 2, (bh - lh) / 2);
            let mut px = Vec::with_capacity(tw * th * 4);
            for y in 0..th {
                for x in 0..tw {
                    let v = c.base[(y0 + y * lh / th) * bw + x0 + x * lw / tw];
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

/// Zones de verre déclarées cette image, en pixels physiques.
fn zones(ctx: &Context) -> Vec<Zone> {
    let ppp = ctx.pixels_per_point();
    ctx.data(|d| d.get_temp::<Vec<(Rect, f32)>>(id_zones()))
        .unwrap_or_default()
        .into_iter()
        .map(|(r, a)| Zone { x0: (r.min.x * ppp).round() as i32, y0: (r.min.y * ppp).round() as i32, x1: (r.max.x * ppp).round() as i32, y1: (r.max.y * ppp).round() as i32, r: (a * ppp).round() as i32 })
        .collect()
}

/// Petit bouton icône avec infobulle (vrai au clic).
fn icone(ui: &mut Ui, p: &Palette, ic: Icon, aide: &str) -> bool {
    let (r, resp) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::click());
    crate::icons::paint(ui.painter(), r.shrink(3.0), ic, if resp.hovered() { p.text } else { p.muted });
    resp.on_hover_text(aide).clicked()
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
        let _ = crate::image_d_essai(&ctx, Default::default(), |ui| h.debut(ui.ctx()));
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
    fn anciens_reglages_relus() {
        // fichier de la v0.2.6 : tous les nouveaux champs prennent leur valeur par défaut
        let v026 = r#"{"fond":null,"vues":{},"accent":{"perso":16739226},"theme":"sombre","animations":false}"#;
        let a: Apparence = serde_json::from_str(v026).unwrap();
        assert_eq!(a, Apparence { accent: ModeAccent::Perso(0xFF6B9A), theme: Some(ModeTheme::Sombre), animations: false, ..Apparence::default() });
        assert_eq!((a.taille_texte, a.densite, a.arrondi, a.police.clone(), a.partage_vu), (1.0, Densite::Normale, None, None, 0));
        assert_eq!(a.nuit.mode, ModeNuit::Jour, "profil Nuit coupé par défaut");
        let b = Apparence { densite: Densite::Aeree, arrondi: Some(3), taille_texte: 1.15, nuit: ProfilNuit { mode: ModeNuit::Auto, verre: Some(0.4), ..Default::default() }, ..a };
        assert_eq!(serde_json::from_str::<Apparence>(&serde_json::to_string(&b).unwrap()).unwrap(), b);
    }

    #[test]
    fn densite_et_arrondi_appliques() {
        let ctx = Context::default();
        let base = ctx.style_of(ctx.theme()).spacing.clone();
        let mut h = Habillage::new(&ctx, super::super::identite::EXPLORATEUR, Apparence::default(), true);
        assert_eq!(ctx.style_of(ctx.theme()).spacing.item_spacing, base.item_spacing, "normale : rien ne change");
        assert_eq!((h.ligne(), h.arrondi()), (30.0, 12));
        assert_eq!(h.executer(&ctx, "apparence.densite.compacte"), Some(Retour::Fait));
        let sp = ctx.style_of(ctx.theme()).spacing.clone();
        assert_eq!(sp.item_spacing, (base.item_spacing * 0.8).round());
        assert_eq!(sp.interact_size.y, (base.interact_size.y * 0.8).round());
        assert_eq!(h.ligne(), 24.0);
        h.executer(&ctx, "apparence.densite.aeree");
        assert_eq!(ctx.style_of(ctx.theme()).spacing.item_spacing, (base.item_spacing * 1.25).round(), "toujours depuis la base");
        h.executer(&ctx, "apparence.densite.normale");
        assert_eq!(ctx.style_of(ctx.theme()).spacing.item_spacing, base.item_spacing, "base rendue");
        h.apparence.arrondi = Some(20);
        h.appliquer(&ctx);
        assert_eq!(h.arrondi(), 20);
        assert_eq!(h.cadre().corner_radius, CornerRadius::same(20));
        let v = ctx.style_of(ctx.theme()).visuals.clone();
        assert_eq!((v.widgets.inactive.corner_radius, v.window_corner_radius), (CornerRadius::same(10), CornerRadius::same(16)));
        h.apparence.arrondi = None;
        h.appliquer(&ctx);
        assert_eq!(ctx.style_of(ctx.theme()).visuals.widgets.inactive.corner_radius, CornerRadius::same(6));
    }

    #[test]
    fn taille_du_texte_sur_tout_le_texte() {
        let ctx = Context::default();
        super::super::install_fonts(&ctx);
        let mut h = Habillage::new(&ctx, super::super::identite::EXPLORATEUR, Apparence::default(), true);
        let largeur = |ctx: &Context, h: &mut Habillage| {
            let mut w = 0.0;
            for _ in 0..2 {
                let mut out = ctx.run_ui(Default::default(), |ui| {
                    h.debut(ui.ctx());
                    // FontId fixe, comme les applis qui peignent elles-mêmes
                    w = ui.painter().layout_no_wrap("Bonjour tout le monde".into(), egui::FontId::proportional(14.0), Color32::WHITE).size().x;
                });
                out.textures_delta.clear();
            }
            w
        };
        let w1 = largeur(&ctx, &mut h);
        h.executer(&ctx, "apparence.texte.plus");
        h.executer(&ctx, "apparence.texte.plus");
        assert!((h.apparence.taille_texte - 1.1).abs() < 1e-6);
        let w2 = largeur(&ctx, &mut h);
        assert!((w2 / w1 - 1.1).abs() < 0.04, "{w1} → {w2}");
        h.executer(&ctx, "apparence.texte.normal");
        let w3 = largeur(&ctx, &mut h);
        assert!((w3 - w1).abs() < 0.5, "{w1} → {w3}");
    }

    fn dossier(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("socle-test-hab-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn image(ctx: &Context, h: &mut Habillage) {
        let mut out = ctx.run_ui(Default::default(), |ui| h.debut(ui.ctx()));
        out.textures_delta.clear();
    }

    /// Une image qui a une couleur vive, dans `d`.
    fn photo(d: &std::path::Path, nom: &str, w: u32, h: u32) -> PathBuf {
        let p = d.join(nom);
        std::fs::create_dir_all(d).unwrap();
        image::RgbImage::from_fn(w, h, |x, y| image::Rgb([230, (x * 90 / w) as u8, (y * 60 / h) as u8])).save(&p).unwrap();
        p
    }

    /// Les sept applis, chacune avec son identité.
    fn applis() -> Vec<Identite> {
        use super::super::identite::*;
        vec![EXPLORATEUR, LANCEUR, MEMOIRE, CENTRE, LECTEUR, VIGIE, TACHES]
    }

    /// Réglages de l'utilisateur dans Files : l'image est le fond de la vue « bureau ».
    fn reglages_files(img: &std::path::Path) -> Apparence {
        let mut a = Apparence { police: Some("Arial".into()), theme: Some(ModeTheme::Sombre), ..Apparence::default() };
        a.vues.insert("bureau".into(), Fond { source: Source::Image { chemin: img.to_path_buf() }, flou: 0.0, voile: 0.0, verre: 0.65, exact: true, flou_verre: 0.17, ..Fond::default() });
        a
    }

    fn appli(ctx: &Context, i: Identite, a: Apparence, socle: &std::path::Path) -> Habillage {
        let mut h = Habillage::new(ctx, i, a, true);
        h.set_dossier_socle(socle.to_path_buf());
        h.set_dossier_cache(&format!("SocleTest072-{}", std::process::id()));
        h
    }

    /// Ce que l'utilisateur voit : couleurs, coins, fond, police, densité.
    fn aspect(h: &Habillage) -> (Palette, u8, Fond, Option<String>, Densite, f32) {
        (*h.palette(), h.arrondi(), h.fond_affiche(), h.apparence.police.clone(), h.apparence.densite, h.apparence.taille_texte)
    }

    /// Dessine jusqu'à ce que le fond soit prêt.
    fn attendre_fond(ctx: &Context, h: &mut Habillage) {
        let fin = Instant::now() + Duration::from_secs(10);
        let mut buf = vec![0u32; 64 * 48];
        loop {
            image(ctx, h);
            h.composer(ctx, &mut buf, 64, 48);
            if h.fond_affiche().source.est_uni() || h.calques.is_some() || Instant::now() > fin {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(h.erreur().is_none(), "{:?}", h.erreur());
        image(ctx, h);
    }

    /// Retour de l'utilisateur : « quand je fais appliquer à toutes mes applis, que ça mette dans
    /// toutes les applis le thème en question ».
    #[test]
    fn partage_meme_aspect_dans_les_sept_applis() {
        let d = dossier("partage-aspect");
        let ctx = Context::default();
        let img = photo(&d, "mon image.png", 320, 200);
        let mut files = appli(&ctx, applis()[0], reglages_files(&img), &d);
        files.vue("bureau");
        attendre_fond(&ctx, &mut files);
        files.partager_theme().unwrap();
        let voulu = aspect(&files);
        assert!(matches!(&voulu.2.source, Source::Image { chemin } if *chemin == img));
        for i in applis().into_iter().skip(1) {
            // chaque appli a déjà ses propres réglages, fond de vue compris
            let mut a = Apparence { fond: Some(Fond::default()), arrondi: Some(3), accent: ModeAccent::Perso(0x00FF00), ..Apparence::default() };
            a.vues.insert("table".into(), Fond { source: Source::Spotlight, ..Fond::default() });
            let mut h = appli(&ctx, i, a, &d);
            h.vue("table");
            attendre_fond(&ctx, &mut h);
            assert!(aspect(&h) == voulu, "{} :\n{:?}\nau lieu de\n{:?}", i.nom, aspect(&h), voulu);
            assert!(h.modifie(), "à enregistrer");
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    /// L'image donne un accent un peu différent selon la taille de la fenêtre : celui de l'envoi
    /// est gardé, jusqu'à ce que l'on change d'image.
    #[test]
    fn partage_meme_accent_quelle_que_soit_la_fenetre() {
        let d = dossier("partage-accent");
        let ctx = Context::default();
        let (img, autre) = (photo(&d, "a.png", 320, 200), photo(&d, "b.png", 200, 320));
        let mut e = appli(&ctx, applis()[0], reglages_files(&img), &d);
        e.vue("bureau");
        attendre_fond(&ctx, &mut e);
        let mut t = e.theme();
        let x = t.aspect.as_mut().unwrap().accent_image.as_mut().expect("accent de l'image");
        assert_eq!(x.0, img);
        x.1 = 0x12D4A0; // comme si l'envoi avait trouvé une autre couleur
        let mut h = appli(&ctx, applis()[3], t, &d);
        image(&ctx, &mut h);
        assert_eq!(h.palette().accent, super::super::hex(0x12D4A0), "dès la première image, avant que le fond soit prêt");
        attendre_fond(&ctx, &mut h);
        assert_eq!(h.palette().accent, super::super::hex(0x12D4A0));
        h.utiliser(&ctx, autre);
        h.calques = None;
        attendre_fond(&ctx, &mut h);
        assert_ne!(h.palette().accent, super::super::hex(0x12D4A0));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Retour de l'utilisateur : « quand je fais importer le thème, ça n'applique pas le nouveau ».
    #[test]
    fn import_remplace_tout_et_garde_une_sauvegarde() {
        let (d, d2) = (dossier("import"), dossier("import-ailleurs"));
        let ctx = Context::default();
        let img = photo(&d, "mon image.png", 320, 200);
        let mut files = appli(&ctx, applis()[0], reglages_files(&img), &d);
        files.vue("bureau");
        attendre_fond(&ctx, &mut files);
        let f = files.exporter_theme("Dear").unwrap();
        // dans Files lui-même : la vue « bureau » avait son propre fond
        let mut avant = Apparence { arrondi: Some(2), ..Apparence::default() };
        avant.vues.insert("bureau".into(), Fond { source: Source::Uni, ..Fond::default() });
        let mut h = appli(&ctx, applis()[0], avant.clone(), &d2);
        h.vue("bureau");
        assert_eq!(h.importer_theme(&ctx, &f).unwrap(), "Thème importé");
        attendre_fond(&ctx, &mut h);
        let (a, b) = (aspect(&h), aspect(&files));
        assert!((&a.0, a.1, &a.3) == (&b.0, b.1, &b.3), "{a:?}\nau lieu de\n{b:?}");
        let Source::Image { chemin } = &a.2.source else { panic!("{:?}", a.2) };
        assert!(chemin.starts_with(d2.join("images")) && std::fs::read(chemin).unwrap() == std::fs::read(&img).unwrap());
        // la sauvegarde remet l'ancienne apparence, fond de vue compris
        let s = std::fs::read_dir(d2.join("sauvegardes")).unwrap().flatten().next().unwrap().path();
        h.importer_theme(&ctx, &s).unwrap();
        assert_eq!(h.apparence, avant);
        // ancien fichier (celui de l'utilisateur, v0.7.1) : pas de fond dedans, on le dit, et le
        // sien reste
        std::fs::write(d.join("vieux.json"), r#"{"fond":null,"vues":{},"accent":"image","theme":"sombre","police":"Arial","arrondi":null}"#).unwrap();
        let dit = h.importer_theme(&ctx, &d.join("vieux.json")).unwrap();
        assert!(dit.contains("sans fond") && h.apparence.police.as_deref() == Some("Arial"), "{dit}");
        assert_eq!(h.apparence.vues, avant.vues);
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&d2);
    }

    /// « Image » sans image choisie (cas réel de Clip) : envoyé comme la couleur unie que l'on voit.
    #[test]
    fn image_jamais_choisie_envoyee_comme_un_fond_uni() {
        let d = dossier("partage-vide");
        let ctx = Context::default();
        let vide = Fond { source: Source::Image { chemin: PathBuf::new() }, ..Fond::default() };
        let mut h = appli(&ctx, applis()[2], Apparence { fond: Some(vide), ..Apparence::default() }, &d);
        h.partager_theme().unwrap();
        assert_eq!(perso::lire_partage(&d).unwrap().1.theme.fond.unwrap().source, Source::Uni);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Sans rien de choisi, les défauts sont ceux de l'appli qui envoie, pas de celle qui reçoit.
    #[test]
    fn partage_des_valeurs_par_defaut() {
        let ctx = Context::default();
        for envoi in [super::super::identite::LANCEUR, super::super::identite::MEMOIRE, super::super::identite::TACHES] {
            let d = dossier(&format!("partage-defaut-{}", envoi.id));
            let a = Apparence { theme: None, fond: Some(Fond { source: Source::Uni, ..Fond::default() }), ..Apparence::default() };
            let mut e = appli(&ctx, envoi, a, &d);
            image(&ctx, &mut e);
            e.partager_theme().unwrap();
            for i in applis() {
                let mut h = appli(&ctx, i, Apparence::default(), &d);
                image(&ctx, &mut h);
                assert!(aspect(&h) == aspect(&e), "{} → {}", envoi.nom, i.nom);
                assert_eq!(h.teintes(), e.teintes(), "même teinte de verre");
            }
            let _ = std::fs::remove_dir_all(&d);
        }
    }

    #[test]
    fn theme_partage_adopte() {
        let d = dossier("partage");
        let ctx = Context::default();
        let mut a = Habillage::new(&ctx, super::super::identite::EXPLORATEUR, Apparence::default(), true);
        a.set_dossier_socle(d.clone());
        let mut b = Habillage::new(&ctx, super::super::identite::MEMOIRE, Apparence::default(), true);
        b.set_dossier_socle(d.clone());
        b.apparence.vues.insert("dev".into(), Fond::default());
        image(&ctx, &mut b);
        assert!(!b.modifie(), "rien de partagé : rien ne change");
        a.apparence.densite = Densite::Compacte;
        a.apparence.accent = ModeAccent::Perso(0x3EE6A8);
        a.partager_theme().unwrap();
        let h = a.apparence.partage_vu;
        assert!(h > 0);
        image(&ctx, &mut a);
        assert_eq!(a.apparence.densite, Densite::Compacte, "l'appli qui partage ne se relit pas");
        image(&ctx, &mut b);
        // prévenue par le système de fichiers, sans attendre les 5 s de la vérification
        let fin = Instant::now() + Duration::from_secs(4);
        while b.apparence.densite == Densite::Normale && Instant::now() < fin {
            std::thread::sleep(Duration::from_millis(10));
            image(&ctx, &mut b);
        }
        assert_eq!((b.apparence.densite, b.apparence.accent, b.apparence.partage_vu), (Densite::Compacte, ModeAccent::Perso(0x3EE6A8), h));
        assert!(b.apparence.vues.is_empty(), "les fonds de vue masqueraient le thème reçu");
        assert!(b.modifie());
        // déjà vu : un nouveau démarrage ne l'adopte pas une 2e fois
        let mut c = Habillage::new(&ctx, super::super::identite::MEMOIRE, Apparence { partage_vu: h, ..Apparence::default() }, true);
        c.set_dossier_socle(d.clone());
        image(&ctx, &mut c);
        assert_eq!(c.apparence.densite, Densite::Normale);
        // export puis import
        let p = a.exporter_theme("compact").unwrap();
        assert_eq!(a.themes().len(), 1);
        c.importer_theme(&ctx, &p).unwrap();
        assert_eq!((c.apparence.densite, c.apparence.partage_vu), (Densite::Compacte, h));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn profil_nuit_selon_le_centre() {
        let d = dossier("centre");
        let f = d.join("niveau-ecran.txt");
        let ctx = Context::default();
        let nuit = ProfilNuit { mode: ModeNuit::Auto, suivre_centre: true, theme: ModeTheme::Sombre, accent: Some(ModeAccent::Perso(0xC97CF0)), voile: 0.3, verre: Some(0.7) };
        let app = Apparence { theme: Some(ModeTheme::Clair), fond: Some(Fond { voile: 0.2, ..Fond::default() }), nuit, ..Apparence::default() };
        let mut h = Habillage::new(&ctx, super::super::identite::EXPLORATEUR, app, false);
        h.set_fichier_centre(f.clone());
        std::fs::write(&f, "jour\n").unwrap();
        image(&ctx, &mut h);
        assert!(!h.nuit() && !h.sombre(), "jour : thème clair du jour");
        std::fs::write(&f, "soir\n").unwrap();
        h.verif = None;
        image(&ctx, &mut h);
        assert!(h.nuit() && h.sombre(), "soir : profil Nuit (sombre)");
        assert_eq!(h.palette().accent, couleur::accent_lisible(super::super::hex(0xC97CF0), h.palette_base().surface));
        let fa = h.fond_affiche();
        assert!((fa.voile - 0.5).abs() < 1e-6 && fa.exact && fa.verre == 0.7);
        assert_eq!(h.fond_actif().voile, 0.2, "le réglage du jour n'est pas touché");
        std::fs::write(&f, "nuit").unwrap();
        h.verif = None;
        image(&ctx, &mut h);
        assert!(h.nuit());
        std::fs::write(&f, "jour").unwrap();
        image(&ctx, &mut h);
        assert!(h.nuit(), "relu au plus toutes les 5 s");
        h.verif = None;
        image(&ctx, &mut h);
        assert!(!h.nuit() && !h.sombre());
        // choix manuel
        h.executer(&ctx, "apparence.nuit.nuit");
        assert!(h.nuit() && h.sombre());
        h.executer(&ctx, "apparence.nuit.jour");
        assert!(!h.nuit() && !h.sombre());
        let _ = std::fs::remove_dir_all(&d);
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

    #[test]
    fn type_de_fond_garde_le_dernier_choix() {
        // Dossier choisi, puis Uni, puis de nouveau Dossier : le dossier revient (idem image)
        let d = dossier("derniers");
        let img = d.join("a.png");
        std::fs::write(&img, b"x").unwrap();
        let ctx = Context::default();
        let mut h = Habillage::new(&ctx, super::super::identite::MEMOIRE, Apparence::default(), true);
        h.utiliser(&ctx, d.clone());
        let mut f = h.fond_actif();
        for (i, attendu) in [(0, Source::Uni), (2, Source::Dossier { chemin: d.clone(), minutes: 30 })] {
            h.changer_type_de_fond(&mut f, i);
            assert_eq!(f.source, attendu);
            h.set_fond(&ctx, f.clone());
        }
        h.utiliser(&ctx, img.clone());
        let mut f = h.fond_actif();
        h.changer_type_de_fond(&mut f, 0);
        h.set_fond(&ctx, f.clone());
        h.changer_type_de_fond(&mut f, 1);
        assert_eq!(f.source, Source::Image { chemin: img.clone() }, "l'image revient");
        h.changer_type_de_fond(&mut f, 2);
        assert_eq!(f.source, Source::Dossier { chemin: d.clone(), minutes: 30 }, "et le dossier aussi");
        // gardé dans les réglages, mais pas dans un thème exporté ou partagé
        let a: Apparence = serde_json::from_str(&serde_json::to_string(&h.apparence).unwrap()).unwrap();
        assert_eq!(a.derniers_fonds.len(), 3);
        assert!(h.theme().derniers_fonds.is_empty());
        // un fichier disparu n'est pas rendu
        std::fs::remove_file(&img).unwrap();
        h.changer_type_de_fond(&mut f, 1);
        assert_eq!(f.source, Source::Image { chemin: PathBuf::new() });
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn theme_personnalise_lisible() {
        let ctx = Context::default();
        let mut a = Apparence::default();
        a.couleurs = CouleursTheme { principale: 0xF4EBDD, secondaire: 0xFFFFFF };
        let mut h = Habillage::new(&ctx, super::super::identite::BILAN, a, true);
        assert_eq!(h.executer(&ctx, "apparence.theme.perso"), Some(Retour::Fait));
        let p = *h.palette();
        assert!(!h.sombre() && !p.dark, "couleurs claires : texte foncé");
        assert_eq!(p.bg, super::super::hex(0xF4EBDD));
        for fond in [p.bg, p.surface] {
            assert!(couleur::contraste(p.text, fond) >= 4.5 && couleur::contraste(p.muted, fond) >= 4.5);
        }
        assert!(couleur::contraste(p.accent, p.surface) >= 3.0, "accent ajusté aux surfaces");
        assert!(!h.couleurs_peu_lisibles());
        // couleurs sombres : texte clair
        h.apparence.couleurs = CouleursTheme { principale: 0x101820, secondaire: 0x1C2A36 };
        image(&ctx, &mut h);
        h.rafraichir(&ctx);
        assert!(h.sombre() && h.palette().dark);
        assert!(couleur::contraste(h.palette().text, h.palette().surface) >= 7.0);
        // gris moyen sur les deux : signalé peu lisible
        h.apparence.couleurs = CouleursTheme { principale: 0x777777, secondaire: 0x787878 };
        assert!(h.couleurs_peu_lisibles());
        // sauvegardé et partagé avec le thème ; retrouvé après un autre thème
        assert_eq!(h.theme().couleurs, h.apparence.couleurs);
        h.executer(&ctx, "apparence.theme.clair");
        h.executer(&ctx, "apparence.theme.perso");
        assert_eq!(h.apparence.couleurs.principale, 0x777777);
        let b: Apparence = serde_json::from_str(&serde_json::to_string(&h.apparence).unwrap()).unwrap();
        assert_eq!(b.theme, Some(ModeTheme::Perso));
        assert_eq!(b.couleurs, h.apparence.couleurs);
    }

    /// Textes et couleurs de remplissage dessinés par `f`.
    fn dessine(h: &mut Habillage, ctx: &Context, mut f: impl FnMut(&mut Habillage, &mut Ui)) -> (Vec<String>, Vec<Color32>) {
        fn voir(s: &egui::Shape, t: &mut Vec<String>, c: &mut Vec<Color32>) {
            match s {
                egui::Shape::Text(x) => t.push(x.galley.rows.iter().map(|r| r.text()).collect()),
                egui::Shape::Rect(r) => c.push(r.fill),
                egui::Shape::Vec(l) => l.iter().for_each(|s| voir(s, t, c)),
                _ => {}
            }
        }
        let entree = || egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(700.0, 900.0))), ..Default::default() };
        // deux images : la première mesure les grilles sans les montrer
        crate::image_d_essai(ctx, entree(), |ui| f(h, ui));
        let o = crate::image_d_essai(ctx, entree(), |ui| f(h, ui));
        let (mut t, mut c) = (Vec::new(), Vec::new());
        o.shapes.iter().for_each(|s| voir(&s.shape, &mut t, &mut c));
        (t, c)
    }

    /// Tasks O2 : fenêtre cachée, le fond est rendu ; au retour il revient pareil, sans que
    /// l'accent passe par une autre couleur.
    #[test]
    fn fond_libere_puis_refait() {
        let ctx = Context::default();
        let d = dossier("libere");
        let img = photo(&d, "photo.png", 320, 200);
        let fond = Fond { source: Source::Image { chemin: img }, ..Fond::default() };
        let mut h = appli(&ctx, super::super::identite::TACHES, Apparence { fond: Some(fond), ..Apparence::default() }, &d);
        attendre_fond(&ctx, &mut h);
        let avant = aspect(&h);
        let faible = Arc::downgrade(h.calques.as_ref().expect("fond prêt"));
        h.liberer();
        assert!(faible.upgrade().is_none(), "mémoire rendue");
        image(&ctx, &mut h);
        assert_eq!(h.palette().accent, avant.0.accent, "l'accent ne change pas en attendant");
        attendre_fond(&ctx, &mut h);
        assert!(h.calques.is_some() && aspect(&h) == avant);
        // libéré, puis passé en uni : l'accent de l'image ne reste pas
        h.liberer();
        h.set_fond(&ctx, Fond { source: Source::Uni, ..Fond::default() });
        image(&ctx, &mut h);
        assert_ne!(h.palette().accent, avant.0.accent);
        let _ = std::fs::remove_dir_all(d);
    }

    /// Clip V5 : un réglage sans effet n'est pas montré.
    #[test]
    fn reglages_sans_effet_absents() {
        let ctx = Context::default();
        let d = std::env::temp_dir().join(format!("socle-sans-effet-{}", std::process::id()));
        let mut h = appli(&ctx, super::super::identite::MEMOIRE, Apparence { fond: Some(Fond { source: Source::Uni, ..Fond::default() }), ..Apparence::default() }, &d);
        let a = |t: &[String], x: &str| t.iter().any(|t| t == x);
        let (t, _) = dessine(&mut h, &ctx, |h, ui| _ = h.reglages_fond(ui));
        assert!(a(&t, "Fond") && a(&t, "Accent"), "{t:?}");
        assert!(!a(&t, "Flou du verre") && !a(&t, "Cadrage"), "{t:?}");
        let (t, _) = dessine(&mut h, &ctx, |h, ui| _ = h.reglages_perso(ui));
        assert!(a(&t, "Densité") && !a(&t, "Assombrir"), "{t:?}");
        h.apparence.nuit.mode = ModeNuit::Nuit;
        let (t, _) = dessine(&mut h, &ctx, |h, ui| _ = h.reglages_perso(ui));
        assert!(a(&t, "Assombrir"), "{t:?}");
        h.apparence.fond = Some(Fond { source: Source::Image { chemin: "absente.png".into() }, ..Fond::default() });
        let (t, _) = dessine(&mut h, &ctx, |h, ui| _ = h.reglages_fond(ui));
        assert!(a(&t, "Flou du verre") && a(&t, "Cadrage"), "{t:?}");
    }

    /// Clip V4 : l'onglet prend les couleurs de l'appli.
    #[test]
    fn reglages_aux_couleurs_de_l_appli() {
        let ctx = Context::default();
        let d = std::env::temp_dir().join(format!("socle-couleurs-{}", std::process::id()));
        let mut h = appli(&ctx, super::super::identite::MEMOIRE, Apparence { fond: Some(Fond { source: Source::Uni, ..Fond::default() }), ..Apparence::default() }, &d);
        let socle = *h.palette();
        let brun = Palette { bg: crate::theme::hex(0x2A2018), soft: crate::theme::hex(0x4A3A2C), ..socle };
        let tout = |h: &mut Habillage, ui: &mut Ui| _ = h.reglages(ui);
        let (_, c) = dessine(&mut h, &ctx, tout);
        assert!(c.contains(&socle.soft) && !c.contains(&brun.soft));
        h.set_palette_affichee(Some(brun));
        // les boutons d'egui suivent les visuels de l'appli, pas cette palette
        crate::theme::apply(&ctx, &brun);
        let (_, c) = dessine(&mut h, &ctx, tout);
        assert!(c.contains(&brun.soft) && c.contains(&brun.bg) && !c.contains(&socle.soft) && !c.contains(&socle.bg), "{c:?}");
    }
}
