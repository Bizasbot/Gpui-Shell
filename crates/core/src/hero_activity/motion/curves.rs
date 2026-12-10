//! The shapes the parts move along. Everything takes a `phase` in `0..1`
//! (one loop) and returns scene units or a `0..1` amount.

/// Smooth start and end between 0 and 1.
pub fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// `t` as a fraction of one loop of `period_s`, offset by `delay_s`.
pub fn phase(t_s: f32, period_s: f32, delay_s: f32) -> f32 {
    ((t_s - delay_s) / period_s).rem_euclid(1.)
}

/// A value that rises and falls once per loop: 0 → 1 → 0, eased.
pub fn breathe(phase: f32) -> f32 {
    0.5 - 0.5 * (phase * std::f32::consts::TAU).cos()
}

/// CSS-style keyframes: `(percent, value)` pairs, eased between neighbours.
pub fn keyframes(phase: f32, frames: &[(f32, f32)]) -> f32 {
    let pct = phase.rem_euclid(1.) * 100.;
    let Some(first) = frames.first() else {
        return 0.;
    };
    if pct <= first.0 {
        return first.1;
    }
    for pair in frames.windows(2) {
        let ((p0, v0), (p1, v1)) = (pair[0], pair[1]);
        if pct <= p1 {
            let k = if p1 > p0 { (pct - p0) / (p1 - p0) } else { 1. };
            return v0 + (v1 - v0) * smooth(k);
        }
    }
    frames.last().map_or(0., |f| f.1)
}

/// A pulse that is 1 at `at` and falls to 0 over `len` (both in the same unit).
pub fn decay(now: f32, at: f32, len: f32) -> f32 {
    let k = (now - at) / len;
    if (0. ..1.).contains(&k) {
        1. - smooth(k)
    } else {
        0.
    }
}

/// Linear blend.
pub fn lerp(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

/// The index of `value` among `steps` evenly spaced stops in `0..=max`.
pub fn step_of(value: f32, max: f32, steps: usize) -> usize {
    if steps < 2 || max <= 0. {
        return 0;
    }
    let k = (value / max).clamp(0., 1.);
    ((k * (steps - 1) as f32).round() as usize).min(steps - 1)
}

/// The index of the stop in `stops` closest to `value`.
pub fn nearest(value: f32, stops: &[f32]) -> usize {
    stops
        .iter()
        .enumerate()
        .min_by(|a, b| (a.1 - value).abs().total_cmp(&(b.1 - value).abs()))
        .map_or(0, |(i, _)| i)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyframes_hit_their_stops_and_ease_between() {
        let f = [(0., 0.), (50., 10.), (100., 0.)];
        assert_eq!(keyframes(0., &f), 0.);
        assert_eq!(keyframes(0.5, &f), 10.);
        assert_eq!(keyframes(1., &f), 0.);
        let quarter = keyframes(0.25, &f);
        assert!((quarter - 5.).abs() < 1e-3, "{quarter}");
        assert_eq!(keyframes(1.5, &f), 10.);
    }

    #[test]
    fn phase_wraps_and_honours_the_delay() {
        assert!((phase(4.5, 9., 0.) - 0.5).abs() < 1e-6);
        assert!((phase(1., 9., 2.) - 8. / 9.).abs() < 1e-6);
        assert_eq!(phase(9., 9., 0.), 0.);
    }

    #[test]
    fn breathe_is_a_round_trip() {
        assert!(breathe(0.).abs() < 1e-6 && (breathe(0.5) - 1.).abs() < 1e-6);
        assert!((breathe(0.25) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn decay_is_one_at_the_start_and_gone_after_its_length() {
        assert_eq!(decay(1., 1., 2.), 1.);
        assert!(decay(2., 1., 2.) < 1. && decay(2., 1., 2.) > 0.);
        assert_eq!(decay(3., 1., 2.), 0.);
        assert_eq!(decay(0., 1., 2.), 0.);
    }

    #[test]
    fn nearest_picks_the_closest_stop() {
        assert_eq!(nearest(-14., &[-16., -8., 0., 7.]), 0);
        assert_eq!(nearest(3., &[-16., -8., 0., 7.]), 2);
        assert_eq!(nearest(5., &[-16., -8., 0., 7.]), 3);
        assert_eq!(nearest(1., &[]), 0);
    }

    #[test]
    fn steps_pick_the_nearest_stop() {
        assert_eq!(step_of(0., 40., 4), 0);
        assert_eq!(step_of(40., 40., 4), 3);
        assert_eq!(step_of(14., 40., 4), 1);
        assert_eq!(step_of(99., 40., 4), 3);
        assert_eq!(step_of(5., 0., 4), 0);
    }
}
