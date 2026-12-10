//! Things that travel: the code glyphs that fly from the hands to the glass
//! while editing, and the helpers that orbit Alan while sub-agents work.

use super::curves::{keyframes as kf, lerp, phase};
use super::xf::Xf;

/// Glyphs in flight at once.
pub const GLYPHS: usize = 4;
/// Where they leave (Alan's hands) and where they land (the glass).
const FROM: (f32, f32) = (262., 252.);
const TO: (f32, f32) = (184., 132.);
/// The characters of the code they carry.
pub const GLYPH_CHARS: [&str; GLYPHS] = ["{", "</>", ";", "()"];

/// One glyph: its place on the stage and how it looks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glyph {
    pub x: f32,
    pub y: f32,
    pub xf: Xf,
    pub text: &'static str,
}

/// The glyphs at scene time `t`; none unless `active`.
pub fn glyphs(t: f32, active: bool) -> Vec<Glyph> {
    if !active {
        return Vec::new();
    }
    (0..GLYPHS)
        .map(|i| {
            let k = phase(t, 3., i as f32 * 0.75);
            let a = kf(k, &[(0., 0.), (12., 1.), (66., 0.9), (100., 0.)]);
            let s = lerp(0.45, 1.2, k);
            Glyph {
                x: lerp(FROM.0 + i as f32 * 20., TO.0 + i as f32 * 12., k),
                y: lerp(FROM.1, TO.1 + i as f32 * 6., k),
                xf: Xf::grow(s, a),
                text: GLYPH_CHARS[i],
            }
        })
        .collect()
}

/// One helper circling Alan.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Orbiter {
    pub x: f32,
    pub y: f32,
    /// Bigger and brighter on the near side.
    pub xf: Xf,
    /// Passing behind Alan.
    pub behind: bool,
}

/// `count` helpers evenly spread on one turn of the orbit.
pub fn orbiters(count: u8, turns: f32) -> Vec<Orbiter> {
    (0..count)
        .map(|i| {
            let angle = (turns + f32::from(i) / f32::from(count.max(1))) * std::f32::consts::TAU;
            let depth = angle.sin();
            Orbiter {
                x: 300. + 175. * angle.cos(),
                y: 128. + 52. * depth,
                xf: Xf::grow(1.5 + 0.5 * depth, 0.65 + 0.35 * depth),
                behind: depth < 0.,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glyphs_fly_up_and_to_the_glass_only_while_editing() {
        assert!(glyphs(1., false).is_empty());
        let early = glyphs(0.4, true);
        let late = glyphs(2., true);
        assert_eq!(early.len(), GLYPHS);
        assert!(early[0].x > late[0].x - 1. || early[0].y > late[0].y);
        assert!(early.iter().any(|g| g.xf.shown()));
        assert!(late[0].y < early[0].y);
    }

    #[test]
    fn helpers_are_spread_evenly_and_pass_behind() {
        assert!(orbiters(0, 0.3).is_empty());
        let two = orbiters(2, 0.);
        assert!((two[0].x - 475.).abs() < 1e-3 && (two[1].x - 125.).abs() < 1e-3);
        let around: Vec<Orbiter> = (0..8).flat_map(|i| orbiters(1, i as f32 / 8.)).collect();
        assert!(around.iter().any(|o| o.behind) && around.iter().any(|o| !o.behind));
        let near = around
            .iter()
            .filter(|o| !o.behind)
            .map(|o| o.xf.sx)
            .fold(0., f32::max);
        let far = around
            .iter()
            .filter(|o| o.behind)
            .map(|o| o.xf.sx)
            .fold(9., f32::min);
        assert!(near > far);
    }
}
