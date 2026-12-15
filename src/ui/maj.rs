//! Bandeau d'une mise à jour en cours d'installation, visible du début à la fin : avancement, puis
//! en cas d'échec la raison, « Réessayer » et « Télécharger à la main », jusqu'à ce que
//! l'utilisateur ferme.

use crate::theme::Palette as Colors;
use crate::tr;
use crate::update::{Etape, Etat, Installation};
use egui::{Button, Color32, CornerRadius, Frame, Label, Margin, ProgressBar, RichText, Ui};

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
}
