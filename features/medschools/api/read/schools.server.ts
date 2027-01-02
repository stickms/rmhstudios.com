/**
 * The school list, the school page and the share card.
 */
import { db } from '@/lib/db.server';
import {
  CHARTED_TYPES,
  K_FLOOR,
  filterSchools,
  floorSplit,
  pickPrimary,
  truncateToMinute,
} from '../../engine/public-read';
import { floorWhere, publicSum } from '../../engine/floor';
import { headlineFigures, type HeadlineFigure } from '../../engine/headline-figures';
import { classProfilesForSchool } from '../school-facts.server';
import { isAllPrograms, legacyOf, programPair, programsMatch, type ProgramKey } from '../../engine/programs';
import type { MedEventType, MedSource } from '../../engine/types';
import type { ListMedSchoolsRes, MedDegreeId, MedSourceId, MedSchoolDetailDto } from '../../medschools.contract';
import type { ListSchoolsQuery } from '../read-schemas';
import { buildSourceLinks } from '../source-links';
import { programLinksOf } from '../program-links.server';
import { findSchool, preferOf, programsOf, setOf, siteCycleYear, statesOf } from './shared.server';

export async function listSchools(q: ListSchoolsQuery, now: Date = new Date()): Promise<ListMedSchoolsRes> {
  const set: ProgramKey[] = setOf(q);
  const program = legacyOf(set).programFilter;
  const [all, cycleYear] = await Promise.all([
    db.medSchool.findMany({
      where: { active: true },
      select: {
        id: true,
        slug: true,
        name: true,
        shortName: true,
        degree: true,
        city: true,
        state: true,
        // The names the sources know a school by ("Keck School of Medicine of the University of Southern California"):
        // search only, never in the response.
        aliases: { select: { sourceKey: true } },
      },
      orderBy: { name: 'asc' },
    }),
    siteCycleYear(now),
  ]);
  const degreeOf = new Map(all.map((s) => [s.id, s.degree] as const));
  const sums = await db.medCycleCount.groupBy({
    by: ['schoolId', 'source', 'program'],
    where: {
      cycleYear,
      eventType: 'INTERVIEW',
      program: { in: [...new Set(set.map((k) => programPair(k).program))] },
      ...floorWhere(now),
    },
    _sum: { count: true, publishedCount: true },
  });
  // A school counts only the programs of its own degree that are in the set (an MD school never adds DO's).
  const bySchool = new Map<string, Map<MedSource, number>>();
  for (const s of sums) {
    const degree = degreeOf.get(s.schoolId);
    if (!degree || !programsMatch(set, degree, s.program)) continue;
    const list = bySchool.get(s.schoolId) ?? new Map<MedSource, number>();
    list.set(s.source, (list.get(s.source) ?? 0) + publicSum(s.source, s._sum));
    bySchool.set(s.schoolId, list);
  }
  const degrees = new Set(set.map((k) => programPair(k).degree));
  const searchable = all.map((s) => ({ ...s, terms: (s.aliases ?? []).map((a) => a.sourceKey) }));
  const filtered = filterSchools(searchable, { q: q.q, states: statesOf(q.state) }).filter((s) =>
    degrees.has(s.degree),
  );
  const [latest, accounted] = await Promise.all([latestPublicEvents(cycleYear, set), accountedBySchool(cycleYear)]);
  return {
    cycleYear,
    program,
    states: [...new Set(all.map((s) => s.state))].sort(),
    schools: filtered.map((s) => {
      const list = bySchool.get(s.id) ?? new Map<MedSource, number>();
      // The chosen source's sum where the school has one, else the primary order's first: one source, never a total.
      const primary = pickPrimary(list.keys(), preferOf(q.source));
      return {
        slug: s.slug,
        name: s.name,
        shortName: s.shortName,
        degree: s.degree,
        city: s.city,
        state: s.state,
        reported: primary ? { source: primary, count: list.get(primary) ?? 0 } : null,
        latest: latest.get(s.id) ?? null,
        accounted: accounted.get(s.id) ?? null,
      };
    }),
  };
}

/**
 * Admit's own interview total for each school and cycle (what its school page prints; the worker stores it per school
 * and cycle in `MedAdmitCycleTotal`) against the dated ADMIT interview events we hold (every program, null included:
 * "x of y interviews accounted for"). One count per school, one read of the totals; nothing about the viewer. A school
 * with no total (or a total of 0) has no entry. `of` is raised to `counted` when the page's total lags our events, so
 * the pair never reads as more than all of them.
 */
async function accountedBySchool(cycleYear: number): Promise<Map<string, { counted: number; of: number }>> {
  const [totals, held] = await Promise.all([
    db.medAdmitCycleTotal.findMany({
      where: { cycleYear, interviews: { gt: 0 } },
      select: { schoolId: true, interviews: true },
    }),
    db.medCycleEvent.groupBy({
      by: ['schoolId'],
      where: { cycleYear, source: 'ADMIT', eventType: 'INTERVIEW' },
      _count: { _all: true },
    }),
  ]);
  const counted = new Map(held.map((h) => [h.schoolId, h._count._all] as const));
  return new Map(
    totals.map((t) => {
      const n = counted.get(t.schoolId) ?? 0;
      return [t.schoolId, { counted: n, of: Math.max(t.interviews ?? 0, n) }] as const;
    }),
  );
}

/** One school's `accountedBySchool` entry (the school page's interview card). */
async function accountedFor(schoolId: string, cycleYear: number): Promise<{ counted: number; of: number } | null> {
  const [total, counted] = await Promise.all([
    db.medAdmitCycleTotal.findFirst({
      where: { schoolId, cycleYear, interviews: { gt: 0 } },
      select: { interviews: true },
    }),
    db.medCycleEvent.count({ where: { schoolId, cycleYear, source: 'ADMIT', eventType: 'INTERVIEW' } }),
  ]);
  return total ? { counted, of: Math.max(total.interviews ?? 0, counted) } : null;
}

/**
 * Each active school's newest public event of the cycle (owner 2026-11-24: the index shows it at the end of the row).
 * Exactly the events the live feed shows: Admit and SDN only (an RMH event is never public one by one, D5; it reaches
 * the public only as floored daily counts), active schools, the same program set (every program on also takes events
 * with no program). One `DISTINCT ON` over the cycle's rows. Nothing about the viewer is read, so the response stays
 * user-independent and cacheable. `dayOnly`: an event stored at exactly 00:00 UTC carries a calendar day, not a time
 * (the arrivals rule), so the page prints the day instead of a time ago.
 */
async function latestPublicEvents(
  cycleYear: number,
  set: ProgramKey[],
): Promise<Map<string, { eventType: MedEventType; occurredAt: string; dayOnly: boolean }>> {
  const all = isAllPrograms(set);
  const pairs = all ? [''] : set.map((k) => `${programPair(k).program}:${programPair(k).degree}`);
  const rows = await db.$queryRaw<{ schoolId: string; eventType: MedEventType; occurredAt: Date }[]>`
    SELECT DISTINCT ON (e."schoolId") e."schoolId" AS "schoolId", e."eventType" AS "eventType", e."occurredAt" AS "occurredAt"
    FROM "med_cycle_event" e
    JOIN "med_school" s ON s."id" = e."schoolId"
    WHERE e."cycleYear" = ${cycleYear}
      AND e."source" IN ('ADMIT'::"MedSource", 'SDN'::"MedSource")
      AND s."active" = true
      AND (${all} OR (e."program"::text || ':' || s."degree"::text) = ANY(${pairs}::text[]))
    ORDER BY e."schoolId", e."occurredAt" DESC, e."id" DESC`;
  return new Map(
    rows.map((r) => [
      r.schoolId,
      {
        eventType: r.eventType,
        occurredAt: truncateToMinute(r.occurredAt),
        dayOnly: r.occurredAt.toISOString().slice(10) === 'T00:00:00.000Z',
      },
    ]),
  );
}

/**
 * What the link-preview card draws: the school, its newest entering class's MCAT and GPA as the Facts tab shows them
 * (`headlineFigures`: the page's own strings, never computed), one floored interview figure (never a program-less or
 * suppressed one), and the newest public event the index row shows (Admit and SDN only, the live feed's rule).
 */
export interface MedSchoolCardData {
  slug: string;
  name: string;
  degree: MedDegreeId;
  city: string;
  state: string;
  cycleYear: number;
  reported: { source: MedSourceId; count: number } | null;
  figures: HeadlineFigure[];
  latest: { eventType: MedEventType; occurredAt: string; dayOnly: boolean } | null;
}

/**
 * Null for an unknown or inactive slug. The count is the primary source's interview total, REG + PHD, after the floor.
 * The latest event is `latestPublicEvents`' rule for this one school with every program on (the index's default).
 */
export async function getCardData(slug: string, now: Date = new Date()): Promise<MedSchoolCardData | null> {
  const school = await findSchool(slug);
  if (!school) return null;
  const cycleYear = await siteCycleYear(now);
  const [sums, classes, latestRows] = await Promise.all([
    db.medCycleCount.groupBy({
      by: ['source'],
      where: {
        schoolId: school.id,
        cycleYear,
        eventType: 'INTERVIEW',
        program: { in: programsOf('ALL') },
        ...floorWhere(now),
      },
      _sum: { count: true, publishedCount: true },
    }),
    classProfilesForSchool(school.id),
    db.medCycleEvent.findMany({
      where: { schoolId: school.id, cycleYear, source: { in: ['ADMIT', 'SDN'] } },
      orderBy: [{ occurredAt: 'desc' }, { id: 'desc' }],
      take: 1,
      select: { eventType: true, occurredAt: true },
    }),
  ]);
  const primary = pickPrimary(sums.map((x) => x.source));
  const hit = sums.find((x) => x.source === primary);
  const newest = latestRows[0];
  return {
    slug: school.slug,
    name: school.name,
    degree: school.degree,
    city: school.city,
    state: school.state,
    cycleYear,
    reported: hit ? { source: hit.source, count: publicSum(hit.source, hit._sum) } : null,
    figures: headlineFigures(classes),
    latest: newest
      ? {
          eventType: newest.eventType,
          occurredAt: truncateToMinute(newest.occurredAt),
          dayOnly: newest.occurredAt.toISOString().slice(10) === 'T00:00:00.000Z',
        }
      : null,
  };
}

export async function getSchool(slug: string, now: Date = new Date()): Promise<MedSchoolDetailDto | null> {
  const school = await findSchool(slug);
  if (!school) return null;
  const cycleYear = await siteCycleYear(now);
  const [aliases, threads, stats, profiles, questions, programRows, accounted] = await Promise.all([
    db.medSchoolAlias.findMany({ where: { schoolId: school.id }, select: { source: true, sourceKey: true } }),
    db.medSdnThread.findMany({
      where: { schoolId: school.id },
      select: { threadId: true, slug: true, cycleYear: true, archive: true },
    }),
    db.medSchoolStats.findMany({
      // ADMIT stats are written under the interview-season cycle and labelled "all reported cycles": read them
      // whatever cycle they carry and keep the newest per (program, residence) below.
      where: { schoolId: school.id, OR: [{ cycleYear }, { source: 'ADMIT' }] },
      orderBy: { cycleYear: 'desc' },
      select: {
        source: true,
        program: true,
        cycleYear: true,
        residence: true,
        contributors: true,
        gpaMedian: true,
        gpaLow: true,
        gpaHigh: true,
        mcatMedian: true,
        mcatLow: true,
        mcatHigh: true,
        interviewToAcceptancePct: true,
        applicationToInterviewPct: true,
        applicationCount: true,
        interviewCount: true,
        admittedCount: true,
        researchHours: true,
        clinicalHours: true,
        nonClinicalHours: true,
      },
    }),
    db.medInterviewProfile.findMany({
      where: { schoolId: school.id },
      select: {
        source: true,
        format: true,
        fileType: true,
        avgDifficulty: true,
        avgStress: true,
        avgImpression: true,
        interviewCount: true,
        interviewStyle: true,
        interviewLength: true,
        inStateCount: true,
        outOfStateCount: true,
        feedbackPositive: true,
        feedbackNegative: true,
        feedbackBefore: true,
      },
    }),
    db.medInterviewQuestion.findMany({
      where: { schoolId: school.id },
      select: { text: true, source: true, votes: true, cycleYear: true },
      orderBy: [{ votes: { sort: 'desc', nulls: 'last' } }, { updatedAt: 'desc' }],
      take: 100,
    }),
    db.medCycleCount.findMany({
      where: { schoolId: school.id, cycleYear, ...floorWhere(now) },
      select: { program: true },
      distinct: ['program'],
    }),
    accountedFor(school.id, cycleYear),
  ]);
  // D5: an in/out-of-state row (and any RMH row) stands only on at least K_FLOOR contributors; null fails closed.
  const seenAdmit = new Set<string>();
  const shownStats = stats.filter((s) => {
    if (s.source === 'ADMIT') {
      const key = `${s.program}|${s.residence}`;
      if (seenAdmit.has(key)) return false;
      seenAdmit.add(key);
    } else if (s.cycleYear !== cycleYear) return false;
    const guarded = s.residence !== 'GLOBAL' || s.source === 'RMH';
    return !guarded || (s.contributors !== null && s.contributors >= K_FLOOR);
  });
  const links = programLinksOf(school.slug);
  return {
    school: {
      slug: school.slug,
      name: school.name,
      shortName: school.shortName,
      degree: school.degree,
      city: school.city,
      state: school.state,
      website: school.website ?? links.websiteUrl,
      admissionsUrl: links.admissionsUrl,
      mdphdUrl: links.mdphdUrl,
      interviewFormat: school.interviewFormat,
      interviewType: school.interviewType,
    },
    cycleYear,
    programsWithData: programRows.map((r) => r.program),
    accounted,
    links: buildSourceLinks({ aliases, threads, currentCycle: cycleYear }),
    stats: shownStats.map(({ contributors: _c, ...s }) => ({ ...s, allCycles: s.source === 'ADMIT' })),
    profiles: profiles.map(
      ({ inStateCount, outOfStateCount, feedbackPositive, feedbackNegative, feedbackBefore, ...p }) => ({
        ...p,
        split: floorSplit(inStateCount, outOfStateCount),
        feedbackPositive: feedbackPositive.slice(0, 10),
        feedbackNegative: feedbackNegative.slice(0, 10),
        feedbackBefore: feedbackBefore.slice(0, 10),
      }),
    ),
    questions: questions.slice(0, 100),
  };
}

/**
 * Null-program events of the charted types, for ONE source: the first of ADMIT, SDN with any in the cycle. Sources
 * are never added together; RMH events are not public one by one.
 */
export async function unreportedFor(
  schoolId: string,
  cycleYear: number,
): Promise<{ count: number; source: 'ADMIT' | 'SDN' | null }> {
  for (const source of ['ADMIT', 'SDN'] as const) {
    const count = await db.medCycleEvent.count({
      where: { schoolId, cycleYear, program: null, source, eventType: { in: [...CHARTED_TYPES] } },
    });
    if (count > 0) return { count, source };
  }
  return { count: 0, source: null };
}
