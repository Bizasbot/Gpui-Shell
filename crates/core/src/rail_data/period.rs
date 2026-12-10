//! The four periods the rail's usage panels cut consumption by.

use super::usage::{Period, UsageReport};

/// `hoy`, `7d`, `30d` or `total`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PeriodKey {
    Today,
    Week,
    Month,
    #[default]
    All,
}

impl PeriodKey {
    pub const ALL: [PeriodKey; 4] = [
        PeriodKey::Today,
        PeriodKey::Week,
        PeriodKey::Month,
        PeriodKey::All,
    ];

    /// The chip's text.
    pub fn label(self) -> &'static str {
        match self {
            PeriodKey::Today => "hoy",
            PeriodKey::Week => "7d",
            PeriodKey::Month => "30d",
            PeriodKey::All => "total",
        }
    }

    /// What the period is called in a sentence ("en los últimos 7 días").
    pub fn phrase(self) -> &'static str {
        match self {
            PeriodKey::Today => "hoy",
            PeriodKey::Week => "últimos 7 días",
            PeriodKey::Month => "últimos 30 días",
            PeriodKey::All => "todo el historial",
        }
    }
}

impl UsageReport {
    /// The report's cut for `key`.
    pub fn period(&self, key: PeriodKey) -> &Period {
        match key {
            PeriodKey::Today => &self.today,
            PeriodKey::Week => &self.d7,
            PeriodKey::Month => &self.d30,
            PeriodKey::All => &self.all,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rail_data::usage::Agg;

    #[test]
    fn chips_read_hoy_7d_30d_total_in_order() {
        let labels: Vec<_> = PeriodKey::ALL.iter().map(|k| k.label()).collect();
        assert_eq!(labels, ["hoy", "7d", "30d", "total"]);
        assert_eq!(PeriodKey::default(), PeriodKey::All);
    }

    #[test]
    fn phrases_are_spanish_sentences() {
        assert_eq!(PeriodKey::Today.phrase(), "hoy");
        assert_eq!(PeriodKey::Week.phrase(), "últimos 7 días");
        assert_eq!(PeriodKey::Month.phrase(), "últimos 30 días");
        assert_eq!(PeriodKey::All.phrase(), "todo el historial");
    }

    #[test]
    fn each_key_picks_its_own_cut() {
        let cut = |tok| Period {
            total: Agg {
                tok,
                ..Agg::default()
            },
            ..Period::default()
        };
        let report = UsageReport {
            today: cut(1.0),
            d7: cut(7.0),
            d30: cut(30.0),
            all: cut(99.0),
        };
        let toks: Vec<_> = PeriodKey::ALL
            .iter()
            .map(|k| report.period(*k).total.tok)
            .collect();
        assert_eq!(toks, [1.0, 7.0, 30.0, 99.0]);
    }
}
