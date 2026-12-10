//! Engram's side of the rail: the saved-observations count read from
//! `engram stats`, and where the companion CLI lives (`railsrc.rs`).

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
}
