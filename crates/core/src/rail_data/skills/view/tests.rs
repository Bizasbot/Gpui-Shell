use super::*;

fn row(name: &str, uses: u64, last: Option<u64>) -> SkillRow {
    SkillRow {
        name: name.into(),
        description: String::new(),
        path: format!("C:/s/{name}/SKILL.md"),
        uses,
        last_used: last,
        off_terminal: false,
        off_project: false,
    }
}

const NOW: u64 = 1_000_000;

#[test]
fn rank_orders_by_uses_then_latest_then_name() {
    let mut rows = vec![
        row("zeta", 2, Some(10)),
        row("beta", 5, Some(10)),
        row("alpha", 5, Some(10)),
        row("recent", 5, Some(99)),
        row("never", 0, None),
        row("also-never", 0, None),
    ];
    rank(&mut rows);
    let names: Vec<_> = rows.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(
        names,
        ["recent", "alpha", "beta", "zeta", "also-never", "never"]
    );
}

#[test]
fn usage_fills_reads_and_last_time_from_the_totals() {
    let mut rows = vec![row("a", 0, None), row("b", 0, None), row("c", 0, None)];
    let mut totals = HashMap::new();
    totals.insert("c:/s/a/skill.md".to_string(), (3, 500));
    totals.insert("c:/s/c/skill.md".to_string(), (2, 0));
    apply_usage(&mut rows, &totals);
    assert_eq!((rows[0].uses, rows[0].last_used), (3, Some(500)));
    assert_eq!((rows[1].uses, rows[1].last_used), (0, None));
    assert_eq!(
        (rows[2].uses, rows[2].last_used),
        (2, None),
        "a read without a timestamp has no last time"
    );
}

#[test]
fn used_means_read_within_seven_days() {
    let week = USED_WINDOW_SECS;
    assert!(is_used(&row("a", 1, Some(NOW - week + 1)), NOW));
    assert!(!is_used(&row("a", 1, Some(NOW - week)), NOW));
    assert!(!is_used(&row("a", 0, None), NOW));
}

#[test]
fn a_row_is_live_only_when_read_less_than_ten_minutes_ago() {
    assert!(is_live(Some(NOW - 599), NOW));
    assert!(!is_live(Some(NOW - 600), NOW));
    assert!(!is_live(None, NOW));
    assert!(is_live(Some(NOW + 5), NOW), "a clock skew is not a crash");
}

#[test]
fn on_state_depends_on_the_scope_and_differs_marks_overrides() {
    let mut r = row("a", 0, None);
    r.off_terminal = true;
    assert!(!on_in(&r, Scope::Terminal));
    assert!(on_in(&r, Scope::Project));
    assert!(differs(&r, &|r, s| on_in(r, s)));
    r.off_project = true;
    assert!(!differs(&r, &|r, s| on_in(r, s)));
}

#[test]
fn filters_count_and_match_with_the_current_switch_state() {
    let rows = vec![
        row("a", 3, Some(NOW - 10)),
        row("b", 0, None),
        row("c", 1, Some(NOW - USED_WINDOW_SECS - 1)),
    ];
    let on = |r: &SkillRow| r.name != "b";
    assert_eq!(
        SkillFilter::ALL.map(|f| (f.label(), count(f, &rows, &on, NOW))),
        [
            ("todas", 3),
            ("activas", 2),
            ("inactivas", 1),
            ("usadas", 1)
        ]
    );
    let shown: Vec<_> = rows
        .iter()
        .filter(|r| SkillFilter::Off.matches(r, on(r), NOW))
        .map(|r| r.name.as_str())
        .collect();
    assert_eq!(shown, ["b"]);
}

#[test]
fn ago_text_is_spanish_and_coarse() {
    assert_eq!(ago_text(NOW, None), "—");
    assert_eq!(ago_text(NOW, Some(NOW - 59)), "ahora");
    assert_eq!(ago_text(NOW, Some(NOW - 60)), "hace 1 min");
    assert_eq!(ago_text(NOW, Some(NOW - 3599)), "hace 59 min");
    assert_eq!(ago_text(NOW, Some(NOW - 3600)), "hace 1 h");
    assert_eq!(ago_text(NOW, Some(NOW - 86_399)), "hace 23 h");
    assert_eq!(ago_text(NOW, Some(NOW - 86_400 * 3)), "hace 3 d");
    assert_eq!(ago_text(NOW, Some(NOW + 100)), "ahora");
}

#[test]
fn the_usage_bar_is_scaled_to_the_most_used_skill_and_zero_stays_empty() {
    assert_eq!(usage_percent(0, 10), 0);
    assert_eq!(usage_percent(10, 10), 100);
    assert_eq!(usage_percent(5, 10), 50);
    assert_eq!(
        usage_percent(1, 1000),
        3,
        "a used skill always shows a sliver"
    );
    assert_eq!(max_uses(&[]), 1);
    assert_eq!(max_uses(&[row("a", 4, None), row("b", 9, None)]), 9);
    assert_eq!(USAGE_CELLS, 14);
}

#[test]
fn texts_for_the_header_and_the_differing_counter() {
    let rows = vec![row("a", 1, Some(NOW)), row("b", 0, None)];
    assert_eq!(
        summary(2, 1, 1),
        "2 instaladas · 1 activas · 1 usadas (leídas en 7 días)"
    );
    assert_eq!(differing_text(0), "");
    assert_eq!(differing_text(1), "◆ 1 distinta en este proyecto");
    assert_eq!(differing_text(3), "◆ 3 distintas en este proyecto");
    assert_eq!(rows.len(), 2);
}
