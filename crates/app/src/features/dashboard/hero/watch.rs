//! The sessions the banner watches: every open window's agent. Their pulses
//! are read from the transcript only when the session changed, and at most a
//! few times a second, so a long conversation never costs a scan per frame.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use gentle_core::hero_activity::SessionPulse;
use gpui_kit::*;

use super::HeroView;
use crate::features::session::SessionView;

/// A session's pulse is re-read no more often than this.
const REREAD: Duration = Duration::from_millis(200);

struct Watched {
    session: WeakEntity<SessionView>,
    pulse: Option<SessionPulse>,
    read_at: Option<Instant>,
    dirty: bool,
    _observe: Subscription,
}

#[derive(Default)]
pub struct Watch {
    sessions: HashMap<EntityId, Watched>,
}

impl Watch {
    /// Watches exactly `sessions`. `true` when who is watched changed.
    pub fn set(&mut self, sessions: &[Entity<SessionView>], cx: &mut Context<HeroView>) -> bool {
        let same = sessions.len() == self.sessions.len()
            && sessions
                .iter()
                .all(|s| self.sessions.contains_key(&s.entity_id()));
        if same {
            return false;
        }
        self.sessions
            .retain(|id, _| sessions.iter().any(|s| s.entity_id() == *id));
        for session in sessions {
            let id = session.entity_id();
            if self.sessions.contains_key(&id) {
                continue;
            }
            let observe = cx.observe(session, move |this, _, cx| {
                if let Some(w) = this.watch.sessions.get_mut(&id) {
                    w.dirty = true;
                }
                // The frames pick the change up; only a still banner has none.
                if cx.reduce_motion() {
                    cx.notify();
                }
            });
            self.sessions.insert(
                id,
                Watched {
                    session: session.downgrade(),
                    pulse: None,
                    read_at: None,
                    dirty: true,
                    _observe: observe,
                },
            );
        }
        true
    }

    /// The latest pulse of every watched session, re-reading the ones that
    /// changed.
    pub fn pulses(&mut self, cx: &App) -> Vec<SessionPulse> {
        let now = Instant::now();
        let mut out = Vec::with_capacity(self.sessions.len());
        for (id, w) in &mut self.sessions {
            let due = w.read_at.is_none_or(|at| now.duration_since(at) >= REREAD);
            if (w.dirty || w.pulse.is_none())
                && due
                && let Some(session) = w.session.upgrade()
            {
                w.pulse = Some(session.read(cx).hero_pulse(id.as_u64()));
                w.read_at = Some(now);
                w.dirty = false;
            }
            out.extend(w.pulse.clone());
        }
        out.sort_by_key(|p| p.id);
        out
    }
}
