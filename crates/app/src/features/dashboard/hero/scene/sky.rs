//! The sky around the characters: the three backgrounds, the beam, the
//! sparkles, helpers orbiting and, in front, code glyphs, dust and the
//! one-shot bursts.

use gentle_core::hero_activity::motion::Xf;
use gentle_core::hero_activity::motion::flight::{glyphs, orbiters};
use gentle_core::hero_activity::motion::particles::{Kind, Particle};
use gpui_kit::*;

use super::super::layer::ink;
use super::super::sprites as s;
use super::super::tone::Halo;
use super::{Ctx, STAGE, push};

/// Where each sparkle's own sprite sits is in the sprite; dust is drawn.
const DUST: [(f32, f32, f32, u32); 16] = [
    (188., 286., 2.4, ink::PINK),
    (408., 276., 2.1, ink::PINK),
    (226., 292., 2.2, ink::PURPLE),
    (392., 288., 2., ink::PINK),
    (176., 280., 2.6, ink::TEAL),
    (352., 284., 1.9, ink::PURPLE),
    (494., 290., 2.2, ink::PINK),
    (86., 282., 2.1, ink::CREAM),
    (252., 274., 2., ink::PURPLE),
    (356., 278., 1.8, ink::PINK),
    (142., 292., 2.3, ink::PINK),
    (458., 286., 2.5, ink::PURPLE),
    (308., 290., 1.9, ink::CREAM),
    (268., 284., 2.2, ink::PINK),
    (520., 278., 2., ink::TEAL),
    (60., 290., 2.1, ink::PURPLE),
];
const CONFETTI: [u32; 5] = [ink::PINK, ink::TEAL, ink::CREAM, ink::PURPLE, ink::GREEN];

/// What sits behind the props, drawn from the theme: a faint accent wash
/// rising from the floor (the terminal's own background shows through
/// everything else) and the halo that keeps the props readable on it. Then
/// the beam, the sparkles and helpers passing behind Alan.
pub fn back(ctx: &Ctx, out: &mut Vec<AnyElement>) {
    let sky = &ctx.pose.sky;
    let wash = ctx.tone.wash(ctx.fx.energy);
    out.push(
        STAGE
            .at(0., 0., 600., 300.)
            .bg(linear_gradient(
                180.,
                linear_color_stop(wash.opacity(0.), 0.35),
                linear_color_stop(wash, 1.),
            ))
            .into_any_element(),
    );
    let halo = match ctx.tone.halo {
        Halo::Light => &s::HALO_LIGHT,
        Halo::Dark => &s::HALO_DARK,
    };
    push(
        out,
        STAGE.sprite(halo, Xf::ID.dim(ctx.tone.halo_alpha), None),
    );
    push(out, STAGE.moved(&s::BEAM, sky.beam));
    for (sprite, xf) in s::SPARK.iter().zip(sky.sparks) {
        push(out, STAGE.moved(sprite, xf));
    }
    drones(ctx, true, out);
}

/// Everything that floats in front of the scene.
pub fn front(ctx: &Ctx, out: &mut Vec<AnyElement>) {
    let sky = &ctx.pose.sky;
    drones(ctx, false, out);
    for (xf, (x, y, r, color)) in sky.dust.iter().zip(DUST) {
        if xf.shown() {
            let radius = r * xf.sx;
            out.push(
                STAGE
                    .dot(
                        x + xf.dx,
                        y + xf.dy,
                        radius,
                        ctx.tone.ink(color).opacity(xf.a),
                    )
                    .into_any_element(),
            );
        }
    }
    for glyph in glyphs(ctx.clock.t, ctx.fx.glyphs) {
        if glyph.xf.shown() {
            out.push(
                STAGE
                    .at(glyph.x - 20., glyph.y - 8., 40., 16.)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(ctx.text(11. * glyph.xf.sx))
                    .font_family(crate::shared::ui::mono())
                    .text_color(ctx.tone.ink(ink::TEAL).opacity(glyph.xf.a))
                    .child(glyph.text)
                    .into_any_element(),
            );
        }
    }
    for p in &sky.bursts {
        out.push(particle(ctx, p));
    }
}

/// Helpers circling Alan while sub-agents work; `behind` picks the half of
/// the orbit that passes behind him.
fn drones(ctx: &Ctx, behind: bool, out: &mut Vec<AnyElement>) {
    let sky = &ctx.pose.sky;
    for o in orbiters(sky.orbiters, sky.orbit) {
        if o.behind != behind {
            continue;
        }
        let glow = ctx.tone.ink(ink::TEAL).opacity(0.22 * o.xf.a);
        out.push(STAGE.dot(o.x, o.y, 7. * o.xf.sx, glow).into_any_element());
        out.push(
            STAGE
                .dot(
                    o.x,
                    o.y,
                    3.2 * o.xf.sx,
                    ctx.tone.ink(ink::TEAL).opacity(o.xf.a),
                )
                .into_any_element(),
        );
    }
}

fn particle(ctx: &Ctx, p: &Particle) -> AnyElement {
    match p.kind {
        Kind::Star => {
            let xf = Xf::grow(p.scale, p.alpha);
            STAGE
                .centred(&s::SPARK[0], p.x, p.y, xf)
                .unwrap_or_else(|| div().into_any_element())
        }
        Kind::Heart => STAGE
            .at(p.x - 8., p.y - 8., 16., 16.)
            .flex()
            .items_center()
            .justify_center()
            .text_size(ctx.text(11. * p.scale))
            .text_color(ctx.tone.accent.opacity(p.alpha))
            .child("♥")
            .into_any_element(),
        Kind::Confetti(i) => {
            let color = CONFETTI[usize::from(i) % CONFETTI.len()];
            STAGE
                .bar(
                    p.x,
                    p.y,
                    4. * p.scale,
                    2.4 * p.scale,
                    ctx.tone.ink(color).opacity(p.alpha),
                )
                .into_any_element()
        }
    }
}
