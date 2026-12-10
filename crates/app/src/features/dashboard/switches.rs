//! The ODD and RDD switches of their card headers: caption plus switch (busy
//! ignores clicks); RDD also has the caret that opens the layers card.

use gpui_kit::component::h_flex;
use gpui_kit::*;

use super::widgets::{self, OnPick};
use crate::shared::ui;

/// What the caption beside a switch says: `None` is "still unknown".
pub fn caption(on: Option<bool>, busy: bool) -> &'static str {
    match (busy, on) {
        (true, _) => "…",
        (_, Some(true)) => "on",
        (_, Some(false)) => "off",
        (_, None) => "—",
    }
}

fn caption_text(on: Option<bool>, busy: bool) -> Div {
    div()
        .text_size(rems(10.5 / 16.))
        .text_color(if on == Some(true) && !busy {
            ui::success()
        } else {
            ui::muted()
        })
        .child(caption(on, busy))
}

/// ODD's header piece: caption and switch. `on_flip` gets the asked state.
pub fn odd_header(on: bool, on_flip: OnPick<bool>) -> AnyElement {
    h_flex()
        .items_center()
        .gap_1p5()
        .child(caption_text(Some(on), false))
        .child(widgets::switch("dash-odd-switch", on, false, on_flip))
        .into_any_element()
}

/// RDD's header piece: the caret that opens the layers card, the caption and
/// the switch. The switch does nothing while `busy` or when the session does
/// not support review mode (`on` is `None`).
pub fn rdd_header(
    on: Option<bool>,
    busy: bool,
    layers_open: bool,
    on_flip: OnPick<bool>,
    on_caret: OnPick<()>,
) -> AnyElement {
    let inert = busy || on.is_none();
    h_flex()
        .items_center()
        .gap_1p5()
        .child(
            div()
                .id("dash-rdd-caret")
                .px_0p5()
                .text_size(rems(12. / 16.))
                .text_color(if layers_open { ui::fg() } else { ui::muted() })
                .cursor_pointer()
                .tab_stop(true)
                .hover(|d| d.text_color(ui::fg()))
                .focus_visible(|d| d.text_color(ui::fg()))
                .tooltip(|window, cx| {
                    ui::tooltip("RDD: capa global y este repositorio").build(window, cx)
                })
                .on_click(move |_, window, cx| on_caret((), window, cx))
                .child(if layers_open { "▴" } else { "▾" }),
        )
        .child(caption_text(on, busy))
        .child(widgets::switch(
            "dash-rdd-switch",
            on.unwrap_or(false),
            inert,
            on_flip,
        ))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::caption;

    #[test]
    fn caption_follows_the_state_and_busy_wins() {
        assert_eq!(caption(Some(true), false), "on");
        assert_eq!(caption(Some(false), false), "off");
        assert_eq!(caption(None, false), "—");
        assert_eq!(caption(Some(true), true), "…");
        assert_eq!(caption(None, true), "…");
    }
}
