/**
 * The unauthenticated activity-image route is bounded (availability criterion).
 *
 * `type=race` used to JSON.parse any `players` list and fetch a Discord CDN
 * avatar for every entry (not just the few it draws), keeping each as a data
 * URI in a Map whose only eviction dropped expired entries. Unvalidated ids and
 * hashes went straight into the CDN path, so cache-busting suffixes made every
 * entry unique: one 8 KB URL meant ~150 fetches and ~150 retained data URIs.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('@tanstack/react-router', () => ({
  createFileRoute: () => (cfg: unknown) => ({ options: cfg }),
}));
vi.mock('@/lib/prisma.server', () => ({ prisma: {} }));
vi.mock('@/lib/og/satori.server', () => ({ default: async () => '<svg xmlns="http://www.w3.org/2000/svg"/>' }));
vi.mock('@resvg/resvg-js', () => ({
  Resvg: class {
    render() {
      return { asPng: () => new Uint8Array([137, 80, 78, 71]) };
    }
  },
}));
vi.mock('@/lib/og/fonts.server', () => ({ OG_FONT_MONO: 'mono', OG_FONT_SANS: 'sans', satoriFontFaces: () => [] }));

const fetched: string[] = [];
vi.stubGlobal(
  'fetch',
  vi.fn(async (url: string) => {
    fetched.push(String(url));
    return new Response(new Uint8Array([1, 2, 3]), { headers: { 'content-type': 'image/png' } });
  }),
);

const { Route } = await import('../../app/routes/api/discord/activity-image');
type Handler = (ctx: { request: Request; params: Record<string, string> }) => Promise<Response>;
const GET = (Route as unknown as { options: { server: { handlers: { GET: Handler } } } }).options.server.handlers.GET;

let ip = 0;
const ask = (query: Record<string, string>) =>
  GET({
    request: new Request(`https://rmhstudios.com/api/discord/activity-image?${new URLSearchParams(query)}`, {
      headers: { 'cf-connecting-ip': `10.6.${Math.floor(ip / 250)}.${ip++ % 250}` },
    }),
    params: {},
  });

let seq = 0;
const player = (over: Record<string, unknown> = {}) => ({
  userId: String(100000000000000000n + BigInt(seq++)),
  avatar: (seq % 16).toString(16).repeat(32),
  username: `p${seq}`,
  status: 'solved',
  moves: seq,
  finishedAt: seq,
  ...over,
});

beforeEach(() => {
  fetched.length = 0;
});

describe('GET /api/discord/activity-image?type=race', () => {
  it('fetches avatars only for the players it draws', async () => {
    const players = Array.from({ length: 10 }, () => player());
    const res = await ask({ type: 'race', phase: 'results', round: '1', players: JSON.stringify(players) });
    expect(res.status).toBe(200);
    expect(fetched.length).toBeLessThanOrEqual(4);
  });

  it('refuses a list longer than a lobby', async () => {
    const players = Array.from({ length: 11 }, () => player());
    const res = await ask({ type: 'race', phase: 'results', round: '2', players: JSON.stringify(players) });
    expect(res.status).toBe(400);
    expect(fetched).toHaveLength(0);
  });

  it("refuses an avatar hash or user id that is not Discord's shape", async () => {
    for (const bad of [player({ avatar: `${'a'.repeat(32)}.png?v=1&` }), player({ userId: '123/../../x' })]) {
      const res = await ask({ type: 'race', phase: 'results', round: '3', players: JSON.stringify([bad]) });
      expect(res.status).toBe(400);
    }
    expect(fetched).toHaveLength(0);
  });

  it('refuses malformed JSON', async () => {
    const res = await ask({ type: 'race', phase: 'results', round: '4', players: '[{' });
    expect(res.status).toBe(400);
  });
});

describe('GET /api/discord/activity-image?type=daily', () => {
  it('falls back to a default avatar for an invalid id or hash instead of building a CDN path from it', async () => {
    const res = await ask({ type: 'daily', userId: 'x?y', avatar: '../../z', username: 'p' });
    expect(res.status).toBe(200);
    expect(fetched).toEqual(['https://cdn.discordapp.com/embed/avatars/0.png']);
  });
});
