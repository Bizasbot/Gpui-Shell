use super::*;

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

#[test]
fn skills_are_found_with_name_description_and_slash_paths() {
    let root = std::env::temp_dir().join(format!("gentle-discover-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    write(
        &root,
        "alpha/SKILL.md",
        "---\nname: alpha\ndescription: Does a.\n---\n",
    );
    write(
        &root,
        "group/nameless/SKILL.md",
        "---\ndescription: No name.\n---\n",
    );
    write(
        &root,
        "group/nameless/inner/SKILL.md",
        "---\nname: hidden\n---\n",
    );
    write(
        &root,
        "node_modules/x/SKILL.md",
        "---\nname: skipped\n---\n",
    );
    write(&root, ".hidden/SKILL.md", "---\nname: skipped2\n---\n");
    write(&root, "broken/SKILL.md", "no frontmatter");

    let mut found = Vec::new();
    discover(&root, 0, &mut found);
    let got: Vec<(&str, &str)> = found
        .iter()
        .map(|r| (r.name.as_str(), r.description.as_str()))
        .collect();
    assert_eq!(got, [("alpha", "Does a."), ("nameless", "No name.")]);
    assert!(found[0].path.ends_with("/alpha/SKILL.md") && !found[0].path.contains('\\'));
    assert!(found.iter().all(|r| r.uses == 0 && !r.off_terminal));

    let mut shallow = Vec::new();
    discover(&root, MAX_DEPTH, &mut shallow);
    assert!(
        shallow.is_empty(),
        "past the depth limit nothing is searched"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_project_is_the_nearest_folder_with_git_or_pi_but_never_home() {
    let root = std::env::temp_dir().join(format!("gentle-project-of-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let deep = root.join("repo/src/inner");
    std::fs::create_dir_all(&deep).unwrap();
    std::fs::create_dir_all(root.join("repo/.git")).unwrap();
    std::fs::create_dir_all(root.join(".pi")).unwrap();

    assert_eq!(project_of(&deep, None), Some(root.join("repo")));
    assert_eq!(
        project_of(&root.join("repo"), None),
        Some(root.join("repo"))
    );
    assert_eq!(
        project_of(&root, None),
        Some(root.clone()),
        "a .pi folder also marks a project"
    );
    // Folders above the temp dir may be projects on this machine, so only
    // what the temp dir itself decides is asserted.
    assert_ne!(
        project_of(&root, Some(&root)),
        Some(root.clone()),
        "home is never a project"
    );
    assert_ne!(
        project_of(&root.join("elsewhere"), Some(&root)),
        Some(root.clone())
    );
    let _ = std::fs::remove_dir_all(&root);
}
