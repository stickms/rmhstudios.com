/**
 * The live feed and today's page.
 */
import { db } from '@/lib/db.server';
import {
  decodeLiveCursor,
  encodeLiveCursor,
  searchSchools,
  pickPrimary,
  truncateToMinute,
} from '../../engine/public-read';
import { floorWhere, publicSum } from '../../engine/floor';
import { slugsOf } from '../../engine/mine';
import { isAllPrograms, parsePrograms, programPair, type ProgramKey } from '../../engine/programs';
import type { MedEventType, MedSource } from '../../engine/types';
import type { MedLiveRes, MedTodayRes } from '../../medschools.contract';
import type { LiveQuery, TodayQuery } from '../read-schemas';
import { day, programsOf, siteCycleYear, statesOf } from './shared.server';
import { liveWaveDays } from './activity.server';

/**
 * The live feed's program filter for a program set: (degree, program) pairs; every program on (or no set) is no
 * filter, and includes the events that did not report a program. Shared with the live summary.
 */
export function liveProgramWhere(set: readonly ProgramKey[] | undefined) {
  return set && !isAllPrograms(set)
    ? [
        {
          OR: set.map((k) => {
            const p = programPair(k);
            return { program: p.program, school: { degree: p.degree } };
          }),
        },
      ]
    : [];
}

/** `CA,NY` -> the codes, deduped and sorted; for the live summary. */
export const liveStatesOf = statesOf;

/** The active schools a search names (`searchSchools`: names, aliases, acronyms, city, state, degree, typos). */
async function schoolIdsMatching(text: string): Promise<string[]> {
  const rows = await db.medSchool.findMany({
    where: { active: true },
    select: {
      id: true,
      slug: true,
      name: true,
      shortName: true,
      city: true,
      state: true,
      degree: true,
      aliases: { select: { sourceKey: true } },
    },
  });
  return searchSchools(
    rows.map((r) => ({ ...r, terms: (r.aliases ?? []).map((a) => a.sourceKey) })),
    text,
  ).map((r) => r.id);
}

export async function getLive(q: LiveQuery, now: Date = new Date()): Promise<MedLiveRes> {
  const limit = q.limit ?? 50;
  const cursor = q.cursor ? decodeLiveCursor(q.cursor) : null;
  const legacyProgram = q.program ?? 'ALL';
  const set = q.programs ? parsePrograms(q.programs) : undefined;
  const types = q.types ? q.types.split(',').map((w) => w.toUpperCase() as MedEventType) : undefined;
  // The program filter: a set maps to (degree, program) pairs; every program on is no filter and includes the events
  // that did not report one. The older `program` / `degree` parameters keep their meaning when no set is given.
  const programWhere = liveProgramWhere(set);
  const legacyWhere =
    set || legacyProgram === 'ALL' ? {} : legacyProgram === 'NONE' ? { program: null } : { program: legacyProgram };
  const text = q.q?.trim();
  // The index's matcher (`searchSchools`: any name a source knows the school by, its acronyms, city and state, with a
  // typo or two, the best tier only), run over the active schools (a couple of hundred rows); "NC" is the state.
  const textWhere = text ? [{ school: { id: { in: await schoolIdsMatching(text) } } }] : [];
  // "My cycle" / "My lists": an explicit slug list (user-independent); with `school` too, the two intersect.
  const schoolsWhere = q.schools ? [{ school: { slug: { in: slugsOf(q.schools) } } }] : [];
  const and = [...programWhere, ...textWhere, ...schoolsWhere];
  const rows = await db.medCycleEvent.findMany({
    where: {
      // RMH events are never public one by one (D5); they reach the public only as floored counts.
      source: { in: ['ADMIT', 'SDN'] },
      ...(types ? { eventType: { in: types } } : q.type ? { eventType: q.type } : {}),
      ...legacyWhere,
      // A school's own degree wins over a contradicting `degree`; a program set carries its own degrees.
      school: {
        active: true,
        ...(q.school ? { slug: q.school } : !set && q.degree ? { degree: q.degree } : {}),
        ...(q.state ? { state: { in: statesOf(q.state) } } : {}),
      },
      ...(cursor
        ? {
            OR: [
              { occurredAt: { lt: cursor.occurredAt } },
              { occurredAt: { equals: cursor.occurredAt }, id: { lt: cursor.id } },
            ],
          }
        : {}),
      ...(and.length > 0 ? { AND: and } : {}),
    },
    select: {
      id: true,
      eventType: true,
      program: true,
      occurredAt: true,
      source: true,
      school: { select: { slug: true, shortName: true, name: true, degree: true, city: true, state: true } },
    },
    orderBy: [{ occurredAt: 'desc' }, { id: 'desc' }],
    take: limit + 1,
  });
  const page = rows.slice(0, limit);
  const last = page[page.length - 1];
  const waveDays = await liveWaveDays(page, now);
  return {
    events: page.map((r) => ({
      id: r.id,
      eventType: r.eventType,
      program: r.program,
      school: {
        slug: r.school.slug,
        shortName: r.school.shortName,
        name: r.school.name,
        degree: r.school.degree,
        city: r.school.city,
        state: r.school.state,
      },
      occurredAt: truncateToMinute(r.occurredAt),
      source: r.source as 'ADMIT' | 'SDN',
      wave: r.eventType === 'INTERVIEW' && (waveDays.get(r.school.slug)?.has(day(r.occurredAt)) ?? false),
    })),
    nextCursor: rows.length > limit && last ? encodeLiveCursor({ occurredAt: last.occurredAt, id: last.id }) : null,
    asOf: now.toISOString(),
  };
}

export async function getToday(q: TodayQuery, now: Date = new Date()): Promise<MedTodayRes> {
  const program = q.program ?? 'ALL';
  const cycleYear = await siteCycleYear(now);
  const today = day(now);
  const where = {
    cycleYear,
    eventType: 'INTERVIEW' as const,
    program: { in: programsOf(program) },
    school: { active: true, ...(q.degree ? { degree: q.degree } : {}) },
    // Positive on the figure the public sees: the published count for RMH, `count` for the rest. Combined with the
    // floor under AND, because each is an OR.
    AND: [
      floorWhere(now),
      {
        OR: [
          { source: { not: 'RMH' as const }, count: { gt: 0 } },
          { source: 'RMH' as const, publishedCount: { gt: 0 } },
        ],
      },
    ],
  };
  const latest = await db.medCycleCount.findFirst({
    where: { ...where, date: { lte: new Date(`${today}T00:00:00Z`) } },
    orderBy: { date: 'desc' },
    select: { date: true },
  });
  if (!latest) return { date: null, isToday: false, program, schools: [] };
  const rows = await db.medCycleCount.findMany({
    where: { ...where, date: latest.date },
    select: {
      schoolId: true,
      source: true,
      count: true,
      publishedCount: true,
      school: { select: { slug: true, shortName: true, name: true, city: true, state: true } },
    },
  });
  const bySchool = new Map<string, { school: (typeof rows)[number]['school']; counts: Map<MedSource, number> }>();
  for (const r of rows) {
    const e = bySchool.get(r.schoolId) ?? { school: r.school, counts: new Map<MedSource, number>() };
    e.counts.set(r.source, (e.counts.get(r.source) ?? 0) + publicSum(r.source, r));
    bySchool.set(r.schoolId, e);
  }
  const schools = [...bySchool.values()].flatMap(({ school, counts }) => {
    const source = pickPrimary(counts.keys());
    return source ? [{ ...school, count: counts.get(source) ?? 0, source }] : [];
  });
  schools.sort((a, b) => b.count - a.count || a.name.localeCompare(b.name));
  const date = day(latest.date);
  return { date, isToday: date === today, program, schools };
}
