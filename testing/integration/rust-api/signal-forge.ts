import { createHash } from 'node:crypto';
import type { Domain, World } from './cases';
import { insert } from './insert';

const META = { ascensionUnlocked: 2, wins: 1, runs: 4, tutorialDone: true };

/** The column is a uuid. */
const uuid = (text: string) =>
  createHash('md5')
    .update(text)
    .digest('hex')
    .replace(/^(.{8})(.{4})(.{4})(.{4})/, '$1-$2-$3-$4-');

const saved = async ({ db, ids }: World) => {
  const everyone = Object.values(ids);
  await db.query('delete from "SignalForgePlayer" where "userId" = any($1)', [everyone]);
  const player = (userId: string, savedRunState: unknown, n: number) => ({
    id: uuid(userId),
    username: `${userId}-sf`,
    userId,
    highScore: 700 - (n >> 1),
    floorReached: n,
    savedRunState,
    updatedAt: '2026-02-01T00:00:00.000Z',
  });
  await insert(db, 'SignalForgePlayer', [
    player(ids.member, { v: 2, run: { floor: 3 }, meta: META }, 1),
    player(ids.other, { v: 1, floor: 2 }, 2),
    player(ids.banned, null, 3),
  ]);
};

const rows = ({ ids }: World) => [
  {
    text: `select "userId", username, "highScore", "floorReached", "savedRunState" from "SignalForgePlayer"
      where "userId" = any($1) order by "userId"`,
    values: [Object.values(ids)],
  },
];

export const signalForge: Domain = {
  name: 'signal-forge',
  async seed(world) {
    await saved(world);
    return {};
  },
  cases: [
    {
      endpoint: 'GET /api/signal-forge/leaderboard',
      paths: ['/api/signal-forge/leaderboard'],
      before: saved,
      fresh: true,
    },
    {
      endpoint: 'GET /api/signal-forge/load',
      paths: ['/api/signal-forge/load'],
      before: saved,
    },
    {
      endpoint: 'POST /api/signal-forge/save',
      paths: ['/api/signal-forge/save'],
      bodies: [
        { runState: { v: 2, run: null, meta: META } },
        {
          runState: {
            v: 2,
            run: { floor: 9, note: 'é' },
            meta: { ...META, extra: 1 },
            extra: 2,
          },
        },
        { runState: { v: 1, run: null, meta: META } },
        { runState: { v: 2, run: [], meta: META } },
        { runState: { v: 2, run: null, meta: { ...META, wins: -1 } } },
        { runState: { v: 2, meta: META } },
        {},
        'nonsense',
        `{"runState":"${'x'.repeat(520_000)}"}`,
      ],
      before: saved,
      rows,
    },
    {
      endpoint: 'POST /api/signal-forge/abandon',
      paths: ['/api/signal-forge/abandon'],
      before: saved,
      rows,
    },
  ],
};
