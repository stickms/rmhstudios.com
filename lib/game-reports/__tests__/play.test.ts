import { beforeEach, describe, expect, it, vi } from 'vitest';

const executed = vi.hoisted(() =>
  vi.fn(async (_strings: TemplateStringsArray, ..._values: unknown[]) => 1),
);
const queried = vi.hoisted(() =>
  vi.fn(async (_strings: TemplateStringsArray, ..._values: unknown[]) => [] as unknown[]),
);
const deleteDays = vi.hoisted(() => vi.fn(async () => ({ count: 3 })));
const deleteSteps = vi.hoisted(() => vi.fn(async () => ({ count: 4 })));
vi.mock('@/lib/db.server', () => ({
  db: {
    $executeRaw: executed,
    $queryRaw: queried,
    gamePlayDay: { deleteMany: deleteDays },
    gamePlayStep: { deleteMany: deleteSteps },
  },
}));

import { route } from '../api/game.play.server';
import { prunePlayStats, readPlayStats, recordGamePlay } from '../play.server';
import { gamePlayBody, type GamePlay } from '../schema';
import { bucketOf, medianSeconds, PLAY_TIME_EDGES } from '../stats';
import { handlersOf } from '@/lib/__tests__/api-handlers-of';

const play = (over: Partial<GamePlay> = {}): GamePlay => ({
  version: '0.7.1',
  commit: '',
  os: 'Linux',
  preset: 'high',
  minutes: 45,
  fps: 88,
  slow: 41,
  crew: 2,
  planet: 1,
  guide: [
    { step: 'plant_lily', at: 400 },
    { step: 'build_ark', at: 120 },
    { step: 'plant_lily', at: 9_000 },
  ],
  ...over,
});

const POST = handlersOf(route).POST!;
const send = (body: unknown, ip: string) =>
  POST({
    request: new Request('https://rmhstudios.com/api/game/play', {
      method: 'POST',
      headers: { 'content-type': 'application/json', 'x-forwarded-for': ip },
      body: JSON.stringify(body),
    }),
    params: {},
  });

beforeEach(() => {
  executed.mockClear();
  queried.mockReset();
});

describe('the contract', () => {
  it('takes what the game sends', () => {
    expect(gamePlayBody.safeParse(play()).success).toBe(true);
    expect(gamePlayBody.safeParse(play({ guide: [] })).success).toBe(true);
  });

  it.each([
    ['an unknown field', { ...play(), world: 'x' }],
    ['an unknown field of a step', { ...play(), guide: [{ step: 'a', at: 1, who: 'x' }] }],
    ['a step that is no slug', play({ guide: [{ step: 'Plant Lily', at: 1 }] })],
    ['61 steps', play({ guide: Array(61).fill({ step: 'a', at: 1 }) })],
    ['no minutes', play({ minutes: 0 })],
    ['more than a day', play({ minutes: 1_441 })],
    ['half an fps', play({ fps: 1.5 })],
    ['a crew of nine', play({ crew: 9 })],
    ['planet nought', play({ planet: 0 })],
  ])('refuses %s', (_name, body) => {
    expect(gamePlayBody.safeParse(body).success).toBe(false);
  });
});

describe('the histogram', () => {
  it('buckets by the edges, with one open at the end', () => {
    expect([0, 299, 300, 86_400, 10_000_000].map(bucketOf)).toEqual([
      0,
      0,
      1,
      PLAY_TIME_EDGES.length,
      PLAY_TIME_EDGES.length,
    ]);
  });

  it('reads a median', () => {
    expect(medianSeconds(new Map())).toBe(0);
    expect(medianSeconds(new Map([[0, 2]]))).toBe(150);
    expect(
      medianSeconds(
        new Map([
          [0, 1],
          [3, 3],
        ]),
      ),
    ).toBe(1_200);
    expect(medianSeconds(new Map([[PLAY_TIME_EDGES.length, 1]]))).toBe(86_400);
  });
});

describe('recordGamePlay', () => {
  it('adds to the sums of the day and keeps nothing of the session but them', async () => {
    await recordGamePlay(play({ os: 'secret-os' }), new Date('2027-03-04T23:59:00Z'));
    const [day, steps] = executed.mock.calls.map((call) => call.slice(1));
    expect(day).toEqual(expect.arrayContaining(['2027-03-04', '0.7.1', 'high', 45, 88, 41, 2, 1]));
    expect(JSON.stringify([day, steps])).not.toContain('secret-os');
    // Each step once, the first time it was said, in name order.
    expect(steps).toEqual(
      expect.arrayContaining([
        ['build_ark', 'plant_lily'],
        [0, 1],
      ]),
    );
  });

  it('writes no step row for a session that finished none', async () => {
    await recordGamePlay(play({ guide: [] }));
    expect(executed).toHaveBeenCalledTimes(1);
  });
});

describe('readPlayStats', () => {
  it('orders versions newest first and the funnel by median playing time', async () => {
    queried
      .mockResolvedValueOnce([
        { version: '0.6.9', sessions: 1, minutes: 5 },
        { version: '0.10.0', sessions: 2, minutes: 9 },
      ])
      .mockResolvedValueOnce([])
      .mockResolvedValueOnce([
        { step: 'late', bucket: 5, finished: 2 },
        { step: 'early', bucket: 0, finished: 3 },
        { step: 'early', bucket: 1, finished: 1 },
      ]);
    const stats = await readPlayStats();
    expect(stats.versions.map((v) => v.version)).toEqual(['0.10.0', '0.6.9']);
    expect(stats.steps).toEqual([
      { step: 'early', finished: 4, medianSeconds: 200 },
      { step: 'late', finished: 2, medianSeconds: 3_150 },
    ]);
  });
});

describe('POST /api/game/play', () => {
  it('answers 204, refuses an unknown field, and takes thirty an hour', async () => {
    expect((await send({ ...play(), id: 'x' }, '192.0.2.40')).status).toBe(400);
    expect(executed).not.toHaveBeenCalled();
    for (let i = 0; i < 30; i++) expect((await send(play(), '192.0.2.41')).status).toBe(204);
    expect((await send(play(), '192.0.2.41')).status).toBe(429);
  });
});

describe('retention', () => {
  it('deletes days older than 400', async () => {
    expect(await prunePlayStats(Date.parse('2028-03-01T12:00:00Z'))).toBe(7);
    const where = { day: { lt: new Date('2027-01-27') } };
    expect(deleteDays).toHaveBeenCalledWith({ where });
    expect(deleteSteps).toHaveBeenCalledWith({ where });
  });
});
