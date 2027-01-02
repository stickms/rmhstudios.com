import { describe, expect, it, vi } from 'vitest';
import { CURRICULUM_CYCLE } from '../engine/school-facts';
import type { AdmitCurriculum } from './adapters/admit';
import type { ParsedSchoolPage } from './adapters/cycletrack';
import { importAdmitCurriculum } from './admit-curriculum';
import { saveFacts, updateGrouped, type FactInput } from './bulk';
import { ingestSchoolPage } from './ingest-page';
import { seedAdmitAliases, seedAdmitIgnoredMisses, seedRegistryIfEmpty, seedSdnIgnoredMisses } from './registry';
import { rollupEventCounts } from './rollup-events';
import { recordPrompts, retagThemes } from './secondaries-store';
import { createFakeDb } from './test-support';
import type { MedSchoolFactRow } from './types';

const log = { info: () => undefined, warn: () => undefined };
const DAY = new Date('2026-11-24T00:00:00.000Z');
const NEXT = new Date('2026-12-01T00:00:00.000Z');

/** What `run` wrote, as the number of statements. */
async function writesOf(fake: ReturnType<typeof createFakeDb>, run: () => Promise<unknown>): Promise<number> {
  const before = fake.writes.length;
  await run();
  return fake.writes.length - before;
}

describe('updateGrouped', () => {
  it('sends the rows that get the same values together, and answers how many changed', async () => {
    const updateMany = vi.fn(async (a: { where: { id: { in: string[] } } }) => ({ count: a.where.id.in.length }));
    const n = await updateGrouped({ updateMany }, [
      { id: 'a', data: { count: 1, on: DAY } },
      { id: 'b', data: { count: 2, on: DAY } },
      { id: 'c', data: { count: 1, on: new Date(DAY) } },
    ]);
    expect(n).toBe(3);
    expect(updateMany.mock.calls.map(([a]) => a)).toEqual([
      { where: { id: { in: ['a', 'c'] } }, data: { count: 1, on: DAY } },
      { where: { id: { in: ['b'] } }, data: { count: 2, on: DAY } },
    ]);
  });

  it('keeps a null, a word and a number apart, and splits a long list of ids', async () => {
    const updateMany = vi.fn(async (a: { where: { id: { in: string[] } } }) => ({ count: a.where.id.in.length }));
    await updateGrouped({ updateMany }, [
      { id: 'a', data: { v: null } },
      { id: 'b', data: { v: 'null' } },
      { id: 'c', data: { v: 1 } },
      { id: 'd', data: { v: '1' } },
    ]);
    expect(updateMany).toHaveBeenCalledTimes(4);
    updateMany.mockClear();
    const many = Array.from({ length: 1001 }, (_, i) => ({ id: `r${i}`, data: { v: 1 } }));
    expect(await updateGrouped({ updateMany }, many)).toBe(1001);
    expect(updateMany.mock.calls.map(([a]) => a.where.id.in.length)).toEqual([500, 500, 1]);
  });
});

describe('saveFacts', () => {
  const fact = (kind: string, over: Partial<FactInput> = {}): FactInput => ({
    schoolId: 's1',
    program: 'REG',
    cycleYear: 2026,
    kind,
    valueNum: 1,
    valueText: '1',
    valueJson: { text: '1', order: 1 },
    note: null,
    source: 'ADMIT',
    sourceUrl: 'https://example.edu',
    sourceLabel: 'Example',
    reportId: null,
    page: null,
    checkedOn: DAY,
    ...over,
  });
  const stored = (f: ReturnType<typeof createFakeDb>) => f.tables.medSchoolFact as MedSchoolFactRow[];
  const where = { source: 'ADMIT' };

  it('inserts once, writes nothing for the same facts, and moves a new day on all of them at once', async () => {
    const f = createFakeDb();
    const facts = ['A', 'B', 'C'].map((k) => fact(k));
    expect(await writesOf(f, () => saveFacts(f.db, where, facts))).toBe(1);
    // The database gives a JSON object's keys in its own order.
    stored(f)[0]!.valueJson = { order: 1, text: '1' };
    expect(await writesOf(f, () => saveFacts(f.db, where, facts))).toBe(0);
    const later = facts.map((x) => ({ ...x, checkedOn: NEXT }));
    expect(await writesOf(f, () => saveFacts(f.db, where, later))).toBe(1);
    expect(stored(f).map((r) => r.checkedOn)).toEqual([NEXT, NEXT, NEXT]);
  });

  it('changes only what differs and names the stored rows nothing asked for', async () => {
    const f = createFakeDb();
    await saveFacts(f.db, where, [fact('A'), fact('B'), fact('C')]);
    const [, b, c] = stored(f).map((r) => r.id);
    const { stale } = await saveFacts(f.db, where, [fact('A'), fact('B', { valueNum: null, valueText: 'two' })]);
    expect(stale).toEqual([c]);
    expect(stored(f).find((r) => r.id === b)).toMatchObject({ valueNum: null, valueText: 'two', valueJson: { order: 1 } });
  });

  it('the last of two facts with one key wins', async () => {
    const f = createFakeDb();
    await saveFacts(f.db, where, [fact('A'), fact('A', { valueNum: 2 })]);
    expect(stored(f).map((r) => r.valueNum)).toEqual([2]);
  });
});

describe('the importers write in bulk', () => {
  it('a week later the curriculum is one update for every school, and only its own rows go', async () => {
    const f = createFakeDb();
    const ids = ['a', 'b', 'c'];
    for (const id of ids) {
      f.tables.medSchool!.push({ id, slug: id, active: true });
      f.tables.medSchoolAlias!.push({ id: `al-${id}`, schoolId: id, source: 'ADMIT', sourceKey: id });
    }
    const schools = (kinds: string[]) =>
      ids.map((schoolKey) => ({
        schoolKey,
        facts: kinds.map((kind) => ({ kind, num: 1, code: 'X', verbatim: 'x' })),
      })) as unknown as AdmitCurriculum[];
    const other = { id: 'gone', schoolId: 'z', program: 'REG', cycleYear: CURRICULUM_CYCLE, kind: 'K1', source: 'ADMIT' };
    f.tables.medSchoolFact!.push(other);
    const run = (kinds: string[], fetchedOn: Date) =>
      importAdmitCurriculum(f.db, schools(kinds), { fetchedOn, log });
    expect(await writesOf(f, () => run(['K1', 'K2'], DAY))).toBe(1);
    expect(await writesOf(f, () => run(['K1', 'K2'], NEXT))).toBe(1);
    expect(await run(['K1'], NEXT)).toMatchObject({ schools: 3, facts: 3, removed: 3 });
    // A school the reply does not name keeps its rows.
    expect(f.tables.medSchoolFact).toHaveLength(4);
    expect(f.tables.medSchoolFact).toContainEqual(other);
  });

  it('a school page is one read, one insert, one delete and one update for each new count', async () => {
    const f = createFakeDb();
    const count = (program: 'REG' | 'PHD', day: number, n: number) => ({
      program,
      cycleYear: 2027,
      date: `2026-10-0${day}`,
      eventType: 'INTERVIEW' as const,
      count: n,
    });
    const page = (counts: ReturnType<typeof count>[]) =>
      ({
        counts,
        tables: (['REG', 'PHD'] as const).map((program) => ({
          program,
          cycleYear: 2027,
          counts: counts.filter((c) => c.program === program),
        })),
      }) as unknown as ParsedSchoolPage;
    const reads = vi.spyOn(f.db.medCycleCount, 'findMany');
    const first = page([count('REG', 1, 1), count('REG', 2, 1), count('PHD', 1, 1), count('PHD', 2, 1)]);
    expect(await writesOf(f, () => ingestSchoolPage(f.db, 's1', first))).toBe(1);
    expect(reads).toHaveBeenCalledTimes(1);
    const second = page([count('REG', 1, 2), count('PHD', 1, 2), count('PHD', 2, 2), count('PHD', 3, 1)]);
    const before = f.writes.length;
    expect(await ingestSchoolPage(f.db, 's1', second)).toEqual({ created: 1, updated: 3, deleted: 1 });
    expect(f.writes.length - before).toBe(3);
  });

  it('a roll-up over many schools inserts once and updates equal counts together', async () => {
    const f = createFakeDb();
    const schools = ['a', 'b', 'c'];
    const event = (schoolId: string, n: number) => ({
      id: `${schoolId}${n}`,
      schoolId,
      cycleYear: 2027,
      program: 'REG',
      eventType: 'INTERVIEW',
      occurredAt: DAY,
      source: 'ADMIT',
      dedupeHash: `${schoolId}${n}`,
      inState: null,
    });
    const run = () =>
      rollupEventCounts(f.db, {
        source: 'ADMIT',
        touched: schools.map((schoolId) => ({ schoolId, program: 'REG', cycleYear: 2027, date: '2026-11-24' })),
      });
    f.tables.medCycleEvent!.push(...schools.map((s) => event(s, 1)));
    expect(await writesOf(f, run)).toBe(1);
    f.tables.medCycleEvent!.push(...schools.map((s) => event(s, 2)));
    expect(await writesOf(f, run)).toBe(1);
    f.tables.medCycleEvent!.length = 0;
    expect(await writesOf(f, run)).toBe(1);
    expect(f.tables.medCycleCount).toHaveLength(0);
  });

  it('prompts seen again unchanged are one update', async () => {
    const f = createFakeDb();
    const prompts = ['Why medicine?', 'Describe a challenge you faced.', 'Why this school?'].map((text) => ({
      cycleYear: 2027,
      program: 'REG' as const,
      text,
      limit: null,
      optional: false,
      sourceRef: null,
    }));
    const run = (now: Date) => recordPrompts(f.db, { schoolId: 's1', source: 'ADMIT', now, prompts, siteCycle: 2027 });
    await run(DAY);
    expect(await writesOf(f, () => run(NEXT))).toBe(1);
    expect((f.tables.medSecondaryObservation as { lastCheckedAt: Date }[]).map((o) => o.lastCheckedAt)).toEqual([
      NEXT,
      NEXT,
      NEXT,
    ]);
  });

  it('a new theme table updates the prompts that share their themes together', async () => {
    const f = createFakeDb();
    for (const id of ['a', 'b', 'c'])
      f.tables.medSecondaryPrompt!.push({ id, schoolId: id, text: 'Why this school?', themes: [], themesVersion: 0 });
    expect(await writesOf(f, () => retagThemes(f.db))).toBe(1);
  });

  it('the registry seeds its aliases and its ignored keys in one insert each, and reads the keys once', async () => {
    const f = createFakeDb();
    const school = (slug: string) => ({
      slug,
      name: slug,
      shortName: slug,
      degree: 'MD' as const,
      city: 'Town',
      state: 'NY',
      country: 'US',
      website: null,
      aliases: [{ source: 'CYCLETRACK' as const, sourceKey: slug.toUpperCase() }],
    });
    const registry = { schools: [school('a'), school('b')] } as unknown as Parameters<typeof seedRegistryIfEmpty>[1];
    const aliases = vi.spyOn(f.db.medSchoolAlias, 'createMany');
    expect(await seedRegistryIfEmpty(f.db, registry)).toEqual({ schools: 2, aliases: 2 });
    expect(aliases).toHaveBeenCalledTimes(1);
    const file = {
      generatedAt: '',
      ignoredSlugs: ['x', 'y', 'x'],
      aliases: ['a', 'b'].map((k) => ({ cycletrackKey: k.toUpperCase(), admitSlug: `${k}-admit` })),
    };
    expect(await writesOf(f, () => seedAdmitAliases(f.db, file))).toBe(1);
    expect(await writesOf(f, () => seedAdmitAliases(f.db, file))).toBe(0);
    const reads = vi.spyOn(f.db.medSchoolAliasMiss, 'findMany');
    expect(await seedAdmitIgnoredMisses(f.db, file)).toBe(2);
    expect(await seedAdmitIgnoredMisses(f.db, file)).toBe(0);
    expect(await seedSdnIgnoredMisses(f.db, { generatedAt: '', ignoredStems: ['x', 'z'], aliases: [] })).toBe(2);
    expect(reads).toHaveBeenCalledTimes(3);
    expect(f.tables.medSchoolAliasMiss).toHaveLength(4);
  });
});
