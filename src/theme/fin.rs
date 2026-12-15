//! Pixels en 16 bits par canal (8 bits de fraction) pour le verre : flou, voile et teinte
//! s'enchaînent sans arrondir à chaque étape, ce qui faisait des bandes et des blocs sur les
//! dégradés sombres. Le flou prend une **variance** (px²) et non un rayon entier : il est continu
//! depuis 0, et deux flous à la suite s'additionnent.

use egui::Color32;

/// Image en cours de traitement.
#[derive(Clone)]
pub struct Fin {
    px: Vec<[u16; 3]>,
    pub w: usize,
    pub h: usize,
}

/// Variance d'un flou de rayon `r` px (trois boîtes de demi-largeur r / 1,7, comme
/// [`super::fond::flouter`]).
pub fn variance(r: f32) -> f32 {
    let b = r.max(0.0) / 1.7;
    b * b + b
}

/// Ce qu'une réduction par quatre puis un agrandissement bilinéaire floutent déjà.
const VARIANCE_QUART: f32 = 4.0;

impl Fin {
    pub fn depuis(px: &[u32], w: usize, h: usize) -> Fin {
        Fin { px: px.iter().map(|&p| [(p >> 8 & 0xFF00) as u16, (p & 0xFF00) as u16, (p << 8 & 0xFF00) as u16]).collect(), w, h }
    }

    /// Trois boîtes de demi-largeur fractionnaire : bords répétés.
    pub fn flouter(&mut self, variance: f32) {
        if self.w == 0 || self.h == 0 || variance < 0.01 {
            return;
        }
        // chaque boîte : 2n + 1 pixels entiers et une part `f` des deux suivants, choisies pour
        // tomber juste sur le tiers de la variance (n pixels de chaque côté : n (n + 1) / 3)
        let v = variance / 3.0;
        let n = (((12.0 * v + 1.0).sqrt() - 1.0) / 2.0) as usize;
        let (k, taille) = (n as f32, 2.0 * n as f32 + 1.0);
        let f = (v - k * (k + 1.0) / 3.0) * taille / (2.0 * ((k + 1.0).powi(2) - v));
        let frac = (f * 256.0).round().clamp(0.0, 256.0) as u64;
        // somme = 256 × (pixels entiers) + frac × (les deux du bord)
        let total = (2 * n as u64 + 1) * 256 + 2 * frac;
        let inverse = (1u64 << 40) / total;
        let moyenne = |s: u64, bords: u64| ((((s * 256 + bords * frac) * inverse) + (1 << 39)) >> 40).min(65535) as u16;
        let (w, h) = (self.w, self.h);
        let mut tmp = vec![[0u16; 3]; w];
        for _ in 0..3 {
            // lignes
            for ligne in self.px.chunks_exact_mut(w) {
                let at = |i: isize| ligne[i.clamp(0, w as isize - 1) as usize];
                let mut s = [0u64; 3];
                for i in -(n as isize)..=n as isize {
                    let p = at(i);
                    for k in 0..3 {
                        s[k] += p[k] as u64;
                    }
                }
                for (x, t) in tmp.iter_mut().enumerate() {
                    let (x, n) = (x as isize, n as isize);
                    let (gauche, droite, sort) = (at(x - n - 1), at(x + n + 1), at(x - n));
                    for k in 0..3 {
                        t[k] = moyenne(s[k], gauche[k] as u64 + droite[k] as u64);
                        s[k] = s[k] + droite[k] as u64 - sort[k] as u64;
                    }
                }
                ligne.copy_from_slice(&tmp);
            }
            // colonnes, toutes de front (une ligne de sommes) : pas de saut en mémoire
            let source = self.px.clone();
            let rang = |y: isize| {
                let y = y.clamp(0, h as isize - 1) as usize;
                &source[y * w..(y + 1) * w]
            };
            let mut s = vec![[0u64; 3]; w];
            for y in -(n as isize)..=n as isize {
                for (s, p) in s.iter_mut().zip(rang(y)) {
                    for k in 0..3 {
                        s[k] += p[k] as u64;
                    }
                }
            }
            for (y, ligne) in self.px.chunks_exact_mut(w).enumerate() {
                let (y, n) = (y as isize, n as isize);
                let (haut, bas, sort) = (rang(y - n - 1), rang(y + n + 1), rang(y - n));
                for x in 0..w {
                    for k in 0..3 {
                        ligne[x][k] = moyenne(s[x][k], haut[x][k] as u64 + bas[x][k] as u64);
                        s[x][k] = s[x][k] + bas[x][k] as u64 - sort[x][k] as u64;
                    }
                }
            }
        }
    }

    /// Mélange vers `c` (proportion `a`) : à 0 rien ne change, à 1 c'est la couleur exacte.
    pub fn teinter(&mut self, c: Color32, a: f32) {
        let t = (a.clamp(0.0, 1.0) * 65536.0) as u64;
        if t == 0 {
            return;
        }
        let c = [c.r(), c.g(), c.b()].map(|v| (v as u64) << 8);
        for p in &mut self.px {
            for k in 0..3 {
                p[k] = ((p[k] as u64 * (65536 - t) + c[k] * t + 32768) >> 16) as u16;
            }
        }
    }

    /// Agrandissement bilinéaire.
    pub fn agrandir(&self, w: usize, h: usize) -> Fin {
        let (sw, sh) = (self.w, self.h);
        let place = |i: usize, n: usize, sn: usize| {
            let s = ((i as f32 + 0.5) * sn as f32 / n as f32 - 0.5).clamp(0.0, (sn - 1) as f32);
            let a = s as usize;
            (a, (a + 1).min(sn - 1), ((s - a as f32) * 256.0) as u32)
        };
        let xs: Vec<_> = (0..w).map(|x| place(x, w, sw)).collect();
        let mut px = Vec::with_capacity(w * h);
        let mel = |a: u16, b: u16, t: u32| (a as u32 * (256 - t) + b as u32 * t) >> 8;
        for y in 0..h {
            let (y0, y1, ty) = place(y, h, sh);
            let (r0, r1) = (&self.px[y0 * sw..(y0 + 1) * sw], &self.px[y1 * sw..(y1 + 1) * sw]);
            px.extend(xs.iter().map(|&(x0, x1, tx)| std::array::from_fn(|k| mel(mel(r0[x0][k], r0[x1][k], tx) as u16, mel(r1[x0][k], r1[x1][k], tx) as u16, ty) as u16)));
        }
        Fin { px, w, h }
    }

    /// Retour à `0x00RRGGBB`. Une trame 4 × 4 d'un demi-niveau remplace l'arrondi : un dégradé
    /// très doux ne montre pas de marches. Une couleur déjà entière reste exacte.
    pub fn vers_u32(&self) -> Vec<u32> {
        const TRAME: [[u32; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
        let mut out = Vec::with_capacity(self.px.len());
        for (y, ligne) in self.px.chunks_exact(self.w.max(1)).enumerate() {
            let t = TRAME[y % 4];
            out.extend(ligne.iter().enumerate().map(|(x, p)| {
                let d = t[x % 4] * 15 + 8; // 8 à 233 sur 256
                let c = |v: u16| ((v as u32 + d) >> 8).min(255);
                c(p[0]) << 16 | c(p[1]) << 8 | c(p[2])
            }));
        }
        out
    }
}

/// Flou d'une image dont on a aussi la réduction au quart : en pleine résolution quand il est
/// léger, sinon au quart puis agrandi à la moitié (16 fois moins de travail, et l'œil ne voit pas
/// la différence). Les deux chemins donnent la même variance : pas de saut entre les deux.
/// Rend l'image et vrai si elle est à demi-résolution. `apres` voile et teinte avant
/// l'agrandissement.
pub fn flou_continu(net: &[u32], quart: &[u32], w: usize, h: usize, variance_: f32, apres: impl Fn(&mut Fin)) -> (Vec<u32>, bool) {
    if variance_ < variance(6.0) {
        let mut f = Fin::depuis(net, w, h);
        f.flouter(variance_);
        apres(&mut f);
        return (f.vers_u32(), false);
    }
    let mut f = Fin::depuis(quart, w.div_ceil(4), h.div_ceil(4));
    f.flouter((variance_ - VARIANCE_QUART) / 16.0);
    apres(&mut f);
    (f.agrandir(w.div_ceil(2), h.div_ceil(2)).vers_u32(), true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ecart_type(px: &[u32]) -> f32 {
        let v: Vec<f32> = px.iter().map(|p| (p >> 8 & 255) as f32).collect();
        let m = v.iter().sum::<f32>() / v.len() as f32;
        (v.iter().map(|x| (x - m).powi(2)).sum::<f32>() / v.len() as f32).sqrt()
    }

    #[test]
    fn zero_ne_change_rien_et_uni_reste_uni() {
        let px: Vec<u32> = (0..64 * 48u32).map(|i| i.wrapping_mul(2654435761) & 0xFFFFFF).collect();
        let mut f = Fin::depuis(&px, 64, 48);
        f.flouter(0.0);
        f.teinter(Color32::RED, 0.0);
        assert!(f.vers_u32() == px, "flou 0, teinte 0 : l'image elle-même");
        let mut u = Fin::depuis(&[0x336699; 40 * 30], 40, 30);
        u.flouter(variance(9.0));
        assert!(u.agrandir(80, 60).vers_u32().iter().all(|&p| p == 0x336699));
        u.teinter(Color32::from_rgb(1, 2, 3), 1.0);
        assert!(u.vers_u32().iter().all(|&p| p == 0x010203), "teinte 1 : couleur exacte");
    }

    #[test]
    fn le_flou_progresse_sans_palier() {
        // rayures de 13 px : leur contraste doit baisser peu à peu quand le flou monte
        let (w, h) = (320usize, 160usize);
        let px: Vec<u32> = (0..w * h).map(|i| if i % w / 13 % 2 == 0 { 0xE0E0E0 } else { 0x202020 }).collect();
        let quart = super::super::bureau::reduire(&px, w, h);
        let pas: Vec<f32> = (0..=100).map(|i| ecart_type(&flou_continu(&px, &quart, w, h, variance(i as f32 * 0.16), |_| {}).0)).collect();
        assert!(pas[0] > 90.0 && *pas.last().unwrap() < 35.0, "{} → {}", pas[0], pas.last().unwrap());
        for (i, p) in pas.windows(2).enumerate() {
            assert!(p[1] <= p[0] + 0.6 && p[0] - p[1] < 5.0, "saut au pas {i} : {} → {}", p[0], p[1]);
        }
    }

    #[test]
    fn degrade_sombre_sans_bandes() {
        // dégradé de 4 niveaux sur 400 px : sans trame, des bandes de 100 px
        let (w, h) = (400usize, 16usize);
        let mut f = Fin::depuis(&vec![0; w * h], w, h);
        for (i, p) in f.px.iter_mut().enumerate() {
            *p = [((i % w) as f32 * 4.0 * 256.0 / w as f32) as u16 + 0x1400; 3];
        }
        let out = f.vers_u32();
        let moyenne = |x0: usize| (0..h).flat_map(|y| (x0..x0 + 16).map(move |x| y * w + x)).map(|i| (out[i] & 255) as f32).sum::<f32>() / (16 * h) as f32;
        for x in (0..w - 32).step_by(16) {
            let d = moyenne(x + 16) - moyenne(x);
            assert!((0.05..0.3).contains(&d), "pente régulière en {x} : {d}");
        }
    }
}
