use super::*;

fn v(s: &str) -> Value {
    serde_json::from_str(s).unwrap()
}

#[test]
fn a_listed_folder_is_switched_off_with_a_dash_entry_and_back() {
    let mut s = v(r#"{"theme":"x","skills":["C:/a/skills"]}"#);
    let owner = Owner::Dir("C:/a/skills".into());
    set_enabled(&mut s, Scope::Terminal, &owner, "C:/a/skills/alpha", false).unwrap();
    set_enabled(&mut s, Scope::Terminal, &owner, "C:/a/skills/alpha", false).unwrap();
    assert_eq!(
        s,
        v(r#"{"theme":"x","skills":["C:/a/skills","-C:/a/skills/alpha"]}"#),
        "idempotent, other keys kept"
    );
    set_enabled(&mut s, Scope::Terminal, &owner, "C:/a/skills/alpha", true).unwrap();
    assert_eq!(s, v(r#"{"theme":"x","skills":["C:/a/skills"]}"#));
}

#[test]
fn a_project_lists_the_folder_too_so_the_exclusion_matches() {
    let mut s = v("{}");
    let owner = Owner::Dir("C:/a/skills".into());
    set_enabled(&mut s, Scope::Project, &owner, "C:/a/skills/alpha", false).unwrap();
    assert_eq!(s, v(r#"{"skills":["C:/a/skills","-C:/a/skills/alpha"]}"#));
    set_enabled(&mut s, Scope::Project, &owner, "C:/a/skills/beta", false).unwrap();
    assert_eq!(
        s["skills"],
        v(r#"["C:/a/skills","-C:/a/skills/alpha","-C:/a/skills/beta"]"#),
        "the folder is listed once"
    );
}

#[test]
fn a_package_skill_goes_inside_the_package_object() {
    let mut s = v(r#"{"packages":["npm:other","npm:pi-btw"]}"#);
    let owner = Owner::Package {
        user: "npm:pi-btw".into(),
        project: "npm:pi-btw".into(),
    };
    let dir = "C:/n/pi-btw/skills/btw";
    set_enabled(&mut s, Scope::Terminal, &owner, dir, false).unwrap();
    assert_eq!(
        s,
        v(
            r#"{"packages":["npm:other",{"source":"npm:pi-btw","skills":["-C:/n/pi-btw/skills/btw"]}]}"#
        )
    );
    set_enabled(&mut s, Scope::Terminal, &owner, dir, true).unwrap();
    assert_eq!(
        s,
        v(r#"{"packages":["npm:other","npm:pi-btw"]}"#),
        "an object with nothing left goes back to a plain string"
    );
}

#[test]
fn a_project_spells_a_relative_package_as_an_absolute_path() {
    let mut s = v("{}");
    let owner = Owner::Package {
        user: "packages\\x".into(),
        project: "C:/agent/packages/x".into(),
    };
    let dir = "C:/agent/packages/x/skills/s";
    set_enabled(&mut s, Scope::Project, &owner, dir, false).unwrap();
    assert_eq!(
        s,
        v(
            r#"{"packages":[{"source":"C:/agent/packages/x","skills":["-C:/agent/packages/x/skills/s"]}]}"#
        )
    );
    set_enabled(&mut s, Scope::Project, &owner, dir, true).unwrap();
    assert_eq!(
        s["packages"],
        v("[]"),
        "a project entry made only for the exclusion goes with it"
    );
}

#[test]
fn bad_settings_are_refused_without_inventing_entries() {
    let owner = Owner::Dir("C:/a".into());
    let mut list = v("[]");
    assert!(set_enabled(&mut list, Scope::Terminal, &owner, "C:/a/x", false).is_err());
    let mut wrong = v(r#"{"skills":"nope"}"#);
    assert_eq!(
        set_enabled(&mut wrong, Scope::Terminal, &owner, "C:/a/x", false).unwrap_err(),
        "`skills` no es una lista en los ajustes"
    );
    let pkg = Owner::Package {
        user: "npm:gone".into(),
        project: "npm:gone".into(),
    };
    let mut s = v("{}");
    let err = set_enabled(&mut s, Scope::Terminal, &pkg, "C:/n/gone/skills/x", false).unwrap_err();
    assert_eq!(err, "el paquete npm:gone no está en los ajustes");
}

#[test]
fn owner_is_found_among_folders_and_packages() {
    let user = v(
        r#"{"skills":["-C:/skip","C:/a/skills"],"packages":["npm:pi-btw@1.2","C:/abs/gentle-pi","packages\\local"]}"#,
    );
    let agent = Path::new("C:/agent");
    let pkg = |u: &str, p: &str| {
        Some(Owner::Package {
            user: u.into(),
            project: p.into(),
        })
    };
    assert_eq!(
        owner_of(&user, agent, "C:/a/skills/alpha"),
        Some(Owner::Dir("C:/a/skills".into()))
    );
    assert_eq!(
        owner_of(&user, agent, "C:/agent/npm/node_modules/pi-btw/skills/btw"),
        pkg("npm:pi-btw@1.2", "npm:pi-btw@1.2")
    );
    assert_eq!(
        owner_of(&user, agent, "C:/abs/gentle-pi/skills/x"),
        pkg("C:/abs/gentle-pi", "C:/abs/gentle-pi")
    );
    assert_eq!(
        owner_of(&user, agent, "C:/agent/packages/local/skills/y"),
        pkg("packages\\local", "C:/agent/packages/local")
    );
    assert_eq!(owner_of(&user, agent, "D:/elsewhere/z"), None);
}
