//! SKILLS panel (S7, S8): the installed skills with their reads, a scope
//! radio (terminal or project), filters with counts and a real on/off switch
//! per skill, as Gentleman Terminal's `skillspop.ts` and `usagepop.ts`
//! (`skillsPanel`) draw them. The switch edits Gentle Shell's own settings
//! files (`gentle_core::rail_data::skills::scope`), optimistically: it flips
//! at once and goes back, with an error line, when the write fails.
//!
//! Everything that touches disk (skills, settings, session logs) runs on a
//! background thread, never in render, and a reading is reused for a minute.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gentle_core::rail_data::skill_usage::{self, Hit};
use gentle_core::rail_data::skills::discover::{discover, project_of};
use gentle_core::rail_data::skills::scope::{self, Scope, effective_off_project};
use gentle_core::rail_data::skills::view::{
    self, SkillFilter, SkillRow, USAGE_CELLS, ago_text, differing_text, is_live, max_uses,
    usage_percent,
};
use gentle_core::rail_data::skills::{normalize_key, skill_dir, skill_roots};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use pi_rpc::file_cache::{FileCache, Stamp};
use serde_json::Value;

use super::PanelCtx;
use crate::features::dashboard::DashboardDock;
use crate::features::dashboard::widgets::{self, OnPick};
use crate::shared::ui;

/// How long one reading is reused.
const TTL: Duration = Duration::from_secs(60);
/// Rows visible before the list scrolls.
const VISIBLE_ROWS: f32 = 9.;
const ROW_REMS: f32 = 1.45;

/// What one reading found.
pub struct Report {
    pub rows: Vec<SkillRow>,
    /// The project of the tab's folder, when it has one.
    pub project: Option<PathBuf>,
    pub agent: PathBuf,
}

/// Reads per session log, valid while the log keeps its size and mtime.
static LOGS: FileCache<Arc<Vec<Hit>>> = FileCache::new(16_384);

/// A switch of one skill in one scope.
type Key = (Scope, String);

/// What this panel remembers between frames (held by the dock).
pub struct State {
    scope: Scope,
    filter: SkillFilter,
    report: Option<Report>,
    /// The folder the report was read for.
    folder: Option<PathBuf>,
    loading: bool,
    read_at: Option<Instant>,
    /// Switch states asked for and not yet in the settings read back.
    wanted: HashMap<Key, bool>,
    /// Switches being written right now.
    pending: HashSet<Key>,
    /// Finished writes: a reading that began before one is not final.
    writes: u64,
    /// Why the last switch failed.
    error: Option<String>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            scope: Scope::Terminal,
            filter: SkillFilter::All,
            report: None,
            folder: None,
            loading: false,
            read_at: None,
            wanted: HashMap::new(),
            pending: HashSet::new(),
            writes: 0,
            error: None,
        }
    }
}

impl State {
    fn stale(&self, folder: &Path) -> bool {
        !self.loading
            && (self.folder.as_deref() != Some(folder)
                || self.read_at.is_none_or(|at| at.elapsed() >= TTL))
    }

    fn has_project(&self) -> bool {
        self.report.as_ref().is_some_and(|r| r.project.is_some())
    }

    /// The scope the switches write: project only while there is one.
    fn scope(&self) -> Scope {
        if self.scope == Scope::Project && !self.has_project() {
            Scope::Terminal
        } else {
            self.scope
        }
    }

    /// A switch as shown: the asked-for state until the settings agree.
    fn on_in(&self, row: &SkillRow, scope: Scope) -> bool {
        self.wanted
            .get(&(scope, row.path.clone()))
            .copied()
            .unwrap_or_else(|| view::on_in(row, scope))
    }

    /// Takes a finished reading. Asked-for states are dropped once the
    /// settings are read back, except those still being written; a reading
    /// older than a write only schedules another one.
    fn finish_read(&mut self, report: Report, folder: PathBuf, started_at_write: u64) {
        self.report = Some(report);
        self.folder = Some(folder);
        self.loading = false;
        if started_at_write == self.writes {
            let pending = &self.pending;
            self.wanted.retain(|k, _| pending.contains(k));
            self.read_at = Some(Instant::now());
        } else {
            self.read_at = None;
        }
    }
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn read_json(path: &Path) -> Value {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(Value::Null)
}

/// Reads of every `SKILL.md` in the agent's session logs.
fn read_hits(agent: &Path) -> Vec<Arc<Vec<Hit>>> {
    let mut out = Vec::new();
    for project in std::fs::read_dir(agent.join("sessions"))
        .into_iter()
        .flatten()
        .flatten()
    {
        for file in std::fs::read_dir(project.path())
            .into_iter()
            .flatten()
            .flatten()
        {
            let path = file.path();
            if path.extension().is_none_or(|e| e != "jsonl") {
                continue;
            }
            let Some(stamp) = Stamp::of(&path) else {
                continue;
            };
            out.push(LOGS.get_or_insert_with(&path, stamp, || {
                let bytes = std::fs::read(&path).unwrap_or_default();
                let text = String::from_utf8_lossy(&bytes);
                Arc::new(text.lines().flat_map(skill_usage::scan_line).collect())
            }));
        }
    }
    out
}

/// Installed skills with their switches and reads. Blocking: call from a
/// background thread.
fn load(folder: &Path) -> Report {
    let agent = pi_rpc::resolve_homes().agent;
    let user = read_json(&agent.join("settings.json"));
    let project = project_of(folder, dirs::home_dir().as_deref());

    let mut rows: Vec<SkillRow> = Vec::new();
    for (root, _) in skill_roots(&user, &agent) {
        discover(&root, 0, &mut rows);
    }
    let mut seen = HashSet::new();
    rows.retain(|r| seen.insert(normalize_key(&r.path)));

    let (off_terminal, off_project) = scope::disabled_sets(&agent, project.as_deref());
    let project_settings = project.as_deref().map(scope::project_settings);
    for r in &mut rows {
        let dir = skill_dir(&r.path);
        let key = normalize_key(&dir);
        r.off_terminal = off_terminal.contains(&key);
        r.off_project = match &project_settings {
            Some(ps) => effective_off_project(
                &user,
                &agent,
                ps,
                &dir,
                r.off_terminal,
                off_project.contains(&key),
            ),
            None => r.off_terminal,
        };
    }

    let logs = read_hits(&agent);
    let totals = skill_usage::totals(logs.iter().flat_map(|l| l.iter()));
    view::apply_usage(&mut rows, &totals);
    view::rank(&mut rows);
    Report {
        rows,
        project,
        agent,
    }
}

/// Starts a reading when the last one is old or was for another folder.
fn refresh(state: &mut State, folder: &Path, cx: &mut Context<DashboardDock>) {
    if !state.stale(folder) {
        return;
    }
    state.loading = true;
    let started_at_write = state.writes;
    let folder = folder.to_path_buf();
    cx.spawn(async move |this, cx| {
        let at = folder.clone();
        let report = cx
            .background_executor()
            .spawn(async move { load(&at) })
            .await;
        let _ = this.update(cx, |dock, cx| {
            dock.panels
                .skills
                .finish_read(report, folder, started_at_write);
            cx.notify();
        });
    })
    .detach();
}

/// Asks for one switch: flips it at once and writes it in the background; a
/// failure puts it back and says why.
fn flip(
    handle: WeakEntity<DashboardDock>,
    cx: &mut App,
    path: String,
    name: String,
    scope: Scope,
    on: bool,
) {
    let key: Key = (scope, path.clone());
    let _ = handle.update(cx, |dock, cx| {
        let state = &mut dock.panels.skills;
        let Some(report) = state.report.as_ref() else {
            return;
        };
        if state.pending.contains(&key) {
            return;
        }
        let (agent, project) = (report.agent.clone(), report.project.clone());
        state.wanted.insert(key.clone(), on);
        state.pending.insert(key.clone());
        state.error = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { scope::apply(&agent, project.as_deref(), &path, scope, on) })
                .await;
            let _ = this.update(cx, |dock, cx| {
                let state = &mut dock.panels.skills;
                state.pending.remove(&key);
                match result {
                    Ok(()) => {
                        state.writes += 1;
                        state.read_at = None;
                    }
                    Err(e) => {
                        state.wanted.remove(&key);
                        state.error = Some(format!("No se pudo cambiar «{name}»: {e}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    });
}

/// The panel's body.
pub fn render(state: &mut State, ctx: &PanelCtx, cx: &mut Context<DashboardDock>) -> AnyElement {
    if let Some(rail) = ctx.rail {
        refresh(state, &rail.folder, cx);
    }
    super::placeholder()
}
