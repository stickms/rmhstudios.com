import type { Domain, World } from './cases';
import { insert } from './insert';

const DAY = 86_400_000;
/** From one moment on, so that both servers find the same rows. */
const start = Date.now();
const ago = (ms: number) => new Date(start - ms).toISOString();
const today = () => new Date().toISOString().slice(0, 10).replaceAll('-', '');
const at = (world: World, name: string) => `${world.ids.member}-${name}`;
const BODY = 'A saved text with é, 👍 and "quotes" to type.';
/** A curve that fits a run of `seconds` over `BODY`. */
const curve = (length: number, steps: number) =>
  Array.from({ length: steps }, (_, n) => Math.round((length * (n + 1)) / steps));

const text = (id: string, userId: string, more: object = {}) => ({
  id,
  userId,
  title: id.slice(-8),
  body: BODY,
  runs: 0,
  createdAt: ago(3 * DAY),
  updatedAt: ago(2 * DAY),
  ...more,
});

/** The text that writes change, with two runs and a ghost. */
const restore = async (world: World) => {
  const { db, ids } = world;
  const id = at(world, 'changed');
  await db.query('delete from rmhtype_text where id = $1', [id]);
  await db.query('delete from rmhtype_ghost where "passageId" = $1', [`text:${id}`]);
  await db.query('delete from rmhtype_text where id = $1', [at(world, 'theirs')]);
  await insert(db, 'rmhtype_text', [
    text(id, ids.member, { runs: 2, bestWpm: 20, bestAccuracy: 90 }),
    text(at(world, 'theirs'), ids.other),
  ]);
  await insert(
    db,
    'rmhtype_text_run',
    [1, 2].map((n) => ({
      id: `${id}-run${n}`,
      textId: id,
      userId: ids.member,
      wpm: 10 * n,
      accuracy: 90,
      timeMs: 20_000,
      createdAt: ago(n * DAY),
    })),
  );
};
const changedRows = (world: World) => [
  {
    text: 'select title, body, runs, "bestWpm", "bestAccuracy" from rmhtype_text where id = $1',
    values: [at(world, 'changed')],
  },
  {
    text: 'select wpm, accuracy, "timeMs" from rmhtype_text_run where "textId" = $1 order by wpm',
    values: [at(world, 'changed')],
  },
  {
    text: 'select "userId", wpm, "timeMs", samples from rmhtype_ghost where "passageId" = $1',
    values: [`text:${at(world, 'changed')}`],
  },
];

/** What everybody has typed fastest. */
const ghosts = async ({ db, ids }: World) => {
  const { member } = ids;
  await db.query('delete from rmhtype_ghost where "userId" = any($1)', [Object.values(ids)]);
  await insert(db, 'rmhtype_ghost', [
    ...['easy-01', 'easy-02', 'code-py-fib', 'lore'].map((passageId, n) => ({
      userId: member,
      passageId,
      wpm: 80 - (n >> 1),
      timeMs: 15_000 + n,
      samples: [2, 4, 6],
      updatedAt: ago(n * DAY),
    })),
  ]);
};

const noNewTexts = async ({ db }: World) => {
  await db.query("delete from rmhtype_text where title like 'rust %'");
};

const challengeRows = async (world: World) => {
  const { db, ids } = world;
  await db.query('delete from rmhtype_challenge where id like $1', [at(world, 'duel%')]);
  const duel = (name: string, more: object) => ({
    id: at(world, `duel${name}`),
    challengerId: ids.other,
    opponentId: ids.member,
    passageId: 'easy-01',
    challengerWpm: 60.5,
    challengerAccuracy: 95,
    challengerTimeMs: 17_000,
    samples: [1, 2, 3],
    status: 'pending',
    createdAt: ago(DAY),
    expiresAt: ago(-DAY),
    ...more,
  });
  await insert(db, 'rmhtype_challenge', [
    duel('a', {}),
    duel('b', {
      challengerId: ids.member,
      opponentId: ids.other,
      passageId: 'code-py-fib',
      status: 'racing',
      createdAt: ago(2 * DAY),
    }),
    duel('c', {
      status: 'done',
      passageId: 'gone',
      outcome: 'draw',
      finished: true,
      opponentWpm: 60.5,
      opponentAccuracy: 99,
      opponentTimeMs: 16_000,
      settledAt: ago(DAY),
    }),
    duel('old', { expiresAt: ago(1000), createdAt: ago(9 * DAY) }),
    duel('admin', { challengerId: ids.admin, createdAt: ago(3 * DAY) }),
  ]);
};

const dailyToday = async ({ db, ids }: World, startedSeconds: number) => {
  const everyone = Object.values(ids);
  await db.query('delete from rmhtype_daily_entry where "userId" = any($1) and day = $2', [
    everyone,
    today(),
  ]);
  await insert(db, 'rmhtype_daily_entry', [
    {
      id: `${ids.member}-today`,
      userId: ids.member,
      day: today(),
      passageId: 'easy-02',
      startedAt: ago(startedSeconds * 1000),
    },
  ]);
};
const dailyRows = ({ ids }: World) => [
  {
    text: `select "userId", "passageId", "finishedAt" is null as open, wpm is null as unscored, accuracy
      from rmhtype_daily_entry where "userId" = any($1) and day = $2 order by "userId"`,
    values: [Object.values(ids), today()],
  },
];
/** `easy-02`. */
const PASSAGE = 'She sells seashells by the seashore while the sun sets behind the old lighthouse.';

export const rmhtype: Domain = {
  name: 'rmhtype',
  async seed(world) {
    const { db, ids } = world;
    const { member, other, admin } = ids;
    await restore(world);
    await challengeRows(world);
    await insert(db, 'rmhtype_text', [
      text(at(world, 'kept'), member),
      text(at(world, 'theirs'), other),
      ...Array.from({ length: 50 }, (_, n) =>
        text(at(world, `full${n}`), admin, {
          updatedAt: ago(DAY + n * 1000),
        }),
      ),
    ]);
    await insert(
      db,
      'follow',
      [
        [member, other],
        [other, member],
        [member, admin],
        [admin, member],
      ].map(([followerId, followingId]) => ({
        id: `${followerId}>${followingId}`,
        followerId,
        followingId,
      })),
    );
    await ghosts(world);
    await insert(
      db,
      'rmhtype_key_stat',
      [
        ['a', 40, 2, 9000],
        ['B', 6, 0, 1350],
        ['é', 6, 0, 1350],
        ['e', 6, 0, 1350],
        [' ', 90, 9, 90_000],
        ['z', 3, 3, 6000],
        [';', 10, 5, 4000],
      ].map(([key, attempts, errors, totalMs]) => ({
        userId: member,
        key,
        layout: 'qwerty',
        attempts,
        errors,
        totalMs,
        updatedAt: ago(DAY),
      })),
    );
    await insert(db, 'rmhtype_lesson_progress', [
      {
        userId: member,
        lessonId: 'l01',
        bestWpm: 20,
        bestAccuracy: 98,
        stars: 3,
        attempts: 2,
        completedAt: ago(DAY),
        updatedAt: ago(DAY),
      },
    ]);
    await insert(db, 'rmhtype_profile', [
      { id: at(world, 'profile'), userId: member, updatedAt: ago(DAY) },
    ]);
    const days = [1, 2, 3, 40, 100, 120, 200, 400];
    await insert(
      db,
      'rmhtype_match',
      days.map((n) => ({
        id: at(world, `match${n}`),
        roomId: 'r',
        difficulty: n % 3 ? 'medium' : 'hard',
        passageId: 'easy-01',
        passageLength: n % 2 ? 'short' : 'long',
        rounds: 1,
        playerCount: n % 2 ? 1 : 3,
        isSolo: n % 2 === 1,
        results: {},
      })),
    );
    await insert(
      db,
      'rmhtype_match_player',
      days.map((n) => ({
        id: at(world, `player${String(n).padStart(3, '0')}`),
        matchId: at(world, `match${n}`),
        profileId: at(world, 'profile'),
        userId: member,
        userName: 'm',
        rank: 2,
        wpm: 40 + (n % 7) + 0.5,
        accuracy: 90 + (n % 5),
        timeMs: 20_000,
        score: 1,
        createdAt: ago(n * DAY),
      })),
    );
    const entry = (userId: string, back: number, wpm: number | null) => ({
      id: `${userId}-daily${back}`,
      userId,
      day: new Date(Date.now() - back * DAY).toISOString().slice(0, 10).replaceAll('-', ''),
      passageId: 'easy-02',
      startedAt: ago(back * DAY + 60_000),
      finishedAt: wpm === null ? null : ago(back * DAY),
      wpm,
      accuracy: wpm === null ? null : 97.5,
      timeMs: wpm === null ? null : 20_000,
    });
    await insert(db, 'rmhtype_daily_entry', [
      entry(member, 1, 55.5),
      entry(member, 2, 44),
      entry(other, 1, 70),
      entry(admin, 1, 55.5),
    ]);
    return {};
  },
  cases: [
    {
      endpoint: 'GET /api/rmhtype/texts',
      paths: ['/api/rmhtype/texts'],
    },
    {
      endpoint: 'POST /api/rmhtype/texts',
      paths: ['/api/rmhtype/texts'],
      bodies: [
        {
          title: 'rust  new\ttext ',
          body: 'Line one of it\r\n\tand line two.',
        },
        { title: 'rust short', body: 'too short' },
        { title: 'rust \u0001', body: BODY },
        { title: '', body: BODY },
        { title: `rust ${'x'.repeat(90)}`, body: BODY },
        { title: 'rust no body' },
        null,
        'nonsense',
      ],
      before: noNewTexts,
      rows: () => [
        {
          text: `select "userId", title, body, runs, "bestWpm" from rmhtype_text where title like 'rust %'
            order by "userId", title`,
        },
      ],
    },
    {
      endpoint: 'GET /api/rmhtype/texts/$textId',
      paths: (world) =>
        ['changed', 'theirs', 'none', 'x'.repeat(40)].map(
          (name) => `/api/rmhtype/texts/${at(world, name).slice(0, 80)}`,
        ),
    },
    {
      endpoint: 'PATCH /api/rmhtype/texts/$textId',
      paths: (world) =>
        ['changed', 'theirs'].map((name) => `/api/rmhtype/texts/${at(world, name)}`),
      bodies: [
        { title: 'renamed' },
        { body: BODY },
        { body: 'Another body that is long enough.' },
        { title: 'both', body: 'Another body that is long enough.' },
        {},
        { title: null },
        { body: 'no' },
      ],
      before: restore,
      rows: changedRows,
    },
    {
      endpoint: 'DELETE /api/rmhtype/texts/$textId',
      paths: (world) => ['changed', 'none'].map((name) => `/api/rmhtype/texts/${at(world, name)}`),
      before: restore,
      rows: changedRows,
    },
    {
      endpoint: 'POST /api/rmhtype/texts/$textId/runs',
      paths: (world) =>
        ['changed', 'theirs'].map((name) => `/api/rmhtype/texts/${at(world, name)}/runs`),
      bodies: [
        { wpm: 30, accuracy: 95, timeMs: 20_000, typedLength: BODY.length },
        {
          wpm: 30,
          accuracy: 95,
          timeMs: 20_000,
          typedLength: BODY.length,
          samples: curve(BODY.length, 80),
        },
        {
          wpm: 1,
          accuracy: 80,
          timeMs: 20_000,
          typedLength: 20,
          samples: curve(BODY.length, 80),
        },
        {
          wpm: 30,
          accuracy: 95,
          timeMs: 20_000,
          typedLength: 40,
          samples: [BODY.length],
        },
        { wpm: 249, accuracy: 100, timeMs: 60_000, typedLength: 10 },
        { wpm: 30, accuracy: 95, timeMs: 20_000, typedLength: 3000 },
        { wpm: 251, accuracy: 95, timeMs: 20_000, typedLength: 40 },
        { wpm: 30, accuracy: 95, timeMs: 0, typedLength: 40 },
        { wpm: 30, accuracy: 95, timeMs: 20_000, typedLength: 40, samples: [] },
      ],
      before: restore,
      rows: changedRows,
    },
    {
      endpoint: 'GET /api/rmhtype/keystats',
      paths: ['', '?layout=qwerty', '?layout=dvorak', '?layout=x'].map(
        (query) => `/api/rmhtype/keystats${query}`,
      ),
    },
    {
      endpoint: 'POST /api/rmhtype/keystats',
      paths: ['/api/rmhtype/keystats'],
      bodies: [
        {
          layout: 'colemak',
          keys: [
            { key: 'A', attempts: 5, errors: 9, totalMs: 99_999 },
            { key: 'a', attempts: 1, errors: 0, totalMs: 100 },
            { key: '\t', attempts: 2, errors: 1, totalMs: 300 },
            { key: '👍', attempts: 2, errors: 0, totalMs: 300 },
            { key: 'ab', attempts: 2, errors: 0, totalMs: 300 },
          ],
        },
        { layout: 'colemak', keys: [] },
        {
          layout: 'x',
          keys: [{ key: 'a', attempts: 1, errors: 0, totalMs: 1 }],
        },
        {
          layout: 'qwerty',
          keys: [{ key: 'a', attempts: 0, errors: 0, totalMs: 1 }],
        },
      ],
      before: async ({ db, ids }) => {
        await db.query("delete from rmhtype_key_stat where layout = 'colemak'");
        await insert(db, 'rmhtype_key_stat', [
          {
            userId: ids.member,
            key: 'a',
            layout: 'colemak',
            attempts: 3,
            errors: 1,
            totalMs: 500,
            updatedAt: ago(DAY),
          },
        ]);
      },
      rows: () => [
        {
          text: `select "userId", key, attempts, errors, "totalMs" from rmhtype_key_stat where layout = 'colemak'
            order by "userId", key collate "C"`,
        },
      ],
    },
    {
      endpoint: 'DELETE /api/rmhtype/keystats',
      paths: ['/api/rmhtype/keystats?layout=azerty', '/api/rmhtype/keystats?layout=x'],
      before: async ({ db, ids }) => {
        await insert(db, 'rmhtype_key_stat', [
          {
            userId: ids.member,
            key: 'q',
            layout: 'azerty',
            attempts: 3,
            updatedAt: ago(DAY),
          },
        ]);
      },
      rows: () => [
        {
          text: `select "userId", key from rmhtype_key_stat where layout = 'azerty' order by 1, 2`,
        },
      ],
    },
    {
      endpoint: 'GET /api/rmhtype/lessons/progress',
      paths: ['/api/rmhtype/lessons/progress'],
    },
    {
      endpoint: 'POST /api/rmhtype/lessons/progress',
      paths: ['/api/rmhtype/lessons/progress'],
      bodies: [
        { lessonId: 'l01', wpm: 5, accuracy: 50 },
        { lessonId: 'l02', wpm: 17.5, accuracy: 99 },
        { lessonId: 'dv-l01', wpm: 9, accuracy: 91 },
        { lessonId: 'nope', wpm: 9, accuracy: 91 },
        { lessonId: 'l01', wpm: 999, accuracy: 91 },
        {},
      ],
      before: async ({ db, ids }) => {
        await db.query(
          `delete from rmhtype_lesson_progress where "lessonId" <> 'l01' or "userId" <> $1`,
          [ids.member],
        );
        await db.query(
          `update rmhtype_lesson_progress set "bestWpm" = 20, "bestAccuracy" = 98, stars = 3, attempts = 2`,
        );
      },
      rows: () => [
        {
          text: `select "userId", "lessonId", "bestWpm", "bestAccuracy", stars, attempts,
            "completedAt" is null as fresh from rmhtype_lesson_progress order by 1, 2`,
        },
      ],
    },
    {
      endpoint: 'GET /api/rmhtype/progress',
      paths: [
        '?range=30d&mode=all&tz=UTC',
        '?range=90d&mode=solo&tz=Europe%2FParis',
        '?range=1y&mode=races&tz=Asia%2FTokyo',
        '?range=all&mode=all&tz=America%2FNew_York',
        '?range=30d&mode=all',
        '?range=2d&mode=all&tz=UTC',
      ].map((query) => `/api/rmhtype/progress${query}`),
      nodes: () =>
        ['US%2FPacific', 'Nowhere'].map(
          (tz) => `/api/rmhtype/progress?range=30d&mode=all&tz=${tz}`,
        ),
    },
    {
      endpoint: 'GET /api/rmhtype/progress/runs',
      paths: (world) =>
        [
          '?mode=all',
          '?mode=solo',
          '?mode=races',
          `?mode=all&cursor=${encodeURIComponent(ago(50 * DAY))}`,
          `?mode=all&cursor=${encodeURIComponent(`${ago(0)}~${at(world, 'player040')}`)}`,
          '?mode=x',
          '',
        ].map((query) => `/api/rmhtype/progress/runs${query}`),
      nodes: () => ['/api/rmhtype/progress/runs?mode=all&cursor=never'],
    },
    {
      endpoint: 'GET /api/rmhtype/daily',
      paths: ['/api/rmhtype/daily'],
      before: (world) => dailyToday(world, 30),
    },
    {
      endpoint: 'POST /api/rmhtype/daily/start',
      paths: ['/api/rmhtype/daily/start'],
      before: (world) => dailyToday(world, 30),
      rows: dailyRows,
    },
    {
      endpoint: 'POST /api/rmhtype/daily/finish',
      paths: ['/api/rmhtype/daily/finish'],
      bodies: () => [
        { day: today(), correct: PASSAGE.length, total: PASSAGE.length + 3 },
        { day: today(), correct: 1, total: 2 },
        { day: today(), correct: 90, total: 9000 },
        { day: '20200101', correct: 1, total: 2 },
        { day: 'x', correct: 1, total: 2 },
        { day: today(), correct: -1, total: 2 },
        {},
      ],
      before: (world) => dailyToday(world, 60),
      rows: dailyRows,
      // The server's clock scores the run, and the two requests are some milliseconds apart.
      unstable: ['timeMs', 'wpm'],
    },
    {
      endpoint: 'GET /api/rmhtype/daily/leaderboard',
      paths: () => {
        const yesterday = new Date(Date.now() - DAY).toISOString().slice(0, 10).replaceAll('-', '');
        return [
          `?day=${yesterday}&scope=global`,
          `?day=${yesterday}&scope=friends`,
          `?day=${today()}&scope=global`,
          '?day=20200101&scope=global',
          '?day=x&scope=global',
          `?day=${yesterday}`,
        ].map((query) => `/api/rmhtype/daily/leaderboard${query}`);
      },
      fresh: true,
    },
    {
      endpoint: 'GET /api/rmhtype/ghosts/$passageId',
      paths: (world) =>
        [
          'easy-01',
          'lore',
          'none',
          `text:${at(world, 'kept')}`,
          `text:${at(world, 'theirs')}`,
          'x'.repeat(81),
        ].map((id) => `/api/rmhtype/ghosts/${id}`),
    },
    {
      endpoint: 'DELETE /api/rmhtype/ghosts',
      paths: ['/api/rmhtype/ghosts'],
      before: async ({ db, ids }) => {
        await ghosts({ db, ids } as World);
        await insert(db, 'rmhtype_ghost', [
          {
            userId: ids.other,
            passageId: 'easy-03',
            wpm: 50,
            timeMs: 1,
            samples: [1],
            updatedAt: ago(DAY),
          },
        ]);
      },
      rows: ({ ids }) => [
        {
          text: 'select "passageId" from rmhtype_ghost where "userId" = $1 order by 1',
          values: [ids.other],
        },
      ],
    },
    {
      endpoint: 'GET /api/rmhtype/challenges',
      paths: ['/api/rmhtype/challenges'],
      before: challengeRows,
    },
    {
      endpoint: 'POST /api/rmhtype/challenges/$id/decline',
      paths: (world) =>
        ['duela', 'duelb', 'duelc', 'none'].map(
          (name) => `/api/rmhtype/challenges/${at(world, name)}/decline`,
        ),
      before: challengeRows,
      rows: (world) => [
        {
          text: `select id, status, "settledAt" is null as open from rmhtype_challenge where id like $1 order by id`,
          values: [at(world, 'duel%')],
        },
      ],
    },
    {
      endpoint: 'GET /api/rmhtype/challenges/mutuals',
      paths: ['/api/rmhtype/challenges/mutuals'],
    },
    {
      endpoint: 'GET /api/rmhtype/challenges/runs',
      paths: ['/api/rmhtype/challenges/runs'],
    },
    {
      endpoint: 'PUT /api/rmhtype/challenges/settings',
      paths: ['/api/rmhtype/challenges/settings'],
      bodies: [{ enabled: true }, { enabled: false }, { enabled: 'no' }, {}],
      before: async ({ db }) => {
        await db.query('delete from rmhtype_challenge_opt_out');
      },
      rows: () => [
        {
          text: 'select "userId" from rmhtype_challenge_opt_out order by 1',
        },
      ],
    },
  ],
};
