/**
 * School-to-school interview flows from the server-only Admit person rows (`med_admit_person_event`). Pure: rows in,
 * floored aggregates out. A person is only a hash here and never leaves this function; the result carries counts,
 * shares and day gaps, and nothing under `FLOW_K_FLOOR` distinct people.
 */

/** A school pair, base or weekly bucket is published only with at least this many distinct people. */
export const FLOW_K_FLOOR = 4;

/** What a reader sees for a true count: exact to 20, then rounded down to a multiple of 5, so one new member never moves it by one. */
export const shownCount = (n: number): number => (n > 20 ? n - (n % 5) : n);

export interface FlowRow {
  personHash: string;
  schoolId: string;
  occurredAt: Date;
}

export interface FlowEdge {
  schoolId: string;
  /** Distinct people (of the base) who also have an interview there. True count; the API applies `shownCount`. */
  people: number;
  /** Whole-number percent of the base. */
  pct: number;
  /** Median of (that school's interview day minus this school's), in days; negative = earlier. */
  medianGapDays: number | null;
}

export interface FlowResult {
  /** Distinct people with an interview at the school; 0 when under the floor. */
  base: number;
  edges: FlowEdge[];
  /** Interview density at the school by ISO week (Monday, YYYY-MM-DD), distinct people, buckets under the floor dropped. */
  weeks: { weekStart: string; people: number }[];
}

const DAY_MS = 86_400_000;
const dayNumber = (d: Date): number => Math.floor(d.getTime() / DAY_MS);
const mondayOf = (d: Date): string => {
  const n = dayNumber(d);
  const sinceMonday = (new Date(n * DAY_MS).getUTCDay() + 6) % 7;
  return new Date((n - sinceMonday) * DAY_MS).toISOString().slice(0, 10);
};

function median(values: number[]): number {
  const v = [...values].sort((a, b) => a - b);
  const mid = Math.floor(v.length / 2);
  return v.length % 2 === 1 ? v[mid]! : Math.round((v[mid - 1]! + v[mid]!) / 2);
}

/** `rows` are one cycle's interview rows for any schools; `schoolId` is the school whose flows to build. */
export function buildFlows(rows: FlowRow[], schoolId: string): FlowResult {
  // Earliest day per (person, school): a person counts once per school.
  const earliest = new Map<string, Map<string, number>>();
  for (const r of rows) {
    const bySchool = earliest.get(r.personHash) ?? new Map<string, number>();
    const day = dayNumber(r.occurredAt);
    const prior = bySchool.get(r.schoolId);
    if (prior === undefined || day < prior) bySchool.set(r.schoolId, day);
    earliest.set(r.personHash, bySchool);
  }

  const base = [...earliest.values()].filter((s) => s.has(schoolId));
  if (base.length < FLOW_K_FLOOR) return { base: 0, edges: [], weeks: [] };

  const gaps = new Map<string, number[]>();
  const weekPeople = new Map<string, number>();
  for (const schools of base) {
    const here = schools.get(schoolId)!;
    const week = mondayOf(new Date(here * DAY_MS));
    weekPeople.set(week, (weekPeople.get(week) ?? 0) + 1);
    for (const [other, day] of schools) {
      if (other === schoolId) continue;
      gaps.set(other, [...(gaps.get(other) ?? []), day - here]);
    }
  }

  const edges: FlowEdge[] = [...gaps]
    .filter(([, g]) => g.length >= FLOW_K_FLOOR)
    .map(([other, g]) => ({
      schoolId: other,
      people: g.length,
      pct: Math.round((g.length / base.length) * 100),
      medianGapDays: median(g),
    }))
    .sort((a, b) => b.people - a.people || (a.schoolId < b.schoolId ? -1 : 1));

  const weeks = [...weekPeople]
    .filter(([, n]) => n >= FLOW_K_FLOOR)
    .map(([weekStart, people]) => ({ weekStart, people }))
    .sort((a, b) => (a.weekStart < b.weekStart ? -1 : 1));

  return { base: base.length, edges, weeks };
}
