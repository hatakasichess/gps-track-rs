import assert from 'node:assert/strict';
import { test } from 'node:test';
import { Rng } from '../src/prng.ts';

const take = (rng: Rng, n: number) => Array.from({ length: n }, () => rng.next());

test('the sequence depends only on the seed', () => {
  assert.deepEqual(take(new Rng(5), 20), take(new Rng(5), 20));
  assert.notDeepEqual(take(new Rng(5), 20), take(new Rng(6), 20));
});

test('seed, stream and item number each give their own sequence', () => {
  const firsts = [[1, 1, 0], [1, 1, 1], [1, 2, 0], [2, 1, 0]].map(([s, t, i]) => Rng.forItem(s, t, i).next());
  assert.equal(new Set(firsts).size, 4);
});

test('numbers stay in range and fill it', () => {
  const rng = new Rng(1);
  const values = take(rng, 10_000);
  assert.ok(values.every((v) => v >= 0 && v < 1));
  const mean = values.reduce((sum, v) => sum + v, 0) / values.length;
  assert.ok(Math.abs(mean - 0.5) < 0.02, String(mean));
  const dice = new Set(Array.from({ length: 1000 }, () => rng.int(1, 6)));
  assert.deepEqual([...dice].sort(), [1, 2, 3, 4, 5, 6]);
});
