//! A part's placement: where it sits, how big and how visible.

/// An offset, a scale about the part's centre and an opacity.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Xf {
    pub dx: f32,
    pub dy: f32,
    pub sx: f32,
    pub sy: f32,
    pub a: f32,
}

impl Xf {
    /// Where the sprite was drawn, fully visible.
    pub const ID: Self = Self::new(0., 0., 1., 1., 1.);
    /// Not there.
    pub const GONE: Self = Self::new(0., 0., 1., 1., 0.);

    pub const fn new(dx: f32, dy: f32, sx: f32, sy: f32, a: f32) -> Self {
        Self { dx, dy, sx, sy, a }
    }

    pub const fn at(dx: f32, dy: f32) -> Self {
        Self::new(dx, dy, 1., 1., 1.)
    }

    pub const fn fade(a: f32) -> Self {
        Self::new(0., 0., 1., 1., a)
    }

    pub const fn grow(s: f32, a: f32) -> Self {
        Self::new(0., 0., s, s, a)
    }

    /// Visible enough to be worth drawing.
    pub fn shown(&self) -> bool {
        self.a > 0.01 && self.sx > 0. && self.sy > 0.
    }

    /// The same placement, moved.
    pub fn moved(self, dx: f32, dy: f32) -> Self {
        Self {
            dx: self.dx + dx,
            dy: self.dy + dy,
            ..self
        }
    }

    /// The same placement, scaled on top of its own scale.
    pub fn scaled(self, sx: f32, sy: f32) -> Self {
        Self {
            sx: self.sx * sx,
            sy: self.sy * sy,
            ..self
        }
    }

    /// The same placement with its opacity multiplied.
    pub fn dim(self, k: f32) -> Self {
        Self {
            a: (self.a * k).clamp(0., 1.),
            ..self
        }
    }
}

impl Default for Xf {
    fn default() -> Self {
        Self::ID
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_placement_composes() {
        let xf = Xf::at(1., 2.).moved(1., 1.).scaled(2., 3.).dim(0.5);
        assert_eq!((xf.dx, xf.dy, xf.sx, xf.sy, xf.a), (2., 3., 2., 3., 0.5));
    }

    #[test]
    fn invisible_or_collapsed_parts_are_skipped() {
        assert!(Xf::ID.shown());
        assert!(!Xf::GONE.shown());
        assert!(!Xf::ID.scaled(0., 1.).shown());
        assert_eq!(Xf::ID.dim(3.).a, 1.);
    }
}
