//! Which session logs belong to THIS terminal.
//!
//! Gentle Shell keeps every session of every terminal that shares its agent
//! folder in one `sessions/` tree, so reading that tree reports other
//! terminals' work. The app instead remembers each log it opened or
//! resumed, with the moment it first saw it (`since`); only the activity
//! written after that moment is this terminal's.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde_json::{Value, json};

/// One log this terminal opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Own {
    pub file: PathBuf,
    /// Unix seconds: what the log recorded before this is not ours.
    pub since: u64,
}

/// Compares paths regardless of case, slash style and trailing slash.
pub fn same(a: &Path, b: &Path) -> bool {
    let key = |p: &Path| p.to_string_lossy().replace('\\', "/").to_lowercase();
    key(a) == key(b)
}

/// The registry's text; unknown or broken entries are skipped.
pub fn parse(text: &str) -> Vec<Own> {
    let Ok(v) = serde_json::from_str::<Value>(text) else {
        return Vec::new();
    };
    v["sessions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| {
            Some(Own {
                file: PathBuf::from(e["file"].as_str()?),
                since: e["since"].as_u64()?,
            })
        })
        .collect()
}

/// The registry as text.
pub fn render(list: &[Own]) -> String {
    let sessions: Vec<Value> = list
        .iter()
        .map(|o| json!({ "file": o.file.to_string_lossy(), "since": o.since }))
        .collect();
    serde_json::to_string_pretty(&json!({ "sessions": sessions })).unwrap_or_default()
}

/// Adds `file` seen at `now`; keeps the first sighting when it is known.
/// `false` when nothing changed.
pub fn add(list: &mut Vec<Own>, file: &Path, now: u64) -> bool {
    if list.iter().any(|o| same(&o.file, file)) {
        return false;
    }
    list.push(Own {
        file: file.to_path_buf(),
        since: now,
    });
    true
}

static WRITE: Mutex<()> = Mutex::new(());

/// The registry stored at `store` (empty when missing).
pub fn load(store: &Path) -> Vec<Own> {
    std::fs::read_to_string(store)
        .map(|t| parse(&t))
        .unwrap_or_default()
}

/// Remembers `file` in the registry at `store`, written whole through a
/// temporary file so a crash never leaves half a registry.
pub fn register(store: &Path, file: &Path, now: u64) -> std::io::Result<()> {
    let _guard = WRITE.lock().unwrap_or_else(|e| e.into_inner());
    let mut list = load(store);
    if !add(&mut list, file, now) {
        return Ok(());
    }
    if let Some(dir) = store.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = store.with_extension("json.tmp");
    std::fs::write(&tmp, render(&list))?;
    std::fs::rename(&tmp, store)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_sighting_is_kept() {
        let mut list = Vec::new();
        assert!(add(&mut list, Path::new("C:\\a\\x.jsonl"), 100));
        assert!(!add(&mut list, Path::new("c:/a/X.jsonl"), 200));
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].since, 100);
    }

    #[test]
    fn the_registry_round_trips_and_ignores_junk() {
        let list = vec![Own {
            file: PathBuf::from("a/x.jsonl"),
            since: 7,
        }];
        assert_eq!(parse(&render(&list)), list);
        assert!(parse("not json").is_empty());
        assert!(parse(r#"{"sessions":[{"file":1},{"since":2}]}"#).is_empty());
    }

    #[test]
    fn registering_writes_once_and_survives_a_reload() {
        let dir = std::env::temp_dir().join(format!("gs-own-{}", std::process::id()));
        let store = dir.join("own-sessions.json");
        let _ = std::fs::remove_dir_all(&dir);
        register(&store, Path::new("a.jsonl"), 5).unwrap();
        register(&store, Path::new("A.jsonl"), 9).unwrap();
        register(&store, Path::new("b.jsonl"), 9).unwrap();
        let list = load(&store);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].since, 5);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
