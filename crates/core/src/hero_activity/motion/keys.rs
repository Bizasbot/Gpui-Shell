//! The hands on the pink keyboard: key flashes and finger taps. Both ride
//! the typing clock, so their speed is the activity's.

use super::curves::{keyframes as kf, phase};
use super::pose::{KEYS, Scene};
use super::xf::Xf;

/// When each key starts its flash, in the reference's 1.5 s cycle.
pub const KEY_DELAYS: [f32; KEYS] = [0., 0.36, 0.72, 0.24, 0.5, 0.1, 0.9];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeysPose {
    /// The glow of each key, `0..1`.
    pub glow: [f32; KEYS],
    pub hand_l: Xf,
    pub hand_r: Xf,
    /// The two streaks over the hands, in and out of focus.
    pub blur: Xf,
}

/// One tap: the finger goes down, then up past rest.
fn tap(p: f32) -> (f32, f32) {
    (
        kf(p, &[(0., 0.), (6., 1.2), (14., -1.6), (100., 0.)]),
        kf(p, &[(0., 1.), (6., 0.94), (14., 1.), (100., 1.)]),
    )
}

pub fn pose(s: &Scene) -> KeysPose {
    let typing = s.fx.keys_per_s > 0.05;
    if !typing {
        return KeysPose {
            glow: [0.; KEYS],
            hand_l: Xf::ID,
            hand_r: Xf::ID,
            blur: Xf::GONE,
        };
    }
    let clock = s.clock.typing;
    let glow = KEY_DELAYS.map(|d| {
        kf(
            (clock + d / 1.5).rem_euclid(1.),
            &[(0., 0.), (6., 1.), (38., 0.), (100., 0.)],
        )
    });
    let (ly, lsy) = tap(phase(clock, 1., 0.));
    let (ry, rsy) = tap(phase(clock, 1., 0.5));
    let blur = phase(clock * 0.667, 1., 0.);
    KeysPose {
        glow,
        hand_l: Xf::new(0., ly, 1., lsy, 1.),
        hand_r: Xf::new(0., ry, 1., rsy, 1.),
        blur: Xf::new(
            kf(
                blur,
                &[
                    (0., 0.),
                    (18., -2.),
                    (40., 0.),
                    (62., 2.),
                    (82., 0.),
                    (100., 0.),
                ],
            ),
            0.,
            1.,
            1.,
            kf(
                blur,
                &[
                    (0., 0.),
                    (18., 0.6),
                    (40., 0.15),
                    (62., 0.5),
                    (82., 0.1),
                    (100., 0.),
                ],
            ),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hero_activity::motion::effects::Effects;
    use crate::hero_activity::motion::pose::Clock;
    use crate::hero_activity::motion::touch::Touch;

    fn at(typing: f32, keys: f32) -> KeysPose {
        pose(&Scene {
            clock: Clock { t: 0., typing },
            fx: &Effects {
                keys_per_s: keys,
                ..Effects::STILL
            },
            touch: &Touch::NONE,
            moment: None,
            still: false,
        })
    }

    #[test]
    fn nobody_types_nothing_moves() {
        let p = at(0.37, 0.);
        assert_eq!(p.glow, [0.; KEYS]);
        assert_eq!((p.hand_l, p.hand_r), (Xf::ID, Xf::ID));
        assert!(!p.blur.shown());
    }

    #[test]
    fn typing_flashes_keys_one_after_another() {
        let p = at(0.04, 4.);
        let lit = p.glow.iter().filter(|g| **g > 0.5).count();
        assert!((1..KEYS).contains(&lit), "{lit}");
        let later = at(0.37, 4.);
        assert_ne!(p.glow, later.glow);
    }

    #[test]
    fn the_hands_tap_alternately() {
        let p = at(0.06, 4.);
        assert!(p.hand_l.dy > 1. && p.hand_r.dy < 0.);
        let q = at(0.56, 4.);
        assert!(q.hand_r.dy > 1. && q.hand_l.dy < 0.);
    }
}
