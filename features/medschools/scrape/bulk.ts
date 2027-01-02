/**
 * Writes for many rows at once. An import that waits for the database once per row spends its time on round trips, so
 * these read what is stored once, insert what is new in one statement, and update the rows that get the same values
 * together.
 */
import type { MedDb, MedSchoolFactRow } from './types';

/** Ids in one statement: see `lib/db/batch.server.ts` for why the list has an end. */
const MAX_IDS = 500;

/** JSON with sorted keys, so a stored JSONB value (key order is the database's) compares to a fresh one. */
export function stable(v: unknown): string {
  if (v instanceof Date) return `@${v.getTime()}`;
  if (v === null || typeof v !== 'object') return JSON.stringify(v) ?? 'null';
  if (Array.isArray(v)) return `[${v.map(stable).join(',')}]`;
  const o = v as Record<string, unknown>;
  return `{${Object.keys(o)
    .sort()
    .map((k) => `${JSON.stringify(k)}:${stable(o[k])}`)
    .join(',')}}`;
}

/** One update for each different `data`, over all the rows that get it. Returns the number of rows changed. */
export async function updateGrouped<D extends object>(
  table: { updateMany(args: { where: { id: { in: string[] } }; data: D }): Promise<{ count: number }> },
  changes: readonly { id: string; data: D }[],
): Promise<number> {
  const groups = new Map<string, { data: D; ids: string[] }>();
  for (const { id, data } of changes) {
    const key = stable(data);
    const group = groups.get(key);
    if (group) group.ids.push(id);
    else groups.set(key, { data, ids: [id] });
  }
  let changed = 0;
  for (const { data, ids } of groups.values())
    for (let i = 0; i < ids.length; i += MAX_IDS)
      changed += (await table.updateMany({ where: { id: { in: ids.slice(i, i + MAX_IDS) } }, data })).count;
  return changed;
}

/** A fact as an import has it: every column but the id. */
export type FactInput = Omit<MedSchoolFactRow, 'id'>;

/** The fact's unique key. */
const factKey = (f: FactInput): string => `${f.schoolId}|${f.program}|${f.cycleYear}|${f.kind}|${f.source}`;

/**
 * Make the stored facts equal these. `where` is the import's own part of the table and has to cover every fact given.
 * Of two facts with one key the last wins. Nothing is deleted: `stale` has the ids in that part that no fact named.
 */
export async function saveFacts(
  db: Pick<MedDb, 'medSchoolFact'>,
  where: Record<string, unknown>,
  facts: readonly FactInput[],
): Promise<{ stale: string[] }> {
  const wanted = new Map(facts.map((f) => [factKey(f), f]));
  const stale: string[] = [];
  const changes: { id: string; data: Partial<FactInput> }[] = [];
  for (const row of await db.medSchoolFact.findMany({ where })) {
    const key = factKey(row);
    const fact = wanted.get(key);
    if (!fact) {
      stale.push(row.id);
      continue;
    }
    wanted.delete(key);
    const columns = Object.keys(fact) as (keyof FactInput)[];
    const differ = columns.filter((c) => stable(fact[c]) !== stable(row[c]));
    if (differ.length > 0) changes.push({ id: row.id, data: Object.fromEntries(differ.map((c) => [c, fact[c]])) });
  }
  // Two runs racing on the same keys must not fail on a unique violation.
  if (wanted.size > 0) await db.medSchoolFact.createMany({ data: [...wanted.values()], skipDuplicates: true });
  await updateGrouped(db.medSchoolFact, changes);
  return { stale };
}
