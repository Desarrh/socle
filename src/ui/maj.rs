//! Mise à jour, la même dans toutes les applis. [`MiseAJour`] se garde dans l'appli et donne :
//! - [`bloc`](MiseAJour::bloc), en haut des réglages et de la fenêtre Apparence : version
//!   installée, « Rechercher », « Mettre à jour », dernière vérification, vérification automatique,
//!   et « Tout mettre à jour » si l'appli vient de Copper ;
//! - [`pastille`](MiseAJour::pastille), toujours visible sur la fenêtre principale quand une
//!   version existe : un clic installe ;
//! - [`bandeau`](MiseAJour::bandeau), en bas de la fenêtre : avancement, puis en cas d'échec la
//!   raison, « Réessayer » et « Télécharger à la main ».

use crate::copper;
use crate::icons::Icon;
use crate::theme::Palette as Colors;
use crate::tr;
use crate::ui::bouton::Bouton;
use crate::update::{Echec, Etape, Etat, Installation, Release, Updater, due};
use egui::{Align2, Button, Color32, Context, CornerRadius, FontId, Frame, Label, Margin, ProgressBar, RichText, Sense, Ui, vec2};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Bouton secondaire aux couleurs du thème (celui de [`Bouton`] est d'un gris fixe).
fn secondaire(ui: &mut Ui, p: &Colors, texte: &str, actif: bool) -> egui::Response {
    let fond = crate::theme::blend(p.popup, p.text, 0.10);
    let b = Button::new(RichText::new(texte).color(p.text).size(13.0)).fill(fond).stroke((1.0, crate::theme::blend(p.popup, p.text, 0.18))).corner_radius(8.0);
    ui.add_enabled(actif, b.min_size(vec2(0.0, crate::ui::bouton::HAUTEUR)))
}

/// À garder dans les réglages de l'appli (`#[serde(default)]`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reglages {
    /// Chercher une nouvelle version une fois par jour.
    pub auto: bool,
    /// Dernière vérification réussie (secondes Unix, 0 : jamais).
    pub derniere: u64,
}

impl Default for Reglages {
    fn default() -> Self {
        Reglages { auto: true, derniere: 0 }
    }
}

/// Réveille la boucle d'événements de l'appli, depuis n'importe quel thread.
type Reveil = Arc<dyn Fn() + Send + Sync>;

/// Réponse d'une recherche, posée par son thread.
type Reponse = Arc<Mutex<Option<Result<Option<Release>, Echec>>>>;

/// Après un échec (hors ligne), la recherche automatique attend avant de réessayer.
const PATIENCE: Duration = Duration::from_secs(3600);

/// Mise à jour d'une appli : recherche, installation et affichage.
pub struct MiseAJour {
    u: Updater,
    /// À enregistrer avec les réglages de l'appli quand [`debut`](Self::debut) rend vrai.
    pub reglages: Reglages,
    installation: Installation,
    dispo: Option<Release>,
    reponse: Option<Reponse>,
    erreur: Option<Echec>,
    prochaine: Option<Instant>,
    /// Copper-setup, si cette appli vient de lui (cherché une fois, hors de l'interface).
    copper: Option<Arc<Mutex<Option<PathBuf>>>>,
    /// Le bloc est affiché : il montre déjà ce que dirait le bandeau.
    bloc_vu: bool,
    bloc_dessine: bool,
    modifie: bool,
    reveil: Option<Reveil>,
}

fn maintenant() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn en_test() -> bool {
    std::env::var_os("SOCLE_TEST").is_some() || std::env::args().any(|a| a == "--test-hors-ecran")
}

impl MiseAJour {
    /// Ne fait rien d'autre que se souvenir : la recherche part au premier [`debut`](Self::debut).
    pub fn new(u: Updater, reglages: Reglages) -> Self {
        MiseAJour { u, reglages, installation: Installation::default(), dispo: None, reponse: None, erreur: None, prochaine: None, copper: None, bloc_vu: false, bloc_dessine: false, modifie: false, reveil: None }
    }

    /// Appli qui vit fenêtre cachée : `f` réveille sa boucle d'événements (`proxy.send_event(…)`),
    /// qui doit alors regarder [`terminee`](Self::terminee) et [`etat`](Self::etat) même sans
    /// dessiner. Fenêtre cachée, `request_repaint` ne suffit pas : tant qu'aucune image n'est faite,
    /// egui n'annonce que la première demande, et la fin d'une installation passerait inaperçue.
    pub fn reveiller_par(&mut self, f: impl Fn() + Send + Sync + 'static) {
        self.reveil = Some(Arc::new(f));
    }

    /// Ce qui prévient l'appli d'un changement.
    fn prevenir(&self, ctx: &Context) -> impl Fn() + Send + Sync + 'static {
        let (ctx, reveil) = (ctx.clone(), self.reveil.clone());
        move || {
            ctx.request_repaint();
            if let Some(f) = &reveil {
                f();
            }
        }
    }

    /// Où en est l'installation : pour annoncer un échec quand la fenêtre est cachée.
    pub fn etat(&self) -> Etat {
        self.installation.etat()
    }

    /// À appeler au début de chaque image. Cherche une fois par jour si c'est réglé ainsi (jamais
    /// en mode test) et reçoit la réponse. Vrai si [`reglages`](Self::reglages) a changé.
    pub fn debut(&mut self, ctx: &Context) -> bool {
        self.bloc_vu = std::mem::take(&mut self.bloc_dessine);
        let recu = self.reponse.as_ref().and_then(|r| r.lock().unwrap_or_else(|e| e.into_inner()).take());
        if let Some(r) = recu {
            self.recevoir(r);
        }
        if self.reglages.auto && self.reponse.is_none() && self.dispo.is_none() && due(self.reglages.derniere) && self.prochaine.is_none_or(|t| Instant::now() >= t) && !cfg!(test) && !en_test() {
            self.chercher(ctx);
        }
        std::mem::take(&mut self.modifie)
    }

    fn recevoir(&mut self, r: Result<Option<Release>, Echec>) {
        self.reponse = None;
        match r {
            Ok(d) => {
                (self.dispo, self.erreur, self.prochaine) = (d, None, None);
                self.reglages.derniere = maintenant();
                self.modifie = true;
            }
            Err(e) => {
                self.erreur = Some(e);
                self.prochaine = Some(Instant::now() + PATIENCE);
            }
        }
    }

    /// Cherche une nouvelle version tout de suite, sur un thread.
    pub fn chercher(&mut self, ctx: &Context) {
        if self.reponse.is_some() {
            return;
        }
        let r: Reponse = Arc::default();
        self.reponse = Some(r.clone());
        (self.erreur, self.prochaine) = (None, Some(Instant::now() + PATIENCE));
        if en_test() || cfg!(test) {
            return;
        }
        let (u, prevenir) = (self.u.clone(), self.prevenir(ctx));
        std::thread::spawn(move || {
            let x = crate::catch(|| u.chercher()).unwrap_or_else(|_| Err(Echec::de(tr!("erreur interne"))));
            *r.lock().unwrap_or_else(|e| e.into_inner()) = Some(x);
            prevenir();
        });
    }

    /// Nouvelle version trouvée.
    pub fn disponible(&self) -> Option<&Release> {
        self.dispo.as_ref()
    }

    /// Installe la version trouvée (sans effet s'il n'y en a pas, ou si c'est déjà en cours).
    pub fn installer(&self, ctx: &Context) {
        if let Some(r) = &self.dispo {
            self.installation.lancer(&self.u, r, self.prevenir(ctx));
        }
    }

    /// La nouvelle version tourne déjà : enregistrer et fermer l'appli tout de suite.
    pub fn terminee(&self) -> bool {
        self.installation.terminee()
    }

    /// Avancement ou erreur d'une installation, sur toute la largeur de `ui` (rien sinon, ni quand
    /// le bloc est à l'écran : il le montre). En bas de la fenêtre principale.
    pub fn bandeau(&self, ui: &mut Ui, p: &Colors) {
        if !self.bloc_vu {
            bandeau(ui, p, &self.installation);
        }
    }

    /// Pastille « v1.2.3 », visible seulement quand une version existe : à mettre dans la barre du
    /// haut de la fenêtre principale. Un clic installe ; l'avancement s'y lit aussi.
    pub fn pastille(&self, ui: &mut Ui, p: &Colors) {
        let Some(r) = &self.dispo else { return };
        let etat = self.installation.etat();
        let texte = if let Etat::EnCours { part, .. } = etat { format!("{:.0} %", part * 100.0) } else { r.tag.clone() };
        let g = ui.painter().layout_no_wrap(texte, FontId::proportional(12.5), p.on_accent);
        let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 34.0, 22.0), Sense::click());
        let fond = if resp.hovered() { crate::theme::blend(p.accent, p.text, 0.15) } else { p.accent };
        ui.painter().rect_filled(rect, 11.0, fond);
        crate::icons::paint(ui.painter(), egui::Rect::from_center_size(rect.left_center() + vec2(15.0, 0.0), vec2(14.0, 14.0)), Icon::Download, p.on_accent);
        ui.painter().galley(Align2::LEFT_CENTER.align_size_within_rect(g.size(), rect.with_min_x(rect.min.x + 25.0)).min, g, p.on_accent);
        if resp.on_hover_text(tr!("Mettre à jour {app} : un clic installe et redémarre", app = self.u.nom())).clicked() {
            self.installer(ui.ctx());
        }
    }

    /// Ligne d'état sous le nom de l'appli.
    fn situation(&self) -> String {
        if self.reponse.is_some() {
            return tr!("Recherche de mises à jour…").to_string();
        }
        if let Some(r) = &self.dispo {
            return tr!("Nouvelle version : {v}", v = r.tag);
        }
        if let Some(e) = &self.erreur {
            return tr!("Recherche impossible : {e}", e = e.texte);
        }
        match self.reglages.derniere {
            0 => tr!("Jamais vérifié").to_string(),
            t => tr!("À jour, vérifié il y a {d}", d = crate::ui::ago(maintenant().saturating_sub(t) as f32)),
        }
    }

    /// Bloc des réglages. En haut des réglages de l'appli et de sa fenêtre Apparence.
    pub fn bloc(&mut self, ui: &mut Ui, p: &Colors) {
        self.bloc_dessine = true;
        if self.copper.is_none() {
            let c: Arc<Mutex<Option<PathBuf>>> = Arc::default();
            self.copper = Some(c.clone());
            let ctx = ui.ctx().clone();
            if !cfg!(test) && !en_test() && std::env::current_exe().is_ok_and(|e| copper::installee(&e)) {
                std::thread::spawn(move || {
                    *c.lock().unwrap_or_else(|e| e.into_inner()) = copper::copper();
                    ctx.request_repaint();
                });
            }
        }
        ui.label(RichText::new(tr!("Mise à jour")).size(crate::theme::taille::TITRE).strong());
        ui.add_space(4.0);
        if self.installation.etat() != Etat::Repos {
            bandeau(ui, p, &self.installation);
            return;
        }
        ui.add(Label::new(RichText::new(format!("{} {}", self.u.nom(), self.u.current)).color(p.text)).wrap());
        let couleur = if self.dispo.is_some() { p.accent } else { p.muted };
        ui.add(Label::new(RichText::new(self.situation()).color(couleur)).wrap());
        if let (None, None, Some(page)) = (&self.reponse, &self.dispo, self.erreur.as_ref().and_then(|e| e.page.as_ref())) {
            ui.hyperlink_to(RichText::new(tr!("Voir la dernière version sur GitHub")).color(p.accent), page);
        }
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            if self.dispo.is_some() {
                if Bouton::principal(tr!("Mettre à jour")).show(ui, p).clicked() {
                    self.installer(ui.ctx());
                }
            } else if secondaire(ui, p, tr!("Rechercher"), self.reponse.is_none()).clicked() {
                let ctx = ui.ctx().clone();
                self.chercher(&ctx);
            }
            let setup = self.copper.as_ref().and_then(|c| c.lock().unwrap_or_else(|e| e.into_inner()).clone());
            if let Some(setup) = setup
                && secondaire(ui, p, tr!("Tout mettre à jour"), true).on_hover_text(tr!("Ouvre Copper, qui met à jour toutes les applis installées")).clicked()
                && let Err(e) = copper::tout_mettre_a_jour(&setup, crate::i18n::current())
            {
                self.erreur = Some(Echec::de(&e.to_string()));
            }
        });
        ui.add_space(4.0);
        if ui.checkbox(&mut self.reglages.auto, tr!("Vérifier une fois par jour")).changed() {
            self.modifie = true;
        }
    }

    /// Impose ce qui est affiché (captures et tests des applis).
    #[doc(hidden)]
    pub fn montrer(&mut self, dispo: Option<Release>, etat: Etat, copper: bool) {
        if let Some(r) = &dispo {
            self.installation.montrer(&self.u, r, etat);
        }
        self.dispo = dispo;
        self.copper = Some(Arc::new(Mutex::new(copper.then(PathBuf::new))));
    }
}

/// Dessine l'état de `i` sur toute la largeur de `ui` (rien au repos). Vrai quand la nouvelle
/// version tourne : enregistrer et fermer l'appli tout de suite.
pub fn bandeau(ui: &mut Ui, p: &Colors, i: &Installation) -> bool {
    let etat = i.etat();
    if etat == Etat::Repos {
        return false;
    }
    // `popup` : opaque même quand les surfaces du thème sont translucides (fond d'image)
    Frame::new().fill(p.popup).stroke((1.0, p.border)).corner_radius(CornerRadius::same(10)).inner_margin(Margin::symmetric(14, 10)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        match &etat {
            Etat::Repos => {}
            Etat::EnCours { .. } | Etat::Terminee => {
                let (etape, part) = if let Etat::EnCours { etape, part } = etat { (etape, part) } else { (Etape::Relance, 1.0) };
                let texte = match etape {
                    Etape::Telechargement => tr!("Téléchargement de la mise à jour…"),
                    Etape::Verification => tr!("Vérification du fichier reçu…"),
                    Etape::Installation => tr!("Installation de la mise à jour…"),
                    Etape::Relance => tr!("Redémarrage…"),
                };
                // redessiné par `Installation` à chaque progrès : aucune animation à entretenir
                ui.add(Label::new(RichText::new(format!("{} · {texte} {:.0} %", i.version(), part * 100.0)).color(p.text)).wrap());
                ui.add(ProgressBar::new(part).desired_height(6.0).fill(p.accent));
                ui.add(Label::new(RichText::new(tr!("L'appli redémarre toute seule à la fin.")).color(p.muted).size(12.0)).wrap());
            }
            Etat::Echec(e) => {
                ui.add(Label::new(RichText::new(tr!("La mise à jour {v} n'a pas pu s'installer", v = i.version())).color(p.del).strong()).wrap());
                ui.add(Label::new(RichText::new(e.to_string()).color(p.text)).wrap().selectable(true));
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    if ui.add(Button::new(RichText::new(tr!("Réessayer")).color(p.on_accent)).fill(p.accent)).clicked() {
                        i.reessayer();
                    }
                    if ui.button(tr!("Télécharger à la main")).on_hover_text(tr!("Ouvre la page de la version dans le navigateur")).clicked()
                        && let Some(page) = i.page()
                    {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(page));
                    }
                    if ui.add(Button::new(tr!("Plus tard")).fill(Color32::TRANSPARENT)).clicked() {
                        i.fermer();
                    }
                });
            }
        }
    });
    i.terminee()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::update::{Erreur, Release, Updater};
    use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, vec2};

    const U: Updater = Updater { repo: "Desarrh/app", current: "1.0.0", asset_suffix: ".zip", exe_name: None };

    fn release() -> Release {
        Release { version: "2.0.0".into(), tag: "v2.0.0".into(), url: String::new(), page: "https://github.com/Desarrh/app/releases/tag/v2.0.0".into(), notes: String::new(), sha256: String::new() }
    }

    /// Une image : textes dessinés avec leur place, adresse ouverte, et la valeur du bandeau.
    fn image(ctx: &egui::Context, i: &Installation, largeur: f32, events: Vec<Event>) -> (Vec<(String, Rect)>, Option<String>, bool) {
        let p = crate::theme::palette(true);
        let mut fin = false;
        let mut out = ctx.run_ui(RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(largeur, 400.0))), events, ..Default::default() }, |ui| fin = bandeau(ui, &p, i));
        out.textures_delta.clear();
        let textes = out.shapes.iter().filter_map(|s| if let Shape::Text(t) = &s.shape { Some((t.galley.text().to_string(), t.visual_bounding_rect())) } else { None }).collect();
        let url = out.platform_output.commands.iter().find_map(|c| if let egui::OutputCommand::OpenUrl(u) = c { Some(u.url.clone()) } else { None });
        (textes, url, fin)
    }

    fn cliquer(ctx: &egui::Context, i: &Installation, texte: &str) -> Option<String> {
        image(ctx, i, 600.0, vec![]);
        let pos = image(ctx, i, 600.0, vec![]).0.iter().find(|t| t.0 == texte).unwrap_or_else(|| panic!("« {texte} » absent")).1.center();
        let b = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        image(ctx, i, 600.0, vec![Event::PointerMoved(pos), b(true)]);
        image(ctx, i, 600.0, vec![b(false)]).1
    }

    #[test]
    fn rien_au_repos_puis_progression_puis_fin() {
        let (ctx, i) = (egui::Context::default(), Installation::default());
        assert!(image(&ctx, &i, 600.0, vec![]).0.is_empty());
        i.montrer(&U, &release(), Etat::EnCours { etape: Etape::Telechargement, part: 0.42 });
        let (t, _, fin) = image(&ctx, &i, 600.0, vec![]);
        assert!(!fin && t[0].0.contains("v2.0.0") && t[0].0.contains("42 %"), "{t:?}");
        i.montrer(&U, &release(), Etat::Terminee);
        assert!(image(&ctx, &i, 600.0, vec![]).2, "l'appli doit se fermer");
    }

    #[test]
    fn erreur_affichee_jusqu_a_fermeture_et_boutons() {
        let (ctx, i) = (egui::Context::default(), Installation::default());
        let e = Erreur::DossierProtege(r"C:\Program Files\App".into());
        i.montrer(&U, &release(), Etat::Echec(e.clone()));
        assert!(image(&ctx, &i, 600.0, vec![]).0.iter().any(|t| t.0 == e.to_string()), "la raison est écrite");
        assert_eq!(cliquer(&ctx, &i, "Télécharger à la main").as_deref(), Some("https://github.com/Desarrh/app/releases/tag/v2.0.0"));
        assert!(matches!(i.etat(), Etat::Echec(_)), "toujours affichée");
        cliquer(&ctx, &i, "Plus tard");
        assert_eq!(i.etat(), Etat::Repos);
    }

    #[test]
    fn etroit_rien_ne_depasse() {
        let (ctx, i) = (egui::Context::default(), Installation::default());
        i.montrer(&U, &release(), Etat::Echec(Erreur::DossierProtege(r"C:\Program Files\Un dossier au nom vraiment tres long\App".into())));
        image(&ctx, &i, 300.0, vec![]);
        for (t, r) in image(&ctx, &i, 300.0, vec![]).0 {
            assert!(r.max.x <= 300.0, "« {t} » dépasse : {r:?}");
        }
    }

    fn textes(m: &mut MiseAJour, quoi: impl Fn(&mut MiseAJour, &mut Ui, &Colors)) -> Vec<String> {
        let (ctx, p) = (egui::Context::default(), crate::theme::palette(true));
        let mut s = vec![];
        for _ in 0..2 {
            let mut out = ctx.run_ui(RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(500.0, 400.0))), ..Default::default() }, |ui| {
                m.debut(ui.ctx());
                quoi(m, ui, &p);
            });
            out.textures_delta.clear();
            s = out.shapes.iter().filter_map(|s| if let Shape::Text(t) = &s.shape { Some(t.galley.text().to_string()) } else { None }).collect();
        }
        s
    }

    #[test]
    fn bloc_dit_ce_qu_il_en_est() {
        let mut m = MiseAJour::new(U, Reglages::default());
        let a = |t: &[String], s: &str| t.iter().any(|t| t.contains(s));
        let t = textes(&mut m, |m, ui, p| m.bloc(ui, p));
        assert!(a(&t, "App 1.0.0") && a(&t, "Jamais vérifié") && a(&t, "Rechercher") && !a(&t, "Tout mettre à jour"), "{t:?}");
        m.recevoir(Ok(None));
        assert!(m.debut(&egui::Context::default()) && m.reglages.derniere > 0, "à enregistrer");
        assert!(a(&textes(&mut m, |m, ui, p| m.bloc(ui, p)), "À jour, vérifié il y a"));
        m.recevoir(Err(Echec { texte: "GitHub limite les recherches, réessayez dans 20 min".into(), page: Some("https://github.com/Desarrh/app/releases/latest".into()) }));
        let t = textes(&mut m, |m, ui, p| m.bloc(ui, p));
        assert!(a(&t, "réessayez dans 20 min") && a(&t, "Voir la dernière version sur GitHub"), "{t:?}");
        m.recevoir(Err(Echec::de("pas de connexion")));
        assert!(!a(&textes(&mut m, |m, ui, p| m.bloc(ui, p)), "Voir la dernière version"), "lien seulement quand il aide");
        assert!(a(&textes(&mut m, |m, ui, p| m.bloc(ui, p)), "pas de connexion"));
        assert!(m.prochaine.is_some_and(|t| t > Instant::now()), "hors ligne : pas de nouvel essai à chaque image");
        m.recevoir(Ok(Some(release())));
        let t = textes(&mut m, |m, ui, p| m.bloc(ui, p));
        assert!(a(&t, "Nouvelle version : v2.0.0") && a(&t, "Mettre à jour") && !a(&t, "Rechercher"), "{t:?}");
        m.montrer(Some(release()), Etat::Repos, true);
        assert!(a(&textes(&mut m, |m, ui, p| m.bloc(ui, p)), "Tout mettre à jour"));
    }

    #[test]
    fn pastille_seulement_s_il_y_a_une_version() {
        let mut m = MiseAJour::new(U, Reglages::default());
        assert!(textes(&mut m, |m, ui, p| m.pastille(ui, p)).is_empty());
        m.montrer(Some(release()), Etat::Repos, false);
        assert_eq!(textes(&mut m, |m, ui, p| m.pastille(ui, p)), ["v2.0.0"]);
        m.montrer(Some(release()), Etat::EnCours { etape: Etape::Telechargement, part: 0.42 }, false);
        assert_eq!(textes(&mut m, |m, ui, p| m.pastille(ui, p)), ["42 %"]);
    }

    #[test]
    fn fenetre_cachee_chaque_changement_reveille_l_appli() {
        // aucune image entre deux changements : egui seul n'annonce que le premier
        let ctx = egui::Context::default();
        let (vus, mieux) = (Arc::new(Mutex::new(0)), Arc::new(Mutex::new(0)));
        let v = vus.clone();
        ctx.set_request_repaint_callback(move |_| *v.lock().unwrap() += 1);
        let mut m = MiseAJour::new(U, Reglages::default());
        let w = mieux.clone();
        m.reveiller_par(move || *w.lock().unwrap() += 1);
        let p = m.prevenir(&ctx);
        (0..5).for_each(|_| p());
        assert!(*vus.lock().unwrap() < 5, "egui regroupe");
        assert_eq!(*mieux.lock().unwrap(), 5);
    }

    #[test]
    fn erreur_dite_une_seule_fois() {
        // réglages ouverts : le bloc la montre, pas le bandeau du bas
        let mut m = MiseAJour::new(U, Reglages::default());
        m.montrer(Some(release()), Etat::Echec(Erreur::Connexion), false);
        let n = |t: Vec<String>| t.iter().filter(|t| t.contains("Pas de connexion")).count();
        assert_eq!(n(textes(&mut m, |m, ui, p| m.bandeau(ui, p))), 1);
        assert_eq!(n(textes(&mut m, |m, ui, p| { m.bandeau(ui, p); m.bloc(ui, p) })), 1);
    }
}
