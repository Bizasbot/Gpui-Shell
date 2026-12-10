//! MCP servers Gentle Shell is configured with: `<agent>/mcp.json` and the
//! project's `<project>/.pi/mcp.json` (the files Gentle Shell reads), key
//! `mcpServers`. Reading the configuration is cheap; opening the servers
//! (Gentleman Terminal's "Conectar todos") is a later, live probe.

use serde_json::Value;

pub mod defs;
pub mod login;
pub mod probe;
pub mod proc;
pub mod remote;
pub mod view;

/// How a server is reached.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Launch {
    /// A local process: its `command`.
    Stdio(String),
    /// A remote server: its `url`.
    Remote(String),
    /// Neither `command` nor `url`: it cannot be started.
    Incomplete,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Server {
    pub name: String,
    pub launch: Launch,
}

/// The servers of one `mcp.json` document, sorted by name; `[]` when the
/// text is not JSON or has no `mcpServers` object.
pub fn parse_servers(text: &str) -> Vec<Server> {
    let Ok(json) = serde_json::from_str::<Value>(text) else {
        return Vec::new();
    };
    let Some(map) = json["mcpServers"].as_object() else {
        return Vec::new();
    };
    let mut servers: Vec<Server> = map
        .iter()
        .map(|(name, def)| Server {
            name: name.clone(),
            launch: match (def["url"].as_str(), def["command"].as_str()) {
                (Some(url), _) if !url.is_empty() => Launch::Remote(url.to_string()),
                (_, Some(command)) if !command.is_empty() => Launch::Stdio(command.to_string()),
                _ => Launch::Incomplete,
            },
        })
        .collect();
    servers.sort_by(|a, b| a.name.cmp(&b.name));
    servers
}

/// Global servers first, then the project's; the first definition of a
/// name wins, as in Gentleman Terminal.
pub fn merge(sources: impl IntoIterator<Item = Vec<Server>>) -> Vec<Server> {
    let mut out: Vec<Server> = Vec::new();
    for server in sources.into_iter().flatten() {
        if !out.iter().any(|s| s.name == server.name) {
            out.push(server);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const GLOBAL: &str = r#"{"mcpServers":{
        "zeta":{"command":"npx","args":["-y","z"]},
        "alpha":{"url":"https://a.example/mcp"},
        "broken":{"args":[]}}}"#;

    #[test]
    fn servers_are_sorted_and_classified() {
        let s = parse_servers(GLOBAL);
        let got: Vec<(&str, &Launch)> = s.iter().map(|x| (x.name.as_str(), &x.launch)).collect();
        assert_eq!(
            got,
            [
                ("alpha", &Launch::Remote("https://a.example/mcp".into())),
                ("broken", &Launch::Incomplete),
                ("zeta", &Launch::Stdio("npx".into())),
            ]
        );
    }

    #[test]
    fn missing_or_invalid_config_has_no_servers() {
        assert!(parse_servers("").is_empty());
        assert!(parse_servers("{").is_empty());
        assert!(parse_servers(r#"{"servers":{}}"#).is_empty());
        assert!(parse_servers(r#"{"mcpServers":[]}"#).is_empty());
    }

    #[test]
    fn the_first_definition_of_a_name_wins() {
        let project = r#"{"mcpServers":{"zeta":{"url":"https://p/mcp"},"extra":{"command":"x"}}}"#;
        let merged = merge([parse_servers(GLOBAL), parse_servers(project)]);
        let names: Vec<_> = merged.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["alpha", "broken", "zeta", "extra"]);
        assert_eq!(merged[2].launch, Launch::Stdio("npx".into()));
    }
}
