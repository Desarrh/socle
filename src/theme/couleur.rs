//! Calculs de couleur sans egui ni image : luminance et contraste (WCAG 2), TSL, accent tiré
//! d'une image. Purs et testés : l'habillage s'en sert pour garantir la lisibilité.

use egui::Color32;

/// Canal sRGB (0-255) → linéaire (0-1).
fn lin(c: u8) -> f32 {
    let c = c as f32 / 255.0;
    if c <= 0.040_45 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

/// Luminance relative WCAG (0 = noir, 1 = blanc).
pub fn luminance(c: Color32) -> f32 {
    0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
}

/// Luminance rapide d'un pixel `0x00RRGGBB` (table, pour parcourir une image entière).
#[cfg_attr(not(feature = "habillage"), allow(dead_code))]
pub(crate) fn luminance_u32(p: u32) -> f32 {
    static TABLE: std::sync::OnceLock<[f32; 256]> = std::sync::OnceLock::new();
    let t = TABLE.get_or_init(|| std::array::from_fn(|i| lin(i as u8)));
    0.2126 * t[(p >> 16 & 255) as usize] + 0.7152 * t[(p >> 8 & 255) as usize] + 0.0722 * t[(p & 255) as usize]
}

/// Rapport de contraste WCAG entre deux luminances (1 à 21). 4,5 = texte courant lisible (AA).
pub fn contraste_lum(a: f32, b: f32) -> f32 {
    let (h, l) = if a > b { (a, b) } else { (b, a) };
    (h + 0.05) / (l + 0.05)
}

/// Rapport de contraste WCAG entre deux couleurs opaques.
pub fn contraste(a: Color32, b: Color32) -> f32 {
    contraste_lum(luminance(a), luminance(b))
}

/// Contraste minimal visé pour le texte courant sur le verre (WCAG AA).
pub const CONTRASTE_TEXTE: f32 = 4.5;

/// Opacité minimale d'une teinte `teinte` posée sur un fond de luminance `fond` (le pire cas)
/// pour que `texte` y garde un contraste d'au moins `cible`. Le mélange est fait comme à
/// l'écran, en sRVB, sur un gris de même luminance que le fond ; dichotomie (la luminance du
/// mélange est monotone en l'opacité). 1,0 si même la teinte pure ne suffit pas.
pub fn opacite_min(fond: f32, teinte: Color32, texte: Color32, cible: f32) -> f32 {
    let lx = luminance(texte);
    let g = delin(fond.clamp(0.0, 1.0));
    let mix = |a: f32| {
        let m = |t: u8| (g * (1.0 - a) + t as f32 * a).round().clamp(0.0, 255.0) as u8;
        luminance(Color32::from_rgb(m(teinte.r()), m(teinte.g()), m(teinte.b())))
    };
    // le fond doit rester du côté de la teinte (un texte sombre n'est pas « lisible » sur du noir)
    let clair = luminance(teinte) > lx;
    let ok = |a: f32| {
        let l = mix(a);
        (if clair { l > lx } else { l < lx }) && contraste_lum(l, lx) >= cible
    };
    if ok(0.0) {
        return 0.0;
    }
    if !ok(1.0) {
        return 1.0;
    }
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..20 {
        let m = (lo + hi) / 2.0;
        if ok(m) { hi = m } else { lo = m }
    }
    hi
}

/// Luminance (0-1) → valeur sRVB d'un gris (0-255).
fn delin(l: f32) -> f32 {
    let c = if l <= 0.003_130_8 { l * 12.92 } else { 1.055 * l.powf(1.0 / 2.4) - 0.055 };
    c * 255.0
}

/// RVB → teinte (0-360), saturation et luminosité TSL (0-1).
pub fn vers_tsl(c: Color32) -> (f32, f32, f32) {
    let (r, g, b) = (c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0);
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let l = (mx + mn) / 2.0;
    if mx == mn {
        return (0.0, 0.0, l);
    }
    let d = mx - mn;
    let s = if l > 0.5 { d / (2.0 - mx - mn) } else { d / (mx + mn) };
    let h = if mx == r {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if mx == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h * 60.0, s, l)
}

/// TSL → RVB opaque.
pub fn depuis_tsl(h: f32, s: f32, l: f32) -> Color32 {
    let (s, l) = (s.clamp(0.0, 1.0), l.clamp(0.0, 1.0));
    let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let p = 2.0 * l - q;
    let f = |t: f32| {
        let t = t.rem_euclid(1.0);
        let v = if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        };
        (v * 255.0).round() as u8
    };
    let h = h / 360.0;
    Color32::from_rgb(f(h + 1.0 / 3.0), f(h), f(h - 1.0 / 3.0))
}

/// Rend une couleur utilisable comme accent : saturation ≥ 0,45, puis luminosité ajustée
/// jusqu'à un contraste ≥ 3 (éléments d'interface, WCAG) contre le fond `sur`.
pub fn accent_lisible(c: Color32, sur: Color32) -> Color32 {
    let (h, s, l) = vers_tsl(c);
    let s = s.max(0.45).min(0.9);
    let sombre = luminance(sur) < 0.2;
    // point de départ : clair sur fond sombre, profond sur fond clair
    let mut l = if sombre { l.clamp(0.62, 0.78) } else { l.clamp(0.30, 0.45) };
    for _ in 0..40 {
        let c = depuis_tsl(h, s, l);
        if contraste(c, sur) >= 3.0 {
            return c;
        }
        l += if sombre { 0.01 } else { -0.01 };
    }
    depuis_tsl(h, s, l)
}

/// Couleur dominante **vive** d'une image (pixels `0x00RRGGBB`, on en lit un sur `pas`) :
/// histogramme de 24 teintes pondéré par saturation × luminosité ; les gris et les noirs ne
/// votent pas. `None` si l'image est presque grise (l'app garde alors son accent).
pub fn dominante(px: &[u32], pas: usize) -> Option<Color32> {
    const N: usize = 24;
    let mut poids = [0f32; N];
    let mut somme = [[0f32; 3]; N];
    let mut total = 0f32;
    for &p in px.iter().step_by(pas.max(1)) {
        let c = Color32::from_rgb((p >> 16) as u8, (p >> 8) as u8, p as u8);
        let (h, s, l) = vers_tsl(c);
        // vivacité : saturé et ni trop sombre ni trop clair
        let v = s * (1.0 - (2.0 * l - 1.0).abs());
        total += 1.0;
        if v < 0.12 {
            continue;
        }
        let w = v * v;
        let i = ((h / 360.0 * N as f32) as usize).min(N - 1);
        poids[i] += w;
        somme[i][0] += c.r() as f32 * w;
        somme[i][1] += c.g() as f32 * w;
        somme[i][2] += c.b() as f32 * w;
    }
    // une teinte et ses deux voisines (une couleur à cheval sur deux cases reste entière)
    let score = |i: usize| poids[(i + N - 1) % N] * 0.5 + poids[i] + poids[(i + 1) % N] * 0.5;
    let best = (0..N).max_by(|&a, &b| score(a).total_cmp(&score(b)))?;
    // au moins ~2 % de l'image franchement colorée
    if total == 0.0 || score(best) < total * 0.02 * 0.15 {
        return None;
    }
    let w = poids[best];
    if w <= 0.0 {
        return None;
    }
    let s = somme[best];
    Some(Color32::from_rgb((s[0] / w) as u8, (s[1] / w) as u8, (s[2] / w) as u8))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contraste_wcag() {
        assert!((contraste(Color32::WHITE, Color32::BLACK) - 21.0).abs() < 0.01);
        assert!((contraste(Color32::WHITE, Color32::WHITE) - 1.0).abs() < 0.001);
        // #767676 sur blanc : 4,54 (valeur de référence WCAG)
        assert!((contraste(Color32::from_rgb(0x76, 0x76, 0x76), Color32::WHITE) - 4.54).abs() < 0.02);
    }

    #[test]
    fn opacite_garantit_le_contraste() {
        let texte = Color32::from_rgb(0xE7, 0xEC, 0xF4);
        let teinte = Color32::from_rgb(0x0F, 0x1B, 0x2D);
        for fond in [0.0, 0.2, 0.5, 0.8, 1.0] {
            let a = opacite_min(fond, teinte, texte, CONTRASTE_TEXTE);
            let g = delin(fond);
            let m = |t: u8| (g * (1.0 - a) + t as f32 * a).round() as u8;
            let mix = luminance(Color32::from_rgb(m(teinte.r()), m(teinte.g()), m(teinte.b())));
            assert!(contraste_lum(mix, luminance(texte)) >= CONTRASTE_TEXTE - 0.02, "fond {fond} : opacité {a}");
        }
        assert_eq!(opacite_min(0.0, teinte, texte, 4.5), 0.0, "fond noir : aucune teinte nécessaire");
    }

    #[test]
    fn tsl_aller_retour() {
        for c in [Color32::from_rgb(255, 107, 154), Color32::from_rgb(46, 94, 158), Color32::from_rgb(10, 200, 30)] {
            let (h, s, l) = vers_tsl(c);
            let d = depuis_tsl(h, s, l);
            assert!((d.r() as i32 - c.r() as i32).abs() <= 1 && (d.g() as i32 - c.g() as i32).abs() <= 1 && (d.b() as i32 - c.b() as i32).abs() <= 1, "{c:?} → {d:?}");
        }
    }

    #[test]
    fn dominante_d_une_image() {
        // 70 % de gris, 30 % d'orange : l'orange gagne
        let mut px = vec![0x808080u32; 700];
        px.extend(std::iter::repeat_n(0xE0_70_20u32, 300));
        let c = dominante(&px, 1).expect("couleur trouvée");
        let (h, _, _) = vers_tsl(c);
        assert!((15.0..35.0).contains(&h), "teinte {h}");
        assert!(dominante(&vec![0x808080u32; 1000], 1).is_none(), "image grise : pas d'accent");
    }

    #[test]
    fn accent_toujours_lisible() {
        let nuit = Color32::from_rgb(0x0F, 0x1B, 0x2D);
        let creme = Color32::from_rgb(0xEF, 0xE6, 0xD3);
        for c in [Color32::from_rgb(20, 20, 120), Color32::from_rgb(250, 240, 100), Color32::from_rgb(200, 30, 30)] {
            assert!(contraste(accent_lisible(c, nuit), nuit) >= 3.0);
            assert!(contraste(accent_lisible(c, creme), creme) >= 3.0);
        }
    }
}
