//! The docked Dashboard panel: the right sidebar's session dashboard. It
//! mirrors Gentleman-Terminal's rail (SESSION, HEADS-UP, ODD, RDD, AGENTS,
//! TODO, Files·Changes) with the terminal's own design kit, fed by the real
//! session in the shown tab; the session owns the data, this view the frame.
//!
//! Configurable: the gear button opens a card picker; each choice takes
//! effect live. Events are handled by the workspace (`ensure_sidebar_dashboard`).

use std::collections::HashSet;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::{h_flex, Icon, Sizable as _, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::features::session::SessionView;
use crate::shared::ui;

/// The panel's close button was pressed.
pub struct Close;
/// Open or close the card picker.
pub struct ConfigToggle;
/// Toggle visibility of the card titled `0`.
pub struct CardToggle(pub String);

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
#[derive(Default)]
pub struct DashboardDock {
    session: Option<WeakEntity<SessionView>>,
    _observe: Option<Subscription>,
    /// Titles of the cards the user chose to show; all by default.
    visible: HashSet<String>,
    /// The card picker is open.
    config_open: bool,
}

impl DashboardDock {
    fn default_visible() -> HashSet<String> {
        ALL_CARDS.iter().map(|t| t.to_string()).collect()
    }
}

impl EventEmitter<Close> for DashboardDock {}
impl EventEmitter<ConfigToggle> for DashboardDock {}
impl EventEmitter<CardToggle> for DashboardDock {}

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
}

impl Render for DashboardDock {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::shared::diagnostics::render("DashboardDock");
        let session = self.session.as_ref().and_then(WeakEntity::upgrade);
        let visible = &self.visible;
        let body = match session {
            Some(session) => session.read(cx).render_dashboard_cards(visible),
            None => v_flex()
                .p_2()
                .text_xs()
                .text_color(ui::muted())
                .child("sin sesión")
                .into_any_element(),
        };
        let config = if self.config_open {
            Some(self.render_config())
        } else {
            None
        };
        v_flex()
            .id("dashboard-scroll")
            .size_full()
            .overflow_y_scroll()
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
                            .child("Dashboard"),
                    )
                    .child(
                        Button::new("dashboard-config")
                            .ghost()
                            .xsmall()
                            .icon(Icon::new(IconName::Settings))
                            .tooltip("Configure cards")
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(ConfigToggle))),
                    )
                    .child(
                        Button::new("dashboard-dock-close")
                            .ghost()
                            .xsmall()
                            .icon(Icon::new(IconName::X))
                            .tooltip("Hide panel")
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(Close))),
                    ),
            )
            .child(div().flex_1().min_h_0().child(body))
            .children(config.into_iter())
    }
}

impl DashboardDock {
    /// Card picker rendered at the bottom of the panel: one checkbox per
    /// card, reflecting `visible` (S4).
    fn render_config(&self) -> AnyElement {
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
            let label = title.to_string();
            root = root.child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(
                        Checkbox::new(gpui_kit::SharedString::from(format!("dash-cfg-{}", title)))
                            .small()
                            .checked(checked),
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
