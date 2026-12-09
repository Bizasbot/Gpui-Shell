//! The session's side of the docked Dashboard panel (`features::dashboard`):
//! its cards, each fed by a live session read. The panel draws the header
//! around this body. Styled after Gentleman-Terminal's rail: accent-colored
//! title chips, one accent per card, mini progress bars for context and todo.

use pi_rpc::desktop_rpc::SessionChangedFile;
use std::collections::HashSet;

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    div, FontWeight, Hsla, ParentElement as _, Styled,
};
use gpui_kit::*;

use super::SessionView;
use crate::shared::ui;

/// One card: its title, accent color, optional progress (0..=100), and rows
/// of `label  value`.
pub struct DashCard {
    pub title: &'static str,
    pub accent: Hsla,
    pub progress: Option<(f64, String)>, // (percent, label) mini progress bar
    pub rows: Vec<(String, String)>,
}

/// Alpha helper.
fn with_alpha(c: Hsla, a: f32) -> Hsla {
    let mut c = c;
    c.a = a;
    c
}

impl SessionView {
    /// The docked panel's body: every card, in a fixed order; a card with
    /// nothing to say keeps one quiet row instead of disappearing.
    pub(crate) fn render_dashboard_cards(&self, visible: &HashSet<String>) -> AnyElement {
        let mut root = v_flex().size_full().min_h_0().p_2().gap_2();
        if !self.dashboard_session_in_use() {
            root = root.child(
                div()
                    .px_2()
                    .py_2()
                    .text_xs()
                    .text_color(ui::muted())
                    .child("sin actividad — abrí o usá una sesión para ver datos en vivo"),
            );
        }
        for card in self.dashboard_cards()
            .into_iter()
            .filter(|card| visible.contains(card.title))
        {
            let accent = card.accent;
            root = root.child(
                v_flex()
                    .px_2()
                    .py_1p5()
                    .rounded_md()
                    .border_1()
                    .border_color(with_alpha(accent, 0.35))
                    .bg(with_alpha(accent, 0.06))
                    .gap_1()
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .w(rems(10. / 16.))
                                    .h(rems(10. / 16.))
                                    .bg(accent),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(ui::fg())
                                    .child(card.title),
                            ),
                    ),
            );
            if let Some((pct, label)) = &card.progress {
                let fill_px = pct.clamp(0., 100.) * 0.6;
                root = root.child(
                    v_flex()
                        .gap_0p5()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .text_xs()
                                .text_color(ui::muted())
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .w(rems(56. / 16.))
                                        .child("progreso"),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .border_1()
                                        .border_color(ui::border())
                                        .rounded_sm()
                                        .h(rems(6. / 16.))
                                        .overflow_hidden()
                                        .child(
                                            div()
                                                .h_full()
                                                .w(px(fill_px as f32))
                                                .bg(accent),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(ui::fg())
                                        .child(label.clone()),
                                ),
                        )
                        .into_any_element(),
                );
            }
            root = root.children(
                card.rows
                    .into_iter()
                    .map(|(label, value)| render_card_row(label, value)),
            );
        }
        root.into_any_element()
    }

    pub(crate) fn dashboard_review_mode(&self) -> Option<bool> {
        let mode = self.desktop.review().mode()?;
        Some(matches!(mode.effective, pi_rpc::desktop_rpc::ReviewEffective::Enabled))
    }

    pub(crate) fn dashboard_review_supported(&self) -> bool {
        self.desktop.review().mode().is_some()
    }

    pub(crate) fn dashboard_session_in_use(&self) -> bool {
        self.is_running()
            || self.needs_you()
            || self.desktop.sections().feed_activity().is_some()
            || self.desktop.sections().todo().is_some()
            || self.desktop.sections().changes().is_some()
            || self.desktop.sections().context().is_some()
    }

    /// Every card from the session's live reads.
    fn dashboard_cards(&self) -> Vec<DashCard> {
        let in_use = self.dashboard_session_in_use();
        let cwd = self.cwd().display().to_string();
        let project = self
            .cwd()
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| cwd.clone());

        let sections = self.desktop.sections();
        let activity = sections.feed_activity();

        // Context percent / tokens for SESSION progress bar.
        let context_pct = sections
            .context()
            .and_then(|o| o.and_then(|c| c.percent));
        let context_tokens = sections
            .context()
            .and_then(|o| o.and_then(|c| c.tokens));
        let context_label = match (context_pct, context_tokens) {
            (Some(p), Some(t)) => format!("{}% · {}k", p.round() as i64, t / 1024),
            (Some(p), None) => format!("{}% · 0k", p.round() as i64),
            (None, Some(t)) => format!("— · {}k", t / 1024),
            (None, None) => "— · 0k".into(),
        };
        let context_label_clone = context_label.clone();

        // SESSION card: cwd, project, context, model, phase.
        let mut session = vec![
            ("where".to_string(), cwd.clone()),
            ("project".to_string(), project.clone()),
            ("context".to_string(), context_label),
        ];
        if let Some(model) = self.models.current.as_ref() {
            session.push(("model".to_string(), model.id.clone()));
        }
        if let Some(phase) = sections.phase_label() {
            session.push(("phase".to_string(), phase.to_string()));
        }
        if !in_use {
            session.push(("estado".to_string(), "sin uso".to_string()));
        }

        // HEADS-UP card: what needs attention right now.
        let mut heads_up: Vec<(String, String)> = Vec::new();
        if in_use {
            if let Some(a) = activity {
                if a.blocked_label.is_some() {
                    heads_up.push(("blocked".into(), a.blocked_label.clone().unwrap_or_default()));
                } else if !a.label.is_empty() {
                    heads_up.push(("activity".into(), a.label.clone()));
                }
            }
        }
        if heads_up.is_empty() {
            heads_up.push(("—".into(), if in_use { "sin avisos".into() } else { "sin uso".into() }));
        }

        // ODD card: the current phase from the session feed.
        let odd = if in_use {
            vec![
                (
                    "phase".into(),
                    sections
                        .phase_label()
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| "espera".into()),
                ),
                (
                    "odd".into(),
                    activity
                        .map(|a| a.label.clone())
                        .unwrap_or_else(|| "sin actividad reportada".into()),
                ),
            ]
        } else {
            vec![("—".into(), "sin uso".into())]
        };

        // RDD card: the review-mode watch state reported by the peer.
        let rdd_enabled = self.dashboard_review_mode();
        let rdd = vec![
            (
                "review".into(),
                sections
                    .review_feed()
                    .map(|r| r.label.clone())
                    .unwrap_or_else(|| "sin reseña".into()),
            ),
            (
                "estado".into(),
                match rdd_enabled {
                    Some(true) => "activado".into(),
                    Some(false) => "desactivado".into(),
                    None => "no disponible".into(),
                },
            ),
        ];

        // AGENTS card: the helpers tally.
        let tally = self.agents_tally();
        let agents = vec![("helpers".into(), tally.summary())];

        // TODO card: progress bar + live task list.
        let todo_items: Vec<(String, String)> = if in_use {
            sections
                .todo()
                .into_iter()
                .flatten()
                .map(|task| (task.status.clone(), task.title.clone()))
                .collect()
        } else {
            Vec::new()
        };
        let done_count = todo_items.iter().filter(|(s, _)| s == "done").count();
        let total_count = todo_items.len();
        let todo_card = if total_count > 0 {
            let pct = (done_count as f64 / total_count as f64) * 100.0;
            let label = format!("{}% · {}/{}", pct.round() as i64, done_count, total_count);
            let label_clone = label.clone();
            let mut all = vec![("progreso".into(), label)];
            all.extend(todo_items.clone());
            DashCard {
                title: "TODO",
                accent: card_accent("TODO"),
                progress: Some((pct, label_clone)),
                rows: all,
            }
        } else {
            DashCard {
                title: "TODO",
                accent: card_accent("TODO"),
                progress: None,
                rows: vec![("—".into(), if in_use { "sin tareas".into() } else { "sin uso".into() })],
            }
        };

        // Files·Changes card: the session's changed files.
        let changes = if in_use {
            match sections.changes() {
                Some(changes) => {
                    let summary = &changes.summary;
                    let mut rows = vec![(
                        "total".into(),
                        format!(
                            "{} files · +{} -{}",
                            summary.files, summary.added, summary.deleted
                        ),
                    )];
                    rows.extend(changes.files.iter().take(8).map(changed_row));
                    if changes.truncated {
                        rows.push(("…".into(), "lista truncada".into()));
                    }
                    rows
                }
                None => vec![("total".into(), "sin cambios leídos".into())],
            }
        } else {
            vec![("—".into(), "sin uso".into())]
        };

        vec![
            DashCard {
                title: "SESSION",
                accent: card_accent("SESSION"),
                progress: context_pct.map(|p| (p, context_label_clone.clone())),
                rows: session,
            },
            DashCard {
                title: "HEADS-UP",
                accent: card_accent("HEADS-UP"),
                progress: None,
                rows: heads_up,
            },
            DashCard {
                title: "ODD",
                accent: card_accent("ODD"),
                progress: None,
                rows: odd,
            },
            DashCard {
                title: "RDD",
                accent: card_accent("RDD"),
                progress: None,
                rows: rdd,
            },
            DashCard {
                title: "AGENTS",
                accent: card_accent("AGENTS"),
                progress: None,
                rows: agents,
            },
            todo_card,
            DashCard {
                title: "FILES·CHANGES",
                accent: card_accent("FILES·CHANGES"),
                progress: None,
                rows: changes,
            },
        ]
    }
}

/// Accent color per card, matching Gentleman-Terminal's rail.
fn card_accent(title: &str) -> Hsla {
    match title {
        "SESSION" => rgb(0xD946EF).into(), // rosa/magenta
        "HEADS-UP" => rgb(0xF59E0B).into(), // ámbar
        "ODD" => rgb(0x7C3AED).into(),      // púrpura
        "RDD" => rgb(0x2563EB).into(),      // azul
        "AGENTS" => rgb(0x10B981).into(),   // verde
        "TODO" => rgb(0xFB923C).into(),     // naranja
        "FILES·CHANGES" => rgb(0x0D9488).into(), // teal
        _ => ui::accent(),
    }
}

/// One row of `label  value`: label muted at left, value at right.
fn render_card_row(label: String, value: String) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap_2()
        .text_xs()
        .child(
            div()
                .w(rems(56. / 16.))
                .flex_shrink_0()
                .text_color(ui::muted())
                .child(label),
        )
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_color(ui::fg())
                .child(value),
        )
        .into_any_element()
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
