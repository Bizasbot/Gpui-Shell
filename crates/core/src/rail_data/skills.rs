//! Installed skills, as Gentleman Terminal's `skills.rs` and `skillscope.rs`
//! find them: where Gentle Shell loads them from, what their `SKILL.md`
//! says and which ones the user switched off (a `-<skill dir>` entry of the
//! `skills` setting). Their use is counted in [`super::skill_usage`].

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde_json::Value;

pub mod discover;
pub mod scope;
pub mod view;

/// A skill found on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skill {
    pub name: String,
    /// Slash-separated path of its `SKILL.md`.
    pub path: String,
}

fn unquote(v: &str) -> String {
    let v = v.trim();
    for q in ['"', '\''] {
        if v.len() >= 2 && v.starts_with(q) && v.ends_with(q) {
            return v[1..v.len() - 1].to_string();
        }
    }
    v.to_string()
}

/// `(name, description)` of a `SKILL.md`'s frontmatter; the name may be
/// empty (the folder name stands in for it).
pub fn parse_frontmatter(text: &str) -> Option<(String, String)> {
    let mut lines = text.lines();
    if lines.next()?.trim() != "---" {
        return None;
    }
    let (mut name, mut description) = (String::new(), String::new());
    let mut folded: Option<Vec<String>> = None;
    for line in lines {
        if line.trim() == "---" {
            break;
        }
        if let Some(parts) = folded.as_mut() {
            if line.starts_with(' ') || line.starts_with('\t') {
                parts.push(line.trim().to_string());
                continue;
            }
            description = folded.take().unwrap_or_default().join(" ");
        }
        if let Some(v) = line.strip_prefix("name:") {
            name = unquote(v);
        } else if let Some(v) = line.strip_prefix("description:") {
            let v = v.trim();
            if matches!(v, ">" | "|" | ">-" | "|-") {
                folded = Some(Vec::new());
            } else {
                description = unquote(v);
            }
        }
    }
    if let Some(parts) = folded {
        description = parts.join(" ");
    }
    Some((name, description))
}

/// Paths compare slash-normalised and lowercase (Windows paths).
pub fn normalize_key(p: &str) -> String {
    p.replace('\\', "/").to_lowercase()
}

fn resolve(entry: &str, base: &Path) -> PathBuf {
    let p = PathBuf::from(entry);
    if p.is_absolute() || entry.starts_with('/') || entry.chars().nth(1) == Some(':') {
        p
    } else {
        base.join(p)
    }
}

/// Folders Gentle Shell loads skills from: the `skills` setting plus
/// `<package>/skills` of every package, each with its source label.
pub fn skill_roots(settings: &Value, agent_dir: &Path) -> Vec<(PathBuf, String)> {
    let mut roots: Vec<(PathBuf, String)> = Vec::new();
    let add = |roots: &mut Vec<(PathBuf, String)>, p: PathBuf, s: String| {
        if !roots.iter().any(|(q, _)| *q == p) {
            roots.push((p, s));
        }
    };
    for e in settings["skills"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|e| !e.starts_with(['-', '!', '+']))
    {
        add(&mut roots, resolve(e, agent_dir), "user".to_string());
    }
    for pkg in settings["packages"].as_array().into_iter().flatten() {
        let Some(spec) = pkg.as_str().or_else(|| pkg["source"].as_str()) else {
            continue;
        };
        if let Some(npm) = spec.strip_prefix("npm:") {
            let name = match npm.rfind('@') {
                Some(i) if i > 0 => &npm[..i],
                _ => npm,
            };
            let dir = agent_dir
                .join("npm")
                .join("node_modules")
                .join(name)
                .join("skills");
            add(&mut roots, dir, name.to_string());
        } else {
            let base = resolve(spec, agent_dir);
            let label = base
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| spec.to_string());
            add(&mut roots, base.join("skills"), label);
        }
    }
    roots
}

/// The folder of a skill given its `SKILL.md` path (or the folder itself).
pub fn skill_dir(skill_path: &str) -> String {
    let p = skill_path.replace('\\', "/");
    match p.rsplit_once('/') {
        Some((dir, file)) if file.eq_ignore_ascii_case("SKILL.md") => dir.to_string(),
        _ => p,
    }
}

/// Skill folders a settings document switches off (`-` entries of `skills`,
/// at top level and inside package objects), as [`normalize_key`]s.
pub fn disabled_dirs(settings: &Value, base: &Path) -> HashSet<String> {
    let mut out = HashSet::new();
    let mut take = |list: &Value| {
        for x in list
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter_map(|e| e.strip_prefix('-'))
        {
            out.insert(normalize_key(&skill_dir(
                &resolve(x, base).to_string_lossy(),
            )));
        }
    };
    take(&settings["skills"]);
    for pkg in settings["packages"].as_array().into_iter().flatten() {
        take(&pkg["skills"]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn frontmatter_handles_plain_quoted_and_folded_descriptions() {
        let plain = "---\nname: a\ndescription: Does a thing. Trigger: when.\n---\nbody";
        assert_eq!(
            parse_frontmatter(plain),
            Some(("a".into(), "Does a thing. Trigger: when.".into()))
        );
        let quoted = "---\r\nname: \"b\"\r\ndescription: 'Quoted: yes'\r\n---\r\n";
        assert_eq!(
            parse_frontmatter(quoted),
            Some(("b".into(), "Quoted: yes".into()))
        );
        let folded =
            "---\nname: c\ndescription: >\n  first line\n  second line\nlicense: MIT\n---\n";
        assert_eq!(
            parse_frontmatter(folded),
            Some(("c".into(), "first line second line".into()))
        );
        assert_eq!(parse_frontmatter("no frontmatter"), None);
    }

    #[test]
    fn roots_come_from_skills_dirs_and_packages() {
        let settings = json!({
            "skills": ["C:/Users/x/.agents/skills", "-C:/a/skills/alpha", "!x", "+y"],
            "packages": ["npm:pi-btw", "npm:gentle-engram@0.4.2", "C:/abs/gentle-pi", {"source": "npm:objpkg"}]
        });
        let roots = skill_roots(&settings, Path::new("/home/me/.gentle-shell/agent"));
        let got: Vec<(String, String)> = roots
            .iter()
            .map(|(p, s)| (p.to_string_lossy().replace('\\', "/"), s.clone()))
            .collect();
        let npm = "/home/me/.gentle-shell/agent/npm/node_modules";
        assert_eq!(
            got,
            [
                ("C:/Users/x/.agents/skills".to_string(), "user".to_string()),
                (format!("{npm}/pi-btw/skills"), "pi-btw".to_string()),
                (
                    format!("{npm}/gentle-engram/skills"),
                    "gentle-engram".to_string()
                ),
                (
                    "C:/abs/gentle-pi/skills".to_string(),
                    "gentle-pi".to_string()
                ),
                (format!("{npm}/objpkg/skills"), "objpkg".to_string()),
            ]
        );
    }

    #[test]
    fn disabled_folders_come_from_minus_entries_even_inside_packages() {
        let settings = json!({
            "skills": ["C:/a/skills", "-C:/a/skills/Alpha"],
            "packages": [{"source": "npm:p", "skills": ["-C:/p/skills/beta/SKILL.md"]}]
        });
        let dirs = disabled_dirs(&settings, Path::new("/agent"));
        assert_eq!(dirs.len(), 2);
        assert!(dirs.contains("c:/a/skills/alpha"));
        assert!(dirs.contains("c:/p/skills/beta"));
    }
}
