/**
 * Writes the cases for the differential test: one JSON object per line, inputs and expected results.
 *
 *   npm run cases -- --tracks 5000 --seed 1 --out data/cases.jsonl --summary results/ts-reference.json
 *
 * Numbers JSON cannot hold are written as the strings "NaN", "Infinity" and "-Infinity".
 */
import { createHash } from 'node:crypto';
import { closeSync, mkdirSync, openSync, writeFileSync, writeSync } from 'node:fs';
import { dirname } from 'node:path';
import { parseArgs } from 'node:util';
import { difference, TOLERANCE, withinTolerance } from './compare.ts';
import { generateOffTrail, generateSun, generateTrack, SHAPES } from './generate.ts';
import { perturbedRuns } from './perturb.ts';
import { Rng } from './prng.ts';
import { offTrailFields, queryFields, sunsetFields, trackFields, turnBackCase, type Fields } from './reference.ts';

export const SOURCE_COMMIT = '9534f07fc2ee97390efbb4184f80b991ea99f023';

const { values: args } = parseArgs({
  options: {
    tracks: { type: 'string', default: '5000' },
    seed: { type: 'string', default: '1' },
    out: { type: 'string', default: 'data/cases.jsonl' },
    summary: { type: 'string' }
  }
});
const count = Number(args.tracks);
const seed = Number(args.seed);
if (!Number.isSafeInteger(count) || count < 1 || !Number.isSafeInteger(seed)) throw new Error('bad --tracks or --seed');

mkdirSync(dirname(args.out), { recursive: true });
const file = openSync(args.out, 'w');
const hash = createHash('sha256');
let bytes = 0;
function writeLine(value: unknown): void {
  const text = `${JSON.stringify(value, (_, v) => (typeof v === 'number' && !Number.isFinite(v) ? String(v) : v))}\n`;
  hash.update(text);
  bytes += Buffer.byteLength(text);
  writeSync(file, text);
}

/** Largest change per field when the maths functions move by 1-2 ulp, over the stable cases. */
const maxChange: Record<string, number> = {};
/** Checks one case; returns the other possible answers if the last bit decides between them. */
function probe(rng: Rng, expected: Fields, run: () => Fields): Fields[] {
  const alternatives: Fields[] = [];
  for (const other of perturbedRuns(rng, run)) {
    if (withinTolerance(expected, other)) {
      for (const k of Object.keys(expected)) {
        maxChange[k] = Math.max(maxChange[k] ?? 0, difference(k, expected[k], other[k]));
      }
    } else if (!alternatives.some((a) => withinTolerance(a, other))) {
      alternatives.push(other);
    }
  }
  return alternatives;
}

const shapes = Object.fromEntries(SHAPES.map((s) => [s, { tracks: 0, points: 0, queries: 0, knifeEdge: 0 }]));
const damage = { noisy: 0, withGaps: 0, withDuplicates: 0, withSpikes: 0, loops: 0 };
let trackKnifeEdge = 0;
let sunKnifeEdge = 0;
let polar = 0;

writeLine({ type: 'meta', sourceCommit: SOURCE_COMMIT, seed, tracks: count, tolerance: TOLERANCE });

for (let id = 0; id < count; id++) {
  const track = generateTrack(seed, id);
  const rng = Rng.forItem(seed, 101, id);
  const expected = trackFields(track);
  const alternatives = probe(rng, expected, () => trackFields(track));
  const queries = track.queries.map((query) => {
    const want = queryFields(track.polyline, query);
    const other = probe(rng, want, () => queryFields(track.polyline, query));
    if (other.length) shapes[track.shape].knifeEdge++;
    return { ...query, expected: want, ...(other.length && { alternatives: other }) };
  });

  const s = shapes[track.shape];
  s.tracks++;
  s.points += track.polyline.length;
  s.queries += queries.length;
  if (alternatives.length) trackKnifeEdge++;
  if (track.noiseM > 0) damage.noisy++;
  if (track.gaps) damage.withGaps++;
  if (track.duplicates) damage.withDuplicates++;
  if (track.spikes) damage.withSpikes++;
  if (expected.isLoop) damage.loops++;

  writeLine({
    type: 'track',
    id,
    shape: track.shape,
    polyline: track.polyline,
    alt: track.alt,
    expected,
    ...(alternatives.length && { alternatives }),
    queries
  });
}

for (let id = 0; id < count; id++) {
  const input = generateOffTrail(seed, id);
  writeLine({ type: 'offTrail', ...input, expected: offTrailFields(input) }); // no maths functions: exact
}

for (let id = 0; id < count; id++) {
  const input = generateSun(seed, id);
  const expected = sunsetFields(input);
  const alternatives = probe(Rng.forItem(seed, 103, id), expected, () => sunsetFields(input));
  if (alternatives.length) sunKnifeEdge++;
  if (expected.sunsetMs === null) polar++;
  const { lat, lon, dayMs, returnHours } = input;
  writeLine({
    type: 'sun',
    id,
    lat,
    lon,
    dayMs,
    expected,
    ...(alternatives.length && { alternatives }),
    turnBack: { returnHours, ...turnBackCase(input) }
  });
}
closeSync(file);

const total = (key: 'points' | 'queries' | 'knifeEdge') => Object.values(shapes).reduce((sum, s) => sum + s[key], 0);
const summary = {
  sourceCommit: SOURCE_COMMIT,
  node: process.version,
  v8: process.versions.v8,
  platform: `${process.platform}-${process.arch}`,
  seed,
  tracks: count,
  points: total('points'),
  queries: total('queries'),
  offTrailFixes: count * 40,
  sunsets: { cases: count, polarDayOrNight: polar, knifeEdge: sunKnifeEdge },
  shapes,
  damage,
  knifeEdge: { queries: total('knifeEdge'), tracks: trackKnifeEdge },
  tolerance: TOLERANCE,
  maxChangeUnder1To2Ulp: maxChange,
  file: { bytes, sha256: hash.digest('hex') }
};
const text = `${JSON.stringify(summary, null, 2)}\n`;
if (args.summary) {
  mkdirSync(dirname(args.summary), { recursive: true });
  writeFileSync(args.summary, text);
}
process.stdout.write(text);
