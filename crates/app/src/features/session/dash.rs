//! The session's side of the docked Dashboard panel (`features::dashboard`):
//! its cards, each fed by a live session read. The panel draws the header
//! around this body.

use pi_rpc::desktop_rpc::SessionChangedFile;
use std::collections::HashSet;

use gpui_kit::component::v_flex;
use gpui_kit::*;

use super::SessionView;
use crate::shared::ui;

/// One card: its title and rows of `label  value`.
pub struct DashCard {
    pub title: &'static str,
    pub rows: Vec<(String, String)>,
}

impl SessionView {
    /// The docked panel's body: every card, in a fixed order; a card with
    /// nothing to say keeps one quiet row instead of disappearing.
    pub(crate) fn render_dashboard_cards(&self, visible: &HashSet<String>) -> AnyElement {
        let mut root = v_flex().size_full().min_h_0().p_2().gap_2();
        for card in self.dashboard_cards()
            .into_iter()
            .filter(|card| visible.contains(card.title))
        {
            root = root.child(
                v_flex()
                    .px_2()
                    .py_1p5()
                    .rounded_md()
                    .border_1()
                    .border_color(ui::border())
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(ui::muted())
                            .child(card.title),
                    )
                    .children(
                        card.rows
                            .into_iter()
                            .map(|(label, value)| {
                                div()
                                    .flex()
                                    .gap_2()
                                    .text_xs()
                                    .child(
                                        div()
                                            .w(rems(52. / 16.))
                                            .flex_shrink_0()
                                            .text_color(ui::muted())
                                            .child(label),
                                    )
                                    .child(
                                        div().min_w_0().truncate().text_color(ui::fg()).child(value),
                                    )
                            }),
                    ),
            );
        }
        root.into_any_element()
    }

    /// Every card from the session's live reads; `cx` reads helpers.
    fn dashboard_cards(&self) -> Vec<DashCard> {
        let cwd = self.cwd().display().to_string();
        let project = self
            .cwd()
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| cwd.clone());

        // SESSION card: cwd, project, context, model.
        let mut session = vec![
            ("where".to_string(), cwd.clone()),
            ("project".to_string(), project.clone()),
        ];
        let sections = self.desktop.sections();
        match sections.context() {
            Some(Some(context)) => {
                let pct = context
                    .percent
                    .map(|p| format!("{}%", p.round() as i64))
                    .unwrap_or_else(|| "—".into());
                let tokens = context
                    .tokens
                    .map(|t| format!("{}k", t / 1024))
                    .unwrap_or_else(|| "0k".into());
                session.push(("context".to_string(), format!("{pct} · {tokens}")));
            }
            _ => session.push(("context".to_string(), "—".into())),
        }
        if let Some(model) = self.models.current.as_ref() {
            session.push(("model".to_string(), model.id.clone()));
        }
        if let Some(phase) = sections.phase_label() {
            session.push(("phase".to_string(), phase.to_string()));
        }

        // HEADS-UP card: what needs attention right now.
        let mut heads_up: Vec<(String, String)> = Vec::new();
        if let Some(activity) = sections.feed_activity() {
            if activity.blocked_label.is_some() {
                heads_up.push(("blocked".into(), activity.blocked_label.clone().unwrap_or_default()));
            }
        }
        if heads_up.is_empty() {
            heads_up.push(("—".into(), "sin avisos".into()));
        }

        // ODD card: the current phase from the session feed.
        let odd = vec![
            (
                "phase".into(),
                sections
                    .phase_label()
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| "espera".into()),
            ),
            (
                "odd".into(),
                sections
                    .feed_activity()
                    .map(|a| a.label.clone())
                    .unwrap_or_else(|| "sin actividad reportada".into()),
            ),
        ];

        // RDD card: the review-mode watch state reported by the peer.
        let rdd = vec![(
            "review".into(),
            sections
                .review_feed()
                .map(|r| r.label.clone())
                .unwrap_or_else(|| "sin reseña".into()),
        )];

        // AGENTS card: the helpers tally.
        let tally = self.agents_tally();
        let agents = vec![(
            "helpers".into(),
            tally.summary(),
        )];

        // TODO card: the live task list.
        let todo_rows: Vec<(String, String)> = sections
            .todo()
            .into_iter()
            .flatten()
            .map(|task| (task.status.clone(), task.title.clone()))
            .collect();

        // Files·Changes card: the session's changed files.
        let changes = match sections.changes() {
            Some(changes) => {
                let summary = &changes.summary;
                let mut rows = vec![(
                    "total".into(),
                    format!(
                        "{} files · +{} -{}",
                        summary.files, summary.added, summary.deleted
                    ),
                )];
                rows.extend(
                    changes
                        .files
                        .iter()
                        .take(8)
                        .map(changed_row),
                );
                if changes.truncated {
                    rows.push(("…".into(), "lista truncada".into()));
                }
                rows
            }
            None => vec![("total".into(), "sin cambios leídos".into())],
        };

        vec![
            DashCard { title: "SESSION", rows: session },
            DashCard { title: "HEADS-UP", rows: heads_up },
            DashCard { title: "ODD", rows: odd },
            DashCard { title: "RDD", rows: rdd },
            DashCard { title: "AGENTS", rows: agents },
            DashCard { title: "TODO", rows: if todo_rows.is_empty() { vec![("—".into(), "sin tareas".into())] } else { todo_rows } },
            DashCard { title: "FILES·CHANGES", rows: changes },
        ]
    }
}

/// One changed file row: `path  +added -deleted status`.
fn changed_row(file: &SessionChangedFile) -> (String, String) {
    let mut delta = String::new();
    if let Some(added) = file.added {
        delta.push_str(&format!("+{added} "));
    }
    if let Some(deleted) = file.deleted {
        delta.push_str(&format!("-{deleted}"));
    }
    (
        file.path.clone(),
        delta.trim().to_string(),
    )
}
