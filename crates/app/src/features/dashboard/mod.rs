//! The docked Dashboard panel: the right sidebar's session dashboard. It
//! mirrors Gentleman-Terminal's rail (SESSION, HEADS-UP, ODD, RDD, AGENTS,
//! TODO, Files·Changes) with the terminal's own design kit, fed by the real
//! session in the shown tab; the session owns the data, this view the frame.
//!
//! Configurable: the gear button opens a card picker; each choice takes
//! effect live. Events are handled by the workspace (`ensure_sidebar_dashboard`).

pub mod badge;
pub mod files_card;
pub mod hero;
pub mod live;
pub mod panels;
pub mod rdd_layers;
pub mod switches;
pub mod todo_window;
pub mod rail_card;
pub mod rail_source;
pub mod rail_ui;
pub mod widgets;

use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::{h_flex, Icon, Sizable as _, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::component::Disableable as _;
use gpui_kit::*;
use pi_rpc::desktop_rpc::ReviewScope;

use crate::features::app_update;
use crate::features::session::SessionView;
use crate::shared::ui;
use panels::{OpenRows, PanelCtx, Panels, Row};
use rail_source::RailData;
use rail_ui::RailUi;
use widgets::OnPick;

/// Open or close the card picker.
pub struct ConfigToggle;
/// Toggle visibility of the card titled `0`.
pub struct CardToggle(pub String);
/// Toggle review-driven development (RDD) on/off.
pub struct ToggleRdd;
/// Confirm the pending RDD change the server asked about.
pub struct ConfirmRdd;
/// Decline the pending RDD change.
pub struct DismissRdd;
/// Toggle ODD display on/off.
pub struct ToggleOdd;

/// Cards the dashboard can show, in order.
const ALL_CARDS: [&str; 7] = [
    "SESSION",
    "HEADS-UP",
    "ODD",
    "RDD",
    "AGENTS",
    "TODO",
    "FILES·CHANGES",
];

/// One card's live row; cards are added by the data tasks (T2-T5).
pub struct DashboardDock {
    session: Option<WeakEntity<SessionView>>,
    _observe: Option<Subscription>,
    /// Titles of the cards the user chose to show; all by default.
    visible: HashSet<String>,
    /// The card picker is open.
    config_open: bool,
    /// ODD card enabled.
    odd_enabled: bool,
    /// Cards folded to their header + progress, rows hidden.
    collapsed: HashSet<String>,
    /// The last SESSION-card reading and when it was made.
    rail: Option<(Instant, Arc<RailData>)>,
    /// A reading is being made on a background thread.
    rail_loading: bool,
    /// Times the ODD phase for its clock.
    phase: live::Since,
    /// The FILES·CHANGES card's tab, tree and browsed folder.
    files: files_card::State,
    /// The TODO list is out of its window.
    todo_expanded: bool,
    /// The RDD layers card is open.
    rdd_layers_open: bool,
    /// Which SESSION rows have their panel open.
    rows: OpenRows,
    /// What each panel remembers; see [`panels`].
    panels: Panels,
    /// The banner on top, created with the first frame.
    hero: Option<Entity<hero::HeroView>>,
    /// Every open window's agent: the banner reacts to all of them.
    open_sessions: Vec<Entity<SessionView>>,
    /// Which build this is, for the version badge.
    build: gentle_core::build_info::BuildInfo,
}

impl Default for DashboardDock {
    fn default() -> Self {
        Self {
            session: None,
            _observe: None,
            visible: ALL_CARDS.iter().map(|t| t.to_string()).collect(),
            config_open: false,
            odd_enabled: true,
            collapsed: ["TODO".to_string()].into_iter().collect(),
            rail: None,
            rail_loading: false,
            phase: live::Since::default(),
            files: files_card::State::default(),
            todo_expanded: false,
            rdd_layers_open: false,
            rows: OpenRows::default(),
            panels: Panels::default(),
            hero: None,
            open_sessions: Vec::new(),
            build: gentle_core::build_info::BuildInfo::current(),
        }
    }
}

impl EventEmitter<ConfigToggle> for DashboardDock {}
impl EventEmitter<CardToggle> for DashboardDock {}
impl EventEmitter<ToggleRdd> for DashboardDock {}
impl EventEmitter<ConfirmRdd> for DashboardDock {}
impl EventEmitter<DismissRdd> for DashboardDock {}
impl EventEmitter<ToggleOdd> for DashboardDock {}

impl DashboardDock {
    /// Show `session`'s dashboard; none while the shown tab has no agent or
    /// the panel is hidden. The session is told, so only the one on screen
    /// keeps feeding it.
    pub fn follow(&mut self, session: Option<Entity<SessionView>>, cx: &mut Context<Self>) {
        if self.session.as_ref().map(|session| session.entity_id())
            == session.as_ref().map(Entity::entity_id)
        {
            return;
        }
        if let Some(old) = self.session.as_ref().and_then(WeakEntity::upgrade) {
            old.update(cx, |old, cx| old.set_dashboard_dock(false, cx));
        }
        self._observe = session
            .as_ref()
            .map(|session| cx.observe(session, |_, _, cx| cx.notify()));
        if let Some(session) = &session {
            session.update(cx, |session, cx| session.set_dashboard_dock(true, cx));
        }
        self.session = session.as_ref().map(Entity::downgrade);
        cx.notify();
    }

    /// Every open window's agent, for the banner. Repaints only when who is
    /// open changes (the banner reads their activity itself).
    pub fn watch_all(&mut self, sessions: Vec<Entity<SessionView>>, cx: &mut Context<Self>) {
        let ids = |list: &[Entity<SessionView>]| -> Vec<EntityId> {
            let mut ids: Vec<_> = list.iter().map(Entity::entity_id).collect();
            ids.sort();
            ids
        };
        if ids(&sessions) != ids(&self.open_sessions) {
            self.open_sessions = sessions;
            cx.notify();
        }
    }

    /// Toggle one card's visibility (S4).
    pub fn toggle_card(&mut self, title: &str, cx: &mut Context<Self>) {
        if self.visible.contains(title) {
            self.visible.remove(title);
        } else {
            self.visible.insert(title.to_string());
        }
        cx.notify();
    }

    /// Open or close the card picker (S4).
    pub fn toggle_config(&mut self, cx: &mut Context<Self>) {
        self.config_open = !self.config_open;
        cx.notify();
    }

    pub fn toggle_odd(&mut self, cx: &mut Context<Self>) {
        self.odd_enabled = !self.odd_enabled;
        cx.notify();
    }

    /// The SESSION numbers for `folder`: the cached reading while it is
    /// fresh and made for that folder; otherwise a new one is started on a
    /// background thread (render never waits) and the stale reading, if it
    /// is for the same folder, keeps showing meanwhile.
    fn rail_for(&mut self, folder: PathBuf, cx: &mut Context<Self>) -> Option<Arc<RailData>> {
        let same = self
            .rail
            .as_ref()
            .filter(|(_, data)| data.folder == folder);
        let fresh = same.is_some_and(|(at, _)| at.elapsed() < rail_source::TTL);
        let shown = same.map(|(_, data)| data.clone());
        if !fresh && !self.rail_loading {
            self.rail_loading = true;
            cx.spawn(async move |this, cx| {
                let data = cx
                    .background_spawn(async move { rail_source::load(&folder) })
                    .await;
                let _ = this.update(cx, |this, cx| {
                    this.rail = Some((Instant::now(), Arc::new(data)));
                    this.rail_loading = false;
                    cx.notify();
                });
            })
            .detach();
        }
        shown
    }

    /// Open or close the panel of one SESSION row.
    pub fn toggle_row(&mut self, row: Row, cx: &mut Context<Self>) {
        self.rows.toggle(row);
        cx.notify();
    }

    /// The FILES·CHANGES card reported `action`.
    pub fn files_action(&mut self, action: files_card::Action, cx: &mut Context<Self>) {
        if self.files.apply(action) {
            self.read_folder(cx);
        }
        cx.notify();
    }

    /// List the browsed folder off the UI thread.
    fn read_folder(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self
            .session
            .as_ref()
            .and_then(WeakEntity::upgrade)
            .map(|s| s.read(cx).cwd().clone())
        else {
            return;
        };
        let dir = self.files.dir.clone();
        let at = root.join(&dir);
        cx.spawn(async move |this, cx| {
            let entries = cx
                .background_executor()
                .spawn(async move { crate::features::files::list_dir(&at, false) })
                .await;
            let items = entries
                .into_iter()
                .map(|e| files_card::Item {
                    path: if dir.is_empty() { e.name.clone() } else { format!("{dir}/{}", e.name) },
                    name: e.name,
                    is_dir: e.is_dir,
                })
                .collect();
            let _ = this.update(cx, |dock, cx| {
                // Skip a late answer for a folder the user already left.
                if dock.files.dir == dir {
                    dock.files.items = Some(items);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Lift or restore the TODO list's window.
    pub fn toggle_todo(&mut self, cx: &mut Context<Self>) {
        self.todo_expanded = !self.todo_expanded;
        cx.notify();
    }

    /// Open or close the RDD layers card.
    pub fn toggle_rdd_layers(&mut self, cx: &mut Context<Self>) {
        self.rdd_layers_open = !self.rdd_layers_open;
        cx.notify();
    }

    /// Ask for reviews on or off in one layer; Gentle Shell confirms first.
    fn flip_rdd_layer(&mut self, scope: ReviewScope, enabled: bool, cx: &mut Context<Self>) {
        if let Some(session) = self.session.as_ref().and_then(WeakEntity::upgrade) {
            session.update(cx, |s, cx| s.request_review_mode(enabled, scope, cx));
        }
    }

    /// Fold or unfold one card's rows.
    pub fn toggle_card_expand(&mut self, title: &str, cx: &mut Context<Self>) {
        if self.collapsed.contains(title) {
            self.collapsed.remove(title);
        } else {
            self.collapsed.insert(title.to_string());
        }
        cx.notify();
    }
}

impl Render for DashboardDock {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::shared::diagnostics::render("DashboardDock");
        let session = self.session.as_ref().and_then(WeakEntity::upgrade);
        let visible = &self.visible.clone();
        let (rdd_on, rdd_supported, rdd_changing, rdd_confirmation, layers) = session
            .as_ref()
            .map(|s| {
                let s = s.read(cx);
                (
                    s.dashboard_review_mode(),
                    s.dashboard_review_supported(),
                    s.dashboard_review_changing(),
                    s.dashboard_review_confirmation(),
                    s.dashboard_review_layers(),
                )
            })
            .unwrap_or((None, false, false, None, None));
        let weak = cx.entity().downgrade();
        let on_toggle = std::rc::Rc::new(move |title: &str, _: &mut Window, cx: &mut App| {
            let _ = weak.update(cx, |dock, cx| dock.toggle_card_expand(title, cx));
        });
        let folder = session.as_ref().map(|s| s.read(cx).cwd().clone());
        let rail = folder.and_then(|folder| self.rail_for(folder, cx));
        let shell_version = session
            .as_ref()
            .and_then(|s| s.read(cx).dashboard_shell_version());
        let reduce_motion = cx.reduce_motion();
        let project = session
            .as_ref()
            .map(|s| rail_ui::project_name(s.read(cx).cwd()))
            .unwrap_or_default();
        let mut details = std::collections::HashMap::new();
        let ctx = PanelCtx {
            rail: rail.as_deref(),
            project: &project,
            reduce_motion,
            session_cost: session.as_ref().and_then(|s| s.read(cx).dashboard_session_cost()),
        };
        let accent = rail_card::accent("SESSION");
        for row in Row::ALL {
            if self.rows.is_open(row) {
                details.insert(row, self.panels.render(row, &ctx, accent, cx));
            }
        }
        // The server list (and its "conectar al iniciar" connection) is
        // kept once per render; the SESSION row reads the same state.
        let mcp_head = session.as_ref().and_then(|s| {
            let folder = s.read(cx).cwd().clone();
            self.panels.mcp.sync(&folder, cx);
            self.panels.mcp.head_pieces(cx.entity().downgrade())
        });
        let skills_counts = rail
            .as_deref()
            .and_then(|r| self.panels.skills.counts(&r.folder));
        let weak_rows = cx.entity().downgrade();
        let flip = |emit: fn(&mut Context<Self>)| {
            let weak = cx.entity().downgrade();
            Rc::new(move |_: bool, _: &mut Window, cx: &mut App| {
                let _ = weak.update(cx, |_, cx| emit(cx));
            }) as OnPick<bool>
        };
        let mut headers = std::collections::HashMap::new();
        headers.insert(
            "ODD",
            switches::odd_header(self.odd_enabled, flip(|cx| cx.emit(ToggleOdd))),
        );
        let weak_caret = cx.entity().downgrade();
        headers.insert(
            "RDD",
            switches::rdd_header(
                rdd_on,
                rdd_changing || !rdd_supported,
                self.rdd_layers_open,
                flip(|cx| cx.emit(ToggleRdd)),
                Rc::new(move |_, _: &mut Window, cx: &mut App| {
                    let _ = weak_caret.update(cx, |dock, cx| dock.toggle_rdd_layers(cx));
                }),
            ),
        );
        let weak_layer = cx.entity().downgrade();
        let layers_card = layers
            .filter(|_| self.rdd_layers_open)
            .map(|layers| {
                rdd_layers::render(
                    layers,
                    rdd_changing,
                    rail_card::accent("RDD"),
                    Rc::new(move |(scope, on), _: &mut Window, cx: &mut App| {
                        let _ = weak_layer.update(cx, |dock, cx| dock.flip_rdd_layer(scope, on, cx));
                    }),
                )
            });
        let phase = session
            .as_ref()
            .and_then(|s| s.read(cx).dashboard_phase());
        let phase_elapsed_ms = self
            .phase
            .observe(phase.as_deref(), Instant::now())
            .map(|d| d.as_millis() as u64);
        let weak_todo = cx.entity().downgrade();
        let weak_files = cx.entity().downgrade();
        let mut rail_ui = RailUi {
            rows: self.rows.clone(),
            on_row: std::rc::Rc::new(move |row, _: &mut Window, cx: &mut App| {
                let _ = weak_rows.update(cx, |dock, cx| dock.toggle_row(row, cx));
            }),
            reduce_motion,
            details,
            mcp_head,
            skills_counts,
            headers,
            rdd_layers: layers_card,
            odd_on: self.odd_enabled,
            phase_elapsed_ms,
            files: rail_ui::FilesUi {
                on_action: Rc::new(move |action, _: &mut Window, cx: &mut App| {
                    let _ = weak_files.update(cx, |dock, cx| dock.files_action(action, cx));
                }),
                tab: self.files.tab,
                tree: self.files.tree,
                collapsed: self.files.collapsed.clone(),
                dir: self.files.dir.clone(),
                items: self.files.items.clone(),
            },
            todo_expanded: self.todo_expanded,
            on_todo: Rc::new(move |_: &mut Window, cx: &mut App| {
                let _ = weak_todo.update(cx, |dock, cx| dock.toggle_todo(cx));
            }),
        };
        let collapsed = &self.collapsed;
        let body = match session.as_ref() {
            Some(session) => session.read(cx).render_dashboard_cards(
                visible,
                collapsed,
                on_toggle,
                rail.as_deref(),
                &mut rail_ui,
            ),
            None => v_flex()
                .p_2()
                .text_xs()
                .text_color(ui::muted())
                .child("sin sesión")
                .into_any_element(),
        };
        let config = if self.config_open {
            Some(self.render_config(cx))
        } else {
            None
        };
        // Toolbar buttons only for a card the picker hid (its switch is gone).
        let odd_shown = self.visible.contains("ODD");
        let rdd_shown = self.visible.contains("RDD");
        let odd_on = self.odd_enabled;
        let rdd_label = if rdd_changing {
            "RDD: …"
        } else {
            match rdd_on {
                Some(true) => "RDD: activo",
                Some(false) => "RDD: inactivo",
                None => "RDD: —",
            }
        };
        let odd_label = if odd_on { "ODD: activo" } else { "ODD: inactivo" };
        let hero = self
            .hero
            .get_or_insert_with(|| cx.new(|_| hero::HeroView::new()))
            .clone();
        let open = &self.open_sessions;
        hero.update(cx, |hero, cx| hero.watch(open, cx));
        v_flex()
            .id("dashboard-scroll")
            .size_full()
            .overflow_y_scroll()
            .child(hero)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_2()
                    .child(Icon::new(IconName::LayoutDashboard).small().text_color(ui::muted()))
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(ui::fg())
                            .child("Panel"),
                    )
                    .child(
                        Button::new("dashboard-config")
                            .ghost()
                            .xsmall()
                            .icon(Icon::new(IconName::Settings))
                            .tooltip("Configurar tarjetas")
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(ConfigToggle))),
                    ),
            )
            .child(
                h_flex()
                    .px_2()
                    .pb_1()
                    .gap_2()
                    .when(odd_shown && rdd_shown, |d| d.hidden())
                    .child(
                        Button::new("dashboard-odd-toggle")
                            .when(odd_shown, |b| b.hidden())
                            .ghost()
                            .xsmall()
                            .label(odd_label)
                            .tooltip("Activar/desactivar ODD")
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(ToggleOdd))),
                    )
                    .child(
                        Button::new("dashboard-rdd-toggle")
                            .when(rdd_shown, |b| b.hidden())
                            .ghost()
                            .xsmall()
                            .label(rdd_label)
                            .tooltip("Activar/desactivar RDD (modo de revisión)")
                            .when(!rdd_supported || rdd_changing, |b| b.disabled(true))
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(ToggleRdd))),
                    ),
            )
            .when_some(rdd_confirmation.clone(), |root, (enabled, title, message)| {
                root.child(
                    v_flex()
                        .px_2()
                        .py_1()
                        .gap_1()
                        .text_xs()
                        .child(
                            div()
                                .text_color(ui::fg())
                                .child(if title.is_empty() {
                                    if enabled {
                                        "Activar RDD".to_string()
                                    } else {
                                        "Desactivar RDD".to_string()
                                    }
                                } else {
                                    title
                                }),
                        )
                        .when(!message.is_empty(), |d| {
                            d.child(div().text_color(ui::muted()).child(message))
                        })
                        .child(
                            h_flex()
                                .gap_2()
                                .child(
                                    Button::new("dashboard-rdd-confirm")
                                        .xsmall()
                                        .label("Confirmar")
                                        .on_click(cx.listener(|_, _, _, cx| cx.emit(ConfirmRdd))),
                                )
                                .child(
                                    Button::new("dashboard-rdd-dismiss")
                                        .ghost()
                                        .xsmall()
                                        .label("Descartar")
                                        .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissRdd))),
                                ),
                        ),
                )
            })
            .child(div().flex_1().min_h_0().child(body))
            .children(config)
            .children(self.render_update(cx))
            .child(badge::render(&self.build, shell_version.as_deref()))
    }
}

impl DashboardDock {
    /// Small, quiet update row at the bottom of the panel. Only shows when
    /// there is something to do (a release available, a failed download, a
    /// download/install in progress).
    fn render_update(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        use app_update::Status as US;
        let status = app_update::status(cx).clone();
        match &status {
            US::Idle | US::UpToDate | US::Skipped(_) | US::Failed { release: None, .. } => None,
            US::Checking => Some(
                h_flex()
                    .gap_2()
                    .text_xs()
                    .text_color(ui::muted())
                    .px_2()
                    .py_1()
                    .child(Icon::new(IconName::Loader).xsmall().text_color(ui::accent()))
                    .child("Buscando actualizaciones…")
                    .into_any_element(),
            ),
            US::Available(release) | US::Failed { release: Some(release), .. } => {
                let problem = match status {
                    US::Failed { ref problem, .. } => Some(problem.clone()),
                    _ => None,
                };
                Some(
                    v_flex()
                        .gap_1()
                        .px_2()
                        .py_1()
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .child(Icon::new(IconName::ArrowUp).xsmall().text_color(ui::accent()))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(ui::fg())
                                        .child(format!("Gentle Shell {} disponible", release.version)),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(ui::muted())
                                        .child(format!("tenés {}", app_update::CURRENT)),
                                ),
                        )
                        .child(
                            Button::new("dashboard-update-install")
                                .ghost()
                                .xsmall()
                                .icon(Icon::new(IconName::ArrowDown))
                                .label(if problem.is_some() { "Reintentar" } else { "Actualizar" })
                                .on_click(|_, _, cx| app_update::install(cx)),
                        )
                        .when_some(problem.clone(), |d, problem| {
                            d.child(div().text_xs().text_color(ui::danger()).child(problem.message))
                        })
                        .into_any_element(),
                )
            }
            US::Downloading { .. } | US::Installing { .. } => Some(
                h_flex()
                    .gap_2()
                    .text_xs()
                    .text_color(ui::muted())
                    .px_2()
                    .py_1()
                    .child(Icon::new(IconName::Loader).xsmall().text_color(ui::accent()))
                    .child(
                        div().text_xs().text_color(ui::fg()).child(
                            match status {
                                US::Downloading { .. } => "Descargando actualización…",
                                US::Installing { .. } => "Instalando actualización…",
                                _ => unreachable!(),
                            }
                        ),
                    )
                    .into_any_element(),
            ),
            US::Ready { release, .. } => Some(
                v_flex()
                    .gap_1()
                    .px_2()
                    .py_1()
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(Icon::new(IconName::ArrowUp).xsmall().text_color(ui::accent()))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(ui::fg())
                                    .child(format!("Actualización {} lista", release.version)),
                            ),
                    )
                    .child(
                        Button::new("dashboard-update-restart")
                            .ghost()
                            .xsmall()
                            .label("Reiniciar ahora")
                            .on_click(|_, _, cx| app_update::restart(cx)),

                    )
                    .into_any_element(),
            ),
        }
    }

    /// Card picker rendered at the bottom of the panel: one checkbox per
    /// card, reflecting `visible` (S4).
    fn render_config(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut root = v_flex()
            .px_2()
            .py_1p5()
            .gap_1()
            .rounded_md()
            .border_1()
            .border_color(ui::border())
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ui::muted())
                    .child("Mostrar tarjetas"),
            );
        for title in ALL_CARDS {
            let checked = self.visible.contains(title);
            let label = rail_card::display_title(title).to_string();
            let key = title.to_string();
            root = root.child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(
                        Checkbox::new(gpui_kit::SharedString::from(format!("dash-cfg-{}", title)))
                            .small()
                            .checked(checked)
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.emit(CardToggle(key.clone()))
                            })),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(ui::fg())
                            .child(label),
                    ),
            );
        }
        root.into_any_element()
    }
}
