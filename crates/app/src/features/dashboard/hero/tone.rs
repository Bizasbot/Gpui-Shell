//! How the banner sits in the panel.
//!
//! The scene paints its own dark studio (the reference's room and three
//! backgrounds), so it reads the same on any terminal theme. What the banner
//! still takes from the active theme is its accent, for the edge under the
//! banner and the hearts, and loose sparkles kept off the studio's lightness.
//! Pure functions of the lightness and accent, so they are tested without a
//! window.

use gpui_kit::Hsla;

use super::layer::hex;

/// What the banner takes from the theme.
#[derive(Clone, Copy, Debug)]
pub struct Tone {
    /// Lightness (0..1) of what the props sit on.
    pub back: f32,
    /// The theme's accent, for the edge and the hearts.
    pub accent: Hsla,
}

/// Lightness of the studio's room, which the props always sit on.
const STUDIO: f32 = 0.08;

/// The minimum lightness gap a loose sparkle keeps from the background.
const GAP: f32 = 0.38;

impl Tone {
    /// The tone for props on a background of lightness `back`, with a theme
    /// `accent`.
    pub fn derive(back: f32, accent: Hsla) -> Self {
        Self {
            back: back.clamp(0., 1.),
            accent,
        }
    }

    /// The studio's tone, with the active theme's accent.
    pub fn of_theme() -> Self {
        Self::derive(STUDIO, crate::shared::ui::accent())
    }

    /// The accent as the edge under the banner.
    pub fn edge(&self, busy: bool) -> Hsla {
        self.accent.opacity(if busy { 0.34 } else { 0.18 })
    }

    /// `rgb`, one of the scene's pastel inks, moved off the background's
    /// lightness so it stays visible on any terminal background.
    pub fn ink(&self, rgb: u32) -> Hsla {
        let mut c = hex(rgb);
        c.l = if self.back >= 0.5 {
            c.l.min(self.back - GAP).max(0.18)
        } else {
            c.l.max(self.back + GAP).min(0.92)
        };
        c
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Hsla, hsla};

    use super::{Tone, hex};

    fn pink() -> Hsla {
        hsla(0.9, 0.8, 0.6, 1.)
    }

    #[test]
    fn the_edge_stays_faint_and_follows_the_accent() {
        let t = Tone::derive(0.1, pink());
        assert!(t.edge(true).a > t.edge(false).a && t.edge(true).a < 0.4);
        assert_eq!(t.edge(false).h, pink().h);
    }

    #[test]
    fn pastel_inks_keep_their_distance_from_any_background() {
        for back in [0., 0.1, 0.3, 0.5, 0.7, 0.9, 1.] {
            let t = Tone::derive(back, pink());
            for rgb in [0xffb3d2, 0xc49bff, 0x8bf6e2, 0xf1e4b9, 0x6ee7a0] {
                let gap = (t.ink(rgb).l - back).abs();
                // Pastels on a light panel can't go below the readable floor.
                assert!(gap >= 0.3, "{rgb:06x} on {back}: gap {gap}");
            }
        }
    }

    #[test]
    fn inks_keep_their_hue() {
        let t = Tone::derive(0.95, pink());
        assert_eq!(t.ink(0x8bf6e2).h, hex(0x8bf6e2).h);
    }
}
