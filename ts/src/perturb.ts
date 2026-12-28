/**
 * Every language has its own sin, cos, atan2 and so on, and they may differ in the last bit. This
 * module runs the same TypeScript with those functions pushed 1 or 2 units in the last place (ulp).
 * It answers two questions before any Rust exists: how large a tolerance is honest, and which cases
 * sit on a knife edge, where the last bit decides between two different answers.
 *
 * Like a real maths library, a pushed function gives the same result for the same arguments, and
 * stays exact at zero (cos 0 = 1).
 */
import type { Rng } from './prng.ts';

const NAMES = ['sin', 'cos', 'tan', 'acos', 'atan2', 'hypot'] as const;

/** How many ulp to move a result: a whole number from -2 to 2. */
type Push = (fn: number, a: number, b: number) => number;

const float = new Float64Array(1);
const words = new Uint32Array(float.buffer); // low word first on every machine Node runs on

/**
 * Moves x by exactly `steps` representable numbers, away from zero for positive steps. Multiplying by
 * 1 + 2^-52 is not enough: for about half of all numbers that skips the direct neighbour.
 */
export function nudge(x: number, steps: number): number {
  if (steps === 0 || x === 0 || !Number.isFinite(x)) return x;
  float[0] = x;
  const low = words[0] + steps;
  words[0] = low;
  if (low < 0) words[1] -= 1;
  else if (low > 0xffffffff) words[1] += 1;
  return float[0];
}

const bits = new DataView(new ArrayBuffer(16));

function mixedPush(salt: number): Push {
  return (fn, a, b) => {
    bits.setFloat64(0, a);
    bits.setFloat64(8, b);
    let h = Math.imul(salt ^ fn, 0x9e3779b1);
    for (let i = 0; i < 16; i += 4) {
      h = Math.imul(h ^ (h >>> 15) ^ bits.getInt32(i), 0x85ebca6b);
    }
    return (((h ^ (h >>> 13)) >>> 0) % 3) - 1;
  };
}

/** None of the ported code calls these functions with more than two arguments. */
export function withPerturbedMath<T>(push: Push, run: () => T): T {
  const math = Math as unknown as Record<string, (a: number, b: number) => number>;
  const originals = NAMES.map((name) => math[name]);
  NAMES.forEach((name, i) => {
    const original = originals[i];
    math[name] = (a, b = 0) => {
      const exact = original(a, b);
      return a === 0 && b === 0 ? exact : nudge(exact, push(i, a, b));
    };
  });
  try {
    return run();
  } finally {
    NAMES.forEach((name, i) => (math[name] = originals[i]));
  }
}

/** Everything 1 ulp down, 1 up, 2 down, 2 up, then random mixtures of -1, 0 and 1. */
export function perturbedRuns<T>(rng: Rng, run: () => T): T[] {
  const mixed = Array.from({ length: 4 }, () => mixedPush(rng.int(0, 0x7fffffff)));
  return [() => -1, () => 1, () => -2, () => 2, ...mixed].map((push) => withPerturbedMath(push, run));
}
