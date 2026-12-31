import type { Domain, World } from './cases';
import { insert } from './insert';

/** The Monday of this week, in UTC. */
const week = () => {
  const day = new Date();
  day.setUTCDate(day.getUTCDate() - ((day.getUTCDay() + 6) % 7));
  return day.toISOString().slice(0, 10);
};
const at = ({ ids }: World, name: string) => `${ids.member}-${name}`;

const tricks = async (world: World) => {
  const { db, ids } = world;
  await db.query('delete from nightrail_trick where week in ($1, $2)', [week(), '2026-01-05']);
  const trick = (name: string, authorId: string, votes: number, more: object = {}) => ({
    id: at(world, name),
    week: week(),
    authorId,
    level: 2,
    score: 500,
    multiplier: 2.5,
    chain: ['é "q"'],
    votes,
    createdAt: '2026-02-01T00:00:00.000Z',
    ...more,
  });
  await insert(db, 'nightrail_trick', [
    trick('theirs', ids.other, 3),
    trick('admins', ids.admin, 3, { score: 900, chain: null }),
    trick('banned', ids.banned, 9),
    trick('old', ids.member, 1, { week: '2026-01-05' }),
  ]);
  await insert(db, 'nightrail_trick_vote', [
    { trickId: at(world, 'theirs'), userId: ids.member, week: week() },
  ]);
};

const player = async (world: World) => {
  await tricks(world);
  const { db, ids } = world;
  await insert(db, 'NightrailPlayer', [
    {
      id: at(world, 'player'),
      username: at(world, 'player'),
      userId: ids.member,
      highScore: 1000,
    },
  ]);
  await db.query('update "NightrailPlayer" set "highScore" = 1000 where "userId" = $1', [
    ids.member,
  ]);
};

const rows = () => [
  {
    text: `select "authorId", level, score, multiplier, chain, votes from nightrail_trick where week = $1
      order by "authorId"`,
    values: [week()],
  },
  {
    text: `select "trickId", "userId" from nightrail_trick_vote where week = $1 order by "userId"`,
    values: [week()],
  },
];

export const nightrail: Domain = {
  name: 'nightrail',
  async seed(world) {
    await player(world);
    return {};
  },
  cases: [
    {
      endpoint: 'GET /api/nightrail/tricks',
      paths: ['/api/nightrail/tricks'],
      before: tricks,
      fresh: true,
    },
    {
      endpoint: 'POST /api/nightrail/tricks',
      paths: ['/api/nightrail/tricks'],
      bodies: [
        { level: 1, score: 700, multiplier: 1.5, chain: ['Signal Flare'] },
        { level: 1, score: 7000, multiplier: 1.5, chain: ['Signal Flare'] },
        { level: 1, score: 700, multiplier: 1.5, chain: ['Not a trick'] },
        { level: 6, score: 700, multiplier: 1.5, chain: ['Signal Flare'] },
        { level: 1, score: 700, multiplier: 0.5, chain: [] },
        {},
      ],
      before: player,
      rows,
    },
    {
      endpoint: 'POST /api/nightrail/tricks/vote',
      paths: ['/api/nightrail/tricks/vote'],
      bodies: (world) => [
        { trickId: at(world, 'theirs') },
        { trickId: at(world, 'admins') },
        { trickId: at(world, 'old') },
        { trickId: 'none' },
        { trickId: '' },
      ],
      before: tricks,
      rows,
    },
  ],
};
