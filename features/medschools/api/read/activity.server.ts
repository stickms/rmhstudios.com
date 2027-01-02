/**
 * A school's activity, its past cycles and its interview waves.
 */
import { db } from '@/lib/db.server';
import { CHARTED_TYPES, buildTypeSeries, publicCell, toCumulativeByDay, utcDayOf } from '../../engine/public-read';
import { floorWhere } from '../../engine/floor';
import { cycleYearOf, defaultDayZero } from '../../engine/cycle';
import { addDays } from '../../engine/stats/days';
import { detectWaves } from '../../engine/stats/waves';
import { toDayCounts } from '../../engine/stats/input';
import type { MedEventType, MedProgram, MedSource } from '../../engine/types';
import type {
  ActivityTypeDto,
  HistoryCycleDto,
  MedChartedTypeId,
  MedSchoolActivityRes,
  MedSchoolHistoryRes,
  WaveDto,
} from '../../medschools.contract';
import type { ActivityQuery, HistoryQuery } from '../read-schemas';
import {
  CHARTED,
  OTHER_TOTAL_TYPES,
  day,
  findSchool,
  preferOf,
  programsOf,
  siteCycleYear,
  sumPrograms,
  type RawCell,
} from './shared.server';
import { unreportedFor } from './schools.server';

/**
 * Waves (D10) on the INTERVIEW primary series that is already floored and summed (REG + PHD within the source). No new
 * read: the response's own series. Dates are calendar days, today's partial count included.
 */
function wavesOf(interview: ActivityTypeDto | undefined, dayZeroOn: string): WaveDto[] {
  const primary = interview?.sources.find((s) => s.source === interview.primary);
  if (!primary) return [];
  return detectWaves(toDayCounts(primary.days, dayZeroOn)).map((w) => ({
    date: addDays(dayZeroOn, w.day),
    count: w.count,
    baseline: w.baseline,
  }));
}

/** The INTERVIEW series of already floored and summed cells, in the Activity response's shape (waves read only this). */
function interviewOf(cells: readonly RawCell[], today: string, prefer?: MedSource): ActivityTypeDto {
  const s = buildTypeSeries(
    cells.filter((c) => c.eventType === 'INTERVIEW'),
    today,
    prefer,
  );
  return { eventType: 'INTERVIEW', primary: s.primary, sources: s.sources };
}

export async function getActivity(
  slug: string,
  q: ActivityQuery,
  now: Date = new Date(),
): Promise<MedSchoolActivityRes | null> {
  const school = await findSchool(slug);
  if (!school) return null;
  const program = q.program ?? 'ALL';
  const prefer = preferOf(q.source);
  const cycleYear = await siteCycleYear(now, q.cycle);
  const [rows, cycle, unreported] = await Promise.all([
    db.medCycleCount.findMany({
      where: {
        schoolId: school.id,
        cycleYear,
        // Both programs always: the waves follow REG + PHD (D10) whatever program the page shows, as the live feed's do.
        program: { in: programsOf('ALL') },
        eventType: { in: [...CHARTED_TYPES, ...OTHER_TOTAL_TYPES] },
      },
      select: {
        source: true,
        date: true,
        program: true,
        eventType: true,
        count: true,
        contributors: true,
        publishedCount: true,
        publishedContributors: true,
      },
    }),
    db.medCycle.findUnique({ where: { cycleYear }, select: { dayZeroOn: true, dateEstimated: true } }),
    unreportedFor(school.id, cycleYear),
  ]);
  const today = utcDayOf(now);
  const cellsOf = (shown: readonly MedProgram[]) =>
    sumPrograms(
      rows
        .filter((r) => shown.length === 2 || shown.includes(r.program))
        .flatMap((r) => publicCell({ ...r, date: day(r.date) }) ?? []),
      today,
    );
  const cells = cellsOf(programsOf(program));
  // Withdrawn and hold are totals only, never charted: floored and summed per source like the rest.
  const otherTotals = OTHER_TOTAL_TYPES.map((eventType) => {
    const bySource = new Map<MedSource, number>();
    for (const c of cells) {
      if (c.eventType === eventType) bySource.set(c.source, (bySource.get(c.source) ?? 0) + c.count);
    }
    return {
      eventType,
      sources: [...bySource].map(([source, total]) => ({ source, total })),
    };
  }).filter((o) => o.sources.length > 0);
  const types: ActivityTypeDto[] = CHARTED.map((eventType) => {
    const s = buildTypeSeries(
      cells.filter((c) => c.eventType === eventType),
      utcDayOf(now),
      prefer,
    );
    return { eventType, primary: s.primary, sources: s.sources };
  });
  const dayZeroOn = cycle ? day(cycle.dayZeroOn) : defaultDayZero(cycleYear);
  return {
    cycleYear,
    program,
    dayZeroOn,
    dayZeroEstimated: cycle ? cycle.dateEstimated : true,
    types,
    otherTotals,
    unreportedProgram: unreported.count,
    unreportedProgramSource: unreported.source,
    waves: wavesOf(program === 'ALL' ? types[0] : interviewOf(cellsOf(programsOf('ALL')), today, prefer), dayZeroOn),
  };
}

export async function getHistory(
  slug: string,
  q: HistoryQuery,
  now: Date = new Date(),
): Promise<MedSchoolHistoryRes | null> {
  const school = await findSchool(slug);
  if (!school) return null;
  const program = q.program ?? 'ALL';
  const eventType: MedChartedTypeId = q.type ?? 'INTERVIEW';
  const base = { schoolId: school.id, program: { in: programsOf(program) }, eventType, ...floorWhere(now) };
  const years = await db.medCycleCount.findMany({
    where: base,
    select: { cycleYear: true },
    distinct: ['cycleYear'],
    orderBy: { cycleYear: 'desc' },
    take: 4,
  });
  const cycleYears = years.map((y) => y.cycleYear);
  const [rows, cycles] = await Promise.all([
    db.medCycleCount.findMany({
      where: { ...base, cycleYear: { in: cycleYears } },
      select: {
        cycleYear: true,
        source: true,
        date: true,
        eventType: true,
        count: true,
        contributors: true,
        publishedCount: true,
        publishedContributors: true,
      },
    }),
    db.medCycle.findMany({
      where: { cycleYear: { in: cycleYears } },
      select: { cycleYear: true, dayZeroOn: true, dateEstimated: true },
    }),
  ]);
  const out: HistoryCycleDto[] = [];
  for (const cycleYear of [...cycleYears].sort((a, b) => b - a)) {
    const cy = cycles.find((c) => c.cycleYear === cycleYear);
    const dayZeroOn = cy ? day(cy.dayZeroOn) : defaultDayZero(cycleYear);
    const cells = sumPrograms(
      rows.filter((r) => r.cycleYear === cycleYear).flatMap((r) => publicCell({ ...r, date: day(r.date) }) ?? []),
      utcDayOf(now),
    );
    const series = buildTypeSeries(cells, utcDayOf(now));
    if (series.sources.length === 0) continue;
    out.push({
      cycleYear,
      dayZeroOn,
      dayZeroEstimated: cy ? cy.dateEstimated : true,
      sources: series.sources.map((s) => ({
        source: s.source,
        points: toCumulativeByDay(s.days, dayZeroOn),
        total: s.total,
      })),
    });
  }
  return { program, eventType, cycles: out };
}

/**
 * Which UTC days each school of this page had a wave of invites (D10), keyed by slug. One batched read for the whole
 * page: the INTERVIEW count rows of the page's schools for the cycle(s) of the page's invite days, from the cycle's first
 * report, through the same floor and primary-source rule as the Activity chart (REG + PHD summed, the primary chosen over
 * the whole cycle). Reading only a window around the page would take the first row of the window for the school's first
 * report and miss a burst that follows a quiet spell. A page with no INTERVIEW row reads nothing.
 */
export async function liveWaveDays(
  page: readonly { eventType: MedEventType; occurredAt: Date; school: { slug: string } }[],
  now: Date,
): Promise<Map<string, Set<string>>> {
  const invites = page.filter((r) => r.eventType === 'INTERVIEW');
  if (invites.length === 0) return new Map();
  const cycleYears = [...new Set(invites.map((r) => cycleYearOf(r.occurredAt, 'INTERVIEW')))];
  const slugs = [...new Set(invites.map((r) => r.school.slug))];
  const waves = await schoolWaves(slugs, cycleYears, now);
  return new Map([...waves].map(([slug, days]) => [slug, new Set(days.keys())]));
}

/**
 * Each school's wave days (D10) in the given cycles, keyed by slug, then by UTC day, with that day's count on the
 * primary series. One batched read of the schools' INTERVIEW count rows for those cycles, from each cycle's first
 * report, through the floor and the primary-source rule of the Activity chart (REG + PHD summed). The live feed's row
 * flag and the live summary's "Waves now" both read it, so they cannot disagree.
 */
export async function schoolWaves(
  slugs: readonly string[],
  cycleYears: readonly number[],
  now: Date,
): Promise<Map<string, Map<string, number>>> {
  const out = new Map<string, Map<string, number>>();
  if (slugs.length === 0 || cycleYears.length === 0) return out;
  const rows = await db.medCycleCount.findMany({
    where: {
      eventType: 'INTERVIEW',
      cycleYear: { in: [...cycleYears] },
      school: { slug: { in: [...slugs] }, active: true },
      ...floorWhere(now),
    },
    select: {
      source: true,
      date: true,
      eventType: true,
      cycleYear: true,
      count: true,
      contributors: true,
      publishedCount: true,
      publishedContributors: true,
      school: { select: { slug: true } },
    },
  });
  for (const slug of slugs) {
    const found = new Map<string, number>();
    for (const cycleYear of cycleYears) {
      const cells = sumPrograms(
        rows
          .filter((r) => r.school.slug === slug && r.cycleYear === cycleYear)
          .flatMap((r) => publicCell({ ...r, date: day(r.date) }) ?? []),
        utcDayOf(now),
      );
      const series = buildTypeSeries(cells, utcDayOf(now));
      const primary = series.sources.find((s) => s.source === series.primary);
      const base = primary?.days[0]?.date;
      if (!primary || !base) continue;
      for (const w of detectWaves(toDayCounts(primary.days, base))) found.set(addDays(base, w.day), w.count);
    }
    out.set(slug, found);
  }
  return out;
}
