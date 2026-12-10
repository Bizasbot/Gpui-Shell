//! The session's side of the docked Dashboard panel (`features::dashboard`):
//! its cards, each fed by a live session read. The panel draws the header
//! around this body. Styled after Gentleman-Terminal's rail: accent-colored
//! title chips, one accent per card, mini progress bars for context and todo.

use pi_rpc::desktop_rpc::{
    ReviewEffective, ReviewScope, ReviewSetting, ReviewSource, SessionChangedFile,
};
use std::collections::HashSet;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    div, FontWeight, Hsla, ParentElement as _, Styled,
};
use gpui_kit::*;

use gentle_core::activity::format_cost;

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
    pub(crate) fn render_dashboard_cards(
        &self,
        visible: &HashSet<String>,
        collapsed: &HashSet<String>,
        on_toggle: Rc<dyn Fn(&str, &mut Window, &mut App)>,
    ) -> AnyElement {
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
            let title = card.title;
            let is_collapsed = collapsed.contains(title);
            let on_toggle = on_toggle.clone();
            let mut card_el = v_flex()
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
                                .child(title),
                        )
                        .child(div().flex_1())
                        .child(
                            Button::new(SharedString::from(format!("dash-expand-{title}")))
                                .ghost()
                                .xsmall()
                                .icon(Icon::new(if is_collapsed {
                                    IconName::ChevronRight
                                } else {
                                    IconName::ChevronDown
                                }))
                                .tooltip(if is_collapsed {
                                    "Expand card"
                                } else {
                                    "Collapse card"
                                })
                                .on_click(move |_, window, cx| on_toggle(title, window, cx)),
                        ),
                );
            if let Some((pct, label)) = &card.progress {
                let fill_px = pct.clamp(0., 100.) * 0.6;
                card_el = card_el.child(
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
            if !is_collapsed {
                card_el = card_el.children(
                    card.rows
                        .into_iter()
                        .map(|(label, value)| render_card_row(label, value)),
                );
            }
            root = root.child(card_el);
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

    pub(crate) fn dashboard_review_changing(&self) -> bool {
        self.desktop.review().changing()
    }

    /// `(enabled, title, message)` of the confirmation the peer is waiting
    /// on, so the panel can answer it in place.
    pub(crate) fn dashboard_review_confirmation(&self) -> Option<(bool, String, String)> {
        self.desktop
            .review()
            .confirmation()
            .map(|c| (c.enabled, c.title.clone(), c.message.clone()))
    }

    /// Flip RDD in the scope that actually decides the effective state: a
    /// machine-wide (Global) setting wins over the clone's, so turning
    /// "off" only the clone would leave RDD on. Mirrors the review chip's
    /// rows in `view/review.rs` (`clone_target` / `global_target`).
    pub(crate) fn dashboard_review_request(&mut self, cx: &mut Context<Self>) {
        let Some(mode) = self.desktop.review().mode().copied() else {
            return;
        };
        let on = mode.effective == ReviewEffective::Enabled;
        let (target, scope) = if mode.source == ReviewSource::Global {
            (mode.scopes.global != ReviewSetting::Enabled, ReviewScope::Global)
        } else {
            (!on, ReviewScope::Clone)
        };
        self.request_review_mode(target, scope, cx);
    }

    /// A turn is running or waiting on the user right now.
    fn dashboard_turn_live(&self) -> bool {
        self.is_running() || self.needs_you()
    }

    /// Current work only: a live turn, an open todo or a working helper.
    /// Finished work (all todos done, helpers idle) is "sin uso".
    pub(crate) fn dashboard_session_in_use(&self) -> bool {
        self.dashboard_turn_live()
            || self
                .desktop
                .sections()
                .todo()
                .into_iter()
                .flatten()
                .any(|task| is_open_todo(&task.status))
            || self.helpers().iter().any(|h| h.is_active())
    }

    /// Every card from the session's live reads.
    fn dashboard_cards(&self) -> Vec<DashCard> {
        let in_use = self.dashboard_session_in_use();
        let turn_live = self.dashboard_turn_live();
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

        // SESSION card: cwd, project, perfil activo. Context solo en la
        // barra; phase solo en ODD: nunca dos veces.
        let mut session = vec![
            ("where".to_string(), cwd.clone()),
            ("project".to_string(), project.clone()),
        ];
        if let Some(profile) = self.session_profile() {
            session.push(("perfil".to_string(), profile.to_string()));
        }
        if !in_use {
            session.push(("estado".to_string(), "sin uso".to_string()));
        }

        // HEADS-UP card: what needs attention right now.
        let mut heads_up: Vec<(String, String)> = Vec::new();
        if turn_live {
            if let Some(a) = activity {
                if a.blocked_label.is_some() {
                    heads_up.push(("bloqueado".into(), a.blocked_label.clone().unwrap_or_default()));
                } else if !a.label.is_empty() {
                    heads_up.push(("actividad".into(), a.label.clone()));
                }
            }
        }
        if heads_up.is_empty() {
            heads_up.push(("—".into(), if turn_live { "sin avisos".into() } else { "sin uso".into() }));
        }

        // ODD card: the current phase from the session feed.
        let odd = if turn_live {
            vec![
                (
                    "fase".into(),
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
                "reseña".into(),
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

        // AGENTS card: tally plus one row per working helper, so active
        // subagents are visible here, not only in the Agents panel.
        let tally = self.agents_tally();
        let helpers = self.helpers();
        let active_helpers: Vec<_> = helpers.iter().filter(|h| h.is_active()).collect();
        let mut agents: Vec<(String, String)> = Vec::new();
        if tally.active > 0 || turn_live {
            agents.push(("ayudantes".into(), {
                let mut summary = format!("{} activos · {} hechos", tally.active, tally.done);
                if let Some(cost) = tally.cost {
                    summary.push_str(&format!(" · {}", format_cost(cost)));
                }
                summary
            }));
        }
        for helper in active_helpers.iter().take(6) {
            let name = helper
                .label()
                .map(|l| l.to_string())
                .unwrap_or_else(|| helper.agent().to_string());
            let step = helper.last_step().unwrap_or_default();
            let status = status_es(helper.status());
            let value = if step.is_empty() {
                status
            } else {
                format!("{status} · {step}")
            };
            agents.push((name, value));
        }
        if active_helpers.len() > 6 {
            agents.push((
                "…".into(),
                format!("+{} más en curso", active_helpers.len() - 6),
            ));
        }
        if turn_live
            && let Some(a) = activity
            && a.agents > 0
            && tally.active == 0
        {
            agents.push(("en vivo".into(), format!("{} en curso", a.agents)));
        }
        if agents.is_empty() {
            agents.push(("—".into(), "sin uso".into()));
        }

        // TODO card: progress bar + live task list.
        let all_todo: Vec<(String, String)> = if in_use {
            sections
                .todo()
                .into_iter()
                .flatten()
                .map(|task| (task.status.clone(), task.title.clone()))
                .collect()
        } else {
            Vec::new()
        };
        let done_count = all_todo.iter().filter(|(s, _)| !is_open_todo(s)).count();
        let total_count = all_todo.len();
        // Only open items are listed; finished ones just count in the bar.
        let todo_items: Vec<(String, String)> = all_todo
            .into_iter()
            .filter(|(s, _)| is_open_todo(s))
            .map(|(s, title)| (status_es(&s), title))
            .collect();
        let todo_card = if !todo_items.is_empty() {
            let pct = (done_count as f64 / total_count as f64) * 100.0;
            let label = format!("{}% · {}/{}", pct.round() as i64, done_count, total_count);
            let label_clone = label.clone();
            let all = todo_items.clone();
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
        let changes = if turn_live {
            match sections.changes() {
                Some(changes) => {
                    let summary = &changes.summary;
                    let mut rows = vec![(
                        "total".into(),
                        format!(
                            "{} archivos · +{} -{}",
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

/// A task or helper status as the panel writes it; a status we have no word
/// for is shown as the server sent it.
fn status_es(status: &str) -> String {
    match status {
        "pending" | "queued" => "pendiente",
        "in_progress" | "running" | "working" => "en curso",
        "blocked" => "bloqueada",
        "done" | "completed" => "hecho",
        "failed" | "error" => "fallida",
        "dropped" => "descartada",
        "cancelled" | "canceled" => "cancelada",
        "skipped" => "omitida",
        other => other,
    }
    .to_string()
}

/// Todo states that are not finished yet.
fn is_open_todo(status: &str) -> bool {
    !matches!(status, "done" | "dropped" | "cancelled" | "completed")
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

#[cfg(test)]
mod tests {
    use super::{is_open_todo, status_es};

    #[test]
    fn statuses_are_written_in_spanish_and_unknown_ones_pass_through() {
        assert_eq!(status_es("in_progress"), "en curso");
        assert_eq!(status_es("done"), "hecho");
        assert_eq!(status_es("pending"), "pendiente");
        assert_eq!(status_es("waiting-on-moon"), "waiting-on-moon");
    }

    #[test]
    fn finished_todos_are_not_open() {
        for s in ["done", "dropped", "cancelled", "completed"] {
            assert!(!is_open_todo(s), "{s}");
        }
        for s in ["pending", "in_progress", "blocked"] {
            assert!(is_open_todo(s), "{s}");
        }
    }
}
