//! What a tool call is doing, in the terms the hero scene acts out: reading,
//! searching, editing, running a shell, tests, a build, a git commit,
//! delegating, saving to Engram. Pure text rules over the real tool name and
//! arguments; nothing is guessed from anything else.

use serde_json::Value;

use crate::transcript::steps::StepKind;

/// What a session is doing right now, as the scene acts it out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Context {
    /// Nothing is going on.
    Idle,
    /// The model is thinking or streaming its answer.
    Thinking,
    Reading,
    Searching,
    Editing,
    Shell,
    Testing,
    Building,
    /// A `git commit`.
    Commit,
    /// Sub-agents or helpers at work.
    Delegating,
    /// An Engram save.
    Memory,
    Web,
    /// Some other tool at work.
    Working,
    /// A tool call failed.
    Failed,
    /// A turn just finished.
    Done,
}

impl Context {
    /// Every context, in the order [`Context::priority`] ranks them.
    pub const ALL: [Context; 15] = [
        Context::Failed,
        Context::Commit,
        Context::Memory,
        Context::Testing,
        Context::Building,
        Context::Editing,
        Context::Delegating,
        Context::Shell,
        Context::Searching,
        Context::Reading,
        Context::Web,
        Context::Working,
        Context::Thinking,
        Context::Done,
        Context::Idle,
    ];

    /// Lower wins when several sessions do different things at once: what
    /// changes the world (a commit, a save, an edit) outranks what only looks.
    pub fn priority(self) -> usize {
        Self::ALL
            .iter()
            .position(|c| *c == self)
            .unwrap_or(usize::MAX)
    }

    pub(super) fn bit(self) -> u16 {
        1 << (self as u16)
    }
}

/// A set of contexts, one bit each.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ContextSet(u16);

impl ContextSet {
    pub fn insert(&mut self, context: Context) {
        self.0 |= context.bit();
    }

    pub fn contains(self, context: Context) -> bool {
        self.0 & context.bit() != 0
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// The highest-priority context in the set; `Idle` when empty.
    pub fn dominant(self) -> Context {
        Context::ALL
            .into_iter()
            .find(|c| self.contains(*c))
            .unwrap_or(Context::Idle)
    }
}

/// The tool call's most telling argument: a path, a command, a query.
pub fn subject(args: &Value) -> String {
    [
        "path",
        "file_path",
        "command",
        "pattern",
        "query",
        "url",
        "task",
        "prompt",
    ]
    .iter()
    .find_map(|key| args[*key].as_str())
    .map(|s| s.lines().next().unwrap_or_default().trim().to_string())
    .unwrap_or_default()
}

/// What the tool is classified by: the command line, or the script of a
/// `codemode` call (it can run anything, including saves and commits).
fn command_text(args: &Value) -> &str {
    ["command", "code"]
        .iter()
        .find_map(|key| args[*key].as_str())
        .unwrap_or_default()
}

fn has_word(text: &str, words: &[&str]) -> bool {
    words.iter().any(|w| text.contains(w))
}

/// The context of a shell command line.
pub fn command_context(command: &str) -> Context {
    let text = command.to_ascii_lowercase();
    if text.contains("git commit") {
        Context::Commit
    } else if has_word(
        &text,
        &[
            "cargo test",
            "cargo nextest",
            "npm test",
            "npm run test",
            "pnpm test",
            "yarn test",
            "pytest",
            "vitest",
            "jest",
            "go test",
            "dotnet test",
            "mvn test",
            "gradle test",
            "ctest",
            "rspec",
        ],
    ) {
        Context::Testing
    } else if has_word(
        &text,
        &[
            "cargo build",
            "cargo check",
            "cargo clippy",
            "npm run build",
            "pnpm build",
            "yarn build",
            "tsc",
            "make",
            "cmake",
            "gradle build",
            "mvn package",
            "go build",
            "dotnet build",
        ],
    ) {
        Context::Building
    } else {
        Context::Shell
    }
}

/// Engram tools that write (the reads are plain lookups).
fn is_memory_write(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.contains("engram")
        && has_word(
            &name,
            &[
                "save",
                "update",
                "summary",
                "capture",
                "judge",
                "consolidate",
            ],
        )
        || has_word(
            &name,
            &[
                "mem_save",
                "mem_update",
                "mem_session_summary",
                "mem_capture",
            ],
        )
}

/// The context of the tool call `name` with `args`.
pub fn tool_context(name: &str, args: &Value) -> Context {
    if is_memory_write(name) {
        return Context::Memory;
    }
    match StepKind::of(name) {
        StepKind::Read => Context::Reading,
        StepKind::Search => Context::Searching,
        StepKind::Edit => Context::Editing,
        StepKind::Delegate => Context::Delegating,
        StepKind::Web => Context::Web,
        StepKind::Command => {
            let text = command_text(args);
            if has_word(text, &["mem_save", "mem_update", "mem_session_summary"]) {
                Context::Memory
            } else if name == "codemode" && has_word(text, &["subagent_"]) {
                Context::Delegating
            } else if name == "codemode" {
                Context::Working
            } else {
                command_context(text)
            }
        }
        StepKind::Other => Context::Working,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn plain_tools_map_to_what_they_do() {
        let none = json!({});
        assert_eq!(tool_context("read", &none), Context::Reading);
        assert_eq!(tool_context("grep", &none), Context::Searching);
        assert_eq!(tool_context("write", &none), Context::Editing);
        assert_eq!(tool_context("subagent_run", &none), Context::Delegating);
        assert_eq!(tool_context("web_fetch", &none), Context::Web);
        assert_eq!(tool_context("something_else", &none), Context::Working);
    }

    #[test]
    fn shell_commands_are_told_apart() {
        let run = |c: &str| tool_context("bash", &json!({ "command": c }));
        assert_eq!(run("git commit -m x"), Context::Commit);
        assert_eq!(run("cargo test --workspace"), Context::Testing);
        assert_eq!(run("npm run build"), Context::Building);
        assert_eq!(run("ls -la"), Context::Shell);
        assert_eq!(run("git status"), Context::Shell);
    }

    #[test]
    fn engram_writes_are_memory_and_reads_are_not() {
        let none = json!({});
        assert_eq!(tool_context("mem_save", &none), Context::Memory);
        assert_eq!(
            tool_context("mcp__engram__mem_update", &none),
            Context::Memory
        );
        assert_ne!(tool_context("mem_search", &none), Context::Memory);
        let script = json!({ "code": "await tools.mem_save({title: 'x'})" });
        assert_eq!(tool_context("codemode", &script), Context::Memory);
    }

    #[test]
    fn codemode_that_delegates_is_delegating() {
        let script = json!({ "code": "await tools.subagent_run({})" });
        assert_eq!(tool_context("codemode", &script), Context::Delegating);
        let other = json!({ "code": "return 1" });
        assert_eq!(tool_context("codemode", &other), Context::Working);
    }

    #[test]
    fn the_subject_is_the_first_telling_argument_line() {
        assert_eq!(subject(&json!({ "path": "src/a.rs" })), "src/a.rs");
        assert_eq!(subject(&json!({ "command": "ls\nwc" })), "ls");
        assert_eq!(subject(&json!({})), "");
    }

    #[test]
    fn the_dominant_context_follows_priority() {
        let mut set = ContextSet::default();
        assert_eq!(set.dominant(), Context::Idle);
        set.insert(Context::Reading);
        set.insert(Context::Editing);
        assert_eq!(set.dominant(), Context::Editing);
        set.insert(Context::Commit);
        assert_eq!(set.dominant(), Context::Commit);
        assert!(set.contains(Context::Reading) && !set.contains(Context::Web));
    }
}
