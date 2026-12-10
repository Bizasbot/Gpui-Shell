//! Turning skills on and off per terminal (the agent's `settings.json`) or
//! per project (`<project>/.pi/settings.json`), as Gentleman Terminal's
//! `skillscope.rs` does.
//!
//! Gentle Shell already honours exclusions in its settings, so this only
//! edits those files: a `-<skill dir>` entry in the `skills` array disables
//! one skill. The shape depends on who provides the skill:
//!
//! - a folder listed in `skills`: a top-level `-<dir>` entry works in user
//!   settings; a project needs the folder itself listed too, or the entry
//!   matches nothing;
//! - a package: the top-level entry is ignored, so the package becomes
//!   `{ "source", "skills": ["-<dir>"] }`.
//!
//! [`set_enabled`] and [`effective_off_project`] are pure (settings in,
//! settings out); [`apply`] does the file work and never touches a skill's
//! own files.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::{normalize_key, resolve};

mod files;

pub use files::{apply, disabled_sets, project_settings};

/// Whose settings a switch writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Scope {
    /// The agent's settings: every project.
    Terminal,
    /// `<project>/.pi/settings.json`: only that project.
    Project,
}

/// Who provides a skill, as far as the settings are concerned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Owner {
    /// A folder of skills listed in the `skills` setting.
    Dir(String),
    /// A package; `user` is its entry in the user settings, `project` the
    /// spelling that also resolves from `<project>/.pi`.
    Package { user: String, project: String },
}

fn posix(p: &str) -> String {
    p.replace('\\', "/")
}

fn under(dir: &str, root: &str) -> bool {
    let root = normalize_key(root);
    normalize_key(dir).starts_with(&format!("{}/", root.trim_end_matches('/')))
}

fn is_override(entry: &str) -> bool {
    matches!(entry.chars().next(), Some('-' | '!' | '+'))
}

fn package_source(pkg: &Value) -> Option<&str> {
    pkg.as_str().or_else(|| pkg["source"].as_str())
}

fn package_dir(spec: &str, agent_dir: &Path) -> (PathBuf, String) {
    match spec.strip_prefix("npm:") {
        Some(npm) => {
            let name = match npm.rfind('@') {
                Some(i) if i > 0 => &npm[..i],
                _ => npm,
            };
            let dir = agent_dir
                .join("npm")
                .join("node_modules")
                .join(name)
                .join("skills");
            (dir, spec.to_string())
        }
        None => {
            let base = resolve(spec, agent_dir);
            (base.join("skills"), posix(&base.to_string_lossy()))
        }
    }
}

/// Finds who provides `skill_dir` among the user settings' folders and
/// packages.
pub fn owner_of(user_settings: &Value, agent_dir: &Path, skill_dir: &str) -> Option<Owner> {
    for e in user_settings["skills"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|e| !is_override(e))
    {
        let root = posix(&resolve(e, agent_dir).to_string_lossy());
        if under(skill_dir, &root) {
            return Some(Owner::Dir(root));
        }
    }
    for pkg in user_settings["packages"].as_array().into_iter().flatten() {
        let Some(spec) = package_source(pkg) else {
            continue;
        };
        let (skills_dir, project) = package_dir(spec, agent_dir);
        if under(skill_dir, &posix(&skills_dir.to_string_lossy())) {
            return Some(Owner::Package {
                user: spec.to_string(),
                project,
            });
        }
    }
    None
}

fn same(a: &str, b: &str) -> bool {
    normalize_key(a).trim_end_matches('/') == normalize_key(b).trim_end_matches('/')
}

fn list_mut<'a>(obj: &'a mut Value, key: &str) -> Result<&'a mut Vec<Value>, String> {
    if obj.get(key).is_none() {
        obj[key] = json!([]);
    }
    obj[key]
        .as_array_mut()
        .ok_or_else(|| format!("`{key}` no es una lista en los ajustes"))
}

fn has(list: &[Value], entry: &str) -> bool {
    list.iter()
        .filter_map(Value::as_str)
        .any(|s| same(s, entry))
}

/// The spelling of a package in `scope`'s settings.
fn source_in<'a>(user: &'a str, project: &'a str, scope: Scope) -> &'a str {
    if scope == Scope::Terminal {
        user
    } else {
        project
    }
}

/// Switches one skill on or off in `settings` for `scope`, keeping every
/// other key and entry.
pub fn set_enabled(
    settings: &mut Value,
    scope: Scope,
    owner: &Owner,
    skill_dir: &str,
    enabled: bool,
) -> Result<(), String> {
    if !settings.is_object() {
        return Err("los ajustes no son un objeto JSON".into());
    }
    let entry = format!("-{}", posix(skill_dir));
    match owner {
        Owner::Dir(root) => {
            let list = list_mut(settings, "skills")?;
            if enabled {
                list.retain(|e| !e.as_str().is_some_and(|s| same(s, &entry)));
            } else {
                if scope == Scope::Project && !has(list, root) {
                    list.push(json!(root));
                }
                if !has(list, &entry) {
                    list.push(json!(entry));
                }
            }
        }
        Owner::Package { user, project } => {
            let source = source_in(user, project, scope);
            let packages = list_mut(settings, "packages")?;
            let at = packages
                .iter()
                .position(|p| package_source(p).is_some_and(|s| same(s, source)));
            let Some(i) = at else {
                if enabled {
                    return Ok(());
                }
                if scope == Scope::Terminal {
                    return Err(format!("el paquete {source} no está en los ajustes"));
                }
                packages.push(json!({ "source": source, "skills": [entry] }));
                return Ok(());
            };
            if let Some(s) = packages[i].as_str().map(str::to_string) {
                packages[i] = json!({ "source": s });
            }
            let list = list_mut(&mut packages[i], "skills")?;
            if enabled {
                list.retain(|e| !e.as_str().is_some_and(|s| same(s, &entry)));
            } else if !has(list, &entry) {
                list.push(json!(entry));
            }
            let obj = packages[i]
                .as_object_mut()
                .ok_or("entrada de paquete inválida")?;
            if obj
                .get("skills")
                .and_then(Value::as_array)
                .is_some_and(Vec::is_empty)
            {
                obj.remove("skills");
            }
            if obj.len() == 1 {
                if scope == Scope::Terminal {
                    packages[i] = json!(source);
                } else {
                    packages.remove(i);
                }
            }
        }
    }
    Ok(())
}

/// `settings` lists the owner itself, which is what makes its entry shadow
/// the terminal one.
fn lists_owner(settings: &Value, owner: &Owner, scope: Scope) -> bool {
    match owner {
        Owner::Dir(root) => settings["skills"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .any(|s| same(s, root)),
        Owner::Package { user, project } => {
            let source = source_in(user, project, scope);
            settings["packages"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|p| package_source(p).is_some_and(|s| same(s, source)))
        }
    }
}

/// Whether a skill is really off in a project. When the project's settings
/// list the skill's owner they replace the terminal's, so only their `-`
/// entries count; otherwise the project inherits the terminal and a `-`
/// entry there matches nothing. `off_terminal` / `off_project` are the raw
/// flags from [`disabled_sets`].
pub fn effective_off_project(
    user: &Value,
    agent_dir: &Path,
    project_settings: &Value,
    skill_dir: &str,
    off_terminal: bool,
    off_project: bool,
) -> bool {
    match owner_of(user, agent_dir, skill_dir) {
        Some(owner) if !lists_owner(project_settings, &owner, Scope::Project) => off_terminal,
        _ => off_project,
    }
}

#[cfg(test)]
mod tests;
