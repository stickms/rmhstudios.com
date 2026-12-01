import { logAdminAction } from '@/lib/admin-audit.server';
import { prisma } from '@/lib/prisma.server';
import type { MedPersonProfileDetailRes, MedPersonProfileListRes } from '../medschools.contract';

/**
 * The admin-only view of captured Admit profiles (owner 2026-12-01: "only admins can view individual profiles"). A
 * profile is addressed by the first `PROFILE_PREFIX_LEN` characters of its pseudonym and the full hash never leaves the
 * server; the list shows prefixes and counts only (no profile, no stats); one detail read writes one audit entry naming
 * the prefix. There is no export and no bulk listing of bodies. The profile JSON was cleaned by `stripIdentifiers` before
 * it was stored, so it holds no id, name, image, link, email or handle.
 */
export const PROFILE_PREFIX_LEN = 16;
const PAGE = 50;

const prefixOf = (hash: string): string => hash.slice(0, PROFILE_PREFIX_LEN);

export async function listPersonProfiles(cursor?: string): Promise<MedPersonProfileListRes> {
  const found = await prisma.medAdmitPersonProfile.findMany({
    // Hex digits sort below 'g', so `prefix + 'g'` is after every hash that starts with the prefix.
    ...(cursor ? { where: { personHash: { gt: `${cursor}g` } } } : {}),
    orderBy: { personHash: 'asc' },
    take: PAGE + 1,
    select: { personHash: true, program: true, cycleYear: true },
  });
  const page = found.slice(0, PAGE);
  const counts = new Map<string, { interviews: number; decisions: number }>();
  if (page.length > 0) {
    const groups = await prisma.medAdmitPersonEvent.groupBy({
      by: ['personHash', 'eventType'],
      where: { personHash: { in: page.map((r) => r.personHash) } },
      _count: { _all: true },
    });
    for (const g of groups) {
      const c = counts.get(g.personHash) ?? { interviews: 0, decisions: 0 };
      if (g.eventType === 'INTERVIEW') c.interviews += g._count._all;
      else c.decisions += g._count._all;
      counts.set(g.personHash, c);
    }
  }
  const rows = page.map((r) => ({
    hashPrefix: prefixOf(r.personHash),
    program: r.program === 'REG' || r.program === 'PHD' ? r.program : null,
    cycleYear: r.cycleYear,
    interviews: counts.get(r.personHash)?.interviews ?? 0,
    decisions: counts.get(r.personHash)?.decisions ?? 0,
  }));
  return { rows, next: found.length > PAGE ? (rows[rows.length - 1]?.hashPrefix ?? null) : null };
}

export async function getPersonProfile(
  adminId: string,
  prefix: string,
): Promise<MedPersonProfileDetailRes | 'not-found' | 'ambiguous'> {
  const matches = await prisma.medAdmitPersonProfile.findMany({
    where: { personHash: { startsWith: prefix } },
    take: 2,
  });
  if (matches.length === 0) return 'not-found';
  if (matches.length > 1) return 'ambiguous';
  const p = matches[0]!;
  const events = await prisma.medAdmitPersonEvent.findMany({
    where: { personHash: p.personHash },
    orderBy: { occurredAt: 'asc' },
    select: { schoolId: true, eventType: true, occurredAt: true },
  });
  const schools = await prisma.medSchool.findMany({
    where: { id: { in: [...new Set(events.map((e) => e.schoolId))] } },
    select: { id: true, slug: true },
  });
  const slugOf = new Map(schools.map((s) => [s.id, s.slug]));
  await logAdminAction(adminId, 'medschools.person-profile.view', {
    targetType: 'med_person_profile',
    targetId: prefix,
  });
  return {
    hashPrefix: prefixOf(p.personHash),
    program: p.program === 'REG' || p.program === 'PHD' ? p.program : null,
    cycleYear: p.cycleYear,
    gpa: p.gpa,
    mcat: p.mcat,
    fetchedAt: p.fetchedAt.toISOString(),
    profile: p.profile,
    events: events.map((e) => ({
      schoolSlug: slugOf.get(e.schoolId) ?? 'unknown',
      eventType: e.eventType,
      occurredAt: e.occurredAt.toISOString(),
    })),
  };
}
