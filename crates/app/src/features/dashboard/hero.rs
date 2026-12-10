//! The banner at the top of the Dashboard: Alan, his monitor, the rose and
//! the Engram elephant, alive.
//!
//! It is drawn live from layers (`sprites`, extracted from the reference's own
//! SVG and CSS by `assets/hero/extract`) and the placement of each layer comes
//! from `gentle_core::hero_activity`: what every open window is doing is folded
//! into one [`HeroActivity`], that picks the effects and the pose of every part
//! at the moment. Nothing here decides what moves; it paints.
//!
//! It paints no backdrop: the terminal's own background (theme, image, glass)
//! shows through, and `tone` derives from the theme what keeps the props
//! readable on it.
//!
//! The banner is its own view so its frames repaint only the banner. Frames
//! are requested only while it is painted (a hidden Dashboard asks for none)
//! and not at all with reduced motion, which shows the resting pose.

mod art;
mod input;
mod layer;
mod scene;
#[rustfmt::skip]
mod sprites;
mod tone;
mod view;
mod watch;

pub use view::HeroView;
