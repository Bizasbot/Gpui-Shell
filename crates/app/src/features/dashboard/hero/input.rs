//! The banner's small pure rules: where a pointer is on the scene, how
//! often to redraw, and how a click ages.

use std::time::Duration;

use super::layer::{STAGE_H, STAGE_W};

/// Redraw pace while something moves for real (work, a hover, a reaction).
pub const BUSY_FRAME: Duration = Duration::from_millis(33);
/// Redraw pace while everything is quiet: the slow breathing and the odd
/// blink need no more.
pub const QUIET_FRAME: Duration = Duration::from_millis(66);

/// The delay to the next frame.
pub fn frame_delay(busy: bool, touched: bool) -> Duration {
    if busy || touched {
        BUSY_FRAME
    } else {
        QUIET_FRAME
    }
}

/// A window position as scene units, given the stage's top-left corner and
/// size in the same pixels. `None` while the stage has no size yet.
pub fn scene_point(pos: (f32, f32), origin: (f32, f32), size: (f32, f32)) -> Option<(f32, f32)> {
    if size.0 < 1. || size.1 < 1. {
        return None;
    }
    Some((
        (pos.0 - origin.0) / size.0 * STAGE_W,
        (pos.1 - origin.1) / size.1 * STAGE_H,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pointer_maps_onto_the_600_by_300_stage() {
        let p = scene_point((150., 100.), (50., 50.), (300., 150.)).unwrap();
        assert!((p.0 - 200.).abs() < 1e-3 && (p.1 - 100.).abs() < 1e-3);
        let corner = scene_point((350., 200.), (50., 50.), (300., 150.)).unwrap();
        assert!((corner.0 - 600.).abs() < 1e-3 && (corner.1 - 300.).abs() < 1e-3);
        assert!(scene_point((1., 1.), (0., 0.), (0., 0.)).is_none());
    }

    #[test]
    fn quiet_scenes_redraw_slower_than_busy_or_touched_ones() {
        assert!(frame_delay(false, false) > frame_delay(true, false));
        assert_eq!(frame_delay(false, true), frame_delay(true, false));
    }
}
