//! What the dock hands the session's card builder (`session/dash.rs`) so the
//! rows it draws can be interactive: which rows are open, what a click does
//! and the detail panels already built for the open ones. The session owns
//! the data, the dock the state; this is the seam between them.

use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

use gpui_kit::*;

use super::panels::{OpenRows, Row};
use super::rail_card;

/// Toggles a row's panel; runs on the dock.
pub type OnRow = Rc<dyn Fn(Row, &mut Window, &mut App)>;

/// The folder's name, as the SESSION card's project row writes it.
pub fn project_name(cwd: &Path) -> String {
    cwd.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| cwd.display().to_string())
}

/// The FILES·CHANGES card's state, owned copy for one frame.
pub struct FilesUi {
    pub tab: super::files_card::Tab,
    pub tree: bool,
    pub collapsed: std::collections::HashSet<String>,
    pub dir: String,
    pub items: Option<Vec<super::files_card::Item>>,
    pub on_action: super::files_card::OnAction,
}

pub struct RailUi {
    pub rows: OpenRows,
    pub on_row: OnRow,
    pub reduce_motion: bool,
    /// Built panels of the open rows, taken by the row that shows them.
    pub details: HashMap<Row, AnyElement>,
    /// The mcp row's live pieces (dot, "N/M conectados", pips, ⚡), taken
    /// by the row; `None` until the server list is known.
    pub mcp_head: Option<Vec<AnyElement>>,
    /// The skills as the open SKILLS panel counts them; `None` until it has
    /// read them (the row then shows the rail's reading).
    pub skills_counts: Option<gentle_core::rail_data::skill_usage::Counts>,
    /// Pieces for a card's top edge (the ODD and RDD switches), by title.
    pub headers: HashMap<&'static str, AnyElement>,
    /// The RDD layers card, built while its caret has it open.
    pub rdd_layers: Option<AnyElement>,
    /// ODD is turned on; off, its card only says so.
    pub odd_on: bool,
    /// The TODO list shows every row instead of a window.
    /// How long the ODD phase has been the same, for its clock.
    pub phase_elapsed_ms: Option<u64>,
    /// The FILES·CHANGES card's state and what it calls.
    pub files: FilesUi,
    pub todo_expanded: bool,
    pub on_todo: rail_card::OnAction,
}

impl RailUi {
    /// An expandable SESSION row: `pieces` after the label, a chevron that
    /// turns and, when open, `row`'s panel underneath.
    pub fn row(&mut self, row: Row, label: &str, pieces: Vec<AnyElement>) -> AnyElement {
        let on_row = self.on_row.clone();
        rail_card::expandable_row(
            row.id(),
            label,
            pieces,
            rail_card::Expand {
                open: self.rows.is_open(row),
                animate: self.rows.was_toggled(row) && !self.reduce_motion,
                hint: row.hint(self.rows.is_open(row)),
                on_toggle: Rc::new(move |window, cx| on_row(row, window, cx)),
                detail: self.details.remove(&row),
            },
        )
    }
}
