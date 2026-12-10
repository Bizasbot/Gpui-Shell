//! Finding the installed skills under a root, with their descriptions: a
//! folder with a `SKILL.md` is a skill (and a leaf); other folders are
//! searched down to [`MAX_DEPTH`], skipping `node_modules` and dot folders.

use std::path::{Path, PathBuf};

use super::parse_frontmatter;
use super::view::SkillRow;

/// Skills nest at most this deep below a root.
pub const MAX_DEPTH: usize = 6;

/// Adds the skills found under `dir` to `out` (as rows without reads and
/// switched on; the caller fills the rest).
pub fn discover(dir: &Path, depth: usize, out: &mut Vec<SkillRow>) {
    let file = dir.join("SKILL.md");
    if file.is_file() {
        let parsed = std::fs::read_to_string(&file)
            .ok()
            .as_deref()
            .and_then(parse_frontmatter);
        if let Some((name, description)) = parsed {
            let folder = dir.file_name().map(|n| n.to_string_lossy().into_owned());
            out.push(SkillRow {
                name: if name.is_empty() {
                    folder.unwrap_or_default()
                } else {
                    name
                },
                description,
                path: file.to_string_lossy().replace('\\', "/"),
                uses: 0,
                last_used: None,
                off_terminal: false,
                off_project: false,
            });
        }
        return;
    }
    if depth >= MAX_DEPTH {
        return;
    }
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    for d in dirs {
        let skip = d
            .file_name()
            .map(|n| n.to_string_lossy())
            .is_some_and(|n| n == "node_modules" || n.starts_with('.'));
        if !skip {
            discover(&d, depth + 1, out);
        }
    }
}

/// The project `cwd` belongs to: its nearest ancestor (itself included)
/// that holds a `.git` or `.pi` folder, never `home` itself (a `.pi` there
/// is the user's own settings, not a project's).
pub fn project_of(cwd: &Path, home: Option<&Path>) -> Option<PathBuf> {
    cwd.ancestors()
        .filter(|a| Some(*a) != home)
        .find(|a| a.join(".git").exists() || a.join(".pi").is_dir())
        .map(Path::to_path_buf)
}

#[cfg(test)]
mod tests;
