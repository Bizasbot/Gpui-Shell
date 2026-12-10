//! MCP panel (S4, S7, S8): every server Gentle Shell is configured with, a
//! "↻ Conectar todos" that opens them all at once (one process each, killed
//! when they answer or time out), a ↻ per server, the real answer of each
//! (tools and latency, a login request or the error) and the "conectar al
//! iniciar" switch.
//!
//! The probing is [`gentle_core::rail_data::mcp`]'s; this file runs it on
//! background threads (render never waits), keeps the answers in [`State`]
//! and draws them. The SESSION card's mcp row reads the same state through
//! [`State::head_pieces`], so the row and the panel always agree.
//!
//! # What the dock (`session/dash.rs`) calls
//!
//! * [`State::sync`] with the session's folder, once per render, before the
//!   rows are built: it keeps the server list (a 60 s cache, read off the UI
//!   thread) and starts the "conectar al iniciar" connection when it is due.
//! * [`State::head_pieces`] for the mcp row's pieces; `None` until the list
//!   is known (keep the "N configurados" fallback then).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gentle_core::rail_data::mcp::defs::{Def, Env, Health, Probe, load_defs};
use gentle_core::rail_data::mcp::login::{self, LOGIN_LIMIT};
use gentle_core::rail_data::mcp::probe::{probe_all, probe_one};
use gentle_core::rail_data::mcp::view::{
    HeadView, Pip, Tone, auto_connect_due, auto_connect_json, fmt_ms, head_view, login_done,
    login_hint, parse_auto_connect, probe_summary, probe_text,
};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::PanelCtx;
use crate::features::dashboard::widgets::{self, OnPick};
use crate::features::dashboard::{DashboardDock, rail_card};
use crate::shared::{data_dir, ui};

/// How long a reading of the server list is reused.
const TTL: Duration = Duration::from_secs(60);
/// After "iniciar sesión": how often the server is asked again, and how
/// many times (3 minutes).
const WATCH_EVERY: Duration = Duration::from_secs(5);
const WATCH_TIMES: u32 = 36;
/// Pips the SESSION row draws before the count says the rest.
#[allow(
    dead_code,
    reason = "the SESSION row (dash.rs) calls this once T2d wires it"
)]
const MAX_PIPS: usize = 12;

/// File (in the app's data folder) that keeps the "conectar al iniciar"
/// switch; the app's own, never Gentle Shell's.
const AUTO_FILE: &str = "mcp-panel.json";

/// What this panel remembers between frames (held by the dock).
#[derive(Default)]
pub struct State {
    /// The folder the list and the answers are for.
    folder: Option<PathBuf>,
    /// Bumped whenever the folder changes: late answers for the old one are
    /// dropped.
    generation: u64,
    defs: Vec<Def>,
    loaded_at: Option<Instant>,
    loading: bool,
    results: HashMap<String, Probe>,
    running: HashSet<String>,
    /// Wall-clock milliseconds of the last "Conectar todos".
    total_ms: Option<u64>,
    error: String,
    hint: String,
    /// The sign-in page the login printed, to open by hand.
    login_url: Option<String>,
    /// The saved switch; unknown until the first reading.
    auto: Option<bool>,
    /// Server lists already connected on start this run.
    auto_done: HashSet<String>,
    /// Servers whose login is being watched.
    watching: HashSet<String>,
}

/// What a background probe tells the panel.
enum Msg {
    One(Probe),
    Done { total_ms: u64, names: Vec<String> },
}

fn auto_path() -> Option<PathBuf> {
    data_dir::app().map(|dir| dir.join(AUTO_FILE))
}

fn read_auto() -> bool {
    auto_path()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .is_some_and(|text| parse_auto_connect(&text))
}

fn write_auto(on: bool) {
    if let Some(path) = auto_path() {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(path, auto_connect_json(on));
    }
}

/// Where and how the servers start for `folder`.
fn env_for(folder: Option<PathBuf>) -> Env {
    Env {
        agent: pi_rpc::resolve_homes().agent,
        project: folder,
        path: Some(pi_rpc::child_path()),
    }
}

#[allow(
    dead_code,
    reason = "the SESSION row (dash.rs) calls this once T2d wires it"
)]
fn tone_color(tone: Tone) -> Hsla {
    match tone {
        Tone::Dim => ui::muted(),
        Tone::Green => ui::success(),
        Tone::Yellow => ui::warning(),
        Tone::Red => ui::danger(),
    }
}

fn health_color(health: Health) -> Hsla {
    match health {
        Health::Ok => ui::success(),
        Health::Auth => ui::warning(),
        Health::Failed => ui::danger(),
    }
}

impl State {
    fn names(&self) -> Vec<String> {
        self.defs.iter().map(|d| d.name.clone()).collect()
    }

    fn busy(&self) -> bool {
        self.defs.iter().any(|d| self.running.contains(&d.name))
    }

    /// Keeps the server list of `folder` (see the module docs). Cheap
    /// enough to call on every render.
    pub fn sync(&mut self, folder: &Path, cx: &mut Context<DashboardDock>) {
        if self.folder.as_deref() != Some(folder) {
            *self = State {
                folder: Some(folder.to_path_buf()),
                generation: self.generation + 1,
                auto: self.auto,
                ..State::default()
            };
        }
        let stale = self.loaded_at.is_none_or(|at| at.elapsed() >= TTL);
        if !stale || self.loading {
            return;
        }
        self.loading = true;
        let generation = self.generation;
        let folder = folder.to_path_buf();
        cx.spawn(async move |this, cx| {
            let (defs, auto) = cx
                .background_spawn(async move {
                    let agent = pi_rpc::resolve_homes().agent;
                    (load_defs(&folder, &agent), read_auto())
                })
                .await;
            let _ = this.update(cx, |dock, cx| {
                dock.panels.mcp.loaded(generation, defs, auto, cx);
            });
        })
        .detach();
    }

    fn loaded(
        &mut self,
        generation: u64,
        defs: Vec<Def>,
        auto: bool,
        cx: &mut Context<DashboardDock>,
    ) {
        if generation != self.generation {
            return;
        }
        self.loading = false;
        self.loaded_at = Some(Instant::now());
        self.defs = defs;
        let names: HashSet<&str> = self.defs.iter().map(|d| d.name.as_str()).collect();
        self.results.retain(|name, _| names.contains(name.as_str()));
        self.auto.get_or_insert(auto);
        self.connect_on_start(cx);
        cx.notify();
    }

    /// Connects the folder's servers all at once the first time its list
    /// shows up with the switch on.
    fn connect_on_start(&mut self, cx: &mut Context<DashboardDock>) {
        let names = self.names();
        if let Some(key) = auto_connect_due(
            self.auto == Some(true),
            &names,
            &self.auto_done,
            &self.running,
        ) {
            self.auto_done.insert(key);
            self.connect(None, cx);
        }
    }

    /// Probes every server (or only `only`) in parallel on background
    /// threads; each answer shows up the moment it is in.
    pub fn connect(&mut self, only: Option<&str>, cx: &mut Context<DashboardDock>) {
        let targets: Vec<Def> = self
            .defs
            .iter()
            .filter(|d| only.is_none_or(|n| d.name == n))
            .cloned()
            .collect();
        if targets.is_empty() || targets.iter().any(|d| self.running.contains(&d.name)) {
            return;
        }
        self.running.extend(targets.iter().map(|d| d.name.clone()));
        self.error.clear();
        let all = only.is_none();
        let generation = self.generation;
        let folder = self.folder.clone();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let (tx, rx) = async_channel::unbounded::<Msg>();
            let names: Vec<String> = targets.iter().map(|d| d.name.clone()).collect();
            let task = cx.background_spawn(async move {
                let env = env_for(folder);
                let total_ms = probe_all(&targets, &env, |probe| {
                    let _ = tx.send_blocking(Msg::One(probe));
                });
                let _ = tx.send_blocking(Msg::Done { total_ms, names });
            });
            while let Ok(msg) = rx.recv().await {
                let done = matches!(msg, Msg::Done { .. });
                let alive = this
                    .update(cx, |dock, cx| {
                        dock.panels.mcp.received(generation, all, msg, cx);
                    })
                    .is_ok();
                if done || !alive {
                    break;
                }
            }
            task.await;
        })
        .detach();
    }

    fn received(&mut self, generation: u64, all: bool, msg: Msg, cx: &mut Context<DashboardDock>) {
        if generation != self.generation {
            return;
        }
        match msg {
            Msg::One(probe) => {
                self.running.remove(&probe.name);
                self.results.insert(probe.name.clone(), probe);
            }
            Msg::Done { total_ms, names } => {
                for name in &names {
                    self.running.remove(name);
                }
                if all {
                    self.total_ms = Some(total_ms);
                }
            }
        }
        cx.notify();
    }

    /// "iniciar sesión" on `name`: starts the provider's login in the
    /// background (best effort) and watches the server until it stops
    /// asking for one.
    fn login(&mut self, name: &str, cx: &mut Context<DashboardDock>) {
        let provider = self.results.get(name).and_then(|p| p.provider.clone());
        self.error.clear();
        self.login_url = None;
        self.hint = login_hint(name, provider.as_deref());
        cx.notify();
        let Some(provider) = provider else {
            return;
        };
        let Some(folder) = self.folder.clone() else {
            return;
        };
        let name = name.to_string();
        let generation = self.generation;
        let (tx, rx) = async_channel::unbounded::<String>();
        cx.spawn(async move |this, cx| {
            let started = cx
                .background_spawn(async move {
                    let spec = pi_rpc::resolve_backend(&folder).map_err(|e| e.to_string())?;
                    let command = spec.launcher_command(["auth", "login", provider.as_str()]);
                    login::run(command, LOGIN_LIMIT, move |url| {
                        let _ = tx.send_blocking(url);
                    })
                })
                .await;
            match started {
                Err(error) => {
                    let _ = this.update(cx, |dock, cx| {
                        let state = &mut dock.panels.mcp;
                        if state.generation == generation {
                            state.hint.clear();
                            state.error = format!("No se pudo iniciar el acceso: {error}");
                            cx.notify();
                        }
                    });
                }
                Ok(()) => {
                    let watching = this
                        .update(cx, |dock, cx| {
                            dock.panels.mcp.watch(&name, cx);
                        })
                        .is_ok();
                    // The first address the login prints, for the user to
                    // open if the browser did not.
                    if watching && let Ok(url) = rx.recv().await {
                        let _ = this.update(cx, |dock, cx| {
                            if dock.panels.mcp.generation == generation {
                                dock.panels.mcp.login_url = Some(url);
                                cx.notify();
                            }
                        });
                    }
                }
            }
        })
        .detach();
    }

    /// After a login starts, asks the server again every 5 s until it stops
    /// asking for one (3 minutes at most).
    fn watch(&mut self, name: &str, cx: &mut Context<DashboardDock>) {
        let Some(def) = self.defs.iter().find(|d| d.name == name).cloned() else {
            return;
        };
        if !self.watching.insert(name.to_string()) {
            return;
        }
        let generation = self.generation;
        let folder = self.folder.clone();
        cx.spawn(async move |this, cx| {
            for _ in 0..WATCH_TIMES {
                cx.background_executor().timer(WATCH_EVERY).await;
                let (def, env) = (def.clone(), env_for(folder.clone()));
                let probe = cx
                    .background_spawn(async move { probe_one(&def, &env) })
                    .await;
                let Ok(keep_going) = this.update(cx, |dock, cx| {
                    let state = &mut dock.panels.mcp;
                    if state.generation != generation {
                        return false;
                    }
                    let health = probe.health;
                    if health == Health::Ok {
                        state.hint = login_done(&probe.name);
                        state.login_url = None;
                    }
                    state.results.insert(probe.name.clone(), probe);
                    cx.notify();
                    health == Health::Auth
                }) else {
                    return;
                };
                if !keep_going {
                    break;
                }
            }
            let name = def.name.clone();
            let _ = this.update(cx, |dock, _| {
                if dock.panels.mcp.generation == generation {
                    dock.panels.mcp.watching.remove(&name);
                }
            });
        })
        .detach();
    }

    /// Flips and saves the "conectar al iniciar" switch.
    fn set_auto(&mut self, on: bool, cx: &mut Context<DashboardDock>) {
        self.auto = Some(on);
        cx.background_executor()
            .spawn(async move { write_auto(on) })
            .detach();
        self.connect_on_start(cx);
        cx.notify();
    }

    /// The pieces of the SESSION card's mcp row: a dot, "N/M conectados", a
    /// pip per server and the ⚡ button that connects them all. `None` until
    /// the server list is known.
    #[allow(
        dead_code,
        reason = "the SESSION row (dash.rs) calls this once T2d wires it"
    )]
    pub fn head_pieces(&self, handle: WeakEntity<DashboardDock>) -> Option<Vec<AnyElement>> {
        let names = self.names();
        if names.is_empty() {
            return None;
        }
        let view = head_view(&names, &self.results, &self.running);
        Some(head_elements(&view, handle))
    }
}

#[allow(
    dead_code,
    reason = "the SESSION row (dash.rs) calls this once T2d wires it"
)]
fn pip_color(pip: Pip) -> Hsla {
    match pip {
        Pip::Ok => ui::success(),
        Pip::Auth | Pip::Connecting => ui::warning(),
        Pip::Fail => ui::danger(),
        Pip::Unknown => ui::muted().opacity(0.5),
    }
}

#[allow(
    dead_code,
    reason = "the SESSION row (dash.rs) calls this once T2d wires it"
)]
fn head_elements(view: &HeadView, handle: WeakEntity<DashboardDock>) -> Vec<AnyElement> {
    let mut pieces = vec![
        rail_card::dot(tone_color(view.dot)),
        rail_card::text(view.text.clone()),
    ];
    if let Some(pips) = &view.pips {
        pieces.push(
            h_flex()
                .flex_shrink_0()
                .gap(px(3.))
                .children(pips.iter().take(MAX_PIPS).map(|pip| {
                    let dot = div().size(px(6.)).rounded_full().bg(pip_color(*pip));
                    if *pip == Pip::Connecting {
                        ui::pulse(dot).into_any_element()
                    } else {
                        dot.into_any_element()
                    }
                }))
                .into_any_element(),
        );
    }
    let busy = view.busy;
    pieces.push(
        div()
            .id("mcp-connect-all")
            .flex_shrink_0()
            .px_1()
            .rounded_sm()
            .text_color(if busy { ui::faint() } else { ui::warning() })
            .when(busy, |d| d.cursor(CursorStyle::OperationNotAllowed))
            .when(!busy, |d| {
                d.cursor_pointer()
                    .tab_stop(true)
                    .hover(|d| d.bg(ui::surface_hover()))
                    .focus_visible(|d| d.bg(ui::surface_hover()))
            })
            .tooltip(|window, cx| ui::tooltip("Conectar todos en paralelo").build(window, cx))
            // The row itself opens the panel: the button must not.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                if !busy {
                    let _ = handle.update(cx, |dock, cx| dock.panels.mcp.connect(None, cx));
                }
            })
            .child("⚡")
            .into_any_element(),
    );
    pieces
}

/// The panel's body (the list and its buttons come next).
pub fn render(state: &mut State, ctx: &PanelCtx, cx: &mut Context<DashboardDock>) -> AnyElement {
    if let Some(rail) = ctx.rail {
        state.sync(&rail.folder, cx);
    }
    super::placeholder()
}
