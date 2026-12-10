//! The MCP servers Gentle Shell is configured with, and what a probe of one
//! of them reports. Pure data: reading the two `mcp.json` files and merging
//! them; the probing itself lives in `probe` and `remote`.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Health {
    Ok,
    /// The server asks for a login.
    Auth,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Probe {
    pub name: String,
    pub health: Health,
    pub tools: Option<u32>,
    /// Milliseconds from launch to the answer of `initialize`.
    pub ms: Option<u64>,
    pub error: Option<String>,
    /// Login provider of a remote server that authenticates through one
    /// (`auth.provider`), e.g. `radius`. Only the name.
    pub provider: Option<String>,
}

impl Probe {
    pub(super) fn failed(name: &str, error: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            health: Health::Failed,
            tools: None,
            ms: None,
            error: Some(error.into()),
            provider: None,
        }
    }
}

/// One configured server as the probe needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Def {
    pub name: String,
    pub command: Option<String>,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub url: Option<String>,
    /// `auth.provider` when it is a plain name safe to hand to a command.
    pub provider: Option<String>,
}

/// A provider name safe to hand to `gentle-shell auth login`: no spaces, no
/// shell characters.
fn safe_provider(def: &Value) -> Option<String> {
    let p = def["auth"]["provider"].as_str()?;
    (!p.is_empty()
        && p.len() <= 40
        && p.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')))
    .then(|| p.to_string())
}

/// The servers of one `mcp.json` document, sorted by name; `[]` when the text
/// is not JSON or has no `mcpServers` object.
pub fn parse_defs(text: &str) -> Vec<Def> {
    let Ok(json) = serde_json::from_str::<Value>(text) else {
        return Vec::new();
    };
    let Some(map) = json["mcpServers"].as_object() else {
        return Vec::new();
    };
    let non_empty = |v: &Value| v.as_str().filter(|s| !s.is_empty()).map(str::to_string);
    let mut defs: Vec<Def> = map
        .iter()
        .map(|(name, def)| Def {
            name: name.clone(),
            command: non_empty(&def["command"]),
            args: def["args"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default(),
            env: def["env"]
                .as_object()
                .map(|e| {
                    e.iter()
                        .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
                        .collect()
                })
                .unwrap_or_default(),
            url: non_empty(&def["url"]),
            provider: safe_provider(def),
        })
        .collect();
    defs.sort_by(|a, b| a.name.cmp(&b.name));
    defs
}

/// Global servers first, then the project's; the first definition of a name
/// wins.
pub fn merge_defs(sources: impl IntoIterator<Item = Vec<Def>>) -> Vec<Def> {
    let mut out: Vec<Def> = Vec::new();
    for def in sources.into_iter().flatten() {
        if !out.iter().any(|d| d.name == def.name) {
            out.push(def);
        }
    }
    out
}

/// The servers of Gentle Shell's global `<agent>/mcp.json` and the project's
/// `<project>/.pi/mcp.json` (the files Gentle Shell reads; `.mcp.json` is
/// not one of them).
pub fn load_defs(project: &Path, agent: &Path) -> Vec<Def> {
    merge_defs(
        [agent.join("mcp.json"), project.join(".pi").join("mcp.json")]
            .iter()
            .map(|file| {
                std::fs::read_to_string(file)
                    .map(|t| parse_defs(&t))
                    .unwrap_or_default()
            }),
    )
}

/// Where and how the servers start.
#[derive(Debug, Clone, Default)]
pub struct Env {
    /// Gentle Shell's agent folder (where it keeps the saved sign-ins).
    pub agent: PathBuf,
    /// Working folder of the servers (the project).
    pub project: Option<PathBuf>,
    /// Search PATH for the servers (`npx`, `uvx`…); inherited when `None`.
    pub path: Option<OsString>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn definitions_are_read_sorted_with_what_the_probe_needs() {
        let text = r#"{"mcpServers":{
            "zeta":{"command":"npx","args":["-y","z"],"env":{"K":"v","N":1}},
            "alpha":{"url":"https://a.example/mcp","auth":{"provider":"radius"}},
            "evil":{"url":"https://e/mcp","auth":{"provider":"x&calc"}},
            "broken":{"args":[]}}}"#;
        let defs = parse_defs(text);
        let names: Vec<_> = defs.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["alpha", "broken", "evil", "zeta"]);
        assert_eq!(defs[0].provider.as_deref(), Some("radius"));
        assert_eq!(defs[0].url.as_deref(), Some("https://a.example/mcp"));
        assert_eq!(defs[1].command, None);
        assert_eq!(defs[2].provider, None, "only plain provider names are kept");
        assert_eq!(defs[3].args, ["-y", "z"]);
        assert_eq!(defs[3].env, [("K".to_string(), "v".to_string())]);
        assert!(parse_defs("{").is_empty());
        assert!(parse_defs(r#"{"mcpServers":[]}"#).is_empty());
    }

    #[test]
    fn definitions_merge_global_and_project_without_repeating_names() {
        let dir = std::env::temp_dir().join(format!("gt-mcp-defs-{}", std::process::id()));
        let (agent, project) = (dir.join("agent"), dir.join("proj"));
        std::fs::create_dir_all(project.join(".pi")).unwrap();
        std::fs::create_dir_all(&agent).unwrap();
        std::fs::write(
            agent.join("mcp.json"),
            r#"{"mcpServers":{"b":{"command":"x"},"a":{"url":"https://x"}}}"#,
        )
        .unwrap();
        std::fs::write(
            project.join(".pi").join("mcp.json"),
            r#"{"mcpServers":{"a":{"command":"dup"},"c":{"command":"y"}}}"#,
        )
        .unwrap();
        std::fs::write(
            project.join(".mcp.json"),
            r#"{"mcpServers":{"d":{"command":"not-gentle-shell"}}}"#,
        )
        .unwrap();
        let defs = load_defs(&project, &agent);
        let names: Vec<_> = defs.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["a", "b", "c"], "never <project>/.mcp.json");
        assert_eq!(defs[0].url.as_deref(), Some("https://x"), "global wins");
        std::fs::remove_dir_all(&dir).ok();
    }
}
