//! MEMORIA panel (T2c). STUB: shows a placeholder until T2c writes it. Only
//! this file changes then; the contract is in [`super`] (`panels/mod.rs`).

use gpui_kit::*;

use super::PanelCtx;
use crate::features::dashboard::DashboardDock;

/// What this panel remembers between frames (held by the dock).
#[derive(Default)]
pub struct State;

/// The panel's body.
pub fn render(_state: &mut State, _ctx: &PanelCtx, _cx: &mut Context<DashboardDock>) -> AnyElement {
    super::placeholder()
}
