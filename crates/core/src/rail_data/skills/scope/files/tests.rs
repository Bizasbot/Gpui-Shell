use super::*;
use crate::rail_data::skills::scope::effective_off_project;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A fresh folder in the system temp dir, removed on drop.
struct Tmp(PathBuf);

impl Tmp {
    fn new() -> Self {
        static N: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "gentle-skillscope-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        Tmp(dir)
    }
    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Agent dir (with the given user settings) and a skills store inside `tmp`.
fn setup(tmp: &Tmp, settings: impl Fn(&str) -> String) -> (PathBuf, PathBuf, String) {
    let agent = tmp.path().join("agent");
    let project = tmp.path().join("proj");
    std::fs::create_dir_all(&agent).unwrap();
    std::fs::create_dir_all(&project).unwrap();
    let store = posix(&tmp.path().join("store").to_string_lossy());
    std::fs::write(agent.join("settings.json"), settings(&store)).unwrap();
    (agent, project, store)
}

fn read(path: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}
#[test]
fn apply_edits_the_right_settings_file_and_reports_what_is_off() {
    let tmp = Tmp::new();
    let (agent, project, store) = setup(&tmp, |s| format!(r#"{{"theme":"x","skills":["{s}"]}}"#));
    let skill = format!("{store}/alpha/SKILL.md");

    apply(&agent, Some(&project), &skill, Scope::Terminal, false).unwrap();
    let user = read(&agent.join("settings.json"));
    assert_eq!(user["theme"], "x");
    assert_eq!(user["skills"], json!([store, format!("-{store}/alpha")]));
    assert!(
        !project.join(".pi").exists(),
        "a terminal change leaves the project alone"
    );
    assert!(
        agent.join("settings.json.bak-skills-toggle").exists(),
        "the first change keeps a copy of the previous settings"
    );

    apply(&agent, Some(&project), &skill, Scope::Project, false).unwrap();
    let proj = read(&project.join(".pi").join("settings.json"));
    assert_eq!(proj["skills"], json!([store, format!("-{store}/alpha")]));

    let (term, prj) = disabled_sets(&agent, Some(&project));
    let key = normalize_key(&format!("{store}/alpha"));
    assert!(term.contains(&key) && prj.contains(&key));
    assert!(disabled_sets(&agent, None).1.is_empty());

    apply(&agent, Some(&project), &skill, Scope::Terminal, true).unwrap();
    assert!(disabled_sets(&agent, Some(&project)).0.is_empty());

    assert!(apply(&agent, None, &skill, Scope::Project, false).is_err());
    let unknown = "D:/not/listed/SKILL.md";
    assert!(apply(&agent, Some(&project), unknown, Scope::Terminal, false).is_err());
}

#[test]
fn invalid_settings_json_is_reported_and_left_alone() {
    let tmp = Tmp::new();
    let (agent, project, store) = setup(&tmp, |_| "{ not json".to_string());
    let skill = format!("{store}/alpha/SKILL.md");
    let err = apply(&agent, Some(&project), &skill, Scope::Terminal, false).unwrap_err();
    assert!(err.contains("no es JSON válido"), "{err}");
    assert_eq!(
        std::fs::read_to_string(agent.join("settings.json")).unwrap(),
        "{ not json"
    );
}

#[test]
fn a_project_entry_shadows_the_terminal_one_so_exclusions_are_carried_over() {
    let tmp = Tmp::new();
    let (agent, project, store) = setup(&tmp, |s| format!(r#"{{"skills":["{s}"]}}"#));
    let path = |n: &str| format!("{store}/{n}/SKILL.md");
    let project_file = project.join(".pi").join("settings.json");
    let proj_skills = || read(&project_file)["skills"].clone();

    apply(
        &agent,
        Some(&project),
        &path("alpha"),
        Scope::Terminal,
        false,
    )
    .unwrap();
    assert!(!project_file.exists(), "nothing shadows the terminal yet");
    apply(&agent, Some(&project), &path("beta"), Scope::Project, false).unwrap();
    assert_eq!(
        proj_skills(),
        json!([store, format!("-{store}/beta"), format!("-{store}/alpha")]),
        "the project copy keeps what the terminal switched off"
    );

    apply(
        &agent,
        Some(&project),
        &path("gamma"),
        Scope::Terminal,
        false,
    )
    .unwrap();
    assert!(
        proj_skills()
            .as_array()
            .unwrap()
            .contains(&json!(format!("-{store}/gamma"))),
        "a later terminal switch-off reaches a project that already shadows"
    );

    apply(&agent, Some(&project), &path("alpha"), Scope::Project, true).unwrap();
    assert_eq!(
        proj_skills(),
        json!([store, format!("-{store}/beta"), format!("-{store}/gamma")])
    );
}

#[test]
fn a_skill_off_in_the_terminal_can_be_on_for_one_project_and_stays_off_elsewhere() {
    let tmp = Tmp::new();
    let (agent, p1, store) = setup(&tmp, |s| {
        format!(r#"{{"skills":["{s}","-{s}/alpha","-{s}/beta"]}}"#)
    });
    let p2 = tmp.path().join("p2");
    let alpha = format!("{store}/alpha");

    apply(
        &agent,
        Some(&p1),
        &format!("{alpha}/SKILL.md"),
        Scope::Project,
        true,
    )
    .unwrap();
    let proj = read(&p1.join(".pi").join("settings.json"));
    assert_eq!(
        proj["skills"],
        json!([store, format!("-{store}/beta")]),
        "the folder is listed and the other exclusion is repeated"
    );
    let user = read(&agent.join("settings.json"));
    assert_eq!(
        user["skills"],
        json!([store, format!("-{store}/alpha"), format!("-{store}/beta")]),
        "the terminal is untouched"
    );

    let key = normalize_key(&alpha);
    let eff = |p: &Path, dir: &str, key: &str| {
        let off_project = disabled_sets(&agent, Some(p)).1.contains(key);
        effective_off_project(&user, &agent, &project_settings(p), dir, true, off_project)
    };
    assert!(!eff(&p1, &alpha, &key), "on in the project that overrides");
    assert!(
        eff(&p2, &alpha, &key),
        "a project listing nothing inherits the switch-off"
    );
    let beta = format!("{store}/beta");
    assert!(
        eff(&p1, &beta, &normalize_key(&beta)),
        "repeated exclusion stays off"
    );
}

#[test]
fn a_package_skill_off_in_the_terminal_can_be_switched_on_for_one_project() {
    let tmp = Tmp::new();
    let agent = tmp.path().join("agent");
    let project = tmp.path().join("proj");
    std::fs::create_dir_all(&agent).unwrap();
    let pkg = format!(
        "{}/npm/node_modules/pi-x/skills",
        posix(&agent.to_string_lossy())
    );
    std::fs::write(
        agent.join("settings.json"),
        format!(r#"{{"packages":[{{"source":"npm:pi-x","skills":["-{pkg}/a"]}}]}}"#),
    )
    .unwrap();
    apply(
        &agent,
        Some(&project),
        &format!("{pkg}/a/SKILL.md"),
        Scope::Project,
        true,
    )
    .unwrap();
    let proj = read(&project.join(".pi").join("settings.json"));
    assert_eq!(
        proj["packages"],
        json!(["npm:pi-x"]),
        "a plain entry is kept: it makes the project replace the terminal's exclusions"
    );
    assert!(disabled_sets(&agent, Some(&project)).1.is_empty());
}

#[test]
fn switching_skills_never_removes_a_skill_file_or_folder() {
    let tmp = Tmp::new();
    let (agent, project, store) = setup(&tmp, |s| format!(r#"{{"skills":["{s}"]}}"#));
    let store_dir = tmp.path().join("store");
    for n in ["alpha", "beta"] {
        std::fs::create_dir_all(store_dir.join(n)).unwrap();
        std::fs::write(
            store_dir.join(n).join("SKILL.md"),
            format!("---\nname: {n}\n---\n"),
        )
        .unwrap();
    }
    let alpha = format!("{store}/alpha/SKILL.md");
    let snapshot = || {
        let mut v: Vec<String> = ["alpha", "beta"]
            .iter()
            .map(|n| std::fs::read_to_string(store_dir.join(n).join("SKILL.md")).unwrap())
            .collect();
        v.push(std::fs::read_dir(&store_dir).unwrap().count().to_string());
        v
    };
    let before = snapshot();
    for (scope, on) in [
        (Scope::Terminal, false),
        (Scope::Project, false),
        (Scope::Project, true),
        (Scope::Terminal, true),
        (Scope::Terminal, false),
        (Scope::Project, true),
        (Scope::Terminal, true),
    ] {
        apply(&agent, Some(&project), &alpha, scope, on).unwrap();
        assert_eq!(snapshot(), before, "{scope:?} {on}");
    }
}
