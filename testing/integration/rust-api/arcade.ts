import type { Domain, World } from './cases';
import { insert } from './insert';
import { dailyMutator, utcDayKey } from '@/lib/arcade/seeded';
import { challengesForDay } from '@/lib/quests/arcade';

const TODAY = utcDayKey();
const MUTATOR = dailyMutator(TODAY);
/** When an attempt that is long enough to be a run was begun. */
const start = Date.now();
const begun = () => new Date(start - 10 * 60_000).toISOString();

const runs = async ({ db, ids }: World) => {
  const everyone = Object.values(ids);
  await db.query('delete from arcade_seed_run where "userId" = any($1)', [everyone]);
  const run = (
    kind: string,
    gameId: string,
    seedKey: string,
    userId: string,
    more: Record<string, unknown> = {},
  ) => ({
    id: `ar-${kind}-${seedKey}-${userId}`,
    kind,
    gameId,
    seedKey,
    userId,
    startedAt: begun(),
    ...more,
  });
  const done = (score: number, minute = 0) => ({
    score,
    finishedAt: `2026-01-01T00:0${minute}:00.000Z`,
    detail: { sorted: 3 },
  });
  await insert(db, 'arcade_seed_run', [
    // The member has begun today's, and has not finished.
    run('daily', MUTATOR.gameId, TODAY, ids.member),
    run('basket', 'laundry-sort', TODAY, ids.member),
    run('daily', MUTATOR.gameId, TODAY, ids.other, done(900)),
    run('basket', 'laundry-sort', TODAY, ids.other, done(900)),
    run('basket', 'laundry-sort', TODAY, ids.admin, done(900, 1)),
    run('seed', 'dream-rift', '7:hard-mls', ids.member, done(500)),
    run('seed', 'dream-rift', '7:hard-mls', ids.other, done(800)),
    run('seed', 'dream-rift', '7:hard-mls', ids.banned, done(999)),
  ]);
};

const runRows = ({ ids }: World) => [
  {
    text: 'select kind, "gameId", "seedKey", "userId", score, detail, "finishedAt" is null as open from arcade_seed_run where "userId" = any($1) order by 1, 2, 3, 4',
    values: [Object.values(ids)],
  },
];

const notes = async ({ db }: World) => {
  await db.query("delete from game_patch_note where id like 'pn-%'");
  await db.query('delete from admin_audit_log where "targetId" like \'pn-%\'');
  await insert(
    db,
    'game_patch_note',
    Array.from({ length: 23 }, (_, n) => ({
      id: `pn-${String(n).padStart(2, '0')}`,
      gameId: 'laundry-sort',
      version: `1.${n}`,
      title: `Note ${n} é "q"`,
      body: 'Body',
      createdAt: `2026-01-01T00:00:${String(n >> 1).padStart(2, '0')}.000Z`,
    })),
  );
};

const noteRows = () => [
  {
    text: "select id, title, body from game_patch_note where id like 'pn-%' order by 1",
  },
  {
    text: 'select "adminId", action, "targetType", "targetId", detail from admin_audit_log where "targetId" like \'pn-%\' order by 2, 4',
  },
];

const playing = async ({ db, ids }: World) => {
  await db.query('delete from game_play_status where "userId" = any($1)', [Object.values(ids)]);
  await insert(
    db,
    'game_play_status',
    [
      [ids.member, 'finished', 61],
      [ids.other, 'completed', 120],
      [ids.admin, 'playing', null],
    ].map(([userId, status, finishMinutes]) => ({
      id: `ps-${userId}`,
      userId,
      gameId: 'laundry-sort',
      status,
      finishMinutes,
      updatedAt: '2026-01-01T00:00:00.000Z',
    })),
  );
};

const playingRows = ({ ids }: World) => [
  {
    text: 'select "userId", "gameId", status, "finishMinutes" from game_play_status where "userId" = any($1) order by 1, 2',
    values: [Object.values(ids)],
  },
];

/** With `timedOut`, `other` may not comment. The case after the one that needs it lifts it again. */
const tips = async ({ db, ids }: World, timedOut = false) => {
  await db.query("delete from achievement_tip where id like 'tip-%'");
  await db.query(
    'delete from achievement_tip where "userId" = any($1) and "achievementId" like \'social.%\'',
    [Object.values(ids)],
  );
  await db.query("delete from feature_restriction where id = 'fr-tip'");
  const tip = (name: string, userId: string, more: Record<string, unknown> = {}) => ({
    id: `tip-${name}`,
    achievementId: 'social.first_post',
    userId,
    body: `Tip ${name} é`,
    votes: 0,
    createdAt: '2026-01-01T00:00:00.000Z',
    ...more,
  });
  await insert(db, 'achievement_tip', [
    tip('mine', ids.member, { moderatedAt: '2026-01-02T00:00:00.000Z' }),
    tip('theirs', ids.other, { votes: 2 }),
    tip('gone', ids.other, { moderatedAt: '2026-01-02T00:00:00.000Z' }),
    tip('a1', ids.admin, { createdAt: '2026-01-02T00:00:00.000Z' }),
    tip('a2', ids.admin, { createdAt: '2026-01-03T00:00:00.000Z' }),
    tip('a3', ids.admin, { createdAt: '2026-01-04T00:00:00.000Z' }),
  ]);
  await insert(db, 'achievement_tip_vote', [{ tipId: 'tip-theirs', userId: ids.member }]);
  if (!timedOut) return;
  await insert(db, 'feature_restriction', [
    {
      id: 'fr-tip',
      userId: ids.other,
      adminId: ids.admin,
      feature: 'comment',
      reason: 'x',
      expiresAt: '2099-01-01T00:00:00.000Z',
    },
  ]);
};

const tipRows = ({ ids }: World) => [
  {
    text: 'select "userId", "achievementId", body, votes from achievement_tip where "userId" = any($1) order by 1, 2, 3',
    values: [Object.values(ids)],
  },
  {
    text: 'select "tipId", "userId" from achievement_tip_vote where "tipId" like \'tip-%\' order by 1, 2',
  },
];

const detail = { sorted: 30, wrong: 1, missed: 2, bestCombo: 4 };

export const arcade: Domain = {
  name: 'arcade',
  async seed({ db, ids }) {
    const [first, second] = challengesForDay(TODAY);
    await insert(
      db,
      'user_quest',
      [
        {
          questId: first!.id,
          progress: 99999,
          completed: true,
          claimed: false,
        },
        { questId: second!.id, progress: 0, completed: false, claimed: false },
      ].map((row, n) => ({
        id: `uq-arcade-${n}`,
        userId: ids.member,
        periodKey: TODAY,
        ...row,
      })),
    );
    await insert(db, 'streak', [
      {
        userId: ids.member,
        kind: 'arcade',
        current: 3,
        longest: 9,
        updatedAt: '2026-01-01T00:00:00.000Z',
      },
    ]);
    return {};
  },
  cases: [
    { endpoint: 'GET /api/arcade', paths: ['/api/arcade'] },
    {
      endpoint: 'GET /api/arcade/daily',
      paths: ['/api/arcade/daily'],
      before: runs,
      fresh: true,
    },
    {
      endpoint: 'POST /api/arcade/daily/start',
      paths: ['/api/arcade/daily/start'],
      before: runs,
      rows: runRows,
    },
    {
      endpoint: 'GET /api/arcade/runs',
      paths: [
        'gameId=dream-rift&seedKey=7:hard-mls',
        'gameId=dream-rift&seedKey=none',
        'gameId=dream-rift',
        `gameId=${'x'.repeat(49)}&seedKey=a`,
      ].map((query) => `/api/arcade/runs?${query}`),
      before: runs,
      fresh: true,
    },
    {
      endpoint: 'POST /api/arcade/runs',
      paths: ['/api/arcade/runs'],
      bodies: [
        {
          kind: 'daily',
          gameId: MUTATOR.gameId,
          seedKey: TODAY,
          score: 100,
          detail: { sorted: 30 },
        },
        { kind: 'daily', gameId: MUTATOR.gameId, seedKey: TODAY, score: 100 },
        {
          kind: 'daily',
          gameId: MUTATOR.gameId,
          seedKey: '2001-01-01',
          score: 1,
        },
        {
          kind: 'seed',
          gameId: 'dream-rift',
          seedKey: '7:hard-mls',
          score: 700,
        },
        {
          kind: 'seed',
          gameId: 'dream-rift',
          seedKey: '7:hard-mls',
          score: 100,
          detail: { a: 1.5 },
        },
        {
          kind: 'seed',
          gameId: 'dream-rift',
          seedKey: '8:easy-constructor',
          score: 1,
        },
        {
          kind: 'seed',
          gameId: 'dream-rift',
          seedKey: '4294967296:hard-mls',
          score: 1,
        },
        {
          kind: 'seed',
          gameId: 'dream-rift',
          seedKey: '8:hard-nobody',
          score: 1,
        },
        {
          kind: 'seed',
          gameId: 'laundry-sort',
          seedKey: '8:relaxed-6e1',
          score: 240,
          detail: { sorted: 1 },
        },
        {
          kind: 'seed',
          gameId: 'laundry-sort',
          seedKey: '8:relaxed-60',
          score: 241,
          detail: { sorted: 1 },
        },
        {
          kind: 'seed',
          gameId: 'laundry-sort',
          seedKey: '8:relaxed-60',
          score: 1,
        },
        { kind: 'seed', gameId: 'chess', seedKey: '8:a-b', score: 1 },
        {
          kind: 'seed',
          gameId: 'dream-rift',
          seedKey: '8:hard-mls',
          score: -1,
        },
        {
          kind: 'seed',
          gameId: 'dream-rift',
          seedKey: '8:hard-mls',
          score: 1,
          detail: { a: '1' },
        },
        {
          kind: 'seed',
          gameId: 'dream-rift',
          seedKey: '8:hard-mls',
          score: 1,
          detail: [],
        },
        {},
      ],
      before: runs,
      rows: runRows,
    },
    {
      endpoint: 'GET /api/arcade/basket',
      paths: ['/api/arcade/basket'],
      before: runs,
      fresh: true,
    },
    {
      endpoint: 'POST /api/arcade/basket/start',
      paths: ['/api/arcade/basket/start'],
      before: runs,
      rows: runRows,
    },
    {
      endpoint: 'POST /api/arcade/basket/finish',
      paths: ['/api/arcade/basket/finish'],
      bodies: [
        { score: 100, detail },
        { score: 7200, detail: { ...detail, extra: 1 } },
        { score: 7201, detail },
        { score: 1.5, detail },
        { score: 1, detail: { sorted: 1 } },
        {},
      ],
      before: runs,
      rows: runRows,
    },
    {
      endpoint: 'GET /api/arcade/backlog',
      paths: ['gameId=laundry-sort', 'gameId=void-breaker', 'gameId=nothing', ''].map(
        (query) => `/api/arcade/backlog?${query}`,
      ),
      before: playing,
      fresh: true,
    },
    {
      endpoint: 'PUT /api/arcade/backlog',
      paths: ['/api/arcade/backlog'],
      bodies: [
        { gameId: 'laundry-sort', status: 'completed', finishMinutes: 30 },
        { gameId: 'laundry-sort', status: 'want', finishMinutes: 30 },
        { gameId: 'void-breaker', status: 'finished', finishMinutes: null },
        { gameId: 'nothing', status: 'want' },
        { gameId: 'laundry-sort', status: 'done' },
        { gameId: 'laundry-sort', status: 'want', finishMinutes: 0 },
        {},
      ],
      before: playing,
      rows: playingRows,
    },
    {
      endpoint: 'DELETE /api/arcade/backlog',
      paths: ['gameId=laundry-sort', 'gameId=nothing', ''].map(
        (query) => `/api/arcade/backlog?${query}`,
      ),
      before: playing,
      rows: playingRows,
    },
    {
      endpoint: 'GET /api/arcade/patch-notes',
      paths: ['path=/laundry-sort', 'path=/nowhere', 'path=', ''].map(
        (query) => `/api/arcade/patch-notes?${query}`,
      ),
      before: notes,
      fresh: true,
    },
    {
      endpoint: 'GET /api/arcade/patch-notes/admin/$gameId',
      paths: [
        'laundry-sort',
        'laundry-sort?cursor=1767225610000_pn-20',
        'laundry-sort?cursor=junk',
        `laundry-sort?cursor=${'1'.repeat(81)}`,
        'void-breaker',
        'nothing',
      ].map((tail) => `/api/arcade/patch-notes/admin/${tail}`),
      before: notes,
    },
    {
      endpoint: 'PATCH /api/arcade/patch-notes/$id',
      paths: ['/api/arcade/patch-notes/pn-01', '/api/arcade/patch-notes/pn-nothing'],
      bodies: [{ title: ' New ', body: ' é ', version: '9' }, { title: '', body: 'x' }, {}],
      before: notes,
      rows: noteRows,
    },
    {
      endpoint: 'DELETE /api/arcade/patch-notes/$id',
      paths: ['/api/arcade/patch-notes/pn-01', '/api/arcade/patch-notes/pn-nothing'],
      before: notes,
      rows: noteRows,
    },
    {
      endpoint: 'GET /api/arcade/tips',
      paths: [
        'achievementId=social.first_post',
        'achievementId=social.posts_10',
        'achievementId=nothing',
        '',
      ].map((query) => `/api/arcade/tips?${query}`),
      before: tips,
    },
    {
      endpoint: 'POST /api/arcade/tips',
      paths: ['/api/arcade/tips'],
      bodies: [
        { achievementId: 'social.first_post', body: '  A good long tip é  ' },
        { achievementId: 'social.posts_10', body: 'A good long tip' },
        { achievementId: 'nothing', body: 'A good long tip' },
        { achievementId: 'social.first_post', body: 'short   ' },
        {},
      ],
      before: (world) => tips(world, true),
      rows: tipRows,
      // A new tip's id is its own.
      unstable: ['id'],
    },
    {
      endpoint: 'PUT /api/arcade/tips',
      paths: ['/api/arcade/tips'],
      bodies: ['tip-theirs', 'tip-mine', 'tip-gone', 'tip-a1', 'nothing', 'x'.repeat(41)]
        .map((tipId): unknown => ({ tipId }))
        .concat([{}]),
      before: tips,
      rows: tipRows,
    },
  ],
};
