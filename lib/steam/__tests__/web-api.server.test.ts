/**
 * Turning what a person pastes into a Steam account, through Steam. A wrong answer shows or tracks someone else, and
 * the key rides in the request URL, so these also hold that it never reaches an error message.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { getPlayerSummaries, resolveSteamAccount, resolveVanityUrl, SteamApiError } from '../web-api.server';

const ID = 399289886;
const ID64 = '76561198359555614';
const KEY = 'TESTKEY0123456789';

const fetchMock = vi.fn<typeof fetch>();

function json(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } });
}

beforeEach(() => {
  vi.stubGlobal('fetch', fetchMock);
  vi.stubEnv('STEAM_API_KEY', KEY);
  fetchMock.mockReset();
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.unstubAllEnvs();
});

describe('resolveVanityUrl', () => {
  it('asks ResolveVanityURL with the key', async () => {
    fetchMock.mockResolvedValueOnce(json({ response: { success: 1, steamid: ID64 } }));
    expect(await resolveVanityUrl('some_name')).toBe(ID);
    const url = new URL(String(fetchMock.mock.calls[0]![0]));
    expect(url.pathname).toBe('/ISteamUser/ResolveVanityURL/v1/');
    expect(url.searchParams.get('vanityurl')).toBe('some_name');
  });

  it("takes Steam's no-match as no account, without a second request", async () => {
    fetchMock.mockResolvedValueOnce(json({ response: { success: 42, message: 'No match' } }));
    expect(await resolveVanityUrl('nobody_here')).toBeNull();
    expect(fetchMock).toHaveBeenCalledTimes(1);
  });

  it('reads the public profile XML without a key', async () => {
    vi.stubEnv('STEAM_API_KEY', '');
    fetchMock.mockResolvedValueOnce(new Response(`<profile><steamID64>${ID64}</steamID64></profile>`));
    expect(await resolveVanityUrl('some_name')).toBe(ID);
    expect(String(fetchMock.mock.calls[0]![0])).toBe('https://steamcommunity.com/id/some_name/?xml=1');
  });

  it('refuses a name Steam could not have, without asking', async () => {
    expect(await resolveVanityUrl('../../etc')).toBeNull();
    expect(await resolveVanityUrl('a')).toBeNull();
    expect(fetchMock).not.toHaveBeenCalled();
  });
});

describe('resolveSteamAccount', () => {
  it('reads an id form without asking Steam', async () => {
    expect(await resolveSteamAccount('STEAM_1:0:199644943')).toEqual({ accountId: ID, steamId64: ID64, via: 'steam2' });
    expect(fetchMock).not.toHaveBeenCalled();
  });

  it('resolves a custom profile link and a bare custom name', async () => {
    fetchMock.mockImplementation(() => Promise.resolve(json({ response: { success: 1, steamid: ID64 } })));
    expect(await resolveSteamAccount('https://steamcommunity.com/id/some_name')).toEqual({
      accountId: ID,
      steamId64: ID64,
      via: 'vanity',
    });
    expect((await resolveSteamAccount('some_name'))?.accountId).toBe(ID);
    expect(await resolveSteamAccount('some_name', { bareNames: false })).toBeNull();
  });

  it('gives nothing for free text that cannot be a custom name', async () => {
    expect(await resolveSteamAccount('two words')).toBeNull();
    expect(fetchMock).not.toHaveBeenCalled();
  });
});

describe('getPlayerSummaries', () => {
  it('maps players by account id', async () => {
    fetchMock.mockResolvedValueOnce(
      json({
        response: {
          players: [
            {
              steamid: ID64,
              personaname: 'Keenan',
              avatarfull: 'https://avatars.steamstatic.com/x_full.jpg',
              profileurl: 'https://steamcommunity.com/id/some_name/',
              loccountrycode: 'US',
              communityvisibilitystate: 3,
            },
          ],
        },
      }),
    );
    const out = await getPlayerSummaries([ID]);
    expect(out.get(ID)).toMatchObject({ personaName: 'Keenan', countryCode: 'US', visibility: 3, steamId64: ID64 });
    expect(new URL(String(fetchMock.mock.calls[0]![0])).searchParams.get('steamids')).toBe(ID64);
  });

  it('never puts the key in an error', async () => {
    fetchMock.mockResolvedValueOnce(json({}, 403));
    const err = await getPlayerSummaries([ID]).catch((e: unknown) => e);
    expect(err).toBeInstanceOf(SteamApiError);
    expect(String((err as Error).message)).not.toContain(KEY);
    expect((err as Error).message).toBe('steam web api 403');
  });

  it('throws without a key, so callers fall back', async () => {
    vi.stubEnv('STEAM_API_KEY', '');
    await expect(getPlayerSummaries([ID])).rejects.toBeInstanceOf(SteamApiError);
    expect(fetchMock).not.toHaveBeenCalled();
  });
});
