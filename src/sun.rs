//! Sunset and the moment to turn back.

use std::f64::consts::PI;

const MS_PER_DAY: i64 = 86_400_000;
/// Warn this long before the moment to turn back.
pub const TURN_BACK_WARNING_MS: f64 = 30.0 * 60.0 * 1000.0;
/// Margin before sunset: in the mountains it gets dark earlier.
pub const SUNSET_BUFFER_MS: f64 = 30.0 * 60.0 * 1000.0;

/// Sunset on the UTC day that contains `day_ms`, in milliseconds since 1970, by the NOAA formulas.
/// `None` on polar day and polar night, and for coordinates that are not finite.
///
/// Original: `computeSunsetMs`.
pub fn sunset_ms(lat: f64, lon: f64, day_ms: i64) -> Option<f64> {
    let rad = PI / 180.0;
    let day = day_ms.div_euclid(MS_PER_DAY);
    let gamma = 2.0 * PI / 365.0 * (day_of_year(day) - 1) as f64;
    let eq_time = 229.18
        * (0.000075 + 0.001868 * gamma.cos()
            - 0.032077 * gamma.sin()
            - 0.014615 * (2.0 * gamma).cos()
            - 0.040849 * (2.0 * gamma).sin());
    let decl = 0.006918 - 0.399912 * gamma.cos() + 0.070257 * gamma.sin()
        - 0.006758 * (2.0 * gamma).cos()
        + 0.000907 * (2.0 * gamma).sin()
        - 0.002697 * (3.0 * gamma).cos()
        + 0.00148 * (3.0 * gamma).sin();
    let cos_ha =
        (90.833 * rad).cos() / ((lat * rad).cos() * decl.cos()) - (lat * rad).tan() * decl.tan();
    if !(-1.0..=1.0).contains(&cos_ha) {
        return None;
    }
    let ha = cos_ha.acos() / rad;
    let minutes_utc = 720.0 - 4.0 * (lon - ha) - eq_time;
    Some((day * MS_PER_DAY) as f64 + minutes_utc * 60_000.0)
}

/// 1 for 1 January. `day` counts from 1 January 1970.
fn day_of_year(day: i64) -> i64 {
    // 400 Gregorian years have 146,097 days, so this guess is at most one year off.
    let mut year = 1970 + (day * 400).div_euclid(146_097);
    if first_day(year) > day {
        year -= 1;
    } else if first_day(year + 1) <= day {
        year += 1;
    }
    day - first_day(year) + 1
}

/// 1 January of `year`, in days since 1 January 1970.
fn first_day(year: i64) -> i64 {
    let leap_days = |y: i64| y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400);
    365 * (year - 1970) + leap_days(year - 1) - leap_days(1969)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnBackLevel {
    Ok,
    Soon,
    Now,
}

/// Compares the time with the latest moment to turn back and be down before dark. Returns that moment too.
///
/// Original: `turnBackStatus`.
pub fn turn_back_status(sunset_ms: f64, return_hours: f64, now_ms: f64) -> (TurnBackLevel, f64) {
    let turn_back_at_ms = sunset_ms - SUNSET_BUFFER_MS - return_hours * 3600.0 * 1000.0;
    let level = if now_ms >= turn_back_at_ms {
        TurnBackLevel::Now
    } else if now_ms >= turn_back_at_ms - TURN_BACK_WARNING_MS {
        TurnBackLevel::Soon
    } else {
        TurnBackLevel::Ok
    };
    (level, turn_back_at_ms)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn day_of_year_around_leap_days() {
        assert_eq!(day_of_year(0), 1); // 1970-01-01
        assert_eq!(day_of_year(-1), 365); // 1969-12-31
        assert_eq!(day_of_year(19_782), 60); // 2024-02-29
        assert_eq!(day_of_year(20_088), 366); // 2024-12-31
        assert_eq!(day_of_year(20_089), 1); // 2025-01-01
        assert_eq!(day_of_year(47_846), 365); // 2100-12-31: not a leap year
        assert_eq!(day_of_year(47_847), 1); // 2101-01-01
    }

    #[test]
    fn sunset_in_bishkek_matches_the_original() {
        for (day_ms, expected) in [
            (1_782_021_600_000, 1_782_053_004_040.91), // 2026-06-21
            (1_797_832_800_000, 1_797_852_601_113.36), // 2026-12-21
            (1_709_251_199_999, 1_709_210_978_422.25), // the last millisecond of 2024-02-29
            (-86_400_000, -44_639_560.46),             // 1969-12-31
            (4_133_894_400_000, 4_133_936_160_439.54), // 2100-12-31
        ] {
            let got = sunset_ms(42.87, 74.59, day_ms).unwrap();
            assert!((got - expected).abs() < 0.01, "{day_ms}: {got}");
        }
    }

    #[test]
    fn no_sunset_on_polar_day() {
        assert_eq!(sunset_ms(80.0, 20.0, 1_781_999_999_999), None);
    }

    #[test]
    fn levels_change_exactly_at_the_limits() {
        let sunset = 1_782_918_000_000.0;
        let at = sunset - SUNSET_BUFFER_MS - 2.0 * 3_600_000.0;
        let level = |now| turn_back_status(sunset, 2.0, now).0;
        assert_eq!(level(at), TurnBackLevel::Now);
        assert_eq!(level(at - 1.0), TurnBackLevel::Soon);
        assert_eq!(level(at - TURN_BACK_WARNING_MS), TurnBackLevel::Soon);
        assert_eq!(level(at - TURN_BACK_WARNING_MS - 1.0), TurnBackLevel::Ok);
        assert_eq!(turn_back_status(sunset, 2.0, 0.0).1, at);
    }
}
