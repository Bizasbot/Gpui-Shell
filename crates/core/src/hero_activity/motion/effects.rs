//! Which effects a context turns on. This is the context → effect mapping of
//! the scene, from what the open windows are really doing.

use crate::hero_activity::{Context, HeroActivity};

/// What the monitor draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Nothing runs: the last real text, still.
    Rest,
    /// Code scrolling by (editing).
    Code,
    /// Terminal output (shell, tests, build).
    Terminal,
    /// Reading or searching: the scan beam sweeps the glass.
    Scan,
    /// The model is thinking: a spinner.
    Think,
}

/// How a terminal run is going.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ticks {
    None,
    /// Green ticks: tests or a build in progress.
    Pass,
    /// Red flicker: something failed.
    Fail,
}

/// The effects on, all `0..1` unless said otherwise.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Effects {
    /// Overall energy: more busy windows, more motion.
    pub energy: f32,
    /// Key presses per second; 0 when nobody types.
    pub keys_per_s: f32,
    /// How fast the scene's own clock runs (1 = the reference's rhythm).
    pub rate: f32,
    pub mode: Mode,
    pub ticks: Ticks,
    /// Rows of code per second while editing.
    pub scroll: f32,
    /// The scan beam's strength (reading, searching, the web).
    pub scan: f32,
    /// Flying code glyphs from the hands to the glass.
    pub glyphs: bool,
    /// Helpers orbiting Alan (sub-agents).
    pub orbiters: u8,
    /// Elephant glow (memory).
    pub memory: f32,
    /// Rose glow.
    pub rose: f32,
    /// Sweat drops: thinking hard, or a lot at once.
    pub sweat: f32,
    /// Something failed: worried brows, red flicker.
    pub worried: bool,
    /// A window waits for the user: Alan looks out, the bell rings.
    pub attention: bool,
    /// Dim the monitor's neon (nothing to do).
    pub asleep: bool,
}

impl Effects {
    /// Nothing at all: the static pose of reduced motion.
    pub const STILL: Self = Self {
        energy: 0.,
        keys_per_s: 0.,
        rate: 0.75,
        mode: Mode::Rest,
        ticks: Ticks::None,
        scroll: 0.,
        scan: 0.,
        glyphs: false,
        orbiters: 0,
        memory: 0.,
        rose: 0.25,
        sweat: 0.,
        worried: false,
        attention: false,
        asleep: true,
    };
}

/// The effects `act` asks for.
pub fn effects(act: &HeroActivity) -> Effects {
    let mut fx = Effects::STILL;
    fx.attention = act.needs_you > 0;
    if !act.busy() {
        fx.asleep = !fx.attention;
        return fx;
    }
    let energy = act.intensity();
    fx.energy = energy;
    fx.asleep = false;
    fx.rate = 1. + 0.5 * (energy - 0.55).max(0.);
    fx.rose = 0.5 + 0.5 * energy;
    let has = |c| act.contexts.contains(c);
    // What the monitor shows: the dominant context among the ones that draw
    // on the glass (a failure, a memory save or helpers add effects, not a screen).
    let shown = Context::ALL
        .into_iter()
        .find(|c| has(*c) && !matches!(c, Context::Failed | Context::Memory | Context::Delegating))
        .unwrap_or(Context::Working);
    match shown {
        Context::Editing => {
            fx.mode = Mode::Code;
            fx.keys_per_s = 7. * energy;
            fx.scroll = 2.4 * energy;
            fx.glyphs = true;
        }
        Context::Shell | Context::Testing | Context::Building | Context::Commit => {
            fx.mode = Mode::Terminal;
            fx.keys_per_s = 3.5 * energy;
            fx.ticks = Ticks::Pass;
        }
        Context::Reading | Context::Searching | Context::Web => {
            fx.mode = Mode::Scan;
            fx.keys_per_s = 1.2 * energy;
            fx.scan = 0.7 + 0.3 * energy;
        }
        Context::Thinking => {
            fx.mode = Mode::Think;
            fx.keys_per_s = 0.6 * energy;
            fx.sweat = 0.6;
        }
        _ => {
            fx.mode = Mode::Terminal;
            fx.keys_per_s = 3. * energy;
        }
    }
    if has(Context::Editing) && !fx.glyphs {
        fx.glyphs = true;
        fx.keys_per_s = fx.keys_per_s.max(5. * energy);
    }
    if has(Context::Reading) || has(Context::Searching) || has(Context::Web) {
        fx.scan = fx.scan.max(0.6);
    }
    if has(Context::Delegating) {
        fx.orbiters = (1 + act.running.min(3)) as u8;
    }
    if has(Context::Memory) {
        fx.memory = 1.;
    }
    if has(Context::Failed) {
        fx.worried = true;
        fx.ticks = Ticks::Fail;
    }
    if act.running >= 3 {
        fx.sweat = fx.sweat.max(0.5);
    }
    fx
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hero_activity::ContextSet;

    fn act(running: u32, contexts: &[Context]) -> HeroActivity {
        let mut set = ContextSet::default();
        for c in contexts {
            set.insert(*c);
        }
        HeroActivity {
            running,
            contexts: set,
            context: (!set.is_empty()).then(|| set.dominant()),
            ..HeroActivity::default()
        }
    }

    #[test]
    fn all_idle_is_a_slow_asleep_scene() {
        let fx = effects(&HeroActivity::default());
        assert!(fx.asleep && fx.keys_per_s == 0. && fx.rate < 1.);
        assert_eq!(fx.mode, Mode::Rest);
    }

    #[test]
    fn waiting_on_the_user_is_attention_without_typing() {
        let fx = effects(&HeroActivity {
            needs_you: 1,
            ..HeroActivity::default()
        });
        assert!(fx.attention && !fx.asleep && fx.keys_per_s == 0.);
    }

    #[test]
    fn editing_types_fast_and_scrolls_code() {
        let fx = effects(&act(1, &[Context::Editing]));
        assert_eq!(fx.mode, Mode::Code);
        assert!(fx.keys_per_s > 3. && fx.scroll > 1. && fx.glyphs);
    }

    #[test]
    fn shell_runs_show_the_terminal_with_green_ticks() {
        for c in [Context::Shell, Context::Testing, Context::Building] {
            let fx = effects(&act(1, &[c]));
            assert_eq!((fx.mode, fx.ticks), (Mode::Terminal, Ticks::Pass), "{c:?}");
        }
    }

    #[test]
    fn reading_and_searching_scan_the_glass() {
        let fx = effects(&act(1, &[Context::Searching]));
        assert_eq!(fx.mode, Mode::Scan);
        assert!(fx.scan > 0.5 && fx.keys_per_s < 2.);
    }

    #[test]
    fn helpers_orbit_and_memory_lights_the_elephant() {
        let fx = effects(&act(2, &[Context::Delegating, Context::Memory]));
        assert!(fx.orbiters >= 2);
        assert_eq!(fx.memory, 1.);
    }

    #[test]
    fn a_failure_flickers_red_and_more_windows_mean_more_energy() {
        let fx = effects(&act(1, &[Context::Failed]));
        assert!(fx.worried && fx.ticks == Ticks::Fail);
        let one = effects(&act(1, &[Context::Editing]));
        let four = effects(&act(4, &[Context::Editing]));
        assert!(four.energy > one.energy && four.keys_per_s > one.keys_per_s);
        assert!(four.rate > one.rate && four.sweat > 0.);
    }

    #[test]
    fn a_secondary_edit_still_makes_the_glyphs_fly() {
        let fx = effects(&act(1, &[Context::Shell, Context::Editing]));
        assert!(fx.glyphs);
    }
}
