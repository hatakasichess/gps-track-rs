"""Checks the checks: plants one small bug at a time in a copy of the port and runs the tests on it.

    GPS_CASES=data/cases.jsonl python tools/planted_bugs.py results/planted-bugs.json

Takes about a minute. The copies are made in the system temp folder.
"""

import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CASES = str(Path(os.environ["GPS_CASES"]).resolve())
WORKERS = 3

# Name, file in src/, the code, what it becomes.
BUGS = [
    ("earth radius 6371008.8", "geo.rs", "6_371_000.0", "6_371_008.8"),
    ("nearest: zero-length segment not handled", "geo.rs", "if length_sq > 0.0", "if length_sq >= 0.0"),
    ("nearest: t not limited to 1", "geo.rs", ".clamp(0.0, 1.0)", ".max(0.0)"),
    ("bearing: lat/lon cosine swapped", "geo.rs", "let y = d_lambda.sin() * phi2.cos()", "let y = d_lambda.sin() * phi1.cos()"),
    ("off trail: > 100 becomes >=", "off_trail.rs", "> OFF_TRAIL_M", ">= OFF_TRAIL_M"),
    ("off trail: back below 60 becomes <=", "off_trail.rs", "< BACK_ON_TRAIL_M", "<= BACK_ON_TRAIL_M"),
    ("off trail: repeat >= becomes >", "off_trail.rs", ">= OFF_TRAIL_REPEAT_MS", "> OFF_TRAIL_REPEAT_MS"),
    ("off trail: radius > becomes >=", "off_trail.rs", "distance_m > MONITOR_RADIUS_M", "distance_m >= MONITOR_RADIUS_M"),
    ("off trail: NaN accuracy becomes 0", "off_trail.rs", "if distance < 0.0 { 0.0 } else { distance }", "distance.max(0.0)"),
    ("off trail: strikes not reset", "off_trail.rs", "(Self { strikes: 0, ..self }, false)", "(self, false)"),
    ("same trail 40 m becomes 41", "progress.rs", "SAME_TRAIL_M: f64 = 40.0", "SAME_TRAIL_M: f64 = 41.0"),
    ("loop gap 300 m becomes 301", "progress.rs", "LOOP_GAP_M: f64 = 300.0", "LOOP_GAP_M: f64 = 301.0"),
    ("loop: two points are enough", "progress.rs", "[first, _, .., last]", "[first, .., last]"),
    ("last pass: starts one segment early", "progress.rs", ".skip(best_index + 1)", ".skip(best_index)"),
    ("last pass: pass distance not reset", "progress.rs", "            pass_dist = f64::INFINITY;\n", "            pass_dist = pass_dist.min(f64::INFINITY);\n"),
    ("nearest segment: < becomes <=", "progress.rs", "if dist_sq < best_dist_sq", "if dist_sq <= best_dist_sq"),
    ("climb: 5 m >= becomes >", "progress.rs", "altitude - reference >= CLIMB_NOISE_M", "altitude - reference > CLIMB_NOISE_M"),
    ("climb: rounded down", "progress.rs", "climb_m.round()", "climb_m.floor()"),
    ("return: last pass ignored on loops", "progress.rs", "progress.last_pass_m.unwrap_or(progress.along_m)", "progress.along_m"),
    ("return: minimum 1.5 h becomes 1.4", "progress.rs", ".max(1.5)", ".max(1.4)"),
    ("finish: 0.55 becomes 0.54", "progress.rs", "estimated_hours * 0.55", "estimated_hours * 0.54"),
    ("sun: day of year one off", "sun.rs", "day - first_day(year) + 1", "day - first_day(year)"),
    ("sun: leap centuries ignored", "sun.rs", "y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400)", "y.div_euclid(4)"),
    ("turn back: warning >= becomes >", "sun.rs", "now_ms >= turn_back_at_ms - TURN", "now_ms > turn_back_at_ms - TURN"),
]


def run_tests(folder: Path) -> dict:
    env = dict(os.environ, CARGO_TARGET_DIR=str(folder / "target"), GPS_CASES=CASES, CARGO_BUILD_JOBS="2")
    command = ["cargo", "test", "--release", "--no-fail-fast", "--lib", "--test", "differential"]
    done = subprocess.run(
        [*command, "--", "--include-ignored", "--nocapture"],
        cwd=folder, env=env, capture_output=True, text=True, encoding="utf-8",
    )
    out = done.stdout + done.stderr
    full = re.search(r'"failures": (\d+)', out)
    if full is None:
        raise SystemExit(f"the tests did not run:\n{out[-2000:]}")
    failed = set(re.findall(r"^    (\w[\w:]*)$", out, re.M))
    return {
        "unitTests": any("::tests::" in name for name in failed),
        "goldenFile": "golden_file" in failed,
        "generatedFile": "generated_file" in failed,
        "differentResults": int(full[1]),
    }


def work(worker: int) -> list[dict]:
    results = []
    with tempfile.TemporaryDirectory(prefix="planted-") as name:
        folder = Path(name)
        for part in ("src", "tests", "testdata", "Cargo.toml", "Cargo.lock"):
            source = ROOT / part
            (shutil.copytree if source.is_dir() else shutil.copy)(source, folder / part)
        (folder / "src" / "main.rs").unlink()  # not tested here, and building it takes time
        (folder / "tests" / "cli.rs").unlink()
        if worker == 0:
            clean = run_tests(folder)
            if any(clean.values()):
                raise SystemExit(f"the tests fail without a planted bug: {clean}")
        for bug, file, code, wrong in BUGS[worker::WORKERS]:
            path = folder / "src" / file
            original = path.read_text(encoding="utf-8")
            if original.count(code) != 1:
                raise SystemExit(f"{bug}: the code to change must occur once")
            path.write_text(original.replace(code, wrong), encoding="utf-8")
            results.append({"bug": bug, "caughtBy": run_tests(folder)})
            path.write_text(original, encoding="utf-8")
    return results


def main() -> None:
    with ThreadPoolExecutor(WORKERS) as pool:
        results = [r for part in pool.map(work, range(WORKERS)) for r in part]
    order = [bug[0] for bug in BUGS]
    results.sort(key=lambda r: order.index(r["bug"]))
    checks = ("unitTests", "goldenFile", "generatedFile")
    summary = {
        "planted": len(results),
        "caught": sum(any(r["caughtBy"][c] for c in checks) for r in results),
        **{c: sum(r["caughtBy"][c] for r in results) for c in checks},
        "bugs": results,
    }
    text = json.dumps(summary, indent=2) + "\n"
    if len(sys.argv) > 1:
        Path(sys.argv[1]).write_text(text, encoding="utf-8", newline="\n")
    print(text)


if __name__ == "__main__":
    main()
