/** Tolerances and the comparison rule. The Rust test uses the same numbers (they are in the case file). */
import type { Fields } from './reference.ts';

/** Largest allowed absolute difference. A field that is not listed must be equal. */
export const TOLERANCE: Record<string, number> = {
  distanceM: 1e-6,
  nearestM: 1e-6,
  nearestLon: 1e-10,
  nearestLat: 1e-10,
  bearingDeg: 1e-4,
  alongM: 1e-6,
  lastPassM: 1e-6,
  totalM: 1e-6,
  offsetM: 1e-6,
  returnHours: 1e-9,
  finishHours: 1e-9,
  sunsetMs: 0.01
};

/** Absolute difference; 0 for equal values (NaN equals NaN), Infinity where no tolerance can apply. */
export function difference(field: string, a: Fields[string], b: Fields[string]): number {
  if (Object.is(a, b) || a === b) return 0;
  if (typeof a !== 'number' || typeof b !== 'number') return Infinity;
  let d = Math.abs(a - b);
  if (field === 'bearingDeg') d = Math.min(d, 360 - d); // 359.99999 and 0 are neighbours
  return Number.isNaN(d) ? Infinity : d;
}

export function withinTolerance(a: Fields, b: Fields): boolean {
  return Object.keys(a).every((k) => difference(k, a[k], b[k]) <= (TOLERANCE[k] ?? 0));
}
