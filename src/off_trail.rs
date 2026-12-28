//! Alarm for leaving the trail.

/// Further than this from the track (after subtracting GPS error) counts as off the trail.
pub const OFF_TRAIL_M: f64 = 100.0;
/// Must come back closer than this to count as back on the trail.
pub const BACK_ON_TRAIL_M: f64 = 60.0;
/// Further away than this the person is not on this route at all.
pub const MONITOR_RADIUS_M: f64 = 5000.0;
/// Repeat the alert while still off the trail.
pub const OFF_TRAIL_REPEAT_MS: f64 = 5.0 * 60.0 * 1000.0;
/// At most this much of the reported GPS error is forgiven.
const MAX_ACCURACY_CREDIT_M: f64 = 50.0;

/// What the alarm remembers between two GPS fixes. The default is "on the trail".
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct OffTrailState {
    pub off: bool,
    /// Fixes in a row beyond the limit; the alarm needs 2.
    pub strikes: u32,
    pub last_alert_at_ms: f64,
}

/// Distance from the track minus a part of the GPS error, never below 0.
///
/// A NaN stays NaN, as in the original. `f64::max` would turn it into 0, so it is not used here.
///
/// Original: `effectiveTrailDistance`.
pub fn effective_trail_distance(distance_m: f64, accuracy_m: Option<f64>) -> f64 {
    let credit = accuracy_m.unwrap_or(0.0).clamp(0.0, MAX_ACCURACY_CREDIT_M);
    let distance = distance_m - credit;
    if distance < 0.0 { 0.0 } else { distance }
}

impl OffTrailState {
    /// The state after a new GPS fix, and whether to warn the user now.
    ///
    /// Original: `nextOffTrailState`.
    #[must_use]
    pub fn next(self, distance_m: f64, accuracy_m: Option<f64>, now_ms: f64) -> (Self, bool) {
        if !distance_m.is_finite() || distance_m > MONITOR_RADIUS_M {
            return (Self::default(), false);
        }
        if self.off {
            if distance_m < BACK_ON_TRAIL_M {
                return (Self::default(), false);
            }
            if now_ms - self.last_alert_at_ms >= OFF_TRAIL_REPEAT_MS {
                let state = Self {
                    last_alert_at_ms: now_ms,
                    ..self
                };
                return (state, true);
            }
            return (self, false);
        }

        if effective_trail_distance(distance_m, accuracy_m) > OFF_TRAIL_M {
            let strikes = self.strikes + 1;
            if strikes >= 2 {
                let state = Self {
                    off: true,
                    strikes,
                    last_alert_at_ms: now_ms,
                };
                return (state, true);
            }
            return (Self { strikes, ..self }, false);
        }
        (Self { strikes: 0, ..self }, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Feeds fixes 1 s apart and returns the last state and the number of alerts.
    fn run(fixes: &[(f64, Option<f64>)]) -> (OffTrailState, u32) {
        let mut state = OffTrailState::default();
        let mut alerts = 0;
        for (i, &(distance, accuracy)) in fixes.iter().enumerate() {
            let (next, alert) = state.next(distance, accuracy, i as f64 * 1000.0);
            state = next;
            alerts += u32::from(alert);
        }
        (state, alerts)
    }

    #[test]
    fn needs_two_fixes_in_a_row() {
        assert_eq!(run(&[(180.0, Some(10.0))]).1, 0);
        assert_eq!(run(&[(180.0, Some(10.0)), (190.0, Some(10.0))]).1, 1);
        assert_eq!(run(&[(180.0, None), (20.0, None), (180.0, None)]).1, 0);
    }

    #[test]
    fn forgives_at_most_50_m_of_gps_error() {
        assert_eq!(run(&[(140.0, Some(45.0)); 5]).1, 0);
        assert_eq!(run(&[(160.0, Some(500.0)); 5]).1, 1);
    }

    #[test]
    fn gps_error_is_subtracted() {
        assert_eq!(effective_trail_distance(140.0, Some(45.0)), 95.0);
        assert_eq!(effective_trail_distance(140.0, Some(500.0)), 90.0);
        assert_eq!(effective_trail_distance(30.0, Some(45.0)), 0.0);
        assert_eq!(effective_trail_distance(30.0, Some(-5.0)), 30.0);
        assert_eq!(effective_trail_distance(30.0, None), 30.0);
    }

    #[test]
    fn nan_accuracy_stays_nan_as_in_the_original() {
        assert!(effective_trail_distance(500.0, Some(f64::NAN)).is_nan());
    }

    #[test]
    fn repeats_after_five_minutes() {
        let off = run(&[(200.0, None), (200.0, None)]).0; // alert at 1000 ms
        assert!(!off.next(200.0, None, 1000.0 + OFF_TRAIL_REPEAT_MS - 1.0).1);
        assert!(off.next(200.0, None, 1000.0 + OFF_TRAIL_REPEAT_MS).1);
    }

    #[test]
    fn is_cleared_only_below_60_m() {
        let off = run(&[(200.0, None), (200.0, None)]).0;
        assert!(off.next(60.0, None, 2000.0).0.off);
        assert!(!off.next(59.9, None, 2000.0).0.off);
    }

    #[test]
    fn ignores_people_far_from_the_route() {
        assert_eq!(run(&[(30_000.0, None); 3]), (OffTrailState::default(), 0));
        assert_eq!(run(&[(f64::INFINITY, None); 3]).1, 0);
    }
}
