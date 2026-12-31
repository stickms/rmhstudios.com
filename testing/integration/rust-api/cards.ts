import type { Case, Domain, World } from './cases';
import { insert } from './insert';
import { ago } from './rows';

const at = ({ ids }: World, name: string) => `${ids.member}-c-${name}`;
const readers = ({ ids }: World) => [ids.member, ids.other, ids.admin];
const updatedAt = new Date().toISOString();

/** Open and closed listings, bids and offers of the member's and of another's, and one card stack. */
const offers: Case['before'] = async (world) => {
  const { db, ids } = world;
  const mine = `${at(world, '')}%`;
  for (const table of ['listing', 'card_buy_order', 'card_trade'])
    await db.query(`delete from ${table} where id like $1`, [mine]);
  await db.query(`delete from user_card where "gameId" = 'nightrail' and "userId" = any($1)`, [
    readers(world),
  ]);
  await insert(db, 'user_card', [
    {
      userId: ids.member,
      gameId: 'nightrail',
      cardIndex: 1,
      count: 2,
      updatedAt,
    },
  ]);
  const listing = (name: string, sellerId: string, more = {}) => ({
    id: at(world, name),
    kind: 'CARD',
    sellerId,
    priceCoins: 10,
    gameId: 'nightrail',
    cardIndex: 1,
    createdAt: ago(1, 'day'),
    updatedAt,
    ...more,
  });
  await insert(db, 'listing', [
    listing('l1', ids.member),
    // No stack of it yet.
    listing('l2', ids.member, { cardIndex: 2, foil: true }),
    listing('l3', ids.member, { status: 'SOLD' }),
    listing('l4', ids.other),
  ]);
  const order = (name: string, buyerId: string, status: string) => ({
    id: at(world, name),
    buyerId,
    gameId: 'nightrail',
    cardIndex: name.charCodeAt(1) % 8,
    priceCoins: 10,
    status,
  });
  await insert(db, 'card_buy_order', [
    order('o1', ids.member, 'OPEN'),
    order('o2', ids.member, 'FILLED'),
    order('o3', ids.other, 'OPEN'),
  ]);
  const trade = (name: string, fromId: string, toId: string, status: string) => ({
    id: at(world, name),
    fromId,
    toId,
    status,
    expiresAt: '2099-01-01T00:00:00.000Z',
  });
  await insert(db, 'card_trade', [
    trade('t1', ids.member, ids.other, 'PENDING'),
    trade('t2', ids.member, ids.other, 'ACCEPTED'),
    trade('t3', ids.other, ids.member, 'PENDING'),
  ]);
};
const rows: Case['rows'] = (world) => [
  ...['listing', 'card_buy_order', 'card_trade'].map((table) => ({
    text: `select id, status, "closedAt" is null as open from ${table} where id like $1 order by id`,
    values: [`${at(world, '')}%`],
  })),
  {
    text: `select "userId", "cardIndex", foil, count from user_card
      where "gameId" = 'nightrail' and "userId" = any($1) order by 1, 2, 3`,
    values: [readers(world)],
  },
];
const cancel = (path: string, key: string, names: string[]): Case => ({
  endpoint: `POST ${path}`,
  paths: [path],
  bodies: (world: World) => [
    ...[...names, 'none'].map((name) => ({ [key]: at(world, name) })),
    { [key]: '' },
    { [key]: 'x'.repeat(65) },
    {},
  ],
  before: offers,
  rows,
});

export const cards: Domain = {
  name: 'cards',
  cases: [
    cancel('/api/games/market/cancel', 'listingId', ['l1', 'l2', 'l3', 'l4']),
    cancel('/api/games/market/order-cancel', 'orderId', ['o1', 'o2', 'o3']),
    cancel('/api/games/trades/cancel', 'tradeId', ['t1', 't2', 't3']),
  ],
};
