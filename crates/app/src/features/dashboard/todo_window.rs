//! How much of the TODO list shows: a window of a few rows with a scroll, a
//! footer that says how many are below, and a toggle to lift the cap.

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::rail_card::OnAction;
use crate::shared::ui;

/// Rows shown before the list scrolls.
pub const VISIBLE_ROWS: usize = 6;
/// Height of one row with its gap, in rems.
const ROW_REMS: f32 = 1.25;

/// What the list looks like for `total` open items.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window {
    /// The list is capped at [`VISIBLE_ROWS`] and scrolls.
    pub capped: bool,
    /// Items below the window.
    pub below: usize,
}

pub fn window(total: usize, expanded: bool) -> Window {
    let capped = !expanded && total > VISIBLE_ROWS;
    Window {
        capped,
        below: if capped { total - VISIBLE_ROWS } else { 0 },
    }
}

impl Window {
    /// "↓ N más · scroll" while something is below the window.
    pub fn footer(self) -> Option<String> {
        (self.below > 0).then(|| format!("↓ {} más · scroll", self.below))
    }
}

/// The toggle's text: only a list longer than the window has one.
pub fn toggle_label(total: usize, expanded: bool) -> Option<&'static str> {
    (total > VISIBLE_ROWS).then_some(if expanded { "contraer" } else { "expandir" })
}

/// The list of `rows` as the card shows it: a scrolling box capped to the
/// window, and under it the footer and the expand/contract toggle.
pub fn render(
    rows: Vec<AnyElement>,
    expanded: bool,
    accent: Hsla,
    on_toggle: OnAction,
) -> AnyElement {
    let total = rows.len();
    let win = window(total, expanded);
    let toggle = toggle_label(total, expanded);
    v_flex()
        .gap_1()
        .child(
            v_flex()
                .id("dash-todo-list")
                .gap_1()
                .when(win.capped, |d| {
                    d.max_h(rems(ROW_REMS * VISIBLE_ROWS as f32))
                })
                .overflow_y_scroll()
                .children(rows),
        )
        .when(toggle.is_some(), |d| {
            d.child(
                h_flex()
                    .justify_between()
                    .text_size(rems(10. / 16.))
                    .text_color(ui::muted())
                    .child(win.footer().unwrap_or_default())
                    .child(
                        div()
                            .id("dash-todo-toggle")
                            .cursor_pointer()
                            .tab_stop(true)
                            .text_color(accent)
                            .hover(|d| d.text_color(ui::fg()))
                            .focus_visible(|d| d.text_color(ui::fg()))
                            .on_click(move |_, window, cx| on_toggle(window, cx))
                            .child(toggle.unwrap_or_default()),
                    ),
            )
        })
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{Window, toggle_label, window};

    #[test]
    fn a_short_list_is_never_capped() {
        assert_eq!(
            window(0, false),
            Window {
                capped: false,
                below: 0
            }
        );
        assert_eq!(
            window(6, false),
            Window {
                capped: false,
                below: 0
            }
        );
        assert_eq!(window(6, false).footer(), None);
        assert_eq!(toggle_label(6, false), None);
    }

    #[test]
    fn a_long_list_caps_at_six_and_counts_what_is_below() {
        let w = window(10, false);
        assert_eq!(
            w,
            Window {
                capped: true,
                below: 4
            }
        );
        assert_eq!(w.footer().as_deref(), Some("↓ 4 más · scroll"));
        assert_eq!(toggle_label(10, false), Some("expandir"));
    }

    #[test]
    fn expanded_shows_everything_and_offers_to_shrink() {
        let w = window(10, true);
        assert_eq!(
            w,
            Window {
                capped: false,
                below: 0
            }
        );
        assert_eq!(w.footer(), None);
        assert_eq!(toggle_label(10, true), Some("contraer"));
    }
}
