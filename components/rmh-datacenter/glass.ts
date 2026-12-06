/**
 * The stained-glass encodings, in one place, so a colour means the same thing on every page.
 *
 * PUE glazes sapphire at or under 1.10, emerald up to the 1.20 target and ruby above it. The fleet's committed
 * capacity is weighted by contracted power, for the same reason the fleet PUE is.
 */
import { CAMPUSES, PUE_TARGET, TOTAL_MW, type Campus } from '@/lib/datacenter/campuses';
import type { RoseLobe } from './ornament';

export function pueGlass(pue: number): RoseLobe['glass'] {
  if (pue <= 1.1) return 'sapphire';
  if (pue <= PUE_TARGET) return 'emerald';
  return 'ruby';
}

/** Committed capacity across the estate, 0…1, weighted by contracted megawatts. */
export const FLEET_COMMITTED = CAMPUSES.reduce((n, c) => n + c.committed * c.megawatts, 0) / TOTAL_MW;

/** The rose window's lobes: one per campus, glazed by its PUE. */
export function campusLobes(campuses: Campus[] = CAMPUSES): RoseLobe[] {
  return campuses.map((c) => ({ code: c.code, glass: pueGlass(c.pue) }));
}
