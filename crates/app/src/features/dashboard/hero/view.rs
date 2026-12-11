//! The banner's view: one frame per tick from what every window is doing.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use gentle_core::hero_activity::{HeroActivity, SessionPulse};
use gentle_core::hero_activity::motion::{
    Clock, Scene, Target, Touch, effects, hit, pose, tooltip,
};
use gentle_core::hero_activity::tracker::HeroTracker;
use gpui_kit::component::v_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::features::session::SessionView;
use crate::shared::ui;

use super::tone::Tone;
use super::watch::Watch;

/// A click's reaction lasts this long.
const POKE_S: f32 = gentle_core::hero_activity::motion::touch::POKE_S;

pub struct HeroView {
    pub(super) watch: Watch,
    /// Plain terminals with a command running.
    shells: usize,
    tracker: HeroTracker,
    clock: Clock,
    started: Instant,
    last_frame: Option<Instant>,
    /// Where the pointer is over the scene (scene units) and what is under it.
    pointer: Option<(f32, f32)>,
    hover: Option<Target>,
    poke: Option<(Target, Instant)>,
    /// The stage's last painted bounds, measured while painting.
    bounds: Rc<Cell<Bounds<Pixels>>>,
    /// What the last frame saw, for the tooltip and the next click.
    act: HeroActivity,
}

impl HeroView {
    pub fn new() -> Self {
        Self {
            watch: Watch::default(),
            shells: 0,
            tracker: HeroTracker::default(),
            clock: Clock::default(),
            started: Instant::now(),
            last_frame: None,
            pointer: None,
            hover: None,
            poke: None,
            bounds: Rc::new(Cell::new(Bounds::default())),
            act: HeroActivity::default(),
        }
    }

    /// Every open window's agent, so the scene reacts to all of them. Only a
    /// change of who is open repaints.
    pub fn watch(&mut self, sessions: &[Entity<SessionView>], cx: &mut Context<Self>) {
        if self.watch.set(sessions, cx) {
            cx.notify();
        }
    }

    /// How many plain terminals run a command right now.
    pub fn set_shells(&mut self, shells: usize) {
        self.shells = shells;
    }

    fn touch(&self) -> Touch {
        Touch {
            pointer: self.pointer,
            hover: self.hover,
            poke: self
                .poke
                .map(|(target, at)| (target, at.elapsed().as_secs_f32())),
        }
    }

    fn point(&self, position: Point<Pixels>) -> Option<(f32, f32)> {
        let b = self.bounds.get();
        super::input::scene_point(
            (f32::from(position.x), f32::from(position.y)),
            (f32::from(b.origin.x), f32::from(b.origin.y)),
            (f32::from(b.size.width), f32::from(b.size.height)),
        )
    }

    fn moved(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        self.pointer = self.point(position);
        let hover = self.pointer.and_then(|(x, y)| hit(x, y));
        if hover != self.hover {
            self.hover = hover;
        }
        cx.notify();
    }

    fn left(&mut self, cx: &mut Context<Self>) {
        self.pointer = None;
        self.hover = None;
        cx.notify();
    }

    fn clicked(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        let target = self.point(position).and_then(|(x, y)| hit(x, y));
        if let Some(target) = target {
            self.poke = Some((target, Instant::now()));
            cx.notify();
        }
    }
}

impl Render for HeroView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let reduce = cx.reduce_motion();
        let now = Instant::now();
        let dt = self
            .last_frame
            .replace(now)
            .map_or(0., |last| now.duration_since(last).as_secs_f32());
        let now_ms = now.duration_since(self.started).as_millis() as u64;

        let mut pulses = self.watch.pulses(cx);
        // Terminal ids count down from the top so they never meet a session's.
        pulses.extend((0..self.shells as u64).map(|i| SessionPulse::shell(u64::MAX - i)));
        let act = self.tracker.observe(now_ms, &pulses);
        let fx = effects(&act);
        self.clock.advance(dt, &fx);
        if self
            .poke
            .is_some_and(|(_, at)| at.elapsed().as_secs_f32() > POKE_S)
        {
            self.poke = None;
        }
        let touch = self.touch();
        let moment = act
            .happening
            .map(|h| (h.moment, now_ms.saturating_sub(h.since_ms) as f32 / 1000.));
        let pose = pose(&Scene {
            clock: self.clock,
            fx: &fx,
            touch: &touch,
            moment,
            still: reduce,
        });
        let b = self.bounds.get();
        let k = if f32::from(b.size.width) > 1. {
            f32::from(b.size.width) / super::layer::STAGE_W
        } else {
            0.6
        };
        let tone = Tone::of_theme();
        let layers = super::scene::layers(&super::scene::Ctx {
            pose: &pose,
            fx: &fx,
            act: &act,
            clock: self.clock,
            tone,
            k,
        });
        let busy = act.busy() || act.happening.is_some();
        ui::request_frame_in(
            super::input::frame_delay(busy, self.hover.is_some() || self.poke.is_some()),
            window,
            cx,
        );

        let tip = self.hover.map(|target| tooltip(target, &act));
        let measure = self.bounds.clone();
        let edge = tone.edge(busy);
        self.act = act;
        v_flex()
            .w_full()
            .flex_none()
            .child(
                div()
                    .id("dashboard-hero")
                    .relative()
                    .w_full()
                    .aspect_ratio(2.)
                    .overflow_hidden()
                    .border_b_1()
                    .border_color(edge)
                    .when(self.hover.is_some(), |d| d.cursor_pointer())
                    .when_some(tip, |d, text| {
                        d.tooltip(move |window, cx| ui::tooltip(text.clone()).build(window, cx))
                    })
                    .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                        this.moved(e.position, cx);
                    }))
                    .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                        if !*hovered {
                            this.left(cx);
                        }
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, e: &MouseDownEvent, _, cx| this.clicked(e.position, cx)),
                    )
                    .child(
                        canvas(move |bounds, _, _| measure.set(bounds), |_, _, _, _| {})
                            .absolute()
                            .size_full(),
                    )
                    .children(layers),
            )
            .child(div().h(px(13.)))
    }
}
