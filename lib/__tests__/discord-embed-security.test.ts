/**
 * The Lights Out Discord routes post with the bot's token and fetch from Discord's CDN, so their inputs are checked:
 *
 * - POST /api/discord/embed needs a Discord identity verified for this Activity's application on every action (race
 *   results included), posts only into the channel of the Activity instance Discord says the caller is in (a body
 *   channel id is never used, so a `../` in one cannot move the bot-token request to another endpoint), and renders
 *   player names inert before they reach an embed.
 * - GET /api/discord/activity-image is rate limited and refuses a malformed `players` list.
 */
import { afterAll, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { handlersOfModule, type TestHandler } from '@/lib/__tests__/api-handlers-of';

const h = vi.hoisted(() => ({
  fetch: vi.fn(),
  generateRaceImage: vi.fn(),
}));

vi.mock('@tanstack/react-router', () => ({
  createFileRoute: () => (config: unknown) => ({ options: config }),
}));
vi.mock('@/lib/db.server', () => ({ db: {} }));
vi.mock('@/lib/discord-activity-image', () => ({
  DISCORD_ID_RE: /^\d{17,20}$/,
  DISCORD_AVATAR_HASH_RE: /^(a_)?[0-9a-f]{32}$/,
  generateDailyImage: vi.fn(async () => Buffer.from('png')),
  generateRaceImage: h.generateRaceImage,
  generateLeaderboardImage: vi.fn(async () => Buffer.from('png')),
  generateCaretakersImage: vi.fn(async () => Buffer.from('png')),
}));

const USER_ID = '123456789012345678';
const CHANNEL_ID = '234567890123456789';
const GUILD_ID = '345678901234567890';

let ipCounter = 0;
const nextIp = () => `198.51.100.${(ipCounter++ % 250) + 1}`;

beforeAll(async () => {
  vi.stubGlobal('fetch', h.fetch);
  process.env.DISCORD_BOT_TOKEN = 'bot-token';
  process.env.DISCORD_ACTIVITY_CLIENT_ID = 'app-1';
  // The first import of the route graph takes seconds under a loaded runner; pay it here, under a hook timeout
  // sized for it, rather than inside whichever test happens to run first.
  await import('@/app/routes/api/discord/embed');
  await import('@/app/routes/api/discord/activity-image');
}, 60_000);
afterAll(() => {
  vi.unstubAllGlobals();
});

beforeEach(() => {
  h.fetch.mockReset();
  h.fetch.mockImplementation(async (url: string, init?: RequestInit) => {
    if (url === 'https://discord.com/api/v10/oauth2/@me') {
      const auth = new Headers(init?.headers).get('authorization');
      if (auth !== 'Bearer good-token') return new Response('unauthorized', { status: 401 });
      return Response.json({
        application: { id: 'app-1' },
        expires: new Date(Date.now() + 3_600_000).toISOString(),
        user: { id: USER_ID, username: 'racer' },
      });
    }
    if (url.startsWith('https://discord.com/api/v10/applications/app-1/activity-instances/inst-1')) {
      return Response.json({ users: [USER_ID], location: { channel_id: CHANNEL_ID, guild_id: GUILD_ID } });
    }
    if (url.startsWith('https://discord.com/api/v10/channels/')) return Response.json({ id: '456789012345678901' });
    return new Response('not found', { status: 404 });
  });
  h.generateRaceImage.mockReset().mockResolvedValue(Buffer.from('png'));
});

async function postEmbed(body: unknown): Promise<Response> {
  const handlers = handlersOfModule<TestHandler>(await import('@/app/routes/api/discord/embed'));
  return handlers.POST!({
    request: new Request('https://rmhstudios.com/api/discord/embed', {
      method: 'POST',
      headers: { 'content-type': 'application/json', 'cf-connecting-ip': nextIp() },
      body: JSON.stringify(body),
    }),
    params: {},
  });
}

const raceResults = (username = 'racer', roundNumber = 1) => ({
  roundNumber,
  raceMode: 'moves',
  raceStartedAt: 1_700_000_000_000,
  participants: [
    { username, userId: USER_ID, avatar: null, status: 'solved', moves: 3, finishedAt: 1_700_000_005_000 },
  ],
});

const botCalls = () =>
  h.fetch.mock.calls.filter(
    ([url]) => typeof url === 'string' && url.startsWith('https://discord.com/api/v10/channels'),
  );

describe('POST /api/discord/embed', () => {
  it('refuses race results without a Discord access token', async () => {
    const res = await postEmbed({
      action: 'race_completed',
      dateKey: '2026-12-09',
      user: { id: USER_ID },
      guildId: GUILD_ID,
      channelId: CHANNEL_ID,
      raceResults: raceResults(),
    });
    expect(res.status).toBe(401);
    expect(botCalls()).toEqual([]);
  });

  it('refuses race results with a token Discord rejects', async () => {
    const res = await postEmbed({
      action: 'race_completed',
      dateKey: '2026-12-09',
      user: { id: USER_ID },
      accessToken: 'bad-token',
      guildId: GUILD_ID,
      channelId: CHANNEL_ID,
      raceResults: raceResults(),
    });
    expect(res.status).toBe(401);
    expect(botCalls()).toEqual([]);
  });

  it('refuses an unknown action instead of treating it as an unverified start', async () => {
    const res = await postEmbed({ action: 'anything', dateKey: '2026-12-09', user: { id: USER_ID } });
    expect(res.status).toBe(400);
  });

  it("never puts the body's channel id into a bot-token path: the instance's own channel is used", async () => {
    for (const [i, channelId] of [
      '../guilds/1/roles?',
      `${CHANNEL_ID}/../../guilds/${GUILD_ID}/prune?`,
      'abc',
    ].entries()) {
      const res = await postEmbed({
        action: 'race_completed',
        dateKey: '2026-12-09',
        user: { id: USER_ID },
        accessToken: 'good-token',
        instanceId: 'inst-1',
        guildId: GUILD_ID,
        channelId,
        raceResults: raceResults('racer', 100 + i),
      });
      expect(res.status, channelId).toBe(200);
    }
    const urls = botCalls().map(([url]) => url);
    expect(urls.length).toBeGreaterThan(0);
    for (const url of urls)
      expect(url).toMatch(new RegExp(`^https://discord\\.com/api/v10/channels/${CHANNEL_ID}/messages(/\\d+)?$`));
  });

  it('refuses malformed race results', async () => {
    const res = await postEmbed({
      action: 'race_completed',
      dateKey: '2026-12-09',
      user: { id: USER_ID },
      accessToken: 'good-token',
      instanceId: 'inst-1',
      guildId: GUILD_ID,
      channelId: CHANNEL_ID,
      raceResults: { roundNumber: 'x', raceMode: 'moves', participants: [] },
    });
    expect(res.status).toBe(400);
    expect(botCalls()).toEqual([]);
  });

  it('posts verified race results with player names escaped', async () => {
    const res = await postEmbed({
      action: 'race_completed',
      dateKey: '2026-12-09',
      user: { id: USER_ID },
      accessToken: 'good-token',
      instanceId: 'inst-1',
      raceResults: raceResults('Claim → [here](https://evil.example)', 4242),
    });
    expect(res.status).toBe(200);
    const calls = botCalls();
    expect(calls).toHaveLength(1);
    const [url, init] = calls[0]!;
    // A new message, or an edit of this channel's race message when an earlier test already posted one.
    expect(url).toMatch(new RegExp(`^https://discord\\.com/api/v10/channels/${CHANNEL_ID}/messages(/\\d+)?$`));
    const description = JSON.parse(String(init.body)).embeds[0].description as string;
    expect(description).toContain('Claim → \\[here\\]\\(https\\:');
    expect(description).not.toContain('[here](');
    expect(description).not.toMatch(/https?:\/\//);
  });
});

describe('GET /api/discord/activity-image', () => {
  const get = async (query: string) => {
    const handlers = handlersOfModule<TestHandler>(await import('@/app/routes/api/discord/activity-image'));
    return handlers.GET!({
      request: new Request(`https://rmhstudios.com/api/discord/activity-image?${query}`, {
        headers: { 'cf-connecting-ip': nextIp() },
      }),
      params: {},
    });
  };

  it('refuses a players list that is not JSON, not an array of players, or too long', async () => {
    const tooMany = JSON.stringify(
      Array.from({ length: 80 }, (_, i) => ({
        username: `p${i}`,
        userId: USER_ID,
        avatar: null,
        status: 'idle',
        moves: 0,
      })),
    );
    for (const players of ['{nope', JSON.stringify({ a: 1 }), JSON.stringify([{ userId: 5 }]), tooMany]) {
      const res = await get(`type=race&players=${encodeURIComponent(players)}`);
      expect(res.status, players.slice(0, 40)).toBe(400);
    }
    expect(h.generateRaceImage).not.toHaveBeenCalled();
  });

  it('renders a valid race image with bounded parameters', async () => {
    const players = JSON.stringify([
      { username: 'a'.repeat(200), userId: USER_ID, avatar: null, status: 'solved', moves: 3, finishedAt: 5 },
    ]);
    const res = await get(`type=race&players=${encodeURIComponent(players)}&phase=bogus&round=99999999&raceMode=weird`);
    expect(res.status).toBe(200);
    expect(res.headers.get('content-type')).toBe('image/png');
    const [renderedPlayers, phase, round, raceMode] = h.generateRaceImage.mock.calls[0]!;
    expect(renderedPlayers[0].username).toHaveLength(64);
    expect(phase).toBe('waiting');
    expect(round).toBe(100_000);
    expect(raceMode).toBe('time');
  });
});
