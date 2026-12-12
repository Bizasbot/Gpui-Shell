//! The monitor: its frame, and on the glass the real output of the busiest
//! window's tool call, drawn as the words of its lines (the glass is too
//! small to read, so a line is its words as bars, toned by what each word
//! is) under a header with the tool and what it works on, in real text.

use gentle_core::hero_activity::HeroActivity;
use gentle_core::hero_activity::ink::{Tone, Word, rows, words};
use gentle_core::hero_activity::motion::{Mode, Ticks, Xf};
use gentle_core::hero_activity::{SCREEN_COLS, SCREEN_ROWS};
use gpui_kit::*;

use super::super::layer::{Frame, hex, ink};
use super::super::sprites as s;
use super::{Ctx, STAGE, push};

const GLASS: Frame = Frame::GLASS;
/// Where the text starts inside the glass, and how a row and a column step.
const X0: f32 = 20.;
const Y0: f32 = 40.;
const ROW: f32 = 14.;
const COL: f32 = 3.95;

pub fn paint(ctx: &Ctx, out: &mut Vec<AnyElement>) {
    let m = &ctx.pose.monitor;
    push(out, STAGE.plain(&s::MON_BASE));
    out.push(
        STAGE
            .at(10., 14., 206., 134.)
            .rounded(px(4.))
            .border_1()
            .border_color(hex(ink::PINK).opacity(0.5 * m.neon))
            .into_any_element(),
    );
    push(out, STAGE.plain(&s::MON_GLASS));
    out.push(glass(ctx));
    push(out, STAGE.moved(&s::MON_ROSE, m.rose));
}

/// The glass and everything drawn on it, clipped to it.
fn glass(ctx: &Ctx) -> AnyElement {
    let m = &ctx.pose.monitor;
    let screen = &ctx.act.screen;
    // Placed on the stage: the glass's own frame would put it at the origin
    // of whatever holds it and stretch it over the whole banner.
    let mut g = STAGE
        .at(GLASS.x, GLASS.y, GLASS.w, GLASS.h)
        .overflow_hidden()
        .rounded(px(3.));
    g = g.child(header(ctx));
    g = match m.mode {
        Mode::Think => g.children(thinking(ctx)),
        _ => g.children(lines(ctx)),
    };
    if let Some(scan) = GLASS.sprite(&s::MON_SCAN, m.scan, None) {
        g = g.child(scan);
    }
    if m.ticks == Ticks::Pass {
        g = g.children(ticks(ctx));
    }
    if screen.live || screen.failed {
        let color = if screen.failed { ink::RED } else { ink::GREEN };
        g = g.child(GLASS.dot(204., 24., 2.2, hex(color).opacity(0.5 + 0.5 * m.caret)));
    }
    if m.red > 0.01 {
        g = g.child(
            GLASS
                .at(14., 18., 198., 126.)
                .bg(hex(ink::RED).opacity(0.3 * m.red)),
        );
    }
    if m.stamp.shown() {
        g = g.child(stamp(ctx));
    }
    if m.ping > 0.01 {
        g = g.child(
            GLASS
                .at(14., 18., 198., 126.)
                .bg(hex(0xffffff).opacity(0.22 * m.ping)),
        );
    }
    g.into_any_element()
}

/// The tool and what it works on, as text.
fn header(ctx: &Ctx) -> Div {
    let screen = &ctx.act.screen;
    let title = if screen.tool.is_empty() {
        "Gentle Shell".to_string()
    } else if screen.subject.is_empty() {
        screen.tool.clone()
    } else {
        format!("{} · {}", screen.tool, screen.subject)
    };
    GLASS
        .at(20., 22., 176., 12.)
        .overflow_hidden()
        .whitespace_nowrap()
        .text_size(ctx.text(8.5))
        .font_family(crate::shared::ui::mono())
        .text_color(hex(ink::TEAL).opacity(0.85))
        .child(title)
}

/// What the open windows are doing, as rows, for when no tool call has
/// output to show: the monitor never sits on a bare caret while windows are
/// open.
fn facts(act: &HeroActivity) -> Vec<Vec<Word>> {
    let plural = |n: u32, one: &str, many: &str| {
        format!("{n} {}", if n == 1 { one } else { many })
    };
    [
        (act.running, "$ {} en curso", "sesión", "sesiones"),
        (act.needs_you, "> {} esperando", "sesión", "sesiones"),
        (act.idle, "{} en reposo", "sesión", "sesiones"),
    ]
    .into_iter()
    .filter(|(n, ..)| *n > 0)
    .map(|(n, line, one, many)| {
        words(&line.replace("{}", &plural(n, one, many)))
    })
    .collect()
}

/// The words of the output lines, scrolling while code is written.
fn lines(ctx: &Ctx) -> Vec<Div> {
    let m = &ctx.pose.monitor;
    let all = if ctx.act.screen.lines.is_empty() {
        facts(ctx.act)
    } else {
        rows(&ctx.act.screen)
    };
    let mut out = Vec::new();
    if all.is_empty() {
        out.push(caret(0., 0., ctx));
        return out;
    }
    let scrolling = m.mode == Mode::Code && all.len() > 1;
    let (first, shift) = if scrolling {
        (m.scroll.floor() as usize, m.scroll.fract() * ROW)
    } else {
        (0, 0.)
    };
    let dim = if m.mode == Mode::Rest { 0.5 } else { 1. };
    let shown = if scrolling {
        SCREEN_ROWS + 1
    } else {
        all.len().min(SCREEN_ROWS)
    };
    let mut last = (0, 0);
    for r in 0..shown {
        let line = &all[(first + r) % all.len()];
        let y = Y0 + r as f32 * ROW - shift;
        let fade = if scrolling && r == 0 {
            1. - m.scroll.fract()
        } else {
            1.
        };
        for w in line {
            out.push(word(w, y, dim * fade));
        }
        if let Some(w) = line.last() {
            last = (w.col + w.len, r);
        }
    }
    if !scrolling && m.mode != Mode::Scan {
        out.push(caret(last.0 as f32, last.1 as f32, ctx));
    }
    out
}

fn tone_color(tone: Tone) -> Hsla {
    match tone {
        Tone::Plain => hex(ink::TEXT).opacity(0.6),
        Tone::Good => hex(ink::GREEN).opacity(0.95),
        Tone::Bad => hex(ink::RED).opacity(0.95),
        Tone::Path => hex(ink::BLUE).opacity(0.85),
        Tone::Number => hex(ink::CREAM).opacity(0.85),
        Tone::Text => hex(ink::PINK).opacity(0.85),
    }
}

fn word(w: &Word, y: f32, alpha: f32) -> Div {
    GLASS.bar(
        X0 + w.col as f32 * COL,
        y,
        (w.len as f32 * COL - 1.).max(1.5),
        4.,
        tone_color(w.tone).opacity(alpha),
    )
}

fn caret(col: f32, row: f32, ctx: &Ctx) -> Div {
    let a = ctx.pose.monitor.caret;
    GLASS.bar(
        X0 + (col.min(SCREEN_COLS as f32 - 1.) + 1.) * COL,
        Y0 + row * ROW - 1.,
        3.,
        6.,
        hex(ink::TEAL).opacity(a),
    )
}

/// A spinner and an indeterminate bar while the model thinks.
fn thinking(ctx: &Ctx) -> Vec<Div> {
    let m = &ctx.pose.monitor;
    let mut out = Vec::new();
    for i in 0..8 {
        let angle = (i as f32 / 8. - m.spin) * std::f32::consts::TAU;
        let behind = ((i as f32 / 8. - m.spin).rem_euclid(1.)).max(0.);
        out.push(GLASS.dot(
            113. + 13. * angle.cos(),
            76. + 13. * angle.sin(),
            2.4,
            hex(ink::PURPLE).opacity(1. - behind * 0.85),
        ));
    }
    out.push(GLASS.bar(53., 108., 120., 3., hex(ink::PURPLE).opacity(0.2)));
    let at = 53. + m.bar * 90.;
    out.push(GLASS.bar(at, 108., 30., 3., hex(ink::PURPLE).opacity(0.9)));
    out
}

/// A green tick at the end of each row, in turn, while tests run.
fn ticks(ctx: &Ctx) -> Vec<Div> {
    let m = &ctx.pose.monitor;
    let rows = rows(&ctx.act.screen).len().min(SCREEN_ROWS);
    let shown = (m.bar * rows as f32).ceil() as usize;
    (0..shown.min(rows))
        .map(|r| {
            GLASS
                .at(200., Y0 + r as f32 * ROW - 3., 10., 10.)
                .text_size(ctx.text(8.))
                .text_color(hex(ink::GREEN))
                .child("✓")
        })
        .collect()
}

/// The commit stamp, popping in over the glass.
fn stamp(ctx: &Ctx) -> Div {
    let xf: Xf = ctx.pose.monitor.stamp;
    let (w, h) = (92. * xf.sx, 26. * xf.sy);
    GLASS
        .at(113. - w / 2., 81. - h / 2., w, h)
        .rounded(px(3.))
        .border_2()
        .border_color(hex(ink::GREEN).opacity(xf.a))
        .bg(hex(0x07140d).opacity(0.7 * xf.a))
        .flex()
        .items_center()
        .justify_center()
        .text_size(ctx.text(13. * xf.sx))
        .font_family(crate::shared::ui::mono())
        .text_color(hex(ink::GREEN).opacity(xf.a))
        .child("COMMIT")
}
