//! Speed of the Rust port. Started by ts/src/bench.ts; ts/src/bench-ts.ts does the same in TypeScript.

use std::collections::BTreeMap;
use std::hint::black_box;
use std::time::{Duration, Instant};
use std::{env, fs};

use gps_track::geo::Point;
use gps_track::off_trail::OffTrailState;
use gps_track::progress::{
    Breadcrumb, MeasuredTrack, TrackProgress, summarize_breadcrumbs, track_progress,
};
use serde_json::{Value, json};

fn number(value: &Value) -> f64 {
    value.as_f64().expect("a number")
}

fn points(value: &Value) -> Vec<Point> {
    let list = value.as_array().expect("a list");
    list.iter()
        .map(|p| Point {
            lat: number(&p[1]),
            lon: number(&p[0]),
        })
        .collect()
}

struct Settings {
    warm_up: Duration,
    samples: usize,
    sample: Duration,
}

/// `run` makes `calls` calls and returns the sum of their results.
fn measure(settings: &Settings, calls: usize, run: impl Fn() -> f64) -> Value {
    let mut runs = 0;
    let start = Instant::now();
    while start.elapsed() < settings.warm_up {
        black_box(run());
        runs += 1;
    }
    let share = settings.sample.as_secs_f64() / settings.warm_up.as_secs_f64();
    let per_sample = (f64::from(runs) * share).round().max(1.0);
    let mut sum = 0.0;
    let mut ns_per_call = Vec::new();
    for _ in 0..settings.samples {
        sum = 0.0;
        let from = Instant::now();
        for _ in 0..per_sample as usize {
            sum += run();
        }
        let ns = from.elapsed().as_secs_f64() * 1e9;
        ns_per_call.push(ns / (per_sample * calls as f64));
        sum /= per_sample;
    }
    json!({ "sum": sum, "nsPerCall": ns_per_call })
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let [_, file, warm_up, samples, sample] = &args[..] else {
        panic!("usage: bench DATA.json WARM_UP_MS SAMPLES SAMPLE_MS");
    };
    let ms = |text: &str| Duration::from_millis(text.parse().expect("milliseconds"));
    let settings = Settings {
        warm_up: ms(warm_up),
        samples: samples.parse().expect("a whole number"),
        sample: ms(sample),
    };
    let data: Value =
        serde_json::from_str(&fs::read_to_string(file).expect("the data file")).expect("JSON");
    let mut result = BTreeMap::new();

    for case in data["progress"].as_array().expect("a list") {
        let track = points(&case["polyline"]);
        let users = points(&case["users"]);
        let sum = |p: TrackProgress| p.along_m + p.last_pass_m.unwrap_or(0.0) + p.offset_m;

        let run = || {
            let users = black_box(&users).iter();
            users
                .map(|&user| sum(track_progress(user, black_box(&track))))
                .sum()
        };
        let name = format!("trackProgress, {} points", case["points"]);
        result.insert(name, measure(&settings, users.len(), run));

        // The improved version: the track is measured once, outside the timed part.
        let measured = MeasuredTrack::new(&track);
        let run = || {
            let users = black_box(&users).iter();
            users
                .map(|&user| sum(black_box(&measured).progress(user)))
                .sum()
        };
        let name = format!("MeasuredTrack, {} points", case["points"]);
        result.insert(name, measure(&settings, users.len(), run));
    }

    let altitudes = data["walk"]["alt"].as_array().expect("a list");
    let crumbs: Vec<Breadcrumb> = points(&data["walk"]["polyline"])
        .into_iter()
        .zip(altitudes)
        .map(|(point, altitude)| Breadcrumb {
            point,
            altitude_m: Some(number(altitude)),
        })
        .collect();
    let run = || {
        let walk = summarize_breadcrumbs(black_box(&crumbs));
        walk.distance_m + walk.climb_m
    };
    result.insert(
        "summarizeBreadcrumbs, 10000 points".to_string(),
        measure(&settings, 1, run),
    );

    let fixes: Vec<[f64; 3]> = data["offTrail"]
        .as_array()
        .expect("a list")
        .iter()
        .map(|f| ["distanceM", "accuracyM", "nowMs"].map(|name| number(&f[name])))
        .collect();
    let run = || {
        let mut state = OffTrailState::default();
        let mut alerts = 0;
        for &[distance, accuracy, now] in black_box(&fixes) {
            let alert;
            (state, alert) = state.next(distance, Some(accuracy), now);
            alerts += u32::from(alert);
        }
        f64::from(alerts)
    };
    result.insert(
        "nextOffTrailState, one GPS fix".to_string(),
        measure(&settings, fixes.len(), run),
    );

    println!("{}", json!(result));
}
