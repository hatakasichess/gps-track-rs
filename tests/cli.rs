//! Runs the real program on testdata/out-and-back.gpx: an invented track 2 km north and back.

use std::process::{Command, Output};

const TRACK: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/testdata/out-and-back.gpx");

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_gps-track"))
        .args(args)
        .output()
        .expect("the program starts")
}

fn stdout(args: &[&str]) -> String {
    let output = run(args);
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn info_prints_length_climb_and_loop() {
    let text = stdout(&["info", TRACK]);
    for line in [
        "Points: 41",
        "Length: 4.00 km",
        "Climb:  400 m",
        "Loop:   yes",
    ] {
        assert!(text.contains(line), "{line:?} is not in:\n{text}");
    }
}

#[test]
fn locate_finds_both_passes_and_the_way_back() {
    // 500 m up the trail and about 82 m east of it.
    let text = stdout(&["locate", TRACK, "42.504497", "74.501", "4"]);
    for line in [
        "To the track: 82 m, bearing 270 degrees",
        "Along it:     0.50 km of 4.00 km",
        "Passes again: at 3.50 km",
        "Way back:     about 0.5 h",
    ] {
        assert!(text.contains(line), "{line:?} is not in:\n{text}");
    }
}

#[test]
fn mistakes_give_a_message_and_a_failure_code() {
    for (args, message) in [
        (&["info", "missing.gpx"][..], "missing.gpx"),
        (&["locate", TRACK, "north", "74.5"], "LAT must be a number"),
        (&["locate", TRACK, "42.5", "274.5"], "LON must be a number"),
        (&[], "Usage:"),
    ] {
        let output = run(args);
        assert!(!output.status.success());
        let text = String::from_utf8(output.stderr).unwrap();
        assert!(text.contains(message), "{message:?} is not in:\n{text}");
    }
}
