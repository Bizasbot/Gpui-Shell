//! The scene's motion, as pure numbers: which effects a context turns on
//! ([`effects`]), the curves every part follows ([`curves`]), what the
//! pointer touches ([`touch`]) and the pose of every part at a given moment
//! ([`pose`]). The renderer only maps a [`pose::Pose`] to sprites, so all of
//! this is tested without a window.

pub mod alan;
pub mod curves;
pub mod effects;
pub mod flight;
pub mod keys;
pub mod monitor;
pub mod particles;
pub mod pose;
pub mod touch;
pub mod world;
pub mod xf;

pub use effects::{Effects, Mode, Ticks, effects};
pub use pose::{Clock, KEYS, Pose, Scene, pose};
pub use touch::{Target, Touch, hit, tooltip};
pub use xf::Xf;
