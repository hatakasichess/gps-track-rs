//! Alarm for leaving the trail.

/// At most this much of the reported GPS error is forgiven.
const MAX_ACCURACY_CREDIT_M: f64 = 50.0;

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

#[cfg(test)]
mod tests {
    use super::*;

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
}
