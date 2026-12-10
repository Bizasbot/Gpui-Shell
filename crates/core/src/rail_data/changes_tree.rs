//! The session's changed files as the FILES·CHANGES card lays them out: a
//! flat list, or a folder tree whose folders fold, and the breadcrumbs of a
//! folder path.

use std::collections::{BTreeMap, HashSet};

/// One changed file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub path: String,
    pub added: Option<u64>,
    pub deleted: Option<u64>,
}

/// One line of the tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    Dir {
        name: String,
        /// Folder path from the root, `/`-separated.
        path: String,
        depth: usize,
        /// Changed files in it, at any depth.
        files: usize,
        open: bool,
    },
    File {
        name: String,
        path: String,
        depth: usize,
        added: Option<u64>,
        deleted: Option<u64>,
    },
}

/// Folders first, then files, each by name ignoring case; the children of a
/// folder in `collapsed` are left out. Paths may use `\` or `/`.
pub fn tree(changes: &[Change], collapsed: &HashSet<String>) -> Vec<Line> {
    let mut root = Node::default();
    for change in changes {
        let path = change.path.replace('\\', "/");
        let mut parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
        let Some(file) = parts.pop() else { continue };
        let mut node = &mut root;
        for dir in parts {
            node = node.dirs.entry(dir.to_string()).or_default();
        }
        node.files.push((file.to_string(), change.clone()));
    }
    let mut out = Vec::new();
    root.lines("", 0, collapsed, &mut out);
    out
}

#[derive(Default)]
struct Node {
    dirs: BTreeMap<String, Node>,
    files: Vec<(String, Change)>,
}

impl Node {
    fn count(&self) -> usize {
        self.files.len() + self.dirs.values().map(Node::count).sum::<usize>()
    }

    fn lines(&self, at: &str, depth: usize, collapsed: &HashSet<String>, out: &mut Vec<Line>) {
        let mut dirs: Vec<_> = self.dirs.iter().collect();
        dirs.sort_by_key(|(name, _)| name.to_lowercase());
        for (name, node) in dirs {
            let path = if at.is_empty() {
                name.clone()
            } else {
                format!("{at}/{name}")
            };
            let open = !collapsed.contains(&path);
            out.push(Line::Dir {
                name: name.clone(),
                path: path.clone(),
                depth,
                files: node.count(),
                open,
            });
            if open {
                node.lines(&path, depth + 1, collapsed, out);
            }
        }
        let mut files: Vec<_> = self.files.iter().collect();
        files.sort_by_key(|(name, _)| name.to_lowercase());
        for (name, change) in files {
            let path = if at.is_empty() {
                name.clone()
            } else {
                format!("{at}/{name}")
            };
            out.push(Line::File {
                name: name.clone(),
                path,
                depth,
                added: change.added,
                deleted: change.deleted,
            });
        }
    }
}

/// `(name, path)` of every folder on the way to `dir` (`a/b` gives `a` then
/// `a/b`), for the clickable path of the Files tab.
pub fn breadcrumbs(dir: &str) -> Vec<(String, String)> {
    let dir = dir.replace('\\', "/");
    let mut path = String::new();
    dir.split('/')
        .filter(|p| !p.is_empty())
        .map(|name| {
            if !path.is_empty() {
                path.push('/');
            }
            path.push_str(name);
            (name.to_string(), path.clone())
        })
        .collect()
}

/// The folder one level up from `dir` (`a/b` gives `a`, `a` gives the root `""`).
pub fn parent(dir: &str) -> String {
    let mut crumbs = breadcrumbs(dir);
    crumbs.pop();
    crumbs.pop().map(|(_, path)| path).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::{Change, Line, breadcrumbs, parent, tree};
    use std::collections::HashSet;

    fn change(path: &str) -> Change {
        Change {
            path: path.into(),
            added: Some(1),
            deleted: None,
        }
    }

    fn names(lines: &[Line]) -> Vec<String> {
        lines
            .iter()
            .map(|l| match l {
                Line::Dir { name, depth, .. } => format!("{}{name}/", " ".repeat(*depth)),
                Line::File { name, depth, .. } => format!("{}{name}", " ".repeat(*depth)),
            })
            .collect()
    }

    #[test]
    fn folders_come_first_then_files_by_name() {
        let lines = tree(
            &[
                change("README.md"),
                change("src/main.rs"),
                change("src/app/ui.rs"),
                change("Cargo.toml"),
            ],
            &HashSet::new(),
        );
        assert_eq!(
            names(&lines),
            [
                "src/",
                " app/",
                "  ui.rs",
                " main.rs",
                "Cargo.toml",
                "README.md"
            ]
        );
    }

    #[test]
    fn a_folder_counts_every_file_below_it() {
        let lines = tree(
            &[change("a/x.rs"), change("a/b/y.rs"), change("a/b/z.rs")],
            &HashSet::new(),
        );
        assert!(matches!(
            &lines[0],
            Line::Dir { path, files: 3, open: true, .. } if path == "a"
        ));
        assert!(matches!(
            &lines[1],
            Line::Dir { path, files: 2, depth: 1, .. } if path == "a/b"
        ));
    }

    #[test]
    fn a_collapsed_folder_hides_what_is_inside_and_says_so() {
        let collapsed: HashSet<String> = ["a".to_string()].into();
        let lines = tree(
            &[change("a/x.rs"), change("a/b/y.rs"), change("top.rs")],
            &collapsed,
        );
        assert_eq!(names(&lines), ["a/", "top.rs"]);
        assert!(matches!(
            &lines[0],
            Line::Dir {
                open: false,
                files: 2,
                ..
            }
        ));
    }

    #[test]
    fn windows_separators_are_folded_and_file_numbers_kept() {
        let lines = tree(
            &[Change {
                path: r"src\lib.rs".into(),
                added: Some(4),
                deleted: Some(2),
            }],
            &HashSet::new(),
        );
        assert_eq!(names(&lines), ["src/", " lib.rs"]);
        assert!(matches!(
            &lines[1],
            Line::File { path, added: Some(4), deleted: Some(2), .. } if path == "src/lib.rs"
        ));
    }

    #[test]
    fn parent_drops_the_last_folder() {
        assert_eq!(parent("a/b"), "a");
        assert_eq!(parent(r"a\b\c"), "a/b");
        assert_eq!(parent("a"), "");
        assert_eq!(parent(""), "");
    }

    #[test]
    fn breadcrumbs_walk_down_the_path() {
        assert_eq!(
            breadcrumbs("a/b/c"),
            [
                ("a".to_string(), "a".to_string()),
                ("b".to_string(), "a/b".to_string()),
                ("c".to_string(), "a/b/c".to_string()),
            ]
        );
        assert!(breadcrumbs("").is_empty());
        assert_eq!(breadcrumbs(r"a\b").len(), 2);
    }
}
