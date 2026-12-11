//! Identité de chaque appli : nom, icône, accent et personnalité par défaut. Les applis
//! partagent les mêmes briques mais ne se ressemblent plus : chacune a sa couleur, sa densité,
//! sa forme de carte et son fond de départ. L'utilisateur peut tout changer dans « Apparence ».

use super::fond::{Cadrage, Fond, Source};
use super::habillage::ModeTheme;
use super::hex;
use crate::icons::Icon;
use egui::Color32;

/// Caractère visuel d'une appli.
#[derive(Clone, Copy, Debug)]
pub struct Personnalite {
    /// Fond de départ (avant tout réglage de l'utilisateur).
    pub fond: fn() -> Fond,
    /// Arrondi des cartes et panneaux de verre.
    pub arrondi: u8,
    /// Hauteur d'une ligne de liste.
    pub ligne: f32,
    /// Titres en Segoe UI Black (affiche), sinon Segoe UI.
    pub titre_affiche: bool,
    /// Taille des grands titres.
    pub titre: f32,
    /// Thème de départ (avant tout choix de l'utilisateur).
    pub theme: ModeTheme,
    /// Surfaces en gris neutres (verre d'outil, façon acrylique) au lieu du crème / bleu nuit.
    pub neutre: bool,
    /// Teinte du verre (sombre, clair) ; `None` = surface du thème.
    pub verre: Option<(Color32, Color32)>,
}

/// Identité d'une appli (deux identités sont égales si elles ont le même `id`).
#[derive(Clone, Copy, Debug)]
pub struct Identite {
    /// Nom de dossier (`%APPDATA%\<id>`), aussi utilisé par le cache des fonds.
    pub id: &'static str,
    pub nom: &'static str,
    pub icone: Icon,
    /// Accent en thème sombre.
    pub accent_sombre: Color32,
    /// Accent en thème clair.
    pub accent_clair: Color32,
    pub perso: Personnalite,
}

impl PartialEq for Identite {
    fn eq(&self, o: &Self) -> bool {
        self.id == o.id
    }
}

impl Identite {
    pub fn accent(&self, sombre: bool) -> Color32 {
        if sombre { self.accent_sombre } else { self.accent_clair }
    }
}

fn uni() -> Fond {
    Fond::default()
}
fn windows_flou() -> Fond {
    Fond { source: Source::FondWindows, flou: 0.55, voile: 0.3, verre: 0.5, exact: false, flou_verre: 1.0, cadrage: Cadrage::Remplir, ancre: [0.5, 0.5] }
}
fn windows_acrylique() -> Fond {
    Fond { source: Source::FondWindows, flou: 0.85, voile: 0.35, verre: 0.55, exact: false, flou_verre: 1.0, cadrage: Cadrage::Remplir, ancre: [0.5, 0.5] }
}
fn spotlight() -> Fond {
    Fond { source: Source::Spotlight, flou: 0.25, voile: 0.3, verre: 0.5, exact: false, flou_verre: 1.0, cadrage: Cadrage::Remplir, ancre: [0.5, 0.35] }
}

/// Explorateur : sarcelle, fond d'écran Windows flouté (il prolonge le bureau), lignes serrées.
pub const EXPLORATEUR: Identite = Identite {
    id: "Explorateur",
    nom: "Explorateur",
    icone: Icon::Folder,
    accent_sombre: hex(0x3EC6B5),
    accent_clair: hex(0x0F7366),
    perso: Personnalite { fond: windows_flou, arrondi: 12, ligne: 30.0, titre_affiche: false, titre: 18.0, theme: ModeTheme::Auto, neutre: false, verre: None },
};

/// Lanceur : rose vif façon Ultimate, acrylique très flou (on voit le bureau derrière).
pub const LANCEUR: Identite = Identite {
    id: "Lanceur",
    nom: "Lanceur",
    icone: Icon::Search,
    accent_sombre: hex(0xFF6B9A),
    accent_clair: hex(0xB0285A),
    perso: Personnalite { fond: windows_acrylique, arrondi: 18, ligne: 48.0, titre_affiche: false, titre: 20.0, theme: ModeTheme::Sombre, neutre: true, verre: None },
};

/// Mémoire : ambre, fond uni par défaut (on y voit passer des données privées), aperçu large,
/// verre brun chaud sous ses cartes brunes.
pub const MEMOIRE: Identite = Identite {
    id: "Memoire",
    nom: "Mémoire",
    icone: Icon::History,
    accent_sombre: hex(0xF5B83D),
    accent_clair: hex(0x8A5A00),
    perso: Personnalite { fond: uni, arrondi: 14, ligne: 44.0, titre_affiche: true, titre: 26.0, theme: ModeTheme::Auto, neutre: false, verre: Some((hex(0x1E1914), hex(0xF5EDDC))) },
};

/// Bilan : vert menthe, chiffres en grand.
pub const BILAN: Identite = Identite {
    id: "Bilan",
    nom: "Bilan",
    icone: Icon::Chart,
    accent_sombre: hex(0x3EE6A8),
    accent_clair: hex(0x1E7A55),
    perso: Personnalite { fond: spotlight, arrondi: 18, ligne: 36.0, titre_affiche: true, titre: 34.0, theme: ModeTheme::Auto, neutre: false, verre: None },
};

/// Tâches : corail.
pub const TACHES: Identite = Identite {
    id: "Taches",
    nom: "Tâches",
    icone: Icon::Check,
    accent_sombre: hex(0xFF8A65),
    accent_clair: hex(0xB4471F),
    perso: Personnalite { fond: spotlight, arrondi: 14, ligne: 38.0, titre_affiche: true, titre: 28.0, theme: ModeTheme::Auto, neutre: false, verre: None },
};

/// Lecteur universel : violet, fond noir (l'image ou la vidéo est le fond).
pub const LECTEUR: Identite = Identite {
    id: "LecteurUniversel",
    nom: "Lecteur",
    icone: Icon::Play,
    accent_sombre: hex(0xC97CF0),
    accent_clair: hex(0x7A3DA8),
    perso: Personnalite { fond: uni, arrondi: 12, ligne: 32.0, titre_affiche: false, titre: 18.0, theme: ModeTheme::Auto, neutre: false, verre: None },
};

/// Tube : rouge.
pub const TUBE: Identite = Identite {
    id: "Tube",
    nom: "Tube",
    icone: Icon::Video,
    accent_sombre: hex(0xFF5A5A),
    accent_clair: hex(0xB3261E),
    perso: Personnalite { fond: uni, arrondi: 16, ligne: 36.0, titre_affiche: true, titre: 28.0, theme: ModeTheme::Auto, neutre: false, verre: None },
};

/// Vigie : cyan.
pub const VIGIE: Identite = Identite {
    id: "Vigie",
    nom: "Vigie",
    icone: Icon::Shield,
    accent_sombre: hex(0x4FD1E8),
    accent_clair: hex(0x13738A),
    perso: Personnalite { fond: uni, arrondi: 10, ligne: 28.0, titre_affiche: false, titre: 18.0, theme: ModeTheme::Auto, neutre: false, verre: None },
};

/// Centre : indigo, grandes cartes (c'est un panneau de réglages qu'on survole).
pub const CENTRE: Identite = Identite {
    id: "Centre",
    nom: "Centre",
    icone: Icon::Settings,
    accent_sombre: hex(0x8C9BFF),
    accent_clair: hex(0x3F4FC4),
    perso: Personnalite { fond: spotlight, arrondi: 20, ligne: 40.0, titre_affiche: true, titre: 30.0, theme: ModeTheme::Auto, neutre: false, verre: None },
};

/// Toutes les identités (démo, tests).
pub const TOUTES: &[Identite] = &[EXPLORATEUR, LANCEUR, MEMOIRE, BILAN, TACHES, LECTEUR, TUBE, VIGIE, CENTRE];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accents_distincts_et_lisibles() {
        let nuit = hex(0x13223A);
        let creme = hex(0xF5EDDC);
        for (i, a) in TOUTES.iter().enumerate() {
            assert!(super::super::couleur::contraste(a.accent_sombre, nuit) >= 3.0, "{} sombre", a.nom);
            assert!(super::super::couleur::contraste(a.accent_clair, creme) >= 3.0, "{} clair", a.nom);
            for b in &TOUTES[i + 1..] {
                let (ha, _, _) = super::super::couleur::vers_tsl(a.accent_sombre);
                let (hb, _, _) = super::super::couleur::vers_tsl(b.accent_sombre);
                let d = (ha - hb).abs().min(360.0 - (ha - hb).abs());
                assert!(d >= 12.0, "{} et {} trop proches ({d:.0}°)", a.nom, b.nom);
            }
        }
    }
}
