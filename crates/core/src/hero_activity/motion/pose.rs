//! The pose of every part at one moment: the scene clock, what it is told
//! ([`Scene`]) and the parts' placements ([`Pose`]).

use super::effects::Effects;
use super::touch::Touch;
use super::{alan, keys, monitor, world};
use crate::hero_activity::Moment;

pub use alan::AlanPose;
pub use keys::KeysPose;
pub use monitor::MonitorPose;
pub use world::{ElephantPose, RosePose, SkyPose};

/// The scene's two clocks, in seconds. The scene clock speeds up with the
/// work; the typing clock counts key cycles, so a change of speed never makes
/// the hands jump.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Clock {
    pub t: f32,
    pub typing: f32,
}

impl Clock {
    /// Moves both clocks `dt` seconds on. `dt` is capped so a stalled frame
    /// (the window was hidden) does not leap.
    pub fn advance(&mut self, dt: f32, fx: &Effects) {
        let dt = dt.clamp(0., 0.25);
        self.t = (self.t + dt * fx.rate) % 27_000.;
        self.typing = (self.typing + dt * fx.keys_per_s / KEYS as f32) % 1_000.;
    }
}

/// Keys that flash on the keyboard.
pub const KEYS: usize = 7;

/// Everything a pose depends on.
#[derive(Debug, Clone, Copy)]
pub struct Scene<'a> {
    pub clock: Clock,
    pub fx: &'a Effects,
    pub touch: &'a Touch,
    /// The one-shot moment and how many seconds ago it began.
    pub moment: Option<(Moment, f32)>,
    /// Reduced motion: hold the first frame.
    pub still: bool,
}

/// The whole scene's placements.
#[derive(Debug, Clone, PartialEq)]
pub struct Pose {
    pub alan: AlanPose,
    pub keys: KeysPose,
    pub monitor: MonitorPose,
    pub rose: RosePose,
    pub elephant: ElephantPose,
    pub sky: SkyPose,
}

/// The pose at `scene`. With `still` set, every part rests where the
/// reference's first frame has it (no animation at all).
pub fn pose(scene: &Scene) -> Pose {
    let rest = Scene {
        clock: Clock::default(),
        fx: &Effects::STILL,
        touch: &Touch::NONE,
        moment: None,
        still: true,
    };
    let s = if scene.still { &rest } else { scene };
    Pose {
        alan: alan::pose(s),
        keys: keys::pose(s),
        monitor: monitor::pose(s),
        rose: world::rose(s),
        elephant: world::elephant(s),
        sky: world::sky(s),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hero_activity::motion::effects::effects;
    use crate::hero_activity::{Context, ContextSet, HeroActivity};

    fn busy() -> Effects {
        let mut contexts = ContextSet::default();
        contexts.insert(Context::Editing);
        effects(&HeroActivity {
            running: 2,
            contexts,
            context: Some(Context::Editing),
            ..HeroActivity::default()
        })
    }

    fn at(t: f32, typing: f32, fx: &Effects) -> Pose {
        pose(&Scene {
            clock: Clock { t, typing },
            fx,
            touch: &Touch::NONE,
            moment: None,
            still: false,
        })
    }

    #[test]
    fn the_clocks_follow_the_work_and_never_leap() {
        let fx = busy();
        let mut clock = Clock::default();
        clock.advance(0.1, &fx);
        assert!(clock.t > 0.1 && clock.typing > 0.);
        let before = clock;
        clock.advance(30., &fx);
        assert!(clock.t - before.t < 0.5);
        let mut quiet = Clock::default();
        quiet.advance(0.1, &Effects::STILL);
        assert_eq!(quiet.typing, 0.);
    }

    #[test]
    fn a_still_scene_is_the_same_whatever_the_time() {
        let fx = busy();
        let scene = |t| Scene {
            clock: Clock { t, typing: t },
            fx: &fx,
            touch: &Touch::NONE,
            moment: Some((Moment::Commit, 0.5)),
            still: true,
        };
        assert_eq!(pose(&scene(1.)), pose(&scene(7.3)));
    }

    #[test]
    fn working_moves_the_scene_and_resting_barely_does() {
        let fx = busy();
        let rest = Effects::STILL;
        assert_ne!(at(0.3, 0.3, &fx), at(0.9, 0.7, &fx));
        let (a, b) = (at(0.3, 0.3, &rest), at(0.3, 0.9, &rest));
        assert_eq!(a.keys, b.keys, "nobody types while resting");
    }

    #[test]
    fn an_idle_banner_keeps_every_prop_moving() {
        let rest = Effects::STILL;
        let (a, b) = (at(0.3, 0., &rest), at(2.1, 0., &rest));
        assert_ne!(a.alan, b.alan, "Alan breathes and sways");
        assert_ne!(a.rose, b.rose, "the rose pulses");
        assert_ne!(a.elephant, b.elephant, "the elephant flaps its ears");
        assert_ne!(a.monitor, b.monitor, "the monitor's caret blinks");
        assert_ne!(a.sky, b.sky, "the glow drifts");
    }
}
