//! Placing layers on the 600 × 300 stage. Everything is positioned as a
//! fraction of its frame, so the scene scales with the panel's width.

use gentle_core::hero_activity::motion::Xf;
use gpui_kit::*;

use super::art::{self, Sprite};

/// The stage, in scene units.
pub const STAGE_W: f32 = 600.;
pub const STAGE_H: f32 = 300.;

/// A box of the scene that children are placed in, in scene units.
#[derive(Clone, Copy)]
pub struct Frame {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Frame {
    pub const STAGE: Self = Self {
        x: 0.,
        y: 0.,
        w: STAGE_W,
        h: STAGE_H,
    };
    /// The monitor's glass.
    pub const GLASS: Self = Self {
        x: 14.,
        y: 18.,
        w: 198.,
        h: 126.,
    };

    /// A box at scene position `(x, y)` of `w` × `h` scene units.
    pub fn at(self, x: f32, y: f32, w: f32, h: f32) -> Div {
        div()
            .absolute()
            .left(relative((x - self.x) / self.w))
            .top(relative((y - self.y) / self.h))
            .w(relative(w / self.w))
            .h(relative(h / self.h))
    }

    /// `sprite` moved by `xf` and scaled about `pivot` (scene units; the
    /// sprite's own middle when `None`). Nothing when it is invisible.
    pub fn sprite(
        self,
        sprite: &'static Sprite,
        xf: Xf,
        pivot: Option<(f32, f32)>,
    ) -> Option<AnyElement> {
        if !xf.shown() {
            return None;
        }
        let picture = art::picture(sprite)?;
        let (px, py) = pivot.unwrap_or((sprite.x + sprite.w / 2., sprite.y + sprite.h / 2.));
        let x = px + (sprite.x - px) * xf.sx + xf.dx;
        let y = py + (sprite.y - py) * xf.sy + xf.dy;
        let mut place = self.at(x, y, sprite.w * xf.sx, sprite.h * xf.sy);
        if xf.a < 0.995 {
            place = place.opacity(xf.a.max(0.));
        }
        Some(
            place
                .child(
                    img(ImageSource::Render(picture))
                        .size_full()
                        .object_fit(ObjectFit::Fill),
                )
                .into_any_element(),
        )
    }

    /// `sprite` at its own place, untouched.
    pub fn plain(self, sprite: &'static Sprite) -> Option<AnyElement> {
        self.sprite(sprite, Xf::ID, None)
    }

    /// `sprite` moved by `xf`, with its own middle as the pivot.
    pub fn moved(self, sprite: &'static Sprite, xf: Xf) -> Option<AnyElement> {
        self.sprite(sprite, xf, None)
    }

    /// `sprite` re-centred on `(cx, cy)`, then moved and scaled by `xf`:
    /// one picture repeated in several places.
    pub fn centred(self, sprite: &'static Sprite, cx: f32, cy: f32, xf: Xf) -> Option<AnyElement> {
        let own = (sprite.x + sprite.w / 2., sprite.y + sprite.h / 2.);
        self.sprite(sprite, xf.moved(cx - own.0, cy - own.1), None)
    }

    /// A round dot of `radius` scene units centred on `(cx, cy)`.
    pub fn dot(self, cx: f32, cy: f32, radius: f32, color: Hsla) -> Div {
        self.at(cx - radius, cy - radius, radius * 2., radius * 2.)
            .bg(color)
            .rounded_full()
    }

    /// A thin rounded bar.
    pub fn bar(self, x: f32, y: f32, w: f32, h: f32, color: Hsla) -> Div {
        self.at(x, y, w, h).bg(color).rounded(px(1.))
    }
}

/// `#rrggbb` as a colour.
pub fn hex(rgb: u32) -> Hsla {
    rgba((rgb << 8) | 0xff).into()
}

/// The soft palette of the scene (the reference's own).
pub mod ink {
    pub const PINK: u32 = 0xffb3d2;
    pub const PURPLE: u32 = 0xc49bff;
    pub const TEAL: u32 = 0x8bf6e2;
    pub const CREAM: u32 = 0xf1e4b9;
    pub const GREEN: u32 = 0x6ee7a0;
    pub const RED: u32 = 0xff5c7a;
    pub const BLUE: u32 = 0x8ab4ff;
    pub const TEXT: u32 = 0xe9e4ff;
}
