/**
 * Trade-share cards (RMexcHange R10), the server half.
 *
 * `buildTradeSnapshot` prices a member's own round trip or open position from rmx-server, as that member: their fills
 * (`/v1/fills`, current season only, because rmx-server resolves the member's account for this season), the mid for an
 * open position, and public candles for the chart. Nothing a client sends is a number on the card; the client names
 * only a symbol and, for a closed trade, the sell order that closed it. A member cannot name someone else's order: the
 * fills read are the authenticated member's.
 *
 * `readTradeCard` is the one read path for every surface (the feed card, the share page, the OG image): it answers only
 * when the viewer may read the post the card is attached to (deleted, expired, audience, blocks, private community, paid
 * unlock).
 */
import { z } from 'zod';
import { db } from '@/lib/db.server';
import { rmxRequest } from '@/lib/exchange/client.server';
import { accountResponse, candlesResponse, fillsResponse, tickerResponse } from '@/lib/exchange/contracts';
import {
  centsToDec,
  chartWindow,
  decToUnits,
  matchFifo,
  openResult,
  thinPoints,
  unitsToDec,
  type ShareFill,
  type ShareInterval,
  type TradeCard,
  type TradeResult,
} from '@/lib/exchange/trade-share';
import { INSTRUMENTS } from '@features/rmexchange/engine/instruments';
import { canReadThread } from '@/lib/feed/audience.server';
import { isLocked } from '@/lib/feed/map-feed-item.server';
import { isExpired } from '@/lib/posts-plus/constants';
import { resolveUserDisplay } from '@/lib/user-display';

export type ShareRef = { kind: 'closed'; symbol: string; orderId: string } | { kind: 'open'; symbol: string };

/**
 * The `trade` field of a new post: it names one of the author's trades and nothing else. Unknown keys (a client's
 * `pnl`, `userId`) are stripped; the figures come from the author's fills, never from here.
 */
export const tradeRefSchema = z
  .object({
    kind: z.enum(['closed', 'open']),
    symbol: z.string().regex(/^[A-Z0-9]{1,8}$/),
    // The sell order that closed a round trip; required for `closed`, absent for `open`.
    orderId: z
      .string()
      .regex(/^\d{1,20}$/)
      .optional(),
    // Show the RMHUSD amount as well as the percentage.
    showAmount: z.boolean().default(true),
  })
  .refine((t) => (t.kind === 'closed') === (t.orderId !== undefined), {
    message: 'A closed trade names its sell order; an open position names none.',
  });

/** Shares per member per rolling hour. */
export const SHARES_PER_HOUR = 10;

/**
 * The most fills read per symbol (10 pages of 500). FIFO over a partial history misprices a trade, so a longer history
 * refuses the share (`history_unavailable`) rather than guess. shortcut: raise it, or price from rmx-server lots, if
 * members reach it.
 */
const MAX_FILL_PAGES = 10;

/** What a new `ExchangeTradeShare` row holds, apart from the post and the member's choice to show the amount. */
export interface TradeSnapshot {
  seasonId: bigint;
  symbol: string;
  status: 'closed' | 'open';
  qty: bigint;
  qtyDecimals: number;
  entryPx: bigint;
  exitPx: bigint;
  entryAt: Date;
  exitAt: Date;
  pnl: bigint;
  pnlBp: number;
  chartInterval: ShareInterval;
  chart: [number, number][];
}

export type SnapshotOutcome =
  | { ok: true; snapshot: TradeSnapshot }
  | {
      ok: false;
      status: number;
      code: 'unknown_symbol' | 'trade_not_found' | 'no_position' | 'no_price' | 'history_unavailable';
    };

const tsMs = (t: number | string) => (typeof t === 'number' ? t : Date.parse(t));

/** Every fill the member has in the symbol this season, or null when the whole history could not be read. */
async function memberFills(userId: string, symbol: string, qd: number): Promise<ShareFill[] | null> {
  const out: ShareFill[] = [];
  let before: string | undefined;
  for (let page = 0; page < MAX_FILL_PAGES; page++) {
    const r = await rmxRequest(
      { method: 'GET', path: '/v1/fills', query: { symbol, limit: 500, before }, userId },
      fillsResponse,
    );
    if (!r.ok) return null;
    for (const f of r.data)
      out.push({
        id: f.id,
        orderId: f.orderId,
        side: f.side,
        px: decToUnits(f.px, 2),
        qty: decToUnits(f.qty, qd),
        fee: decToUnits(f.fee, 2),
        ts: tsMs(f.ts),
      });
    if (r.data.length < 500) return out;
    before = r.data[r.data.length - 1]!.id;
  }
  // The last page was full: there is older history than the cap reads.
  return null;
}

async function chartFor(symbol: string, entryAt: number, exitAt: number) {
  const w = chartWindow(entryAt, exitAt);
  const r = await rmxRequest(
    {
      method: 'GET',
      path: `/v1/markets/${symbol}/candles`,
      query: { interval: w.interval, from: w.from, to: w.to, limit: 1000 },
      userId: null,
    },
    candlesResponse,
  );
  const points = r.ok
    ? r.data
        .map((c) => [tsMs(c.t), Number(decToUnits(c.c, 2))] as [number, number])
        .filter(([t]) => t >= w.from && t <= w.to)
        .sort((a, b) => a[0] - b[0])
    : [];
  return { interval: w.interval, points: thinPoints(points) };
}

/** Price a member's trade from rmx-server. Throws `ExchangeUnavailableError` when the exchange is down. */
export async function buildTradeSnapshot(userId: string, ref: ShareRef, now = Date.now()): Promise<SnapshotOutcome> {
  const inst = INSTRUMENTS.find((i) => i.symbol === ref.symbol);
  if (!inst) return { ok: false, status: 400, code: 'unknown_symbol' };
  const qd = inst.kind === 'crypto' ? 4 : 0;

  const account = await rmxRequest({ method: 'GET', path: '/v1/account', userId }, accountResponse);
  if (!account.ok) return { ok: false, status: 404, code: 'trade_not_found' };
  const fills = await memberFills(userId, inst.symbol, qd);
  if (!fills) return { ok: false, status: 422, code: 'history_unavailable' };
  const { closed, open, scale } = matchFifo(fills, qd);

  let trade: TradeResult | null;
  if (ref.kind === 'closed') {
    trade = closed.get(ref.orderId) ?? null;
    if (!trade) return { ok: false, status: 404, code: 'trade_not_found' };
  } else {
    if (!open.length) return { ok: false, status: 404, code: 'no_position' };
    const t = await rmxRequest(
      { method: 'GET', path: `/v1/markets/${inst.symbol}/ticker`, userId: null },
      tickerResponse,
    );
    const bid = t.ok && t.data.bid ? decToUnits(t.data.bid, 2) : null;
    const ask = t.ok && t.data.ask ? decToUnits(t.data.ask, 2) : null;
    const mark =
      bid !== null && ask !== null ? (bid + ask) / 2n : t.ok && t.data.last ? decToUnits(t.data.last, 2) : null;
    if (mark === null) return { ok: false, status: 503, code: 'no_price' };
    trade = openResult(open, mark, scale, now);
    if (!trade) return { ok: false, status: 404, code: 'no_position' };
  }

  const chart = await chartFor(inst.symbol, trade.entryAt, trade.exitAt);
  return {
    ok: true,
    snapshot: {
      seasonId: BigInt(account.data.season.id),
      symbol: inst.symbol,
      status: ref.kind,
      qty: trade.qty,
      qtyDecimals: qd,
      entryPx: trade.entryPx,
      exitPx: trade.exitPx,
      entryAt: new Date(trade.entryAt),
      exitAt: new Date(trade.exitAt),
      pnl: trade.pnl,
      pnlBp: trade.pnlBp,
      chartInterval: chart.interval,
      chart: chart.points,
    },
  };
}

/** Whether the member is under the hourly share cap. */
export async function underShareCap(userId: string, now = Date.now()): Promise<boolean> {
  const recent = await db.exchangeTradeShare.count({
    where: { userId, createdAt: { gt: new Date(now - 3_600_000) } },
  });
  return recent < SHARES_PER_HOUR;
}

type Author = { name: string | null; handle: string | null; image: string | null };

const authorSelect = {
  name: true,
  image: true,
  handle: true,
  profile: { select: { displayName: true, customImage: true } },
} as const;

function authorFrom(user: {
  name: string | null;
  image: string | null;
  handle: string | null;
  profile: { displayName: string | null; customImage: string | null } | null;
}): Author {
  const d = resolveUserDisplay(user);
  return { name: d.name ?? null, handle: user.handle ?? null, image: d.image ?? null };
}

/** The member as their cards show them: display name, handle and avatar. */
export async function shareAuthor(userId: string): Promise<Author> {
  const user = await db.user.findUnique({ where: { id: userId }, select: authorSelect });
  return user ? authorFrom(user) : { name: null, handle: null, image: null };
}

/** The card as surfaces read it. `id` and `postId` are the share's and its post's; the account never appears. */
export function toTradeCard(
  row: TradeSnapshot & { id: string; postId: string; showAmount: boolean; createdAt: Date },
  author: Author,
): TradeCard {
  return {
    id: row.id,
    postId: row.postId,
    symbol: row.symbol,
    name: INSTRUMENTS.find((i) => i.symbol === row.symbol)?.name ?? row.symbol,
    side: 'long',
    status: row.status === 'open' ? 'open' : 'closed',
    // The quantity gives the amount away (qty × price move), so it hides with it.
    qty: row.showAmount ? unitsToDec(row.qty, row.qtyDecimals) : null,
    entryPx: centsToDec(row.entryPx),
    exitPx: centsToDec(row.exitPx),
    entryAt: row.entryAt.getTime(),
    exitAt: row.exitAt.getTime(),
    pnlBp: row.pnlBp,
    pnl: row.showAmount ? centsToDec(row.pnl) : null,
    season: row.seasonId.toString(),
    chart: { interval: row.chartInterval, points: row.chart },
    author,
    createdAt: row.createdAt.toISOString(),
  };
}

const shareSelect = {
  id: true,
  postId: true,
  seasonId: true,
  symbol: true,
  status: true,
  qty: true,
  qtyDecimals: true,
  entryPx: true,
  exitPx: true,
  entryAt: true,
  exitAt: true,
  pnl: true,
  pnlBp: true,
  showAmount: true,
  chartInterval: true,
  chart: true,
  createdAt: true,
  post: {
    select: {
      id: true,
      userId: true,
      audience: true,
      communityId: true,
      deletedAt: true,
      expiresAt: true,
      unlockPrice: true,
      isSensitive: true,
      community: { select: { isPrivate: true } },
      user: { select: authorSelect },
    },
  },
} as const;

/**
 * A card the viewer may read, by share id or by post id, or null. The post's own rules decide: a deleted, blocked,
 * followers-only (to a stranger), private-community or locked post has no card.
 */
export async function readTradeCard(
  by: { id: string } | { postId: string },
  viewerId: string | null,
): Promise<(TradeCard & { post: { audience: string; isSensitive: boolean; communityPrivate: boolean } }) | null> {
  const row = await db.exchangeTradeShare.findUnique({ where: by, select: shareSelect });
  if (!row) return null;
  const post = row.post;
  // An expired post (X8 auto-delete) is gone for everyone, as `GET /api/rmharks/:id` answers.
  if (isExpired(post.expiresAt)) return null;
  if (!(await canReadThread(post, viewerId))) return null;
  if (isLocked(viewerId ? { ...post, unlocks: await unlocksFor(post.id, viewerId) } : post, viewerId)) return null;
  const card = toTradeCard(
    {
      ...row,
      status: row.status as 'closed' | 'open',
      chartInterval: row.chartInterval as ShareInterval,
      chart: row.chart as [number, number][],
    },
    authorFrom(post.user),
  );
  return {
    ...card,
    post: { audience: post.audience, isSensitive: post.isSensitive, communityPrivate: !!post.community?.isPrivate },
  };
}

/** What the share page shows, for its React loader and for `GET /api/rmexchange/trade/$id`. */
export async function readTradePage(id: string, viewerId: string | null) {
  const found = await readTradeCard({ id }, viewerId);
  if (!found) return null;
  const { post, ...card } = found;
  // Only a post a stranger could read gets an indexable page.
  const isPublic = post.audience === 'PUBLIC' && !post.communityPrivate && !post.isSensitive;
  return { card, isPublic };
}

async function unlocksFor(postId: string, userId: string) {
  return db.postUnlock.findMany({ where: { rmheetId: postId, userId }, select: { id: true }, take: 1 });
}
