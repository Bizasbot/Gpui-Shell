//! Alan: torso, head with its eyes, brows and mustache, sweat, the hands on
//! the keyboard and the "?" bubble when a window waits for the user.

use gentle_core::hero_activity::motion::Xf;
use gpui_kit::*;

use super::super::layer::{hex, ink};
use super::super::sprites as s;
use super::{Ctx, STAGE, push};

/// The sweat drops' own centres, in scene units.
const SWEAT_AT: [(f32, f32); 3] = [(400., 70.), (406., 98.), (216., 88.)];
/// Where each key's glow sits.
const KEY_AT: [(f32, f32); 7] = [
    (194.5, 265.6),
    (242.4, 263.1),
    (219.1, 276.3),
    (231.7, 287.7),
    (331.4, 267.),
    (378.8, 281.5),
    (342.2, 291.6),
];

/// The scene is drawn at roughly half the reference's size, where the
/// reference's breathing and sway shrink below a pixel or two and read as
/// still. These factors bring them back to a visible amount.
const TORSO_GAIN: f32 = 2.5;
const HEAD_GAIN: f32 = 2.;

/// `xf` with its offsets and scale deviations multiplied by `gain`.
fn livelier(xf: Xf, gain: f32) -> Xf {
    Xf {
        dx: xf.dx * gain,
        dy: xf.dy * gain,
        sx: 1. + (xf.sx - 1.) * gain,
        sy: 1. + (xf.sy - 1.) * gain,
        a: xf.a,
    }
}

/// The torso, breathing about his waist.
pub fn body(ctx: &Ctx, out: &mut Vec<AnyElement>) {
    let torso = livelier(ctx.pose.alan.torso, TORSO_GAIN);
    push(out, STAGE.sprite(&s::TORSO, torso, Some((300., 300.))));
}

/// The head and everything on it, then the sweat.
pub fn head(ctx: &Ctx, out: &mut Vec<AnyElement>) {
    let a = &ctx.pose.alan;
    let h = livelier(a.head, HEAD_GAIN);
    let at = |xf: Xf| Xf {
        a: xf.a,
        ..h.moved(xf.dx * HEAD_GAIN, xf.dy * HEAD_GAIN)
    };
    push(out, STAGE.moved(&s::HEAD_BASE, h));
    push(out, STAGE.moved(&s::EYES_UNDER, h));
    push(out, STAGE.moved(&s::IRISES, at(a.irises)));
    // The lids close from the top: scale about the lid's upper edge.
    for lid in [a.lid_l, a.lid_r] {
        if lid.sy > 0.04 {
            let xf = Xf::new(h.dx + lid.dx, h.dy, 1., lid.sy, 1.);
            push(out, STAGE.sprite(&s::LID, xf, Some((s::LID.x, s::LID.y))));
        }
    }
    push(out, STAGE.moved(&s::EYES_OVER, h));
    push(out, STAGE.moved(&s::BROWS, at(a.brows)));
    push(out, STAGE.moved(&s::MUS_BODY, h));
    push(out, STAGE.moved(&s::MUS_L[a.mus_l.min(3)], h));
    push(out, STAGE.moved(&s::MUS_R[a.mus_r.min(3)], h));
    push(out, STAGE.moved(&s::GLASSES, h));
    push(out, STAGE.moved(&s::LENSWEEP, at(a.lensweep)));
    for (drop, (x, y)) in a.sweat.iter().zip(SWEAT_AT) {
        push(out, STAGE.centred(&s::SWEAT, x, y, *drop));
    }
}

/// The arms, the keyboard with its lit keys and the two hands (the right one
/// rises to wave when Alan is clicked).
pub fn hands(ctx: &Ctx, out: &mut Vec<AnyElement>) {
    let (a, keys) = (&ctx.pose.alan, &ctx.pose.keys);
    push(out, STAGE.plain(&s::ARMS));
    push(out, STAGE.plain(&s::KBD));
    for (glow, (x, y)) in keys.glow.iter().zip(KEY_AT) {
        push(out, STAGE.centred(&s::KEYGLOW, x, y, Xf::fade(*glow)));
    }
    push(out, STAGE.moved(&s::HAND_L, keys.hand_l));
    push(
        out,
        STAGE.moved(&s::HAND_R, keys.hand_r.moved(a.wave.dx, a.wave.dy)),
    );
    push(out, STAGE.moved(&s::HANDBLUR, keys.blur));
}

/// The "?" bubble beside his head while a window waits for an answer.
pub fn bubble(ctx: &Ctx, out: &mut Vec<AnyElement>) {
    let ask = ctx.pose.alan.ask;
    if ask < 0.02 {
        return;
    }
    out.push(
        STAGE
            .at(364., 26., 26., 26.)
            .rounded_full()
            .bg(hex(ink::PURPLE).opacity(0.9 * ask))
            .border_1()
            .border_color(hex(ink::TEXT).opacity(0.8 * ask))
            .flex()
            .items_center()
            .justify_center()
            .text_size(ctx.text(15.))
            .text_color(hex(0x1b1230).opacity(ask))
            .child("?")
            .into_any_element(),
    );
}
