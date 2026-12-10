//! Alan himself: breathing, sway, gaze, blink, brows, mustache, sweat.

use super::curves::{keyframes as kf, lerp, nearest, phase};
use super::pose::Scene;
use super::touch::Target;
use super::xf::Xf;

/// Mustache tip steps (degrees) the sprites are baked at.
pub const MUS_STOPS: [f32; 4] = [0., 10., 24., 40.];
/// How far the head's pivot is below its middle, to turn a tilt into a shift.
const LEVER: f32 = 100.;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AlanPose {
    pub torso: Xf,
    pub head: Xf,
    pub irises: Xf,
    /// `sy` is how closed the lid is (0 open, 1 closed); right eye.
    pub lid_r: Xf,
    pub lid_l: Xf,
    pub brows: Xf,
    pub lensweep: Xf,
    /// Index into [`MUS_STOPS`].
    pub mus_l: usize,
    pub mus_r: usize,
    pub sweat: [Xf; 3],
    /// A waving hand: how high it is raised and its side-to-side.
    pub wave: Xf,
    /// The "?" bubble when a window waits: 0 gone, 1 full.
    pub ask: f32,
}

/// Head shift of a rotation of `deg` degrees about the neck.
fn tilt(deg: f32) -> f32 {
    LEVER * deg.to_radians().sin()
}

pub fn pose(s: &Scene) -> AlanPose {
    let (t, fx) = (s.clock.t, s.fx);
    let breathe = phase(t, 4.5, 0.);
    let torso = Xf::new(
        0.,
        kf(breathe, &[(0., 0.), (50., -1.6), (100., 0.)]),
        kf(breathe, &[(0., 1.), (50., 1.018), (100., 1.)]),
        kf(breathe, &[(0., 1.), (50., 1.03), (100., 1.)]),
        1.,
    );
    let sway = phase(t, 9., 0.);
    let deg = kf(
        sway,
        &[
            (0., 0.),
            (22., -2.8),
            (44., 1.9),
            (66., -2.4),
            (86., 1.1),
            (100., 0.),
        ],
    );
    let bob = kf(
        sway,
        &[
            (0., 0.),
            (22., 1.8),
            (44., -0.6),
            (66., 1.2),
            (86., -1.8),
            (100., 0.),
        ],
    );
    let tilt_deg = kf(
        sway,
        &[
            (0., 0.),
            (46., 0.),
            (58., -3.4),
            (70., -1.6),
            (82., -3.),
            (94., 0.),
            (100., 0.),
        ],
    );
    // Hunched over the keys, bobbing toward the screen.
    let hunch = phase(t, 2.25, 0.);
    let h = fx.energy.min(1.);
    let hx = kf(hunch, &[(0., 0.), (32., -1.8), (62., -0.8), (100., 0.)]) * h;
    let hy = kf(hunch, &[(0., 0.), (32., 1.4), (62., 2.1), (100., 0.)]) * h;
    let pointer = s
        .touch
        .pointer
        .filter(|_| s.touch.hover == Some(Target::Alan));
    let toward = pointer.map_or((0., 0.), |(x, y)| {
        (
            ((x - 300.) / 150.).clamp(-1., 1.),
            ((y - 96.) / 120.).clamp(-1., 1.),
        )
    });
    let poked = matches!(s.touch.poke, Some((Target::Alan, _)));
    let wiggle = match s.touch.poke {
        Some((Target::Alan, age)) => (age * 9.).sin() * 2.5 * (1. - (age / 1.6).min(1.)),
        _ => 0.,
    };
    let head = Xf::at(
        tilt(deg + tilt_deg) + hx + toward.0 * 3. + wiggle,
        bob + hy + toward.1 * 1.5,
    );
    // Gaze: wanders; follows the pointer over him; looks out when a window waits.
    let look = phase(t, 9., 0.);
    let mut iris = (
        kf(
            look,
            &[
                (0., 0.),
                (12., 0.),
                (20., 1.1),
                (32., 1.1),
                (42., 0.),
                (50., 0.),
                (58., -1.9),
                (80., -1.9),
                (90., 0.),
                (100., 0.),
            ],
        ),
        kf(
            look,
            &[
                (0., 0.),
                (12., 0.),
                (20., 0.4),
                (32., 0.4),
                (42., 0.),
                (50., 0.),
                (58., 1.),
                (80., 1.),
                (90., 0.),
                (100., 0.),
            ],
        ),
    );
    if pointer.is_some() {
        iris = (toward.0 * 2.4, toward.1 * 1.6);
    } else if fx.attention {
        iris = (0., 1.6);
    }
    // Blink and wink; a surprised hop of the lids on a click.
    let blink = kf(
        phase(t, 4.5, 0.),
        &[(0., 0.), (35., 0.), (37.5, 1.), (40.5, 0.), (100., 0.)],
    );
    let wink = 1.
        - kf(
            phase(t, 6.5, 0.),
            &[
                (0., 1.),
                (70., 1.),
                (76., 0.06),
                (84., 0.06),
                (92., 1.),
                (100., 1.),
            ],
        );
    let lid_r = Xf::new(64., 0., 1., blink, 1.);
    let lid_l = Xf::new(0., 0., 1., blink.max(wink), 1.);
    let mut brow = kf(
        phase(t, 5.5, 0.),
        &[
            (0., 0.),
            (22., -2.4),
            (34., -0.5),
            (48., -1.8),
            (72., 0.),
            (86., 0.),
            (100., 0.),
        ],
    );
    if fx.attention {
        brow = -2.6;
    }
    if fx.worried {
        brow = -2.2 + (t * 14.).sin() * 0.4;
    }
    let sweep = phase(t, 6., 0.);
    let lensweep = Xf::new(
        kf(sweep, &[(0., -46.), (58., -46.), (100., 38.)]),
        0.,
        1.,
        1.,
        kf(
            sweep,
            &[(0., 0.), (58., 0.), (66., 0.9), (88., 0.9), (100., 0.)],
        ),
    );
    let tip = kf(
        phase(t, 9., 0.),
        &[
            (0., 0.),
            (52., 0.),
            (58., 10.),
            (64., 28.),
            (69., 40.),
            (74., 24.),
            (78., 42.),
            (84., 14.),
            (90., 0.),
            (100., 0.),
        ],
    );
    let mus = nearest(tip, &MUS_STOPS);
    let sweat = [(0., 11., 13.), (1.2, 13., 9.), (2.4, 3., 16.)].map(|(d, sx, sy)| {
        let k = phase(t, 3., d);
        let a = kf(k, &[(0., 0.), (16., 1.), (100., 0.)]) * fx.sweat;
        Xf::new(sx * k, sy * k, lerp(0.5, 1.05, k), lerp(0.5, 1.05, k), a)
    });
    let wave = match s.touch.poke {
        Some((Target::Alan, age)) if age < 1.6 => {
            let rise = (age / 0.25).min(1.);
            Xf::at(
                (age * 12.).sin() * 5. * rise,
                -22. * rise * (1. - ((age - 1.2) / 0.4).clamp(0., 1.)),
            )
        }
        _ => Xf::ID,
    };
    let ask = if fx.attention && !poked {
        0.55 + 0.45 * (t * 4.5).sin().abs()
    } else {
        0.
    };
    AlanPose {
        torso,
        head,
        irises: Xf::at(iris.0, iris.1),
        lid_r,
        lid_l,
        brows: Xf::at(0., brow),
        lensweep,
        mus_l: mus,
        mus_r: mus,
        sweat,
        wave,
        ask,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hero_activity::motion::effects::Effects;
    use crate::hero_activity::motion::pose::Clock;
    use crate::hero_activity::motion::touch::Touch;

    fn at(t: f32, fx: &Effects, touch: &Touch) -> AlanPose {
        pose(&Scene {
            clock: Clock { t, typing: 0. },
            fx,
            touch,
            moment: None,
            still: false,
        })
    }

    #[test]
    fn he_blinks_briefly_and_only_then() {
        let fx = Effects::STILL;
        let closed = at(4.5 * 0.375, &fx, &Touch::NONE);
        assert!(closed.lid_r.sy > 0.9 && closed.lid_l.sy > 0.9);
        assert_eq!(at(1., &fx, &Touch::NONE).lid_r.sy, 0.);
    }

    #[test]
    fn the_head_sways_over_the_loop() {
        let fx = Effects::STILL;
        let xs: Vec<f32> = (0..9)
            .map(|i| at(i as f32, &fx, &Touch::NONE).head.dx)
            .collect();
        assert!(xs.iter().any(|x| *x < -3.) && xs.iter().any(|x| *x > 1.));
    }

    #[test]
    fn he_looks_at_the_pointer_when_hovered_and_at_the_user_when_asked() {
        let fx = Effects::STILL;
        let touch = Touch {
            pointer: Some((420., 96.)),
            hover: Some(Target::Alan),
            poke: None,
        };
        assert!(at(0., &fx, &touch).irises.dx > 1.5);
        let away = Touch {
            hover: None,
            ..touch
        };
        assert_eq!(at(0., &fx, &away).irises.dx, 0.);
        let asking = Effects {
            attention: true,
            ..Effects::STILL
        };
        let p = at(0., &asking, &Touch::NONE);
        assert!(p.irises.dy > 1. && p.ask > 0.5 && p.brows.dy < -2.);
    }

    #[test]
    fn a_click_makes_him_wave_and_it_ends() {
        let fx = Effects::STILL;
        let poke = |age| Touch {
            pointer: None,
            hover: None,
            poke: Some((Target::Alan, age)),
        };
        assert!(at(0., &fx, &poke(0.5)).wave.dy < -10.);
        assert_eq!(at(0., &fx, &poke(2.)).wave, Xf::ID);
        assert_eq!(at(0., &fx, &Touch::NONE).wave, Xf::ID);
    }

    #[test]
    fn sweat_and_worry_follow_the_effects() {
        let calm = at(1., &Effects::STILL, &Touch::NONE);
        assert!(calm.sweat.iter().all(|d| !d.shown()));
        let hot = Effects {
            sweat: 1.,
            worried: true,
            ..Effects::STILL
        };
        let p = at(0.5, &hot, &Touch::NONE);
        assert!(p.sweat.iter().any(|d| d.shown()) && p.brows.dy < -1.5);
    }
}
