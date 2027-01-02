/**
 * A school's interview flows, arrivals and release times.
 */
import { db } from '@/lib/db.server';
import { ARRIVAL_CYCLE_MIN, ARRIVAL_ZONE, enoughArrivals, shapeArrivals } from '../../engine/arrivals';
import {
  RELEASE_CYCLES,
  RELEASE_TYPES,
  estimateReleaseTimes,
  releaseZoneOf,
  type ReleaseGroup,
} from '../../engine/release-times';
import {
  buildFlows,
  FLOW_K_FLOOR,
  PERSON_EVENT_TYPES,
  shownCount,
  type FlowResult,
  type FlowRow,
} from '../../engine/flows';
import type { MedEventType, MedProgram, MedSource } from '../../engine/types';
import type { MedChartedTypeId, MedArrivalsRes, MedSchoolFlowsRes } from '../../medschools.contract';
import type { ArrivalsQuery, ReleaseTimesQuery, FlowsQuery } from '../read-schemas';
import type { MedReleaseTimesRes } from '../../release-times.contract';
import { day, findSchool, programsOf, siteCycleYear } from './shared.server';

/**
 * When results arrive: ADMIT and SDN events of one category with an exact time, aggregated in Postgres into a weekday
 * count, an hour count (both US Eastern) and, per cycle, the Eastern day of the first and of the median report. An SDN
 * or ADMIT event stored at exactly 00:00:00.000 UTC is day-only (a date stated in a post, or an Admit profile-history date) and is left out. No individual
 * timestamp is selected into the app: the query returns groups and aggregates, and a cycle needs ARRIVAL_CYCLE_MIN
 * events to show. Under ARRIVALS_MIN events the arrays are empty.
 */
/**
 * A school's interview flows (members who interviewed here also interviewed at ...). Reads the server-only person
 * rows of one cycle, aggregates them in `buildFlows`, and returns counts, shares and day gaps for 4 or more distinct
 * people. No person key, row or per-person list leaves this function. Anonymous, user-independent.
 */
export async function getSchoolFlows(
  slug: string,
  q: FlowsQuery,
  now: Date = new Date(),
): Promise<MedSchoolFlowsRes | null> {
  const school = await findSchool(slug);
  if (!school) return null;
  const cycleYear = await siteCycleYear(now, q.cycle);
  const empty: MedSchoolFlowsRes = { cycleYear, base: null, edges: [], weeks: [], outcomes: [] };
  const select = { personHash: true, schoolId: true, eventType: true, occurredAt: true } as const;
  const here = (await db.medAdmitPersonEvent.findMany({
    where: { schoolId: school.id, cycleYear, eventType: 'INTERVIEW' },
    select,
  })) as FlowRow[];
  if (new Set(here.map((r) => r.personHash)).size < FLOW_K_FLOOR) return empty;

  const people = [...new Set(here.map((r) => r.personHash))];
  const rows: FlowRow[] = [];
  for (let i = 0; i < people.length; i += FLOW_CHUNK) {
    rows.push(
      ...((await db.medAdmitPersonEvent.findMany({
        where: {
          personHash: { in: people.slice(i, i + FLOW_CHUNK) },
          cycleYear,
          eventType: { in: [...PERSON_EVENT_TYPES] },
        },
        select,
      })) as FlowRow[]),
    );
  }
  const flows = buildFlows(rows, school.id);
  if (flows.base === 0) return empty;

  return toFlowsRes(flows, cycleYear);
}

/** A built `FlowResult` as the response: school names, shown (rounded) counts, `base: null` under the floor. */
export async function toFlowsRes(flows: FlowResult, cycleYear: number): Promise<MedSchoolFlowsRes> {
  if (flows.base === 0) return { cycleYear, base: null, edges: [], weeks: [], outcomes: [] };
  const schools = await db.medSchool.findMany({
    where: { id: { in: flows.edges.map((e) => e.schoolId) }, active: true },
    select: { id: true, slug: true, name: true, shortName: true },
  });
  const byId = new Map(schools.map((s) => [s.id, s]));
  return {
    cycleYear,
    base: shownCount(flows.base),
    edges: flows.edges.flatMap((e) => {
      const to = byId.get(e.schoolId);
      return to
        ? [{ slug: to.slug, name: to.name, people: shownCount(e.people), pct: e.pct, medianGapDays: e.medianGapDays }]
        : [];
    }),
    weeks: flows.weeks.map((w) => ({ weekStart: w.weekStart, people: shownCount(w.people) })),
    outcomes: flows.outcomes.map((o) => ({ ...o, people: shownCount(o.people) })),
  };
}

const FLOW_CHUNK = 500;

export async function getArrivals(slug: string, q: ArrivalsQuery): Promise<MedArrivalsRes | null> {
  const school = await findSchool(slug);
  if (!school) return null;
  const program = q.program ?? 'ALL';
  const eventType: MedChartedTypeId = q.type ?? 'INTERVIEW';
  const programs = programsOf(program);
  const [groups, perCycle] = await Promise.all([
    db.$queryRaw<{ dow: number; hr: number; n: number }[]>`
      SELECT EXTRACT(ISODOW FROM (("occurredAt" AT TIME ZONE 'UTC') AT TIME ZONE ${ARRIVAL_ZONE}))::int AS dow,
             EXTRACT(HOUR FROM (("occurredAt" AT TIME ZONE 'UTC') AT TIME ZONE ${ARRIVAL_ZONE}))::int AS hr,
             COUNT(*)::int AS n
      FROM "med_cycle_event"
      WHERE "schoolId" = ${school.id}
        AND "eventType" = ${eventType}::"MedEventType"
        AND "source" IN ('ADMIT'::"MedSource", 'SDN'::"MedSource")
        AND ("program" IS NULL AND ${program === 'ALL'} OR "program" = ANY(${programs}::"MedProgram"[]))
        AND "occurredAt"::time <> TIME '00:00:00'
      GROUP BY 1, 2`,
    db.$queryRaw<{ cycleYear: number; n: number; firstOn: string; medianOn: string }[]>`
      SELECT "cycleYear" AS "cycleYear",
             COUNT(*)::int AS n,
             TO_CHAR(MIN(("occurredAt" AT TIME ZONE 'UTC') AT TIME ZONE ${ARRIVAL_ZONE}), 'YYYY-MM-DD') AS "firstOn",
             TO_CHAR(((percentile_disc(0.5) WITHIN GROUP (ORDER BY "occurredAt")) AT TIME ZONE 'UTC') AT TIME ZONE ${ARRIVAL_ZONE}, 'YYYY-MM-DD') AS "medianOn"
      FROM "med_cycle_event"
      WHERE "schoolId" = ${school.id}
        AND "eventType" = ${eventType}::"MedEventType"
        AND "source" IN ('ADMIT'::"MedSource", 'SDN'::"MedSource")
        AND ("program" IS NULL AND ${program === 'ALL'} OR "program" = ANY(${programs}::"MedProgram"[]))
        AND "occurredAt"::time <> TIME '00:00:00'
      GROUP BY "cycleYear"
      HAVING COUNT(*) >= ${ARRIVAL_CYCLE_MIN}
      ORDER BY "cycleYear" DESC
      LIMIT 6`,
  ]);
  const shape = shapeArrivals(groups);
  if (!enoughArrivals(shape.total)) {
    return { program, eventType, zone: ARRIVAL_ZONE, total: shape.total, weekdays: [], hours: [], cycles: [] };
  }
  return {
    program,
    eventType,
    zone: ARRIVAL_ZONE,
    total: shape.total,
    weekdays: shape.weekdays,
    hours: shape.hours,
    cycles: perCycle.map((c) => ({ cycleYear: c.cycleYear, count: c.n, firstOn: c.firstOn, medianOn: c.medianOn })),
  };
}

/**
 * Favourite times (owner 2026-12-04): for every release type, when in the day the school's results are usually
 * reported, from ADMIT and SDN events with an exact time in the last `RELEASE_CYCLES` cycles. The query groups by
 * calendar day and minute of day on the school's clock (`releaseZoneOf`); the same minute-level times are already
 * public one by one on the live feed, and only the model's windows and counts leave this function. Day-only events
 * (exactly 00:00 UTC, the arrivals rule) are left out.
 */
export async function getReleaseTimes(
  slug: string,
  q: ReleaseTimesQuery,
  now: Date = new Date(),
): Promise<MedReleaseTimesRes | null> {
  const school = await findSchool(slug);
  if (!school) return null;
  const program = q.program ?? 'ALL';
  const programs = programsOf(program);
  const zone = releaseZoneOf(school.state, school.city);
  const newest = await siteCycleYear(now);
  const oldest = newest - (RELEASE_CYCLES - 1);
  const rows = await db.$queryRaw<{ type: string; day: string; minute: number; n: number }[]>`
    SELECT "eventType"::text AS type,
           TO_CHAR(("occurredAt" AT TIME ZONE 'UTC') AT TIME ZONE ${zone}, 'YYYY-MM-DD') AS day,
           (EXTRACT(HOUR FROM ("occurredAt" AT TIME ZONE 'UTC') AT TIME ZONE ${zone}) * 60
             + EXTRACT(MINUTE FROM ("occurredAt" AT TIME ZONE 'UTC') AT TIME ZONE ${zone}))::int AS minute,
           COUNT(*)::int AS n
    FROM "med_cycle_event"
    WHERE "schoolId" = ${school.id}
      AND "eventType"::text = ANY(${[...RELEASE_TYPES]}::text[])
      AND "source" IN ('ADMIT'::"MedSource", 'SDN'::"MedSource")
      AND "cycleYear" BETWEEN ${oldest} AND ${newest}
      AND ("program" IS NULL AND ${program === 'ALL'} OR "program" = ANY(${programs}::"MedProgram"[]))
      AND "occurredAt"::time <> TIME '00:00:00'
    GROUP BY 1, 2, 3`;
  const byType = new Map<string, ReleaseGroup[]>();
  for (const r of rows) {
    const list = byType.get(r.type) ?? [];
    list.push({ day: r.day, minute: r.minute, n: r.n });
    byType.set(r.type, list);
  }
  return {
    program,
    zone,
    cycles: Array.from({ length: RELEASE_CYCLES }, (_, i) => newest - i),
    types: RELEASE_TYPES.map((eventType) => ({ eventType, ...estimateReleaseTimes(byType.get(eventType) ?? []) })),
  };
}
