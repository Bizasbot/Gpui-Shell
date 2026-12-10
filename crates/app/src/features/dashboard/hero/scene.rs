//! The scene's layers, back to front, from one [`Pose`]. Each module paints
//! one part; this one fixes the order they stack in (the reference's own).

mod alan;
mod monitor;
mod sky;
mod world;

use gentle_core::hero_activity::HeroActivity;
use gentle_core::hero_activity::motion::{Clock, Effects, Pose};
use gpui_kit::*;

use super::layer::Frame;
use super::tone::Tone;

/// What every part needs to paint itself.
pub struct Ctx<'a> {
    pub pose: &'a Pose,
    pub fx: &'a Effects,
    pub act: &'a HeroActivity,
    pub clock: Clock,
    /// What the theme asks for, so the props read on any terminal background.
    pub tone: Tone,
    /// Pixels in one scene unit, for the few things drawn as text.
    pub k: f32,
}

impl Ctx<'_> {
    /// A font size of `units` scene units, never smaller than a legible 5 px.
    pub fn text(&self, units: f32) -> Pixels {
        px((units * self.k).max(5.))
    }
}

/// Every layer of the stage, back to front.
pub fn layers(ctx: &Ctx) -> Vec<AnyElement> {
    let mut out = Vec::with_capacity(96);
    sky::back(ctx, &mut out);
    monitor::paint(ctx, &mut out);
    alan::body(ctx, &mut out);
    alan::head(ctx, &mut out);
    world::rose(ctx, &mut out);
    alan::hands(ctx, &mut out);
    world::elephant(ctx, &mut out);
    sky::front(ctx, &mut out);
    alan::bubble(ctx, &mut out);
    out
}

/// Pushes `layer` when there is one.
fn push(out: &mut Vec<AnyElement>, layer: Option<AnyElement>) {
    out.extend(layer);
}

const STAGE: Frame = Frame::STAGE;
