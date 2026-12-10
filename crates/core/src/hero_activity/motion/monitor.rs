//! The monitor's live parts: neon, scan light, scroll, spinner, ticks and
//! the commit stamp. The text itself is the renderer's, from the real screen.

use super::curves::{decay, keyframes as kf, lerp, phase};
use super::effects::{Mode, Ticks};
use super::pose::Scene;
use super::touch::Target;
use super::xf::Xf;
use crate::hero_activity::Moment;

/// Seconds the commit stamp stays.
pub const STAMP_S: f32 = 2.6;
/// Scene units the scan light crosses (the glass is 126 high).
pub const GLASS_H: f32 = 126.;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MonitorPose {
    pub mode: Mode,
    /// Neon glow around the glass, `0..1`.
    pub neon: f32,
    /// The rose stuck on the glass.
    pub rose: Xf,
    /// The scan light; `dy` is how far down the glass it is.
    pub scan: Xf,
    /// Rows scrolled so far (a continuous count: the renderer takes the fraction).
    pub scroll: f32,
    /// The caret's opacity.
    pub caret: f32,
    /// Spinner angle, turns (`0..1`).
    pub spin: f32,
    /// An indeterminate bar's position, `0..1`.
    pub bar: f32,
    pub ticks: Ticks,
    /// Strength of the red flicker (a failure), `0..1`.
    pub red: f32,
    /// The commit stamp: scale and opacity.
    pub stamp: Xf,
    /// A poke on the glass: a quick flash.
    pub ping: f32,
}

pub fn pose(s: &Scene) -> MonitorPose {
    let (t, fx) = (s.clock.t, s.fx);
    let neon = if fx.asleep {
        0.4
    } else {
        kf(phase(t, 4.5, 0.), &[(0., 0.55), (50., 1.), (100., 0.55)])
    };
    let hover = s.touch.hover == Some(Target::Monitor);
    let rose = {
        let k = kf(phase(t, 4.5, 0.), &[(0., 0.7), (50., 1.), (100., 0.7)]);
        Xf::grow(lerp(1., 1.1, (k - 0.7) / 0.3), k)
    };
    let sweeping = fx.scan > 0.05 || hover;
    let scan = if sweeping {
        let p = phase(t, 4.5, 0.);
        let y = kf(
            p,
            &[(0., 0.), (8., 0.), (20., 12.), (86., 112.), (100., 126.)],
        );
        let a = kf(
            p,
            &[(0., 0.), (8., 0.), (20., 0.85), (86., 0.6), (100., 0.)],
        );
        Xf::new(0., y, 1., 1., a * fx.scan.max(if hover { 0.6 } else { 0. }))
    } else {
        Xf::GONE
    };
    let (mut red, mut stamp) = (0., Xf::GONE);
    if fx.ticks == Ticks::Fail {
        red = 0.35 + 0.65 * (t * 17.).sin().abs();
    }
    match s.moment {
        Some((Moment::Failed, age)) => {
            red = red.max(decay(age, 0., 2.4) * (0.4 + 0.6 * (age * 19.).sin().abs()))
        }
        Some((Moment::Commit, age)) if age < STAMP_S => {
            let pop = (age / 0.3).min(1.);
            let fade = if age < 1.6 { 1. } else { decay(age, 1.6, 1.0) };
            stamp = Xf::grow(lerp(1.7, 1., pop), (pop * 3.).min(1.) * fade);
        }
        _ => {}
    }
    let ping = match s.touch.poke {
        Some((Target::Monitor, age)) => decay(age, 0., 0.8),
        _ => 0.,
    };
    MonitorPose {
        mode: fx.mode,
        neon: (neon + 0.3 * f32::from(hover) + 0.4 * ping).min(1.),
        rose,
        scan,
        scroll: t * fx.scroll,
        caret: kf(
            phase(t, 2.25, 0.),
            &[(0., 1.), (44., 1.), (56., 0.12), (88., 0.12), (100., 1.)],
        ),
        spin: phase(t, 0.9, 0.),
        bar: phase(t, 1.8, 0.),
        ticks: fx.ticks,
        red,
        stamp,
        ping,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hero_activity::motion::effects::Effects;
    use crate::hero_activity::motion::pose::Clock;
    use crate::hero_activity::motion::touch::Touch;

    fn at(t: f32, fx: &Effects, touch: &Touch, moment: Option<(Moment, f32)>) -> MonitorPose {
        pose(&Scene {
            clock: Clock { t, typing: 0. },
            fx,
            touch,
            moment,
            still: false,
        })
    }

    #[test]
    fn the_scan_light_only_runs_when_reading_or_hovered() {
        let quiet = Effects::STILL;
        assert!(!at(1., &quiet, &Touch::NONE, None).scan.shown());
        let reading = Effects {
            scan: 1.,
            ..Effects::STILL
        };
        let down = at(3., &reading, &Touch::NONE, None).scan;
        assert!(down.shown() && down.dy > 50. && down.dy <= GLASS_H);
        let hover = Touch {
            hover: Some(Target::Monitor),
            ..Touch::NONE
        };
        assert!(at(1., &quiet, &hover, None).neon > at(1., &quiet, &Touch::NONE, None).neon);
    }

    #[test]
    fn editing_scrolls_and_resting_does_not() {
        let editing = Effects {
            scroll: 2.,
            ..Effects::STILL
        };
        assert_eq!(at(3., &editing, &Touch::NONE, None).scroll, 6.);
        assert_eq!(at(3., &Effects::STILL, &Touch::NONE, None).scroll, 0.);
    }

    #[test]
    fn a_failure_flickers_red_and_a_commit_stamps_then_leaves() {
        let fail = at(
            0.2,
            &Effects::STILL,
            &Touch::NONE,
            Some((Moment::Failed, 0.3)),
        );
        assert!(fail.red > 0.);
        assert_eq!(
            at(
                0.2,
                &Effects::STILL,
                &Touch::NONE,
                Some((Moment::Failed, 3.))
            )
            .red,
            0.
        );
        let stamp = at(
            0.,
            &Effects::STILL,
            &Touch::NONE,
            Some((Moment::Commit, 0.1)),
        )
        .stamp;
        assert!(stamp.shown() && stamp.sx > 1.);
        assert!(
            !at(
                0.,
                &Effects::STILL,
                &Touch::NONE,
                Some((Moment::Commit, 3.))
            )
            .stamp
            .shown()
        );
    }

    #[test]
    fn a_click_on_the_glass_pings_it() {
        let poke = Touch {
            poke: Some((Target::Monitor, 0.1)),
            ..Touch::NONE
        };
        assert!(at(0., &Effects::STILL, &poke, None).ping > 0.8);
    }
}
