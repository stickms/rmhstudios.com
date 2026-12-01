/**
 * Server-only writer for `med_admit_person_profile`: one Admit member's captured profile under the same pseudonym as
 * `med_admit_person_event`. The caller passes the profile only after `stripIdentifiers` (adapters/admit/profile-fields),
 * so nothing here sees a user id, a name, an image or a link. One row per person; a later fetch overwrites it.
 */
import { cycleYearOf } from '../engine/cycle';
import type { MedProgram } from '../engine/types';
import type { MedPrisma } from './types';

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
