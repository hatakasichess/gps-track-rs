/**
 * Random inputs for the differential test. Shapes are drawn in metres (x east, y north) around an
 * origin, damaged the way real recordings are, then converted to degrees and rounded like a GPX file.
 */
import { Rng } from './prng.ts';

export type LonLat = [number, number];
type XY = [number, number];

export const SHAPES = [
  'one_way',
  'out_and_back_exact',
  'out_and_back_noisy',
  'loop',
  'lollipop',
  'switchbacks',
  'tiny'
] as const;
export type Shape = (typeof SHAPES)[number];

export interface Query {
  lat: number;
  lon: number;
  estimatedHours: number;
}

export interface TrackInput {
  id: number;
  shape: Shape;
  /** What was done to the track; used to check that every kind of damage really occurs. */
  noiseM: number;
  gaps: number;
  duplicates: number;
  spikes: number;
  polyline: LonLat[];
  /** Altitude per point; null where the recording has none. */
  alt: (number | null)[];
  queries: Query[];
}

export interface OffTrailInput {
  id: number;
  fixes: { distanceM: number; accuracyM: number | null; nowMs: number }[];
}

export interface SunInput {
  id: number;
  lat: number;
  lon: number;
  dayMs: number;
  returnHours: number;
  /** "now" relative to the turn-back moment; includes the exact boundaries. */
  nowOffsetMs: number;
}

const M_PER_DEG = 111_320;
const round = (value: number, digits: number) => Number(value.toFixed(digits));

/** Points about every `step` metres along the corners. */
function walk(corners: XY[], step: number): XY[] {
  const out: XY[] = [corners[0]];
  for (let i = 1; i < corners.length; i++) {
    const [ax, ay] = corners[i - 1];
    const [bx, by] = corners[i];
    const n = Math.max(1, Math.round(Math.hypot(bx - ax, by - ay) / step));
    for (let k = 1; k <= n; k++) out.push([ax + ((bx - ax) * k) / n, ay + ((by - ay) * k) / n]);
  }
  return out;
}

/** A winding line: the heading changes a little at every point. */
function wander(rng: Rng, points: number, step: number): XY[] {
  const out: XY[] = [[0, 0]];
  let heading = rng.range(0, 2 * Math.PI);
  const bend = rng.range(0.05, 0.6);
  for (let i = 1; i < points; i++) {
    heading += rng.range(-bend, bend);
    const [x, y] = out[i - 1];
    const len = step * rng.range(0.5, 1.5);
    out.push([x + Math.cos(heading) * len, y + Math.sin(heading) * len]);
  }
  return out;
}

/** An uneven ring that starts and ends near (0, 0); `openM` is the gap between start and finish. */
function ring(rng: Rng, step: number, openM: number): XY[] {
  const radius = rng.range(150, 1500);
  const corners = rng.int(6, 14);
  const pts: XY[] = [];
  for (let i = 0; i < corners; i++) {
    const a = (2 * Math.PI * i) / corners;
    const r = i === 0 ? radius : radius * rng.range(0.7, 1.3);
    pts.push([Math.cos(a) * r - radius, Math.sin(a) * r]);
  }
  pts.push([0, -openM]);
  return walk(pts, step);
}

function drawShape(rng: Rng, shape: Shape, step: number): XY[] {
  const line = () => wander(rng, rng.int(20, 160), step);
  switch (shape) {
    case 'one_way':
      return line();
    case 'out_and_back_exact': {
      const out = line();
      return [...out, ...out.slice(0, -1).reverse()];
    }
    case 'out_and_back_noisy': {
      // The way back has its own spacing; its GPS error is added later, point by point.
      const out = line();
      const keep = rng.int(1, 6);
      const back = out.slice(0, -1).reverse().filter((_, i) => i % keep === 0);
      const shift = rng.range(0, 60); // on both sides of the app's 40 m "same trail" limit
      return [...out, ...back.map(([x, y]): XY => [x + shift, y])];
    }
    case 'loop':
      return ring(rng, step, rng.range(0, 600)); // on both sides of the 300 m loop limit
    case 'lollipop': {
      const stem = line();
      const [ex, ey] = stem[stem.length - 1];
      const head = ring(rng, step, 0).map(([x, y]): XY => [x + ex, y + ey]);
      return [...stem, ...head.slice(1), ...stem.slice(0, -1).reverse()];
    }
    case 'switchbacks': {
      const width = rng.range(80, 400);
      const rise = rng.range(10, 90); // neighbouring legs may be closer than 40 m
      const corners: XY[] = [[0, 0]];
      for (let i = 0; i < rng.int(4, 14); i++) {
        const y = i * rise;
        corners.push([i % 2 ? 0 : width, y], [i % 2 ? 0 : width, y + rise]);
      }
      return walk(corners, step);
    }
    case 'tiny': {
      const n = rng.int(0, 4);
      const spread = rng.pick([0, 1, 100, 1000]);
      return Array.from({ length: n }, (): XY => [rng.range(-1, 1) * spread, rng.range(-1, 1) * spread]);
    }
  }
}

export function generateTrack(seed: number, id: number): TrackInput {
  const rng = Rng.forItem(seed, 1, id);
  const shape = SHAPES[id % SHAPES.length];
  let pts = drawShape(rng, shape, rng.range(8, 60));

  // GPS error. The exact out-and-back keeps none: both passes must stay equal to the last bit.
  const noiseM = shape === 'out_and_back_exact' || rng.chance(0.2) ? 0 : rng.range(1, 15);
  pts = pts.map(([x, y]) => [x + rng.range(-noiseM, noiseM), y + rng.range(-noiseM, noiseM)]);

  let gaps = 0;
  let spikes = 0;
  let duplicates = 0;
  if (shape !== 'out_and_back_exact' && pts.length > 20) {
    if (rng.chance(0.3)) {
      gaps = rng.int(1, 3); // signal lost: a run of points is missing
      for (let g = 0; g < gaps; g++) pts.splice(rng.int(1, pts.length - 8), rng.int(3, 7));
    }
    if (rng.chance(0.15)) {
      spikes = rng.int(1, 3); // one wild fix
      for (let s = 0; s < spikes; s++) {
        const i = rng.int(0, pts.length - 1);
        const a = rng.range(0, 2 * Math.PI);
        const far = rng.range(100, 800);
        pts[i] = [pts[i][0] + Math.cos(a) * far, pts[i][1] + Math.sin(a) * far];
      }
    }
  }
  if (pts.length > 0 && rng.chance(0.3)) {
    // Standing still: the same fix is written several times, so some segments have zero length.
    for (let d = rng.int(1, 4); d > 0; d--) {
      const i = rng.int(0, pts.length - 1);
      const times = rng.int(1, 5);
      pts.splice(i, 0, ...Array.from({ length: times }, (): XY => pts[i]));
      duplicates += times;
    }
  }

  // Mostly Kyrgyzstan, sometimes elsewhere. Not near the 180th meridian: the app does not handle it.
  const home = rng.chance(0.85);
  const lat0 = home ? rng.range(39.2, 43.2) : rng.range(-70, 70);
  const lon0 = home ? rng.range(69.3, 80.2) : rng.range(-170, 170);
  const mPerLon = M_PER_DEG * Math.cos((lat0 * Math.PI) / 180);
  const digits = rng.pick([5, 6, 7]);
  const lonLat = ([x, y]: XY): LonLat => [round(lon0 + x / mPerLon, digits), round(lat0 + y / M_PER_DEG, digits)];

  let level = rng.range(700, 4500);
  const noAlt = rng.chance(0.1);
  const alt = pts.map(() => {
    level += rng.range(-9, 9);
    return noAlt || rng.chance(0.03) ? null : round(level, 1);
  });

  const queries: Query[] = [];
  for (let q = 0; q < 8; q++) {
    const at: XY = pts.length ? rng.pick(pts) : [0, 0];
    // On a point, near the trail, around the alarm limits, far away.
    const away = q === 0 ? 0 : rng.pick([5, 30, 80, 150, 1000, 7000]) * rng.next();
    const a = rng.range(0, 2 * Math.PI);
    const [lon, lat] = lonLat([at[0] + Math.cos(a) * away, at[1] + Math.sin(a) * away]);
    queries.push({ lat, lon, estimatedHours: round(rng.range(0.5, 14), 1) });
  }

  return { id, shape, noiseM, gaps, duplicates, spikes, polyline: pts.map(lonLat), alt, queries };
}

export function generateOffTrail(seed: number, id: number): OffTrailInput {
  const rng = Rng.forItem(seed, 2, id);
  let nowMs = 1_790_000_000_000 + rng.int(0, 86_400_000);
  let distance = rng.range(0, 200);
  const fixes: OffTrailInput['fixes'] = [];
  for (let i = 0; i < 40; i++) {
    distance = Math.abs(distance + rng.range(-60, 60));
    let distanceM = distance;
    if (rng.chance(0.15)) distanceM = rng.pick([0, 60, 100, 110, 150, 5000, 5000.001, 9000, Infinity, NaN]);
    let accuracyM: number | null = rng.range(3, 70);
    if (rng.chance(0.2)) accuracyM = rng.pick([null, 0, -5, 10, 50, 500, Infinity, NaN]);
    fixes.push({ distanceM, accuracyM, nowMs });
    // Includes the exact repeat interval, a fix with the same time and a clock that went back.
    nowMs += rng.chance(0.2) ? rng.pick([0, 299_999, 300_000, 300_001, -60_000]) : rng.int(1_000, 120_000);
  }
  return { id, fixes };
}

export function generateSun(seed: number, id: number): SunInput {
  const rng = Rng.forItem(seed, 3, id);
  const home = rng.chance(0.6);
  // 1970-2100, whole milliseconds. Every latitude, so that polar day and night occur.
  const dayMs = rng.int(0, 47_482) * 86_400_000 + rng.pick([0, 1, 43_200_000, 86_399_999, rng.int(0, 86_399_999)]);
  return {
    id,
    lat: round(home ? rng.range(39.2, 43.3) : rng.range(-89, 89), 6),
    lon: round(home ? rng.range(69.3, 80.3) : rng.range(-180, 180), 6),
    dayMs,
    returnHours: round(rng.range(0, 10), 3),
    nowOffsetMs: rng.pick([0, -1, 1, -1_800_000, -1_800_001, -1_799_999, rng.int(-20_000_000, 20_000_000)])
  };
}
