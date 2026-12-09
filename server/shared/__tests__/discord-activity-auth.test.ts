/**
 * A Discord Activity token reaches a site identity when the Discord account is linked. A site ban must hold on
 * that path as it does on the session path: a banned linked account resolves to `banned` (never the site user,
 * never cached), and a socket already open on such an identity is re-checked and dropped when the account is
 * banned or the link is removed.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  checkDiscordLink,
  createDiscordTokenResolver,
  watchDiscordLinkedSocket,
  type DiscordActivityDeps,
  type LinkedAccountRow,
} from '../discord-activity-auth';
import { AUTH_CACHE_TTL_MS } from '../session-auth';

const HOUR = 3_600_000;
const linked = new Map<string, LinkedAccountRow>();
const query = vi.fn(async (_sql: string, params: unknown[]) => {
  const row = linked.get(String(params[0]));
  return { rows: row ? [row] : [] };
});
const deps: DiscordActivityDeps = {
  appId: 'app-1',
  getPool: () => ({ query }),
  logger: { warn: vi.fn() },
};
const fetchMock = vi.fn();
const oauth = (userId = '555') => ({
  ok: true,
  status: 200,
  json: async () => ({
    application: { id: 'app-1' },
    expires: new Date(Date.now() + HOUR).toISOString(),
    user: { id: userId, username: 'sam' },
  }),
});
let ipSeq = 0;
const socketAt = () => {
  const ip = `10.20.0.${++ipSeq}`;
  return { data: {}, handshake: { headers: { 'cf-connecting-ip': ip }, address: ip } } as never;
};

beforeEach(() => {
  linked.clear();
  query.mockClear();
  fetchMock.mockReset();
  vi.stubGlobal('fetch', fetchMock);
});
afterEach(() => vi.unstubAllGlobals());

describe('resolving a token whose linked account is banned', () => {
  it('answers banned, never the site user, and does not cache it', async () => {
    const resolver = createDiscordTokenResolver();
    linked.set('555', { userId: 'site-user', name: 'Site', image: null, bannedUntil: new Date(Date.now() + HOUR) });
    fetchMock.mockResolvedValue(oauth());
    expect(await resolver.resolve(socketAt(), 'tok', deps)).toEqual({ kind: 'banned' });

    // The ban is lifted: the next connect sees it at once (the banned verdict was not remembered).
    linked.set('555', { userId: 'site-user', name: 'Site', image: null, bannedUntil: new Date(Date.now() - HOUR) });
    const verdict = await resolver.resolve(socketAt(), 'tok', deps);
    expect(verdict).toMatchObject({ kind: 'ok', identity: { userId: 'site-user' } });
    expect(fetchMock).toHaveBeenCalledTimes(2);
  });

  it('refuses a value that cannot be a Discord token without asking Discord', async () => {
    const resolver = createDiscordTokenResolver();
    expect(await resolver.resolve(socketAt(), 'x'.repeat(500), deps)).toEqual({ kind: 'denied' });
    expect(fetchMock).not.toHaveBeenCalled();
  });

  it('counts every handshake address in one IPv6 /64 against one budget', async () => {
    const resolver = createDiscordTokenResolver();
    fetchMock.mockResolvedValue({ ok: false, status: 401 });
    for (let i = 0; i < 40; i++) {
      const ip = `2001:db8:9:9::${(i + 1).toString(16)}`;
      await resolver.resolve(
        { data: {}, handshake: { headers: { 'cf-connecting-ip': ip }, address: ip } } as never,
        `spray-${i}`,
        deps,
      );
    }
    expect(fetchMock).toHaveBeenCalledTimes(30);
    resolver.reset();
  });
});

describe('checkDiscordLink', () => {
  it('is ok for the same linked account, banned under a ban, unlinked when the link moved or went', async () => {
    linked.set('555', { userId: 'u1', name: null, image: null, bannedUntil: null });
    expect(await checkDiscordLink('555', 'u1', deps)).toBe('ok');
    linked.set('555', {
      userId: 'u1',
      name: null,
      image: null,
      bannedUntil: new Date(Date.now() + HOUR).toISOString(),
    });
    expect(await checkDiscordLink('555', 'u1', deps)).toBe('banned');
    linked.set('555', { userId: 'someone-else', name: null, image: null, bannedUntil: null });
    expect(await checkDiscordLink('555', 'u1', deps)).toBe('unlinked');
    linked.clear();
    expect(await checkDiscordLink('555', 'u1', deps)).toBe('unlinked');
    expect(await checkDiscordLink('555', 'u1', { getPool: () => null })).toBe('unavailable');
  });
});

describe('watchDiscordLinkedSocket', () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  type Middleware = (packet: unknown[], next: (err?: Error) => void) => void;
  function watched(data: Record<string, unknown>) {
    let middleware: Middleware | null = null;
    const socket = {
      data,
      use: (fn: Middleware) => {
        middleware = fn;
      },
    };
    const send = () => {
      const next = vi.fn();
      (middleware as Middleware | null)?.(['evt'], next);
      expect(next).toHaveBeenCalledWith();
    };
    return { socket, send, installed: () => middleware !== null };
  }
  const settle = async () => {
    for (let i = 0; i < 5; i++) await Promise.resolve();
  };

  it('disconnects a socket whose linked account is banned after it connected', async () => {
    linked.set('555', { userId: 'u1', name: null, image: null, bannedUntil: null });
    const onRevoked = vi.fn();
    const w = watched({ userId: 'u1', discordId: '555', discordLinkedUserId: 'u1' });
    watchDiscordLinkedSocket(w.socket, deps, onRevoked);

    vi.advanceTimersByTime(AUTH_CACHE_TTL_MS + 1);
    w.send();
    await settle();
    expect(query).toHaveBeenCalledTimes(1);
    expect(onRevoked).not.toHaveBeenCalled();

    linked.set('555', { userId: 'u1', name: null, image: null, bannedUntil: new Date(Date.now() + HOUR) });
    w.send(); // inside the TTL: not checked again yet
    await settle();
    expect(query).toHaveBeenCalledTimes(1);
    vi.advanceTimersByTime(AUTH_CACHE_TTL_MS + 1);
    w.send();
    await settle();
    expect(onRevoked).toHaveBeenCalledWith('banned');
  });

  it('disconnects when the Discord link is removed, and a failed read is not a revocation', async () => {
    vi.spyOn(console, 'warn').mockImplementation(() => {});
    const onRevoked = vi.fn();
    const w = watched({ discordId: '555', discordLinkedUserId: 'u1' });
    watchDiscordLinkedSocket(w.socket, deps, onRevoked);
    query.mockRejectedValueOnce(new Error('db down'));
    vi.advanceTimersByTime(AUTH_CACHE_TTL_MS + 1);
    w.send();
    await settle();
    expect(onRevoked).not.toHaveBeenCalled();
    vi.advanceTimersByTime(AUTH_CACHE_TTL_MS + 1);
    w.send();
    await settle();
    expect(onRevoked).toHaveBeenCalledWith('unlinked');
  });

  it('does not watch a guest or a session socket', () => {
    const guest = watched({ discordId: '555', discordGuest: { name: 'g' } });
    watchDiscordLinkedSocket(guest.socket, deps, vi.fn());
    expect(guest.installed()).toBe(false);
    const session = watched({ userId: 'u1', sessionToken: 'tok' });
    watchDiscordLinkedSocket(session.socket, deps, vi.fn());
    expect(session.installed()).toBe(false);
  });
});
