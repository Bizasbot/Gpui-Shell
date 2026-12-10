//! The session's side of the docked Dashboard panel (`features::dashboard`):
//! its cards, each fed by a live session read. The panel draws the header
//! around this body. Styled after Gentleman-Terminal's rail: accent-colored
//! title chips, one accent per card, mini progress bars for context and todo.

use pi_rpc::desktop_rpc::{
    ReviewEffective, ReviewScope, ReviewSetting, ReviewSource,
};
use std::collections::HashSet;

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;

use gentle_core::activity::format_cost;
use gentle_core::rail_data::fmt_tokens;

use super::SessionView;
use crate::features::dashboard::panels::Row;
use crate::features::dashboard::rail_card;
use crate::features::dashboard::files_card;
use crate::features::dashboard::live;
use gentle_core::rail_data::changes_tree::Change;
use crate::features::dashboard::todo_window;
use crate::features::dashboard::rdd_layers::{Layer, layers};
use crate::features::dashboard::rail_ui::{self, RailUi};
use crate::features::dashboard::rail_source::RailData;
use crate::shared::ui;

/// One card: its title, accent color, optional progress (0..=100), and rows
/// of `label  value`.
pub struct DashCard {
    pub title: &'static str,
    pub accent: Hsla,
    pub progress: Option<(f64, String)>, // (percent, label) mini progress bar
    pub rows: Vec<(String, String)>,
    /// Rows built by hand (pills, dots, chevrons), after `rows`.
    pub custom: Vec<AnyElement>,
}

impl SessionView {
    /// The docked panel's body: every card, in a fixed order; a card with
    /// nothing to say keeps one quiet row instead of disappearing.
    pub(crate) fn render_dashboard_cards(
        &self,
        visible: &HashSet<String>,
        collapsed: &HashSet<String>,
        on_toggle: rail_card::OnToggle,
        rail: Option<&RailData>,
        rail_ui: &mut RailUi,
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
        for card in self
            .dashboard_cards(rail, rail_ui)
            .into_iter()
            .filter(|card| visible.contains(card.title))
        {
            let accent = card.accent;
            let header = rail_ui.headers.remove(card.title);
            let mut body: Vec<AnyElement> = Vec::new();
            if let Some((pct, label)) = &card.progress {
                body.push(
                    h_flex()
                        .items_center()
                        .gap_2()
                        .text_xs()
                        .child(
                            div()
                                .w(rems(68. / 16.))
                                .flex_shrink_0()
                                .text_color(ui::muted())
                                .child("progreso"),
                        )
                        .child(rail_card::bar(*pct, accent))
                        .child(div().text_color(ui::fg()).child(label.clone()))
                        .into_any_element(),
                );
            }
            body.extend(
                card.rows
                    .into_iter()
                    .map(|(label, value)| rail_card::text_row(label, value)),
            );
            body.extend(card.custom);
            root = root.child(rail_card::frame(
                card.title,
                accent,
                collapsed.contains(card.title),
                on_toggle.clone(),
                header,
                body,
            ));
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

    /// The ODD phase label, while a turn is live and the feed reports one.
    pub(crate) fn dashboard_phase(&self) -> Option<String> {
        let phase = self.desktop.sections().phase_label();
        phase.filter(|_| self.dashboard_turn_live()).map(str::to_string)
    }

    /// Flip RDD in the scope that actually decides the effective state: a
    /// machine-wide (Global) setting wins over the clone's, so turning
    /// "off" only the clone would leave RDD on. Mirrors the review chip's
    /// rows in `view/review.rs` (`clone_target` / `global_target`).
    /// The two RDD layers, for the card the caret opens.
    pub(crate) fn dashboard_review_layers(&self) -> Option<[Layer; 2]> {
        self.desktop.review().mode().map(layers)
    }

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

    /// What this session has spent so far: the cost the composer's usage chip
    /// shows; `None` while it is zero.
    pub(crate) fn dashboard_session_cost(&self) -> Option<f64> {
        Some(self.usage.cost).filter(|c| *c > 0.0)
    }

    /// The Gentle Shell version this tab's backend reported: the one its
    /// banner shows, for the Dashboard's version badge.
    pub(crate) fn dashboard_shell_version(&self) -> Option<String> {
        self.backend.version.clone()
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

    /// What this session is doing, for the Dashboard's animated banner.
    pub(crate) fn hero_pulse(&self, id: u64) -> gentle_core::hero_activity::SessionPulse {
        let helpers = self.helpers().iter().filter(|h| h.is_active()).count();
        gentle_core::hero_activity::SessionPulse::of(
            id,
            &self.transcript,
            self.needs_you(),
            helpers,
            self.dashboard_session_in_use(),
        )
    }

    /// Every card from the session's live reads.
    fn dashboard_cards(&self, rail: Option<&RailData>, rail_ui: &mut RailUi) -> Vec<DashCard> {
        let in_use = self.dashboard_session_in_use();
        let turn_live = self.dashboard_turn_live();
        let cwd = self.cwd().display().to_string();
        let project = rail_ui::project_name(self.cwd());

        let sections = self.desktop.sections();
        let activity = sections.feed_activity();

        // Context percent / tokens for SESSION progress bar.
        let context_pct = sections
            .context()
            .and_then(|o| o.and_then(|c| c.percent));
        let context_tokens = sections
            .context()
            .and_then(|o| o.and_then(|c| c.tokens));

        // SESSION card: the rail's rows. The numbers come from `rail` (read
        // off the UI thread); `None` is "still loading".
        let session_accent = card_accent("SESSION");
        let mut session = vec![
            rail_card::rich_row(
                "dash-row-where",
                "dónde",
                vec![rail_card::text(cwd.clone())],
            ),
            rail_card::rich_row(
                "dash-row-project",
                "proyecto",
                {
                    let mut pieces = vec![rail_card::text(project.clone())];
                    if let Some(branch) = rail.and_then(|r| r.branch.clone()) {
                        pieces.push(
                            div()
                                .flex_shrink_0()
                                .text_color(session_accent)
                                .child(format!("⎇ {branch}"))
                                .into_any_element(),
                        );
                    }
                    pieces
                },
            ),
            rail_card::rich_row(
                "dash-row-context",
                "contexto",
                context_pieces(context_pct, context_tokens, session_accent),
            ),
        ];
        if let Some(profile) = self.session_profile() {
            session.push(rail_card::rich_row(
                "dash-row-profile",
                "perfil",
                vec![rail_card::text(profile.to_string())],
            ));
        }
        session.extend(rail_rows(rail, &project, rail_ui));
        if !in_use {
            session.push(rail_card::text_row("estado".into(), "sin uso".into()));
        }

        // HEADS-UP card: what needs attention right now.
        let mut heads_up: Vec<(String, String)> = Vec::new();
        if turn_live && let Some(a) = activity {
            if a.blocked_label.is_some() {
                heads_up.push(("bloqueado".into(), a.blocked_label.clone().unwrap_or_default()));
            } else if !a.label.is_empty() {
                heads_up.push(("actividad".into(), a.label.clone()));
            }
        }
        if heads_up.is_empty() {
            heads_up.push(("—".into(), if turn_live { "sin avisos".into() } else { "sin uso".into() }));
        }

        // ODD card: the current phase from the session feed.
        let odd_accent = card_accent("ODD");
        let mut odd_custom = Vec::new();
        let odd = if !rail_ui.odd_on {
            vec![("—".into(), "desactivado".into())]
        } else if turn_live {
            let mut phase = vec![
                live::orb(odd_accent, rail_ui.reduce_motion),
                rail_card::text(sections.phase_label().unwrap_or("espera")),
            ];
            phase.extend(rail_ui.phase_elapsed_ms.map(live::live_clock));
            odd_custom.push(rail_card::rich_row("dash-odd-phase", "fase", phase));
            vec![(
                "odd".into(),
                activity
                    .map(|a| a.label.clone())
                    .unwrap_or_else(|| "sin actividad reportada".into()),
            )]
        } else {
            vec![("—".into(), "sin uso".into())]
        };

        // RDD card: the review-mode watch state reported by the peer.
        let rdd_enabled = self.dashboard_review_mode();
        let mut rdd_custom = Vec::new();
        if let Some(layers) = rail_ui.rdd_layers.take() {
            rdd_custom.push(layers);
        }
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
        let agents_accent = card_accent("AGENTS");
        let now = super::agents::now_ms();
        let mut agents: Vec<AnyElement> = Vec::new();
        if tally.active > 0 || turn_live {
            let mut summary = format!("{} activos · {} hechos", tally.active, tally.done);
            if let Some(cost) = tally.cost {
                summary.push_str(&format!(" · {}", format_cost(cost)));
            }
            agents.push(rail_card::text_row("ayudantes".into(), summary));
        }
        for (i, helper) in active_helpers.iter().take(6).enumerate() {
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
            let mut pieces = vec![
                live::orb(agents_accent, rail_ui.reduce_motion),
                rail_card::text(value),
            ];
            pieces.extend(helper.elapsed_ms(now).map(live::live_clock));
            agents.push(rail_card::rich_row(("dash-agent", i), &name, pieces));
        }
        if active_helpers.len() > 6 {
            agents.push(rail_card::text_row(
                "…".into(),
                format!("+{} más en curso", active_helpers.len() - 6),
            ));
        }
        if turn_live
            && let Some(a) = activity
            && a.agents > 0
            && tally.active == 0
        {
            agents.push(rail_card::text_row(
                "en vivo".into(),
                format!("{} en curso", a.agents),
            ));
        }
        if agents.is_empty() {
            agents.push(rail_card::text_row("—".into(), "sin uso".into()));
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
            .collect();
        let todo_card = if !todo_items.is_empty() {
            let pct = (done_count as f64 / total_count as f64) * 100.0;
            let label = format!("{}% · {}/{}", pct.round() as i64, done_count, total_count);
            let label_clone = label.clone();
            let accent = card_accent("TODO");
            let list = todo_items
                .into_iter()
                .enumerate()
                .map(|(i, (status, title))| {
                    if !live::is_running(&status) {
                        return rail_card::text_row(status_es(&status), title);
                    }
                    let pieces = vec![
                        live::orb(accent, rail_ui.reduce_motion),
                        rail_card::text(title),
                    ];
                    let row = rail_card::row_box(("dash-todo-cur", i), &status_es(&status), pieces);
                    live::current_wash(row, accent, rail_ui.reduce_motion)
                })
                .collect();
            DashCard {
                title: "TODO",
                accent,
                progress: Some((pct, label_clone)),
                rows: Vec::new(),
                custom: vec![todo_window::render(
                    list,
                    rail_ui.todo_expanded,
                    accent,
                    rail_ui.on_todo.clone(),
                )],
            }
        } else {
            DashCard {
                title: "TODO",
                accent: card_accent("TODO"),
                progress: None,
                rows: vec![("—".into(), if in_use { "sin tareas".into() } else { "sin uso".into() })],
                custom: Vec::new(),
            }
        };

        // Files·Changes card: the session's changed files and a folder browser.
        let changed: Option<Vec<Change>> = sections
            .changes()
            .filter(|_| turn_live)
            .map(|c| {
                c.files
                    .iter()
                    .map(|f| Change {
                        path: f.path.clone(),
                        added: f.added,
                        deleted: f.deleted,
                    })
                    .collect()
            });
        let files_ui = &rail_ui.files;
        let files = files_card::render(&files_card::View {
            tab: files_ui.tab,
            tree: files_ui.tree,
            collapsed: &files_ui.collapsed,
            dir: &files_ui.dir,
            items: files_ui.items.as_deref(),
            changes: changed.as_deref(),
            accent: card_accent("FILES·CHANGES"),
            on_action: files_ui.on_action.clone(),
        });

        vec![
            DashCard {
                title: "SESSION",
                accent: card_accent("SESSION"),
                progress: None,
                rows: Vec::new(),
                custom: session,
            },
            DashCard {
                title: "HEADS-UP",
                accent: card_accent("HEADS-UP"),
                progress: None,
                rows: heads_up,
                custom: Vec::new(),
            },
            DashCard {
                title: "ODD",
                accent: card_accent("ODD"),
                progress: None,
                rows: odd,
                custom: odd_custom,
            },
            DashCard {
                title: "RDD",
                accent: card_accent("RDD"),
                progress: None,
                rows: rdd,
                custom: rdd_custom,
            },
            DashCard {
                title: "AGENTS",
                accent: card_accent("AGENTS"),
                progress: None,
                rows: Vec::new(),
                custom: agents,
            },
            todo_card,
            DashCard {
                title: "FILES·CHANGES",
                accent: card_accent("FILES·CHANGES"),
                progress: None,
                rows: Vec::new(),
                custom: files,
            },
        ]
    }
}

/// Neutral stand-in while the rail numbers are still being read.
const LOADING: &str = "…";
/// Neutral stand-in when a source is missing or failed.
const NO_DATA: &str = "sin datos";

/// `12.3K`: [`fmt_tokens`] without its space, as the context row writes it.
fn compact(n: f64) -> String {
    fmt_tokens(n).replace(' ', "")
}

/// Bar, percent and `used/window` of the context row.
fn context_pieces(pct: Option<f64>, tokens: Option<u64>, accent: Hsla) -> Vec<AnyElement> {
    let Some(pct) = pct else {
        return vec![rail_card::dim(match tokens {
            Some(t) => format!("— · {}", compact(t as f64)),
            None => NO_DATA.to_string(),
        })];
    };
    let mut pieces = vec![
        rail_card::bar(pct, accent),
        rail_card::text(format!("{}%", pct.round() as i64)),
    ];
    if let Some(used) = tokens {
        // The window is what the percent implies; never shown when it
        // cannot be derived.
        if pct > 0. {
            let window = used as f64 * 100. / pct;
            pieces.push(rail_card::dim(format!(
                "{}/{}",
                compact(used as f64),
                compact(window)
            )));
        } else {
            pieces.push(rail_card::dim(compact(used as f64)));
        }
    }
    pieces
}

/// A row's pieces while its numbers are loading or missing.
fn placeholder_pieces(loading: bool) -> Vec<AnyElement> {
    vec![rail_card::dim(if loading { LOADING } else { NO_DATA })]
}

/// The SESSION rows fed by [`RailData`]: global, proyectos, memoria, mcp and
/// skills. All of them open a panel under the row (`rail_ui`).
fn rail_rows(rail: Option<&RailData>, project: &str, rail_ui: &mut RailUi) -> Vec<AnyElement> {
    let loading = rail.is_none();
    let gold = ui::warning();
    let mut rows = Vec::new();

    let pieces = match rail.and_then(|r| r.usage.as_ref()) {
        Some(report) => {
            let all = &report.all.total;
            let mut pieces = vec![rail_card::text(format!("Σ {} tok", fmt_tokens(all.tok)))];
            if let Some(cost) = all.cost_text() {
                pieces.push(rail_card::pill(cost, gold));
            }
            pieces.push(rail_card::dim("total"));
            pieces
        }
        None => placeholder_pieces(loading),
    };
    rows.push(rail_ui.row(Row::Global, "global", pieces));

    let pieces = match rail
        .and_then(|r| r.usage.as_ref())
        .and_then(|u| u.project(project))
    {
        Some(named) => {
            let mut pieces = vec![
                rail_card::text(named.name.clone()),
                rail_card::dim(format!("{} tok", fmt_tokens(named.agg.tok))),
            ];
            if let Some(cost) = named.agg.cost_text() {
                pieces.push(rail_card::pill(cost, gold));
            }
            pieces
        }
        None => placeholder_pieces(loading),
    };
    rows.push(rail_ui.row(Row::Projects, "proyectos", pieces));

    let pieces = match rail.map(|r| r.memory.as_ref()) {
        Some(Some(memory)) => vec![
            rail_card::dot(ui::success()),
            rail_card::text("engram"),
            rail_card::dim("conectado"),
            rail_card::dim(format!("{} guardadas", memory.observations)),
        ],
        _ => placeholder_pieces(loading),
    };
    rows.push(rail_ui.row(Row::Memory, "memoria", pieces));

    let pieces = match rail_ui.mcp_head.take() {
        Some(live) => live,
        None => match rail.and_then(|r| r.mcp_servers) {
            Some(n) => {
                let mut pieces = vec![rail_card::text(format!("{n} configurados"))];
                pieces.extend((0..n.min(12)).map(|_| rail_card::dot(ui::muted())));
                pieces
            }
            None => placeholder_pieces(loading),
        },
    };
    rows.push(rail_ui.row(Row::Mcp, "mcp", pieces));

    let pieces = match rail_ui.skills_counts.or(rail.and_then(|r| r.skills)) {
        Some(c) => vec![rail_card::text(format!(
            "{} instaladas · {} activas · {} usadas",
            c.installed, c.active, c.used
        ))],
        None => placeholder_pieces(loading),
    };
    rows.push(rail_ui.row(Row::Skills, "skills", pieces));
    rows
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
    rail_card::accent(title)
}

/// One changed file row: `path  +added -deleted status`.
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
