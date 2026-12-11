//! What every open session is doing, boiled down to one cheap snapshot for
//! the Dashboard hero. [`SessionPulse::of`] reads one transcript's real
//! signals (running tools, streaming, the last finished call);
//! [`aggregate`] folds the pulses of all open windows into a
//! [`HeroActivity`]; [`tracker::HeroTracker`] adds the one-shot moments (a
//! commit landed, a memory was saved, a call failed, a turn finished).
//! Nothing here is invented: every field comes from the transcript.

use std::sync::Arc;

use crate::transcript::{Block, Item, ToolStatus, Transcript};

pub mod classify;
pub mod ink;
pub mod motion;
pub mod tracker;

#[cfg(test)]
mod tests;

pub use classify::{Context, ContextSet};

/// Columns of the monitor's glass: what the scene can show of a line.
pub const SCREEN_COLS: usize = 46;
/// Rows of the monitor's glass.
pub const SCREEN_ROWS: usize = 6;

/// What the monitor shows: the tool the busiest session is running (or ran
/// last), as real text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Screen {
    /// The tool's name (`read`, `bash`, …).
    pub tool: String,
    /// Its most telling argument: the path, the command, the query.
    pub subject: String,
    pub context: Option<Context>,
    /// The latest lines of its output, already cut to [`SCREEN_COLS`].
    pub lines: Vec<String>,
    /// The call is still running.
    pub live: bool,
    /// The call failed.
    pub failed: bool,
}

/// How the last finished tool call ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settled {
    pub context: Context,
    pub ok: bool,
}

/// One session's signals, read from its transcript.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionPulse {
    /// Stable per session, to follow it from frame to frame.
    pub id: u64,
    /// A turn is running or a `!command` shell is.
    pub running: bool,
    /// A dialog waits for the user.
    pub needs_you: bool,
    /// What it is doing right now.
    pub contexts: ContextSet,
    /// Tool calls (and `!command`s) still running.
    pub running_tools: usize,
    /// Tool calls that finished, ever: a rise is a new result.
    pub settled_tools: usize,
    /// The newest finished call.
    pub last_settled: Option<Settled>,
    pub screen: Screen,
}

impl SessionPulse {
    /// The pulse of `transcript`. `helpers_working` counts the session's
    /// sub-agents at work and `in_use` is the Dashboard's own notion of a
    /// session with current work (a live turn, an open todo, a helper).
    pub fn of(
        id: u64,
        transcript: &Transcript,
        needs_you: bool,
        helpers_working: usize,
        in_use: bool,
    ) -> Self {
        let mut contexts = ContextSet::default();
        let mut running_tools = 0;
        let mut settled_tools = 0;
        let mut last_settled = None;
        let mut shell_running = false;
        let mut thinking = false;
        let mut live_tool: Option<usize> = None;
        let mut last_tool: Option<usize> = None;
        for (ix, item) in transcript.items.iter().enumerate() {
            match item {
                Item::Tool {
                    name, args, status, ..
                } => {
                    let context = classify::tool_context(name, args);
                    last_tool = Some(ix);
                    if *status == ToolStatus::Running {
                        running_tools += 1;
                        contexts.insert(context);
                        live_tool = Some(ix);
                    } else {
                        settled_tools += 1;
                        last_settled = Some(Settled {
                            context,
                            ok: *status == ToolStatus::Done,
                        });
                    }
                }
                Item::Shell { running: true, .. } => {
                    shell_running = true;
                    running_tools += 1;
                }
                Item::Assistant {
                    streaming: true,
                    blocks,
                    ..
                } => {
                    thinking = blocks
                        .iter()
                        .any(|b| matches!(b, Block::Thinking(_) | Block::Text(_)));
                }
                _ => {}
            }
        }
        let running = transcript.running || shell_running;
        if shell_running {
            contexts.insert(Context::Shell);
        }
        if helpers_working > 0 {
            contexts.insert(Context::Delegating);
        }
        if running && (contexts.is_empty() || thinking) {
            contexts.insert(Context::Thinking);
        }
        // Idle sessions with work in use (an open todo) count as busy too.
        let running = running || in_use && helpers_working > 0;
        let screen = screen_of(transcript, live_tool.or(last_tool));
        Self {
            id,
            running,
            needs_you,
            contexts,
            running_tools,
            settled_tools,
            last_settled,
            screen,
        }
    }

    /// A plain terminal with a command running at its prompt: no agent and
    /// no transcript, only the fact that the shell is at work.
    pub fn shell(id: u64) -> Self {
        let mut contexts = ContextSet::default();
        contexts.insert(Context::Shell);
        Self {
            id,
            running: true,
            needs_you: false,
            contexts,
            running_tools: 1,
            settled_tools: 0,
            last_settled: None,
            screen: Screen {
                tool: "shell".into(),
                subject: "terminal".into(),
                context: Some(Context::Shell),
                lines: Vec::new(),
                live: true,
                failed: false,
            },
        }
    }

    /// How much is going on in this session, to pick the busiest one.
    fn weight(&self) -> usize {
        usize::from(self.running) * 4 + self.running_tools + usize::from(self.needs_you)
    }
}

/// The monitor's text for the tool at `ix`.
fn screen_of(transcript: &Transcript, ix: Option<usize>) -> Screen {
    let Some(Item::Tool {
        name,
        args,
        status,
        output,
        ..
    }) = ix.and_then(|ix| transcript.items.get(ix))
    else {
        return Screen::default();
    };
    let mut lines: Vec<String> = output
        .lines()
        .rev()
        .map(str::trim_end)
        .filter(|l| !l.trim().is_empty())
        .take(SCREEN_ROWS)
        .map(clip)
        .collect();
    lines.reverse();
    Screen {
        tool: name.clone(),
        subject: clip(&classify::subject(args)),
        context: Some(classify::tool_context(name, args)),
        lines,
        live: *status == ToolStatus::Running,
        failed: *status == ToolStatus::Failed,
    }
}

/// `line` cut to what fits on the glass, with an ellipsis.
pub fn clip(line: &str) -> String {
    let line = line.replace('\t', "  ");
    if line.chars().count() <= SCREEN_COLS {
        return line;
    }
    let mut out: String = line.chars().take(SCREEN_COLS - 1).collect();
    out.push('…');
    out
}

/// A moment the scene reacts to once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moment {
    /// A `git commit` ran: the stamp and the confetti.
    Commit,
    /// A memory was saved: the elephant glows.
    Memory,
    /// A tool call failed.
    Failed,
    /// A turn finished.
    Done,
}

/// A [`Moment`] and when it began (ms on the scene's clock).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Happening {
    pub moment: Moment,
    pub since_ms: u64,
}

/// The whole picture, cheap to copy around and to read every frame.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HeroActivity {
    /// Sessions working.
    pub running: u32,
    /// Sessions waiting on the user.
    pub needs_you: u32,
    /// Sessions open and quiet.
    pub idle: u32,
    /// Everything the busy sessions are doing.
    pub contexts: ContextSet,
    /// The one to stage: the dominant context of the busy sessions.
    pub context: Option<Context>,
    /// The busiest session, for the monitor and the click.
    pub busiest: Option<u64>,
    /// The monitor's real text (the busiest session's).
    pub screen: Arc<Screen>,
    /// The latest one-shot moment, while it lasts.
    pub happening: Option<Happening>,
}

impl HeroActivity {
    /// 0 = quiet, 1 = everything at full tilt: more busy windows, more motion.
    pub fn intensity(&self) -> f32 {
        match self.running {
            0 => 0.,
            1 => 0.55,
            2 => 0.75,
            3 => 0.9,
            _ => 1.,
        }
    }

    /// Someone is working.
    pub fn busy(&self) -> bool {
        self.running > 0
    }

    /// The dominant context, `Idle` when nothing is going on.
    pub fn context(&self) -> Context {
        self.context.unwrap_or(Context::Idle)
    }
}

/// Folds the pulses of every open session into one [`HeroActivity`] (without
/// moments: the tracker adds those).
pub fn aggregate(pulses: &[SessionPulse]) -> HeroActivity {
    let mut out = HeroActivity::default();
    let mut busiest: Option<&SessionPulse> = None;
    for pulse in pulses {
        if pulse.needs_you {
            out.needs_you += 1;
        }
        if pulse.running {
            out.running += 1;
            for context in Context::ALL {
                if pulse.contexts.contains(context) {
                    out.contexts.insert(context);
                }
            }
        } else if !pulse.needs_you {
            out.idle += 1;
        }
        if (pulse.running || pulse.needs_you) && busiest.is_none_or(|b| pulse.weight() > b.weight())
        {
            busiest = Some(pulse);
        }
    }
    out.context = (!out.contexts.is_empty()).then(|| out.contexts.dominant());
    if let Some(busiest) = busiest {
        out.busiest = Some(busiest.id);
        out.screen = Arc::new(busiest.screen.clone());
    } else if let Some(last) = pulses.iter().find(|p| p.screen.context.is_some()) {
        // Nothing runs: the monitor keeps the last real thing it showed.
        out.screen = Arc::new(last.screen.clone());
    }
    out
}
