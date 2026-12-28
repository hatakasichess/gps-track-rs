//! `gps-track`: a small command-line tool for GPX files.

use std::process::ExitCode;
use std::{env, fs};

use gps_track::geo::Point;
use gps_track::gpx::parse_gpx;
use gps_track::progress::{is_loop_track, summarize_breadcrumbs};

const USAGE: &str = "\
Usage:
  gps-track info FILE.gpx     length and climb of a track

Do not rely on this tool for navigation.";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args[..] {
        ["info", file] => info(file),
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

fn read(file: &str) -> Result<Vec<gps_track::progress::Breadcrumb>, String> {
    let text = fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
    parse_gpx(&text).map_err(|e| format!("{file}: {e}"))
}

fn km(meters: f64) -> String {
    format!("{:.2} km", meters / 1000.0)
}
