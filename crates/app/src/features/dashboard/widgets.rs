#![allow(dead_code, reason = "wired to the dock by the next commit")]

//! Small pieces shared by the rail's cards and detail panels, in the look of
//! Gentleman Terminal's rail: dark panel ground, 1 px muted borders,
//! monospace figures and the card accents. Pure decisions (which cell of a
//! meter is lit, how tall a sparkline bar is) are plain functions with
//! tests; the elements only draw them.

use gpui_kit::*;

use crate::shared::ui;

/// A section header: small caps, muted.
pub fn section_header(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(rems(10. / 16.))
        .font_weight(FontWeight::BOLD)
        .text_color(ui::faint())
        .child(text.into().to_uppercase())
}
