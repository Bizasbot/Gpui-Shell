//! The detail panels the SESSION card's rows open (S4): CONSUMO GLOBAL,
//! INVERSIÓN POR PROYECTO, MEMORIA, MCP and SKILLS.
//!
//! # Contract (read this before writing a panel)
//!
//! Every panel is one file in this folder, already registered here, so a
//! panel's author edits **only their own file**. A panel file exposes:
//!
//! * `pub struct State` (`Default`): everything the panel remembers between
//!   frames (selected period, filters, probe results, open sub-rows). The
//!   dock owns it in [`Panels`] and keeps it while the panel is closed, so a
//!   reopened panel is as the user left it.
//! * `pub fn render(state: &mut State, ctx: &PanelCtx, cx: &mut Context<DashboardDock>) -> AnyElement`:
//!   the panel's **body**. [`host`] draws the frame around it (title, accent
//!   edge, entrance animation), so the body starts at its first content row.
//!
//! What a panel can use:
//!
//! * [`PanelCtx`]: the cached rail reading ([`PanelCtx::rail`], `None` while
//!   the first one is loading), the current project's name and the reduced
//!   motion flag. It is read-only; the dock refreshes it every minute.
//! * `cx`: to react to clicks, `cx.listener(|dock, event, window, cx| {
//!   dock.panels.<name>.field = …; cx.notify(); })` (the closure edits the
//!   panel's own `State`, which is a private-field-visible child of the
//!   dock), and `cx.spawn` for work off the UI thread (a probe, a file read).
//! * [`super::widgets`] for period chips, meters, switches,
//!   section headers and stat cards; `crate::shared::ui` for tokens.
//!
//! A panel never touches `mod.rs`, `dash.rs` or another panel's state. All
//! user-visible text is Spanish.

pub mod mcp;
pub mod memory;
pub mod projects;
pub mod skills;
pub mod usage;

use std::collections::HashSet;

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::DashboardDock;
use super::rail_source::RailData;
use crate::shared::ui;

/// A SESSION-card row that opens a detail panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Row {
    Global,
    Projects,
    Memory,
    Mcp,
    Skills,
}

impl Row {
    pub const ALL: [Row; 5] = [
        Row::Global,
        Row::Projects,
        Row::Memory,
        Row::Mcp,
        Row::Skills,
    ];

    /// Stable element id of the row (`dash-row-…`).
    pub fn id(self) -> &'static str {
        match self {
            Row::Global => "dash-row-global",
            Row::Projects => "dash-row-projects",
            Row::Memory => "dash-row-memory",
            Row::Mcp => "dash-row-mcp",
            Row::Skills => "dash-row-skills",
        }
    }

    /// The panel's title, as the rail writes it.
    pub fn title(self) -> &'static str {
        match self {
            Row::Global => "CONSUMO GLOBAL",
            Row::Projects => "INVERSIÓN POR PROYECTO",
            Row::Memory => "MEMORIA",
            Row::Mcp => "MCP",
            Row::Skills => "SKILLS",
        }
    }

    /// Tooltip of the row's chevron: what a click does.
    pub fn hint(self, open: bool) -> &'static str {
        match (self, open) {
            (Row::Global, false) => "Ver el consumo global",
            (Row::Global, true) => "Ocultar el consumo global",
            (Row::Projects, false) => "Ver la inversión por proyecto",
            (Row::Projects, true) => "Ocultar la inversión por proyecto",
            (Row::Memory, false) => "Ver la memoria",
            (Row::Memory, true) => "Ocultar la memoria",
            (Row::Mcp, false) => "Ver los servidores MCP",
            (Row::Mcp, true) => "Ocultar los servidores MCP",
            (Row::Skills, false) => "Ver las skills",
            (Row::Skills, true) => "Ocultar las skills",
        }
    }
}

/// Which rows are open. In memory only (the rail does not persist it).
/// `touched` remembers the rows the user has toggled, so only those animate:
/// a row that was never touched draws its resting state without playing a
/// closing motion on first paint.
#[derive(Debug, Default, Clone)]
pub struct OpenRows {
    open: HashSet<Row>,
    touched: HashSet<Row>,
}

impl OpenRows {
    /// Flip `row`; returns whether it is open now.
    pub fn toggle(&mut self, row: Row) -> bool {
        self.touched.insert(row);
        if self.open.remove(&row) {
            false
        } else {
            self.open.insert(row);
            true
        }
    }

    pub fn is_open(&self, row: Row) -> bool {
        self.open.contains(&row)
    }

    /// The user has toggled `row` at least once (its motion may play).
    pub fn was_toggled(&self, row: Row) -> bool {
        self.touched.contains(&row)
    }
}

/// Quarter turns of the chevron `t` (0..=1) into its move: a closed
/// chevron points right (0), an open one points down (a quarter turn).
pub fn chevron_turn(open: bool, t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    0.25 * if open { t } else { 1. - t }
}

/// What a panel may read (see the module docs).
pub struct PanelCtx<'a> {
    /// The cached rail reading; `None` while the first one is loading.
    pub rail: Option<&'a RailData>,
    /// Name of the current project (the folder's name).
    pub project: &'a str,
    /// Animations are off (the system's reduced motion).
    pub reduce_motion: bool,
    /// What the running session has spent so far (the figure beside the
    /// composer's send button); `None` while it has spent nothing.
    pub session_cost: Option<f64>,
}

/// The persistent state of every panel, held by the dock.
#[derive(Default)]
pub struct Panels {
    pub usage: usage::State,
    pub projects: projects::State,
    pub memory: memory::State,
    pub mcp: mcp::State,
    pub skills: skills::State,
}

impl Panels {
    /// The body of `row`'s panel, framed by [`host`].
    pub fn render(
        &mut self,
        row: Row,
        ctx: &PanelCtx,
        accent: Hsla,
        cx: &mut Context<DashboardDock>,
    ) -> AnyElement {
        let body = match row {
            Row::Global => usage::render(&mut self.usage, ctx, cx),
            Row::Projects => projects::render(&mut self.projects, ctx, cx),
            Row::Memory => memory::render(&mut self.memory, ctx, cx),
            Row::Mcp => mcp::render(&mut self.mcp, ctx, cx),
            Row::Skills => skills::render(&mut self.skills, ctx, cx),
        };
        host(row, accent, ctx.reduce_motion, body)
    }
}

/// The frame every panel gets: an accent edge on the left, the title as a
/// small muted header and the body, rising into place when opened.
pub fn host(row: Row, accent: Hsla, reduce_motion: bool, body: AnyElement) -> AnyElement {
    // The rail gives the wide panels (all but projects) a dark framed box
    // in mono; projects keeps the accent edge on the left. Global brings
    // its own title.
    let wide = !matches!(row, Row::Projects);
    let frame = if wide {
        v_flex()
            .mt(px(3.))
            .mb(px(6.))
            .px(px(10.))
            .py(px(8.))
            .gap(px(6.))
            .rounded(px(6.))
            .border_1()
            .border_color(ui::fg().opacity(0.16))
            .bg(rgba(0x08040c99))
            .font_family(ui::mono())
            .text_size(rems(11.5 / 16.))
            .when(!matches!(row, Row::Global), |d| {
                d.child(h_flex().child(super::widgets::section_header(row.title())))
            })
    } else {
        v_flex()
            .mt_1()
            .mb_1p5()
            .ml(px(6.))
            .pl_2()
            .pr_1()
            .py_1()
            .gap_1p5()
            .border_l_2()
            .border_color(Hsla { a: 0.55, ..accent })
            .child(h_flex().child(super::widgets::section_header(row.title())))
    }
    .child(body);
    if reduce_motion {
        frame.into_any_element()
    } else {
        ui::appear(SharedString::from(format!("{}-panel", row.id())), frame).into_any_element()
    }
}

/// What a panel shows until its real body is written.
pub fn placeholder() -> AnyElement {
    div()
        .text_xs()
        .text_color(ui::muted())
        .child("cargando…")
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::{OpenRows, Row, chevron_turn};

    #[test]
    fn toggling_opens_then_closes_one_row_without_touching_the_others() {
        let mut rows = OpenRows::default();
        assert!(!rows.is_open(Row::Global));
        assert!(rows.toggle(Row::Global));
        assert!(rows.is_open(Row::Global));
        assert!(!rows.is_open(Row::Mcp));
        assert!(rows.toggle(Row::Mcp));
        assert!(!rows.toggle(Row::Global));
        assert!(!rows.is_open(Row::Global));
        assert!(rows.is_open(Row::Mcp));
    }

    #[test]
    fn only_toggled_rows_may_animate() {
        let mut rows = OpenRows::default();
        assert!(!rows.was_toggled(Row::Skills));
        rows.toggle(Row::Skills);
        rows.toggle(Row::Skills);
        assert!(rows.was_toggled(Row::Skills));
        assert!(!rows.was_toggled(Row::Memory));
    }

    #[test]
    fn the_chevron_turns_a_quarter_between_closed_and_open() {
        assert_eq!(chevron_turn(true, 0.), 0.);
        assert_eq!(chevron_turn(true, 1.), 0.25);
        assert_eq!(chevron_turn(false, 0.), 0.25);
        assert_eq!(chevron_turn(false, 1.), 0.);
        assert_eq!(chevron_turn(true, 0.5), 0.125);
        // Out-of-range progress never overshoots.
        assert_eq!(chevron_turn(true, 7.), 0.25);
    }

    #[test]
    fn every_row_has_its_own_id_and_spanish_title() {
        let ids: HashSet<_> = Row::ALL.iter().map(|r| r.id()).collect();
        assert_eq!(ids.len(), 5);
        assert_eq!(Row::Projects.title(), "INVERSIÓN POR PROYECTO");
        assert_eq!(Row::Mcp.hint(false), "Ver los servidores MCP");
        assert_eq!(Row::Mcp.hint(true), "Ocultar los servidores MCP");
    }
}
