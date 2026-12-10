//! The file side of [`super`]: reading both settings files, writing the
//! chosen one and keeping the terminal and project copies consistent.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::{
    Owner, Scope, list_mut, lists_owner, owner_of, package_source, posix, same, set_enabled,
    source_in, under,
};
use crate::rail_data::skills::{disabled_dirs, normalize_key, skill_dir};

fn read_json(path: &Path) -> Value {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(Value::Null)
}

/// `<project>/.pi/settings.json` as JSON (`null` when missing or unreadable).
pub fn project_settings(project: &Path) -> Value {
    read_json(&project.join(".pi").join("settings.json"))
}

fn settings_file(
    agent_dir: &Path,
    project: Option<&Path>,
    scope: Scope,
) -> Result<PathBuf, String> {
    match scope {
        Scope::Terminal => Ok(agent_dir.join("settings.json")),
        Scope::Project => project
            .map(|p| p.join(".pi").join("settings.json"))
            .ok_or_else(|| "esta pestaña no está dentro de un proyecto".to_string()),
    }
}

/// Skill folders switched off for the terminal and for `project`
/// ([`normalize_key`]s).
pub fn disabled_sets(
    agent_dir: &Path,
    project: Option<&Path>,
) -> (HashSet<String>, HashSet<String>) {
    let terminal = disabled_dirs(&read_json(&agent_dir.join("settings.json")), agent_dir);
    let project = project
        .map(|p| {
            let base = p.join(".pi");
            disabled_dirs(&read_json(&base.join("settings.json")), &base)
        })
        .unwrap_or_default();
    (terminal, project)
}

/// Raw `-` entries (skill folders) that `settings` excludes for `owner`.
fn exclusions_for(settings: &Value, owner: &Owner, scope: Scope) -> Vec<String> {
    let strip = |list: &Value, keep: &dyn Fn(&str) -> bool| -> Vec<String> {
        list.as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter_map(|e| e.strip_prefix('-'))
            .filter(|d| keep(d))
            .map(posix)
            .collect()
    };
    match owner {
        Owner::Dir(root) => strip(&settings["skills"], &|d| under(d, root)),
        Owner::Package { user, project } => {
            let source = source_in(user, project, scope);
            settings["packages"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|p| package_source(p).is_some_and(|s| same(s, source)))
                .map(|p| strip(&p["skills"], &|_| true))
                .unwrap_or_default()
        }
    }
}

/// Makes sure `settings` lists the owner itself (the folder, or the package
/// spelled as a project resolves it).
fn ensure_listed(settings: &mut Value, owner: &Owner) -> Result<(), String> {
    let (key, entry) = match owner {
        Owner::Dir(root) => ("skills", root),
        Owner::Package { project, .. } => ("packages", project),
    };
    let list = list_mut(settings, key)?;
    if !list
        .iter()
        .any(|e| package_source(e).is_some_and(|s| same(s, entry)))
    {
        list.push(json!(entry));
    }
    Ok(())
}

fn load(file: &Path) -> Result<Option<Value>, String> {
    match std::fs::read_to_string(file) {
        Ok(text) => serde_json::from_str::<Value>(&text)
            .map(Some)
            .map_err(|e| format!("{} no es JSON válido: {e}", file.display())),
        Err(_) => Ok(None),
    }
}

/// Writes `settings` through a temporary file; the first change keeps the
/// previous contents beside it as `settings.json.bak-skills-toggle`.
fn save(file: &Path, before: &Option<Value>, settings: &Value) -> Result<(), String> {
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    if let Some(old) = before {
        let backup = file.with_extension("json.bak-skills-toggle");
        if !backup.exists() {
            let _ = std::fs::write(
                backup,
                serde_json::to_string_pretty(old).unwrap_or_default(),
            );
        }
    }
    let body = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    let tmp = file.with_extension("json.tmp");
    std::fs::write(&tmp, body + "\n").map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, file).map_err(|e| e.to_string())
}

/// Switches a skill on or off in the settings of `scope`. `skill_path` must
/// belong to a folder or package of the user settings.
///
/// A project's entry for a folder or package replaces the terminal's, so a
/// project that lists the owner has to repeat the terminal's exclusions:
/// they are copied when the project entry is made, and a later terminal
/// switch-off is copied into the project when it already lists the owner.
pub fn apply(
    agent_dir: &Path,
    project: Option<&Path>,
    skill_path: &str,
    scope: Scope,
    enabled: bool,
) -> Result<(), String> {
    let dir = skill_dir(skill_path);
    let user_before = load(&agent_dir.join("settings.json"))?;
    let user = user_before.unwrap_or(Value::Null);
    let owner = owner_of(&user, agent_dir, &dir)
        .ok_or("ese skill no pertenece a una carpeta ni a un paquete de los ajustes")?;
    let file = settings_file(agent_dir, project, scope)?;
    let before = load(&file)?;
    let mut settings = before.clone().unwrap_or_else(|| json!({}));
    match scope {
        Scope::Project => {
            if enabled && disabled_dirs(&user, agent_dir).contains(&normalize_key(&dir)) {
                // Listing the owner without this skill's exclusion switches
                // it on here only; the others are repeated to stay off.
                ensure_listed(&mut settings, &owner)?;
                for inherited in exclusions_for(&user, &owner, Scope::Terminal)
                    .into_iter()
                    .filter(|d| !same(d, &dir))
                {
                    set_enabled(&mut settings, scope, &owner, &inherited, false)?;
                }
                set_enabled(&mut settings, scope, &owner, &dir, true)?;
                ensure_listed(&mut settings, &owner)?;
            } else {
                set_enabled(&mut settings, scope, &owner, &dir, enabled)?;
                if !enabled {
                    for inherited in exclusions_for(&user, &owner, Scope::Terminal) {
                        set_enabled(&mut settings, scope, &owner, &inherited, false)?;
                    }
                }
            }
        }
        Scope::Terminal => {
            set_enabled(&mut settings, scope, &owner, &dir, enabled)?;
            if let Some(project) = project.filter(|_| !enabled) {
                let pfile = project.join(".pi").join("settings.json");
                let pbefore = load(&pfile)?;
                if let Some(mut pset) = pbefore
                    .clone()
                    .filter(|p| lists_owner(p, &owner, Scope::Project))
                {
                    set_enabled(&mut pset, Scope::Project, &owner, &dir, false)?;
                    save(&pfile, &pbefore, &pset)?;
                }
            }
        }
    }
    save(&file, &before, &settings)
}

#[cfg(test)]
mod tests;
