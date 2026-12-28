/** Speed of the TypeScript original. Started by bench.ts; examples/bench.rs does the same in Rust. */
import { readFileSync } from 'node:fs';
import {
  INITIAL_OFF_TRAIL_STATE,
  nextOffTrailState,
  summarizeBreadcrumbs,
  trackProgress
} from '../vendor/alatoo-guard/src/utils/trailSafety.ts';
import type { BenchData } from './bench-data.ts';

const [file, warmUpMs, samples, sampleMs] = [process.argv[2], ...process.argv.slice(3).map(Number)];
const data: BenchData = JSON.parse(readFileSync(file, 'utf8'));

const work: Record<string, { calls: number; run: () => number }> = {};
for (const { points, polyline, users } of data.progress) {
  const people = users.map(([lon, lat]) => ({ lat, lon }));
  work[`trackProgress, ${points} points`] = {
    calls: people.length,
    run: () => {
      let sum = 0;
      for (const user of people) {
        const p = trackProgress(user, polyline);
        sum += p.alongM + (p.lastPassM ?? 0) + p.offsetM;
      }
      return sum;
    }
  };
}
const crumbs = data.walk.polyline.map(([lon, lat], i) => ({ lat, lon, alt: data.walk.alt[i] }));
work['summarizeBreadcrumbs, 10000 points'] = {
  calls: 1,
  run: () => {
    const s = summarizeBreadcrumbs(crumbs);
    return s.distanceM + s.gainM;
  }
};
work['nextOffTrailState, one GPS fix'] = {
  calls: data.offTrail.length,
  run: () => {
    let state = INITIAL_OFF_TRAIL_STATE;
    let alerts = 0;
    for (const fix of data.offTrail) {
      const next = nextOffTrailState(state, fix.distanceM, fix.accuracyM, fix.nowMs);
      state = next.state;
      if (next.alert) alerts++;
    }
    return alerts;
  }
};

const now = () => performance.now();
const result: Record<string, { sum: number; nsPerCall: number[] }> = {};
for (const [name, { calls, run }] of Object.entries(work)) {
  // Warm-up: V8 compiles the code while it runs. It also shows how many runs fill one sample.
  let runs = 0;
  const start = now();
  while (now() - start < warmUpMs) {
    run();
    runs++;
  }
  const perSample = Math.max(1, Math.round((runs * sampleMs) / warmUpMs));
  let sum = 0;
  const nsPerCall: number[] = [];
  for (let s = 0; s < samples; s++) {
    sum = 0;
    const from = now();
    for (let i = 0; i < perSample; i++) sum += run();
    nsPerCall.push(((now() - from) * 1e6) / (perSample * calls));
    sum /= perSample;
  }
  result[name] = { sum, nsPerCall };
}
console.log(JSON.stringify(result));
