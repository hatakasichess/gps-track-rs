//! Compares the Rust port with results written by the TypeScript original. The rules are in PLAN.md.
//!
//! `cargo test` uses the small committed file. The full run needs a generated one:
//!
//!   npm run cases -- --tracks 5000 --seed 1 --out data/cases.jsonl
//!   GPS_CASES=data/cases.jsonl cargo test --release --test differential -- --ignored --nocapture
//!
//! `GPS_REPORT=file.json` also saves the printed summary.

use std::collections::BTreeMap;
use std::env;
use std::fs::File;
use std::io::{BufRead, BufReader};

use gps_track::geo::{Point, bearing_degrees, nearest_on_track};
use gps_track::off_trail::{OffTrailState, effective_trail_distance};
use gps_track::progress::{
    Breadcrumb, MeasuredTrack, estimate_hours_to_finish, estimate_return_hours, is_loop_track,
    summarize_breadcrumbs, track_progress,
};
use gps_track::sun::{TurnBackLevel, sunset_ms, turn_back_status};
use serde_json::Value;

/// Field names of the case file with the Rust results. Flags are 0 or 1, a missing value is `None`.
type Fields<'a> = &'a [(&'static str, Option<f64>)];

/// A number of the case file. Values JSON cannot hold are strings: "NaN", "Infinity", "-Infinity".
fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Null => None,
        Value::Bool(flag) => Some(f64::from(u8::from(*flag))),
        Value::Number(n) => n.as_f64(),
        Value::String(text) => Some(text.parse().expect("a number written as text")),
        _ => panic!("not a number: {value}"),
    }
}

fn required(value: &Value) -> f64 {
    number(value).expect("a required number")
}

fn list(value: &Value) -> &[Value] {
    value.as_array().expect("a list")
}

fn flag(value: bool) -> Option<f64> {
    Some(f64::from(u8::from(value)))
}

/// The rule of `difference` in ts/src/compare.ts.
fn difference(field: &str, a: Option<f64>, b: Option<f64>) -> f64 {
    match (a, b) {
        (None, None) => 0.0,
        (Some(a), Some(b)) if a == b || (a.is_nan() && b.is_nan()) => 0.0,
        (Some(a), Some(b)) => {
            let d = (a - b).abs();
            let d = if field == "bearingDeg" {
                d.min(360.0 - d)
            } else {
                d
            };
            if d.is_nan() { f64::INFINITY } else { d }
        }
        _ => f64::INFINITY,
    }
}

#[derive(Default)]
struct Report {
    tolerance: BTreeMap<String, f64>,
    /// Compared results by kind of case.
    compared: BTreeMap<&'static str, usize>,
    /// Results that matched only a stored answer of a knife-edge case.
    used_alternative: usize,
    /// Cases for which the generator stored other answers.
    knife_edge: usize,
    max_difference: BTreeMap<&'static str, f64>,
    failures: usize,
    first_failures: Vec<String>,
}

impl Report {
    fn matches(&self, expected: &Value, actual: Fields) -> bool {
        let expected = expected.as_object().expect("an object");
        assert_eq!(expected.len(), actual.len(), "a field is not compared");
        actual.iter().all(|(name, value)| {
            let tolerance = self.tolerance.get(*name).copied().unwrap_or(0.0);
            difference(name, number(&expected[*name]), *value) <= tolerance
        })
    }

    /// `case` holds `expected` and, on a knife edge, `alternatives`.
    fn check(&mut self, kind: &'static str, label: &str, case: &Value, actual: Fields) {
        *self.compared.entry(kind).or_default() += 1;
        let alternatives = case.get("alternatives").map_or(&[][..], list);
        self.knife_edge += usize::from(!alternatives.is_empty());

        if self.matches(&case["expected"], actual) {
            for (name, value) in actual {
                let d = difference(name, number(&case["expected"][*name]), *value);
                let max = self.max_difference.entry(name).or_default();
                *max = max.max(d);
            }
        } else if alternatives.iter().any(|a| self.matches(a, actual)) {
            self.used_alternative += 1;
        } else {
            self.fail(format!(
                "{label}: expected {}, got {actual:?}",
                case["expected"]
            ));
        }
    }

    fn fail(&mut self, message: String) {
        self.failures += 1;
        if self.first_failures.len() < 5 {
            self.first_failures.push(message);
        }
    }

    fn track(&mut self, case: &Value) {
        let label = format!("track {} ({})", case["id"], case["shape"]);
        let track: Vec<Point> = list(&case["polyline"])
            .iter()
            .map(|p| Point {
                lat: required(&p[1]),
                lon: required(&p[0]),
            })
            .collect();
        let crumbs: Vec<Breadcrumb> = track
            .iter()
            .zip(list(&case["alt"]))
            .map(|(&point, altitude)| Breadcrumb {
                point,
                altitude_m: number(altitude),
            })
            .collect();

        let is_loop = is_loop_track(&track);
        let walk = summarize_breadcrumbs(&crumbs);
        self.check(
            "tracks",
            &label,
            case,
            &[
                ("isLoop", flag(is_loop)),
                ("distanceM", Some(walk.distance_m)),
                ("gainM", Some(walk.climb_m)),
            ],
        );

        let measured = MeasuredTrack::new(&track);
        for (i, query) in list(&case["queries"]).iter().enumerate() {
            let user = Point {
                lat: required(&query["lat"]),
                lon: required(&query["lon"]),
            };
            let hours = required(&query["estimatedHours"]);
            let nearest = nearest_on_track(user, &track);
            let progress = track_progress(user, &track);
            assert_eq!(measured.progress(user), progress, "{label}, position {i}");
            self.check(
                "positions",
                &format!("{label}, position {i}"),
                query,
                &[
                    ("nearestM", Some(nearest.distance_m)),
                    ("nearestLon", Some(nearest.point.lon)),
                    ("nearestLat", Some(nearest.point.lat)),
                    (
                        "bearingDeg",
                        track.first().map(|&start| bearing_degrees(user, start)),
                    ),
                    ("alongM", Some(progress.along_m)),
                    ("lastPassM", progress.last_pass_m),
                    ("totalM", Some(progress.total_m)),
                    ("offsetM", Some(progress.offset_m)),
                    (
                        "returnHours",
                        Some(estimate_return_hours(&progress, hours, is_loop)),
                    ),
                    (
                        "finishHours",
                        Some(estimate_hours_to_finish(&progress, hours, is_loop)),
                    ),
                ],
            );
        }
    }

    fn off_trail(&mut self, case: &Value) {
        let mut state = OffTrailState::default();
        let fixes = list(&case["fixes"]);
        let expected = list(&case["expected"]);
        assert_eq!(fixes.len(), expected.len());
        for (i, (fix, expected)) in fixes.iter().zip(expected).enumerate() {
            let distance = required(&fix["distanceM"]);
            let accuracy = number(&fix["accuracyM"]);
            let alert;
            (state, alert) = state.next(distance, accuracy, required(&fix["nowMs"]));
            self.check(
                "offTrailFixes",
                &format!("off-trail case {}, fix {i}", case["id"]),
                &serde_json::json!({ "expected": expected }),
                &[
                    (
                        "effectiveM",
                        Some(effective_trail_distance(distance, accuracy)),
                    ),
                    ("off", flag(state.off)),
                    ("strikes", Some(f64::from(state.strikes))),
                    ("lastAlertAt", Some(state.last_alert_at_ms)),
                    ("alert", flag(alert)),
                ],
            );
        }
    }

    fn sun(&mut self, case: &Value) {
        let label = format!("sun case {}", case["id"]);
        let day_ms = case["dayMs"].as_i64().expect("whole milliseconds");
        let sunset = sunset_ms(required(&case["lat"]), required(&case["lon"]), day_ms);
        self.check("sunsets", &label, case, &[("sunsetMs", sunset)]);

        let input = &case["turnBack"];
        let (level, at_ms) = turn_back_status(
            required(&input["sunsetMs"]),
            required(&input["returnHours"]),
            required(&input["nowMs"]),
        );
        let level = match level {
            TurnBackLevel::Ok => "ok",
            TurnBackLevel::Soon => "soon",
            TurnBackLevel::Now => "now",
        };
        *self.compared.entry("turnBacks").or_default() += 1;
        let expected = &input["expected"];
        if expected["level"] != level || required(&expected["turnBackAtMs"]) != at_ms {
            self.fail(format!(
                "{label}, turn back: expected {expected}, got {level} {at_ms}"
            ));
        }
    }
}

fn compare(path: &str) -> Report {
    let file = File::open(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut report = Report::default();
    for line in BufReader::new(file).lines() {
        let case: Value = serde_json::from_str(&line.expect("a line")).expect("JSON");
        match case["type"].as_str() {
            Some("meta") => {
                let tolerance = case["tolerance"].as_object().expect("tolerances");
                report.tolerance = tolerance
                    .iter()
                    .map(|(name, t)| (name.clone(), required(t)))
                    .collect();
            }
            Some("track") => report.track(&case),
            Some("offTrail") => report.off_trail(&case),
            Some("sun") => report.sun(&case),
            other => panic!("unknown case type {other:?}"),
        }
    }
    assert!(
        !report.tolerance.is_empty(),
        "the first line must be the meta line"
    );
    report
}

fn assert_same(report: &Report) {
    assert!(
        report.failures == 0,
        "{} results differ, for example:\n{}",
        report.failures,
        report.first_failures.join("\n")
    );
}

#[test]
fn golden_file() {
    let report = compare(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/testdata/golden.jsonl"
    ));
    assert_eq!(report.compared["tracks"], 21);
    assert_eq!(report.compared["positions"], 21 * 8);
    assert_same(&report);
}

#[test]
#[ignore = "needs a generated case file in GPS_CASES"]
fn generated_file() {
    let report = compare(&env::var("GPS_CASES").expect("set GPS_CASES to the case file"));
    let summary = serde_json::json!({
        "os": env::consts::OS,
        "compared": report.compared,
        "failures": report.failures,
        "knifeEdge": { "cases": report.knife_edge, "matchedOnlyStoredAnswer": report.used_alternative },
        "maxDifference": report.max_difference,
    });
    println!("{summary:#}");
    if let Ok(path) = env::var("GPS_REPORT") {
        std::fs::write(&path, format!("{summary:#}\n")).expect("write GPS_REPORT");
    }
    assert_same(&report);
}
