//! What the SKILLS panel shows: the rows with their reads, the filters with
//! their counts, the fixed order and the small texts, as Gentleman
//! Terminal's `skills.rs` (`apply_usage`), `skillspop.ts` and `usagepop.ts`
//! (`skillsPanel`) do. Pure: the panel does the file work.

use std::collections::HashMap;

use super::scope::Scope;
use crate::rail_data::meter::bar_pct;
pub use crate::rail_data::skill_usage::USED_WINDOW_SECS;

/// A row is highlighted while its skill was read less than this long ago.
pub const LIVE_SECS: u64 = 600;

/// Cells of a row's usage bar.
pub const USAGE_CELLS: usize = 14;

/// One installed skill as the panel lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillRow {
    pub name: String,
    /// From the `SKILL.md` frontmatter; empty when it has none.
    pub description: String,
    /// Slash-separated path of the `SKILL.md`.
    pub path: String,
    /// Reads of the `SKILL.md` found in the session logs.
    pub uses: u64,
    /// Epoch seconds of the latest read, when there is a timestamp.
    pub last_used: Option<u64>,
    /// Switched off for the whole terminal.
    pub off_terminal: bool,
    /// Switched off in the active project (the effective state there).
    pub off_project: bool,
}

/// Fixed order: most reads first, then latest read, then name.
pub fn rank(rows: &mut [SkillRow]) {
    rows.sort_by(|a, b| {
        b.uses
            .cmp(&a.uses)
            .then(b.last_used.cmp(&a.last_used))
            .then(a.name.cmp(&b.name))
    });
}

/// Fills `uses` and `last_used` from [`crate::rail_data::skill_usage::totals`].
pub fn apply_usage(rows: &mut [SkillRow], totals: &HashMap<String, (u64, u64)>) {
    for r in rows {
        let (uses, last) = totals
            .get(&crate::rail_data::skills::normalize_key(&r.path))
            .copied()
            .unwrap_or((0, 0));
        r.uses = uses;
        r.last_used = (uses > 0 && last > 0).then_some(last);
    }
}

/// Read within the last seven days.
pub fn is_used(r: &SkillRow, now: u64) -> bool {
    r.last_used
        .is_some_and(|t| now.saturating_sub(t) < USED_WINDOW_SECS)
}

/// Read less than [`LIVE_SECS`] ago.
pub fn is_live(last_used: Option<u64>, now: u64) -> bool {
    last_used.is_some_and(|t| now.saturating_sub(t) < LIVE_SECS)
}

/// The skill's switch as the settings have it, in `scope`.
pub fn on_in(r: &SkillRow, scope: Scope) -> bool {
    !match scope {
        Scope::Terminal => r.off_terminal,
        Scope::Project => r.off_project,
    }
}

/// ◆: the project overrides the terminal for this skill. `on` gives the
/// switch state in a scope (it may include a change not saved yet).
pub fn differs(r: &SkillRow, on: &dyn Fn(&SkillRow, Scope) -> bool) -> bool {
    on(r, Scope::Terminal) != on(r, Scope::Project)
}

/// The panel's filter tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SkillFilter {
    All,
    On,
    Off,
    Used,
}

impl SkillFilter {
    pub const ALL: [SkillFilter; 4] = [Self::All, Self::On, Self::Off, Self::Used];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "todas",
            Self::On => "activas",
            Self::Off => "inactivas",
            Self::Used => "usadas",
        }
    }

    /// Whether a row belongs to this tab; `on` is its switch in the current
    /// scope.
    pub fn matches(self, r: &SkillRow, on: bool, now: u64) -> bool {
        match self {
            Self::All => true,
            Self::On => on,
            Self::Off => !on,
            Self::Used => is_used(r, now),
        }
    }
}

/// How many rows a tab holds.
pub fn count(f: SkillFilter, rows: &[SkillRow], on: &dyn Fn(&SkillRow) -> bool, now: u64) -> usize {
    rows.iter().filter(|r| f.matches(r, on(r), now)).count()
}

/// `hace 5 min`, `hace 2 h`, `hace 3 d`; `—` without a time.
pub fn ago_text(now: u64, ts: Option<u64>) -> String {
    let Some(ts) = ts else {
        return "—".into();
    };
    let d = now.saturating_sub(ts);
    match d {
        0..60 => "ahora".into(),
        60..3600 => format!("hace {} min", d / 60),
        3600..86_400 => format!("hace {} h", d / 3600),
        _ => format!("hace {} d", d / 86_400),
    }
}

/// Reads of the most used skill (at least 1, so the bars never divide by 0).
pub fn max_uses(rows: &[SkillRow]) -> u64 {
    rows.iter().map(|r| r.uses).max().unwrap_or(0).max(1)
}

/// Fill of a row's usage bar, 0..=100, scaled to the most used skill.
pub fn usage_percent(uses: u64, max: u64) -> u32 {
    bar_pct(uses as f64, max as f64)
}

/// Header line of the panel.
pub fn summary(installed: usize, on: usize, used: usize) -> String {
    format!("{installed} instaladas · {on} activas · {used} usadas (leídas en 7 días)")
}

/// `◆ n distintas en este proyecto`, empty when none differ.
pub fn differing_text(n: usize) -> String {
    match n {
        0 => String::new(),
        1 => "◆ 1 distinta en este proyecto".into(),
        n => format!("◆ {n} distintas en este proyecto"),
    }
}

#[cfg(test)]
mod tests;
