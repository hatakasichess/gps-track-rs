# Plan

Port the GPS track logic of AlaToo Guard from TypeScript to Rust and show that both give the same results.

**Source:** [alatoo-guard](https://github.com/hatakasichess/alatoo-guard) at commit
`9534f07fc2ee97390efbb4184f80b991ea99f023`. The two files used are copied unchanged into `ts/vendor/`;
a test checks their hashes.

**State:** the port, the comparison, the command-line tool and the CI file are written.

## 1. What is ported

Coordinates are WGS84 degrees. The app stores a track as `[lon, lat]` pairs; distances are metres.

| Function | Expected behaviour |
|---|---|
| `haversineMeters` | Great-circle distance, Earth radius 6 371 000 m |
| `calculateBearing` | Initial bearing, 0 to 360 degrees |
| `effectiveTrailDistance` | Distance minus the GPS error; at most 50 m is forgiven, never below 0 |
| `isLoopTrack` | At least 3 points, start and finish less than 300 m apart |
| `turnBackStatus` | `now` / `soon` / `ok`; 30 min buffer before sunset, 30 min warning |
| `estimateReturnHours`, `estimateHoursToFinish` | Time back and time to the finish from the progress |
| `summarizeBreadcrumbs` | Distance walked; climb that ignores altitude changes under 5 m |
| `nextOffTrailState` | Alarm after 2 fixes in a row beyond 100 m, repeated every 5 min, cleared below 60 m; no alarm beyond 5 km |
| `distanceToPolylineMeters` | Nearest point of the track, flat projection around the user |
| `trackProgress` | Distance along the track to the nearest point, and to the last pass of the same place (within 40 m) |
| `computeSunsetMs` | Sunset by the NOAA formulas; nothing on polar day or night |

The names in Rust follow Rust habits: `nearest_on_track`, `bearing_degrees`, `OffTrailState::next`,
`sunset_ms`; the comment of each function names its original. All of it was written by coding agents.

### Where a literal translation would be wrong

| TypeScript | Rust |
|---|---|
| `Math.max(NaN, 0)` is `NaN` | `f64::max` returns the other number, `0`. Matters in `effectiveTrailDistance` |
| `Math.hypot`, `sin`, `cos`, `atan2` | Another implementation; the last bits may differ |
| `(deg * Math.PI) / 180` | `deg.to_radians()` multiplies by a ready-made constant, so the last bits may differ. Write the formula out |
| `Math.round(-2.5)` is `-2` | `(-2.5).round()` is `-3`. Harmless here: the climb is never negative |
| `number \| null \| undefined` | `Option<f64>` |
| `lastPassM?` missing | `Option<f64>`; the function sets it for every track of 2 or more points |
| `{ level: 'ok' \| 'soon' \| 'now' }` | An `enum`, so a wrong value does not compile |
| `new Date(ms)` and `Date.UTC` | Whole-day arithmetic on `i64` with `div_euclid`; range 1970-2100 |
| `(lon - lon0) * 111320 * cosLat` in one file, `(lon - lon0) * (111320 * cosLat)` in the other | Both groupings are kept: they may differ in the last bit |
| Division by zero gives `Infinity`, no error | The same for `f64` |

Tracks near the 180th meridian are out of scope: the original does not handle them.

## 2. Floating-point rules

Both languages use IEEE 754 doubles, so `+ - * /` and `sqrt` give identical bits as long as the order of
operations is the same. Rust does not fuse or reorder them on its own. So:

1. Keep the order of operations of the original, also where another order looks nicer. No `mul_add`.
2. `sin`, `cos`, `tan`, `acos`, `atan2` and `hypot` may differ in the last bits. Only this needs a tolerance.
3. Flags, counters, levels, the off-trail state and the rounded climb must be **equal**.
4. NaN equals NaN, and Infinity equals Infinity.
5. The JSON reader must parse numbers exactly: `serde_json` needs its `float_roundtrip` feature.

### Tolerance

It was fixed before any Rust existed. `ts/src/perturb.ts` runs the original with every function from rule 2
moved by 1 or 2 units in the last place (ulp): all down, all up, and four random mixtures. The largest change over
5,000 tracks and 40,000 positions ([results/ts-reference.json](results/ts-reference.json)):

| Value | Largest change | Tolerance |
|---|---|---|
| Distances | 9.6e-10 m | 1e-6 m |
| Nearest point | 7.1e-15 degrees | 1e-10 degrees |
| Bearing | 4.4e-6 degrees (user a few centimetres from the target) | 1e-4 degrees |
| Hours | 5.3e-13 h | 1e-9 h |
| Sunset | 1.9e-6 ms | 0.01 ms |

If the Rust side fails, the tolerance is not raised to make it pass. The cause is found first.

### Knife-edge cases

On a track that comes back over the same points, the way out and the way back are equally near. The last bit
of one cosine then decides which of them is "nearest", and `alongM` jumps by kilometres. No tolerance fixes
that, and hiding such cases would be dishonest. So:

- The generator marks a case when a pushed run gives a different answer, and stores each other answer.
- Rust must match the normal answer or one stored answer **completely**, all fields at once.
- The test prints how many cases needed a stored answer.

With seed 1 there are 2,499 such positions of 40,000 (6.2%); 2,097 of them are on exact out-and-back tracks. The two
groups are far apart: ordinary changes stay below 1e-9 m, the smallest jump is 0.2 m.

**What the first run found.** 12 of 40,000 positions differed. The tolerance was not touched; the cause was in
the generator. It moved results by multiplying with 1 +- 2^-52, which for about half of all numbers is a step of
2 ulp, while the cosines of Rust and V8 differ by exactly 1. In all 12 cases the original gives the Rust answer
when that one cosine moves by 1 ulp. The generator now moves by exact steps. Seed 2 was not used for the search
and gives no differences either.

## 3. Random tracks

`ts/src/generate.ts`, seeded; every case has its own random stream, so case 17 is the same in a run of 20 and
of 5,000. Shapes are drawn in metres and written as degrees with 5, 6 or 7 decimals, like GPX files.

- **Shapes**, in equal shares: one way, exact out-and-back, out-and-back with a different way back (0-60 m
  aside, fewer points), loop (finish 0-600 m from the start), a loop at the end of a trail, switchbacks
  (legs 10-90 m apart), and tiny tracks of 0-4 points.
- **Noise:** 1-15 m on each axis, none for a part of the tracks.
- **Gaps:** 1-3 runs of 3-7 missing points.
- **Duplicate points:** the same fix 1-5 times more, so some segments have zero length.
- **Spikes:** single fixes 100-800 m away.
- **Altitude:** random steps; some points or whole tracks have none.
- **Places:** 85% in Kyrgyzstan, the rest between 70 S and 70 N.
- **Users:** 8 positions per track, from exactly on a point to 7 km away.

Separate cases cover the off-trail alarm (40 fixes each, with the exact limits, missing, negative, infinite
and NaN values, and a clock that goes back) and sunset (all latitudes, with polar day and night).

Exact out-and-back tracks get no noise, gaps or spikes: their purpose is the exact tie.

```
npm test                                                   # Node 24, no npm packages to install
npm run cases -- --tracks 5000 --seed 1 --out data/cases.jsonl
```

The output is JSON Lines: one case per line, so neither side has to hold the whole file in memory. The big
file (73 MB) is not committed; `--out` may point to another drive, and so may the Rust build output, with the
`CARGO_TARGET_DIR` environment variable. `testdata/golden.jsonl` (21 tracks) is, so that `cargo test` works without Node.

## 4. Measuring speed

`npm run bench` starts `examples/bench.rs` and `ts/src/bench-ts.ts`.

- Same machine, same tracks in the same order, one thread, everything already in memory. Reading JSON is not
  timed.
- Rust in release mode; both sides get a warm-up, because V8 compiles while running.
- Workloads: `trackProgress` on tracks of 100, 1,000 and 10,000 points, `summarizeBreadcrumbs` on 10,000 points,
  and one GPS fix of the off-trail alarm.
- The two programs take turns for 10 rounds, each time as a new process, 5 samples per round: 50 samples per
  side. Reported are the median and the 10th and 90th percentile, not the best run.
- Each run adds up its results. The sums are compared, and the compiler cannot remove the work.
- The same algorithm on both sides. The original measures the whole track again on every call.
  `MeasuredTrack` does it once and is reported apart, against the plain Rust version.
- Only when no other heavy program is running. CPU, OS, Node and rustc versions go next to the numbers.
- The result is reported whatever it is. The app itself does not need more speed: one call per GPS fix is
  already cheap.

## 5. Checks

- `cargo test`: unit tests, the command-line tool, and `testdata/golden.jsonl`.
- The full comparison: 5,000 tracks from a file named in `GPS_CASES`.
- `tools/planted_bugs.py`: does the comparison notice small mistakes?
- CI: `cargo fmt`, `cargo clippy -- -D warnings` and tests on Linux and Windows, because their maths libraries
  differ; and the full comparison on both with new random tracks on every run (the run number is part of the seed).

Done when CI is green, the comparison passes at the tolerance above and the README has measured numbers with the
method.

## 6. Found in the TypeScript

Reported, not fixed here. The port copies the behaviour of the pinned commit.

1. **"To the finish" jumps on a recorded out-and-back track.** The map screen uses `alongM`, the nearest pass,
   and on such a track GPS error decides which pass is nearest. With the pinned code, a 6 km trail recorded
   both ways with 8 m of noise, 6 hours: at 1,070 m on the way up it shows 11.02 km and 5.47 h, at 1,100 m
   1.10 km and 0.55 h. The way back is correct in both places; the last fix handled only that.
2. **`lastPassM` can be up to about 40 m too far.** The search starts right after the nearest segment, so the
   next piece of the same pass counts as a later pass while it is within 40 m. The way back on a loop comes
   out slightly short.
3. **A GPS accuracy of NaN silences the off-trail alarm,** because every comparison with NaN is false. Browsers
   should not send it; a corrupt import could.
