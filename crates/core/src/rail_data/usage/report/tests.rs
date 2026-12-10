use super::*;
use crate::rail_data::period::PeriodKey;
use crate::rail_data::usage::Bucket;

fn bucket(day: &str, provider: &str, project: &str, tok: f64, cost: f64) -> Bucket {
    Bucket {
        day: day.into(),
        provider: provider.into(),
        model: "m".into(),
        project: project.into(),
        agg: Agg {
            tok,
            input: tok,
            cost,
            responses: 2,
            registered_n: if cost > 0.0 { 2 } else { 0 },
            ..Agg::default()
        },
        free: [0.0; 4],
        free_n: 0,
    }
}

fn file(buckets: Vec<Bucket>) -> FileUsage {
    FileUsage {
        size: 1,
        mtime: 1,
        buckets,
    }
}

fn named(name: &str, tok: f64, cost: f64, responses: u64) -> Named {
    Named {
        name: name.into(),
        agg: Agg {
            tok,
            cost,
            responses,
            ..Agg::default()
        },
    }
}

fn sample() -> Detail {
    let files = [
        file(vec![
            bucket("2026-11-08", "anthropic", "A", 100.0, 1.0),
            bucket("2026-11-10", "anthropic", "A", 300.0, 3.0),
        ]),
        file(vec![bucket("2026-11-10", "openai", "B", 50.0, 0.5)]),
    ];
    Detail::build(files.iter(), &Rates::new(), "2026-11-10")
}

#[test]
fn days_add_up_per_day_oldest_first_and_keep_only_the_last_fourteen() {
    let d = sample();
    assert_eq!(
        d.days,
        vec![
            Day {
                day: "2026-11-08".into(),
                tok: 100.0,
                cost: 1.0
            },
            Day {
                day: "2026-11-10".into(),
                tok: 350.0,
                cost: 3.5
            },
        ]
    );
    assert_eq!(d.files, 2);
    assert_eq!(d.first_day.as_deref(), Some("2026-11-08"));
    let many: Vec<Bucket> = (1..=20)
        .map(|n| bucket(&format!("2026-10-{n:02}"), "p", "x", n as f64, 0.0))
        .collect();
    let d = Detail::build([file(many)].iter(), &Rates::new(), "2026-10-31");
    assert_eq!(d.days.len(), 14);
    assert_eq!(d.days[0].day, "2026-10-07");
    assert_eq!(d.days[13].day, "2026-10-20");
}

#[test]
fn the_rhythm_averages_over_the_days_the_history_really_covers() {
    let d = sample();
    // History began three days ago: a 7 d period is averaged over 3 days.
    assert_eq!(d.period_days(PeriodKey::Today), None);
    assert_eq!(d.period_days(PeriodKey::Week), Some(3));
    assert_eq!(d.period_days(PeriodKey::Month), Some(3));
    assert_eq!(d.period_days(PeriodKey::All), Some(3));
    assert_eq!(d.daily_rate(PeriodKey::Week, 4.5), Some(1.5));
    assert_eq!(d.daily_rate(PeriodKey::Today, 4.5), None);
    assert_eq!(d.daily_rate(PeriodKey::All, 0.0), None);
    // A history older than the window is capped by the window.
    let old = Detail::build(
        [file(vec![bucket("2026-01-01", "p", "x", 1.0, 1.0)])].iter(),
        &Rates::new(),
        "2026-11-10",
    );
    assert_eq!(old.period_days(PeriodKey::Week), Some(7));
    assert_eq!(old.period_days(PeriodKey::Month), Some(30));
    assert_eq!(old.period_days(PeriodKey::All), Some(314));
    // No history at all: no span.
    let none = Detail::build([].iter(), &Rates::new(), "2026-11-10");
    assert_eq!(none.period_days(PeriodKey::All), None);
}

#[test]
fn keeping_providers_re_sums_tokens_types_and_cost() {
    let d = sample();
    let all = &d.report.all;
    let kept: Vec<&Named> = all
        .providers
        .iter()
        .filter(|p| p.name == "openai")
        .collect();
    let sum = sum_named(kept);
    assert_eq!((sum.tok, sum.input, sum.cost), (50.0, 50.0, 0.5));
    assert_eq!(sum_named(all.providers.iter()).tok, 450.0);
    assert_eq!(sum_named([]).tok, 0.0);
}

#[test]
fn money_and_cost_follow_the_rail() {
    assert_eq!(money(1234.5), "$1,234.50");
    assert_eq!(money(0.0), "$0.00");
    let a = Agg {
        cost: 2.0,
        estimated: 0.5,
        ..Agg::default()
    };
    assert_eq!(total_cost(&a), 2.5);
}

#[test]
fn percentages_round_and_vanish_without_a_total() {
    assert_eq!(percent(1.0, 3.0), Some(33));
    assert_eq!(percent(2.0, 3.0), Some(67));
    assert_eq!(percent(0.5, 100.0), Some(1));
    assert_eq!(percent(1.0, 0.0), None);
}

#[test]
fn tokens_per_dollar_needs_both_numbers() {
    assert_eq!(
        tokens_per_dollar(2_000_000.0, 4.0).as_deref(),
        Some("500.0 K")
    );
    assert_eq!(tokens_per_dollar(0.0, 4.0), None);
    assert_eq!(tokens_per_dollar(10.0, 0.0), None);
}

#[test]
fn the_origin_tag_says_registered_estimated_mixed_or_unpriced() {
    let tag = |cost, estimated| {
        cost_source(&Agg {
            cost,
            estimated,
            ..Agg::default()
        })
    };
    assert_eq!(tag(10.0, 0.4), CostSource::Registered);
    assert_eq!(tag(10.0, 0.5), CostSource::Registered);
    assert_eq!(tag(10.0, 0.6), CostSource::Mixed);
    assert_eq!(tag(0.0, 3.0), CostSource::Estimated);
    assert_eq!(tag(0.0, 0.0), CostSource::Unpriced);
    assert_eq!(CostSource::Registered.label(), "REG");
    assert_eq!(CostSource::Estimated.label(), "EST");
    assert_eq!(CostSource::Mixed.label(), "MIX");
    assert_eq!(CostSource::Unpriced.label(), "S/T");
}

#[test]
fn projects_rank_by_the_chosen_order_with_tokens_as_the_tiebreak() {
    let all = vec![
        named("big-tok", 900.0, 1.0, 1),
        named("big-cost", 100.0, 5.0, 1),
        named("tie-a", 300.0, 2.0, 1),
        named("tie-b", 200.0, 2.0, 1),
    ];
    let names = |v: Vec<&Named>| v.iter().map(|n| n.name.clone()).collect::<Vec<_>>();
    assert_eq!(
        names(rank_projects(&all, ProjectOrder::Cost, 3)),
        ["big-cost", "tie-a", "tie-b"]
    );
    assert_eq!(
        names(rank_projects(&all, ProjectOrder::Tokens, 2)),
        ["big-tok", "tie-a"]
    );
    assert_eq!(ProjectOrder::Cost.label(), "costo");
    assert_eq!(ProjectOrder::Tokens.label(), "tokens");
}

#[test]
fn project_detail_gives_averages_and_shares_of_the_period() {
    let all = vec![named("a", 300.0, 3.0, 3), named("b", 100.0, 1.0, 0)];
    let d = project_detail(&all[0], &all);
    assert_eq!(d.responses, 3);
    assert_eq!(d.avg_tokens, Some(100.0));
    assert_eq!(d.avg_cost, Some(1.0));
    assert_eq!((d.cost_share, d.token_share), (Some(75), Some(75)));
    // No responses: nothing to average.
    let d = project_detail(&all[1], &all);
    assert_eq!((d.avg_tokens, d.avg_cost), (None, None));
    assert_eq!(d.cost_share, Some(25));
    // No cost anywhere: no cost share, no cost per response.
    let free = vec![named("c", 10.0, 0.0, 1)];
    let d = project_detail(&free[0], &free);
    assert_eq!(
        (d.avg_cost, d.cost_share, d.token_share),
        (None, None, Some(100))
    );
}

#[test]
fn the_top_projects_by_cost_leave_a_remainder() {
    let all: Vec<Named> = (0..7)
        .map(|n| named(&format!("p{n}"), n as f64, n as f64, 1))
        .collect();
    let (shown, rest) = top_projects(&all, ProjectOrder::Cost, 5);
    assert_eq!(shown.len(), 5);
    assert_eq!(shown[0].name, "p6");
    assert_eq!(rest, 2);
    let (shown, rest) = top_projects(&all[..2], ProjectOrder::Cost, 5);
    assert_eq!((shown.len(), rest), (2, 0));
}

#[test]
fn the_session_footer_tells_its_share_of_the_period() {
    assert_eq!(
        session_note(Some(0.3), 10.0).as_deref(),
        Some("esta sesión $0.30 = 3.0 % del período")
    );
    assert_eq!(
        session_note(Some(0.05), 10.0).as_deref(),
        Some("esta sesión $0.05 = 0.50 % del período")
    );
}

#[test]
fn the_session_footer_drops_what_it_cannot_tell() {
    // No period cost, or a session the logs have not caught up with.
    assert_eq!(
        session_note(Some(0.3), 0.0).as_deref(),
        Some("esta sesión $0.30")
    );
    assert_eq!(
        session_note(Some(5.0), 1.0).as_deref(),
        Some("esta sesión $5.00")
    );
    assert_eq!(session_note(Some(0.0), 10.0), None);
    assert_eq!(session_note(None, 10.0), None);
    assert_eq!(fmt_share(12.34), "12.3 %");
}
