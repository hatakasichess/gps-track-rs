//! Distances and directions on the Earth.

use std::f64::consts::PI;

/// A place in WGS84 degrees.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub lat: f64,
    pub lon: f64,
}

/// Mean radius of the Earth used by the app, in metres.
const EARTH_RADIUS_M: f64 = 6_371_000.0;

/// Metres in one degree of latitude, as rounded by the app.
pub(crate) const METERS_PER_DEGREE: f64 = 111_320.0;

/// Degrees to radians. Not `f64::to_radians`: that may differ from the original in the last bits.
pub(crate) fn to_rad(deg: f64) -> f64 {
    deg * PI / 180.0
}

/// Great-circle distance between two points, in metres.
///
/// Original: `haversineMeters` in `ts/vendor/alatoo-guard/src/utils/geo.ts`.
pub fn haversine_meters(a: Point, b: Point) -> f64 {
    let d_lat = to_rad(b.lat - a.lat);
    let d_lon = to_rad(b.lon - a.lon);
    // The order of operations follows the original, so that the results agree to the last bits.
    let h = (d_lat / 2.0).sin() * (d_lat / 2.0).sin()
        + to_rad(a.lat).cos() * to_rad(b.lat).cos() * (d_lon / 2.0).sin() * (d_lon / 2.0).sin();
    let angle = 2.0 * h.sqrt().atan2((1.0 - h).sqrt());
    EARTH_RADIUS_M * angle
}

/// Initial compass bearing from `from` to `to`, in degrees: 0 is north, 90 is east.
///
/// Original: `calculateBearing`.
pub fn bearing_degrees(from: Point, to: Point) -> f64 {
    let phi1 = to_rad(from.lat);
    let phi2 = to_rad(to.lat);
    let d_lambda = to_rad(to.lon - from.lon);
    let y = d_lambda.sin() * phi2.cos();
    let x = phi1.cos() * phi2.sin() - phi1.sin() * phi2.cos() * d_lambda.cos();
    (y.atan2(x) * 180.0 / PI + 360.0) % 360.0
}

/// The point of a track nearest to the user.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Nearest {
    /// Infinity for an empty track.
    pub distance_m: f64,
    /// The user's own place for an empty track.
    pub point: Point,
}

/// Shortest distance from `point` to a track, on a flat projection around `point`.
///
/// Original: `distanceToPolylineMeters`.
pub fn nearest_on_track(point: Point, track: &[Point]) -> Nearest {
    let Some(&first) = track.first() else {
        return Nearest {
            distance_m: f64::INFINITY,
            point,
        };
    };

    let m_per_deg_lon = METERS_PER_DEGREE * to_rad(point.lat).cos();
    let to_xy = |p: Point| {
        (
            (p.lon - point.lon) * m_per_deg_lon,
            (p.lat - point.lat) * METERS_PER_DEGREE,
        )
    };

    // A track of one point has no segments, so the first point stays the nearest one.
    let mut min_dist_sq = f64::INFINITY;
    let mut nearest = first;
    for segment in track.windows(2) {
        let (a, b) = (segment[0], segment[1]);
        let (ax, ay) = to_xy(a);
        let (bx, by) = to_xy(b);
        let (dx, dy) = (bx - ax, by - ay);
        let t = segment_fraction(-ax * dx - ay * dy, dx * dx + dy * dy);
        let (x, y) = (ax + t * dx, ay + t * dy);
        let dist_sq = x * x + y * y;
        if dist_sq < min_dist_sq {
            min_dist_sq = dist_sq;
            nearest = Point {
                lat: a.lat + t * (b.lat - a.lat),
                lon: a.lon + t * (b.lon - a.lon),
            };
        }
    }
    Nearest {
        distance_m: haversine_meters(point, nearest),
        point: nearest,
    }
}

/// How far along a segment the nearest point lies, from 0 to 1. A repeated GPS fix gives a segment of
/// zero length; its start is used.
pub(crate) fn segment_fraction(projection: f64, length_sq: f64) -> f64 {
    if length_sq > 0.0 {
        (projection / length_sq).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Expected distances were printed by the TypeScript original.
    fn assert_close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-6,
            "got {actual}, expected {expected}"
        );
    }

    const BISHKEK: Point = Point {
        lat: 42.87,
        lon: 74.59,
    };
    const KARAKOL: Point = Point {
        lat: 42.49,
        lon: 78.39,
    };

    #[test]
    fn haversine_same_point_is_zero() {
        assert_eq!(haversine_meters(BISHKEK, BISHKEK), 0.0);
    }

    #[test]
    fn haversine_one_degree_of_latitude() {
        let a = Point {
            lat: 42.0,
            lon: 74.0,
        };
        let b = Point {
            lat: 43.0,
            lon: 74.0,
        };
        assert_close(haversine_meters(a, b), 111_194.92664455874);
    }

    #[test]
    fn haversine_short_step_along_a_parallel() {
        let a = Point {
            lat: 42.56,
            lon: 74.48,
        };
        let b = Point {
            lat: 42.56,
            lon: 74.49,
        };
        assert_close(haversine_meters(a, b), 819.0278661103563);
    }

    #[test]
    fn haversine_bishkek_to_karakol_both_ways() {
        assert_close(haversine_meters(BISHKEK, KARAKOL), 313_464.0787300076);
        assert_close(haversine_meters(KARAKOL, BISHKEK), 313_464.0787300076);
    }

    #[test]
    fn haversine_half_way_round_the_earth() {
        let a = Point { lat: 0.0, lon: 0.0 };
        let b = Point {
            lat: 0.0,
            lon: 180.0,
        };
        assert_close(haversine_meters(a, b), 20_015_086.79602057);
    }

    #[test]
    fn bearing_bishkek_to_karakol_both_ways() {
        assert_close(bearing_degrees(BISHKEK, KARAKOL), 96.45509978170003);
        assert_close(bearing_degrees(KARAKOL, BISHKEK), 279.03165609753364);
    }

    #[test]
    fn nearest_is_inside_a_segment_or_at_the_end() {
        let track = [74.48, 74.49, 74.5].map(|lon| Point { lat: 42.56, lon });
        let user = |lon| Point { lat: 42.5601, lon };

        let inside = nearest_on_track(user(74.4933), &track);
        assert_close(inside.distance_m, 11.119492664034915);
        assert_close(inside.point.lon, 74.4933);

        let past_the_end = nearest_on_track(user(74.6), &track);
        assert_close(past_the_end.distance_m, 8_190.279175332793);
        assert_eq!(past_the_end.point, track[2]);
    }

    #[test]
    fn nearest_on_a_track_without_segments() {
        assert_eq!(nearest_on_track(BISHKEK, &[]).distance_m, f64::INFINITY);
        assert_eq!(nearest_on_track(BISHKEK, &[]).point, BISHKEK);
        assert_eq!(nearest_on_track(BISHKEK, &[KARAKOL]).point, KARAKOL);
        // The same fix twice: a segment of zero length.
        assert_eq!(
            nearest_on_track(BISHKEK, &[KARAKOL, KARAKOL]).point,
            KARAKOL
        );
    }
}
