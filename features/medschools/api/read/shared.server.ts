/**
 * What the public read loaders share: the school and cycle lookups and the query parsers.
 */
import { db } from '@/lib/db.server';
import { SCHOOL_SLUG_RE } from '../../engine/school-slug';
import { CHARTED_TYPES, applyKFloor, resolveCycleYear, type CountCell } from '../../engine/public-read';
import { floorWhere } from '../../engine/floor';
import { parsePrograms, programsFromLegacy } from '../../engine/programs';
import type { MedEventType, MedProgram, MedSource } from '../../engine/types';
import type { MedChartedTypeId, MedDegreeId, MedProgramFilter } from '../../medschools.contract';

/**
 * Anonymous read loaders for the public pages (spec §6, §10). Every database read has an explicit `select`
 * (or is a count / groupBy): `inState`, `dedupeHash`, `ingestedAt` and `cursorPostHash` are never selected.
 * None of these reads a session, so a body is identical for every viewer (it is cached publicly).
 */

export const CHARTED = CHARTED_TYPES as readonly MedChartedTypeId[];
export const OTHER_TOTAL_TYPES = ['WITHDRAWN', 'HOLD'] as const;
export const day = (d: Date): string => d.toISOString().slice(0, 10);

/** O5: ALL reads both programs; null-program events are never in a count row (the column is not nullable). */
export const programsOf = (p: MedProgramFilter | undefined): MedProgram[] =>
  p === 'REG' ? ['REG'] : p === 'PHD' ? ['PHD'] : ['REG', 'PHD'];

export interface RawCell extends CountCell {
  eventType: MedEventType;
}

/**
 * Floor each row, then sum rows of the same (source, date, eventType): that is REG + PHD within one source.
 * Never sums across sources. `contributors` of a summed RMH cell is the sum of the kept rows' contributors.
 */
export function sumPrograms(rows: readonly RawCell[], today: string): RawCell[] {
  const out = new Map<string, RawCell>();
  for (const r of applyKFloor(rows, today) as RawCell[]) {
    const key = `${r.source}|${r.date}|${r.eventType}`;
    const prev = out.get(key);
    if (!prev) out.set(key, { ...r });
    else {
      prev.count += r.count;
      prev.contributors =
        prev.contributors === null || r.contributors === null ? null : prev.contributors + r.contributors;
    }
  }
  return [...out.values()];
}

/** Invalid school URLs return 404 before querying Postgres. */
export async function findSchool(slug: string) {
  if (!SCHOOL_SLUG_RE.test(slug)) return null;
  return db.medSchool.findFirst({
    where: { slug, active: true },
    select: {
      id: true,
      slug: true,
      name: true,
      shortName: true,
      degree: true,
      city: true,
      state: true,
      website: true,
      interviewFormat: true,
      interviewType: true,
    },
  });
}

async function latestCycleWith(
  where: { schoolId?: string; eventType?: MedEventType },
  now: Date,
): Promise<number | null> {
  // Floored too: a suppressed RMH row must not move the cycle the pages show.
  const r = await db.medCycleCount.findFirst({
    where: { ...where, ...floorWhere(now) },
    orderBy: { cycleYear: 'desc' },
    select: { cycleYear: true },
  });
  return r?.cycleYear ?? null;
}

/**
 * The one cycle the site shows, resolved the same way for the index, today, and every per-school read: the newest
 * cycle with a floored INTERVIEW row anywhere, capped at the June 1 rollover, unless the caller asked for one. A school
 * is never given its own newest cycle: with nothing this cycle it shows the empty state, not last cycle's figures.
 */
export async function siteCycleYear(now: Date, requested?: number): Promise<number> {
  return resolveCycleYear({
    ...(requested !== undefined ? { requested } : {}),
    latestWithData: await latestCycleWith({ eventType: 'INTERVIEW' }, now),
    now,
  });
}

/**
 * The program set a list or live query names: `programs`, else the older `degree` and `program` mapped onto it, else
 * every program. Pure; the one place the readers turn query parameters into a set.
 */
export const setOf = (q: {
  programs?: string | undefined;
  degree?: MedDegreeId | undefined;
  program?: string | undefined;
}) =>
  (q.programs ? parsePrograms(q.programs) : undefined) ??
  programsFromLegacy(q.degree, q.program === 'REG' || q.program === 'PHD' ? q.program : 'ALL');

/** The reader's source choice as the source it puts first (`engine/source-pref.ts`); absent is the plain order. */
export const preferOf = (v: 'cycletrack' | 'admit' | undefined): MedSource | undefined =>
  v === 'admit' ? 'ADMIT' : v === 'cycletrack' ? 'CYCLETRACK' : undefined;

/** `CA,NY` -> the codes, deduped and sorted (the schema has checked each one). */
export const statesOf = (v: string | undefined): string[] | undefined =>
  v ? [...new Set(v.split(','))].sort() : undefined;
