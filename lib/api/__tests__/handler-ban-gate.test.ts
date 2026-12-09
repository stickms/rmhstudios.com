/**
 * The site-ban gate in `defineHandler`. A ban ends the user's sessions, but signing in
 * again is allowed (the standing page and the strike appeal), so the wrapper refuses a
 * banned account's writes centrally instead of every feature remembering `getActiveBan`.
 * Reads stay open, admins are never refused, and `allowBanned` opts a route out.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';

const getSession = vi.fn();
vi.mock('@/lib/auth', () => ({
  auth: { api: { getSession: (...a: unknown[]) => getSession(...a) } },
}));
const getActiveBan = vi.fn();
vi.mock('@/lib/admin-audit.server', () => ({
  getActiveBan: (...a: unknown[]) => getActiveBan(...a),
}));

import { bannedWriteRefusal, defineHandler, isBanActive } from '@/lib/api/handler.server';

const HOUR = 3_600_000;
const userWith = (bannedUntil: unknown, isAdmin = false) => ({
  user: { id: 'u1', name: 'Ada', isAdmin, bannedUntil },
  session: { id: 's1' },
});

const req = (method: string) =>
  new Request('https://rmhstudios.com/api/test', {
    method,
    headers: { 'cf-connecting-ip': `${Math.random()}`, cookie: 'better-auth.session_token=abc' },
  });

const ok = vi.fn(async () => Response.json({ ok: true }));

beforeEach(() => {
  getSession.mockReset();
  getActiveBan.mockReset();
  ok.mockClear();
});

describe('isBanActive', () => {
  const now = Date.UTC(2026, 11, 9);
  it('is true only for a ban that ends in the future', () => {
    expect(isBanActive(new Date(now + HOUR), now)).toBe(true);
    expect(isBanActive(new Date(now + HOUR).toISOString(), now)).toBe(true);
    expect(isBanActive(new Date(now - HOUR), now)).toBe(false);
    expect(isBanActive(null, now)).toBe(false);
    expect(isBanActive(undefined, now)).toBe(false);
    expect(isBanActive('', now)).toBe(false);
    expect(isBanActive('not a date', now)).toBe(false);
  });
});

describe('defineHandler site-ban gate', () => {
  it('refuses a banned account on a write with ACCOUNT_SUSPENDED and never runs the handler', async () => {
    getSession.mockResolvedValue(userWith(new Date(Date.now() + HOUR)));
    for (const method of ['POST', 'PUT', 'PATCH', 'DELETE']) {
      const res = await defineHandler({}, ok)({ request: req(method), params: {} });
      expect(res.status).toBe(403);
      expect(await res.json()).toMatchObject({ code: 'ACCOUNT_SUSPENDED' });
    }
    expect(ok).not.toHaveBeenCalled();
  });

  it('refuses a banned account on an optional-auth write too', async () => {
    getSession.mockResolvedValue(userWith(new Date(Date.now() + HOUR).toISOString()));
    const res = await defineHandler({ auth: 'optional' }, ok)({ request: req('POST'), params: {} });
    expect(res.status).toBe(403);
  });

  it('lets a banned account read', async () => {
    getSession.mockResolvedValue(userWith(new Date(Date.now() + HOUR)));
    const res = await defineHandler({}, ok)({ request: req('GET'), params: {} });
    expect(res.status).toBe(200);
  });

  it('lets a route opt out with allowBanned', async () => {
    getSession.mockResolvedValue(userWith(new Date(Date.now() + HOUR)));
    const res = await defineHandler({ allowBanned: true }, ok)({ request: req('POST'), params: {} });
    expect(res.status).toBe(200);
  });

  it('passes an expired ban and an account that was never banned', async () => {
    getSession.mockResolvedValue(userWith(new Date(Date.now() - HOUR)));
    expect((await defineHandler({}, ok)({ request: req('POST'), params: {} })).status).toBe(200);
    getSession.mockResolvedValue(userWith(null));
    expect((await defineHandler({}, ok)({ request: req('POST'), params: {} })).status).toBe(200);
  });

  it('never refuses an admin', async () => {
    getSession.mockResolvedValue(userWith(new Date(Date.now() + HOUR), true));
    const res = await defineHandler({ auth: 'admin' }, ok)({ request: req('POST'), params: {} });
    expect(res.status).toBe(200);
  });
});

describe('site-ban gate for a caller identified by alternateAuth', () => {
  // A CLI or Discord Activity token: no session, so the wrapper reads the ban from the row.
  const alt = async () => ({ userId: 'u1', rateScope: 'u1' });
  const anon = (method: string) =>
    new Request('https://rmhstudios.com/api/test', { method, headers: { 'cf-connecting-ip': `${Math.random()}` } });

  it('refuses a banned token holder on a write and never runs the handler', async () => {
    getSession.mockResolvedValue(null);
    getActiveBan.mockResolvedValue({ until: new Date(Date.now() + HOUR), reason: 'spam' });
    const res = await defineHandler(
      { auth: 'optional', alternateAuth: alt },
      ok,
    )({ request: anon('POST'), params: {} });
    expect(res.status).toBe(403);
    expect(await res.json()).toMatchObject({ code: 'ACCOUNT_SUSPENDED' });
    expect(getActiveBan).toHaveBeenCalledWith('u1');
    expect(ok).not.toHaveBeenCalled();
  });

  it('lets a token holder who is not banned write, and a banned one read', async () => {
    getActiveBan.mockResolvedValue(null);
    const write = await defineHandler(
      { auth: 'optional', alternateAuth: alt },
      ok,
    )({
      request: anon('DELETE'),
      params: {},
    });
    expect(write.status).toBe(200);

    getActiveBan.mockResolvedValue({ until: new Date(Date.now() + HOUR), reason: null });
    const read = await defineHandler(
      { auth: 'optional', alternateAuth: alt },
      ok,
    )({ request: anon('GET'), params: {} });
    expect(read.status).toBe(200);
    expect(getActiveBan).toHaveBeenCalledTimes(1);
  });

  it('does not look up a ban for a guest with no user id', async () => {
    const guest = async () => ({ userId: null, rateScope: 'discord:1' });
    const res = await defineHandler(
      { auth: 'optional', alternateAuth: guest },
      ok,
    )({
      request: anon('POST'),
      params: {},
    });
    expect(res.status).toBe(200);
    expect(getActiveBan).not.toHaveBeenCalled();
  });
});

describe('bannedWriteRefusal (route files that read the session themselves)', () => {
  it('is the wrapper refusal for a banned member, null otherwise', async () => {
    const refused = bannedWriteRefusal({ bannedUntil: new Date(Date.now() + HOUR) });
    expect(refused?.status).toBe(403);
    expect(await refused?.json()).toMatchObject({ code: 'ACCOUNT_SUSPENDED' });
    expect(bannedWriteRefusal({ bannedUntil: new Date(Date.now() - HOUR) })).toBeNull();
    expect(bannedWriteRefusal({ bannedUntil: null })).toBeNull();
    expect(bannedWriteRefusal({ bannedUntil: new Date(Date.now() + HOUR), isAdmin: true })).toBeNull();
    expect(bannedWriteRefusal(null)).toBeNull();
  });
});
