import type { Domain, World } from './cases';
import { insert } from './insert';

/** A day of the daily games, so many days before today's in New York. */
const day = (ago = 0) =>
  new Date(Date.now() - ago * 86_400_000).toLocaleDateString('en-CA', {
    timeZone: 'America/New_York',
  });

const MODES = ['lights-out', 'alibi', 'spectrum', 'outcast', 'chainlink', 'impostor', 'globeset'];

const reports = async ({ db, ids }: World) => {
  await db.query('delete from daily_puzzle_report where "userId" = any($1)', [Object.values(ids)]);
  // One sent before, which a second send takes the place of, and a day an admin has looked at.
  await insert(db, 'daily_puzzle_report', [
    {
      id: `${ids.member}-report`,
      userId: ids.member,
      gameMode: 'alibi',
      dateKey: day(),
      kind: 'other',
      note: 'before',
      updatedAt: '2026-01-01T00:00:00.000Z',
    },
    {
      id: `${ids.admin}-report`,
      userId: ids.admin,
      gameMode: 'outcast',
      dateKey: day(1),
      kind: 'other',
      updatedAt: '2026-01-01T00:00:00.000Z',
      reviewedAt: '2026-01-02T00:00:00.000Z',
      reviewOutcome: 'stands',
      reviewNote: 'As "written" 👍',
    },
  ]);
};

export const dailyPuzzles: Domain = {
  name: 'daily-puzzles',
  async seed({ db, ids }) {
    // The member and `other` follow each other; the member follows the admin, who does not follow back.
    await insert(
      db,
      'follow',
      [
        [ids.member, ids.other],
        [ids.other, ids.member],
        [ids.member, ids.admin],
        [ids.member, ids.banned],
        [ids.banned, ids.member],
      ].map(([followerId, followingId]) => ({
        id: `dp-${followerId}-${followingId}`,
        followerId,
        followingId,
      })),
    );
    const readers = [ids.member, ids.other, ids.admin, ids.banned];
    await insert(
      db,
      'daily_puzzle_score',
      readers.flatMap((userId, who) =>
        MODES.flatMap((gameMode, at) =>
          [0, 1, 2, 4, 5].map((ago) => ({
            id: `${userId}-dp-${at}-${ago}`,
            userId,
            gameMode,
            dateKey: day(ago),
            score: 20 * at + who + ago,
            moves: gameMode === 'lights-out' ? 4 + who + ago : null,
            timeSeconds: gameMode === 'globeset' ? 70 - who + 400 * ago : null,
            dnf: who === 1 && ago === 2,
            hintUsed: who === 2 ? null : ago === 1,
            resultJson: ago === 0 ? { z: 1, a: [1.5, 'é "q"'], '2': null } : null,
            createdAt: `2026-03-0${who + 1}T0${at}:0${ago}:00.000Z`,
          })),
        ),
      ),
    );
    await insert(db, 'daily_puzzle', [
      {
        id: 'dp-puzzle-today',
        gameMode: 'alibi',
        dateKey: day(),
        source: 'fallback',
        data: { title: 'é', clues: [1, 2.5], _solution: {} },
      },
      {
        id: 'dp-puzzle-old',
        gameMode: 'outcast',
        dateKey: day(60),
        source: 'fallback',
        data: {},
      },
    ]);
    return {};
  },
  cases: [
    {
      endpoint: 'GET /api/daily-puzzles/puzzle',
      paths: [
        '',
        `gameMode=alibi&date=${day()}`,
        `gameMode=outcast&date=${day(60)}`,
        `gameMode=outcast&date=${day(61)}`,
        `gameMode=alibi&date=${day(-1)}`,
        'gameMode=alibi&date=2026-1-1',
        'gameMode=lights-out&date=2026-01-01',
        'gameMode=alibi',
      ].map((query) => `/api/daily-puzzles/puzzle?${query}`),
    },
    {
      endpoint: 'GET /api/daily-puzzles/leaderboard',
      paths: [
        ...MODES.map((mode) => `gameMode=${mode}&date=${day()}`),
        `gameMode=alibi&date=${day(2)}&limit=1`,
        `gameMode=alibi&date=${day(2)}&limit=0`,
        `gameMode=alibi&date=${day(2)}&limit=%202%20`,
        `gameMode=alibi&date=${day(2)}&limit=1e1`,
        'gameMode=alibi&date=2001-01-01',
        'gameMode=alibi&date=nope',
        'gameMode=chess&date=2026-01-01',
        '',
      ].map((query) => `/api/daily-puzzles/leaderboard?${query}`),
    },
    {
      endpoint: 'GET /api/daily-puzzles/results',
      paths: [
        ...MODES.map((mode) => `gameMode=${mode}`),
        `gameMode=alibi&date=${day()}`,
        'gameMode=alibi&date=2001-01-01',
        'gameMode=alibi&date=nope',
        'gameMode=alibi&date=',
        'gameMode=chess',
        '',
      ].map((query) => `/api/daily-puzzles/results?${query}`),
    },
    {
      endpoint: 'GET /api/daily-puzzles/stats',
      paths: ['/api/daily-puzzles/stats'],
      fresh: true,
    },
    {
      endpoint: 'GET /api/daily-puzzles/following',
      paths: [
        ...MODES.map((mode) => `gameMode=${mode}&date=${day()}`),
        `gameMode=alibi&date=${day(2)}`,
        'gameMode=alibi&date=2026-02-31',
        'gameMode=alibi',
        `gameMode=chess&date=${day()}`,
        '',
      ].map((query) => `/api/daily-puzzles/following?${query}`),
    },
    {
      endpoint: 'GET /api/daily-puzzles/following/summary',
      paths: [`date=${day()}`, `date=${day(2)}`, 'date=2001-01-01', 'date=2026-02-31', ''].map(
        (query) => `/api/daily-puzzles/following/summary?${query}`,
      ),
    },
    {
      endpoint: 'PUT /api/daily-puzzles/report',
      paths: ['/api/daily-puzzles/report'],
      bodies: () => [
        { gameMode: 'alibi', dateKey: day(), kind: 'unclear' },
        { gameMode: 'alibi', dateKey: day(), kind: 'other', note: '  é  ' },
        {
          gameMode: 'outcast',
          dateKey: day(1),
          kind: 'wrong-answer',
          note: ' ',
        },
        { gameMode: 'spectrum', dateKey: day(), kind: 'other', extra: 1 },
        // Not played, too old, not yet, no day.
        { gameMode: 'alibi', dateKey: day(3), kind: 'other' },
        { gameMode: 'alibi', dateKey: day(14), kind: 'other' },
        { gameMode: 'alibi', dateKey: day(-1), kind: 'other' },
        { gameMode: 'alibi', dateKey: '2026-02-31', kind: 'other' },
        { gameMode: 'lights-out', dateKey: day(), kind: 'other' },
        { gameMode: 'alibi', dateKey: day(), kind: 'bad' },
        { gameMode: 'alibi', dateKey: day(), kind: 'other', note: null },
        {
          gameMode: 'alibi',
          dateKey: day(),
          kind: 'other',
          note: 'x'.repeat(301),
        },
        {},
        '[',
      ],
      before: reports,
      rows: ({ ids }) => [
        {
          text: 'select "userId", "gameMode", "dateKey", kind, note, "reviewOutcome", "reviewNote", "reviewedAt" from daily_puzzle_report where "userId" = any($1) order by 1, 2, 3',
          values: [Object.values(ids)],
        },
      ],
    },
  ],
};
