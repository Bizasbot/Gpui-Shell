//! MEMORIA panel (S4, S5): engram's saved count, projects and recent
//! observations, as Gentleman Terminal's `memorypop.ts` draws them. The
//! counts come from the cached rail reading; the project list and the recent
//! observations come from `engram projects list` / `engram context --all`,
//! read on a background thread (never in render) and reused for a minute.
//! The panel has no input: it only reads.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gentle_core::rail_data::memory::{self, MemOverview, MemRecent, top_projects, total_sessions};
use gentle_core::rail_data::meter::bar_pct;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;

use super::PanelCtx;
use crate::features::dashboard::DashboardDock;
use crate::features::dashboard::widgets::{meter, section_header, stat_card};
use crate::shared::ui;

/// How long one engram read is reused.
const TTL: Duration = Duration::from_secs(60);
/// Per `engram` call; the panel shows "leyendo engram…" meanwhile.
const CALL_TIMEOUT: Duration = Duration::from_secs(6);
/// Rows of POR PROYECTO and RECIENTES.
const TOP_PROJECTS: usize = 5;
const RECENT_ROWS: usize = 4;
/// Cells of the observations bar.
const BAR_CELLS: usize = 10;

/// What this panel remembers between frames (held by the dock).
#[derive(Default)]
pub struct State {
    overview: Option<MemOverview>,
    error: Option<String>,
    loading: bool,
    read_at: Option<Instant>,
}

impl State {
    fn stale(&self) -> bool {
        !self.loading && self.read_at.is_none_or(|at| at.elapsed() >= TTL)
    }
}

/// How to launch `engram`: the PATH the agents get, then the folders Gentle AI
/// and Go install it to (same lookup as the rail's `engram stats`).
fn engram_path() -> PathBuf {
    let path_dirs: Vec<PathBuf> = std::env::split_paths(&pi_rpc::child_path()).collect();
    let known = memory::known_tool_dirs(
        dirs::home_dir().as_deref(),
        dirs::data_local_dir().as_deref(),
    );
    memory::find_tool("engram", &path_dirs, &known, Path::exists, cfg!(windows))
}

fn engram(tool: &Path, args: &[&str]) -> Option<String> {
    let mut command = pi_rpc::command(tool);
    command.args(args).env("NO_COLOR", "1");
    let (ok, out) = pi_rpc::output_within(&mut command, CALL_TIMEOUT)?;
    ok.then_some(out)
}

/// Projects and recent observations. Blocking: call from a background
/// thread. An error only when engram answered neither question.
fn read_overview() -> Result<MemOverview, String> {
    let tool = engram_path();
    let projects = engram(&tool, &["projects", "list"]);
    let context = engram(&tool, &["context", "--all"]);
    if projects.is_none() && context.is_none() {
        return Err("engram no respondió: ¿está instalado y en el PATH?".to_string());
    }
    Ok(MemOverview {
        projects: projects
            .as_deref()
            .map(memory::parse_projects)
            .unwrap_or_default(),
        recent: context
            .as_deref()
            .map(memory::parse_recent)
            .unwrap_or_default(),
    })
}

/// Starts a read when the last one is older than [`TTL`].
fn refresh(state: &mut State, cx: &mut Context<DashboardDock>) {
    if !state.stale() {
        return;
    }
    state.loading = true;
    cx.spawn(async move |this, cx| {
        let result = cx
            .background_executor()
            .spawn(async move { read_overview() })
            .await;
        let _ = this.update(cx, |dock, cx| {
            let state = &mut dock.panels.memory;
            match result {
                Ok(overview) => {
                    state.overview = Some(overview);
                    state.error = None;
                }
                Err(e) => state.error = Some(e),
            }
            state.loading = false;
            state.read_at = Some(Instant::now());
            cx.notify();
        });
    })
    .detach();
}

fn sub_header(title: &str, hint: Option<&str>) -> Div {
    h_flex()
        .justify_between()
        .pt_1()
        .child(section_header(title.to_string()))
        .children(hint.map(|h| {
            div()
                .text_size(rems(10. / 16.))
                .text_color(ui::faint())
                .child(h.to_string())
        }))
}

fn project_row(name: &str, observations: u64, max: u64) -> Div {
    h_flex()
        .gap_2()
        .items_center()
        .text_size(rems(11. / 16.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_color(ui::fg())
                .child(name.to_string()),
        )
        .child(meter(
            bar_pct(observations as f64, max as f64) as f64,
            BAR_CELLS,
            true,
        ))
        .child(
            div()
                .w(rems(2.4))
                .flex_shrink_0()
                .text_right()
                .font_family(ui::mono())
                .text_color(ui::warning())
                .child(observations.to_string()),
        )
}

fn recent_row(r: &MemRecent) -> Div {
    // The kind is a small caption over the title, so the title gets the width.
    v_flex()
        .gap(px(1.))
        .py(px(2.))
        .text_size(rems(11. / 16.))
        .child(
            div()
                .truncate()
                .text_size(rems(9.5 / 16.))
                .text_color(ui::faint())
                .child(r.kind.to_uppercase()),
        )
        .child(
            div()
                .truncate()
                .text_color(ui::fg())
                .child(r.title.clone()),
        )
}

/// The footer line: what is happening or where the numbers come from.
fn note(state: &State) -> String {
    match (&state.error, state.overview.is_some(), state.loading) {
        (Some(e), _, _) => format!("no se pudo leer engram: {e}"),
        (None, false, true) => "leyendo engram…".to_string(),
        (None, true, _) => "fuente: engram".to_string(),
        (None, false, false) => "sin datos de engram".to_string(),
    }
}

/// The panel's body.
pub fn render(state: &mut State, ctx: &PanelCtx, cx: &mut Context<DashboardDock>) -> AnyElement {
    refresh(state, cx);
    let saved = ctx.rail.and_then(|r| r.memory.as_ref());
    let overview = state.overview.as_ref();
    let accent = ui::fg();

    let cards = h_flex()
        .gap_1p5()
        .child(stat_card(
            "GUARDADAS",
            saved.map_or("—".to_string(), |m| m.observations.to_string()),
            Some("observaciones".into()),
            accent,
        ))
        .child(stat_card(
            "PROYECTOS",
            overview.map_or("—".to_string(), |o| o.projects.len().to_string()),
            Some(
                overview
                    .map_or("sin datos".to_string(), |o| {
                        format!("{} sesiones", total_sessions(&o.projects))
                    })
                    .into(),
            ),
            accent,
        ));

    let mut body = v_flex().gap_1().child(
        div()
            .text_size(rems(10.5 / 16.))
            .text_color(ui::muted())
            .child(format!(
                "engram · {}",
                if saved.is_some() {
                    "conectado"
                } else {
                    "sin conexión"
                }
            )),
    );
    body = body.child(cards);

    if let Some(o) = overview {
        let top = top_projects(&o.projects, TOP_PROJECTS);
        let max = top.iter().map(|p| p.observations).max().unwrap_or(1).max(1);
        body = body
            .child(sub_header("POR PROYECTO", Some("observaciones")))
            .child(
                v_flex().gap(px(2.)).children(
                    top.iter()
                        .map(|p| project_row(&p.name, p.observations, max)),
                ),
            );
        if !o.recent.is_empty() {
            body = body.child(sub_header("RECIENTES", None)).child(
                v_flex()
                    .gap(px(2.))
                    .children(o.recent.iter().take(RECENT_ROWS).map(recent_row)),
            );
        }
    }

    let failed = state.error.is_some();
    body.child(
        div()
            .pt_1()
            .text_size(rems(10. / 16.))
            .text_color(if failed { ui::warning() } else { ui::faint() })
            .child(note(state)),
    )
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{Duration, Instant, MemOverview, State, TTL, note};

    #[test]
    fn the_note_says_what_the_panel_is_doing() {
        let mut state = State::default();
        assert_eq!(note(&state), "sin datos de engram");
        state.loading = true;
        assert_eq!(note(&state), "leyendo engram…");
        state.overview = Some(MemOverview::default());
        assert_eq!(note(&state), "fuente: engram");
        state.error = Some("boom".into());
        assert_eq!(note(&state), "no se pudo leer engram: boom");
    }

    #[test]
    fn a_read_is_due_when_never_made_or_older_than_a_minute_and_never_twice_at_once() {
        let mut state = State::default();
        assert!(state.stale());
        state.loading = true;
        assert!(!state.stale());
        state.loading = false;
        state.read_at = Some(Instant::now());
        assert!(!state.stale());
        state.read_at = Instant::now().checked_sub(TTL + Duration::from_secs(1));
        assert!(state.stale());
    }
}
