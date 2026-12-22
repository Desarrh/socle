//! Micro-interactions sobres : survol et transitions de 120 à 180 ms, retour immédiat au clic.
//! Une seule durée pour toutes les apps, coupée si l'utilisateur désactive les animations ou si
//! Windows demande moins d'animations (Paramètres → Accessibilité → Effets visuels).
//!
//! Une animation ne coûte que pendant qu'elle dure : egui ne redemande une image que tant
//! qu'une valeur bouge, puis l'app retombe à 0 % de CPU.

use egui::{Color32, Context, CornerRadius, Id, Rect, Response, Ui};

/// Durée d'une transition (survol, apparition, changement de vue).
pub const DUREE: f32 = 0.15;

fn cle() -> Id {
    Id::unique("socle.anim.actives")
}

/// Vrai si Windows demande moins d'animations (`SPI_GETCLIENTAREAANIMATION` à faux).
pub fn windows_reduit() -> bool {
    #[cfg(all(windows, feature = "habillage"))]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW};
        let mut on: i32 = 1;
        let ok = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&mut on as *mut i32).cast(), 0) } != 0;
        ok && on == 0
    }
    #[cfg(not(all(windows, feature = "habillage")))]
    {
        false
    }
}

/// Active ou coupe les animations (durée d'egui comprise : menus, défilement, repli).
pub fn regler(ctx: &Context, actives: bool) {
    ctx.data_mut(|d| d.insert_temp(cle(), actives));
    ctx.all_styles_mut(|s| s.animation_time = if actives { DUREE } else { 0.0 });
}

/// Animations actives ? (vrai par défaut)
pub fn actives(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp(cle())).unwrap_or(true)
}

/// Valeur 0 → 1 qui suit `on` en [`DUREE`] (instantanée si les animations sont coupées).
pub fn t(ctx: &Context, id: Id, on: bool) -> f32 {
    let d = if actives(ctx) { DUREE } else { 0.0 };
    ctx.animate_bool_with_time(id, on, d)
}

/// Lissage d'une transition (début et fin doux).
pub fn doux(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Fond d'un élément interactif (ligne, tuile, bouton) : le survol arrive en fondu, le clic
/// est **immédiat** (aucun délai entre l'appui et le retour visuel), la sélection est nette.
/// À peindre avant le contenu de l'élément.
pub fn fond(ui: &Ui, rect: Rect, r: &Response, selection: bool, survol: Color32, choisi: Color32, arrondi: CornerRadius) {
    let h = t(ui.ctx(), r.id.with("survol"), r.hovered() || r.has_focus());
    let c = if r.is_pointer_button_down_on() {
        // retour immédiat au clic : plus marqué que le survol, sans transition
        super::blend(survol, choisi, 0.6)
    } else if selection {
        choisi
    } else {
        survol.gamma_multiply(h)
    };
    if c.a() > 0 {
        ui.painter().rect_filled(rect, arrondi, c);
    }
}

/// Décalage vertical d'une carte qui « se soulève » au survol (en points, 0 à `max`).
pub fn soulever(ui: &Ui, r: &Response, max: f32) -> f32 {
    -doux(t(ui.ctx(), r.id.with("lever"), r.hovered())) * max
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coupees_veut_dire_instantane() {
        let ctx = Context::default();
        regler(&ctx, false);
        let mut v = 0.0;
        let _ = crate::image_d_essai(&ctx, Default::default(), |ui| v = t(ui.ctx(), Id::unique("x"), true));
        assert_eq!(v, 1.0, "sans animation, la valeur saute à 1");
        assert!(!actives(&ctx));
        regler(&ctx, true);
        let _ = crate::image_d_essai(&ctx, Default::default(), |ui| v = t(ui.ctx(), Id::unique("y"), false));
        let _ = crate::image_d_essai(&ctx, Default::default(), |ui| v = t(ui.ctx(), Id::unique("y"), true));
        assert!(v < 1.0, "avec animation, la valeur part de 0");
    }
}
