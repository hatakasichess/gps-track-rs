/** Input of the speed test; both programs read the same file. */
import { Rng } from './prng.ts';
import { generateOffTrail, type LonLat } from './generate.ts';

export interface BenchData {
  progress: { points: number; polyline: LonLat[]; users: LonLat[] }[];
  walk: { polyline: LonLat[]; alt: number[] };
  offTrail: { distanceM: number; accuracyM: number; nowMs: number }[];
}

/** A winding track with a point about every 10 m, like a phone records it. */
function track(rng: Rng, points: number): LonLat[] {
  let lon = 74.5;
  let lat = 42.5;
  let heading = 0;
  return Array.from({ length: points }, () => {
    heading += rng.range(-0.4, 0.4);
    lon += Math.cos(heading) * 0.00012;
    lat += Math.sin(heading) * 0.00009;
    return [Number(lon.toFixed(7)), Number(lat.toFixed(7))];
  });
}

export function benchData(): BenchData {
  const rng = new Rng(7);
  const progress = [100, 1_000, 10_000].map((points) => {
    const polyline = track(rng, points);
    const users = Array.from({ length: 50 }, (): LonLat => {
      const [lon, lat] = rng.pick(polyline);
      return [lon + rng.range(-0.0005, 0.0005), lat + rng.range(-0.0005, 0.0005)];
    });
    return { points, polyline, users };
  });
  const polyline = track(rng, 10_000);
  let level = 2000;
  const alt = polyline.map(() => Number((level += rng.range(-4, 4)).toFixed(1)));
  const offTrail = Array.from({ length: 250 }, (_, id) => generateOffTrail(7, id).fixes)
    .flat()
    .map((f) => ({
      distanceM: Number.isFinite(f.distanceM) ? f.distanceM : 9000,
      accuracyM: Number.isFinite(f.accuracyM) ? (f.accuracyM as number) : 10,
      nowMs: f.nowMs
    }));
  return { progress, walk: { polyline, alt }, offTrail };
}
