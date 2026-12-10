//! The version badge at the bottom of the Dashboard: `v0.1.30 · 2ed03eb`
//! with the commit and the build date in its tooltip, as in Gentleman
//! Terminal's `versionChip`. It sits below the update row and replaces
//! nothing of it.

use gpui_kit::component::h_flex;
use gpui_kit::*;

use gentle_core::build_info::BuildInfo;

use crate::shared::ui;

/// The chip, quiet and right-aligned.
pub fn render(build: &BuildInfo) -> Div {
    let tooltip = build.tooltip();
    h_flex().w_full().justify_end().px_2().py_1().child(
        div()
            .id("dashboard-version-badge")
            .px_1p5()
            .py(px(1.))
            .rounded_md()
            .border_1()
            .border_color(ui::border())
            .font_family(ui::mono())
            .text_size(rems(10.5 / 16.))
            .text_color(ui::muted())
            .child(build.label())
            .tooltip(move |window, cx| ui::tooltip(tooltip.clone()).build(window, cx)),
    )
}
