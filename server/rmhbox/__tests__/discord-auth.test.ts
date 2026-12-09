/**
 * RMHbox's Discord Activity handshake: a `discordToken` is accepted only when Discord's `/oauth2/@me` says it
 * was issued for OUR Activity application and has not expired (a token minted for any other Discord app used to
 * pass `/users/@me` and seat its holder as the linked RMH account), and voice-channel auto-join seats a player
 * only in the channel Discord says their Activity instance runs in, never the handshake's `channelId`.
 */

import { afterAll, afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Server, Socket } from 'socket.io';

const state = vi.hoisted(() => {
  vi.stubEnv('DISCORD_ACTIVITY_CLIENT_ID', 'app-1');
  return {
    linked: new Map<string, { userId: string; name: string | null; image: string | null; bannedUntil?: Date | null }>(),
  };
});

vi.mock('../../shared/session-auth', async (orig) => {
  const actual = await orig<typeof import('../../shared/session-auth')>();
  return {
    ...actual,
    createSessionAuth: () => ({
      resolveSocketSession: async () => ({ status: 'no_token' }),
      getPool: () => ({
        query: async (_sql: string, params: unknown[]) => {
          const row = state.linked.get(String(params[0]));
          return { rows: row ? [row] : [] };
        },
        end: async () => {},
      }),
      resetCache: () => {},
      close: async () => {},
    }),
  };
});

import { __resetAuthCache, authMiddleware } from '../auth';
import { setVoiceInstanceVerifierForTests } from '../discord-voice';
import { LobbyManager } from '../lobby-manager';
import { S2C } from '../../../lib/rmhbox/events';
import type { InstanceCheck, InstanceLocation, InstanceVerifier } from '../../shared/discord-instance';
import {
  MOCK_USERS,
  callEvent,
  createMockServer,
  createMockSocket,
  findLastEmitted,
  registerSocket,
} from '../../../testing/rmhbox/phase-3/setup';

const fetchMock = vi.fn();

function oauthInfo(overrides: { appId?: string; expires?: string; userId?: string } = {}) {
  return {
    ok: true,
    status: 200,
    json: async () => ({
      application: { id: overrides.appId ?? 'app-1' },
      expires: overrides.expires ?? new Date(Date.now() + 3600_000).toISOString(),
      user: { id: overrides.userId ?? '555', username: 'sam', global_name: 'Sam', avatar: null, discriminator: '0' },
    }),
  };
}

let ipSeq = 0;
function handshakeSocket(auth: Record<string, unknown>) {
  const ip = `10.0.0.${++ipSeq}`;
  return {
    id: `s${ipSeq}`,
    data: {} as Record<string, unknown>,
    handshake: { auth, headers: { 'cf-connecting-ip': ip }, address: ip },
  };
}

async function runAuth(auth: Record<string, unknown>, mw = authMiddleware) {
  const socket = handshakeSocket(auth);
  let error: Error | undefined;
  let called = false;
  await mw(socket as unknown as Socket, (err) => {
    called = true;
    error = err as Error | undefined;
  });
  expect(called).toBe(true);
  return { socket, error: error?.message };
}

beforeEach(() => {
  __resetAuthCache();
  fetchMock.mockReset();
  state.linked.clear();
  vi.stubGlobal('fetch', fetchMock);
});
afterEach(() => vi.unstubAllGlobals());
afterAll(() => vi.unstubAllEnvs());

describe('RMHbox Discord token verification', () => {
  it('asks /oauth2/@me and refuses a token issued for another application', async () => {
    fetchMock.mockResolvedValue(oauthInfo({ appId: 'someone-elses-app' }));
    state.linked.set('555', { userId: 'victim', name: 'Victim', image: null });
    const { socket, error } = await runAuth({ discordToken: 'foreign-token' });
    expect(error).toBe('AUTH_FAILED');
    expect(socket.data.userId).toBeUndefined();
    expect(String(fetchMock.mock.calls[0][0])).toContain('/oauth2/@me');
  });

  it('refuses a token whose own expiry has passed', async () => {
    fetchMock.mockResolvedValue(oauthInfo({ expires: new Date(Date.now() - 1000).toISOString() }));
    const { error } = await runAuth({ discordToken: 'stale' });
    expect(error).toBe('AUTH_FAILED');
  });

  it('a 429 or 5xx is SERVICE_UNAVAILABLE and is not remembered', async () => {
    fetchMock.mockResolvedValueOnce({ ok: false, status: 429 });
    expect((await runAuth({ discordToken: 'tok' })).error).toBe('SERVICE_UNAVAILABLE');
    fetchMock.mockResolvedValueOnce({ ok: false, status: 503 });
    expect((await runAuth({ discordToken: 'tok' })).error).toBe('SERVICE_UNAVAILABLE');
    fetchMock.mockResolvedValueOnce(oauthInfo());
    expect((await runAuth({ discordToken: 'tok' })).error).toBeUndefined();
    expect(fetchMock).toHaveBeenCalledTimes(3);
  });

  it('a refused token is remembered: the retry makes no outbound call', async () => {
    fetchMock.mockResolvedValue({ ok: false, status: 401 });
    expect((await runAuth({ discordToken: 'bad' })).error).toBe('AUTH_FAILED');
    expect((await runAuth({ discordToken: 'bad' })).error).toBe('AUTH_FAILED');
    expect(fetchMock).toHaveBeenCalledTimes(1);
  });

  it('seats a linked account as its site user, an unlinked one as a transient identity', async () => {
    state.linked.set('555', { userId: 'site-user', name: 'Site Name', image: null });
    fetchMock.mockResolvedValueOnce(oauthInfo({ userId: '555' }));
    const linked = await runAuth({ discordToken: 'linked' });
    expect(linked.error).toBeUndefined();
    expect(linked.socket.data).toMatchObject({ userId: 'site-user', userName: 'Site Name', discordId: '555' });

    fetchMock.mockResolvedValueOnce(oauthInfo({ userId: '777' }));
    const guest = await runAuth({ discordToken: 'guest' });
    expect(guest.socket.data).toMatchObject({ userId: 'discord:777', discordId: '777' });
  });

  it('refuses a token whose linked account is under a site ban, with no transient identity either', async () => {
    state.linked.set('555', {
      userId: 'site-user',
      name: 'Site Name',
      image: null,
      bannedUntil: new Date(Date.now() + 3600_000),
    });
    fetchMock.mockResolvedValue(oauthInfo({ userId: '555' }));
    const { socket, error } = await runAuth({ discordToken: 'banned-linked' });
    expect(error).toBe('AUTH_FAILED');
    expect(socket.data.userId).toBeUndefined();
    expect(socket.data.discordLinkedUserId).toBeUndefined();

    // Lifted: the next handshake is seated at once (the banned verdict is not cached).
    state.linked.set('555', { userId: 'site-user', name: 'Site Name', image: null, bannedUntil: null });
    const again = await runAuth({ discordToken: 'banned-linked' });
    expect(again.error).toBeUndefined();
    expect(again.socket.data).toMatchObject({ userId: 'site-user', discordLinkedUserId: 'site-user' });
  });

  it('never takes the voice channel from the handshake', async () => {
    fetchMock.mockResolvedValue(oauthInfo());
    const { socket } = await runAuth({
      discordToken: 'tok2',
      channelId: 'chan-claimed',
      guildId: 'guild-claimed',
      instanceId: 'inst-1',
    });
    expect(socket.data.discordChannelId).toBeUndefined();
    expect(socket.data.discordGuildId).toBeUndefined();
    expect(socket.data.discordVoiceClaim).toEqual({ instanceId: 'inst-1' });
  });

  it('fails closed with no DISCORD_ACTIVITY_CLIENT_ID configured', async () => {
    vi.resetModules();
    vi.stubEnv('DISCORD_ACTIVITY_CLIENT_ID', '');
    try {
      const fresh = await import('../auth');
      fetchMock.mockResolvedValue(oauthInfo());
      const { error } = await runAuth({ discordToken: 'any' }, fresh.authMiddleware);
      expect(error).toBe('AUTH_FAILED');
      expect(fetchMock).not.toHaveBeenCalled();
    } finally {
      vi.stubEnv('DISCORD_ACTIVITY_CLIENT_ID', 'app-1');
    }
  });
});

describe('voice-channel auto-join', () => {
  function fakeVerifier(
    answer: (discordId: string, instanceId: string) => { check: InstanceCheck; location: InstanceLocation | null },
    enabled = true,
  ): InstanceVerifier {
    return {
      enabled,
      async check(d, i) {
        return answer(d, i).check;
      },
      async locate(d, i) {
        return answer(d, i);
      },
      reset() {},
    };
  }

  function boot() {
    const serverData = createMockServer();
    const lobbyManager = new LobbyManager(serverData.server as unknown as Server);
    return { serverData, lobbyManager };
  }

  function discordSocket(
    hub: ReturnType<typeof boot>,
    user: (typeof MOCK_USERS)[string],
    data: Record<string, unknown>,
  ) {
    const sock = createMockSocket(user);
    Object.assign(sock.socket.data, data);
    (sock.socket as unknown as { connected: boolean }).connected = true;
    registerSocket(hub.serverData, sock);
    hub.lobbyManager.handleConnection(sock.socket as unknown as Socket);
    return sock;
  }

  const settle = async () => {
    for (let i = 0; i < 5; i++) await Promise.resolve();
  };

  afterEach(() => setVoiceInstanceVerifierForTests(null));

  it('seats players by the channel Discord names for their instance', async () => {
    setVoiceInstanceVerifierForTests(
      fakeVerifier(() => ({ check: 'member', location: { channelId: 'chan-1', guildId: 'guild-1' } })),
    );
    const hub = boot();
    const alice = discordSocket(hub, MOCK_USERS.alice, { discordId: 'd-alice', discordVoiceClaim: { instanceId: 'i-1' } });
    const bob = discordSocket(hub, MOCK_USERS.bob, { discordId: 'd-bob', discordVoiceClaim: { instanceId: 'i-1' } });
    callEvent(alice, 'rmhbox:lobby:auto_join', undefined);
    await settle();
    callEvent(bob, 'rmhbox:lobby:auto_join', undefined);
    await settle();
    const aliceLobby = hub.lobbyManager.getLobbyByUserId(MOCK_USERS.alice.userId);
    expect(aliceLobby?.discordChannelKey).toBe('guild-1:chan-1');
    expect(findLastEmitted(bob.emitted, S2C.ERROR)).toBeUndefined();
    expect(hub.lobbyManager.getLobbyByUserId(MOCK_USERS.bob.userId)?.id).toBe(aliceLobby?.id);
  });

  it('a user Discord does not list in the instance is not auto-joined', async () => {
    setVoiceInstanceVerifierForTests(fakeVerifier(() => ({ check: 'not_member', location: null })));
    const hub = boot();
    const mallory = discordSocket(hub, MOCK_USERS.alice, {
      discordId: 'd-mallory',
      discordVoiceClaim: { instanceId: 'victims-instance' },
      // What the old handshake trusted: ignored now.
      discordChannelId: 'victim-channel',
      discordGuildId: 'victim-guild',
    });
    callEvent(mallory, 'rmhbox:lobby:auto_join', undefined);
    await settle();
    expect(findLastEmitted(mallory.emitted, S2C.ERROR)?.data).toMatchObject({ code: 'NO_VOICE_CHANNEL' });
    expect(findLastEmitted(mallory.emitted, S2C.LOBBY_STATE_SNAPSHOT)).toBeUndefined();
  });

  it('no instance claim, or no bot token configured, means no auto-join', async () => {
    const locate = vi.fn(() => ({ check: 'member' as const, location: { channelId: 'c', guildId: null } }));
    setVoiceInstanceVerifierForTests(fakeVerifier(locate, false));
    const hub = boot();
    const a = discordSocket(hub, MOCK_USERS.alice, { discordId: 'd-a', discordVoiceClaim: { instanceId: 'i-2' } });
    callEvent(a, 'rmhbox:lobby:auto_join', undefined);
    await settle();
    expect(findLastEmitted(a.emitted, S2C.ERROR)?.data).toMatchObject({ code: 'NO_VOICE_CHANNEL' });

    setVoiceInstanceVerifierForTests(fakeVerifier(locate, true));
    const b = discordSocket(hub, MOCK_USERS.bob, { discordId: 'd-b', discordChannelId: 'claimed-only' });
    callEvent(b, 'rmhbox:lobby:auto_join', undefined);
    await settle();
    expect(findLastEmitted(b.emitted, S2C.ERROR)?.data).toMatchObject({ code: 'NO_VOICE_CHANNEL' });
    expect(locate).not.toHaveBeenCalled();
  });
});
