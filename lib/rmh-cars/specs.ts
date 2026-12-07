/**
 * The coachbuilder's figures for each body in the RMH family, read off the
 * same cross-sections the 3D hull is lofted from (`lib/rideshare/cars.ts`).
 *
 * Nothing here is typed in by hand: change a roofline in the geometry and the
 * model page's dimension table, its drawn elevation and the 3D stage all move
 * together. Pure and client-safe, so it is unit-tested.
 */
import type { CarBodySpec } from '@/lib/rideshare/cars';

export interface BodyDimensions {
  /** Overall length, metres. */
  length: number;
  /** Overall width (twice the widest half-width), metres. */
  width: number;
  /** Highest point above the ground: the crown, or the rotor mast. Metres. */
  height: number;
  /** Distance between the first and last axle, metres. */
  wheelbase: number;
  /** Wheel diameter (largest axle), metres. */
  wheel: number;
  /** Track, wheel centre to wheel centre across the car. 0 for a single-track body. Metres. */
  track: number;
  /** Rotor disc diameter, metres, or null. */
  rotor: number | null;
}

const round2 = (n: number) => Math.round(n * 100) / 100;

export function bodyDimensions(spec: CarBodySpec): BodyDimensions {
  const halfWidth = spec.sections.reduce((m, s) => Math.max(m, s.halfWidth), 0);
  const crown = spec.sections.reduce((m, s) => Math.max(m, s.top), 0);
  const ts = spec.axles.map((a) => a.t);
  const wheelbase = ts.length > 1 ? (Math.max(...ts) - Math.min(...ts)) * spec.length : 0;
  return {
    length: round2(spec.length),
    width: round2(halfWidth * 2),
    height: round2(Math.max(crown, spec.rotor?.y ?? 0)),
    wheelbase: round2(wheelbase),
    wheel: round2(spec.axles.reduce((m, a) => Math.max(m, a.radius), 0) * 2),
    track: round2(spec.axles.reduce((m, a) => Math.max(m, a.halfTrack), 0) * 2),
    rotor: spec.rotor ? round2(spec.rotor.radius * 2) : null,
  };
}

/** Metres for the dimension table: two decimals, a thin space and "m". */
export function formatMetres(m: number): string {
  return `${m.toFixed(2)} m`;
}
