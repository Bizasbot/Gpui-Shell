//! "Conectar todos": opens every MCP server Gentle Shell is configured with,
//! all at once, and measures what answers. Each server gets its own
//! short-lived process (stdio: `initialize` + `tools/list`; remote: one HTTP
//! `initialize` through `curl`, see `remote`), so nothing here touches a
//! running Gentle Shell session. Every child is killed when it answers, when
//! its time runs out and when its result is in; secrets (env values, the
//! saved access token) start the server or sign the request and are never
//! returned. After Gentleman Terminal's `src-tauri/src/mcp.rs`.
//!
//! Blocking: the app runs it on a background thread, never in render.

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::defs::{Def, Env, Health, Probe};
use super::proc::{TIMED_OUT, initialize, kill_tree, prepare, request};
use super::remote::{REMOTE_LIMIT, probe_remote};

/// How long one stdio server gets to start and answer before it counts as
/// failed.
pub const STDIO_LIMIT: Duration = Duration::from_secs(30);

/// Probes `def`: a stdio server is started and asked, a remote one gets one
/// HTTP `initialize`. Never panics and never outlives its time limit.
pub fn probe_one(def: &Def, env: &Env) -> Probe {
    if def.url.is_some() {
        probe_remote(def, env, REMOTE_LIMIT)
    } else {
        probe_stdio(def, env, STDIO_LIMIT)
    }
}

/// Probes every server of `defs` at once. `on_done` hears each result the
/// moment it is in (from the server's own thread); the whole run's
/// wall-clock milliseconds come back when the last one is.
pub fn probe_all(defs: &[Def], env: &Env, on_done: impl Fn(Probe) + Sync) -> u64 {
    let start = Instant::now();
    std::thread::scope(|scope| {
        for def in defs {
            let on_done = &on_done;
            scope.spawn(move || on_done(probe_one(def, env)));
        }
    });
    start.elapsed().as_millis() as u64
}

/// The JSON-RPC message with `id`, if `line` is one.
fn reply_to(line: &str, id: u64) -> Option<Value> {
    let v: Value = serde_json::from_str(line.trim()).ok()?;
    (v["id"].as_u64() == Some(id)).then_some(v)
}

fn probe_stdio(def: &Def, env: &Env, limit: Duration) -> Probe {
    let name = def.name.as_str();
    let Some(program) = def.command.as_deref() else {
        return Probe::failed(name, "falta el comando");
    };
    // npx, uvx and friends are `.cmd` shims on Windows: only a shell
    // resolves them.
    let mut cmd = if cfg!(windows) {
        let mut c = Command::new("cmd");
        c.arg("/C").arg(program).args(&def.args);
        c
    } else {
        let mut c = Command::new(program);
        c.args(&def.args);
        c
    };
    for (key, value) in &def.env {
        cmd.env(key, value);
    }
    if let Some(path) = &env.path {
        cmd.env("PATH", path);
    }
    if let Some(dir) = env.project.as_ref().filter(|d| d.is_dir()) {
        cmd.current_dir(dir);
    }
    prepare(&mut cmd);
    let start = Instant::now();
    let mut child = match cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => return Probe::failed(name, format!("no arrancó: {e}")),
    };
    let (Some(mut stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
        kill_tree(&mut child);
        return Probe::failed(name, "sin entrada/salida");
    };
    let (tx, rx) = mpsc::channel::<String>();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    let wait_for = |id: u64| -> Result<Value, String> {
        loop {
            let left = limit
                .checked_sub(start.elapsed())
                .ok_or_else(|| TIMED_OUT.to_string())?;
            match rx.recv_timeout(left) {
                Ok(line) => {
                    if let Some(v) = reply_to(&line, id) {
                        return Ok(v);
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => return Err(TIMED_OUT.into()),
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return Err("el servidor se cerró".into());
                }
            }
        }
    };

    let result = (|| -> Result<(u64, Option<u32>), String> {
        stdin
            .write_all(initialize().as_bytes())
            .map_err(|e| e.to_string())?;
        let reply = wait_for(1)?;
        if let Some(msg) = reply["error"]["message"].as_str() {
            return Err(msg.to_string());
        }
        let ms = start.elapsed().as_millis() as u64;
        let notify = format!(
            "{}\n",
            json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })
        );
        stdin
            .write_all(notify.as_bytes())
            .map_err(|e| e.to_string())?;
        stdin
            .write_all(request(2, "tools/list", json!({})).as_bytes())
            .map_err(|e| e.to_string())?;
        // A server without tools (or one that refuses the listing) is still
        // connected.
        let tools = wait_for(2)
            .ok()
            .and_then(|v| v["result"]["tools"].as_array().map(|t| t.len() as u32));
        Ok((ms, tools))
    })();
    drop(stdin);
    kill_tree(&mut child);
    match result {
        Ok((ms, tools)) => Probe {
            name: name.into(),
            health: Health::Ok,
            tools,
            ms: Some(ms),
            error: None,
            provider: None,
        },
        Err(e) => Probe::failed(name, e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stdio(name: &str, command: &str, args: &[&str]) -> Def {
        Def {
            name: name.into(),
            command: Some(command.into()),
            args: args.iter().map(|a| a.to_string()).collect(),
            env: Vec::new(),
            url: None,
            provider: None,
        }
    }

    fn has_node() -> bool {
        Command::new("node").arg("--version").output().is_ok()
    }

    #[test]
    fn only_the_reply_with_the_asked_id_counts() {
        assert!(reply_to(r#"{"jsonrpc":"2.0","method":"log"}"#, 1).is_none());
        assert!(reply_to("not json", 1).is_none());
        assert!(reply_to(r#"{"jsonrpc":"2.0","id":2,"result":{}}"#, 1).is_none());
        assert!(reply_to(r#"{"jsonrpc":"2.0","id":1,"result":{}}"#, 1).is_some());
    }

    #[test]
    fn a_server_without_command_or_url_fails_without_starting_anything() {
        let def = Def {
            command: None,
            ..stdio("x", "", &[])
        };
        let p = probe_one(&def, &Env::default());
        assert_eq!(
            (p.health, p.error.as_deref()),
            (Health::Failed, Some("falta el comando"))
        );
    }

    #[test]
    fn a_missing_program_is_reported_not_raised() {
        let def = stdio("x", "definitely-not-a-program-gt", &[]);
        let p = probe_stdio(&def, &Env::default(), Duration::from_secs(5));
        assert_eq!(p.health, Health::Failed);
        assert!(p.tools.is_none());
    }

    #[test]
    fn talks_to_a_stdio_server_and_counts_its_tools() {
        // A throwaway node server: skipped where node is not installed.
        if !has_node() {
            return;
        }
        let script = r#"require('readline').createInterface({input:process.stdin}).on('line',l=>{const m=JSON.parse(l);if(m.id===1)console.log(JSON.stringify({jsonrpc:'2.0',id:1,result:{}}));if(m.id===2)console.log(JSON.stringify({jsonrpc:'2.0',id:2,result:{tools:[{name:'a'},{name:'b'},{name:'c'}]}}))})"#;
        let dir = std::env::temp_dir().join(format!("gt-mcp-fake-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("fake.js");
        std::fs::write(&file, script).unwrap();
        let def = stdio("fake", "node", &[&file.to_string_lossy()]);
        let p = probe_stdio(&def, &Env::default(), Duration::from_secs(20));
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!((p.health, p.tools), (Health::Ok, Some(3)), "{p:?}");
        assert!(p.ms.is_some());
    }

    #[test]
    fn a_server_that_never_answers_is_killed_at_its_limit() {
        if !has_node() {
            return;
        }
        // Writes its pid, then sits there forever.
        let dir = std::env::temp_dir().join(format!("gt-mcp-hang-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let pidfile = dir.join("pid");
        let script = format!(
            "require('fs').writeFileSync({:?}, String(process.pid)); setInterval(()=>{{}},1000)",
            pidfile.to_string_lossy()
        );
        let file = dir.join("hang.js");
        std::fs::write(&file, script).unwrap();
        let def = stdio("hang", "node", &[&file.to_string_lossy()]);
        let started = Instant::now();
        let p = probe_stdio(&def, &Env::default(), Duration::from_millis(1500));
        let took = started.elapsed();
        assert_eq!(
            (p.health, p.error.as_deref()),
            (Health::Failed, Some("no respondió a tiempo")),
            "{p:?}"
        );
        assert!(took < Duration::from_secs(10), "took {took:?}");
        // The process is gone (give the OS a moment to reap it).
        let pid = std::fs::read_to_string(&pidfile).unwrap_or_default();
        std::fs::remove_dir_all(&dir).ok();
        if let Ok(pid) = pid.trim().parse::<u32>() {
            let mut alive = true;
            for _ in 0..30 {
                alive = process_alive(pid);
                if !alive {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            assert!(!alive, "the hung server (pid {pid}) is still running");
        }
    }

    fn process_alive(pid: u32) -> bool {
        #[cfg(windows)]
        {
            let mut tasks = Command::new("tasklist");
            tasks.args(["/FI", &format!("PID eq {pid}"), "/NH"]);
            prepare(&mut tasks);
            tasks
                .output()
                .map(|o| String::from_utf8_lossy(&o.stdout).contains(&pid.to_string()))
                .unwrap_or(false)
        }
        #[cfg(unix)]
        {
            Command::new("kill")
                .args(["-0", &pid.to_string()])
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        }
        #[cfg(not(any(windows, unix)))]
        {
            let _ = pid;
            false
        }
    }

    #[test]
    fn every_server_reports_and_the_run_is_timed() {
        let defs = vec![
            Def {
                command: None,
                ..stdio("one", "", &[])
            },
            Def {
                command: None,
                ..stdio("two", "", &[])
            },
        ];
        let seen = std::sync::Mutex::new(Vec::new());
        let total = probe_all(&defs, &Env::default(), |p| {
            seen.lock().unwrap().push(p.name);
        });
        let mut seen = seen.into_inner().unwrap();
        seen.sort();
        assert_eq!(seen, ["one", "two"]);
        assert!(total < 5_000);
    }
}
