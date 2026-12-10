//! What the MCP panel and the SESSION card's mcp row write about probe
//! results: millisecond and summary texts (Spanish), the head's dot and pips,
//! the "conectar al iniciar" decision and its tiny settings file. Pure: the
//! app only draws what these return. After Gentleman Terminal's
//! `mcpprobe.ts` and `mcpauto.ts`.

use std::collections::{HashMap, HashSet};

use serde_json::{Value, json};

use super::defs::{Health, Probe};

/// `412 ms` under a second, `3.4 s` above; `—` when there is no measure.
pub fn fmt_ms(ms: Option<u64>) -> String {
    match ms {
        None => "—".to_string(),
        Some(ms) if ms < 1000 => format!("{ms} ms"),
        Some(ms) => format!("{:.1} s", ms as f64 / 1000.0),
    }
}

/// One line for a probed server: tools and latency when it answered, the
/// reason when it did not.
pub fn probe_text(probe: &Probe) -> String {
    match probe.health {
        Health::Ok => {
            let tools = match probe.tools {
                Some(1) => "1 herramienta".to_string(),
                Some(n) => format!("{n} herramientas"),
                None => "? herramientas".to_string(),
            };
            format!("{tools} · {}", fmt_ms(probe.ms))
        }
        Health::Auth => "pide iniciar sesión".to_string(),
        Health::Failed => probe
            .error
            .clone()
            .unwrap_or_else(|| "no respondió".to_string()),
    }
}

/// `5/7 ok · 1 pide login · 1 falla` over the probed servers; empty when
/// nothing was probed.
pub fn probe_summary(probes: &[&Probe]) -> String {
    if probes.is_empty() {
        return String::new();
    }
    let count = |h: Health| probes.iter().filter(|p| p.health == h).count();
    let (ok, auth, failed) = (
        count(Health::Ok),
        count(Health::Auth),
        count(Health::Failed),
    );
    let mut parts = vec![format!("{ok}/{} ok", probes.len())];
    if auth > 0 {
        parts.push(format!("{auth} pide login"));
    }
    if failed > 0 {
        parts.push(format!(
            "{failed} {}",
            if failed == 1 { "falla" } else { "fallan" }
        ));
    }
    parts.join(" · ")
}

/// One pip of the row's head: the probed state, connecting while a probe
/// runs, or never probed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pip {
    Ok,
    Auth,
    Fail,
    Connecting,
    Unknown,
}

/// The color family of the head's dot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Dim,
    Green,
    Yellow,
    Red,
}

/// The SESSION card's mcp row: dot, `ok/total conectados`, a pip per
/// server and whether a probe is running (the lightning button rests then).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeadView {
    pub dot: Tone,
    pub text: String,
    /// One per configured server, in order; `None` until a probe ran or is
    /// running.
    pub pips: Option<Vec<Pip>>,
    pub busy: bool,
}

/// The head from real probe results only. Before any probe it just says how
/// many servers are configured.
pub fn head_view(
    names: &[String],
    results: &HashMap<String, Probe>,
    running: &HashSet<String>,
) -> HeadView {
    let probed = names.iter().any(|n| results.contains_key(n));
    let busy = names.iter().any(|n| running.contains(n));
    if !probed && !busy {
        return HeadView {
            dot: Tone::Dim,
            text: format!("{} servidores · configurados", names.len()),
            pips: None,
            busy: false,
        };
    }
    let pips: Vec<Pip> = names
        .iter()
        .map(|n| {
            if running.contains(n) {
                return Pip::Connecting;
            }
            match results.get(n).map(|p| p.health) {
                Some(Health::Ok) => Pip::Ok,
                Some(Health::Auth) => Pip::Auth,
                Some(Health::Failed) => Pip::Fail,
                None => Pip::Unknown,
            }
        })
        .collect();
    let ok = pips.iter().filter(|p| **p == Pip::Ok).count();
    let total = names.len();
    if busy {
        return HeadView {
            dot: Tone::Yellow,
            text: format!("{ok}/{total} conectando…"),
            pips: Some(pips),
            busy: true,
        };
    }
    let dot = if pips.contains(&Pip::Fail) {
        Tone::Red
    } else if pips.contains(&Pip::Auth) {
        Tone::Yellow
    } else if ok == total {
        Tone::Green
    } else {
        Tone::Dim
    };
    HeadView {
        dot,
        text: format!("{ok}/{total} conectados"),
        pips: Some(pips),
        busy: false,
    }
}

/// Identity of a folder's server list, so each distinct list is connected
/// once per run of the app.
pub fn list_key(names: &[String]) -> String {
    let mut sorted: Vec<&str> = names.iter().map(String::as_str).collect();
    sorted.sort_unstable();
    sorted.join("\u{0}")
}

/// The key to connect now, or `None` when nothing is due: the switch is off,
/// there are no servers, this list was already connected, or a probe of it
/// is still running.
pub fn auto_connect_due(
    on: bool,
    names: &[String],
    done: &HashSet<String>,
    running: &HashSet<String>,
) -> Option<String> {
    if !on || names.is_empty() {
        return None;
    }
    let key = list_key(names);
    if done.contains(&key) || names.iter().any(|n| running.contains(n)) {
        return None;
    }
    Some(key)
}

/// The saved "conectar al iniciar" switch; anything unreadable means off
/// (it starts one process per server).
pub fn parse_auto_connect(text: &str) -> bool {
    serde_json::from_str::<Value>(text)
        .ok()
        .and_then(|v| v["connectOnStart"].as_bool())
        .unwrap_or(false)
}

/// The settings file's text for the switch.
pub fn auto_connect_json(on: bool) -> String {
    format!("{}\n", json!({ "connectOnStart": on }))
}

/// What the panel tells the user right after "iniciar sesión" on `name`:
/// the command that was started when the server names a login provider, or
/// how to do it by hand in a Gentle Shell tab when it does not.
pub fn login_hint(name: &str, provider: Option<&str>) -> String {
    match provider {
        Some(provider) => format!(
            "El acceso de {name} venció. Se inició «gentle-shell auth login {provider}»: completalo en el navegador y este panel se actualiza solo."
        ),
        None => format!(
            "Abrí una pestaña de Gentle Shell y escribí /mcp: elegí {name}, iniciá sesión y después tocá ↻ acá."
        ),
    }
}

/// The hint once a watched login finished and the server answered.
pub fn login_done(name: &str) -> String {
    format!("{name}: sesión iniciada, conectado.")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn probe(name: &str, health: Health) -> Probe {
        Probe {
            name: name.into(),
            health,
            tools: None,
            ms: None,
            error: None,
            provider: None,
        }
    }

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn results(list: &[Probe]) -> HashMap<String, Probe> {
        list.iter().map(|p| (p.name.clone(), p.clone())).collect()
    }

    #[test]
    fn latency_reads_ms_then_seconds() {
        assert_eq!(fmt_ms(None), "—");
        assert_eq!(fmt_ms(Some(412)), "412 ms");
        assert_eq!(fmt_ms(Some(999)), "999 ms");
        assert_eq!(fmt_ms(Some(1000)), "1.0 s");
        assert_eq!(fmt_ms(Some(3449)), "3.4 s");
    }

    #[test]
    fn each_state_has_its_line() {
        let ok = Probe {
            tools: Some(12),
            ms: Some(412),
            ..probe("a", Health::Ok)
        };
        assert_eq!(probe_text(&ok), "12 herramientas · 412 ms");
        let one = Probe {
            tools: Some(1),
            ms: Some(2500),
            ..probe("a", Health::Ok)
        };
        assert_eq!(probe_text(&one), "1 herramienta · 2.5 s");
        assert_eq!(
            probe_text(&probe("a", Health::Ok)),
            "? herramientas · —",
            "a connected server that would not list its tools"
        );
        assert_eq!(probe_text(&probe("a", Health::Auth)), "pide iniciar sesión");
        let bad = Probe {
            error: Some("HTTP 500".into()),
            ..probe("a", Health::Failed)
        };
        assert_eq!(probe_text(&bad), "HTTP 500");
        assert_eq!(probe_text(&probe("a", Health::Failed)), "no respondió");
    }

    #[test]
    fn the_summary_counts_each_state() {
        assert_eq!(probe_summary(&[]), "");
        let (a, b, c, d) = (
            probe("a", Health::Ok),
            probe("b", Health::Ok),
            probe("c", Health::Auth),
            probe("d", Health::Failed),
        );
        assert_eq!(probe_summary(&[&a, &b]), "2/2 ok");
        assert_eq!(
            probe_summary(&[&a, &b, &c, &d]),
            "2/4 ok · 1 pide login · 1 falla"
        );
        let e = probe("e", Health::Failed);
        assert_eq!(probe_summary(&[&a, &d, &e]), "1/3 ok · 2 fallan");
    }

    #[test]
    fn before_any_probe_the_head_only_counts_servers() {
        let head = head_view(&names(&["a", "b"]), &HashMap::new(), &HashSet::new());
        assert_eq!(
            head,
            HeadView {
                dot: Tone::Dim,
                text: "2 servidores · configurados".into(),
                pips: None,
                busy: false
            }
        );
    }

    #[test]
    fn while_connecting_the_head_is_yellow_with_a_pulsing_pip() {
        let n = names(&["a", "b", "c"]);
        let r = results(&[probe("a", Health::Ok)]);
        let running: HashSet<String> = ["b".to_string(), "c".to_string()].into();
        let head = head_view(&n, &r, &running);
        assert_eq!(head.dot, Tone::Yellow);
        assert_eq!(head.text, "1/3 conectando…");
        assert!(head.busy);
        assert_eq!(
            head.pips,
            Some(vec![Pip::Ok, Pip::Connecting, Pip::Connecting])
        );
        // A first run has pips even though nothing answered yet.
        let first = head_view(&n, &HashMap::new(), &running);
        assert_eq!(first.text, "0/3 conectando…");
        assert_eq!(
            first.pips,
            Some(vec![Pip::Unknown, Pip::Connecting, Pip::Connecting])
        );
    }

    #[test]
    fn the_settled_head_takes_the_worst_color() {
        let n = names(&["a", "b", "c"]);
        let all_ok = results(&[
            probe("a", Health::Ok),
            probe("b", Health::Ok),
            probe("c", Health::Ok),
        ]);
        let head = head_view(&n, &all_ok, &HashSet::new());
        assert_eq!(
            (head.dot, head.text.as_str()),
            (Tone::Green, "3/3 conectados")
        );
        let auth = results(&[
            probe("a", Health::Ok),
            probe("b", Health::Auth),
            probe("c", Health::Ok),
        ]);
        assert_eq!(head_view(&n, &auth, &HashSet::new()).dot, Tone::Yellow);
        let failed = results(&[
            probe("a", Health::Failed),
            probe("b", Health::Auth),
            probe("c", Health::Ok),
        ]);
        let head = head_view(&n, &failed, &HashSet::new());
        assert_eq!(
            (head.dot, head.text.as_str()),
            (Tone::Red, "1/3 conectados")
        );
        assert_eq!(
            head.pips,
            Some(vec![Pip::Fail, Pip::Auth, Pip::Ok]),
            "pips keep the configured order"
        );
        // Only some probed: not all connected, nothing failed.
        let some = results(&[probe("a", Health::Ok)]);
        let head = head_view(&n, &some, &HashSet::new());
        assert_eq!(head.dot, Tone::Dim);
        assert_eq!(head.pips, Some(vec![Pip::Ok, Pip::Unknown, Pip::Unknown]));
    }

    #[test]
    fn a_list_is_connected_once_and_only_with_the_switch_on() {
        let n = names(&["b", "a"]);
        let mut done = HashSet::new();
        let running = HashSet::new();
        assert_eq!(auto_connect_due(false, &n, &done, &running), None);
        assert_eq!(auto_connect_due(true, &[], &done, &running), None);
        let key = auto_connect_due(true, &n, &done, &running).expect("due");
        assert_eq!(key, list_key(&names(&["a", "b"])), "order does not matter");
        done.insert(key);
        assert_eq!(auto_connect_due(true, &n, &done, &running), None);
        assert!(auto_connect_due(true, &names(&["a", "b", "c"]), &done, &running).is_some());
        let busy: HashSet<String> = ["a".to_string()].into();
        assert_eq!(
            auto_connect_due(true, &names(&["a", "x"]), &HashSet::new(), &busy),
            None
        );
    }

    #[test]
    fn the_switch_round_trips_and_defaults_to_off() {
        assert!(parse_auto_connect(&auto_connect_json(true)));
        assert!(!parse_auto_connect(&auto_connect_json(false)));
        assert_eq!(auto_connect_json(true), "{\"connectOnStart\":true}\n");
        assert!(!parse_auto_connect(""));
        assert!(!parse_auto_connect("{"));
        assert!(!parse_auto_connect("{\"connectOnStart\":\"true\"}"));
    }

    #[test]
    fn the_login_hint_names_the_command_or_the_manual_way() {
        assert_eq!(
            login_hint("radius", Some("radius")),
            "El acceso de radius venció. Se inició «gentle-shell auth login radius»: completalo en el navegador y este panel se actualiza solo."
        );
        assert_eq!(
            login_hint("notion", None),
            "Abrí una pestaña de Gentle Shell y escribí /mcp: elegí notion, iniciá sesión y después tocá ↻ acá."
        );
        assert_eq!(login_done("notion"), "notion: sesión iniciada, conectado.");
    }
}
