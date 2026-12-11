//! INVERSIÓN POR PROYECTO (S4): every project of the session logs for a
//! period, ranked by cost or tokens, each row unfolding its detail. The
//! numbers are [`gentle_core::rail_data::usage::report`]'s; the logs carry no
//! time, so no $/h is offered. Period, order and open rows stay in [`State`].

use std::collections::HashSet;
use std::rc::Rc;

use gentle_core::rail_data::fmt_tokens;
use gentle_core::rail_data::meter::bar_pct;
use gentle_core::rail_data::period::PeriodKey;
use gentle_core::rail_data::usage::Named;
use gentle_core::rail_data::usage::report::{
    CostSource, ProjectOrder, cost_source, money, percent, project_detail, rank_projects, sum_named,
};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::PanelCtx;
use super::usage::{self, Feed};
use crate::features::dashboard::DashboardDock;
use crate::features::dashboard::widgets::{self, OnPick};
use crate::shared::ui;

/// Projects listed before "+N más".
const SHOWN_PROJECTS: usize = 8;

/// What this panel remembers between frames.
#[derive(Default)]
pub struct State {
    period: PeriodKey,
    order: ProjectOrder,
    /// Projects whose detail is unfolded, by name.
    open: HashSet<String>,
    feed: Feed,
}

fn feed_of(dock: &mut DashboardDock) -> &mut Feed {
    &mut dock.panels.projects.feed
}

/// The value a row shows for `order`.
fn value_text(order: ProjectOrder, a: &gentle_core::rail_data::usage::Agg) -> String {
    match order {
        ProjectOrder::Cost => a.cost_text().unwrap_or_else(|| "—".into()),
        ProjectOrder::Tokens => fmt_tokens(a.tok),
    }
}

fn tag_color(source: CostSource) -> Hsla {
    match source {
        CostSource::Registered => ui::success(),
        CostSource::Estimated => ui::warning(),
        CostSource::Mixed => ui::purple(),
        CostSource::Unpriced => ui::faint(),
    }
}

/// The costo / tokens radio.
fn order_chips(selected: ProjectOrder, on_pick: OnPick<ProjectOrder>) -> Div {
    let gold = usage::gold();
    h_flex()
        .gap_1()
        .children(ProjectOrder::ALL.into_iter().map(|order| {
            let on = order == selected;
            let on_pick = on_pick.clone();
            div()
                .id(("projects-order", order as usize))
                .px(px(9.))
                .rounded_full()
                .text_size(rems(11. / 16.))
                .border_1()
                .cursor_pointer()
                .tab_stop(true)
                .when(on, |d| {
                    d.text_color(gold)
                        .bg(gold.opacity(0.14))
                        .border_color(gold.opacity(0.5))
                })
                .when(!on, |d| {
                    d.text_color(ui::muted())
                        .border_color(ui::border())
                        .hover(|d| d.text_color(ui::fg()).bg(ui::surface_hover()))
                })
                .focus_visible(|d| d.border_color(ui::fg()))
                .on_click(move |_, window, cx| on_pick(order, window, cx))
                .child(order.label())
        }))
}

/// An unfolded project: what the logs say about it.
fn detail_lines(x: &Named, all: &[Named]) -> Div {
    let d = project_detail(x, all);
    let source = cost_source(&x.agg);
    let mut first = vec![format!("{} respuestas", d.responses)];
    first.extend(d.avg_tokens.map(|t| format!("prom. {} tok", fmt_tokens(t))));
    first.extend(d.avg_cost.map(|c| format!("{} por respuesta", money(c))));
    let mut second = Vec::new();
    second.extend(d.cost_share.map(|s| format!("{s} % del costo")));
    second.extend(d.token_share.map(|s| format!("{s} % de los tokens")));
    let color = tag_color(source);
    v_flex()
        .gap(px(1.))
        .ml(px(8.))
        .mt(px(2.))
        .mb_1()
        .px_1p5()
        .py(px(3.))
        .border_l_2()
        .border_color(ui::fg().opacity(0.25))
        .text_size(rems(10.5 / 16.))
        .text_color(ui::muted())
        .child(first.join(" · "))
        .child(
            h_flex()
                .gap_1()
                .items_center()
                .flex_wrap()
                .child(second.join(" · "))
                .child(
                    div()
                        .id("project-source")
                        .px(px(4.))
                        .rounded_sm()
                        .border_1()
                        .border_color(color)
                        .text_color(color)
                        .text_size(rems(9. / 16.))
                        .tooltip({
                            let tip: SharedString = source.meaning().into();
                            move |window, cx| ui::tooltip(tip.clone()).build(window, cx)
                        })
                        .child(source.label()),
                ),
        )
}

/// The panel's body.
pub fn render(state: &mut State, ctx: &PanelCtx, cx: &mut Context<DashboardDock>) -> AnyElement {
    let Some(detail) = state.feed.poll(cx, feed_of) else {
        return usage::reading();
    };
    let all = &detail.report.period(state.period).projects;
    let order = state.order;
    let ranked = rank_projects(all, order, SHOWN_PROJECTS);
    let max = ranked
        .iter()
        .map(|p| order.value(&p.agg))
        .fold(0.0001_f64, f64::max);
    let total: f64 = all.iter().map(|p| order.value(&p.agg)).sum();
    let sum = sum_named(all.iter());
    let handle = usage::weak(cx);
    let gold = usage::gold();

    let on_period: OnPick<PeriodKey> = {
        let handle = handle.clone();
        Rc::new(move |key, _, cx| {
            let _ = handle.update(cx, |dock, cx| {
                dock.panels.projects.period = key;
                cx.notify();
            });
        })
    };
    let on_order: OnPick<ProjectOrder> = {
        let handle = handle.clone();
        Rc::new(move |order, _, cx| {
            let _ = handle.update(cx, |dock, cx| {
                dock.panels.projects.order = order;
                cx.notify();
            });
        })
    };

    let rows = v_flex()
        .children(ranked.iter().enumerate().map(|(i, p)| {
            let open = state.open.contains(&p.name);
            let me = p.name.eq_ignore_ascii_case(ctx.project);
            let name = p.name.clone();
            let handle = handle.clone();
            let value = order.value(&p.agg);
            v_flex()
                .id(("project-row", i))
                .rounded_sm()
                .cursor_pointer()
                .tab_stop(true)
                .when(open, |d| d.bg(ui::fg().opacity(0.05)))
                .hover(|d| d.bg(ui::surface_hover()))
                .focus_visible(|d| d.bg(ui::surface_hover()))
                .tooltip(|window, cx| ui::tooltip("clic = ver detalle").build(window, cx))
                .on_click(move |_, _, cx| {
                    let name = name.clone();
                    let _ = handle.update(cx, |dock, cx| {
                        let open = &mut dock.panels.projects.open;
                        if !open.remove(&name) {
                            open.insert(name);
                        }
                        cx.notify();
                    });
                })
                .child(
                    v_flex()
                        .gap(px(1.))
                        .px_1()
                        .py(px(2.))
                        .font_family(ui::mono())
                        .text_size(rems(11. / 16.))
                        .child(
                            h_flex()
                                .gap_1p5()
                                .items_center()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_color(ui::fg())
                                        .when(me, |d| d.font_weight(FontWeight::BOLD))
                                        .child(p.name.clone()),
                                )
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .text_color(gold)
                                        .child(value_text(order, &p.agg)),
                                ),
                        )
                        .child(
                            h_flex()
                                .gap_1p5()
                                .items_center()
                                .child(widgets::meter(f64::from(bar_pct(value, max)), 16, true))
                                .child(
                                    usage::dim(
                                        percent(value, total)
                                            .map_or("—".to_string(), |p| format!("{p}%")),
                                    )
                                    .flex_1()
                                    .text_right(),
                                ),
                        ),
                )
                .when(open, |d| d.child(detail_lines(p, all)))
        }))
        .when(all.len() > ranked.len(), |d| {
            d.child(usage::dim(format!("+{} más", all.len() - ranked.len())).px_1())
        })
        .when(all.is_empty(), |d| {
            d.child(usage::dim("sin consumo en este período").px_1())
        });

    let footer = format!(
        "{} · {} · {} tok · {} proyectos · {}",
        state.period.label(),
        sum.cost_text().unwrap_or_else(|| "—".into()),
        fmt_tokens(sum.tok),
        all.len(),
        usage::source_logs(&detail),
    );

    v_flex()
        .gap_1()
        .child(usage::dim(format!(
            "{} proyectos · {}",
            all.len(),
            usage::period_phrase(state.period)
        )))
        .child(widgets::period_chips(
            "projects-period",
            state.period,
            gold,
            on_period,
        ))
        .child(
            h_flex()
                .gap_1()
                .child(usage::dim("ordenar por"))
                .child(order_chips(order, on_order)),
        )
        .child(rows)
        .child(usage::dim(footer).mt_1())
        .into_any_element()
}
