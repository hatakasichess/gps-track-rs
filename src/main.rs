//! `gps-track`: a small command-line tool for GPX files.

use std::process::ExitCode;
use std::{env, fs};

use gps_track::geo::{Point, bearing_degrees, nearest_on_track};
use gps_track::gpx::parse_gpx;
use gps_track::progress::{
    estimate_return_hours, is_loop_track, summarize_breadcrumbs, track_progress,
};

const USAGE: &str = "\
Usage:
  gps-track info FILE.gpx                       length and climb of a track
  gps-track locate FILE.gpx LAT LON [HOURS]     where a person is on the track

HOURS is the time the whole route takes; with it the way back is estimated too.
Do not rely on this tool for navigation.";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args[..] {
        ["info", file] => info(file),
        ["locate", file, lat, lon] => locate(file, lat, lon, None),
        ["locate", file, lat, lon, hours] => locate(file, lat, lon, Some(hours)),
        ["-h" | "--help"] => Ok(USAGE.to_string()),
        _ => Err(USAGE.to_string()),
    };
    match result {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn info(file: &str) -> Result<String, String> {
    let crumbs = read(file)?;
    let track: Vec<Point> = crumbs.iter().map(|c| c.point).collect();
    let walk = summarize_breadcrumbs(&crumbs);
    let climb = if crumbs.iter().any(|c| c.altitude_m.is_some()) {
        format!("{:.0} m", walk.climb_m)
    } else {
        "unknown, the file has no altitude".to_string()
    };
    Ok(format!(
        "Points: {}\nLength: {}\nClimb:  {climb}\nLoop:   {}",
        crumbs.len(),
        km(walk.distance_m),
        if is_loop_track(&track) { "yes" } else { "no" },
    ))
}

fn locate(file: &str, lat: &str, lon: &str, hours: Option<&str>) -> Result<String, String> {
    let user = Point {
        lat: number("LAT", lat, -90.0, 90.0)?,
        lon: number("LON", lon, -180.0, 180.0)?,
    };
    let hours = hours
        .map(|text| number("HOURS", text, 0.0, 1000.0))
        .transpose()?;
    let track: Vec<Point> = read(file)?.iter().map(|c| c.point).collect();

    let nearest = nearest_on_track(user, &track);
    let progress = track_progress(user, &track);
    let mut text = format!(
        "To the track: {:.0} m, bearing {:.0} degrees\nAlong it:     {} of {}",
        nearest.distance_m,
        bearing_degrees(user, nearest.point),
        km(progress.along_m),
        km(progress.total_m),
    );
    if let Some(last) = progress.last_pass_m
        && last - progress.along_m > 100.0
    {
        text += &format!("\nPasses again: at {}", km(last));
    }
    if let Some(hours) = hours {
        let back = estimate_return_hours(&progress, hours, is_loop_track(&track));
        text += &format!("\nWay back:     about {back:.1} h");
    }
    Ok(text)
}

fn read(file: &str) -> Result<Vec<gps_track::progress::Breadcrumb>, String> {
    let text = fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
    parse_gpx(&text).map_err(|e| format!("{file}: {e}"))
}

fn number(name: &str, text: &str, min: f64, max: f64) -> Result<f64, String> {
    text.parse()
        .ok()
        .filter(|value| (min..=max).contains(value))
        .ok_or_else(|| format!("{name} must be a number from {min} to {max}, not {text:?}"))
}

fn km(meters: f64) -> String {
    format!("{:.2} km", meters / 1000.0)
}
