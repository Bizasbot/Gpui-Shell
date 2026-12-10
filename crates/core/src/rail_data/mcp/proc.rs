//! Plumbing shared by the probes: background children without a console
//! window, killing a whole process tree, and the JSON-RPC `initialize`
//! request every MCP server is asked first.

use std::process::{Child, Command, Stdio};

use serde_json::{Value, json};

pub(super) const TIMED_OUT: &str = "no respondió a tiempo";

/// A background child: no console window on Windows, its own process group
/// elsewhere (so the whole tree can be signalled).
pub(super) fn prepare(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt as _;
        command.process_group(0);
    }
    #[cfg(not(any(windows, unix)))]
    let _ = command;
}

/// Kill `child` and what it started, then reap it. `cmd /C npx …` leaves
/// the real server as a grandchild: the whole tree goes.
pub(super) fn kill_tree(child: &mut Child) {
    #[cfg(windows)]
    if matches!(child.try_wait(), Ok(None)) {
        let mut kill = Command::new("taskkill");
        kill.args(["/PID", &child.id().to_string(), "/T", "/F"]);
        prepare(&mut kill);
        let _ = kill
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    #[cfg(unix)]
    {
        let _ = Command::new("kill")
            .args(["-KILL", "--", &format!("-{}", child.id())])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// One JSON-RPC request line.
pub(super) fn request(id: u64, method: &str, params: Value) -> String {
    format!(
        "{}\n",
        json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })
    )
}

pub(super) fn initialize() -> String {
    request(
        1,
        "initialize",
        json!({
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": { "name": "gentle-shell-gpui", "version": "1" }
        }),
    )
}
