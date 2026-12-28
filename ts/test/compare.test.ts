import assert from 'node:assert/strict';
import { test } from 'node:test';
import { difference, withinTolerance } from '../src/compare.ts';
import { withPerturbedMath } from '../src/perturb.ts';

test('numbers are compared with the tolerance of their field', () => {
  assert.ok(withinTolerance({ alongM: 1000 }, { alongM: 1000 + 1e-7 }));
  assert.ok(!withinTolerance({ alongM: 1000 }, { alongM: 1000 + 1e-5 }));
});

test('flags, counters and fields without a tolerance must be equal', () => {
  assert.ok(!withinTolerance({ isLoop: true }, { isLoop: false }));
  assert.ok(!withinTolerance({ gainM: 50 }, { gainM: 51 }));
  assert.ok(!withinTolerance({ sunsetMs: null }, { sunsetMs: 0 }));
});

test('NaN and Infinity match only themselves', () => {
  assert.equal(difference('nearestM', NaN, NaN), 0);
  assert.equal(difference('nearestM', Infinity, Infinity), 0);
  assert.equal(difference('nearestM', Infinity, 5), Infinity);
  assert.equal(difference('nearestM', NaN, 5), Infinity);
});

test('a bearing just below 360 is close to 0', () => {
  assert.ok(difference('bearingDeg', 359.999999, 0) < 1e-5);
});

test('perturbed maths moves the last bits, keeps zero exact and is undone afterwards', () => {
  const sin = Math.sin;
  const [moved, zero] = withPerturbedMath(() => 1, () => [Math.sin(1), Math.cos(0)]);
  assert.notEqual(moved, sin(1));
  assert.ok(Math.abs(moved - sin(1)) < 1e-15);
  assert.equal(zero, 1);
  assert.equal(Math.sin, sin);
  assert.throws(() => withPerturbedMath(() => 1, () => { throw new Error('x'); }));
  assert.equal(Math.sin, sin);
});
