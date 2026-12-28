import assert from 'node:assert/strict';
import { test } from 'node:test';
import { generateOffTrail, generateSun, generateTrack, SHAPES } from '../src/generate.ts';
import { offTrailFields, sunsetFields, trackFields } from '../src/reference.ts';

const tracks = Array.from({ length: 700 }, (_, id) => generateTrack(1, id));
const same = (a: readonly number[], b: readonly number[]) => a[0] === b[0] && a[1] === b[1];

test('the same seed gives the same case, another seed another one', () => {
  assert.deepEqual(generateTrack(1, 5), tracks[5]);
  assert.deepEqual(generateOffTrail(1, 5), generateOffTrail(1, 5));
  assert.deepEqual(generateSun(1, 5), generateSun(1, 5));
  assert.notDeepEqual(generateTrack(2, 5).polyline, tracks[5].polyline);
});

test('every shape and every kind of damage occurs', () => {
  for (const shape of SHAPES) assert.equal(tracks.filter((t) => t.shape === shape).length, 100);
  for (const kind of ['noiseM', 'gaps', 'duplicates', 'spikes'] as const) {
    assert.ok(tracks.filter((t) => t[kind] > 0).length > 30, kind);
    assert.ok(tracks.filter((t) => t[kind] === 0).length > 30, `no ${kind}`);
  }
});

test('there are empty, one-point and two-point tracks', () => {
  for (const n of [0, 1, 2]) assert.ok(tracks.some((t) => t.polyline.length === n), `${n} points`);
});

test('duplicates are really repeated points', () => {
  for (const t of tracks.filter((x) => x.duplicates > 0)) {
    const repeated = t.polyline.filter((p, i) => i > 0 && same(p, t.polyline[i - 1])).length;
    assert.ok(repeated >= t.duplicates, `track ${t.id}`);
  }
});

test('an exact out-and-back without repeated points reads the same from both ends', () => {
  const exact = tracks.filter((t) => t.shape === 'out_and_back_exact' && t.duplicates === 0);
  assert.ok(exact.length > 30);
  for (const t of exact) assert.deepEqual([...t.polyline].reverse(), t.polyline);
});

test('loops fall on both sides of the 300 m limit', () => {
  const loops = tracks.filter((t) => t.shape === 'loop').map((t) => trackFields(t).isLoop);
  assert.ok(loops.includes(true) && loops.includes(false));
});

test('off-trail sequences raise, repeat and clear the alarm', () => {
  let raised = 0;
  let repeated = 0;
  let cleared = 0;
  for (let id = 0; id < 200; id++) {
    const steps = offTrailFields(generateOffTrail(1, id));
    steps.forEach((s, i) => {
      const wasOff = i > 0 && steps[i - 1].off;
      if (s.alert && !wasOff) raised++;
      if (s.alert && wasOff) repeated++;
      if (!s.off && wasOff) cleared++;
    });
  }
  assert.ok(raised > 50 && repeated > 50 && cleared > 50, `${raised} ${repeated} ${cleared}`);
});

test('some days have no sunset', () => {
  const none = Array.from({ length: 700 }, (_, id) => sunsetFields(generateSun(1, id))).filter((s) => s.sunsetMs === null);
  assert.ok(none.length > 10 && none.length < 200, String(none.length));
});
