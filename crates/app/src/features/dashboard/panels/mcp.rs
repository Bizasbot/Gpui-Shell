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

/// A small text button.
fn small_button(id: impl Into<ElementId>, label: &'static str, disabled: bool) -> Stateful<Div> {
    div()
        .id(id)
        .flex_shrink_0()
        .px_1p5()
        .rounded_md()
        .border_1()
        .border_color(ui::border())
        .text_size(rems(10. / 16.))
        .when(disabled, |d| {
            d.text_color(ui::faint())
                .cursor(CursorStyle::OperationNotAllowed)
        })
        .when(!disabled, |d| {
            d.text_color(ui::fg())
                .cursor_pointer()
                .tab_stop(true)
                .hover(|d| d.bg(ui::surface_hover()))
                .focus_visible(|d| d.border_color(ui::fg()))
        })
        .child(label)
}

/// One server's row.
fn server_row(
    index: usize,
    def: &Def,
    probe: Option<&Probe>,
    going: bool,
    cx: &mut Context<DashboardDock>,
) -> Stateful<Div> {
    let name = def.name.clone();
    let dot_color = if going {
        ui::warning()
    } else {
        probe.map_or(ui::faint(), |p| health_color(p.health))
    };
    let dot = div()
        .flex_shrink_0()
        .size(px(6.))
        .rounded_full()
        .bg(dot_color);
    let dot = if going {
        ui::pulse(dot).into_any_element()
    } else {
        dot.into_any_element()
    };
    let status: AnyElement = match (going, probe) {
        (true, _) => div()
            .text_color(ui::warning())
            .child("conectando")
            .into_any_element(),
        (false, Some(p)) if p.health == Health::Auth => {
            small_button(("mcp-login", index), "iniciar sesión", false)
                .text_color(ui::warning())
                .border_color(ui::warning().opacity(0.5))
                .on_click({
                    let name = name.clone();
                    cx.listener(move |dock, _, _, cx| dock.panels.mcp.login(&name, cx))
                })
                .into_any_element()
        }
        (false, Some(p)) => div()
            .truncate()
            .text_color(if p.health == Health::Ok {
                ui::muted()
            } else {
                health_color(p.health)
            })
            .child(probe_text(p))
            .into_any_element(),
        (false, None) => div()
            .text_color(ui::faint())
            .child("sin probar")
            .into_any_element(),
    };
    let error: Option<SharedString> = probe
        .and_then(|p| p.error.clone())
        .filter(|_| !going)
        .map(Into::into);
    h_flex()
        .id(("mcp-row", index))
        .items_center()
        .gap_2()
        .px_1()
        .rounded_sm()
        .text_size(rems(11. / 16.))
        .hover(|d| d.bg(ui::surface_hover()))
        .when_some(error, |d, error| {
            d.tooltip(move |window, cx| ui::tooltip(error.clone()).build(window, cx))
        })
        .child(dot)
        .child(
            div()
                .min_w_0()
                .flex_1()
                .truncate()
                .text_color(ui::fg())
                .child(name.clone()),
        )
        .child(div().min_w_0().flex_shrink(1.).child(status))
        .child(
            small_button(("mcp-one", index), "↻", going)
                .tooltip({
                    let tip: SharedString = format!("Probar {name}").into();
                    move |window, cx| ui::tooltip(tip.clone()).build(window, cx)
                })
                .when(!going, |d| {
                    let name = name.clone();
                    d.on_click(cx.listener(move |dock, _, _, cx| {
                        dock.panels.mcp.connect(Some(&name), cx);
                    }))
                }),
        )
}

/// The panel's body.
pub fn render(state: &mut State, ctx: &PanelCtx, cx: &mut Context<DashboardDock>) -> AnyElement {
    if let Some(rail) = ctx.rail {
        state.sync(&rail.folder, cx);
    }
    if state.loaded_at.is_none() {
        return super::placeholder();
    }
    if state.defs.is_empty() {
        return div()
            .text_xs()
            .text_color(ui::muted())
            .child("sin servidores MCP configurados")
            .into_any_element();
    }

    let busy = state.busy();
    let probed: Vec<&Probe> = state
        .defs
        .iter()
        .filter_map(|d| state.results.get(&d.name))
        .collect();
    let summary = if probed.is_empty() {
        format!("{} configurados · sin probar", state.defs.len())
    } else {
        match state.total_ms {
            Some(ms) => format!("{} · {}", probe_summary(&probed), fmt_ms(Some(ms))),
            None => probe_summary(&probed),
        }
    };
    let auto = state.auto == Some(true);
    let handle = cx.entity().downgrade();
    let on_flip: OnPick<bool> = Rc::new(move |on, _, cx| {
        let _ = handle.update(cx, |dock, cx| dock.panels.mcp.set_auto(on, cx));
    });

    let head = h_flex()
        .items_center()
        .gap_2()
        .flex_wrap()
        .child(
            small_button(
                "mcp-all",
                if busy {
                    "conectando…"
                } else {
                    "↻ Conectar todos"
                },
                busy,
            )
            .when(!busy, |d| {
                d.on_click(cx.listener(|dock, _, _, cx| dock.panels.mcp.connect(None, cx)))
            }),
        )
        .child(
            div()
                .min_w_0()
                .text_size(rems(10.5 / 16.))
                .text_color(ui::muted())
                .child(summary),
        );

    let rows = v_flex().children(state.defs.iter().enumerate().map(|(i, def)| {
        server_row(
            i,
            def,
            state.results.get(&def.name),
            state.running.contains(&def.name),
            cx,
        )
    }));

    let note = |text: String, color: Hsla| {
        div()
            .text_size(rems(10. / 16.))
            .text_color(color)
            .child(text)
    };
    let url = state.login_url.clone();

    v_flex()
        .gap_1p5()
        .child(head)
        .child(rows)
        .when(!state.error.is_empty(), |d| {
            d.child(note(state.error.clone(), ui::danger()))
        })
        .when(!state.hint.is_empty(), |d| {
            d.child(note(state.hint.clone(), ui::warning()))
        })
        .when_some(url, |d, url| {
            d.child(
                div()
                    .id("mcp-login-url")
                    .text_size(rems(10. / 16.))
                    .text_color(ui::info())
                    .cursor_pointer()
                    .tab_stop(true)
                    .hover(|d| d.underline())
                    .tooltip(|window, cx| {
                        ui::tooltip("Abre la página de inicio de sesión").build(window, cx)
                    })
                    .on_click(move |_, _, cx| cx.open_url(&url))
                    .child("abrir la página de inicio de sesión"),
            )
        })
        .child(
            h_flex()
                .items_center()
                .gap_2()
                .text_size(rems(10.5 / 16.))
                .text_color(ui::muted())
                .child(widgets::switch("mcp-auto", auto, false, on_flip))
                .child("conectar al iniciar, todos a la vez"),
        )
        .child(note(
            "cada servidor se abre en un proceso aparte: no toca tu sesión de Gentle Shell"
                .to_string(),
            ui::faint(),
        ))
        .into_any_element()
}
