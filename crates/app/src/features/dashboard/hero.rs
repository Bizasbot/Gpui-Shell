//! The rail's hero banner, ported from Gentleman Terminal's `railhero.ts`:
//! Alan typing on the pink keyboard, the monitor, the rose and the Engram
//! elephant, in a 9 s loop.
//!
//! The reference draws a live vector scene with ~110 CSS animations; GPUI
//! has no CSS animation engine, so the loop is pre-rendered from the
//! reference's own SVG and CSS into `assets/hero/hero-frames.bin`: 90 JPEG
//! frames (10 fps) for each of the two states, `idle` and `working`. The
//! state is real: it follows whether the shown session has a live turn. The
//! monitor's "idle"/"live" badge is part of each frame, so it moves with the
//! monitor's own sway. Reduced motion shows the first frame of the state.
//!
//! The banner is its own view so the 10 fps redraw repaints only the banner,
//! never the whole Dashboard.

use std::sync::Arc;
use std::sync::LazyLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use gentle_core::build_info::BuildInfo;

use crate::shared::ui;

/// The pre-rendered scene; see the module docs and `frames::parse`.
static PACK: &[u8] = include_bytes!("../../../assets/hero/hero-frames.bin");
static FRAMES: LazyLock<Option<Frames>> = LazyLock::new(|| Frames::parse(PACK));

/// The loop's length in the reference (`HERO_CYCLE_S`).
const LOOP_MS: u64 = 9_000;
/// Decoded frames kept alive: the one on screen and the next.
const KEEP: usize = 3;

/// The pack's index: where each JPEG starts, and how the loop is cut.
struct Frames {
    per_state: usize,
    frame_ms: u64,
    /// `offsets[i]..offsets[i + 1]` is frame `i` of the data, idle first.
    offsets: Vec<usize>,
    data: &'static [u8],
}

impl Frames {
    /// `GHF1`, `u8` states, `u16` frames per state, `u8` fps, the `u32`
    /// offsets (one more than frames), then the data; all little endian.
    fn parse(bytes: &'static [u8]) -> Option<Self> {
        let head = bytes.get(..8)?;
        if &head[..4] != b"GHF1" {
            return None;
        }
        let states = usize::from(head[4]);
        let per_state = usize::from(u16::from_le_bytes([head[5], head[6]]));
        let fps = u64::from(head[7]);
        if states != 2 || per_state == 0 || fps == 0 {
            return None;
        }
        let count = states * per_state + 1;
        let table = bytes.get(8..8 + count * 4)?;
        let data = &bytes[8 + count * 4..];
        let (words, _) = table.as_chunks::<4>();
        let offsets: Vec<usize> = words
            .iter()
            .map(|w| u32::from_le_bytes(*w) as usize)
            .collect();
        let sorted = offsets.windows(2).all(|w| w[0] < w[1]);
        if !sorted || offsets.first() != Some(&0) || offsets.last().copied()? > data.len() {
            return None;
        }
        Some(Self {
            per_state,
            frame_ms: 1_000 / fps,
            offsets,
            data,
        })
    }

    /// The pack index of the frame to show `ms` into the loop; `held` keeps
    /// the state's first frame (reduced motion).
    fn index(&self, working: bool, ms: u64, held: bool) -> usize {
        let step = if held {
            0
        } else {
            (ms % LOOP_MS / self.frame_ms) as usize
        };
        usize::from(working) * self.per_state + step.min(self.per_state - 1)
    }

    fn jpeg(&self, index: usize) -> Option<&'static [u8]> {
        self.data
            .get(*self.offsets.get(index)?..*self.offsets.get(index + 1)?)
    }
}

/// Milliseconds on the wall clock, so every banner (and a reopened panel)
/// is at the same point of the loop.
fn wall_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// Decodes one frame into what GPUI paints (it wants BGRA bytes).
fn decode(jpeg: &[u8]) -> Option<Arc<RenderImage>> {
    let mut rgba = image::load_from_memory_with_format(jpeg, image::ImageFormat::Jpeg)
        .ok()?
        .into_rgba8();
    for px in rgba.pixels_mut() {
        px.0.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(rgba)])))
}

/// The banner and the session line under it.
pub struct HeroView {
    /// The shown session has a live turn: the typing loop and the live badge.
    working: bool,
    /// An agent is shown; without one the line says so and the scene idles.
    session: bool,
    build: BuildInfo,
    /// Decoded frames by pack index, newest last.
    cache: Vec<(usize, Arc<RenderImage>)>,
}

impl HeroView {
    pub fn new() -> Self {
        Self {
            working: false,
            session: false,
            build: BuildInfo::current(),
            cache: Vec::new(),
        }
    }

    /// What the Dashboard knows this frame; repaints only on a change.
    pub fn set_state(&mut self, session: bool, working: bool, cx: &mut Context<Self>) {
        let working = session && working;
        if (self.session, self.working) != (session, working) {
            self.session = session;
            self.working = working;
            cx.notify();
        }
    }

    /// The decoded frame `index`, decoding it now when it is not at hand and
    /// freeing the ones no longer needed.
    fn frame(
        &mut self,
        index: usize,
        frames: &Frames,
        window: &mut Window,
    ) -> Option<Arc<RenderImage>> {
        if let Some((_, image)) = self.cache.iter().find(|(i, _)| *i == index) {
            return Some(image.clone());
        }
        let image = decode(frames.jpeg(index)?)?;
        self.cache.push((index, image.clone()));
        while self.cache.len() > KEEP {
            let (_, old) = self.cache.remove(0);
            let _ = window.drop_image(old);
        }
        Some(image)
    }
}

impl Render for HeroView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let reduce_motion = cx.reduce_motion();
        let working = self.working;
        let scene = FRAMES.as_ref().and_then(|frames| {
            let ms = wall_ms();
            let image = self.frame(frames.index(working, ms, reduce_motion), frames, window)?;
            if !reduce_motion {
                // Wake up for the next frame, not a whole frame later.
                let next = frames.frame_ms - ms % frames.frame_ms;
                ui::request_frame_in(Duration::from_millis(next.max(8)), window, cx);
            }
            Some(image)
        });
        let edge = rgb(0xF43888).opacity(if working { 0.55 } else { 0.28 });
        let line = self.build.session_line(self.session);
        let (dot, text) = line.split_at(line.find(' ').unwrap_or(0));
        v_flex()
            .id("dashboard-hero")
            .w_full()
            .flex_none()
            .child(
                div()
                    .relative()
                    .w_full()
                    .aspect_ratio(2.)
                    .overflow_hidden()
                    .bg(rgb(0x0A070C))
                    .border_b_1()
                    .border_color(edge)
                    .when_some(scene, |d, image| {
                        d.child(
                            img(ImageSource::Render(image))
                                .absolute()
                                .top_0()
                                .left_0()
                                .size_full()
                                .object_fit(ObjectFit::Cover),
                        )
                    }),
            )
            .child(
                h_flex()
                    .gap_1()
                    .px(px(6.))
                    .pt(px(3.))
                    .pb(px(10.))
                    .text_size(rems(11.5 / 16.))
                    .text_color(ui::muted())
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .child(
                        div()
                            .text_color(if self.session {
                                ui::success()
                            } else {
                                ui::faint()
                            })
                            .child(dot.to_string()),
                    )
                    .child(text.trim_start().to_string()),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{FRAMES, Frames, decode};

    fn pack(frames: &[&[u8]], per_state: u16, fps: u8) -> &'static [u8] {
        let mut out = b"GHF1".to_vec();
        out.push(2);
        out.extend(per_state.to_le_bytes());
        out.push(fps);
        let mut at = 0u32;
        for f in frames {
            out.extend(at.to_le_bytes());
            at += f.len() as u32;
        }
        out.extend(at.to_le_bytes());
        for f in frames {
            out.extend(*f);
        }
        out.leak()
    }

    #[test]
    fn the_shipped_pack_has_both_states_and_decodes() {
        let frames = FRAMES.as_ref().expect("the pack parses");
        assert_eq!((frames.per_state, frames.frame_ms), (90, 100));
        for index in [0, 89, 90, 179] {
            let image = decode(frames.jpeg(index).expect("frame")).expect("decodes");
            assert_eq!(image.size(0).width.0, 594);
        }
        assert!(frames.jpeg(180).is_none());
    }

    #[test]
    fn the_loop_wraps_and_each_state_has_its_own_frames() {
        let frames = Frames::parse(pack(&[b"a", b"b", b"c", b"d"], 2, 5)).unwrap();
        assert_eq!(frames.frame_ms, 200);
        assert_eq!(frames.index(false, 0, false), 0);
        assert_eq!(frames.index(false, 250, false), 1);
        assert_eq!(frames.index(false, 9_000, false), 0);
        assert_eq!(frames.index(true, 250, false), 3);
        assert_eq!(frames.jpeg(frames.index(true, 0, false)), Some(&b"c"[..]));
    }

    #[test]
    fn reduced_motion_holds_the_first_frame_of_the_state() {
        let frames = Frames::parse(pack(&[b"a", b"b", b"c", b"d"], 2, 5)).unwrap();
        assert_eq!(frames.index(false, 7_300, true), 0);
        assert_eq!(frames.index(true, 7_300, true), 2);
    }

    #[test]
    fn a_damaged_pack_is_refused() {
        assert!(Frames::parse(b"").is_none());
        assert!(Frames::parse(b"XXXX\x02\x02\x00\x0a").is_none());
        let good = pack(&[b"a", b"b", b"c", b"d"], 2, 5);
        assert!(Frames::parse(&good[..good.len() - 1]).is_none());
        assert!(Frames::parse(&good[..20]).is_none());
    }
}
