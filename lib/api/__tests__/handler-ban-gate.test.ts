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

import { defineHandler, isBanActive } from '@/lib/api/handler.server';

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
