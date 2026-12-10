//! The numbers behind the rail's meters, bars and sparklines (ported from
//! Gentleman Terminal's `lib/meter.ts` and `lib/usage.ts`): which cells of a
//! bar are lit and in which color of the green → red ramp, how wide a
//! ranking bar is, and how tall each bar of a sparkline stands. The app only
//! paints what these return.

/// One cell of a block meter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub on: bool,
    /// Ramp color of the cell's position along the bar.
    pub rgb: [u8; 3],
}

/// Ramp color at `pos` (0 = start of the bar, 1 = end); out-of-range or
/// non-finite positions are clamped.
/// Ramp stops: position along the bar and color.
const STOPS: [(f64, [f64; 3]); 5] = [
    (0.0, [95.0, 208.0, 104.0]),
    (0.4, [200.0, 216.0, 74.0]),
    (0.65, [242.0, 184.0, 75.0]),
    (0.85, [255.0, 138.0, 61.0]),
    (1.0, [240.0, 80.0, 74.0]),
];

pub fn ramp_rgb(pos: f64) -> [u8; 3] {
    let p = if pos.is_finite() {
        pos.clamp(0.0, 1.0)
    } else {
        0.0
    };
    for pair in STOPS.windows(2) {
        let ((a, ca), (b, cb)) = (pair[0], pair[1]);
        if p <= b {
            let t = (p - a) / (b - a);
            return std::array::from_fn(|k| (ca[k] + (cb[k] - ca[k]) * t).round() as u8);
        }
    }
    [240, 80, 74]
}

/// Color of a reading expressed in percent (the number next to a bar).
pub fn level_rgb(percent: f64) -> [u8; 3] {
    ramp_rgb(percent.clamp(0.0, 100.0) / 100.0)
}

/// `cells` cells with the first `round(percent / 100 * cells)` lit; with
/// `min_one` a positive percent always lights at least one.
pub fn meter_cells(percent: f64, cells: usize, min_one: bool) -> Vec<Cell> {
    let pct = if percent.is_finite() {
        percent.clamp(0.0, 100.0)
    } else {
        0.0
    };
    let mut filled = (pct / 100.0 * cells as f64).round() as usize;
    if min_one && pct > 0.0 && filled == 0 {
        filled = 1;
    }
    (0..cells)
        .map(|i| Cell {
            on: i < filled,
            rgb: ramp_rgb(if cells <= 1 {
                0.0
            } else {
                i as f64 / (cells - 1) as f64
            }),
        })
        .collect()
}

/// Width (percent) of a ranking bar for `value` against the largest one:
/// zero when there is nothing, never under 3 so a small value stays visible.
pub fn bar_pct(value: f64, max: f64) -> u32 {
    if value > 0.0 && max > 0.0 {
        ((value / max * 100.0).round() as u32).clamp(3, 100)
    } else {
        0
    }
}

/// One bar of a sparkline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spark {
    /// Height in percent of the sparkline, never under 6.
    pub height: u32,
    /// This bar is the highest (ties included).
    pub peak: bool,
}

/// Bars for `values`, scaled to the largest.
pub fn spark_bars(values: &[f64]) -> Vec<Spark> {
    let max = values.iter().copied().fold(0.0_f64, f64::max);
    values
        .iter()
        .map(|v| Spark {
            height: if max > 0.0 {
                ((v / max * 100.0).round() as u32).max(6)
            } else {
                6
            },
            peak: max > 0.0 && *v == max,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ramp_runs_green_to_red_through_its_stops() {
        assert_eq!(ramp_rgb(0.0), [95, 208, 104]);
        assert_eq!(ramp_rgb(0.4), [200, 216, 74]);
        assert_eq!(ramp_rgb(0.65), [242, 184, 75]);
        assert_eq!(ramp_rgb(0.85), [255, 138, 61]);
        assert_eq!(ramp_rgb(1.0), [240, 80, 74]);
        // Halfway between the first two stops.
        assert_eq!(ramp_rgb(0.2), [148, 212, 89]);
    }

    #[test]
    fn ramp_clamps_and_survives_garbage() {
        assert_eq!(ramp_rgb(-3.0), ramp_rgb(0.0));
        assert_eq!(ramp_rgb(9.0), ramp_rgb(1.0));
        assert_eq!(ramp_rgb(f64::NAN), ramp_rgb(0.0));
    }

    #[test]
    fn level_color_follows_the_percent() {
        assert_eq!(level_rgb(0.0), ramp_rgb(0.0));
        assert_eq!(level_rgb(85.0), ramp_rgb(0.85));
        assert_eq!(level_rgb(250.0), ramp_rgb(1.0));
    }

    #[test]
    fn meter_lights_the_rounded_share_of_cells() {
        let lit = |p, n, m| meter_cells(p, n, m).iter().filter(|c| c.on).count();
        assert_eq!(lit(50.0, 8, false), 4);
        assert_eq!(lit(100.0, 8, false), 8);
        assert_eq!(lit(0.0, 8, false), 0);
        assert_eq!(lit(94.0, 8, false), 8); // 7.52 rounds up
        assert_eq!(lit(150.0, 8, false), 8);
        assert_eq!(lit(f64::NAN, 8, false), 0);
        // A small positive value is invisible unless `min_one` says otherwise.
        assert_eq!(lit(3.0, 8, false), 0);
        assert_eq!(lit(3.0, 8, true), 1);
        assert_eq!(lit(0.0, 8, true), 0);
    }

    #[test]
    fn meter_cells_carry_the_ramp_of_their_position() {
        let cells = meter_cells(50.0, 5, false);
        assert_eq!(cells.len(), 5);
        assert_eq!(cells[0].rgb, ramp_rgb(0.0));
        assert_eq!(cells[2].rgb, ramp_rgb(0.5));
        assert_eq!(cells[4].rgb, ramp_rgb(1.0));
        assert!(cells[2].on && !cells[3].on);
        // One cell is its own start; none at all is empty.
        assert_eq!(meter_cells(100.0, 1, false)[0].rgb, ramp_rgb(0.0));
        assert!(meter_cells(100.0, 0, false).is_empty());
    }

    #[test]
    fn ranking_bars_never_vanish_nor_overflow() {
        assert_eq!(bar_pct(50.0, 100.0), 50);
        assert_eq!(bar_pct(100.0, 100.0), 100);
        assert_eq!(bar_pct(1.0, 1000.0), 3);
        assert_eq!(bar_pct(0.0, 100.0), 0);
        assert_eq!(bar_pct(5.0, 0.0), 0);
    }

    #[test]
    fn sparkline_scales_to_the_peak_with_a_floor() {
        let bars = spark_bars(&[2.0, 10.0, 0.0, 10.0]);
        assert_eq!(
            bars,
            vec![
                Spark {
                    height: 20,
                    peak: false
                },
                Spark {
                    height: 100,
                    peak: true
                },
                Spark {
                    height: 6,
                    peak: false
                },
                Spark {
                    height: 100,
                    peak: true
                },
            ]
        );
        assert!(spark_bars(&[]).is_empty());
        // All zero: nothing is "the peak" of a flat line of nothing.
        assert_eq!(
            spark_bars(&[0.0, 0.0]),
            vec![
                Spark {
                    height: 6,
                    peak: false
                };
                2
            ]
        );
    }
}
