# gps-track-rs

[![CI](https://github.com/hatakasichess/gps-track-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/hatakasichess/gps-track-rs/actions/workflows/ci.yml)

A Rust port of the GPS track logic of [AlaToo Guard](https://github.com/hatakasichess/alatoo-guard), a mountain
safety app: distance along a track, leaving the trail, the way back and sunset. The point of the project is the
proof that the port gives the same results as the TypeScript original.

## Results

**Same results.** The original and the port were compared on 10,000 random tracks (two seeds), with 80,000
positions of a person, 400,000 GPS fixes for the off-trail alarm and 10,000 sunsets. No differences beyond the
tolerance. That was on Windows; on Linux, where the maths library is another one, the first 5,000 tracks gave no
differences either, and CI compares 5,000 new tracks on both systems at every push
([reports](results/)).

| | Largest difference | Tolerance |
|---|---|---|
| Distances | 1.1e-11 m | 1e-6 m |
| Bearing | 2.1e-7 degrees | 1e-4 degrees |
| Hours | 5.2e-14 h | 1e-9 h |
| Sunset | 0 ms | 0.01 ms |
| Flags, alarm states, climb | equal | equal |

About 6% of the positions are *knife-edge cases*: on a trail walked up and down over the same points, both
passes are equally near, and the last bit of a cosine decides which one is "nearest". For these the test accepts
any answer the original itself gives when its maths functions move by 1-2 units in the last place. On Windows
179 of the 80,000 positions needed that. [PLAN.md](PLAN.md#knife-edge-cases) explains the rule.

**The test notices mistakes.** 24 small bugs were planted in the port one at a time. The 5,000-track comparison
caught 23, the small committed file 19, the unit tests 14, all together 24
([list](results/planted-bugs.json)).

**Speed.** Median time of one call, the same algorithm on both sides:

| | TypeScript | Rust | Rust is faster |
|---|---|---|---|
| `trackProgress`, 100 points | 11.8 µs | 3.14 µs | 3.8 times |
| `trackProgress`, 1,000 points | 118 µs | 32.1 µs | 3.7 times |
| `trackProgress`, 10,000 points | 1.31 ms | 315 µs | 4.2 times |
| `summarizeBreadcrumbs`, 10,000 points | 471 µs | 239 µs | 2.0 times |
| `nextOffTrailState`, one GPS fix | 20 ns | 6.71 ns | 3.0 times |

`MeasuredTrack` sums up the track once and then answers each position on 10,000 points in 81.6 µs, 3.9 times
faster than plain `track_progress`. The same trick would help the TypeScript version, so it is not part of the
comparison above.

Measured on an AMD Ryzen 5 5625U laptop with Windows 11, Node 24.14.0 and rustc 1.101.0: one thread, 50 samples per
side, the two programs taking turns in new processes, results compared
([method](PLAN.md#4-measuring-speed), [numbers with percentiles](results/speed.json)). A
[second run](results/speed-repeat.json) gave ratios within 7% of these, and a warm-up of 3 s instead of 0.3 s did not
make the TypeScript side faster. The app itself does not need the difference: it makes one call per GPS fix.

**Bugs found in the original:** three, listed in [PLAN.md](PLAN.md#6-found-in-the-typescript). The largest: on a
track recorded out and back, the distance "to the finish" can jump from 11 km to 1 km within 30 m of walking.

## Command-line tool

```
$ gps-track info testdata/out-and-back.gpx
Points: 41
Length: 4.00 km
Climb:  400 m
Loop:   yes

$ gps-track locate testdata/out-and-back.gpx 42.504497 74.501 4
To the track: 82 m, bearing 270 degrees
Along it:     0.50 km of 4.00 km
Passes again: at 3.50 km
Way back:     about 0.5 h
```

The last number is the time the whole route takes, in hours. This is a study project: do not rely on it for
navigation.

## Run it

Needs stable Rust. Node 24 is needed only for the full comparison; there are no npm packages to install.

```
cargo run -- info track.gpx
cargo test                                        # unit tests, the tool and 21 committed tracks

npm run cases -- --tracks 5000 --seed 1           # about 40 s, writes 73 MB to data/cases.jsonl
GPS_CASES=data/cases.jsonl cargo test --release --test differential -- --ignored --nocapture
```

## How it works

- `ts/vendor/`: two files of the app, unchanged, from commit `9534f07`. A test checks their hashes.
- `ts/src/`: makes seeded random tracks (noise, loops, out-and-back, gaps, repeated points), runs the original on
  them and writes the expected results.
- `src/`: the port. For many positions on one track, `MeasuredTrack` sums up the distances only once.
- `tests/differential.rs` runs the port on the same tracks and compares.
- `tools/planted_bugs.py`: plants the bugs and counts which tests notice.

## How it was built

All code in this repository was written by coding agents (Claude Code): the Rust port, the tests, the track
generator, the command-line tool, the plan and this page. No Rust was written by hand. The author set
the task and took the decisions the agents asked about. `ts/vendor/` is copied from AlaToo Guard.

## License

MIT, see [LICENSE](LICENSE).
