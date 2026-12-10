//! Engram's side of the rail: the saved-observations count read from
//! `engram stats`, the projects and recent observations of the MEMORIA
//! panel, and where the companion CLI lives (`railsrc.rs`).

use std::path::{Path, PathBuf};

/// What `engram stats` reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Memory {
    pub sessions: u64,
    pub observations: u64,
}

fn number_after(text: &str, label: &str) -> Option<u64> {
    let line = text.lines().find(|l| l.trim_start().starts_with(label))?;
    line.split(':')
        .nth(1)?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

/// The `Sessions:` and `Observations:` lines of `engram stats`; `None` when
/// either is missing (the output is not engram's stats).
pub fn parse_memory(stats: &str) -> Option<Memory> {
    Some(Memory {
        sessions: number_after(stats, "Sessions")?,
        observations: number_after(stats, "Observations")?,
    })
}

/// One line of `engram projects list`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemProject {
    pub name: String,
    pub observations: u64,
    pub sessions: u64,
    pub prompts: u64,
}

/// One observation of `engram context`'s "Recent Observations".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemRecent {
    pub kind: String,
    pub title: String,
}

/// What the MEMORIA panel reads beyond `engram stats`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MemOverview {
    pub projects: Vec<MemProject>,
    pub recent: Vec<MemRecent>,
}

/// Lines like `  leadix   391 obs   186 sessions   253 prompts` of
/// `engram projects list`. Read from the right so a name with spaces keeps
/// them; anything that is not that shape (the `Projects (n):` header) is
/// skipped.
pub fn parse_projects(text: &str) -> Vec<MemProject> {
    text.lines()
        .filter_map(|line| {
            let w: Vec<&str> = line.split_whitespace().collect();
            let n = w.len();
            if n < 7 || w[n - 5] != "obs" || w[n - 3] != "sessions" || w[n - 1] != "prompts" {
                return None;
            }
            Some(MemProject {
                name: w[..n - 6].join(" "),
                observations: w[n - 6].parse().ok()?,
                sessions: w[n - 4].parse().ok()?,
                prompts: w[n - 2].parse().ok()?,
            })
        })
        .collect()
}

/// `- [type] **title**: preview` lines under `### Recent Observations` of
/// `engram context`; continuation lines of a preview are ignored.
pub fn parse_recent(text: &str) -> Vec<MemRecent> {
    let Some((_, tail)) = text.split_once("### Recent Observations") else {
        return Vec::new();
    };
    tail.lines()
        .filter_map(|line| {
            let rest = line.strip_prefix("- [")?;
            let (kind, rest) = rest.split_once("] **")?;
            let (title, _) = rest.split_once("**")?;
            Some(MemRecent {
                kind: kind.to_string(),
                title: title.to_string(),
            })
        })
        .collect()
}

/// The `n` projects with most observations, ties in their original order.
pub fn top_projects(projects: &[MemProject], n: usize) -> Vec<&MemProject> {
    let mut sorted: Vec<&MemProject> = projects.iter().collect();
    sorted.sort_by_key(|p| std::cmp::Reverse(p.observations));
    sorted.truncate(n);
    sorted
}

/// Sessions of every project together.
pub fn total_sessions(projects: &[MemProject]) -> u64 {
    projects.iter().map(|p| p.sessions).sum()
}

/// Folders where `engram` is installed, for when the PATH the app inherited
/// does not list them (a GUI app keeps the PATH of the login session).
pub fn known_tool_dirs(home: Option<&Path>, local_app_data: Option<&Path>) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(h) = home {
        dirs.push(h.join("go").join("bin"));
        dirs.push(h.join(".gentle-ai").join("bin"));
    }
    if let Some(l) = local_app_data {
        dirs.push(l.join("gentle-ai").join("bin"));
        dirs.push(l.join("engram").join("bin"));
    }
    dirs
}

/// How to launch `name`: the bare name when a PATH folder has it, else the
/// full path in the first known folder that has it, else the bare name so a
/// failure still names the program.
pub fn find_tool(
    name: &str,
    path_dirs: &[PathBuf],
    known: &[PathBuf],
    exists: impl Fn(&Path) -> bool,
    windows: bool,
) -> PathBuf {
    let file = if windows {
        format!("{name}.exe")
    } else {
        name.to_string()
    };
    if path_dirs.iter().any(|d| exists(&d.join(&file))) {
        return PathBuf::from(name);
    }
    known
        .iter()
        .map(|d| d.join(&file))
        .find(|p| exists(p))
        .unwrap_or_else(|| PathBuf::from(name))
}

/// When (Unix seconds, 0 when unknown) a session log line saved to memory:
/// one entry per `mem_save` tool call it holds.
pub fn saves_in(line: &str) -> Vec<u64> {
    if !line.contains("mem_save") || !line.contains("toolCall") {
        return Vec::new();
    }
    let Ok(o) = serde_json::from_str::<serde_json::Value>(line) else {
        return Vec::new();
    };
    let ts = o["timestamp"]
        .as_str()
        .and_then(crate::usage::time::parse_iso_ms)
        .map_or(0, |ms| (ms / 1000).max(0) as u64);
    o["message"]["content"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| c["type"] == "toolCall")
        .filter(|c| c["name"].as_str().is_some_and(|n| n.ends_with("mem_save")))
        .map(|_| ts)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_sessions_and_observations() {
        let text = "Engram Memory Stats\n\n  Sessions:     186\n  Observations: 391\n  Prompts:      253\n  Projects:     12\n";
        assert_eq!(
            parse_memory(text),
            Some(Memory {
                sessions: 186,
                observations: 391
            })
        );
    }

    #[test]
    fn output_that_is_not_stats_is_unknown() {
        assert_eq!(parse_memory("command not found"), None);
        assert_eq!(parse_memory("Sessions: 3\n"), None);
        assert_eq!(parse_memory("Sessions: x\nObservations: 2\n"), None);
        // A value with a trailing unit still reads.
        assert_eq!(
            parse_memory("Sessions: 3 total\nObservations: 7 saved\n"),
            Some(Memory {
                sessions: 3,
                observations: 7
            })
        );
    }

    #[test]
    fn tool_lookup_prefers_path_then_known_install_dirs() {
        let on_path = vec![PathBuf::from("C:/bin")];
        let known = vec![PathBuf::from("C:/home/go/bin")];
        let has = |want: &'static str| move |p: &Path| p == Path::new(want);
        assert_eq!(
            find_tool("engram", &on_path, &known, has("C:/bin/engram.exe"), true),
            PathBuf::from("engram")
        );
        assert_eq!(
            find_tool(
                "engram",
                &on_path,
                &known,
                has("C:/home/go/bin/engram.exe"),
                true
            ),
            PathBuf::from("C:/home/go/bin/engram.exe")
        );
        assert_eq!(
            find_tool("engram", &[], &known, has("C:/home/go/bin/engram"), false),
            PathBuf::from("C:/home/go/bin/engram")
        );
        assert_eq!(
            find_tool("engram", &on_path, &known, |_: &Path| false, true),
            PathBuf::from("engram")
        );
    }

    #[test]
    fn known_dirs_cover_go_and_gentle_installs() {
        let dirs = known_tool_dirs(
            Some(Path::new("C:/Users/a")),
            Some(Path::new("C:/Users/a/AppData/Local")),
        );
        for want in [
            "C:/Users/a/go/bin",
            "C:/Users/a/.gentle-ai/bin",
            "C:/Users/a/AppData/Local/gentle-ai/bin",
            "C:/Users/a/AppData/Local/engram/bin",
        ] {
            assert!(dirs.contains(&PathBuf::from(want)), "missing {want}");
        }
        assert!(known_tool_dirs(None, None).is_empty());
    }

    #[test]
    fn projects_read_from_the_right_so_names_may_have_spaces() {
        let text = "Projects (3):\n  leadix       391 obs   186 sessions   253 prompts\n  gentle shell     16 obs   2 sessions   9 prompts\n  broken line obs\n  x 1 obs two sessions 3 prompts\n";
        assert_eq!(
            parse_projects(text),
            vec![
                MemProject {
                    name: "leadix".into(),
                    observations: 391,
                    sessions: 186,
                    prompts: 253
                },
                MemProject {
                    name: "gentle shell".into(),
                    observations: 16,
                    sessions: 2,
                    prompts: 9
                },
            ]
        );
        assert!(parse_projects("").is_empty());
    }

    #[test]
    fn recent_observations_come_from_their_section_only() {
        let text = "### Recent Sessions\n- [x] **no**: nope\n\n### Recent Observations\n- [decision] **Feature doc**: the body\n**Why**: stray\n- [bugfix] **Fix**: ok\n- [config] **Bare**\n";
        assert_eq!(
            parse_recent(text),
            vec![
                MemRecent {
                    kind: "decision".into(),
                    title: "Feature doc".into()
                },
                MemRecent {
                    kind: "bugfix".into(),
                    title: "Fix".into()
                },
                MemRecent {
                    kind: "config".into(),
                    title: "Bare".into()
                },
            ]
        );
        assert!(parse_recent("no section").is_empty());
    }

    fn project(name: &str, observations: u64, sessions: u64) -> MemProject {
        MemProject {
            name: name.into(),
            observations,
            sessions,
            prompts: 0,
        }
    }

    #[test]
    fn top_projects_rank_by_observations_keep_ties_in_order_and_cut_at_n() {
        let all = vec![
            project("a", 5, 1),
            project("b", 50, 2),
            project("c", 5, 3),
            project("d", 9, 4),
        ];
        let top: Vec<&str> = top_projects(&all, 3)
            .iter()
            .map(|p| p.name.as_str())
            .collect();
        assert_eq!(top, ["b", "d", "a"]);
        assert_eq!(total_sessions(&all), 10);
        assert!(top_projects(&[], 5).is_empty());
    }

    #[test]
    fn saves_count_only_real_mem_save_calls() {
        let call = r#"{"type":"message","timestamp":"2026-11-10T10:00:00.000Z","message":{"role":"assistant","content":[{"type":"toolCall","name":"mem_save"},{"type":"toolCall","name":"mcp__engram__mem_save"},{"type":"toolCall","name":"mem_search"}]}}"#;
        let text = r#"{"type":"message","message":{"role":"user","content":"use mem_save toolCall"}}"#;
        assert_eq!(saves_in(call).len(), 2);
        assert!(saves_in(call).iter().all(|t| *t > 0));
        assert!(saves_in(text).is_empty());
    }
}
