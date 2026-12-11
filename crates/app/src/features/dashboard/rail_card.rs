//! The look of the Dashboard's cards, after Gentleman Terminal's rail: a
//! rounded border in the card's accent color with a pill-shaped title chip
//! (glowing dot + UPPERCASE title) sitting on the top edge, and compact
//! `label  value` rows. Only the frame and the row pieces live here; each
//! card's content comes from the session (`session/dash.rs`).

use std::rc::Rc;
use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use gentle_core::rail_data::meter::{level_rgb, meter_cells};

use crate::shared::ui;

/// Folds or unfolds the card with the given title.
pub type OnToggle = Rc<dyn Fn(&str, &mut Window, &mut App)>;

/// A click or key press that changes dock state.
pub type OnAction = Rc<dyn Fn(&mut Window, &mut App)>;

/// Width of the label column: fits "proyectos" and "contexto".
const LABEL_WIDTH: f32 = 68. / 16.;
/// How far the title chip rises over the border.
const CHIP_RISE: f32 = 9.;

/// The card's title as the panel writes it; `key` is the stable English
/// identifier used for ids, visibility and folding.
pub fn display_title(key: &str) -> &str {
    match key {
        "SESSION" => "SESIÓN",
        "HEADS-UP" => "AVISOS",
        "AGENTS" => "AGENTES",
        "TODO" => "TAREAS",
        "FILES·CHANGES" => "ARCHIVOS·CAMBIOS",
        other => other,
    }
}

fn tint(color: Hsla, alpha: f32) -> Hsla {
    Hsla { a: alpha, ..color }
}

/// The card's title chip: accent pill with a glowing dot.
fn title_chip(title: &str, accent: Hsla) -> Div {
    div().rounded_full().bg(ui::panel()).child(
        h_flex()
            .items_center()
            .gap(px(5.))
            .px(px(8.))
            .rounded_full()
            .border_1()
            .border_color(tint(accent, 0.55))
            .bg(tint(accent, 0.16))
            .child(
                div()
                    .size(px(5.))
                    .rounded_full()
                    .bg(accent)
                    .shadow(vec![BoxShadow {
                        color: tint(accent, 0.8),
                        offset: point(px(0.), px(0.)),
                        blur_radius: px(6.),
                        spread_radius: px(0.),
                        inset: false,
                    }]),
            )
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .text_color(accent)
                    .child(display_title(title).to_string()),
            ),
    )
}

/// A card: bordered box in `accent`, `title` chip on its top edge, the fold
/// button on the right of that edge (with `header`, a switch or such, before
/// it) and `body` inside (hidden when folded).
pub fn frame(
    title: &'static str,
    accent: Hsla,
    collapsed: bool,
    on_toggle: OnToggle,
    header: Option<AnyElement>,
    body: Vec<AnyElement>,
) -> AnyElement {
    div()
        .relative()
        .mt(px(CHIP_RISE))
        .child(
            v_flex()
                .id(SharedString::from(format!("dash-card-{title}")))
                .px_2()
                .pt(px(CHIP_RISE + 2.))
                .pb_1p5()
                .gap_1()
                .rounded(px(6.))
                .border_1()
                .border_color(tint(accent, 0.38))
                // The edge brightens under the pointer (no fade: GPUI styles
                // switch at once).
                .hover(|card| card.border_color(tint(accent, 0.8)))
                .bg(gpui_kit::rgba(0x06040773))
                .when(!collapsed, |d| d.children(body)),
        )
        .child(
            // The reference's inset 2px accent edge on the left.
            div()
                .absolute()
                .left(px(0.))
                .top(px(CHIP_RISE + 4.))
                .bottom(px(4.))
                .w(px(2.))
                .bg(tint(accent, 0.7)),
        )
        .child(
            div()
                .absolute()
                .top(px(-CHIP_RISE))
                .left(px(10.))
                .child(title_chip(title, accent)),
        )
        .child(
            div()
                .absolute()
                .top(px(-CHIP_RISE - 2.))
                .right(px(6.))
                .rounded_md()
                .bg(ui::panel())
                .flex()
                .items_center()
                .gap_1()
                .when_some(header, |d, header| d.child(header))
                .child(
                    Button::new(SharedString::from(format!("dash-expand-{title}")))
                        .ghost()
                        .xsmall()
                        .icon(Icon::new(if collapsed {
                            IconName::ChevronRight
                        } else {
                            IconName::ChevronDown
                        }))
                        .tooltip(if collapsed {
                            "Expandir tarjeta"
                        } else {
                            "Colapsar tarjeta"
                        })
                        .on_click(move |_, window, cx| on_toggle(title, window, cx)),
                ),
        )
        .into_any_element()
}

fn label_cell(label: String) -> Div {
    div()
        .w(rems(LABEL_WIDTH))
        .flex_shrink_0()
        .text_color(ui::faint())
        .child(label)
}

/// One plain `label  value` row.
pub fn text_row(label: String, value: String) -> AnyElement {
    h_flex()
        .items_center()
        .gap_2()
        .text_xs()
        .child(label_cell(label))
        .child(div().min_w_0().truncate().text_color(ui::fg()).child(value))
        .into_any_element()
}

/// A row whose value is built from several pieces.
pub fn rich_row(id: impl Into<ElementId>, label: &str, pieces: Vec<AnyElement>) -> AnyElement {
    row_box(id, label, pieces).into_any_element()
}

/// [`rich_row`] before it is erased, for rows that add their own styling.
pub fn row_box(id: impl Into<ElementId>, label: &str, pieces: Vec<AnyElement>) -> Stateful<Div> {
    h_flex()
        .id(id)
        .items_center()
        .gap_2()
        .px_1()
        .mx(px(-4.))
        .rounded_sm()
        .text_xs()
        .child(label_cell(label.to_string()))
        .child(pieces_cell(pieces))
}

fn pieces_cell(pieces: Vec<AnyElement>) -> Div {
    h_flex()
        .flex_1()
        .min_w_0()
        .items_center()
        .gap_1p5()
        .overflow_hidden()
        .text_color(ui::fg())
        .children(pieces)
}

/// What makes a row expandable: its state and what a click does.
pub struct Expand {
    pub open: bool,
    /// The chevron turns instead of jumping.
    pub animate: bool,
    /// Tooltip of the row.
    pub hint: &'static str,
    pub on_toggle: OnAction,
    /// The panel under the row while it is open.
    pub detail: Option<AnyElement>,
}

/// The row's chevron: right when closed, down when open; it turns over
/// 160 ms when `animate`.
fn chevron(id: &'static str, open: bool, animate: bool) -> AnyElement {
    let icon = Icon::new(IconName::ChevronRight)
        .xsmall()
        .text_color(if open { ui::fg() } else { ui::muted() });
    if animate {
        icon.with_animation(
            SharedString::from(format!("{id}-chevron-{open}")),
            Animation::new(Duration::from_millis(160)).with_easing(ease_out_quint()),
            move |icon, t| {
                icon.transform(Transformation::rotate(percentage(
                    super::panels::chevron_turn(open, t),
                )))
            },
        )
        .into_any_element()
    } else {
        icon.transform(Transformation::rotate(percentage(
            super::panels::chevron_turn(open, 1.),
        )))
        .into_any_element()
    }
}

/// A row that opens a detail panel under itself: chevron on the right,
/// lit under the pointer and when focused, and toggled by click, Enter or
/// Space.
pub fn expandable_row(
    id: &'static str,
    label: &str,
    pieces: Vec<AnyElement>,
    expand: Expand,
) -> AnyElement {
    let Expand {
        open,
        animate,
        hint,
        on_toggle,
        detail,
    } = expand;
    let on_key = on_toggle.clone();
    let head = h_flex()
        .id(id)
        .items_center()
        .gap_2()
        .px_1()
        .mx(px(-4.))
        .rounded_sm()
        .text_xs()
        .cursor_pointer()
        // The border is always there (transparent) so focus lighting it
        // does not move the row.
        .border_1()
        .border_color(gpui_kit::transparent_black())
        .when(open, |row| row.bg(ui::surface_hover().opacity(0.5)))
        .hover(|s| s.bg(ui::surface_hover()))
        .tab_stop(true)
        .focus_visible(|s| s.bg(ui::surface_hover()).border_color(ui::accent()))
        .tooltip(move |window, cx| ui::tooltip(hint).build(window, cx))
        .on_click(move |_, window, cx| on_toggle(window, cx))
        .on_key_down(move |event, window, cx| {
            if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                cx.stop_propagation();
                on_key(window, cx);
            }
        })
        .child(label_cell(label.to_string()))
        .child(pieces_cell(pieces))
        .child(chevron(id, open, animate));
    v_flex()
        .child(head)
        .when(open, |col| col.children(detail))
        .into_any_element()
}

/// Muted text piece of a rich row.
pub fn dim(text: impl Into<SharedString>) -> AnyElement {
    div()
        .flex_shrink_0()
        .text_color(ui::muted())
        .child(text.into())
        .into_any_element()
}

/// Plain text piece of a rich row; it yields space before anything else.
pub fn text(text: impl Into<SharedString>) -> AnyElement {
    div()
        .min_w_0()
        .truncate()
        .child(text.into())
        .into_any_element()
}

/// Colored pill piece (the gold cost, for one).
pub fn pill(text: impl Into<SharedString>, color: Hsla) -> AnyElement {
    // The reference's `.cost`: bold, round, gold fill and a lit edge.
    div()
        .flex_shrink_0()
        .px(px(7.))
        .rounded(px(9.))
        .font_weight(FontWeight::BOLD)
        .text_color(color)
        .bg(tint(color, 0.14))
        .border_1()
        .border_color(tint(color, 0.45))
        .child(text.into())
        .into_any_element()
}

/// A small status dot.
pub fn dot(color: Hsla) -> AnyElement {
    div()
        .flex_shrink_0()
        .size(px(6.))
        .rounded_full()
        .bg(color)
        .into_any_element()
}

/// The ramp color (`rgb`) as a [`Hsla`].
fn ramp(rgb_bytes: [u8; 3]) -> Hsla {
    let [r, g, b] = rgb_bytes;
    Hsla::from(rgb(u32::from_be_bytes([0, r, g, b])))
}

/// Color of a reading in percent: green when low, red when nearly full.
pub fn level_color(percent: f64) -> Hsla {
    ramp(level_rgb(percent))
}

/// The reference's context bar: `cells` small segments that stretch to the
/// available width. Lit ones keep the green → red color of their position,
/// the others are just an outline.
pub fn segment_bar(percent: f64, cells: usize) -> AnyElement {
    h_flex()
        .flex_1()
        .min_w(px(40.))
        .gap(px(1.5))
        .children(meter_cells(percent, cells, true).into_iter().map(|c| {
            let color = ramp(c.rgb);
            div()
                .flex_1()
                .h(px(6.))
                .rounded(px(1.5))
                .border_1()
                .border_color(if c.on { color } else { ui::border() })
                .when(c.on, |cell| cell.bg(color))
        }))
        .into_any_element()
}

/// Bold, bright piece of a rich row (a name); it yields space before
/// anything else.
pub fn strong(text: impl Into<SharedString>) -> AnyElement {
    div()
        .min_w_0()
        .truncate()
        .font_weight(FontWeight::BOLD)
        .text_color(ui::fg())
        .child(text.into())
        .into_any_element()
}

/// Bold piece in a given color (the context percent).
pub fn colored(text: impl Into<SharedString>, color: Hsla) -> AnyElement {
    div()
        .flex_shrink_0()
        .font_weight(FontWeight::BOLD)
        .text_color(color)
        .child(text.into())
        .into_any_element()
}

/// Bright piece that never shrinks (the `used/window` tokens).
pub fn bright(text: impl Into<SharedString>) -> AnyElement {
    div()
        .flex_shrink_0()
        .text_color(ui::fg())
        .child(text.into())
        .into_any_element()
}

/// Thin progress bar filled to `percent` (0..=100).
pub fn bar(percent: f64, accent: Hsla) -> AnyElement {
    div()
        .flex_1()
        .min_w(px(24.))
        .h(px(6.))
        .rounded_sm()
        .border_1()
        .border_color(ui::border())
        .overflow_hidden()
        .child(
            div()
                .h_full()
                .w(relative((percent.clamp(0., 100.) / 100.) as f32))
                .bg(accent),
        )
        .into_any_element()
}

/// Accent color per card, matching Gentleman-Terminal's rail.
pub fn accent(title: &str) -> Hsla {
    match title {
        "SESSION" => rgb(0xFF4F9A).into(),       // rosa
        "HEADS-UP" => rgb(0xE0C27A).into(),      // ámbar
        "ODD" => rgb(0xC49BFF).into(),           // púrpura
        "RDD" => rgb(0xA9C7EE).into(),           // azul
        "AGENTS" => rgb(0xA6E3A1).into(),        // verde
        "TODO" => rgb(0xF2A981).into(),          // naranja
        "FILES·CHANGES" => rgb(0x7FD6D0).into(), // teal
        _ => ui::accent(),
    }
}
