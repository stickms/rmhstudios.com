import type { Case, Domain, World } from './cases';
import { insert } from './insert';

const RECT = { type: 'rect', rows: 3, cols: 3 };
/** A 3x3 board and the presses that clear it: three of the corners. */
const CELLS = '111100101';

const boards = async ({ db, ids }: World) => {
  const everyone = Object.values(ids);
  // The names are the same in every run on one database.
  await db.query(`delete from lights_out_board where "authorId" = any($1) or id like 'lo-%'`, [everyone]);
  const board = (name: string, authorId: string, more: Record<string, unknown> = {}) => ({
    id: `lo-${name}`,
    authorId,
    title: `Board ${name} é "q"`,
    shape: RECT,
    cells: CELLS,
    optimalMoves: 3,
    playCount: 0,
    solveCount: 0,
    createdAt: '2026-02-01T00:00:00.000Z',
    ...more,
  });
  await insert(db, 'lights_out_board', [
    board('mine', ids.member, { playCount: 2 }),
    board('theirs', ids.other, { playCount: 5 }),
    board('hidden', ids.other, { hidden: true }),
    board('banned', ids.banned),
    board('odd', ids.other, { shape: { type: 'rect', rows: 9, cols: 9 } }),
    board('plus', ids.other, {
      shape: { type: 'custom', label: '✚ Plus' },
      cells: '111111111',
    }),
    ...Array.from({ length: 27 }, (_, n) =>
      board(`n${String(n).padStart(2, '0')}`, ids.admin, {
        playCount: n >> 2,
        createdAt: `2026-01-01T00:00:${String(n >> 1).padStart(2, '0')}.000Z`,
      }),
    ),
  ]);
  const play = (board: string, userId: string, bestMoves: number | null) => ({
    id: `${userId}-${board}`,
    boardId: `lo-${board}`,
    userId,
    bestMoves,
    solvedAt: bestMoves === null ? null : '2026-02-02T00:00:00.000Z',
    updatedAt: '2026-02-02T00:00:00.000Z',
  });
  await insert(db, 'lights_out_board_play', [
    play('theirs', ids.member, 9),
    play('theirs', ids.admin, 5),
    play('theirs', ids.banned, 3),
    play('theirs', ids.other, null),
    play('mine', ids.other, 3),
  ]);
};

const tables = ({ ids }: World) => [
  {
    text: 'select "authorId", title, shape, cells, "optimalMoves", "playCount", "solveCount", hidden from lights_out_board where "authorId" = any($1) order by 1, 2, 3, 4',
    values: [Object.values(ids)],
  },
  {
    text: 'select "boardId", "userId", "bestMoves", "solvedAt" is null as unsolved from lights_out_board_play where "userId" = any($1) and "boardId" like \'lo-%\' order by 1, 2',
    values: [Object.values(ids)],
  },
];

const on = (method: string, tail: string, bodies?: unknown[]): Case => ({
  endpoint: `${method} /api/lights-out/b/$id${tail}`,
  paths: ['theirs', 'mine', 'hidden', 'banned', 'odd', 'plus', 'nothing'].map(
    (name) => `/api/lights-out/b/lo-${name}${tail}`,
  ),
  bodies,
  before: boards,
  rows: tables,
});

export const lightsOut: Domain = {
  name: 'lights-out',
  cases: [
    {
      endpoint: 'GET /api/lights-out/b',
      paths: [
        '',
        'tab=recent',
        'tab=played',
        'tab=mine',
        'cursor=lo-n20',
        'tab=played&cursor=lo-n10',
        'cursor=lo-hidden',
        'tab=mine&cursor=lo-theirs',
        'cursor=nothing',
        'cursor=',
        'tab=old',
        `cursor=${'x'.repeat(201)}`,
      ].map((query) => `/api/lights-out/b?${query}`),
      before: boards,
    },
    on('GET', ''),
    on('DELETE', ''),
    on('POST', '/play'),
    {
      ...on('POST', '/solve', [
        {
          presses: [
            [0, 0],
            [0, 2],
            [2, 2],
          ],
        },
        {
          presses: [
            [0, 0],
            [0, 2],
            [2, 2],
            [1, 1],
            [1, 1],
          ],
        },
        { presses: [[0, 0]] },
        { presses: [[9, 9]] },
        { presses: [[0, 0, 0]] },
        { presses: [] },
        { presses: [[0, 32]] },
        { presses: [[0.5, 0]] },
        {},
      ]),
    },
    {
      endpoint: 'POST /api/lights-out/b',
      paths: ['/api/lights-out/b'],
      bodies: [
        { title: ' New é ', shape: RECT, cells: CELLS },
        { title: 'Extra', shape: { ...RECT, size: 2 }, cells: CELLS },
        { title: 'Dark', shape: RECT, cells: '000000000' },
        { title: 'Easy', shape: RECT, cells: '110100000' },
        {
          title: 'Never',
          shape: { type: 'rect', rows: 5, cols: 5 },
          cells: `1${'0'.repeat(24)}`,
        },
        { title: 'Short', shape: RECT, cells: '1111' },
        {
          title: 'Tri',
          shape: { type: 'triangle', size: 4 },
          cells: '1111111111',
        },
        {
          title: 'Big',
          shape: { type: 'rect', rows: 8, cols: 3 },
          cells: CELLS,
        },
        { title: 'Unknown', shape: { ...RECT, mask: [] }, cells: CELLS },
        { title: '', shape: RECT, cells: CELLS },
        { title: 'x'.repeat(61), shape: RECT, cells: CELLS },
        { title: 'Letters', shape: RECT, cells: 'abcabcabc' },
        {},
      ],
      before: boards,
      rows: tables,
      // A new board's id is its own.
      unstable: ['id'],
    },
  ],
};
