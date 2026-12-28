import assert from 'node:assert/strict';
import { test } from 'node:test';
import { difference, withinTolerance } from '../src/compare.ts';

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
