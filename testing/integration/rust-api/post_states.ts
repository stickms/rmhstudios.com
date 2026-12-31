import type { Domain, World } from './cases';
import { ago, put } from './rows';

const id = ({ ids }: World, name: string) => `${ids.member}-ps-${name}`;
const mine = (world: World) => `${world.ids.member}-ps-%`;

const POSTS = ['one', 'two', 'three', 'four', 'theirs', 'private', 'segment', 'community', 'gone', 'over', 'nothing'];
const paths =
  (tail: string, posts = POSTS) =>
  (world: World) =>
    posts.map((post) => `/api/rmharks/${id(world, post)}/${tail}`);

/** The takes and their votes, as they were seeded. */
async function restore(world: World) {
  const { db, ids } = world;
  await db.query(`update rmheet set "takeAgreeCount" = 2, "takeDisagreeCount" = 1 where id like $1`, [mine(world)]);
  await db.query(`delete from rmheet_take_vote where "rmheetId" like $1`, [mine(world)]);
  await put(db, 'rmheet_take_vote', [
    {
      id: id(world, 'v'),
      rmheetId: id(world, 'one'),
      userId: ids.other,
      agree: false,
    },
  ]);
}

const rows = (world: World) => {
  const values = [mine(world)];
  return [
    {
      text: `select id, "takeAgreeCount", "takeDisagreeCount" from rmheet where id like $1 order by id`,
      values,
    },
    {
      text: `select "rmheetId", "userId", agree from rmheet_take_vote where "rmheetId" like $1 order by 1, 2`,
      values,
    },
  ];
};

export const postStates: Domain = {
  name: 'post_states',
  async seed(world) {
    const { db, ids } = world;
    const at = (name: string) => id(world, name);
    const post = (name: string, userId: string, more: Record<string, unknown> = {}) => ({
      id: at(name),
      userId,
      content: `Post ${name}`,
      createdAt: ago(3, 'day'),
      updatedAt: new Date(),
      ...more,
    });
    await put(db, 'rmheet', [
      post('one', ids.member, { isTake: true }),
      post('two', ids.member),
      post('three', ids.member),
      post('four', ids.member),
      post('theirs', ids.other, { isTake: true }),
      post('private', ids.other, { isTake: true, audience: 'PRIVATE' }),
      post('segment', ids.member, { threadRootId: at('one') }),
      post('community', ids.member, { communityId: `${ids.member}-open` }),
      post('gone', ids.member, { deletedAt: new Date(0), isTake: true }),
      post('over', ids.member, { expiresAt: new Date(0) }),
    ]);
    await restore(world);
    return {};
  },
  cases: [
    {
      endpoint: 'GET /api/rmharks/$id/take',
      before: restore,
      paths: paths('take'),
    },
    {
      endpoint: 'POST /api/rmharks/$id/take',
      before: restore,
      paths: paths('take', ['one', 'theirs', 'private', 'two', 'gone', 'nothing']),
      bodies: [{ vote: 'agree' }, { vote: 'disagree' }, { vote: 'yes' }, {}],
      rows,
    },
  ],
};
