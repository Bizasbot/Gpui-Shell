#![allow(
    dead_code,
    reason = "the usage, projects, memory, mcp and skills panels (next tasks) use these"
)]

//! Small pieces shared by the rail's cards and detail panels, in the look of
//! Gentleman Terminal's rail: dark panel ground, 1 px muted borders,
//! monospace figures and the card accents. Pure decisions (which cell of a
//! meter is lit, how tall a sparkline bar is) are plain functions with
//! tests; the elements only draw them.

use std::rc::Rc;

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use gentle_core::rail_data::meter::{meter_cells, spark_bars};
use gentle_core::rail_data::period::PeriodKey;

use crate::shared::ui;

/// A section header: small caps, muted.
pub fn section_header(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(rems(10. / 16.))
        .font_weight(FontWeight::BOLD)
        .text_color(ui::faint())
        .child(text.into().to_uppercase())
}

/// What a widget calls when the user picks something or flips a switch.
pub type OnPick<T> = Rc<dyn Fn(T, &mut Window, &mut App)>;

/// The hoy / 7d / 30d / total chips of a usage panel, the selected one lit in
/// `accent`. Each chip is a button, so Tab reaches it and Enter or Space picks.
pub fn period_chips(
    id: &'static str,
    selected: PeriodKey,
    accent: Hsla,
    on_pick: OnPick<PeriodKey>,
) -> Div {
    h_flex()
        .gap_1()
        .children(PeriodKey::ALL.into_iter().map(|key| {
            let on = key == selected;
            let on_pick = on_pick.clone();
            div()
                .id((id, key as usize))
                .px_1p5()
                .py(px(1.))
                .rounded_md()
                .text_size(rems(10.5 / 16.))
                .border_1()
                .cursor_pointer()
                .tab_stop(true)
                .when(on, |d| {
                    d.text_color(accent)
                        .bg(accent.opacity(0.14))
                        .border_color(accent.opacity(0.5))
                })
                .when(!on, |d| {
                    d.text_color(ui::muted())
                        .border_color(ui::border())
                        .hover(|d| d.text_color(ui::fg()).bg(ui::surface_hover()))
                })
                .focus_visible(|d| d.border_color(ui::fg()))
                .on_click(move |_, window, cx| on_pick(key, window, cx))
                .child(key.label())
        }))
}

/// A block meter `▰▰▰▱▱` whose lit cells keep the green → red color of their
/// position and whose dim ones stay faint.
pub fn meter(percent: f64, cells: usize, min_one: bool) -> Div {
    h_flex().flex_shrink_0().font_family(ui::mono()).children(
        meter_cells(percent, cells, min_one).into_iter().map(|c| {
            let [r, g, b] = c.rgb;
            div()
                .text_color(if c.on {
                    Hsla::from(rgb(u32::from_be_bytes([0, r, g, b])))
                } else {
                    ui::faint().opacity(0.5)
                })
                .child(if c.on { "▰" } else { "▱" })
        }),
    )
}

/// The gold pill that carries a cost.
pub fn gold_pill(text: impl Into<SharedString>) -> Div {
    ui::chip(text, ui::warning()).flex_shrink_0()
}

/// Track and knob of the rail's small on/off switch.
const SWITCH_W: f32 = 20.;
const SWITCH_H: f32 = 10.;
const KNOB: f32 = 8.;

/// A very small on/off switch (green when on, with a sliding knob). While
/// `busy` it dims, shows a progress cursor and ignores clicks; the caller
/// shows the state the backend reported once the flip ends. `on_flip`
/// receives the state the click asks for.
pub fn switch(
    id: impl Into<ElementId>,
    on: bool,
    busy: bool,
    on_flip: OnPick<bool>,
) -> Stateful<Div> {
    let green = ui::success();
    let (track, knob) = if on {
        (green.opacity(0.45), green)
    } else {
        (ui::fg().opacity(0.18), ui::muted())
    };
    div()
        .id(id)
        .relative()
        .flex_shrink_0()
        .w(px(SWITCH_W))
        .h(px(SWITCH_H))
        .rounded_full()
        .bg(track)
        .tab_stop(true)
        .when(busy, |d| {
            d.opacity(0.65).cursor(CursorStyle::OperationNotAllowed)
        })
        .when(!busy, |d| {
            d.cursor_pointer().hover(|d| {
                d.bg(if on {
                    green.opacity(0.6)
                } else {
                    ui::fg().opacity(0.3)
                })
            })
        })
        .focus_visible(|d| d.border_1().border_color(ui::fg()))
        .on_click(move |_, window, cx| {
            if !busy {
                on_flip(!on, window, cx);
            }
        })
        .child(
            div()
                .absolute()
                .top(px((SWITCH_H - KNOB) / 2.))
                .left(px(if on { SWITCH_W - KNOB - 1. } else { 1. }))
                .size(px(KNOB))
                .rounded_full()
                .bg(knob),
        )
}

/// A bar sparkline: one bar per value, the highest one in `accent`, the rest
/// softer. `height` is the sparkline's own height.
pub fn sparkline(values: &[f64], accent: Hsla, height: Pixels) -> Div {
    h_flex()
        .items_end()
        .gap(px(1.))
        .h(height)
        .children(spark_bars(values).into_iter().map(|bar| {
            div()
                .flex_1()
                .min_w(px(2.))
                .h(relative(bar.height as f32 / 100.))
                .rounded_t_sm()
                .bg(if bar.peak {
                    accent
                } else {
                    accent.opacity(0.45)
                })
        }))
}

/// A framed figure with its caption (and an optional line under it).
pub fn stat_card(
    label: &str,
    value: impl Into<SharedString>,
    sub: Option<SharedString>,
    accent: Hsla,
) -> Div {
    v_flex()
        .flex_1()
        .min_w_0()
        .gap(px(2.))
        .px_2()
        .py_1()
        .rounded_md()
        .border_1()
        .border_color(ui::border())
        .bg(ui::well())
        .font_family(ui::mono())
        .child(section_header(label.to_string()))
        .child(
            div()
                .text_size(rems(14. / 16.))
                .font_weight(FontWeight::BOLD)
                .text_color(accent)
                .truncate()
                .child(value.into()),
        )
        .when_some(sub, |d, sub| {
            d.child(
                div()
                    .text_size(rems(10. / 16.))
                    .text_color(ui::muted())
                    .truncate()
                    .child(sub),
            )
        })
}
