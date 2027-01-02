/**
 * A school's stored forecast.
 */
import { db } from '@/lib/db.server';
import { pickPrimary, toCumulativeByDay, utcDayOf } from '../../engine/public-read';
import { floorWhere } from '../../engine/floor';
import { cycleEndOn, defaultDayZero } from '../../engine/cycle';
import { addDays } from '../../engine/stats/days';
import { primarySeriesOf, seriesOfSource } from '../../engine/stats/input';
import type { MedSource } from '../../engine/types';
import type { MedChartedTypeId, MedSourceId, MedSchoolForecastRes } from '../../medschools.contract';
import type { ForecastQuery } from '../read-schemas';
import { day, findSchool, preferOf, siteCycleYear } from './shared.server';

/** The stored band as parallel arrays; anything malformed reads as no band (the row is the job's, but fail soft). */
function bandOf(curve: unknown): MedSchoolForecastRes['band'] {
  const c = curve as { days?: unknown; p10?: unknown; p50?: unknown; p90?: unknown } | null;
  if (!c || !Array.isArray(c.days) || !Array.isArray(c.p10) || !Array.isArray(c.p50) || !Array.isArray(c.p90))
    return [];
  const out: MedSchoolForecastRes['band'] = [];
  for (let i = 0; i < c.days.length; i++) {
    const day = c.days[i];
    const p10 = c.p10[i];
    const p50 = c.p50[i];
    const p90 = c.p90[i];
    if (typeof day === 'number' && typeof p10 === 'number' && typeof p50 === 'number' && typeof p90 === 'number') {
      out.push({ day, p10, p50, p90 });
    }
  }
  return out;
}

interface StoredSummary {
  dayZeroOn: string;
  total: { p10: number; p50: number; p90: number } | null;
  halfDay: { p10: number; p50: number; p90: number } | null;
  basis: { cycleYear: number; source: MedSourceId; weight: number }[];
}

/**
 * The forecast of one program (ALL reads REG, D12) and event type for the SITE's cycle. A function of the stored
 * `MedForecast` row plus the floored observed series (the same floor and primary rule as the Activity chart), cumulated
 * through the row's `asOf`: today's partial counts never show. No row but floored data is `pending`; no data `no-data`.
 */
export async function getForecast(
  slug: string,
  q: ForecastQuery,
  now: Date = new Date(),
): Promise<MedSchoolForecastRes | null> {
  const school = await findSchool(slug);
  if (!school) return null;
  const program: 'REG' | 'PHD' = q.program === 'PHD' ? 'PHD' : 'REG';
  const eventType: MedChartedTypeId = q.type ?? 'INTERVIEW';
  const cycleYear = await siteCycleYear(now);
  const today = utcDayOf(now);
  const prefer = preferOf(q.source);
  const [rows, cycle, counts] = await Promise.all([
    db.medForecast.findMany({
      where: { schoolId: school.id, program, cycleYear, eventType },
      select: { mode: true, source: true, asOf: true, curve: true, summary: true },
    }),
    db.medCycle.findUnique({ where: { cycleYear }, select: { dayZeroOn: true, dateEstimated: true } }),
    db.medCycleCount.findMany({
      where: { schoolId: school.id, cycleYear, program, eventType, ...floorWhere(now) },
      select: {
        source: true,
        date: true,
        count: true,
        contributors: true,
        publishedCount: true,
        publishedContributors: true,
      },
    }),
  ]);
  // One stored forecast per source: the chosen source's where it has one, else the next in the primary order.
  const chosen = pickPrimary(
    rows.map((r) => r.source as MedSource),
    prefer,
  );
  const row = rows.find((r) => r.source === chosen) ?? null;
  const stored = row ? (row.summary as StoredSummary | null) : null;
  const cycleDayZero = cycle ? day(cycle.dayZeroOn) : defaultDayZero(cycleYear);
  // The days of a stored band count from the day zero the job used, so that one names the dates.
  const dayZeroOn = stored?.dayZeroOn ?? cycleDayZero;
  const cells = counts.map((r) => ({ ...r, date: day(r.date), eventType }));
  const asOf = row ? day(row.asOf) : addDays(today, -1);
  const series = row?.source
    ? { source: row.source as MedSource, days: seriesOfSource(cells, today, row.source as MedSource) }
    : primarySeriesOf(cells, today, prefer);
  const observed = toCumulativeByDay(
    (series?.days ?? []).filter((d) => d.date <= asOf),
    dayZeroOn,
  );
  const base = {
    program,
    eventType,
    cycleYear,
    dayZeroOn,
    dayZeroEstimated: cycle ? cycle.dateEstimated : true,
    endOn: cycleEndOn(cycleYear, eventType),
  };
  if (!row) {
    return {
      ...base,
      status: observed.length > 0 ? 'pending' : 'no-data',
      source: series?.source ?? null,
      asOf: null,
      observed,
      band: [],
      summary: null,
      basis: [],
    };
  }
  // The band starts at the count the job saw at `asOf`. A source that revised past days since (an Admit re-roll-up) moves
  // the live observed line, and a line ending at one value with a band starting at another reads as a jump: shift the
  // band, and the total with it, by the difference, and never below what is already observed.
  const stored0 = row.mode === 'NONE' ? [] : bandOf(row.curve);
  const bandFrom = stored0[0];
  const seen = bandFrom ? (observed.filter((o) => o.day <= bandFrom.day).at(-1)?.cumulative ?? 0) : 0;
  const shift = bandFrom ? seen - bandFrom.p50 : 0;
  const lift = (v: number): number => Math.max(seen, v + shift);
  const band =
    shift === 0 ? stored0 : stored0.map((b) => ({ day: b.day, p10: lift(b.p10), p50: lift(b.p50), p90: lift(b.p90) }));
  const dateOf = (n: number): string => addDays(dayZeroOn, n);
  return {
    ...base,
    status: row.mode === 'FULL' ? 'ready' : row.mode === 'EARLY' ? 'early' : 'no-history',
    source: (row.source as MedSourceId | null) ?? series?.source ?? null,
    asOf,
    observed,
    band,
    summary:
      row.mode !== 'NONE' && stored?.total && stored.halfDay
        ? {
            total:
              shift === 0
                ? stored.total
                : { p10: lift(stored.total.p10), p50: lift(stored.total.p50), p90: lift(stored.total.p90) },
            halfOn: {
              p10: dateOf(stored.halfDay.p10),
              p50: dateOf(stored.halfDay.p50),
              p90: dateOf(stored.halfDay.p90),
            },
          }
        : null,
    basis: row.mode === 'NONE' ? [] : (stored?.basis ?? []),
  };
}
