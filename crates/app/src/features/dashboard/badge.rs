//! The version badge at the bottom of the Dashboard: a small pill with the
//! version of the Gentle Shell the terminal really runs (`v5.2.1`, the one
//! its own banner shows) and, quieter, this app's (`app 0.1.30`). The tooltip
//! adds the commit and the build date. It sits below the update row and
//! replaces nothing of it.

use gpui_kit::component::h_flex;
use gpui_kit::*;

use gentle_core::build_info::BuildInfo;

use crate::shared::ui;

/// The pill, quiet and right-aligned. `shell` is the version the shown
/// session's backend reported, once it has.
pub fn render(build: &BuildInfo, shell: Option<&str>) -> Div {
    let tooltip = build.tooltip(shell);
    let live = shell.is_some_and(|v| !v.trim().is_empty());
    h_flex().w_full().justify_end().px_2().py_1().child(
        h_flex()
            .id("dashboard-version-badge")
            .items_center()
            .gap_1p5()
            .px_2()
            .py(px(2.))
            .rounded_full()
            .border_1()
            .border_color(ui::border())
            .font_family(ui::mono())
            .text_size(rems(10. / 16.))
            .child(
                div()
                    .size(px(5.))
                    .rounded_full()
                    .bg(if live { ui::accent() } else { ui::muted() }),
            )
            .child(
                div()
                    .text_color(ui::fg())
                    .child(build.headline(shell)),
            )
            .children(
                build
                    .aside(shell)
                    .map(|aside| div().text_color(ui::muted()).child(aside)),
            )
            .tooltip(move |window, cx| ui::tooltip(tooltip.clone()).build(window, cx)),
    )
}
