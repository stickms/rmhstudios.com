/**
 * The shared RMexcHange trade card (`GET /api/og/rmexchange-trade/$id`, R10): read as nobody, so it answers only for a
 * post a stranger may read and that carries no content warning; 404 otherwise (a deleted post takes its card down);
 * ten minutes of cache, not immutable. The chart rides along as server-drawn SVG art in the gain or loss colour.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { ogCardPath } from '@/lib/seo';
import type { TradeCard } from '@/lib/exchange/trade-share';

const h = vi.hoisted(() => ({
  card: null as unknown,
  viewers: [] as unknown[],
  render: vi.fn(async (_data: Record<string, unknown>) => Buffer.from('png')),
}));
vi.mock('@/lib/exchange/trade-share.server', () => ({
  readTradeCard: vi.fn(async (_by: unknown, viewer: unknown) => {
    h.viewers.push(viewer);
    return h.card;
  }),
}));
vi.mock('@/lib/og/page-card.server', () => ({ renderPageCard: h.render }));
vi.mock('@/lib/prisma.server', () => ({ prisma: {} }));

const { route } = await import('@/lib/og/api/og.rmexchange-trade.$id.server');
const { tradeChartSvg } = await import('@/lib/og/trade-card.server');

const card = (over: Partial<TradeCard> = {}): TradeCard & { post: Record<string, unknown> } => ({
  id: 'sh1',
  postId: 'p1',
  symbol: 'PEAR',
  name: 'Pear Computer',
  side: 'long',
  status: 'closed',
  qty: '10',
  entryPx: '100.00',
  exitPx: '110.00',
  entryAt: 60_000,
  exitAt: 120_000,
  pnlBp: 978,
  pnl: '97.90',
  season: '7',
  chart: {
    interval: '1m',
    points: [
      [60_000, 10_000],
      [120_000, 11_000],
    ],
  },
  author: { name: 'Ann', handle: 'ann', image: null },
  createdAt: new Date(0).toISOString(),
  post: { audience: 'PUBLIC', isSensitive: false, communityPrivate: false },
  ...over,
});

const get = () =>
  route.handlers.GET!({
    request: new Request('https://rmhstudios.com/api/og/rmexchange-trade/sh1'),
    params: { id: 'sh1' },
  });

beforeEach(() => {
  h.viewers = [];
  h.render.mockClear();
});

describe('GET /api/og/rmexchange-trade/$id', () => {
  it('is the path ogCardPath names', () => {
    expect(ogCardPath('rmexchange-trade', 'sh1')).toMatch(/^\/api\/og\/rmexchange-trade\/sh1\?v=/);
  });

  it('draws a public trade, read as nobody, cached ten minutes', async () => {
    h.card = card();
    const res = await get();
    expect(res.status).toBe(200);
    expect(res.headers.get('content-type')).toBe('image/png');
    expect(res.headers.get('cache-control')).toBe('public, max-age=600, s-maxage=600');
    expect(h.viewers).toEqual([null]);
    const data = h.render.mock.calls[0]![0];
    expect(data).toMatchObject({ title: 'PEAR +9.78%', path: '/rmexchange/trade/sh1', eyebrow: 'RMexcHange trade' });
    expect(String(data.subtitle)).toContain('Simulated, play money');
    expect(JSON.stringify(data.stats)).toContain('+97.90');
  });

  it('leaves the RMHUSD amount off when the member hid it', async () => {
    h.card = card({ pnl: null });
    await get();
    expect(JSON.stringify(h.render.mock.calls[0]![0].stats)).not.toContain('RMHUSD');
  });

  it('is a 404 when the post is gone or not public', async () => {
    h.card = null;
    expect((await get()).status).toBe(404);
    expect(h.render).not.toHaveBeenCalled();
  });

  it('is a 404 behind a content warning', async () => {
    h.card = { ...card(), post: { audience: 'PUBLIC', isSensitive: true, communityPrivate: false } };
    expect((await get()).status).toBe(404);
  });
});

describe('tradeChartSvg', () => {
  const svgOf = (c: TradeCard) => tradeChartSvg(c).toString();
  it('marks a gain in the success colour and a loss in the danger colour, zero counting as a gain', () => {
    expect(svgOf(card({ pnlBp: 0 }))).toContain('#167d3a');
    expect(svgOf(card({ pnlBp: -1 }))).toContain('#c40016');
  });
});
