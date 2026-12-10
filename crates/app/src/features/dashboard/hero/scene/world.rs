//! The rose and the Engram elephant.

use gentle_core::hero_activity::motion::Xf;
use gpui_kit::*;

use super::super::sprites as s;
use super::{Ctx, STAGE, push};

/// Where each petal starts, and each elephant fragment.
const PETAL_AT: [(f32, f32); 6] = [
    (473.6, 112.),
    (485.6, 142.),
    (431., 172.),
    (460., 96.),
    (475.4, 158.),
    (417., 132.),
];
const FRAG_AT: [(f32, f32); 5] = [
    (89.6, 180.2),
    (134.4, 178.9),
    (129.2, 213.2),
    (85.6, 197.8),
    (131.8, 199.1),
];
/// The elephant hops about its feet.
const FEET: (f32, f32) = (109., 216.);

pub fn rose(ctx: &Ctx, out: &mut Vec<AnyElement>) {
    let r = &ctx.pose.rose;
    push(out, STAGE.moved(&s::ROSE_GLOW, r.glow));
    push(out, STAGE.moved(&s::ROSE_RING, r.ring));
    push(out, STAGE.moved(&s::ROSE_UNFURL, r.unfurl));
    push(out, STAGE.plain(&s::ROSE_STEM));
    push(out, STAGE.moved(&s::ROSE_STEMLIGHT, Xf::fade(r.stemlight)));
    push(out, STAGE.moved(&s::ROSE_BLOOM, r.bloom));
    push(out, STAGE.moved(&s::ROSE_SHIMMER, Xf::fade(r.shimmer)));
    for (petal, (x, y)) in r.petals.iter().zip(PETAL_AT) {
        push(out, STAGE.centred(&s::ROSE_PETAL, x, y, *petal));
    }
}

pub fn elephant(ctx: &Ctx, out: &mut Vec<AnyElement>) {
    let e = &ctx.pose.elephant;
    // A part of the elephant: the group's hop plus the part's own move.
    let grouped = |own: Xf| Xf {
        dx: e.hop.dx + own.dx,
        dy: e.hop.dy + own.dy,
        sx: e.hop.sx * own.sx,
        sy: e.hop.sy * own.sy,
        a: own.a,
    };
    let part = |out: &mut Vec<AnyElement>, sprite, own: Xf| {
        push(out, STAGE.sprite(sprite, grouped(own), Some(FEET)));
    };
    push(
        out,
        STAGE.moved(&s::EG_HALO, e.halo.moved(e.hop.dx, e.hop.dy)),
    );
    for (frag, (x, y)) in e.frags.iter().zip(FRAG_AT) {
        push(
            out,
            STAGE.centred(&s::EG_FRAG, x + e.hop.dx, y + e.hop.dy, *frag),
        );
    }
    part(out, &s::EG_BODY, Xf::ID);
    part(out, &s::EG_EARL[e.ear_l.min(3)], Xf::ID);
    part(out, &s::EG_EARR[e.ear_r.min(3)], Xf::ID);
    part(out, &s::EG_HEAD, e.head);
    part(out, &s::EG_TRUNK[e.trunk.min(3)], e.head);
    if e.lid > 0.5 {
        part(out, &s::EG_LID, e.head);
    }
    part(out, &s::EG_LABEL, Xf::ID);
}
