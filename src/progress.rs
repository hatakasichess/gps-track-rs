//! Progress along a track, the way back and the distance walked.

use crate::geo::{Point, haversine_meters};

/// Start and finish closer than this make a loop.
const LOOP_GAP_M: f64 = 300.0;

/// The track ends within 300 m of its start: a real loop or a recorded out-and-back hike.
///
/// Original: `isLoopTrack`.
pub fn is_loop_track(track: &[Point]) -> bool {
    match track {
        [first, _, .., last] => haversine_meters(*first, *last) < LOOP_GAP_M,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(lat: f64, lon: f64) -> Point {
        Point { lat, lon }
    }

    fn line() -> Vec<Point> {
        vec![p(42.56, 74.48), p(42.56, 74.49), p(42.56, 74.5)]
    }

    #[test]
    fn loop_needs_three_points_and_close_ends() {
        let mut track = line();
        assert!(!is_loop_track(&track));
        track.push(p(42.5601, 74.4801));
        assert!(is_loop_track(&track));
        assert!(!is_loop_track(&[p(42.0, 74.0), p(42.0, 74.0)]));
        assert!(!is_loop_track(&[]));
    }
}
