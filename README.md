# gps-track-rs

A Rust port of the GPS track logic of [AlaToo Guard](https://github.com/hatakasichess/alatoo-guard), a mountain safety app: distance along a track, leaving the trail and the way back.

**Status:** In progress. The TypeScript side of the comparison is ready: a seeded track generator and the expected
results. The functions are being ported to Rust one at a time, so there are no results yet. See [PLAN.md](PLAN.md).

## Goals

- Same results as the TypeScript version on thousands of random tracks.
- Measured speed on both sides, with the method described.
- A small command-line tool for GPX files.

## How it was built

Built with coding agents (Claude Code). So far:

- **By agents:** the plan, the track generator, the expected results and their tests (`ts/`).
- **Copied unchanged:** two files of AlaToo Guard in `ts/vendor/`.

## License

MIT, see [LICENSE](LICENSE).
