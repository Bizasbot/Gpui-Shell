//! The docked Dashboard panel: the right sidebar's session dashboard. It
//! mirrors Gentleman-Terminal's rail (SESSION, HEADS-UP, ODD, RDD, AGENTS,
//! TODO, Files·Changes) with the terminal's own design kit, fed by the real
//! session in the shown tab; the session owns the data, this view the frame.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Icon, Sizable as _, v_flex};
use gpui_kit::*;

use crate::features::session::SessionView;
use crate::shared::ui;

/// The panel's close button was pressed.
pub struct Close;

/// One card's live row; cards are added by the data tasks (T2-T5).
#[derive(Default)]
pub struct DashboardDock {
    session: Option<WeakEntity<SessionView>>,
    _observe: Option<Subscription>,
}

impl EventEmitter<Close> for DashboardDock {}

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
}

impl Render for DashboardDock {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::shared::diagnostics::render("DashboardDock");
        let session = self.session.as_ref().and_then(WeakEntity::upgrade);
        let body = v_flex().flex_1().min_h_0().gap_2().px_2().py_1().child(
            v_flex()
                .gap_1()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(ui::muted())
                        .child("SESSION"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(ui::muted())
                        .child(match &session {
                            Some(_) => "conectado",
                            None => "sin sesión",
                        }),
                ),
        );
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
                        Button::new("dashboard-dock-close")
                            .ghost()
                            .xsmall()
                            .icon(Icon::new(IconName::X))
                            .tooltip("Hide panel")
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(Close))),
                    ),
            )
            .child(div().flex_1().min_h_0().child(body))
    }
}
