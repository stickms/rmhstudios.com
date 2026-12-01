import { prisma } from '@/lib/prisma.server';
import { dayOfCycle, defaultDayZero } from '../engine/cycle';
import { buildFlows, PERSON_EVENT_TYPES, type FlowRow } from '../engine/flows';
import { COHORT_MIN, nearest, type Candidate, type Viewer } from '../engine/similarity';
import type { MedProgram } from '../engine/types';
import type { MedCohortBasis, MedCohortRes } from '../medschools.contract';
import type { CohortQuery } from './read-schemas';
import { getSchoolFlows, siteCycleYear, toFlowsRes } from './read.server';
import { statsForBuilder } from './stats.server';
import { getTracker } from './tracker.server';

/**
 * "People like you" (owner 2026-12-01): the Admit members closest to the signed-in viewer who interviewed at this
 * school, as aggregates over a fixed group of the nearest `COHORT_K`. The ONE place the viewer's private tracker and
 * stats meet the person tables. Only `buildFlows`' aggregates leave: no person key, row, rank or score, and no profile
 * body (only GPA, MCAT and program are read from a stored profile). The viewer is the caller; there is no id parameter.
 * Without a tracker, or with fewer than `COHORT_MIN` similar members, it is the public cohort of the school.
 */
const CHUNK = 500;
const dayOf = (d: Date): string => d.toISOString().slice(0, 10);

interface ViewerRead {
  viewer: Viewer;
  basis: MedCohortBasis[];
}

async function viewerOf(userId: string, cycleYear: number): Promise<ViewerRead | null> {
  const tracker = await getTracker(userId, cycleYear);
  const apps = tracker.cycle?.applications ?? [];
  if (apps.length === 0) return null;
  const slugs = [...new Set(apps.map((a) => a.school.slug))];
  const rows = await prisma.medSchool.findMany({
    where: { slug: { in: slugs }, active: true },
    select: { id: true, slug: true },
  });
  const idBySlug = new Map(rows.map((r) => [r.slug, r.id]));
  const zero = defaultDayZero(cycleYear);
  const interviewDays = new Map<string, number>();
  for (const a of apps) {
    const id = idBySlug.get(a.school.slug);
    const interview = a.milestones.find((m) => m.type === 'INTERVIEW');
    if (id && interview) interviewDays.set(id, dayOfCycle(interview.date, zero));
  }
  const programs = new Set(apps.map((a) => a.program));
  const stats = await statsForBuilder(userId);
  const viewer: Viewer = {
    program: programs.size === 1 ? ([...programs][0] as MedProgram) : null,
    schools: new Set(idBySlug.values()),
    interviewDays,
    gpa: stats?.gpaCumulative ?? null,
    mcat: stats?.mcat?.total ?? null,
  };
  const basis: MedCohortBasis[] = ['schools'];
  if (viewer.program !== null) basis.push('program');
  if (interviewDays.size > 0) basis.push('timing');
  if (viewer.gpa !== null || viewer.mcat !== null) basis.push('stats');
  return { viewer, basis };
}

export async function getCohort(
  userId: string,
  slug: string,
  q: CohortQuery,
  now: Date = new Date(),
): Promise<MedCohortRes | null> {
  const school = await prisma.medSchool.findFirst({ where: { slug, active: true }, select: { id: true } });
  if (!school) return null;
  const cycleYear = await siteCycleYear(now, q.cycle);
  const fallback = async (): Promise<MedCohortRes | null> => {
    const flows = await getSchoolFlows(slug, { cycle: cycleYear }, now);
    return flows && { ...flows, mode: 'school', basis: [] };
  };

  const read = await viewerOf(userId, cycleYear);
  if (!read) return fallback();

  const here = await prisma.medAdmitPersonEvent.findMany({
    where: { schoolId: school.id, cycleYear, eventType: 'INTERVIEW' },
    select: { personHash: true },
  });
  const people = [...new Set(here.map((r) => r.personHash))];
  if (people.length < COHORT_MIN) return fallback();

  const rows: Array<FlowRow & { program: MedProgram | null }> = [];
  const profiles = new Map<string, { gpa: number | null; mcat: number | null; program: MedProgram | null }>();
  for (let i = 0; i < people.length; i += CHUNK) {
    const chunk = people.slice(i, i + CHUNK);
    rows.push(
      ...((await prisma.medAdmitPersonEvent.findMany({
        where: { personHash: { in: chunk }, cycleYear, eventType: { in: [...PERSON_EVENT_TYPES] } },
        select: { personHash: true, schoolId: true, eventType: true, occurredAt: true, program: true },
      })) as Array<FlowRow & { program: MedProgram | null }>),
    );
    const found = await prisma.medAdmitPersonProfile.findMany({
      where: { personHash: { in: chunk } },
      select: { personHash: true, program: true, gpa: true, mcat: true },
    });
    for (const p of found) profiles.set(p.personHash, p);
  }

  const zero = defaultDayZero(cycleYear);
  const byPerson = new Map<string, Candidate>();
  for (const r of rows) {
    const c =
      byPerson.get(r.personHash) ??
      ({
        personHash: r.personHash,
        program: profiles.get(r.personHash)?.program ?? null,
        interviewDays: new Map<string, number>(),
        gpa: profiles.get(r.personHash)?.gpa ?? null,
        mcat: profiles.get(r.personHash)?.mcat ?? null,
      } satisfies Candidate);
    if (c.program === null && r.program) (c as { program: MedProgram | null }).program = r.program;
    if (r.eventType === 'INTERVIEW') {
      const day = dayOfCycle(dayOf(r.occurredAt), zero);
      const days = c.interviewDays as Map<string, number>;
      const prior = days.get(r.schoolId);
      if (prior === undefined || day < prior) days.set(r.schoolId, day);
    }
    byPerson.set(r.personHash, c);
  }

  const group = nearest(read.viewer, [...byPerson.values()], process.env.MEDSCHOOLS_PERSON_SECRET ?? '');
  if (!group) return fallback();
  const chosen = new Set(group.map((c) => c.personHash));
  const flows = buildFlows(
    rows.filter((r) => chosen.has(r.personHash)),
    school.id,
  );
  return { ...(await toFlowsRes(flows, cycleYear)), mode: 'you', basis: read.basis };
}
