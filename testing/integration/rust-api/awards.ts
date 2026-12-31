import type { Domain, World } from './cases';
import { insert } from './insert';
import { ago, people } from './rows';

const id = ({ ids }: World, name: string) => `${ids.member}-a-${name}`;

const given = (world: World) => {
  const at = (name: string) => id(world, name);
  const award = (name: string, awardId: string, entityType: string, entityId: string, hidden = false) => ({
    id: at(name),
    awardId,
    giverId: at('giver'),
    anonymous: false,
    hidden,
    entityType,
    entityId,
    createdAt: ago(1, 'hour'),
  });
  return [
    award('g1', 'gold', 'rmhark', at('mine')),
    award('g2', 'gold', 'rmhark', at('mine')),
    award('g3', 'star', 'rmhark', at('mine')),
    award('g4', 'star', 'rmhark', at('mine'), true),
    award('t1', 'bronze', 'rmhark', at('theirs')),
    award('c1', 'bronze', 'comment', at('comment')),
    award('u1', 'bronze', 'guide', at('mine')),
    award('n1', 'bronze', 'rmhark', at('nothing')),
  ];
};

/** The awards as they began. */
async function reset(world: World) {
  await world.db.query('delete from content_award where id like $1', [`${world.ids.member}-a-%`]);
  await insert(world.db, 'content_award', given(world));
}

const spent = (world: World) => [
  { text: 'select "userId", coins from user_profile where "userId" = any($1) order by 1', values: [[world.ids.member, world.ids.other]] },
  {
    text: `select "senderId", "recipientId", amount, type, note, "entityType", "entityId" from coin_transaction
      where "entityId" like $1 order by amount, "recipientId"`,
    values: [`${world.ids.member}-a-%`],
  },
  {
    text: `select "awardId", "giverId", anonymous, "entityType", "entityId" from content_award
      where "giverId" = $1 order by 1`,
    values: [world.ids.other],
  },
  {
    text: `select "userId", "actorId", type, preview, "entityId" from notification where "entityId" like $1 order by 4`,
    values: [`${world.ids.member}-a-%`],
  },
];

/** `other` has 130 coins: enough for one bronze award and not for two. */
async function purse(world: World) {
  const { db, ids } = world;
  await reset(world);
  await db.query('delete from coin_transaction where "entityId" like $1', [`${ids.member}-a-%`]);
  await db.query('delete from content_award where "giverId" = $1', [ids.other]);
  await db.query('delete from notification where "entityId" like $1', [`${ids.member}-a-%`]);
  await db.query(
    `insert into user_profile (id, "userId", coins, "updatedAt") values ($1, $2, 130, now())
      on conflict ("userId") do update set coins = 130`,
    [`${ids.other}-purse`, ids.other],
  );
}

export const awards: Domain = {
  name: 'awards',
  async seed(world) {
    const { db, ids } = world;
    const at = (name: string) => id(world, name);
    await people(db, [{ id: at('giver'), name: 'Giver' }]);
    await insert(db, 'rmheet', [
      {
        id: at('mine'),
        userId: ids.member,
        content: 'x',
        updatedAt: new Date(),
      },
      {
        id: at('theirs'),
        userId: ids.other,
        content: 'x',
        updatedAt: new Date(),
      },
    ]);
    await insert(db, 'rmheet_comment', [
      {
        id: at('comment'),
        rmheetId: at('theirs'),
        userId: ids.member,
        content: 'x',
        updatedAt: new Date(),
      },
    ]);
    await reset(world);
    return {};
  },
  cases: [
    {
      endpoint: 'POST /api/awards/$id/hide',
      paths: (world) => ['g1', 't1', 'c1', 'u1', 'n1', 'nothing'].map((name) => `/api/awards/${id(world, name)}/hide`),
      before: reset,
      rows: (world) => [
        {
          text: 'select id, hidden from content_award where id like $1 order by 1',
          values: [`${world.ids.member}-a-%`],
        },
      ],
    },

    {
      endpoint: 'GET /api/awards',
      paths: (world) => [
        `/api/awards?entityType=rmhark&entityId=${id(world, 'mine')}`,
        `/api/awards?entityType=comment&entityId=${id(world, 'comment')}`,
        '/api/awards?entityType=rmhark&entityId=nothing',
        '/api/awards?entityType=post&entityId=x',
        '/api/awards?entityType=rmhark&entityId=',
        '/api/awards',
      ],
      before: reset,
    },
    {
      endpoint: 'POST /api/awards',
      paths: ['/api/awards'],
      bodies: (world) => {
        const good = { awardId: 'bronze', entityType: 'rmhark', entityId: id(world, 'mine') };
        return [
          good,
          { ...good, anonymous: true },
          { ...good, awardId: 'gold' },
          { ...good, awardId: 'tin' },
          { ...good, entityId: 'nothing' },
          { ...good, entityId: id(world, 'theirs') },
          { ...good, entityType: 'guide' },
          { ...good, entityType: 'x' },
          { ...good, anonymous: 'yes' },
          {},
        ];
      },
      before: purse,
      rows: spent,
    },
    {
      endpoint: 'POST /api/awards',
      paths: ['/api/awards'],
      bodies: (world) => [{ awardId: 'bronze', entityType: 'rmhark', entityId: id(world, 'mine') }],
      atOnce: true,
      readers: ['other'],
      before: purse,
      rows: spent,
    },
  ],
};
