//! Progress along a track, the way back and the distance walked.

use crate::geo::{
    METERS_PER_DEGREE, Point, haversine_meters, nearest_on_track, segment_fraction, to_rad,
};

/// Two passes of the same trail differ by GPS error; different trails lie further apart than this.
const SAME_TRAIL_M: f64 = 40.0;
/// Start and finish closer than this make a loop.
const LOOP_GAP_M: f64 = 300.0;
/// Altitude changes smaller than this are GPS noise.
const CLIMB_NOISE_M: f64 = 5.0;

/// Where on the track the user is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackProgress {
    /// Metres from the start of the track to the point nearest to the user.
    pub along_m: f64,
    /// The same place on the last pass of the track. `None` for a track of fewer than two points.
    pub last_pass_m: Option<f64>,
    pub total_m: f64,
    /// Straight-line distance from the user to the track.
    pub offset_m: f64,
}

/// A track with its distances already summed up, for asking about many positions.
///
/// The original sums up the whole track on every call. The results are the same.
#[derive(Debug, Clone)]
pub struct MeasuredTrack<'a> {
    points: &'a [Point],
    /// Metres from the start to each point.
    cumulative: Vec<f64>,
}

/// Finds the user on the track. For many positions on one track use [`MeasuredTrack`].
///
/// Original: `trackProgress`.
pub fn track_progress(point: Point, track: &[Point]) -> TrackProgress {
    MeasuredTrack::new(track).progress(point)
}

impl<'a> MeasuredTrack<'a> {
    pub fn new(points: &'a [Point]) -> Self {
        let mut total_m = 0.0;
        let mut cumulative = Vec::with_capacity(points.len());
        cumulative.push(total_m);
        for segment in points.windows(2) {
            total_m += haversine_meters(segment[0], segment[1]);
            cumulative.push(total_m);
        }
        Self { points, cumulative }
    }

    /// Finds the user on the track.
    ///
    /// On a track that comes back over the same points both passes are equally near, and the last bit of
    /// a cosine decides which one `along_m` refers to. PLAN.md calls these knife-edge cases.
    pub fn progress(&self, point: Point) -> TrackProgress {
        let Self {
            points: track,
            cumulative,
        } = self;
        if track.len() < 2 {
            return TrackProgress {
                along_m: 0.0,
                last_pass_m: None,
                total_m: 0.0,
                offset_m: nearest_on_track(point, track).distance_m,
            };
        }

        // Not the same grouping as in `nearest_on_track`: the two originals differ in this too.
        let cos_lat = to_rad(point.lat).cos();
        let to_xy = |p: Point| {
            (
                (p.lon - point.lon) * METERS_PER_DEGREE * cos_lat,
                (p.lat - point.lat) * METERS_PER_DEGREE,
            )
        };

        let mut best_dist_sq = f64::INFINITY;
        let mut best_index = 0;
        let mut best_t = 0.0;
        for (i, segment) in track.windows(2).enumerate() {
            let (ax, ay) = to_xy(segment[0]);
            let (bx, by) = to_xy(segment[1]);
            let (dx, dy) = (bx - ax, by - ay);
            let t = segment_fraction(-ax * dx - ay * dy, dx * dx + dy * dy);
            let (x, y) = (ax + t * dx, ay + t * dy);
            let dist_sq = x * x + y * y;
            if dist_sq < best_dist_sq {
                (best_dist_sq, best_index, best_t) = (dist_sq, i, t);
            }
        }
        let at = |i: usize, t: f64| cumulative[i] + (cumulative[i + 1] - cumulative[i]) * t;
        let along_m = at(best_index, best_t);

        // Other passes are looked for around the nearest point of the track, not around the user: someone
        // standing between the two sides of a loop is still on one side only.
        let (a, b) = (track[best_index], track[best_index + 1]);
        let (here_x, here_y) = to_xy(Point {
            lat: a.lat + (b.lat - a.lat) * best_t,
            lon: a.lon + (b.lon - a.lon) * best_t,
        });
        let mut last_pass_m = along_m;
        let mut pass_dist = f64::INFINITY; // closest approach within the current pass
        for (i, segment) in track.windows(2).enumerate().skip(best_index + 1) {
            let (ax, ay) = to_xy(segment[0]);
            let (bx, by) = to_xy(segment[1]);
            let (dx, dy) = (bx - ax, by - ay);
            let t = segment_fraction((here_x - ax) * dx + (here_y - ay) * dy, dx * dx + dy * dy);
            let dist = (ax + t * dx - here_x).hypot(ay + t * dy - here_y);
            if dist > SAME_TRAIL_M {
                pass_dist = f64::INFINITY;
            } else if dist < pass_dist {
                pass_dist = dist;
                last_pass_m = at(i, t);
            }
        }

        TrackProgress {
            along_m,
            last_pass_m: Some(last_pass_m),
            total_m: cumulative[track.len() - 1],
            offset_m: best_dist_sq.sqrt(),
        }
    }
}

/// The track ends within 300 m of its start: a real loop or a recorded out-and-back hike.
///
/// Original: `isLoopTrack`.
pub fn is_loop_track(track: &[Point]) -> bool {
    match track {
        [first, _, .., last] => haversine_meters(*first, *last) < LOOP_GAP_M,
        _ => false,
    }
}

/// Hours needed to get back to the start of the route.
///
/// One way: up to 45% of the route time, by how far along the track the user is. Loop: the rest of the
/// loop, counted from the last time the track passes here.
///
/// Original: `estimateReturnHours`.
pub fn estimate_return_hours(progress: &TrackProgress, estimated_hours: f64, is_loop: bool) -> f64 {
    if progress.total_m <= 0.0 {
        return 0.0;
    }
    let along_m = if is_loop {
        progress.last_pass_m.unwrap_or(progress.along_m)
    } else {
        progress.along_m
    };
    let fraction = (along_m / progress.total_m).clamp(0.0, 1.0);
    let hours = if is_loop {
        (1.0 - fraction) * estimated_hours
    } else {
        fraction * (estimated_hours * 0.45).max(1.5)
    };
    // Getting back onto the track from where the user is: about 3 km/h on rough ground.
    hours + progress.offset_m / 3000.0
}

/// Hours to the finish or the summit.
///
/// Original: `estimateHoursToFinish`.
pub fn estimate_hours_to_finish(
    progress: &TrackProgress,
    estimated_hours: f64,
    is_loop: bool,
) -> f64 {
    if progress.total_m <= 0.0 {
        return 0.0;
    }
    let remaining = (1.0 - progress.along_m / progress.total_m).clamp(0.0, 1.0);
    let hours = if is_loop {
        estimated_hours
    } else {
        estimated_hours * 0.55
    };
    remaining * hours
}

/// A recorded point; many devices leave out the altitude.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Breadcrumb {
    pub point: Point,
    pub altitude_m: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WalkSummary {
    pub distance_m: f64,
    /// Whole metres.
    pub climb_m: f64,
}

/// Distance walked and climb; altitude changes under 5 m are ignored.
///
/// Original: `summarizeBreadcrumbs`.
pub fn summarize_breadcrumbs(crumbs: &[Breadcrumb]) -> WalkSummary {
    let mut distance_m = 0.0;
    for pair in crumbs.windows(2) {
        distance_m += haversine_meters(pair[0].point, pair[1].point);
    }

    let mut climb_m = 0.0;
    let mut altitudes = crumbs
        .iter()
        .filter_map(|c| c.altitude_m)
        .filter(|a| a.is_finite());
    if let Some(mut reference) = altitudes.next() {
        for altitude in altitudes {
            if altitude - reference >= CLIMB_NOISE_M {
                climb_m += altitude - reference;
                reference = altitude;
            } else if reference - altitude >= CLIMB_NOISE_M {
                reference = altitude;
            }
        }
    }
    WalkSummary {
        distance_m,
        climb_m: climb_m.round(),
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

    fn progress(along_m: f64, last_pass_m: Option<f64>) -> TrackProgress {
        TrackProgress {
            along_m,
            last_pass_m,
            total_m: 4000.0,
            offset_m: 0.0,
        }
    }

    #[test]
    fn progress_matches_the_original() {
        let got = track_progress(p(42.5601, 74.4933), &line());
        assert!((got.along_m - 1_089.3070619278446).abs() < 1e-6, "{got:?}");
        assert!((got.total_m - 1_638.0557322218765).abs() < 1e-6, "{got:?}");
        assert!((got.offset_m - 11.131999999578568).abs() < 1e-6, "{got:?}");
    }

    #[test]
    fn progress_on_a_track_without_segments() {
        let empty = track_progress(p(42.0, 74.0), &[]);
        assert_eq!((empty.total_m, empty.last_pass_m), (0.0, None));
        assert_eq!(empty.offset_m, f64::INFINITY);
        let one = track_progress(p(42.0, 74.0), &[p(43.0, 74.0)]);
        assert!((one.offset_m - 111_194.92664455874).abs() < 1e-6);
    }

    #[test]
    fn a_measured_track_answers_many_positions() {
        let track = line();
        let measured = MeasuredTrack::new(&track);
        for lon in [74.47, 74.4833, 74.49, 74.51] {
            let user = p(42.5601, lon);
            assert_eq!(measured.progress(user), track_progress(user, &track));
        }
    }

    #[test]
    fn last_pass_is_on_the_way_down() {
        // Up and down the same meridian, the way down 11 m aside; the user is on the way up.
        let up = (0..=60).map(|i| p(42.5 + f64::from(i) * 0.0005, 74.5));
        let down = (0..60)
            .rev()
            .map(|i| p(42.5 + f64::from(i) * 0.0005, 74.5 + 0.000134));
        let track: Vec<Point> = up.chain(down).collect();
        let got = track_progress(p(42.51, 74.49999), &track);
        assert!((got.along_m - 1112.0).abs() < 5.0, "{got:?}");
        let left = got.total_m - got.last_pass_m.unwrap();
        assert!((left - 1112.0).abs() < 5.0, "{got:?}");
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

    #[test]
    fn return_time() {
        let one_point = track_progress(p(42.0, 74.0), &[p(43.0, 74.0)]);
        assert_eq!(estimate_return_hours(&one_point, 5.0, false), 0.0);
        assert_eq!(
            estimate_return_hours(&progress(4000.0, None), 5.0, false),
            2.25
        );
        assert_eq!(
            estimate_return_hours(&progress(1000.0, None), 4.0, true),
            3.0
        );
        assert_eq!(
            estimate_return_hours(&progress(1000.0, Some(3000.0)), 4.0, true),
            1.0
        );
        // Short routes: never less than 1.5 h for the whole way down.
        assert_eq!(
            estimate_return_hours(&progress(4000.0, None), 1.0, false),
            1.5
        );
    }

    #[test]
    fn time_to_the_finish() {
        assert_eq!(
            estimate_hours_to_finish(&progress(1000.0, None), 4.0, true),
            3.0
        );
        assert_eq!(
            estimate_hours_to_finish(&progress(4000.0, None), 4.0, false),
            0.0
        );
    }

    #[test]
    fn climb_ignores_altitude_noise_and_missing_values() {
        let altitudes = [
            Some(2000.0),
            Some(2003.0),
            None,
            Some(f64::NAN),
            Some(1998.0),
            Some(2050.0),
        ];
        let crumbs: Vec<Breadcrumb> = altitudes
            .into_iter()
            .map(|altitude_m| Breadcrumb {
                point: p(42.56, 74.48),
                altitude_m,
            })
            .collect();
        let got = summarize_breadcrumbs(&crumbs);
        assert_eq!((got.distance_m, got.climb_m), (0.0, 50.0));
        assert_eq!(summarize_breadcrumbs(&[]).climb_m, 0.0);
    }
}
