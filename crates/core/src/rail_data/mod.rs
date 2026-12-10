//! Data of the Dashboard's rail rows (SESSION card): consumption from the
//! session logs, engram memory, MCP servers and skills. Ported from
//! Gentleman Terminal's `usage.rs`, `railsrc.rs`, `mcp.rs` and `skills.rs`.
//!
//! This side is pure (text in, numbers out); the app reads the files, runs
//! `engram` and caches the result (`features::dashboard::rail_source`).

pub mod changes_tree;
pub mod mcp;
pub mod memory;
pub mod meter;
pub mod own;
pub mod period;
pub mod skill_usage;
pub mod skills;
pub mod usage;

/// `8.00 B`, `3.4 M`, `12.5 K` or the plain count: how the rail writes tokens.
pub fn fmt_tokens(n: f64) -> String {
    if n >= 1e9 {
        format!("{:.2} B", n / 1e9)
    } else if n >= 1e6 {
        format!("{:.1} M", n / 1e6)
    } else if n >= 1e3 {
        format!("{:.1} K", n / 1e3)
    } else {
        format!("{}", n.round() as i64)
    }
}

/// `$912.16` with thousands separators; `≈ ` marks a pure estimate (no
/// registered cost) and `None` means there is no price to show.
pub fn fmt_cost(registered: f64, estimated: f64) -> Option<String> {
    let total = registered + estimated;
    if total <= 0.0 {
        return None;
    }
    let cents = (total * 100.0).round() as u64;
    let (whole, frac) = (cents / 100, cents % 100);
    let digits = whole.to_string();
    let mut grouped = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(c);
    }
    let mark = if registered <= 0.0 { "≈ " } else { "" };
    Some(format!("{mark}${grouped}.{frac:02}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_scale_like_the_rail() {
        assert_eq!(fmt_tokens(8_004_000_000.0), "8.00 B");
        assert_eq!(fmt_tokens(3_450_000.0), "3.5 M");
        assert_eq!(fmt_tokens(12_500.0), "12.5 K");
        assert_eq!(fmt_tokens(999.0), "999");
        assert_eq!(fmt_tokens(0.0), "0");
    }

    #[test]
    fn cost_groups_thousands_and_marks_estimates() {
        assert_eq!(fmt_cost(912.16, 0.0).as_deref(), Some("$912.16"));
        assert_eq!(fmt_cost(1234567.891, 0.0).as_deref(), Some("$1,234,567.89"));
        assert_eq!(fmt_cost(0.0, 38.1).as_deref(), Some("≈ $38.10"));
        assert_eq!(fmt_cost(10.0, 0.5).as_deref(), Some("$10.50"));
        assert_eq!(fmt_cost(0.0, 0.0), None);
    }
}
