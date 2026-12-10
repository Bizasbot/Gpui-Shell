//! Live pieces of the cards: the mm:ss clocks of running work, the orb that
//! marks it and the soft pulse of the current row. Time keeping is plain
//! code with tests; the elements only show it.

use std::time::{Duration, Instant};

use gpui_kit::component::h_flex;
use gpui_kit::*;

use crate::shared::ui;

/// `mm:ss`, or `h:mm:ss` from the first hour.
pub fn clock(ms: u64) -> String {
    let secs = ms / 1000;
    let (h, m, s) = (secs / 3600, secs % 3600 / 60, secs % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

/// A task or helper status that means work is going on right now.
pub fn is_running(status: &str) -> bool {
    matches!(status, "in_progress" | "running" | "working")
}

/// How long the same value has been reported: the ODD phase has no start
/// time in the feed, so the dock times it from the render that first saw it.
#[derive(Debug, Default)]
pub struct Since {
    key: Option<String>,
    at: Option<Instant>,
}

impl Since {
    /// Time since `key` first showed up at `now`; `None` while there is none.
    /// A different key starts over.
    pub fn observe(&mut self, key: Option<&str>, now: Instant) -> Option<Duration> {
        let Some(key) = key else {
            *self = Self::default();
            return None;
        };
        if self.key.as_deref() != Some(key) {
            self.key = Some(key.to_string());
            self.at = Some(now);
        }
        self.at.map(|at| now.saturating_duration_since(at))
    }
}

/// The mark of running work: a turning loader, or a still dot with reduced
/// motion.
pub fn orb(color: Hsla, reduce_motion: bool) -> AnyElement {
    if reduce_motion {
        return div()
            .flex_shrink_0()
            .size(px(6.))
            .rounded_full()
            .bg(color)
            .into_any_element();
    }
    ui::spinner(gpui_kit::component::Size::XSmall, color).into_any_element()
}

/// A mm:ss clock that keeps counting while it is on screen.
pub fn live_clock(ms: u64) -> AnyElement {
    h_flex()
        .flex_shrink_0()
        .text_color(ui::muted())
        .child(clock(ms))
        .child(ui::each_second())
        .into_any_element()
}

/// The current row's background: a faint wash of `accent` that breathes
/// (steady with reduced motion).
pub fn current_wash(row: Stateful<Div>, accent: Hsla, reduce_motion: bool) -> AnyElement {
    if reduce_motion {
        return row.bg(accent.opacity(0.09)).into_any_element();
    }
    row.with_animation(
        "dash-cur-wash",
        Animation::new(Duration::from_millis(2400))
            .repeat()
            .with_easing(pulsating_between(0., 1.)),
        move |row, t| row.bg(accent.opacity(0.04 + 0.1 * t)),
    )
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{Since, clock, is_running};
    use std::time::{Duration, Instant};

    #[test]
    fn clock_reads_minutes_then_hours() {
        assert_eq!(clock(0), "00:00");
        assert_eq!(clock(59_999), "00:59");
        assert_eq!(clock(61_000), "01:01");
        assert_eq!(clock(3_599_000), "59:59");
        assert_eq!(clock(3_600_000), "1:00:00");
        assert_eq!(clock(3_725_000), "1:02:05");
    }

    #[test]
    fn only_working_statuses_are_running() {
        for s in ["in_progress", "running", "working"] {
            assert!(is_running(s), "{s}");
        }
        for s in ["pending", "done", "blocked", "queued", ""] {
            assert!(!is_running(s), "{s}");
        }
    }

    #[test]
    fn since_times_a_value_and_restarts_on_change() {
        let t0 = Instant::now();
        let mut since = Since::default();
        assert_eq!(since.observe(None, t0), None);
        assert_eq!(since.observe(Some("plan"), t0), Some(Duration::ZERO));
        assert_eq!(
            since.observe(Some("plan"), t0 + Duration::from_secs(5)),
            Some(Duration::from_secs(5))
        );
        // Another phase restarts the count; none at all forgets it.
        let t1 = t0 + Duration::from_secs(9);
        assert_eq!(since.observe(Some("build"), t1), Some(Duration::ZERO));
        assert_eq!(since.observe(None, t1), None);
        assert_eq!(
            since.observe(Some("build"), t1 + Duration::from_secs(2)),
            Some(Duration::ZERO)
        );
    }
}
