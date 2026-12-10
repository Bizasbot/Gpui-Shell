//! CONSUMO GLOBAL (S4): tokens and cost over every session, by period,
//! provider, token type, project and day, read from Gentle Shell's own
//! session logs (S5) and drawn as the rail's `usagePanel` does.
//!
//! The numbers come from [`gentle_core::rail_data::usage::report`]; this file
//! reads the logs on a background thread ([`Feed`], shared with the projects
//! panel and cached for a minute) and paints. What the user picks (period,
//! excluded providers) stays in [`State`], so it survives repaints and the
//! panel being closed.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gentle_core::rail_data::fmt_tokens;
use gentle_core::rail_data::meter::{bar_pct, meter_cells, spark_bars};
use gentle_core::rail_data::period::PeriodKey;
use gentle_core::rail_data::usage::report::{
    Detail, ProjectOrder, money, percent, session_note, sum_named, tokens_per_dollar, top_projects,
    total_cost,
};
use gentle_core::rail_data::usage::{self, FileUsage};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use pi_rpc::file_cache::{FileCache, Stamp};

use super::PanelCtx;
use crate::features::dashboard::DashboardDock;
use crate::features::dashboard::widgets::{self, OnPick};
use crate::shared::ui;

/// How long one reading of the logs is reused.
const TTL: Duration = Duration::from_secs(60);
/// Projects the global panel lists before "+N más".
const SHOWN_PROJECTS: usize = 5;

/// Provider accents of the rail; any other provider takes the ink color.
fn provider_color(name: &str) -> Hsla {
    match name.to_ascii_lowercase().as_str() {
        "anthropic" => rgb(0xFF4F9A).into(),
        "openai" => rgb(0xA6E3A1).into(),
        "google" => rgb(0xA9C7EE).into(),
        _ => ui::fg(),
    }
}

/// The token types of "TOKENS POR TIPO" and their colors.
const TOKEN_TYPES: [(&str, u32); 4] = [
    ("entrada", 0xA9C7EE),
    ("salida", 0xFF4F9A),
    ("caché leída", 0xC49BFF),
    ("caché escrita", 0xE0C27A),
];

/// What this panel remembers between frames.
#[derive(Default)]
pub struct State {
    period: PeriodKey,
    /// Providers the user left out of the sums.
    off: HashSet<String>,
    feed: Feed,
}

// ── reading the logs ───────────────────────────────────────────────────────

/// The panels' reading of the session logs: the cached report of the last
/// minute, and whether a new one is already being read.
#[derive(Default)]
pub struct Feed {
    data: Option<(Instant, Arc<Detail>)>,
    loading: bool,
}

impl Feed {
    /// The report to draw now (the previous one, even a stale one, while a
    /// new one is read off the UI thread); `None` before the first. Render
    /// never waits. `feed_of` finds this feed again on the dock.
    pub fn poll(
        &mut self,
        cx: &mut Context<DashboardDock>,
        feed_of: fn(&mut DashboardDock) -> &mut Feed,
    ) -> Option<Arc<Detail>> {
        let fresh = self.data.as_ref().is_some_and(|(at, _)| at.elapsed() < TTL);
        if !fresh && !self.loading {
            if let Some(shared) = shared_fresh() {
                self.data = Some((Instant::now(), shared));
            } else {
                self.loading = true;
                cx.spawn(async move |this, cx| {
                    let detail = cx.background_spawn(async { load() }).await;
                    let _ = this.update(cx, |dock, cx| {
                        let feed = feed_of(dock);
                        feed.data = Some((Instant::now(), detail));
                        feed.loading = false;
                        cx.notify();
                    });
                })
                .detach();
            }
        }
        self.data.as_ref().map(|(_, detail)| detail.clone())
    }
}

/// Process-wide: the last report, so the two panels do not both scan.
static SHARED: Mutex<Option<(Instant, Arc<Detail>)>> = Mutex::new(None);
/// Process-wide: a log is read again only when its size or mtime changes.
static LOGS: FileCache<Arc<FileUsage>> = FileCache::new(16_384);

fn shared_fresh() -> Option<Arc<Detail>> {
    let guard = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    guard
        .as_ref()
        .filter(|(at, _)| at.elapsed() < TTL)
        .map(|(_, detail)| detail.clone())
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// `<agent>/sessions/<project dir>/*.jsonl`, each with its folder's name.
fn session_files(agent: &Path) -> Vec<(PathBuf, String)> {
    let mut out = Vec::new();
    for project in std::fs::read_dir(agent.join("sessions"))
        .into_iter()
        .flatten()
        .flatten()
    {
        let dir = project.file_name().to_string_lossy().into_owned();
        for file in std::fs::read_dir(project.path())
            .into_iter()
            .flatten()
            .flatten()
        {
            let path = file.path();
            if path.extension().is_some_and(|e| e == "jsonl") {
                out.push((path, dir.clone()));
            }
        }
    }
    out
}

fn scan_log(path: &Path, folder: &str) -> Option<Arc<FileUsage>> {
    let stamp = Stamp::of(path)?;
    Some(LOGS.get_or_insert_with(path, stamp, || {
        let bytes = std::fs::read(path).unwrap_or_default();
        let text = String::from_utf8_lossy(&bytes);
        Arc::new(FileUsage {
            size: 0,
            mtime: 0,
            buckets: usage::scan_lines(text.lines(), folder),
        })
    }))
}

/// Read the logs and list prices. Blocking: call from a background thread.
fn load() -> Arc<Detail> {
    if let Some(shared) = shared_fresh() {
        return shared;
    }
    let agent = pi_rpc::resolve_homes().agent;
    let rates = std::fs::read_to_string(agent.join("models-store.json"))
        .map(|t| usage::load_rates(&t))
        .unwrap_or_default();
    let files: Vec<Arc<FileUsage>> = session_files(&agent)
        .iter()
        .filter_map(|(path, folder)| scan_log(path, folder))
        .collect();
    let detail = Arc::new(Detail::build(
        files.iter().map(|f| &**f),
        &rates,
        &usage::day_of(now_secs()),
    ));
    *SHARED.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), detail.clone()));
    detail
}

// ── pieces shared with the projects panel ─────────────────────────────────

/// The accent of the chips: the rail's gold.
pub fn gold() -> Hsla {
    rgb(0xFFE9A8).into()
}

/// A line of muted small text.
pub fn dim(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(rems(10. / 16.))
        .text_color(ui::muted())
        .child(text.into())
}

/// What a panel says while its report is being read.
pub fn reading() -> AnyElement {
    dim("leyendo los registros de sesiones…").into_any_element()
}

/// A section line: small caps title on the left, a note or figure on the right.
pub fn section(title: &str, note: Option<AnyElement>) -> Div {
    h_flex()
        .justify_between()
        .items_center()
        .gap_2()
        .mt_1()
        .child(widgets::section_header(title.to_string()))
        .when_some(note, |d, note| d.child(note))
}

/// A block meter whose lit cells all keep `color`.
pub fn tinted_meter(percent: f64, cells: usize, color: Hsla) -> Div {
    h_flex().flex_shrink_0().font_family(ui::mono()).children(
        meter_cells(percent, cells, true).into_iter().map(|c| {
            div()
                .text_color(if c.on {
                    color
                } else {
                    ui::faint().opacity(0.5)
                })
                .child(if c.on { "▰" } else { "▱" })
        }),
    )
}

/// The dock's weak handle, for chip and row callbacks.
pub fn weak(cx: &Context<DashboardDock>) -> WeakEntity<DashboardDock> {
    cx.entity().downgrade()
}

/// Where the numbers come from: how many logs.
pub fn source_logs(detail: &Detail) -> String {
    format!("fuente: {} logs de sesiones de Gentle Shell", detail.files)
}

/// The global footer: the logs and how many responses they hold.
pub fn source_note(detail: &Detail) -> String {
    format!(
        "{} · {} respuestas",
        source_logs(detail),
        detail.report.all.total.responses
    )
}

/// "hoy (UTC)", "últimos 7 días"…
pub fn period_phrase(key: PeriodKey) -> &'static str {
    match key {
        PeriodKey::Today => "hoy (UTC)",
        other => other.phrase(),
    }
}

// ── the panel ──────────────────────────────────────────────────────────────

fn feed_of(dock: &mut DashboardDock) -> &mut Feed {
    &mut dock.panels.usage.feed
}

/// The panel's body.
pub fn render(state: &mut State, ctx: &PanelCtx, cx: &mut Context<DashboardDock>) -> AnyElement {
    let Some(detail) = state.feed.poll(cx, feed_of) else {
        return reading();
    };
    let period = detail.report.period(state.period);
    let known: HashSet<&str> = period.providers.iter().map(|p| p.name.as_str()).collect();
    state.off.retain(|name| known.contains(name.as_str()));
    let kept: Vec<_> = period
        .providers
        .iter()
        .filter(|p| !state.off.contains(&p.name))
        .collect();
    let agg = sum_named(kept.iter().copied());
    let all_on = state.off.is_empty();
    let cost = total_cost(&agg);
    let handle = weak(cx);
    let gold = gold();

    let on_pick: OnPick<PeriodKey> = {
        let handle = handle.clone();
        Rc::new(move |key, _, cx| {
            let _ = handle.update(cx, |dock, cx| {
                dock.panels.usage.period = key;
                cx.notify();
            });
        })
    };

    let cards = h_flex()
        .gap_1p5()
        .child(widgets::stat_card(
            "TOKENS",
            fmt_tokens(agg.tok),
            Some(
                if agg.tok > 0.0 && cost > 0.0 {
                    tokens_per_dollar(agg.tok, cost)
                        .map(|t| format!("≈ {t} tok por $"))
                        .unwrap_or_default()
                } else {
                    "sin precio".to_string()
                }
                .into(),
            ),
            ui::fg(),
        ))
        .child(widgets::stat_card(
            "COSTO",
            if cost > 0.0 {
                money(cost)
            } else {
                "—".to_string()
            },
            Some(
                if all_on {
                    "todos los proveedores".to_string()
                } else {
                    format!("{} de {} proveedores", kept.len(), period.providers.len())
                }
                .into(),
            ),
            gold,
        ));

    let max_cost = period
        .providers
        .iter()
        .map(|p| total_cost(&p.agg))
        .fold(0.0001_f64, f64::max);
    let only_one = kept.len() == 1;
    let providers = v_flex().children(period.providers.iter().enumerate().map(|(i, p)| {
        let on = !state.off.contains(&p.name);
        let locked = on && only_one;
        let name = p.name.clone();
        let handle = handle.clone();
        let tip: SharedString = if locked {
            "Es el último proveedor incluido: no se puede excluir".into()
        } else if on {
            format!("Excluir {} de las sumas", p.name).into()
        } else {
            format!("Incluir {} en las sumas", p.name).into()
        };
        v_flex()
            .id(("usage-provider", i))
            .w_full()
            .min_w_0()
            .gap(px(1.))
            .px_1()
            .py(px(1.))
            .rounded_sm()
            .font_family(ui::mono())
            .text_size(rems(11. / 16.))
            .text_color(provider_color(&p.name))
            .tab_stop(true)
            .when(!on, |d| d.opacity(0.38))
            .when(locked, |d| d.cursor(CursorStyle::OperationNotAllowed))
            .when(!locked, |d| d.cursor_pointer())
            .hover(|d| d.bg(ui::surface_hover()))
            .focus_visible(|d| d.bg(ui::surface_hover()))
            .tooltip(move |window, cx| ui::tooltip(tip.clone()).build(window, cx))
            .on_click(move |_, _, cx| {
                if locked {
                    return;
                }
                let name = name.clone();
                let _ = handle.update(cx, |dock, cx| {
                    let off = &mut dock.panels.usage.off;
                    if !off.remove(&name) {
                        off.insert(name);
                    }
                    cx.notify();
                });
            })
            .child(
                h_flex()
                    .w_full()
                    .min_w_0()
                    .gap_1p5()
                    .items_center()
                    .child(div().flex_1().min_w_0().truncate().child(p.name.to_uppercase()))
                    .child(
                        div()
                            .flex_shrink_0()
                            .whitespace_nowrap()
                            .text_color(gold)
                            .child(p.agg.cost_text().unwrap_or_else(|| "—".into())),
                    ),
            )
            .child(
                h_flex()
                    .w_full()
                    .min_w_0()
                    .gap_1p5()
                    .items_center()
                    .child(widgets::meter(
                        f64::from(bar_pct(total_cost(&p.agg), max_cost)),
                        10,
                        true,
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .whitespace_nowrap()
                            .text_right()
                            .text_color(ui::muted())
                            .child(format!("{} tok", fmt_tokens(p.agg.tok))),
                    ),
            )
    }));

    let values = [agg.input, agg.output, agg.cache_read, agg.cache_write];
    let io_max = values.iter().copied().fold(1.0_f64, f64::max);
    let by_type = v_flex().gap(px(2.)).children(TOKEN_TYPES.iter().zip(values).map(|((label, color), v)| {
        v_flex()
            .w_full()
            .min_w_0()
            .px_1()
            .font_family(ui::mono())
            .text_size(rems(11. / 16.))
            .child(
                h_flex()
                    .w_full()
                    .min_w_0()
                    .gap_1p5()
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(ui::muted())
                            .child(*label),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .whitespace_nowrap()
                            .child(fmt_tokens(v)),
                    )
                    .child(
                        dim(percent(v, agg.tok).map_or("—".to_string(), |p| format!("{p}%")))
                            .w(px(34.))
                            .flex_shrink_0()
                            .whitespace_nowrap()
                            .text_right(),
                    ),
            )
            .child(tinted_meter(
                f64::from(bar_pct(v, io_max)),
                22,
                rgb(*color).into(),
            ))
    }));

    let mut body = v_flex()
        .gap_1()
        .child(dim("todas las sesiones · proyectos · proveedores"))
        .child(widgets::period_chips(
            "usage-period",
            state.period,
            gold,
            on_pick,
        ))
        .child(cards)
        .child(section(
            "POR PROVEEDOR",
            Some(dim("clic = incluir / excluir").into_any_element()),
        ))
        .child(providers)
        .child(section("TOKENS POR TIPO", None))
        .child(by_type)
        .child(section(
            "POR PROYECTO",
            Some(
                dim(if all_on {
                    "costo"
                } else {
                    "con todos los proveedores"
                })
                .into_any_element(),
            ),
        ));

    // The logs give the project split for the period as a whole, not per
    // provider: it is drawn only with every provider on.
    if all_on {
        let (top, rest) = top_projects(&period.projects, ProjectOrder::Cost, SHOWN_PROJECTS);
        let max = top
            .iter()
            .map(|p| total_cost(&p.agg))
            .fold(0.0001_f64, f64::max);
        body = body.child(
            v_flex()
                .children(top.iter().map(|p| {
                    v_flex()
                        .w_full()
                        .min_w_0()
                        .px_1()
                        .font_family(ui::mono())
                        .text_size(rems(11. / 16.))
                        .child(
                            h_flex()
                                .w_full()
                                .min_w_0()
                                .gap_1p5()
                                .items_center()
                                .child(div().flex_1().min_w_0().truncate().child(p.name.clone()))
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .whitespace_nowrap()
                                        .text_color(gold)
                                        .child(p.agg.cost_text().unwrap_or_else(|| "—".into())),
                                ),
                        )
                        .child(widgets::meter(
                            f64::from(bar_pct(total_cost(&p.agg), max)),
                            22,
                            true,
                        ))
                }))
                .when(rest > 0, |d| d.child(dim(format!("+{rest} más")).px_1())),
        );
    }

    let rate = detail.daily_rate(state.period, cost);
    let rate_note = rate.map(|r| {
        let days = detail.period_days(state.period).unwrap_or(0);
        div()
            .id("usage-rate")
            .text_size(rems(10. / 16.))
            .text_color(ui::muted())
            .tooltip(move |window, cx| {
                ui::tooltip(format!(
                    "promedio de {days} días del período (UTC), con o sin actividad"
                ))
                .build(window, cx)
            })
            .child(format!("ritmo ≈ {} /día", money(r)))
            .into_any_element()
    });
    if detail.days.is_empty() {
        if rate_note.is_some() {
            body = body.child(section("RITMO", rate_note));
        }
    } else {
        body = body
            .child(section(
                &format!("COSTO · últimos {} días con uso", detail.days.len()),
                rate_note,
            ))
            .child(day_bars(&detail));
    }

    // The session's share is against the whole period, every provider: the
    // logs do not say which provider the running session uses.
    let footer = [
        session_note(ctx.session_cost, total_cost(&period.total)),
        Some(source_note(&detail)),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" · ");
    body.child(dim(footer).mt_1()).into_any_element()
}

/// The cost-per-day sparkline: the highest day in the rail's pink, the
/// others softer, each with its own tooltip.
fn day_bars(detail: &Detail) -> Div {
    let pink: Hsla = rgb(0xFF4F9A).into();
    let costs: Vec<f64> = detail.days.iter().map(|d| d.cost).collect();
    h_flex().items_end().gap(px(2.)).h(px(42.)).children(
        spark_bars(&costs)
            .into_iter()
            .zip(&detail.days)
            .enumerate()
            .map(|(i, (bar, day))| {
                let tip: SharedString = format!(
                    "{} · {} · {} tok",
                    day.day,
                    money(day.cost),
                    fmt_tokens(day.tok)
                )
                .into();
                div()
                    .id(("usage-day", i))
                    .flex_1()
                    .h_full()
                    .flex()
                    .items_end()
                    .tooltip(move |window, cx| ui::tooltip(tip.clone()).build(window, cx))
                    .child(
                        div()
                            .w_full()
                            .min_h(px(2.))
                            .h(relative(bar.height as f32 / 100.))
                            .rounded_t_sm()
                            .bg(if bar.peak { pink } else { pink.opacity(0.5) }),
                    )
            }),
    )
}
