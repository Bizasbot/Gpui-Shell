//! Consumption certified from Gentle Shell's own session logs
//! (`<agent>/sessions/*/*.jsonl`), as Gentleman Terminal's `usage.rs` does.
//!
//! Every assistant response carries a `usage` block (input, output, cache
//! read/write, cost). Cost the log registered is "registered"; with none, the
//! list price of `models-store.json` gives an "estimated" cost; with neither
//! the response is "unpriced" and only its tokens count. Nothing is invented.

use std::collections::{BTreeMap, HashMap};

use serde_json::Value;

use crate::usage::time::{civil_from_days, days_from_civil, parse_iso_ms};

/// Tokens and cost of a set of responses.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Agg {
    pub tok: f64,
    pub input: f64,
    pub output: f64,
    pub cache_read: f64,
    pub cache_write: f64,
    /// Cost the log registered.
    pub cost: f64,
    /// Cost estimated from list prices (responses with no registered cost).
    pub estimated: f64,
    pub responses: u64,
    /// Responses whose cost the log registered, whose cost a list price
    /// estimated, and those with no price at all.
    pub registered_n: u64,
    pub estimated_n: u64,
    pub unpriced_n: u64,
}

impl Agg {
    pub(super) fn add(&mut self, other: &Agg) {
        self.tok += other.tok;
        self.input += other.input;
        self.output += other.output;
        self.cache_read += other.cache_read;
        self.cache_write += other.cache_write;
        self.cost += other.cost;
        self.estimated += other.estimated;
        self.responses += other.responses;
        self.registered_n += other.registered_n;
        self.estimated_n += other.estimated_n;
        self.unpriced_n += other.unpriced_n;
    }

    /// The `$` text of this aggregate; `None` when nothing is priced.
    pub fn cost_text(&self) -> Option<String> {
        super::fmt_cost(self.cost, self.estimated)
    }
}

/// What one log file contributed to one (day, provider, model) bucket.
/// Unpriced tokens are kept apart so a list price can be applied later
/// without re-reading the log.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Bucket {
    pub day: String,
    pub provider: String,
    pub model: String,
    pub project: String,
    pub agg: Agg,
    /// Tokens of the responses with no registered cost:
    /// `[input, output, cacheRead, cacheWrite]`.
    pub free: [f64; 4],
    /// How many responses those are.
    pub free_n: u64,
}

/// A scanned log file: its `size`/`mtime` stamp decides when to re-read it.
#[derive(Debug, Clone, PartialEq)]
pub struct FileUsage {
    pub size: u64,
    pub mtime: u64,
    pub buckets: Vec<Bucket>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Named {
    pub name: String,
    pub agg: Agg,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Period {
    pub total: Agg,
    pub providers: Vec<Named>,
    pub projects: Vec<Named>,
}

/// Periods are cut by UTC day: `today`, `d7`, `d30` and `all`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UsageReport {
    pub today: Period,
    pub d7: Period,
    pub d30: Period,
    pub all: Period,
}

impl UsageReport {
    /// The project of `all` whose name matches `folder` (case-insensitive),
    /// as the rail finds the current project by its folder.
    pub fn project(&self, folder: &str) -> Option<&Named> {
        self.all
            .projects
            .iter()
            .find(|p| p.name.eq_ignore_ascii_case(folder))
    }
}

/// Price per million tokens `[input, output, cacheRead, cacheWrite]`, keyed
/// `provider/model`.
pub type Rates = HashMap<String, [f64; 4]>;

/// The priced models of a `models-store.json` document.
pub fn load_rates(text: &str) -> Rates {
    let mut out = Rates::new();
    let Ok(v) = serde_json::from_str::<Value>(text) else {
        return out;
    };
    for (provider, p) in v.as_object().into_iter().flatten() {
        for m in p["models"].as_array().into_iter().flatten() {
            let Some(id) = m["id"].as_str() else { continue };
            let n = |k: &str| m["cost"][k].as_f64().unwrap_or(0.0);
            let r = [n("input"), n("output"), n("cacheRead"), n("cacheWrite")];
            if r.iter().any(|x| *x > 0.0) {
                out.insert(format!("{provider}/{id}"), r);
            }
        }
    }
    out
}

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.0).max(0.0)
}

type Acc = BTreeMap<(String, String, String), Bucket>;

/// Folds one log line into `acc`; ignores everything that is not an
/// assistant response with `usage`.
fn scan_line(line: &str, project: &str, since: u64, acc: &mut Acc) {
    if !line.contains("\"usage\"") {
        return;
    }
    let Ok(o) = serde_json::from_str::<Value>(line) else {
        return;
    };
    let m = &o["message"];
    if m["role"] != "assistant" || !m["usage"].is_object() {
        return;
    }
    let ts = o["timestamp"].as_str().unwrap_or("");
    if ts.len() < 10 || !ts.is_char_boundary(10) {
        return;
    }
    if since > 0 && parse_iso_ms(ts).is_none_or(|ms| ((ms / 1000).max(0) as u64) < since) {
        return;
    }
    let u = &m["usage"];
    let (i, out, cr, cw) = (
        num(&u["input"]),
        num(&u["output"]),
        num(&u["cacheRead"]),
        num(&u["cacheWrite"]),
    );
    let cost = num(&u["cost"]["total"]);
    let provider = m["provider"].as_str().unwrap_or("?").to_string();
    let model = m["model"].as_str().unwrap_or("?").to_string();
    let day = ts[..10].to_string();
    let b = acc
        .entry((day.clone(), provider.clone(), model.clone()))
        .or_insert_with(|| Bucket {
            day,
            provider,
            model,
            project: project.to_string(),
            ..Default::default()
        });
    b.agg.tok += i + out + cr + cw;
    b.agg.input += i;
    b.agg.output += out;
    b.agg.cache_read += cr;
    b.agg.cache_write += cw;
    b.agg.responses += 1;
    if cost > 0.0 {
        b.agg.cost += cost;
        b.agg.registered_n += 1;
    } else {
        b.free[0] += i;
        b.free[1] += out;
        b.free[2] += cr;
        b.free[3] += cw;
        b.free_n += 1;
    }
}

/// Last path segment of a session's working directory, else its log folder.
pub fn project_name(cwd: &str, folder: &str) -> String {
    let norm = cwd.replace('\\', "/");
    let seg = norm.trim_end_matches('/').rsplit('/').next().unwrap_or("");
    if seg.is_empty() {
        folder.trim_matches('-').to_string()
    } else {
        seg.to_string()
    }
}

/// Buckets of one log file, given line by line (`folder` is the name of the
/// directory holding the log, the project's fallback name).
pub fn scan_lines<'a>(lines: impl Iterator<Item = &'a str>, folder: &str) -> Vec<Bucket> {
    scan_lines_since(lines, folder, 0)
}

/// [`scan_lines`] keeping only the responses written at or after `since`
/// (Unix seconds; 0 keeps all): what one terminal did after it opened a log.
pub fn scan_lines_since<'a>(
    lines: impl Iterator<Item = &'a str>,
    folder: &str,
    since: u64,
) -> Vec<Bucket> {
    let mut acc = Acc::new();
    let mut project = project_name("", folder);
    for line in lines {
        if line.starts_with("{\"type\":\"session\"") {
            if let Some(cwd) = serde_json::from_str::<Value>(line)
                .ok()
                .and_then(|v| v["cwd"].as_str().map(str::to_string))
            {
                project = project_name(&cwd, folder);
            }
        } else {
            scan_line(line, &project, since, &mut acc);
        }
    }
    acc.into_values().collect()
}

/// A bucket's responses without a registered cost, priced by `rates` when
/// the model has a list price.
fn priced(b: &Bucket, rates: &Rates) -> Agg {
    let mut a = b.agg.clone();
    if b.free_n == 0 {
        return a;
    }
    match rates.get(&format!("{}/{}", b.provider, b.model)) {
        Some(r) => {
            a.estimated =
                (b.free[0] * r[0] + b.free[1] * r[1] + b.free[2] * r[2] + b.free[3] * r[3]) / 1e6;
            a.estimated_n = b.free_n;
        }
        None => a.unpriced_n = b.free_n,
    }
    a
}

fn ranked(map: BTreeMap<String, Agg>) -> Vec<Named> {
    let mut v: Vec<Named> = map
        .into_iter()
        .map(|(name, agg)| Named { name, agg })
        .collect();
    v.sort_by(|a, b| {
        b.agg
            .tok
            .total_cmp(&a.agg.tok)
            .then_with(|| a.name.cmp(&b.name))
    });
    v
}

/// `YYYY-MM-DD` minus `n` days.
fn day_minus(today: &str, n: i64) -> Option<String> {
    let y = today.get(0..4)?.parse().ok()?;
    let m = today.get(5..7)?.parse().ok()?;
    let d = today.get(8..10)?.parse().ok()?;
    let (y, m, d) = civil_from_days(days_from_civil(y, m, d) - n);
    Some(format!("{y:04}-{m:02}-{d:02}"))
}

/// `YYYY-MM-DD` (UTC) of a Unix time in seconds.
pub fn day_of(secs: u64) -> String {
    let (y, m, d) = civil_from_days((secs / 86_400) as i64);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Totals by period from every scanned file; `today` is `YYYY-MM-DD` (UTC).
pub fn build<'a>(
    files: impl Iterator<Item = &'a FileUsage> + Clone,
    rates: &Rates,
    today: &str,
) -> UsageReport {
    let period = |back: Option<i64>| {
        let from = back.map(|n| day_minus(today, n).unwrap_or_default());
        let (mut total, mut pv, mut pp) = (Agg::default(), BTreeMap::new(), BTreeMap::new());
        for b in files.clone().flat_map(|f| f.buckets.iter()) {
            if b.day.as_str() > today || from.as_ref().is_some_and(|f| b.day < *f) {
                continue;
            }
            let a = priced(b, rates);
            total.add(&a);
            pv.entry(b.provider.clone())
                .or_insert_with(Agg::default)
                .add(&a);
            pp.entry(b.project.clone())
                .or_insert_with(Agg::default)
                .add(&a);
        }
        Period {
            total,
            providers: ranked(pv),
            projects: ranked(pp),
        }
    };
    UsageReport {
        today: period(Some(0)),
        d7: period(Some(6)),
        d30: period(Some(29)),
        all: period(None),
    }
}
pub mod report;
#[cfg(test)]
mod tests;
