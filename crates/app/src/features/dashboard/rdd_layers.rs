//! The RDD layers card the header caret opens: where review mode is decided
//! (all repositories, this one) with a button each; "cambiando…" while pending.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use pi_rpc::desktop_rpc::{ReviewEffective, ReviewMode, ReviewScope, ReviewSetting};

use super::widgets::{self, OnPick};
use crate::shared::ui;

/// One layer's row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layer {
    pub scope: ReviewScope,
    pub name: &'static str,
    pub note: &'static str,
    pub state: &'static str,
    /// What its button asks for: `true` turns reviews on.
    pub target: bool,
    /// The setting is known, so the button can act.
    pub known: bool,
}

fn state_es(setting: ReviewSetting) -> &'static str {
    match setting {
        ReviewSetting::Enabled => "activo",
        ReviewSetting::Disabled => "inactivo",
        ReviewSetting::Unset => "sin definir",
        ReviewSetting::Unknown => "sin datos",
    }
}

/// Global row first, then this repository's; targets as the review chip's rows
/// (here: flip what applies; global: turn on only from an explicit off).
pub fn layers(mode: &ReviewMode) -> [Layer; 2] {
    let known = |s: ReviewSetting| s != ReviewSetting::Unknown;
    [
        Layer {
            scope: ReviewScope::Global,
            name: "todos los repos",
            note: "decide en todos lados",
            state: state_es(mode.scopes.global),
            target: mode.scopes.global == ReviewSetting::Disabled,
            known: known(mode.scopes.global),
        },
        Layer {
            scope: ReviewScope::Clone,
            name: "este repositorio",
            note: if mode.scopes.clone == ReviewSetting::Unset {
                "sin definir: sigue a la global"
            } else {
                "capa propia de este repositorio"
            },
            state: state_es(mode.scopes.clone),
            target: mode.effective != ReviewEffective::Enabled,
            known: known(mode.scopes.clone),
        },
    ]
}

/// The card, inline in the RDD card; `on_flip` gets the scope and the target.
pub fn render(
    layers: [Layer; 2],
    changing: bool,
    accent: Hsla,
    on_flip: OnPick<(ReviewScope, bool)>,
) -> AnyElement {
    let rows = layers.into_iter().map(|layer| {
        let on_flip = on_flip.clone();
        let (scope, target) = (layer.scope, layer.target);
        h_flex()
            .items_center()
            .gap_2()
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .truncate()
                            .child(layer.name),
                    )
                    .child(
                        div()
                            .text_size(rems(10. / 16.))
                            .text_color(ui::muted())
                            .truncate()
                            .child(layer.note),
                    ),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .text_color(ui::muted())
                    .child(layer.state),
            )
            .when(layer.known && !changing, |d| {
                d.child(
                    Button::new(SharedString::from(format!("dash-rdd-{}", scope.as_str())))
                        .ghost()
                        .xsmall()
                        .label(if target { "Activar" } else { "Desactivar" })
                        .on_click(move |_, window, cx| on_flip((scope, target), window, cx)),
                )
            })
    });
    v_flex()
        .gap_1()
        .p_2()
        .rounded_md()
        .border_1()
        .border_color(accent.opacity(0.35))
        .bg(ui::well())
        .text_xs()
        .child(widgets::section_header("capas de revisión"))
        .children(rows)
        .child(
            div()
                .text_size(rems(10. / 16.))
                .text_color(ui::faint())
                .child(if changing {
                    "cambiando…"
                } else {
                    "Gentle Shell te pide confirmar antes de cambiar nada."
                }),
        )
        .into_any_element()
}
#[cfg(test)]
mod tests {
    use super::{layers, state_es};
    use pi_rpc::desktop_rpc::{
        ReviewEffective, ReviewMode, ReviewScope, ReviewScopes, ReviewSetting, ReviewSource,
    };

    fn mode(effective: ReviewEffective, global: ReviewSetting, clone: ReviewSetting) -> ReviewMode {
        ReviewMode {
            effective,
            source: ReviewSource::Default,
            scopes: ReviewScopes { global, clone },
        }
    }

    #[test]
    fn settings_read_in_spanish() {
        assert_eq!(state_es(ReviewSetting::Enabled), "activo");
        assert_eq!(state_es(ReviewSetting::Disabled), "inactivo");
        assert_eq!(state_es(ReviewSetting::Unset), "sin definir");
        assert_eq!(state_es(ReviewSetting::Unknown), "sin datos");
    }

    #[test]
    fn with_reviews_on_neither_button_offers_turning_on() {
        let on = mode(
            ReviewEffective::Enabled,
            ReviewSetting::Unset,
            ReviewSetting::Unset,
        );
        let [global, here] = layers(&on);
        assert_eq!(global.scope, ReviewScope::Global);
        assert_eq!(here.scope, ReviewScope::Clone);
        // Global is not off, so its button does not "turn on".
        assert!(!global.target);
        assert!(!here.target);
        assert_eq!(here.note, "sin definir: sigue a la global");
        assert_eq!(global.state, "sin definir");
    }

    #[test]
    fn a_global_off_offers_turning_on_in_both_rows() {
        let off = mode(
            ReviewEffective::Disabled,
            ReviewSetting::Disabled,
            ReviewSetting::Enabled,
        );
        let [global, here] = layers(&off);
        assert!(global.target && global.known);
        assert!(here.target);
        assert_eq!(here.note, "capa propia de este repositorio");
        assert_eq!(here.state, "activo");
    }

    #[test]
    fn unknown_settings_cannot_be_flipped() {
        let unknown = mode(
            ReviewEffective::Unknown,
            ReviewSetting::Unknown,
            ReviewSetting::Unknown,
        );
        let [global, here] = layers(&unknown);
        assert!(!global.known && !here.known);
    }
}
