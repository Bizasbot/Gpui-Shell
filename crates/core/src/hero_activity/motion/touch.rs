//! What the pointer touches on the scene, and what the touch says.

use crate::hero_activity::{Context, HeroActivity};

/// How long a click's reaction lasts (s).
pub const POKE_S: f32 = 1.6;

/// The parts that react to the pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Alan,
    Rose,
    Elephant,
    Monitor,
}

/// What the pointer is doing on the scene, in scene units.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Touch {
    pub pointer: Option<(f32, f32)>,
    pub hover: Option<Target>,
    /// A click: the target and the seconds since.
    pub poke: Option<(Target, f32)>,
}

impl Touch {
    /// The pointer is somewhere else.
    pub const NONE: Self = Self {
        pointer: None,
        hover: None,
        poke: None,
    };
}

/// The part under `(x, y)` (scene units, 600 × 300), if any.
pub fn hit(x: f32, y: f32) -> Option<Target> {
    let inside =
        |x0: f32, y0: f32, x1: f32, y1: f32| (x0..=x1).contains(&x) && (y0..=y1).contains(&y);
    if inside(375., 55., 535., 255.) {
        return Some(Target::Rose);
    }
    if inside(62., 160., 165., 248.) {
        return Some(Target::Elephant);
    }
    let (dx, dy) = ((x - 300.) / 98., (y - 92.) / 112.);
    if dx * dx + dy * dy <= 1. || inside(225., 190., 375., 300.) {
        return Some(Target::Alan);
    }
    inside(4., 8., 222., 160.).then_some(Target::Monitor)
}

/// The Spanish label of a context, for the tooltips.
pub fn context_label(context: Context) -> &'static str {
    match context {
        Context::Idle => "en reposo",
        Context::Thinking => "pensando",
        Context::Reading => "leyendo archivos",
        Context::Searching => "buscando",
        Context::Editing => "editando código",
        Context::Shell => "ejecutando comandos",
        Context::Testing => "corriendo pruebas",
        Context::Building => "compilando",
        Context::Commit => "haciendo un commit",
        Context::Delegating => "delegando en sub-agentes",
        Context::Memory => "guardando en la memoria",
        Context::Web => "consultando la web",
        Context::Working => "trabajando",
        Context::Failed => "con un error",
        Context::Done => "terminó",
    }
}

fn windows(n: u32) -> String {
    if n == 1 {
        "1 ventana".into()
    } else {
        format!("{n} ventanas")
    }
}

/// The tooltip of `target` with what is really going on.
pub fn tooltip(target: Target, act: &HeroActivity) -> String {
    match target {
        Target::Alan if act.busy() => format!(
            "Alan · {} trabajando, {}",
            windows(act.running),
            context_label(act.context())
        ),
        Target::Alan if act.needs_you > 0 => {
            format!("Alan · {} esperando tu respuesta", windows(act.needs_you))
        }
        Target::Alan => "Alan · todas las ventanas están en reposo".into(),
        Target::Rose => format!(
            "La rosa de Gentle Shell · late con la actividad de {}",
            windows(act.running + act.idle + act.needs_you)
        ),
        Target::Elephant => "Engram · su memoria brilla cuando se guarda un recuerdo".into(),
        Target::Monitor if !act.screen.tool.is_empty() => {
            let tool = &act.screen.tool;
            if act.screen.subject.is_empty() {
                format!("Monitor · {tool}")
            } else {
                format!("Monitor · {tool}: {}", act.screen.subject)
            }
        }
        Target::Monitor => "Monitor · muestra lo que hace la ventana más ocupada".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hero_activity::{ContextSet, Screen};
    use std::sync::Arc;

    #[test]
    fn each_part_is_found_where_it_is_drawn() {
        assert_eq!(hit(450., 140.), Some(Target::Rose));
        assert_eq!(hit(110., 200.), Some(Target::Elephant));
        assert_eq!(hit(300., 80.), Some(Target::Alan));
        assert_eq!(hit(300., 280.), Some(Target::Alan));
        assert_eq!(hit(100., 80.), Some(Target::Monitor));
        assert_eq!(hit(590., 10.), None);
        assert_eq!(hit(20., 290.), None);
    }

    #[test]
    fn alan_wins_where_his_head_overlaps_the_monitor() {
        assert_eq!(hit(210., 92.), Some(Target::Alan));
        assert_eq!(hit(190., 92.), Some(Target::Monitor));
    }

    #[test]
    fn tooltips_say_what_is_going_on_in_spanish() {
        let mut contexts = ContextSet::default();
        contexts.insert(Context::Testing);
        let busy = HeroActivity {
            running: 2,
            contexts,
            context: Some(Context::Testing),
            screen: Arc::new(Screen {
                tool: "bash".into(),
                subject: "cargo test".into(),
                ..Screen::default()
            }),
            ..HeroActivity::default()
        };
        assert_eq!(
            tooltip(Target::Alan, &busy),
            "Alan · 2 ventanas trabajando, corriendo pruebas"
        );
        assert_eq!(
            tooltip(Target::Monitor, &busy),
            "Monitor · bash: cargo test"
        );
        let quiet = HeroActivity::default();
        assert!(tooltip(Target::Alan, &quiet).contains("reposo"));
        let waiting = HeroActivity {
            needs_you: 1,
            ..HeroActivity::default()
        };
        assert!(tooltip(Target::Alan, &waiting).contains("1 ventana esperando"));
    }
}
