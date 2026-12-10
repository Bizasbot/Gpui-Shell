use super::*;

const REGISTERED: &str = r#"{"type":"message","timestamp":"2026-11-10T10:00:00.000Z","message":{"role":"assistant","provider":"anthropic","model":"m1","usage":{"input":10,"output":20,"cacheRead":30,"cacheWrite":40,"cost":{"total":0.5}}}}"#;
const FREE: &str = r#"{"type":"message","timestamp":"2026-11-10T11:00:00.000Z","message":{"role":"assistant","provider":"oh","model":"m2","usage":{"input":1000000,"output":0,"cacheRead":0,"cacheWrite":0,"cost":{"total":0}}}}"#;
const USER: &str = r#"{"type":"message","timestamp":"2026-11-10T11:00:00.000Z","message":{"role":"user","usage":{"input":5}}}"#;
const HEADER: &str = r#"{"type":"session","cwd":"C:\\DEV\\Proj"}"#;

fn scan(lines: &[&str]) -> Vec<Bucket> {
    scan_lines(lines.iter().copied(), "--c--DEV-Proj--")
}

fn file(buckets: Vec<Bucket>) -> FileUsage {
    FileUsage {
        size: 1,
        mtime: 1,
        buckets,
    }
}

#[test]
fn counts_only_assistant_responses_and_names_the_project_from_cwd() {
    let b = scan(&[HEADER, REGISTERED, FREE, USER]);
    assert_eq!(b.len(), 2);
    assert!(b.iter().all(|x| x.project == "Proj"));
    let reg = b.iter().find(|x| x.provider == "anthropic").unwrap();
    assert_eq!(
        (reg.agg.tok, reg.agg.cost, reg.agg.responses, reg.free_n),
        (100.0, 0.5, 1, 0)
    );
    let free = b.iter().find(|x| x.provider == "oh").unwrap();
    assert_eq!(
        (free.agg.tok, free.agg.cost, free.free, free.free_n),
        (1_000_000.0, 0.0, [1e6, 0.0, 0.0, 0.0], 1)
    );
}

#[test]
fn without_a_header_the_project_is_the_log_folder() {
    let b = scan(&[REGISTERED]);
    assert_eq!(b[0].project, "c--DEV-Proj");
    assert_eq!(project_name("/home/me/app/", "x"), "app");
    assert_eq!(project_name("", "-x-"), "x");
}

#[test]
fn junk_lines_are_ignored() {
    let b = scan(&[
        "not json \"usage\"",
        "",
        r#"{"timestamp":"x","message":{"role":"assistant","usage":{}}}"#,
    ]);
    assert!(b.is_empty());
}

#[test]
fn unpriced_tokens_get_a_list_price_or_stay_unpriced() {
    let b = scan(&[FREE]);
    let mut rates = Rates::new();
    assert_eq!(priced(&b[0], &rates).estimated, 0.0);
    rates.insert("oh/m2".into(), [3.0, 15.0, 0.3, 3.75]);
    assert_eq!(priced(&b[0], &rates).estimated, 3.0);
}

#[test]
fn rates_ignore_models_with_no_price() {
    let r = load_rates(
        r#"{"p":{"models":[{"id":"a","cost":{"input":1,"output":2,"cacheRead":0,"cacheWrite":0}},{"id":"b","cost":{"input":0,"output":0}}]}}"#,
    );
    assert_eq!(r.len(), 1);
    assert_eq!(r["p/a"], [1.0, 2.0, 0.0, 0.0]);
}

#[test]
fn periods_cut_by_utc_day_and_providers_add_up_to_the_total() {
    let files = [file(scan(&[HEADER, REGISTERED, FREE]))];
    let r = build(files.iter(), &Rates::new(), "2026-11-10");
    assert_eq!(r.today.total.responses, 2);
    let sum: f64 = r.all.providers.iter().map(|p| p.agg.tok).sum();
    assert_eq!(sum, r.all.total.tok);
    assert_eq!(r.all.total.tok, 1_000_100.0);
    let later = build(files.iter(), &Rates::new(), "2026-11-20");
    assert_eq!(later.today.total.responses, 0);
    assert_eq!(later.d7.total.responses, 0);
    assert_eq!(later.d30.total.responses, 2);
    // Days after `today` never count.
    let earlier = build(files.iter(), &Rates::new(), "2026-11-09");
    assert_eq!(earlier.all.total.responses, 0);
}

#[test]
fn projects_are_ranked_by_tokens_and_found_by_folder() {
    let other = r#"{"type":"session","cwd":"/x/Other"}"#;
    let files = [
        file(scan(&[HEADER, REGISTERED])),
        file(scan_lines([other, FREE].into_iter(), "f")),
    ];
    let r = build(files.iter(), &Rates::new(), "2026-11-10");
    let names: Vec<_> = r.all.projects.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["Other", "Proj"]);
    assert_eq!(r.project("proj").unwrap().agg.tok, 100.0);
    assert!(r.project("nope").is_none());
}

#[test]
fn day_math_crosses_month_and_year() {
    assert_eq!(day_minus("2026-03-01", 1).as_deref(), Some("2026-02-28"));
    assert_eq!(day_minus("2027-01-02", 6).as_deref(), Some("2026-12-27"));
    assert_eq!(day_of(1_794_787_200 + 86_399), "2026-11-16");
    assert_eq!(day_of(1_794_787_200 - 1), "2026-11-15");
}

#[test]
fn responses_are_counted_by_where_their_price_comes_from() {
    let files = [file(scan(&[HEADER, REGISTERED, FREE, FREE]))];
    let none = build(files.iter(), &Rates::new(), "2026-11-10");
    let a = &none.all.total;
    assert_eq!(
        (a.registered_n, a.estimated_n, a.unpriced_n, a.responses),
        (1, 0, 2, 3)
    );
    let mut rates = Rates::new();
    rates.insert("oh/m2".into(), [3.0, 15.0, 0.3, 3.75]);
    let priced = build(files.iter(), &rates, "2026-11-10");
    let a = &priced.all.total;
    assert_eq!((a.registered_n, a.estimated_n, a.unpriced_n), (1, 2, 0));
    let oh = priced
        .all
        .providers
        .iter()
        .find(|p| p.name == "oh")
        .unwrap();
    assert_eq!((oh.agg.estimated_n, oh.agg.unpriced_n), (2, 0));
}

#[test]
fn since_keeps_only_what_a_terminal_did_after_opening_the_log() {
    let since = crate::usage::time::parse_iso_ms("2026-11-10T10:30:00Z").unwrap() as u64 / 1000;
    let b = scan_lines_since([HEADER, REGISTERED, FREE].into_iter(), "f", since);
    assert_eq!(b.len(), 1);
    assert_eq!(b[0].provider, "oh");
    assert!(scan_lines_since([REGISTERED].into_iter(), "f", u64::MAX).is_empty());
    assert_eq!(scan_lines_since([REGISTERED].into_iter(), "f", 0).len(), 1);
}
