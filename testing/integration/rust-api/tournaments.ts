import type { Domain, World } from './cases';
import { insert } from './insert';

const at = ({ ids }: World, name: string | number) => `${ids.member}-tn-${name}`;
const day = (n: number) => new Date(Date.UTC(2026, 0, n)).toISOString();

/** Within every check-in window, and one moment for both servers. */
const soon = new Date(Date.now() + 5 * 60_000).toISOString();

/** Those that a write changes, by their state before it. The member hosts all but `theirs`. */
const changed = ['open', 'later', 'live', 'over', 'theirs', 'plain'];

async function restore(world: World) {
  const { db, ids } = world;
  const all = changed.map((name) => at(world, name));
  await db.query('delete from tournament where id = any($1)', [all]);
  const late = new Date(Date.UTC(2030, 0, 1)).toISOString();
  const tournament = (name: string, more: Record<string, unknown>) => ({
    id: at(world, name),
    name: `Cup "${name}" 👍`,
    gameId: 'void-breaker',
    createdById: ids.member,
    status: 'REGISTRATION',
    createdAt: day(1),
    updatedAt: day(1),
    ...more,
  });
  await insert(db, 'tournament', [
    tournament('open', {
      startsAt: soon,
      checkInMinutes: 30,
      seeding: 'rating',
    }),
    tournament('later', {
      startsAt: late,
      checkInMinutes: 10,
      seeding: 'manual',
    }),
    tournament('live', { status: 'LIVE', gameId: 'slice-it' }),
    tournament('over', { status: 'COMPLETE', gameId: 'gone', startsAt: late }),
    tournament('theirs', {
      createdById: ids.other,
      startsAt: soon,
      checkInMinutes: 60,
      seeding: 'random',
    }),
    tournament('plain', { gameId: 'rmhtype' }),
  ]);
  const members = [ids.member, ids.other, ids.banned];
  await insert(
    db,
    'tournament_entrant',
    changed.flatMap((name) =>
      members.map((userId, n) => ({
        id: at(world, `${name}-e${n}`),
        tournamentId: at(world, name),
        userId,
        joinedAt: day(1 + n),
        seed: name === 'live' || name === 'over' ? 3 - n : null,
        manualSeed: name === 'later' && n > 0 ? 3 - n : null,
        placement: name === 'over' ? n + 1 : null,
        checkedInAt: n === 2 ? day(2) : null,
      })),
    ),
  );
  await insert(
    db,
    'tournament_match',
    ['live', 'over'].flatMap((name) =>
      [0, 1].map((slot) => ({
        id: at(world, `${name}-m${slot}`),
        tournamentId: at(world, name),
        round: 1 + slot,
        slot: 0,
        entrantAId: at(world, `${name}-e1`),
        entrantBId: slot ? at(world, `${name}-e2`) : null,
        state: name === 'over' && !slot ? 'COMPLETE' : 'READY',
        claimedWinnerId: at(world, `${name}-e1`),
        claimedById: ids.other,
        claimedAt: day(3),
        disputedAt: day(4),
        disputedById: ids.banned,
        disputeNote: 'no',
        deadlineAt: day(9),
        proposedAt: day(8),
        proposedById: ids.other,
        updatedAt: day(1),
      })),
    ),
  );
  await insert(db, 'tournament_payout', [
    {
      id: at(world, 'paid'),
      tournamentId: at(world, 'over'),
      userId: ids.member,
      placement: 1,
      amountCoins: 50,
    },
  ]);
  await insert(
    db,
    'bracket_pick',
    [
      [ids.member, 'CHAMPION', 0],
      [ids.member, 'FINALIST', 1],
      [ids.other, 'SEMI', 0],
      [ids.banned, 'CHAMPION', 1],
    ].flatMap(([userId, role, e], n) =>
      ['open', 'over'].map((name) => ({
        id: at(world, `${name}-pick${n}`),
        tournamentId: at(world, name),
        userId,
        role,
        entrantId: at(world, `${name}-e${e}`),
      })),
    ),
  );
  await insert(db, 'elo_rating', [
    {
      id: at(world, 'elo'),
      userId: ids.other,
      game: 'void-breaker',
      rating: 1500,
      updatedAt: day(1),
    },
  ]);
}

const rows = (world: World) => {
  const values = [changed.map((name) => at(world, name))];
  return [
    {
      text: `select id, "checkInMinutes", "checkInNoticeAt", "matchDeadlineHours", seeding from tournament
        where id = any($1) order by id`,
      values,
    },
    {
      text: `select id, "checkedInAt" is not null as here, "manualSeed" from tournament_entrant
        where "tournamentId" = any($1) order by id`,
      values,
    },
    {
      text: `select "tournamentId", "userId", "entrantId", role from bracket_pick
        where "tournamentId" = any($1) order by 1, 2, 3`,
      values,
    },
  ];
};

const each = (suffix: string) => (world: World) =>
  [...changed.map((name) => at(world, name)), 'nothing'].map(
    (id) => `/api/tournaments/${id}${suffix}`,
  );

const write = (
  method: string,
  suffix: string,
  bodies: unknown[] | ((world: World) => unknown[]),
) => ({
  endpoint: `${method} /api/tournaments/$id${suffix}`,
  paths: each(suffix),
  before: restore,
  rows,
  bodies,
});

export const tournaments: Domain = {
  name: 'tournaments',
  async seed(world) {
    await restore(world);
    return {};
  },
  cases: [
    {
      endpoint: 'GET /api/tournaments',
      paths: [
        '',
        'status=REGISTRATION',
        'status=LIVE',
        'status=COMPLETE',
        'status=CANCELLED',
        'status=x',
      ].map((query) => `/api/tournaments?${query}`),
    },
    {
      endpoint: 'GET /api/tournaments/mine',
      paths: (world) =>
        [
          '',
          `cursor=${Buffer.from(`${Date.parse(day(1))}|${at(world, 'open')}`).toString('base64url')}`,
          `cursor=${Buffer.from('nobar').toString('base64url')}`,
          'cursor=',
        ].map((query) => `/api/tournaments/mine?${query}`),
    },
    { endpoint: 'GET /api/tournaments/$id', paths: each(''), before: restore },
    {
      endpoint: 'GET /api/tournaments/$id/seeding',
      paths: each('/seeding'),
      before: restore,
    },
    {
      endpoint: 'GET /api/tournaments/$id/pickem',
      paths: each('/pickem'),
      before: restore,
    },
    write('PUT', '/pickem', (world) => {
      const e = (n: number) => at(world, `open-e${n}`);
      const pick = (role: string, n: number) => ({ role, entrantId: e(n) });
      return [
        { picks: [pick('CHAMPION', 0), pick('SEMI', 1), pick('SEMI', 2)] },
        { picks: [] },
        { picks: [pick('CHAMPION', 0), pick('CHAMPION', 1)] },
        { picks: [pick('CHAMPION', 0), pick('SEMI', 0)] },
        { picks: [{ role: 'SEMI', entrantId: 'nobody' }] },
        { picks: [{ role: 'x', entrantId: e(0) }] },
        { picks: Array(5).fill(pick('SEMI', 0)) },
        {},
      ];
    }),
    write('PUT', '/seeding', (world) => {
      const e = (n: number) => at(world, `later-e${n}`);
      return [
        { method: 'rating' },
        { method: 'manual', order: [e(2), e(0)] },
        { order: [e(1), e(0), e(2)] },
        { order: [] },
        { order: [e(0), e(0)] },
        { method: 'random', order: ['nobody'] },
        { method: 'x' },
        { order: null },
        {},
      ];
    }),
    write('POST', '/checkin', [undefined]),
    write('PUT', '/checkin', (world) => [
      { userId: world.ids.other, checkedIn: true },
      { userId: world.ids.banned, checkedIn: false },
      { userId: 'nobody', checkedIn: true },
      { userId: world.ids.other },
      {},
    ]),
    write('PATCH', '/checkin', [
      { checkInMinutes: 15 },
      { checkInMinutes: null },
      { checkInMinutes: 60 },
      { checkInMinutes: 20 },
      { checkInMinutes: '15' },
      {},
    ]),
    write('PUT', '/schedule-settings', [
      { matchDeadlineHours: 24 },
      { matchDeadlineHours: null },
      { matchDeadlineHours: 25 },
      {},
    ]),
  ],
};
