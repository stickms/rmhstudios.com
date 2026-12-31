import type { Domain, World } from './cases';
import { ago, put } from './put';

const A = '/api/slice-it';
const none = '99999999-9999-4999-8999-999999999999';

/** A uuid of this run's own, the same for one name. */
const uuid = (world: World, n: number) =>
  `${n.toString(16).padStart(8, '0')}-0000-4000-8000-${Buffer.from(world.ids.member)
    .toString('hex')
    .slice(-12)
    .padStart(12, '0')}`;

const names = (world: World) => {
  const at = (name: string) => `${world.ids.member}-slice-${name}`;
  return {
    at,
    song: at('alpha'),
    other: at('beta'),
    hidden: at('hidden'),
    long: at('long'),
    draft: uuid(world, 1),
    ranked: uuid(world, 2),
    doomed: uuid(world, 3),
    pack: uuid(world, 4),
    album: uuid(world, 5),
    list: uuid(world, 6),
    closed: uuid(world, 7),
  };
};

const chart = (world: World, id: string, more: Record<string, unknown>) => ({
  id,
  songId: names(world).song,
  authorId: world.ids.member,
  difficulty: 'hard',
  name: id.slice(0, 8),
  notes: JSON.stringify([{ time: 1 }]),
  chartHash: 'a'.repeat(64),
  status: 'draft',
  updatedAt: ago(0),
  createdAt: ago(1),
  ...more,
});

/** Puts the pack, the setlist and what else a write changes back as they were. */
async function restore(world: World) {
  const { db, ids } = world;
  const n = names(world);
  await db.query(`delete from "SongLike" where "songId" = any($1)`, [[n.song, n.hidden]]);
  await db.query(`delete from "SongPlay" where "songId" = any($1)`, [[n.song, n.hidden]]);
  await db.query(`update "Song" set plays = 40 where id = any($1)`, [[n.song, n.hidden]]);
  await db.query(`delete from chart_review where "chartId" = $1`, [n.ranked]);
  await db.query(`delete from "ChartPack" where "curatorId" = any($1) and id <> all($2::uuid[])`, [
    Object.values(ids),
    [n.pack, n.album],
  ]);
  await db.query(`delete from slice_setlist where "ownerId" = any($1) and id <> all($2::uuid[])`, [
    Object.values(ids),
    [n.list, n.closed],
  ]);
  await db.query(`delete from "ChartPackItem" where "packId" = any($1)`, [[n.pack, n.album]]);
  await put(world, 'ChartPack', [
    {
      id: n.pack,
      curatorId: ids.member,
      title: 'Pack',
      isPublic: false,
      createdAt: ago(2),
      updatedAt: ago(2),
    },
    {
      id: n.album,
      curatorId: ids.member,
      title: 'Album',
      kind: 'album',
      artistKey: n.at('art'),
      isPublic: true,
      createdAt: ago(1),
      updatedAt: ago(0),
    },
  ]);
  await db.query(
    `update "ChartPack" set title = 'Pack', description = null, "isPublic" = false where id = $1`,
    [n.pack],
  );
  await put(world, 'ChartPackItem', [
    { packId: n.pack, songId: n.other, position: 10 },
    { packId: n.pack, songId: n.hidden, position: 20 },
    { packId: n.album, songId: n.song, position: 10 },
  ]);
  await db.query(`delete from slice_setlist where id = any($1)`, [[n.list, n.closed]]);
  await put(world, 'slice_setlist', [
    {
      id: n.closed,
      ownerId: ids.other,
      name: 'Public',
      description: 'd',
      isPublic: true,
      songIds: [n.other],
      createdAt: ago(1),
      updatedAt: ago(0),
    },
    {
      id: n.list,
      ownerId: ids.member,
      name: 'List',
      songIds: [n.song, n.at('gone'), n.song],
      createdAt: ago(2),
      updatedAt: ago(2),
    },
  ]);
  await put(world, 'SongComment', [
    {
      id: n.at('comment'),
      songId: n.song,
      userId: ids.other,
      content: 'At 0:12 "é" 👍',
      atSeconds: 12,
      createdAt: ago(1),
      updatedAt: ago(0),
    },
  ]);
  await put(world, 'Chart', [chart(world, n.doomed, {})]);
  await put(world, 'SongLike', [{ id: n.at('like'), songId: n.other, userId: ids.member }]);
}

export const sliceIt: Domain = {
  name: 'slice-it',
  async seed(world) {
    const { db, ids } = world;
    const n = names(world);
    const song = (id: string, more: Record<string, unknown>) => ({
      id,
      title: 'Alpha',
      artist: 'Artist é',
      artistKey: n.at('art'),
      duration: 100.5,
      bpm: 120,
      audioUrl: 'slice-it/audio/x.m4a',
      uploadedBy: ids.member,
      plays: 40,
      createdAt: ago(3),
      updatedAt: ago(3),
      ...more,
    });
    // Of runs before this one on the same database: a random song of one length is this run's.
    await world.db.query(`delete from "Song" where id like '%-slice-long'`);
    await put(world, 'Song', [
      song(n.song, {
        coverUrl: 'slice-it/covers/x.webp',
        genre: 'rock',
        tags: ['x', 'drum-bass'],
        chartRating: 7.5,
        previewStart: 95,
        densityStrip: '[0,255]',
        analysisData: JSON.stringify({
          id: 'a',
          slices: { normal: [{ id: '1', time: 1 }], hard: [] },
        }),
      }),
      song(n.other, {
        title: 'Beta',
        bpm: null,
        plays: 50,
        uploadedBy: ids.other,
        densityStrip: '["x"]',
        createdAt: ago(2),
      }),
      song(n.hidden, {
        title: 'Alphabet',
        isPublic: false,
        uploadedBy: ids.other,
        createdAt: ago(1),
      }),
      song(n.long, {
        title: 'Long',
        artist: 'Somebody',
        artistKey: n.at('solo'),
        duration: 777,
        plays: 0,
        createdAt: ago(4),
      }),
    ]);
    const board = (
      name: string,
      userId: string,
      score: number,
      more: Record<string, unknown> = {},
    ) => ({
      id: n.at(name),
      songId: n.song,
      userId,
      score,
      maxCombo: 3,
      accuracy: 0.5,
      createdAt: ago(1),
      ...more,
    });
    await put(world, 'SongLeaderboard', [
      board('l1', ids.member, 100, { modifiers: '{"speed":1}' }),
      board('l2', ids.member, 300, {
        difficulty: 'hard',
        isFullCombo: true,
        accuracy: null,
      }),
      board('l3', ids.other, 200, { difficulty: 'hard', modPool: 'standard' }),
      board('l4', ids.admin, 900, { createdAt: ago(40) }),
      board('l5', ids.other, 50, { songId: n.other }),
    ]);
    await put(world, 'Player', [
      {
        id: n.at('p1'),
        username: n.at('p1'),
        totalScore: 1000,
        skillRating: 2.5,
        userId: ids.member,
        updatedAt: ago(0),
      },
      {
        id: n.at('p2'),
        username: n.at('p2'),
        totalScore: 2000,
        skillRating: 2.5,
        updatedAt: ago(0),
      },
    ]);
    await put(world, 'Chart', [
      chart(world, n.draft, {}),
      chart(world, n.ranked, {
        authorId: ids.other,
        difficulty: 'expert',
        status: 'public',
        rankStatus: 'ranked',
        rankStatusAt: ago(1),
        rating: 7.5,
        createdAt: ago(2),
      }),
    ]);
    await put(world, 'ChartRevision', [
      {
        id: 7_000_001,
        chartId: n.draft,
        notes: '[1,2]',
        kind: 'autosave',
        createdAt: ago(2),
      },
      {
        id: 7_000_002,
        chartId: n.draft,
        notes: '[]',
        kind: 'publish',
        label: 'é',
        createdAt: ago(1),
      },
    ]);
    await put(world, 'slice_note_stat', [
      {
        chartId: n.draft,
        noteMs: 1000,
        chartHash: 'a'.repeat(64),
        attempts: 9,
        misses: 3,
        updatedAt: ago(0),
      },
      {
        chartId: n.draft,
        noteMs: 999_000,
        chartHash: 'a'.repeat(64),
        attempts: 2,
        misses: 2,
        updatedAt: ago(0),
      },
    ]);
    await put(world, 'slice_run', [
      {
        id: 7_000_001,
        userId: ids.member,
        songId: n.song,
        chartId: n.ranked,
        score: 1,
        accuracy: 0.5,
        maxCombo: 1,
        difficulty: 'hard',
        modPool: 'none',
        modifiers: '{}',
        suspicion: 0.9,
        timingSdMs: 4.5,
        timingMeanMs: -1,
        createdAt: ago(1),
      },
    ]);
    await put(world, 'game_replay', [
      {
        id: n.at('replay'),
        userId: ids.member,
        game: 'slice-it',
        version: 'si-1',
        durationMs: 5,
        data: JSON.stringify({ track: n.song }),
        sizeBytes: 1,
      },
      {
        id: n.at('unlisted'),
        userId: ids.other,
        game: 'slice-it',
        version: 'si-0',
        durationMs: 5,
        data: '{}',
        sizeBytes: 1,
        visibility: 'private',
      },
    ]);
    await restore(world);
    return {};
  },
  cases: [
    {
      endpoint: 'GET /api/slice-it/songs',
      paths: (world) => {
        const n = names(world);
        const mine = `artist=${n.at('art')}`;
        return [
          ...[
            'recent',
            'popular',
            'liked',
            'title',
            'duration',
            'difficulty',
            'artist',
            'bpm',
            'plays',
            'yourScore',
            'relevance',
          ].flatMap((sort) => [
            `${mine}&sort=${sort}`,
            `${mine}&sort=${sort}&dir=asc&limit=1&cursor=1`,
          ]),
          `${mine}&limit=1&cursor=${ago(2).toISOString()}`,
          `${mine}&q=alph`,
          `${mine}&q=alph&sort=yourScore&mine=true`,
          `${mine}&q=alph&sort=title`,
          `${mine}&tags=Drum%20%26%20Bass,x&genre=rock&bpmMin=100&ratingMax=8`,
          `${mine}&packId=${n.pack}`,
          `${mine}&packId=${none}`,
          'shelf=recent',
          'random=1&durationMin=777&durationMax=777',
          'random=1&durationMin=778&durationMax=778',
          'random=1&durationMin=777&durationMax=777&likedOnly=true',
          'bpmMin=200&bpmMax=100',
          'packId=x',
          'limit=0',
          'sort=x',
          'mine=1',
        ].map((query) => `${A}/songs?${query}`);
      },
    },
    {
      endpoint: 'GET /api/slice-it/songs/$id',
      paths: (world) => {
        const n = names(world);
        return [
          n.song,
          `${n.song}?difficulty=hard`,
          `${n.song}?difficulty=easy`,
          n.other,
          n.hidden,
          'nothing',
          `${n.song}?difficulty=x`,
        ].map((id) => `${A}/songs/${id}`);
      },
      // The receipt holds the moment it was signed.
      unstable: ['runToken'],
    },
    {
      endpoint: 'GET /api/slice-it/songs/$id/charts',
      paths: (world) =>
        [names(world).song, names(world).other, names(world).hidden].map(
          (id) => `${A}/songs/${id}/charts`,
        ),
    },
    {
      endpoint: 'GET /api/slice-it/songs/$id/comments',
      paths: (world) => {
        const n = names(world);
        return [
          `${n.song}/comments`,
          `${n.song}/comments?limit=1&cursor=${ago(0).toISOString()}`,
          `${n.hidden}/comments`,
          `${n.song}/comments?limit=51`,
        ].map((path) => `${A}/songs/${path}`);
      },
    },
    {
      endpoint: 'GET /api/slice-it/songs/artists',
      // Other domains make no songs, so these are the whole library.
      paths: ['', '?limit=1', '?limit=41'].map((q) => `${A}/songs/artists${q}`),
    },
    {
      endpoint: 'GET /api/slice-it/songs/artist/$key',
      paths: (world) =>
        [names(world).at('art'), names(world).at('solo'), 'nobody-at-all'].map(
          (key) => `${A}/songs/artist/${key}`,
        ),
    },
    {
      endpoint: 'DELETE /api/slice-it/songs/$id/comments',
      paths: (world) => {
        const n = names(world);
        return [`?commentId=${n.at('comment')}`, '?commentId=none', ''].map(
          (q) => `${A}/songs/${n.song}/comments${q}`,
        );
      },
      before: restore,
      rows: (world) => [
        {
          text: `select id from "SongComment" where "songId" = $1 order by id`,
          values: [names(world).song],
        },
      ],
    },
    {
      endpoint: 'POST /api/slice-it/songs/$id/like',
      paths: (world) =>
        [names(world).song, names(world).hidden, 'nothing'].map((id) => `${A}/songs/${id}/like`),
      before: restore,
      rows: (world) => [
        {
          text: `select "userId" from "SongLike" where "songId" = $1 order by 1`,
          values: [names(world).song],
        },
      ],
    },
    {
      endpoint: 'POST /api/slice-it/songs/$id/play',
      paths: (world) =>
        [names(world).song, names(world).hidden, 'nothing'].map((id) => `${A}/songs/${id}/play`),
      before: restore,
      rows: (world) => [
        {
          text: `select plays from "Song" where id = $1`,
          values: [names(world).song],
        },
        {
          text: `select "userId", count from "SongPlay" where "songId" = $1 order by 1`,
          values: [names(world).song],
        },
      ],
    },
    {
      endpoint: 'GET /api/slice-it/packs',
      paths: (world) =>
        [
          '',
          'scope=mine',
          `artist=${names(world).at('art')}`,
          'kind=album&limit=1&cursor=1',
          'scope=x',
        ].map((q) => `${A}/packs?${q}`),
    },
    {
      endpoint: 'GET /api/slice-it/packs/$id',
      paths: (world) =>
        [names(world).pack, names(world).album, none, 'x'].map((id) => `${A}/packs/${id}`),
    },
    {
      endpoint: 'POST /api/slice-it/packs',
      paths: [`${A}/packs`],
      bodies: (world) => {
        const n = names(world);
        return [
          {
            title: ' New ',
            songIds: [n.other, n.hidden, n.song, n.other, 'no'],
          },
          { title: 'T', description: '', kind: 'course', isPublic: true },
          { title: '' },
          { title: 'T', kind: 'album' },
          {},
        ];
      },
      before: restore,
      // The new pack's id and moment are its own.
      unstable: ['id', 'createdAt'],
      rows: (world) => [
        {
          text: `select p.title, p.description, p.kind, p."isPublic", i."songId", i.position from "ChartPack" p
            left join "ChartPackItem" i on i."packId" = p.id where p."curatorId" = any($1) order by 1, 6`,
          values: [Object.values(world.ids)],
        },
      ],
    },
    ...(['PATCH', 'DELETE'] as const).map((method) => ({
      endpoint: `${method} /api/slice-it/packs/$id`,
      paths: (world: World) => [names(world).pack, none, 'x'].map((id) => `${A}/packs/${id}`),
      ...(method === 'PATCH'
        ? {
            bodies: [
              { title: 'Renamed', description: 'd', isPublic: true },
              { description: null },
              {},
              { title: 1 },
            ],
          }
        : {}),
      before: restore,
      rows: (world: World) => [
        {
          text: `select title, description, "isPublic" from "ChartPack" where id = $1`,
          values: [names(world).pack],
        },
      ],
    })),
    {
      endpoint: 'PATCH /api/slice-it/packs/$id/items',
      paths: (world) =>
        [names(world).pack, names(world).album, none].map((id) => `${A}/packs/${id}/items`),
      bodies: (world) => {
        const n = names(world);
        return [
          { add: [n.song, n.song, n.other, 'no'], order: [n.song, n.hidden] },
          { remove: [n.other] },
          { order: [n.hidden] },
          { add: [] },
        ];
      },
      before: restore,
      rows: (world) => [
        {
          text: `select "packId", "songId", position from "ChartPackItem" where "packId" = any($1) order by 1, 3, 2`,
          values: [[names(world).pack, names(world).album]],
        },
      ],
    },
    {
      endpoint: 'GET /api/slice-it/setlists',
      paths: [`${A}/setlists`],
      // The list of likes has no row, and says now.
      unstable: ['createdAt'],
    },
    {
      endpoint: 'GET /api/slice-it/setlists/$id',
      paths: (world) => {
        const n = names(world);
        return [n.list, n.closed, none, 'liked', 'nope'].map((id) => `${A}/setlists/${id}`);
      },
      unstable: ['createdAt', 'updatedAt'],
    },
    {
      endpoint: 'POST /api/slice-it/setlists',
      paths: [`${A}/setlists`],
      bodies: (world) => {
        const n = names(world);
        return [
          { name: ' New ', songIds: [n.other, n.hidden, n.song, n.other] },
          { name: 'N', description: null, isPublic: true },
          { name: '' },
          {},
        ];
      },
      before: restore,
      unstable: ['id', 'createdAt', 'updatedAt'],
      rows: (world) => [
        {
          text: `select name, description, "isPublic", "songIds" from slice_setlist where "ownerId" = any($1) order by 1, 4`,
          values: [Object.values(world.ids)],
        },
      ],
    },
    ...(['PATCH', 'DELETE'] as const).map((method) => ({
      endpoint: `${method} /api/slice-it/setlists/$id`,
      paths: (world: World) =>
        [names(world).list, names(world).closed, none].map((id) => `${A}/setlists/${id}`),
      ...(method === 'PATCH'
        ? {
            bodies: (world: World) => [
              {
                name: 'M',
                description: 'x',
                isPublic: true,
                songIds: [names(world).other],
              },
              { description: null },
              {},
              { name: '' },
            ],
          }
        : {}),
      before: restore,
      unstable: ['updatedAt'],
      rows: (world: World) => [
        {
          text: `select name, description, "isPublic", "songIds" from slice_setlist where id = any($1) order by 1`,
          values: [[names(world).list, names(world).closed]],
        },
      ],
    })),
    {
      endpoint: 'GET /api/slice-it/charts',
      paths: (world) =>
        [`?songId=${names(world).song}`, '?songId=none', ''].map((q) => `${A}/charts${q}`),
    },
    {
      endpoint: 'GET /api/slice-it/charts/$id',
      paths: (world) =>
        [names(world).draft, names(world).ranked, none, 'x'].map((id) => `${A}/charts/${id}`),
    },
    {
      endpoint: 'DELETE /api/slice-it/charts/$id',
      paths: (world) =>
        [names(world).doomed, names(world).ranked, none].map((id) => `${A}/charts/${id}`),
      before: restore,
      rows: (world) => [
        {
          text: `select id from "Chart" where id = any($1) order by id`,
          values: [[names(world).doomed, names(world).ranked]],
        },
      ],
    },
    {
      endpoint: 'GET /api/slice-it/charts/$id/reviews',
      paths: (world) => [names(world).ranked, none].map((id) => `${A}/charts/${id}/reviews`),
    },
    ...(['PUT', 'DELETE'] as const).map((method) => ({
      endpoint: `${method} /api/slice-it/charts/$id/reviews`,
      paths: (world: World) =>
        [names(world).ranked, names(world).draft, none].map((id) => `${A}/charts/${id}/reviews`),
      ...(method === 'PUT'
        ? {
            bodies: [
              { fit: 4, fun: 5, body: ' "good" ' },
              { fit: 1, fun: 1, body: '' },
              { fit: 6, fun: 1 },
              {},
            ],
          }
        : {}),
      before: restore,
      unstable: ['createdAt'],
      rows: (world: World) => [
        {
          text: `select "userId", fit, fun, body from chart_review where "chartId" = $1 order by 1`,
          values: [names(world).ranked],
        },
      ],
    })),
    {
      endpoint: 'GET /api/slice-it/charts/$id/misses',
      paths: (world) =>
        [names(world).draft, names(world).ranked, none].map((id) => `${A}/charts/${id}/misses`),
    },
    {
      endpoint: 'GET /api/slice-it/charts/$id/revisions',
      paths: (world) =>
        [
          `${names(world).draft}/revisions`,
          `${names(world).draft}/revisions?limit=1`,
          `${names(world).draft}/revisions?limit=51`,
          `${none}/revisions`,
        ].map((path) => `${A}/charts/${path}`),
    },
    {
      endpoint: 'GET /api/slice-it/charts/$id/revisions/$revisionId',
      paths: (world) =>
        ['7000001', '7000002', '1', 'x', '9'.repeat(19)].map(
          (id) => `${A}/charts/${names(world).draft}/revisions/${id}`,
        ),
    },
    {
      endpoint: 'GET /api/slice-it/leaderboard',
      paths: (world) => {
        const song = `songId=${names(world).song}`;
        return [
          '',
          'limit=1&cursor=1',
          song,
          `${song}&limit=1&cursor=1`,
          `${song}&difficulty=hard`,
          `${song}&difficulty=hard&modPool=none`,
          `${song}&window=week`,
          `${song}&scope=friends`,
          `${song}&scope=country`,
          `${song}&scope=x&difficulty=x`,
          'songId=none',
          'cursor=-1',
          'limit=101',
        ].map((q) => `${A}/leaderboard?${q}`);
      },
    },
    {
      endpoint: 'GET /api/slice-it/daily',
      paths: [`${A}/daily`],
      // How long is left of the day.
      unstable: ['resetsInMs'],
    },
    {
      endpoint: 'GET /api/slice-it/shelves',
      paths: ['', '?shelf=hidden-gems', '?shelf=recently-ranked', '?shelf=fresh', '?shelf=x'].map(
        (q) => `${A}/shelves${q}`,
      ),
      fresh: true,
    },
    {
      endpoint: 'GET /api/slice-it/showcase',
      paths: ({ ids }) =>
        [`?userId=${ids.member}`, '?userId=nobody', ''].map((q) => `${A}/showcase${q}`),
    },
    {
      endpoint: 'GET /api/slice-it/uploader-stats',
      paths: ['', '?days=7', '?days=6'].map((q) => `${A}/uploader-stats${q}`),
    },
    {
      endpoint: 'GET /api/slice-it/replay',
      paths: (world) => {
        const song = names(world).song;
        const { member, other } = world.ids;
        return [
          `songId=${song}&userIds=${member},%20${other},,`,
          `songId=${song}&userIds=`,
          `songId=${song}`,
        ].map((q) => `${A}/replay?${q}`);
      },
    },
    {
      endpoint: 'GET /api/slice-it/replay/$id',
      paths: (world) =>
        ['replay', 'unlisted', 'none'].map((name) => `${A}/replay/${names(world).at(name)}`),
    },
    {
      endpoint: 'GET /api/slice-it/admin/review',
      paths: (world) =>
        [
          '',
          '?limit=1',
          `?songId=${names(world).song}&difficulty=hard`,
          '?songId=none',
          '?limit=0',
        ].map((q) => `${A}/admin/review${q}`),
    },
    {
      endpoint: 'GET /api/slice-it/admin/takedown',
      paths: ['', '?months=1', '?months=61'].map((q) => `${A}/admin/takedown${q}`),
    },
  ],
};
