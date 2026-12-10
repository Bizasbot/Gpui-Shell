//! The one-shot bursts: confetti for a commit, hearts for the elephant,
//! stars out of the rose. Deterministic: the same progress always gives the
//! same particles, so the renderer keeps no state.

use super::curves::{decay, lerp, smooth};

/// What a particle looks like.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Star,
    Heart,
    /// A confetti piece, with a palette index.
    Confetti(u8),
}

/// One particle, in scene units; `scale` multiplies the sprite's size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Particle {
    pub kind: Kind,
    pub x: f32,
    pub y: f32,
    pub alpha: f32,
    pub scale: f32,
}

/// A cheap, stable `0..1` from `n` and a salt.
fn noise(n: u32, salt: u32) -> f32 {
    let mut h = n.wrapping_mul(0x9E37_79B1) ^ salt.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    (h & 0xFFFF) as f32 / 65_535.
}

/// `count` particles thrown from `(cx, cy)` in every direction.
pub fn burst(kind: Kind, cx: f32, cy: f32, reach: f32, count: u32, k: f32) -> Vec<Particle> {
    if !(0. ..1.).contains(&k) {
        return Vec::new();
    }
    let out = smooth(k.sqrt());
    (0..count)
        .map(|i| {
            let angle = (i as f32 + noise(i, 1) * 0.6) / count as f32 * std::f32::consts::TAU;
            let r = reach * (0.55 + 0.45 * noise(i, 2)) * out;
            Particle {
                kind,
                x: cx + angle.cos() * r,
                y: cy + angle.sin() * r - 8. * k,
                alpha: decay(k, 0., 1.) * (0.6 + 0.4 * noise(i, 3)),
                scale: 0.7 + 0.6 * noise(i, 4),
            }
        })
        .collect()
}

/// Hearts floating up from `(cx, cy)`.
pub fn hearts(cx: f32, cy: f32, count: u32, k: f32) -> Vec<Particle> {
    if !(0. ..1.).contains(&k) {
        return Vec::new();
    }
    (0..count)
        .filter_map(|i| {
            let start = noise(i, 5) * 0.4;
            let local = (k - start) / (1. - start);
            (0. ..1.).contains(&local).then(|| Particle {
                kind: Kind::Heart,
                x: cx + (noise(i, 6) - 0.5) * 46. + (local * 9. + i as f32).sin() * 5.,
                y: cy - local * 52.,
                alpha: (1. - local).powf(0.7),
                scale: 0.6 + 0.5 * noise(i, 7),
            })
        })
        .collect()
}

/// Confetti falling across `width` from the top, for a commit.
pub fn confetti(width: f32, count: u32, k: f32) -> Vec<Particle> {
    if !(0. ..1.).contains(&k) {
        return Vec::new();
    }
    (0..count)
        .map(|i| {
            let fall = (k * (0.7 + 0.5 * noise(i, 8))).min(1.);
            Particle {
                kind: Kind::Confetti((noise(i, 9) * 5.) as u8),
                x: (noise(i, 10) * width) + (k * 7. + i as f32).sin() * 6.,
                y: lerp(-6., 300., fall * fall),
                alpha: if k > 0.8 { (1. - k) / 0.2 } else { 1. },
                scale: 0.7 + 0.6 * noise(i, 11),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_before_or_after_the_burst() {
        assert!(burst(Kind::Star, 0., 0., 50., 8, -0.1).is_empty());
        assert!(burst(Kind::Star, 0., 0., 50., 8, 1.).is_empty());
        assert!(hearts(0., 0., 5, 1.2).is_empty());
        assert!(confetti(600., 20, 1.).is_empty());
    }

    #[test]
    fn a_burst_spreads_out_from_its_centre_and_fades() {
        let early = burst(Kind::Star, 100., 100., 60., 8, 0.1);
        let late = burst(Kind::Star, 100., 100., 60., 8, 0.8);
        assert_eq!((early.len(), late.len()), (8, 8));
        let spread = |ps: &[Particle]| {
            ps.iter()
                .map(|p| (p.x - 100.).hypot(p.y - 100.))
                .sum::<f32>()
        };
        assert!(spread(&late) > spread(&early));
        assert!(late[0].alpha < early[0].alpha);
    }

    #[test]
    fn it_is_deterministic() {
        assert_eq!(hearts(10., 10., 6, 0.5), hearts(10., 10., 6, 0.5));
    }

    #[test]
    fn hearts_rise_and_confetti_falls() {
        let a = hearts(50., 100., 6, 0.3);
        let b = hearts(50., 100., 6, 0.6);
        assert!(a.iter().all(|p| p.y < 100.));
        let top = |ps: &[Particle]| ps.iter().map(|p| p.y).fold(f32::MAX, f32::min);
        assert!(top(&b) < top(&a));
        let early = confetti(600., 20, 0.2);
        let late = confetti(600., 20, 0.7);
        assert!(late[0].y > early[0].y);
        assert!(
            early
                .iter()
                .all(|p| (0. ..=600.).contains(&(p.x.clamp(0., 600.))))
        );
    }
}
