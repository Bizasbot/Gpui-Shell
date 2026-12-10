//! How the banner sits on whatever the terminal shows behind it.
//!
//! The scene paints no backdrop of its own: the terminal's background (a
//! theme, an image, glass) shows through. What the banner derives from the
//! active theme instead is how to keep Alan and his props readable on it: a
//! soft halo around them (light on dark backgrounds, dark on light ones), a
//! faint wash and edge in the theme's accent, and loose sparkles pushed away
//! from the background's lightness. Pure functions of the theme's panel
//! lightness, so they are tested without a window.

use gpui_kit::Hsla;

use super::layer::hex;

/// Which silhouette halo goes behind the props.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Halo {
    /// White glow, for dark backgrounds.
    Light,
    /// Black shade, for light backgrounds.
    Dark,
}

/// What the theme asks of the banner.
#[derive(Clone, Copy, Debug)]
pub struct Tone {
    /// Lightness (0..1) of the terminal's panel colour.
    pub back: f32,
    pub halo: Halo,
    /// Opacity of the halo, strongest where the background is mid-grey.
    pub halo_alpha: f32,
    /// The theme's accent, for the wash, the edge and the hearts.
    pub accent: Hsla,
}

/// The minimum lightness gap a loose sparkle keeps from the background.
const GAP: f32 = 0.38;

impl Tone {
    /// The tone for a background of lightness `back` and a theme `accent`.
    pub fn derive(back: f32, accent: Hsla) -> Self {
        let back = back.clamp(0., 1.);
        // Mid-greys are where light and dark props both blend in: lift the
        // halo most there and keep it light-handed on clear backgrounds.
        let blend = 1. - (back - 0.5).abs() * 2.;
        Self {
            back,
            halo: if back < 0.5 { Halo::Light } else { Halo::Dark },
            halo_alpha: 0.30 + 0.30 * blend,
            accent,
        }
    }

    /// The tone of the active theme.
    pub fn of_theme() -> Self {
        Self::derive(crate::shared::ui::panel().l, crate::shared::ui::accent())
    }

    /// The accent as a faint wash over the stage; the busier the scene, the
    /// more of it.
    pub fn wash(&self, energy: f32) -> Hsla {
        self.accent.opacity(0.04 + 0.07 * energy.clamp(0., 1.))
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

    use super::{Halo, Tone, hex};

    fn pink() -> Hsla {
        hsla(0.9, 0.8, 0.6, 1.)
    }

    #[test]
    fn dark_backgrounds_get_a_light_halo_and_light_ones_a_dark_shade() {
        assert_eq!(Tone::derive(0.05, pink()).halo, Halo::Light);
        assert_eq!(Tone::derive(0.95, pink()).halo, Halo::Dark);
    }

    #[test]
    fn the_halo_is_strongest_on_mid_greys_and_never_invisible() {
        let (dark, mid, light) = (
            Tone::derive(0., pink()).halo_alpha,
            Tone::derive(0.5, pink()).halo_alpha,
            Tone::derive(1., pink()).halo_alpha,
        );
        assert!(mid > dark && mid > light);
        assert!(dark >= 0.3 && light >= 0.3 && mid <= 0.6 + 1e-6);
    }

    #[test]
    fn the_wash_and_edge_stay_faint_and_follow_the_accent() {
        let t = Tone::derive(0.1, pink());
        assert!(t.wash(1.).a <= 0.11 + 1e-6 && t.wash(0.).a >= 0.04 - 1e-6);
        assert!(t.wash(2.).a <= t.wash(1.).a + 1e-6);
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
