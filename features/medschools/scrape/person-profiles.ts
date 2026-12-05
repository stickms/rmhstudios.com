/**
 * Server-only writer for `med_admit_person_profile`: one Admit member's captured profile under the same pseudonym as
 * `med_admit_person_event`. The caller passes the profile only after `stripIdentifiers` (adapters/admit/profile-fields),
 * so nothing here sees a user id, a name, an image or a link. One row per person; a later fetch overwrites it.
 */
import { cycleYearOf } from '../engine/cycle';
import type { MedProgram } from '../engine/types';
import type { MedPrisma } from './types';

/**
 * Process-level breaker for profile capture: when a run ends with the configured fields refused (`extrasDisabled`), no
 * job asks settled members for profiles again for a day (or until the worker restarts, which is also when the field list
 * can have changed). Without it every run would refetch every member for nothing and spend the day's lookup quota.
 */
const BROKEN_FOR_MS = 24 * 3_600_000;
let brokenUntil = 0;
export const markProfilesBroken = (now: Date): void => {
  brokenUntil = now.getTime() + BROKEN_FOR_MS;
};
export const profilesBroken = (now: Date): boolean => now.getTime() < brokenUntil;
export const resetProfilesBroken = (): void => {
  brokenUntil = 0;
};

export interface PersonProfileInput {
  personHash: string;
  program: MedProgram | null;
  cycleYear: number;
  stats: { gpa: number | null; mcat: number | null };
  profile: Record<string, unknown>;
}

/** The cycle year a fetched profile belongs to: its newest history event's, else the cycle in progress. */
export function profileCycleYear(history: readonly { cycleYear: number }[], now: Date): number {
  return history.length > 0 ? Math.max(...history.map((h) => h.cycleYear)) : cycleYearOf(now, 'SECONDARY');
}

export async function commitPersonProfile(prisma: MedPrisma, row: PersonProfileInput, now: Date): Promise<void> {
  const data = {
    program: row.program,
    cycleYear: row.cycleYear,
    gpa: row.stats.gpa,
    mcat: row.stats.mcat,
    profile: row.profile,
    fetchedAt: now,
  };
  await prisma.medAdmitPersonProfile.upsert({
    where: { personHash: row.personHash },
    create: { personHash: row.personHash, ...data },
    update: data,
  });
}
