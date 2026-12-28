/** Runs the unmodified app code on generated inputs and collects everything the Rust port must return. */
import {
  calculateBearing,
  distanceToPolylineMeters
} from '../vendor/alatoo-guard/src/utils/geo.ts';
import {
  computeSunsetMs,
  effectiveTrailDistance,
  estimateHoursToFinish,
  estimateReturnHours,
  INITIAL_OFF_TRAIL_STATE,
  isLoopTrack,
  nextOffTrailState,
  summarizeBreadcrumbs,
  trackProgress,
  turnBackStatus
} from '../vendor/alatoo-guard/src/utils/trailSafety.ts';
import type { LonLat, OffTrailInput, Query, SunInput, TrackInput } from './generate.ts';

export type Fields = Record<string, number | boolean | string | null>;

export function trackFields(track: TrackInput): Fields {
  const points = track.polyline.map(([lon, lat], i) => ({ lat, lon, alt: track.alt[i] }));
  const { distanceM, gainM } = summarizeBreadcrumbs(points);
  return { isLoop: isLoopTrack(track.polyline), distanceM, gainM };
}

export function queryFields(polyline: LonLat[], query: Query): Fields {
  const point = { lat: query.lat, lon: query.lon };
  const nearest = distanceToPolylineMeters(point, polyline);
  const progress = trackProgress(point, polyline);
  const loop = isLoopTrack(polyline);
  return {
    nearestM: nearest.distanceMeters,
    nearestLon: nearest.nearestPoint[0],
    nearestLat: nearest.nearestPoint[1],
    // Towards the first point, not the nearest one: that can be the same place, where a bearing is noise.
    bearingDeg: polyline.length ? calculateBearing(point.lat, point.lon, polyline[0][1], polyline[0][0]) : null,
    alongM: progress.alongM,
    lastPassM: progress.lastPassM ?? null,
    totalM: progress.totalM,
    offsetM: progress.offsetM,
    returnHours: estimateReturnHours(progress, query.estimatedHours, loop),
    finishHours: estimateHoursToFinish(progress, query.estimatedHours, loop)
  };
}

export function offTrailFields(input: OffTrailInput): Fields[] {
  let state = INITIAL_OFF_TRAIL_STATE;
  return input.fixes.map((fix) => {
    const next = nextOffTrailState(state, fix.distanceM, fix.accuracyM, fix.nowMs);
    state = next.state;
    return { effectiveM: effectiveTrailDistance(fix.distanceM, fix.accuracyM), ...state, alert: next.alert };
  });
}

export function sunsetFields(input: SunInput): Fields {
  return { sunsetMs: computeSunsetMs(input.lat, input.lon, input.dayMs) };
}

/**
 * The turn-back check gets its sunset as an input, not from the Rust sunset: the level flips exactly
 * at the boundary, so the last-bit difference of a cosine must not leak into it.
 */
export function turnBackCase(input: SunInput): { sunsetMs: number; nowMs: number; expected: Fields } {
  const sunsetMs = computeSunsetMs(input.lat, input.lon, input.dayMs) ?? input.dayMs;
  const { turnBackAtMs } = turnBackStatus(sunsetMs, input.returnHours, 0);
  const nowMs = turnBackAtMs + input.nowOffsetMs;
  return { sunsetMs, nowMs, expected: { ...turnBackStatus(sunsetMs, input.returnHours, nowMs) } };
}
