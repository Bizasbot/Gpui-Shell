use serde_json::json;

use super::*;

fn tool(name: &str, args: serde_json::Value, status: ToolStatus, output: &str) -> Item {
    Item::Tool {
        call_id: "1".into(),
        name: name.into(),
        args,
        status,
        output: output.into(),
        images: Vec::new(),
        details: serde_json::Value::Null,
        duration_ms: None,
    }
}

fn transcript(running: bool, items: Vec<Item>) -> Transcript {
    let mut t = Transcript::default();
    t.running = running;
    t.items = items;
    t
}

#[test]
fn a_running_edit_is_editing_and_its_output_is_the_screen() {
    let t = transcript(
        true,
        vec![tool(
            "edit",
            json!({ "path": "src/lib.rs" }),
            ToolStatus::Running,
            "a\nb\n\nc",
        )],
    );
    let pulse = SessionPulse::of(1, &t, false, 0, true);
    assert!(pulse.running && pulse.contexts.contains(Context::Editing));
    assert!(!pulse.contexts.contains(Context::Thinking));
    assert_eq!(pulse.screen.subject, "src/lib.rs");
    assert_eq!(pulse.screen.lines, ["a", "b", "c"]);
    assert!(pulse.screen.live && !pulse.screen.failed);
}

#[test]
fn a_turn_with_no_tool_is_thinking() {
    let pulse = SessionPulse::of(1, &transcript(true, vec![]), false, 0, true);
    assert_eq!(pulse.contexts.dominant(), Context::Thinking);
}

#[test]
fn finished_calls_are_counted_and_the_last_one_remembered() {
    let t = transcript(
        false,
        vec![
            tool("read", json!({}), ToolStatus::Done, ""),
            tool(
                "bash",
                json!({ "command": "git commit -m x" }),
                ToolStatus::Failed,
                "no",
            ),
        ],
    );
    let pulse = SessionPulse::of(1, &t, false, 0, false);
    assert_eq!(pulse.settled_tools, 2);
    assert_eq!(
        pulse.last_settled,
        Some(Settled {
            context: Context::Commit,
            ok: false
        })
    );
    assert!(!pulse.running && pulse.screen.failed);
}

#[test]
fn helpers_at_work_add_delegation() {
    let pulse = SessionPulse::of(1, &transcript(true, vec![]), false, 2, true);
    assert!(pulse.contexts.contains(Context::Delegating));
}

#[test]
fn long_lines_are_cut_for_the_glass() {
    let long = "x".repeat(80);
    let cut = clip(&long);
    assert_eq!(cut.chars().count(), SCREEN_COLS);
    assert!(cut.ends_with('…'));
    assert_eq!(clip("short"), "short");
}

fn pulse(id: u64, running: bool, needs_you: bool, context: Option<Context>) -> SessionPulse {
    let mut contexts = ContextSet::default();
    if let Some(c) = context {
        contexts.insert(c);
    }
    SessionPulse {
        id,
        running,
        needs_you,
        contexts,
        running_tools: usize::from(running),
        settled_tools: 0,
        last_settled: None,
        screen: Screen {
            tool: format!("tool{id}"),
            ..Screen::default()
        },
    }
}

#[test]
fn counts_cover_every_session_and_intensity_grows_with_busy_ones() {
    let none = aggregate(&[pulse(1, false, false, None), pulse(2, false, false, None)]);
    assert_eq!((none.running, none.needs_you, none.idle), (0, 0, 2));
    assert_eq!(none.intensity(), 0.);
    assert_eq!(none.context(), Context::Idle);
    let mixed = aggregate(&[
        pulse(1, true, false, Some(Context::Reading)),
        pulse(2, true, false, Some(Context::Editing)),
        pulse(3, false, true, None),
        pulse(4, false, false, None),
    ]);
    assert_eq!((mixed.running, mixed.needs_you, mixed.idle), (2, 1, 1));
    assert_eq!(mixed.context(), Context::Editing);
    assert!(mixed.contexts.contains(Context::Reading));
    assert!(mixed.intensity() > aggregate(&[pulse(1, true, false, None)]).intensity());
    assert!(mixed.busy());
}

#[test]
fn the_busiest_session_owns_the_monitor() {
    let mut heavy = pulse(7, true, false, Some(Context::Shell));
    heavy.running_tools = 5;
    let act = aggregate(&[pulse(1, true, false, None), heavy]);
    assert_eq!(act.busiest, Some(7));
    assert_eq!(act.screen.tool, "tool7");
}

#[test]
fn an_idle_monitor_keeps_the_last_real_text() {
    let mut quiet = pulse(3, false, false, None);
    quiet.screen.context = Some(Context::Reading);
    let act = aggregate(&[quiet]);
    assert_eq!(act.busiest, None);
    assert_eq!(act.screen.tool, "tool3");
}

#[test]
fn a_plain_terminal_running_a_command_makes_the_scene_work() {
    let act = aggregate(&[SessionPulse::shell(7)]);
    assert_eq!(act.running, 1);
    assert_eq!(act.context, Some(Context::Shell));
    assert!(act.busy());
    assert_eq!(act.busiest, Some(7));
}
