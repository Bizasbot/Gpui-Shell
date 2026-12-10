//! Probing a remote (HTTP) MCP server: one `initialize` POST through `curl`,
//! signed with the access token Gentle Shell saved for the server's login
//! provider when there is one. 401/403 means the server wants a login.

use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use serde_json::Value;

use super::defs::{Def, Env, Health, Probe};
use super::proc::{TIMED_OUT, initialize, kill_tree, prepare};

/// How long `curl` gets for a remote server (its own `-m` is 20 s).
pub const REMOTE_LIMIT: Duration = Duration::from_secs(25);

/// Reads `curl -w "%{http_code} %{time_total}"` output into a probe.
fn from_http(name: &str, out: &str) -> Probe {
    let mut it = out.split_whitespace();
    let code: u32 = it.next().and_then(|c| c.parse().ok()).unwrap_or(0);
    let secs: f64 = it.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
    let ms = Some((secs * 1000.0).round() as u64);
    let probe = |health, error: Option<String>| Probe {
        name: name.into(),
        health,
        tools: None,
        ms,
        error,
        provider: None,
    };
    match code {
        200..=299 => probe(Health::Ok, None),
        401 | 403 => probe(
            Health::Auth,
            Some("necesita iniciar sesión (/mcp en Gentle Shell)".into()),
        ),
        0 => Probe::failed(name, "no se pudo conectar"),
        n => probe(Health::Failed, Some(format!("HTTP {n}"))),
    }
}

/// The access token Gentle Shell saved for `provider`, if any (it only goes
/// to the server, never back to the caller).
fn provider_token(agent: &Path, provider: &str) -> Option<String> {
    let text = std::fs::read_to_string(agent.join("auth.json")).ok()?;
    let saved: Value = serde_json::from_str(&text).ok()?;
    saved[provider]["access"]
        .as_str()
        .filter(|t| !t.is_empty())
        .map(str::to_string)
}

/// A `curl -K -` line that sends the bearer token, so it never shows in the
/// process list; `None` for a token that cannot be quoted safely.
fn bearer_config(token: &str) -> Option<String> {
    if token.chars().any(|c| c.is_control()) {
        return None;
    }
    let escaped = token.replace('\\', "\\\\").replace('"', "\\\"");
    Some(format!("header = \"authorization: Bearer {escaped}\"\n"))
}

pub(super) fn probe_remote(def: &Def, env: &Env, limit: Duration) -> Probe {
    let name = def.name.as_str();
    let Some(url) = def.url.as_deref() else {
        return Probe::failed(name, "falta la url");
    };
    let config = def
        .provider
        .as_deref()
        .and_then(|p| provider_token(&env.agent, p))
        .and_then(|t| bearer_config(&t));
    let mut cmd = Command::new("curl");
    cmd.args([
        "-s",
        "-m",
        "20",
        "-o",
        if cfg!(windows) { "NUL" } else { "/dev/null" },
        "-w",
        "%{http_code} %{time_total}",
        "-X",
        "POST",
        "-H",
        "content-type: application/json",
        "-H",
        "accept: application/json, text/event-stream",
        "-d",
        &initialize(),
    ]);
    if config.is_some() {
        cmd.args(["-K", "-"]);
    }
    cmd.arg(url);
    if let Some(path) = &env.path {
        cmd.env("PATH", path);
    }
    let mut probe = match capture(cmd, config.as_deref(), limit) {
        Ok(out) => from_http(name, &out),
        Err(e) => Probe::failed(name, e),
    };
    probe.provider = def.provider.clone();
    probe
}

/// Runs `cmd` (feeding it `input`) and returns what it printed, killing it
/// when it outlives `limit`.
fn capture(mut cmd: Command, input: Option<&str>, limit: Duration) -> Result<String, String> {
    prepare(&mut cmd);
    let mut child = cmd
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("no arrancó: {e}"))?;
    if let (Some(text), Some(mut stdin)) = (input, child.stdin.take()) {
        // Dropped right after: the program sees the end of its input.
        let _ = stdin.write_all(text.as_bytes());
    }
    let Some(mut stdout) = child.stdout.take() else {
        kill_tree(&mut child);
        return Err("sin salida".into());
    };
    let (tx, rx) = mpsc::channel::<Vec<u8>>();
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stdout.read_to_end(&mut buf);
        let _ = tx.send(buf);
    });
    let got = rx.recv_timeout(limit);
    kill_tree(&mut child);
    match got {
        Ok(buf) => Ok(String::from_utf8_lossy(&buf).into_owned()),
        Err(_) => Err(TIMED_OUT.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn http_codes_map_to_states() {
        let ok = from_http("r", "200 0.412");
        assert_eq!((ok.health, ok.ms), (Health::Ok, Some(412)));
        let auth = from_http("r", "401 0.1");
        assert_eq!((auth.health, auth.error.is_some()), (Health::Auth, true));
        assert_eq!(from_http("r", "403 0.1").health, Health::Auth);
        assert_eq!(from_http("r", "000 0.0").health, Health::Failed);
        assert_eq!(from_http("r", "").health, Health::Failed);
        assert_eq!(from_http("r", "500 0.2").error.as_deref(), Some("HTTP 500"));
    }

    #[test]
    fn the_saved_login_is_found_by_provider_and_never_for_others() {
        let dir = std::env::temp_dir().join(format!("gt-mcp-login-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("auth.json"),
            r#"{"radius":{"type":"oauth","access":"tok"},"empty":{"access":""}}"#,
        )
        .unwrap();
        assert_eq!(provider_token(&dir, "radius").as_deref(), Some("tok"));
        assert_eq!(provider_token(&dir, "other"), None);
        assert_eq!(provider_token(&dir, "empty"), None);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn the_bearer_line_is_quoted_and_refuses_control_characters() {
        assert_eq!(
            bearer_config("ab.cd").as_deref(),
            Some("header = \"authorization: Bearer ab.cd\"\n")
        );
        assert_eq!(
            bearer_config("a\"b\\c").as_deref(),
            Some("header = \"authorization: Bearer a\\\"b\\\\c\"\n")
        );
        assert_eq!(bearer_config("a\nheader = \"x"), None);
    }
}
