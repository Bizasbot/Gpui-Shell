//! The one-shot moments of the scene: a commit landed, a memory was saved, a
//! call failed, a turn finished. They are seen as changes between two looks
//! at the sessions, so a session that was already busy (or just opened, or
//! restored with its history) never replays old news.

use std::collections::HashMap;

use super::{Context, Happening, HeroActivity, Moment, SessionPulse, aggregate};

/// How long each moment shows (ms).
pub fn duration_ms(moment: Moment) -> u64 {
    match moment {
        Moment::Commit => 2_600,
        Moment::Memory => 3_200,
        Moment::Failed => 2_400,
        Moment::Done => 2_800,
    }
}

/// Which moment wins when several land in the same look.
fn rank(moment: Moment) -> u8 {
    match moment {
        Moment::Failed => 0,
        Moment::Commit => 1,
        Moment::Memory => 2,
        Moment::Done => 3,
    }
}

#[derive(Debug, Clone, Copy)]
struct Seen {
    settled: usize,
    running: bool,
}

/// Remembers what each session looked like last time.
#[derive(Debug, Default)]
pub struct HeroTracker {
    seen: HashMap<u64, Seen>,
    latest: Option<Happening>,
}

impl HeroTracker {
    /// Looks at `pulses` at `now_ms`: the aggregate plus the moment in
    /// progress, if any.
    pub fn observe(&mut self, now_ms: u64, pulses: &[SessionPulse]) -> HeroActivity {
        let mut best: Option<Moment> = None;
        let mut take = |moment: Moment| {
            if best.is_none_or(|b| rank(moment) < rank(b)) {
                best = Some(moment);
            }
        };
        for pulse in pulses {
            if let Some(before) = self.seen.get(&pulse.id) {
                if pulse.settled_tools > before.settled
                    && let Some(last) = pulse.last_settled
                {
                    match (last.ok, last.context) {
                        (false, _) => take(Moment::Failed),
                        (true, Context::Commit) => take(Moment::Commit),
                        (true, Context::Memory) => take(Moment::Memory),
                        _ => {}
                    }
                }
                if before.running && !pulse.running && !pulse.needs_you {
                    take(Moment::Done);
                }
            }
        }
        self.seen = pulses
            .iter()
            .map(|p| {
                (
                    p.id,
                    Seen {
                        settled: p.settled_tools,
                        running: p.running,
                    },
                )
            })
            .collect();
        if let Some(moment) = best {
            self.latest = Some(Happening {
                moment,
                since_ms: now_ms,
            });
        }
        let mut activity = aggregate(pulses);
        activity.happening = self
            .latest
            .filter(|h| now_ms.saturating_sub(h.since_ms) < duration_ms(h.moment));
        activity
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hero_activity::{ContextSet, Screen, Settled};

    fn pulse(
        id: u64,
        running: bool,
        settled: usize,
        last: Option<(Context, bool)>,
    ) -> SessionPulse {
        SessionPulse {
            id,
            running,
            needs_you: false,
            contexts: ContextSet::default(),
            running_tools: 0,
            settled_tools: settled,
            last_settled: last.map(|(context, ok)| Settled { context, ok }),
            screen: Screen::default(),
        }
    }

    #[test]
    fn a_session_seen_for_the_first_time_replays_nothing() {
        let mut t = HeroTracker::default();
        let act = t.observe(0, &[pulse(1, false, 9, Some((Context::Commit, true)))]);
        assert_eq!(act.happening, None);
    }

    #[test]
    fn a_new_commit_is_a_moment_that_fades() {
        let mut t = HeroTracker::default();
        t.observe(0, &[pulse(1, true, 1, Some((Context::Reading, true)))]);
        let act = t.observe(100, &[pulse(1, true, 2, Some((Context::Commit, true)))]);
        assert_eq!(
            act.happening,
            Some(Happening {
                moment: Moment::Commit,
                since_ms: 100
            })
        );
        let still = t.observe(2_000, &[pulse(1, true, 2, Some((Context::Commit, true)))]);
        assert!(still.happening.is_some());
        let gone = t.observe(3_000, &[pulse(1, true, 2, Some((Context::Commit, true)))]);
        assert_eq!(gone.happening, None);
    }

    #[test]
    fn a_failed_call_beats_a_commit_in_the_same_look() {
        let mut t = HeroTracker::default();
        t.observe(0, &[pulse(1, true, 0, None), pulse(2, true, 0, None)]);
        let act = t.observe(
            10,
            &[
                pulse(1, true, 1, Some((Context::Commit, true))),
                pulse(2, true, 1, Some((Context::Shell, false))),
            ],
        );
        assert_eq!(act.happening.map(|h| h.moment), Some(Moment::Failed));
    }

    #[test]
    fn memory_saves_and_finished_turns_are_seen() {
        let mut t = HeroTracker::default();
        t.observe(0, &[pulse(1, true, 0, None)]);
        let saved = t.observe(5, &[pulse(1, true, 1, Some((Context::Memory, true)))]);
        assert_eq!(saved.happening.map(|h| h.moment), Some(Moment::Memory));
        let done = t.observe(9_000, &[pulse(1, false, 1, Some((Context::Memory, true)))]);
        assert_eq!(done.happening.map(|h| h.moment), Some(Moment::Done));
    }

    #[test]
    fn ordinary_finished_calls_are_not_moments_and_closed_sessions_are_forgotten() {
        let mut t = HeroTracker::default();
        t.observe(0, &[pulse(1, true, 0, None)]);
        let act = t.observe(5, &[pulse(1, true, 1, Some((Context::Reading, true)))]);
        assert_eq!(act.happening, None);
        t.observe(6, &[]);
        assert!(t.seen.is_empty());
    }
}
