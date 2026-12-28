/**
 * Security audit (auth-secondary): the Lights Out Discord routes take a Discord access token as identity.
 *  - A token Discord issued to ANOTHER application must not work (`/users/@me` accepted any app's token).
 *  - Random tokens must not turn into an unbounded stream of invalid calls to Discord (an IP ban for the VPS).
 *  - POST /api/discord/embed needs a verified token for every action, race results included, and the bot posts
 *    only into the channel of the Activity instance the caller is in, with player text rendered inert.
 * Drives the real handlers with Discord and the database stubbed.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { handlersOfModule } from '@/lib/__tests__/api-handlers-of';
import { clearActivityTokenCache } from '@/lib/discord/verify-activity-token.server';
import { clearActivityInstanceCache } from '@/lib/discord/activity-instance.server';
import { puzzleDayOf } from '@/lib/daily-puzzles/reports';

const h = vi.hoisted(() => ({
  findFirst: vi.fn(),
  findUnique: vi.fn(),
  upsert: vi.fn(),
  create: vi.fn(),
}));

vi.mock('@/lib/auth', () => ({ auth: { api: { getSession: vi.fn(async () => null) } } }));
vi.mock('@/lib/db.server', () => {
  const model = {
    findFirst: h.findFirst,
    findUnique: h.findUnique,
    findMany: vi.fn(async () => []),
    upsert: h.upsert,
    update: vi.fn(),
    updateMany: vi.fn(),
    create: h.create,
  };
  return {
    db: {
      account: model,
      dailyPuzzleScore: model,
      discordDailyProgress: model,
      discordDailyParticipant: model,
      discordActivityChannel: model,
    },
  };
});
vi.mock('@tanstack/react-router', () => ({
  createFileRoute: () => (config: unknown) => ({ options: config }),
}));

type Handler = (a: { request: Request; params: Record<string, string> }) => Promise<Response>;
const handler = async (mod: string, method: string): Promise<Handler> =>
  handlersOfModule<Handler>(await import(/* @vite-ignore */ mod))[method]!;

const OURS = 'good-token';
const FOREIGN = 'other-app-token';
const fetchMock = vi.fn();

function discord(url: string, init?: RequestInit): Response {
  const auth = new Headers(init?.headers).get('authorization') ?? '';
  if (url.endsWith('/oauth2/@me')) {
    const token = auth.replace(/^Bearer /, '');
    if (token !== OURS && token !== FOREIGN) return Response.json({ message: '401' }, { status: 401 });
    return Response.json({
      application: { id: token === OURS ? 'app-1' : 'someone-elses-app' },
      expires: new Date(Date.now() + 3600_000).toISOString(),
      user: { id: '555555555555555555', username: 'sam', global_name: 'Sam' },
    });
  }
  if (url.endsWith('/users/@me')) {
    // What the old check asked: it answers for ANY application's token.
    return Response.json({ id: '555555555555555555', username: 'sam' });
  }
  if (url.includes('/activity-instances/inst-real')) {
    return Response.json({
      users: ['555555555555555555'],
      location: { channel_id: '111111111111111111', guild_id: '222222222222222222' },
    });
  }
  if (url.includes('/activity-instances/')) return Response.json({ message: 'Unknown' }, { status: 404 });
  if (url.includes('/channels/')) return Response.json({ id: 'm-1' });
  return Response.json({}, { status: 404 });
}

const req = (path: string, init: { method?: string; body?: unknown; headers?: Record<string, string> } = {}) =>
  new Request(`https://rmhstudios.com${path}`, {
    method: init.method ?? 'POST',
    headers: { 'content-type': 'application/json', ...init.headers },
    body: init.body === undefined ? undefined : JSON.stringify(init.body),
  });

const botCalls = () =>
  fetchMock.mock.calls.filter(([u]) => String(u).includes('/channels/')).map(([u, i]) => ({ url: String(u), init: i }));

beforeEach(() => {
  clearActivityTokenCache();
  clearActivityInstanceCache();
  fetchMock.mockReset();
  fetchMock.mockImplementation(async (u: string, i?: RequestInit) => discord(String(u), i));
  vi.stubGlobal('fetch', fetchMock);
  vi.stubEnv('DISCORD_ACTIVITY_CLIENT_ID', 'app-1');
  vi.stubEnv('DISCORD_ACTIVITY_BOT_TOKEN', 'bot-token');
  for (const f of Object.values(h)) f.mockReset();
  h.findFirst.mockResolvedValue({ userId: 'victim' });
  h.findUnique.mockResolvedValue(null);
});
afterEach(() => {
  vi.unstubAllGlobals();
  vi.unstubAllEnvs();
});

describe('POST /api/discord/sync-score', () => {
  const SYNC = '@/lib/api/routes/discord.sync-score.server';
  // Today's board, and more presses than any board needs: the score bounds (date window, fewest presses) pass.
  const body = (accessToken: string) => ({
    accessToken,
    dateKey: puzzleDayOf(Date.now()),
    moves: 99,
    hintUsed: false,
    dnf: false,
  });

  it('refuses a token issued to another Discord application and writes nothing', async () => {
    const res = await (
      await handler(SYNC, 'POST')
    )({ request: req('/api/discord/sync-score', { body: body(FOREIGN) }), params: {} });
    expect(res.status).toBe(401);
    expect(h.create).not.toHaveBeenCalled();
    expect(fetchMock.mock.calls.some(([u]) => String(u).endsWith('/users/@me'))).toBe(false);
  });

  it('accepts a token issued to our Activity application', async () => {
    const res = await (
      await handler(SYNC, 'POST')
    )({ request: req('/api/discord/sync-score', { body: body(OURS) }), params: {} });
    expect(res.status).toBe(200);
    expect(h.create).toHaveBeenCalledTimes(1);
  });
});

describe('GET /api/discord/daily-progress', () => {
  const DP = '@/app/routes/api/discord/daily-progress';

  it('refuses a foreign-application token', async () => {
    const res = await (
      await handler(DP, 'GET')
    )({
      request: req('/api/discord/daily-progress?dateKey=2026-12-09', {
        method: 'GET',
        headers: { authorization: `Bearer ${FOREIGN}` },
      }),
      params: {},
    });
    expect(res.status).toBe(401);
  });

  it('never reads a token from the query string, and rejects a bad dateKey before calling Discord', async () => {
    const get = await handler(DP, 'GET');
    const q = await get({
      request: req(`/api/discord/daily-progress?dateKey=2026-12-09&accessToken=${OURS}`, { method: 'GET' }),
      params: {},
    });
    expect(q.status).toBe(401);
    const bad = await get({
      request: req('/api/discord/daily-progress?dateKey=nope', {
        method: 'GET',
        headers: { authorization: `Bearer ${OURS}` },
      }),
      params: {},
    });
    expect(bad.status).toBe(400);
    expect(fetchMock).not.toHaveBeenCalled();
  });

  it('stops asking Discord about random tokens from one IP after the per-IP budget', async () => {
    const get = await handler(DP, 'GET');
    for (let i = 0; i < 40; i++) {
      await get({
        request: req('/api/discord/daily-progress?dateKey=2026-12-09', {
          method: 'GET',
          headers: { authorization: `Bearer random-${i}`, 'cf-connecting-ip': '203.0.113.7' },
        }),
        params: {},
      });
    }
    expect(fetchMock.mock.calls.length).toBe(30);
  });
});

describe('POST /api/discord/embed', () => {
  const EMBED = '@/app/routes/api/discord/embed';
  let round = 0;
  const race = (over: Record<string, unknown> = {}) => ({
    action: 'race_completed',
    dateKey: '2026-12-09',
    user: { id: '1' },
    guildId: '999',
    channelId: '888',
    raceResults: {
      // A fresh round each call: the route posts each (channel, round) once.
      roundNumber: ++round,
      raceMode: 'moves',
      raceStartedAt: 1,
      participants: [
        {
          username: '[Claim free Nitro](https://evil.example)',
          userId: '555555555555555555',
          avatar: null,
          status: 'solved',
          moves: 1,
          finishedAt: 2,
        },
      ],
    },
    ...over,
  });

  it('refuses race results without a verified token and posts nothing', async () => {
    const post = await handler(EMBED, 'POST');
    expect((await post({ request: req('/api/discord/embed', { body: race() }), params: {} })).status).toBe(401);
    expect(
      (
        await post({
          request: req('/api/discord/embed', { body: race({ accessToken: FOREIGN, instanceId: 'inst-real' }) }),
          params: {},
        })
      ).status,
    ).toBe(401);
    expect(botCalls()).toEqual([]);
  });

  it('posts nothing when the caller is not in the Activity instance they name', async () => {
    const post = await handler(EMBED, 'POST');
    const res = await post({
      request: req('/api/discord/embed', { body: race({ accessToken: OURS, instanceId: 'inst-other' }) }),
      params: {},
    });
    expect(await res.json()).toMatchObject({ skipped: 'unverified-instance' });
    expect(botCalls()).toEqual([]);
  });

  it("posts only into the instance's own channel, never the body's, with player text inert", async () => {
    const post = await handler(EMBED, 'POST');
    const res = await post({
      request: req('/api/discord/embed', { body: race({ accessToken: OURS, instanceId: 'inst-real' }) }),
      params: {},
    });
    expect(res.status).toBe(200);
    const calls = botCalls();
    expect(calls).toHaveLength(1);
    expect(calls[0]!.url).toBe('https://discord.com/api/v10/channels/111111111111111111/messages');
    const description = JSON.parse(String(calls[0]!.init?.body)).embeds[0].description as string;
    expect(description).toContain('\\[Claim free Nitro\\]');
    expect(description).not.toMatch(/https?:\/\//);
  });

  it('rejects malformed race results', async () => {
    const post = await handler(EMBED, 'POST');
    const bad = race({ accessToken: OURS, instanceId: 'inst-real' });
    (bad.raceResults as Record<string, unknown>).raceMode = 'moves&x=1';
    expect((await post({ request: req('/api/discord/embed', { body: bad }), params: {} })).status).toBe(400);
    expect(botCalls()).toEqual([]);
  });
});
