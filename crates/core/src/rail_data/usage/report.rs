//! What CONSUMO GLOBAL and INVERSIÓN POR PROYECTO draw beyond the period
//! cuts of [`UsageReport`](super::UsageReport): cost per day for the
//! sparkline, the daily rhythm, re-summing the providers the user keeps,
//! project rankings and a project's detail. Ported from Gentleman Terminal's
//! `usage.rs` (`days`) and `lib/usage.ts`; the panels only paint these.

use std::collections::BTreeMap;

use super::{Agg, FileUsage, Named, Rates, UsageReport, build, priced};
use crate::rail_data::fmt_tokens;
use crate::rail_data::period::PeriodKey;
use crate::usage::time::days_from_civil;

/// Days the sparkline shows (the last ones with any use).
pub const DAYS_SHOWN: usize = 14;

/// Tokens and cost of one UTC day.
#[derive(Debug, Clone, PartialEq)]
pub struct Day {
    pub day: String,
    pub tok: f64,
    /// Registered plus estimated.
    pub cost: f64,
}

/// A usage report with everything the two panels need.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Detail {
    pub report: UsageReport,
    /// The last [`DAYS_SHOWN`] days with use, oldest first, over every
    /// provider.
    pub days: Vec<Day>,
    /// The first day any log has a response.
    pub first_day: Option<String>,
    /// `YYYY-MM-DD` (UTC) the report was cut at.
    pub today: String,
    /// Session logs read.
    pub files: usize,
}

/// Days since the epoch of a `YYYY-MM-DD` text.
fn day_number(day: &str) -> Option<i64> {
    let y = day.get(0..4)?.parse().ok()?;
    let m = day.get(5..7)?.parse().ok()?;
    let d = day.get(8..10)?.parse().ok()?;
    Some(days_from_civil(y, m, d))
}

impl Detail {
    /// Every number for `today` (`YYYY-MM-DD`, UTC) from the scanned logs.
    pub fn build<'a>(
        files: impl Iterator<Item = &'a FileUsage> + Clone,
        rates: &Rates,
        today: &str,
    ) -> Detail {
        let mut by_day: BTreeMap<String, (f64, f64)> = BTreeMap::new();
        let mut first_day: Option<String> = None;
        for b in files.clone().flat_map(|f| f.buckets.iter()) {
            if first_day.as_ref().is_none_or(|f| b.day < *f) {
                first_day = Some(b.day.clone());
            }
            if b.day.as_str() > today {
                continue;
            }
            let a = priced(b, rates);
            let d = by_day.entry(b.day.clone()).or_default();
            d.0 += a.tok;
            d.1 += total_cost(&a);
        }
        let skip = by_day.len().saturating_sub(DAYS_SHOWN);
        Detail {
            report: build(files.clone(), rates, today),
            days: by_day
                .into_iter()
                .skip(skip)
                .map(|(day, (tok, cost))| Day { day, tok, cost })
                .collect(),
            first_day,
            today: today.to_string(),
            files: files.count(),
        }
    }

    /// Calendar days (UTC) `key` really covers: its window, cut at the first
    /// log so a history that began three days ago is not averaged over
    /// seven. `hoy` has no daily rhythm (the logs carry no hourly split).
    pub fn period_days(&self, key: PeriodKey) -> Option<u32> {
        let window = match key {
            PeriodKey::Today => return None,
            PeriodKey::Week => 7,
            PeriodKey::Month => 30,
            PeriodKey::All => i64::MAX,
        };
        let span = day_number(&self.today)? - day_number(self.first_day.as_deref()?)? + 1;
        (span > 0).then(|| window.min(span) as u32)
    }

    /// Average cost per calendar day of the period, days without use
    /// included; `None` when it cannot be derived.
    pub fn daily_rate(&self, key: PeriodKey, cost: f64) -> Option<f64> {
        let days = self.period_days(key)?;
        (days > 0 && cost > 0.0).then(|| cost / f64::from(days))
    }
}

/// Registered plus estimated cost.
pub fn total_cost(a: &Agg) -> f64 {
    a.cost + a.estimated
}

/// `$1,234.50`; unlike [`fmt_cost`](crate::rail_data::fmt_cost), zero is
/// written too.
pub fn money(v: f64) -> String {
    crate::rail_data::fmt_cost(v.max(0.0), 0.0).unwrap_or_else(|| "$0.00".to_string())
}

/// The rows' totals added together (the providers the user keeps).
pub fn sum_named<'a>(rows: impl IntoIterator<Item = &'a Named>) -> Agg {
    let mut total = Agg::default();
    for r in rows {
        total.add(&r.agg);
    }
    total
}

/// `part` as a rounded percent of `total`; `None` without a total.
pub fn percent(part: f64, total: f64) -> Option<u32> {
    (total > 0.0).then(|| (part / total * 100.0).round() as u32)
}

/// The session's share of the period's cost, in percent; `None` without a
/// session cost, without a period cost or when the session is larger than
/// the period (the logs have not caught up with it yet).
pub fn session_share(session: f64, period_cost: f64) -> Option<f64> {
    (session > 0.0 && period_cost > 0.0 && session <= period_cost)
        .then(|| session / period_cost * 100.0)
}

/// `12.3 %`, with two decimals below 1 %.
pub fn fmt_share(pct: f64) -> String {
    let decimals = if pct < 1.0 { 2 } else { 1 };
    format!("{pct:.decimals$} %")
}

/// The global footer's first piece: `esta sesión $0.30 = 4.2 % del período`
/// (the share is left out when it cannot be told); `None` without a cost.
pub fn session_note(session: Option<f64>, period_cost: f64) -> Option<String> {
    let session = session.filter(|s| *s > 0.0)?;
    Some(match session_share(session, period_cost) {
        Some(share) => format!(
            "esta sesión {} = {} del período",
            money(session),
            fmt_share(share)
        ),
        None => format!("esta sesión {}", money(session)),
    })
}

/// Tokens a dollar buys, as the rail writes them (`500.0 K`); `None` when
/// either number is missing.
pub fn tokens_per_dollar(tokens: f64, cost: f64) -> Option<String> {
    (tokens > 0.0 && cost > 0.0).then(|| fmt_tokens(tokens / cost))
}

/// Where a cost comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CostSource {
    Registered,
    Estimated,
    Mixed,
    Unpriced,
}

impl CostSource {
    /// The tag's text.
    pub fn label(self) -> &'static str {
        match self {
            CostSource::Registered => "REG",
            CostSource::Estimated => "EST",
            CostSource::Mixed => "MIX",
            CostSource::Unpriced => "S/T",
        }
    }

    /// What the tag means, for its tooltip.
    pub fn meaning(self) -> &'static str {
        match self {
            CostSource::Registered => "costo registrado por el proveedor",
            CostSource::Estimated => "costo estimado con el precio de lista",
            CostSource::Mixed => "costo registrado más una parte estimada",
            CostSource::Unpriced => "sin precio: solo se cuentan los tokens",
        }
    }
}

/// Registered, estimated from list prices, a mix, or no price at all.
pub fn cost_source(a: &Agg) -> CostSource {
    if a.cost > 0.0 && a.estimated <= a.cost * 0.05 {
        CostSource::Registered
    } else if a.cost <= 0.0 && a.estimated > 0.0 {
        CostSource::Estimated
    } else if a.cost > 0.0 && a.estimated > 0.0 {
        CostSource::Mixed
    } else {
        CostSource::Unpriced
    }
}

/// What INVERSIÓN POR PROYECTO ranks by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ProjectOrder {
    #[default]
    Cost,
    Tokens,
}

impl ProjectOrder {
    pub const ALL: [ProjectOrder; 2] = [ProjectOrder::Cost, ProjectOrder::Tokens];

    pub fn label(self) -> &'static str {
        match self {
            ProjectOrder::Cost => "costo",
            ProjectOrder::Tokens => "tokens",
        }
    }

    /// The figure a project is ranked and sized by.
    pub fn value(self, a: &Agg) -> f64 {
        match self {
            ProjectOrder::Cost => total_cost(a),
            ProjectOrder::Tokens => a.tok,
        }
    }
}

/// The first `limit` of `projects` by `order` (then by tokens, then as given).
pub fn rank_projects(projects: &[Named], order: ProjectOrder, limit: usize) -> Vec<&Named> {
    let mut v: Vec<&Named> = projects.iter().collect();
    v.sort_by(|a, b| {
        order
            .value(&b.agg)
            .total_cmp(&order.value(&a.agg))
            .then_with(|| b.agg.tok.total_cmp(&a.agg.tok))
    });
    v.truncate(limit);
    v
}

/// The top `limit` projects and how many are left out ("+N más").
pub fn top_projects(projects: &[Named], order: ProjectOrder, limit: usize) -> (Vec<&Named>, usize) {
    let shown = rank_projects(projects, order, limit);
    let rest = projects.len() - shown.len();
    (shown, rest)
}

/// An unfolded project row: what the logs say, no time (so no $/h).
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectDetail {
    pub responses: u64,
    pub avg_tokens: Option<f64>,
    /// Cost per response; `None` without price.
    pub avg_cost: Option<f64>,
    /// Percent of the period's cost / tokens over every project.
    pub cost_share: Option<u32>,
    pub token_share: Option<u32>,
}

pub fn project_detail(x: &Named, all: &[Named]) -> ProjectDetail {
    let cost = total_cost(&x.agg);
    let total = sum_named(all);
    let n = x.agg.responses;
    ProjectDetail {
        responses: n,
        avg_tokens: (n > 0).then(|| x.agg.tok / n as f64),
        avg_cost: (n > 0 && cost > 0.0).then(|| cost / n as f64),
        cost_share: percent(cost, total_cost(&total)),
        token_share: percent(x.agg.tok, total.tok),
    }
}

#[cfg(test)]
mod tests;
