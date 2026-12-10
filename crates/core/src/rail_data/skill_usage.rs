//! Use of skills, mined from Gentle Shell's session logs.
//!
//! A skill is "used" when a session read its `SKILL.md` through a real tool
//! call: `read`, or a `codemode` script / `bash` command that names the
//! file's full path (every session's system prompt mentions every skill, so
//! plain text matches would be wrong). It counts as used for seven days. A
//! skill is "active" unless the user switched it off.

use std::collections::{HashMap, HashSet};

use serde_json::Value;

use super::skills::{Skill, normalize_key, skill_dir};
use crate::usage::time::parse_iso_ms;

/// A skill counts as used for this long after its last read.
pub const USED_WINDOW_SECS: u64 = 7 * 24 * 3600;

/// One read of a `SKILL.md` found in a log line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    /// [`normalize_key`] of the file's path.
    pub file: String,
    /// Epoch seconds, 0 when the line had no timestamp.
    pub ts: u64,
}

/// The three numbers of the rail's skills row.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    pub installed: usize,
    /// Installed and not switched off.
    pub active: usize,
    /// Read by a session within [`USED_WINDOW_SECS`].
    pub used: usize,
}

fn is_drive(b: &[u8], i: usize) -> bool {
    i + 2 < b.len()
        && b[i].is_ascii_alphabetic()
        && b[i + 1] == b':'
        && b[i + 2] == b'/'
        && (i == 0 || !b[i - 1].is_ascii_alphanumeric())
}

/// Full paths ending in `SKILL.md` named inside free text (a script or a
/// shell command), normalised. Quotes, backticks, `<>|;&(),=` and line
/// breaks end a path; spaces do not (folders such as `My Skills` exist), so
/// the path starts at the last drive letter / root-slash token before the
/// file name. Relative paths and globs name no skill and are ignored.
fn skill_paths_in(text: &str) -> Vec<String> {
    let t = text.replace('\\', "/");
    let mut t2 = String::with_capacity(t.len());
    for c in t.chars() {
        if !(c == '/' && t2.ends_with('/')) {
            t2.push(c);
        }
    }
    let lower = t2.to_lowercase();
    let b = t2.as_bytes();
    let stop = |c: u8| {
        matches!(
            c,
            b'"' | b'\''
                | b'`'
                | b'<'
                | b'>'
                | b'|'
                | b';'
                | b'&'
                | b'('
                | b')'
                | b','
                | b'='
                | b'\n'
                | b'\r'
                | b'\t'
        )
    };
    let mut out: Vec<String> = Vec::new();
    for (end, _) in lower.match_indices("/skill.md") {
        let file_end = end + "/skill.md".len();
        if b.get(file_end)
            .is_some_and(|c| c.is_ascii_alphanumeric() || matches!(*c, b'_' | b'-' | b'.'))
        {
            continue;
        }
        let mut start = end;
        while start > 0 && !stop(b[start - 1]) {
            start -= 1;
        }
        let Some(stretch) = t2.get(start..end) else {
            continue;
        };
        let sb = stretch.as_bytes();
        let from = (0..sb.len()).rev().find(|&i| is_drive(sb, i)).or_else(|| {
            (0..sb.len())
                .rev()
                .find(|&i| sb[i] == b'/' && (i == 0 || sb[i - 1] == b' '))
        });
        let Some(path) = from.and_then(|i| stretch.get(i..)) else {
            continue;
        };
        let found = format!("{}/skill.md", normalize_key(path.trim()));
        if found.len() > "/skill.md".len() && !out.contains(&found) {
            out.push(found);
        }
    }
    out
}

/// Skill-file reads of one session-log line: `read` with a path, plus
/// `codemode` scripts and `bash` commands that name a `SKILL.md` by its full
/// path (one hit per skill per call).
pub fn scan_line(line: &str) -> Vec<Hit> {
    if !line.contains("SKILL.md") || !line.contains("toolCall") {
        return Vec::new();
    }
    let Ok(o) = serde_json::from_str::<Value>(line) else {
        return Vec::new();
    };
    let ts = o["timestamp"]
        .as_str()
        .and_then(parse_iso_ms)
        .map_or(0, |ms| (ms / 1000).max(0) as u64);
    let mut hits = Vec::new();
    for c in o["message"]["content"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| c["type"] == "toolCall")
    {
        let name = c["name"].as_str().unwrap_or("").to_ascii_lowercase();
        match name.as_str() {
            "read" => {
                if let Some(p) = c["arguments"]["path"]
                    .as_str()
                    .filter(|p| p.to_lowercase().ends_with("skill.md"))
                {
                    hits.push(Hit {
                        file: normalize_key(p),
                        ts,
                    });
                }
            }
            "codemode" | "bash" => {
                let args = c["arguments"]
                    .as_object()
                    .into_iter()
                    .flat_map(|a| a.values())
                    .filter_map(Value::as_str);
                let mut files: Vec<String> = Vec::new();
                for f in args.flat_map(skill_paths_in) {
                    if !files.contains(&f) {
                        files.push(f);
                    }
                }
                hits.extend(files.into_iter().map(|file| Hit { file, ts }));
            }
            _ => {}
        }
    }
    hits
}

/// Reads and last read time (epoch seconds) per `SKILL.md`, keyed by
/// [`normalize_key`]; every hit is one read.
pub fn totals<'a>(hits: impl Iterator<Item = &'a Hit>) -> HashMap<String, (u64, u64)> {
    let mut out: HashMap<String, (u64, u64)> = HashMap::new();
    for h in hits {
        let t = out.entry(h.file.clone()).or_insert((0, 0));
        t.0 += 1;
        t.1 = t.1.max(h.ts);
    }
    out
}

/// The rail's three numbers. `skills` are the installed ones, `hits` every
/// read found in the logs, `disabled` the switched-off folders and `now` the
/// clock in epoch seconds.
pub fn counts<'a>(
    skills: &[Skill],
    hits: impl Iterator<Item = &'a Hit>,
    disabled: &HashSet<String>,
    now: u64,
) -> Counts {
    let mut last: HashMap<&str, u64> = HashMap::new();
    for h in hits {
        let t = last.entry(h.file.as_str()).or_insert(0);
        *t = (*t).max(h.ts);
    }
    let mut c = Counts {
        installed: skills.len(),
        ..Counts::default()
    };
    for s in skills {
        if !disabled.contains(&normalize_key(&skill_dir(&s.path))) {
            c.active += 1;
        }
        let used = last
            .get(normalize_key(&s.path).as_str())
            .is_some_and(|t| *t > 0 && now.saturating_sub(*t) < USED_WINDOW_SECS);
        if used {
            c.used += 1;
        }
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_real_reads_of_a_skill_file_count_as_use() {
        let read = r#"{"type":"message","timestamp":"2026-11-08T20:02:35.104Z","message":{"role":"assistant","content":[{"type":"text","text":"x"},{"type":"toolCall","name":"read","arguments":{"path":"C:\\Users\\ROG\\.agents\\skills\\Branch-PR\\SKILL.md"}},{"type":"toolCall","name":"read","arguments":{"path":"/tmp/other.txt"}}]}}"#;
        assert_eq!(
            scan_line(read),
            vec![Hit {
                file: "c:/users/rog/.agents/skills/branch-pr/skill.md".into(),
                ts: 1_794_168_155
            }]
        );
        let prompt = r#"{"type":"message","message":{"role":"system","content":"<location>C:\\a\\SKILL.md</location>"}}"#;
        assert!(scan_line(prompt).is_empty());
        let bash = r#"{"message":{"content":[{"type":"toolCall","name":"bash","arguments":{"command":"cat a/SKILL.md"}}]}}"#;
        assert!(scan_line(bash).is_empty(), "relative paths name no skill");
        assert!(scan_line("{ broken SKILL.md toolCall").is_empty());
    }

    fn call(name: &str, args: Value) -> String {
        json!({"type":"message","timestamp":"2026-11-08T20:02:35.104Z","message":{"role":"assistant","content":[{"type":"toolCall","name":name,"arguments":args}]}}).to_string()
    }

    fn seen(line: &str) -> Vec<String> {
        scan_line(line).into_iter().map(|h| h.file).collect()
    }

    #[test]
    fn codemode_and_bash_reads_of_a_full_skill_path_count() {
        let esc = call(
            "codemode",
            json!({"code": r#"await tools.read({ path: "C:\\Users\\ROG\\.agents\\skills\\Branch-PR\\SKILL.md" })"#}),
        );
        assert_eq!(
            seen(&esc),
            ["c:/users/rog/.agents/skills/branch-pr/skill.md"]
        );
        let fwd = call(
            "codemode",
            json!({"code": "tools.read({path: `C:/s/one/SKILL.md`}); tools.read({path: \"C:/s/two/SKILL.md\"}); tools.read({path: \"C:/s/one/SKILL.md\"})"}),
        );
        assert_eq!(seen(&fwd), ["c:/s/one/skill.md", "c:/s/two/skill.md"]);
        let bash = call(
            "bash",
            json!({"command": "cat \"C:/My Skills/x/SKILL.md\" | head"}),
        );
        assert_eq!(seen(&bash), ["c:/my skills/x/skill.md"]);
        let glob = call("bash", json!({"command": "ls C:/s/*/SKILL.md.bak"}));
        assert!(seen(&glob).is_empty());
    }

    #[test]
    fn counts_installed_active_and_used_within_seven_days() {
        let skills: Vec<Skill> = ["a", "b", "c"]
            .iter()
            .map(|n| Skill {
                name: n.to_string(),
                path: format!("C:/s/{n}/SKILL.md"),
            })
            .collect();
        let disabled: HashSet<String> = ["c:/s/b".to_string()].into();
        let now = 1_000_000_000;
        let hits = [
            Hit {
                file: "c:/s/a/skill.md".into(),
                ts: now - 100,
            },
            Hit {
                file: "c:/s/a/skill.md".into(),
                ts: now - 99_999_999,
            },
            // Read exactly a window ago, and a read of a skill not installed.
            Hit {
                file: "c:/s/b/skill.md".into(),
                ts: now - USED_WINDOW_SECS,
            },
            Hit {
                file: "c:/s/zzz/skill.md".into(),
                ts: now,
            },
        ];
        let c = counts(&skills, hits.iter(), &disabled, now);
        assert_eq!(
            c,
            Counts {
                installed: 3,
                active: 2,
                used: 1
            }
        );
        assert_eq!(counts(&[], hits.iter(), &disabled, now), Counts::default());
    }

    #[test]
    fn totals_count_every_read_and_keep_the_latest_time() {
        let hit = |f: &str, ts| Hit { file: f.into(), ts };
        let hits = [
            hit("a", 10),
            hit("b", 5),
            hit("a", 30),
            hit("a", 20),
            hit("b", 0),
        ];
        let t = totals(hits.iter());
        assert_eq!(t.len(), 2);
        assert_eq!(t["a"], (3, 30));
        assert_eq!(t["b"], (2, 5));
        assert!(totals([].iter()).is_empty());
    }
}
