import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Db } from '@/lib/db';
import { cycleForYear } from '../calendar';
import { electionMarketSpecs } from '../markets';
import { normalizeNytPage } from '../nyt';
import type { ElectionSnapshot } from '../types';
import { housePage, senatePage } from './fixtures';

const source = vi.hoisted(() => ({ snapshot: null as unknown }));
vi.mock('@/lib/db.server', () => ({ db: {} }));
vi.mock('../source.server', () => ({ getElectionSnapshot: async () => source.snapshot }));

import { seedElectionMarkets } from '../markets.server';

const NOW = new Date('2026-10-20T12:00:00.000Z');
const senate = normalizeNytPage(senatePage, 'senate');
const house = normalizeNytPage(housePage, 'house');
const snapshot: ElectionSnapshot = {
  date: '2026-11-03',
  kind: 'general',
  source: 'nyt',
  fetchedAt: 'x',
  sourceUpdatedAt: null,
  live: true,
  chambers: { senate: senate.chamber!, house: house.chamber! },
  races: senate.races.map((r) => ({ ...r, status: 'upcoming' as const, winnerParty: null })),
  pollClosings: {},
  missing: [],
  providers: [],
};
const specs = electionMarketSpecs(cycleForYear(2026), snapshot);

type Market = { resolverKey: string; subjectUrl: string; title?: string };
function database(stored: Market[] = []) {
  const prediction = {
    findMany: vi.fn(async ({ where }: { where: { subjectUrl: { in: string[] } } }) =>
      stored.filter((m) => where.subjectUrl.in.includes(m.subjectUrl)),
    ),
    createMany: vi.fn(async ({ data }: { data: Market[] }) => {
      stored.push(...data);
      return { count: data.length };
    }),
  };
  return { stored, prediction, db: { prediction } as unknown as Db.Database };
}

describe('seedElectionMarkets', () => {
  beforeEach(() => {
    source.snapshot = snapshot;
  });

  it('opens every missing market with one read and one insert', async () => {
    expect(specs.length).toBeGreaterThan(2);
    const d = database();
    expect(await seedElectionMarkets(d.db, NOW)).toBe(specs.length);
    expect(d.stored.map((m) => m.title)).toEqual(specs.map((s) => s.title));
    expect(d.stored[0]).toMatchObject({ status: 'OPEN', creatorId: null, resolverParams: specs[0].params });
    expect([d.prediction.findMany, d.prediction.createMany].map((f) => f.mock.calls.length)).toEqual([1, 1]);
  });

  it('opens only what is missing, and writes nothing once all are open', async () => {
    // Another resolver's market on the same page is not this one.
    const d = database([specs[0], { resolverKey: 'other', subjectUrl: specs[1].subjectUrl }]);
    expect(await seedElectionMarkets(d.db, NOW)).toBe(specs.length - 1);
    expect(await seedElectionMarkets(d.db, NOW)).toBe(0);
    expect(d.prediction.createMany).toHaveBeenCalledTimes(1);
  });
});
