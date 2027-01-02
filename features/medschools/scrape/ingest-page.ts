/**
 * Writes one parsed CycleTrack school page into MedCycleCount.
 *
 * Only (program, cycleYear) tables that are present on the page are
 * reconciled. A table missing from the page is not zero: its stored rows stay
 * untouched. A table present with no rows is an observed empty table and may
 * delete stale rows for that program and cycle.
 */
import { diffCounts, type CountRow } from '../engine/diff';
import { updateGrouped } from './bulk';
import type { MedDb } from './types';
import type { ParsedSchoolPage } from './adapters/cycletrack';

const toDbDate = (date: string): Date => new Date(`${date}T00:00:00.000Z`);
const fromDbDate = (d: Date): string => d.toISOString().slice(0, 10);

export async function ingestSchoolPage(
  db: MedDb,
  schoolId: string,
  page: ParsedSchoolPage,
): Promise<{
  created: number;
  updated: number;
  deleted: number;
}> {
  // One table for each program and cycle; of two, the last counts.
  const tables = [...new Map(page.tables.map((t) => [`${t.program}|${t.cycleYear}`, t])).values()];
  const fresh: CountRow[] = [];
  const changed: Array<{ id: string; data: { count: number } }> = [];
  const gone: string[] = [];

  // Every table of the page in one read; each is compared with its own rows below.
  const stored = await db.medCycleCount.findMany({
    where: {
      schoolId,
      source: 'CYCLETRACK',
      program: { in: [...new Set(tables.map((t) => t.program))] },
      cycleYear: { in: [...new Set(tables.map((t) => t.cycleYear))] },
    },
  });
  for (const table of tables) {
    const existing: CountRow[] = stored
      .filter((r) => r.program === table.program && r.cycleYear === table.cycleYear)
      .map((r) => ({
        id: r.id,
        program: r.program,
        cycleYear: r.cycleYear,
        date: fromDbDate(r.date),
        eventType: r.eventType,
        count: r.count,
      }));
    const incoming: CountRow[] = table.counts.map((c) => ({
      program: c.program,
      cycleYear: c.cycleYear,
      date: c.date,
      eventType: c.eventType,
      count: c.count,
    }));
    const { toCreate, toUpdate, toDelete } = diffCounts(existing, incoming);
    fresh.push(...toCreate);
    changed.push(...toUpdate.map((r) => ({ id: r.id, data: { count: r.count } })));
    gone.push(...toDelete);
  }

  if (fresh.length > 0) {
    await db.medCycleCount.createMany({
      data: fresh.map((r) => ({
        schoolId,
        program: r.program,
        cycleYear: r.cycleYear,
        date: toDbDate(r.date),
        eventType: r.eventType,
        source: 'CYCLETRACK',
        count: r.count,
        contributors: null,
      })),
      // Defence in depth: two runs racing on the same keys must not fail on a unique violation.
      skipDuplicates: true,
    });
  }
  await updateGrouped(db.medCycleCount, changed);
  if (gone.length > 0) await db.medCycleCount.deleteMany({ where: { id: { in: gone } } });
  return { created: fresh.length, updated: changed.length, deleted: gone.length };
}
