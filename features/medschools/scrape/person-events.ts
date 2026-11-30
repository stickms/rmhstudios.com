/**
 * Server-only writer for `med_admit_person_event`: one Admit member's dated interview and decision events under a stable pseudonym
 * (`HistoryEvent.personKey`), the input of the school-to-school flows. Nothing here sees a user id; the table has no
 * relation to `med_cycle_event` or `med_admit_member`, and only the flows loader ever reads it.
 *
 * One row per (person, school, cycle, type). The earliest calendar day (UTC) wins, like the event writer.
 */
import { PERSON_EVENT_TYPES } from '../engine/flows';
import type { MedEventType, MedProgram } from '../engine/types';
import type { MedPrisma } from './types';

export interface PersonCandidate {
  personHash: string;
  schoolId: string;
  cycleYear: number;
  program: MedProgram | null;
  eventType: MedEventType;
  occurredAt: Date;
}

const CHUNK = 500;
/** Person rows are kept for the current cycle year and this many before it. */
export const PERSON_CYCLES_KEPT = 3;
const dayOf = (d: Date): string => d.toISOString().slice(0, 10);
const keyOf = (r: { personHash: string; schoolId: string; cycleYear: number; eventType: string }): string =>
  `${r.personHash}|${r.schoolId}|${r.cycleYear}|${r.eventType}`;

/** Write the unseen interview and decision rows and move a stored one earlier; returns the number of rows created. */
export async function commitPersonEvents(prisma: MedPrisma, rows: PersonCandidate[]): Promise<number> {
  const merged = new Map<string, PersonCandidate>();
  for (const r of rows) {
    if (!PERSON_EVENT_TYPES.includes(r.eventType)) continue;
    const k = keyOf(r);
    const prior = merged.get(k);
    if (!prior || dayOf(r.occurredAt) < dayOf(prior.occurredAt)) merged.set(k, r);
  }
  if (merged.size === 0) return 0;

  const people = [...new Set([...merged.values()].map((r) => r.personHash))];
  const stored = new Map<string, { id: string; occurredAt: Date }>();
  for (let i = 0; i < people.length; i += CHUNK) {
    const found = await prisma.medAdmitPersonEvent.findMany({
      where: { personHash: { in: people.slice(i, i + CHUNK) }, eventType: { in: [...PERSON_EVENT_TYPES] } },
    });
    for (const f of found) stored.set(keyOf(f), { id: f.id, occurredAt: f.occurredAt });
  }

  const fresh: PersonCandidate[] = [];
  for (const [k, r] of merged) {
    const prior = stored.get(k);
    if (!prior) {
      fresh.push(r);
      continue;
    }
    if (dayOf(r.occurredAt) < dayOf(prior.occurredAt)) {
      await prisma.medAdmitPersonEvent.update({ where: { id: prior.id }, data: { occurredAt: r.occurredAt } });
    }
  }
  if (fresh.length === 0) return 0;
  const res = await prisma.medAdmitPersonEvent.createMany({
    data: fresh.map((r) => ({
      personHash: r.personHash,
      schoolId: r.schoolId,
      cycleYear: r.cycleYear,
      program: r.program,
      eventType: r.eventType,
      occurredAt: r.occurredAt,
    })),
    skipDuplicates: true,
  });
  return res.count;
}

/** Delete rows older than the kept cycle years; `currentCycleYear` is the cycle in progress. */
export async function prunePersonEvents(prisma: MedPrisma, currentCycleYear: number): Promise<number> {
  const res = await prisma.medAdmitPersonEvent.deleteMany({
    where: { cycleYear: { lt: currentCycleYear - (PERSON_CYCLES_KEPT - 1) } },
  });
  return res.count;
}
