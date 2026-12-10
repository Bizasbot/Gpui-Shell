//! The look of the Dashboard's cards, after Gentleman Terminal's rail: a
//! rounded border in the card's accent color with a pill-shaped title chip
//! (glowing dot + UPPERCASE title) sitting on the top edge, and compact
//! `label  value` rows. Only the frame and the row pieces live here; each
//! card's content comes from the session (`session/dash.rs`).

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::shared::ui;

/// Folds or unfolds the card with the given title.
pub type OnToggle = Rc<dyn Fn(&str, &mut Window, &mut App)>;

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
/// button on the right of that edge and `body` inside (hidden when folded).
pub fn frame(
    title: &'static str,
    accent: Hsla,
    collapsed: bool,
    on_toggle: OnToggle,
    body: Vec<AnyElement>,
) -> AnyElement {
    div()
        .relative()
        .mt(px(CHIP_RISE))
        .child(
            v_flex()
                .px_2()
                .pt(px(CHIP_RISE + 2.))
                .pb_1p5()
                .gap_1()
                .rounded_lg()
                .border_1()
                .border_color(tint(accent, 0.45))
                .bg(tint(accent, 0.05))
                .when(!collapsed, |d| d.children(body)),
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
        .text_color(ui::muted())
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

/// A row whose value is built from several pieces. With `expandable` the
/// row shows a chevron on the right and lights up under the pointer (what
/// opens is a later task).
pub fn rich_row(
    id: &'static str,
    label: &str,
    pieces: Vec<AnyElement>,
    expandable: bool,
) -> AnyElement {
    h_flex()
        .id(id)
        .items_center()
        .gap_2()
        .px_1()
        .mx(px(-4.))
        .rounded_sm()
        .text_xs()
        .child(label_cell(label.to_string()))
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap_1p5()
                .overflow_hidden()
                .text_color(ui::fg())
                .children(pieces),
        )
        .when(expandable, |row| {
            row.cursor_pointer()
                .hover(|s| s.bg(ui::surface_hover()))
                .child(
                    Icon::new(IconName::ChevronRight)
                        .xsmall()
                        .text_color(ui::muted()),
                )
        })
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
    ui::chip(text, color).flex_shrink_0().into_any_element()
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
